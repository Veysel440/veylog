//! Zamanı ve seviyesi yazan metin logları: PHP'nin ve Apache'nin hata logları, Java, Python, .NET
//! ve Go kütüphanelerinin yazdıkları.
//!
//! ```text
//! [29-Dec-2026 10:00:01 UTC] PHP Warning:  Undefined variable $a in /srv/a.php on line 3
//! [29-Dec-2026 10:00:01] WARNING: [pool www] child 12 exited on signal 11           PHP-FPM
//! [Tue Dec 29 10:00:01.123456 2026] [core:error] [pid 12] AH00037: Symbolic link …  Apache
//! 2026-12-29 10:00:01,123 ERROR [main] com.magaza.Odeme - baglanti koptu            Log4j
//! 2026-12-29T10:00:01.123+03:00 ERROR 12 --- [main] c.m.Odeme : baglanti koptu      Spring Boot
//! 2026-12-29 10:00:01,123 - magaza.odeme - ERROR - baglanti koptu                   Python
//! [2026-12-29 10:00:01 +0300] [12] [ERROR] baglanti koptu                           Gunicorn
//! E, [2026-12-29T10:00:01.123456 #12] ERROR -- magaza: baglanti koptu               Ruby
//! 2026-12-29 10:00:01 fail: Magaza.Odeme[0]                                         .NET
//! ```
//!
//! **Tek kural.** Her kütüphanenin düzeni ayarlanabilir, hepsini saymak olmaz. Ortak olan şudur:
//! satır bir zamanla başlar, ardından seviyeye kadar yalnızca *başlık alanları* gelir: köşeli
//! parantezli bir metin, bir sayı ya da ayraçlar (`-`, `|`, sekme) arasında tek bir kelime.
//! Seviyeden önce bunlardan başka bir şey varsa satır kayıt sayılmaz: `10:00:01 Yedek alındı,
//! ERROR yok` bir cümledir. Seviyesi yazmayan satır da kayıt değildir, bir öncekinin devamıdır:
//! Java ve Python'un yığın izleri böyle ayrılır. Tek ayrık durum PostgreSQL'dir: seviyeden önce
//! oturumu da yazabilir (`postgresql`).
//!
//! **Mesaj** kaydı yazan modülün adı ve metindir: `magaza.odeme: baglanti koptu`. Sürecin ve iş
//! parçacığının adı her satırda başkadır, modül adının önündeyse okunmaz.
//!
//! **`java.util.logging`** kaydı iki satıra yazar: zaman ve yer, sonra seviye ve metin
//! (`iki_satirin_basi`, `iki_satirin_sonu`). .NET'in terminal biçiminde zaman, seviye ve modül ilk
//! satırdadır, metin altında (`GenelKayit::metin_altta`).
//!
//! **Go'nun `log` paketi** seviye yazmaz: `2026/12/29 10:00:01 sunucu.go:42: metin`. Zamanı başka
//! kütüphanelerin yazmadığı biçimdedir. Kayıtları INFO'dur, bir `panic` CRITICAL (`go_kaydi`).
//!
//! Her satıra bir kez, soldan sağa bakılır: süre satırın boyuyla doğru orantılıdır.

use std::borrow::Cow;

use crate::datetime;
use crate::genel_log::GenelKayit;
use crate::kayit::Seviye;
use crate::satir_bicimi::seviye_oku;
use crate::syslog::{self, FpmSatiri, ay_no, bastaki_seviye};
use crate::yigin_izi::etiketsiz;

/// Seviyeden önce ve modül adından önce en fazla bu kadar başlık alanına bakılır.
const ALAN_SINIRI: usize = 6;

/// Satır bu loglardan birinin kaydıysa kayıt.
pub fn ayristir(satir: &str) -> Option<GenelKayit<'_>> {
    oku(satir, true).or_else(|| go_kaydi(satir))
}

/// `ayristir` gibi, ama seviyesini yazmayan Go ve PHP kayıtları olmadan.
pub fn seviyeli(satir: &str) -> Option<GenelKayit<'_>> {
    oku(satir, false)
}

fn oku(satir: &str, seviyesiz_de: bool) -> Option<GenelKayit<'_>> {
    match satir.as_bytes() {
        [b'[', ..] if fpm_devami(satir) => None,
        // Apache'nin ve PHP'nin sunucusunun zamanı günün adıyla başlar
        [b'[', b'0'..=b'9', ..] => {
            php(satir, seviyesiz_de).or_else(|| zamanla_baslayan(satir, zaman_oku))
        }
        [b'[', ..] => apache(satir)
            .or_else(|| php_sunucusu(satir))
            .or_else(|| seviyeyle_baslayan(satir, zaman_oku)),
        [b'0'..=b'9', ..] => zamanla_baslayan(satir, zaman_oku),
        // Bir cümlenin ikinci harfi küçüktür
        [b'A'..=b'Z', b',', ..] => ruby(satir),
        [b'A'..=b'Z', b'A'..=b'Z', ..] => seviyeyle_baslayan(satir, zaman_oku),
        _ => None,
    }
}

/// `ayristir` gibi, zamanın yalnızca saati yazan satırlar için: `10:00:01.123 [main] ERROR ...`,
/// `[10:00:01 ERR] ...`. `gun`: kaydın günü, `2026-12-29`.
pub fn saatli_ayristir<'a>(satir: &'a str, gun: &str) -> Option<GenelKayit<'a>> {
    let oku = |metin: &'a str| saat_oku(metin, gun);
    match satir.as_bytes().first()? {
        b'[' => zamanla_baslayan(satir, oku).or_else(|| seviyeyle_baslayan(satir, oku)),
        b'0'..=b'9' => zamanla_baslayan(satir, oku),
        _ => seviyeyle_baslayan(satir, oku),
    }
}

/// Metnin başındaki zamanı okuyan: zaman ve ondan sonrası.
pub type ZamanSonucu<'a> = Option<(Cow<'a, str>, &'a str)>;

fn kayit<'a>(
    zaman: Cow<'a, str>,
    seviye: Seviye,
    modul: Option<&'a str>,
    metin: &'a str,
) -> GenelKayit<'a> {
    let metin = metin.trim();
    GenelKayit {
        seviye,
        mesaj: match modul {
            None => Cow::Borrowed(metin),
            Some(modul) if metin.is_empty() => Cow::Borrowed(modul),
            Some(modul) => Cow::Owned([modul, ": ", metin].concat()),
        },
        devamli: true,
        ..GenelKayit::yeni(zaman)
    }
}

/// `2026-12-29 10:00:01,123 ... ERROR ...` ya da zamanı köşeli parantezde.
fn zamanla_baslayan<'a>(
    satir: &'a str,
    oku: impl Fn(&'a str) -> ZamanSonucu<'a>,
) -> Option<GenelKayit<'a>> {
    let (zaman, kalan) = match satir.strip_prefix('[') {
        None => oku(satir)?,
        Some(geri) => {
            let (zaman, kalan) = oku(geri)?;
            // Celery: `[2026-12-29 10:00:01,123: ERROR/MainProcess] ...`
            if let Some(geri) = kalan.strip_prefix(": ") {
                let (alan, metin) = geri.split_once(']')?;
                let seviye = seviye_adi(alan.split('/').next()?)?;
                return Some(kayit(zaman, seviye, None, metin));
            }
            // Serilog'un terminal biçimi: `[10:00:01 ERR] ...`
            if let Some(geri) = kalan.strip_prefix(' ') {
                let (alan, metin) = geri.split_once(']')?;
                let (ad, modul) = alan.trim().split_once(' ').unwrap_or((alan.trim(), ""));
                // Rust'ın env_logger'ı modülü de yazar: `[2026-12-29T10:00:01Z ERROR magaza] ...`
                let modul = Some(modul.trim()).filter(|modul| !modul.is_empty());
                if modul.is_some_and(|modul| !modul_adi_mi(modul)) {
                    return None;
                }
                return Some(kayit(zaman, seviye_adi(ad)?, modul, metin));
            }
            (zaman, kalan.strip_prefix(']')?)
        }
    };
    if let Some((seviye, modul, metin)) = dotnet(kalan) {
        return Some(GenelKayit {
            metin_altta: metin.is_empty(),
            ..kayit(zaman, seviye, Some(modul), metin)
        });
    }
    if let Some((seviye, modul, metin)) = python_varsayilani(kalan) {
        return Some(kayit(zaman, seviye, Some(modul), metin));
    }
    let Some((seviye, onceki, kalan)) = seviyeyi_bul(kalan) else {
        let (seviye, metin) = postgresql(kalan)?;
        return Some(kayit(zaman, seviye, None, metin));
    };
    let (modul, metin) = modulu_ayir(kalan);
    Some(kayit(zaman, seviye, modul.or(onceki), metin))
}

/// PostgreSQL seviyeden önce oturumu da yazabilir (`log_line_prefix`). Zamandan sonrası:
///
/// ```text
///  [812] magaza@magaza ERROR:  a                    Debian ve Ubuntu
///  [812]: [3-1] user=magaza,db=magaza ERROR:  a     pgBadger, Google Cloud
/// :10.0.0.5(51234):magaza@magaza:[812]:ERROR:  a    Amazon RDS
/// ```
///
/// Hangi alanların yazıldığı ayara bağlıdır ve bir alanda boşluk olabilir (programın adı); bu yüzden
/// tek tek okunmazlar. Kaydı ele veren, köşeli parantezdeki süreç numarası ve seviyenin ardındaki iki
/// nokta ile iki boşluktur. Arada `: ` varsa satır bir cümledir, PostgreSQL'in hatasını aktarıyordur:
/// `[812] Odeme alinamadi: SQLSTATE[42P01]: Undefined table: 7 ERROR:  ...`. `DETAIL`, `STATEMENT`
/// gibi satırların seviyesi yoktur, kaydın devamıdırlar.
fn postgresql(metin: &str) -> Option<(Seviye, &str)> {
    // `812`, satırın sırasıyla `812-3`, oturumun numarası `672c8a1f.4b1`
    let numara_mi = |alan: &str| {
        !alan.is_empty()
            && (alan.bytes()).all(|bayt| bayt.is_ascii_hexdigit() || b"-.".contains(&bayt))
    };
    let (onek, seviye, mesaj) = postgresql_seviyesi(metin)?;
    let (surec, oturum) = match onek.strip_prefix(':') {
        Some(geri) => {
            let (oturum, surec) = geri.trim_end_matches([' ', ':']).rsplit_once(":[")?;
            (surec.strip_suffix(']')?, oturum)
        }
        None => {
            let geri = onek.trim_start_matches(' ').strip_prefix('[')?;
            let (surec, oturum) = geri.split_once(']')?;
            (surec, oturum.strip_prefix(':').unwrap_or(oturum))
        }
    };
    (numara_mi(surec) && !oturum.contains(": ")).then_some((seviye, mesaj))
}

/// Seviyeden öncesi, PostgreSQL'in seviyesi ve mesaj: `magaza@magaza ERROR:  a`.
pub fn postgresql_seviyesi(metin: &str) -> Option<(&str, Seviye, &str)> {
    const SEVIYELER: [&str; 8] = [
        "DEBUG", "LOG", "INFO", "NOTICE", "WARNING", "ERROR", "FATAL", "PANIC",
    ];
    let (bas, mesaj) = metin.split_once(":  ")?;
    let (onek, ad) = bas.split_at(bas.rfind([' ', ':']).map_or(0, |yer| yer + 1));
    let seviye = seviye_adi(ad).filter(|_| SEVIYELER.contains(&ad))?;
    Some((onek, seviye, mesaj))
}

/// .NET'in terminal biçimi, zamandan sonrası: `fail: Magaza.Odeme[0]` ve, tek satıra yazıyorsa,
/// metin. Köşeli parantezdeki sayı olayın numarasıdır.
fn dotnet(metin: &str) -> Option<(Seviye, &str, &str)> {
    let (ad, kalan) = metin.trim_start_matches(' ').split_once(": ")?;
    let seviye = match ad {
        "trce" | "dbug" => Seviye::Debug,
        "info" => Seviye::Info,
        "warn" => Seviye::Warning,
        "fail" => Seviye::Error,
        "crit" => Seviye::Critical,
        _ => return None,
    };
    let (modul, kalan) = kalan.split_once('[')?;
    let (no, metin) = kalan.split_once(']')?;
    let no_mu = !no.is_empty() && no.bytes().all(|bayt| bayt.is_ascii_digit() || bayt == b'-');
    let ayrik = metin.is_empty() || metin.starts_with(' ');
    (no_mu && ayrik && modul_adi_mi(modul)).then_some((seviye, modul, metin.trim()))
}

/// Ruby'nin `Logger`ı: `E, [2026-12-29T10:00:01.123456 #12] ERROR -- magaza: baglanti koptu`.
/// Programın adı boş olabilir.
fn ruby(satir: &str) -> Option<GenelKayit<'_>> {
    let (zaman, kalan) = zaman_oku(satir.get(1..)?.strip_prefix(", [")?)?;
    let (surec, kalan) = kalan.split_once(']')?;
    if !surec.trim().starts_with('#') {
        return None;
    }
    let (ad, kalan) = kalan.split_once(" -- ")?;
    let seviye = match ad.trim() {
        "ANY" => Seviye::Info,
        ad => seviye_adi(ad)?,
    };
    // syslog satırın sonundaki boşluğu atar
    let (modul, metin) = match kalan.strip_suffix(':') {
        Some(modul) => (modul, ""),
        None => kalan.split_once(": ")?,
    };
    let modul = Some(modul).filter(|modul| !modul.is_empty());
    Some(GenelKayit {
        // Rails istisnaya boş bir satırla başlar
        metin_altta: modul.is_none() && etiketsiz(metin).is_empty(),
        ..kayit(zaman, seviye, modul, metin)
    })
}

/// Go'nun `log` paketi: `2026/12/29 10:00:01.123456 sunucu.go:42: metin`. Dosya adı ayara bağlıdır.
fn go_kaydi(satir: &str) -> Option<GenelKayit<'_>> {
    if satir.as_bytes().get(4) != Some(&b'/') {
        return None;
    }
    let (zaman, kalan) = zaman_oku(satir)?;
    let metin = kalan.strip_prefix(' ')?;
    let metin = match metin.split_once(": ") {
        Some((yer, geri))
            if yer
                .rsplit_once(".go:")
                .is_some_and(|(_, no)| no.bytes().all(|bayt| bayt.is_ascii_digit())) =>
        {
            geri
        }
        _ => metin,
    };
    let seviye = if metin.starts_with("http: panic serving ") || metin.starts_with("panic: ") {
        Seviye::Critical
    } else {
        Seviye::Info
    };
    Some(kayit(zaman, seviye, None, metin))
}

/// Kendi düzeni olan programlar. Az görülürler, erişim loglarından sonra denenirler.
pub fn ender(satir: &str) -> Option<GenelKayit<'_>> {
    sql_server(satir)
        .or_else(|| pm2(satir))
        .or_else(|| redis(satir))
}

/// SQL Server'ın `ERRORLOG`u: `2026-12-29 10:00:01.12 spid5s      Error: 823, Severity: 24, State: 2.`
/// Hatanın metni sonraki kayıttadır. Seviye yalnızca böyle satırlarda yazar.
fn sql_server(satir: &str) -> Option<GenelKayit<'_>> {
    let (zaman, kalan) = zaman_oku(satir)?;
    let (kaynak, metin) = kalan.strip_prefix(' ')?.split_once("  ")?;
    let kaynak_mi = match kaynak.strip_prefix("spid") {
        Some(no) => {
            let no = no.strip_suffix('s').unwrap_or(no);
            !no.is_empty() && no.bytes().all(|bayt| bayt.is_ascii_digit())
        }
        None => ["Server", "Logon", "Backup"].contains(&kaynak),
    };
    let metin = metin.trim_start();
    if !kaynak_mi || satir.as_bytes()[10] != b' ' {
        return None;
    }
    let agirlik = metin.strip_prefix("Error: ").and_then(|metin| {
        let (_, agirlik) = metin.split_once(", Severity: ")?;
        agirlik.split(',').next()?.parse::<u8>().ok()
    });
    let seviye = match agirlik {
        Some(20..) => Seviye::Critical,
        Some(11..) => Seviye::Error,
        _ => Seviye::Info,
    };
    Some(kayit(zaman, seviye, None, metin))
}

/// PM2'nin `--time`'ı programın yazdığı her satırın önüne zaman koyar: `2026-12-29T10:00:01: ...`
fn pm2(satir: &str) -> Option<GenelKayit<'_>> {
    let metin = satir.get(19..)?.strip_prefix(": ")?;
    let zaman = zaman_oku(satir)?.0;
    // Girintili satır programın bir önceki yazdığının devamıdır
    if satir.as_bytes()[10] != b'T' || metin.starts_with([' ', '\t']) {
        return None;
    }
    let seviye = bastaki_seviye(metin).unwrap_or(Seviye::Info);
    Some(kayit(zaman, seviye, None, metin))
}

/// Redis ve Valkey: `123:M 29 Dec 2026 10:00:01.123 # mesaj`. Sürecin rolü okunmaz.
pub fn redis(satir: &str) -> Option<GenelKayit<'_>> {
    let (surec, kalan) = satir.split_once(' ')?;
    let (no, rol) = surec.split_once(':')?;
    if !no.bytes().all(|bayt| bayt.is_ascii_digit()) || !["M", "S", "C", "X"].contains(&rol) {
        return None;
    }
    let mut alanlar = kalan.splitn(6, ' ');
    let (gun, ay, yil) = (alanlar.next()?, alanlar.next()?, alanlar.next()?);
    let saat = alanlar.next()?.split('.').next()?;
    let zaman = format!("{yil}-{:02}-{gun:0>2} {saat}", ay_no(ay.as_bytes())?);
    if zaman.len() != 19 || !datetime::is_record_time(&zaman) {
        return None;
    }
    let seviye = match alanlar.next()? {
        "." => Seviye::Debug,
        "-" => Seviye::Info,
        "*" => Seviye::Notice,
        "#" => Seviye::Warning,
        _ => return None,
    };
    Some(kayit(
        Cow::Owned(zaman),
        seviye,
        None,
        alanlar.next().unwrap_or(""),
    ))
}

/// `ERROR 2026-12-29 10:00:01,123 ...` ya da `[ERROR] [2026-12-29 10:00:01] ...`
fn seviyeyle_baslayan<'a>(
    satir: &'a str,
    oku: impl Fn(&'a str) -> ZamanSonucu<'a>,
) -> Option<GenelKayit<'a>> {
    let (ad, kalan) = match satir.strip_prefix('[') {
        Some(geri) => geri.split_once(']')?,
        None => satir.split_at(satir.find(|harf: char| !harf.is_ascii_uppercase())?),
    };
    let seviye = seviye_adi(ad.trim())?;
    let kalan = kalan.strip_prefix(':').unwrap_or(kalan);
    let kalan = ayraci_atla(kalan).0;
    let (zaman, kalan) = match kalan.strip_prefix('[') {
        Some(geri) => {
            let (zaman, kalan) = oku(geri)?;
            (zaman, kalan.strip_prefix(']')?)
        }
        None => oku(kalan)?,
    };
    // CodeIgniter: `ERROR - 2026-12-29 10:00:01 --> ...`
    let kalan = kalan.strip_prefix(" -->").unwrap_or(kalan);
    let (modul, metin) = modulu_ayir(kalan);
    Some(kayit(zaman, seviye, modul, metin))
}

/// `java.util.logging`'in bir kaydının ilk satırı: `Dec 29, 2026 10:00:01 AM com.magaza.Odeme al`.
#[derive(Debug, PartialEq)]
pub struct IkiSatirinBasi {
    zaman: String,
    /// `com.magaza.Odeme.al`
    yer: String,
}

/// Ay adı JVM'in dilindedir; İngilizcesi ve Türkçesi tanınır.
pub fn iki_satirin_basi(satir: &str) -> Option<IkiSatirinBasi> {
    const TURKCE: [&str; 12] = [
        "Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara",
    ];
    let (ay, kalan) = satir.split_once(' ')?;
    let ay = match ay_no(ay.as_bytes()) {
        Some(ay) => ay,
        None => TURKCE.iter().position(|ad| *ad == ay)? as u16 + 1,
    };
    let (gun, kalan) = kalan.split_once(", ")?;
    let (yil, kalan) = kalan.split_once(' ')?;
    // Java 20'den beri saatle AM arasında dar bir boşluk (U+202F) vardır
    let (saat, kalan) = kalan.split_once([' ', '\u{202f}'])?;
    let (yarisi, yer) = kalan.split_once(' ')?;
    let ogleden_sonra = match yarisi {
        "AM" | "ÖÖ" => 0,
        "PM" | "ÖS" => 12,
        _ => return None,
    };
    let (saat, dakika_saniye) = saat.split_once(':')?;
    let saat: u16 = saat.parse().ok().filter(|saat| (1..=12).contains(saat))?;
    let saat = saat % 12 + ogleden_sonra;
    let zaman = format!("{yil}-{ay:02}-{gun:0>2} {saat:02}:{dakika_saniye}");
    if zaman.len() != 19 || !datetime::is_record_time(&zaman) {
        return None;
    }
    // Sınıf ve metot; sınıf bilinmiyorsa yalnızca kaydedicinin adı
    let mut adlar = yer.split(' ');
    let (sinif, metot) = (adlar.next()?, adlar.next());
    if adlar.next().is_some() || !modul_adi_mi(sinif) {
        return None;
    }
    Some(IkiSatirinBasi {
        zaman,
        yer: metot.map_or_else(|| sinif.to_owned(), |metot| format!("{sinif}.{metot}")),
    })
}

/// O kaydın ikinci satırı: `SEVERE: baglanti koptu`.
pub fn iki_satirin_sonu(bas: IkiSatirinBasi, satir: &str) -> Option<GenelKayit<'static>> {
    let (seviye, metin) = satir.split_once(':')?;
    let seviye = seviye_adi(seviye)?;
    let metin = metin.strip_prefix(' ').unwrap_or(metin);
    Some(kayit(Cow::Owned(bas.zaman), seviye, Some(&bas.yer), metin).sahiplen())
}

/// Seviye, ondan önce ayraçlar arasında yazan modül adı ve seviyeden sonrası.
fn seviyeyi_bul(metin: &str) -> Option<(Seviye, Option<&str>, &str)> {
    let mut modul = None;
    let mut kalan = metin;
    for sira in 0..ALAN_SINIRI {
        let (geri, ayracli) = ayraci_atla(kalan);
        if let Some(geri) = geri.strip_prefix('[') {
            let (alan, geri) = geri.split_once(']')?;
            if let Some(seviye) = seviye_adi(alan.trim()) {
                return Some((seviye, modul, geri));
            }
            // MariaDB'nin ve MySQL'in olağan kayıtları: `0 [System] [MY-010116] [Server] ...`
            if alan == "Note" || (alan == "System" && geri.starts_with(" [MY-")) {
                return Some((Seviye::Info, modul, geri));
            }
            kalan = geri;
            continue;
        }
        // ClickHouse: `[ 12 ] {sorgunun-numarası} <Error> Uygulama: ...`
        if sira > 0 && geri.starts_with(['{', '<']) {
            let (alan, geri) = geri.split_once(['}', '>'])?;
            if let Some(ad) = alan.strip_prefix('<') {
                return Some((seviye_adi(ad)?, modul, geri));
            }
            kalan = geri;
            continue;
        }
        let son = geri.find([' ', '\t', '|']).unwrap_or(geri.len());
        let (kelime, geri) = geri.split_at(son);
        let ciplak = kelime.strip_suffix(':').unwrap_or(kelime);
        // cloud-init: ` - util.py[DEBUG]: ...`
        if ayracli
            && let Some((ad, seviye)) = ciplak.strip_suffix(']').and_then(|k| k.split_once('['))
            && modul_adi_mi(ad)
            && let Some(seviye) = seviye_adi(seviye)
        {
            return Some((seviye, Some(ad), geri));
        }
        // Kelime iki yanından da ayrılmış mı: ` - error - `, `| error |`
        let ayrik = ayracli && (geri.is_empty() || ayraci_atla(geri).1);
        let buyuk = ciplak.bytes().all(|bayt| bayt.is_ascii_uppercase());
        // `error: ...` yalnızca zamanın hemen ardında seviyedir
        let etiket = sira == 0 && ciplak.len() < kelime.len();
        if (buyuk || ayrik || etiket)
            && let Some(seviye) = seviye_adi(ciplak)
        {
            return Some((seviye, modul, geri));
        }
        // AWS Lambda: isteğin numarası, istekten önce `undefined`
        if ayrik && (uuid_mi(kelime) || kelime == "undefined") {
            kalan = geri;
            continue;
        }
        if ayrik && modul_adi_mi(kelime) {
            modul = Some(satirsiz(kelime));
        } else if kelime.is_empty() || !kelime.bytes().all(|bayt| bayt.is_ascii_digit()) {
            return None;
        }
        kalan = geri;
    }
    None
}

/// Python'un varsayılan biçimi, zamandan sonrası: `ERROR:magaza.odeme:baglanti koptu`.
fn python_varsayilani(metin: &str) -> Option<(Seviye, &str, &str)> {
    let metin = metin.strip_prefix(' ')?;
    // En uzun ad `CRITICAL`dır; ardında bir şey yoksa satırın gerisine bakılmaz
    let son = metin
        .bytes()
        .take(9)
        .position(|b| !b.is_ascii_uppercase())?;
    let (ad, kalan) = metin.split_at(son);
    let (modul, metin) = kalan.strip_prefix(':')?.split_once(':')?;
    modul_adi_mi(modul).then_some((seviye_adi(ad)?, modul, metin))
}

/// Baştaki boşluklar ve bir ayraç (`-`, `---`, `|`) atılmış metin; ayraç ya da sekme var mıydı?
fn ayraci_atla(metin: &str) -> (&str, bool) {
    let bosluksuz = metin.trim_start_matches([' ', '\t']);
    let sekmeli = metin[..metin.len() - bosluksuz.len()].contains('\t');
    let kalan = match bosluksuz.strip_prefix('|') {
        Some(kalan) => Some(kalan),
        None => {
            let kalan = bosluksuz.trim_start_matches('-');
            // Eksi işareti ya da bir kelimenin başı ayraç değildir
            (kalan.len() < bosluksuz.len() && kalan.starts_with([' ', '\t'])).then_some(kalan)
        }
    };
    match kalan {
        Some(kalan) => (kalan.trim_start_matches([' ', '\t']), true),
        None => (bosluksuz, sekmeli),
    }
}

/// Seviyeden sonrası: kaydı yazan modülün adı ve metin. Modül adının önündeki süreç ve iş
/// parçacığı atılır; ad yoksa metin olduğu gibi kalır.
fn modulu_ayir(metin: &str) -> (Option<&str>, &str) {
    let metin = metin.strip_prefix(':').unwrap_or(metin);
    let metin = ayraci_atla(metin).0;
    let mut kalan = metin;
    let (mut alanli, mut spring) = (false, false);
    for _ in 0..ALAN_SINIRI {
        if let Some((alan, geri)) = kalan.strip_prefix('[').and_then(|g| g.split_once(']')) {
            // Django: `ERROR [magaza.odeme:42] ...`
            if !spring && alan.contains(':') && modul_adi_mi(alan) && satirsiz(alan) != alan {
                return (Some(satirsiz(alan)), geri);
            }
            // Bir bileşenin adı (`[Server]`) değil, bir iş parçacığı: `[main]`, `[exec-7]`
            let parcacik =
                alan.trim() == "main" || alan.contains(|harf: char| harf.is_ascii_digit());
            if !spring && !parcacik {
                break;
            }
            kalan = ayraci_atla(geri).0;
        } else {
            // Spring Boot'un süreç numarası: `12 --- [uygulama] [main]`
            let geri = kalan.trim_start_matches(|harf: char| harf.is_ascii_digit());
            if geri.len() == kalan.len() || !geri.starts_with(" --- ") {
                break;
            }
            spring = true;
            kalan = ayraci_atla(geri).0;
        }
        alanli = true;
    }
    let (kelime, geri) = kalan.split_at(kalan.find([' ', '\t']).unwrap_or(kalan.len()));
    let (ad, geri) = match kelime.strip_suffix(':') {
        Some(ad) => (ad, geri),
        None => {
            let sonra = geri.trim_start_matches(' ');
            match sonra.strip_prefix(": ") {
                Some(geri) => (kelime, geri),
                None if ayraci_atla(geri).1 => (kelime, ayraci_atla(geri).0),
                // Tomcat: `[main] org.apache.catalina.startup.Catalina.start Server startup`
                None if alanli && kelime.matches('.').count() > 1 => (kelime, geri),
                None => return (None, metin),
            }
        }
    };
    if modul_adi_mi(ad) {
        (Some(satirsiz(ad)), geri)
    } else {
        (None, metin)
    }
}

/// `8f5c2a10-6b7d-4e21-9c3f-0a1b2c3d4e5f`
fn uuid_mi(metin: &str) -> bool {
    metin.len() == 36
        && metin.bytes().enumerate().all(|(yer, bayt)| match yer {
            8 | 13 | 18 | 23 => bayt == b'-',
            _ => bayt.is_ascii_hexdigit(),
        })
}

fn modul_adi_mi(ad: &str) -> bool {
    ad.len() <= 128
        && ad.starts_with(|harf: char| harf.is_ascii_alphabetic() || harf == '_')
        && ad
            .bytes()
            .all(|bayt| bayt.is_ascii_alphanumeric() || b"_.$/-:<>@".contains(&bayt))
}

/// `magaza.odeme:al:42` → `magaza.odeme:al` (loguru, zap): satır numarası her sürümde kayar.
fn satirsiz(ad: &str) -> &str {
    match ad.rsplit_once(':') {
        Some((onu, no)) if !no.is_empty() && no.bytes().all(|bayt| bayt.is_ascii_digit()) => onu,
        _ => ad,
    }
}

/// Bir seviye adı. `seviye_oku`dan dardır: sayılar ve bir cümlenin başında da bulunabilen üç
/// harflik başlar (`NOT`, `ALL`, `WAR`) burada seviye değildir.
fn seviye_adi(ad: &str) -> Option<Seviye> {
    const KISA: [&str; 10] = [
        "ERR", "WRN", "INF", "DBG", "TRC", "VRB", "FTL", "CRT", "LOG", "DEB",
    ];
    if !(3..=11).contains(&ad.len()) || !ad.bytes().all(|bayt| bayt.is_ascii_alphabetic()) {
        return None;
    }
    if ad.len() == 3 && !KISA.iter().any(|kisa| ad.eq_ignore_ascii_case(kisa)) {
        return None;
    }
    // loguru'nun olağan kaydı
    if ad.eq_ignore_ascii_case("success") {
        return Some(Seviye::Info);
    }
    seviye_oku(ad)
}

/// Metnin başındaki zaman, iç biçimde (`2026-12-29 10:00:01+03:00`), ve ondan sonrası. Saniyenin
/// kesri okunmaz.
pub fn zaman_oku(metin: &str) -> ZamanSonucu<'_> {
    let baytlar = metin.as_bytes();
    if !baytlar.first()?.is_ascii_digit() {
        return None;
    }
    let (an, kalan) = if let Some(ayrac @ (b'-' | b'/')) = baytlar.get(2) {
        // Tomcat ve PHP: `29-Dec-2026 10:00:01`; Django: `29/Dec/2026 10:00:01`
        let an = metin.get(..20)?;
        let ay = ay_no(an.as_bytes().get(3..6)?)?;
        if an.as_bytes()[6] != *ayrac || an.get(11..12)? != " " {
            return None;
        }
        let an = format!(
            "{}-{ay:02}-{} {}",
            an.get(7..11)?,
            an.get(..2)?,
            an.get(12..)?
        );
        (Cow::Owned(an), metin.get(20..)?)
    } else {
        let an = metin.get(..19)?;
        let an = match an.get(4..5)? {
            "/" => Cow::Owned(an.replacen('/', "-", 2)),
            // ClickHouse; `1234.567890] ` çekirdeğin syslog'daki satırıdır
            "." if an.as_bytes()[7] == b'.' => Cow::Owned(an.replacen('.', "-", 2)),
            // MariaDB tek haneli saati boşlukla doldurur: `2026-12-29  9:00:01`
            _ if an.as_bytes()[10..12] == *b"  " => Cow::Owned(an.replacen("  ", " 0", 1)),
            _ => Cow::Borrowed(an),
        };
        (an, metin.get(19..)?)
    };
    if an.len() != 19 || !datetime::is_record_time(&an) {
        return None;
    }
    saniyeden_sonrasi(an, kalan)
}

/// `zaman_oku`, yalnızca saat yazan bir metin için: `10:00:01.123`.
fn saat_oku<'a>(metin: &'a str, gun: &str) -> ZamanSonucu<'a> {
    let an = [gun, " ", metin.get(..8)?].concat();
    if !datetime::is_record_time(&an) {
        return None;
    }
    saniyeden_sonrasi(Cow::Owned(an), &metin[8..])
}

/// Zamanın saniyesinden sonrası: kesir, saat dilimi ve kalan metin.
fn saniyeden_sonrasi<'a>(an: Cow<'a, str>, kalan: &'a str) -> ZamanSonucu<'a> {
    let kalan = match kalan.strip_prefix(['.', ',']) {
        Some(kesir) => {
            let geri = kesir.trim_start_matches(|harf: char| harf.is_ascii_digit());
            if geri.len() == kesir.len() {
                return None;
            }
            geri
        }
        None => kalan,
    };
    let (dilim, kalan) = dilim_oku(kalan);
    if !kalan.is_empty() && !kalan.starts_with([' ', '\t', ']', '[', ':', '|']) {
        return None;
    }
    if dilim.is_empty() {
        return Some((an, kalan));
    }
    let zaman = [&*an, dilim, if dilim.len() == 3 { "00" } else { "" }].concat();
    datetime::is_record_time(&zaman).then_some((Cow::Owned(zaman), kalan))
}

/// Zamanın ardındaki saat dilimi: `Z`, `+03:00`, `+0300`, `+03`, ` UTC`; başka bir kısaltmanın
/// (` CET`) farkı bilinmez, atlanır.
fn dilim_oku(metin: &str) -> (&str, &str) {
    if let Some(kalan) = metin.strip_prefix('Z') {
        return ("Z", kalan);
    }
    let bosluksuz = metin.strip_prefix(' ').unwrap_or(metin);
    if bosluksuz.starts_with(['+', '-']) {
        let son = bosluksuz[1..]
            .find(|harf: char| !harf.is_ascii_digit() && harf != ':')
            .map_or(bosluksuz.len(), |yer| yer + 1);
        // `10:00:01+03:00: ...`: sondaki iki nokta dilimin değil
        let dilim = bosluksuz[..son].trim_end_matches(':');
        if [3, 5, 6].contains(&dilim.len()) {
            return (dilim, &bosluksuz[dilim.len()..]);
        }
        return ("", metin);
    }
    let son = bosluksuz
        .find(|harf: char| !harf.is_ascii_uppercase())
        .unwrap_or(bosluksuz.len());
    let (ad, kalan) = bosluksuz.split_at(son);
    match ad {
        "UTC" | "GMT" => ("Z", kalan),
        "CET" | "CEST" | "EET" | "EEST" | "TRT" | "MSK" | "WET" | "WEST" | "BST" | "IST"
        | "JST" | "EST" | "EDT" | "CST" | "CDT" | "MST" | "MDT" | "PST" | "PDT" => ("", kalan),
        _ => ("", metin),
    }
}

/// PHP'nin hata logundaki zaman, `29-Dec-2026 10:00:01 UTC`. Saat dilimi adla yazılır
/// (`Europe/Istanbul`): `UTC` dışında farkı bilinmez, zaman dilimi yazılmamış sayılır.
fn php_zamani(zaman: &str) -> Option<Cow<'_, str>> {
    let (an, dilim) = match zaman.get(20..)?.split_once(' ') {
        Some((_, ad)) if ad != "UTC" => {
            let ad_mi = |bayt: u8| bayt.is_ascii_alphanumeric() || b"/_+-:".contains(&bayt);
            if ad.is_empty() || !ad.bytes().all(ad_mi) {
                return None;
            }
            zaman_oku(&zaman[..zaman.len() - ad.len() - 1])?
        }
        _ => zaman_oku(zaman)?,
    };
    dilim.is_empty().then_some(an)
}

/// PHP'nin bir hatasının, önünde kendi zamanı da varsa, zamanından sonrası: `PHP Fatal error: ...`.
pub fn php_zamansiz(metin: &str) -> &str {
    let zamansiz = || {
        let (zaman, kalan) = metin.strip_prefix('[')?.split_once("] ")?;
        let zamanli = kalan.starts_with("PHP ")
            && (php_zamani(zaman).is_some() || apache_zamani(zaman).is_some());
        zamanli.then_some(kalan)
    };
    zamansiz().unwrap_or(metin)
}

/// PHP'nin hata logu ve PHP-FPM'inki. `seviyesiz_de`: uygulamanın `error_log()` ile yazdığı,
/// seviyesi olmayan bir metin de mi?
fn php(satir: &str, seviyesiz_de: bool) -> Option<GenelKayit<'_>> {
    // `[29-Dec-2026 ...`; çekirdeğin syslog'daki satırları da köşeli parantezle başlar
    if satir.as_bytes().get(3) != Some(&b'-') {
        return None;
    }
    let (zaman, metin) = satir.strip_prefix('[')?.split_once("] ")?;
    let an = php_zamani(zaman)?;
    if let Some(FpmSatiri::Kayit(seviye, mesaj, ek)) = fpm_satiri(metin) {
        return Some(GenelKayit {
            seviye,
            mesaj,
            devamli: true,
            syslog: Some(ek),
            ..GenelKayit::yeni(an)
        });
    }
    let (seviye, metin) = php_seviyesi(metin)?;
    let bos = matches!(&metin, Cow::Borrowed(metin) if metin.is_empty());
    (!bos && (seviyesiz_de || seviye.is_some())).then_some(GenelKayit {
        seviye: seviye.unwrap_or(Seviye::Info),
        mesaj: metin,
        devamli: true,
        ..GenelKayit::yeni(an)
    })
}

/// PHP-FPM'in bir yığın izinin satırını taşıyan satırı kayıt değildir.
pub fn fpm_devami(satir: &str) -> bool {
    satir.as_bytes().get(3) == Some(&b'-')
        && satir
            .split_once("] ")
            .is_some_and(|(_, metin)| matches!(fpm_satiri(metin), Some(FpmSatiri::Devam)))
}

/// Bir işçinin yazdığını taşıyan satır: `WARNING: [pool www] child 12 said into stderr: "..."`.
fn fpm_satiri(metin: &str) -> Option<FpmSatiri<'_>> {
    syslog::fpm(metin.strip_prefix("WARNING: ")?)
}

/// PHP'nin kendi sunucusunun (`php -S`, `artisan serve`) hataları: `[Tue Dec 29 10:00:01 2026] PHP
/// Fatal error:  ...`. İstekleri `istek_logu`ndadır. Bağlantı satırları kayıttır ki bir hatanın
/// yığın izine karışmasınlar.
fn php_sunucusu(satir: &str) -> Option<GenelKayit<'_>> {
    let (zaman, metin) = satir.strip_prefix('[')?.split_once("] ")?;
    let zaman = apache_zamani(zaman)?;
    let (seviye, mesaj) = if metin.starts_with("PHP ") {
        php_mesaji(metin).or_else(|| {
            let acilis = metin.contains(" Development Server (");
            acilis.then_some((Seviye::Info, Cow::Borrowed(metin)))
        })?
    } else {
        let (_, olay) = metin.rsplit_once(' ')?;
        if !["Accepted", "Closing"].contains(&olay) {
            return None;
        }
        (Seviye::Debug, Cow::Borrowed(olay))
    };
    Some(GenelKayit {
        seviye,
        mesaj,
        devamli: true,
        ..GenelKayit::yeni(Cow::Owned(zaman))
    })
}

/// `PHP Warning:  ...`, `WARNING: ...` (FPM) ya da uygulamanın `error_log()` ile yazdığı.
pub fn php_mesaji(metin: &str) -> Option<(Seviye, Cow<'_, str>)> {
    let (seviye, metin) = php_seviyesi(metin)?;
    Some((seviye.unwrap_or(Seviye::Info), metin))
}

/// `php_mesaji`, yazmıyorsa seviyesiz.
fn php_seviyesi(metin: &str) -> Option<(Option<Seviye>, Cow<'_, str>)> {
    if let Some(geri) = metin.strip_prefix("PHP ") {
        // `PHP Stack trace:` ve `PHP   1. {main}()` bir önceki hatanın devamıdır
        let (tur, geri) = geri.split_once(": ")?;
        let seviye = php_hatasi(tur)?;
        return Some((Some(seviye), Cow::Owned([tur, ": ", geri.trim()].concat())));
    }
    if let Some((ad, geri)) = metin.split_once(": ")
        && ad.bytes().all(|bayt| bayt.is_ascii_uppercase())
        && let Some(seviye) = seviye_adi(ad)
    {
        return Some((Some(seviye), Cow::Borrowed(geri.trim())));
    }
    Some((bastaki_seviye(metin), Cow::Borrowed(metin.trim())))
}

/// PHP'nin hata türü. İşi durduranlar CRITICAL'dır.
fn php_hatasi(tur: &str) -> Option<Seviye> {
    Some(match tur {
        "Fatal error" | "Parse error" => Seviye::Critical,
        "Recoverable fatal error" => Seviye::Error,
        "Warning" => Seviye::Warning,
        "Notice" | "Deprecated" | "Strict Standards" => Seviye::Notice,
        _ => return None,
    })
}

/// `Tue Dec 29 10:00:01.123456 2026` → `2026-12-29 10:00:01`: gün adı, ay, gün (tek basamaklıysa
/// önünde boşluk), saat, yıl.
pub fn apache_zamani(zaman: &str) -> Option<String> {
    let mut alanlar = zaman.split_ascii_whitespace().skip(1);
    let ay = ay_no(alanlar.next()?.as_bytes())?;
    let (gun, saat, yil) = (alanlar.next()?, alanlar.next()?, alanlar.next()?);
    if alanlar.next().is_some() {
        return None;
    }
    let saat = saat.split('.').next()?;
    let zaman = format!("{yil}-{ay:02}-{gun:0>2} {saat}");
    if zaman.len() != 19 || !datetime::is_record_time(&zaman) {
        return None;
    }
    Some(zaman)
}

/// Apache'nin hata logu: `[Tue Dec 29 10:00:01.123456 2026] [core:error] [pid 12:tid 13] [client
/// 203.0.113.7:4] mesaj, referer: ...`. Sürecin, istemcinin ve `referer`in bilgileri okunmaz.
fn apache(satir: &str) -> Option<GenelKayit<'_>> {
    let (zaman, kalan) = satir.strip_prefix('[')?.split_once("] [")?;
    let zaman = apache_zamani(zaman)?;
    let (seviye, mut metin) = kalan.split_once("] ")?;
    // Sürüm 2.4'te modülün adıyla: `core:error`, `trace1` … `trace8`
    let seviye = seviye.rsplit(':').next()?;
    let seviye = seviye_adi(seviye.trim_end_matches(|harf: char| harf.is_ascii_digit()))?;
    while let Some(geri) = metin
        .strip_prefix("[pid ")
        .or_else(|| metin.strip_prefix("[client "))
        .or_else(|| metin.strip_prefix("[remote "))
    {
        metin = geri.split_once("] ")?.1;
    }
    let metin = metin
        .rsplit_once(", referer: ")
        .map_or(metin, |(metin, _)| metin)
        .trim();
    // mod_php: hatanın türü Apache'nin seviyesinden kesindir. Yığın izinin satırları kayıt değildir
    let (seviye, mesaj) = match metin.strip_prefix("PHP ") {
        Some(_) => php_mesaji(metin)?,
        None => (seviye, Cow::Borrowed(metin)),
    };
    Some(GenelKayit {
        seviye,
        mesaj,
        ..GenelKayit::yeni(Cow::Owned(zaman))
    })
}

#[cfg(test)]
mod testler {
    use super::*;

    fn oku(satir: &str) -> Option<(String, Seviye, String)> {
        ayristir(satir).or_else(|| ender(satir)).map(|kayit| {
            assert!(datetime::is_record_time(&kayit.zaman), "{}", kayit.zaman);
            (
                kayit.zaman.into_owned(),
                kayit.seviye,
                kayit.mesaj.into_owned(),
            )
        })
    }

    fn denetle(durumlar: &[(&str, &str, Seviye, &str)]) {
        for &(satir, zaman, seviye, mesaj) in durumlar {
            assert_eq!(
                oku(satir),
                Some((zaman.to_owned(), seviye, mesaj.to_owned())),
                "{satir}"
            );
        }
    }

    #[test]
    fn java_loglari() {
        denetle(&[
            (
                "2026-12-29 10:00:01,123 ERROR [main] com.magaza.Odeme - baglanti koptu",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "com.magaza.Odeme: baglanti koptu",
            ),
            (
                "2026-12-29 10:00:01.123 [http-nio-8080-exec-7] WARN  c.m.Odeme - yavas: 12 sn",
                "2026-12-29 10:00:01",
                Seviye::Warning,
                "c.m.Odeme: yavas: 12 sn",
            ),
            (
                "2026-12-29T10:00:01.123+03:00 ERROR 12345 --- [magaza] [nio-8080-exec-1] c.m.Odeme  : baglanti koptu",
                "2026-12-29T10:00:01+03:00",
                Seviye::Error,
                "c.m.Odeme: baglanti koptu",
            ),
            (
                "2026-12-29 10:00:01.123  INFO 12345 --- [           main] c.m.Uygulama    : Started",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "c.m.Uygulama: Started",
            ),
            (
                "29-Dec-2026 10:00:01.123 SEVERE [main] org.apache.catalina.startup.Catalina.start Sunucu durdu",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "org.apache.catalina.startup.Catalina.start: Sunucu durdu",
            ),
            (
                "[2026-12-29T10:00:01,123][WARN ][o.e.c.Kume] [dugum-1] disk doluyor",
                "2026-12-29T10:00:01",
                Seviye::Warning,
                "[o.e.c.Kume] [dugum-1] disk doluyor",
            ),
            (
                "INFO  [2026-12-29 10:00:01,123] com.magaza.Odeme: hazir",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "com.magaza.Odeme: hazir",
            ),
        ]);
    }

    #[test]
    fn python_loglari() {
        denetle(&[
            (
                "2026-12-29 10:00:01,123 - magaza.odeme - ERROR - baglanti koptu",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "magaza.odeme: baglanti koptu",
            ),
            (
                "[2026-12-29 10:00:01,123] ERROR in app: Exception on /siparis [GET]",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "in app: Exception on /siparis [GET]",
            ),
            (
                "[2026-12-29 10:00:01 +0300] [1234] [CRITICAL] WORKER TIMEOUT (pid:1240)",
                "2026-12-29 10:00:01+0300",
                Seviye::Critical,
                "WORKER TIMEOUT (pid:1240)",
            ),
            (
                "[2026-12-29 10:00:01,123: ERROR/ForkPoolWorker-1] Task magaza.al raised",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "Task magaza.al raised",
            ),
            (
                "2026-12-29 10:00:01.123 | SUCCESS  | magaza.odeme:al:42 - tamam",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "magaza.odeme:al: tamam",
            ),
            (
                "ERROR 2026-12-29 10:00:01,123 views 12 34 patladi",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "views 12 34 patladi",
            ),
        ]);
    }

    #[test]
    fn dotnet_ruby_ve_digerleri() {
        denetle(&[
            (
                "2026-12-29 10:00:01 fail: Magaza.Odeme[0] baglanti koptu",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "Magaza.Odeme: baglanti koptu",
            ),
            (
                "[2026-12-29T10:00:01Z] dbug: Magaza.Odeme[-7]",
                "2026-12-29T10:00:01Z",
                Seviye::Debug,
                "Magaza.Odeme",
            ),
            (
                "E, [2026-12-29T10:00:01.123456 #1234] ERROR -- magaza: odeme: koptu",
                "2026-12-29T10:00:01",
                Seviye::Error,
                "magaza: odeme: koptu",
            ),
            (
                "I, [2026-12-29T10:00:01.123456 #1234]  INFO -- : basladi",
                "2026-12-29T10:00:01",
                Seviye::Info,
                "basladi",
            ),
            (
                "2026/12/29 10:00:01 basladi",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "basladi",
            ),
            (
                "2026/12/29 10:00:01.123456 /srv/a/sunucu.go:42: odeme: koptu",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "odeme: koptu",
            ),
            (
                "2026/12/29 10:00:01 http: panic serving 127.0.0.1:5: x",
                "2026-12-29 10:00:01",
                Seviye::Critical,
                "http: panic serving 127.0.0.1:5: x",
            ),
            (
                "2026-12-29 10:00:01,123 - util.py[WARNING]: yavas",
                "2026-12-29 10:00:01",
                Seviye::Warning,
                "util.py: yavas",
            ),
            (
                "2026-12-29T10:00:01.123456Z 0 [System] [MY-010116] [Server] starting",
                "2026-12-29T10:00:01Z",
                Seviye::Info,
                "[MY-010116] [Server] starting",
            ),
            (
                "2026-12-29 10:00:01 0 [Note] InnoDB: Completed",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "InnoDB: Completed",
            ),
        ]);
        denetle(&[
            (
                "[ERROR] 2026-12-29 10:00:01 baglanti koptu",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "baglanti koptu",
            ),
            (
                "F, [2026-12-29T10:00:01.123456 #1] FATAL -- magaza:",
                "2026-12-29T10:00:01",
                Seviye::Critical,
                "magaza",
            ),
        ]);
        let altta = |satir| ayristir(satir).unwrap().metin_altta;
        assert!(altta("F, [2026-12-29T10:00:01.123456 #1] FATAL -- :"));
        assert!(altta("2026-12-29 10:00:01 fail: Magaza.Odeme[0]"));
        assert!(!altta("2026-12-29 10:00:01 fail: Magaza.Odeme[0] a"));
        for satir in [
            "E, [2026-12-29T10:00:01.123456] ERROR -- a: b",
            "Ee, [2026-12-29T10:00:01.123456 #1] ERROR -- a: b",
            "E, [2026-12-29T10:00:01.123456 #1] BASKA -- a: b",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    #[test]
    fn oteki_programlar() {
        denetle(&[
            // zap, slog, winston, Serilog
            (
                "2026-12-29T10:00:01.123+0300\terror\todeme/al.go:42\tbaglanti koptu",
                "2026-12-29T10:00:01+0300",
                Seviye::Error,
                "odeme/al.go: baglanti koptu",
            ),
            (
                "2026/12/29 10:00:01 WARN yavas sure=3",
                "2026-12-29 10:00:01",
                Seviye::Warning,
                "yavas sure=3",
            ),
            (
                "2026-12-29T10:00:01.123Z error: baglanti koptu",
                "2026-12-29T10:00:01Z",
                Seviye::Error,
                "baglanti koptu",
            ),
            (
                "2026-12-29 10:00:01.123 +03:00 [ERR] baglanti koptu",
                "2026-12-29 10:00:01+03:00",
                Seviye::Error,
                "baglanti koptu",
            ),
            // PostgreSQL, MySQL, Supervisor
            (
                "2026-12-29 10:00:01.123 +03 [812] ERROR:  relation \"a\" does not exist",
                "2026-12-29 10:00:01+0300",
                Seviye::Error,
                "relation \"a\" does not exist",
            ),
            (
                "2026-12-29 10:00:01.123 CET [812] LOG:  checkpoint complete",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "checkpoint complete",
            ),
            (
                "2026-12-29T10:00:01.123456Z 0 [Warning] [MY-010068] [Server] CA kendi imzali",
                "2026-12-29T10:00:01Z",
                Seviye::Warning,
                "[MY-010068] [Server] CA kendi imzali",
            ),
            // MariaDB gece yarısından sonra da
            (
                "2026-12-29  0:00:01 31 [Warning] Access denied for user 'a'@'b'",
                "2026-12-29 00:00:01",
                Seviye::Warning,
                "Access denied for user 'a'@'b'",
            ),
            (
                "2026-12-29  9:00:01 0 [ERROR] InnoDB: disk dolu",
                "2026-12-29 09:00:01",
                Seviye::Error,
                "InnoDB: disk dolu",
            ),
            (
                "2026-12-29 10:00:01,123 INFO spawned: 'kuyruk' with pid 12",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "spawned: 'kuyruk' with pid 12",
            ),
            (
                "2026-12-29 10:00:01 ERROR",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "",
            ),
        ]);
    }

    #[test]
    fn bulut_ve_veritabani_loglari() {
        const Z: &str = "2026-12-29 10:00:01";
        denetle(&[
            // Django'nun önerdiği biçim, Rust'ın env_logger'ı, CodeIgniter, PM2
            (
                "[29/Dec/2026 10:00:01] ERROR [magaza.odeme:42] baglanti koptu",
                Z,
                Seviye::Error,
                "magaza.odeme: baglanti koptu",
            ),
            (
                "[2026-12-29T10:00:01Z WARN  magaza::odeme] yavas",
                "2026-12-29T10:00:01Z",
                Seviye::Warning,
                "magaza::odeme: yavas",
            ),
            (
                "ERROR - 2026-12-29 10:00:01 --> baglanti koptu",
                Z,
                Seviye::Error,
                "baglanti koptu",
            ),
            (
                "2026-12-29T10:00:01: Error: baglanti koptu",
                "2026-12-29T10:00:01",
                Seviye::Error,
                "Error: baglanti koptu",
            ),
            (
                "2026-12-29T10:00:01: basladi",
                "2026-12-29T10:00:01",
                Seviye::Info,
                "basladi",
            ),
            // Python'un varsayılanı, önünde kapsayıcının zamanı (`zarf`)
            (
                "2026-12-29T10:00:01.123456789Z ERROR:magaza.odeme:tutar: 5",
                "2026-12-29T10:00:01Z",
                Seviye::Error,
                "magaza.odeme: tutar: 5",
            ),
            // AWS Lambda
            (
                "2026-12-29T10:00:01.123Z\t8f5c2a10-6b7d-4e21-9c3f-0a1b2c3d4e5f\tERROR\tbaglanti koptu",
                "2026-12-29T10:00:01Z",
                Seviye::Error,
                "baglanti koptu",
            ),
            (
                "2026-12-29T10:00:01.123Z\tundefined\tWARN\tyavas",
                "2026-12-29T10:00:01Z",
                Seviye::Warning,
                "yavas",
            ),
            (
                "123:M 29 Dec 2026 10:00:01.123 # disk dolu",
                Z,
                Seviye::Warning,
                "disk dolu",
            ),
            (
                "7:C 9 Dec 2026 10:00:01.123 * basladi",
                "2026-12-09 10:00:01",
                Seviye::Notice,
                "basladi",
            ),
            (
                "2026.12.29 10:00:01.123456 [ 12 ] {8f5c2a10-6b7d} <Error> Uygulama: baglanti koptu",
                Z,
                Seviye::Error,
                "Uygulama: baglanti koptu",
            ),
            (
                "2026.12.29 10:00:01.123456 [ 12 ] {} <Information> Uygulama: basladi",
                Z,
                Seviye::Info,
                "Uygulama: basladi",
            ),
            // PHP'nin kendi sunucusu
            (
                "[Tue Dec 29 10:00:01 2026] PHP Fatal error:  Uncaught A: b in /srv/a.php:3",
                Z,
                Seviye::Critical,
                "Fatal error: Uncaught A: b in /srv/a.php:3",
            ),
            (
                "[Tue Dec 29 10:00:01 2026] PHP 8.5.1 Development Server (http://a:1) started",
                Z,
                Seviye::Info,
                "PHP 8.5.1 Development Server (http://a:1) started",
            ),
            (
                "[Tue Dec 29 10:00:01 2026] [::1]:53412 Closing",
                Z,
                Seviye::Debug,
                "Closing",
            ),
            // SQL Server
            (
                "2026-12-29 10:00:01.12 spid5s      Error: 823, Severity: 24, State: 2.",
                Z,
                Seviye::Critical,
                "Error: 823, Severity: 24, State: 2.",
            ),
            (
                "2026-12-29 10:00:01.12 Logon       Error: 18456, Severity: 14, State: 8.",
                Z,
                Seviye::Error,
                "Error: 18456, Severity: 14, State: 8.",
            ),
            (
                "2026-12-29 10:00:01.12 Server      Basladi",
                Z,
                Seviye::Info,
                "Basladi",
            ),
        ]);
        for satir in [
            "2026-12-29T10:00:01:     at al (/srv/a.js:1:2)",
            "2026-12-29 10:00:01: bir cümle",
            "2026-12-29 10:00:01 spid5s iki  bosluk",
            "2026-12-29 10:00:01 Yedek  alindi",
            "123:M 29 Dec 2026 10:00:01.123 ? a",
            "123:K 29 Dec 2026 10:00:01.123 # a",
            "2026.12.29 10:00:01 [ 12 ] {a} <Yok> b",
            "2026.12.29 10:00:01 {a} <Error> b",
            "[2026-12-29T10:00:01Z ERROR iki kelime] a",
            "2026-12-29T10:00:01Z ERROR:iki kelime:a",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    /// `log_line_prefix`in yaygın ayarlarının hepsinde aynı kayıt okunur.
    #[test]
    fn postgresql_onekleri() {
        for onek in [
            // Varsayılan, Debian ve Ubuntu (yenisi ve eskisi), belgedeki örnek
            " [812] ",
            " [812] magaza@magaza ",
            " [812-3] magaza@magaza ",
            " [672c8a1f.4b1] magaza@magaza ",
            " [812] [unknown]@[unknown] ",
            " [812] magaza@magaza/PostgreSQL JDBC Driver ",
            // pgBadger, Google Cloud, Zalando'nun Kubernetes imajı
            " [812]: user=magaza,db=magaza,app=[unknown],client=10.0.0.5 ",
            " [812]: [3-1] db=,user= ",
            " [812]: [3-1] 672c8a1f.4b1 0 magaza magaza psql 10.0.0.5 ",
            " [812]: [3-1] 672c8a1f.32c 0     ",
            // Amazon RDS
            ":10.0.0.5(51234):magaza@magaza:[812]:",
            ":[local]:rdsadmin@rdsadmin:[812]: ",
            "::@:[812]:",
        ] {
            let satir = |ad| {
                format!("2026-12-29 10:00:01.123 UTC{onek}{ad}:  relation \"a: b\" does not exist")
            };
            for (ad, seviye) in [
                ("DEBUG", Seviye::Debug),
                ("LOG", Seviye::Info),
                ("INFO", Seviye::Info),
                ("NOTICE", Seviye::Notice),
                ("WARNING", Seviye::Warning),
                ("ERROR", Seviye::Error),
                ("FATAL", Seviye::Critical),
                ("PANIC", Seviye::Critical),
            ] {
                denetle(&[(
                    &satir(ad),
                    "2026-12-29 10:00:01Z",
                    seviye,
                    "relation \"a: b\" does not exist",
                )]);
            }
            // Kaydın devamı
            for ad in [
                "DETAIL",
                "HINT",
                "QUERY",
                "CONTEXT",
                "STATEMENT",
                "LOCATION",
            ] {
                assert_eq!(oku(&satir(ad)), None, "{}", satir(ad));
            }
        }
        for satir in [
            "2026-12-29 10:00:01 [812] magaza@magaza ERROR: a",
            "2026-12-29 10:00:01 [812] magaza@magaza Error:  a",
            "2026-12-29 10:00:01 [main] magaza@magaza ERROR:  a",
            "2026-12-29 10:00:01 [] magaza@magaza ERROR:  a",
            "2026-12-29 10:00:01:10.0.0.5:magaza@magaza:[main]:ERROR:  a",
            "2026-12-29 10:00:01 Yedek alindi, ERROR:  yok",
            "2026-12-29 10:00:01 [812] SQLSTATE[42P01]: Undefined table: 7 ERROR:  a",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    #[test]
    fn php_hata_logu() {
        denetle(&[
            (
                "[29-Dec-2026 10:00:01 UTC] PHP Fatal error:  Uncaught PDOException: yok in /srv/a.php:3",
                "2026-12-29 10:00:01Z",
                Seviye::Critical,
                "Fatal error: Uncaught PDOException: yok in /srv/a.php:3",
            ),
            (
                "[29-Dec-2026 10:00:01 Europe/Istanbul] PHP Warning:  Undefined variable $a in /srv/a.php on line 3",
                "2026-12-29 10:00:01",
                Seviye::Warning,
                "Warning: Undefined variable $a in /srv/a.php on line 3",
            ),
            (
                "[29-Dec-2026 10:00:01] WARNING: [pool www] child 12 exited on signal 11",
                "2026-12-29 10:00:01",
                Seviye::Warning,
                "[pool www] child 12 exited on signal 11",
            ),
            (
                "[29-Dec-2026 10:00:01.123456] NOTICE: ready to handle connections",
                "2026-12-29 10:00:01",
                Seviye::Notice,
                "ready to handle connections",
            ),
            (
                "[29-Dec-2026 10:00:01 UTC] odeme basladi: 5",
                "2026-12-29 10:00:01Z",
                Seviye::Info,
                "odeme basladi: 5",
            ),
        ]);
        // Seviyesi yazmayan da kendi dosyasında bir kayıttır
        let seviyesiz = "[29-Dec-2026 10:00:01 UTC] odeme basladi: 5";
        assert!(ayristir(seviyesiz).is_some() && seviyeli(seviyesiz).is_none());
        for satir in [
            "[29-Dec-2026 10:00:01 UTC] PHP Stack trace:",
            "[29-Dec-2026 10:00:01 UTC] PHP   1. {main}() /srv/a.php:0",
            "[29-Dec-2026 10:00:01 UTC] ",
            "[31-Feb-2026 10:00:01 UTC] PHP Warning:  a",
            "[29-Dec-2026 10:00:01 iki kelime] PHP Warning:  a",
            "[29-Dec-2026] PHP Warning:  a",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    #[test]
    fn apache_hata_logu() {
        denetle(&[
            (
                "[Tue Dec 29 10:00:01.123456 2026] [core:error] [pid 12:tid 13] [client 203.0.113.7:4] AH00037: a, referer: https://x.test/?t=1",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "AH00037: a",
            ),
            (
                "[Tue Dec  1 10:00:01 2026] [warn] eski surum",
                "2026-12-01 10:00:01",
                Seviye::Warning,
                "eski surum",
            ),
            (
                "[Tue Dec 29 10:00:01.123456 2026] [php:error] [pid 12] PHP Fatal error:  Uncaught a",
                "2026-12-29 10:00:01",
                Seviye::Critical,
                "Fatal error: Uncaught a",
            ),
            (
                "[Tue Dec 29 10:00:01 2026] [ssl:trace3] [pid 12] a",
                "2026-12-29 10:00:01",
                Seviye::Debug,
                "a",
            ),
        ]);
        for satir in [
            "[Tue Dec 32 10:00:01 2026] [core:error] a",
            "[Tue Dec 29 10:00:01 2026] [core:kirmizi] a",
            "[Tue Dec 29 10:00:01 2026] [php:error] [pid 12] PHP Stack trace:",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    /// Zamanla başlayan cümleler, yığın izleri ve seviyesi yazmayan satırlar kayıt değildir.
    #[test]
    fn baslik_olmayan_satirlar() {
        for satir in [
            "",
            "[",
            "2026",
            "2026-12-29 10:00:01",
            "2026-12-29 10:00:01 Yedek alindi, ERROR yok",
            "2026-12-29 10:00:01 baglanti error verdi",
            "2026-12-29 10:00:01 ALL TESTS PASSED",
            "2026-12-29 10:00:01 WAR yuklendi",
            "2026-12-29 10:00:01 500 kayit",
            "2026-12-29 10:00:01 [812] DETAIL:  Key (id)=(5)",
            "2026-02-30 10:00:01 ERROR a",
            "2026-12-29 10:00:01x ERROR a",
            "2026-12-29 10:00:01. ERROR a",
            "2026-12-29 10:00:01+99:00 ERROR a",
            "2026-12-29 10:00:0ş ERROR a",
            "2026-12-29  :00:01 ERROR a",
            "2026-12-29   9:00:01 ERROR a",
            "2026-12-29T 9:00:01 ERROR a",
            "10:00:01.123 [main] ERROR com.magaza.Odeme - a",
            "\tat com.magaza.Odeme.al(Odeme.java:42)",
            "Traceback (most recent call last):",
            "ERROR baglanti koptu",
            "ERROR",
            "[ERROR] baglanti koptu",
            "[ERROR",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    #[test]
    fn iki_satirlik_kayitlar() {
        for (bas, zaman) in [
            ("Dec 29, 2026 10:00:01 AM", "2026-12-29 10:00:01"),
            ("Dec 9, 2026 12:00:01 AM", "2026-12-09 00:00:01"),
            ("Dec 29, 2026 12:00:01 PM", "2026-12-29 12:00:01"),
            ("May 29, 2026 1:00:01\u{202f}PM", "2026-05-29 13:00:01"),
            ("Ağu 29, 2026 1:00:01 ÖS", "2026-08-29 13:00:01"),
        ] {
            let basi = iki_satirin_basi(&format!("{bas} com.magaza.Odeme al")).unwrap();
            let kayit = iki_satirin_sonu(basi, "SEVERE: baglanti: koptu").unwrap();
            assert_eq!(kayit.zaman, zaman);
            assert_eq!(kayit.seviye, Seviye::Error);
            assert_eq!(kayit.mesaj, "com.magaza.Odeme.al: baglanti: koptu");
        }
        let basi = || iki_satirin_basi("Dec 29, 2026 10:00:01 AM a.B").unwrap();
        assert_eq!(iki_satirin_sonu(basi(), "INFO: a").unwrap().mesaj, "a.B: a");
        for satir in ["", "a", "BASLIK: a", "SEVERE a", "10:00: a"] {
            assert_eq!(iki_satirin_sonu(basi(), satir), None, "{satir}");
        }
        for satir in [
            "Dec 29, 2026 10:00:01 AM",
            "Dec 29, 2026 10:00:01 AM uc kelime var",
            "Dec 29, 2026 13:00:01 PM a.B",
            "Dec 29, 2026 0:00:01 AM a.B",
            "Dec 32, 2026 10:00:01 AM a.B",
            "Dec 29, 2026 10:00:01 XM a.B",
            "Dec 29, 2026 10:00 AM a.B",
            "Baz 29, 2026 10:00:01 AM a.B",
            "Dec 29 10:00:01 web1 a: b",
        ] {
            assert_eq!(iki_satirin_basi(satir), None, "{satir}");
        }
        let satir = "Ağu 29, 2026 1:00:01\u{202f}ÖS a.B c";
        for (yer, _) in satir.char_indices() {
            for ek in ["", "ş", ",", " ", ":", "9"] {
                iki_satirin_basi(&[&satir[..yer], ek, &satir[yer..]].concat());
                iki_satirin_basi(&[&satir[..yer], ek].concat());
            }
        }
    }

    /// Yarım kalmış, bozulmuş ya da ASCII olmayan harflerle karışmış hiçbir satır çökertmez.
    #[test]
    fn her_baytta_bozulabilir() {
        for satir in [
            "2026-12-29T10:00:01.123+03:00 ERROR 12345 --- [main] c.m.Odeme : baglanti koptu",
            "[2026-12-29 10:00:01,123: ERROR/MainProcess] a",
            "2026-12-29 10:00:01.123 | ERROR | magaza.odeme:al:42 - a",
            "29-Dec-2026 10:00:01.123 SEVERE [main] org.apache.catalina.X.y a",
            "[29-Dec-2026 10:00:01 UTC] PHP Fatal error:  Uncaught a",
            "[Tue Dec 29 10:00:01.123456 2026] [core:error] [pid 12] [client 1] a, referer: b",
            "ERROR [2026-12-29 10:00:01 +0300] a.b: c",
            "2026-12-29  9:00:01.123 UTC [812]: [3-1] a@b ERROR:  c",
            "2026-12-29 10:00:01 UTC:10.0.0.5(5):a@b:[812]:ERROR:  c",
        ] {
            for yer in 0..=satir.len() {
                oku(&satir[..yer]);
                for ek in ["ş", "]", "[", " ", "-", ":", "|", "\t", "9", "\u{1f600}"] {
                    oku(&[&satir[..yer], ek, &satir[yer..]].concat());
                    if yer < satir.len() {
                        oku(&[&satir[..yer], ek, &satir[yer + 1..]].concat());
                    }
                }
            }
        }
    }
}
