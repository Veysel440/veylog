//! Go'nun yığın izi: her çerçeve iki satırdır, önce fonksiyon, sonra içeriden dosya ve satır.
//!
//! ```text
//! goroutine 18 [running]:                                   panic, zap'ın `stacktrace`i,
//! panic({0x1b, 0xc0})                                       `pkg/errors`ın `%+v`si
//!     /usr/local/go/src/runtime/panic.go:785 +0x132
//! main.(*Odeme).Al(0xc000012345, 0x5)
//!     /srv/magaza/odeme.go:42 +0x1d
//! ```
//!
//! Go hatanın türünü yazmaz. Sınıfın yerine dilin kendi adları konur: `panic` ya da `error`.

use std::borrow::Cow;

use super::{YabanciIstisna, YabanciYer};

/// Standart kütüphanenin paketleri, ilk parçalarıyla.
const STANDART: [&str; 36] = [
    "archive",
    "bufio",
    "bytes",
    "compress",
    "container",
    "context",
    "crypto",
    "database",
    "encoding",
    "errors",
    "flag",
    "fmt",
    "html",
    "internal",
    "io",
    "iter",
    "log",
    "maps",
    "math",
    "mime",
    "net",
    "os",
    "path",
    "plugin",
    "reflect",
    "regexp",
    "runtime",
    "slices",
    "sort",
    "strconv",
    "strings",
    "sync",
    "syscall",
    "testing",
    "text",
    "time",
];

#[derive(Default)]
pub struct Go<'a> {
    onceki: &'a str,
    panik: bool,
    /// `panic: ` satırındaki mesaj; Go başka bir hatanınkini yığın izinin yanına yazmaz.
    mesaj: Option<&'a str>,
    cerceve_var: bool,
    yer: Option<YabanciYer<'a>>,
}

impl<'a> Go<'a> {
    pub fn satir(&mut self, satir: &'a str) {
        let fonksiyon = std::mem::replace(&mut self.onceki, satir);
        if satir.starts_with([' ', '\t'])
            && let Some((dosya, no)) = konum(satir.trim())
            && !fonksiyon.starts_with([' ', '\t'])
        {
            self.cerceve_var = true;
            if self.yer.is_none() {
                self.yer = yer(fonksiyon, dosya, no);
            }
        } else if let Some(mesaj) = satir.strip_prefix("panic: ") {
            self.panik = true;
            let mesaj = mesaj.trim_end();
            // Yakalanıp yeniden atılan panik; Go önce ilkini yazar
            let mesaj = mesaj.strip_suffix(" [recovered]").unwrap_or(mesaj);
            self.mesaj = self.mesaj.or(Some(mesaj));
        } else if satir.starts_with("goroutine ") && satir.trim_end().ends_with("]:") {
            self.panik = true;
        }
    }

    pub fn bitir(self) -> Option<YabanciIstisna<'a>> {
        self.cerceve_var.then_some(YabanciIstisna {
            sinif: if self.panik { "panic" } else { "error" },
            mesaj: self.mesaj,
            yer: self.yer,
            dagitim: None,
        })
    }
}

/// `/srv/magaza/odeme.go:42 +0x1d` → dosya ve satır.
fn konum(metin: &str) -> Option<(&str, u32)> {
    let metin = metin.split_once(" +0x").map_or(metin, |(konum, _)| konum);
    let (dosya, no) = metin.rsplit_once(':')?;
    let no = no.parse().ok()?;
    dosya.ends_with(".go").then_some((dosya, no))
}

/// Uygulama kodundaki bir çerçevenin yeri; kütüphane kodundaysa None.
fn yer<'a>(satir: &'a str, dosya: &'a str, no: u32) -> Option<YabanciYer<'a>> {
    let satir = satir.strip_prefix("created by ").unwrap_or(satir);
    let satir = satir
        .split_once(" in goroutine ")
        .map_or(satir, |(ad, _)| ad);
    // `main.(*Odeme).Al(0xc000012345, 0x5)`: sondaki parantez değişkenlerdir
    let ad = match satir.strip_suffix(')').and_then(|ad| ad.rfind('(')) {
        Some(yeri) => &satir[..yeri],
        None => satir,
    };
    // `github.com/magaza/odeme.(*Odeme).Al`: paketin yolu son `/`ten sonraki ilk noktaya kadar
    let son_parca = ad.rfind('/').map_or(0, |yeri| yeri + 1);
    let paket = &ad[..son_parca + ad[son_parca..].find('.')?];
    if kutuphane_mi(paket, dosya) {
        return None;
    }
    let metot = adsizsiz(&ad[son_parca..]);
    Some(YabanciYer {
        dosya: Cow::Borrowed(dosya),
        satir: Some(no),
        metot: Some(Cow::Borrowed(metot)),
    })
}

fn kutuphane_mi(paket: &str, dosya: &str) -> bool {
    // İndirilen modüller sürümleriyle yazılır: `/go/pkg/mod/github.com/x/y@v1.2.3/z.go`
    if dosya.contains("/pkg/mod/") || dosya.contains("@v") || dosya.contains("/vendor/") {
        return true;
    }
    let standart = paket
        .split('/')
        .next()
        .is_some_and(|ilk| STANDART.contains(&ilk));
    // `-trimpath` ile derlenmişse yol paketle başlar
    standart
        && dosya
            .find(paket)
            .is_some_and(|yeri| yeri == 0 || dosya[..yeri].ends_with("/src/"))
}

/// `main.al.func1.2` → `main.al`: adsız fonksiyonların sırası araya bir yenisi girince kayar.
fn adsizsiz(ad: &str) -> &str {
    let mut ad = ad;
    while let Some((onu, son)) = ad.rsplit_once('.') {
        let no = ["func", "gowrap"]
            .iter()
            .find_map(|onek| son.strip_prefix(onek))
            .unwrap_or(son);
        if no.is_empty() || !no.bytes().all(|bayt| bayt.is_ascii_digit()) {
            break;
        }
        ad = onu;
    }
    ad
}
