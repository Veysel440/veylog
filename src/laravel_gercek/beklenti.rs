//! Laboratuvarda `--duzenli` ve `--karsilastir surum`: ne demeleri gerektiği loglar üretilmeden önce
//! `scripts/bulut/laravel/beklenen.txt`'e yazılmıştır. Burada raporun dediği aynı dille yazılır ve ikisi
//! karşılaştırılır.

use std::collections::{BTreeMap, BTreeSet};

use super::Dogru;
use crate::datetime::DateTime;
use crate::depo::Depo;
use crate::duzenli::{Duzen, DuzenliHata, Duzenliler};
use crate::karsilastirma::{Karsilastirma, Nokta};
use crate::okuyucu;
use crate::rapor::KalipAnalizi;
use crate::satir_bicimi::SatirBicimi;
use crate::surum::{self, Gecis};

/// Dağıtımların durduğu klasör (`magaza.py`).
const KLASOR: &str = "/srv/magaza/releases";
/// Beklenmeyen: düzenli denmemeli, hiçbir listede olmamalı.
const YOK: &str = "-";

/// Bir setin beklenenleri: seçenek → (grup → cevap).
pub type Beklenenler = BTreeMap<String, BTreeMap<String, String>>;

pub fn beklenenleri_oku(metin: &str, set: &str) -> Beklenenler {
    let mut beklenenler = Beklenenler::new();
    for satir in metin.lines().filter(|satir| !satir.starts_with('#')) {
        let alanlar: Vec<&str> = satir.split(" | ").collect();
        let [satirin_seti, secenek, grup, cevap] = alanlar[..] else {
            panic!("dört alan olmalı: {satir}");
        };
        if satirin_seti == set {
            let cevaplar = beklenenler.entry(secenek.to_owned()).or_default();
            let onceki = cevaplar.insert(grup.to_owned(), cevap.to_owned());
            assert_eq!(onceki, None, "iki kez yazılmış: {satir}");
        }
    }
    beklenenler
}

/// Ölçüler ve beklenenden farklı çıkan her cevap.
#[derive(Debug, Default)]
pub struct Denetim {
    pub olculer: Vec<(&'static str, f64)>,
    pub farklar: Vec<String>,
}

/// Bir hatanın tablodaki satırları ve kayıtlarının zamanları.
#[derive(Default)]
struct Hata {
    satirlar: BTreeSet<usize>,
    anlar: Vec<i64>,
}

struct Denetleyen<'a> {
    hatalar: BTreeMap<&'a str, Hata>,
    /// Her satırda kaç ayrı hata olduğu.
    satirdaki: BTreeMap<usize, usize>,
    denetim: Denetim,
}

/// `log`: deponun okunduğu metin; sürüm geçişini aramak için bir kez daha okunur.
pub fn denetle(
    log: &str,
    depo: &Depo,
    analiz: &KalipAnalizi,
    dogrular: &[Dogru],
    beklenenler: &Beklenenler,
) -> Denetim {
    let mut hatalar: BTreeMap<&str, Hata> = BTreeMap::new();
    for ((_, alt), dogru) in depo.kayitlar().zip(dogrular) {
        let hata = hatalar.entry(&dogru.grup).or_default();
        hata.satirlar.insert(analiz.alt_grup_satiri[alt as usize]);
        hata.anlar.push(dogru.zaman);
    }
    let mut satirdaki = BTreeMap::new();
    for &satir in hatalar.values().flat_map(|hata| &hata.satirlar) {
        *satirdaki.entry(satir).or_default() += 1;
    }
    let mut denetleyen = Denetleyen {
        hatalar,
        satirdaki,
        denetim: Denetim::default(),
    };
    if let Some(cevaplar) = beklenenler.get("duzenli") {
        let duzenliler = Duzenliler::hesapla(depo, analiz);
        let adlar = ["duzenli_hata", "duzenli_bulunan", "duzenli_yanlis"];
        denetleyen.karsilastir(adlar, cevaplar, |hata, yalniz| {
            duzeni(&duzenliler, hata, yalniz)
        });
    }
    if let Some(cevaplar) = beklenenler.get("gecis") {
        let gecis = denetleyen.gecis(log, dogrular, cevaplar);
        let cevaplar = &beklenenler["surum"];
        let adlar = ["surum_hata", "surum_bulunan", "surum_yanlis"];
        // Geçiş bulunamadıysa rapor karşılaştırmasız çıkar
        let karsilastirma = gecis.map(|gecis| {
            let nokta = Nokta::Surum(Some(gecis.clone()));
            let (an, _) = nokta.cozulmus().expect("bulunmuş geçiş");
            let sonuc = Karsilastirma::hesapla(depo, analiz, an, Some(&gecis));
            (sonuc.expect("geçiş logun içinde"), gecis)
        });
        denetleyen.karsilastir(adlar, cevaplar, |hata, yalniz| {
            (karsilastirma.as_ref()).map_or_else(
                || YOK.to_owned(),
                |(karsilastirma, gecis)| degisimi(karsilastirma, gecis, hata, yalniz),
            )
        });
    }
    denetleyen.denetim
}

impl Denetleyen<'_> {
    /// Her hata için raporun dediği ile beklenen. `adlar`: bir şey denmesi beklenen hatalar, bunlardan doğru
    /// denenler, denmemesi gerekirken denenler.
    fn karsilastir(
        &mut self,
        adlar: [&'static str; 3],
        cevaplar: &BTreeMap<String, String>,
        denen: impl Fn(&Hata, bool) -> String,
    ) {
        for grup in cevaplar.keys() {
            assert!(self.hatalar.contains_key(&**grup), "{grup} logda yok");
        }
        let [mut beklenen_sayisi, mut bulunan, mut yanlis] = [0_u32; 3];
        for (grup, hata) in &self.hatalar {
            let beklenen = cevaplar.get(*grup).map_or(YOK, String::as_str);
            // Satırında başka bir hata yok, kendisi de başka bir satırda değil
            let yalniz = hata.satirlar.len() == 1
                && self.satirdaki[&hata.satirlar.first().copied().unwrap()] == 1;
            let denen = denen(hata, yalniz);
            let tuttu = denen == beklenen;
            if beklenen == YOK {
                yanlis += u32::from(!tuttu);
            } else {
                beklenen_sayisi += 1;
                bulunan += u32::from(tuttu);
            }
            if !tuttu {
                let fark = format!("{}: {grup}: beklenen {beklenen}; denen {denen}", adlar[0]);
                self.denetim.farklar.push(fark);
            }
        }
        for (ad, sayi) in adlar.into_iter().zip([beklenen_sayisi, bulunan, yanlis]) {
            self.denetim.olculer.push((ad, f64::from(sayi)));
        }
    }

    /// Logda bulunan geçiş. Doğrusu, kayıtlar yazılırken bilinen sürümlerden hesaplanır: yeninin ilk, eskinin
    /// ondan önceki son istisnası; yayın anı ikisinin arasındadır.
    fn gecis(
        &mut self,
        log: &str,
        dogrular: &[Dogru],
        cevaplar: &BTreeMap<String, String>,
    ) -> Option<Gecis> {
        let (surumler, yayin) = cevaplar.first_key_value().expect("bir geçiş");
        let (eski, yeni) = surumler.split_once(' ').expect("eski ve yeni sürüm");
        let yayin = DateTime::from_record(yayin).epoch_seconds();
        let anlari = |surum: &str| -> Vec<i64> {
            (dogrular.iter())
                .filter(|dogru| dogru.surum.as_deref() == Some(surum))
                .map(|dogru| dogru.zaman)
                .collect()
        };
        let yeninin_ilki = anlari(yeni).into_iter().min().expect("yeni sürüm yazmış");
        let eskinin_sonu = (anlari(eski).into_iter().filter(|&an| an < yeninin_ilki))
            .max()
            .expect("eski sürüm yazmış");
        assert!(
            eskinin_sonu < yayin && yayin <= yeninin_ilki,
            "laboratuvar sürümü {yayin} anında değiştirmemiş"
        );
        let beklenen = Gecis {
            klasor: Some(KLASOR.to_owned()),
            eski: eski.to_owned(),
            yeni: yeni.to_owned(),
            eskinin_sonu: DateTime::from_epoch_seconds(eskinin_sonu),
            yeninin_ilki: DateTime::from_epoch_seconds(yeninin_ilki),
            surenler: Vec::new(),
        };
        let bulunan = surum::gecisi_bul(None, None, |alici| {
            okuyucu::oku(log.as_bytes(), &SatirBicimi::default(), alici).map(drop)
        })
        .expect("bellekten okuma");
        let dogru = bulunan.as_ref() == Ok(&beklenen);
        if !dogru {
            let fark = format!("gecis: beklenen {beklenen:?}; denen {bulunan:?}");
            self.denetim.farklar.push(fark);
        }
        let olculer = [
            ("gecis_dogru", f64::from(u8::from(dogru))),
            ("gecis_araligi_sn", (yeninin_ilki - eskinin_sonu) as f64),
        ];
        self.denetim.olculer.extend(olculer);
        bulunan.ok()
    }
}

/// `--duzenli`nin bu hata için dediği, `beklenen.txt`'in diliyle.
fn duzeni(duzenliler: &Duzenliler, hata: &Hata, yalniz: bool) -> String {
    let denenler: Vec<String> = (duzenliler.hatalar.iter())
        .filter(|denen| hata.satirlar.contains(&denen.satir))
        .map(|denen| duzen_metni(denen, hata))
        .collect();
    match &denenler[..] {
        [] => YOK.to_owned(),
        [denen] if yalniz => denen.clone(),
        _ => format!("{} (tek başına tek satırda değil)", denenler.join(" + ")),
    }
}

fn duzen_metni(denen: &DuzenliHata, hata: &Hata) -> String {
    let (ilk, son) = (hata.anlar.iter().min(), hata.anlar.iter().max());
    let sure = son.zip(ilk).map_or(0, |(son, ilk)| son - ilk);
    // Sabit aralıkta "kez" çalışmaları değil aralarını sayar
    let (metin, kez, tur) = match denen.duzen {
        Duzen::Takvim { donem, faz, .. } => {
            // Çalışmalar dakikanın ilk üç saniyesinde başlar
            let tur = (sure as f64 / f64::from(donem)).round() as usize + 1;
            (
                format!("her {}dk {}dk", donem / 60, faz / 60),
                denen.gorulen,
                tur,
            )
        }
        Duzen::Aralik { saniye } => {
            let metin = format!("{}dk arayla", saniye / 60);
            (metin, denen.gorulen + 1, hata.anlar.len() - 1)
        }
    };
    let mut metin = format!("{metin}, {kez} kez");
    let kayit = hata.anlar.len();
    if (denen.tur, denen.kayit, denen.duzenli_kayit) != (tur, kayit, kayit) {
        metin += &format!(
            " ({} tur, {} kayıt, {} düzenli; doğrusu {tur}, {kayit}, {kayit})",
            denen.tur, denen.kayit, denen.duzenli_kayit
        );
    }
    metin
}

/// `--karsilastir surum`un bu hatayı koyduğu liste ve kanıtı, `beklenen.txt`'in diliyle.
fn degisimi(karsilastirma: &Karsilastirma, gecis: &Gecis, hata: &Hata, yalniz: bool) -> String {
    if !yalniz {
        return "tek başına tek satırda değil".to_owned();
    }
    let (eskinin_sonu, yeninin_ilki) = (
        gecis.eskinin_sonu.epoch_seconds(),
        gecis.yeninin_ilki.epoch_seconds(),
    );
    let once = (hata.anlar.iter().filter(|&&an| an <= eskinin_sonu)).count();
    let sonra = (hata.anlar.iter().filter(|&&an| an >= yeninin_ilki)).count();
    let sayilar = (once, hata.anlar.len() - once - sonra, sonra);
    let listeler = [
        ("yeni", &karsilastirma.yeni),
        ("kaybolan", &karsilastirma.kaybolan),
        ("artan", &karsilastirma.artan),
        ("azalan", &karsilastirma.azalan),
    ];
    let denenler: Vec<String> = (listeler.iter())
        .flat_map(|(ad, liste)| liste.iter().map(move |degisim| (ad, degisim)))
        .filter(|(_, degisim)| hata.satirlar.contains(&degisim.satir))
        .map(|(ad, degisim)| {
            let kanit = if degisim.guclu() {
                "güçlü"
            } else {
                "zayıf"
            };
            let denen = (degisim.once, degisim.arada, degisim.sonra);
            if denen == sayilar {
                format!("{ad} {kanit}")
            } else {
                format!("{ad} {kanit} (önce, arada, sonra {denen:?}; doğrusu {sayilar:?})")
            }
        })
        .collect();
    if denenler.is_empty() {
        YOK.to_owned()
    } else {
        denenler.join(" + ")
    }
}

/// Denetimin kendisi: doğru cevabı kabul eder, yanlışını yakalar.
#[cfg(test)]
mod testler {
    use super::*;
    use crate::depo;
    use crate::rapor::{RaporAyarlari, kaliplari_cikar};

    const GUN: i64 = 86_400;
    /// 19 Ekim 2026 00:00.
    const BAS: i64 = 1_792_368_000;

    /// Kayıtlar: (zaman, grup, sürüm); sürümü olanın yığın izi vardır.
    fn denet(kayitlar: &[(i64, &str, Option<&str>)], beklenen: &str) -> Denetim {
        let mut kayitlar = kayitlar.to_vec();
        kayitlar.sort_unstable();
        let mut log = String::new();
        let mut dogrular = Vec::new();
        for (zaman, grup, surum) in kayitlar {
            let an = DateTime::from_epoch_seconds(zaman);
            log += &format!("[{an}] production.ERROR: {grup} durdu");
            if let Some(surum) = surum {
                log += &format!(
                    " {{\"exception\":\"[object] (RuntimeException(code: 0): {grup} durdu at \
                     {KLASOR}/{surum}/app/{grup}.php:12)\n[stacktrace]\n#0 \
                     {KLASOR}/{surum}/vendor/laravel/x.php(5): App\\\\{grup}->al()\n#1 {{main}}\n\"}}"
                );
            }
            log.push('\n');
            dogrular.push(Dogru {
                grup: grup.to_owned(),
                seviye: "ERROR".to_owned(),
                sablon: String::new(),
                zaman,
                surum: surum.map(str::to_owned),
            });
        }
        let depo = depo::metinden(&log);
        let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
        let beklenenler = beklenenleri_oku(beklenen, "a");
        denetle(&log, &depo, &analiz, &dogrular, &beklenenler)
    }

    fn sayilar(denetim: &Denetim) -> Vec<f64> {
        (denetim.olculer.iter().map(|&(_, sayi)| sayi)).collect()
    }

    #[test]
    fn duzenin_donemi_saati_ve_sayisi_denetlenir() {
        let saatler = [3, 11, 19, 6, 14, 22, 9];
        let mut kayitlar = Vec::new();
        for (gun, saat) in (0..).zip(saatler) {
            kayitlar.push((BAS + gun * GUN + 4 * 3_600 + gun % 3, "Gece", None));
            kayitlar.push((BAS + gun * GUN + saat * 3_600, "Rastgele", None));
        }
        let dogru = "a | duzenli | Gece | her 1440dk 240dk, 7 kez\na | duzenli | Rastgele | -\n\
                     b | duzenli | Baska | -";
        let denetim = denet(&kayitlar, dogru);
        assert_eq!(denetim.farklar, [""; 0]);
        assert_eq!(sayilar(&denetim), [1.0, 1.0, 0.0]);
        for yanlis in [
            "her 60dk 0dk, 7 kez",
            "her 1440dk 241dk, 7 kez",
            "her 1440dk 240dk, 6 kez",
        ] {
            let denetim = denet(&kayitlar, &format!("a | duzenli | Gece | {yanlis}"));
            assert_eq!(sayilar(&denetim), [1.0, 0.0, 0.0], "{yanlis}");
        }
        // Beklenmeyen bir düzen
        let denetim = denet(&kayitlar, "a | duzenli | Rastgele | -");
        assert_eq!(sayilar(&denetim), [0.0, 0.0, 1.0]);
        assert_eq!(denetim.farklar.len(), 1);
    }

    #[test]
    fn gecis_listeler_ve_kanitlari_denetlenir() {
        let mut kayitlar = Vec::new();
        for saat in 0..48 {
            let (an, surum) = (BAS + saat * 3_600, if saat < 24 { "41" } else { "42" });
            kayitlar.push((an, "Ayni", Some(surum)));
            kayitlar.push((
                an + 60,
                if saat < 24 { "Eski" } else { "Yeni" },
                Some(surum),
            ));
        }
        // Yığın izi olmayan, yeni sürümün ilk istisnasından önceki bir kayıt: aradadır
        kayitlar.push((BAS + GUN - 600, "Izsiz", None));
        kayitlar.push((BAS + GUN + 7_200, "Izsiz", None));
        let gecis = "a | gecis | 41 42 | 2026-10-20 00:00:00\n";
        let dogru = format!(
            "{gecis}a | surum | Yeni | yeni güçlü\na | surum | Eski | kaybolan güçlü\n\
             a | surum | Izsiz | yeni zayıf"
        );
        let denetim = denet(&kayitlar, &dogru);
        assert_eq!(denetim.farklar, [""; 0]);
        assert_eq!(sayilar(&denetim), [1.0, 3_540.0, 3.0, 3.0, 0.0]);
        let yanlis =
            format!("{gecis}a | surum | Yeni | yeni zayıf\na | surum | Ayni | artan güçlü");
        let denetim = denet(&kayitlar, &yanlis);
        assert_eq!(sayilar(&denetim)[2..], [2.0, 0.0, 2.0]);
        assert_eq!(denetim.farklar.len(), 4);
    }
}
