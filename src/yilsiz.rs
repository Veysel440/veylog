//! Zamanının yılı yazmayan uygulama logları: Kubernetes'in bileşenleri ve Google'ın C++, Go ve
//! Python kütüphaneleri (klog, glog, absl), Android'in `logcat`'i.
//!
//! ```text
//! E1229 10:00:01.123456    1 reflector.go:138] baglanti koptu       klog
//! 12-29 10:00:01.123  1234  5678 E Magaza  : baglanti koptu         logcat
//! ```
//!
//! Yıl, syslog'daki gibi, logun en geç yazıldığı andan bulunur (`syslog::yili_bul`).

use std::borrow::Cow;

use crate::datetime::DateTime;
use crate::genel_log::GenelKayit;
use crate::kayit::Seviye;
use crate::syslog::en_yeni_yil;

/// Satır bu loglardan birinin kaydıysa kayıt. `tarih`: log en geç ne zaman yazıldı.
pub fn ayristir(satir: &str, tarih: Option<DateTime>) -> Option<GenelKayit<'_>> {
    match satir.as_bytes() {
        [b'I' | b'W' | b'E' | b'F', b'0' | b'1', ..] => klog(satir, tarih?),
        [b'0' | b'1', _, b'-', ..] => logcat(satir, tarih?),
        _ => None,
    }
}

fn harfin_seviyesi(harf: &str) -> Option<Seviye> {
    Some(match harf {
        "V" | "D" => Seviye::Debug,
        "I" => Seviye::Info,
        "W" => Seviye::Warning,
        "E" => Seviye::Error,
        "F" | "A" => Seviye::Critical,
        _ => return None,
    })
}

/// Ayı, günü ve saati bilinen bir anın yılı.
fn yili_bul(ay: &str, gun: &str, saat: &str, tarih: DateTime) -> Option<DateTime> {
    let sayi = |metin: &str| {
        let iki = metin.len() == 2 && metin.bytes().all(|bayt| bayt.is_ascii_digit());
        metin.parse().ok().filter(|_| iki)
    };
    let mut saat = saat.split(':').map(sayi);
    let mut sirada = || saat.next().flatten();
    let saat = [sirada()?, sirada()?, sirada()?];
    en_yeni_yil(sayi(ay)?, sayi(gun)?, saat, tarih)
}

/// `10:00:01.123`: saatin iç biçimi ve kesirden sonrası.
fn saat(metin: &str) -> Option<(&str, &str)> {
    let (saat, kalan) = metin.split_at_checked(8)?;
    let kesirsiz = kalan
        .strip_prefix('.')?
        .trim_start_matches(|harf: char| harf.is_ascii_digit());
    kesirsiz.starts_with(' ').then_some((saat, kesirsiz))
}

fn kayit<'a>(zaman: DateTime, seviye: Seviye, modul: &'a str, metin: &'a str) -> GenelKayit<'a> {
    GenelKayit {
        seviye,
        mesaj: Cow::Owned([modul, ": ", metin.trim()].concat()),
        devamli: true,
        ..GenelKayit::yeni(Cow::Owned(zaman.to_string()))
    }
}

/// `Lmmdd hh:mm:ss.uuuuuu iş-parçacığı dosya:satır] metin`. Satır numarası her sürümde kayar,
/// okunmaz.
fn klog(satir: &str, tarih: DateTime) -> Option<GenelKayit<'_>> {
    let (harf, kalan) = satir.split_at_checked(1)?;
    let (gun, kalan) = kalan.split_once(' ')?;
    let (saat, kalan) = saat(kalan)?;
    if gun.len() != 4 {
        return None;
    }
    let zaman = yili_bul(gun.get(..2)?, gun.get(2..)?, saat, tarih)?;
    let (surec, metin) = kalan.split_once("] ")?;
    let (surec, yer) = surec.trim().split_once(' ')?;
    let (dosya, no) = yer.rsplit_once(':')?;
    let sayi = |metin: &str| !metin.is_empty() && metin.bytes().all(|b| b.is_ascii_digit());
    (sayi(surec) && sayi(no) && !dosya.contains(' ')).then(|| {
        kayit(
            zaman,
            harfin_seviyesi(harf).unwrap_or(Seviye::Info),
            dosya,
            metin,
        )
    })
}

/// `logcat -v threadtime`, varsayılanı: `aa-gg ss:dd:ss.mmm süreç iş-parçacığı seviye etiket : metin`
fn logcat(satir: &str, tarih: DateTime) -> Option<GenelKayit<'_>> {
    let (gun, kalan) = satir.split_once(' ')?;
    let (ay, gun) = gun.split_once('-')?;
    let (saat, kalan) = saat(kalan)?;
    let mut kalan = kalan.trim_start();
    for _ in 0..2 {
        let (sayi, geri) = kalan.split_once(' ')?;
        if !sayi.bytes().all(|bayt| bayt.is_ascii_digit()) {
            return None;
        }
        kalan = geri.trim_start();
    }
    let (harf, kalan) = kalan.split_once(' ')?;
    let seviye = harfin_seviyesi(harf)?;
    let (etiket, metin) = kalan.split_once(": ")?;
    let zaman = yili_bul(ay, gun, saat, tarih)?;
    Some(kayit(zaman, seviye, etiket.trim(), metin))
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::genel_log;

    fn oku(satir: &str) -> Option<(String, Seviye, String)> {
        // 3 Ocak 2027'de yazılmış bir dosya
        let tarih = DateTime::from_parts(2027, 1, 3, 12, 0, 0);
        let kayit = genel_log::ayristir(satir, tarih)?;
        Some((kayit.zaman.into(), kayit.seviye, kayit.mesaj.into()))
    }

    #[test]
    fn yil_dosyanin_tarihinden_bulunur() {
        for (satir, zaman, seviye, mesaj) in [
            (
                "E1229 10:00:01.123456       1 reflector.go:138] baglanti koptu",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "reflector.go: baglanti koptu",
            ),
            (
                "F0102 10:00:01.123456 1234567 pkg/a.cc:5] \"a\" err=\"b] c\"",
                "2027-01-02 10:00:01",
                Seviye::Critical,
                "pkg/a.cc: \"a\" err=\"b] c\"",
            ),
            (
                "12-29 10:00:01.123  1234  5678 W Magaza  : baglanti: koptu",
                "2026-12-29 10:00:01",
                Seviye::Warning,
                "Magaza: baglanti: koptu",
            ),
        ] {
            let beklenen = (zaman.to_owned(), seviye, mesaj.to_owned());
            assert_eq!(oku(satir), Some(beklenen), "{satir}");
        }
        assert_eq!(
            genel_log::ayristir("E1229 10:00:01.123456 1 a.go:1] a", None),
            None
        );
    }

    #[test]
    fn benzeyen_satirlar() {
        for satir in [
            "E1229 10:00:01 1 a.go:1] a",
            "E1329 10:00:01.123456 1 a.go:1] a",
            "E1229 10:00:01.123456 1 a.go] a",
            "E1229 hatası alındı",
            "I0 yok",
            "12-29 10:00:01.123 1234 5678 X Magaza: a",
            "12-29 10:00:01.123 Magaza: a",
            "12-29 arası",
            "F1ş29 10:00:01.1 1 a:1] a",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }
}
