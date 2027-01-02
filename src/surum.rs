//! Logu hangi sürümün yazdığı ve yenisine ne zaman geçildiği (`--karsilastir surum`).
//!
//! Sıfır kesintili dağıtım araçları (Capistrano, Deployer, Envoyer) her sürümü ayrı bir klasöre koyar,
//! `current` bağlantısını ona çevirir. PHP dosyaların yolunu bağlantıları çözülmüş olarak verir: yığın
//! izinde `current` değil, sürümün klasörü yazar (`/srv/magaza/releases/42/app/Sepet.php`).
//!
//! **Geçiş.** Klasörlerin adı bir zaman (Capistrano) ya da sıra numarasıdır (Deployer): aynı yerdekilerden
//! sayısı en büyük olanı yenidir. İlk kaydı T, ötekilerin T'den önceki son kaydı X olsun. X'te eski sürüm
//! çalışıyordu, T'de yenisi çalışıyor. Sürüm yalnızca yığın izi olan kayıtlarda yazdığı için geçişin aradaki
//! hangi anda olduğu bilinmez; karşılaştırma o aralıktaki kayıtları iki yarıya da katmaz (`karsilastirma`).
//!
//! Yeniyi ilk kaydının zamanı göstermez: log dağıtımdan sonra başlıyorsa, yeniden başlatılmamış bir kuyruk
//! işçisinin ilk kaydı yeni sürümünkinden sonradır.
//!
//! T ancak logun sonunda belli olur. Eski bir sürüm T'den sonra da yazmışsa (yeniden başlatılmamış bir
//! kuyruk işçisi, daha dağıtılmamış bir sunucu) X'i bulmak için log bir kez daha okunur.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt;

use crate::datetime::{DateTime, TimeZone, ZoneConverter};
use crate::filtre::CozulmusFiltre;
use crate::kayit::{Kayit, KayitAlici, KayitBilgisi};
use crate::lang::{self, Lang};
use crate::parmak_izi::Istisna;

/// Bundan çok sürümü olan bir logda geçiş aranmaz: bellek logun boyuyla büyümesin.
const EN_COK_SURUM: usize = 100_000;

/// Bir sürümden yenisine geçiş.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gecis {
    /// Sürümlerin durduğu klasör: `/srv/magaza/releases`. Güvenli raporda None.
    pub klasor: Option<String>,
    pub eski: String,
    pub yeni: String,
    /// Yeninin ilk kaydından önce eski bir sürümden gelen son kayıt.
    pub eskinin_sonu: DateTime,
    pub yeninin_ilki: DateTime,
    /// Yeninin ilk kaydından sonra da yazan eski sürümler; son kaydı en geç olan başta.
    pub surenler: Vec<Suren>,
}

/// Yenisinden sonra da yazan eski bir sürüm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suren {
    pub ad: String,
    /// Yeninin ilk kaydından sonraki kayıtları.
    pub adet: usize,
    pub son: DateTime,
}

impl Gecis {
    /// Adların her birini `gizle`nin verdiğiyle değiştirir.
    pub fn gizle(&mut self, gizle: impl Fn(&str) -> String) {
        let surenler = self.surenler.iter_mut().map(|suren| &mut suren.ad);
        let adlar = self
            .klasor
            .iter_mut()
            .chain([&mut self.eski, &mut self.yeni]);
        for ad in adlar.chain(surenler) {
            *ad = gizle(ad);
        }
    }

    /// Adların yerine numaralar koyar: güvenli raporda logun yolları yazmaz (`safe`).
    pub fn adsizlastir(mut self) -> Gecis {
        let mut adlar = vec![self.eski, self.yeni];
        let mut numara = |ad: String| {
            let sira = adlar.iter().position(|bilinen| *bilinen == ad);
            let sira = sira.unwrap_or_else(|| {
                adlar.push(ad);
                adlar.len() - 1
            });
            format!("<RELEASE-{}>", sira + 1)
        };
        self.surenler = (self.surenler.into_iter())
            .map(|suren| Suren {
                ad: numara(suren.ad),
                ..suren
            })
            .collect();
        Gecis {
            klasor: None,
            eski: "<RELEASE-1>".to_owned(),
            yeni: "<RELEASE-2>".to_owned(),
            ..self
        }
    }
}

/// Logda geçiş bulunamadı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GecisYok {
    /// Hiçbir yığın izinde bir sürümün klasörü yazmıyor.
    SurumYazmiyor,
    /// Son sürüm bu, ondan önce yazmış daha eski bir sürüm yok.
    OncekiYok(String),
    /// `EN_COK_SURUM`den çok.
    CokSurum,
}

impl GecisYok {
    /// Güvenli rapor için: `Gecis::adsizlastir`.
    pub fn adsizlastir(self) -> GecisYok {
        match self {
            GecisYok::OncekiYok(_) => GecisYok::OncekiYok("<RELEASE-1>".to_owned()),
            neden => neden,
        }
    }
}

impl fmt::Display for GecisYok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self, lang::current()) {
            (GecisYok::SurumYazmiyor, Lang::Tr) => write!(
                f,
                "yığın izlerinde bir sürüm klasörü (releases/42/) yazmıyor"
            ),
            (GecisYok::SurumYazmiyor, Lang::En) => {
                write!(f, "no stack trace names a release folder (releases/42/)")
            }
            (GecisYok::OncekiYok(ad), Lang::Tr) => {
                write!(
                    f,
                    "yığın izlerinde {ad} sürümünden önce yazan bir sürüm yok"
                )
            }
            (GecisYok::OncekiYok(ad), Lang::En) => {
                write!(f, "no release in the stack traces wrote before {ad}")
            }
            (GecisYok::CokSurum, Lang::Tr) => {
                write!(f, "yığın izlerinde {EN_COK_SURUM} sürümden çoğu yazıyor")
            }
            (GecisYok::CokSurum, Lang::En) => {
                write!(f, "the stack traces name more than {EN_COK_SURUM} releases")
            }
        }
    }
}

/// Logdaki son geçiş. `oku`: logu baştan sona okuyup kayıtlarını alıcıya verir; en çok iki kez
/// çağrılır. `dilim`: raporun saat dilimi; None ise depodaki gibi logdan belirlenir. Filtrenin yalnızca
/// zaman sınırlarına bakılır: karşılaştırmanın yarıları da seviye filtresiyle kısalmaz.
pub fn gecisi_bul<H>(
    dilim: Option<TimeZone>,
    filtre: Option<CozulmusFiltre>,
    mut oku: impl FnMut(&mut dyn KayitAlici) -> Result<(), H>,
) -> Result<Result<Gecis, GecisYok>, H> {
    let mut surumler = Surumler::default();
    oku(&mut Okuyan {
        cevirici: ZoneConverter::new(dilim),
        filtre,
        alici: |kok: &str, zaman| surumler.ekle(kok, zaman),
    })?;
    let (mut gecis, suruyor) = match surumler.gecis() {
        Ok(bulunan) => bulunan,
        Err(neden) => return Ok(Err(neden)),
    };
    if suruyor {
        let mut surenler: BTreeMap<String, (usize, DateTime)> = BTreeMap::new();
        oku(&mut Okuyan {
            cevirici: ZoneConverter::new(dilim),
            filtre,
            alici: |kok: &str, zaman: DateTime| {
                let (klasor, ad) = bol(kok);
                if gecis.klasor.as_deref() != Some(klasor) || ad == gecis.yeni {
                    return;
                }
                if zaman < gecis.yeninin_ilki {
                    gecis.eskinin_sonu = gecis.eskinin_sonu.max(zaman);
                } else if zaman > gecis.yeninin_ilki {
                    let (adet, son) = surenler.entry(ad.to_owned()).or_insert((0, zaman));
                    *adet += 1;
                    *son = zaman.max(*son);
                }
            },
        })?;
        gecis.surenler = (surenler.into_iter())
            .map(|(ad, (adet, son))| Suren { ad, adet, son })
            .collect();
        gecis
            .surenler
            .sort_by(|a, b| b.son.cmp(&a.son).then_with(|| a.ad.cmp(&b.ad)));
    }
    Ok(Ok(gecis))
}

/// Yığın izinde bir sürümün klasörü yazan kayıtların klasörlerini ve zamanlarını verir.
struct Okuyan<A> {
    cevirici: ZoneConverter,
    filtre: Option<CozulmusFiltre>,
    alici: A,
}

impl<A: FnMut(&str, DateTime)> KayitAlici for Okuyan<A> {
    fn kayit(&mut self, kayit: &Kayit<'_>, _: KayitBilgisi) {
        // Raporun saat dilimi ilk dilimli kayıtla belirlenir: her kayıt çevrilir
        let (zaman, _) = self.cevirici.convert(kayit.zaman());
        if (self.filtre).is_some_and(|filtre| !filtre.zamana_uyar(zaman.epoch_seconds())) {
            return;
        }
        let istisna = Istisna::kayittan(kayit);
        let Some(kok) = istisna.as_ref().and_then(Istisna::dagitim) else {
            return;
        };
        // Windows'ta aynı yol iki ayraçla da yazılır
        let kok = if kok.contains('\\') {
            Cow::Owned(kok.replace('\\', "/"))
        } else {
            Cow::Borrowed(kok)
        };
        (self.alici)(&kok, zaman);
    }
}

/// `/srv/magaza/releases/42/` → `/srv/magaza/releases`, `42`.
fn bol(kok: &str) -> (&str, &str) {
    let kok = kok.strip_suffix('/').unwrap_or(kok);
    kok.rsplit_once('/').unwrap_or(("", kok))
}

/// Adın sayı olarak sırası: 10, 9'dan; 20261024090000, 42'den sonra.
fn numarasi(ad: &str) -> (usize, &str) {
    let ad = ad.trim_start_matches('0');
    (ad.len(), ad)
}

/// Her sürümün ilk ve son kaydı.
#[derive(Default)]
struct Surumler {
    surumler: HashMap<String, (DateTime, DateTime)>,
    tasti: bool,
}

impl Surumler {
    fn ekle(&mut self, kok: &str, zaman: DateTime) {
        if let Some((ilk, son)) = self.surumler.get_mut(kok) {
            *ilk = zaman.min(*ilk);
            *son = zaman.max(*son);
        } else if self.surumler.len() < EN_COK_SURUM {
            self.surumler.insert(kok.to_owned(), (zaman, zaman));
        } else {
            self.tasti = true;
        }
    }

    /// Son geçiş ve eski bir sürümün ondan sonra da yazıp yazmadığı. Yazmışsa `eskinin_sonu` daha kesin
    /// değildir: eski bir sürümün geçişten önceki bir kaydı, belki sonuncusu değil.
    fn gecis(&self) -> Result<(Gecis, bool), GecisYok> {
        if self.tasti {
            return Err(GecisYok::CokSurum);
        }
        struct Surum<'a> {
            klasor: &'a str,
            ad: &'a str,
            ilk: DateTime,
            son: DateTime,
        }
        let mut surumler: Vec<Surum> = (self.surumler.iter())
            .map(|(kok, &(ilk, son))| {
                let (klasor, ad) = bol(kok);
                Surum {
                    klasor,
                    ad,
                    ilk,
                    son,
                }
            })
            .collect();
        surumler.sort_by_key(|surum| (surum.klasor, numarasi(surum.ad)));
        let gecis = surumler
            .chunk_by(|a, b| a.klasor == b.klasor)
            .filter_map(|ayni_yerde| {
                let (yeni, otekiler) = ayni_yerde.split_last()?;
                let eski = otekiler.iter().rfind(|surum| surum.ilk < yeni.ilk)?;
                Some((eski, yeni, otekiler))
            })
            .max_by_key(|(_, yeni, _)| yeni.ilk);
        let Some((eski, yeni, otekiler)) = gecis else {
            let yeniler = (surumler.chunk_by(|a, b| a.klasor == b.klasor))
                .filter_map(|surumler| surumler.last());
            let son = yeniler.max_by_key(|surum| surum.ilk);
            return Err(son.map_or(GecisYok::SurumYazmiyor, |surum| {
                GecisYok::OncekiYok(surum.ad.to_owned())
            }));
        };
        let once_bilinen = |surum: &Surum| {
            if surum.son < yeni.ilk {
                surum.son
            } else {
                surum.ilk
            }
        };
        let eskinin_sonu = (otekiler.iter())
            .map(once_bilinen)
            .filter(|&zaman| zaman < yeni.ilk)
            .max();
        let gecis = Gecis {
            klasor: Some(yeni.klasor.to_owned()),
            eski: eski.ad.to_owned(),
            yeni: yeni.ad.to_owned(),
            eskinin_sonu: eskinin_sonu.unwrap_or(eski.ilk),
            yeninin_ilki: yeni.ilk,
            surenler: Vec::new(),
        };
        let suruyor = otekiler.iter().any(|surum| surum.son >= yeni.ilk);
        Ok((gecis, suruyor))
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::filtre::Filtre;
    use crate::kayit::Seviye;
    use crate::okuyucu;
    use crate::satir_bicimi::SatirBicimi;
    use std::io;

    /// Bir hata kaydı; kök verildiyse yığın iziyle. Saat 24 Ekim'dedir.
    fn kayit(saat: &str, kok: &str) -> String {
        let bas = format!("[2026-10-24 {saat}] production.ERROR: Durdu");
        if kok.is_empty() {
            return format!("{bas}\n");
        }
        format!(
            r#"{bas} {{"exception":"[object] (RuntimeException(code: 0): Durdu at {kok}vendor/laravel/x.php:5)
[stacktrace]
#0 {kok}app/Sepet.php(12): App\\Sepet->al()
#1 {{main}}
"}}
"#
        )
    }

    fn log(kayitlar: &[(&str, &str)]) -> String {
        (kayitlar.iter().map(|(saat, kok)| kayit(saat, kok))).collect()
    }

    /// Geçiş ve logun kaç kez okunduğu.
    fn bul(
        metin: &str,
        dilim: Option<TimeZone>,
        filtre: Option<CozulmusFiltre>,
    ) -> (Result<Gecis, GecisYok>, usize) {
        let (bicim, mut okuma) = (SatirBicimi::default(), 0);
        let gecis = gecisi_bul(dilim, filtre, |alici| -> io::Result<()> {
            okuma += 1;
            okuyucu::oku(metin.as_bytes(), &bicim, alici).map(drop)
        });
        (gecis.unwrap(), okuma)
    }

    fn an(saat: &str) -> DateTime {
        DateTime::from_record(&format!("2026-10-24 {saat}"))
    }

    const ESKI: &str = "/srv/magaza/releases/41/";
    const YENI: &str = "/srv/magaza/releases/42/";

    fn beklenen(eskinin_sonu: &str, yeninin_ilki: &str) -> Gecis {
        Gecis {
            klasor: Some("/srv/magaza/releases".to_owned()),
            eski: "41".to_owned(),
            yeni: "42".to_owned(),
            eskinin_sonu: an(eskinin_sonu),
            yeninin_ilki: an(yeninin_ilki),
            surenler: Vec::new(),
        }
    }

    #[test]
    fn gecis_eskinin_son_yeninin_ilk_kaydi_arasindadir() {
        let mut kayitlar = [
            ("10:00:00", ESKI),
            ("10:05:00", ""),
            ("10:10:00", ESKI),
            ("10:20:00", ""),
            ("10:30:00", YENI),
            ("10:40:00", YENI),
        ];
        // Kayıtların logdaki sırası değil zamanı önemlidir
        for _ in 0..2 {
            // Eskisi geçişten sonra yazmadıysa log bir kez okunur
            assert_eq!(
                bul(&log(&kayitlar), None, None),
                (Ok(beklenen("10:10:00", "10:30:00")), 1)
            );
            kayitlar.reverse();
        }
    }

    #[test]
    fn eski_surum_yazmayi_surdururse_log_bir_kez_daha_okunur() {
        let metin = log(&[
            ("10:00:00", "/srv/magaza/releases/40/"),
            ("10:10:00", ESKI),
            ("10:25:00", ESKI),
            ("10:30:00", YENI),
            // Aynı saniyedeki iki yarıdan hiçbirine ait değildir
            ("10:30:00", ESKI),
            ("10:31:00", "/srv/magaza/releases/40/"),
            ("10:35:00", YENI),
            ("12:00:00", ESKI),
            ("12:00:00", ESKI),
            // Başka bir uygulama
            ("12:30:00", "/srv/yonetim/releases/3/"),
        ]);
        let suren = |ad: &str, adet, son| Suren {
            ad: ad.to_owned(),
            adet,
            son: an(son),
        };
        let beklenen = Gecis {
            surenler: vec![suren("41", 2, "12:00:00"), suren("40", 1, "10:31:00")],
            ..beklenen("10:25:00", "10:30:00")
        };
        assert_eq!(bul(&metin, None, None), (Ok(beklenen), 2));
    }

    #[test]
    fn son_gecis_secilir() {
        // Arka arkaya dağıtımlar
        let metin = log(&[
            ("10:00:00", "/srv/magaza/releases/40/"),
            ("11:00:00", ESKI),
            ("12:00:00", YENI),
        ]);
        assert_eq!(
            bul(&metin, None, None).0,
            Ok(beklenen("11:00:00", "12:00:00"))
        );
        // İki uygulama aynı loga yazıyor: geçişi sonra olan; ötekinin kayıtları onun değildir
        let metin = log(&[
            ("10:00:00", "/srv/yonetim/releases/7/"),
            ("10:10:00", ESKI),
            ("10:20:00", "/srv/yonetim/releases/8/"),
            ("10:30:00", YENI),
            ("10:40:00", "/srv/yonetim/releases/7/"),
        ]);
        assert_eq!(
            bul(&metin, None, None),
            (Ok(beklenen("10:10:00", "10:30:00")), 1)
        );
        // Eskisine dönüldüyse yeni yine numarası büyük olandır
        let metin = log(&[
            ("10:00:00", ESKI),
            ("10:30:00", YENI),
            ("10:50:00", ESKI),
            ("11:00:00", ESKI),
        ]);
        let gecis = bul(&metin, None, None).0.unwrap();
        assert_eq!((gecis.eski.as_str(), gecis.yeni.as_str()), ("41", "42"));
        assert_eq!(
            (gecis.surenler[0].adet, gecis.surenler[0].son),
            (2, an("11:00:00"))
        );
        // Geride kalmış bir işçi de eskisinden sonra başlayabilir
        let metin = log(&[
            ("10:00:00", ESKI),
            ("10:30:00", "/srv/magaza/releases/9/"),
            ("10:40:00", YENI),
        ]);
        assert_eq!(
            bul(&metin, None, None).0,
            Ok(beklenen("10:30:00", "10:40:00"))
        );
        // Sıra numaralarından zamanlara geçen bir uygulama
        let metin = log(&[
            ("10:00:00", ESKI),
            ("10:30:00", "/srv/magaza/releases/20261024102000/"),
        ]);
        let gecis = bul(&metin, None, None).0.unwrap();
        assert_eq!(gecis.yeni, "20261024102000");
    }

    #[test]
    fn gecis_yoksa_nedeni_yazar() {
        let yok = |kayitlar: &[(&str, &str)]| {
            let (gecis, okuma) = bul(&log(kayitlar), None, None);
            assert_eq!(okuma, 1);
            gecis.unwrap_err()
        };
        assert_eq!(yok(&[]), GecisYok::SurumYazmiyor);
        // Klasörün adı sayı değil, ya da `releases`in altında değil
        let adsiz = [
            ("10:00:00", "/srv/magaza/releases/yeni/"),
            ("11:00:00", "/srv/41/"),
        ];
        assert_eq!(yok(&adsiz), GecisYok::SurumYazmiyor);
        let tek = [("10:00:00", YENI), ("11:00:00", YENI)];
        assert_eq!(yok(&tek), GecisYok::OncekiYok("42".to_owned()));
        // Log dağıtımdan sonra başlıyor, eskisinden kalan bir işçi sonra yazmış
        let kalan = [("10:00:00", YENI), ("10:30:00", ESKI), ("11:00:00", YENI)];
        assert_eq!(yok(&kalan), GecisYok::OncekiYok("42".to_owned()));
        // Eskisi yenisinden önce yazmamış
        let birlikte = [("10:00:00", YENI), ("10:00:00", ESKI)];
        assert_eq!(yok(&birlikte), GecisYok::OncekiYok("42".to_owned()));
        let iki_uygulama = [("10:00:00", ESKI), ("11:00:00", "/srv/yonetim/releases/3/")];
        assert_eq!(yok(&iki_uygulama), GecisYok::OncekiYok("3".to_owned()));

        for (neden, turkce, ingilizce) in [
            (
                GecisYok::SurumYazmiyor,
                "yığın izlerinde bir sürüm klasörü (releases/42/) yazmıyor",
                "no stack trace names a release folder (releases/42/)",
            ),
            (
                GecisYok::OncekiYok("42".to_owned()),
                "yığın izlerinde 42 sürümünden önce yazan bir sürüm yok",
                "no release in the stack traces wrote before 42",
            ),
            (
                GecisYok::CokSurum,
                "yığın izlerinde 100000 sürümden çoğu yazıyor",
                "the stack traces name more than 100000 releases",
            ),
        ] {
            assert_eq!(neden.to_string(), turkce);
            let _dil = lang::scoped(Lang::En);
            assert_eq!(neden.to_string(), ingilizce);
        }
    }

    #[test]
    fn surum_sayisi_sinirlidir() {
        let mut surumler = Surumler::default();
        for no in 0..EN_COK_SURUM {
            surumler.ekle(&format!("/srv/releases/{no}/"), an("10:00:00"));
        }
        surumler.ekle("/srv/releases/0/", an("09:00:00"));
        surumler.ekle("/srv/releases/99999/", an("11:00:00"));
        assert!(surumler.gecis().is_ok());
        surumler.ekle("/srv/releases/100000/", an("11:00:00"));
        assert_eq!(surumler.surumler.len(), EN_COK_SURUM);
        assert_eq!(surumler.gecis(), Err(GecisYok::CokSurum));
    }

    /// Kayıtların saatleri raporun saat dilimine çevrilir; zaman sınırlarının dışındaki kayıtlara
    /// bakılmaz, seviye filtresi ise geçişi değiştirmez.
    #[test]
    fn saat_dilimi_ve_filtre() {
        let metin = log(&[
            ("10:00:00", "/srv/magaza/releases/40/"),
            ("11:00:00", ESKI),
            ("12:00:00", YENI),
            ("13:00:00", "/srv/magaza/releases/43/"),
        ]);
        let coz = |filtre: Filtre| Some(filtre.coz(None).unwrap());
        let sinir = |saat: &str| crate::datetime::TimePoint::parse(&format!("2026-10-24 {saat}"));
        let zamanli = coz(Filtre {
            baslangic: sinir("10:30"),
            bitis: sinir("13:00"),
            ..Filtre::default()
        });
        assert_eq!(
            bul(&metin, None, zamanli).0,
            Ok(beklenen("11:00:00", "12:00:00"))
        );
        let seviyeli = coz(Filtre {
            seviye: Some(Seviye::Emergency),
            ..Filtre::default()
        });
        assert_eq!(bul(&metin, None, seviyeli), bul(&metin, None, None));

        let dilimli = (metin.replace("[2026-10-24 ", "[2026-10-24T"))
            .replace("] production", "+00:00] production");
        let (gecis, _) = bul(&dilimli, TimeZone::parse("+03:00"), None);
        let gecis = gecis.unwrap();
        assert_eq!(
            (gecis.eskinin_sonu, gecis.yeninin_ilki),
            (an("15:00:00"), an("16:00:00"))
        );
    }

    /// Sürüm yalnızca yığın izinden okunur: bağlantıyı çözmeyen bir yolda ya da mesajda geçen bir klasör
    /// sürüm değildir. İzin biçimi ve dili fark etmez.
    #[test]
    fn surum_her_yigin_izinden_okunur() {
        let laravel = |saat: &str| format!("[2026-10-24 {saat}] production.ERROR: Durdu");
        let genel = |saat: &str| format!("2026-10-24 {saat} ERROR odeme: Durdu");
        let izler: [fn(&str) -> String; 7] = [
            // Laravel, Windows'ta
            |no| {
                format!(
                    r#" {{"exception":"[object] (RuntimeException(code: 0): Durdu at D:\\site\\releases\\{no}\\app\\Sepet.php:12)"}}"#
                )
            },
            // Yalnızca vendor'ı görünen bir kayıt
            |no| {
                format!(
                    r#" {{"exception":"[object] (RuntimeException(code: 0): Durdu at /srv/releases/{no}/vendor/a/b.php:12)"}}"#
                )
            },
            // Sanal ortam sürümün klasöründe
            |no| {
                format!(
                    "\nTraceback (most recent call last):\n  File \"/srv/releases/{no}/odeme.py\", line 4, in al\n  File \"/srv/releases/{no}/venv/lib/python3.12/site-packages/x/api.py\", line 59, in get\nValueError: a"
                )
            },
            |no| format!(" (RuntimeError)\n/srv/releases/{no}/app/odeme.rb:42:in 'Odeme#al'"),
            |no| {
                format!(
                    "\nTypeError: a\n    at al (/srv/releases/{no}/src/odeme.js:4:7)\n    at b (/srv/releases/{no}/x.js:1:1)"
                )
            },
            |no| {
                format!(
                    "\nSystem.X: a\n   at Magaza.Odeme.Al() in D:\\releases\\{no}\\src\\Odeme.cs:line 4"
                )
            },
            |no| {
                format!(
                    "\npanic: a\n\ngoroutine 1 [running]:\nmagaza/odeme.Al(...)\n\t/srv/releases/{no}/odeme/odeme.go:42 +0x1d"
                )
            },
        ];
        for (sira, iz) in izler.iter().enumerate() {
            // Başka dillerin izine Laravel'inkinden başka bir biçimdeki kayıtlarda bakılır
            let bas = if sira < 2 { laravel } else { genel };
            let metin = format!(
                "{}{}\n{}{}\n",
                bas("10:00:00"),
                iz("41"),
                bas("11:00:00"),
                iz("42")
            );
            let (gecis, _) = bul(&metin, None, None);
            let gecis = gecis.unwrap_or_else(|neden| panic!("{sira}: {neden}\n{metin}"));
            let adlar = (gecis.eski.as_str(), gecis.yeni.as_str());
            assert_eq!(adlar, ("41", "42"), "{sira}");
            assert!(gecis.klasor.unwrap().ends_with("/releases"), "{sira}");
        }
        for mesaj in [
            "file /srv/releases/41/app/x.php is missing",
            r#"x {"exception":"[object] (RuntimeException(code: 0): x at /srv/current/app/Sepet.php:12)"}"#,
            r#"x {"url":"https://x.test/releases/41/app/x.php","exception":"[object] (RuntimeException(code: 0): x at /srv/app/Sepet.php:12)"}"#,
        ] {
            let metin = format!("[2026-10-24 10:00:00] production.ERROR: {mesaj}\n");
            assert_eq!(
                bul(&metin, None, None).0,
                Err(GecisYok::SurumYazmiyor),
                "{mesaj}"
            );
        }
    }

    /// Bulunan geçiş, bütün kayıtlara birden bakarak bulunandır.
    #[test]
    fn gecis_taniminin_kendisidir() {
        let mut durum = 0x9E37_79B9_7F4A_7C15_u64;
        let mut sayi = |ust: u64| {
            durum ^= durum << 13;
            durum ^= durum >> 7;
            durum ^= durum << 17;
            ((durum >> 16) % ust) as usize
        };
        let (mut gecisli, mut suren, mut yok) = (0, 0, 0);
        for _ in 0..3_000 {
            let klasorler = ["/srv/a/releases", "/srv/b/releases"];
            let kayitlar: Vec<(usize, usize, DateTime)> = (0..sayi(12))
                .map(|_| {
                    (
                        sayi(2),
                        sayi(4) + 8,
                        DateTime::from_epoch_seconds(sayi(10) as i64),
                    )
                })
                .collect();
            let ilki = |klasor, ad| {
                let zamanlar = kayitlar.iter().filter(|k| (k.0, k.1) == (klasor, ad));
                zamanlar.map(|k| k.2).min()
            };
            // Sürüm 8–11: 10, 9'dan yenidir
            let (mut beklenen, mut en_yeni) = (None, None);
            for (klasor, yer) in klasorler.into_iter().enumerate() {
                let surumler: Vec<_> = (8..12)
                    .filter_map(|ad| Some((ilki(klasor, ad)?, ad)))
                    .collect();
                let Some(&(t, yeni)) = surumler.last() else {
                    continue;
                };
                let Some(&(_, eski)) = surumler.iter().rfind(|surum| surum.0 < t) else {
                    continue;
                };
                if en_yeni.is_some_and(|onceki| t < onceki) {
                    continue;
                }
                en_yeni = Some(t);
                let otekiler = || {
                    kayitlar
                        .iter()
                        .filter(move |k| k.0 == klasor && k.1 != yeni)
                };
                let mut surenler: Vec<Suren> = (8..12)
                    .filter_map(|ad| {
                        let sonraki = || otekiler().filter(move |k| k.1 == ad && k.2 > t);
                        Some(Suren {
                            ad: ad.to_string(),
                            adet: sonraki().count(),
                            son: sonraki().map(|k| k.2).max()?,
                        })
                    })
                    .collect();
                surenler.sort_by(|a, b| (b.son, &a.ad).cmp(&(a.son, &b.ad)));
                beklenen = Some(Gecis {
                    klasor: Some(yer.to_owned()),
                    eski: eski.to_string(),
                    yeni: yeni.to_string(),
                    eskinin_sonu: otekiler().map(|k| k.2).filter(|&z| z < t).max().unwrap(),
                    yeninin_ilki: t,
                    surenler,
                });
            }
            let metin: String = (kayitlar.iter())
                .map(|&(klasor, ad, zaman)| {
                    let kok = format!("{}/{ad}/", klasorler[klasor]);
                    kayit("X", &kok).replace("2026-10-24 X", &zaman.to_string())
                })
                .collect();
            let (bulunan, _) = bul(&metin, None, None);
            match &beklenen {
                Some(gecis) if gecis.surenler.is_empty() => gecisli += 1,
                Some(_) => suren += 1,
                None => yok += 1,
            }
            assert_eq!(bulunan.ok(), beklenen, "{metin}");
        }
        assert!(
            gecisli > 300 && suren > 300 && yok > 300,
            "{gecisli} {suren} {yok}"
        );
    }

    #[test]
    fn guvenli_raporda_adlar_numaradir() {
        let suren = |ad: &str| Suren {
            ad: ad.to_owned(),
            adet: 1,
            son: an("12:00:00"),
        };
        let gecis = Gecis {
            surenler: vec![suren("39"), suren("41"), suren("40")],
            ..beklenen("10:00:00", "11:00:00")
        };
        let gecis = gecis.adsizlastir();
        assert_eq!(gecis.klasor, None);
        let adlar = (gecis.surenler.iter()).map(|suren| suren.ad.as_str());
        let adlar: Vec<&str> = [gecis.eski.as_str(), &gecis.yeni]
            .into_iter()
            .chain(adlar)
            .collect();
        assert_eq!(
            adlar,
            [
                "<RELEASE-1>",
                "<RELEASE-2>",
                "<RELEASE-3>",
                "<RELEASE-1>",
                "<RELEASE-4>"
            ]
        );
    }
}
