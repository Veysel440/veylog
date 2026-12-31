//! Laravel'in komutlarının terminale yazdıkları. `queue:work`, `schedule:run` ve `serve` bir
//! servis olarak çalışınca (supervisor, systemd, Docker) bu satırlar bir log dosyasında birikir.
//!
//! ```text
//!   2026-12-29 10:00:01 App\Jobs\OdemeAl ................. RUNNING            queue:work
//!   2026-12-29 10:00:02 App\Jobs\OdemeAl ............ 812.34ms FAIL
//!   2026-12-29 10:00:01 Running ['artisan' rapor:gonder] ... 1s DONE          schedule:run
//!   2026-12-29 10:00:01 /siparis/15 ............... ~ 512.10ms                serve
//! [2026-12-29 10:00:01][812] Processing: App\Jobs\OdemeAl                     Laravel 8 ve öncesi
//! ```
//!
//! Mesaj durum ve işin adıdır: `FAIL:App\Jobs\OdemeAl`. Bitişik yazılır, yoksa Drain iki kelimelik
//! mesajları `FAIL <*>` diye birleştirir ve hangi işin başarısız olduğu kalıpta görünmez. Süre ve
//! `-v`nin eklediği iş numarası okunmaz. `FAIL` ve `Failed` ERROR'dur, gerisi INFO. Hatanın nedeni
//! bu satırlarda yazmaz, `laravel.log`dadır.
//!
//! Satır tek başına, iki ucundan tanınır: başında zaman, sonunda bir durum (ya da `~` ve süre),
//! aralarında noktalar. Uzun bir ada nokta sığmaz, yerinde iki boşluk kalır.

use std::borrow::Cow;

use crate::datetime;
use crate::genel_log::GenelKayit;
use crate::kayit::Seviye;

/// Satır bir komutun kendi çıktısıysa kayıt.
pub fn ayristir(satir: &str) -> Option<GenelKayit<'_>> {
    match satir.strip_prefix("  ") {
        Some(metin) => iki_uclu(metin),
        None => eski_kuyruk(satir),
    }
}

/// Başındaki iki boşluk atılmış satır.
pub fn iki_uclu(metin: &str) -> Option<GenelKayit<'_>> {
    if !metin.starts_with(|harf: char| harf.is_ascii_digit()) {
        return None;
    }
    let (zaman, kalan) = zaman_ayir(metin)?;
    let kalan = kalan.strip_prefix(' ')?.trim_end();
    let (seviye, mesaj) = is_satiri(kalan).or_else(|| istek_satiri(kalan))?;
    Some(GenelKayit {
        seviye,
        mesaj,
        ..GenelKayit::yeni(Cow::Borrowed(zaman))
    })
}

fn zaman_ayir(metin: &str) -> Option<(&str, &str)> {
    let (zaman, kalan) = metin.split_at_checked(19)?;
    datetime::is_record_time(zaman).then_some((zaman, kalan))
}

/// `App\Jobs\OdemeAl ............ 812.34ms FAIL`
fn is_satiri(metin: &str) -> Option<(Seviye, Cow<'_, str>)> {
    let (is, durum) = metin.rsplit_once(' ')?;
    let seviye = match durum {
        "FAIL" => Seviye::Error,
        "RUNNING" | "DONE" | "SKIPPED" => Seviye::Info,
        _ => return None,
    };
    let ad = noktasiz(suresiz(is))?;
    let (ad, ek) = zamanlanmis(ad).unwrap_or((sinif(ad), ""));
    Some((seviye, Cow::Owned([durum, ":", ad, ek].concat())))
}

/// `Running ['artisan' rapor:gonder --gun=3] in background` → (`rapor:gonder --gun=3`, ` in
/// background`)
fn zamanlanmis(metin: &str) -> Option<(&str, &str)> {
    let (komut, ek) = metin.strip_prefix("Running [")?.rsplit_once(']')?;
    let artisan = ["'artisan' ", "\"artisan\" ", "artisan "];
    let yalin = artisan.iter().find_map(|bas| komut.strip_prefix(bas));
    Some((yalin.unwrap_or(komut), ek))
}

/// `App\Jobs\OdemeAl 812 redis default` (`-v`) → `App\Jobs\OdemeAl`. Sınıf olmayan bir adda boşluk
/// olabilir: `Closure (web.php:12)`.
fn sinif(ad: &str) -> &str {
    match ad.split_once(' ') {
        Some((ilk, _)) if ilk.contains('\\') => ilk,
        _ => ad,
    }
}

/// `/siparis/15?a=1 ............ ~ 512.10ms`
fn istek_satiri(metin: &str) -> Option<(Seviye, Cow<'_, str>)> {
    let (yol, sure) = metin.rsplit_once(" ~ ")?;
    if !yol.starts_with('/') || !sure.split(' ').all(sure_mi) {
        return None;
    }
    let yol = noktasiz(yol)?.split(['?', '#']).next()?;
    Some((Seviye::Info, Cow::Borrowed(yol)))
}

/// Sondaki süre atılmış metin: `812.34ms`, `1m 5s`.
fn suresiz(mut metin: &str) -> &str {
    while let Some((bas, son)) = metin.rsplit_once(' ')
        && sure_mi(son)
    {
        metin = bas;
    }
    metin
}

fn sure_mi(metin: &str) -> bool {
    let birim = metin.trim_start_matches(|harf: char| harf.is_ascii_digit() || ".,".contains(harf));
    metin.starts_with(|harf: char| harf.is_ascii_digit())
        && ["ms", "s", "m", "h", "d"].contains(&birim)
}

/// Sondaki noktalar atılmış ad. Nokta yoksa yerinde bir boşluk kalmış olmalı.
fn noktasiz(metin: &str) -> Option<&str> {
    let dolgu = metin.trim_end();
    let ad = dolgu.trim_end_matches('.');
    let noktali = ad.len() < dolgu.len() && ad.ends_with(' ');
    let ad = match noktali {
        true => ad.trim_end(),
        false if dolgu.len() < metin.len() => dolgu,
        false => return None,
    };
    (!ad.is_empty()).then_some(ad)
}

/// `[2026-12-29 10:00:01][812] Processing: App\Jobs\OdemeAl`. İşin numarası okunmaz.
fn eski_kuyruk(satir: &str) -> Option<GenelKayit<'_>> {
    let (zaman, kalan) = zaman_ayir(satir.strip_prefix('[')?)?;
    let (no, kalan) = kalan.strip_prefix("][")?.split_once("] ")?;
    let (durum, ad) = kalan.split_once(':')?;
    let seviye = match durum {
        "Failed" => Seviye::Error,
        "Processing" | "Processed" => Seviye::Info,
        _ => return None,
    };
    let ad = ad.trim();
    if ad.is_empty() || no.contains(char::is_whitespace) {
        return None;
    }
    Some(GenelKayit {
        seviye,
        mesaj: Cow::Owned([durum, ":", ad].concat()),
        ..GenelKayit::yeni(Cow::Borrowed(zaman))
    })
}

#[cfg(test)]
mod testler {
    use super::*;

    fn oku(satir: &str) -> Option<(Seviye, String)> {
        let kayit = ayristir(satir)?;
        assert_eq!(kayit.zaman, "2026-12-29 10:00:01");
        Some((kayit.seviye, kayit.mesaj.into_owned()))
    }

    #[test]
    fn komutlarin_satirlari() {
        let uzun = r"App\Jobs\Muhasebe\AylikFaturalariHazirlaVeGonderIsi";
        for (satir, seviye, mesaj) in [
            (
                r"App\Jobs\OdemeAl ................. RUNNING",
                Seviye::Info,
                r"RUNNING:App\Jobs\OdemeAl",
            ),
            (
                r"App\Jobs\OdemeAl ............ 812.34ms DONE",
                Seviye::Info,
                r"DONE:App\Jobs\OdemeAl",
            ),
            (
                r"App\Jobs\OdemeAl . 1m 5s FAIL ",
                Seviye::Error,
                r"FAIL:App\Jobs\OdemeAl",
            ),
            // -v: işin numarası, bağlantısı ve kuyruğu
            (
                r"App\Jobs\OdemeAl 812 redis default ... 1,234.50ms FAIL",
                Seviye::Error,
                r"FAIL:App\Jobs\OdemeAl",
            ),
            (
                "Closure (web.php:12) ... 5ms DONE",
                Seviye::Info,
                "DONE:Closure (web.php:12)",
            ),
            (
                "Running ['artisan' rapor:gonder --gun=3] ... 1s FAIL",
                Seviye::Error,
                "FAIL:rapor:gonder --gun=3",
            ),
            (
                "Running [Callback] ... 1s SKIPPED",
                Seviye::Info,
                "SKIPPED:Callback",
            ),
            (
                &format!("{uzun}  12.10ms FAIL"),
                Seviye::Error,
                &format!("FAIL:{uzun}"),
            ),
            (
                &format!("{uzun}  RUNNING"),
                Seviye::Info,
                &format!("RUNNING:{uzun}"),
            ),
            (
                "Running ['artisan' rapor:gonder] in background ... 2s DONE",
                Seviye::Info,
                "DONE:rapor:gonder in background",
            ),
            (
                "/siparis/15?a=1 ............... ~ 512.10ms",
                Seviye::Info,
                "/siparis/15",
            ),
            ("/ ... ~ 0s", Seviye::Info, "/"),
        ] {
            let satir = format!("  2026-12-29 10:00:01 {satir}");
            assert_eq!(oku(&satir), Some((seviye, mesaj.to_owned())), "{satir}");
        }
        for (durum, seviye) in [
            ("Processing", Seviye::Info),
            ("Processed", Seviye::Info),
            ("Failed", Seviye::Error),
        ] {
            let satir = format!(
                r"[2026-12-29 10:00:01][a8F2] {:<11} App\Jobs\OdemeAl",
                format!("{durum}:")
            );
            let mesaj = format!(r"{durum}:App\Jobs\OdemeAl");
            assert_eq!(oku(&satir), Some((seviye, mesaj)), "{satir}");
        }
    }

    #[test]
    fn benzer_satirlar_kayit_degildir() {
        for satir in [
            "  2026-12-29 10:00:01 a DONE",
            "  2026-12-29 10:00:01 a 5ms DONE",
            "  2026-12-29 10:00:01 ... DONE",
            "  2026-12-29 10:00:01 a ... BITTI",
            "  2026-12-29 10:00:01 a ... ~ 5ms",
            "  2026-12-29 10:00:01 /a ... ~ hizli",
            "  2026-12-29 10:00:01 DONE",
            "  2026-13-29 10:00:01 a ... DONE",
            "  a ... 5ms DONE",
            "[2026-12-29 10:00:01][812] Released: a",
            "[2026-12-29 10:00:01][812] Failed:",
            "[2026-12-29 10:00:01][a b] Failed: a",
            "[2026-12-29 10:00:01] Failed: a",
            "",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    #[test]
    fn hicbir_onek_cokertmez() {
        for satir in [
            "  2026-12-29 10:00:01 ş ... 5ş 5ms DONE",
            "  2026-12-29 10:00:01 /ş ... ~ 5ms",
            "[2026-12-29 10:00:01][ş] Failed: ş",
        ] {
            for (yer, _) in satir.char_indices() {
                ayristir(&satir[..yer]);
                ayristir(&satir[yer..]);
                ayristir(&format!("{}ş{}", &satir[..yer], &satir[yer..]));
            }
        }
    }
}
