//! Node.js'in çerçeveleri. Java'nınkiler gibi `at ` ile başlar; yer dosya, satır ve sütundur:
//!
//! ```text
//! TypeError: Cannot read properties of undefined (reading 'tutar')
//!     at Odeme.al [as odeme] (/srv/magaza/src/odeme.js:42:11)
//!     at async /srv/magaza/src/sunucu.js:10:5
//!     at Layer.handle (/srv/magaza/node_modules/express/lib/router/layer.js:95:5)
//!     at node:internal/process/task_queues:95:5
//! ```

use std::borrow::Cow;

use super::{YabanciYer, istisna_adi_mi, sinif_adi_mi};

/// Bir çerçeve; kütüphane kodundaysa yeri yoktur.
pub struct Cerceve<'a> {
    pub yer: Option<YabanciYer<'a>>,
    /// `/srv/magaza/`: içinde `node_modules` olan klasör.
    pub kok: Option<&'a str>,
}

/// `at `ten sonrası; Node'un yazdığı bir çerçeve değilse None.
pub fn cerceve(metin: &str) -> Option<Cerceve<'_>> {
    // Java ve .NET parantezin önüne boşluk koymaz
    let (ad, yer) = match metin.split_once(" (") {
        Some((ad, yer)) => (Some(ad), yer.strip_suffix(')')?),
        None => (None, metin.strip_prefix("async ").unwrap_or(metin)),
    };
    let Some((dosya, satir)) = konum(yer) else {
        // `at new Promise (<anonymous>)`, `at Array.map (native)`, `at async Promise.all (index 0)`
        let yersiz = matches!(yer, "<anonymous>" | "native") || yer.starts_with("index ");
        return (ad.is_some() && yersiz).then_some(Cerceve {
            yer: None,
            kok: None,
        });
    };
    let dosya = dosya.strip_prefix("file://").unwrap_or(dosya);
    // `file:///C:/magaza/a.mjs`
    let dosya = match dosya.as_bytes() {
        [b'/', surucu, b':', ..] if surucu.is_ascii_alphabetic() => &dosya[1..],
        _ => dosya,
    };
    // `import("./a.mjs?t=12")`
    let dosya = dosya.split('?').next().unwrap_or(dosya);
    let paketler = ["/node_modules/", "\\node_modules\\"]
        .iter()
        .find_map(|klasor| dosya.find(klasor));
    let kutuphane = paketler.is_some()
        || dosya.starts_with("node:")
        || dosya.starts_with("internal/")
        || dosya.contains("eval at ")
        || !dosya.contains(['/', '\\']);
    Some(Cerceve {
        kok: paketler.map(|yer| &dosya[..=yer]),
        yer: (!kutuphane).then(|| YabanciYer {
            dosya: Cow::Borrowed(dosya),
            satir: Some(satir),
            metot: ad.and_then(metot).map(Cow::Borrowed),
        }),
    })
}

/// `/srv/magaza/odeme.js:42:11` → dosya ve satır.
fn konum(metin: &str) -> Option<(&str, u32)> {
    let (kalan, sutun) = metin.rsplit_once(':')?;
    sutun.parse::<u32>().ok()?;
    let (dosya, satir) = kalan.rsplit_once(':')?;
    Some((dosya, satir.parse().ok()?))
}

/// `async Object.al [as odeme]` → `al`. Adsız bir fonksiyonunki None.
fn metot(ad: &str) -> Option<&str> {
    let ad = ad.split(" [as ").next()?;
    let ad = ad.strip_prefix("async ").unwrap_or(ad);
    let ad = ad.strip_prefix("new ").unwrap_or(ad);
    // Bunların yazılıp yazılmaması Node'un sürümüne bağlıdır
    let ad = ["Object.", "Function.", "Module."]
        .iter()
        .find_map(|onek| ad.strip_prefix(onek))
        .unwrap_or(ad);
    (!ad.is_empty() && !ad.contains('<')).then_some(ad)
}

/// Çerçevelerden önceki bir satır: `TypeError: mesaj`, `Error [ERR_KOD]: mesaj`, `OdemeHatasi`. Sınıf
/// ve ondan sonrası.
pub fn baslik(satir: &str) -> Option<(&str, &str)> {
    let satir = satir.strip_prefix("Uncaught ").unwrap_or(satir);
    let (sinif, kalan) = satir.split_at(satir.find([':', ' ']).unwrap_or(satir.len()));
    let ayrik = kalan.is_empty() || kalan.starts_with(':') || kalan.starts_with(" [");
    (ayrik && adi_mi(sinif)).then_some((sinif, kalan))
}

fn adi_mi(sinif: &str) -> bool {
    sinif.starts_with(|harf: char| harf.is_uppercase())
        && !sinif.contains('.')
        && sinif_adi_mi(sinif)
}

/// Kaydın mesajındaki sınıf: `odeme alinamadi TypeError: x`. Adı `Error` ile biten yoksa birden çok
/// kelimeden oluşan ilk ad (`OdemeHatasi`), o da yoksa ilk ad: önünde bir başlık olabilir.
pub fn mesajdaki_sinif(mesaj: &str) -> Option<&str> {
    let ilk_satir = mesaj.lines().next()?;
    let adaylar = || {
        std::iter::once(0)
            .chain(
                ilk_satir
                    .match_indices(' ')
                    .take(32)
                    .map(|(yer, _)| yer + 1),
            )
            .filter_map(|yer| Some((baslik(&ilk_satir[yer..])?.0, yer)))
    };
    let iki_nokta = |(sinif, yer): &(&str, usize)| ilk_satir[yer + sinif.len()..].starts_with(": ");
    let cok_kelimeli = |sinif: &str| {
        sinif.contains(|harf: char| harf.is_lowercase())
            && sinif.chars().skip(1).any(char::is_uppercase)
    };
    adaylar()
        .find(|(sinif, _)| istisna_adi_mi(sinif))
        .or_else(|| adaylar().find(|aday| iki_nokta(aday) && cok_kelimeli(aday.0)))
        .or_else(|| adaylar().find(iki_nokta))
        .map(|(sinif, _)| sinif)
}
