//! Komut satırı: argümanları okur, seçenekleri rapor ayarlarına çevirir, yardım metnini üretir.
//!
//! ```text
//! veylog [SEÇENEKLER] <log-dosyası>
//! veylog --esik 0,8 --ilk 20 --siralama yeni storage/logs/laravel.log
//! veylog --bicim json --hepsi storage/logs/laravel.log
//! veylog --karsilastir 15:00 storage/logs/laravel.log
//! veylog --ani-artis 1 storage/logs/laravel.log
//! veylog --seviye error --son 2sa storage/logs/laravel.log
//! veylog --saat-dilimi +03:00 storage/logs/laravel.log
//! veylog --desen '%datetime% [%level_name%] %message% %context%' storage/logs/app.log
//! veylog --zaman-bicimi 'd.m.Y H:i:s' storage/logs/laravel.log
//! veylog --konum satir storage/logs/laravel.log
//! veylog --izle --son 1sa storage/logs/laravel.log
//! veylog --hafiza veylog-hafiza.json --hata-ver ilk-kez storage/logs/laravel.log
//! veylog --lang en --last 2h storage/logs/laravel.log
//! veylog laravel-2026-10-24.log.gz
//! ```
//!
//! Ayrıştırma kuralları:
//! - Seçenekler dosya adından önce ya da sonra gelebilir. Aynı seçenek iki kez yazılırsa
//!   sonuncusu geçerlidir.
//! - Değer boşlukla (`--esik 0,8`), `=` ile (`--esik=0,8`) ya da kısa seçeneklerde bitişik
//!   (`-n20`) verilebilir.
//! - Tek başına `-` ve `--`'dan sonraki her şey dosya adıdır: `veylog -- -garip-ad.log`. `-`
//!   adlı dosya ise standart girdidir (okunması `main`'in işidir).
//! - Türkçe karakterli yazımlar da geçerlidir: `--eşik`, `--sıralama önem`.
//! - Her uzun seçeneğin ve her değer adının İngilizcesi de her dilde geçerlidir: `--threshold`,
//!   `--sort count` (`lang::OPTION_NAMES`). Yardım ve mesajlar seçili dildeki adları gösterir.

use std::ffi::OsString;
use std::fmt;
use std::path::{self, PathBuf};
use std::time::Duration;

use crate::ani_artis::{EN_DUSUK_SEVIYE, EN_UZUN_DILIM};
use crate::datetime::{TimePoint, TimeZone};
use crate::filtre::{milisaniye_ayristir, sure_ayristir};
use crate::gate::{self, Condition};
use crate::gorunmeyen::Cagri;
use crate::hafiza::HafizaSecenegi;
use crate::hafiza::isaret::{Islem, Karar};
use crate::izle::{EN_KISA_ARALIK, EN_UZUN_ARALIK, VARSAYILAN_ARALIK, aralik_yaz};
use crate::karsilastirma::Nokta;
use crate::kayit::Seviye;
use crate::lang::{self, Lang, OPTION_NAMES};
use crate::mask::{CustomMask, MaskError};
use crate::parmak_izi::KonumTuru;
use crate::rapor::{RaporAyarlari, Siralama, VARSAYILAN_ILK, ondalik};
use crate::satir_bicimi::SatirBicimi;
use crate::time_format::TimeFormat;

/// Dili seçen ortam değişkenleri, önce okunandan başlayarak: `VEYLOG_LANG=tr` ve Türkçe adıyla
/// `VEYLOG_DIL=tr`. `--lang` (`--dil`) verilirse o geçerlidir.
pub const DIL_DEGISKENLERI: [&str; 2] = ["VEYLOG_LANG", "VEYLOG_DIL"];

/// Kısa kullanım satırı; hata mesajlarının altında da gösterilir.
pub fn kullanim() -> &'static str {
    lang::pick(
        "Kullanım: veylog [SEÇENEKLER] <log-dosyası>...",
        "Usage: veylog [OPTIONS] <log-file>...",
    )
}

/// Çıktının biçimi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bicim {
    /// Terminal için hizalı tablo.
    Metin,
    /// Başka programlar için: jq, CI adımları, betikler.
    Json,
    /// GitHub issue ve PR'larına yapıştırmak için.
    Markdown,
    /// Tarayıcıda açılan, tek dosyalık, çevrimdışı rapor.
    Html,
}

impl Bicim {
    /// Bütün biçimler. Yardım metni ve hata mesajları bu listeden üretilir.
    pub const HEPSI: [Bicim; 4] = [Bicim::Metin, Bicim::Json, Bicim::Markdown, Bicim::Html];

    /// Komut satırındaki Türkçe adı.
    pub fn ad(self) -> &'static str {
        match self {
            Bicim::Metin => "metin",
            Bicim::Json => "json",
            Bicim::Markdown => "markdown",
            Bicim::Html => "html",
        }
    }

    /// Komut satırındaki İngilizce adı.
    pub fn ingilizce_ad(self) -> &'static str {
        match self {
            Bicim::Metin => "text",
            diger => diger.ad(),
        }
    }

    /// Seçili dildeki adı: yardım metni ve hata mesajları için.
    pub fn gosterilen_ad(self) -> &'static str {
        lang::pick(self.ad(), self.ingilizce_ad())
    }

    /// Yardım metnindeki açıklaması.
    pub fn aciklama(self) -> &'static str {
        match self {
            Bicim::Metin => lang::pick("terminal için tablo", "table for the terminal"),
            Bicim::Json => lang::pick(
                "başka programlar için (jq, CI adımları)",
                "for other programs (jq, CI steps)",
            ),
            Bicim::Markdown => lang::pick(
                "GitHub issue ve PR'larına yapıştırmak için",
                "to paste into GitHub issues and PRs",
            ),
            Bicim::Html => lang::pick(
                "tarayıcıda açılan tek dosya; internet gerekmez",
                "one file to open in a browser, works offline",
            ),
        }
    }

    /// Komut satırındaki adından (Türkçe ya da İngilizce) biçime çevirir: "json" → Bicim::Json
    pub fn ayristir(ad: &str) -> Option<Bicim> {
        Bicim::HEPSI
            .into_iter()
            .find(|bicim| bicim.ad() == ad || bicim.ingilizce_ad() == ad)
    }
}

/// Komut satırının istediği iş.
#[derive(Debug)]
pub enum Komut {
    /// Log dosyasını özetle. Seçenekler kutudadır: yardım ve sürüm değerleri boşken enum,
    /// içindeki en büyük değer kadar yer kaplamasın.
    Ozet(Box<Secenekler>),
    /// Yardım metnini göster.
    Yardim,
    /// Sürümü göster.
    Surum,
}

/// Özet için gereken her şey: hangi dosya, hangi ayarlarla, hangi biçimde.
#[derive(Debug)]
pub struct Secenekler {
    /// Log dosyası; birden çok verildiyse ilki. `-` standart girdidir.
    pub dosya: PathBuf,
    /// Verilen öteki log dosyaları.
    pub ek_dosyalar: Vec<PathBuf>,
    pub rapor: RaporAyarlari,
    pub bicim: Bicim,
    /// `--izle` verildiyse canlı izlemenin ayarları.
    pub izleme: Option<Izleme>,
    /// `--arayuz`: rapor yazılmaz, etkileşimli arayüzde gösterilir. O zaman `rapor.ilk`
    /// yalnızca `--ilk` yazıldıysa doludur.
    pub arayuz: bool,
    /// `--hata-ver`: rapor yazıldıktan sonra bunlardan biri tutarsa `gate::EXIT_CODE` ile
    /// çıkılır. Boşsa seçenek verilmemiştir.
    pub hata_ver: Vec<Condition>,
    /// `--hafiza`: önceki raporların görülen hataları; verilmediyse None.
    pub hafiza: Option<HafizaSecenegi>,
    /// `--gizli-dosya`: gizli değerleri logda aranacak `.env` dosyaları.
    pub gizli_dosyalar: Vec<PathBuf>,
}

/// Canlı izlemenin ayarları (`--izle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Izleme {
    /// Girdiye ne sıklıkla bakılacağı ve raporun en sık ne kadarda bir çizileceği.
    pub aralik: Duration,
}

impl Default for Izleme {
    fn default() -> Self {
        Izleme {
            aralik: VARSAYILAN_ARALIK,
        }
    }
}

/// Komut satırındaki bir yanlışlık. Program bunu yazar ve 2 koduyla çıkar. Mesajı seçili
/// dilde yazılır (`Display`).
#[derive(Debug, PartialEq)]
pub enum SecenekHatasi {
    /// Tanınmayan seçenek (`--esk`); benzer bir seçenek varsa önerisiyle.
    BilinmeyenSecenek {
        secenek: String,
        oneri: Option<&'static str>,
    },
    /// Değer bekleyen seçeneğin değeri yok: en sonda kalmış `--esik`.
    DegerEksik(String),
    /// Değer almayan seçeneğe değer verilmiş: `--hepsi=evet`.
    DegerAlmaz(String),
    /// Değer geçersiz: `--esik 1,5`.
    GecersizDeger {
        secenek: String,
        deger: String,
        beklenen: String,
    },
    /// Log dosyası verilmemiş.
    DosyaYok,
    /// `--izle` birden çok dosyayla verilmiş (`main` denetler: bir desen birçok dosyaya uyabilir).
    IzlemeTekDosyaIzler,
    /// Dosya adı boş: `veylog "$LOG"` ve LOG tanımsız.
    BosDosyaAdi,
    /// Birlikte kullanılamayan iki seçenek (Türkçe adlarıyla): `--son` ile `--baslangic`.
    Celisen(&'static str, &'static str),
    /// İki seçeneğe (Türkçe adlarıyla) yazılacak aynı dosya verilmiş.
    AyniDosya(&'static str, &'static str),
    /// Yalnızca başka bir seçenekle anlamlı bir seçenek tek başına verilmiş (Türkçe
    /// adlarıyla): `--izle`siz `--aralik`.
    Gerektirir(&'static str, &'static str),
    /// Seçenek canlı izlemeyle (`--izle`) kullanılamaz; nedeni Türkçe ve İngilizce.
    IzlemeyleKullanilamaz {
        secenek: String,
        neden: [&'static str; 2],
    },
    /// Seçenek etkileşimli arayüzle (`--arayuz`) kullanılamaz; nedeni Türkçe ve İngilizce.
    ArayuzleKullanilamaz {
        secenek: String,
        neden: [&'static str; 2],
    },
    /// `--arayuz` ile dosya yerine `-`: standart girdi klavyedir.
    ArayuzStandartGirdi,
    /// `--arayuz`, ama standart girdi ya da çıktı bir terminal değil.
    ArayuzTerminalIster,
    /// `--arayuz --izle` ile normal olmayan bir dosya (boru, aygıt).
    ArayuzDuzDosyaIzler,
}

impl fmt::Display for SecenekHatasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ingilizce = lang::current() == Lang::En;
        match self {
            SecenekHatasi::BilinmeyenSecenek { secenek, oneri } => {
                // "--esik mi" ama "--siralama mı": soru eki ünlü uyumuna uyar. Kalıp cümle
                // ("bunu mu") her öneride doğru kalır.
                match (ingilizce, oneri) {
                    (false, None) => write!(f, "bilinmeyen seçenek: {secenek}"),
                    (false, Some(oneri)) => write!(
                        f,
                        "bilinmeyen seçenek: {secenek} (bunu mu demek istediniz: {oneri})"
                    ),
                    (true, None) => write!(f, "unknown option: {secenek}"),
                    (true, Some(oneri)) => {
                        write!(f, "unknown option: {secenek} (did you mean {oneri}?)")
                    }
                }
            }
            SecenekHatasi::DegerEksik(secenek) if ingilizce => {
                write!(f, "{secenek} needs a value")
            }
            SecenekHatasi::DegerEksik(secenek) => write!(f, "{secenek} bir değer bekliyor"),
            SecenekHatasi::DegerAlmaz(secenek) if ingilizce => {
                write!(f, "{secenek} does not take a value")
            }
            SecenekHatasi::DegerAlmaz(secenek) => write!(f, "{secenek} değer almaz"),
            SecenekHatasi::GecersizDeger {
                secenek,
                deger,
                beklenen,
            } => {
                if ingilizce {
                    write!(f, "invalid value \"{deger}\" for {secenek}: {beklenen}")
                } else {
                    write!(f, "{secenek} için geçersiz değer \"{deger}\": {beklenen}")
                }
            }
            SecenekHatasi::DosyaYok => {
                f.write_str(lang::pick("log dosyası verilmedi", "no log file given"))
            }
            SecenekHatasi::IzlemeTekDosyaIzler => f.write_str(lang::pick(
                "--izle yalnızca bir dosyayı izler; birden çok dosyanın raporu için --izle olmadan çalıştırın",
                "--watch follows only one file; for a report on several files run without --watch",
            )),
            SecenekHatasi::BosDosyaAdi => f.write_str(lang::pick(
                "dosya adı boş olamaz",
                "the file name cannot be empty",
            )),
            SecenekHatasi::Celisen(birinci, ikinci) => {
                let (birinci, ikinci) = (lang::option_name(birinci), lang::option_name(ikinci));
                if ingilizce {
                    write!(f, "{birinci} and {ikinci} cannot be used together")
                } else {
                    write!(f, "{birinci} ile {ikinci} birlikte kullanılamaz")
                }
            }
            SecenekHatasi::AyniDosya(birinci, ikinci) => {
                let (birinci, ikinci) = (lang::option_name(birinci), lang::option_name(ikinci));
                if ingilizce {
                    write!(f, "{birinci} and {ikinci} need two different files")
                } else {
                    write!(f, "{birinci} ve {ikinci} için ayrı dosyalar verin")
                }
            }
            SecenekHatasi::Gerektirir(secenek, gereken) => {
                let (secenek, gereken) = (lang::option_name(secenek), lang::option_name(gereken));
                if ingilizce {
                    write!(f, "{secenek} can only be used with {gereken}")
                } else {
                    write!(f, "{secenek} yalnızca {gereken} ile kullanılabilir")
                }
            }
            SecenekHatasi::IzlemeyleKullanilamaz {
                secenek,
                neden: [tr, en],
            } => {
                if ingilizce {
                    write!(f, "{secenek} cannot be used with --watch: {en}")
                } else {
                    write!(f, "{secenek} ile --izle birlikte kullanılamaz: {tr}")
                }
            }
            SecenekHatasi::ArayuzleKullanilamaz {
                secenek,
                neden: [tr, en],
            } => {
                if ingilizce {
                    write!(f, "{secenek} cannot be used with --tui: {en}")
                } else {
                    write!(f, "{secenek} ile --arayuz birlikte kullanılamaz: {tr}")
                }
            }
            SecenekHatasi::ArayuzStandartGirdi => f.write_str(lang::pick(
                "--arayuz standart girdiyi (-) okuyamaz, oradan klavye okunur; bir dosya verin ya da --arayuz olmadan çalıştırın: veylog -",
                "--tui cannot read the log from standard input (-), the keyboard is read there; give a file or run without --tui: veylog -",
            )),
            SecenekHatasi::ArayuzTerminalIster => f.write_str(lang::pick(
                "--arayuz için standart girdi ve çıktı bir terminal olmalı; yönlendirilen çıktı için --arayuz olmadan çalıştırın: veylog <log-dosyası>",
                "--tui needs a terminal on standard input and output; for redirected output run without --tui: veylog <log-file>",
            )),
            SecenekHatasi::ArayuzDuzDosyaIzler => f.write_str(lang::pick(
                "--arayuz --izle yalnızca normal bir dosyayı izler; boru ya da aygıt için --arayuz olmadan çalıştırın: veylog --izle <log-dosyası>",
                "--tui --watch follows only a regular file; for a pipe or a device run without --tui: veylog --watch <log-file>",
            )),
        }
    }
}

/// Rust'ta hata türleri `Debug` ve `Display`'e ek olarak `Error` özelliğini de taşır; böylece
/// başka hatalarla aynı yerlerde (ör. `Box<dyn Error>` içinde) kullanılabilir.
impl std::error::Error for SecenekHatasi {}

/// Argümanlarda seçilen dil: `--dil en` (`--lang en`, `--dil=en`); yoksa ya da tanınmıyorsa
/// None (`main` o zaman ortam değişkenlerine bakar).
///
/// Argümanlar ayrıştırılmadan önce bakılır: ayrıştırma hataları da seçilen dilde yazılsın.
/// Tanınmayan bir `--dil` değerini ayrıştırıcı ayrıca hata olarak bildirir. Seçenek birden
/// çok kez yazıldıysa sonuncusu geçerlidir; `--`'dan sonrası dosya adıdır.
pub fn dil_bul(argumanlar: &[OsString]) -> Option<Lang> {
    let mut bulunan = None;
    let mut argumanlar = argumanlar.iter();
    while let Some(arguman) = argumanlar.next() {
        let Some(metin) = arguman.to_str() else {
            continue;
        };
        if metin == "--" {
            break;
        }
        let (ad, bitisik) = ad_ve_bitisik_deger(metin);
        if matches!(sadelestir(ad).as_str(), "--dil" | "--lang") {
            let deger = match bitisik {
                Some(deger) => Some(deger),
                None => argumanlar.next().and_then(|deger| deger.to_str()),
            };
            if let Some(dil) = deger.and_then(Lang::parse) {
                bulunan = Some(dil);
            }
        }
    }
    bulunan
}

/// Logun nasıl okunduğunu ve satırların nasıl kurulduğunu belirleyen seçenekler: raporun önerdiği
/// komut bunları yineler (`Cagri`). Seviye ve satır sınırı orada yeniden verilir; ötekiler çıktıyı,
/// karşılaştırmayı ya da hafızayı ilgilendirir. Maskeler burada değildir: onlarla komut yazılmaz.
const OKUMA_SECENEKLERI: [&str; 24] = [
    "--gizli-dosya",
    "--secrets-file",
    "-e",
    "--esik",
    "--threshold",
    "--konum",
    "--location",
    "-s",
    "--siralama",
    "--sort",
    "--baslangic",
    "--since",
    "--bitis",
    "--until",
    "--son",
    "--last",
    "--saat-dilimi",
    "--timezone",
    "--desen",
    "--pattern",
    "--zaman-bicimi",
    "--time-format",
    "--dil",
    "--lang",
];

/// Program adından sonraki argümanları okur.
///
/// Argümanlar `OsString`'dir: işletim sisteminin verdiği ham hali. Linux'ta bir dosya adı
/// geçerli UTF-8 olmayabilir; `String`'e çevirmeye zorlamak programı çökertirdi.
///
/// `cagri`: logu yeniden okuyacak bir komut için argümanların yazıldığı hali. Ayarlardan ayrıdır:
/// `--ilk` ile `--top` aynı ayardır ama aynı yazı değildir.
pub fn ayristir_kaydederek<I>(argumanlar: I, cagri: &mut Cagri) -> Result<Komut, SecenekHatasi>
where
    I: IntoIterator<Item = OsString>,
{
    let mut rapor = RaporAyarlari::default();
    let mut bicim = Bicim::Metin;
    let mut dosyalar: Vec<PathBuf> = Vec::new();
    // Desen zaman biçimine bağlıdır (Monolog'un dizgesinde `%datetime%`): ikisi de okununca
    // derlenir. Seçeneğin yazıldığı ad hata mesajı için saklanır.
    let mut desen: Option<(String, String)> = None;
    let mut zaman_bicimi: Option<TimeFormat> = None;
    let mut izle = false;
    let mut aralik: Option<Duration> = None;
    let mut arayuz = false;
    // `--ilk` yazıldı mı? Arayüz yalnızca o zaman sınırlar; rapor varsayılan olarak da
    let mut ilk_verildi = false;
    // `--hata-ver`in yazıldığı adı ve koşulları, her koşul yazıldığı haliyle: gerektirdiği
    // seçenek (`--karsilastir`) ondan sonra da yazılabileceği için sonda denetlenir
    let mut hata_ver: Option<(String, Vec<(String, Condition)>)> = None;
    // `--bicim`in yazıldığı hali: `--izle` ile çelişirse hata mesajında
    let mut bicim_yazimi: Option<String> = None;
    let mut maskeler: Vec<CustomMask> = Vec::new();
    let mut hafiza: Option<PathBuf> = None;
    let mut hafiza_salt_okunur = false;
    let mut gizli_dosyalar: Vec<PathBuf> = Vec::new();
    let mut islemler: Vec<(&'static str, Islem)> = Vec::new();
    let mut secenekler_bitti = false;
    let tumu: Vec<OsString> = argumanlar.into_iter().collect();
    let mut argumanlar = tumu.iter().cloned();

    while let Some(arguman) = argumanlar.next() {
        // Seçenekler "-" ile başlar. Tek başına "-" ve "--"dan sonraki her şey dosya adıdır.
        // Geçerli UTF-8 olmayan bir argüman seçenek olamaz, ama dosya adı olabilir.
        let secenek = match arguman.to_str() {
            Some("--") if !secenekler_bitti => {
                secenekler_bitti = true;
                continue;
            }
            Some(metin) if !secenekler_bitti && metin.starts_with('-') && metin != "-" => {
                metin.to_owned()
            }
            _ => {
                // Boş bir ad hiçbir dosyayı göstermez; okunamadı hatası adsız kalırdı
                if arguman.is_empty() {
                    return Err(SecenekHatasi::BosDosyaAdi);
                }
                cagri.dosya(&arguman);
                dosyalar.push(PathBuf::from(arguman));
                continue;
            }
        };

        let bas = tumu.len() - argumanlar.len() - 1;
        let (ad, bitisik) = ad_ve_bitisik_deger(&secenek);
        let sonuc = secenek_isle(
            &secenek,
            ad,
            bitisik,
            &mut argumanlar,
            &mut Durum {
                rapor: &mut rapor,
                bicim: &mut bicim,
                bicim_yazimi: &mut bicim_yazimi,
                desen: &mut desen,
                zaman_bicimi: &mut zaman_bicimi,
                izle: &mut izle,
                aralik: &mut aralik,
                arayuz: &mut arayuz,
                ilk_verildi: &mut ilk_verildi,
                hata_ver: &mut hata_ver,
                maskeler: &mut maskeler,
                hafiza: &mut hafiza,
                hafiza_salt_okunur: &mut hafiza_salt_okunur,
                gizli_dosyalar: &mut gizli_dosyalar,
                islemler: &mut islemler,
            },
        );
        match sonuc {
            Ok(Some(komut)) => return Ok(komut),
            // Seçenek ve ayrı yazıldıysa değeri
            Ok(None) if OKUMA_SECENEKLERI.contains(&sadelestir(ad).as_str()) => {
                let yol = ["--gizli-dosya", "--secrets-file"].contains(&sadelestir(ad).as_str());
                cagri.secenek(&tumu[bas..tumu.len() - argumanlar.len()], yol);
            }
            Ok(None) => {}
            // Tek tireyle yazılmış bir uzun seçenek (`-hepsi`) kısa seçenek ve değeri sayılıp
            // yanlış bir hata verirdi ("-h değer almaz"): uzun seçeneği önerilir
            Err(hata) => {
                let uzun = (!secenek.starts_with("--") && secenek.chars().count() > 2)
                    .then(|| oneri_bul(&format!("-{secenek}")))
                    .flatten();
                return Err(match uzun {
                    Some(oneri) => SecenekHatasi::BilinmeyenSecenek {
                        secenek,
                        oneri: Some(oneri),
                    },
                    None => hata,
                });
            }
        }
    }

    rapor.maskeler = maskeler.into();
    // `--son` aralığın başını kendisi belirler: başka bir sınırla çelişir
    if rapor.filtre.son.is_some() {
        if rapor.filtre.baslangic.is_some() {
            return Err(SecenekHatasi::Celisen("--son", "--baslangic"));
        }
        if rapor.filtre.bitis.is_some() {
            return Err(SecenekHatasi::Celisen("--son", "--bitis"));
        }
    }
    if rapor.guvenli {
        // Dosyaların ve sınıfların numaraları her raporda baştan verilir: iki raporun numaraları
        // karşılaştırılamaz. Arayüz ve izleme ise raporu paylaşılacak bir dosyaya yazmaz
        for (verildi, ad) in [
            (hafiza.is_some(), "--hafiza"),
            (izle, "--izle"),
            (arayuz, "--arayuz"),
        ] {
            if verildi {
                return Err(SecenekHatasi::Celisen("--guvenli", ad));
            }
        }
    }
    rapor.satir_bicimi = match &desen {
        Some((ad, deger)) => SatirBicimi::new(Some(deger), zaman_bicimi)
            .map_err(|hata| gecersiz(ad, deger, hata.to_string()))?,
        None => SatirBicimi::new(None, zaman_bicimi).expect("desensiz biçim her zaman derlenir"),
    };
    if arayuz {
        let engel = if bicim != Bicim::Metin {
            Some((
                bicim_yazimi.clone().unwrap_or_default(),
                [
                    "arayüz raporu ekranda gösterir; bu biçim için --arayuz olmadan çalıştırın",
                    "the interface shows the report on the screen; run without --tui for this format",
                ],
            ))
        } else if let Some((ad, _)) = &hata_ver {
            Some((
                ad.clone(),
                [
                    "arayüz koşulları denetlemez; çıkış kodu için --arayuz olmadan çalıştırın",
                    "the interface does not check conditions; run without --tui for an exit code",
                ],
            ))
        } else if let Some((ad, _)) = [
            ("--karsilastir", rapor.karsilastir.is_some()),
            ("--ani-artis", rapor.ani_artis.is_some()),
            ("--duzenli", rapor.duzenli),
            ("--kalite", rapor.kalite),
            ("--hafiza", hafiza.is_some()),
            ("--ayri-yaz", rapor.ayri_yaz.is_some()),
        ]
        .into_iter()
        .find(|&(_, verildi)| verildi)
        {
            Some((
                lang::option_name(ad).to_owned(),
                [
                    "arayüz bu bölümü göstermez; --arayuz olmadan çalıştırın",
                    "the interface does not show this section; run without --tui",
                ],
            ))
        } else {
            None
        };
        if let Some((secenek, neden)) = engel {
            return Err(SecenekHatasi::ArayuzleKullanilamaz { secenek, neden });
        }
        if !ilk_verildi {
            rapor.ilk = None;
        }
    }
    let izleme = if izle {
        // İzlenen log sürekli uzar: rapor her çizimde baştan yazılır, bu yalnızca metin
        // biçiminde okunabilir; karşılaştırmanın "sonra" yarısı da hiç bitmez
        if bicim != Bicim::Metin {
            return Err(SecenekHatasi::IzlemeyleKullanilamaz {
                secenek: bicim_yazimi.unwrap_or_default(),
                neden: [
                    "izleme yalnızca metin biçimindedir",
                    "watching is only in the text format",
                ],
            });
        }
        if let Some((ad, _)) = &hata_ver {
            return Err(SecenekHatasi::IzlemeyleKullanilamaz {
                secenek: ad.clone(),
                neden: [
                    "izleme bitmez; çıkış kodu için --izle olmadan çalıştırın",
                    "watching does not end; run without --watch for an exit code",
                ],
            });
        }
        if rapor.karsilastir.is_some() {
            return Err(SecenekHatasi::IzlemeyleKullanilamaz {
                secenek: lang::option_name("--karsilastir").to_owned(),
                neden: [
                    "izlenen log sürekli uzar; karşılaştırma için --izle olmadan çalıştırın",
                    "a watched log keeps growing; run without --watch to compare",
                ],
            });
        }
        if rapor.ayri_yaz.is_some() {
            return Err(SecenekHatasi::IzlemeyleKullanilamaz {
                secenek: lang::option_name("--ayri-yaz").to_owned(),
                neden: [
                    "liste rapor bitince tamamlanır, izleme ise bitmez; --izle olmadan çalıştırın",
                    "the list is complete when the report is done, and watching does not end; run without --watch",
                ],
            });
        }
        if hafiza.is_some() {
            return Err(SecenekHatasi::IzlemeyleKullanilamaz {
                secenek: lang::option_name("--hafiza").to_owned(),
                neden: [
                    "hafıza rapor bitince güncellenir, izleme ise bitmez; --izle olmadan çalıştırın",
                    "the memory is updated when the report is done, and watching does not end; run without --watch",
                ],
            });
        }
        Some(Izleme {
            aralik: aralik.unwrap_or(VARSAYILAN_ARALIK),
        })
    } else {
        if aralik.is_some() {
            return Err(SecenekHatasi::Gerektirir("--aralik", "--izle"));
        }
        None
    };
    if hafiza_salt_okunur && hafiza.is_none() {
        return Err(SecenekHatasi::Gerektirir(
            "--hafiza-salt-okunur",
            "--hafiza",
        ));
    }
    // Hafıza dosyası bütünüyle değiştirilir: aynı addaki liste kaybolurdu
    if let (Some(hafiza), Some(liste)) = (&hafiza, &rapor.ayri_yaz)
        && let (Ok(hafiza), Ok(liste)) = (path::absolute(hafiza), path::absolute(liste))
        && hafiza == liste
    {
        return Err(SecenekHatasi::AyniDosya("--ayri-yaz", "--hafiza"));
    }
    if let Some(&(secenek, _)) = islemler.first() {
        if hafiza.is_none() {
            return Err(SecenekHatasi::Gerektirir(secenek, "--hafiza"));
        }
        // İşaret kaydedilmeyecekse konmuş gibi görünmesin
        if hafiza_salt_okunur {
            return Err(SecenekHatasi::Celisen(secenek, "--hafiza-salt-okunur"));
        }
    }
    // `yeni` ve `artan` karşılaştırmanın, `ani-artis` ani artışların, `ilk-kez` hafızanın
    // satırlarıdır: o bölüm yoksa koşul hiç tutmaz, seçenek sessizce işe yaramazdı
    let hata_ver = match hata_ver {
        Some((ad, kosullar)) => {
            for (yazilis, kosul) in &kosullar {
                let verildi = match kosul.needs() {
                    Some("--karsilastir") => rapor.karsilastir.is_some(),
                    Some("--hafiza") => hafiza.is_some(),
                    Some(_) => rapor.ani_artis.is_some(),
                    None => true,
                };
                if !verildi {
                    let gereken = lang::option_name(kosul.needs().unwrap_or_default());
                    let beklenen = match lang::current() {
                        Lang::Tr => format!("{gereken} ile birlikte verilmeli"),
                        Lang::En => format!("needs {gereken}"),
                    };
                    return Err(gecersiz(&ad, yazilis, beklenen));
                }
            }
            kosullar.into_iter().map(|(_, kosul)| kosul).collect()
        }
        None => Vec::new(),
    };
    if dosyalar.is_empty() {
        return Err(SecenekHatasi::DosyaYok);
    }
    let ek_dosyalar = dosyalar.split_off(1);
    let dosya = dosyalar.remove(0);
    if arayuz && dosya.as_os_str() == "-" {
        return Err(SecenekHatasi::ArayuzStandartGirdi);
    }
    Ok(Komut::Ozet(Box::new(Secenekler {
        dosya,
        ek_dosyalar,
        rapor,
        bicim,
        izleme,
        arayuz,
        hata_ver,
        hafiza: hafiza.map(|dosya| HafizaSecenegi {
            dosya,
            salt_okunur: hafiza_salt_okunur,
            islemler: islemler.into_iter().map(|(_, islem)| islem).collect(),
        }),
        gizli_dosyalar,
    })))
}

/// Yalnızca ayarlar gerektiğinde.
#[cfg(test)]
pub fn ayristir<I>(argumanlar: I) -> Result<Komut, SecenekHatasi>
where
    I: IntoIterator<Item = OsString>,
{
    ayristir_kaydederek(argumanlar, &mut Cagri::default())
}

/// Ayrıştırılırken biriken seçenekler: `ayristir_kaydederek`in yerel değişkenleri.
struct Durum<'a> {
    rapor: &'a mut RaporAyarlari,
    bicim: &'a mut Bicim,
    /// `--bicim`in yazıldığı hali: `--izle` ile çelişirse hata mesajında
    bicim_yazimi: &'a mut Option<String>,
    desen: &'a mut Option<(String, String)>,
    zaman_bicimi: &'a mut Option<TimeFormat>,
    izle: &'a mut bool,
    aralik: &'a mut Option<Duration>,
    arayuz: &'a mut bool,
    /// `--ilk` yazıldı mı (`--hepsi` sınırı zaten kaldırır)
    ilk_verildi: &'a mut bool,
    hata_ver: &'a mut Option<(String, Vec<(String, Condition)>)>,
    maskeler: &'a mut Vec<CustomMask>,
    hafiza: &'a mut Option<PathBuf>,
    hafiza_salt_okunur: &'a mut bool,
    gizli_dosyalar: &'a mut Vec<PathBuf>,
    /// İşaretlemeler, Türkçe seçenek adlarıyla.
    islemler: &'a mut Vec<(&'static str, Islem)>,
}

/// Bir seçeneği işler: `ad` seçeneğin adı, `bitisik` bitişik yazılmış değeri, `secenek`
/// yazıldığı hali. Yardım ya da sürüm istendiyse o komut.
fn secenek_isle(
    secenek: &str,
    ad: &str,
    bitisik: Option<&str>,
    argumanlar: &mut impl Iterator<Item = OsString>,
    durum: &mut Durum<'_>,
) -> Result<Option<Komut>, SecenekHatasi> {
    match sadelestir(ad).as_str() {
        "-e" | "--esik" | "--threshold" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.drain.similarity_threshold = esik_ayristir(ad, &deger)?;
        }
        "--konum" | "--location" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.konum_turu = konum_ayristir(ad, &deger)?;
        }
        "--maskele" | "--mask" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            let kural = CustomMask::parse(&deger)
                .map_err(|hata| gecersiz(ad, &deger, maske_hatasi(&hata)))?;
            durum.maskeler.push(kural);
        }
        "--gizli-dosya" | "--secrets-file" => {
            let dosya = yol_al(ad, bitisik, argumanlar, [".env", ".env"])?;
            durum.gizli_dosyalar.push(dosya);
        }
        "--guvenli" | "--safe" => {
            deger_almaz(ad, bitisik)?;
            durum.rapor.guvenli = true;
        }
        "--ayri-yaz" | "--write-unshown" => {
            let ornek = ["ayri-gorunmeyen.txt", "unshown.txt"];
            durum.rapor.ayri_yaz = Some(yol_al(ad, bitisik, argumanlar, ornek)?);
        }
        "-n" | "--ilk" | "--top" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.ilk = Some(ilk_ayristir(ad, &deger)?);
            *durum.ilk_verildi = true;
        }
        "--hepsi" | "--all" => {
            deger_almaz(ad, bitisik)?;
            durum.rapor.ilk = None;
        }
        "-s" | "--siralama" | "--sort" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.siralama = siralama_ayristir(ad, &deger)?;
        }
        "-b" | "--bicim" | "--format" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            *durum.bicim = bicim_ayristir(ad, &deger)?;
            *durum.bicim_yazimi = Some(format!("{ad} {deger}"));
        }
        "-k" | "--karsilastir" | "--compare" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.karsilastir = Some(karsilastir_ayristir(ad, &deger)?);
        }
        "-a" | "--ani-artis" | "--spikes" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.ani_artis = Some(ani_artis_ayristir(ad, &deger)?);
        }
        "--duzenli" | "--periodic" => {
            deger_almaz(ad, bitisik)?;
            durum.rapor.duzenli = true;
        }
        "--kalite" | "--quality" => {
            deger_almaz(ad, bitisik)?;
            durum.rapor.kalite = true;
        }
        "--seviye" | "--level" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.filtre.seviye = Some(seviye_ayristir(ad, &deger)?);
        }
        "--baslangic" | "--since" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.filtre.baslangic = Some(sinir_ayristir(ad, &deger)?);
        }
        "--bitis" | "--until" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.filtre.bitis = Some(sinir_ayristir(ad, &deger)?);
        }
        "--son" | "--last" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.filtre.son = Some(son_ayristir(ad, &deger)?);
        }
        "--saat-dilimi" | "--timezone" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            durum.rapor.saat_dilimi = Some(saat_dilimi_ayristir(ad, &deger)?);
        }
        "--desen" | "--pattern" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            *durum.desen = Some((ad.to_owned(), deger));
        }
        "--zaman-bicimi" | "--time-format" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            *durum.zaman_bicimi = Some(
                TimeFormat::compile(&deger)
                    .map_err(|hata| gecersiz(ad, &deger, hata.to_string()))?,
            );
        }
        "--izle" | "--watch" => {
            deger_almaz(ad, bitisik)?;
            *durum.izle = true;
        }
        "--aralik" | "--interval" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            *durum.aralik = Some(aralik_ayristir(ad, &deger)?);
        }
        "--arayuz" | "--tui" => {
            deger_almaz(ad, bitisik)?;
            *durum.arayuz = true;
        }
        "--hata-ver" | "--fail-on" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            *durum.hata_ver = Some((ad.to_owned(), hata_ver_ayristir(ad, &deger)?));
        }
        "--hafiza" | "--memory" => {
            let ornek = ["veylog-hafiza.json", "veylog-memory.json"];
            *durum.hafiza = Some(yol_al(ad, bitisik, argumanlar, ornek)?);
        }
        "--hafiza-salt-okunur" | "--memory-read-only" => {
            deger_almaz(ad, bitisik)?;
            *durum.hafiza_salt_okunur = true;
        }
        "--biliniyor" | "--known" => {
            let islem = Islem::Isaretle(Karar::Biliniyor, grup_metni(ad, bitisik, argumanlar)?);
            durum.islemler.push(("--biliniyor", islem));
        }
        "--duzeltildi" | "--fixed" => {
            let islem = Islem::Isaretle(Karar::Duzeltildi, grup_metni(ad, bitisik, argumanlar)?);
            durum.islemler.push(("--duzeltildi", islem));
        }
        "--isareti-kaldir" | "--unmark" => {
            let islem = Islem::Kaldir(grup_metni(ad, bitisik, argumanlar)?);
            durum.islemler.push(("--isareti-kaldir", islem));
        }
        // Dil, ayrıştırmadan önce seçilir (`dil_bul`); burada yalnızca denetlenir
        "--dil" | "--lang" => {
            let deger = deger_al(ad, bitisik, argumanlar)?;
            dil_ayristir(ad, &deger)?;
        }
        "-h" | "--yardim" | "--help" => {
            deger_almaz(ad, bitisik)?;
            return Ok(Some(Komut::Yardim));
        }
        "-V" | "--surum" | "--version" => {
            deger_almaz(ad, bitisik)?;
            return Ok(Some(Komut::Surum));
        }
        _ => {
            let oneri = bicim_onerisi(ad)
                .or_else(|| oneri_bul(ad))
                .or_else(|| kisa_oneri(ad));
            return Err(SecenekHatasi::BilinmeyenSecenek {
                secenek: secenek.to_owned(),
                oneri,
            });
        }
    }
    Ok(None)
}

/// Kısa seçeneklerin adları.
const KISA_SECENEKLER: [&str; 8] = ["-e", "-n", "-s", "-b", "-k", "-a", "-h", "-V"];

/// Biçimin adı seçenek gibi yazıldıysa (`--html`) biçimi seçen seçenek: `--format html`.
fn bicim_onerisi(ad: &str) -> Option<&'static str> {
    Some(match ad {
        "--html" => lang::pick("--bicim html", "--format html"),
        "--json" => lang::pick("--bicim json", "--format json"),
        "--markdown" | "--md" => lang::pick("--bicim markdown", "--format markdown"),
        _ => return None,
    })
}

/// Bilinmeyen bir kısa seçeneğin büyük ya da küçük harfle yazılmış hali bir kısa seçenekse o:
/// `-v` → `-V`, `-N` → `-n`.
fn kisa_oneri(ad: &str) -> Option<&'static str> {
    let harf = ad.strip_prefix('-')?;
    if harf.chars().count() != 1 {
        return None;
    }
    KISA_SECENEKLER.into_iter().find(|kisa| {
        let kisa = &kisa[1..];
        kisa != harf && kisa.eq_ignore_ascii_case(harf)
    })
}

/// `--yardim` ile gösterilen metin, seçili dilde. Varsayılan değerler ayarların kendisinden
/// okunur; böylece yardım metni programla çelişemez.
pub fn yardim_metni() -> String {
    let varsayilan = RaporAyarlari::default();
    let siralamalar: String = Siralama::HEPSI
        .iter()
        .map(|siralama| {
            format!(
                "{:28}{:<10}{}\n",
                "",
                siralama.gosterilen_ad(),
                siralama.aciklama()
            )
        })
        .collect();
    let bicimler: String = Bicim::HEPSI
        .iter()
        .map(|bicim| {
            format!(
                "{:28}{:<10}{}\n",
                "",
                bicim.gosterilen_ad(),
                bicim.aciklama()
            )
        })
        .collect();
    let konum_turleri: String = KonumTuru::HEPSI
        .iter()
        .map(|tur| format!("{:28}{:<8}{}\n", "", tur.gosterilen_ad(), tur.aciklama()))
        .collect();
    let surum = env!("CARGO_PKG_VERSION");
    let kullanim = kullanim();
    let en_kisa_aralik = aralik_yaz(EN_KISA_ARALIK);
    let en_uzun_aralik = aralik_yaz(EN_UZUN_ARALIK);
    let aralik = aralik_yaz(Izleme::default().aralik);
    let esik = ondalik(varsayilan.drain.similarity_threshold);
    let konum = varsayilan.konum_turu.gosterilen_ad();
    let siralama = varsayilan.siralama.gosterilen_ad();
    let bicim = Bicim::Metin.gosterilen_ad();
    let seviye = EN_DUSUK_SEVIYE.ad();
    let seviyeler = seviye_adlari().join(", ");
    let kosullar = Condition::OTHERS
        .iter()
        .map(|kosul| kosul.shown_name())
        .collect::<Vec<_>>()
        .join(", ");
    let cikis = gate::EXIT_CODE;
    let [lang_degiskeni, dil_degiskeni] = DIL_DEGISKENLERI;
    if lang::current() == Lang::En {
        return format!(
            "\
veylog {surum}: summarizes Laravel log files.
Turkish: veylog --lang tr --help (or {lang_degiskeni}=tr)

{kullanim}

Options:
  -e, --threshold <num>   Drain similarity threshold, between 0 and 1. The higher it is, the
                          less patterns merge. [default: {esik}]
      --location <kind>   What identifies where an error happened. [default: {konum}]
{konum_turleri}  -n, --top <num>         Number of rows in the table. [default: {VARSAYILAN_ILK}]
      --all               Show the whole table.
  -s, --sort <key>        Order of the table. [default: {siralama}]
{siralamalar}  -b, --format <name>     Output format. [default: {bicim}]
{bicimler}  -k, --compare <time>    Split the log at this moment and compare the two halves: new,
                          gone, increased and decreased patterns. Time: 15:00, 15:00:30,
                          2026-10-24 or \"2026-10-24 15:00\". A time alone means the
                          log's last day. Or release: the latest change of release that
                          the stack traces show (releases/41/ → releases/42/).
  -a, --spikes <minutes>  Split the log into slices of this length; find the moments when a
                          pattern's {seviye} and above records jump above their usual
                          level. Slices of 1 to {EN_UZUN_DILIM} minutes; with 1, every
                          minute is counted separately.
      --periodic          Find the errors that repeat on a schedule, as those of a scheduled
                          job do: patterns whose {seviye} and above records come at the
                          same times (every hour, :07; every day, 03:02; every 5 minutes)
                          or at a fixed interval. Needs at least 3 repeats.
      --quality           Show what the log does not say, and so what the report cannot:
                          errors without an exception, a place or a user, too few records
                          to measure the traffic, and how many errors not seen so far the
                          next log of this length may bring.
      --timezone <zone>   Show times in this time zone: +03:00, -05:30, Z (UTC). Records
                          with a time zone are converted to it, records without one are
                          counted in it. Default: the zone of the first record that has one.
      --mask <NAME=REGEX> Also replace what this regular expression matches with <NAME>, so
                          that messages differing only there form one pattern; e.g.
                          ORDER=SP-[0-9]+. With a group only the group is replaced:
                          REF=ref=(\\w+). Can be repeated. Runs after URLs, paths, emails,
                          IPs, UUIDs and times are masked, and before numbers are.
      --secrets-file <file>
                          Hide the passwords, keys and tokens of this .env file wherever
                          they are in the log, also if they are encoded as in a URL or in
                          JSON. Values shorter than 8 characters and ordinary words are
                          not taken; the names of their settings are written to standard
                          error, never a value. Can be repeated. veylog does not look for
                          a .env by itself.
      --safe              A report to share: only the words on the program's own list are
                          written from the log, everything else becomes <*>; files and
                          the application's classes are numbered. Cannot be used with
                          --memory, --watch or --tui.
      --write-unshown <file>
                          Also write the masked messages of the ERROR and above records that
                          have no row of their own in the report to this file: one message a
                          line, with its level, count, first and last time. The file must
                          not exist yet. Cannot be used with --watch or --tui.

Log format (default: Laravel's; without a Laravel record, nginx's, Apache's, PHP's, syslog,
JSON and key=value lines with a time and a message, and text lines with a time and a level,
such as those of Java and Python. Monolog's JSON lines are always read):
      --pattern <pattern> Format of a line that starts a record: a Monolog format string
                          (\"[%datetime%] %level_name%: %message% %context%\") or a regular
                          expression with named groups: (?P<time>...) and (?P<message>...)
                          are required, (?P<level>...) and (?P<context>...) optional. Other
                          lines continue the previous record.
      --time-format <format>
                          Format of the time, as a PHP date() string (Monolog's dateFormat):
                          \"d.m.Y H:i:s\", \"d/M/Y:H:i:s O\", \"U\". Default:
                          2026-10-24 14:03:11 or ISO 8601 (2026-10-24T14:03:11+03:00).

Filters (the report uses only matching records; line and record counts are the file's):
      --level <level>     This level and above:
                          {seviyeler}.
      --since <time>      Records from this moment (inclusive).
      --until <time>      Records before this moment (exclusive). Times are written as for
                          --compare; a time alone means the log's last day.
      --last <duration>   The end of the log: from this long before the newest record.
                          Duration: 30m, 2h, 1d, 1h30m (s, m, h, d).

Exit code for CI (the report is written as usual):
      --fail-on <cond>    Exit with code {cikis} if any of these comma-separated conditions
                          holds: a level ({seviye}: any record at that level or above),
                          or {kosullar} (these
                          need --compare, --spikes or --memory). The conditions that held
                          are written to standard error.

Memory (errors seen in earlier reports; a file you keep between runs):
      --memory <file>     Compare the report with the errors saved in this file, list the
                          groups seen for the first time, then add this report to the file.
                          The first run creates it. The file holds patterns, exception
                          classes and places, levels and times; no sample messages.
      --memory-read-only  Compare with the file but do not change it. The file must exist.
      --known <text>      Mark the group that has this text in its pattern or location as
                          known: later reports show it at the end of the table. Can be
                          repeated.
      --fixed <text>      Mark the group as fixed: it goes to the end too, and is listed
                          as come back if it is seen after what is now the end of the log.
                          Can be repeated.
      --unmark <text>     Remove the mark of the group. Can be repeated.

Live watching (text format only; cannot be used with --compare, --memory or --fail-on):
      --watch             Read the log to its end, write the report, then keep reading new
                          records and redraw the report as they arrive. Time filters
                          (--last 1h) are applied at each redraw relative to the newest
                          record so far: a sliding window. A rotated log is read from the
                          start. On standard input the last report is written when the
                          input ends (tail -f laravel.log | veylog --watch -).
      --interval <dur>    Check the input this often; redraw at most this often. Duration
                          as for --last, ms also works (500ms); between {en_kisa_aralik} and
                          {en_uzun_aralik}.
                          [default: {aralik}]

Interactive interface (needs a terminal; text format only; cannot be used with -, --fail-on,
--compare, --spikes, --periodic, --quality or --memory):
      --tui               Read the log once and browse its patterns with the keyboard:
                          search patterns, exceptions, files and functions, change the
                          order, open the details of an error. Shows every pattern unless
                          --top is given. Keys: arrows or j k, / search, s sort, Enter
                          details, ? help, q quit. With --watch the screen follows a
                          regular file; Space pauses the screen, not the reading.

      --lang <language>   Language of the interface: en, tr. The {lang_degiskeni} (or {dil_degiskeni})
                          environment variable also sets it. [default: en]
  -h, --help              Show this help.
  -V, --version           Show the version.

Several files make one report: veylog laravel-2026-10-23.log laravel-2026-10-24.log. File
names can have * and ? in them (\"laravel-*.log\"). The files are read in the order of their
first records, whatever order they are written in; --watch follows one file.

With - instead of a file the log is read from standard input. Options can come before or
after the file name. A value follows a space or \"=\" (--threshold 0.8, --threshold=0.8);
short options also take it attached (-n20); the decimal separator can be a dot or a comma.
Every option also has a Turkish name (--esik, --ilk, --bicim, --izle...). --top applies to
every format and section; for all rows in JSON use --all. --sort orders the pattern table
and the comparison; spikes are ordered by score. Times of --compare, --since and --until are
in the report's time zone. JSON output is the same in every language.

Exit codes: 0 success, 1 the log or the memory could not be read or the output or the memory
could not be written, 2 usage error (including a comparison point outside the log and an
empty filter range), {cikis} a --fail-on condition held.

Examples:
  veylog storage/logs/laravel.log
  veylog --threshold 0.8 --top 20 storage/logs/laravel.log
  veylog --sort newest --all storage/logs/laravel.log
  veylog --format json --all storage/logs/laravel.log | jq '.patterns.rows[0]'
  veylog --format markdown storage/logs/laravel.log > report.md
  veylog --format html --all --compare 15:00 storage/logs/laravel.log > report.html
  veylog --compare 15:00 storage/logs/laravel.log
  veylog --compare 15:00 --fail-on new,increased storage/logs/laravel.log
  veylog --compare release storage/logs/laravel.log
  veylog --spikes 1 storage/logs/laravel.log
  veylog --periodic storage/logs/laravel.log
  veylog --quality storage/logs/laravel.log
  veylog --memory veylog-memory.json --fail-on first-seen storage/logs/laravel.log
  veylog --level error --last 2h storage/logs/laravel.log
  veylog --timezone +03:00 storage/logs/laravel.log
  veylog --pattern '%datetime% [%level_name%] %message% %context%' storage/logs/app.log
  veylog --time-format 'd.m.Y H:i:s' storage/logs/laravel.log
  veylog --location line storage/logs/laravel.log
  veylog --watch --last 1h storage/logs/laravel.log
  veylog --tui --level error --sort count storage/logs/laravel.log
  veylog --tui --watch --last 1h storage/logs/laravel.log
  veylog storage/logs/laravel-2026-10-24.log.gz
"
        );
    }
    format!(
        "\
veylog {surum}: Laravel log dosyalarını özetler.
English: veylog --lang en --help (or {lang_degiskeni}=en)

{kullanim}

Seçenekler:
  -e, --esik <sayı>       Drain benzerlik eşiği, 0 ile 1 arası. Büyüdükçe kalıplar daha az
                          birleşir. [varsayılan: {esik}]
      --konum <tür>       Bir hatanın yeri neyle belirlensin. [varsayılan: {konum}]
{konum_turleri}  -n, --ilk <sayı>        Tabloda gösterilecek satır sayısı. [varsayılan: {VARSAYILAN_ILK}]
      --hepsi             Tablonun tamamını göster.
  -s, --siralama <ölçüt>  Tablonun sırası. [varsayılan: {siralama}]
{siralamalar}  -b, --bicim <ad>        Çıktının biçimi. [varsayılan: {bicim}]
{bicimler}  -k, --karsilastir <zaman>
                          Logu bu anda ikiye böl ve iki yarıyı karşılaştır: yeni çıkan,
                          kaybolan, artan ve azalan kalıplar. Zaman: 15:00, 15:00:30,
                          2026-10-24 ya da \"2026-10-24 15:00\". Yalnızca saat verilirse
                          logun son günü. Ya da surum: yığın izlerinde görülen son sürüm
                          değişikliği (releases/41/ → releases/42/).
  -a, --ani-artis <dakika>
                          Logu bu uzunlukta dilimlere böl; her kalıbın
                          {seviye} ve üstündeki kayıtlarının olağan seviyesinden sıçradığı
                          anları bul. Dilim 1 ile {EN_UZUN_DILIM} dakika arası; 1 verilirse her
                          dakika ayrı sayılır.
      --duzenli           Zamanlanmış bir işinkiler gibi düzenli tekrarlayan hataları bul:
                          {seviye} ve üstündeki kayıtları aynı saatlerde (her saat, :07;
                          her gün, 03:02; 5 dakikada bir) ya da sabit aralıkla gelen
                          kalıplar. En az 3 tekrar gerekir.
      --kalite            Logda ne yazmadığını, raporun bu yüzden neyi gösteremediğini yaz:
                          istisnası, yeri ya da kullanıcısı olmayan hatalar, trafiği ölçmeye
                          yetmeyen kayıtlar; aynı uzunlukta bir log daha, hiç görülmemiş
                          hatalardan kaç olay getirir?
      --saat-dilimi <dilim>
                          Zamanları bu saat diliminde göster: +03:00, -05:30, Z (UTC).
                          Saat dilimi yazılı kayıtlar bu dilime çevrilir, yazılmamışlar bu
                          dilimde sayılır. Verilmezse logda saat dilimi yazılı ilk kaydınki.
      --maskele <AD=DESEN>
                          Bu düzenli ifadeye uyan parçalar da <AD> olsun: yalnızca orada
                          ayrılan mesajlar tek kalıp olur; ör. SIPARIS=SP-[0-9]+. Desende
                          grup varsa yalnızca grup değişir: REF=ref=(\\w+). Yinelenebilir.
                          URL, yol, e-posta, IP, UUID ve zamanlar maskelendikten sonra,
                          sayılardan önce uygulanır.
      --gizli-dosya <dosya>
                          Bu .env dosyasındaki parolaları, anahtarları ve jetonları logda
                          geçtikleri her yerde gizle; URL'deki ya da JSON'daki gibi
                          kodlanmış olsalar da. 8 karakterden kısa değerler ve sıradan
                          kelimeler alınmaz; standart hataya ayarlarının adı yazılır,
                          hiçbir değer yazılmaz. Yinelenebilir. veylog kendiliğinden bir
                          .env aramaz.
      --guvenli           Paylaşılabilir rapor: logdan yalnızca programın listesindeki
                          kelimeler yazılır, öteki her şey <*> olur; dosyalar ve
                          uygulamanın sınıfları numarayla yazılır. --hafiza, --izle ve
                          --arayuz ile kullanılamaz.
      --ayri-yaz <dosya>  Raporda kendi satırı olmayan, ERROR ve üstündeki kayıtların
                          maskeli mesajlarını bu dosyaya da yaz: her satırda bir mesaj,
                          seviyesi, sayısı, ilk ve son zamanıyla. Dosya daha var olmamalı.
                          --izle ve --arayuz ile kullanılamaz.

Log biçimi (verilmezse Laravel'inki; Laravel kaydı yoksa nginx, Apache, PHP, syslog,
zamanı ve mesajı olan JSON ve anahtar=değer satırları, zamanı ve seviyesi olan metin
satırları: Java, Python gibi. Monolog'un JSON satırları her zaman okunur):
      --desen <desen>     Bir kaydı başlatan satırın biçimi: Monolog'un biçim dizgesi
                          (\"[%datetime%] %level_name%: %message% %context%\") ya da
                          adlandırılmış gruplu bir düzenli ifade: (?P<zaman>...) ve
                          (?P<mesaj>...) gerekli, (?P<seviye>...) ve (?P<baglam>...) isteğe
                          bağlı. Uymayan satırlar bir önceki kaydın devamıdır.
      --zaman-bicimi <biçim>
                          Zamanın biçimi, PHP'nin date() dizgesiyle (Monolog'un
                          dateFormat'ı): \"d.m.Y H:i:s\", \"d/M/Y:H:i:s O\", \"U\". Verilmezse
                          2026-10-24 14:03:11 ya da ISO 8601 (2026-10-24T14:03:11+03:00).

Filtreler (raporu yalnızca uyan kayıtlarla çıkarır; satır ve kayıt sayıları dosyanındır):
      --seviye <seviye>   Bu seviye ve üstündekiler:
                          {seviyeler}.
      --baslangic <zaman> Bu andan (dahil) sonraki kayıtlar.
      --bitis <zaman>     Bu andan (hariç) önceki kayıtlar. Zamanlar --karsilastir gibi
                          yazılır; yalnızca saat verilirse logun son günü.
      --son <süre>        Logun son kısmı: en yeni kayıttan bu kadar öncesinden bu yana.
                          Süre: 30dk, 2sa, 1g, 1sa30dk (sn, dk, sa, g).

CI için çıkış kodu (rapor her zamanki gibi yazılır):
      --hata-ver <koşul>  Virgülle ayrılmış bu koşullardan biri tutarsa {cikis} koduyla çık:
                          bir seviye ({seviye}: o seviyede ya da üstünde bir kayıt),
                          {kosullar} (bunlar için
                          --karsilastir, --ani-artis ya da --hafiza gerekir). Tutan koşullar
                          standart hataya yazılır.

Hafıza (önceki raporlarda görülen hatalar; çalıştırmalar arasında sakladığınız bir dosya):
      --hafiza <dosya>    Raporu bu dosyadaki hatalarla karşılaştır, ilk kez görülen
                          grupları listele, sonra bu raporu dosyaya ekle. İlk çalıştırma
                          dosyayı oluşturur. Dosyada kalıplar, istisna sınıfları ve yerleri,
                          seviyeler ve zamanlar durur; örnek mesaj yoktur.
      --hafiza-salt-okunur
                          Dosyayla karşılaştır ama dosyayı değiştirme. Dosya var olmalı.
      --biliniyor <metin>
                          Kalıbında ya da yerinde bu metin geçen grubu bilinen diye
                          işaretle: sonraki raporlarda tablonun sonunda durur.
                          Yinelenebilir.
      --duzeltildi <metin>
                          Grubu düzeltildi diye işaretle: o da sona alınır; logun bugünkü
                          sonundan sonra yine görülürse geri gelenler listesine girer.
                          Yinelenebilir.
      --isareti-kaldir <metin>
                          Grubun işaretini kaldır. Yinelenebilir.

Canlı izleme (yalnızca metin biçiminde; --karsilastir, --hafiza ve --hata-ver ile
kullanılamaz):
      --izle              Logu sonuna kadar oku, raporu yaz, sonra eklenen kayıtları
                          okumaya devam et; yeni kayıt geldikçe raporu yeniden çiz. Zaman
                          filtreleri (--son 1sa) her çizimde o ana kadarki en yeni kayda
                          göre uygulanır: kayan pencere. Döndürülen log baştan okunur.
                          Standart girdide girdi bitince son rapor yazılır ve çıkılır
                          (tail -f laravel.log | veylog --izle -).
      --aralik <süre>     Girdiye bu sıklıkla bak; raporu en sık bu kadarda bir çiz. Süre
                          --son gibi, ms de olur (500ms); {en_kisa_aralik} ile {en_uzun_aralik}
                          arası.
                          [varsayılan: {aralik}]

Etkileşimli arayüz (terminal gerektirir; yalnızca metin biçiminde; -, --hata-ver,
--karsilastir, --ani-artis, --duzenli, --kalite ve --hafiza ile kullanılamaz):
      --arayuz            Logu bir kez oku, kalıplarında klavyeyle gezin: kalıp, istisna,
                          dosya ve fonksiyonda ara, sırayı değiştir, bir hatanın ayrıntısını
                          aç. --ilk verilmezse bütün kalıplar gösterilir. İngilizce adı
                          --tui. Tuşlar: oklar ya da j k, / ara, s sırala, Enter ayrıntı,
                          ? yardım, q çık. --izle ile ekran normal bir dosyayı izler;
                          boşluk tuşu ekranı duraklatır, okuma sürer.

      --dil <dil>         Arayüzün dili: en, tr. {lang_degiskeni} (ya da {dil_degiskeni}) ortam
                          değişkeniyle de seçilir. [varsayılan: en]
  -h, --yardim            Bu yardımı göster.
  -V, --surum             Sürümü göster.

Birden çok dosya tek rapor olur: veylog laravel-2026-10-23.log laravel-2026-10-24.log. Dosya
adında * ve ? kullanılabilir (\"laravel-*.log\"). Dosyalar yazıldıkları sırayla değil, ilk
kayıtlarının zamanına göre okunur; --izle tek dosya izler.

Dosya yerine - verilirse log standart girdiden okunur. Seçenekler dosya adından önce ya da
sonra yazılabilir. Değer boşlukla ya da \"=\" ile verilir (--esik 0,8 ya da --esik=0,8), kısa
seçeneklerde bitişik de yazılabilir (-n20); ondalık ayracı virgül de olabilir, nokta da.
Türkçe karakterli yazımlar da geçerlidir (--eşik, --sıralama önem, --biçim, --karşılaştır,
--ani-artış, --zaman-biçimi, --konum satır); her seçeneğin İngilizce adı da (--threshold,
--top, --format, --watch...). --ilk her biçimde ve her bölümde geçerlidir; JSON'da bütün
satırlar için --hepsi. --siralama kalıp tablosunun ve karşılaştırmanın sırasını belirler;
ani artışlar puanı en yüksek olan başta olacak şekilde dizilir. --karsilastir, --baslangic
ve --bitis zamanları raporun saat dilimindedir. JSON çıktısı her dilde aynıdır.

Çıkış kodları: 0 başarılı, 1 log ya da hafıza okunamadı, çıktı ya da hafıza yazılamadı,
2 kullanım hatası (karşılaştırma noktasının logun dışında kalması ve boş bir filtre aralığı
da), {cikis} bir --hata-ver koşulu tuttu.

Örnekler:
  veylog --dil tr storage/logs/laravel.log
  veylog --esik 0,8 --ilk 20 storage/logs/laravel.log
  veylog --siralama yeni --hepsi storage/logs/laravel.log
  veylog --bicim json --hepsi storage/logs/laravel.log | jq '.patterns.rows[0]'
  veylog --bicim markdown storage/logs/laravel.log > rapor.md
  veylog --bicim html --hepsi --karsilastir 15:00 storage/logs/laravel.log > rapor.html
  veylog --karsilastir 15:00 storage/logs/laravel.log
  veylog --karsilastir 15:00 --hata-ver yeni,artan storage/logs/laravel.log
  veylog --karsilastir surum storage/logs/laravel.log
  veylog --ani-artis 1 storage/logs/laravel.log
  veylog --duzenli storage/logs/laravel.log
  veylog --kalite storage/logs/laravel.log
  veylog --hafiza veylog-hafiza.json --hata-ver ilk-kez storage/logs/laravel.log
  veylog --seviye error --son 2sa storage/logs/laravel.log
  veylog --saat-dilimi +03:00 storage/logs/laravel.log
  veylog --desen '%datetime% [%level_name%] %message% %context%' storage/logs/app.log
  veylog --zaman-bicimi 'd.m.Y H:i:s' storage/logs/laravel.log
  veylog --konum satir storage/logs/laravel.log
  veylog --izle --son 1sa storage/logs/laravel.log
  veylog --arayuz --seviye error --siralama adet storage/logs/laravel.log
  veylog --arayuz --izle --son 1sa storage/logs/laravel.log
  veylog storage/logs/laravel-2026-10-24.log.gz
"
    )
}

/// Seçeneği adına ve bitişik yazılmış değerine ayırır:
/// `--esik=0,8` → (`--esik`, `0,8`), `-n20` ve `-n=20` → (`-n`, `20`), `--hepsi` →
/// (`--hepsi`, yok)
fn ad_ve_bitisik_deger(secenek: &str) -> (&str, Option<&str>) {
    if secenek.starts_with("--") {
        match secenek.split_once('=') {
            Some((ad, deger)) => (ad, Some(deger)),
            None => (secenek, None),
        }
    } else {
        // Kısa seçenek: "-" ve bir harf. Üçüncü karakterden sonrası değerdir; uzun
        // seçeneklerdeki gibi "=" ile de yazılabilir (`-n=20`). Harf sınırı `char_indices` ile
        // bulunur; Türkçe harfler UTF-8'de birden fazla bayttır.
        match secenek.char_indices().nth(2) {
            Some((konum, _)) => {
                let deger = &secenek[konum..];
                (
                    &secenek[..konum],
                    Some(deger.strip_prefix('=').unwrap_or(deger)),
                )
            }
            None => (secenek, None),
        }
    }
}

/// Seçeneğin değerini alır: bitişik yazıldıysa ondan, yoksa bir sonraki argümandan.
fn deger_al(
    ad: &str,
    bitisik: Option<&str>,
    argumanlar: &mut impl Iterator<Item = OsString>,
) -> Result<String, SecenekHatasi> {
    if let Some(deger) = bitisik {
        return Ok(deger.to_owned());
    }
    match argumanlar.next() {
        // Geçerli UTF-8 olmayan baytlar � olur; böyle bir değer zaten ayrıştırılamaz
        Some(deger) => Ok(deger.to_string_lossy().into_owned()),
        None => Err(SecenekHatasi::DegerEksik(ad.to_owned())),
    }
}

/// Geçersiz bir `--maskele` kuralında neyin beklendiği.
fn maske_hatasi(hata: &MaskError) -> String {
    let sinir = CustomMask::NAME_LIMIT;
    match (hata, lang::current()) {
        (MaskError::Form, Lang::Tr) => "AD=DESEN olmalı (ör. SIPARIS=SP-[0-9]+)".to_owned(),
        (MaskError::Form, Lang::En) => "must be NAME=REGEX (e.g. ORDER=SP-[0-9]+)".to_owned(),
        (MaskError::Name, Lang::Tr) => format!(
            "adı en fazla {sinir} karakter olmalı, bir harfle başlamalı; a-z, 0-9 ve _ kullanılabilir (ör. SIPARIS=SP-[0-9]+)"
        ),
        (MaskError::Name, Lang::En) => format!(
            "the name must be at most {sinir} characters, start with a letter and have only a-z, 0-9 and _ (e.g. ORDER=SP-[0-9]+)"
        ),
        (MaskError::Pattern(neden), Lang::Tr) => format!("desen geçersiz: {neden}"),
        (MaskError::Pattern(neden), Lang::En) => {
            format!("the regular expression is not valid: {neden}")
        }
        (MaskError::Empty, Lang::Tr) => "desen boş metne uymamalı, her yere uyardı".to_owned(),
        (MaskError::Empty, Lang::En) => {
            "the regular expression must not match an empty text, it would match everywhere"
                .to_owned()
        }
    }
}

/// Değeri bir grubu anlatan metin olan seçenek. Boş metin her grupta geçerdi.
fn grup_metni(
    ad: &str,
    bitisik: Option<&str>,
    argumanlar: &mut impl Iterator<Item = OsString>,
) -> Result<String, SecenekHatasi> {
    let deger = deger_al(ad, bitisik, argumanlar)?;
    if deger.trim().trim_end_matches('…').is_empty() {
        let beklenen = lang::pick(
            "grubun mesajından ya da yerinden bir parça olmalı",
            "must be a part of the message or the location of the group",
        );
        return Err(gecersiz(ad, &deger, beklenen));
    }
    Ok(deger)
}

/// Değeri bir dosya yolu olan seçenek: `deger_al` gibi, ama geçerli UTF-8 olmayan bir ad da
/// olduğu gibi alınır (Linux'ta dosya adları herhangi bir bayt dizisi olabilir). Boş ad ve
/// standart girdiyi gösteren `-` bir dosya değildir.
fn yol_al(
    ad: &str,
    bitisik: Option<&str>,
    argumanlar: &mut impl Iterator<Item = OsString>,
    [ornek_tr, ornek_en]: [&str; 2],
) -> Result<PathBuf, SecenekHatasi> {
    let deger = match bitisik {
        Some(deger) => OsString::from(deger),
        None => argumanlar
            .next()
            .ok_or_else(|| SecenekHatasi::DegerEksik(ad.to_owned()))?,
    };
    if deger.is_empty() || deger == "-" {
        let beklenen = match lang::current() {
            Lang::Tr => format!("bir dosya yolu olmalı (ör. {ornek_tr})"),
            Lang::En => format!("must be a file path (e.g. {ornek_en})"),
        };
        return Err(gecersiz(ad, &deger.to_string_lossy(), beklenen));
    }
    Ok(deger.into())
}

/// Değer almayan bir seçeneğe (`--hepsi=evet`, `-hV`) değer verilmişse hata.
fn deger_almaz(ad: &str, bitisik: Option<&str>) -> Result<(), SecenekHatasi> {
    match bitisik {
        Some(_) => Err(SecenekHatasi::DegerAlmaz(ad.to_owned())),
        None => Ok(()),
    }
}

/// "şunlardan biri olmalı: a, b, c" ya da "must be one of: a, b, c"
fn biri_olmali(adlar: &[&str]) -> String {
    let adlar = adlar.join(", ");
    match lang::current() {
        Lang::Tr => format!("şunlardan biri olmalı: {adlar}"),
        Lang::En => format!("must be one of: {adlar}"),
    }
}

/// `--esik`: 0 ile 1 arasında bir sayı. Türkçedeki gibi virgülle de yazılabilir.
fn esik_ayristir(ad: &str, deger: &str) -> Result<f64, SecenekHatasi> {
    match deger.replace(',', ".").parse::<f64>() {
        // "NaN" ve "inf" de f64 olarak ayrıştırılır. NaN hiçbir sayıyla karşılaştırılamadığı
        // için aralık denetimi ikisini de reddeder. "-0" aralıktadır (−0 = 0) ama raporda
        // "-0" diye yazılırdı: `abs` işaretini atar.
        Ok(esik) if (0.0..=1.0).contains(&esik) => Ok(esik.abs()),
        _ => Err(gecersiz(
            ad,
            deger,
            lang::pick(
                "0 ile 1 arasında bir sayı olmalı (ör. 0,7)",
                "must be a number between 0 and 1 (e.g. 0.7)",
            ),
        )),
    }
}

/// `--ilk`: en az 1 olan bir tam sayı.
fn ilk_ayristir(ad: &str, deger: &str) -> Result<usize, SecenekHatasi> {
    match deger.parse::<usize>() {
        Ok(sayi) if sayi >= 1 => Ok(sayi),
        _ => Err(gecersiz(
            ad,
            deger,
            lang::pick(
                "1 ya da daha büyük bir tam sayı olmalı (tablonun tamamı için --hepsi)",
                "must be a whole number of at least 1 (for the whole table: --all)",
            ),
        )),
    }
}

/// `--siralama`: sıralamalardan birinin adı.
fn siralama_ayristir(ad: &str, deger: &str) -> Result<Siralama, SecenekHatasi> {
    Siralama::ayristir(&deger_sadelestir(deger)).ok_or_else(|| {
        let adlar: Vec<&str> = Siralama::HEPSI
            .iter()
            .map(|siralama| siralama.gosterilen_ad())
            .collect();
        gecersiz(ad, deger, biri_olmali(&adlar))
    })
}

/// `--konum`: konum türlerinden birinin adı.
fn konum_ayristir(ad: &str, deger: &str) -> Result<KonumTuru, SecenekHatasi> {
    KonumTuru::ayristir(&deger_sadelestir(deger)).ok_or_else(|| {
        let adlar: Vec<&str> = KonumTuru::HEPSI
            .iter()
            .map(|tur| tur.gosterilen_ad())
            .collect();
        gecersiz(ad, deger, biri_olmali(&adlar))
    })
}

/// `--bicim`: biçimlerden birinin adı.
fn bicim_ayristir(ad: &str, deger: &str) -> Result<Bicim, SecenekHatasi> {
    Bicim::ayristir(&deger_sadelestir(deger)).ok_or_else(|| {
        let adlar: Vec<&str> = Bicim::HEPSI
            .iter()
            .map(|bicim| bicim.gosterilen_ad())
            .collect();
        gecersiz(ad, deger, biri_olmali(&adlar))
    })
}

/// `--dil`: dillerden birinin adı.
fn dil_ayristir(ad: &str, deger: &str) -> Result<Lang, SecenekHatasi> {
    Lang::parse(deger).ok_or_else(|| {
        let adlar: Vec<&str> = Lang::ALL.iter().map(|dil| dil.code()).collect();
        gecersiz(ad, deger, biri_olmali(&adlar))
    })
}

/// `--karsilastir`: bir zaman ya da `surum`. Zamanın logun aralığına uyup uymadığı dosya okununca
/// denetlenir, sürümler de o zaman aranır.
fn karsilastir_ayristir(ad: &str, deger: &str) -> Result<Nokta, SecenekHatasi> {
    if ["surum", "release"].contains(&&*deger_sadelestir(deger)) {
        return Ok(Nokta::Surum(None));
    }
    TimePoint::parse(deger).map(Nokta::An).ok_or_else(|| {
        // Biçimi doğru ama takvimde olmayan bir tarih de (2026-02-29) buraya düşer
        gecersiz(
            ad,
            deger,
            lang::pick(
                "geçerli bir tarih, saat ya da surum olmalı (ör. 15:00, 15:00:30, 2026-10-24, \"2026-10-24 15:00\")",
                "must be a valid date or time, or release (e.g. 15:00, 15:00:30, 2026-10-24, \"2026-10-24 15:00\")",
            ),
        )
    })
}

/// Seviyelerin komut satırındaki adları, önem sırasıyla: debug, info, ...
fn seviye_adlari() -> Vec<String> {
    Seviye::HEPSI
        .iter()
        .map(|seviye| seviye.ad().to_lowercase())
        .collect()
}

/// `--seviye`: bir seviyenin adı, büyük ya da küçük harfle.
fn seviye_ayristir(ad: &str, deger: &str) -> Result<Seviye, SecenekHatasi> {
    Seviye::HEPSI
        .into_iter()
        .find(|seviye| seviye.ad().eq_ignore_ascii_case(deger))
        .ok_or_else(|| {
            let adlar = seviye_adlari();
            let adlar: Vec<&str> = adlar.iter().map(String::as_str).collect();
            gecersiz(ad, deger, biri_olmali(&adlar))
        })
}

/// `--hata-ver`: virgülle ayrılmış koşullar (`error,yeni`); her biri yazıldığı haliyle.
fn hata_ver_ayristir(ad: &str, deger: &str) -> Result<Vec<(String, Condition)>, SecenekHatasi> {
    deger
        .split(',')
        .map(|parca| {
            let parca = parca.trim();
            Condition::parse(&deger_sadelestir(parca))
                .map(|kosul| (parca.to_owned(), kosul))
                .ok_or_else(|| {
                    let adlar = hata_ver_adlari();
                    let adlar: Vec<&str> = adlar.iter().map(String::as_str).collect();
                    gecersiz(ad, deger, biri_olmali(&adlar))
                })
        })
        .collect()
}

/// `--hata-ver` koşullarının seçili dildeki adları: seviyeler, sonra öteki koşullar.
fn hata_ver_adlari() -> Vec<String> {
    seviye_adlari()
        .into_iter()
        .chain(Condition::OTHERS.iter().map(|kosul| kosul.shown_name()))
        .collect()
}

/// `--baslangic` ve `--bitis`: bir zaman, `--karsilastir` gibi.
fn sinir_ayristir(ad: &str, deger: &str) -> Result<TimePoint, SecenekHatasi> {
    TimePoint::parse(deger).ok_or_else(|| {
        gecersiz(
            ad,
            deger,
            lang::pick(
                "geçerli bir tarih ya da saat olmalı (ör. 15:00, 2026-10-24, \"2026-10-24 15:00\")",
                "must be a valid date or time (e.g. 15:00, 2026-10-24, \"2026-10-24 15:00\")",
            ),
        )
    })
}

/// `--saat-dilimi`: bir saat dilimi farkı.
fn saat_dilimi_ayristir(ad: &str, deger: &str) -> Result<TimeZone, SecenekHatasi> {
    TimeZone::parse(deger).ok_or_else(|| {
        gecersiz(
            ad,
            deger,
            lang::pick(
                "bir saat dilimi olmalı (ör. +03:00, -05:30, +0530, Z; en fazla ±23:59)",
                "must be a time zone offset (e.g. +03:00, -05:30, +0530, Z; at most ±23:59)",
            ),
        )
    })
}

/// `--son`: bir süre, saniye olarak.
fn son_ayristir(ad: &str, deger: &str) -> Result<u64, SecenekHatasi> {
    sure_ayristir(&sadelestir(deger)).ok_or_else(|| {
        gecersiz(
            ad,
            deger,
            lang::pick(
                "bir süre olmalı (ör. 30dk, 2sa, 1g, 1sa30dk; birimler: sn, dk, sa, g)",
                "must be a duration (e.g. 30m, 2h, 1d, 1h30m; units: s, m, h, d)",
            ),
        )
    })
}

/// `--aralik`: bir süre, milisaniyeye kadar; `EN_KISA_ARALIK` ile `EN_UZUN_ARALIK` arası.
fn aralik_ayristir(ad: &str, deger: &str) -> Result<Duration, SecenekHatasi> {
    match milisaniye_ayristir(&sadelestir(deger)).map(Duration::from_millis) {
        Some(aralik) if (EN_KISA_ARALIK..=EN_UZUN_ARALIK).contains(&aralik) => Ok(aralik),
        _ => {
            let (en_kisa, en_uzun) = (aralik_yaz(EN_KISA_ARALIK), aralik_yaz(EN_UZUN_ARALIK));
            Err(gecersiz(
                ad,
                deger,
                match lang::current() {
                    Lang::Tr => format!(
                        "{en_kisa} ile {en_uzun} arasında bir süre olmalı (ör. 500ms, 2sn, 1dk; birimler: ms, sn, dk, sa, g)"
                    ),
                    Lang::En => format!(
                        "must be a duration between {en_kisa} and {en_uzun} (e.g. 500ms, 2s, 1m; units: ms, s, m, h, d)"
                    ),
                },
            ))
        }
    }
}

/// `--ani-artis`: dilimlerin uzunluğu, 1 dakika ile 1 gün (1440 dakika) arası bir tam sayı.
fn ani_artis_ayristir(ad: &str, deger: &str) -> Result<u16, SecenekHatasi> {
    match deger.parse::<u16>() {
        Ok(dakika) if (1..=EN_UZUN_DILIM).contains(&dakika) => Ok(dakika),
        _ => Err(gecersiz(
            ad,
            deger,
            match lang::current() {
                Lang::Tr => format!(
                    "1 ile {EN_UZUN_DILIM} arasında bir dakika sayısı olmalı (ör. 1, 5, 60)"
                ),
                Lang::En => format!(
                    "must be a number of minutes between 1 and {EN_UZUN_DILIM} (e.g. 1, 5, 60)"
                ),
            },
        )),
    }
}

fn gecersiz(secenek: &str, deger: &str, beklenen: impl Into<String>) -> SecenekHatasi {
    SecenekHatasi::GecersizDeger {
        secenek: secenek.to_owned(),
        deger: deger.to_owned(),
        beklenen: beklenen.into(),
    }
}

/// Bir değerin adı küçük harfle ve Türkçe harfleri ASCII karşılıklarıyla: `JSON` → `json`,
/// `ÖNEM` → `onem`, `SATIR` → `satir`. Değerler (`--seviye`, `--dil` gibi) büyük harfle de
/// yazılabilir. `İ` ayrıca çevrilir: küçük hali `i` ve bir birleşik noktadır.
fn deger_sadelestir(metin: &str) -> String {
    sadelestir(&metin.replace('İ', "i").to_lowercase())
}

/// Türkçe harfleri ASCII karşılıklarına çevirir: `--sıralama` → `--siralama`, `önem` → `onem`.
/// Böylece seçenekler hem Türkçe klavyeyle hem ASCII ile yazılabilir.
fn sadelestir(metin: &str) -> String {
    metin
        .chars()
        .map(|harf| match harf {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            diger => diger,
        })
        .collect()
}

/// Bilinen uzun seçenekler, Türkçe ve İngilizce adlarıyla; seçili dildekiler önce. Yazım
/// hatası yapıldığında öneri bu listeden seçilir: eşit yakınlıkta seçili dildeki ad önerilir.
fn uzun_secenekler() -> impl Iterator<Item = &'static str> {
    let ingilizce_once = lang::current() == Lang::En;
    let ad = |&(tr, en): &(&'static str, &'static str), ingilizce: bool| {
        if ingilizce { en } else { tr }
    };
    OPTION_NAMES
        .iter()
        .map(move |cift| ad(cift, ingilizce_once))
        .chain(
            OPTION_NAMES
                .iter()
                .map(move |cift| ad(cift, !ingilizce_once)),
        )
}

/// Bilinmeyen bir uzun seçeneğe en çok benzeyen geçerli seçenek. Yazım hatası sayılacak kadar
/// yakın değilse None: adı 5 harften kısaysa en fazla 1, uzunsa en fazla 2 harf fark.
fn oneri_bul(secenek: &str) -> Option<&'static str> {
    let ad = sadelestir(secenek.strip_prefix("--")?);
    let sinir = if ad.chars().count() >= 5 { 2 } else { 1 };
    uzun_secenekler()
        .map(|aday| (duzenleme_uzakligi(&ad, &aday[2..]), aday))
        .filter(|&(uzaklik, _)| uzaklik <= sinir)
        .min_by_key(|&(uzaklik, _)| uzaklik)
        .map(|(_, aday)| aday)
}

/// İki metin arasındaki düzenleme uzaklığı (Levenshtein): birini ötekine çevirmek için gereken
/// en az harf ekleme, silme ya da değiştirme sayısı. `esk` → `esik`: 1, `hepis` → `hepsi`: 2
///
/// Dinamik programlama: `onceki[j]`, `a`nın şimdiye kadar işlenen kısmını `b`nin ilk `j`
/// harfine çevirmenin en az maliyetidir. Tablonun yalnızca iki satırı tutulur.
fn duzenleme_uzakligi(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut onceki: Vec<usize> = (0..=b.len()).collect();
    for (i, harf_a) in a.chars().enumerate() {
        let mut simdiki = vec![i + 1; b.len() + 1];
        for (j, &harf_b) in b.iter().enumerate() {
            let degistir = onceki[j] + usize::from(harf_a != harf_b);
            let sil = onceki[j + 1] + 1;
            let ekle = simdiki[j] + 1;
            simdiki[j + 1] = degistir.min(sil).min(ekle);
        }
        onceki = simdiki;
    }
    onceki[b.len()]
}

#[cfg(test)]
mod testler {
    use super::*;

    fn ayir(argumanlar: &[&str]) -> Result<Komut, SecenekHatasi> {
        ayristir(argumanlar.iter().map(OsString::from))
    }

    /// Özet bekleyen testler için: ayrıştırır ve seçenekleri döndürür.
    fn ozet(argumanlar: &[&str]) -> Secenekler {
        match ayir(argumanlar) {
            Ok(Komut::Ozet(secenekler)) => *secenekler,
            diger => panic!("özet bekleniyordu, gelen: {diger:?}"),
        }
    }

    fn hata(argumanlar: &[&str]) -> SecenekHatasi {
        ayir(argumanlar).unwrap_err()
    }

    #[test]
    fn varsayilanlar_kullanilir() {
        let secenekler = ozet(&["laravel.log"]);
        assert_eq!(secenekler.dosya, PathBuf::from("laravel.log"));
        assert_eq!(secenekler.rapor.drain.similarity_threshold, 0.7);
        assert_eq!(secenekler.rapor.ilk, Some(VARSAYILAN_ILK));
        assert_eq!(secenekler.rapor.siralama, Siralama::Onem);
        assert_eq!(secenekler.rapor.konum_turu, KonumTuru::Metot);
        assert_eq!(secenekler.bicim, Bicim::Metin);
        assert_eq!(secenekler.rapor.karsilastir, None);
        assert_eq!(secenekler.rapor.ani_artis, None);
        assert!(secenekler.rapor.filtre.bos_mu());
    }

    #[test]
    fn maskeleme_kurallari_okunur() {
        assert!(ozet(&["a.log"]).rapor.maskeler.is_empty());
        let maskeler = ozet(&["--maskele", "sp=SP-\\d+", "--mask=REF=ref=(x)", "a.log"])
            .rapor
            .maskeler;
        let yazilar: Vec<&str> = maskeler.iter().map(CustomMask::text).collect();
        assert_eq!(yazilar, ["SP=SP-\\d+", "REF=ref=(x)"]);
        for (kural, tr, en) in [
            ("SP-[0-9]+", "AD=DESEN olmalı", "must be NAME=REGEX"),
            (
                "SİPARİŞ=x",
                "adı en fazla 32 karakter",
                "the name must be at most 32",
            ),
            (
                "A=(x",
                "desen geçersiz: unclosed group",
                "is not valid: unclosed group",
            ),
            (
                "A=x*",
                "desen boş metne uymamalı",
                "must not match an empty text",
            ),
        ] {
            let mesaj = hata(&["--maskele", kural, "a.log"]).to_string();
            let bas = format!("--maskele için geçersiz değer \"{kural}\": ");
            assert!(mesaj.starts_with(&bas) && mesaj.contains(tr), "{mesaj}");
            let _ingilizce = lang::scoped(Lang::En);
            let mesaj = ayir(&["--mask", kural, "a.log"]).unwrap_err().to_string();
            assert!(mesaj.contains(en), "{mesaj}");
        }
    }

    #[test]
    fn gizli_dosya_yinelenebilir() {
        assert!(ozet(&["a.log"]).gizli_dosyalar.is_empty());
        let secenekler = ozet(&["--gizli-dosya", "a/.env", "a.log", "--secrets-file=-b"]);
        assert_eq!(
            secenekler.gizli_dosyalar,
            ["a/.env", "-b"].map(PathBuf::from)
        );
        for argumanlar in [
            ["a.log", "--gizli-dosya", ""],
            ["a.log", "--gizli-dosya", "-"],
        ] {
            let mesaj = hata(&argumanlar).to_string();
            assert!(
                mesaj.contains("bir dosya yolu olmalı (ör. .env)"),
                "{mesaj}"
            );
        }
        assert!(matches!(
            hata(&["a.log", "--gizli-dosya"]),
            SecenekHatasi::DegerEksik(_)
        ));
    }

    #[test]
    fn hafiza_secenekleri_okunur() {
        assert_eq!(ozet(&["a.log"]).hafiza, None);
        for (argumanlar, salt_okunur) in [
            (&["--hafiza", "h.json", "a.log"][..], false),
            (&["--memory=h.json", "a.log"], false),
            (&["--hafıza", "h.json", "a.log"], false),
            (
                &["--hafiza-salt-okunur", "a.log", "--hafiza", "h.json"],
                true,
            ),
            (&["--memory", "h.json", "--memory-read-only", "a.log"], true),
        ] {
            let beklenen = HafizaSecenegi {
                dosya: PathBuf::from("h.json"),
                salt_okunur,
                islemler: Vec::new(),
            };
            assert_eq!(ozet(argumanlar).hafiza, Some(beklenen), "{argumanlar:?}");
        }
        assert_eq!(
            hata(&["--hafiza-salt-okunur", "a.log"]),
            SecenekHatasi::Gerektirir("--hafiza-salt-okunur", "--hafiza")
        );
        assert_eq!(
            hata(&["--hafiza"]),
            SecenekHatasi::DegerEksik("--hafiza".to_owned())
        );
        for bos in ["", "-"] {
            assert_eq!(
                hata(&["--hafiza", bos, "a.log"]).to_string(),
                format!(
                    "--hafiza için geçersiz değer \"{bos}\": bir dosya yolu olmalı (ör. veylog-hafiza.json)"
                )
            );
        }
        // İzleme bitmediği için hafıza hiç güncellenmezdi
        assert!(matches!(
            hata(&["--izle", "--hafiza", "h.json", "a.log"]),
            SecenekHatasi::IzlemeyleKullanilamaz { .. }
        ));
        for (dil, diger, beklenen) in [
            (
                Lang::Tr,
                "--izle",
                "--ayri-yaz ile --izle birlikte kullanılamaz: liste rapor bitince tamamlanır, izleme ise bitmez; --izle olmadan çalıştırın",
            ),
            (
                Lang::En,
                "--watch",
                "--write-unshown cannot be used with --watch: the list is complete when the report is done, and watching does not end; run without --watch",
            ),
        ] {
            let _dil = lang::scoped(dil);
            assert_eq!(
                hata(&[diger, "--ayri-yaz", "liste.txt", "a.log"]).to_string(),
                beklenen
            );
        }
        // `ilk-kez` hafıza ister; hafıza sonra da yazılabilir
        assert_eq!(
            hata(&["--hata-ver", "ilk-kez", "a.log"]).to_string(),
            "--hata-ver için geçersiz değer \"ilk-kez\": --hafiza ile birlikte verilmeli"
        );
        assert_eq!(
            ozet(&["--fail-on", "first-seen", "--memory", "h.json", "a.log"]).hata_ver,
            [Condition::FirstSeen]
        );
    }

    #[test]
    fn isaretleme_secenekleri_okunur() {
        let isaretle = |karar, metin: &str| Islem::Isaretle(karar, metin.to_owned());
        // Komut satırındaki sırayla, iki dilde, hafızadan önce de yazılabilir
        for argumanlar in [
            &[
                "--biliniyor",
                "a b",
                "--duzeltildi=c",
                "--isareti-kaldir",
                "-d",
                "--biliniyor",
                "e",
                "--hafiza",
                "h.json",
                "a.log",
            ][..],
            &[
                "--memory",
                "h.json",
                "--known=a b",
                "--fixed",
                "c",
                "--unmark=-d",
                "--known",
                "e",
                "a.log",
            ],
        ] {
            assert_eq!(
                ozet(argumanlar).hafiza.unwrap().islemler,
                [
                    isaretle(Karar::Biliniyor, "a b"),
                    isaretle(Karar::Duzeltildi, "c"),
                    Islem::Kaldir("-d".to_owned()),
                    isaretle(Karar::Biliniyor, "e"),
                ]
            );
        }
        for (turkce, ingilizce) in [
            ("--biliniyor", "--known"),
            ("--duzeltildi", "--fixed"),
            ("--isareti-kaldir", "--unmark"),
        ] {
            for ad in [turkce, ingilizce] {
                assert_eq!(
                    hata(&[ad, "x", "a.log"]),
                    SecenekHatasi::Gerektirir(turkce, "--hafiza")
                );
                assert_eq!(
                    hata(&[
                        ad,
                        "x",
                        "--hafiza",
                        "h.json",
                        "--hafiza-salt-okunur",
                        "a.log"
                    ]),
                    SecenekHatasi::Celisen(turkce, "--hafiza-salt-okunur")
                );
                for bos in ["", "  ", "…"] {
                    let hata = hata(&["--hafiza", "h.json", ad, bos, "a.log"]).to_string();
                    assert!(hata.ends_with("yerinden bir parça olmalı"), "{hata}");
                }
            }
        }
        assert_eq!(
            hata(&["--hata-ver", "geri-geldi", "a.log"]).to_string(),
            "--hata-ver için geçersiz değer \"geri-geldi\": --hafiza ile birlikte verilmeli"
        );
    }

    #[test]
    fn arayuz_secenegi_okunur() {
        assert!(!ozet(&["a.log"]).arayuz);
        for argumanlar in [
            &["--tui", "a.log"][..],
            &["a.log", "--tui"],
            &["--arayuz", "a.log"],
            &["--arayüz", "a.log"],
            &["--tui", "--format", "text", "a.log"],
            // Son yazılan biçim geçerlidir
            &["--format", "json", "--tui", "--format", "text", "a.log"],
            &["--tui", "--all", "a.log"],
            &["--tui", "--top", "5", "--all", "a.log"],
        ] {
            let secenekler = ozet(argumanlar);
            assert!(secenekler.arayuz, "{argumanlar:?}");
            assert_eq!(secenekler.rapor.ilk, None, "{argumanlar:?}");
        }
        // Yalnızca yazılmış bir `--ilk` sınırlar, varsayılanla aynı sayı olsa da
        for (argumanlar, ilk) in [
            (&["--tui", "--top", "5", "a.log"][..], 5),
            (&["--top", "10", "--tui", "a.log"], 10),
            (&["a.log", "--all", "-n3", "--tui"], 3),
        ] {
            assert_eq!(ozet(argumanlar).rapor.ilk, Some(ilk), "{argumanlar:?}");
        }
        // Canlı: iki sırada da, aralığıyla ve aynı sınır kuralıyla
        for argumanlar in [
            &["--tui", "--watch", "--interval", "500ms", "a.log"][..],
            &["a.log", "--aralik=500ms", "--izle", "--arayuz"],
        ] {
            let secenekler = ozet(argumanlar);
            assert!(secenekler.arayuz, "{argumanlar:?}");
            assert_eq!(
                secenekler.izleme.unwrap().aralik,
                Duration::from_millis(500)
            );
            assert_eq!(secenekler.rapor.ilk, None);
        }
        // Arayüz verilmeden varsayılan sınır değişmez
        assert_eq!(ozet(&["a.log"]).rapor.ilk, Some(VARSAYILAN_ILK));
        // Filtreler ve ayarlar raporla aynı
        let secenekler = ozet(&[
            "--tui",
            "--last",
            "2h",
            "--location",
            "line",
            "--level",
            "error",
            "--sort",
            "count",
            "a.log",
        ]);
        assert_eq!(secenekler.rapor.filtre.son, Some(7_200));
        assert_eq!(secenekler.rapor.filtre.seviye, Some(Seviye::Error));
        assert_eq!(secenekler.rapor.konum_turu, KonumTuru::Satir);
        assert_eq!(secenekler.rapor.siralama, Siralama::Adet);
        assert!(matches!(ayir(&["--tui", "--help"]), Ok(Komut::Yardim)));
    }

    #[test]
    fn arayuzle_kullanilamayan_secenekler() {
        for (secenekler, tr, en) in [
            (&["--format", "json"][..], "--format json", "--format json"),
            (
                &["--format=markdown"],
                "--format markdown",
                "--format markdown",
            ),
            (&["--format", "html"], "--format html", "--format html"),
            (&["--fail-on", "error"], "--fail-on", "--fail-on"),
            (&["--compare", "15:00"], "--karsilastir", "--compare"),
            (&["--spikes", "5"], "--ani-artis", "--spikes"),
            (&["--periodic"], "--duzenli", "--periodic"),
            (&["--quality"], "--kalite", "--quality"),
            (&["--memory", "h.json"], "--hafiza", "--memory"),
        ] {
            let once = [&["--tui"], secenekler, &["a.log"]].concat();
            let sonra = [&["a.log"], secenekler, &["--tui"]].concat();
            for argumanlar in [once, sonra] {
                let hata = hata(&argumanlar);
                assert!(
                    hata.to_string()
                        .starts_with(&format!("{tr} ile --arayuz birlikte kullanılamaz: ")),
                    "{argumanlar:?}: {hata}"
                );
                let _dil = lang::scoped(Lang::En);
                let hata = ayir(&argumanlar).unwrap_err().to_string();
                assert!(
                    hata.starts_with(&format!("{en} cannot be used with --tui: ")),
                    "{argumanlar:?}: {hata}"
                );
            }
        }
        // Canlı izlemeyle birlikte de aynı; `--aralik` yine yalnızca `--izle` ile
        for secenek in [
            &["--format", "json"][..],
            &["--fail-on", "error"],
            &["--compare", "15:00"],
        ] {
            let argumanlar = [&["--watch", "--tui"], secenek, &["a.log"]].concat();
            assert!(
                matches!(
                    hata(&argumanlar),
                    SecenekHatasi::ArayuzleKullanilamaz { .. }
                ),
                "{argumanlar:?}"
            );
        }
        assert_eq!(
            hata(&["--tui", "--interval", "2s", "a.log"]),
            SecenekHatasi::Gerektirir("--aralik", "--izle")
        );
        assert_eq!(
            hata(&["--tui", "--watch", "-"]),
            SecenekHatasi::ArayuzStandartGirdi
        );
        assert_eq!(hata(&["--tui", "-"]), SecenekHatasi::ArayuzStandartGirdi);
        assert_eq!(hata(&["-", "--tui"]), SecenekHatasi::ArayuzStandartGirdi);
        assert_eq!(hata(&["--tui"]), SecenekHatasi::DosyaYok);
        assert_eq!(
            hata(&["--tui=1", "a.log"]),
            SecenekHatasi::DegerAlmaz("--tui".to_owned())
        );
    }

    #[test]
    fn filtreler_okunur() {
        let filtre = ozet(&["--seviye", "warning", "a.log"]).rapor.filtre;
        assert_eq!(filtre.seviye, Some(Seviye::Warning));
        assert!(!filtre.sonu_gerekir());
        for yazim in ["ERROR", "Error", "error"] {
            assert_eq!(
                ozet(&["--seviye", yazim, "a.log"]).rapor.filtre.seviye,
                Some(Seviye::Error)
            );
        }
        assert_eq!(
            hata(&["--seviye", "hata", "a.log"]).to_string(),
            "--seviye için geçersiz değer \"hata\": şunlardan biri olmalı: debug, info, notice, warning, error, critical, alert, emergency"
        );

        let filtre = ozet(&["--başlangıç", "15:00", "--bitiş=2026-10-25", "a.log"])
            .rapor
            .filtre;
        assert_eq!(filtre.baslangic, TimePoint::parse("15:00"));
        assert_eq!(filtre.bitis, TimePoint::parse("2026-10-25"));
        assert!(filtre.sonu_gerekir());
        assert!(matches!(
            hata(&["--bitis", "2026-02-30", "a.log"]),
            SecenekHatasi::GecersizDeger { .. }
        ));

        assert_eq!(
            ozet(&["--son", "1sa30dk", "a.log"]).rapor.filtre.son,
            Some(5_400)
        );
        assert_eq!(ozet(&["--son=2g", "a.log"]).rapor.filtre.son, Some(172_800));
        assert_eq!(
            ozet(&["--son", "1gün", "a.log"]).rapor.filtre.son,
            Some(86_400)
        );
        assert_eq!(
            hata(&["--son", "2 saat", "a.log"]).to_string(),
            "--son için geçersiz değer \"2 saat\": bir süre olmalı (ör. 30dk, 2sa, 1g, 1sa30dk; birimler: sn, dk, sa, g)"
        );
    }

    #[test]
    fn saat_dilimi_okunur() {
        assert_eq!(ozet(&["a.log"]).rapor.saat_dilimi, None);
        for (argumanlar, beklenen) in [
            (&["--saat-dilimi", "+03:00", "a.log"][..], "+03:00"),
            // Eksiyle başlayan değer seçenek sanılmaz
            (&["--saat-dilimi", "-05:30", "a.log"], "-05:30"),
            (&["--saat-dilimi=Z", "a.log"], "+00:00"),
            (&["a.log", "--saat-dilimi", "+0530"], "+05:30"),
        ] {
            let dilim = ozet(argumanlar).rapor.saat_dilimi.unwrap();
            assert_eq!(dilim.to_string(), beklenen, "{argumanlar:?}");
        }
        assert_eq!(
            hata(&["--saat-dilimi", "3", "a.log"]).to_string(),
            "--saat-dilimi için geçersiz değer \"3\": bir saat dilimi olmalı (ör. +03:00, -05:30, +0530, Z; en fazla ±23:59)"
        );
        assert_eq!(
            hata(&["--saat-dilimi"]),
            SecenekHatasi::DegerEksik("--saat-dilimi".to_string())
        );
        assert_eq!(
            hata(&["--saat-dilim", "+03:00", "a.log"]),
            SecenekHatasi::BilinmeyenSecenek {
                secenek: "--saat-dilim".to_string(),
                oneri: Some("--saat-dilimi")
            }
        );
    }

    #[test]
    fn son_baska_bir_sinirla_kullanilamaz() {
        assert_eq!(
            hata(&["--son", "1sa", "--baslangic", "15:00", "a.log"]).to_string(),
            "--son ile --baslangic birlikte kullanılamaz"
        );
        assert_eq!(
            hata(&["--bitis", "15:00", "--son", "1sa", "a.log"]),
            SecenekHatasi::Celisen("--son", "--bitis")
        );
        // Seviyeyle birlikte olur
        let filtre = ozet(&["--son", "1sa", "--seviye", "error", "a.log"])
            .rapor
            .filtre;
        assert_eq!(
            (filtre.son, filtre.seviye),
            (Some(3_600), Some(Seviye::Error))
        );
    }

    #[test]
    fn ani_artis_dilimi_okunur() {
        for (argumanlar, beklenen) in [
            (&["--ani-artis", "1", "a.log"][..], 1),
            (&["-a", "10", "a.log"], 10),
            (&["-a5", "a.log"], 5),
            (&["a.log", "--ani-artış=60"], 60),
            (&["-a", "1440", "a.log"], 1_440),
        ] {
            assert_eq!(
                ozet(argumanlar).rapor.ani_artis,
                Some(beklenen),
                "{argumanlar:?}"
            );
        }
        for deger in ["0", "1441", "-1", "1,5", "dakika", "", "70000"] {
            assert_eq!(
                hata(&["--ani-artis", deger, "a.log"]).to_string(),
                format!(
                    "--ani-artis için geçersiz değer \"{deger}\": 1 ile 1440 arasında bir dakika sayısı olmalı (ör. 1, 5, 60)"
                )
            );
        }
        // Değeri unutulursa dosya adı değer sanılır ve sayı olmadığı için reddedilir
        assert!(matches!(
            hata(&["-a", "a.log"]),
            SecenekHatasi::GecersizDeger { .. }
        ));
    }

    #[test]
    fn karsilastirma_noktasi_okunur() {
        let saat_15 = TimePoint::parse("15:00").map(Nokta::An);
        for argumanlar in [
            &["--karsilastir", "15:00", "a.log"][..],
            &["-k", "15:00", "a.log"],
            &["-k15:00", "a.log"],
            &["--karşılaştır=15:00", "a.log"],
        ] {
            assert_eq!(
                ozet(argumanlar).rapor.karsilastir,
                saat_15,
                "{argumanlar:?}"
            );
        }
        assert_eq!(
            ozet(&["--karsilastir", "2026-10-24 15:00", "a.log"])
                .rapor
                .karsilastir,
            TimePoint::parse("2026-10-24T15:00").map(Nokta::An)
        );
        // Sürüm değişikliği log okunurken bulunur
        for argumanlar in [
            &["--karsilastir", "surum", "a.log"][..],
            &["-k", "sürüm", "a.log"],
            &["--compare=release", "a.log"],
            &["-kSURUM", "a.log"],
        ] {
            assert_eq!(
                ozet(argumanlar).rapor.karsilastir,
                Some(Nokta::Surum(None)),
                "{argumanlar:?}"
            );
        }
        assert_eq!(
            hata(&["--karsilastir", "25:00", "a.log"]).to_string(),
            "--karsilastir için geçersiz değer \"25:00\": geçerli bir tarih, saat ya da surum olmalı (ör. 15:00, 15:00:30, 2026-10-24, \"2026-10-24 15:00\")"
        );
        // 2026 artık yıl değil
        assert!(matches!(
            hata(&["-k", "2026-02-29", "a.log"]),
            SecenekHatasi::GecersizDeger { .. }
        ));
    }

    #[test]
    fn bicim_secilebilir() {
        for (argumanlar, beklenen) in [
            (&["--bicim", "json", "a.log"][..], Bicim::Json),
            (&["-b", "markdown", "a.log"], Bicim::Markdown),
            (&["--biçim=json", "a.log"], Bicim::Json),
            (&["-bmetin", "a.log"], Bicim::Metin),
            (&["--format", "html", "a.log"], Bicim::Html),
            (&["--format=html", "a.log"], Bicim::Html),
            (&["a.log", "-b", "HTML"], Bicim::Html),
            (&["--bicim", "html", "a.log"], Bicim::Html),
        ] {
            assert_eq!(ozet(argumanlar).bicim, beklenen, "{argumanlar:?}");
        }
        assert_eq!(
            hata(&["--bicim", "xml", "a.log"]).to_string(),
            "--bicim için geçersiz değer \"xml\": şunlardan biri olmalı: metin, json, markdown, html"
        );
    }

    #[test]
    fn konum_turu_secilebilir() {
        for (argumanlar, beklenen) in [
            (&["--konum", "satir", "a.log"][..], KonumTuru::Satir),
            (&["--konum=metot", "a.log"], KonumTuru::Metot),
            (&["a.log", "--konum", "satır"], KonumTuru::Satir),
        ] {
            assert_eq!(
                ozet(argumanlar).rapor.konum_turu,
                beklenen,
                "{argumanlar:?}"
            );
        }
        assert_eq!(
            hata(&["--konum", "dosya", "a.log"]).to_string(),
            "--konum için geçersiz değer \"dosya\": şunlardan biri olmalı: metot, satir"
        );
        assert_eq!(
            hata(&["a.log", "--konum"]),
            SecenekHatasi::DegerEksik("--konum".to_string())
        );
    }

    #[test]
    fn izleme_secenekleri() {
        assert_eq!(ozet(&["a.log"]).izleme, None);
        assert_eq!(
            ozet(&["--izle", "a.log"]).izleme,
            Some(Izleme {
                aralik: Duration::from_secs(2)
            })
        );
        for (argumanlar, beklenen) in [
            (&["--izle", "--aralik", "500ms", "a.log"][..], 500),
            (&["--izle", "--aralık=1sn500ms", "a.log"], 1_500),
            (&["a.log", "--aralik", "1dk", "--izle"], 60_000),
            // İkinci yazılan geçerli
            (
                &["--izle", "--aralik", "1sn", "--aralik", "3sn", "a.log"],
                3_000,
            ),
        ] {
            assert_eq!(
                ozet(argumanlar).izleme.map(|izleme| izleme.aralik),
                Some(Duration::from_millis(beklenen)),
                "{argumanlar:?}"
            );
        }
        // Öteki seçeneklerle birlikte
        let secenekler = ozet(&[
            "--izle", "--son", "1sa", "-a", "1", "--seviye", "error", "a.log",
        ]);
        assert!(secenekler.izleme.is_some());
        assert_eq!(secenekler.rapor.filtre.son, Some(3_600));
        assert_eq!(secenekler.rapor.ani_artis, Some(1));
        assert_eq!(
            hata(&["--aralik", "1sn", "a.log"]),
            SecenekHatasi::Gerektirir("--aralik", "--izle")
        );
        // Sayının taşması da aralığın dışıdır
        for deger in ["50ms", "0sn", "iki", "1.5sn", "2sa", "999999999999g"] {
            assert_eq!(
                hata(&["--izle", "--aralik", deger, "a.log"]).to_string(),
                format!(
                    "--aralik için geçersiz değer \"{deger}\": 100 ms ile 1 sa arasında bir süre olmalı (ör. 500ms, 2sn, 1dk; birimler: ms, sn, dk, sa, g)"
                ),
                "{deger}"
            );
        }
        assert_eq!(
            ozet(&["--izle", "--aralik", "1sa", "a.log"]).izleme,
            Some(Izleme {
                aralik: Duration::from_secs(3_600)
            })
        );
        assert_eq!(
            hata(&["--izle", "--bicim", "json", "a.log"]).to_string(),
            "--bicim json ile --izle birlikte kullanılamaz: izleme yalnızca metin biçimindedir"
        );
        assert_eq!(
            hata(&["--izle", "-b", "markdown", "a.log"]).to_string(),
            "-b markdown ile --izle birlikte kullanılamaz: izleme yalnızca metin biçimindedir"
        );
        for argumanlar in [
            &["--izle", "--bicim", "html", "a.log"][..],
            &["a.log", "--bicim", "html", "--izle"],
        ] {
            assert_eq!(
                hata(argumanlar).to_string(),
                "--bicim html ile --izle birlikte kullanılamaz: izleme yalnızca metin biçimindedir"
            );
        }
        // Metin biçimi açıkça verilebilir
        assert!(
            ozet(&["--izle", "--bicim", "metin", "a.log"])
                .izleme
                .is_some()
        );
        assert_eq!(
            hata(&["--izle", "--karsilastir", "15:00", "a.log"]).to_string(),
            "--karsilastir ile --izle birlikte kullanılamaz: izlenen log sürekli uzar; karşılaştırma için --izle olmadan çalıştırın"
        );
        assert_eq!(
            hata(&["--izle=evet", "a.log"]),
            SecenekHatasi::DegerAlmaz("--izle".to_string())
        );
        // Düzenli hatalar sürekli uzayan bir logda da aranır, kalitesine de bakılır
        let izleyen = ozet(&["--izle", "--duzenli", "--kalite", "a.log"]);
        assert!(izleyen.izleme.is_some() && izleyen.rapor.duzenli && izleyen.rapor.kalite);
        assert_eq!(oneri_bul("--izl"), Some("--izle"));
        assert_eq!(oneri_bul("--aralk"), Some("--aralik"));
    }

    #[test]
    fn butun_yazimlar_ayni_sonucu_verir() {
        for argumanlar in [
            &[
                "--esik",
                "0.8",
                "--ilk",
                "20",
                "--siralama",
                "adet",
                "a.log",
            ][..],
            &["--esik=0,8", "--ilk=20", "--siralama=adet", "a.log"],
            &["-e", "0,8", "-n", "20", "-s", "adet", "a.log"],
            &["-e0.8", "-n20", "-sadet", "a.log"],
            &["-e=0.8", "-n=20", "-s=adet", "a.log"],
            // Değerler büyük harfle de
            &["-e", "0,8", "-n", "20", "-s", "ADET", "a.log"],
            &[
                "a.log",
                "--eşik",
                "0,8",
                "--ilk",
                "20",
                "--sıralama",
                "adet",
            ],
        ] {
            let secenekler = ozet(argumanlar);
            assert_eq!(secenekler.dosya, PathBuf::from("a.log"), "{argumanlar:?}");
            assert_eq!(
                secenekler.rapor.drain.similarity_threshold, 0.8,
                "{argumanlar:?}"
            );
            assert_eq!(secenekler.rapor.ilk, Some(20), "{argumanlar:?}");
            assert_eq!(secenekler.rapor.siralama, Siralama::Adet, "{argumanlar:?}");
        }
        assert_eq!(
            ozet(&["--siralama", "önem", "a.log"]).rapor.siralama,
            Siralama::Onem
        );
        for (secenekler, beklenen) in [
            (
                &["--sıralama", "ÖNEM"][..],
                (Siralama::Onem, Bicim::Metin, KonumTuru::Metot),
            ),
            (
                &["-s", "Adet", "--bicim", "JSON"],
                (Siralama::Adet, Bicim::Json, KonumTuru::Metot),
            ),
            (
                &["--konum", "SATIR", "-b", "Markdown"],
                (Siralama::Onem, Bicim::Markdown, KonumTuru::Satir),
            ),
            (
                &["--bicim", "METİN", "--konum", "SATIR"],
                (Siralama::Onem, Bicim::Metin, KonumTuru::Satir),
            ),
            (
                &["--format", "TEXT", "--sort", "NEWEST"],
                (Siralama::Yeni, Bicim::Metin, KonumTuru::Metot),
            ),
        ] {
            let secenekler = ozet(&[secenekler, &["a.log"]].concat());
            assert_eq!(
                (
                    secenekler.rapor.siralama,
                    secenekler.bicim,
                    secenekler.rapor.konum_turu
                ),
                beklenen,
                "{secenekler:?}"
            );
        }
    }

    #[test]
    fn ayni_secenek_tekrarlanirsa_sonuncusu_gecerlidir() {
        assert_eq!(ozet(&["--ilk", "5", "--hepsi", "a.log"]).rapor.ilk, None);
        assert_eq!(ozet(&["--hepsi", "--ilk", "5", "a.log"]).rapor.ilk, Some(5));
        assert_eq!(
            ozet(&["-e", "0,5", "-e", "0,9", "a.log"])
                .rapor
                .drain
                .similarity_threshold,
            0.9
        );
    }

    #[test]
    fn cizgiyle_baslayan_dosya_adlari_okunabilir() {
        assert_eq!(ozet(&["--", "--esik"]).dosya, PathBuf::from("--esik"));
        // Tek başına "-" de dosya adı olarak geçer; `main` onu standart girdi sayar
        assert_eq!(ozet(&["-"]).dosya, PathBuf::from("-"));
        // "--"dan sonra seçenek de olsa dosya adıdır
        let secenekler = ozet(&["--", "a.log", "-n"]);
        assert_eq!(secenekler.dosya, PathBuf::from("a.log"));
        assert_eq!(secenekler.ek_dosyalar, [PathBuf::from("-n")]);
        assert_eq!(hata(&["--"]), SecenekHatasi::DosyaYok);
    }

    #[test]
    fn yardim_ve_surum_dosya_gerektirmez() {
        for argumanlar in [
            &["--yardim"][..],
            &["-h"],
            &["--help"],
            &["--yardım"],
            &["a.log", "--help"],
        ] {
            assert!(
                matches!(ayir(argumanlar), Ok(Komut::Yardim)),
                "{argumanlar:?}"
            );
        }
        for argumanlar in [&["--surum"][..], &["-V"], &["--version"], &["--sürüm"]] {
            assert!(
                matches!(ayir(argumanlar), Ok(Komut::Surum)),
                "{argumanlar:?}"
            );
        }
    }

    #[test]
    fn eksi_sifir_esik_sifirdir() {
        for deger in ["-0", "-0,0", "0"] {
            let esik = ozet(&["--esik", deger, "a.log"])
                .rapor
                .drain
                .similarity_threshold;
            assert_eq!(esik, 0.0, "{deger}");
            // -0,0 == 0,0 doğrudur; işaret ayrıca denetlenir
            assert!(esik.is_sign_positive(), "{deger}");
        }
    }

    #[test]
    fn gecersiz_degerler_reddedilir() {
        for argumanlar in [
            &["--esik", "1,5"][..],
            &["--esik", "-0.1"],
            &["--esik", "yarım"],
            &["--esik", "NaN"],
            &["--esik", "inf"],
            &["--esik="],
            &["--ilk", "0"],
            &["--ilk", "-3"],
            &["--ilk", "2.5"],
            &["--siralama", "rastgele"],
        ] {
            let mut tam: Vec<&str> = argumanlar.to_vec();
            tam.push("a.log");
            assert!(
                matches!(hata(&tam), SecenekHatasi::GecersizDeger { .. }),
                "{tam:?}"
            );
        }
    }

    #[test]
    fn eksik_fazla_ve_bilinmeyen_argumanlar_reddedilir() {
        assert_eq!(hata(&[]), SecenekHatasi::DosyaYok);
        assert_eq!(hata(&[""]), SecenekHatasi::BosDosyaAdi);
        assert_eq!(hata(&["", "a.log"]), SecenekHatasi::BosDosyaAdi);
        // Boş ad ikinci sıradaysa da
        assert_eq!(hata(&["a.log", ""]), SecenekHatasi::BosDosyaAdi);
        assert_eq!(hata(&[""]).to_string(), "dosya adı boş olamaz");
        assert_eq!(
            ozet(&["a.log", "--hepsi", "b.log", "-"]).ek_dosyalar,
            ["b.log", "-"].map(PathBuf::from)
        );
        assert_eq!(
            hata(&["a.log", "--esik"]),
            SecenekHatasi::DegerEksik("--esik".to_owned())
        );
        assert_eq!(
            hata(&["--hepsi=evet", "a.log"]),
            SecenekHatasi::DegerAlmaz("--hepsi".to_owned())
        );
        assert_eq!(
            hata(&["-x", "a.log"]),
            SecenekHatasi::BilinmeyenSecenek {
                secenek: "-x".to_owned(),
                oneri: None
            }
        );
    }

    #[test]
    fn yazim_hatasina_oneri_verilir() {
        for (yazilan, oneri) in [
            ("--esk", Some("--esik")),
            ("--siralma", Some("--siralama")),
            ("--hepis", Some("--hepsi")),
            ("--Esik", Some("--esik")),
            ("--verison", Some("--version")),
            ("--karsilastr", Some("--karsilastir")),
            ("--aniartis", Some("--ani-artis")),
            // İngilizce adların yazım hataları da
            ("--treshold", Some("--threshold")),
            ("--watc", Some("--watch")),
            ("--timezon", Some("--timezone")),
            // Tek tireyle yazılan uzun seçenekler kısa seçenek ve değeri sayılmaz
            ("-hepsi", Some("--hepsi")),
            ("-izle", Some("--izle")),
            ("-son", Some("--son")),
            ("-bicim", Some("--bicim")),
            ("-desen", Some("--desen")),
            // Kısa seçeneğin öteki harfi
            ("-v", Some("-V")),
            ("-N", Some("-n")),
            ("-H", Some("-h")),
            // Biçimin adı seçenek gibi yazılmış
            ("--html", Some("--bicim html")),
            ("--json", Some("--bicim json")),
            ("--markdown", Some("--bicim markdown")),
            ("--md", Some("--bicim markdown")),
            // Hiçbir seçeneğe yakın olmayanlar
            ("--quiet", None),
            ("--xyz", None),
            ("-x", None),
        ] {
            assert_eq!(
                hata(&[yazilan, "a.log"]),
                SecenekHatasi::BilinmeyenSecenek {
                    secenek: yazilan.to_owned(),
                    oneri
                },
                "{yazilan}"
            );
        }
    }

    #[test]
    fn listedeki_her_uzun_secenek_taninir() {
        // Öneri listesi ile ayrıştırıcı birbirinden kopmasın: Türkçe ve İngilizce adların her
        // biri tanınır
        for secenek in uzun_secenekler() {
            let sonuc = ayir(&[secenek, "1", "a.log"]);
            assert!(
                !matches!(sonuc, Err(SecenekHatasi::BilinmeyenSecenek { .. })),
                "{secenek}"
            );
        }
    }

    #[test]
    fn hata_mesajlari_anlasilir() {
        assert_eq!(
            hata(&["--esik", "1,5", "a.log"]).to_string(),
            "--esik için geçersiz değer \"1,5\": 0 ile 1 arasında bir sayı olmalı (ör. 0,7)"
        );
        assert_eq!(
            hata(&["--siralama", "x", "a.log"]).to_string(),
            "--siralama için geçersiz değer \"x\": şunlardan biri olmalı: onem, adet, yeni, kullanici"
        );
        assert_eq!(
            hata(&["--esk", "a.log"]).to_string(),
            "bilinmeyen seçenek: --esk (bunu mu demek istediniz: --esik)"
        );
    }

    #[test]
    fn duzenleme_uzakligi_dogru_hesaplanir() {
        assert_eq!(duzenleme_uzakligi("esik", "esik"), 0);
        assert_eq!(duzenleme_uzakligi("esk", "esik"), 1);
        assert_eq!(duzenleme_uzakligi("hepis", "hepsi"), 2);
        assert_eq!(duzenleme_uzakligi("", "ilk"), 3);
        assert_eq!(duzenleme_uzakligi("kitten", "sitting"), 3);
    }

    #[test]
    fn yardim_metni_varsayilanlari_ve_siralamalari_icerir() {
        let metin = yardim_metni();
        assert!(metin.contains(kullanim()));
        assert!(metin.contains("[varsayılan: 0,7]"));
        assert!(metin.contains("[varsayılan: 10]"));
        assert!(metin.contains("[varsayılan: metin]"));
        assert!(metin.contains("-k, --karsilastir <zaman>"));
        assert!(metin.contains("--saat-dilimi <dilim>"));
        // Seviye ve en uzun dilim sabitlerden okunur
        assert!(metin.contains("-a, --ani-artis <dakika>"));
        assert!(metin.contains("WARNING ve üstündeki kayıtlarının"));
        assert!(metin.contains("Dilim 1 ile 1440 dakika arası"));
        assert!(metin.contains("Birden çok dosya tek rapor olur:"));
        // Kısa seçeneğin bitişik değeri ve standart girdi de anlatılır
        assert!(metin.contains("(-n20)"));
        assert!(metin.contains("Dosya yerine - verilirse log standart girdiden okunur."));
        for siralama in Siralama::HEPSI {
            assert!(metin.contains(siralama.ad()), "{}", siralama.ad());
        }
        for bicim in Bicim::HEPSI {
            assert!(metin.contains(bicim.aciklama()), "{}", bicim.ad());
        }
        assert!(metin.contains("--konum <tür>"));
        assert!(metin.contains("[varsayılan: metot]"));
        for tur in KonumTuru::HEPSI {
            assert!(metin.contains(tur.aciklama()), "{}", tur.ad());
        }
    }

    #[test]
    fn yardim_metninin_satirlari_kisa() {
        // Terminalde satırlar bölünmesin: en uzunu 92 karakter; iki dilde de
        for dil in Lang::ALL {
            let _dil = lang::scoped(dil);
            for satir in yardim_metni().lines() {
                assert!(satir.chars().count() <= 92, "{dil:?}: {satir}");
            }
        }
    }

    #[test]
    fn ingilizce_adlar_turkce_adlarla_ayni_sonucu_verir() {
        for (turkce, ingilizce) in [
            (
                &["--esik", "0,8", "--ilk", "5", "--siralama", "adet", "a.log"][..],
                &[
                    "--threshold",
                    "0.8",
                    "--top",
                    "5",
                    "--sort",
                    "count",
                    "a.log",
                ][..],
            ),
            (
                &[
                    "--bicim", "markdown", "--konum", "satir", "--hepsi", "a.log",
                ],
                &[
                    "--format",
                    "markdown",
                    "--location",
                    "line",
                    "--all",
                    "a.log",
                ],
            ),
            (
                &[
                    "--bicim",
                    "metin",
                    "--siralama",
                    "onem",
                    "--konum",
                    "metot",
                    "a.log",
                ],
                &[
                    "--format",
                    "text",
                    "--sort",
                    "severity",
                    "--location",
                    "method",
                    "a.log",
                ],
            ),
            (
                &[
                    "--siralama",
                    "yeni",
                    "--karsilastir",
                    "15:00",
                    "--ani-artis",
                    "5",
                    "a.log",
                ],
                &[
                    "--sort",
                    "newest",
                    "--compare",
                    "15:00",
                    "--spikes",
                    "5",
                    "a.log",
                ],
            ),
            (
                &[
                    "--seviye",
                    "error",
                    "--baslangic",
                    "10:00",
                    "--bitis",
                    "11:00",
                    "a.log",
                ],
                &[
                    "--level", "error", "--since", "10:00", "--until", "11:00", "a.log",
                ],
            ),
            (
                &[
                    "--son",
                    "1sa30dk",
                    "--saat-dilimi",
                    "+03:00",
                    "--izle",
                    "--aralik",
                    "500ms",
                    "a.log",
                ],
                &[
                    "--last",
                    "1h30m",
                    "--timezone",
                    "+03:00",
                    "--watch",
                    "--interval",
                    "500ms",
                    "a.log",
                ],
            ),
            (
                &[
                    "--desen",
                    "[%datetime%] %message%",
                    "--zaman-bicimi",
                    "d.m.Y H:i:s",
                    "--dil",
                    "tr",
                    "a.log",
                ],
                &[
                    "--pattern",
                    "[%datetime%] %message%",
                    "--time-format",
                    "d.m.Y H:i:s",
                    "--lang",
                    "en",
                    "a.log",
                ],
            ),
        ] {
            assert_eq!(
                format!("{:?}", ozet(turkce)),
                format!("{:?}", ozet(ingilizce)),
                "{ingilizce:?}"
            );
        }
        // Değer adları seçeneğin dilinden bağımsız: Türkçe seçeneğe İngilizce değer de olur
        assert_eq!(
            ozet(&["--siralama", "count", "a.log"]).rapor.siralama,
            Siralama::Adet
        );
        assert_eq!(
            ozet(&["--sort", "adet", "a.log"]).rapor.siralama,
            Siralama::Adet
        );
        assert_eq!(ozet(&["-b", "text", "a.log"]).bicim, Bicim::Metin);
        assert_eq!(
            ozet(&["--konum", "line", "a.log"]).rapor.konum_turu,
            KonumTuru::Satir
        );
        // Dil yalnızca denetlenir
        assert!(matches!(ayir(&["--lang=EN", "a.log"]), Ok(Komut::Ozet(_))));
        assert_eq!(
            hata(&["--dil", "de", "a.log"]).to_string(),
            "--dil için geçersiz değer \"de\": şunlardan biri olmalı: tr, en"
        );
        assert_eq!(
            hata(&["--lang"]),
            SecenekHatasi::DegerEksik("--lang".to_owned())
        );
        // Yardım ve sürüm de
        assert!(matches!(ayir(&["--help"]), Ok(Komut::Yardim)));
        assert!(matches!(ayir(&["--version"]), Ok(Komut::Surum)));
    }

    #[test]
    fn dil_argumanlardan_ayristirmadan_once_bulunur() {
        let bul = |argumanlar: &[&str]| {
            let argumanlar: Vec<OsString> = argumanlar.iter().map(OsString::from).collect();
            dil_bul(&argumanlar)
        };
        assert_eq!(bul(&["a.log"]), None);
        assert_eq!(bul(&["--dil", "en", "a.log"]), Some(Lang::En));
        assert_eq!(bul(&["a.log", "--lang=en"]), Some(Lang::En));
        assert_eq!(bul(&["--dıl", "EN"]), Some(Lang::En));
        // Sonuncusu geçerli; tanınmayan değer yok sayılır (ayrıştırıcı hata verir)
        assert_eq!(bul(&["--dil", "en", "--dil", "tr"]), Some(Lang::Tr));
        assert_eq!(bul(&["--dil", "en", "--dil", "de"]), Some(Lang::En));
        assert_eq!(bul(&["--dil", "de"]), None);
        // Değersiz seçenek ve `--`'dan sonrası
        assert_eq!(bul(&["--dil"]), None);
        assert_eq!(bul(&["--", "--dil", "en"]), None);
        // Ayrıştırma hatası seçilen dilde yazılır: hata dilden önce gelse de
        let _dil = lang::scoped(bul(&["--esk", "1", "--lang", "en", "a.log"]).unwrap());
        assert_eq!(
            hata(&["--esk", "1", "--lang", "en", "a.log"]).to_string(),
            "unknown option: --esk (did you mean --esik?)"
        );
    }

    #[test]
    fn hata_mesajlari_ingilizce() {
        let _dil = lang::scoped(Lang::En);
        for (argumanlar, beklenen) in [
            (
                &["--treshold", "a.log"][..],
                "unknown option: --treshold (did you mean --threshold?)",
            ),
            (&["--quiet", "a.log"], "unknown option: --quiet"),
            (&["a.log", "--top"], "--top needs a value"),
            (&["--all=yes", "a.log"], "--all does not take a value"),
            (
                &["--threshold", "1.5", "a.log"],
                "invalid value \"1.5\" for --threshold: must be a number between 0 and 1 (e.g. 0.7)",
            ),
            (
                &["--top", "0", "a.log"],
                "invalid value \"0\" for --top: must be a whole number of at least 1 (for the whole table: --all)",
            ),
            (
                &["--sort", "x", "a.log"],
                "invalid value \"x\" for --sort: must be one of: severity, count, newest, users",
            ),
            (
                &["--format", "xml", "a.log"],
                "invalid value \"xml\" for --format: must be one of: text, json, markdown, html",
            ),
            (
                &["--location", "x", "a.log"],
                "invalid value \"x\" for --location: must be one of: method, line",
            ),
            (
                &["--level", "x", "a.log"],
                "invalid value \"x\" for --level: must be one of: debug, info, notice, warning, error, critical, alert, emergency",
            ),
            (
                &["--compare", "25:00", "a.log"],
                "invalid value \"25:00\" for --compare: must be a valid date or time, or release (e.g. 15:00, 15:00:30, 2026-10-24, \"2026-10-24 15:00\")",
            ),
            (
                &["--since", "x", "a.log"],
                "invalid value \"x\" for --since: must be a valid date or time (e.g. 15:00, 2026-10-24, \"2026-10-24 15:00\")",
            ),
            (
                &["--timezone", "3", "a.log"],
                "invalid value \"3\" for --timezone: must be a time zone offset (e.g. +03:00, -05:30, +0530, Z; at most ±23:59)",
            ),
            (
                &["--last", "2 hours", "a.log"],
                "invalid value \"2 hours\" for --last: must be a duration (e.g. 30m, 2h, 1d, 1h30m; units: s, m, h, d)",
            ),
            (
                &["--watch", "--interval", "50ms", "a.log"],
                "invalid value \"50ms\" for --interval: must be a duration between 100 ms and 1 h (e.g. 500ms, 2s, 1m; units: ms, s, m, h, d)",
            ),
            (
                &["--spikes", "0", "a.log"],
                "invalid value \"0\" for --spikes: must be a number of minutes between 1 and 1440 (e.g. 1, 5, 60)",
            ),
            (
                &["--lang", "de", "a.log"],
                "invalid value \"de\" for --lang: must be one of: tr, en",
            ),
            (&[], "no log file given"),
            (&[""], "the file name cannot be empty"),
            // Türkçe adla yazılan seçenekler de İngilizce adlarıyla anılır
            (
                &["--son", "1sa", "--baslangic", "15:00", "a.log"],
                "--last and --since cannot be used together",
            ),
            (
                &["--aralik", "1sn", "a.log"],
                "--interval can only be used with --watch",
            ),
            (
                &["--watch", "--format", "json", "a.log"],
                "--format json cannot be used with --watch: watching is only in the text format",
            ),
            (
                &["--izle", "-k", "15:00", "a.log"],
                "--compare cannot be used with --watch: a watched log keeps growing; run without --watch to compare",
            ),
            (
                &["--pattern", "(?P<zaman>x)", "a.log"],
                "invalid value \"(?P<zaman>x)\" for --pattern: there is no (?P<message>...) group; the time and message groups are required",
            ),
            (
                &["--time-format", "H:i", "a.log"],
                "invalid value \"H:i\" for --time-format: the time format has no year, month and day; year (Y), month (m), day (d), hour (H) and minute (i) are required, or a Unix time (U)",
            ),
            (
                &["--time-format", "Y-m-d h:i", "a.log"],
                "invalid value \"Y-m-d h:i\" for --time-format: a 12-hour clock (h, g) cannot be read without an AM/PM marker (A or a)",
            ),
        ] {
            assert_eq!(hata(argumanlar).to_string(), beklenen, "{argumanlar:?}");
        }
        assert_eq!(kullanim(), "Usage: veylog [OPTIONS] <log-file>...");
        // Eşit yakınlıkta seçili dildeki ad önerilir: "--sor" hem --son hem --sort'a bir harf
        assert_eq!(oneri_bul("--sor"), Some("--sort"));
        let _turkce = lang::scoped(Lang::Tr);
        assert_eq!(oneri_bul("--sor"), Some("--son"));
    }

    #[test]
    fn ingilizce_yardim_metni() {
        let _dil = lang::scoped(Lang::En);
        let metin = yardim_metni();
        assert!(metin.starts_with("veylog "), "{metin}");
        assert!(metin.contains("Usage: veylog [OPTIONS] <log-file>..."));
        // Her seçeneğin İngilizce adı yazılır; Türkçe harf yoktur
        for &(_, ingilizce) in &OPTION_NAMES {
            assert!(metin.contains(&format!("{ingilizce} ")), "{ingilizce}");
        }
        assert!(
            !metin.contains(|harf| "çğıöşüÇĞİÖŞÜ".contains(harf)),
            "{metin}"
        );
        // Varsayılanlar ve değer adları İngilizce; ondalık noktayla
        for parca in [
            "[default: 0.7]",
            "[default: method]",
            "[default: severity]",
            "[default: text]",
            "[default: 2 s]",
            "between 100 ms and\n                          1 h.",
            "WARNING and above",
            "1 to 1440 minutes",
            "VEYLOG_LANG (or VEYLOG_DIL)",
            "[default: en]",
            "\nTurkish: veylog --lang tr --help (or VEYLOG_LANG=tr)\n",
        ] {
            assert!(metin.contains(parca), "{parca}");
        }
        for siralama in Siralama::HEPSI {
            assert!(metin.contains(siralama.ingilizce_ad()), "{siralama:?}");
            assert!(metin.contains(siralama.aciklama()), "{siralama:?}");
        }
        for tur in KonumTuru::HEPSI {
            assert!(metin.contains(tur.aciklama()), "{tur:?}");
        }
        // Türkçe yardımda bütün Türkçe adlar ve İngilizce yardımın yolu
        drop(_dil);
        let metin = yardim_metni();
        for &(turkce, _) in &OPTION_NAMES {
            let sonra = [' ', '\n'].map(|ayrac| format!("{turkce}{ayrac}"));
            assert!(sonra.iter().any(|ad| metin.contains(ad)), "{turkce}");
        }
        assert!(metin.contains("English: veylog --lang en --help (or VEYLOG_LANG=en)\n"));
        assert!(metin.contains("[varsayılan: en]"));
    }

    #[cfg(unix)]
    #[test]
    fn utf8_olmayan_dosya_adi_kabul_edilir() {
        use std::os::unix::ffi::OsStringExt;
        let ad = OsString::from_vec(b"bozuk-\xff.log".to_vec());
        let secenekler = match ayristir([ad.clone()]) {
            Ok(Komut::Ozet(secenekler)) => *secenekler,
            diger => panic!("özet bekleniyordu, gelen: {diger:?}"),
        };
        assert_eq!(secenekler.dosya, PathBuf::from(ad));
    }
}
