//! `anahtar=değer` çiftlerinden oluşan loglar (logfmt): Go'nun kütüphaneleri (logrus, slog, go-kit),
//! Prometheus, Grafana, Loki, Traefik, Docker.
//!
//! ```text
//! time="2026-12-29T10:00:01+03:00" level=error msg="baglanti koptu" siparis=15
//! ts=2026-12-29T07:00:01.123Z caller=main.go:42 level=warn msg=yavas
//! ```
//!
//! Satır bir çiftle başlamalı, çiftlerden birinde bir zaman, birinde bir mesaj ya da seviye
//! olmalıdır. Mesaj yazmıyorsa (`level=info method=GET path=/`) mesaj, zaman ve seviye dışındaki
//! çiftlerdir. Alanların adları JSON loglarınınkiyle aynıdır (`genel_log`), birkaç kısaltma eklenir.
//!
//! Satıra bir kez, soldan sağa bakılır.

use std::borrow::Cow;

use crate::genel_log::{self, GenelKayit};
use crate::kayit::Seviye;
use crate::satir_bicimi::seviye_oku;

/// Bir çift: anahtar, değer (tırnakları olmadan) ve tırnaklı mıydı.
struct Cift<'a> {
    anahtar: &'a str,
    deger: &'a str,
    tirnakli: bool,
    /// Satırda yazıldığı gibi: `msg="a b"`
    metin: &'a str,
}

/// Satır böyle bir kayıtsa kayıt.
pub fn ayristir(satir: &str) -> Option<GenelKayit<'_>> {
    oku(satir).map(|(kayit, _)| kayit)
}

/// Seviyesi yazan bir kayıtsa kayıt.
pub fn seviyeli(satir: &str) -> Option<GenelKayit<'_>> {
    oku(satir).and_then(|(kayit, seviyeli)| seviyeli.then_some(kayit))
}

/// Satırın kaydı; seviyesi yazıyor muydu?
fn oku(satir: &str) -> Option<(GenelKayit<'_>, bool)> {
    // Bu logların hiçbirinde olmayan satırların hemen hepsi ilk kelimede elenir: `=` bütün satırda
    // aranmaz, ilk anahtarın hemen ardında olmalıdır
    let ilk = satir.bytes().position(|bayt| !anahtarda_olur(bayt))?;
    if !(1..=128).contains(&ilk) || satir.as_bytes()[ilk] != b'=' {
        return None;
    }
    let sirasi = |adlar: &[&str], ek: &[&str], ad: &str| {
        let mut hepsi = adlar.iter().chain(ek);
        hepsi.position(|bilinen| *bilinen == ad)
    };
    let mut zaman: Option<(usize, Cow<'_, str>)> = None;
    let mut seviye: Option<(usize, &str)> = None;
    let mut mesaj: Option<(usize, Cow<'_, str>)> = None;
    for cift in (Ciftler { kalan: satir }) {
        // Alan adı birden çoksa listede önde olan geçerlidir
        let once = |onceki: Option<usize>, sira: usize| onceki.is_none_or(|onceki| sira < onceki);
        if let Some(sira) = sirasi(&genel_log::ZAMAN, &["t"], cift.anahtar) {
            if once(zaman.as_ref().map(|(sira, _)| *sira), sira)
                && let Some(okunan) = genel_log::metin_zamani(cift.deger)
                    .or_else(|| genel_log::unix_zamani(cift.deger).map(Cow::Owned))
            {
                zaman = Some((sira, okunan));
            }
        } else if let Some(sira) = sirasi(&genel_log::SEVIYE, &[], cift.anahtar) {
            if once(seviye.map(|(sira, _)| sira), sira) {
                seviye = Some((sira, cift.deger));
            }
        } else if let Some(sira) = sirasi(&genel_log::MESAJ, &["err", "error"], cift.anahtar)
            && !cift.deger.is_empty()
            && once(mesaj.as_ref().map(|(sira, _)| *sira), sira)
        {
            mesaj = Some((sira, degeri_coz(&cift)));
        }
    }
    let (_, zaman) = zaman?;
    if seviye.is_none() && mesaj.is_none() {
        return None;
    }
    let okunan = seviye.map(|(_, ad)| seviye_adi(ad));
    let kayit = GenelKayit {
        seviye: okunan.flatten().unwrap_or(Seviye::Info),
        taninmayan_seviye: okunan == Some(None),
        mesaj: mesaj.map_or_else(|| oteki_ciftler(satir), |(_, mesaj)| mesaj),
        ..GenelKayit::yeni(zaman)
    };
    Some((kayit, okunan.flatten().is_some()))
}

/// Zaman ve seviye dışındaki çiftler, yazıldıkları gibi.
fn oteki_ciftler(satir: &str) -> Cow<'_, str> {
    let mut metin = String::new();
    for cift in (Ciftler { kalan: satir }) {
        let bilinen = cift.anahtar == "t"
            || genel_log::ZAMAN.contains(&cift.anahtar)
            || genel_log::SEVIYE.contains(&cift.anahtar);
        if bilinen {
            continue;
        }
        if !metin.is_empty() {
            metin.push(' ');
        }
        metin.push_str(cift.metin);
    }
    Cow::Owned(metin)
}

fn seviye_adi(ad: &str) -> Option<Seviye> {
    // log15 her adı dört harfle yazar
    if ad.eq_ignore_ascii_case("eror") {
        return Some(Seviye::Error);
    }
    seviye_oku(ad)
}

fn anahtarda_olur(bayt: u8) -> bool {
    matches!(bayt, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'@' | b'/')
}

/// Satırın çiftleri. Değeri olmayan bir kelimenin değeri boştur.
struct Ciftler<'a> {
    kalan: &'a str,
}

impl<'a> Iterator for Ciftler<'a> {
    type Item = Cift<'a>;

    fn next(&mut self) -> Option<Cift<'a>> {
        let satir = self.kalan.trim_start();
        if satir.is_empty() {
            return None;
        }
        let son = satir.find(['=', ' ', '\t']).unwrap_or(satir.len());
        let anahtar = &satir[..son];
        let Some(deger) = satir[son..].strip_prefix('=') else {
            self.kalan = &satir[son..];
            return Some(Cift {
                anahtar,
                deger: "",
                tirnakli: false,
                metin: anahtar,
            });
        };
        let bas = satir.len() - deger.len();
        let (deger, tirnakli, son) = match deger.strip_prefix('"') {
            // Kapanmayan tırnak: satır yarım kalmış, değer sonuna kadardır
            Some(ic) => match tirnak_sonu(ic) {
                Some(boy) => (&ic[..boy], true, bas + boy + 2),
                None => (ic, true, satir.len()),
            },
            None => {
                let boy = deger.find([' ', '\t']).unwrap_or(deger.len());
                (&deger[..boy], false, bas + boy)
            }
        };
        self.kalan = &satir[son..];
        Some(Cift {
            anahtar,
            deger,
            tirnakli,
            metin: &satir[..son],
        })
    }
}

fn tirnak_sonu(metin: &str) -> Option<usize> {
    let mut kacis = false;
    metin.bytes().position(|bayt| {
        let son = bayt == b'"' && !kacis;
        kacis = bayt == b'\\' && !kacis;
        son
    })
}

/// Tırnaklı değerin Go'nun `strconv.Quote`'undaki kaçışları çözülmüş hali; tanınmayan bir kaçış
/// olduğu gibi kalır.
fn degeri_coz<'a>(cift: &Cift<'a>) -> Cow<'a, str> {
    if !cift.tirnakli || !cift.deger.contains('\\') {
        return Cow::Borrowed(cift.deger);
    }
    let mut metin = String::with_capacity(cift.deger.len());
    let mut kalan = cift.deger;
    while let Some(yer) = kalan.find('\\') {
        metin.push_str(&kalan[..yer]);
        kalan = &kalan[yer + 1..];
        let onaltilik = |basamak: usize| {
            let kod = kalan.get(1..1 + basamak)?;
            let gecerli = kod.bytes().all(|bayt| bayt.is_ascii_hexdigit());
            let kod = gecerli.then(|| u32::from_str_radix(kod, 16).ok())??;
            Some((char::from_u32(kod)?, 1 + basamak))
        };
        let cozulen = match kalan.as_bytes().first() {
            Some(b'n') => Some(('\n', 1)),
            Some(b't') => Some(('\t', 1)),
            Some(b'r') => Some(('\r', 1)),
            Some(b'"') => Some(('"', 1)),
            Some(b'\\') => Some(('\\', 1)),
            Some(b'x') => onaltilik(2),
            Some(b'u') => onaltilik(4),
            Some(b'U') => onaltilik(8),
            _ => None,
        };
        match cozulen {
            Some((harf, boy)) => {
                metin.push(harf);
                kalan = &kalan[boy..];
            }
            None => metin.push('\\'),
        }
    }
    metin.push_str(kalan);
    Cow::Owned(metin)
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::datetime;

    fn oku(satir: &str) -> Option<(String, Seviye, String)> {
        ayristir(satir).map(|kayit| {
            assert!(datetime::is_record_time(&kayit.zaman), "{}", kayit.zaman);
            (
                kayit.zaman.into_owned(),
                kayit.seviye,
                kayit.mesaj.into_owned(),
            )
        })
    }

    #[test]
    fn kutuphanelerin_yazdiklari() {
        for (satir, zaman, seviye, mesaj) in [
            // logrus
            (
                r#"time="2026-12-29T10:00:01+03:00" level=error msg="baglanti koptu" siparis=15"#,
                "2026-12-29T10:00:01+03:00",
                Seviye::Error,
                "baglanti koptu",
            ),
            // slog
            (
                "time=2026-12-29T10:00:01.123+03:00 level=WARN msg=yavas sure=3s",
                "2026-12-29T10:00:01.123+03:00",
                Seviye::Warning,
                "yavas",
            ),
            // go-kit: Prometheus, Loki
            (
                r#"ts=2026-12-29T07:00:01.123Z caller=main.go:42 level=info component="rule manager" msg="Starting""#,
                "2026-12-29T07:00:01.123Z",
                Seviye::Info,
                "Starting",
            ),
            // Grafana ve log15
            (
                r#"logger=sqlstore t=2026-12-29T10:00:01+0300 lvl=eror msg="kilit" err="database is locked""#,
                "2026-12-29T10:00:01+0300",
                Seviye::Error,
                "kilit",
            ),
            // Mesajı olmayanlar: önce hata, yoksa öteki çiftler
            (
                r#"ts=1798527601.25 level=error err="dial tcp: refused""#,
                "2026-12-29 07:00:01Z",
                Seviye::Error,
                "dial tcp: refused",
            ),
            (
                r#"time=2026-12-29T07:00:01Z level=info method=GET path="/a b" yeni"#,
                "2026-12-29T07:00:01Z",
                Seviye::Info,
                r#"method=GET path="/a b" yeni"#,
            ),
            // Seviyesi yazmayan
            (
                "time=2026-12-29T07:00:01Z msg=a",
                "2026-12-29T07:00:01Z",
                Seviye::Info,
                "a",
            ),
        ] {
            assert_eq!(
                oku(satir),
                Some((zaman.to_owned(), seviye, mesaj.to_owned())),
                "{satir}"
            );
        }
        let kayit = ayristir("time=2026-12-29T07:00:01Z level=mavi msg=a").unwrap();
        assert!(kayit.taninmayan_seviye);
    }

    #[test]
    fn kacislar_cozulur() {
        for (deger, beklenen) in [
            (r#"a \"b\" c"#, "a \"b\" c"),
            (r"iki\nsatir\t\\", "iki\nsatir\t\\"),
            (r"\u015fi\xe7\U0001f600", "şiç😀"),
            (
                r"C:\dizin \u12 \uZZZZ \ud800",
                r"C:\dizin \u12 \uZZZZ \ud800",
            ),
        ] {
            let satir = format!(r#"time=2026-12-29T07:00:01Z msg="{deger}""#);
            assert_eq!(oku(&satir).unwrap().2, beklenen);
        }
    }

    #[test]
    fn baska_satirlar() {
        for satir in [
            "",
            "=",
            "a=b",
            "msg=a level=error",
            "level=error",
            "time=2026-12-29T07:00:01Z",
            "time=dun msg=a",
            "time=12 msg=a",
            "Baglanti koptu time=2026-12-29T07:00:01Z msg=a",
            "SELECT * FROM a WHERE time=2026-12-29T07:00:01Z",
            "https://x.test/?time=2026-12-29T07:00:01Z&msg=a",
            "= time=2026-12-29T07:00:01Z msg=a",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
        // Anahtarda geçebilen her işaret
        assert!(oku("aZ0_.-@/=1 time=2026-12-29T07:00:01Z msg=a").is_some());
        let uzun = |boy| format!("{}=1 time=2026-12-29T07:00:01Z msg=a", "a".repeat(boy));
        assert!(oku(&uzun(128)).is_some());
        assert_eq!(oku(&uzun(129)), None);
    }

    #[test]
    fn her_baytta_bozulabilir() {
        let satir = r#"time="2026-12-29T10:00:01Z" level=error msg="ş \"a\" \u015f" b c="d"#;
        for (yer, _) in satir.char_indices() {
            oku(&satir[..yer]);
            for ek in ["ş", "\"", "\\", "=", " ", "\t"] {
                oku(&[&satir[..yer], ek, &satir[yer..]].concat());
            }
        }
    }
}
