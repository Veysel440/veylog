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

/// Bir türden saklanan en çok değer ve toplam boyları, bayt olarak.
const EN_COK_DEGER: usize = 300;
const EN_COK_BAYT: usize = 8 << 10;

/// Bundan uzun bir değer bir anahtar ya da bir belgedir; adsız geçtiğinde de biçiminden tanınır.
const EN_UZUN: usize = 256;

/// Bir değerin bilinen kelimelerinden ve kısa sayılarından geri kalan en az harf ve rakam:
/// `production-v2` bir parola değildir.
const EN_AZ_BILINMEYEN: usize = 4;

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
    bayt: usize,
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
        if self.degerler.len() == EN_COK_DEGER || self.bayt + deger.len() > EN_COK_BAYT {
            self.doldu = true;
            return false;
        }
        self.bayt += deger.len();
        self.degerler.push(deger.into());
        true
    }
}

impl Ogrenilen {
    /// Metinde adıyla geçen değerleri öğrenir.
    #[inline]
    pub fn metinden(&mut self, metin: &str) {
        for (deger, tur) in secrets::named_values(metin) {
            self.al(deger, tur);
        }
    }

    /// Bir kaydın mesajı dışında kalanından: bağlamından, JSON satırında öteki alanlarından.
    #[inline]
    pub fn baglamdan(&mut self, kayit: &Kayit<'_>) {
        self.metinden(kayit.gizli_aranacak());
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
    let bilinmeyen = |deger: &str| -> usize {
        (gizli::parcalari(deger).flat_map(deve_parcalari))
            .filter(|parca| {
                let kisa_sayi = parca.len() < 5 && parca.bytes().all(|b| b.is_ascii_digit());
                !kisa_sayi && !gizli::bilinen_kelime(parca)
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
        // Biçiminden zaten her yerde tanınıyor: yer tutmasın
        && secrets::mask(deger, Target::Pattern).as_deref() != Some(secrets::PLACEHOLDER)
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

/// Aranacak yazılışlar: değerin kendisi, JSON'un ve URL'nin kodlaması çözülmüş halleri ve
/// cümlenin noktalamasından ayrılmış halleri (`password=kiraz-2024.`). Kodlanmış geçtiği yerleri de
/// bulmak ifadenin işidir (`gizli::deseni`).
fn yazilislari(deger: &str) -> Vec<String> {
    let mut hepsi = vec![deger.to_owned()];
    hepsi.extend(deger.contains('\\').then(|| metni_coz(deger).into_owned()));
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
            let gorunen = yer_tutucusuz(&bicim);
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
            // Kesik metin sınırdan, son harfi sığmadıysa, birkaç bayt kısadır
            kesik: [MESSAGE_LIMIT, DAMAGED_LIMIT]
                .iter()
                .any(|&sinir| (sinir - 3..=sinir).contains(&metin.len())),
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

/// Metin, yer tutucuları (`<NUM>`) olmadan.
fn yer_tutucusuz(metin: &str) -> String {
    let mut geri = metin;
    let mut kalan = String::new();
    while let Some((once, sonra)) = geri.split_once('<') {
        kalan.push_str(once);
        geri = match sonra.split_once('>') {
            Some((ad, sonra)) if !ad.is_empty() && ad.bytes().all(|b| b.is_ascii_uppercase()) => {
                kalan.push(' ');
                sonra
            }
            _ => sonra,
        };
    }
    kalan + geri
}

#[cfg(test)]
mod gecici {
    use super::*;
    fn ogren(metin: &str) -> Vec<String> {
        secrets::named_values(metin)
            .into_iter()
            .filter(|(d, t)| ogrenilir_mi(d, *t))
            .map(|(d, _)| d.to_owned())
            .collect()
    }
    #[test]
    #[ignore]
    fn prob() {
        let liste = std::env::var("PROB").unwrap();
        let (mut art, mut gorulen, mut ogrenilen) = (0, 0, 0);
        for satir in std::fs::read_to_string(&liste).unwrap().lines() {
            if std::env::var("HAM").is_ok() {
                println!(
                    "HAM {:?} {:?}",
                    secrets::named_values(satir),
                    secrets::named_values(satir)
                        .iter()
                        .map(|(d, t)| (
                            secrets::opaque(d),
                            gizli::alinir_mi(d, *t),
                            kod_mu(d),
                            secrets::mask(d, Target::Pattern)
                        ))
                        .collect::<Vec<_>>()
                );
            }
            if let Some(m) = satir.strip_prefix("+ ") {
                let temiz = m.replace(['⟦', '⟧'], "");
                let gizliler: Vec<&str> = m
                    .split('⟦')
                    .skip(1)
                    .map(|p| p.split('⟧').next().unwrap())
                    .collect();
                let o = ogren(&temiz);
                let adli = secrets::named_values(&temiz);
                for g in &gizliler {
                    gorulen += 1;
                    if o.iter().any(|d| d == g) {
                        ogrenilen += 1
                    } else if adli.iter().any(|(d, _)| d == g) {
                        println!("secilmedi  {g}")
                    } else if !adli.is_empty() {
                        println!("farkli     {g} <> {adli:?}")
                    }
                }
                for d in &o {
                    if !gizliler.contains(&d.as_str()) {
                        println!("FAZLA      {d}   | {temiz}")
                    }
                }
            } else if let Some(m) = satir.strip_prefix("- ").or(satir.strip_prefix("? ")) {
                art += 1;
                for d in ogren(m) {
                    println!("YANLIS     {d}   | {m}")
                }
            } else if !satir.starts_with('#') {
                for d in ogren(satir) {
                    println!(
                        "LOG        {d}   | {}",
                        satir.chars().take(150).collect::<String>()
                    )
                }
            }
        }
        println!("siradan satir {art}; gizli {gorulen}, ogrenilen {ogrenilen}");
    }
}
