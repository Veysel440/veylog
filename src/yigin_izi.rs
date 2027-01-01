//! PHP dışındaki dillerin yığın izleri: istisnanın sınıfı ve uygulama kodundaki yeri. Java, Python ve
//! .NET burada; Node.js, Ruby ve Go kendi modüllerinde.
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

mod go;
mod node;
mod ruby;

use std::borrow::Cow;

use crate::metin::dagitim_koku;
use go::Go;
use ruby::Ruby;
pub use ruby::{etiketsiz, rails_basligi};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YabanciIstisna<'a> {
    /// Tam adı: `java.net.ConnectException`, `KeyError`; Go'da `panic` ya da `error`.
    pub sinif: &'a str,
    /// Sınıfın yanında yazan mesajının ilk satırı. Sınıf kaydın mesajından okunduysa None: metni de
    /// oradadır.
    pub mesaj: Option<&'a str>,
    pub yer: Option<YabanciYer<'a>>,
    /// Yerin yazıldığı yoldan çıkarılan dağıtım klasörü (`dagitim_koku`).
    pub dagitim: Option<Cow<'a, str>>,
}

/// Bir istisnanın başlığı: sınıfı ve mesajı.
type Baslik<'a> = (&'a str, Option<&'a str>);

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
    let (mut go, mut ruby) = (Go::default(), Ruby::default());
    for satir in satirlar {
        if python.satir(satir) {
            continue;
        }
        go.satir(satir);
        ruby.satir(satir);
        if cerceveli.satir(mesaj, satir) {
            break;
        }
    }
    let mut istisna = python
        .bitir()
        .or_else(|| go.bitir())
        .or_else(|| ruby.bitir(mesaj))
        .or_else(|| cerceveli.bitir())?;
    if let Some(yer) = &mut istisna.yer
        && let Some(kok) = dagitim_koku(&yer.dosya)
    {
        let bas = kok.len();
        let (dagitim, dosya) = match std::mem::take(&mut yer.dosya) {
            Cow::Borrowed(yol) => (Cow::Borrowed(&yol[..bas]), Cow::Borrowed(&yol[bas..])),
            Cow::Owned(mut yol) => {
                let dosya = yol.split_off(bas);
                (Cow::Owned(yol), Cow::Owned(dosya))
            }
        };
        yer.dosya = dosya;
        istisna.dagitim = Some(dagitim);
    }
    Some(istisna)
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
    bulunan: Option<(Baslik<'a>, Option<PythonYeri<'a>>)>,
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
                let mesaj = satir[sinif.len()..].strip_prefix(": ");
                self.bulunan = Some(((sinif, mesaj), self.yer));
            }
        }
        true
    }

    fn bitir(self) -> Option<YabanciIstisna<'a>> {
        let ((sinif, mesaj), yer) = self.bulunan?;
        // Sanal ortam dağıtımın klasöründeyse kök de odur: yerde yazmaz
        let dagitim = yer.and_then(|yer| dagitim_koku(yer.dosya));
        let koke_gore = |dosya: &'a str| {
            let kisa = self.kok.and_then(|kok| dosya.strip_prefix(kok));
            Cow::Borrowed(kisa.unwrap_or(dosya))
        };
        Some(YabanciIstisna {
            sinif,
            mesaj,
            yer: yer.map(|yer| YabanciYer {
                dosya: koke_gore(yer.dosya),
                satir: Some(yer.satir),
                metot: yer.metot.map(Cow::Borrowed),
            }),
            dagitim: dagitim.map(Cow::Borrowed),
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

/// Java, .NET ve Node: önce sınıf ve mesaj, sonra içten dışa `at` satırları.
#[derive(Default)]
struct Cerceveli<'a> {
    sinif: Option<Baslik<'a>>,
    /// Paketi olmayan bir sınıfın adına benzeyen, ancak Node'un çerçeveleri gelirse sınıf olan ad.
    node_sinifi: Option<Baslik<'a>>,
    cerceve_var: bool,
    yer: Option<YabanciYer<'a>>,
    /// Projenin klasörü (Node).
    kok: Option<&'a str>,
}

impl<'a> Cerceveli<'a> {
    /// Bir satıra bakar; istisna bittiyse true.
    fn satir(&mut self, mesaj: &'a str, satir: &'a str) -> bool {
        let satir = satir.trim();
        if let Some(cerceve) = satir.strip_prefix("at ") {
            if let Some(cerceve) = node::cerceve(cerceve) {
                if !self.cerceve_var {
                    self.cerceve_var = true;
                    self.sinif = (self.node_sinifi)
                        .or_else(|| node::mesajdaki_sinif(mesaj).map(|sinif| (sinif, None)));
                }
                self.kok = self.kok.or(cerceve.kok);
                self.yer = self.yer.take().or(cerceve.yer);
                return false;
            }
            if !self.cerceve_var {
                self.cerceve_var = true;
                // Sınıf mesajın içinde de olabilir: `log.error(yigin_izi_metni)`
                let mesajdaki = || mesajdaki_sinif(mesaj).map(|sinif| (sinif, None));
                self.sinif = self.sinif.or_else(mesajdaki);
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
            return satir.starts_with("Caused by: ")
                || satir.starts_with("Suppressed: ")
                || satir.starts_with("[cause]: ");
        }
        if self.sinif.is_none() {
            let sinif = basliktaki_sinif(satir);
            self.sinif = sinif.map(|sinif| (sinif, sinifin_mesaji(&satir[sinif.len()..])));
        }
        if let Some((sinif, kalan)) = node::baslik(satir)
            && !(self.node_sinifi).is_some_and(|(sinif, _)| istisna_adi_mi(sinif))
            && (self.node_sinifi.is_none() || istisna_adi_mi(sinif))
        {
            self.node_sinifi = Some((sinif, sinifin_mesaji(kalan)));
        }
        false
    }

    /// Yığın izi olmayan bir satır ancak adı bir istisnanınkine benziyorsa istisnadır:
    /// `java.lang.NullPointerException: null`.
    fn bitir(self) -> Option<YabanciIstisna<'a>> {
        let (sinif, mesaj) = self.sinif?;
        let yer = self.yer.map(|yer| match (self.kok, yer.dosya) {
            (Some(kok), Cow::Borrowed(dosya)) => YabanciYer {
                dosya: Cow::Borrowed(dosya.strip_prefix(kok).unwrap_or(dosya)),
                ..yer
            },
            (_, dosya) => YabanciYer { dosya, ..yer },
        });
        (self.cerceve_var || istisna_adi_mi(sinif)).then_some(YabanciIstisna {
            sinif,
            mesaj,
            yer,
            dagitim: None,
        })
    }
}

/// Başlıkta sınıftan sonrası: `: refused`, ` (0x80004005): ...` (.NET), ` [ERR_KOD]: ...` (Node) →
/// mesaj. .NET aynı satıra ` ---> ` ile iç istisnayı da yazar; o mesajın parçası değildir.
fn sinifin_mesaji(kalan: &str) -> Option<&str> {
    let (kod, mesaj) = kalan.split_once(": ")?;
    let kodlu = kod.starts_with(" (0x") && kod.ends_with(')')
        || kod.starts_with(" [") && kod.ends_with(']');
    let mesaj = mesaj.split_once(" ---> ").map_or(mesaj, |(dis, _)| dis);
    (kod.is_empty() || kodlu).then_some(mesaj)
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
/// `com.magaza.Odeme$Ic.lambda$al`
///
/// Sınıf metottan nokta ile ayrılır: kimliğe o da girer (`parmak_izi::metot_kimligi`). Bir dosyada birden çok
/// sınıf olabilir (`Odeme$1.run`, `Odeme$2.run`) ve PHP'deki trait'lerin tersine, yazılan sınıf metodun
/// tanımlandığı sınıftır.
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
        metot: Some(Cow::Owned([sinif, ".", metot].concat())),
    })
}

/// `Magaza.Odeme.<AlAsync>d__5.MoveNext`, ` in /src/Odeme.cs:line 42` → `/src/Odeme.cs`, 42,
/// `Magaza.Odeme.AlAsync`. Hata ayıklama dosyası yoksa kaynağın yolu da yazmaz: o zaman sınıfın adı.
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
        metot: Some(Cow::Owned([sinif, ".", metot].concat())),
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
                "java.lang.IllegalStateException | com/magaza/odeme/Odeme.java:42 | com.magaza.odeme.Odeme$Ic.lambda$al",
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
                "com.magaza.OdemeHatasi | com/magaza/Odeme.kt:4 | com.magaza.OdemeKt.al",
            ),
            // Sınıf mesajda
            (
                "c.m.Odeme: java.lang.NullPointerException: x\n\tat Ana.main(Ana.java:3)",
                "java.lang.NullPointerException | Ana.java:3 | Ana.main",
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

    /// Kod her dağıtımda yeni bir klasördedir; hatanın yeri aynıdır.
    #[test]
    fn dagitimin_klasoru_yerde_yazmaz() {
        denetle(&[
            (
                "a\nTraceback (most recent call last):\n  File \"/srv/releases/20261024/odeme.py\", line 4, in al\nValueError: a",
                "ValueError | odeme.py:4 | al",
            ),
            (
                "a\nSystem.X: a\n   at Magaza.Odeme.Al() in D:\\releases\\41\\src\\Odeme.cs:line 4",
                r"System.X | src\Odeme.cs:4 | Magaza.Odeme.Al",
            ),
            (
                "panic: a\n\ngoroutine 1 [running]:\nmagaza/odeme.Al(...)\n\t/srv/releases/41/odeme/odeme.go:42 +0x1d",
                "panic | odeme/odeme.go:42 | odeme.Al",
            ),
            (
                "a (RuntimeError)\n/srv/releases/41/app/odeme.rb:42:in 'Odeme#al'",
                "RuntimeError | app/odeme.rb:42 | Odeme#al",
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
                r"System.InvalidOperationException | C:\src\Odeme.cs:42 | Magaza.Odeme.AlAsync",
            ),
            (
                "a
Npgsql.PostgresException (0x80004005): 42P01: yok
   at Npgsql.X.Y()
   at Magaza.Odeme.Al[T](Int32 id, List`1 b)",
                "Npgsql.PostgresException | Magaza.Odeme | Magaza.Odeme.Al",
            ),
            (
                "a\nSystem.X: a\n   at Magaza.Odeme.<>c__DisplayClass3_0.<Al>b__0() in /a.cs:line 1",
                "System.X | /a.cs:1 | Magaza.Odeme.Al",
            ),
            (
                "a\nSystem.X: a\n   at Magaza.Odeme..ctor(Int32 a) in /a.cs:line 1",
                "System.X | /a.cs:1 | Magaza.Odeme.ctor",
            ),
        ]);
    }

    #[test]
    fn node() {
        denetle(&[
            (
                "odeme alinamadi
TypeError: Cannot read properties of undefined (reading 'tutar')
    at new Promise (<anonymous>)
    at Array.map (native)
    at node:internal/x:9:5
    at async Object.al [as odeme] (/srv/magaza/src/odeme.js:42:11)
    at Layer.handle (/srv/magaza/node_modules/express/lib/router/layer.js:95:5)
    at /srv/magaza/src/sunucu.js:10:5 {
  code: 'X'
}",
                "TypeError | src/odeme.js:42 | al",
            ),
            // Adı `Error` ile bitmeyen bir sınıf; adsız fonksiyon; ESM
            (
                "a
Detay: b
OdemeHatasi: x
    at file:///srv/a.mjs?t=1:3:4
    at b (/srv/b.js:1:2)",
                "Detay | /srv/a.mjs:3 | -",
            ),
            (
                "a\nError [ERR_X]: b\n    at Object.<anonymous> (C:\\m\\a.js:1:2)\n    at x (C:\\m\\node_modules\\y.js:1:2)",
                "Error | a.js:1 | -",
            ),
            // Sınıf mesajda; yalnızca kütüphane kodu
            (
                "kaydedilemedi RangeError: x\n    at new Odeme (/srv/o.js:7:1)",
                "RangeError | /srv/o.js:7 | Odeme",
            ),
            (
                "Odeme: alinamadi OdemeHatasi: Tutar: 5\n    at al (/srv/o.js:7:1)",
                "OdemeHatasi | /srv/o.js:7 | al",
            ),
            (
                "Error: x\n    at x (/srv/node_modules/a.js:7:1)\n  [cause]: Error: y\n    at b (/srv/b.js:1:1)",
                "Error",
            ),
        ]);
    }

    #[test]
    fn ruby() {
        denetle(&[
            // Logger, Ruby 3.4
            (
                "magaza: baglanti koptu (Magaza::OdemeHatasi)
/usr/lib/ruby/gems/3.4.0/gems/pg-1.5/lib/pg.rb:9:in 'PG.connect'
/srv/magaza/odeme.rb:42:in 'block (2 levels) in Odeme#al'
/srv/magaza/ana.rb:3:in '<main>'",
                "Magaza::OdemeHatasi | /srv/magaza/odeme.rb:42 | Odeme#al",
            ),
            // Rails: etiketli, mesajı alt satırda, şablon satırlarıyla
            (
                "[a1-b2]
[a1-b2] ActionView::Template::Error (undefined method 'ad' for nil (x)):
[a1-b2]     1: <h1><%= siparis.ad %></h1>
[a1-b2]
[a1-b2] app/views/siparis/show.html.erb:1:in `_app_views_siparis_show_html_erb___12_34'
[a1-b2] app/controllers/siparis_controller.rb:12:in `show'",
                "ActionView::Template::Error | app/views/siparis/show.html.erb:1 | -",
            ),
            // full_message; paketleri kendi içinde olan proje
            (
                "a
/srv/m/vendor/bundle/ruby/3.3.0/gems/x/lib/x.rb:9:in `y': yok (KeyError)
\tfrom /srv/m/app/odeme.rb:4:in `al'",
                "KeyError | app/odeme.rb:4 | al",
            ),
            // Mesaj çok satırlı; `Sınıf: mesaj`
            (
                "ilk\nikinci (Ek) satir\nson (OdemeHatasi)\na.rb:1:in `<main>'",
                "OdemeHatasi | a.rb:1 | -",
            ),
            (
                "ActiveRecord::RecordNotFound: yok\n/srv/a.rb:1:in `b'",
                "ActiveRecord::RecordNotFound | /srv/a.rb:1 | b",
            ),
        ]);
        // Sınıf yazmıyor
        assert_eq!(oku("baglanti koptu\n/srv/a.rb:1:in `b'"), None);
    }

    #[test]
    fn go() {
        denetle(&[
            (
                "http: panic serving 127.0.0.1:5: baglanti koptu
goroutine 18 [running]:
net/http.(*conn).serve.func1()
\t/usr/local/go/src/net/http/server.go:1947 +0xbe
panic({0x6b1f40?, 0xc000012345?})
\t/usr/local/go/src/runtime/panic.go:785 +0x132
main.(*Odeme).Al(0xc000012345, {0x1, 0x2})
\t/srv/magaza/odeme.go:42 +0x1d
created by net/http.(*Server).Serve in goroutine 1
\t/usr/local/go/src/net/http/server.go:3360 +0x485",
                "panic | /srv/magaza/odeme.go:42 | main.(*Odeme).Al",
            ),
            // zap; adsız fonksiyon, indirilen bir modül, `-trimpath`
            (
                "a
github.com/x/y.Z
\tgithub.com/x/y@v1.2.3/z.go:3
database/sql.(*DB).Query
\tdatabase/sql/sql.go:9
example.com/magaza/log.al.func1.2
\texample.com/magaza/log/al.go:7
main.main
\texample.com/magaza/main.go:1",
                "error | example.com/magaza/log/al.go:7 | log.al",
            ),
            (
                "a\nruntime.goexit\n\t/usr/local/go/src/runtime/asm.s:1\nruntime.main\n\t/usr/local/go/src/runtime/proc.go:271",
                "error",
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
            "a\nTypeError: b",
            "a\nTypeError (b):",
            "a\nDetay: b\nat noon (yes)",
            "a\nmain.go:42",
            "a\nbir\n\tb.go:x",
            "a\nb.rb:x:in 'c'",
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
            "a\nError [E]: b\n    at async O.al [as b] (file:///C:/a.js?x:4:2)\n    at /n/node_modules/b.js:1:2\n[cause]: x",
            "a\n[b] A::B (c d):\nfrom /a/vendor/bundle/x.rb:4:in `block in A#b': c (D::E)\nA::B: c",
            "a\ngoroutine 1 [running]:\na/b.(*C).D.func1.2(0x1)\n\t/x/src/a/b/c.go:4 +0x1d\ncreated by m.n in goroutine 1\n\ta@v1/b.go:3",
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
