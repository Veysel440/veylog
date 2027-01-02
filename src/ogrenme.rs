//! Aynı logdan öğrenilen gizli değerler: bir yerde adıyla geçen bir parola, aynı logda adsız
//! geçtiği yerlerde de `<SECRET>` olur.
//!
//! ```text
//! bağlantı denendi: password=kiraz-2024!   →  bağlantı denendi: password=<SECRET>
//! giriş başarısız: kiraz-2024!             →  giriş başarısız: <SECRET>
//! ```
//!
//! `secrets.rs` bir değeri adından ya da biçiminden tanır; ikinci satırdaki parolanın ikisi de
//! yoktur. Ama aynı log onu birinci satırda söylemiştir.
//!
//! **Ne zaman.** Değerler okurken toplanır, rapor çıkarılınca gizlenir (`Ozet::hesapla`): değer önce
//! adsız, sonra adıyla geçmiş olabilir. Kalıplar, sayılar ve satırların sırası bu yüzden hiç
//! değişmez; yalnızca satırlarda yazanlar değişir. Yalnız gizli değerde ayrılan iki satır ayrı kalır:
//! ikisi de gerçekten başka kayıtlardır, sayıları doğrudur.
//!
//! **Hangi değerler.** `secrets::named_values`ın adıyla bulduklarından `ogrenilir_mi`nin seçtikleri.
//! Seçim `.env`dekinden (`gizli::alinir_mi`) sıkıdır: orada adı uygulamanın sahibi yazmıştır, burada
//! bir cümlenin parçası olabilir (`password: requiredField`). Yanlış öğrenilen bir kelime bütün rapordan
//! silinirdi.
//!
//! **Sınır.** Parolalar ile anahtarların ayrı yerleri vardır: her istekte başka bir jeton yazan bir
//! log parolaların yerini dolduramaz. Yer dolunca sonrakiler öğrenilmez ve bu söylenir. Logda ilk görülenler
//! saklandığı için sonuç iş parçacığı sayısına bağlı değildir.
//!
//! Değerler yalnızca bellektedir: `Debug` çıktısı, hata mesajları ve hafıza dosyası onları taşımaz.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::fmt;
use std::sync::Arc;

use crate::gizli::{self, GizliDegerler};
use crate::json_okuyucu::metni_coz;
use crate::kayit::Kayit;
use crate::lang;
use crate::mask::secrets::{self, Setting, Target};
use crate::mask::{DAMAGED_LIMIT, MESSAGE_LIMIT, Masker};

/// Bir türden saklanan en çok değer ve toplam ağırlıkları.
const EN_COK_DEGER: usize = 300;
const EN_COK_AGIRLIK: usize = 16 << 10;

/// Değerleri arayan ifadenin belleği harf ve rakam dışındakilerle büyür: her birinin bütün
/// yazılışları aranır (`gizli::deseni`). Ağırlık olmasa loga yalnızca işaretlerden oluşan
/// "parolalar" yazan biri raporun belleğini 130 MB büyütebilirdi.
const ISARET_AGIRLIGI: usize = 16;

/// Bundan uzun bir değer bir anahtar ya da bir belgedir; adsız geçtiğinde de biçiminden tanınır.
const EN_UZUN: usize = 256;

/// Bir değerin bilinen kelimelerinden ve kısa sayılarından geri kalan en az harf ve rakam:
/// `production-v2` bir parola değildir.
const EN_AZ_BILINMEYEN: usize = 4;

/// Hata kodlarında ve kayıt numaralarında bulunmayan işaretler.
const PAROLA_ISARETLERI: [char; 5] = ['!', '@', '$', '^', '*'];

/// İç içe JSON'lardan en çok kaçının kaçışları çözülür.
const EN_DERIN_JSON: usize = 3;

/// Kesilen bir mesajın sonunda kalan, gizlenen en kısa baş.
const EN_KISA_BAS: usize = 4;

/// Loglardan öğrenilenler, ilk görülme sırasıyla.
#[derive(Clone, Default)]
pub struct Ogrenilen {
    parolalar: Liste,
    anahtarlar: Liste,
    /// Bir kez kurulur, yeni bir değer gelince atılır.
    gizleyici: OnceCell<Option<Arc<Gizleyici>>>,
}

#[derive(Clone, Default)]
struct Liste {
    degerler: Vec<Box<str>>,
    agirlik: usize,
    /// Sığmayan bir değer geldi; ondan sonra hiçbiri alınmaz. Boşluklara sonradan gelen kısa bir
    /// değer alınsa hangilerinin saklandığı logun nasıl bölündüğüne bağlı olurdu.
    doldu: bool,
}

impl fmt::Debug for Ogrenilen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [parolalar, anahtarlar] = [&self.parolalar, &self.anahtarlar];
        write!(
            f,
            "Ogrenilen({} + {}, doldu: {})",
            parolalar.degerler.len(),
            anahtarlar.degerler.len(),
            self.doldu()
        )
    }
}

impl Liste {
    /// Değer yeniyse true.
    fn ekle(&mut self, deger: &str) -> bool {
        if self.doldu || self.degerler.iter().any(|bilinen| **bilinen == *deger) {
            return false;
        }
        let agirlik = self.agirlik + agirligi(deger);
        if self.degerler.len() == EN_COK_DEGER || agirlik > EN_COK_AGIRLIK {
            self.doldu = true;
            return false;
        }
        self.agirlik = agirlik;
        self.degerler.push(deger.into());
        true
    }
}

fn agirligi(deger: &str) -> usize {
    let isaretler = deger.bytes().filter(|bayt| !bayt.is_ascii_alphanumeric());
    deger.len() + (ISARET_AGIRLIGI - 1) * isaretler.count()
}

impl Ogrenilen {
    /// Metinde adıyla geçen değerleri öğrenir.
    #[inline(never)]
    pub fn metinden(&mut self, metin: &str) {
        for (deger, tur) in secrets::named_values(metin) {
            self.al(deger, tur);
        }
    }

    /// Bir kaydın mesajı dışında kalanından: bağlamından, JSON satırında öteki alanlarından.
    #[inline]
    pub fn baglamdan(&mut self, kayit: &Kayit<'_>) {
        let metin = kayit.gizli_aranacak();
        // Kayıtların çoğunda boştur
        if !metin.is_empty() {
            self.metinden(metin);
        }
    }

    #[inline(never)]
    fn al(&mut self, deger: &str, tur: Setting) {
        let liste = match tur {
            Setting::Chosen => &mut self.parolalar,
            Setting::Made => &mut self.anahtarlar,
        };
        if !liste.doldu && ogrenilir_mi(deger, tur) && liste.ekle(deger) {
            self.gizleyici.take();
        }
    }

    /// Logun bundan sonraki parçasında öğrenilenleri ekler.
    pub fn kat(&mut self, parca: &Ogrenilen) {
        let listeler = [
            (&mut self.parolalar, &parca.parolalar),
            (&mut self.anahtarlar, &parca.anahtarlar),
        ];
        for (liste, yeni) in listeler {
            for deger in &yeni.degerler {
                if liste.ekle(deger) {
                    self.gizleyici.take();
                }
            }
            liste.doldu |= yeni.doldu;
        }
    }

    #[cfg(test)]
    pub fn degerleri(&self) -> Vec<&str> {
        let degerler = self.parolalar.degerler.iter();
        let hepsi = degerler.chain(&self.anahtarlar.degerler);
        hepsi.map(|deger| &**deger).collect()
    }

    /// Öğrenilmeyen bir değer kaldı mı?
    fn doldu(&self) -> bool {
        self.parolalar.doldu || self.anahtarlar.doldu
    }

    /// Öğrenilenleri gizleyen; hiçbir şey öğrenilmediyse None.
    pub fn gizleyici(&self, maskeleyici: &Masker) -> Option<Arc<Gizleyici>> {
        let kur = || {
            let hepsi = self
                .parolalar
                .degerler
                .iter()
                .chain(&self.anahtarlar.degerler);
            let yazilislar: Vec<String> = hepsi.flat_map(|deger| yazilislari(deger)).collect();
            Gizleyici::kur(yazilislar, maskeleyici, self.doldu()).map(Arc::new)
        };
        self.gizleyici.get_or_init(kur).clone()
    }
}

/// Değer bir gizli değer olarak saklanacak mı? `deger`: logda yazıldığı gibi.
fn ogrenilir_mi(deger: &str, tur: Setting) -> bool {
    secilir_mi(deger, tur)
        // Biçiminden zaten her yerde tanınıyor: yer tutmasın
        && secrets::mask(deger, Target::Pattern).as_deref() != Some(secrets::PLACEHOLDER)
}

/// Bir kalıbın bu parçası, başka bir çalıştırmada `<SECRET>` olan bir değer olabilir mi? Hafıza bir
/// hatayı değeri gizlenmişken hatırlayıp bugün değeriyle görebilir (`hafiza::gizli_yerleri`). Orada bir
/// hatanın adı yazıyorsa (`ApiZamanAsimi`, `SQLSTATE[42S02]:`) hata başkadır.
pub fn ogrenilmis_olabilir(parca: &str) -> bool {
    let ad = |harf: char| harf.is_alphabetic() || harf == '_' || harf == '\\';
    let kodlu_ad = (parca
        .trim_end_matches([':', ',', ';', '.'])
        .strip_suffix([')', ']']))
    .and_then(|parca| parca.split_once(['(', '[']))
    .is_some_and(|(bas, _)| !bas.is_empty() && bas.chars().all(ad));
    // Yer tutucudaki sayı bilinmez. Uzunsa `admin@<NUM>` da öğrenilmiş olabilir; `E-<NUM>` ise bir
    // hata kodudur, kısa sayılır
    let sayi = match parca.contains(PAROLA_ISARETLERI) {
        true => "12345",
        false => "1234",
    };
    let parca = yer_tutuculari_degistir(parca, sayi);
    // Küçük harflerle bakınca `ApiZamanAsimi` bir kelimedir
    !kodlu_ad && secrets::opaque(&parca.to_lowercase()) && secilir_mi(&parca, Setting::Chosen)
}

fn secilir_mi(deger: &str, tur: Setting) -> bool {
    let bilinmeyen = |deger: &str| -> usize {
        (gizli::parcalari(deger).flat_map(deve_parcalari))
            .filter(|parca| {
                let kisa_sayi = parca.len() < 5 && parca.bytes().all(|b| b.is_ascii_digit());
                // `password1`, `Field2`
                let kelime = parca.trim_end_matches(|harf: char| harf.is_ascii_digit());
                !kisa_sayi && (kelime.is_empty() || !gizli::bilinen_kelime(kelime))
            })
            .map(|parca| parca.chars().count())
            .sum()
    };
    deger.len() <= EN_UZUN
        // Boşluklu bir değer çoğu kez bir cümledir: `"password":"The password is too short."`
        && !deger.contains(char::is_whitespace)
        // Yalnızca harf: bir kelime olabilir
        && secrets::opaque(deger)
        && (tur == Setting::Chosen || deger.bytes().any(|bayt| bayt.is_ascii_digit()))
        && gizli::alinir_mi(deger, tur)
        && bilinmeyen(deger) >= EN_AZ_BILINMEYEN
        && !kod_mu(deger)
}

/// `newPasswordField` → `new`, `Password`, `Field`
fn deve_parcalari(parca: &str) -> impl Iterator<Item = &str> {
    let mut kalan = parca;
    std::iter::from_fn(move || {
        let onceki = kalan.char_indices().zip(kalan.chars().skip(1));
        let sinir = onceki
            .filter(|((_, bu), sonraki)| bu.is_lowercase() && sonraki.is_uppercase())
            .map(|((yer, bu), _)| yer + bu.len_utf8())
            .next()
            .unwrap_or(kalan.len());
        let (bas, geri) = kalan.split_at(sinir);
        kalan = geri;
        (!bas.is_empty()).then_some(bas)
    })
}

/// Değer bir programın parçası ya da bir yer mi: `$newPassword`, `Hash::make(`, `App\Models\User`,
/// `/run/secrets/db`? Böyle bir metin gizli değerin kendisi değildir ve logda başka yerlerde de geçer.
fn kod_mu(deger: &str) -> bool {
    let ad = |metin: &str| {
        !metin.is_empty()
            && !metin.starts_with(|harf: char| harf.is_ascii_digit())
            && (metin.chars()).all(|harf| harf.is_alphanumeric() || harf == '_')
    };
    let cagri = deger
        .split_once('(')
        .is_some_and(|(bas, geri)| ad(bas) && (geri.is_empty() || geri.starts_with(['$', ')'])));
    let sinif = deger.contains('\\')
        && (deger.split('\\').filter(|parca| !parca.is_empty()))
            .all(|parca| ad(parca) && parca.starts_with(char::is_uppercase));
    let yol_harfleri = |harf: char| harf.is_alphanumeric() || "/\\:._-~+".contains(harf);
    let yol = (["/", "~/", "./", "../"].iter()).any(|bas| {
        deger
            .strip_prefix(bas)
            .is_some_and(|geri| geri.contains('/'))
    }) || gizli::dosya_yolu(deger);
    // `Hash::make`, `$this->parola`, `https://...`: iki yanı da ad olan. Rastgele bir parolada da
    // `::` bulunabilir
    let uye = ["::", "->", "://"].iter().any(|ayrac| {
        deger.split_once(ayrac).is_some_and(|(sahibi, geri)| {
            sahibi.trim_start_matches(['$', '\\']).split('\\').all(ad)
                && geri.starts_with(|harf: char| harf.is_alphabetic() || harf == '$')
        })
    });
    cagri
        || sinif
        || yol && deger.chars().all(yol_harfleri)
        || uye
        || deger.strip_prefix('$').is_some_and(ad)
}

/// Aranacak yazılışlar: değerin kendisi, JSON'un (iç içe olabilir: `{\"parola\":\"a\\\/b\"}`) ve
/// URL'nin kodlaması çözülmüş halleri ve cümlenin noktalamasından ayrılmış halleri (`password=kiraz-2024.`). Kodlanmış geçtiği yerleri de
/// bulmak ifadenin işidir (`gizli::deseni`).
fn yazilislari(deger: &str) -> Vec<String> {
    let mut hepsi = vec![deger.to_owned()];
    for kat in 0..EN_DERIN_JSON {
        if !hepsi[kat].contains('\\') {
            break;
        }
        hepsi.push(metni_coz(&hepsi[kat]).into_owned());
    }
    hepsi.extend(gizli::yuzde_coz(deger));
    // Anahtarın kendisi, Laravel'in yazdığı türü olmadan
    hepsi.extend(deger.strip_prefix("base64:").map(str::to_owned));
    for sira in 0..hepsi.len() {
        let noktasiz = hepsi[sira].trim_matches(|harf: char| ",;:.!?()[]{}".contains(harf));
        hepsi.push(noktasiz.to_owned());
    }
    hepsi.retain(|yazilis| gizli::alinir_mi(yazilis, Setting::Chosen));
    hepsi.sort_unstable();
    hepsi.dedup();
    hepsi
}

/// Öğrenilenleri raporun metinlerinde gizler.
pub struct Gizleyici {
    /// Değerler, yazıldıkları gibi ya da kodlanmış.
    yazilan: GizliDegerler,
    /// Maskelenmiş bir metinde bir parçası yer tutucuya dönüşenlerin o hali: `kiraz-<NUM>`.
    maskeli: Option<GizliDegerler>,
    /// Maskelenmiş halinden geriye ayırt edici bir şey kalmayanlar (`admin-<NUM>!`): yalnızca örneğinde
    /// değerin kendisi geçen satırlarda.
    ornekli: Option<GizliDegerler>,
    /// Hepsi, maskelenmiş halleriyle: kesik bir metnin sonunda başları aranır.
    yazilislar: Vec<String>,
    doldu: bool,
}

/// Bir satırın örneğinde ne gizlendi? Kalıbında nelerin aranacağını belirler.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ornekte {
    /// Öğrenilen bir değer geçiyordu.
    gecti: bool,
    /// Mesaj sınırda kesilmişti.
    kesik: bool,
}

impl Ornekte {
    /// Örneği saklanmayan bir mesajda yalnızca kesilip kesilmediği bilinir.
    pub fn orneksiz(kesik: bool) -> Ornekte {
        Ornekte {
            gecti: false,
            kesik,
        }
    }

    pub fn kesik(self) -> bool {
        self.kesik
    }
}

/// Mesaj sınırda kesilmiş olabilir mi? Kesik metin, son harfi sığmadıysa, sınırdan birkaç bayt kısadır.
pub fn kesik_mi(metin: &str) -> bool {
    [MESSAGE_LIMIT, DAMAGED_LIMIT]
        .iter()
        .any(|&sinir| (sinir - 3..=sinir).contains(&metin.len()))
}

impl fmt::Debug for Gizleyici {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Gizleyici({})", self.yazilislar.len())
    }
}

impl Gizleyici {
    fn kur(yazilislar: Vec<String>, maskeleyici: &Masker, doldu: bool) -> Option<Gizleyici> {
        let (mut maskeli, mut ornekli) = (Vec::new(), Vec::new());
        for yazilis in &yazilislar {
            let bicim = maskeleyici.mask(yazilis);
            if *bicim == **yazilis || bicim.contains(secrets::PLACEHOLDER) {
                continue;
            }
            let gorunen = yer_tutuculari_degistir(&bicim, " ");
            let bilinmeyen = (gizli::parcalari(&gorunen))
                .filter(|parca| !gizli::bilinen_kelime(parca))
                .map(|parca| parca.chars().count());
            match bilinmeyen.sum::<usize>() {
                sayi if sayi >= EN_AZ_BILINMEYEN => maskeli.push(bicim.into_owned()),
                _ if gorunen.chars().any(char::is_alphanumeric) => ornekli.push(bicim.into_owned()),
                _ => {}
            }
        }
        // Boyları sınırlı olduğu için ifade sığar
        let kur = |degerler| GizliDegerler::kur(degerler).ok().flatten();
        let yazilan = kur(yazilislar.clone())?;
        let yazilislar = [yazilislar, maskeli.clone(), ornekli.clone()].concat();
        Some(Gizleyici {
            yazilan,
            maskeli: kur(maskeli),
            ornekli: kur(ornekli),
            yazilislar,
            doldu,
        })
    }

    /// Maskelenmemiş bir metin: bir dosya adı, bir artışın örneği.
    pub fn gizle(&self, metin: &str) -> String {
        self.ornegi_gizle(metin).0
    }

    /// Bir satırın örneği; kalıbı gizlenirken dönen ikinciyle `maskeliyi_gizle`.
    pub fn ornegi_gizle(&self, metin: &str) -> (String, Ornekte) {
        let gizlenen = self.yazilan.gizle(metin);
        let mut ornekte = Ornekte {
            gecti: matches!(gizlenen, Cow::Owned(_)),
            kesik: kesik_mi(metin),
        };
        let mut gizlenen = gizlenen.into_owned();
        ornekte.gecti |= ornekte.kesik && self.sonunu_gizle(&mut gizlenen);
        (gizlenen, ornekte)
    }

    /// Maskelenmiş bir metin: bir kalıp, bir değişkenin değeri, bir istisnanın metni.
    pub fn maskeliyi_gizle(&self, metin: &str, ornekte: Ornekte) -> String {
        let ifadeler = [
            Some(&self.yazilan),
            self.maskeli.as_ref(),
            self.ornekli.as_ref().filter(|_| ornekte.gecti),
        ];
        let mut gizlenen = metin.to_owned();
        for ifade in ifadeler.into_iter().flatten() {
            if let Cow::Owned(yeni) = ifade.gizle(&gizlenen) {
                gizlenen = yeni;
            }
        }
        if ornekte.kesik {
            self.sonunu_gizle(&mut gizlenen);
        }
        gizlenen
    }

    /// Hafızada duran bir metin. Örneği yoktur: içinde değerin kendisinin geçtiği, gizlenince
    /// bugünkü bir satırın kalıbıyla aynı (`satirda`) olmasından anlaşılır.
    pub fn hatirlanani_gizle(&self, metin: &str, satirda: impl Fn(&str) -> bool) -> String {
        let gizlenen = self.maskeliyi_gizle(metin, Ornekte::default());
        let gecti = Ornekte {
            gecti: true,
            kesik: false,
        };
        let ornekli = self.maskeliyi_gizle(metin, gecti);
        match ornekli != gizlenen && satirda(&ornekli) {
            true => ornekli,
            false => gizlenen,
        }
    }

    /// Mesaj sınırında kesilen bir metnin sonunda bir değerin yalnızca başı kalmış olabilir. Kaldıysa
    /// onu gizler, true döner.
    fn sonunu_gizle(&self, metin: &mut String) -> bool {
        let kalan = |yazilis: &String| {
            (EN_KISA_BAS..yazilis.len())
                .rev()
                .filter_map(|boy| yazilis.get(..boy))
                .find(|bas| metin.ends_with(bas))
                .map(str::len)
        };
        let Some(boy) = self.yazilislar.iter().filter_map(kalan).max() else {
            return false;
        };
        metin.truncate(metin.len() - boy);
        metin.push_str(secrets::PLACEHOLDER);
        true
    }

    /// Yer dolduğu için öğrenilmeyen değerler varsa uyarı.
    pub fn uyari(&self) -> Option<&'static str> {
        self.doldu.then(|| {
            lang::pick(
                "Uyarı: logda adıyla geçen gizli değerler hatırlanamayacak kadar çok; sonra gelenler adsız geçtikleri yerde gizlenmedi. Paylaşmak için --guvenli kullanın.",
                "Warning: the log names more secret values than are remembered; later ones are not hidden where they stand without a name. Use --safe to share the report.",
            )
        })
    }
}

/// Metin, yer tutucularının (`<NUM>`) yerinde `yerine` ile.
fn yer_tutuculari_degistir(metin: &str, yerine: &str) -> String {
    let mut geri = metin;
    let mut kalan = String::new();
    while let Some((once, sonra)) = geri.split_once('<') {
        kalan.push_str(once);
        geri = match sonra.split_once('>') {
            Some((ad, sonra)) if !ad.is_empty() && ad.bytes().all(|b| b.is_ascii_uppercase()) => {
                kalan.push_str(yerine);
                sonra
            }
            _ => sonra,
        };
    }
    kalan + geri
}

// Bir kısmını yalnızca `tests/`dekiler kullanır
#[cfg(test)]
#[allow(dead_code)]
#[path = "../tests/support/made_up.rs"]
mod uydurma;

#[cfg(test)]
mod testler {
    use super::uydurma::{Entry, KINDS, Random, json, named, percent, secret};
    use super::*;
    use crate::mask::CustomMask;
    use crate::semantic::Detect;

    const LISTELER: [&str; 2] = [
        include_str!("../tests/data/secrets/tuning.txt"),
        include_str!("../tests/data/secrets/held-out.txt"),
    ];

    fn ogrenilen(metinler: &[&str]) -> Ogrenilen {
        let mut ogrenilen = Ogrenilen::default();
        metinler.iter().for_each(|metin| ogrenilen.metinden(metin));
        ogrenilen
    }

    fn ogren(metin: &str) -> Vec<String> {
        let ogrenilen = ogrenilen(&[metin]);
        ogrenilen
            .degerleri()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    fn gizleyici(metinler: &[&str]) -> Arc<Gizleyici> {
        (ogrenilen(metinler).gizleyici(&Masker::default())).expect("bir değer öğrenilmeli")
    }

    /// `admin@<NUM>` her sayıyı anlatır: hafızada ancak bugün değeriyle görülen kalıpta gizlenir.
    #[test]
    fn hatirlanan_kalip_bugunku_satira_bakilarak_gizlenir() {
        let gizleyici = gizleyici(&["password=admin@12345"]);
        let gizle = |metin| gizleyici.hatirlanani_gizle(metin, |kalip| kalip == "giriş <SECRET>");
        assert_eq!(gizle("giriş admin@<NUM>"), "giriş <SECRET>");
        assert_eq!(gizle("stok admin@<NUM>"), "stok admin@<NUM>");
        assert_eq!(gizle("stok admin@12345"), "stok <SECRET>");
    }

    /// Öğrenilen değerler kalıptaki halleriyle de tanınır, hataların adları ve sıradan metinler değer
    /// sayılmaz.
    #[test]
    fn kaliptaki_deger_taninir() {
        let maskeleyici = Masker::default();
        let satirlar: Vec<&str> = LISTELER.iter().flat_map(|liste| liste.lines()).collect();
        let listedeki = ogrenilen(&satirlar);
        assert!(listedeki.degerleri().len() > 50);
        let degerler = ["kiraz%21vkq", "KIRAZ.vkq.512", "admin@12345", "root-20245!"];
        for deger in listedeki.degerleri().into_iter().chain(degerler) {
            let kalipta = maskeleyici.mask(deger);
            assert!(ogrenilmis_olabilir(&kalipta), "{deger}: {kalipta}");
        }
        for metin in [
            "timeout",
            "zaman-aşımı",
            "reddedildi!",
            "ApiZamanAsimi",
            "StokYetersizException:",
            "SQLSTATE[42S02]:",
            r"App\Hatalar\KotaDoldu(<NUM>)",
            "E-<NUM>",
            "port:<NUM>,",
            "<NUM>",
            "<UUID>",
            "/var/www/app/Sepet.php",
            "app/Kasa.php:<NUM>",
        ] {
            assert!(!ogrenilmis_olabilir(metin), "{metin}");
        }
    }

    #[test]
    fn adiyla_gecen_deger_ogrenilir() {
        for (metin, beklenen) in [
            ("password=kiraz-2024 reddedildi", "kiraz-2024"),
            ("sifre: kiraz-2024", "kiraz-2024"),
            (r#"{"id":4,"password":"kiraz-2024"}"#, "kiraz-2024"),
            (r#"{"db":{"DB_PASSWORD":"kiraz\/2024"}}"#, r"kiraz\/2024"),
            (r#"gelen {\"password\":\"(kiraz7}\"}"#, "(kiraz7}"),
            ("['password' => 'kiraz-2024', 'x' => 1]", "kiraz-2024"),
            ("mysql://app:kiraz-2024@db:3306/magaza", "kiraz-2024"),
            (
                r#""url":"mysql:\/\/app:kiraz-2024@db\/magaza""#,
                "kiraz-2024",
            ),
            ("GET /a?password=kiraz%402024&b=1", "kiraz%402024"),
            ("artisan kullanici:ekle --password kiraz-2024", "kiraz-2024"),
            ("<password>kiraz-2024</password>", "kiraz-2024"),
            ("api_token=Zq8xVv0c3G", "Zq8xVv0c3G"),
            ("client_secret=Zq8xVv0c3G", "Zq8xVv0c3G"),
            // Parolalardaki `::`, `/` ve `(` bir programın parçası değildir
            ("password='*w6q2s9zy7::yKLatx'", "*w6q2s9zy7::yKLatx"),
            ("password='.bpQY4Fey/}QSvb'", ".bpQY4Fey/}QSvb"),
            ("password='ab!7(xKq2'", "ab!7(xKq2"),
        ] {
            assert_eq!(ogren(metin), [beklenen], "{metin}");
        }
    }

    /// Maskeleme bir mesajda adlı bir değer olamayacağını söylüyorsa yoktur: öğrenilenler, her mesajın
    /// baştan sona arandığı zamankilerle aynıdır.
    #[test]
    fn maskelemenin_eledigi_mesajda_adli_deger_yoktur() {
        // Değeri, adı ya da ayracı yutabilen kurallar ve adların çevresinde bakılanlar
        const PARCALAR: [&str; 64] = [
            "password",
            "DB_PASSWORD",
            "pass",
            "Pass",
            "token",
            "api_key",
            "şifre",
            "code",
            "session",
            "kiraz-2024!",
            "48213377",
            "4111111111111111",
            "a7Bc",
            "a81bc81ba01cd5cae1239c5a7fd3f0e2",
            "=",
            ":",
            "%3D",
            " => ",
            "--",
            "-",
            "_",
            "://",
            ":\\/\\/",
            "mysql",
            "s3",
            "app:",
            "@",
            "db",
            "https://",
            "http://a.test/",
            "hooks.slack.com/",
            "/",
            "/srv/a/b.php",
            ".php",
            ".php)",
            "(View: ",
            "C:\\",
            "x:/",
            "\\",
            "?",
            "&",
            "%26",
            "<",
            ">",
            "</",
            "<password>",
            "</password>",
            "<![CDATA[",
            "\"",
            "'",
            "\\\"",
            " ",
            "\n",
            ",",
            "[",
            "]",
            "(",
            ")",
            ":protected]",
            "Bearer ",
            "Authorization",
            "base64:",
            "<SECRET>",
            "ş",
        ];
        let maskeleyiciler = [
            Masker::default(),
            Masker {
                safe: true,
                ..Masker::default()
            },
            Masker {
                hidden_values: true,
                ..Masker::default()
            },
            Masker {
                detect: Detect {
                    codes: true,
                    context: true,
                },
                custom: [r"HER=\S+", "AD=pass|token"]
                    .map(|kural| CustomMask::parse(kural).unwrap())
                    .into(),
                ..Masker::default()
            },
        ];
        let mut degerliler = 0;
        let mut bak = |mesaj: &str| {
            let var = !secrets::named_values(mesaj).is_empty();
            degerliler += usize::from(var);
            for maskeleyici in &maskeleyiciler {
                let (maskeli, adli) = maskeleyici.mask_noting(mesaj);
                assert!(adli || !var, "{mesaj:?} → {maskeli:?}, {maskeleyici:?}");
            }
        };
        let mut rastgele = Random(20_270_102);
        for tur in (0..KINDS.len()).cycle().take(40 * KINDS.len()) {
            let deger = secret(&mut rastgele, tur);
            let kayit = named(&mut rastgele, &deger, [2, 3].contains(&tur));
            let (Entry::Text(_, metin) | Entry::Json(metin)) = &kayit;
            bak(metin);
            let (url, kacisli) = (percent(&deger), json(&deger));
            for ad in ["password", "DB_PASS", "pass", "api_token", "client_secret"] {
                for metin in [
                    format!("GET https://api.ornek.com/v1?a=1&{ad}={url}&b=2 yanıtladı"),
                    format!("https://api.ornek.com/{ad}:{deger} yanıtladı"),
                    format!("https://api.ornek.com/{ad} = {deger}"),
                    format!("{ad}=https://api.ornek.com/{deger}"),
                    format!("https://app:{url}@api.ornek.com/a yanıtladı"),
                    format!("x://app:{url}@db açılmadı"),
                    format!("s3:\\/\\/app:{kacisli}@kova açılmadı"),
                    format!("/srv/{ad}={url}/a.php yok"),
                    format!("/srv/a-{ad}={deger}/b/c.php yok"),
                    format!("{ad}=/srv/{deger}/a.php yok"),
                    format!("C:\\a\\{ad}={deger}\\b yok"),
                    format!("(View: C:\\a b\\{ad}={deger} c\\d.php)"),
                    format!("mail {ad}={deger}@ornek.com reddedildi"),
                    format!("artisan--{ad} {deger} --sessiz"),
                    format!("artisan --{ad} {deger} --sessiz"),
                    format!("<SECRET>{ad}={deger}"),
                    format!("<a:{ad}>{deger}</a:{ad}>"),
                    format!("{}{ad}={deger}", "x ".repeat(DAMAGED_LIMIT / 2 - 7)),
                ] {
                    // Son kelimesi güvenli raporda okunmaz
                    let kesik = metin.len() > DAMAGED_LIMIT;
                    bak(if kesik {
                        &metin[..DAMAGED_LIMIT]
                    } else {
                        &metin
                    });
                }
            }
        }
        for _ in 0..40_000 {
            let sayi = 1 + rastgele.below(9);
            let metin: String = (0..sayi)
                .map(|_| PARCALAR[rastgele.below(PARCALAR.len())])
                .collect();
            bak(&metin);
        }
        assert!(degerliler > 10_000, "{degerliler}");
    }

    /// Neredeyse her log yalnızca bunlardan oluşur: maskelemeden sonra bir kez daha okunmazlar.
    #[test]
    fn olagan_mesajlar_ikinci_kez_okunmaz() {
        for mesaj in [
            "Kullanıcı 381 giriş yaptı",
            "sshd: Failed password for invalid user u5 from 10.1.2.3 port 4711 ssh2",
            "sshd: Connection closed by authenticating user root 10.1.2.3 port 4711 [preauth]",
            "systemd: Started session-418.scope - Session 418 of User deploy.",
            "CRON: (root) CMD (cd /srv/magaza && php artisan schedule:run >> /dev/null 2>&1)",
            "kernel: [418.004711] [UFW BLOCK] IN=eth0 OUT= SRC=10.1.2.3 DST=10.0.0.1 LEN=40 DPT=22",
            "NetworkManager: <info>  [1798500418.0047] dhcp4 (eth0): new lease, address=10.1.2.3",
            "postfix/smtpd: connect from mail5.example.com[10.1.2.3]",
            "SQLSTATE[HY000] [1045] Access denied for user 'root'@'localhost'",
            "Undefined array key \"token\"",
            "GET /urunler/15?sayfa=2 500",
        ] {
            for safe in [false, true] {
                let maskeleyici = Masker {
                    safe,
                    ..Masker::default()
                };
                assert!(!maskeleyici.mask_noting(mesaj).1, "{mesaj}");
            }
        }
    }

    #[test]
    fn kelimeler_ve_program_parcalari_ogrenilmez() {
        for metin in [
            "",
            "password=secret",
            "password=kirazbahcesi",
            "password=kiraz",
            "password=********",
            "password=12345",
            "password=production-v2",
            "password=newPasswordField1",
            "password=password123",
            "password=ADMIN_2024",
            r#"{"password":"The password is too short 8"}"#,
            r#"{"password":["The password must be 8 characters."]}"#,
            r#"{"password":null,"token":true}"#,
            "password=$yeniParola2",
            "password=Hash::make($parola2)",
            "password=bcrypt($kiraz2)",
            "password=$this->kirazParola2",
            r"password=App\Kurallar\Kiraz2",
            "password=/run/secrets/kiraz_2",
            "password=./kiraz/bahce-7.txt",
            "password=https://kiraz.ornek.com/a7",
            // Anahtarda rakam aranır
            "api_token=kiraz-bahcesi",
            // Her seferinde yeni ve rastgeledir
            "session_id=Zq8xVv0c3G",
            "otp=48151623",
            // Biçiminden her yerde tanınır
            "api_token=ghp_Zq8xVv0c3Gk8bT7yR1nL5sW4hJ6dQeXuYfAo",
            "kiraz-2024 reddedildi",
            "Hash::make(kiraz7)",
        ] {
            assert_eq!(ogren(metin), [""; 0], "{metin}");
        }
        let uzun = format!("password={}", "kiraz-7".repeat(40));
        assert_eq!(ogren(&uzun), [""; 0]);
    }

    /// Örnek listelerindeki sıradan satırlardan bir şey öğrenilmez, gizlilerinden de yalnızca
    /// işaretli değerler.
    #[test]
    fn listelerden_yalnizca_gizli_degerler_ogrenilir() {
        for liste in LISTELER {
            let (mut siradan, mut ogrenilenler) = (0, 0);
            for satir in liste.lines() {
                if let Some(satir) = satir.strip_prefix("+ ") {
                    let gizliler = satir.split('⟦').skip(1);
                    let gizliler: Vec<&str> = gizliler
                        .map(|parca| parca.split('⟧').next().unwrap())
                        .collect();
                    for deger in ogren(&satir.replace(['⟦', '⟧'], "")) {
                        assert!(gizliler.contains(&&*deger), "{deger}: {satir}");
                        ogrenilenler += 1;
                    }
                } else if let Some(satir) = satir.strip_prefix("- ") {
                    assert_eq!(ogren(satir), [""; 0], "{satir}");
                    siradan += 1;
                }
            }
            assert!(
                siradan > 60 && ogrenilenler > 20,
                "{siradan} {ogrenilenler}"
            );
        }
    }

    /// Listelerdeki bütün değerler öğrenilmişken sıradan metinlerin hiçbirinde bir şey gizlenmez.
    #[test]
    fn siradan_metinler_degismez() {
        let gizli = |satir: &&str| satir.starts_with("+ ");
        let temiz = |liste: &str| liste.replace(['⟦', '⟧'], "");
        let listeler = LISTELER.map(temiz);
        let gizliler: Vec<&str> = listeler
            .iter()
            .flat_map(|m| m.lines())
            .filter(gizli)
            .collect();
        let ogrenilen = ogrenilen(&gizliler);
        let gizleyici = ogrenilen.gizleyici(&Masker::default()).unwrap();
        assert!(ogrenilen.degerleri().len() > 30);
        let mut sayi = 0;
        for metin in [
            include_str!("../ornekler/laravel.log"),
            include_str!("../ornekler/karisik.log"),
            include_str!("../README.md"),
            include_str!("../README.tr.md"),
            include_str!("../CHANGELOG.md"),
            include_str!("../docs/nasil-calisir.md"),
            include_str!("../docs/sinirlamalar.md"),
            include_str!("../tests/data/accuracy.txt"),
            LISTELER[0],
            LISTELER[1],
        ] {
            for satir in metin.lines().filter(|satir| !gizli(satir)) {
                assert_eq!(gizleyici.maskeliyi_gizle(satir, Ornekte::default()), satir);
                assert_eq!(gizleyici.gizle(satir), satir);
                sayi += 1;
            }
        }
        assert!(sayi > 3000, "{sayi}");
    }

    #[test]
    fn deger_her_yazilisiyla_gizlenir() {
        let gizleyici = gizleyici(&[
            "password=kiraz-2024.",
            "GET /a?password=ka%40raz%2F7",
            r#"{\"password\":\"b\\\/7zambak\"}"#,
            "APP_KEY=base64:mZ2+q/9xVv0c3Gk=",
        ]);
        for (metin, beklenen) in [
            ("giden kiraz-2024, sonra", "giden <SECRET>, sonra"),
            ("a=ka@raz/7&b=ka%40raz%2F7", "a=<SECRET>&b=<SECRET>"),
            (r#"{"a":"ka@raz\/7"}"#, r#"{"a":"<SECRET>"}"#),
            ("giden b/7zambak", "giden <SECRET>"),
            ("mZ2+q/9xVv0c3Gk=", "<SECRET>"),
            ("kiraz-2025 ve kiraz", "kiraz-2025 ve kiraz"),
        ] {
            assert_eq!(gizleyici.gizle(metin), beklenen);
        }
    }

    /// Kalıpta değerin bir parçası yer tutucudur. Geriye ayırt edici bir şey kalmadıysa yalnızca örneğinde
    /// değer geçen satırda gizlenir: `admin-<NUM>!` başka bir şey de olabilir.
    #[test]
    fn maskelenmis_deger_gizlenir() {
        let gizleyici = gizleyici(&["password=kiraz-2024", "password=x7Kq-admin-55!"]);
        let yok = Ornekte::default();
        let (ornek, var) = gizleyici.ornegi_gizle("giden x7Kq-admin-55!");
        assert_eq!(ornek, "giden <SECRET>");
        for (metin, ornekte, beklenen) in [
            ("giden kiraz-<NUM> ile", yok, "giden <SECRET> ile"),
            ("giden kirazlar-<NUM>", yok, "giden kirazlar-<NUM>"),
            ("giden x7Kq-admin-<NUM>!", var, "giden <SECRET>"),
        ] {
            assert_eq!(gizleyici.maskeliyi_gizle(metin, ornekte), beklenen);
        }
        let gizleyici = self::gizleyici(&["password=!kvz-20241024"]);
        let var = gizleyici.ornegi_gizle("giden !kvz-20241024").1;
        assert_eq!(
            gizleyici.maskeliyi_gizle("no !kvz-<NUM>", yok),
            "no !kvz-<NUM>"
        );
        assert_eq!(
            gizleyici.maskeliyi_gizle("no !kvz-<NUM>", var),
            "no <SECRET>"
        );
    }

    /// Mesaj sınırda kesildiyse sonunda değerin yalnızca başı kalmış olabilir.
    #[test]
    fn kesik_mesajin_sonundaki_bas_gizlenir() {
        let gizleyici = gizleyici(&["password=kiraz-Bahcesi.48"]);
        for (sinir, son, beklenen) in [
            (MESSAGE_LIMIT, "giden kiraz-Bah", "giden <SECRET>"),
            (MESSAGE_LIMIT - 2, "giden kiraz-Bahç", "giden kiraz-Bahç"),
            (MESSAGE_LIMIT - 3, "giden kiraz-Bah", "giden <SECRET>"),
            (DAMAGED_LIMIT, "giden kira", "giden <SECRET>"),
            (DAMAGED_LIMIT, "giden kir", "giden kir"),
            (DAMAGED_LIMIT - 4, "giden kiraz-Bah", "giden kiraz-Bah"),
        ] {
            let dolgu = "a ".repeat(MESSAGE_LIMIT);
            let metin = dolgu[..sinir - son.len()].to_owned() + son;
            let (ornek, ornekte) = gizleyici.ornegi_gizle(&metin);
            assert!(ornek.ends_with(beklenen), "{sinir} {son}");
            let kalip = gizleyici.maskeliyi_gizle(son, ornekte);
            assert_eq!(kalip, beklenen, "{sinir}");
        }
    }

    /// Sınır dolunca yeni değer alınmaz; log nasıl bölünürse bölünsün aynıları saklanır.
    #[test]
    fn sinir_dolunca_durur_ve_bolme_sonucu_degistirmez() {
        let boy = |no: usize| 10 + 37 * no % 90;
        let satirlar: Vec<String> = (0..900)
            .map(|no| {
                let ad = ["password", "api_token"][no % 2];
                format!("{ad}=kvz{:0>1$}", no * 31, boy(no))
            })
            .collect();
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        for sayi in [20, 900] {
            let satirlar = &satirlar[..sayi];
            let hepsi = ogrenilen(satirlar);
            assert_eq!(hepsi.doldu(), sayi == 900);
            for liste in [&hepsi.parolalar, &hepsi.anahtarlar] {
                let agirlik: usize = liste.degerler.iter().map(|deger| agirligi(deger)).sum();
                assert_eq!(agirlik, liste.agirlik);
                assert!(liste.degerler.len() <= EN_COK_DEGER && agirlik <= EN_COK_AGIRLIK);
            }
            for parca in [1, 7, 90, 333, 800, 900] {
                let mut birlesen = Ogrenilen::default();
                for parca in satirlar.chunks(parca) {
                    birlesen.kat(&ogrenilen(parca));
                }
                assert_eq!(birlesen.degerleri(), hepsi.degerleri(), "{sayi} {parca}");
                assert_eq!(birlesen.doldu(), hepsi.doldu());
            }
            let uyari = hepsi.gizleyici(&Masker::default()).unwrap().uyari();
            assert_eq!(uyari.is_some(), sayi == 900);
            assert!(uyari.is_none_or(|uyari| !uyari.contains("kvz")));
        }
    }

    /// Listeler, ifadeyi en çok büyüten değerlerle dolu: hepsi işaretten, kaçışlı yazılmış.
    #[test]
    fn dolu_listelerin_ifadesi_kurulur() {
        let isaretler: Vec<char> = "!#$%&*+-/:;=?@^_|~ç".chars().collect();
        let deger = |no: usize| -> String {
            let isaret = |sira: usize| isaretler[(no / 19_usize.pow(sira as u32 % 3) + sira) % 19];
            let isaretler: String = (0..11).map(isaret).collect();
            format!("{isaretler}\\/kv{no}zq7")
        };
        let mut ogrenilen = Ogrenilen::default();
        for no in 0..EN_COK_DEGER + 1 {
            ogrenilen.metinden(&format!(r#"{{"password":"{}"}}"#, deger(no)));
            ogrenilen.metinden(&format!(r#"{{"api_token":"{}"}}"#, deger(no + 1000)));
        }
        assert!(ogrenilen.doldu());
        let degerler = ogrenilen.degerleri();
        // Bellekleri sınırlı kalsın diye harflerden oluşanlardan az
        assert!((100..250).contains(&degerler.len()), "{}", degerler.len());
        let gizleyici = ogrenilen.gizleyici(&Masker::default()).unwrap();
        for deger in degerler {
            let metin = format!("giden {} bitti", deger.replace("\\/", "/"));
            assert_eq!(gizleyici.gizle(&metin), "giden <SECRET> bitti", "{deger}");
        }
    }

    #[test]
    fn degerler_debug_ciktisinda_yazmaz() {
        let ogrenilen = ogrenilen(&["password=kiraz-2024 api_token=Zq8xVv0c3G"]);
        let gizleyici = ogrenilen.gizleyici(&Masker::default());
        let metin = format!("{ogrenilen:?} {gizleyici:?}");
        assert!(
            !metin.contains("kiraz") && !metin.contains("Zq8"),
            "{metin}"
        );
    }
}
