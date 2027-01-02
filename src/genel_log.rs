//! Laravel'in yazmadığı ama sunucusunda ya da çevresinde bulunan logların satırları. Kullanıcının
//! biçimi tanıtması gerekmez.
//!
//! - **Erişim logu** (nginx'in `combined`'ı, Apache'nin `common` ve `combined`'ı):
//!   `203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] "GET /siparis/15?a=1 HTTP/1.1" 500 12 ...`
//! - **nginx'in hata logu**: `2026/12/29 10:00:01 [error] 12#12: *5 connect() failed ..., client: ...`
//! - **JSON nesnelerinden oluşan loglar**, bir zaman ve bir mesaj alanı varsa. Alanların adları
//!   yaygın kütüphanelerinkidir (`ZAMAN`, `MESAJ`, `SEVIYE`). Nesne birden çok satıra yayılmış
//!   olabilir (`json_blok`).
//! - **syslog** (`syslog` modülü).
//! - **Zamanı ve seviyesi yazan metin logları** (`metin_logu`): PHP, Apache'nin hata logu, Java, Python.
//!   Yalnızca saat yazıyorlarsa günü dosyanın tarihinden bulunur (`saatli`). Go'nun `log` paketi seviye
//!   yazmaz, zamanının yazılışından tanınır.
//! - **`anahtar=değer` çiftleri** (`logfmt`).
//!
//! Bu satırlar bir Laravel kaydının içinde de geçebilir (bir istek gövdesi, bir komutun çıktısı).
//! Bu yüzden yalnızca Laravel'in hiçbir kaydı okunmamışken denenirler (`kayit::Baglam`).
//!
//! **Erişim logunun mesajı** yöntem ve yoldur: `GET /siparis/15`. Yolun `?`'den sonrası atılır:
//! hem her istekte başkadır hem de jeton ve e-posta taşır. Sunucunun yanıtı 400 ve üstüyse kaydın
//! hata sınıfı `HTTP 500` gibi durumudur: aynı yolun 404'leri ve 500'leri ayrı satırlardır. Seviye
//! logda yazmaz, durumdan çıkarılır (`durum_seviyesi`).

use std::borrow::Cow;

use crate::artisan;
use crate::datetime::{self, DateTime};
use crate::istek_logu;
use crate::json_okuyucu::{self, Deger};
use crate::kayit::Seviye;
use crate::logfmt;
use crate::metin_logu;
use crate::satir_bicimi::seviye_oku;
use crate::syslog;
use crate::yilsiz;

/// Bir satırdan okunan kayıt.
#[derive(Debug, Clone, PartialEq)]
pub struct GenelKayit<'a> {
    /// İç biçimde: `2026-12-29 10:00:01+03:00`.
    pub zaman: Cow<'a, str>,
    pub seviye: Seviye,
    /// JSON'da çok satırlı olabilir.
    pub mesaj: Cow<'a, str>,
    /// Erişim logunda, sunucunun yanıtı bir hataysa durumu: 400–599.
    pub hata_durumu: Option<u16>,
    /// Seviye yazıyordu ama tanınmadı; kayıt INFO sayıldı.
    pub taninmayan_seviye: bool,
    /// Ardından gelen satırlar bu kaydın yığın izi olabilir.
    pub devamli: bool,
    /// Metin alttaki satırda; `mesaj` yalnızca modülün adı (.NET) ya da isteğin etiketleridir
    /// (Rails).
    pub metin_altta: bool,
    /// Kaydın bir alanında yazan yığın izi (JSON).
    pub yigin: Option<Cow<'a, str>>,
    /// Laravel'in ya da PHP'nin syslog'a yazdığı bir kaydın geri kalanı.
    pub syslog: Option<syslog::Ek<'a>>,
    /// Laravel'in syslog'a JSON olarak yazdığı kaydın istisnası.
    pub json_istisna: Option<Deger<'a>>,
    /// Onun kullanıcısının özeti (`Kayit::kullanici`).
    pub json_kullanici: Option<u64>,
    /// `Kayit::gizli_metin`.
    pub gizli_metin: Cow<'a, str>,
}

impl<'a> GenelKayit<'a> {
    /// Yalnızca zamanı bilinen, mesajı boş bir INFO kaydı.
    pub fn yeni(zaman: Cow<'a, str>) -> Self {
        GenelKayit {
            zaman,
            seviye: Seviye::Info,
            mesaj: Cow::Borrowed(""),
            hata_durumu: None,
            taninmayan_seviye: false,
            devamli: false,
            metin_altta: false,
            yigin: None,
            syslog: None,
            json_istisna: None,
            json_kullanici: None,
            gizli_metin: Cow::Borrowed(""),
        }
    }

    /// Satırdan ödünç almayan, ardından gelecekler atılmış kopyası.
    pub fn sahiplen(self) -> GenelKayit<'static> {
        GenelKayit {
            zaman: Cow::Owned(self.zaman.into_owned()),
            mesaj: Cow::Owned(self.mesaj.into_owned()),
            seviye: self.seviye,
            yigin: self.yigin.map(|yigin| Cow::Owned(yigin.into_owned())),
            hata_durumu: self.hata_durumu,
            taninmayan_seviye: self.taninmayan_seviye,
            devamli: self.devamli,
            metin_altta: self.metin_altta,
            syslog: None,
            json_istisna: None,
            json_kullanici: None,
            gizli_metin: Cow::Owned(self.gizli_metin.into_owned()),
        }
    }
}

/// Satır bu loglardan birinin kaydıysa kayıt. `tarih`: log en geç ne zaman yazıldı (`syslog`).
pub fn ayristir(satir: &str, tarih: Option<DateTime>) -> Option<GenelKayit<'_>> {
    match satir.as_bytes().first()? {
        b'{' => json_satiri(satir),
        b'0'..=b'9' => nginx_hatasi(satir)
            .or_else(|| metin_logu::ayristir(satir))
            .or_else(|| erisim(satir))
            .or_else(|| syslog::ayristir(satir, tarih))
            .or_else(|| metin_logu::ender(satir))
            .or_else(|| istek_logu::ayristir(satir))
            .or_else(|| yilsiz::ayristir(satir, tarih)),
        b'[' => metin_logu::ayristir(satir)
            .or_else(|| istek_logu::ayristir(satir))
            .or_else(|| artisan::ayristir(satir)),
        b' ' => artisan::ayristir(satir).or_else(|| digerleri(satir, tarih)),
        _ => digerleri(satir, tarih),
    }
}

/// Bir servisin syslog'a, kendi dosyasındaki gibi zamanı ve seviyesiyle yazdığı satır. Zamanını
/// kullanan olmaz: kaydınki syslog'unkidir.
pub fn servis_satiri(metin: &str) -> Option<GenelKayit<'_>> {
    // Çoğu mesaj bunların hiçbiri değildir: `contains`, satırı ayırmayı denemekten çabuktur
    let istek = || {
        metin
            .contains("] \"")
            .then(|| servisin_istegi(metin))
            .flatten()
    };
    match metin.as_bytes().first()? {
        b'0'..=b'9' => nginx_hatasi(metin)
            .or_else(|| metin_logu::seviyeli(metin))
            .or_else(istek)
            .or_else(|| metin_logu::redis(metin)),
        b'[' => metin_logu::seviyeli(metin),
        // klog yılı yazmaz: herhangi bir yıl
        _ => logfmt::seviyeli(metin)
            .or_else(|| metin_logu::seviyeli(metin))
            .or_else(istek)
            .or_else(|| yilsiz::ayristir(metin, DateTime::from_parts(2028, 1, 1, 0, 0, 0))),
    }
}

/// Rakamla ya da parantezle başlamayan satırlar. Adres yerine makine adı ya da IPv6 (`::1`) de
/// olabilir.
fn digerleri(satir: &str, tarih: Option<DateTime>) -> Option<GenelKayit<'_>> {
    syslog::ayristir(satir, tarih)
        .or_else(|| logfmt::ayristir(satir))
        .or_else(|| erisim(satir))
        .or_else(|| metin_logu::ayristir(satir))
        .or_else(|| istek_logu::ayristir(satir))
        .or_else(|| yilsiz::ayristir(satir, tarih))
}

/// Bir sunucunun syslog'a yazdığı erişim kaydı. Mesajında bir erişim satırını alıntılayanın
/// (`okunamadı: 203.0.113.5 - - [...`) kendi mesajı kalır.
fn servisin_istegi(metin: &str) -> Option<GenelKayit<'_>> {
    let (kim, _) = metin.split_once(" [")?;
    match kim.split(' ').collect::<Vec<_>>()[..] {
        [_, "-", _] => erisim(metin),
        [site, _, "-", _] if !site.ends_with(':') => erisim(metin),
        _ => None,
    }
}

/// Mesajı olmayan bir isteğin (boş ya da HTTP olmayan bir satır; ör. 80. kapıya gelen TLS) mesajı.
const GECERSIZ_ISTEK: &str = "invalid request";

fn erisim(satir: &str) -> Option<GenelKayit<'_>> {
    let (kim, kalan) = satir.split_once(" [")?;
    // `adres kimlik kullanıcı`; Apache'nin `vhost_combined`'ında önünde site adı da vardır
    if kim.split(' ').count() < 3 || kim.contains('"') {
        return None;
    }
    let (zaman, kalan) = kalan.split_once("] \"")?;
    let (istek, kalan) = kalan.split_at(tirnak_sonu(kalan)?);
    // `" 500 12`: durum ve gövdenin boyu (`-` olabilir)
    let mut alanlar = kalan.strip_prefix("\" ")?.split(' ');
    let durum = alanlar.next().filter(|durum| durum.len() == 3)?;
    let durum: u16 = durum.parse().ok().filter(|d| (100..=599).contains(d))?;
    let boy = alanlar.next()?;
    if boy != "-" && (boy.is_empty() || !boy.bytes().all(|bayt| bayt.is_ascii_digit())) {
        return None;
    }
    Some(istek_kaydi(Cow::Owned(erisim_zamani(zaman)?), istek, durum))
}

/// Bir isteğin kaydı: `istek` `GET /siparis/15?a=1 HTTP/1.1` ya da yalnızca yöntem ve yol.
#[inline]
pub fn istek_kaydi<'a>(zaman: Cow<'a, str>, istek: &'a str, durum: u16) -> GenelKayit<'a> {
    GenelKayit {
        seviye: durum_seviyesi(durum),
        mesaj: istegin_mesaji(istek),
        hata_durumu: (durum >= 400).then_some(durum),
        ..GenelKayit::yeni(zaman)
    }
}

/// `29/Dec/2026:10:00:01 +0300` → `2026-12-29 10:00:01+0300`. Her satırda okunduğu ve her alanın
/// yeri belli olduğu için `TimeFormat` yerine elle: rakamları ve takvimi `is_record_time` denetler.
fn erisim_zamani(metin: &str) -> Option<String> {
    if metin.len() == 20 {
        return bosluklu_erisim_zamani(metin);
    }
    if metin.len() != 26 || !metin.is_ascii() || &metin[20..21] != " " {
        return None;
    }
    let ay = syslog::ay_no(&metin.as_bytes()[3..6])?;
    if &metin[2..3] != "/" || &metin[6..7] != "/" || &metin[11..12] != ":" {
        return None;
    }
    let (gun, yil, saat, dilim) = (&metin[..2], &metin[7..11], &metin[12..20], &metin[21..]);
    let zaman = format!("{yil}-{ay:02}-{gun} {saat}{dilim}");
    datetime::is_record_time(&zaman).then_some(zaman)
}

/// Metinde kaçışsız ilk `"`'ın yeri: nginx tırnağı `\x22`, Apache `\"` diye yazar.
fn tirnak_sonu(metin: &str) -> Option<usize> {
    let mut kacis = false;
    metin.bytes().position(|bayt| {
        let son = bayt == b'"' && !kacis;
        kacis = bayt == b'\\' && !kacis;
        son
    })
}

/// Python'un sunucularının (Flask) `29/Dec/2026 10:00:01`i.
#[cold]
fn bosluklu_erisim_zamani(metin: &str) -> Option<String> {
    let (zaman, kalan) = metin_logu::zaman_oku(metin)?;
    kalan.is_empty().then(|| zaman.into_owned())
}

/// Sunucunun hatası (5xx) ERROR, istemcininki (4xx) WARNING, gerisi INFO.
fn durum_seviyesi(durum: u16) -> Seviye {
    match durum {
        500.. => Seviye::Error,
        400.. => Seviye::Warning,
        _ => Seviye::Info,
    }
}

/// `GET /siparis/15?a=1 HTTP/1.1` → `GET /siparis/15`
fn istegin_mesaji(istek: &str) -> Cow<'_, str> {
    let mesaj = || {
        let (yontem, kalan) = istek.split_once(' ')?;
        let yontem_mi = (3..=16).contains(&yontem.len())
            && yontem.bytes().all(|bayt| bayt.is_ascii_uppercase());
        // HTTP/0.9'da sürüm yazmaz
        let hedef = kalan.split_once(" HTTP/").map_or(kalan, |(hedef, _)| hedef);
        let yol = hedef.split(['?', '#']).next()?;
        (yontem_mi && !yol.is_empty()).then(|| &istek[..yontem.len() + 1 + yol.len()])
    };
    Cow::Borrowed(mesaj().unwrap_or(GECERSIZ_ISTEK))
}

/// `2026/12/29 10:00:01 [error] 12#12: *5 mesaj, client: 203.0.113.7, server: ..., request: "..."`
///
/// `, client: `'tan sonrası isteğin bilgileridir, her satırda başkadır: mesaja katılmaz.
fn nginx_hatasi(satir: &str) -> Option<GenelKayit<'_>> {
    let (zaman, kalan) = satir.split_at_checked(19)?;
    let (seviye, kalan) = kalan.strip_prefix(" [")?.split_once("] ")?;
    let seviye = seviye_oku(seviye)?;
    // Süreç ve iş parçacığı, varsa bağlantının numarası
    let (surec, mut mesaj) = kalan.split_once(": ")?;
    let (surec, parcacik) = surec.split_once('#')?;
    let sayi = |metin: &str| !metin.is_empty() && metin.bytes().all(|bayt| bayt.is_ascii_digit());
    if !sayi(surec) || !sayi(parcacik) {
        return None;
    }
    if let Some((baglanti, geri)) = mesaj.split_once(' ')
        && baglanti.strip_prefix('*').is_some_and(sayi)
    {
        mesaj = geri;
    }
    let mut zaman = zaman.to_owned();
    if zaman.get(4..5) != Some("/") || zaman.get(7..8) != Some("/") {
        return None;
    }
    zaman.replace_range(4..5, "-");
    zaman.replace_range(7..8, "-");
    if !datetime::is_record_time(&zaman) {
        return None;
    }
    let mesaj = mesaj.split(", client: ").next().unwrap_or(mesaj);
    if let Some(metin) = mesaj.strip_prefix("FastCGI sent in stderr: \"")
        && let Some((seviye, mesaj, ek)) = syslog::fastcgi(metin)
    {
        return Some(GenelKayit {
            seviye,
            mesaj,
            devamli: true,
            syslog: Some(ek),
            ..GenelKayit::yeni(Cow::Owned(zaman))
        });
    }
    Some(GenelKayit {
        seviye,
        mesaj: Cow::Borrowed(mesaj.trim()),
        ..GenelKayit::yeni(Cow::Owned(zaman))
    })
}

/// Alanların adları, denendikleri sırayla. `json_okuyucu::GENEL_ALANLAR`da da olmalılar.
///
/// `time`: logrus, slog, pino, bunyan; `ts`: zap; `timestamp`: structlog, winston, Google Cloud;
/// `@timestamp`: Logstash ve Elastic; `asctime`: Python; `@t`: Serilog; büyük harfle başlayanlar .NET
/// ve OpenTelemetry; `time_iso8601`, `time_local`: nginx; `__REALTIME_TIMESTAMP`, `MESSAGE`: systemd;
/// `short_message`: GELF; `textPayload`: Google Cloud; `error_severity`: PostgreSQL.
pub const ZAMAN: [&str; 11] = [
    "time",
    "timestamp",
    "@timestamp",
    "ts",
    "datetime",
    "asctime",
    "@t",
    "Timestamp",
    "time_iso8601",
    "time_local",
    "__REALTIME_TIMESTAMP",
];
pub const MESAJ: [&str; 12] = [
    "message",
    "msg",
    "event",
    "@m",
    "@mt",
    "Message",
    "RenderedMessage",
    "MessageTemplate",
    "MESSAGE",
    "short_message",
    "Body",
    "textPayload",
];
pub const SEVIYE: [&str; 11] = [
    "level",
    "severity",
    "levelname",
    "level_name",
    "log.level",
    "lvl",
    "@l",
    "Level",
    "LogLevel",
    "SeverityText",
    "error_severity",
];
/// Yığın izinin metni. `exc_info`: Python; `exception`: structlog; `stack_trace`: Logback ve
/// Log4j'nin JSON'u; `error.stack_trace`: Elastic; `@x`: Serilog; `stack`: winston;
/// `stacktrace`: zap.
const YIGIN: [&str; 8] = [
    "exc_info",
    "exception",
    "stack_trace",
    "error.stack_trace",
    "@x",
    "Exception",
    "stack",
    "stacktrace",
];
/// İstisnayı bir nesne olarak yazanlar: `err`: pino ve bunyan; `error`: winston, Datadog;
/// `exception`: Ruby'nin semantic_logger'ı.
const ISTISNA: [&str; 3] = ["err", "error", "exception"];
const ISTISNA_SINIFI: [&str; 4] = ["type", "class", "name", "kind"];
const ISTISNA_YIGINI: [&str; 4] = ["stack", "stack_trace", "stacktrace", "backtrace"];

/// systemd'nin günlüğündeki bir kaydın alanları: `MESSAGE`ı başkaları da yazar.
const GUNLUK: [&str; 4] = [
    "PRIORITY",
    "SYSLOG_IDENTIFIER",
    "__REALTIME_TIMESTAMP",
    "_PID",
];

/// Bir zamanı ve bir mesajı olan JSON nesnesi.
pub fn json_satiri(satir: &str) -> Option<GenelKayit<'_>> {
    let (deger, gizli) = json_okuyucu::genel_oku(satir).ok()?;
    let kayit = match ZAMAN.iter().find_map(|ad| zaman_oku(deger.alan(ad)?)) {
        Some(zaman) => json_kaydi(&deger, zaman)?.0,
        None => mongodb(&deger)?,
    };
    Some(gizli_metinli(kayit, satir, gizli))
}

fn gizli_metinli<'a>(kayit: GenelKayit<'a>, json: &'a str, gizli: bool) -> GenelKayit<'a> {
    GenelKayit {
        gizli_metin: Cow::Borrowed(if gizli { json } else { "" }),
        ..kayit
    }
}

/// syslog'daki bir mesajın tamamı seviyesi yazan bir JSON nesnesiyse kayıt. Zamanı syslog'unkidir.
pub fn syslogdaki_json<'a>(metin: &'a str, zaman: &Cow<'a, str>) -> Option<GenelKayit<'a>> {
    let (deger, gizli) = json_okuyucu::genel_oku(metin).ok()?;
    let (kayit, seviyeli) = json_kaydi(&deger, zaman.clone())?;
    let kayit = match seviyeli {
        true => kayit,
        false => GenelKayit {
            zaman: zaman.clone(),
            ..mongodb(&deger)?
        },
    };
    Some(gizli_metinli(kayit, metin, gizli))
}

/// Zamanı bilinen bir JSON nesnesinin kaydı; seviyesi yazıyor muydu?
fn json_kaydi<'a>(deger: &Deger<'a>, zaman: Cow<'a, str>) -> Option<(GenelKayit<'a>, bool)> {
    let bulunan = (MESAJ.iter()).find_map(|ad| Some((*ad, deger.alan(ad)?.metin()?)));
    let (mesajin_adi, mesaj) = match bulunan {
        Some((ad, mesaj)) => (ad, Some(mesaj)),
        None => ("", bulut(deger)),
    };
    // Sunucuların istek kayıtları: mesaj ya yoktur ya da hepsinde aynıdır
    if mesaj
        .as_ref()
        .is_none_or(|m| m.is_empty() || m == "handled request")
        && let Some((istek, durum)) = json_istegi(deger)
    {
        let kayit = istek_kaydi(Cow::Borrowed(""), &istek, durum).sahiplen();
        return Some((GenelKayit { zaman, ..kayit }, true));
    }
    let mesaj = match mesaj? {
        bos if bos.is_empty() => kuyruk_isi(deger).unwrap_or(bos),
        mesaj => mesaj,
    };
    let seviye = SEVIYE
        .iter()
        .find_map(|ad| deger.alan(ad))
        .or_else(|| deger.alan("log")?.alan("level"));
    let onem = match mesajin_adi {
        "MESSAGE" => deger.alan("PRIORITY").and_then(onem),
        "short_message" => deger.alan("level").and_then(onem),
        _ => None,
    };
    let okunan = onem.map(Some).or_else(|| seviye.map(json_seviyesi));
    // systemd'nin günlüğü: programın adı ayrı bir alandadır
    if mesajin_adi == "MESSAGE" && GUNLUK.iter().any(|ad| deger.alan(ad).is_some()) {
        let program = deger.alan("SYSLOG_IDENTIFIER").and_then(Deger::metin);
        let oncelik = okunan.flatten();
        let kayit = syslog::gunluk_kaydi(zaman, oncelik, &program.unwrap_or_default(), &mesaj)?;
        return Some((kayit, oncelik.is_some()));
    }
    let kayit = GenelKayit {
        // Serilog olağan seviyeyi yazmaz; yazılı olup da tanınmayan da INFO sayılır, ama sayılır
        seviye: okunan.flatten().unwrap_or(Seviye::Info),
        mesaj,
        taninmayan_seviye: okunan == Some(None),
        yigin: YIGIN
            .iter()
            .find_map(|ad| deger.alan(ad)?.metin())
            .or_else(|| {
                ISTISNA
                    .iter()
                    .find_map(|ad| istisna_nesnesi(deger.alan(ad)?))
            }),
        ..GenelKayit::yeni(zaman)
    };
    Some((kayit, okunan.flatten().is_some()))
}

/// `queue:work --json`: mesaj yalnızca bir istisna varsa doludur. Boşsa `artisan`daki gibi yazılır:
/// `{"job":"App\\Jobs\\OdemeAl","status":"success","message":"",...}` → `success:App\Jobs\OdemeAl`
fn kuyruk_isi<'a>(deger: &Deger<'a>) -> Option<Cow<'a, str>> {
    let (durum, is) = (deger.alan("status")?.metin()?, deger.alan("job")?.metin()?);
    (!durum.is_empty() && !is.is_empty()).then(|| Cow::Owned([&*durum, ":", &*is].concat()))
}

/// systemd'nin `PRIORITY`si ve GELF'in `level`ı: syslog'un önem derecesi.
fn onem(deger: &Deger<'_>) -> Option<Seviye> {
    let (Deger::Metin(sayi) | Deger::Sayi(sayi)) = deger else {
        return None;
    };
    syslog::onem_seviyesi(sayi.parse().ok()?)
}

/// Google Cloud'un yapısal mesajı: `"jsonPayload":{"message":"..."}`
fn bulut<'a>(deger: &Deger<'a>) -> Option<Cow<'a, str>> {
    let ic = deger.alan("jsonPayload")?;
    ic.alan("message").or_else(|| ic.alan("msg"))?.metin()
}

/// MongoDB: `{"t":{"$date":"..."},"s":"E","c":"NETWORK","id":5,"ctx":"conn1","msg":"..."}`
fn mongodb<'a>(deger: &Deger<'a>) -> Option<GenelKayit<'a>> {
    let zaman = zaman_oku(deger.alan("t")?.alan("$date")?)?;
    let (bilesen, mesaj) = (deger.alan("c")?.metin()?, deger.alan("msg")?.metin()?);
    let seviye = match deger.alan("s")?.ham_metin()? {
        "F" => Seviye::Critical,
        "E" => Seviye::Error,
        "W" => Seviye::Warning,
        "I" => Seviye::Info,
        _ => Seviye::Debug,
    };
    Some(GenelKayit {
        seviye,
        mesaj: Cow::Owned([&bilesen, ": ", &*mesaj].concat()),
        ..GenelKayit::yeni(zaman)
    })
}

/// Bir sunucunun JSON'a yazdığı istek ve durumu: Caddy (`request` bir nesne), Traefik
/// (`RequestMethod`), nginx'in kendi değişken adlarıyla yazılan `log_format`ı.
fn json_istegi(deger: &Deger<'_>) -> Option<(String, u16)> {
    let alan = |adlar: &[&str]| adlar.iter().find_map(|ad| deger.alan(ad));
    let durum = match alan(&["status", "DownstreamStatus"])? {
        Deger::Metin(durum) | Deger::Sayi(durum) => durum.parse().ok()?,
        _ => return None,
    };
    if !(100..=599).contains(&durum) {
        return None;
    }
    let istek = deger.alan("request");
    if let Some(istek) = istek.and_then(Deger::metin) {
        return Some((istek.into_owned(), durum));
    }
    let (yontem, yol) = match istek {
        Some(istek) => (istek.alan("method")?, istek.alan("uri")?),
        None => (
            alan(&["request_method", "RequestMethod"])?,
            alan(&["request_uri", "uri", "RequestPath"])?,
        ),
    };
    Some(([&yontem.metin()?, " ", &*yol.metin()?].concat(), durum))
}

/// `{"type":"TypeError","message":"...","stack":"..."}`: yığın izinin metni. Çerçeveler bir dizi de
/// olabilir. İz sınıfla başlamıyorsa sınıf önüne eklenir.
fn istisna_nesnesi<'a>(deger: &Deger<'a>) -> Option<Cow<'a, str>> {
    let yigin = ISTISNA_YIGINI.iter().find_map(|ad| {
        let deger = deger.alan(ad)?;
        deger.metin().or_else(|| {
            let satirlar: Vec<_> = deger.ogeler()?.iter().filter_map(Deger::metin).collect();
            (!satirlar.is_empty()).then(|| Cow::Owned(satirlar.join("\n")))
        })
    })?;
    match ISTISNA_SINIFI.iter().find_map(|ad| deger.alan(ad)?.metin()) {
        Some(sinif) if !sinif.is_empty() && !yigin.starts_with(&*sinif) => {
            Some(Cow::Owned([&sinif, ":\n", &*yigin].concat()))
        }
        _ => Some(yigin),
    }
}

fn json_seviyesi(deger: &Deger<'_>) -> Option<Seviye> {
    match deger {
        Deger::Metin(ad) => seviye_oku(ad),
        // pino ve bunyan; Monolog'un sayıları `seviye_oku`dadır
        Deger::Sayi(sayi) => match *sayi {
            "10" | "20" => Some(Seviye::Debug),
            "30" => Some(Seviye::Info),
            "40" => Some(Seviye::Warning),
            "50" => Some(Seviye::Error),
            "60" => Some(Seviye::Critical),
            sayi => seviye_oku(sayi),
        },
        _ => None,
    }
}

/// ISO 8601 benzeri bir metin, 1970'ten bu yana geçen süre ya da metin loglarındaki gibi bir zaman
/// (PostgreSQL ve Ruby: `2026-12-29 10:00:01 UTC`).
fn zaman_oku<'a>(deger: &Deger<'a>) -> Option<Cow<'a, str>> {
    match deger {
        // Başı rakam olan her metin bir tarih değildir: `"1798538400000000"`
        Deger::Metin(metin) => metin_zamani(metin)
            .or_else(|| unix_zamani(metin).map(Cow::Owned))
            .or_else(|| erisim_zamani(metin).map(Cow::Owned))
            .or_else(|| {
                let (zaman, kalan) = metin_logu::zaman_oku(metin)?;
                kalan.is_empty().then_some(zaman)
            }),
        Deger::Sayi(sayi) => unix_zamani(sayi).map(Cow::Owned),
        _ => None,
    }
}

/// ISO 8601 benzeri bir metin, iç biçimde.
pub fn metin_zamani(metin: &str) -> Option<Cow<'_, str>> {
    if datetime::is_record_time(metin) {
        return Some(Cow::Borrowed(metin));
    }
    // Python kesri virgülle yazar: `10:00:01,123`
    let nokta = metin.replacen(',', ".", 1);
    datetime::is_record_time(&nokta).then_some(Cow::Owned(nokta))
}

/// Saniye, milisaniye, mikrosaniye ya da nanosaniye: hangisi olduğu büyüklüğünden bellidir. 2001
/// ile 5138 arasındaki her an tek bir birimle yazılmış olabilir. Daha küçük bir sayı (`"time": 12`)
/// bir süredir, zaman değil.
pub fn unix_zamani(sayi: &str) -> Option<String> {
    let sayi: f64 = sayi.parse().ok()?;
    let saniye = [1.0, 1e3, 1e6, 1e9]
        .into_iter()
        .map(|birim| sayi / birim)
        .find(|saniye| (1e9..1e11).contains(saniye))?;
    // Aralık denetlendi: çevrim taşmaz
    Some(format!("{}Z", DateTime::from_epoch_seconds(saniye as i64)))
}

#[cfg(test)]
mod testler {
    use super::*;

    /// `(zaman, seviye, mesaj, hata durumu)`
    fn oku(satir: &str) -> Option<(String, Seviye, String, Option<u16>)> {
        ayristir(satir, None).map(|kayit| {
            assert!(datetime::is_record_time(&kayit.zaman), "{}", kayit.zaman);
            (
                kayit.zaman.into_owned(),
                kayit.seviye,
                kayit.mesaj.into_owned(),
                kayit.hata_durumu,
            )
        })
    }

    fn erisim_satiri(istek: &str, durum: &str) -> String {
        format!(
            r#"203.0.113.7 - ali [29/Dec/2026:10:00:01 +0300] "{istek}" {durum} 512 "https://x.test/?t=1" "Mozilla/5.0""#
        )
    }

    #[test]
    fn kuyruk_iscisinin_json_satirlari() {
        for (durum, metin, mesaj) in [
            (r#""starting""#, "", r"starting:App\Jobs\OdemeAl"),
            (r#""success""#, "", r"success:App\Jobs\OdemeAl"),
            (r#""failed""#, "Kart reddedildi", "Kart reddedildi"),
            // Kuyruk satırı değil
            ("200", "", ""),
            (r#""""#, "", ""),
        ] {
            let satir = format!(
                r#"{{"level":"info","id":"7","job":"App\\Jobs\\OdemeAl","status":{durum},"message":"{metin}","timestamp":"2026-12-29T10:00:01.123456Z"}}"#
            );
            assert_eq!(oku(&satir).unwrap().2, mesaj, "{satir}");
        }
    }

    #[test]
    fn erisim_logunun_seviyesi_durumdan_gelir() {
        for (durum, seviye, hata) in [
            ("200", Seviye::Info, None),
            ("101", Seviye::Info, None),
            ("302", Seviye::Info, None),
            ("404", Seviye::Warning, Some(404)),
            // nginx'in kendi durumu: istemci beklemeden kapattı
            ("499", Seviye::Warning, Some(499)),
            ("500", Seviye::Error, Some(500)),
            ("599", Seviye::Error, Some(599)),
        ] {
            assert_eq!(
                oku(&erisim_satiri("GET /siparis/15 HTTP/1.1", durum)),
                Some((
                    "2026-12-29 10:00:01+0300".to_owned(),
                    seviye,
                    "GET /siparis/15".to_owned(),
                    hata
                ))
            );
        }
        for durum in ["99", "600", "0200", "abc", "-", "+20"] {
            assert_eq!(oku(&erisim_satiri("GET / HTTP/1.1", durum)), None);
        }
    }

    /// Sorgu, adres, kullanıcı, `Referer` ve tarayıcı rapora girmez.
    #[test]
    fn erisim_logunun_mesaji_yontem_ve_yoldur() {
        for (istek, mesaj) in [
            ("GET /a?token=gizli HTTP/1.1", "GET /a"),
            ("GET /a#b HTTP/2.0", "GET /a"),
            ("POST / HTTP/1.1", "POST /"),
            ("GET /iki kelime HTTP/1.1", "GET /iki kelime"),
            ("GET /eski", "GET /eski"),
            ("CONNECT x.test:443 HTTP/1.1", "CONNECT x.test:443"),
            (r"GET /\x22a\x22 HTTP/1.1", r"GET /\x22a\x22"),
            (r#"GET /\"a\" HTTP/1.1"#, r#"GET /\"a\""#),
            ("", GECERSIZ_ISTEK),
            ("-", GECERSIZ_ISTEK),
            (r"\x16\x03\x01\x00\xEE", GECERSIZ_ISTEK),
            ("GET ?a=1 HTTP/1.1", GECERSIZ_ISTEK),
        ] {
            let kayit = oku(&erisim_satiri(istek, "400")).expect(istek);
            assert_eq!(kayit.2, mesaj, "{istek}");
        }
    }

    #[test]
    fn erisim_logunun_oteki_bicimleri() {
        for satir in [
            // Apache `common`; gövdesi olmayan yanıt
            r#"::1 - - [29/Dec/2026:10:00:01 +0300] "GET / HTTP/1.1" 304 -"#,
            // Apache `vhost_combined`
            r#"x.test:80 203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] "GET / HTTP/1.1" 200 5 "-" "-""#,
            // Sonuna alan eklenmiş `combined`
            r#"203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] "GET / HTTP/1.1" 200 5 "-" "-" 0.012 "-""#,
        ] {
            assert_eq!(oku(satir).expect(satir).2, "GET /");
        }
        for satir in [
            "",
            "203.0.113.7 - - [29/Dec/2026:10:00:01 +0300]",
            // Takvimde yok; saat dilimi yok
            r#"203.0.113.7 - - [31/Feb/2026:10:00:01 +0300] "GET / HTTP/1.1" 200 5"#,
            r#"203.0.113.7 - - [29/Dec/2026:10:00:01] "GET / HTTP/1.1" 200 5"#,
            r#"203.0.113.7 - - [29/anF/2026:10:00:01 +0300] "GET / HTTP/1.1" 200 5"#,
            r#"203.0.113.7 - - [29/Dec/2026:10:00:01 0300+] "GET / HTTP/1.1" 200 5"#,
            r#"203.0.113.7 - - [2ş/Dec/2026:10:00:01 +030] "GET / HTTP/1.1" 200 5"#,
            // Yarım yazılmış
            r#"203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] "GET / HTTP/1.1"#,
            r#"203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] "GET / HTTP/1.1" 200"#,
            r#"203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] "GET / HTTP/1.1" 200 beş"#,
            // Önünde erişim logununkine benzemeyen bir metin
            r#"istek [29/Dec/2026:10:00:01 +0300] "GET / HTTP/1.1" 200 5"#,
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    #[test]
    fn nginx_hata_logu() {
        assert_eq!(
            oku(
                r#"2026/12/29 10:00:01 [crit] 12#13: *5 open() "/x" failed (13: Permission denied), client: 203.0.113.7, server: x.test, request: "GET /a?t=1 HTTP/1.1""#
            ),
            Some((
                "2026-12-29 10:00:01".to_owned(),
                Seviye::Critical,
                r#"open() "/x" failed (13: Permission denied)"#.to_owned(),
                None
            ))
        );
        assert_eq!(
            oku("2026/12/29 10:00:01 [notice] 1#1: signal process started")
                .unwrap()
                .2,
            "signal process started"
        );
        for satir in [
            "2026/12/29 10:00:01 [error] mesaj: a",
            "2026/12/29 10:00:01 [bilinmeyen] 1#1: a",
            "2026/13/29 10:00:01 [error] 1#1: a",
            "2026-12-29 10:00:01 [error] 1#1: a",
            "2026/12/29 10:00:0ı [error] 1#1: a",
        ] {
            assert_eq!(nginx_hatasi(satir), None, "{satir}");
        }
    }

    /// systemd, MongoDB, GELF, OpenTelemetry, Google Cloud; Caddy, Traefik ve nginx'in istekleri.
    #[test]
    fn baska_alan_adlariyla_yazilan_json() {
        const Z: &str = "2026-12-29 07:00:01Z";
        for (satir, zaman, seviye, mesaj, durum) in [
            (
                r#"{"__REALTIME_TIMESTAMP":"1798527601123456","PRIORITY":"3","SYSLOG_IDENTIFIER":"sshd","MESSAGE":"a"}"#,
                Z,
                Seviye::Error,
                "sshd: a",
                None,
            ),
            // systemd'nin olmayan bir `MESSAGE`
            (
                r#"{"timestamp":"2026-12-29T07:00:01Z","level":"error","MESSAGE":"INFO servisi kapali"}"#,
                "2026-12-29T07:00:01Z",
                Seviye::Error,
                "INFO servisi kapali",
                None,
            ),
            (
                r#"{"t":{"$date":"2026-12-29T07:00:01.123+00:00"},"s":"W","c":"NETWORK","id":5,"ctx":"c1","msg":"a","attr":{"b":1}}"#,
                "2026-12-29T07:00:01.123+00:00",
                Seviye::Warning,
                "NETWORK: a",
                None,
            ),
            (
                r#"{"version":"1.1","host":"x","short_message":"a","timestamp":1798527601.5,"level":2}"#,
                Z,
                Seviye::Critical,
                "a",
                None,
            ),
            (
                r#"{"Timestamp":"1798527601000000000","SeverityText":"ERROR","Body":"a"}"#,
                Z,
                Seviye::Error,
                "a",
                None,
            ),
            (
                r#"{"severity":"ERROR","timestamp":"2026-12-29T07:00:01Z","jsonPayload":{"message":"a"}}"#,
                "2026-12-29T07:00:01Z",
                Seviye::Error,
                "a",
                None,
            ),
            (
                r#"{"level":"info","ts":1798527601.5,"msg":"handled request","request":{"method":"GET","uri":"/a?b=1","headers":{}},"status":404}"#,
                Z,
                Seviye::Warning,
                "GET /a",
                Some(404),
            ),
            (
                r#"{"level":"info","msg":"","time":"2026-12-29T07:00:01Z","RequestMethod":"GET","RequestPath":"/a","DownstreamStatus":500}"#,
                "2026-12-29T07:00:01Z",
                Seviye::Error,
                "GET /a",
                Some(500),
            ),
            (
                r#"{"time_local":"29/Dec/2026:10:00:01 +0300","request":"GET /a?b HTTP/1.1","status":"502"}"#,
                "2026-12-29 10:00:01+0300",
                Seviye::Error,
                "GET /a",
                Some(502),
            ),
            (
                r#"{"time_iso8601":"2026-12-29T10:00:01+03:00","request_method":"GET","request_uri":"/a","status":"200"}"#,
                "2026-12-29T10:00:01+03:00",
                Seviye::Info,
                "GET /a",
                None,
            ),
            // Bir uygulamanın kendi mesajı isteğin yerine geçmez
            (
                r#"{"time":"2026-12-29T07:00:01Z","level":"warn","msg":"yavas","request":{"method":"GET","uri":"/a"},"status":200}"#,
                "2026-12-29T07:00:01Z",
                Seviye::Warning,
                "yavas",
                None,
            ),
        ] {
            let beklenen = (zaman.to_owned(), seviye, mesaj.to_owned(), durum);
            assert_eq!(oku(satir), Some(beklenen), "{satir}");
        }
        for satir in [
            r#"{"t":5,"s":"E","c":"a","msg":"b"}"#,
            r#"{"time":"2026-12-29T07:00:01Z","status":"açık"}"#,
            r#"{"time":"2026-12-29T07:00:01Z","status":200}"#,
            r#"{"time":"2026-12-29T07:00:01Z","request":"GET /","status":20}"#,
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    #[test]
    fn json_satirlari() {
        let durumlar = [
            (
                r#"{"level":"error","ts":1798527601.25,"msg":"a"}"#,
                "2026-12-29 07:00:01Z",
                Seviye::Error,
            ),
            (
                r#"{"level":40,"time":1798527601123,"msg":"a"}"#,
                "2026-12-29 07:00:01Z",
                Seviye::Warning,
            ),
            (
                r#"{"ts":1798527601123456789,"msg":"a"}"#,
                "2026-12-29 07:00:01Z",
                Seviye::Info,
            ),
            (
                r#"{"time":"2026-12-29T10:00:01.123456789+03:00","level":"WARN","msg":"a"}"#,
                "2026-12-29T10:00:01.123456789+03:00",
                Seviye::Warning,
            ),
            (
                r#"{"asctime":"2026-12-29 10:00:01,123","levelname":"CRITICAL","message":"a"}"#,
                "2026-12-29 10:00:01.123",
                Seviye::Critical,
            ),
            (
                r#"{"@timestamp":"2026-12-29T07:00:01Z","log":{"level":"error"},"message":"a"}"#,
                "2026-12-29T07:00:01Z",
                Seviye::Error,
            ),
            (
                r#"{"severity":"ALERT","timestamp":"2026-12-29T07:00:01Z","message":"a"}"#,
                "2026-12-29T07:00:01Z",
                Seviye::Alert,
            ),
            // PostgreSQL'in `jsonlog`u, Ruby, Go
            (
                r#"{"timestamp":"2026-12-29 10:00:01.123 UTC","pid":812,"error_severity":"FATAL","state_code":"28P01","message":"a"}"#,
                "2026-12-29 10:00:01Z",
                Seviye::Critical,
            ),
            (
                r#"{"timestamp":"2026-12-29 10:00:01.123 +03","error_severity":"LOG","message":"a"}"#,
                "2026-12-29 10:00:01+0300",
                Seviye::Info,
            ),
            (
                r#"{"time":"2026-12-29 10:00:01 +0300","level":"error","message":"a"}"#,
                "2026-12-29 10:00:01+0300",
                Seviye::Error,
            ),
            (
                r#"{"time":"2026/12/29 10:00:01","level":"error","msg":"a"}"#,
                "2026-12-29 10:00:01",
                Seviye::Error,
            ),
            // Zaman olmayan bir `time`'dan sonra gerçek zaman
            (
                r#"{"time":12,"timestamp":"2026-12-29T07:00:01Z","msg":"a"}"#,
                "2026-12-29T07:00:01Z",
                Seviye::Info,
            ),
        ];
        for (satir, zaman, seviye) in durumlar {
            assert_eq!(
                oku(satir),
                Some((zaman.to_owned(), seviye, "a".to_owned(), None)),
                "{satir}"
            );
        }
        for satir in [
            r#"{"msg":"zaman yok"}"#,
            r#"{"time":"2026-12-29T07:00:01Z"}"#,
            r#"{"time":"dün","msg":"a"}"#,
            r#"{"time":"2026-12-29 10:00:01 dolaylarında","msg":"a"}"#,
            r#"{"time":12,"msg":"a"}"#,
            r#"{"time":1e999,"msg":"a"}"#,
            r#"{"time":-1798527601,"msg":"a"}"#,
            r#"{"time":"2026-12-29T07:00:01Z","msg":7}"#,
            r#"{"time":"2026-12-29T07:00:01Z","msg":"yarı"#,
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    #[test]
    fn taninmayan_seviye_sayilir() {
        for (ad, taninmayan) in [("SUCCESS", true), ("log", false)] {
            let satir = format!(r#"{{"time":"2026-12-29T07:00:01Z","level":"{ad}","msg":"a"}}"#);
            let kayit = ayristir(&satir, None).unwrap();
            assert_eq!(
                (kayit.seviye, kayit.taninmayan_seviye),
                (Seviye::Info, taninmayan),
                "{ad}"
            );
        }
    }

    /// Alan adları iki yerde yazılıdır: okuyucu burada bakılan her alanı seçmelidir.
    #[test]
    fn okuyucu_butun_alanlari_secer() {
        for ad in ZAMAN.iter().chain(&MESAJ).chain(&SEVIYE).chain(&YIGIN) {
            let satir = format!(r#"{{"x":1,"{ad}":"a"}}"#);
            let (deger, _) = json_okuyucu::genel_oku(&satir).unwrap();
            assert!(deger.alan(ad).is_some(), "{ad}");
        }
    }

    /// Kesik ve bozuk satırlar programı durdurmaz.
    #[test]
    fn hicbir_onek_cokertmez() {
        for satir in [
            erisim_satiri("GET /şişe?x=1 HTTP/1.1", "500"),
            "2026/12/29 10:00:01 [error] 12#12: *5 şişe, client: 203.0.113.7".to_owned(),
            r#"{"time":1798527601,"level":"error","msg":"ş\u015f\"a"}"#.to_owned(),
        ] {
            for (yer, _) in satir.char_indices() {
                oku(&satir[..yer]);
                oku(&satir[yer..]);
                oku(&format!("{}ş{}", &satir[..yer], &satir[yer..]));
            }
        }
    }
}
