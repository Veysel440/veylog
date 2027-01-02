//! Laboratuvarda `--duzenli`, `--ani-artis` ve `--karsilastir surum`: ne demeleri gerektiği loglar
//! üretilmeden önce `scripts/bulut/laravel/beklenen.txt`'e yazılmıştır. Burada raporun dediği aynı dille
//! yazılır ve ikisi karşılaştırılır.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::ops::Range;

use super::Dogru;
use crate::ani_artis::{AniArtis, AniArtislar};
use crate::datetime::DateTime;
use crate::depo::Depo;
use crate::duzenli::{Duzen, DuzenliHata, Duzenliler};
use crate::karsilastirma::{Karsilastirma, Nokta};
use crate::okuyucu::{self, YenidenOkuyucu};
use crate::rapor::KalipAnalizi;
use crate::satir_bicimi::SatirBicimi;
use crate::surum::{self, Gecis};

/// Dağıtımların durduğu klasör (`magaza.py`).
const KLASOR: &str = "/srv/magaza/releases";
/// Logların başı, 19 Ekim 2026 00:00 (`laboratuvar/Takvim.php`).
const BASLANGIC: i64 = 1_792_368_000;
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
    if let Some(cevaplar) = beklenenler.get("artis") {
        let mut kaynak = YenidenOkuyucu::new(
            Cursor::new(log.as_bytes()),
            depo.dizin().clone(),
            depo.filtre().copied(),
            depo.saat_dilimi(),
        );
        let bulunan = AniArtislar::hesapla(depo, analiz, 5, &mut kaynak).expect("bellekten okuma");
        denetleyen.artislar(&bulunan.artislar, cevaplar);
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

    /// `--ani-artis 5`in bulduğu artışlar. Bilinen her artış kendi satırında, bütün kayıtlarıyla bulunmalı;
    /// başka bir artış bulunmamalı. Artışın başı ve sonu dilimlerinkidir, dakikası karşılaştırılmaz.
    fn artislar(&mut self, bulunan: &[AniArtis], cevaplar: &BTreeMap<String, String>) {
        let sinirlari = |artis: &AniArtis| artis.ilk.epoch_seconds()..artis.son.epoch_seconds() + 1;
        let mut farklar = Vec::new();
        let mut bilinen = vec![false; bulunan.len()];
        let [mut beklenen_sayisi, mut dogru] = [0_u32; 2];
        for (grup, cevap) in cevaplar {
            let hata = (self.hatalar.get(&**grup)).unwrap_or_else(|| panic!("{grup} logda yok"));
            let adet =
                |anlar: &Range<i64>| hata.anlar.iter().filter(|an| anlar.contains(an)).count();
            for beklenen in cevap.split(", ") {
                beklenen_sayisi += 1;
                let (kayit, anlar) = artis_oku(beklenen);
                assert!(adet(&anlar) >= kayit, "{grup}: takvim tutmuyor: {beklenen}");
                let ortagi = |artis: &AniArtis| {
                    let sinirlar = sinirlari(artis);
                    sinirlar.start.max(anlar.start)..sinirlar.end.min(anlar.end)
                };
                let artis = bulunan.iter().enumerate().find(|(_, artis)| {
                    hata.satirlar.contains(&artis.satir) && !ortagi(artis).is_empty()
                });
                let denen = match artis {
                    None => "bulunmadı".to_owned(),
                    Some((sira, artis)) => {
                        bilinen[sira] = true;
                        let tam = adet(&ortagi(artis)) == adet(&anlar);
                        if tam && artis.kayit_sayisi == adet(&sinirlari(artis)) {
                            dogru += 1;
                            continue;
                        }
                        artis_metni(artis)
                    }
                };
                farklar.push(format!("artis: {grup}: beklenen {beklenen}; denen {denen}"));
            }
        }
        let yanlislar = bulunan
            .iter()
            .zip(&bilinen)
            .filter(|(_, bilinen)| !**bilinen);
        let yanlis = yanlislar.clone().count();
        farklar.extend(yanlislar.map(|(artis, _)| {
            let gruplar: Vec<&str> = (self.hatalar.iter())
                .filter(|(_, hata)| hata.satirlar.contains(&artis.satir))
                .map(|(grup, _)| *grup)
                .collect();
            format!(
                "artis: {}: beklenen -; denen {}",
                gruplar.join(" + "),
                artis_metni(artis)
            )
        }));
        self.denetim.farklar.extend(farklar);
        self.denetim.olculer.extend([
            ("artis_hata", f64::from(beklenen_sayisi)),
            ("artis_bulunan", f64::from(dogru)),
            ("artis_yanlis", yanlis as f64),
        ]);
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

/// `60 kayıt 2g11:20 5dk`: 2. gün (ilki 0'dır) 11:20'de başlayan beş dakikada 60 kayıt.
fn artis_oku(metin: &str) -> (usize, Range<i64>) {
    let oku = || {
        let (kayit, an) = metin.split_once(" kayıt ")?;
        let (gun, an) = an.split_once('g')?;
        let (saat, an) = an.split_once(':')?;
        let (dakika, sure) = an.strip_suffix("dk")?.split_once(' ')?;
        let sayi = |metin: &str| metin.parse::<i64>().ok();
        let bas = BASLANGIC + ((sayi(gun)? * 24 + sayi(saat)?) * 60 + sayi(dakika)?) * 60;
        Some((kayit.parse().ok()?, bas..bas + sayi(sure)? * 60))
    };
    oku().unwrap_or_else(|| panic!("artış anlaşılmadı: {metin}"))
}

fn artis_metni(artis: &AniArtis) -> String {
    format!("{} kayıt {} → {}", artis.kayit_sayisi, artis.ilk, artis.son)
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
    const BAS: i64 = BASLANGIC;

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
    fn artisin_zamani_satiri_ve_kayitlari_denetlenir() {
        let an = |gun: i64, dakika: i64| BAS + gun * GUN + dakika * 60;
        let mut kayitlar = Vec::new();
        for gun in 0..7 {
            kayitlar.push((an(gun, 200 + 150 * gun), "Sel", None));
            kayitlar.push((an(gun, 1_300 - 140 * gun), "Baska", None));
        }
        // 2. gün 11:20'den başlayarak altı dakika; son dakikası başka bir dilimdedir
        kayitlar.extend((0..60).map(|sira| (an(2, 11 * 60 + 20) + sira * 6, "Sel", None)));
        let dogru =
            "a | artis | Sel | 60 kayıt 2g11:20 6dk\nb | artis | Baska | 9 kayıt 0g00:00 1dk";
        let denetim = denet(&kayitlar, dogru);
        assert_eq!(denetim.farklar, [""; 0]);
        assert_eq!(sayilar(&denetim), [1.0, 1.0, 0.0]);

        // Bulunmayan bir artış ve aynı gün başka bir satırda, beklenmeyen bir artış
        kayitlar.extend((0..40).map(|sira| (an(4, 9 * 60) + sira * 4, "Baska", None)));
        let yanlis = "a | artis | Sel | 60 kayıt 2g11:20 6dk, 1 kayıt 4g00:00 1440dk";
        let denetim = denet(&kayitlar, yanlis);
        assert_eq!(sayilar(&denetim), [2.0, 1.0, 1.0]);
        assert!(
            denetim.farklar[0].ends_with("denen bulunmadı"),
            "{:?}",
            denetim.farklar
        );
        assert!(denetim.farklar[1].starts_with("artis: Baska: beklenen -; denen 40 kayıt"));

        // Artış bulunmuş, ama kayıtlarının bir bölümü dışarıda
        let denetim = denet(&kayitlar, "a | artis | Sel | 60 kayıt 2g00:00 1440dk");
        assert_eq!(sayilar(&denetim), [1.0, 0.0, 1.0]);

        // Aynı satırda başka bir hatanın kayıtları da var
        let kollar = ["Kol 1", "Kol 2"];
        kayitlar.extend((0..60).map(|sira| (an(3, 600) + sira, kollar[sira as usize % 2], None)));
        let denetim = denet(&kayitlar, "a | artis | Kol 1 | 30 kayıt 3g10:00 1dk");
        assert_eq!(sayilar(&denetim), [1.0, 0.0, 2.0]);
        assert!(
            denetim.farklar[0].contains("denen 60 kayıt"),
            "{:?}",
            denetim.farklar
        );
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
