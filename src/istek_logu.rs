//! İstek satırı yazan ama `combined` gibi başlamayan sunucu logları.
//!
//! ```text
//! 2026-12-29 10:00:01 10.0.0.1 GET /siparis/15 a=1 443 - 203.0.113.7 Mozilla/5.0 - 500 0 0 123    IIS
//! https 2026-12-29T10:00:01.123Z app/lb/50dc 203.0.113.7:28 10.0.0.1:80 0 0.1 0 500 500 34 366 "GET https://x.test:443/siparis/15 HTTP/1.1" ...    AWS
//! 1798538400.123  45 203.0.113.7 TCP_MISS/500 512 GET http://x.test/siparis/15 - DIRECT/...       Squid
//! [29/Dec/2026 10:00:01] "GET /siparis/15 HTTP/1.1" 500 512                                       Django
//! [Tue Dec 29 10:00:01 2026] 127.0.0.1:53412 [500]: GET /siparis/15                               PHP'nin sunucusu
//! 203.0.113.7:5001 [29/Dec/2026:10:00:01.123] on arka/s1 0/0/1/2/3 500 512 - - ---- ... "GET / HTTP/1.1"   HAProxy
//! ```
//!
//! Kayıtları erişim logununkiler gibidir: mesaj yöntem ve sorgusuz yoldur, seviye durumdan gelir.
//! Satırda alanların adı yazmaz (IIS'te dosyanın başındadır), her biri yerinden ve türünden tanınır.

use std::borrow::Cow;

use crate::datetime;
use crate::genel_log::{GenelKayit, istek_kaydi, unix_zamani};
use crate::metin_logu::{apache_zamani, zaman_oku};

/// Satır bu loglardan birinin kaydıysa kayıt.
pub fn ayristir(satir: &str) -> Option<GenelKayit<'_>> {
    match satir.as_bytes().first()? {
        b'0'..=b'9' => iis(satir).or_else(|| squid(satir)),
        b'[' => django(satir).or_else(|| php_sunucusu(satir)),
        b'h' | b'g' | b'w' => aws(satir),
        _ => None,
    }
}

fn durum_oku(metin: &str) -> Option<u16> {
    let durum = metin.parse().ok()?;
    (metin.len() == 3 && (100..=599).contains(&durum)).then_some(durum)
}

fn sayi_mi(metin: &str) -> bool {
    !metin.is_empty() && metin.bytes().all(|bayt| bayt.is_ascii_digit())
}

fn yontem_mi(metin: &str) -> bool {
    (3..=16).contains(&metin.len()) && metin.bytes().all(|bayt| bayt.is_ascii_uppercase())
}

/// Vekil sunucularda yolun önünde sitenin adresi de vardır; mesajda yalnızca yol kalır:
/// `GET https://x.test:443/a` → `GET /a`
fn vekilin_kaydi<'a>(zaman: Cow<'a, str>, istek: &'a str, durum: u16) -> GenelKayit<'a> {
    let yolu = || {
        let (yontem, hedef) = istek.split_once(' ')?;
        let (sema, adres) = hedef.split_once("://")?;
        let yol = adres.find('/').map_or("/", |yer| &adres[yer..]);
        let duz = sema.bytes().all(|bayt| bayt.is_ascii_alphabetic());
        duz.then(|| [yontem, " ", yol].concat())
    };
    match yolu() {
        Some(yalin) => GenelKayit {
            mesaj: Cow::Owned(istek_kaydi("".into(), &yalin, durum).mesaj.into_owned()),
            ..istek_kaydi(zaman, istek, durum)
        },
        None => istek_kaydi(zaman, istek, durum),
    }
}

/// IIS'in W3C biçimi. Hangi alanların yazıldığı ayarlanabilir; yolun ardından gelen, yanında iki
/// sayı daha olan ilk durum (`500 0 0`) yanıtınkidir. Zaman UTC'dir.
fn iis(satir: &str) -> Option<GenelKayit<'_>> {
    let zaman = satir.get(..19)?;
    if !datetime::is_record_time(zaman) || zaman.as_bytes()[10] != b' ' {
        return None;
    }
    let mut kalan = satir.get(19..)?.strip_prefix(' ')?;
    // Yöntemden önce sitenin ve sunucunun adı, adresi
    let (yontem_yeri, yontem) = loop {
        let (kelime, geri) = kalan.split_once(' ')?;
        if yontem_mi(kelime) && geri.starts_with('/') {
            break (kalan, kelime);
        }
        // Bunların dördünden azı yazılır; hiçbiri köşeli parantez ya da tırnakla başlamaz
        if kelime.is_empty() || kelime.starts_with(['[', '"']) {
            return None;
        }
        kalan = geri;
        if satir.len() - kalan.len() > 512 {
            return None;
        }
    };
    let yol = yontem_yeri[yontem.len() + 1..].split(' ').next()?;
    let istek = &yontem_yeri[..yontem.len() + 1 + yol.len()];
    let mut alanlar = yontem_yeri[istek.len()..].split(' ').skip(1).peekable();
    let mut onceki = [""; 2];
    let durum = loop {
        let alan = alanlar.next()?;
        // Kapının numarasının (`443`) ardında iki sayı yoktur
        if sayi_mi(alan) && sayi_mi(onceki[1]) && durum_oku(onceki[0]).is_some() {
            break durum_oku(onceki[0])?;
        }
        onceki = [onceki[1], alan];
    };
    Some(istek_kaydi(Cow::Owned([zaman, "Z"].concat()), istek, durum))
}

/// Squid'in kendi biçimi: `zaman süre istemci SONUÇ/durum boy yöntem adres ...`
fn squid(satir: &str) -> Option<GenelKayit<'_>> {
    let mut alanlar = satir.split_ascii_whitespace();
    let (zaman, sure) = (alanlar.next()?, alanlar.next()?);
    if zaman.len() != 14 || zaman.as_bytes()[10] != b'.' || !sayi_mi(sure) {
        return None;
    }
    let (sonuc, durum) = alanlar.nth(1)?.split_once('/')?;
    let (boy, yontem, adres) = (alanlar.next()?, alanlar.next()?, alanlar.next()?);
    if !sonuc.contains('_') || !sayi_mi(boy) || !yontem_mi(yontem) {
        return None;
    }
    // İstemci yanıtı beklemediyse durum 000'dır
    let durum = if durum == "000" {
        100
    } else {
        durum_oku(durum)?
    };
    // Yöntem ve adres satırda tek boşlukla ayrılır
    let yer = satir.find(&[yontem, " ", adres].concat())?;
    let istek = &satir[yer..yer + yontem.len() + 1 + adres.len()];
    Some(vekilin_kaydi(Cow::Owned(unix_zamani(zaman)?), istek, durum))
}

/// AWS'nin yük dengeleyicileri. ALB önce bağlantının türünü yazar, eskisi (ELB) yazmaz.
fn aws(satir: &str) -> Option<GenelKayit<'_>> {
    let (tur, kalan) = satir.split_once(' ')?;
    if !["http", "https", "h2", "grpcs", "ws", "wss"].contains(&tur) {
        return None;
    }
    let (zaman, kalan) = kalan.split_once(' ')?;
    if !datetime::is_record_time(zaman) {
        return None;
    }
    let (alanlar, istek) = kalan.split_once(" \"")?;
    let istek = istek.split('"').next()?;
    // dengeleyici istemci hedef süre süre süre durum hedefin-durumu alınan gönderilen
    let durum = durum_oku(alanlar.split(' ').nth(6)?)?;
    Some(vekilin_kaydi(Cow::Borrowed(zaman), istek, durum))
}

/// Django'nun geliştirme sunucusu.
fn django(satir: &str) -> Option<GenelKayit<'_>> {
    let (zaman, kalan) = zaman_oku(satir.strip_prefix('[')?)?;
    let (istek, kalan) = kalan.strip_prefix("] \"")?.rsplit_once("\" ")?;
    let durum = durum_oku(kalan.split(' ').next()?)?;
    Some(istek_kaydi(zaman, istek, durum))
}

/// `php -S`: `127.0.0.1:53412 [500]: GET /siparis/15 - Uncaught ...`
fn php_sunucusu(satir: &str) -> Option<GenelKayit<'_>> {
    let (zaman, kalan) = satir.strip_prefix('[')?.split_once("] ")?;
    let zaman = apache_zamani(zaman)?;
    let (_, kalan) = kalan.split_once(" [")?;
    let (durum, istek) = kalan.split_once("]: ")?;
    let yol = istek.match_indices(' ').nth(1);
    let istek = yol.map_or(istek, |(son, _)| &istek[..son]);
    Some(istek_kaydi(Cow::Owned(zaman), istek, durum_oku(durum)?))
}

/// HAProxy'nin `httplog`'unun istek satırı ve durumu; satır syslog'dan gelir. `metin`: programın
/// adından sonrası.
pub fn haproxy(metin: &str) -> Option<(&str, u16)> {
    let (_, kalan) = metin.split_once("] ")?;
    let (alanlar, istek) = kalan.split_once(" \"")?;
    // ön-uç arka-uç/sunucu süreler durum boy ...
    let durum = durum_oku(alanlar.split(' ').nth(3)?)?;
    Some((istek.split('"').next()?, durum))
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::genel_log;
    use crate::kayit::Seviye;

    #[test]
    fn sunucularin_istekleri() {
        const Z: &str = "2026-12-29 10:00:01";
        for (satir, zaman) in [
            // IIS: varsayılan alanlar; site ve sunucu adıyla, gönderilen ve alınan baytlarla
            (
                "2026-12-29 10:00:01 10.0.0.1 GET /siparis/15 token=a 443 - 203.0.113.7 Mozilla/5.0+(X11) - 500 0 0 123",
                "2026-12-29 10:00:01Z",
            ),
            (
                "2026-12-29 10:00:01 W3SVC1 WEB1 10.0.0.1 GET /siparis/15 - 443 - 203.0.113.7 HTTP/1.1 curl - - x.test 500 0 64 5120 340 123",
                "2026-12-29 10:00:01Z",
            ),
            (
                "1798538401.123     45 203.0.113.7 TCP_MISS/500 512 GET http://x.test/siparis/15?a=1 ali DIRECT/192.0.2.1 text/html",
                "2026-12-29 10:00:01Z",
            ),
            (
                r#"https 2026-12-29T10:00:01.123456Z app/lb/50dc 203.0.113.7:2817 10.0.0.1:80 0.000 0.001 0.000 500 500 34 366 "GET https://x.test:443/siparis/15?a=1 HTTP/1.1" "curl/7" ECDHE TLSv1.2 arn"#,
                "2026-12-29T10:00:01.123456Z",
            ),
            (
                r#"[29/Dec/2026 10:00:01] "GET /siparis/15?a=1 HTTP/1.1" 500 512"#,
                Z,
            ),
            (
                "[Tue Dec 29 10:00:01 2026] 127.0.0.1:53412 [500]: GET /siparis/15?a=1",
                Z,
            ),
            (
                "[Tue Dec 29 10:00:01 2026] [::1]:53412 [500]: GET /siparis/15 - Uncaught Exception: a",
                Z,
            ),
            // Flask, `python -m http.server`
            (
                r#"127.0.0.1 - - [29/Dec/2026 10:00:01] "GET /siparis/15 HTTP/1.1" 500 -"#,
                Z,
            ),
            (
                r#"2026-12-29T10:00:01+03:00 lb haproxy[12]: 203.0.113.7:5001 [29/Dec/2026:10:00:01.123] on arka/s1 0/0/1/2/3 500 512 - - ---- 1/1/0/0/0 0/0 "GET /siparis/15?a=1 HTTP/1.1""#,
                "2026-12-29T10:00:01+03:00",
            ),
        ] {
            let kayit = genel_log::ayristir(satir, None).expect(satir);
            assert_eq!(
                (
                    &*kayit.zaman,
                    kayit.seviye,
                    &*kayit.mesaj,
                    kayit.hata_durumu
                ),
                (zaman, Seviye::Error, "GET /siparis/15", Some(500)),
                "{satir}"
            );
        }
        for (satir, mesaj) in [
            (
                "1798538401.123 0 203.0.113.7 NONE_NONE/000 0 CONNECT x.test:443 - HIER_NONE/- -",
                "CONNECT x.test:443",
            ),
            (
                "1798538401.123 0 203.0.113.7 TCP_HIT/200 0 GET http://x.test - HIER_NONE/- -",
                "GET /",
            ),
        ] {
            let kayit = genel_log::ayristir(satir, None).expect(satir);
            assert_eq!((kayit.seviye, &*kayit.mesaj), (Seviye::Info, mesaj));
        }
    }

    #[test]
    fn istege_benzeyen_satirlar() {
        for satir in [
            "2026-12-29 10:00:01 Yedek GET /a ile alındı",
            "2026-12-29 10:00:01 10.0.0.1 GET /a - 443 - 203.0.113.7 curl - 500",
            "2026-12-29 10:00:01 [a] GET /a - 443 500 0 0 1",
            "2026-02-30 10:00:01 10.0.0.1 GET /a - 443 - a b - 500 0 0 1",
            "1798538401.123 45 203.0.113.7 TCP_MISS/abc 512 GET http://x.test/ - - -",
            "1798538401.123 45 metin",
            "https 2026-12-29T10:00:01Z bir cümle",
            "https sertifikası yenilendi",
            r#"[29/Dec/2026 10:00:01] "GET /a HTTP/1.1""#,
            r#"[31/Feb/2026 10:00:01] "GET /a HTTP/1.1" 200 5"#,
            "[Tue Dec 29 10:00:01 2026] 127.0.0.1:53412 bekliyor",
            "[Tue Dec 29 10:00:01 2026] 127.0.0.1:53412 [abc]: GET /",
        ] {
            assert_eq!(genel_log::ayristir(satir, None), None, "{satir}");
        }
        // Hiçbir satır yarım kalınca ya da bozulunca çökertmez
        let tarih = crate::datetime::DateTime::from_parts(2026, 12, 29, 12, 0, 0);
        for satir in [
            "2026-12-29 10:00:01 10.0.0.1 GET /a b 443 - 203.0.113.7 curl - 500 0 0 1",
            "1798538401.123 45 203.0.113.7 TCP_MISS/500 512 GET http://x.test/a - - -",
            r#"https 2026-12-29T10:00:01Z a b c 0 0 0 500 500 3 3 "GET https://x.test/a HTTP/1.1""#,
            r#"[29/Dec/2026 10:00:01] "GET /a HTTP/1.1" 500 512"#,
            "[Tue Dec 29 10:00:01 2026] 127.0.0.1:53412 [500]: GET /a",
            r#"<3>Dec 29 10:00:01 lb haproxy[12]: a:5 [b] c d/e 0/0 500 5 "GET /a HTTP/1.1""#,
            "E1229 10:00:01.123456 1 a.go:5] a",
            "12-29 10:00:01.123 12 34 E Ab : a",
            "123:M 29 Dec 2026 10:00:01.123 # a",
            "2026.12.29 10:00:01.1 [ 12 ] {a} <Error> A: b",
            "2026-12-29 10:00:01.12 spid5s   Error: 823, Severity: 24, State: 2.",
            "2026-12-29T10:00:01: Error: a",
            r#"{"t":{"$date":"2026-12-29T10:00:01Z"},"s":"E","c":"N","msg":"a","status":500}"#,
        ] {
            assert!(genel_log::ayristir(satir, tarih).is_some(), "{satir}");
            for (yer, _) in satir.char_indices() {
                for ek in ["", "ş", "]", "[", " ", "-", ":", "\"", "\t", "9"] {
                    genel_log::ayristir(&[&satir[..yer], ek].concat(), tarih);
                    genel_log::ayristir(&[&satir[..yer], ek, &satir[yer..]].concat(), tarih);
                    genel_log::ayristir(&[&satir[..yer], ek, &satir[yer + 1..]].concat(), tarih);
                }
            }
        }
        // Bağlantı kaydı istek değildir
        assert_eq!(
            haproxy("203.0.113.7:5 [29/Dec/2026:10:00:01.1] on arka/s1 0/0/5 90 -- 1/1"),
            None
        );
    }
}
