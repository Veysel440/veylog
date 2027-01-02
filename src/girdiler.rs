//! Birden çok log dosyasını tek bir log gibi okumak için gerekenler: adların çözülmesi,
//! dosyaların sırası ve sonradan yeniden açılmaları.
//!
//! ```text
//! veylog storage/logs/laravel-*.log
//! veylog laravel-2026-10-23.log laravel-2026-10-24.log
//! zcat laravel-2026-10-23.log.gz | veylog - laravel-2026-10-24.log
//! ```
//!
//! Dosya adındaki `*` ve `?` burada da genişletilir: Windows'un kabukları (cmd, PowerShell)
//! deseni programa olduğu gibi verir. Unix kabukları kendileri genişletir; sonuç aynıdır.
//!
//! Dosyalar ilk kayıtlarının zamanına göre sıralanır, yazıldıkları sıraya göre değil: Drain
//! kayıtların sırasına bağlıdır, rapor adların sırasıyla (ya da kabuğun dilinin harf sırasıyla)
//! değişmesin. Her dosya kendi başına okunur: bir dosyanın sonundaki yarım satır sonrakinin ilk
//! satırıyla birleşmez, bir dosyanın başındaki sahipsiz satırlar önceki dosyanın son kaydına
//! eklenmez (`cat a.log b.log | veylog -` ile fark budur).
//!
//! İçinde birden çok dosya olan bir arşiv (zip, tar), o dosyalar tek tek verilmiş gibidir.

use std::cmp::Ordering;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::acici::{self, Akis, ArsivUyesi};
use crate::datetime::{TimeZone, ZoneConverter};
use crate::lang::{self, Lang};
use crate::okuyucu;
use crate::rapor::gorunur;
use crate::saatli::gunleri_bul;
use crate::satir_bicimi::SatirBicimi;
use crate::{
    GeciciDosya, Hata, TAMPON, dosyayi_ac, duz_dosya_mi, saatli_notu, simdi, son_yazma,
    standart_girdi_adi,
};

/// Bir ada uyan dosya yok ya da klasör okunamadı.
#[derive(Debug)]
pub enum AdHatasi {
    EslesenYok(PathBuf),
    Klasor(PathBuf, io::Error),
}

impl std::fmt::Display for AdHatasi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let goster = |yol: &Path| gorunur(&yol.display().to_string()).into_owned();
        match (self, lang::current()) {
            (AdHatasi::EslesenYok(desen), Lang::Tr) => {
                write!(f, "{} desenine uyan dosya yok", goster(desen))
            }
            (AdHatasi::EslesenYok(desen), Lang::En) => {
                write!(f, "no file matches {}", goster(desen))
            }
            (AdHatasi::Klasor(klasor, hata), Lang::Tr) => {
                write!(f, "{} klasörü okunamadı: {hata}", goster(klasor))
            }
            (AdHatasi::Klasor(klasor, hata), Lang::En) => {
                write!(f, "cannot read the directory {}: {hata}", goster(klasor))
            }
        }
    }
}

/// Verilen adların gösterdiği dosyalar: desenler genişletilmiş, aynı dosyanın yinelenen adları
/// atılmış olarak. Tek tek yazılan adların var olup olmadığına bakılmaz; açılırken anlaşılır.
pub fn coz(adlar: &[PathBuf]) -> Result<Vec<PathBuf>, AdHatasi> {
    let mut dosyalar = Vec::new();
    for ad in adlar {
        if desen_mi(ad) {
            dosyalar.extend(genislet(ad)?);
        } else {
            dosyalar.push(ad.clone());
        }
    }
    // Aynı dosya iki kez sayılmasın: `laravel.log laravel*.log`
    let mut gorulen = Vec::with_capacity(dosyalar.len());
    dosyalar.retain(|dosya| {
        let kimlik = fs::canonicalize(dosya).unwrap_or_else(|_| dosya.clone());
        let yeni = !gorulen.contains(&kimlik);
        if yeni {
            gorulen.push(kimlik);
        }
        yeni
    });
    Ok(dosyalar)
}

/// Dosya adında `*` ya da `?` var mı? Unix'te bunlar bir adda da geçebilir: o adla bir dosya
/// varsa desen değildir.
fn desen_mi(yol: &Path) -> bool {
    yol.file_name()
        .and_then(|ad| ad.to_str())
        .is_some_and(|ad| ad.contains(['*', '?']))
        && fs::symlink_metadata(yol).is_err()
}

/// Desene uyan dosyalar, adlarına göre sıralı. Klasörler atlanır; adı noktayla başlayanlar,
/// desen de noktayla başlamıyorsa, kabuklardaki gibi atlanır.
fn genislet(desen: &Path) -> Result<Vec<PathBuf>, AdHatasi> {
    let ad_deseni = desen
        .file_name()
        .and_then(|ad| ad.to_str())
        .expect("desen_mi adı denetledi");
    let klasor = desen
        .parent()
        .filter(|klasor| !klasor.as_os_str().is_empty());
    let okunan = klasor.unwrap_or(Path::new("."));
    let hatali = |hata| AdHatasi::Klasor(okunan.to_owned(), hata);
    let mut dosyalar = Vec::new();
    for girdi in fs::read_dir(okunan).map_err(hatali)? {
        let ad = girdi.map_err(hatali)?.file_name();
        let metin = ad.to_string_lossy();
        if (metin.starts_with('.') && !ad_deseni.starts_with('.')) || !uyar(ad_deseni, &metin) {
            continue;
        }
        let yol = klasor.map_or_else(|| PathBuf::from(&ad), |klasor| klasor.join(&ad));
        if !yol.is_dir() {
            dosyalar.push(yol);
        }
    }
    if dosyalar.is_empty() {
        return Err(AdHatasi::EslesenYok(desen.to_owned()));
    }
    dosyalar.sort();
    Ok(dosyalar)
}

/// Ad desene uyuyor mu? `*` herhangi bir (boş da olabilen) dizi, `?` tek bir karakterdir.
/// Windows'ta dosya adları büyük/küçük harf ayırmaz.
fn uyar(desen: &str, ad: &str) -> bool {
    let harfler = |metin: &str| -> Vec<char> {
        if cfg!(windows) {
            metin.chars().flat_map(char::to_lowercase).collect()
        } else {
            metin.chars().collect()
        }
    };
    let (desen, ad) = (harfler(desen), harfler(ad));
    let (mut d, mut a) = (0, 0);
    // Son `*`ın yeri ve onun şimdilik nereye kadar uzandığı: uymazsa bir karakter daha alır
    let mut yildiz: Option<(usize, usize)> = None;
    while a < ad.len() {
        match desen.get(d) {
            Some('*') => {
                yildiz = Some((d, a));
                d += 1;
            }
            Some(&harf) if harf == '?' || harf == ad[a] => {
                d += 1;
                a += 1;
            }
            _ => {
                let Some((yeri, sonu)) = yildiz else {
                    return false;
                };
                yildiz = Some((yeri, sonu + 1));
                d = yeri + 1;
                a = sonu + 1;
            }
        }
    }
    desen[d..].iter().all(|&harf| harf == '*')
}

/// Okunacak bir dosya: diskte ya da bir arşivin içinde.
#[derive(Debug)]
pub struct Secilen {
    pub yol: PathBuf,
    uye: Option<ArsivUyesi>,
}

/// İçinde birden çok dosya olan arşivlerin yerine içlerindeki dosyaları koyar. Açılamayan ya da
/// bozuk bir dosya olduğu gibi kalır; hatası okunurken bildirilir.
pub fn arsivleri_ac(dosyalar: Vec<PathBuf>) -> Vec<Secilen> {
    let mut secilenler = Vec::with_capacity(dosyalar.len());
    for yol in dosyalar {
        // Bir borunun ilk baytları okunursa kaybolur
        let duz = yol.as_os_str() != "-" && fs::metadata(&yol).is_ok_and(|bilgi| bilgi.is_file());
        let uyeler = duz
            .then_some(&yol)
            .and_then(|yol| acici::arsiv_uyeleri(dosyayi_ac(yol).ok()?).ok()?)
            .filter(|uyeler| uyeler.len() > 1);
        match uyeler {
            Some(uyeler) => secilenler.extend(uyeler.into_iter().map(|uye| Secilen {
                yol: yol.clone(),
                uye: Some(uye),
            })),
            None => secilenler.push(Secilen { yol, uye: None }),
        }
    }
    secilenler
}

/// Okunacak bir girdi.
pub struct Girdi {
    /// Raporda ve mesajlarda gösterilecek adı.
    pub ad: String,
    /// Satırlarının biçimi, dosyanın tarihiyle.
    pub bicim: SatirBicimi,
    kaynak: Kaynak,
}

enum Kaynak {
    /// Diskteki bir dosya. Yeniden okunacağı zaman yeniden açılır: günlük bir logun yüzlerce
    /// dosyası aynı anda açık kalmasın.
    Dosya(PathBuf),
    /// Bir arşivin içindeki dosya.
    Uye(PathBuf, ArsivUyesi),
    /// Bir borunun ya da standart girdinin kopyası: bir kez okunabildikleri için baştan
    /// kopyalanırlar.
    Kopya(GeciciDosya),
}

impl Girdi {
    /// Girdiyi baştan okumak için açar.
    pub fn ac(&self) -> io::Result<Akis> {
        let dosya = match &self.kaynak {
            Kaynak::Dosya(yol) => dosyayi_ac(yol)?,
            Kaynak::Uye(yol, uye) => return uye.ac(|| dosyayi_ac(yol), self.bicim.desenli()),
            Kaynak::Kopya(gecici) => {
                let mut dosya = gecici.dosya().try_clone()?;
                dosya.seek(SeekFrom::Start(0))?;
                dosya
            }
        };
        Akis::ac(dosya, self.bicim.desenli())
    }
}

/// Dosyaları okunacakları sırada verir: ilk kayıtlarının zamanına göre. Hiç kaydı olmayanlar
/// sona gider; zamanı aynı olanlar verildikleri sıradadır. Hata, hangi girdide olduğuyla döner.
pub fn hazirla(
    dosyalar: &[Secilen],
    bicim: &SatirBicimi,
    dilim: Option<TimeZone>,
) -> Result<Vec<Girdi>, (Hata, String)> {
    let mut cevirici = ZoneConverter::new(dilim);
    let mut girdiler = Vec::with_capacity(dosyalar.len());
    for Secilen { yol: dosya, uye } in dosyalar {
        let standart = dosya.as_os_str() == "-";
        let ad = match uye {
            _ if standart => standart_girdi_adi().to_owned(),
            Some(uye) => format!("{}/{}", dosya.display(), uye.ad()),
            None => dosya.display().to_string(),
        };
        let ad = bicim.gizle(&ad).into_owned();
        let sonuc = (|| {
            let mut tarih = simdi();
            let kaynak = if standart {
                Kaynak::Kopya(kopyala(&mut io::stdin().lock())?)
            } else if let Some(uye) = uye {
                Kaynak::Uye(dosya.clone(), uye.clone())
            } else {
                let mut acik = dosyayi_ac(dosya).map_err(Hata::Okuma)?;
                if duz_dosya_mi(&acik) {
                    tarih = son_yazma(&acik);
                    Kaynak::Dosya(dosya.clone())
                } else {
                    Kaynak::Kopya(kopyala(&mut acik)?)
                }
            };
            let mut girdi = Girdi {
                ad: ad.clone(),
                bicim: bicim.tarihli(tarih),
                kaynak,
            };
            let acik = girdi.ac().map_err(Hata::Okuma)?;
            if let Some(tarih) = acik.tarih() {
                girdi.bicim = bicim.tarihli(tarih);
            }
            let mut acik = acik;
            if let Some(gunler) = gunleri_bul(&mut acik, &girdi.bicim).map_err(Hata::Okuma)? {
                eprintln!("{}", saatli_notu(&gorunur(&ad), &gunler));
                girdi.bicim = girdi.bicim.gunlu(Arc::new(gunler));
            }
            acik.seek(SeekFrom::Start(0)).map_err(Hata::Okuma)?;
            let ilk = okuyucu::ilk_zaman(acik, &girdi.bicim, &mut cevirici).map_err(Hata::Okuma)?;
            Ok((ilk, girdi))
        })();
        girdiler.push(sonuc.map_err(|hata| (hata, ad))?);
    }
    // Kararlı sıralama: eşitlerin sırası korunur
    girdiler.sort_by(|(a, _), (b, _)| match (a, b) {
        (Some(a), Some(b)) => a.cmp(b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    });
    Ok(girdiler.into_iter().map(|(_, girdi)| girdi).collect())
}

/// Bir kez okunabilen bir akışı geçici bir dosyaya kopyalar.
fn kopyala(akis: &mut impl Read) -> Result<GeciciDosya, Hata> {
    let gecici = GeciciDosya::olustur().map_err(Hata::Kopya)?;
    let mut tampon = vec![0; TAMPON];
    loop {
        // `io::copy` okuma ve yazma hatasını ayırt ettirmez
        let okunan = match akis.read(&mut tampon) {
            Ok(0) => return Ok(gecici),
            Ok(okunan) => okunan,
            Err(hata) if hata.kind() == io::ErrorKind::Interrupted => continue,
            Err(hata) => return Err(Hata::Okuma(hata)),
        };
        io::Write::write_all(&mut gecici.dosya(), &tampon[..okunan]).map_err(Hata::Kopya)?;
    }
}

/// Birden çok girdinin raporundaki adı: tek bir desen yazıldıysa desen ve dosya sayısı, yoksa
/// yalnızca sayı.
pub fn basligi(adlar: &[PathBuf], sayi: usize, dil: Lang) -> String {
    let sayi = match dil {
        Lang::Tr => format!("{sayi} dosya"),
        Lang::En => format!("{sayi} files"),
    };
    match adlar {
        [desen] => format!("{} ({sayi})", desen.display()),
        _ => sayi,
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn desen_ada_uyar() {
        for (desen, ad, beklenen) in [
            ("laravel-*.log", "laravel-2026-10-24.log", true),
            ("laravel-*.log", "laravel-.log", true),
            ("laravel-*.log", "laravel.log", false),
            ("laravel-*.log", "laravel-2026-10-24.log.gz", false),
            ("laravel-*.log", "laravel-a.log.log", true),
            ("*", "her şey", true),
            ("**", "", true),
            ("?.log", "ş.log", true),
            ("?.log", ".log", false),
            ("laravel-2026-10-2?.log", "laravel-2026-10-24.log", true),
            ("*a*b*c", "xxaxxbxxabc", true),
            ("*a*b*c", "xxaxxcxxb", false),
            ("", "a", false),
        ] {
            assert_eq!(uyar(desen, ad), beklenen, "{desen} {ad}");
        }
        assert_eq!(uyar("LARAVEL-*.log", "laravel-1.LOG"), cfg!(windows));
        // Çok yıldızlı bir desen üstel süre almaz
        assert!(!uyar(&"*a".repeat(50), &"a".repeat(49)));
    }

    #[test]
    fn adlar_cozulur_ve_yinelenenler_atilir() {
        let klasor = std::env::temp_dir().join(format!("veylog-{}-girdiler", std::process::id()));
        fs::create_dir_all(klasor.join("laravel-klasor.log")).unwrap();
        for ad in ["laravel-2.log", "laravel-1.log", ".laravel-3.log", "a.txt"] {
            fs::write(klasor.join(ad), "").unwrap();
        }
        let yol = |ad: &str| klasor.join(ad);
        assert_eq!(
            coz(&[yol("laravel-2.log"), yol("*.log"), yol("yok.log")]).unwrap(),
            [yol("laravel-2.log"), yol("laravel-1.log"), yol("yok.log")]
        );
        // Klasörün içinden başka bir yazımla da aynı dosyadır
        assert_eq!(
            coz(&[yol("a.txt"), klasor.join(".").join("a.txt")]).unwrap(),
            [yol("a.txt")]
        );
        let hata = coz(&[yol("*.gz")]).unwrap_err();
        assert!(
            matches!(&hata, AdHatasi::EslesenYok(desen) if *desen == yol("*.gz")),
            "{hata}"
        );
        let hata = coz(&[yol("yok").join("*.log")]).unwrap_err();
        assert!(matches!(hata, AdHatasi::Klasor(..)), "{hata}");
        fs::remove_dir_all(&klasor).unwrap();
    }

    #[test]
    fn baslik_deseni_ya_da_sayiyi_yazar() {
        let desen = [PathBuf::from("logs/laravel-*.log")];
        assert_eq!(basligi(&desen, 3, Lang::Tr), "logs/laravel-*.log (3 dosya)");
        let adlar = ["a.log", "b.log"].map(PathBuf::from);
        assert_eq!(basligi(&adlar, 2, Lang::En), "2 files");
    }
}
