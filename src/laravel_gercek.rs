//! Gerçek Laravel'in yazdığı logların ölçümü (yalnızca test). `scripts/bulut/laravel` kurgusal bir
//! mağazayı gerçek Laravel ve Monolog ile çalıştırır ve her kaydın doğru grubunu, seviyesini ve kalıbını
//! yanına yazar. Burada o log okumadan rapora kadar bütün zincirden geçirilir ve ikisi karşılaştırılır.
//!
//! Loglar depoda yoktur, buluttaki makinede üretilir:
//!
//! ```sh
//! VEYLOG_LARAVEL_DIR=/klasor cargo test --release --bin veylog laravel_gercek -- --ignored --nocapture
//! ```
//!
//! Klasörün her alt klasörü bir ölçümdür: `laravel.log`, `laravel-json.log` ve `dogru.jsonl`. Adı setin
//! adıyla başlar (`duzen-mysql`); setin `beklenen.txt`'te yazan cevapları da denetlenir (`beklenti`).

mod beklenti;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use self::beklenti::{Beklenenler, Denetim};
use crate::accuracy_parity::loghub;
use crate::depo;
use crate::rapor::{RaporAyarlari, kaliplari_cikar};

/// En çok bu kadar kaydı olan bir hata nadirdir.
const NADIR: usize = 3;

/// `dogru.jsonl`ın bir satırı: logun aynı sıradaki kaydı.
struct Dogru {
    grup: String,
    seviye: String,
    sablon: String,
    /// 1970'ten bu yana saniye.
    zaman: i64,
    /// İstisnası olan bir kaydı yazan sürüm.
    surum: Option<String>,
}

fn dogrulari_oku(metin: &str) -> Vec<Dogru> {
    let alan = |nesne: &serde_json::Value, ad: &str| nesne[ad].as_str().expect(ad).to_owned();
    (metin.lines())
        .map(|satir| {
            let nesne: serde_json::Value = serde_json::from_str(satir).expect("geçerli JSON");
            Dogru {
                grup: alan(&nesne, "grup"),
                seviye: alan(&nesne, "seviye"),
                sablon: alan(&nesne, "sablon"),
                zaman: nesne["zaman"].as_i64().expect("zaman"),
                surum: nesne["surum"].as_str().map(str::to_owned),
            }
        })
        .collect()
}

/// Bir kalıbın karşılaştırılan hali. Üç fark hata sayılmaz: veylog mesajın ilk satırını gösterir;
/// adresleri, yolları, sayıları hep aynı değeri taşısalar da maskeler; peş peşe gelen değişkenlerin kaç
/// tane olduğu ("in (1, 2, 3)") kalıba dahil değildir.
fn sade(kalip: &str) -> String {
    static ADRES: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"[a-z]+://[^\s"'()<>]+|[\w.+-]+@[\w.-]+\w"#).unwrap());
    static SAYI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d+\b").unwrap());
    static ZINCIR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<\*>(?:(?:[-/:]|, )<\*>)+").unwrap());
    let ilk = kalip.lines().next().unwrap_or("");
    let metin = ADRES.replace_all(ilk, "<*>");
    let metin = loghub::comparable(&SAYI.replace_all(&metin, "<*>"));
    ZINCIR.replace_all(&metin, "<*>").into_owned()
}

struct Olcum {
    /// (ölçünün adı, değeri), raporda yazıldıkları sırayla.
    olculer: Vec<(&'static str, f64)>,
    /// Aynı satırda toplanan farklı hatalar.
    birlesen: BTreeSet<Vec<String>>,
    /// Birden çok satıra dağılan hatalar ve satırlarının kalıpları.
    bolunen: BTreeMap<String, Vec<String>>,
    /// Kalıbı doğru kalıptan farklı olanlar: (doğrusu, bulunan) ve kayıt sayısı.
    farkli_kalip: BTreeMap<(String, String), usize>,
    /// `beklenen.txt`'ten farklı çıkan cevaplar.
    farklar: Vec<String>,
}

fn olc(log: &str, dogrular: &[Dogru], beklenenler: &Beklenenler) -> Olcum {
    let depo = depo::metinden(log);
    let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
    let sayilar = depo.sayilar();
    let kayitlar: Vec<(usize, u32)> = depo
        .kayitlar()
        .map(|(_, alt)| (analiz.alt_grup_satiri[alt as usize], alt))
        .collect();
    assert_eq!(
        kayitlar.len(),
        dogrular.len(),
        "okunan ve yazılan kayıt sayısı"
    );

    let mut birlikte: BTreeMap<(usize, &str), u64> = BTreeMap::new();
    let mut satir_boyu: BTreeMap<usize, u64> = BTreeMap::new();
    let mut grup_boyu: BTreeMap<&str, u64> = BTreeMap::new();
    let mut seviyesi_dogru = 0;
    for (&(satir, alt), dogru) in kayitlar.iter().zip(dogrular) {
        *birlikte.entry((satir, &dogru.grup)).or_default() += 1;
        *satir_boyu.entry(satir).or_default() += 1;
        *grup_boyu.entry(&dogru.grup).or_default() += 1;
        seviyesi_dogru += usize::from(depo.alt_grup_seviyesi(alt).ad() == dogru.seviye);
    }

    // Kayıt çiftleri: aynı satırdaki iki kayıt aynı hata mı, aynı hatanın iki kaydı aynı satırda mı
    let cift = |sayilar: &mut dyn Iterator<Item = &u64>| -> f64 {
        sayilar.map(|&n| (n * (n - 1) / 2) as f64).sum()
    };
    let ortak = cift(&mut birlikte.values());
    let pay = |bolen: f64| if bolen == 0.0 { 1.0 } else { ortak / bolen };
    let kesinlik = pay(cift(&mut satir_boyu.values()));
    let duyarlilik = pay(cift(&mut grup_boyu.values()));

    let mut satirdakiler: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut satirlari: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for &(satir, grup) in birlikte.keys() {
        satirdakiler.entry(satir).or_default().push(grup.to_owned());
        satirlari.entry(grup).or_default().push(satir);
    }
    let tam =
        |grup: &str| satirlari[grup].len() == 1 && satirdakiler[&satirlari[grup][0]].len() == 1;
    let nadirler: Vec<&str> = (grup_boyu.iter())
        .filter(|&(_, &boy)| boy <= NADIR as u64)
        .map(|(grup, _)| *grup)
        .collect();

    let gruplar: Vec<&str> = dogrular.iter().map(|dogru| dogru.grup.as_str()).collect();
    let satir_adlari: Vec<String> = kayitlar
        .iter()
        .map(|(satir, _)| satir.to_string())
        .collect();
    let gruplama = loghub::score(&gruplar, &dilimler(&satir_adlari));
    let mut kaliplar: BTreeMap<&str, String> = BTreeMap::new();
    let dogru_kaliplar: Vec<String> = dogrular.iter().map(|dogru| sade(&dogru.sablon)).collect();
    let bulunanlar: Vec<String> = kayitlar
        .iter()
        .map(|&(satir, _)| {
            let kalip = analiz.satirlar[satir].kalip.as_str();
            kaliplar.entry(kalip).or_insert_with(|| sade(kalip)).clone()
        })
        .collect();
    let ayristirma = loghub::score(&dilimler(&dogru_kaliplar), &dilimler(&bulunanlar));
    let mut farkli_kalip: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (dogru, bulunan) in dogru_kaliplar.iter().zip(&bulunanlar) {
        if dogru != bulunan {
            *farkli_kalip
                .entry((dogru.clone(), bulunan.clone()))
                .or_default() += 1;
        }
    }

    let birlesen: BTreeSet<Vec<String>> = (satirdakiler.values())
        .filter(|gruplar| gruplar.len() > 1)
        .cloned()
        .collect();
    let bolunen: BTreeMap<String, Vec<String>> = (satirlari.iter())
        .filter(|(_, satirlar)| satirlar.len() > 1)
        .map(|(grup, satirlar)| {
            let kaliplar = satirlar
                .iter()
                .map(|&satir| analiz.satirlar[satir].kalip.clone());
            ((*grup).to_owned(), kaliplar.collect())
        })
        .collect();
    let Denetim { olculer, farklar } =
        beklenti::denetle(log, &depo, &analiz, dogrular, beklenenler);
    let kayit = dogrular.len() as f64;
    Olcum {
        olculer: [
            ("kayit", kayit),
            ("okunamayan_satir", sayilar.yetim as f64),
            ("hata", grup_boyu.len() as f64),
            ("satir", satir_boyu.len() as f64),
            ("ga", gruplama.ga),
            ("fga", gruplama.fga),
            ("pa", ayristirma.pa),
            ("fta", ayristirma.fta),
            ("kesinlik", kesinlik),
            ("duyarlilik", duyarlilik),
            ("f1", 2.0 * kesinlik * duyarlilik / (kesinlik + duyarlilik)),
            ("yanlis_birlesme", birlesen.len() as f64),
            ("yanlis_ayrilma", bolunen.len() as f64),
            ("nadir", nadirler.len() as f64),
            (
                "nadir_korunan",
                nadirler.iter().filter(|grup| tam(grup)).count() as f64,
            ),
            ("seviyesi_dogru", seviyesi_dogru as f64 / kayit),
        ]
        .into_iter()
        .chain(olculer)
        .collect(),
        birlesen,
        bolunen,
        farkli_kalip,
        farklar,
    }
}

fn dilimler(liste: &[String]) -> Vec<&str> {
    liste.iter().map(String::as_str).collect()
}

#[test]
#[ignore = "gerçek Laravel'in ürettiği loglar gerekir: VEYLOG_LARAVEL_DIR"]
fn gercek_laravel() {
    let klasor = std::env::var_os("VEYLOG_LARAVEL_DIR").expect("VEYLOG_LARAVEL_DIR");
    let mut adlar: Vec<_> = std::fs::read_dir(Path::new(&klasor))
        .expect("klasör okunmalı")
        .map(|girdi| girdi.unwrap().path())
        .filter(|yol| yol.join("dogru.jsonl").exists())
        .collect();
    adlar.sort();
    assert!(!adlar.is_empty(), "ölçülecek log yok");
    let beklenen = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/scripts/bulut/laravel/beklenen.txt"
    );
    let beklenen = std::fs::read_to_string(beklenen).expect("beklenen.txt");
    for yol in adlar {
        let ad = yol.file_name().unwrap().to_string_lossy().into_owned();
        let oku = |dosya: &str| std::fs::read_to_string(yol.join(dosya)).expect(dosya);
        let dogrular = dogrulari_oku(&oku("dogru.jsonl"));
        let set = ad.split('-').next().unwrap_or_default();
        let beklenenler = beklenti::beklenenleri_oku(&beklenen, set);
        for (bicim, dosya) in [("satir", "laravel.log"), ("json", "laravel-json.log")] {
            let olcum = olc(&oku(dosya), &dogrular, &beklenenler);
            let olculer: serde_json::Map<String, serde_json::Value> = (olcum.olculer.iter())
                .map(|&(ad, deger)| (ad.to_owned(), deger.into()))
                .collect();
            println!(
                "OLCU {}",
                serde_json::json!({ "ad": ad, "bicim": bicim, "olculer": olculer })
            );
            for fark in &olcum.farklar {
                println!("  FARK {fark}");
            }
            for gruplar in &olcum.birlesen {
                println!("  birleşen: {}", gruplar.join(" + "));
            }
            for (grup, kaliplar) in &olcum.bolunen {
                println!("  bölünen: {grup}, {} satır", kaliplar.len());
                for kalip in kaliplar.iter().take(4) {
                    println!("      {}", kalip.replace('\n', "⏎"));
                }
            }
            for ((dogru, bulunan), adet) in &olcum.farkli_kalip {
                println!("  kalıp ({adet} kayıt)\n    doğru   {dogru}\n    bulunan {bulunan}");
            }
        }
    }
}

/// Laboratuvarın bulduğu kusurlar, onun loglarının biçimiyle; her biri kendi kısa logunda.
mod kusurlar {
    use super::*;

    /// Kapsayıcılardaki `JsonFormatter`ın bir kaydı: yığın izi yok, yalnızca fırlatıldığı yer.
    fn json(sira: usize, sinif: &str, mesaj: &str, dosya: &str) -> String {
        let kayit = serde_json::json!({
            "message": mesaj,
            "context": { "exception": { "class": sinif, "message": mesaj, "code": 0, "file": dosya } },
            "level": 400, "level_name": "ERROR", "channel": "production",
            "datetime": format!("2026-10-{}T10:{:02}:00.000000+00:00", 19 + sira / 60, sira % 60),
        });
        format!("{kayit}\n")
    }

    /// Raporun satırları: kalıp, yer ve kayıt sayısı; en çok görülenden başlayarak.
    fn satirlar(log: &str) -> Vec<(String, Option<String>, usize)> {
        (kaliplari_cikar(&depo::metinden(log), &RaporAyarlari::default())
            .satirlar
            .iter())
        .map(|satir| {
            let yer = satir.parmak_izi.as_ref().and_then(|iz| iz.konum_metni());
            (satir.kalip.clone(), yer, satir.adet)
        })
        .collect()
    }

    #[test]
    fn yeni_surumde_kayan_satir_ayni_hatadir() {
        let yer = |surum: u32, dosya: &str, satir: u32| {
            format!("/srv/magaza/releases/{surum}/app/{dosya}.php:{satir}")
        };
        let mut log = String::new();
        for sira in 0..12 {
            let (surum, kayma) = if sira < 7 { (41, 0) } else { (42, 3) };
            let mesaj = format!("Fatura {} için vergi numarası eksik", 1000 + sira);
            let dosya = yer(surum, "Jobs/FaturaGonder", 19 + kayma);
            log += &json(sira, "RuntimeException", &mesaj, &dosya);
            // Aynı mesaj, aynı dosyada iki ayrı yer: ikisi de kendi satırında kalır
            for satir in [24, 31] {
                let dosya = yer(surum, "Services/SepetServisi", satir + kayma);
                log += &json(
                    sira,
                    "ErrorException",
                    "Undefined array key \"indirim\"",
                    &dosya,
                );
            }
        }
        let mut bulunan = satirlar(&log);
        bulunan.sort();
        let beklenen = |kalip: &str, yer: &str| (kalip.to_owned(), Some(yer.to_owned()), 12);
        assert_eq!(
            bulunan,
            [
                beklenen(
                    "Fatura <NUM> için vergi numarası eksik",
                    "app/Jobs/FaturaGonder.php:22"
                ),
                beklenen(
                    "Undefined array key \"indirim\"",
                    "app/Services/SepetServisi.php:27"
                ),
                beklenen(
                    "Undefined array key \"indirim\"",
                    "app/Services/SepetServisi.php:34"
                ),
            ]
        );
        // Aynı klasörde iki satır iki yerdir: sürümün değiştiğini gösteren bir şey yok
        let tek_klasor = log.replace("releases/42", "releases/41");
        assert_eq!(satirlar(&tek_klasor).len(), 6);
    }

    /// `includeStacktraces` açıkken yolda vendor da vardır: kök okurken bulunur.
    #[test]
    fn yigin_izi_yazan_jsonda_da_kayan_satir_eslenir() {
        let mut log = String::new();
        for (sira, surum, satir) in [(0, 41, 40), (1, 42, 43), (2, 43, 43), (3, 44, 51)] {
            let kok = format!("/srv/magaza/releases/{surum}");
            let kayit = json(
                sira,
                "RuntimeException",
                "Stok okunamadı",
                &format!("{kok}/vendor/a/b.php:7"),
            );
            let iz = format!("\"trace\":[\"{kok}/app/Stok.php:{satir}\"],\"code\":0");
            log += &kayit.replace("\"code\":0", &iz);
        }
        let yer = Some("app/Stok.php:51".to_owned());
        assert_eq!(satirlar(&log), [("Stok okunamadı".to_owned(), yer, 4)]);
    }

    #[test]
    fn yeri_bilinmeyen_veritabani_hatalari_adlariyla_ayrilir() {
        const SINIF: &str = r"Illuminate\Database\QueryException";
        const VENDOR: &str =
            "/srv/magaza/releases/41/vendor/laravel/framework/src/Connection.php:838";
        let hata = |sira: usize, ad: &str| {
            let mesaj = format!(
                "SQLSTATE[42703]: Undefined column: 7 ERROR:  column \"{ad}\" does not exist\n\
                 LINE 1: select {ad} from siparisler where id = $1"
            );
            json(sira, SINIF, &mesaj, VENDOR)
        };
        let log: String = (0..10)
            .map(|sira| hata(sira, ["kargo_firmasi", "depo_kodu"][usize::from(sira >= 6)]))
            .collect();
        let sayilar = |log: &str| -> Vec<usize> { satirlar(log).iter().map(|s| s.2).collect() };
        assert_eq!(sayilar(&log), [6, 4]);
        // Adres çubuğundan gelen adlar: yüzden fazlası bir değişkendir, tek satırda toplanır
        let harfli = |no: usize| -> String {
            [no / 26, no % 26]
                .iter()
                .map(|&harf| char::from(b'a' + harf as u8))
                .collect()
        };
        let log: String = (0..150).map(|sira| hata(sira, &harfli(sira))).collect();
        assert_eq!(sayilar(&log), [150]);
    }

    #[test]
    fn sorgudaki_listenin_uzunlugu_hatayi_bolmez() {
        let log: String = (1..9)
            .map(|adet| {
                let liste: Vec<String> = (0..adet).map(|no| (no * 37 + 5).to_string()).collect();
                format!(
                    "[2026-10-19 10:00:0{adet}] production.ERROR: SQLSTATE[HY000]: General error: 1 no such \
                     table: kampanya_urunleri (Connection: sqlite, SQL: select * from \"kampanya_urunleri\" \
                     where \"urun_id\" in ({}) and \"acik\" = 1)\n",
                    liste.join(", ")
                )
            })
            .collect();
        assert_eq!(satirlar(&log).len(), 1);
    }
}
