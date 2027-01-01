//! Farklı olaylar raporda ayrı satırlarda mı (yalnızca test)? Her kaydının hangi olay olduğu bilinen
//! loglar okumadan rapora kadar bütün zincirden geçirilir, rapor satırları olaylarla karşılaştırılır.
//!
//! Loglar açık kaynak paketlerin kendi mesajlarından üretilir (`scripts/arastirma/farkli-olaylar`): iki
//! kaydın aynı olay olduğu, aynı mesajın yazmasından bilinir. Depoya konmazlar; ölçümler
//! `docs/arastirma-farkli-olaylar.md` belgesindedir:
//!
//! ```sh
//! VEYLOG_OLAY_DIR=/klasor cargo test --release --bin veylog kaynaktan -- --ignored --nocapture
//! ```
//!
//! Klasörün her alt klasörü bir ölçümdür: `NN.log` ile kayıt başına bir olay adı yazan `NN.dogru`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::depo;
use crate::rapor::{RaporAyarlari, kaliplari_cikar};

/// Bir ya da birkaç logun ölçüsü; oranlar logların toplamıdır, `log`a bölünür.
#[derive(Debug, Default, PartialEq)]
struct Olcum {
    log: usize,
    /// Kaydı, satırı tam olarak bir olaya karşılık gelenlerin payı (grouping accuracy).
    ga: f64,
    /// Aynısı kayıtla değil, satır ve olayla sayılınca: F1.
    fga: f64,
    /// Aynı satırdaki kayıt çiftlerinin aynı olay olanları.
    kesinlik: f64,
    /// Aynı olayın kayıt çiftlerinin aynı satırdakileri.
    duyarlilik: f64,
    olay: usize,
    satir: usize,
    /// Başka bir olayla aynı satırda kalan olaylar.
    birlesen: usize,
    /// Birden çok satıra bölünen olaylar.
    bolunen: usize,
}

impl Olcum {
    /// Her kaydının satırı ile olayı verilen bir logu ekler.
    fn ekle(&mut self, satirlar: &[usize], olaylar: &[&str]) {
        assert_eq!(satirlar.len(), olaylar.len(), "her kayıt okunmalı");
        let mut birlikte: BTreeMap<(usize, &str), usize> = BTreeMap::new();
        let mut satir_boyu: BTreeMap<usize, usize> = BTreeMap::new();
        let mut olay_boyu: BTreeMap<&str, usize> = BTreeMap::new();
        for (&satir, &olay) in satirlar.iter().zip(olaylar) {
            *birlikte.entry((satir, olay)).or_default() += 1;
            *satir_boyu.entry(satir).or_default() += 1;
            *olay_boyu.entry(olay).or_default() += 1;
        }
        let mut satirdakiler: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
        let mut satirlari: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
        for &(satir, olay) in birlikte.keys() {
            satirdakiler.entry(satir).or_default().insert(olay);
            satirlari.entry(olay).or_default().insert(satir);
        }
        let karisik =
            |olay: &str| (satirlari[olay].iter()).any(|satir| satirdakiler[satir].len() > 1);
        let tam: Vec<&str> = (satirlari.iter())
            .filter(|(olay, yerler)| yerler.len() == 1 && !karisik(olay))
            .map(|(olay, _)| *olay)
            .collect();

        let cift = |boylar: &mut dyn Iterator<Item = &usize>| -> f64 {
            boylar.map(|&boy| (boy * (boy - 1) / 2) as f64).sum()
        };
        let ortak = cift(&mut birlikte.values());
        let pay = |hepsi: f64| if hepsi == 0.0 { 1.0 } else { ortak / hepsi };
        self.log += 1;
        self.ga +=
            tam.iter().map(|olay| olay_boyu[olay]).sum::<usize>() as f64 / olaylar.len() as f64;
        self.fga += 2.0 * tam.len() as f64 / (satir_boyu.len() + olay_boyu.len()) as f64;
        self.kesinlik += pay(cift(&mut satir_boyu.values()));
        self.duyarlilik += pay(cift(&mut olay_boyu.values()));
        self.olay += olay_boyu.len();
        self.satir += satir_boyu.len();
        self.birlesen += satirlari.keys().filter(|olay| karisik(olay)).count();
        self.bolunen += satirlari.values().filter(|yerler| yerler.len() > 1).count();
    }

    fn yaz(&self, ad: &str) {
        let oran = |toplam: f64| toplam / self.log as f64;
        println!(
            "| {ad} | {:.4} | {:.4} | {:.4} | {:.4} | {} | {} | {} | {} |",
            oran(self.ga),
            oran(self.fga),
            oran(self.kesinlik),
            oran(self.duyarlilik),
            self.olay,
            self.satir,
            self.birlesen,
            self.bolunen,
        );
    }
}

/// a ile b bir satırda birleşmiş, c ikiye bölünmüş; yalnızca d'nin satırı tamdır.
#[test]
fn olcunun_tanimi() {
    let mut olcum = Olcum::default();
    olcum.ekle(
        &[0, 0, 0, 1, 1, 2, 3, 3],
        &["a", "a", "b", "c", "c", "c", "d", "d"],
    );
    let beklenen = Olcum {
        log: 1,
        ga: 2.0 / 8.0,
        fga: 2.0 / (4.0 + 4.0),
        // Aynı satırda 3 + 1 + 0 + 1 çift var, aynı olayda 1 + 0 + 3 + 1; ikisi birden 1 + 1 + 1
        kesinlik: 3.0 / 5.0,
        duyarlilik: 3.0 / 5.0,
        olay: 4,
        satir: 4,
        birlesen: 2,
        bolunen: 1,
    };
    assert_eq!(olcum, beklenen);
}

#[test]
#[ignore = "üretilmiş loglar gerekir: VEYLOG_OLAY_DIR"]
fn kaynaktan_uretilen_loglar() {
    let klasor = std::env::var_os("VEYLOG_OLAY_DIR").expect("VEYLOG_OLAY_DIR");
    let icindekiler = |yol: &Path| {
        let mut yollar: Vec<_> = (std::fs::read_dir(yol).expect("klasör okunmalı"))
            .map(|girdi| girdi.unwrap().path())
            .collect();
        yollar.sort();
        yollar
    };
    // `test ... ` satırından ayrılsın
    println!("\n| Küme | GA | FGA | Kesinlik | Duyarlılık | Olay | Satır | Birleşen | Bölünen |");
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for klasor in icindekiler(Path::new(&klasor)) {
        if !klasor.is_dir() {
            continue;
        }
        let mut olcum = Olcum::default();
        for yol in icindekiler(&klasor) {
            if yol.extension().is_none_or(|ek| ek != "log") {
                continue;
            }
            let oku = |yol: &Path| std::fs::read_to_string(yol).unwrap();
            let dogru = oku(&yol.with_extension("dogru"));
            let olaylar: Vec<&str> = dogru.lines().collect();
            let depo = depo::metinden(&oku(&yol));
            let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
            let satirlar: Vec<usize> = (depo.kayitlar())
                .map(|(_, alt)| analiz.alt_grup_satiri[alt as usize])
                .collect();
            olcum.ekle(&satirlar, &olaylar);
        }
        if olcum.log > 0 {
            olcum.yaz(&klasor.file_name().unwrap().to_string_lossy());
        }
    }
}
