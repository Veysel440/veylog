//! Uygulamanın kendi gizli değerleri (`--gizli-dosya .env`): dosyadaki parolalar, anahtarlar ve
//! jetonlar logda nerede geçerse geçsin `<SECRET>` olur.
//!
//! ```text
//! DB_PASSWORD="kedi-Mavi!7"                        (.env)
//! giriş başarısız: kedi-Mavi!7                  →  giriş başarısız: <SECRET>
//! {"istek":"\/kur?p=kedi-Mavi%217"}             →  {"istek":"\/kur?p=<SECRET>"}
//! ```
//!
//! `secrets.rs` gizli bir değeri biçiminden ya da önündeki addan tanır; serbest metindeki bir
//! parolanın ikisi de yoktur. Burada tersine değerler bilinir, aranır.
//!
//! **Nerede.** Her satır, kaydı toplayan koda girer girmez (`KayitToplayici::satir`): kalıplar,
//! örnekler, bağlam, yığın izi, hafıza ve yeniden okunan kayıtlar satırı oradan alır. Kesilen uzun
//! bir mesajın sonunda değerin yarısı kalmaz, çünkü değer kesilmeden önce gizlenmiştir.
//!
//! **Hangi yazılışları.** Yazıldığı gibi, URL'de kodlanmış (`%21`; iki kez kodlanmışı da `%2521`) ve
//! JSON'da ya da PHP dizgesinde kaçışlı (`\/`, `\"`, `\u00e7`; iç içe JSON'daki `\\\"` de). Harf ve
//! rakamları bu kodlamalar değiştirmez. Her değer bunların hepsine uyan bir düzenli ifade olur;
//! hepsi tek ifadede, uzunlar önce, satır bir kez taranır.
//!
//! **Hangi değerler.** Adı gizli olanlar: adlara `secrets.rs` karar verir, `.env`'de `_KEY` ile bitenler
//! de sayılır. Ayrıca adına bakılmadan bir adresteki parola (`DATABASE_URL`) ve değerin içinde programın
//! zaten tanıdığı parçalar. Kısa ve sıradan değerler alınmaz (`alinir_mi`): `root` ya da `local`
//! gizlense rapor okunmaz olurdu. Alınmayanların adı yazılır.
//!
//! Değerler yalnızca bellektedir; hiçbir hata mesajı, `Debug` çıktısı ya da hafıza dosyası onları
//! taşımaz.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use regex::{Regex, RegexBuilder};

use crate::drain::WILDCARD_DISPLAY;
use crate::lang::{self, Lang};
use crate::mask::safe;
use crate::mask::secrets::{self, Setting};

/// Bundan büyük bir dosya `.env` değildir: okunmaz.
const EN_BUYUK_DOSYA: u64 = 64 * 1024;

/// Alınan en kısa değer, karakter olarak. Rastgele 6 onaltılık basamak bir milyon özetin (40
/// basamak) içinde iki kez şans eseri çıkar, 8 basamak yüzde bir olasılıkla.
const EN_KISA: usize = 8;

/// Bir değerin farklı karakterlerinin en azı: `--------` ve `xxxxxxxx` gizli değildir.
const EN_AZ_FARKLI: usize = 4;

/// Bilinen kelimelerden oluşan bir değerin gizli sayılması için gereken kelime sayısı. Üç kelime
/// (`connection refused`, `your-secret-key`) bir logda kendiliğinden geçer; dört kelimelik bir parola cümlesi geçmez.
const CUMLE: usize = 4;

/// Bir programın ürettiği değer harflerden ibaretse en az bu kadar uzundur: `magaza_session` bir
/// çerezin adıdır.
const RASTGELE_HARFLER: usize = 16;

/// `${AD}` yerlerine konan metnin toplam boyu en çok bu kadardır: birkaç satır birbirini katlayarak
/// belleği doldurmasın. Aşılınca başvuru yazıldığı gibi kalır.
const ACILIM_SINIRI: usize = 1 << 20;

/// Derlenen ifadenin en büyük boyu. Olağan bir `.env` buna yaklaşmaz; aşan dosya reddedilir.
const IFADE_SINIRI: usize = 256 << 20;

/// Adları yazılan en çok alınmayan değer.
const EN_COK_AD: usize = 5;

/// `.env` dosyalarında ve geliştirme ortamlarında sıradan olan, `safe`in listesinde olmayan
/// kelimeler.
const SIRADAN: &str = "\
    admin administrator apache change changeme default demo dev developer development docker dummy \
    dynamodb elasticsearch example forge here homestead insert laravel localhost mailhog mailpit \
    mailtrap mariadb meilisearch memcached mongodb my nginx placeholder postgresql pusher rabbitmq \
    replace reverb sail sample sqlsrv superuser symfony testing typesense vagrant valet wordpress";

/// Aranan gizli değerler.
#[derive(Clone)]
pub struct GizliDegerler(Regex);

/// İfade değerlerin kendisidir: yazılmaz.
impl fmt::Debug for GizliDegerler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GizliDegerler(..)")
    }
}

/// `.env` dosyalarından okunanlar.
#[derive(Debug, Default)]
pub struct Okunan {
    /// Hiçbir değer alınmadıysa None.
    pub degerler: Option<GizliDegerler>,
    /// Değeri (ya da içindeki parola) alınan ayarların sayısı.
    alinan: usize,
    /// Gizli bir değeri olabilecek ama alınmayan ayarların adları.
    alinmayan: Vec<String>,
}

/// Dosya kullanılamadı. Dosyanın içeriği hiçbirinde yoktur.
#[derive(Debug)]
pub enum GizliHatasi {
    Okuma(io::Error),
    CokBuyuk,
    Utf8Degil,
    /// Bu satırda açılan tırnak kapanmıyor: nereye kadar gizli olduğu bilinemez.
    TirnakKapanmiyor(usize),
    /// Değerler aranamayacak kadar uzun ya da çok.
    CokDeger,
}

impl fmt::Display for GizliHatasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let boy = EN_BUYUK_DOSYA / 1024;
        match (self, lang::current()) {
            (GizliHatasi::Okuma(hata), dil) if hata.kind() == io::ErrorKind::IsADirectory => f
                .write_str(match dil {
                    Lang::Tr => "bu bir klasör; bir .env dosyası verin",
                    Lang::En => "this is a directory; give a .env file",
                }),
            (GizliHatasi::Okuma(hata), Lang::Tr) => write!(f, "okunamadı: {hata}"),
            (GizliHatasi::Okuma(hata), Lang::En) => write!(f, "cannot be read: {hata}"),
            (GizliHatasi::CokBuyuk, Lang::Tr) => {
                write!(f, "bir .env dosyası değil: {boy} KB'tan büyük")
            }
            (GizliHatasi::CokBuyuk, Lang::En) => {
                write!(f, "not a .env file: larger than {boy} KB")
            }
            (GizliHatasi::Utf8Degil, Lang::Tr) => {
                f.write_str("bir .env dosyası değil: UTF-8 değil")
            }
            (GizliHatasi::Utf8Degil, Lang::En) => f.write_str("not a .env file: it is not UTF-8"),
            (GizliHatasi::TirnakKapanmiyor(satir), Lang::Tr) => {
                write!(f, "{satir}. satırda açılan tırnak kapanmıyor")
            }
            (GizliHatasi::TirnakKapanmiyor(satir), Lang::En) => {
                write!(f, "the quote that opens on line {satir} is never closed")
            }
            (GizliHatasi::CokDeger, Lang::Tr) => {
                f.write_str("içindeki gizli değerler aranamayacak kadar çok ya da uzun")
            }
            (GizliHatasi::CokDeger, Lang::En) => {
                f.write_str("its secret values are too many or too long to look for")
            }
        }
    }
}

impl std::error::Error for GizliHatasi {}

/// Verilen dosyaların hepsindeki değerler; hata, hangi dosyada olduğuyla döner.
pub fn oku<Y: AsRef<Path>>(dosyalar: &[Y]) -> Result<Okunan, (&Y, GizliHatasi)> {
    let mut secilen = Secilen::default();
    for dosya in dosyalar {
        let metin = dosyayi_oku(dosya.as_ref()).map_err(|hata| (dosya, hata))?;
        secilen.ekle(&metin).map_err(|hata| (dosya, hata))?;
    }
    let Some(son) = dosyalar.last() else {
        return Ok(Okunan::default());
    };
    secilen.bitir().map_err(|hata| (son, hata))
}

fn dosyayi_oku(yol: &Path) -> Result<String, GizliHatasi> {
    // Windows bir klasörü açmaya çalışınca "erişim engellendi" der
    if yol.is_dir() {
        return Err(GizliHatasi::Okuma(io::ErrorKind::IsADirectory.into()));
    }
    let mut baytlar = Vec::new();
    File::open(yol)
        .and_then(|dosya| dosya.take(EN_BUYUK_DOSYA + 1).read_to_end(&mut baytlar))
        .map_err(GizliHatasi::Okuma)?;
    if baytlar.len() as u64 > EN_BUYUK_DOSYA {
        return Err(GizliHatasi::CokBuyuk);
    }
    String::from_utf8(baytlar).map_err(|_| GizliHatasi::Utf8Degil)
}

impl Okunan {
    /// Kaç değerin alındığını söyleyen satır. Değer yazılmaz. `yol`: dosyanın gösterilecek yolu.
    pub fn notu(&self, yol: &str) -> String {
        let adlar: Vec<&str> = (self.alinmayan.iter())
            .filter(|ad| yazilabilir_ad(ad))
            .take(EN_COK_AD)
            .map(String::as_str)
            .collect();
        let alinmayan = self.alinmayan.len();
        let adlar = match adlar.len() {
            0 => String::new(),
            yazilan if yazilan < alinmayan => format!(": {}…", adlar.join(", ")),
            _ => format!(": {}", adlar.join(", ")),
        };
        let alinan = self.alinan;
        match lang::current() {
            Lang::Tr => {
                let alinmayan = match alinmayan {
                    0 => String::new(),
                    _ => format!(" {alinmayan} ayarın değeri alınmadı, kısa ya da sıradan{adlar}."),
                };
                match alinan {
                    0 => format!(
                        "Uyarı: {yol} içinden hiçbir değer alınmadı, rapor bu dosyaya göre gizlenmedi.{alinmayan}"
                    ),
                    _ => format!(
                        "Not: {yol} içindeki {alinan} ayarın gizli değeri logda geçtiği her yerde gizleniyor.{alinmayan}"
                    ),
                }
            }
            Lang::En => {
                let alinmayan = match alinmayan {
                    0 => String::new(),
                    1 => format!(
                        " The value of 1 setting was not taken, it is short or ordinary{adlar}."
                    ),
                    _ => format!(
                        " The values of {alinmayan} settings were not taken, they are short or ordinary{adlar}."
                    ),
                };
                match alinan {
                    0 => format!(
                        "Warning: no value was taken from {yol}, so nothing is hidden because of it.{alinmayan}"
                    ),
                    _ => format!(
                        "Note: the secret values of {} in {yol} are hidden wherever they are in the log.{alinmayan}",
                        lang::counted(alinan, "", "setting", "settings")
                    ),
                }
            }
        }
    }
}

/// Bir ayarın adı mı? Tırnaksız yazılmış çok satırlı bir anahtarın parçası `=` ile bitiyorsa ad gibi
/// okunur; öyle bir parça yazılmaz.
fn yazilabilir_ad(ad: &str) -> bool {
    ad.len() <= 64
        && ad
            .bytes()
            .all(|bayt| bayt.is_ascii_uppercase() || bayt.is_ascii_digit() || bayt == b'_')
}

/// Dosyalardan seçilen değerler.
#[derive(Default)]
struct Secilen {
    degerler: Vec<String>,
    alinan: usize,
    alinmayan: Vec<String>,
}

impl Secilen {
    fn ekle(&mut self, metin: &str) -> Result<(), GizliHatasi> {
        for ayar in ayristir(metin)? {
            self.ayar(ayar);
        }
        Ok(())
    }

    fn ayar(&mut self, ayar: Ayar) {
        let Ayar { ad, deger, yazilan } = ayar;
        let onceki = self.degerler.len();
        let tur = ayar_turu(&ad);
        if let Some(tur) = tur {
            self.degerler.extend(alinanlar(&deger, tur));
        }
        // Adı gizli olmayan bir ayarın içindekiler: adresteki parola
        let icindekiler = secrets::inside(&deger);
        for parca in &icindekiler {
            // Adreste kodlanmış bir parola uygulamaya çözülmüş gelir, logda ikisi de geçebilir
            let cozulmus = yuzde_coz(parca).filter(|cozulmus| cozulmus != parca);
            for parca in cozulmus.iter().map(String::as_str).chain([*parca]) {
                self.degerler.extend(alinanlar(parca, Setting::Chosen));
            }
        }
        let alindi = self.degerler.len() > onceki;
        if alindi {
            self.alinan += 1;
            self.degerler
                .extend((yazilan.iter()).flat_map(|yazilan| alinanlar(yazilan, Setting::Chosen)));
        } else if (tur.is_some() && !degersiz(&deger)) || !icindekiler.is_empty() {
            self.alinmayan.push(ad);
        }
    }

    fn bitir(self) -> Result<Okunan, GizliHatasi> {
        Ok(Okunan {
            degerler: GizliDegerler::kur(self.degerler)?,
            alinan: self.alinan,
            alinmayan: self.alinmayan,
        })
    }
}

/// Adı gizli bir değerin adıysa türü. Sonundaki numaraya bakılmaz (`DB_PASSWORD_2`).
fn ayar_turu(ad: &str) -> Option<Setting> {
    let numarasiz = ad.trim_end_matches(|harf: char| harf.is_ascii_digit() || harf == '_');
    secrets::setting(ad)
        .or_else(|| secrets::setting(numarasiz))
        .or_else(|| {
            // Bir mesajda `key=` çoğu kez bir dizinin anahtarıdır; bir ayar dosyasında değildir
            let bitis = numarasiz.len().checked_sub("_KEY".len())?;
            let sonu = numarasiz.as_bytes().get(bitis..)?;
            sonu.eq_ignore_ascii_case(b"_KEY").then_some(Setting::Made)
        })
}

/// Laravel'in sabitleri (`Env::getOption`): gizlenecek bir şey yoktur, `SESSION_SECURE_COOKIE=true`
/// alınmayanlar arasında da sayılmaz.
fn degersiz(deger: &str) -> bool {
    let sade = (deger.strip_prefix('('))
        .and_then(|ici| ici.strip_suffix(')'))
        .unwrap_or(deger);
    ["", "null", "empty", "true", "false"]
        .iter()
        .any(|yok| sade.eq_ignore_ascii_case(yok))
}

/// Bir değerden aranacaklar; değer alınmıyorsa boş. Çok satırlı bir değerin (PEM anahtarı) satırları da
/// tek tek aranır: logda olduğu gibi yazılınca her biri ayrı bir satırdır. Bütünü de aranır: JSON'da
/// tek satırdır ve kısa son satırı ancak öyle gizlenir.
fn alinanlar(deger: &str, tur: Setting) -> Vec<String> {
    // Satır sonları `\n` diye yazılmış bir anahtar
    let yazili = deger.contains("-----BEGIN") && deger.contains("\\n");
    let bolunmus: Cow<'_, str> = if yazili {
        Cow::Owned(deger.replace("\\r", "").replace("\\n", "\n"))
    } else {
        Cow::Borrowed(deger)
    };
    if !bolunmus.contains('\n') {
        return match alinir_mi(deger, tur) {
            true => vec![deger.to_owned()],
            false => Vec::new(),
        };
    }
    let mut alinan: Vec<String> = (bolunmus.lines())
        .map(str::trim)
        // `-----BEGIN PRIVATE KEY-----` gizli değildir
        .filter(|satir| !satir.starts_with("-----") && alinir_mi(satir, tur))
        .map(str::to_owned)
        .collect();
    if !alinan.is_empty() {
        // İkisi yalnızca satır sonları `\n` diye yazılmışsa farklıdır
        alinan.extend([deger, &bolunmus].map(|butun| butun.trim().to_owned()));
    }
    alinan
}

/// Değer aranacak kadar uzun ve ayırt edici mi?
pub fn alinir_mi(deger: &str, tur: Setting) -> bool {
    let mut farkli: Vec<char> = deger.chars().collect();
    let uzunluk = farkli.len();
    farkli.sort_unstable();
    farkli.dedup();
    if uzunluk < EN_KISA || farkli.len() < EN_AZ_FARKLI || siradan(deger) {
        return false;
    }
    match tur {
        Setting::Chosen => true,
        // Bir adres ya da bir dosyanın yolu (`storage/oauth-private.key`) anahtarın kendisi değildir
        Setting::Made if deger.contains("://") || dosya_yolu(deger) => false,
        Setting::Made => {
            secrets::opaque(deger)
                || parcalari(deger).any(|parca| parca.chars().count() >= RASTGELE_HARFLER)
        }
    }
}

pub fn parcalari(deger: &str) -> impl Iterator<Item = &str> {
    deger
        .split(|harf: char| !harf.is_alphanumeric())
        .filter(|parca| !parca.is_empty())
}

/// Değer yalnızca bilinen kelimelerden ve kısa sayılardan mı oluşuyor: `local`, `not-found`,
/// `2026-10-24`, `127.0.0.1`? Bir tarih gizlense o günün bütün kayıtları okunamazdı.
fn siradan(deger: &str) -> bool {
    let mut kelime = 0;
    for parca in parcalari(deger) {
        if parca.len() < 5 && parca.bytes().all(|bayt| bayt.is_ascii_digit()) {
            continue;
        }
        if !bilinen_kelime(parca) {
            return false;
        }
        kelime += 1;
    }
    kelime < CUMLE
}

pub fn bilinen_kelime(kelime: &str) -> bool {
    let kucuk = kelime.to_lowercase();
    safe::is_listed(&kucuk) || SIRADAN.split_whitespace().any(|bilinen| bilinen == kucuk)
}

pub fn dosya_yolu(deger: &str) -> bool {
    deger
        .rsplit_once(['/', '\\'])
        .is_some_and(|(_, ad)| ad.contains('.'))
}

/// `p%40ss` → `p@ss`; kodlanmış bir parça yoksa ya da çözülünce UTF-8 değilse None.
pub fn yuzde_coz(metin: &str) -> Option<String> {
    let baytlar = metin.as_bytes();
    let mut cozulen = Vec::with_capacity(baytlar.len());
    let mut i = 0;
    while i < baytlar.len() {
        let basamak = |yer: usize| char::from(*baytlar.get(yer)?).to_digit(16);
        if baytlar[i] == b'%'
            && let (Some(ust), Some(alt)) = (basamak(i + 1), basamak(i + 2))
        {
            cozulen.push((16 * ust + alt) as u8);
            i += 3;
        } else {
            cozulen.push(baytlar[i]);
            i += 1;
        }
    }
    String::from_utf8(cozulen).ok()
}

/// Değerin bütün yazılışlarına uyan ifade.
fn deseni(deger: &str) -> String {
    let mut desen = String::with_capacity(2 * deger.len());
    for harf in deger.chars() {
        if harf.is_ascii_alphanumeric() {
            desen.push(harf);
        } else {
            harf_deseni(harf, &mut desen);
        }
    }
    desen
}

/// Kodlanabilen bir karakterin yazılışları: `/` için `/`, `\/`, `\u002f`, `%2F`, `%252F`.
fn harf_deseni(harf: char, desen: &mut String) {
    // Onaltılık basamaklar büyük harfle de yazılır
    let onalti = |desen: &mut String, basamaklar: String| {
        for basamak in basamaklar.chars() {
            match basamak {
                'a'..='f' => desen.extend(['[', basamak, basamak.to_ascii_uppercase(), ']']),
                _ => desen.push(basamak),
            }
        }
    };
    desen.push_str("(?:");
    match harf {
        // Kaçışlı yazılışı da ters bölüdür: kaç tane olursa olsun
        '\\' => desen.push_str(r"\\+"),
        // Önünde her JSON düzeyinde bir ters bölü daha olabilir
        _ => {
            desen.push_str(r"\\*");
            desen.push_str(&regex::escape(harf.encode_utf8(&mut [0; 4])));
        }
    }
    let kisa = match harf {
        '\n' => r"|(?:\\+r)?\\+n",
        '\r' => r"|\\+r",
        '\t' => r"|\\+t",
        ' ' => r"|\+",
        _ => "",
    };
    desen.push_str(kisa);
    desen.push('|');
    for birim in harf.encode_utf16(&mut [0; 2]) {
        desen.push_str(r"\\+u");
        onalti(desen, format!("{birim:04x}"));
    }
    desen.push('|');
    for bayt in harf.encode_utf8(&mut [0; 4]).bytes() {
        desen.push_str("%(?:25)*");
        onalti(desen, format!("{bayt:02x}"));
    }
    desen.push(')');
}

/// Bir kalıbın jokerlerinin arasındaki metinleri tek tek gizler; yerleri kayan jokerleri düzeltir.
pub fn kalibi_gizle(kalip: &mut String, jokerler: &mut [usize], gizle: impl Fn(&str) -> String) {
    let mut yeni = String::with_capacity(kalip.len());
    let mut son = 0;
    for joker in jokerler {
        yeni.push_str(&gizle(&kalip[son..*joker]));
        son = *joker + WILDCARD_DISPLAY.len();
        *joker = yeni.len();
        yeni.push_str(WILDCARD_DISPLAY);
    }
    yeni.push_str(&gizle(&kalip[son..]));
    *kalip = yeni;
}

impl GizliDegerler {
    /// Değerleri arayan ifade; değer yoksa None.
    pub fn kur(mut degerler: Vec<String>) -> Result<Option<GizliDegerler>, GizliHatasi> {
        if degerler.is_empty() {
            return Ok(None);
        }
        // Uzunlar önce: biri ötekini içeriyorsa uzunu bütün olarak gizlenir
        degerler.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        degerler.dedup();
        let desenler: Vec<String> = degerler.iter().map(|deger| deseni(deger)).collect();
        // Kütüphanenin hatası ifadeyi, yani değerleri yazar: atılır
        RegexBuilder::new(&desenler.join("|"))
            .size_limit(IFADE_SINIRI)
            .build()
            .map(|ifade| Some(GizliDegerler(ifade)))
            .map_err(|_| GizliHatasi::CokDeger)
    }

    /// Metin, değerlerin yerine `<SECRET>` ile. Hiçbiri yoksa kopyalanmaz.
    pub fn gizle<'m>(&self, metin: &'m str) -> Cow<'m, str> {
        let mut yeni = String::new();
        let mut son = 0;
        for bulunan in self.0.find_iter(metin) {
            // Önceki sayı bununla kesişmiş olabilir
            let (mut bas, mut bit) = (bulunan.start().max(son), bulunan.end());
            if bit <= son {
                continue;
            }
            if kacisin_ortasi(&metin[son..bas], bulunan.as_str()) {
                bas -= 1;
            }
            let mut tirnak = "";
            if bulunan.as_str().bytes().all(|bayt| bayt.is_ascii_digit()) {
                let sayi = sayinin_yeri(metin, bas..bit, son);
                (bas, bit) = (sayi.start, sayi.end);
                tirnak = json_tirnagi(metin, bas..bit);
            }
            yeni.push_str(&metin[son..bas]);
            for parca in [tirnak, secrets::PLACEHOLDER, tirnak] {
                yeni.push_str(parca);
            }
            son = bit;
        }
        match son {
            0 => Cow::Borrowed(metin),
            _ => Cow::Owned(yeni + &metin[son..]),
        }
    }
}

/// Değer bir kaçışın harfiyle mi başlıyor: `\n` ve `uri-1234` diye yazılmış bir satırda `nuri-1234`? Ters
/// bölü tek başına kalırsa JSON bozulur, kayıt okunamaz. `C:\kedi`deki bölü ise yolun parçasıdır.
fn kacisin_ortasi(oncesi: &str, deger: &str) -> bool {
    let bolu = oncesi.len() - oncesi.trim_end_matches('\\').len();
    bolu % 2 == 1 && deger.starts_with(['b', 'f', 'n', 'r', 't', 'u'])
}

/// Rakamlardan oluşan bir değerin içinde bulunduğu sayının tamamı, kesriyle: geri kalan rakamlar
/// hem anlamsızdır hem JSON'u bozar. `son`: buradan öncesi yazıldı.
fn sayinin_yeri(metin: &str, yer: std::ops::Range<usize>, son: usize) -> std::ops::Range<usize> {
    let baytlar = metin.as_bytes();
    let rakam = |i: usize| baytlar.get(i).is_some_and(u8::is_ascii_digit);
    let (mut bas, mut bit) = (yer.start, yer.end);
    while bas > son && (rakam(bas - 1) || baytlar[bas - 1] == b'.' && bas > 1 && rakam(bas - 2)) {
        bas -= 1;
    }
    while rakam(bit) || baytlar.get(bit) == Some(&b'.') && rakam(bit + 1) {
        bit += 1;
    }
    bas..bit
}

/// JSON'da tırnaksız yazılmış bir sayının (`"pin":48151623`) yerine konanın tırnağı: alanın adındaki gibi
/// kaçışlı. Başka bir yerdeyse boş.
fn json_tirnagi(metin: &str, yer: std::ops::Range<usize>) -> &str {
    let sonrasi = metin[yer.end..].trim_start();
    let oncesi = metin[..yer.start].trim_end();
    let Some(ad) = oncesi.strip_suffix(':').map(str::trim_end) else {
        return "";
    };
    if !ad.ends_with('"') || !sonrasi.starts_with([',', '}', ']']) {
        return "";
    }
    let adsiz = ad[..ad.len() - 1].trim_end_matches('\\');
    &ad[adsiz.len()..]
}

/// Öteki modüllerin testleri için: metni verilen bir `.env`in değerleri.
#[cfg(test)]
pub fn metinden(env: &str) -> GizliDegerler {
    let mut secilen = Secilen::default();
    secilen.ekle(env).expect("geçerli");
    let okunan = secilen.bitir().expect("aranabilir");
    okunan.degerler.expect("en az bir değer")
}

/// `.env` dosyasındaki bir ayar.
#[derive(PartialEq, Eq)]
struct Ayar {
    ad: String,
    deger: String,
    /// Tırnaksız bir değerde `#`den sonrası yorumdur (`gizli#1` → `gizli`), ama yazan büyük
    /// olasılıkla bunu bilmiyordu: bütünü, farklıysa.
    yazilan: Option<String>,
}

/// Dosyadaki ayarlar, Laravel'in okuduğu gibi (vlucas/phpdotenv 5): `export`, tırnaklar, kaçışlar,
/// yorumlar, çift tırnakta birden çok satır ve `${AD}`. `${AD}` yalnızca dosyada daha önce yazılmış bir
/// ayara bakar: ortam değişkenleri okunmaz. Kütüphanenin reddettiği bazı satırlar (tırnaksız `a b`) burada
/// okunur; kapanmayan bir tırnak ise burada da hatadır.
fn ayristir(metin: &str) -> Result<Vec<Ayar>, GizliHatasi> {
    let metin = metin.strip_prefix('\u{feff}').unwrap_or(metin);
    let metin = metin.replace("\r\n", "\n").replace('\r', "\n");
    let mut okuyan = Okuyan::default();
    let mut ayarlar: Vec<Ayar> = Vec::new();
    let (mut kalan, mut satir_no) = (&metin[..], 1);
    while !kalan.is_empty() {
        let satir = kalan.split('\n').next().unwrap_or_default();
        let mut uzunluk = satir.len();
        if let Some((ad, yazilan)) = ad_ve_deger(satir) {
            let kapanmiyor = || GizliHatasi::TirnakKapanmiyor(satir_no);
            let mut butunu = None;
            let deger = if yazilan.starts_with('"') {
                // Değer sonraki satırlara geçebilir
                let bas = satir.len() - yazilan.len() + 1;
                let (deger, bit) = okuyan.cift_tirnak(&kalan[bas..]).ok_or_else(kapanmiyor)?;
                let sonu = &kalan[bas + bit..];
                uzunluk = bas + bit + sonu.find('\n').unwrap_or(sonu.len());
                deger
            } else if let Some(ici) = yazilan.strip_prefix('\'') {
                ici.split_once('\'').ok_or_else(kapanmiyor)?.0.to_owned()
            } else {
                let yorumsuz = yazilan.split('#').next().unwrap_or_default();
                if !yorumsuz.is_empty() && yorumsuz.trim_end().len() == yorumsuz.len() {
                    let butun = yazilan.split(" #").next().unwrap_or_default().trim_end();
                    butunu = (butun != yorumsuz).then(|| butun.to_owned());
                }
                okuyan.ac(yorumsuz.trim_end())
            };
            okuyan.bilinen.insert(ad.to_owned(), deger.clone());
            ayarlar.push(Ayar {
                ad: ad.to_owned(),
                deger,
                yazilan: butunu,
            });
        }
        satir_no += 1 + kalan[..uzunluk].matches('\n').count();
        kalan = kalan.get(uzunluk + 1..).unwrap_or_default();
    }
    Ok(ayarlar)
}

/// `export DB_PASSWORD = "..."` → `DB_PASSWORD` ve `"..."`. Yorumda ve değeri olmayan satırda None.
fn ad_ve_deger(satir: &str) -> Option<(&str, &str)> {
    let (ad, deger) = satir.trim_start().split_once('=')?;
    if ad.starts_with('#') {
        return None;
    }
    let ad = match ad.strip_prefix("export") {
        Some(kalan) if kalan.starts_with(char::is_whitespace) => kalan,
        _ => ad,
    };
    let ad = ad.trim().trim_matches(['"', '\'']);
    (!ad.is_empty()).then_some((ad, deger.trim_start()))
}

/// Değerleri okurken gerekenler: şimdiye kadarki ayarlar ve `${AD}` yerlerine konan metnin boyu.
#[derive(Default)]
struct Okuyan {
    bilinen: HashMap<String, String>,
    acilan: usize,
}

impl Okuyan {
    /// Açılış tırnağından sonrası: değer ve kapanış tırnağından sonraki yer. Kapanmıyorsa None.
    fn cift_tirnak(&mut self, metin: &str) -> Option<(String, usize)> {
        let mut deger = String::new();
        let mut i = 0;
        loop {
            let harf = metin[i..].chars().next()?;
            i += harf.len_utf8();
            match harf {
                '"' => return Some((deger, i)),
                '\\' => {
                    let kacan = metin[i..].chars().next()?;
                    i += kacan.len_utf8();
                    match kacan {
                        '"' | '\\' | '$' => deger.push(kacan),
                        'n' => deger.push('\n'),
                        'r' => deger.push('\r'),
                        't' => deger.push('\t'),
                        'f' => deger.push('\u{c}'),
                        'v' => deger.push('\u{b}'),
                        // Kütüphane bunu reddeder; yazıldığı gibi kalır
                        _ => deger.extend(['\\', kacan]),
                    }
                }
                '$' => i += self.basvuru(&metin[i..], &mut deger),
                _ => deger.push(harf),
            }
        }
    }

    /// Tırnaksız bir değer, başvuruları açılmış olarak.
    fn ac(&mut self, metin: &str) -> String {
        let mut deger = String::new();
        let mut kalan = metin;
        while let Some((once, sonra)) = kalan.split_once('$') {
            deger.push_str(once);
            let uzunluk = self.basvuru(sonra, &mut deger);
            kalan = &sonra[uzunluk..];
        }
        deger + kalan
    }

    /// `$`den sonrası `{AD}` ise ve ayar biliniyorsa değerini ekler; yoksa `$` yazılıdır. Dönen:
    /// okunan bayt sayısı.
    fn basvuru(&mut self, sonra: &str, deger: &mut String) -> usize {
        if let Some((ad, _)) = sonra.strip_prefix('{').and_then(|ici| ici.split_once('}'))
            && let Some(bilinen) = self.bilinen.get(ad)
            && self.acilan + bilinen.len() <= ACILIM_SINIRI
        {
            self.acilan += bilinen.len();
            deger.push_str(bilinen);
            return ad.len() + 2;
        }
        deger.push('$');
        0
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use std::fmt::Write as _;

    fn ayarlar(metin: &str) -> Vec<(String, String)> {
        let ayarlar = ayristir(metin).unwrap_or_else(|hata| panic!("{hata}"));
        (ayarlar.into_iter())
            .map(|ayar| (ayar.ad, ayar.deger))
            .collect()
    }

    fn okunan(metin: &str) -> Okunan {
        let mut secilen = Secilen::default();
        secilen.ekle(metin).unwrap_or_else(|hata| panic!("{hata}"));
        secilen.bitir().unwrap_or_else(|hata| panic!("{hata}"))
    }

    fn gizle(env: &str, metin: &str) -> String {
        match okunan(env).degerler {
            Some(degerler) => degerler.gizle(metin).into_owned(),
            None => metin.to_owned(),
        }
    }

    /// Değerin PHP'nin `json_encode`u ile yazılışı, tırnaksız.
    fn json(deger: &str) -> String {
        let mut yazilan = String::new();
        for harf in deger.chars() {
            match harf {
                '"' | '\\' | '/' => yazilan.extend(['\\', harf]),
                '\n' => yazilan.push_str("\\n"),
                '\r' => yazilan.push_str("\\r"),
                '\t' => yazilan.push_str("\\t"),
                ' '..='~' => yazilan.push(harf),
                _ => {
                    for birim in harf.encode_utf16(&mut [0; 2]) {
                        write!(yazilan, "\\u{birim:04x}").unwrap();
                    }
                }
            }
        }
        yazilan
    }

    /// `rawurlencode`; `bosluk`: `urlencode`da `+`.
    fn url(deger: &str, bosluk: &str) -> String {
        let mut yazilan = String::new();
        for bayt in deger.bytes() {
            match bayt {
                b' ' => yazilan.push_str(bosluk),
                _ if bayt.is_ascii_alphanumeric() || b"-_.~".contains(&bayt) => {
                    yazilan.push(bayt.into())
                }
                _ => write!(yazilan, "%{bayt:02X}").unwrap(),
            }
        }
        yazilan
    }

    /// `%2F` → `%2f`
    fn kucuk_kodlu(yazilan: &str) -> String {
        let kodlar = Regex::new("%[0-9A-F]{2}").unwrap();
        let kucult = |kod: &regex::Captures<'_>| kod[0].to_lowercase();
        kodlar.replace_all(yazilan, kucult).into_owned()
    }

    /// Bir değerin loglarda görülen yazılışları.
    fn yazilislar(deger: &str) -> Vec<String> {
        let (tek, iki) = (json(deger), json(&json(deger)));
        vec![
            deger.to_owned(),
            json(&iki),
            iki,
            tek,
            url(deger, "%20"),
            url(deger, "+"),
            kucuk_kodlu(&url(deger, "%20")),
            url(&url(deger, "%20"), "%20"),
            json(&url(deger, "+")),
            // JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE, JSON_HEX_TAG | JSON_HEX_QUOT...
            serde_json::to_string(deger)
                .unwrap()
                .trim_matches('"')
                .to_owned(),
            json(deger)
                .replace("\\\"", "\\u0022")
                .replace('<', "\\u003C"),
            // var_export
            deger.replace('\\', "\\\\").replace('\'', "\\'"),
        ]
    }

    #[test]
    fn env_laravelin_okudugu_gibi_okunur() {
        for (metin, beklenen) in [
            ("", vec![]),
            ("\n\n  \n# A=1\n  # B=2\nYOK\n=x\n", vec![]),
            ("A=b", vec![("A", "b")]),
            (
                "\u{feff}A=b\r\nB = c \r\nC=\r\n",
                vec![("A", "b"), ("B", "c"), ("C", "")],
            ),
            ("A=b\rB=c", vec![("A", "b"), ("B", "c")]),
            (
                "export A=b\nexport\tB=c\nexported=d",
                vec![("A", "b"), ("B", "c"), ("exported", "d")],
            ),
            ("'A'=b\n\"B\" = c", vec![("A", "b"), ("B", "c")]),
            // Yorumlar
            (
                "A=b # yorum\nB=b#c\nC=#d\nD= # e",
                vec![("A", "b"), ("B", "b"), ("C", ""), ("D", "")],
            ),
            (
                "A=\"b # c\" # yorum\nB='b # c' # yorum",
                vec![("A", "b # c"), ("B", "b # c")],
            ),
            // Eşittir değerin parçasıdır
            ("A=base64:ab+/==", vec![("A", "base64:ab+/==")]),
            ("A=\"b=c\"", vec![("A", "b=c")]),
            // Kaçışlar yalnızca çift tırnakta
            (
                r#"A="a\"b\\c\$d\ne\tf\qg""#,
                vec![("A", "a\"b\\c$d\ne\tf\\qg")],
            ),
            (r"A='a\nb$c\'", vec![("A", r"a\nb$c\")]),
            (r"A=a\nb$c", vec![("A", r"a\nb$c")]),
            // Birden çok satır; sonraki ayar yerinden okunur
            (
                "A=\"b\r\nc=d\n\ne\"  \nB=f",
                vec![("A", "b\nc=d\n\ne"), ("B", "f")],
            ),
            (
                "A=\"b\"c\nB=\"\"\nC=''",
                vec![("A", "b"), ("B", ""), ("C", "")],
            ),
            // Tırnaksız boşluklu bir değeri Laravel okumaz, burada okunur
            ("A=b c d ", vec![("A", "b c d")]),
            // Başvurular: önceki ayarlara; bilinmeyen ve kaçışlı olan yazılıdır
            (
                "A=b\nB=${A}c${A}\nC=\"$x ${A} \\${A} ${YOK} ${A\"\nD='${A}'\nE=${B}\nA=z\nF=${A}",
                vec![
                    ("A", "b"),
                    ("B", "bcb"),
                    ("C", "$x b ${A} ${YOK} ${A"),
                    ("D", "${A}"),
                    ("E", "bcb"),
                    ("A", "z"),
                    ("F", "z"),
                ],
            ),
        ] {
            let beklenen: Vec<(String, String)> = (beklenen.into_iter())
                .map(|(ad, deger)| (ad.to_owned(), deger.to_owned()))
                .collect();
            assert_eq!(ayarlar(metin), beklenen, "{metin:?}");
        }
    }

    #[test]
    fn kapanmayan_tirnak_satiriyla_soylenir() {
        for (metin, satir) in [
            ("A=\"b\nc\nd", 1),
            ("A=b\nB=\"c\nd\"\n\nC='e\nD=f'", 5),
            ("A=\"b\\\"", 1),
            ("A=\"b\\", 1),
        ] {
            match ayristir(metin) {
                Err(GizliHatasi::TirnakKapanmiyor(no)) => assert_eq!(no, satir, "{metin:?}"),
                _ => panic!("{metin:?}"),
            }
        }
    }

    /// Her satır öncekini ikiye katlar: açılan metnin toplamı sınırlıdır.
    #[test]
    fn birbirini_katlayan_basvurular_sinirli() {
        let mut metin = "A0=abcdefghij\n".to_owned();
        for no in 1..200 {
            writeln!(metin, "A{no}=${{A{0}}}${{A{0}}}", no - 1).unwrap();
        }
        let toplam: usize = (ayarlar(&metin).iter()).map(|(_, deger)| deger.len()).sum();
        assert!(toplam < 2 * ACILIM_SINIRI, "{toplam}");
    }

    #[test]
    fn hangi_degerler_alinir() {
        for (env, alinan, alinmayan) in [
            // Parolalar: her kelime olabilir
            ("DB_PASSWORD=Xk3!9zPq", 1, vec![]),
            ("DB_PASSWORD=sunflower", 1, vec![]),
            ("DB_PASS=password1", 1, vec![]),
            ("DB_PASSWORD_2=sunflower", 1, vec![]),
            ("ŞİFRE=sunflower", 1, vec![]),
            ("ADMIN_PASSWORD='dört kelimelik parola cümlesi'", 1, vec![]),
            ("ADMIN_PASSWORD='user order payment table'", 1, vec![]),
            ("WALLET_PIN=48151623", 1, vec![]),
            // Kısa ve sıradan olanlar
            ("DB_PASSWORD=Xk3!9zP", 0, vec!["DB_PASSWORD"]),
            ("DB_PASSWORD=password", 0, vec!["DB_PASSWORD"]),
            ("DB_PASSWORD=Homestead", 0, vec!["DB_PASSWORD"]),
            ("DB_PASSWORD=connection-refused", 0, vec!["DB_PASSWORD"]),
            ("JWT_SECRET=your-secret-key", 0, vec!["JWT_SECRET"]),
            ("DB_PASSWORD=********", 0, vec!["DB_PASSWORD"]),
            ("DB_PASSWORD=xxxxxxxxxx", 0, vec!["DB_PASSWORD"]),
            // Bir tarih gizlense o günün kayıtları okunamazdı
            ("DB_PASSWORD=2026-10-24", 0, vec!["DB_PASSWORD"]),
            ("DB_PASSWORD=127.0.0.1", 0, vec!["DB_PASSWORD"]),
            // Değer yok
            (
                "DB_PASSWORD=\nREDIS_PASSWORD=null\nMAIL_PASSWORD=(empty)",
                0,
                vec![],
            ),
            ("SESSION_SECURE_COOKIE=true\nAPI_TOKEN=(false)", 0, vec![]),
            // Programların ürettikleri: anahtarlar, jetonlar
            (
                "APP_KEY=base64:mZ2+q/9xVv0c3Gk8bT7yR1nL5sW4hJ6dQeXuYfAoIzE=",
                1,
                vec![],
            ),
            (
                "APP_PREVIOUS_KEYS=base64:mZ2+q/9xVv0c3Gk8bT7yR1nL5sW4hJ6dQeXuYfAoIzE=",
                1,
                vec![],
            ),
            ("STRIPE_KEY=pk_ornek_4242", 1, vec![]),
            ("REVERB_APP_KEY=qwmzlkjhgfdsapoiuytr", 1, vec![]),
            ("SESSION_COOKIE=magaza_session", 0, vec!["SESSION_COOKIE"]),
            (
                "FIREBASE_CREDENTIALS=storage/app/firebase2.json",
                0,
                vec!["FIREBASE_CREDENTIALS"],
            ),
            (
                "JWT_PRIVATE_KEY=file:///srv/keys/jwt1.pem",
                0,
                vec!["JWT_PRIVATE_KEY"],
            ),
            // Adı gizli olmayanlar
            (
                "APP_NAME=Magaza2026\nDB_USERNAME=magaza_prod\nAPP_URL=https://magaza.test:8080/a",
                0,
                vec![],
            ),
            ("MONKEY=kirmizi-balon7\nKEY_ID=kirmizi-balon7", 0, vec![]),
            // Adresler
            (
                "DATABASE_URL=mysql://app:kedi-Mavi7@db:3306/magaza",
                1,
                vec![],
            ),
            ("REDIS_URL=redis://:kedi@db:6379", 0, vec!["REDIS_URL"]),
            (
                "SENTRY_LARAVEL_DSN=https://4f1e9a7c2b8d4e6f@o1.ingest.sentry.io/2",
                1,
                vec![],
            ),
            ("REPO=https://deploy1@git.ornek.com/a", 0, vec![]),
            (
                "LOG_SLACK_WEBHOOK_URL=https://hooks.slack.com/services/T0A/B0C/x9Yz",
                1,
                vec![],
            ),
            (
                "KUR_URL='https://kur.ornek.com/v1?token=kedi-Mavi7&birim=try'",
                1,
                vec![],
            ),
            // Yorumsuz bütünü de alınır; kısa kalan değer alınmış sayılmaz
            ("DB_PASSWORD=sunflower#1", 1, vec![]),
            ("DB_PASSWORD=sun#flower123", 0, vec!["DB_PASSWORD"]),
            // Anahtar dosyaya değil değere yazılmış
            (
                "K_PRIVATE_KEY=\"-----BEGIN KEY-----\nmZ2q9xVv0c3Gk8\nab==\n-----END KEY-----\"",
                1,
                vec![],
            ),
            (
                "K_PRIVATE_KEY=-----BEGIN KEY-----\nmZ2q9xVv0c3Gk8\n-----END KEY-----",
                0,
                vec!["K_PRIVATE_KEY"],
            ),
        ] {
            let okunan = okunan(env);
            assert_eq!(okunan.alinan, alinan, "{env}");
            assert_eq!(okunan.alinmayan, alinmayan, "{env}");
            assert_eq!(okunan.degerler.is_some(), alinan > 0, "{env}");
        }
    }

    /// Bir değer hangi yazılışla geçerse geçsin bütünüyle gizlenir; çevresi kalır, JSON geçerli kalır.
    #[test]
    fn her_yazilisi_gizlenir() {
        for deger in [
            "sunflower",
            "kedi-Mavi!7",
            "a b/c\\d\"e'f",
            "\"başta tırnak",
            "ğüş🔑İıöç/",
            "50%off&x=1+2 #<y>",
            "mZ2+q/9xVv0c3Gk8bT7yR1nL5sW4hJ6dQeXuYfAoIzE=",
            "nokta.nokta|boru*yildiz(8)[x]{2}^$?",
            "satir\nsatir2\tsekme",
        ] {
            let env = format!(
                "DB_PASSWORD=\"{}\"",
                deger
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('$', "\\$")
            );
            for yazilis in yazilislar(deger) {
                if yazilis.contains('\n') {
                    // Satırlar tek tek gelir
                    continue;
                }
                assert_eq!(
                    gizle(&env, &format!("önce {yazilis}, sonra={yazilis}&x")),
                    "önce <SECRET>, sonra=<SECRET>&x",
                    "{deger:?}"
                );
            }
            let kayit = format!(
                "{{\"message\":\"x {0}\",\"context\":{{\"{0}\":[\"{0}\",\"a\\n{0}\\\"\"]}}}}",
                json(deger)
            );
            let gizlenen = gizle(&env, &kayit);
            assert!(
                serde_json::from_str::<serde_json::Value>(&gizlenen).is_ok(),
                "{gizlenen}"
            );
            assert_eq!(gizlenen.matches("<SECRET>").count(), 4, "{gizlenen}");
        }
    }

    /// Adresteki parola, logda çözülmüş ya da kodlanmış.
    #[test]
    fn adresteki_parola_cozulmus_de_gizlenir() {
        let env = "DATABASE_URL=mysql://app:kedi%40Mavi%2F7@db:3306/magaza";
        for (metin, beklenen) in [
            ("parola kedi@Mavi/7 yanlış", "parola <SECRET> yanlış"),
            ("parola kedi%40Mavi%2F7", "parola <SECRET>"),
            ("parola kedi%40Mavi%2f7", "parola <SECRET>"),
            (r#"{"p":"kedi@Mavi\/7"}"#, r#"{"p":"<SECRET>"}"#),
            // Yalnızca parola: kullanıcı, sunucu ve veritabanı rapora gerekir
            ("mysql://app@db:3306/magaza", "mysql://app@db:3306/magaza"),
        ] {
            assert_eq!(gizle(env, metin), beklenen);
        }
        // Yüzde işareti kodlama değilse de bulunur
        let env = "DATABASE_URL=mysql://app:%FFkedi%zz@db/magaza";
        assert_eq!(gizle(env, "a %FFkedi%zz b"), "a <SECRET> b");
    }

    #[test]
    fn uzun_olan_once_gizlenir() {
        let env = "A_PASSWORD=sunflower\nB_PASSWORD=sunflower-field\nC_PASSWORD=flower-field-9";
        for (metin, beklenen) in [
            ("sunflower", "<SECRET>"),
            ("sunflower-field", "<SECRET>"),
            ("sunflower-fields sunflowers", "<SECRET>s <SECRET>s"),
            // Kesişenlerin ilki bütün; ikincinin kalanı artık o değer değildir
            ("sunflower-field-9", "<SECRET>-9"),
            ("sunflowersunflower", "<SECRET><SECRET>"),
        ] {
            assert_eq!(gizle(env, metin), beklenen);
        }
    }

    /// Bir PEM anahtarı JSON'da tek satırdır, düz metinde satır satır gelir.
    #[test]
    fn cok_satirli_deger_satir_satir_da_gizlenir() {
        let pem = "-----BEGIN KEY-----\nmZ2q9xVv0c3Gk8\nbT7yR1nL5sW4hJ\nab==\n-----END KEY-----";
        for env in [
            format!("K_PRIVATE_KEY=\"{pem}\""),
            format!("K_PRIVATE_KEY=\"{}\"", pem.replace('\n', "\\n")),
            format!("K_PRIVATE_KEY='{}'", pem.replace('\n', "\\n")),
        ] {
            let satirlar: Vec<String> = pem.lines().map(|satir| gizle(&env, satir)).collect();
            assert_eq!(
                satirlar,
                // Tek başına kalan kısa son satır aranmaz
                [
                    "-----BEGIN KEY-----",
                    "<SECRET>",
                    "<SECRET>",
                    "ab==",
                    "-----END KEY-----"
                ],
                "{env}"
            );
            for satir_sonu in ["\\n", "\\r\\n", "\\\\n", "%0A"] {
                let metin = format!("anahtar: {} okunamadı", pem.replace('\n', satir_sonu));
                let gizlenen = gizle(&env, &metin);
                assert_eq!(gizlenen, "anahtar: <SECRET> okunamadı", "{env}");
            }
        }
    }

    /// Rakamlardan oluşan bir değer bir sayının içindeyse sayının tamamı gizlenir; JSON'da sayının yerine
    /// metin gelir ki kayıt okunabilsin.
    #[test]
    fn rakamli_deger_sayinin_tamamidir() {
        for (metin, beklenen) in [
            ("pin 48151623 yanlış", "pin <SECRET> yanlış"),
            ("pin 48151623. Yine", "pin <SECRET>. Yine"),
            ("no 1481516234815162348151623, a", "no <SECRET>, a"),
            ("tutar 148151623.50 TL", "tutar <SECRET> TL"),
            ("a48151623b", "a<SECRET>b"),
            (r#"{"pin":48151623}"#, r#"{"pin":"<SECRET>"}"#),
            (
                r#"{"pin" : 48151623 , "a":1}"#,
                r#"{"pin" : "<SECRET>" , "a":1}"#,
            ),
            (
                r#"{"a":"{\"pin\":48151623}"}"#,
                r#"{"a":"{\"pin\":\"<SECRET>\"}"}"#,
            ),
            (r#"{"pin":"48151623"}"#, r#"{"pin":"<SECRET>"}"#),
            (r#"{"pin":"a:48151623,b"}"#, r#"{"pin":"a:<SECRET>,b"}"#),
        ] {
            assert_eq!(gizle("WALLET_PIN=48151623", metin), beklenen, "{metin}");
        }
    }

    /// Bir kaçışın ters bölüsü değerin önünde tek başına kalmaz.
    #[test]
    fn kacistan_sonra_gelen_deger_jsonu_bozmaz() {
        for (metin, beklenen) in [
            (r#"{"a":"x\nuri-1234"}"#, r#"{"a":"x<SECRET>"}"#),
            (r#"{"a":"x\\nuri-1234"}"#, r#"{"a":"x\\<SECRET>"}"#),
            (r"DOMAIN\nuri-1234", "DOMAIN<SECRET>"),
        ] {
            assert_eq!(gizle("DB_PASSWORD=nuri-1234", metin), beklenen);
        }
        assert_eq!(
            gizle("DB_PASSWORD=kedi-1234", r"C:\kedi-1234\x"),
            r"C:\<SECRET>\x"
        );
    }

    /// Değer yoksa satır kopyalanmaz.
    #[test]
    fn degersiz_satir_kopyalanmaz() {
        let degerler = okunan("DB_PASSWORD=sunflower").degerler.unwrap();
        assert!(matches!(degerler.gizle("sun flower"), Cow::Borrowed(_)));
        assert!(matches!(degerler.gizle(""), Cow::Borrowed(_)));
    }

    #[test]
    fn hicbir_yazi_degeri_tasimaz() {
        use crate::lang::scoped;
        let env = "DB_PASSWORD=sunflower\nA_TOKEN=Zq7\nB_TOKEN=Zq7\nC_TOKEN=Zq7\nD_TOKEN=Zq7\nE_TOKEN=Zq7\nF_TOKEN=Zq7\nZq7secret=Zq7";
        let okunan = okunan(env);
        let bicim =
            crate::satir_bicimi::SatirBicimi::default().gizleyen(okunan.degerler.clone().unwrap());
        assert_eq!(format!("{:?}", okunan.degerler), "Some(GizliDegerler(..))");
        for yazi in [
            format!("{bicim:?}"),
            format!("{okunan:?}").replace("Zq7secret", ""),
        ] {
            assert!(!yazi.contains("flower") && !yazi.contains("Zq7"), "{yazi}");
        }
        assert_eq!(
            okunan.notu("a/.env"),
            "Not: a/.env içindeki 1 ayarın gizli değeri logda geçtiği her yerde gizleniyor. 7 ayarın değeri alınmadı, kısa ya da sıradan: A_TOKEN, B_TOKEN, C_TOKEN, D_TOKEN, E_TOKEN…."
        );
        let _dil = scoped(Lang::En);
        assert_eq!(
            okunan.notu(".env"),
            "Note: the secret values of 1 setting in .env are hidden wherever they are in the log. The values of 7 settings were not taken, they are short or ordinary: A_TOKEN, B_TOKEN, C_TOKEN, D_TOKEN, E_TOKEN…."
        );
    }

    /// Okunabilecek en büyük dosyanın ifadesi de derlenir.
    #[test]
    fn en_buyuk_dosya() {
        let satir = "P_PASSWORD='!/+ç?&=!/+ç?&=!/+ç?&=!/+ç?&=";
        let mut env = String::new();
        for no in 0.. {
            writeln!(env, "{satir}{no}'").unwrap();
            if env.len() as u64 > EN_BUYUK_DOSYA - 100 {
                break;
            }
        }
        assert_eq!(
            gizle(&env, "x !/+ç?&=!/+ç?&=!/+ç?&=!/+ç?&=7 y"),
            "x <SECRET> y"
        );
    }
}
