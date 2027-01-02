//! JSON okuyucu: Monolog'un JSON biçiminde yazdığı log satırlarını okur.
//!
//! Laravel'de bir kanalın biçimlendiricisi Monolog'un `JsonFormatter`'ı yapılırsa her kayıt tek
//! satırlık bir JSON nesnesi olur:
//!
//! ```text
//! {"message":"Kullanıcı 381 giriş yaptı","context":{"ip":"203.0.113.24"},"level":200,"level_name":"INFO","channel":"local","datetime":"2026-10-24T09:02:13.123456+00:00","extra":{}}
//! ```
//!
//! Okuyucu RFC 8259'u izler ve kütüphanesiz yazıldı: JSON yazıcı gibi küçük, kuralları kısa.
//! Okunan değerler satırı kopyalamaz, ondan ödünç alır. Metinler tırnakların arasındaki ham
//! halleriyle tutulur; kaçışları (`\"`, `\\`, `\n`, `\u00e7`...) yalnızca gerektiğinde
//! `metni_coz` çözer. Doğruluğu testlerde serde_json ile karşılaştırılarak denetlenir.

use std::borrow::Cow;
use std::fmt;
use std::str::Chars;

use crate::mask::secrets;

/// İç içe en fazla bu kadar dizi ve nesne. Okuyucu özyinelemelidir: her düzey yığında (stack)
/// yer kaplar. Sınır olmasa `[[[[...` diye on binlerce düzey açan tek bir log satırı yığını
/// taşırıp programı çökertebilirdi. serde_json'un sınırı da budur: 127 düzeyi okur, 128'i
/// reddeder.
const EN_FAZLA_DERINLIK: usize = 127;

/// Okunan bir JSON değeri. Metinler ve sayılar satırdan ödünç alınır (`'a`).
#[derive(Debug, Clone, PartialEq)]
pub enum Deger<'a> {
    /// `null`
    Yok,
    Mantiksal(bool),
    /// Sayının satırdaki yazılışı: `400`, `-1.5e3`. Değeri gerekmediği için çevrilmez.
    Sayi(&'a str),
    /// Tırnakların arasındaki ham metin, kaçışları çözülmemiş: `Trait \"X\" not found`
    Metin(&'a str),
    Dizi(Vec<Deger<'a>>),
    /// Alanlar satırdaki sırasıyla. Anahtarlar da ham haldedir.
    Nesne(Vec<(&'a str, Deger<'a>)>),
}

impl<'a> Deger<'a> {
    /// Nesnenin `ad` anahtarlı alanı. Değer nesne değilse ya da alan yoksa None; aynı anahtar
    /// birden çok kez geçiyorsa ilki. Ham anahtarla karşılaştırılır, bu yüzden `ad` kaçış
    /// içermemelidir (Monolog'un anahtarları içermez).
    pub fn alan(&self, ad: &str) -> Option<&Deger<'a>> {
        match self {
            Deger::Nesne(alanlar) => alanlar
                .iter()
                .find(|(anahtar, _)| *anahtar == ad)
                .map(|(_, deger)| deger),
            _ => None,
        }
    }

    /// Değer bir metinse ham hali: tırnakların arası, kaçışları çözülmemiş.
    pub fn ham_metin(&self) -> Option<&'a str> {
        match self {
            Deger::Metin(ham) => Some(ham),
            _ => None,
        }
    }

    /// Değer bir metinse kaçışları çözülmüş hali.
    pub fn metin(&self) -> Option<Cow<'a, str>> {
        self.ham_metin().map(metni_coz)
    }

    /// Değer bir diziyse ögeleri.
    pub fn ogeler(&self) -> Option<&[Deger<'a>]> {
        match self {
            Deger::Dizi(ogeler) => Some(ogeler),
            _ => None,
        }
    }
}

/// Okuma hatası: nerede ve neden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OkumaHatasi {
    /// Hatanın bulunduğu bayt, 0'dan başlayarak.
    pub konum: usize,
    pub neden: &'static str,
}

impl fmt::Display for OkumaHatasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}. baytta {}", self.konum, self.neden)
    }
}

impl std::error::Error for OkumaHatasi {}

/// Metnin tamamını tek bir JSON değeri olarak okur. Değerden önce ve sonra yalnızca boşluk
/// (boşluk, sekme, satır sonu) olabilir.
pub fn oku(metin: &str) -> Result<Deger<'_>, OkumaHatasi> {
    tamamini_oku(metin, Secim::Hepsi).map(|deger| deger.expect("her şey seçildi"))
}

/// Monolog'un bir JSON satırını okur: yalnızca bir kaydın gerektirdiği alanlar (`message`,
/// `level_name`, `datetime`, `context` içindeki `exception` ve kullanıcı) kurulur. Ötekiler `oku`daki gibi
/// denetlenir ama bellekte kurulmaz: bağlamında dev bir dizi taşıyan satır, ağacının
/// kurulması için satırın kendisinin on katı bellek istemez. Satır `oku`nun okuyabildiği her
/// satırı okur, okuyamadığını okumaz.
///
/// Dönen ikincisi: bir alanının adı, nerede olursa olsun, bir parolanın ya da anahtarın adı mı
/// (`secrets::is_remembered`)?
pub fn kayit_oku(metin: &str) -> Result<(Deger<'_>, bool), OkumaHatasi> {
    // Bir kayıt nesnedir; nesne değilse seçilen alan da yoktur
    secerek_oku(metin, Secim::Alanlar(KAYIT_ALANLARI))
        .map(|(deger, gizli)| (deger.unwrap_or(Deger::Yok), gizli))
}

/// Bir Monolog kaydının okunan alanları ve bağlamın okunan alanları.
const KAYIT_ALANLARI: &[(&str, Secim)] = &[
    ("message", Secim::Hepsi),
    ("level_name", Secim::Hepsi),
    ("datetime", Secim::Hepsi),
    (
        "context",
        Secim::Alanlar(&[
            ("exception", Secim::Hepsi),
            ("userId", Secim::Hepsi),
            ("user_id", Secim::Hepsi),
        ]),
    ),
    ("extra", Secim::Alanlar(KULLANICI_ALANLARI)),
];

/// Kullanıcının numarası: Laravel'in istisna kayıtlarına yazdığı ad ve uygulamaların yazdığı.
const KULLANICI_ALANLARI: &[(&str, Secim)] = &[("userId", Secim::Hepsi), ("user_id", Secim::Hepsi)];

/// Nesnedeki kullanıcı numarasının yazılışı, tırnaksız: `2210`. Sayı ya da metin değilse, boşsa
/// None.
pub fn kullanici<'a>(nesne: &Deger<'a>) -> Option<&'a str> {
    let deger = nesne.alan("userId").or_else(|| nesne.alan("user_id"))?;
    match deger {
        Deger::Sayi(metin) | Deger::Metin(metin) => {
            Some(*metin).filter(|metin| !matches!(*metin, "" | "0"))
        }
        _ => None,
    }
}

/// Metnin başındaki bir ya da iki nesnenin (bağlam ve `extra`) ilkinden kullanıcı numarası. Nesne
/// metnin ötesinde sürebilir (istisnanın yığın izi alt satırlardadır): ondan önceki alanlara bakılır.
pub fn metindeki_kullanici(metin: &str) -> Option<&str> {
    // Çoğu bağlam yalnızca istisnadır ve satırın sonunda bitmez: metni içinde kullanıcı aranmaz
    if metin.starts_with("{\"exception\":") && !metin.trim_ascii_end().ends_with(['}', ']'])
        || !metin.contains("\"user")
    {
        return None;
    }
    let mut okuyucu = Okuyucu::yeni(metin);
    for _ in 0..2 {
        okuyucu.bosluk_atla();
        if okuyucu.siradaki() != Some(b'{') {
            return None;
        }
        let mut alanlar = Vec::new();
        let sonuc = okuyucu.alanlari_oku(1, Secim::Alanlar(KULLANICI_ALANLARI), &mut alanlar);
        let bulunan = kullanici(&Deger::Nesne(alanlar));
        if bulunan.is_some() || sonuc.is_err() {
            return bulunan;
        }
    }
    None
}

/// `kayit_oku` gibi, başka kütüphanelerin yazdığı bir kayıt için (`genel_log`).
pub fn genel_oku(metin: &str) -> Result<(Deger<'_>, bool), OkumaHatasi> {
    secerek_oku(metin, Secim::Genel).map(|(deger, gizli)| (deger.unwrap_or(Deger::Yok), gizli))
}

/// `genel_log`un baktığı alanlar.
const GENEL_ALANLAR: &[(&str, Secim)] = &[
    ("time", Secim::Hepsi),
    ("timestamp", Secim::Hepsi),
    ("@timestamp", Secim::Hepsi),
    ("ts", Secim::Hepsi),
    ("datetime", Secim::Hepsi),
    ("asctime", Secim::Hepsi),
    ("@t", Secim::Hepsi),
    ("message", Secim::Hepsi),
    ("msg", Secim::Hepsi),
    ("event", Secim::Hepsi),
    ("@m", Secim::Hepsi),
    ("@mt", Secim::Hepsi),
    ("level", Secim::Hepsi),
    ("severity", Secim::Hepsi),
    ("levelname", Secim::Hepsi),
    ("level_name", Secim::Hepsi),
    ("log.level", Secim::Hepsi),
    ("lvl", Secim::Hepsi),
    ("@l", Secim::Hepsi),
    ("log", Secim::Alanlar(&[("level", Secim::Hepsi)])),
    ("exc_info", Secim::Hepsi),
    ("exception", Secim::Hepsi),
    ("stack_trace", Secim::Hepsi),
    ("error.stack_trace", Secim::Hepsi),
    ("@x", Secim::Hepsi),
    ("Timestamp", Secim::Hepsi),
    ("Message", Secim::Hepsi),
    ("RenderedMessage", Secim::Hepsi),
    ("MessageTemplate", Secim::Hepsi),
    ("Level", Secim::Hepsi),
    ("LogLevel", Secim::Hepsi),
    ("Exception", Secim::Hepsi),
    ("stack", Secim::Hepsi),
    ("stacktrace", Secim::Hepsi),
    ("time_iso8601", Secim::Hepsi),
    ("time_local", Secim::Hepsi),
    ("__REALTIME_TIMESTAMP", Secim::Hepsi),
    ("MESSAGE", Secim::Hepsi),
    ("short_message", Secim::Hepsi),
    ("Body", Secim::Hepsi),
    ("textPayload", Secim::Hepsi),
    (
        "jsonPayload",
        Secim::Alanlar(&[("message", Secim::Hepsi), ("msg", Secim::Hepsi)]),
    ),
    ("SeverityText", Secim::Hepsi),
    ("error_severity", Secim::Hepsi),
    ("PRIORITY", Secim::Hepsi),
    ("SYSLOG_IDENTIFIER", Secim::Hepsi),
    ("t", Secim::Alanlar(&[("$date", Secim::Hepsi)])),
    ("s", Secim::Hepsi),
    ("c", Secim::Hepsi),
    ("status", Secim::Hepsi),
    ("job", Secim::Hepsi),
    ("request", Secim::Hepsi),
    ("request_method", Secim::Hepsi),
    ("request_uri", Secim::Hepsi),
    ("uri", Secim::Hepsi),
    ("RequestMethod", Secim::Hepsi),
    ("RequestPath", Secim::Hepsi),
    ("DownstreamStatus", Secim::Hepsi),
    ("err", Secim::Alanlar(ISTISNA_ALANLARI)),
    ("error", Secim::Alanlar(ISTISNA_ALANLARI)),
];

/// `GENEL_ALANLAR`ın dizini: her `genel_yeri` için oraya düşen adların bitleri. Satırlardaki çoğu
/// anahtar listede yoktur; dizin olmasa her biri bütün adlarla karşılaştırılırdı.
const GENEL_DIZIN: [u128; 128] = {
    assert!(GENEL_ALANLAR.len() <= 128);
    let mut dizin = [0; 128];
    let mut sira = 0;
    while sira < GENEL_ALANLAR.len() {
        dizin[genel_yeri(GENEL_ALANLAR[sira].0.as_bytes())] |= 1 << sira;
        sira += 1;
    }
    dizin
};

/// Bir adın dizindeki yeri: ilk harfinden ve uzunluğundan.
const fn genel_yeri(ad: &[u8]) -> usize {
    match ad {
        [] => 0,
        [ilk, ..] => (*ilk as usize ^ (ad.len() << 3)) & 127,
    }
}

/// `GENEL_ALANLAR`daki bir adın seçimi; listede olmayanın `Hicbiri`.
fn genel_secim(anahtar: &str) -> Secim {
    let mut adaylar = GENEL_DIZIN[genel_yeri(anahtar.as_bytes())];
    while adaylar != 0 {
        let (ad, secim) = GENEL_ALANLAR[adaylar.trailing_zeros() as usize];
        if ad == anahtar {
            return secim;
        }
        adaylar &= adaylar - 1;
    }
    Secim::Hicbiri
}

const ISTISNA_ALANLARI: &[(&str, Secim)] = &[
    ("type", Secim::Hepsi),
    ("class", Secim::Hepsi),
    ("name", Secim::Hepsi),
    ("kind", Secim::Hepsi),
    ("stack", Secim::Hepsi),
    ("stack_trace", Secim::Hepsi),
    ("stacktrace", Secim::Hepsi),
    ("backtrace", Secim::Hepsi),
];

/// Bozuk bir Monolog satırının (yarım yazılmış ya da başka bir satırla karışmış) bozulduğu yere
/// kadar okunabilen seviye alanları: `level_name` ve `level`. Bir alan ancak ardından `,` ya da
/// `}` geliyorsa okunmuş sayılır: satırın sonundaki `"level":40`, 400'ün yarısı olabilir. Satır
/// bozuk değilse, yani geçerli bir JSON değeriyse None.
pub fn bozuk_satir(metin: &str) -> Option<Deger<'_>> {
    let mut okuyucu = Okuyucu::yeni(metin);
    if tamamini_oku(metin, Secim::Hicbiri).is_ok() || okuyucu.siradaki() != Some(b'{') {
        return None;
    }
    let mut alanlar = Vec::new();
    // Hata beklenir; ondan önce okunan alanlar listede kalır
    let _ = okuyucu.alanlari_oku(1, Secim::Alanlar(SEVIYE_ALANLARI), &mut alanlar);
    Some(Deger::Nesne(alanlar))
}

const SEVIYE_ALANLARI: &[(&str, Secim)] = &[("level_name", Secim::Hepsi), ("level", Secim::Hepsi)];

fn tamamini_oku(metin: &str, secim: Secim) -> Result<Option<Deger<'_>>, OkumaHatasi> {
    secerek_oku(metin, secim).map(|(deger, _)| deger)
}

fn secerek_oku(metin: &str, secim: Secim) -> Result<(Option<Deger<'_>>, bool), OkumaHatasi> {
    let mut okuyucu = Okuyucu::yeni(metin);
    let deger = okuyucu.deger(0, secim)?;
    okuyucu.bosluk_atla();
    if okuyucu.konum < metin.len() {
        return Err(okuyucu.hata("değerden sonra fazladan karakter var"));
    }
    Ok((deger, okuyucu.gizli_ad))
}

/// Bir metnin başındaki JSON değeri (`onek`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Onek {
    /// Tam bir değer; bittiği bayttan sonrası değerin dışındadır.
    Tam(usize),
    /// Metin, değer bitmeden ama bir yanlışlık da olmadan bitti: değer metnin ötesinde
    /// (sonraki satırlarda) sürüyor olabilir.
    Yarim,
    /// Geçersiz.
    Gecersiz,
}

/// Metnin başında bir JSON değeri var mı? Değer kurulmaz, yalnızca denetlenir. Değerden önceki
/// boşluklar atlanır.
pub fn onek(metin: &str) -> Onek {
    onek_oku(metin).0
}

/// `onek` ve buna karar vermek için okunan bayt sayısı.
pub fn onek_oku(metin: &str) -> (Onek, usize) {
    let mut okuyucu = Okuyucu::yeni(metin);
    let onek = match okuyucu.deger(0, Secim::Hicbiri) {
        Ok(_) => Onek::Tam(okuyucu.konum),
        // Hata metnin sonundaysa okuyucu yalnızca devamını bekliyordu
        Err(hata) if hata.konum >= metin.len() => Onek::Yarim,
        Err(_) => Onek::Gecersiz,
    };
    (onek, okuyucu.konum)
}

/// Bir değerin ne kadarının bellekte kurulacağı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Secim {
    /// Değerin tamamı.
    Hepsi,
    /// Değer bir nesneyse yalnızca listedeki alanları, her biri kendi seçimiyle; nesne değilse
    /// hiçbiri.
    Alanlar(&'static [(&'static str, Secim)]),
    /// `GENEL_ALANLAR`dakiler. Liste uzundur, dizininden aranır.
    Genel,
    /// Hiçbiri: değer yalnızca denetlenir.
    Hicbiri,
}

/// JSON metnindeki kaçışları çözer: `Trait \"X\" bulunamadı` → `Trait "X" bulunamadı`
///
/// Kaçış yoksa metin kopyalanmaz, ödünç döner (`Cow::Borrowed`). `\u` kaçışları UTF-16 birimi
/// yazar: U+FFFF'in üstündeki karakterler (emoji gibi) iki birimle, bir vekil (surrogate)
/// çiftiyle yazılır: `\ud83d\ude80` → 🚀. Eşi olmayan bir vekil, karşılığı olmadığı için
/// U+FFFD (�) olur.
///
/// Okuyucunun denetlemediği metinler de verilebilir: geçersiz bir kaçış hata vermez, olduğu
/// gibi yazılır.
///
/// Eşi olmayan bir vekil RFC 8259'un söz dizimine uyar; okuyucu onu reddetmez, burada � olur.
/// serde_json ise reddeder. Monolog geçerli UTF-8'den yazdığı için böyle bir kaçış üretmez.
pub fn metni_coz(ham: &str) -> Cow<'_, str> {
    if !ham.contains('\\') {
        return Cow::Borrowed(ham);
    }
    let mut sonuc = String::with_capacity(ham.len());
    let mut harfler = ham.chars();
    while let Some(harf) = harfler.next() {
        if harf != '\\' {
            sonuc.push(harf);
            continue;
        }
        match harfler.next() {
            Some('"') => sonuc.push('"'),
            Some('\\') => sonuc.push('\\'),
            Some('/') => sonuc.push('/'),
            Some('b') => sonuc.push('\u{8}'),
            Some('f') => sonuc.push('\u{c}'),
            Some('n') => sonuc.push('\n'),
            Some('r') => sonuc.push('\r'),
            Some('t') => sonuc.push('\t'),
            Some('u') => match onaltilik(&mut harfler) {
                Some(yuksek @ 0xD800..=0xDBFF) => {
                    // Yüksek vekilin ardından düşük vekil gelirse ikisi tek bir karakterdir
                    let mut ileri = harfler.clone();
                    let dusuk = if ileri.next() == Some('\\') && ileri.next() == Some('u') {
                        onaltilik(&mut ileri)
                    } else {
                        None
                    };
                    match dusuk {
                        Some(dusuk @ 0xDC00..=0xDFFF) => {
                            harfler = ileri;
                            let kod = 0x10000 + ((yuksek - 0xD800) << 10) + (dusuk - 0xDC00);
                            sonuc.push(char::from_u32(kod).unwrap_or(char::REPLACEMENT_CHARACTER));
                        }
                        _ => sonuc.push(char::REPLACEMENT_CHARACTER),
                    }
                }
                // Tek başına bir düşük vekil de geçerli bir karakter değildir: from_u32 None verir
                Some(birim) => {
                    sonuc.push(char::from_u32(birim).unwrap_or(char::REPLACEMENT_CHARACTER));
                }
                None => sonuc.push_str("\\u"),
            },
            Some(diger) => {
                sonuc.push('\\');
                sonuc.push(diger);
            }
            None => sonuc.push('\\'),
        }
    }
    Cow::Owned(sonuc)
}

/// `\u`'dan sonraki dört onaltılık rakam. Rakamlar eksik ya da geçersizse None; o zaman
/// yineleyici ilerlemez.
fn onaltilik(harfler: &mut Chars<'_>) -> Option<u32> {
    let mut ileri = harfler.clone();
    let mut deger = 0;
    for _ in 0..4 {
        deger = deger * 16 + ileri.next()?.to_digit(16)?;
    }
    *harfler = ileri;
    Some(deger)
}

/// Okurken metindeki yer. Her değer için bir metot vardır; bir değer okunurken içindeki
/// değerler için aynı metotlar çağrılır (özyinelemeli iniş, recursive descent).
struct Okuyucu<'a> {
    kaynak: &'a str,
    /// Sıradaki baytın yeri.
    konum: usize,
    /// Şimdiye kadar gizli bir değerin adını taşıyan bir alan okundu mu?
    gizli_ad: bool,
}

impl<'a> Okuyucu<'a> {
    fn yeni(kaynak: &'a str) -> Self {
        Okuyucu {
            kaynak,
            konum: 0,
            gizli_ad: false,
        }
    }

    fn siradaki(&self) -> Option<u8> {
        self.kaynak.as_bytes().get(self.konum).copied()
    }

    fn hata(&self, neden: &'static str) -> OkumaHatasi {
        OkumaHatasi {
            konum: self.konum,
            neden,
        }
    }

    /// RFC 8259'un boşlukları: boşluk, sekme, LF ve CR.
    fn bosluk_atla(&mut self) {
        while matches!(self.siradaki(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.konum += 1;
        }
    }

    /// `derinlik`: değerin içinde bulunduğu dizi ve nesne sayısı. `secim`: değerin ne kadarı
    /// kurulacak; hiçbiri kurulmayacaksa (ya da bir nesne beklenip başka bir değer geldiyse)
    /// None. Kurulmayan değerler de aynı kurallarla denetlenir.
    fn deger(&mut self, derinlik: usize, secim: Secim) -> Result<Option<Deger<'a>>, OkumaHatasi> {
        self.bosluk_atla();
        let deger = match self.siradaki() {
            Some(b'{') => return self.nesne(derinlik + 1, secim),
            Some(b'[') => return self.dizi(derinlik + 1, secim),
            Some(b'"') => self.metin().map(Deger::Metin),
            Some(b'-' | b'0'..=b'9') => self.sayi(),
            Some(b't') => self.sabit("true", Deger::Mantiksal(true)),
            Some(b'f') => self.sabit("false", Deger::Mantiksal(false)),
            Some(b'n') => self.sabit("null", Deger::Yok),
            Some(_) => Err(self.hata("beklenmeyen karakter var")),
            None => Err(self.hata("bir değer bekleniyordu")),
        }?;
        Ok((secim == Secim::Hepsi).then_some(deger))
    }

    fn nesne(&mut self, derinlik: usize, secim: Secim) -> Result<Option<Deger<'a>>, OkumaHatasi> {
        if derinlik > EN_FAZLA_DERINLIK {
            return Err(self.hata("iç içe çok fazla dizi ya da nesne var"));
        }
        let mut alanlar = Vec::new();
        self.alanlari_oku(derinlik, secim, &mut alanlar)?;
        Ok((secim != Secim::Hicbiri).then_some(Deger::Nesne(alanlar)))
    }

    /// Nesnenin `{`'den `}`'ye alanları; seçilenler `alanlar`a eklenir. Hata olursa ondan önce
    /// tamamlanan alanlar listede kalır.
    fn alanlari_oku(
        &mut self,
        derinlik: usize,
        secim: Secim,
        alanlar: &mut Vec<(&'a str, Deger<'a>)>,
    ) -> Result<(), OkumaHatasi> {
        self.konum += 1; // {
        self.bosluk_atla();
        if self.siradaki() == Some(b'}') {
            self.konum += 1;
            return Ok(());
        }
        loop {
            self.bosluk_atla();
            if self.siradaki() != Some(b'"') {
                return Err(self.hata("tırnaklı bir anahtar bekleniyordu"));
            }
            let anahtar = self.metin()?;
            self.gizli_ad |= secrets::is_remembered(anahtar);
            self.bosluk_atla();
            if self.siradaki() != Some(b':') {
                return Err(self.hata("`:` bekleniyordu"));
            }
            self.konum += 1;
            let alt = match secim {
                Secim::Alanlar(liste) => liste
                    .iter()
                    .find(|&&(ad, _)| ad == anahtar)
                    .map_or(Secim::Hicbiri, |&(_, alt)| alt),
                Secim::Genel => genel_secim(anahtar),
                diger => diger,
            };
            let deger = self.deger(derinlik, alt)?;
            self.bosluk_atla();
            let son = match self.siradaki() {
                Some(b',') => false,
                Some(b'}') => true,
                _ => return Err(self.hata("`,` ya da `}` bekleniyordu")),
            };
            self.konum += 1;
            if let Some(deger) = deger {
                alanlar.push((anahtar, deger));
            }
            if son {
                return Ok(());
            }
        }
    }

    /// Dizi. Yalnızca hepsi seçildiyse kurulur: bir nesnenin alanları beklenirken gelen dizi
    /// beklenen şey değildir.
    fn dizi(&mut self, derinlik: usize, secim: Secim) -> Result<Option<Deger<'a>>, OkumaHatasi> {
        if derinlik > EN_FAZLA_DERINLIK {
            return Err(self.hata("iç içe çok fazla dizi ya da nesne var"));
        }
        self.konum += 1; // [
        let mut ogeler = Vec::new();
        let secim = match secim {
            Secim::Hepsi => Secim::Hepsi,
            _ => Secim::Hicbiri,
        };
        let kur = secim == Secim::Hepsi;
        self.bosluk_atla();
        if self.siradaki() == Some(b']') {
            self.konum += 1;
            return Ok(kur.then_some(Deger::Dizi(ogeler)));
        }
        loop {
            if let Some(oge) = self.deger(derinlik, secim)? {
                ogeler.push(oge);
            }
            self.bosluk_atla();
            match self.siradaki() {
                Some(b',') => self.konum += 1,
                Some(b']') => {
                    self.konum += 1;
                    return Ok(kur.then_some(Deger::Dizi(ogeler)));
                }
                _ => return Err(self.hata("`,` ya da `]` bekleniyordu")),
            }
        }
    }

    /// Tırnaklı bir metin. Kaçışlar denetlenir ama çözülmez; tırnakların arası ödünç döner.
    ///
    /// Baytlarla ilerlemek güvenlidir: UTF-8'de çok baytlı bir harfin hiçbir baytı ASCII
    /// değildir, bu yüzden `"` ya da `\` sanılamaz ve dilimin sınırları harf sınırına düşer.
    fn metin(&mut self) -> Result<&'a str, OkumaHatasi> {
        self.konum += 1; // "
        let bas = self.konum;
        loop {
            match self.siradaki() {
                None => return Err(self.hata("metin kapanmadan satır bitti")),
                Some(b'"') => {
                    let ham = &self.kaynak[bas..self.konum];
                    self.konum += 1;
                    return Ok(ham);
                }
                Some(b'\\') => {
                    self.konum += 1;
                    match self.siradaki() {
                        Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => {
                            self.konum += 1;
                        }
                        Some(b'u') => {
                            let rakamlar =
                                self.kaynak.as_bytes().get(self.konum + 1..self.konum + 5);
                            if !rakamlar
                                .is_some_and(|rakamlar| rakamlar.iter().all(u8::is_ascii_hexdigit))
                            {
                                return Err(
                                    self.hata("`\\u`'dan sonra dört onaltılık rakam bekleniyordu")
                                );
                            }
                            self.konum += 5;
                        }
                        _ => return Err(self.hata("geçersiz kaçış var")),
                    }
                }
                // RFC 8259: U+0000–U+001F arası metinde kaçışsız yazılamaz
                Some(0x00..=0x1F) => {
                    return Err(self.hata("metinde kaçışsız bir kontrol karakteri var"));
                }
                Some(_) => self.konum += 1,
            }
        }
    }

    /// Sayı: isteğe bağlı eksi, tam kısım (başında gereksiz 0 olmadan), isteğe bağlı kesir ve
    /// üs. `01`, `1.`, `.5`, `+1` geçersizdir.
    fn sayi(&mut self) -> Result<Deger<'a>, OkumaHatasi> {
        let bas = self.konum;
        if self.siradaki() == Some(b'-') {
            self.konum += 1;
        }
        match self.siradaki() {
            Some(b'0') => self.konum += 1,
            Some(b'1'..=b'9') => self.rakamlari_atla(),
            _ => return Err(self.hata("rakam bekleniyordu")),
        }
        if self.siradaki() == Some(b'.') {
            self.konum += 1;
            if !self.siradaki().is_some_and(|bayt| bayt.is_ascii_digit()) {
                return Err(self.hata("noktadan sonra rakam bekleniyordu"));
            }
            self.rakamlari_atla();
        }
        if matches!(self.siradaki(), Some(b'e' | b'E')) {
            self.konum += 1;
            if matches!(self.siradaki(), Some(b'+' | b'-')) {
                self.konum += 1;
            }
            if !self.siradaki().is_some_and(|bayt| bayt.is_ascii_digit()) {
                return Err(self.hata("üsten sonra rakam bekleniyordu"));
            }
            self.rakamlari_atla();
        }
        Ok(Deger::Sayi(&self.kaynak[bas..self.konum]))
    }

    fn rakamlari_atla(&mut self) {
        while self.siradaki().is_some_and(|bayt| bayt.is_ascii_digit()) {
            self.konum += 1;
        }
    }

    /// `true`, `false` ya da `null`.
    fn sabit(&mut self, kelime: &str, deger: Deger<'a>) -> Result<Deger<'a>, OkumaHatasi> {
        if self.kaynak[self.konum..].starts_with(kelime) {
            self.konum += kelime.len();
            Ok(deger)
        } else {
            Err(self.hata("beklenmeyen karakter var"))
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use serde_json::Value;

    /// Okunan değerin serde_json karşılığı: iki okuyucunun sonuçlarını karşılaştırmak için.
    /// Sayılar serde_json'a kendi yazılışlarıyla okutulur.
    fn serdeye(deger: &Deger<'_>) -> Value {
        match deger {
            Deger::Yok => Value::Null,
            Deger::Mantiksal(mantiksal) => Value::Bool(*mantiksal),
            Deger::Sayi(yazilis) => serde_json::from_str(yazilis).unwrap(),
            Deger::Metin(ham) => Value::String(metni_coz(ham).into_owned()),
            Deger::Dizi(ogeler) => Value::Array(ogeler.iter().map(serdeye).collect()),
            Deger::Nesne(alanlar) => Value::Object(
                alanlar
                    .iter()
                    .map(|(anahtar, deger)| (metni_coz(anahtar).into_owned(), serdeye(deger)))
                    .collect(),
            ),
        }
    }

    #[test]
    fn monolog_satiri_okunur() {
        let satir = r#"{"message":"Trait \"App\\Traits\\Etiketli\" not found","context":{"userId":2210,"exception":{"class":"Symfony\\Component\\ErrorHandler\\Error\\FatalError","code":0,"file":"C:\\Users\\İrem\\Herd\\magaza\\app\\Models\\Urun.php:12"}},"level":500,"level_name":"CRITICAL","channel":"local","datetime":"2026-10-24T09:02:13.123456+00:00","extra":{}}"#;
        let deger = oku(satir).unwrap();
        assert_eq!(
            deger.alan("message").and_then(Deger::metin).as_deref(),
            Some(r#"Trait "App\Traits\Etiketli" not found"#)
        );
        assert_eq!(deger.alan("level"), Some(&Deger::Sayi("500")));
        assert_eq!(
            deger.alan("datetime").and_then(Deger::ham_metin),
            Some("2026-10-24T09:02:13.123456+00:00")
        );
        let istisna = deger
            .alan("context")
            .and_then(|baglam| baglam.alan("exception"));
        // Ham metin kaçışlarıyla birlikte: Windows yolunun ayracı `\\`
        assert_eq!(
            istisna
                .and_then(|istisna| istisna.alan("file"))
                .and_then(Deger::ham_metin),
            Some(r"C:\\Users\\İrem\\Herd\\magaza\\app\\Models\\Urun.php:12")
        );
        assert_eq!(deger.alan("extra"), Some(&Deger::Nesne(vec![])));
        assert_eq!(deger.alan("yok"), None);
        // Nesne olmayan bir değerin alanı yoktur
        assert_eq!(Deger::Sayi("1").alan("message"), None);
    }

    #[test]
    fn kacislar_cozulur() {
        for (ham, beklenen) in [
            (
                r#"tırnak \" ters bölü \\ bölü \/"#,
                "tırnak \" ters bölü \\ bölü /",
            ),
            (r"\b\f\n\r\t", "\u{8}\u{c}\n\r\t"),
            (r"\u00e7\u011F\u0130", "çğİ"),
            // U+FFFF'in üstü bir vekil çiftiyle yazılır
            (r"roket \ud83d\ude80", "roket 🚀"),
            // Eşi olmayan vekiller: yüksek tek başına, düşük tek başına, ters sırada
            (r"a\ud83db", "a\u{FFFD}b"),
            (r"a\ude80b", "a\u{FFFD}b"),
            (r"\ude80\ud83d", "\u{FFFD}\u{FFFD}"),
            // Yüksek vekilden sonra düşük olmayan bir \u: ikisi ayrı ayrı çözülür
            (r"\ud83d\u0041", "\u{FFFD}A"),
            // Okuyucunun denetlemediği metinde geçersiz kaçışlar olduğu gibi kalır
            (r"\x \u12 sonda\", "\\x \\u12 sonda\\"),
        ] {
            assert_eq!(metni_coz(ham), beklenen, "{ham}");
        }
        // Kaçış yoksa kopyalanmaz
        assert!(matches!(metni_coz("düz metin"), Cow::Borrowed("düz metin")));
    }

    #[test]
    fn gecersiz_json_reddedilir() {
        for (metin, konum, neden) in [
            ("", 0, "bir değer bekleniyordu"),
            ("   ", 3, "bir değer bekleniyordu"),
            ("{", 1, "tırnaklı bir anahtar bekleniyordu"),
            (r#"{"a":}"#, 5, "beklenmeyen karakter var"),
            (r#"{"a" 1}"#, 5, "`:` bekleniyordu"),
            (r#"{"a":1,}"#, 7, "tırnaklı bir anahtar bekleniyordu"),
            (r#"{"a":1 "b":2}"#, 7, "`,` ya da `}` bekleniyordu"),
            ("{'a':1}", 1, "tırnaklı bir anahtar bekleniyordu"),
            ("[1,]", 3, "beklenmeyen karakter var"),
            ("[1 2]", 3, "`,` ya da `]` bekleniyordu"),
            ("[", 1, "bir değer bekleniyordu"),
            ("01", 1, "değerden sonra fazladan karakter var"),
            ("1.", 2, "noktadan sonra rakam bekleniyordu"),
            (".5", 0, "beklenmeyen karakter var"),
            ("-", 1, "rakam bekleniyordu"),
            ("+1", 0, "beklenmeyen karakter var"),
            ("1e", 2, "üsten sonra rakam bekleniyordu"),
            ("1e+", 3, "üsten sonra rakam bekleniyordu"),
            ("tru", 0, "beklenmeyen karakter var"),
            ("nul", 0, "beklenmeyen karakter var"),
            ("NaN", 0, "beklenmeyen karakter var"),
            (r#""\x""#, 2, "geçersiz kaçış var"),
            (
                r#""\u12""#,
                2,
                "`\\u`'dan sonra dört onaltılık rakam bekleniyordu",
            ),
            (
                r#""\u12g4""#,
                2,
                "`\\u`'dan sonra dört onaltılık rakam bekleniyordu",
            ),
            (
                r#""\u123g""#,
                2,
                "`\\u`'dan sonra dört onaltılık rakam bekleniyordu",
            ),
            ("\"a\nb\"", 2, "metinde kaçışsız bir kontrol karakteri var"),
            (
                "\"a\u{1b}b\"",
                2,
                "metinde kaçışsız bir kontrol karakteri var",
            ),
            // ı iki bayttır: metin 11 bayt
            (r#""kapanmadı"#, 11, "metin kapanmadan satır bitti"),
            (r#"{"a":1}x"#, 7, "değerden sonra fazladan karakter var"),
            ("truex", 4, "değerden sonra fazladan karakter var"),
        ] {
            assert_eq!(oku(metin), Err(OkumaHatasi { konum, neden }), "{metin:?}");
            assert_eq!(
                kayit_oku(metin),
                Err(OkumaHatasi { konum, neden }),
                "{metin:?}"
            );
        }
        assert_eq!(
            oku("[1,]").unwrap_err().to_string(),
            "3. baytta beklenmeyen karakter var"
        );
    }

    #[test]
    fn bosluklar_ve_sinir_degerler() {
        assert_eq!(
            oku(" \t\r\n{ \"a\" : [ 1 , -0.5e+3 , true , false , null ] }\r\n "),
            Ok(Deger::Nesne(vec![(
                "a",
                Deger::Dizi(vec![
                    Deger::Sayi("1"),
                    Deger::Sayi("-0.5e+3"),
                    Deger::Mantiksal(true),
                    Deger::Mantiksal(false),
                    Deger::Yok,
                ])
            )]))
        );
        assert_eq!(oku("[]"), Ok(Deger::Dizi(vec![])));
        assert_eq!(oku("\"\""), Ok(Deger::Metin("")));
        assert_eq!(oku("0"), Ok(Deger::Sayi("0")));
        assert_eq!(oku("1e-5"), Ok(Deger::Sayi("1e-5")));
        assert_eq!(oku("-2.5E-3"), Ok(Deger::Sayi("-2.5E-3")));
        // DEL ve C1 karakterleri JSON'da kaçışsız yazılabilir
        assert_eq!(oku("\"\u{7f}\u{9b}\""), Ok(Deger::Metin("\u{7f}\u{9b}")));
    }

    #[test]
    fn kaydin_yalnizca_gereken_alanlari_kurulur() {
        let satir = r##"{"message":"Ödeme alınamadı","context":{"userId":2210,"sepet":[1,2,{"a":[3]}],"exception":{"class":"RuntimeException","trace":["#0 a"]}},"level":400,"level_name":"ERROR","channel":"local","datetime":"2026-10-24T09:02:13+00:00","extra":{"uid":"ab"}}"##;
        let tam = oku(satir).unwrap();
        let (secilen, _) = kayit_oku(satir).unwrap();
        // Seçilen alanlar tam okumadakiyle aynı; ötekiler hiç kurulmadı
        for ad in ["message", "level_name", "datetime"] {
            assert_eq!(secilen.alan(ad), tam.alan(ad), "{ad}");
        }
        fn istisna<'a>(deger: &Deger<'a>) -> Option<Deger<'a>> {
            deger
                .alan("context")
                .and_then(|baglam| baglam.alan("exception"))
                .cloned()
        }
        assert_eq!(istisna(&secilen), istisna(&tam));
        assert!(istisna(&secilen).is_some());
        for ad in ["level", "channel"] {
            assert_eq!(secilen.alan(ad), None, "{ad}");
        }
        assert_eq!(
            secilen.alan("context"),
            Some(&Deger::Nesne(vec![
                ("userId", Deger::Sayi("2210")),
                ("exception", istisna(&tam).unwrap())
            ]))
        );
        // Nesne olmayan bir kayıt: seçilecek alan yok
        assert_eq!(kayit_oku("[1,2]"), Ok((Deger::Yok, false)));
        assert_eq!(kayit_oku("5"), Ok((Deger::Yok, false)));
        // Bağlam nesne değilse içinden alan seçilmez
        let satir = r#"{"message":"m","context":[{"exception":1}]}"#;
        assert_eq!(kayit_oku(satir).unwrap().0.alan("context"), None);
    }

    #[test]
    fn metindeki_kullanici_baglamdan_ya_da_ekten_okunur() {
        for (metin, beklenen) in [
            (
                r#"{"userId":2210,"exception":"[object] (A(code: 0): x"#,
                Some("2210"),
            ),
            (r#"{"sepet":{"user_id":9},"userId":"a-7"}"#, Some("a-7")),
            (r#"{"user_id":5,"userId":6}"#, Some("6")),
            (r#"{"ip":"x"} {"user_id":7}"#, Some("7")),
            // İç içe bir nesnedeki numara başka birinin olabilir; mesajdaki metin kullanıcı değildir
            (r#"{"sepet":{"user_id":9}}"#, None),
            (r#"{"not":"\"userId\":5"}"#, None),
            (r#"{"userId":null}"#, None),
            (r#"{"userId":0}"#, None),
            (r#"{"user_id":""}"#, None),
            (r#"{"user_id":[1]}"#, None),
            (r#"{"userId":22"#, None),
            (
                r#"{"exception":"[object] (A(code: 0): \"userId\":5 at /a.php:7)"#,
                None,
            ),
            (r#"{"exception":"x","userId":5} "#, Some("5")),
            (r#"{"exception":"x"} {"user_id":5}"#, Some("5")),
            ("userId", None),
            ("", None),
        ] {
            assert_eq!(metindeki_kullanici(metin), beklenen, "{metin}");
        }
    }

    /// Dizinden aramak listeden aramakla aynı sonucu verir.
    #[test]
    fn genel_alanlarin_dizini() {
        for (ad, secim) in GENEL_ALANLAR {
            assert_eq!(genel_secim(ad), *secim, "{ad}");
            for baska in [&ad[1..], &ad[..ad.len() - 1], &[ad, "x"].concat()] {
                let beklenen = GENEL_ALANLAR.iter().find(|(ad, _)| *ad == baska);
                let beklenen = beklenen.map_or(Secim::Hicbiri, |&(_, secim)| secim);
                assert_eq!(genel_secim(baska), beklenen, "{baska}");
            }
        }
        for ad in ["", "ş", "service", "\u{1f600}"] {
            assert_eq!(genel_secim(ad), Secim::Hicbiri);
        }
    }

    #[test]
    fn json_oneki() {
        for (metin, beklenen) in [
            (r#"{"a":1} sonra"#, Onek::Tam(7)),
            (r#"  {"a":1}"#, Onek::Tam(9)),
            ("[] []", Onek::Tam(2)),
            (r#"{"a":[1,2]}x"#, Onek::Tam(11)),
            // Satır, değer bitmeden ama bir yanlışlık olmadan bitti
            (r#"{"a":"#, Onek::Yarim),
            (r#"{"a":"yarım"#, Onek::Yarim),
            (r#"{"a":12"#, Onek::Yarim),
            (r#"{"a":1."#, Onek::Yarim),
            (r#"{"a":[1,"#, Onek::Yarim),
            ("{", Onek::Yarim),
            // Geçersiz
            (r#"{"a" x"#, Onek::Gecersiz),
            (r#"{"a":1,}"#, Onek::Gecersiz),
            ("{'a':1}", Onek::Gecersiz),
            ("x", Onek::Gecersiz),
        ] {
            assert_eq!(onek(metin), beklenen, "{metin}");
        }
        // Derinlik sınırı geçilince geçersiz, metin bitmemişse bile
        assert_eq!(onek(&"[".repeat(1_000)), Onek::Gecersiz);
        assert_eq!(onek(&"[".repeat(EN_FAZLA_DERINLIK)), Onek::Yarim);
    }

    #[test]
    fn bozuk_satirin_tamamlanan_seviyesi_okunur() {
        let alan = |metin: &str, ad: &str| {
            bozuk_satir(metin)
                .unwrap_or_else(|| panic!("bozuk sayılmadı: {metin}"))
                .alan(ad)
                .map(serdeye)
        };
        let bas = r#"{"message":"x","context":{"level":100,"level_name":"DEBUG"},"level":400"#;
        assert_eq!(alan(bas, "level"), None); // 4001'in başı olabilirdi
        assert_eq!(alan(&format!("{bas},"), "level"), Some(Value::from(400)));
        let adli = format!(r#"{bas},"level_name":"ERROR","datetime":"2026"#);
        assert_eq!(alan(&adli, "level_name"), Some(Value::from("ERROR")));
        // Bağlamdaki aynı adlı alan kaydın seviyesi değildir
        assert_eq!(
            alan(r#"{"message":"x","context":{"level":100,"#, "level"),
            None
        );
        // Yarım bir satırın ardına yazılmış tam bir satır
        assert_eq!(
            alan(&format!(r#"{bas},"lev{bas}"#), "level"),
            Some(Value::from(400))
        );
        for gecerli in ["{}", r#"{"message":"x"}  "#, "[1]"] {
            assert_eq!(bozuk_satir(gecerli), None, "{gecerli}");
        }
        assert_eq!(bozuk_satir("düz metin"), None);
    }

    #[test]
    fn ayni_anahtardan_ilki_alinir() {
        let deger = oku(r#"{"a":1,"a":2}"#).unwrap();
        assert_eq!(deger.alan("a"), Some(&Deger::Sayi("1")));
    }

    #[test]
    fn derinlik_sinirli() {
        let ic_ice = |derinlik: usize| format!("{}{}", "[".repeat(derinlik), "]".repeat(derinlik));
        assert!(oku(&ic_ice(EN_FAZLA_DERINLIK)).is_ok());
        assert_eq!(
            oku(&ic_ice(EN_FAZLA_DERINLIK + 1)),
            Err(OkumaHatasi {
                konum: EN_FAZLA_DERINLIK,
                neden: "iç içe çok fazla dizi ya da nesne var"
            })
        );
        // Sınır olmasa bu satır yığını taşırıp programı çökertirdi
        assert!(oku(&"[".repeat(1_000_000)).is_err());
        // Nesneler de sayılır
        let ic_ice_nesne =
            |derinlik: usize| format!("{}1{}", r#"{"a":"#.repeat(derinlik), "}".repeat(derinlik));
        assert!(oku(&ic_ice_nesne(EN_FAZLA_DERINLIK)).is_ok());
        assert!(oku(&ic_ice_nesne(EN_FAZLA_DERINLIK + 1)).is_err());
    }

    #[test]
    fn serde_json_ile_ayni_sonuc() {
        // Elle seçilmiş metinler: ikisi de kabul etmeli ya da ikisi de reddetmeli; kabul
        // ettiklerinde aynı değeri okumalı
        for metin in [
            r#"{"message":"a","context":{"b":[1,2.5,-3e2,{"c":null}]},"level":200}"#,
            r#"["\"\\\/\b\f\n\r\t", "\u00e7\ud83d\ude80", "İstanbul ğüşıöç"]"#,
            "  [ ]  ",
            "-0",
            "123456789012345678901234567890",
            r#"{"":""}"#,
            "[1,]",
            "{,}",
            "[01]",
            r#""\'""#,
            "\"\t\"",
            "[\"a\"]x",
            "{\"a\":1}}",
            "\u{feff}{}",
            "[-]",
            "[1.e5]",
            "[.1]",
            "nan",
            "[Infinity]",
        ] {
            let bizimki = oku(metin);
            let serdeninki = serde_json::from_str::<Value>(metin);
            assert_eq!(bizimki.is_ok(), serdeninki.is_ok(), "{metin:?}");
            if let (Ok(bizimki), Ok(serdeninki)) = (bizimki, serdeninki) {
                assert_eq!(serdeye(&bizimki), serdeninki, "{metin:?}");
            }
        }
        // Bilinen iki fark, ikisi de RFC'ye göre geçerli metinlerde. serde_json f64'e sığmayan
        // bir sayıyı f64'e çevirmeye çalıştığı için reddeder; bu okuyucu sayıları çevirmez.
        // Eşi olmayan bir vekil kaçışını serde_json reddeder; bu okuyucu � olarak okur.
        for metin in ["1E400", r#""\ud800""#, r#""a\udc00b""#] {
            assert!(oku(metin).is_ok(), "{metin}");
            assert!(serde_json::from_str::<Value>(metin).is_err(), "{metin}");
        }
        assert_eq!(
            oku(r#""a\udc00b""#).map(|deger| serdeye(&deger)),
            Ok(Value::String("a\u{FFFD}b".to_string()))
        );

        // Derinlik sınırı da aynı: 127 düzey okunur, 128 reddedilir
        for derinlik in [EN_FAZLA_DERINLIK, EN_FAZLA_DERINLIK + 1] {
            let metin = format!("{}{}", "[".repeat(derinlik), "]".repeat(derinlik));
            assert_eq!(
                oku(&metin).is_ok(),
                serde_json::from_str::<Value>(&metin).is_ok(),
                "{derinlik}"
            );
        }
        assert_eq!(EN_FAZLA_DERINLIK, 127);
    }

    /// Sözde rastgele (her çalışmada aynı) iç içe JSON değerleri üretir. Metinlerde tırnak,
    /// ters bölü, kontrol karakterleri, Türkçe harfler ve emoji vardır.
    fn rastgele_deger(sonraki: &mut impl FnMut(u64) -> u64, derinlik: usize) -> Value {
        let turu = if derinlik > 3 { sonraki(4) } else { sonraki(6) };
        match turu {
            0 => Value::Null,
            1 => Value::Bool(sonraki(2) == 1),
            2 => match sonraki(3) {
                0 => Value::from(sonraki(1_000_000) as i64 - 500_000),
                1 => Value::from(sonraki(1_000_000) as f64 / 64.0 - 7_000.0),
                _ => Value::from(u64::MAX - sonraki(1_000)),
            },
            3 => Value::String(rastgele_metin(sonraki)),
            4 => Value::Array(
                (0..sonraki(5))
                    .map(|_| rastgele_deger(sonraki, derinlik + 1))
                    .collect(),
            ),
            _ => Value::Object(
                (0..sonraki(5))
                    .map(|_| {
                        (
                            rastgele_metin(sonraki),
                            rastgele_deger(sonraki, derinlik + 1),
                        )
                    })
                    .collect(),
            ),
        }
    }

    fn rastgele_metin(sonraki: &mut impl FnMut(u64) -> u64) -> String {
        const HARFLER: [char; 16] = [
            'a', 'Z', '0', ' ', '"', '\\', '/', '\n', '\t', '\u{1}', '\u{1f}', '\u{7f}', 'ç', 'İ',
            '🚀', '\u{2028}',
        ];
        (0..sonraki(12))
            .map(|_| HARFLER[sonraki(HARFLER.len() as u64) as usize])
            .collect()
    }

    #[test]
    fn rastgele_degerler_geri_okunur() {
        let mut tohum: u64 = 2026;
        let mut sonraki = |ust: u64| {
            tohum = tohum
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (tohum >> 33) % ust
        };
        for _ in 0..2_000 {
            let deger = rastgele_deger(&mut sonraki, 0);
            // serde_json yazar, biz okuruz: aynı değer çıkmalı. İki yazılışı da dene: sıkışık
            // ve girintili (satır sonları ve boşluklarla)
            for metin in [
                serde_json::to_string(&deger).unwrap(),
                serde_json::to_string_pretty(&deger).unwrap(),
            ] {
                let okunan = oku(&metin).unwrap_or_else(|hata| panic!("{hata}: {metin}"));
                assert_eq!(serdeye(&okunan), deger, "{metin}");
                // Seçerek okuma da aynı metni kabul eder; tam değerin metni de bir önektir
                assert!(kayit_oku(&metin).is_ok(), "{metin}");
                assert_eq!(onek(&metin), Onek::Tam(metin.len()), "{metin}");
            }
        }
    }
}
