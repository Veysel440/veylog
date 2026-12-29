//! Java'nın, Python'un ve .NET'in yığın izleri: istisnanın sınıfı ve uygulama kodundaki yeri.
//!
//! ```text
//! java.lang.IllegalStateException: baglanti koptu        Traceback (most recent call last):
//!     at com.magaza.Odeme.al(Odeme.java:42)                 File "/srv/magaza/odeme.py", line 42, in al
//!     at org.springframework.web.X.y(X.java:9)                baglan(adres)
//! Caused by: java.net.ConnectException: refused          ConnectionError: refused
//! ```
//!
//! **Hangi istisna.** En dıştaki: logu yazdıran. Java ve .NET onu en başa yazar (`Caused by:`
//! onun nedenidir), Python en sona. PHP'de de böyledir (`istisna_metni`).
//!
//! **Hangi yer.** Uygulama kodundaki en içteki çerçeve. PHP'de uygulama kodu `vendor` klasörünün
//! dışıdır; Python'da `site-packages`in ve standart kütüphanenin dışı. Java ve .NET'te klasör
//! yazmaz, kütüphaneler paketlerinin adından tanınır (`KUTUPHANELER`): listede olmayan bir
//! kütüphanenin çerçevesi uygulamanınki sanılır, hata yine de her seferinde aynı yere düşer.
//!
//! Dosya Java'da paketiyle yazılır (`com/magaza/Odeme.java`), Python'da projenin köküne göre: kök,
//! içinde sanal ortamın (`venv`) bulunduğu klasördür, bilinmiyorsa yol olduğu gibi kalır.
//!
//! Her satıra bir kez bakılır.

use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YabanciIstisna<'a> {
    /// Tam adı: `java.net.ConnectException`, `KeyError`.
    pub sinif: &'a str,
    pub yer: Option<YabanciYer<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YabanciYer<'a> {
    pub dosya: Cow<'a, str>,
    pub satir: Option<u32>,
    /// `com.magaza.Odeme::al`, Python'da yalnızca `al`; bir dosyanın en üst düzeyindeyse None.
    pub metot: Option<Cow<'a, str>>,
}

/// Çerçevelerinin adı bunlardan biriyle başlayan kod uygulamanın değildir.
const KUTUPHANELER: [&str; 47] = [
    // JVM ve dilleri
    "java.",
    "javax.",
    "jakarta.",
    "jdk.",
    "sun.",
    "com.sun.",
    "kotlin.",
    "kotlinx.",
    "scala.",
    "groovy.",
    "clojure.",
    // Yaygın Java kütüphaneleri
    "org.springframework.",
    "org.apache.",
    "org.hibernate.",
    "org.eclipse.",
    "org.jboss.",
    "org.wildfly.",
    "org.aspectj.",
    "org.slf4j.",
    "org.junit.",
    "org.postgresql.",
    "org.mariadb.",
    "org.jooq.",
    "org.quartz.",
    "org.codehaus.",
    "ch.qos.logback.",
    "com.fasterxml.",
    "com.google.",
    "com.mysql.",
    "com.zaxxer.",
    "com.netflix.",
    "io.netty.",
    "io.undertow.",
    "io.micronaut.",
    "io.quarkus.",
    "io.vertx.",
    "io.grpc.",
    "net.bytebuddy.",
    "reactor.",
    "okhttp3.",
    "redis.clients.",
    // .NET
    "System.",
    "Microsoft.",
    "Npgsql.",
    "MySql.",
    "Newtonsoft.",
    "Serilog.",
];

/// Kaydın istisnası. `mesaj`: kaydın mesajı; `satirlar`: ondan sonrası ya da yığın izinin
/// kendisi.
pub fn ayristir<'a>(
    mesaj: &'a str,
    satirlar: impl Iterator<Item = &'a str>,
) -> Option<YabanciIstisna<'a>> {
    let mut cerceveli = Cerceveli::default();
    let mut python = Python::default();
    for satir in satirlar {
        if python.satir(satir) {
            continue;
        }
        if cerceveli.satir(mesaj, satir) {
            break;
        }
    }
    python.bitir().or_else(|| cerceveli.bitir())
}

/// Python: `Traceback` satırı, dıştan içe çerçeveler, sınıf ve mesaj. Zincirleme istisnalarda
/// birden çoktur, sonuncusu logu yazdırandır.
#[derive(Default)]
struct Python<'a> {
    /// `Traceback`ten sonra, sınıfın satırından önce mi?
    icinde: bool,
    /// Uygulama kodundaki son çerçeve.
    yer: Option<PythonYeri<'a>>,
    /// Sanal ortamı içeren klasör, sonundaki ayraçla.
    kok: Option<&'a str>,
    bulunan: Option<(&'a str, Option<PythonYeri<'a>>)>,
}

#[derive(Clone, Copy)]
struct PythonYeri<'a> {
    dosya: &'a str,
    satir: u32,
    metot: Option<&'a str>,
}

impl<'a> Python<'a> {
    /// Satır bir Python yığın izininse true.
    fn satir(&mut self, satir: &'a str) -> bool {
        if satir.trim_end() == "Traceback (most recent call last):" {
            self.icinde = true;
            self.yer = None;
            return true;
        }
        if !self.icinde {
            return false;
        }
        // loguru hatanın olduğu çerçeveyi `> File` diye işaretler
        if let Some(cerceve) = satir
            .trim_start_matches([' ', '>'])
            .strip_prefix("File \"")
            .and_then(python_cercevesi)
        {
            self.kok = self.kok.or_else(|| ortam_koku(cerceve.dosya));
            if !python_kutuphanesi_mi(cerceve.dosya) {
                self.yer = Some(cerceve);
            }
        } else if !satir.starts_with([' ', '\t']) && !satir.trim().is_empty() {
            self.icinde = false;
            let sinif = satir.split([':', ' ']).next().unwrap_or(satir).trim_end();
            if sinif_adi_mi(sinif) {
                self.bulunan = Some((sinif, self.yer));
            }
        }
        true
    }

    fn bitir(self) -> Option<YabanciIstisna<'a>> {
        let (sinif, yer) = self.bulunan?;
        let koke_gore = |dosya: &'a str| {
            let kisa = self.kok.and_then(|kok| dosya.strip_prefix(kok));
            Cow::Borrowed(kisa.unwrap_or(dosya))
        };
        Some(YabanciIstisna {
            sinif,
            yer: yer.map(|yer| YabanciYer {
                dosya: koke_gore(yer.dosya),
                satir: Some(yer.satir),
                metot: yer.metot.map(Cow::Borrowed),
            }),
        })
    }
}

/// `/srv/magaza/odeme.py", line 42, in al`; sözdizimi hatasında ` in al` yazmaz.
fn python_cercevesi(metin: &str) -> Option<PythonYeri<'_>> {
    let (dosya, kalan) = metin.split_once("\", line ")?;
    let (satir, metot) = match kalan.split_once(", in ") {
        Some((satir, metot)) => (satir, Some(metot.trim_end())),
        None => (kalan.trim_end(), None),
    };
    Some(PythonYeri {
        dosya,
        satir: satir.parse().ok()?,
        metot: metot.filter(|ad| !ad.is_empty() && *ad != "<module>"),
    })
}

/// Kurulan paketler, standart kütüphane ve dosyası olmayan kod (`<frozen importlib._bootstrap>`).
fn python_kutuphanesi_mi(dosya: &str) -> bool {
    dosya.starts_with('<')
        || [
            "/site-packages/",
            "\\site-packages\\",
            "/dist-packages/",
            "/lib/python",
            "/lib64/python",
        ]
        .iter()
        .any(|klasor| dosya.contains(klasor))
        || windows_kutuphanesi_mi(dosya)
}

/// `C:\Python312\Lib\json\decoder.py`
fn windows_kutuphanesi_mi(dosya: &str) -> bool {
    ["\\Lib\\", "\\lib\\"].iter().any(|klasor| {
        dosya.split_once(klasor).is_some_and(|(onu, _)| {
            let ad = onu.rsplit('\\').next().unwrap_or(onu);
            ad.to_ascii_lowercase().starts_with("python")
        })
    })
}

/// `/srv/magaza/venv/lib/python3.12/site-packages/x.py` → `/srv/magaza/`
fn ortam_koku(dosya: &str) -> Option<&str> {
    let (ortam, ayrac) = match dosya.split_once("/site-packages/") {
        Some((onu, _)) => (onu.rsplit_once("/lib")?.0, '/'),
        None => {
            let (onu, _) = dosya.split_once("\\site-packages\\")?;
            (
                onu.strip_suffix("\\Lib").or(onu.strip_suffix("\\lib"))?,
                '\\',
            )
        }
    };
    let kok = &ortam[..=ortam.rfind(ayrac)?];
    // Sistemin kendi Python'u (`/usr/lib/python3/...`) bir projenin içinde değildir
    (!matches!(ortam, "/usr" | "/usr/local") && kok.len() > 1).then_some(kok)
}

/// Java ve .NET: önce sınıf ve mesaj, sonra içten dışa `at` satırları.
#[derive(Default)]
struct Cerceveli<'a> {
    sinif: Option<&'a str>,
    cerceve_var: bool,
    yer: Option<YabanciYer<'a>>,
}

impl<'a> Cerceveli<'a> {
    /// Bir satıra bakar; istisna bittiyse true.
    fn satir(&mut self, mesaj: &'a str, satir: &'a str) -> bool {
        let satir = satir.trim();
        if let Some(cerceve) = satir.strip_prefix("at ") {
            if !self.cerceve_var {
                self.cerceve_var = true;
                // Sınıf mesajın içinde de olabilir: `log.error(yigin_izi_metni)`
                self.sinif = self.sinif.or_else(|| mesajdaki_sinif(mesaj));
            }
            if self.yer.is_none() {
                self.yer = cerceve_yeri(cerceve);
            }
            return false;
        }
        if self.cerceve_var {
            // .NET iç istisnanın çerçevelerini dıştakininkilerden önce yazar
            if satir.starts_with("--- End of inner exception") {
                self.yer = None;
                return false;
            }
            return satir.starts_with("Caused by: ") || satir.starts_with("Suppressed: ");
        }
        if self.sinif.is_none() {
            self.sinif = basliktaki_sinif(satir);
        }
        false
    }

    /// Yığın izi olmayan bir satır ancak adı bir istisnanınkine benziyorsa istisnadır:
    /// `java.lang.NullPointerException: null`.
    fn bitir(self) -> Option<YabanciIstisna<'a>> {
        let sinif = self.sinif?;
        (self.cerceve_var || istisna_adi_mi(sinif)).then_some(YabanciIstisna {
            sinif,
            yer: self.yer,
        })
    }
}

/// `java.net.ConnectException: refused` → sınıf. Ad en az bir paket içermelidir; .NET'te ardından
/// bir kod gelebilir: `Npgsql.PostgresException (0x80004005): ...`.
fn basliktaki_sinif(satir: &str) -> Option<&str> {
    let son = satir.find([':', ' ']).unwrap_or(satir.len());
    let (sinif, kalan) = satir.split_at(son);
    let kisa = sinif.rsplit('.').next()?;
    let olur =
        (kalan.is_empty() || kalan.starts_with(": ") || kalan == ":") || kalan.starts_with(" (0x");
    (olur
        && sinif.contains('.')
        && kisa.starts_with(|harf: char| harf.is_ascii_uppercase())
        && sinif_adi_mi(sinif))
    .then_some(sinif)
}

/// Mesajın içindeki sınıf: `com.magaza.Odeme: java.lang.NullPointerException: x`. Önce adı bir
/// istisnanınkine benzeyen ilk ad, yoksa sonuncusu: öndekiler kaydedicinin adıdır.
fn mesajdaki_sinif(mesaj: &str) -> Option<&str> {
    let yerler = mesaj.match_indices(": ").map(|(yer, _)| yer + 2);
    let mut siniflar = std::iter::once(0)
        .chain(yerler)
        .take(8)
        .filter_map(|yer| basliktaki_sinif(&mesaj[yer..]));
    let ilk = siniflar.next()?;
    let mut son = ilk;
    for sinif in std::iter::once(ilk).chain(siniflar) {
        if istisna_adi_mi(sinif) {
            return Some(sinif);
        }
        son = sinif;
    }
    Some(son)
}

fn istisna_adi_mi(sinif: &str) -> bool {
    ["Exception", "Error", "Throwable"]
        .iter()
        .any(|son| sinif.ends_with(son))
}

/// Noktalarla ayrılmış adlar: `java.util.Map$Entry`, `magaza.hatalar.OdemeHatasi`.
fn sinif_adi_mi(ad: &str) -> bool {
    ad.len() <= 256
        && ad.split('.').all(|parca| {
            parca.starts_with(|harf: char| harf.is_alphabetic() || harf == '_')
                && parca
                    .chars()
                    .all(|harf| harf.is_alphanumeric() || matches!(harf, '_' | '$' | '+' | '`'))
        })
}

/// Bir çerçevenin yeri; kütüphane kodundaysa None. `at `ten sonrası:
///
/// ```text
/// app//com.magaza.Odeme.al(Odeme.java:42) ~[classes/:na]
/// Magaza.Odeme.Al(Int32 id) in /src/Odeme.cs:line 42
/// ```
fn cerceve_yeri(cerceve: &str) -> Option<YabanciYer<'_>> {
    let (ad, kalan) = cerceve.split_once('(')?;
    // Java'nın sınıf yükleyicisi ve modülü: `app//`, `java.base/`
    let ad = ad.rsplit('/').next()?;
    if KUTUPHANELER
        .iter()
        .any(|kutuphane| ad.starts_with(kutuphane))
    {
        return None;
    }
    let (ic, kalan) = kalan.split_once(')')?;
    if let Some((dosya, satir)) = ic.rsplit_once(':')
        && let Ok(satir) = satir.parse()
    {
        return java_yeri(ad, dosya, satir);
    }
    // Java'da satırı bilinmeyen bir yer; vekil sınıflar (`Odeme$$SpringCGLIB$$0`)
    if ic.is_empty() && ad.contains("$$") || ic.starts_with('<') || ic == "Native Method" {
        return None;
    }
    if ic == "Unknown Source" || ic.ends_with(".java") || ic.ends_with(".kt") {
        return None;
    }
    dotnet_yeri(ad, kalan)
}

/// `com.magaza.Odeme$Ic.lambda$al$3`, `Odeme.java` → `com/magaza/Odeme.java`,
/// `com.magaza.Odeme$Ic::lambda$al`
fn java_yeri<'a>(ad: &'a str, dosya: &'a str, satir: u32) -> Option<YabanciYer<'a>> {
    let (sinif, metot) = ad.rsplit_once('.')?;
    // Derleyicinin ürettiği vekil sınıfın satırları gerçek bir yer değildir
    if sinif.contains("$$") {
        return None;
    }
    // Lambda'nın sırası, dosyaya bir lambda eklenince kayar
    let metot = match metot.rsplit_once('$') {
        Some((onu, no)) if !onu.is_empty() && no.bytes().all(|bayt| bayt.is_ascii_digit()) => onu,
        _ => metot,
    };
    let dosya = match sinif.rsplit_once('.') {
        Some((paket, _)) => Cow::Owned([&paket.replace('.', "/"), "/", dosya].concat()),
        None => Cow::Borrowed(dosya),
    };
    Some(YabanciYer {
        dosya,
        satir: Some(satir),
        metot: Some(Cow::Owned([sinif, "::", metot].concat())),
    })
}

/// `Magaza.Odeme.<AlAsync>d__5.MoveNext`, ` in /src/Odeme.cs:line 42` → `/src/Odeme.cs`, 42,
/// `Magaza.Odeme::AlAsync`. Hata ayıklama dosyası yoksa kaynağın yolu da yazmaz: o zaman sınıfın adı.
fn dotnet_yeri<'a>(ad: &'a str, kalan: &'a str) -> Option<YabanciYer<'a>> {
    // `Al[T]`: tür parametreleri
    let ad = ad.split('[').next()?;
    let (sinif, metot) = match ad.split_once(".<") {
        // Derleyicinin adları: `<AlAsync>d__5.MoveNext`, `<>c.<Al>b__0`
        Some((sinif, uretilen)) => {
            let mut adlar = uretilen.split(['<', '>']);
            (sinif, adlar.find(|ad| ad_mi(ad))?)
        }
        // Kurucu: `Magaza.Odeme..ctor`
        None => match ad.split_once("..") {
            Some((sinif, metot)) => (sinif, metot),
            None => ad.rsplit_once('.')?,
        },
    };
    if !sinif_adi_mi(sinif) {
        return None;
    }
    let kaynak = kalan.strip_prefix(" in ").and_then(|yer| {
        let (dosya, satir) = yer.rsplit_once(":line ")?;
        Some((dosya, satir.trim().parse().ok()?))
    });
    Some(YabanciYer {
        dosya: Cow::Borrowed(kaynak.map_or(sinif, |(dosya, _)| dosya)),
        satir: kaynak.map(|(_, satir)| satir),
        metot: Some(Cow::Owned([sinif, "::", metot].concat())),
    })
}

/// Derleyicinin adlarında yazılan bir metodun adı mı? `c__DisplayClass3_0.` gibi parçalar değildir.
fn ad_mi(ad: &str) -> bool {
    ad.starts_with(|harf: char| harf.is_alphabetic() || harf == '_')
        && !ad.contains("__")
        && !ad.starts_with("c.")
        && ad != "c"
}

#[cfg(test)]
mod testler {
    use super::*;

    /// `Sınıf | dosya:satır | metot`
    fn oku(metin: &str) -> Option<String> {
        let (mesaj, kalan) = metin.split_once('\n').unwrap_or((metin, ""));
        ayristir(mesaj, kalan.lines()).map(|istisna| match istisna.yer {
            None => istisna.sinif.to_owned(),
            Some(yer) => {
                let satir = yer
                    .satir
                    .map_or_else(String::new, |satir| format!(":{satir}"));
                let metot = yer.metot.as_deref().unwrap_or("-");
                format!("{} | {}{satir} | {metot}", istisna.sinif, yer.dosya)
            }
        })
    }

    fn denetle(durumlar: &[(&str, &str)]) {
        for (metin, beklenen) in durumlar {
            assert_eq!(oku(metin).as_deref(), Some(*beklenen), "{metin}");
        }
    }

    #[test]
    fn java() {
        denetle(&[
            (
                "odeme alinamadi
java.lang.IllegalStateException: baglanti: koptu
\tat java.base/java.util.Optional.orElseThrow(Optional.java:403)
\tat org.springframework.web.X.y(X.java:9) ~[spring-web-6.1.jar:6.1]
\tat com.magaza.odeme.Odeme$Ic.lambda$al$3(Odeme.java:42) ~[classes/:na]
\tat com.magaza.Uygulama.main(Uygulama.java:10)
Caused by: java.net.ConnectException: refused
\tat com.magaza.Baska.x(Baska.java:1)",
                "java.lang.IllegalStateException | com/magaza/odeme/Odeme.java:42 | com.magaza.odeme.Odeme$Ic::lambda$al",
            ),
            // Mesajı çok satırlı; vekil sınıf ve satırı bilinmeyen yer atlanır
            (
                "a
com.magaza.OdemeHatasi: ilk
ikinci: java.io.X
\tat com.magaza.Odeme$$SpringCGLIB$$0.al(<generated>)
\tat com.magaza.Odeme$$SpringCGLIB$$0.al(Odeme.java:1)
\tat com.magaza.Odeme.x(Unknown Source)
\tat app//com.magaza.OdemeKt.al(Odeme.kt:4)",
                "com.magaza.OdemeHatasi | com/magaza/Odeme.kt:4 | com.magaza.OdemeKt::al",
            ),
            // Sınıf mesajda
            (
                "c.m.Odeme: java.lang.NullPointerException: x\n\tat Ana.main(Ana.java:3)",
                "java.lang.NullPointerException | Ana.java:3 | Ana::main",
            ),
            // Yalnızca kütüphane kodu; yığın izi yazılmamış
            (
                "a\njava.io.IOException\n\tat java.io.X.y(X.java:3)\n\t... 12 more",
                "java.io.IOException",
            ),
            (
                "a\njava.lang.NullPointerException: null",
                "java.lang.NullPointerException",
            ),
        ]);
    }

    #[test]
    fn python() {
        denetle(&[
            (
                "baglanti koptu
Traceback (most recent call last):
  File \"/srv/magaza/odeme.py\", line 42, in al
    baglan(adres)
    ~~~~~~^^^^^^^
  File \"/srv/magaza/venv/lib/python3.12/site-packages/requests/api.py\", line 59, in get
    return request()
requests.exceptions.ConnectionError: refused: a",
                "requests.exceptions.ConnectionError | odeme.py:42 | al",
            ),
            // Zincirleme: sonuncusu
            (
                "a
Traceback (most recent call last):
  File \"/app/a.py\", line 1, in a
KeyError: 'x'

During handling of the above exception, another exception occurred:

Traceback (most recent call last):
  File \"/app/b.py\", line 2, in <module>
    a()
  File \"/usr/lib/python3.12/json/decoder.py\", line 3, in decode
  File \"<frozen importlib._bootstrap>\", line 4, in _load
magaza.OdemeHatasi",
                "magaza.OdemeHatasi | /app/b.py:2 | -",
            ),
            // loguru
            (
                "a
Traceback (most recent call last):

  File \"C:\\magaza\\ana.py\", line 5, in <module>
    al()
    └ <function al at 0x7f>
> File \"C:\\magaza\\odeme.py\", line 9, in al
  File \"C:\\Python312\\Lib\\json\\decoder.py\", line 3, in decode

ZeroDivisionError: division by zero",
                r"ZeroDivisionError | C:\magaza\odeme.py:9 | al",
            ),
            (
                "a
Traceback (most recent call last):
  File \"C:\\magaza\\.venv\\Lib\\site-packages\\x.py\", line 1, in y
  File \"C:\\magaza\\src\\a.py\", line 3
    a b
SyntaxError: invalid syntax",
                r"SyntaxError | src\a.py:3 | -",
            ),
        ]);
    }

    #[test]
    fn dotnet() {
        denetle(&[
            (
                "a
System.InvalidOperationException: baglanti koptu
 ---> System.Net.Sockets.SocketException (111): refused
   at System.Net.Http.X.Y()
   at Magaza.Ag.Baglan() in /src/Ag.cs:line 7
   --- End of inner exception stack trace ---
   at Magaza.Odeme.<AlAsync>d__5.MoveNext() in C:\\src\\Odeme.cs:line 42
--- End of stack trace from previous location ---
   at Magaza.Ana.Main(String[] args) in C:\\src\\Ana.cs:line 3",
                r"System.InvalidOperationException | C:\src\Odeme.cs:42 | Magaza.Odeme::AlAsync",
            ),
            (
                "a
Npgsql.PostgresException (0x80004005): 42P01: yok
   at Npgsql.X.Y()
   at Magaza.Odeme.Al[T](Int32 id, List`1 b)",
                "Npgsql.PostgresException | Magaza.Odeme | Magaza.Odeme::Al",
            ),
            (
                "a\nSystem.X: a\n   at Magaza.Odeme.<>c__DisplayClass3_0.<Al>b__0() in /a.cs:line 1",
                "System.X | /a.cs:1 | Magaza.Odeme::Al",
            ),
            (
                "a\nSystem.X: a\n   at Magaza.Odeme..ctor(Int32 a) in /a.cs:line 1",
                "System.X | /a.cs:1 | Magaza.Odeme::ctor",
            ),
        ]);
    }

    #[test]
    fn istisna_olmayan_satirlar() {
        for metin in [
            "",
            "a\nikinci satir",
            "a\nayrinti: b",
            "a\nadres.com: yok",
            "a\nmagaza.Odeme: hazir",
            "a\nat noon",
            "a\nException: b",
            "a\nTraceback (most recent call last):",
            "a\nTraceback (most recent call last):\n  File \"a.py\", line 1, in b",
            "a\nTraceback (most recent call last):\n  File \"a.py\", line 1, in b\niki kelime?: a!",
        ] {
            let bulunan = oku(metin);
            let beklenen = metin.ends_with("a!").then(|| "iki | a.py:1 | b".to_owned());
            assert_eq!(bulunan, beklenen, "{metin}");
        }
    }

    #[test]
    fn her_baytta_bozulabilir() {
        for metin in [
            "a: b\njava.lang.X: a\n\tat a//com.m.O$$1.lambda$al$3(O.java:42) ~[c]\nCaused by: x",
            "a\nTraceback (most recent call last):\n  File \"/a/venv/lib/python3/site-packages/x\", line 4, in al\nX: y",
            "a\nSystem.X (0x8): a\n   at M.O.<Al>d__5.MoveNext() in C:\\O.cs:line 42\n   --- End of inner exception",
        ] {
            for yer in 0..=metin.len() {
                oku(&metin[..yer]);
                for ek in [
                    "ş", "(", ")", ".", " ", ":", "$", "<", ">", "\"", "\n", "\\", "/",
                ] {
                    oku(&[&metin[..yer], ek, &metin[yer..]].concat());
                    if yer < metin.len() {
                        oku(&[&metin[..yer], ek, &metin[yer + 1..]].concat());
                    }
                }
            }
        }
    }
}
