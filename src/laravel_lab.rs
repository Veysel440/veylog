//! Laravel laboratuvarı: hata ailelerini tanıyan, her kaydının doğru grubu bilinen yapay Laravel logları
//! bütün zincirden (okuma, istisna, yığın izi, maskeleme, kümeleme, parmak izi) geçirilir ve rapor
//! satırları doğru gruplarla karşılaştırılır. `tests/accuracy_lab.rs` yalnızca maskeleme ile kümelemeyi
//! ölçer; istisnaların nasıl ayrıldığını bu ölçer.
//!
//! Tablolar `tests/data/laravel_lab` içindedir (biçimi ve kaynakları oradaki README'de). Loglar üretilir,
//! depoya yazılmaz. Üretim tohumludur: sonuç her çalıştırmada aynıdır.

use std::collections::{BTreeMap, BTreeSet};

use crate::datetime::DateTime;
use crate::depo;
use crate::rapor::{RaporAyarlari, kaliplari_cikar};

const GELISTIRME: &str = include_str!("../tests/data/laravel_lab/gelistirme.txt");
const DEGERLENDIRME: &str = include_str!("../tests/data/laravel_lab/degerlendirme.txt");

/// xorshift64*: tekrar üretilebilir sayılar.
struct Rastgele(u64);

impl Rastgele {
    fn sayi(&mut self, sinir: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) % sinir
    }

    fn onaltilik(&mut self, boy: usize) -> String {
        (0..boy)
            .map(|_| char::from_digit(self.sayi(16) as u32, 16).unwrap())
            .collect()
    }
}

/// Tablonun bir satırı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hata {
    aile: &'static str,
    grup: &'static str,
    seviye: &'static str,
    /// (sınıf, kod)
    istisna: Option<(&'static str, &'static str)>,
    mesaj: &'static str,
    /// Uygulamadaki yeri: (dosya, satır, fonksiyon)
    yeri: Option<(&'static str, &'static str, &'static str)>,
    /// Fırlatıldığı yer; yoksa uygulamadaki yeri
    atildigi: Option<(&'static str, &'static str)>,
    onceki: Option<(&'static str, &'static str)>,
}

fn tablo(metin: &'static str) -> Vec<Hata> {
    let sinif = |alan: &'static str| {
        let (ad, kod) = alan.strip_suffix(')')?.split_once('(')?;
        Some((ad, kod))
    };
    let hatalar: Vec<Hata> = metin
        .lines()
        .map(|satir| {
            let alanlar: Vec<&str> = satir.split(" | ").collect();
            let [aile, grup, seviye, istisna, mesaj, yeri, atildigi, onceki] = alanlar[..] else {
                panic!("8 alan olmalı: {satir}");
            };
            Hata {
                aile,
                grup,
                seviye,
                istisna: sinif(istisna),
                mesaj,
                yeri: yeri.split_once(':').map(|(dosya, kalan)| {
                    let (satir, fonksiyon) = kalan.split_once(':').expect("satır:fonksiyon");
                    (dosya, satir, fonksiyon)
                }),
                atildigi: atildigi.split_once(':'),
                onceki: sinif(onceki),
            }
        })
        .collect();
    let gruplar: BTreeSet<&str> = hatalar.iter().map(|hata| hata.grup).collect();
    assert_eq!(gruplar.len(), hatalar.len(), "grup adları tekil olmalı");
    hatalar
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bicim {
    /// Laravel'in varsayılanı: Monolog'un satır biçimi, yığın izleriyle.
    Satir,
    /// Monolog'un `JsonFormatter`'ı: her satır bir JSON, yığın izi yok.
    Json,
}

fn mesaj(sablon: &str, zaman: &str, r: &mut Rastgele) -> String {
    const ADLAR: [&str; 24] = [
        "ayse", "mehmet", "zeynep", "emre", "elif", "burak", "deniz", "selin", "kerem", "irem",
        "ozan", "melis", "john", "maria", "peter", "anna", "lucas", "emma", "oscar", "nora",
        "hugo", "clara", "felix", "ida",
    ];
    let mut metin = String::new();
    let mut kalan = sablon;
    while let Some(bas) = kalan.find('{') {
        metin.push_str(&kalan[..bas]);
        let son = kalan[bas..].find('}').map_or(kalan.len(), |son| bas + son);
        let ad = ADLAR[r.sayi(ADLAR.len() as u64) as usize];
        let deger = match kalan.get(bas + 1..son).unwrap_or("") {
            "n" => (1_000 + r.sayi(900_000)).to_string(),
            "k" => (2 + r.sayi(9)).to_string(),
            "ms" => (10_000 + r.sayi(20_000)).to_string(),
            "bayt" => (4_096 * (1 + r.sayi(5_000))).to_string(),
            "yuzde" => (85 + r.sayi(15)).to_string(),
            "para" => format!("{}.{:02}", r.sayi(5_000), r.sayi(100)),
            "ad" => ad.to_owned(),
            "eposta" => format!("{ad}{}@example.test", r.sayi(1_000)),
            "ip" => format!("203.0.{}.{}", r.sayi(256), r.sayi(256)),
            "kod" => format!("SALE{}", 10 + r.sayi(90)),
            "hex2" => r.onaltilik(2),
            "hash" => r.onaltilik(40),
            "uuid" => format!(
                "{}-{}-4{}-a{}-{}",
                r.onaltilik(8),
                r.onaltilik(4),
                r.onaltilik(3),
                r.onaltilik(3),
                r.onaltilik(12)
            ),
            "zaman" => zaman.to_owned(),
            // Yer tutucu değil, JSON gövdesinin ayracı
            _ => {
                metin.push('{');
                kalan = &kalan[bas + 1..];
                continue;
            }
        };
        metin.push_str(&deger);
        kalan = &kalan[son + 1..];
    }
    metin.push_str(kalan);
    metin.replace("\\n", "\n")
}

fn json_metni(metin: &str) -> String {
    serde_json::to_string(metin).unwrap()
}

/// Bir kaydı yazar.
fn yaz(log: &mut String, hata: &Hata, bicim: Bicim, zaman: &str, r: &mut Rastgele) {
    let metin = mesaj(hata.mesaj, zaman, r);
    // Dağıtım araçları her sürümü kendi klasörüne koyar
    let kok = ["/var/www/shop/releases/41", "/var/www/shop/releases/42"][r.sayi(2) as usize];
    let yer = match (hata.atildigi, hata.yeri) {
        (Some((dosya, satir)), _) | (None, Some((dosya, satir, _))) => {
            format!("{kok}/{dosya}:{satir}")
        }
        (None, None) => String::new(),
    };
    if bicim == Bicim::Json {
        let nesne = |(sinif, kod): (&str, &str), onceki: Option<String>| {
            let onceki = onceki.map_or(String::new(), |nesne| format!(",\"previous\":{nesne}"));
            format!(
                "{{\"class\":{},\"message\":{},\"code\":{},\"file\":\"{yer}\"{onceki}}}",
                json_metni(sinif),
                json_metni(&metin),
                if kod.len() == 5 {
                    // PDO'nun kodu bir metindir (`42S02`), ötekiler sayı
                    json_metni(kod)
                } else {
                    kod.to_owned()
                }
            )
        };
        let baglam = hata.istisna.map_or("{}".to_owned(), |istisna| {
            let onceki = hata.onceki.map(|onceki| nesne(onceki, None));
            format!("{{\"exception\":{}}}", nesne(istisna, onceki))
        });
        log.push_str(&format!(
            "{{\"message\":{},\"context\":{baglam},\"level\":400,\"level_name\":\"{}\",\
             \"channel\":\"production\",\"datetime\":\"{}+00:00\",\"extra\":{{}}}}\n",
            json_metni(&metin),
            hata.seviye,
            zaman.replace(' ', "T"),
        ));
        return;
    }
    log.push_str(&format!("[{zaman}] production.{}: {metin} ", hata.seviye));
    let Some(istisna) = hata.istisna else {
        log.push_str(" \n");
        return;
    };
    // Bağlam JSON'dur; Monolog içindeki satır sonlarını yeniden açar
    let kacis = |metin: &str| metin.replace('\\', "\\\\").replace('"', "\\\"");
    let mut izi = |log: &mut String| {
        log.push_str("[stacktrace]\n");
        let cerceve = |sira: usize, dosya: &str, satir: &str, cagri: &str| {
            format!("#{sira} {kok}/{dosya}({satir}): {}\n", kacis(cagri))
        };
        let mut sira = 0;
        if hata.atildigi.is_some() {
            log.push_str(&cerceve(
                sira,
                "vendor/laravel/framework/src/Illuminate/Support/Facades/Facade.php",
                "363",
                "Illuminate\\Foundation\\Application->run(Object(Closure))",
            ));
            sira += 1;
        }
        if let Some((dosya, satir, fonksiyon)) = hata.yeri.filter(|(.., ad)| *ad != "-") {
            // Bir çerçevenin satırı, sıradaki çerçevenin fonksiyonunun içindedir
            if hata.atildigi.is_some() {
                log.push_str(&cerceve(
                    sira,
                    dosya,
                    satir,
                    "Illuminate\\Support\\Facades\\Facade::__callStatic('run', Array)",
                ));
                sira += 1;
            }
            log.push_str(&cerceve(
                sira,
                "vendor/laravel/framework/src/Illuminate/Routing/ControllerDispatcher.php",
                "46",
                &format!("{fonksiyon}(Object(stdClass), {})", r.sayi(100_000)),
            ));
            sira += 1;
        }
        log.push_str(&format!("#{sira} {{main}}\n"));
    };
    let nesne = |(sinif, kod): (&str, &str)| {
        format!(
            "[object] ({}(code: {kod}): {} at {yer})\n",
            kacis(sinif),
            kacis(&metin)
        )
    };
    log.push_str("{\"exception\":\"");
    log.push_str(&nesne(istisna));
    izi(log);
    if let Some(onceki) = hata.onceki {
        log.push_str("\n[previous exception] ");
        log.push_str(&nesne(onceki));
        izi(log);
    }
    log.push_str("\"} \n");
}

/// Bir ailenin (ya da hepsinin) sonucu.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Sonuc {
    dogru_cift: u64,
    bulunan_cift: u64,
    gercek_cift: u64,
}

impl Sonuc {
    fn kesinlik(&self) -> f64 {
        self.dogru_cift as f64 / self.bulunan_cift.max(1) as f64
    }

    fn duyarlilik(&self) -> f64 {
        self.dogru_cift as f64 / self.gercek_cift.max(1) as f64
    }
}

struct Olcum {
    kayit: usize,
    hepsi: Sonuc,
    /// Aynı satırda toplanan farklı gruplar.
    birlesen: BTreeSet<Vec<&'static str>>,
    /// Birden çok satıra dağılan gruplar ve satır sayıları.
    bolunen: BTreeMap<&'static str, usize>,
    /// Her aileden kaç grup tam olarak bir satır.
    aileler: BTreeMap<&'static str, (usize, usize)>,
}

fn olc(hatalar: &[Hata], bicim: Bicim, tohum: u64) -> Olcum {
    let mut r = Rastgele(tohum.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    // JSON'da yığın izi yoktur: aynı istisnanın iki yerini hiçbir şey ayırmaz
    let ayni = |a: &Hata, b: &Hata| match bicim {
        Bicim::Satir => a.grup == b.grup,
        Bicim::Json => (a.istisna, a.mesaj, a.atildigi) == (b.istisna, b.mesaj, b.atildigi),
    };
    let grubu: Vec<&'static str> = hatalar
        .iter()
        .map(|hata| hatalar.iter().find(|ilk| ayni(ilk, hata)).unwrap().grup)
        .collect();
    // Kimi hata bir kez, kimi yüz kez görülür; sıra karışıktır
    let mut sira: Vec<usize> = (0..hatalar.len())
        .flat_map(|no| {
            let adet = [1, 2, 3, 8, 20, 45, 110][r.sayi(7) as usize];
            std::iter::repeat_n(no, adet)
        })
        .collect();
    for i in (1..sira.len()).rev() {
        sira.swap(i, r.sayi(i as u64 + 1) as usize);
    }
    let mut saniye = DateTime::from_record("2026-10-24 00:00:00").epoch_seconds();
    let mut log = String::new();
    for &no in &sira {
        saniye += r.sayi(120) as i64;
        let zaman = DateTime::from_epoch_seconds(saniye).to_string();
        yaz(&mut log, &hatalar[no], bicim, &zaman, &mut r);
    }

    let depo = depo::metinden(&log);
    let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
    let satirlar: Vec<usize> = depo
        .kayitlar()
        .map(|(_, alt_grup)| analiz.alt_grup_satiri[alt_grup as usize])
        .collect();
    assert_eq!(satirlar.len(), sira.len(), "her kayıt okunmalı");

    let mut kesisim: BTreeMap<(usize, &str), u64> = BTreeMap::new();
    let mut satir_boyu: BTreeMap<usize, u64> = BTreeMap::new();
    let mut grup_boyu: BTreeMap<&str, u64> = BTreeMap::new();
    for (&satir, &no) in satirlar.iter().zip(&sira) {
        *kesisim.entry((satir, grubu[no])).or_default() += 1;
        *satir_boyu.entry(satir).or_default() += 1;
        *grup_boyu.entry(grubu[no]).or_default() += 1;
    }
    // Her satırın önceki istisnaları, adetleriyle, logda yazılanlardır; iki sürümün klasörü birleşir
    let mut yazilan: BTreeMap<usize, BTreeMap<String, usize>> = BTreeMap::new();
    for (&satir, &no) in satirlar.iter().zip(&sira) {
        let hata = &hatalar[no];
        if let Some((sinif, _)) = hata.onceki {
            let (dosya, no) = (hata.atildigi)
                .or(hata.yeri.map(|(dosya, no, _)| (dosya, no)))
                .expect("istisnanın bir yeri var");
            let onceki = format!("{sinif} {dosya}:{no}");
            *(yazilan.entry(satir).or_default())
                .entry(onceki)
                .or_default() += 1;
        }
    }
    for (no, satir) in analiz.satirlar.iter().enumerate() {
        let oncekiler = &satir.onceki_istisnalar;
        assert_eq!((oncekiler.baska, oncekiler.saklanmayan), (0, 0));
        let okunan = oncekiler.zincirler.iter().map(|(zincir, adet)| {
            let [halka] = zincir.halkalar() else {
                panic!("tek halka olmalı: {zincir:?}");
            };
            let (dosya, no) = (halka.dosya.as_deref().unwrap(), halka.satir.unwrap());
            (format!("{} {dosya}:{no}", halka.sinif), *adet)
        });
        let yazilan = yazilan.remove(&no).unwrap_or_default();
        assert_eq!(okunan.collect::<BTreeMap<_, _>>(), yazilan);
    }

    let cift = |n: &u64| n * (n - 1) / 2;
    let hepsi = Sonuc {
        dogru_cift: kesisim.values().map(cift).sum(),
        bulunan_cift: satir_boyu.values().map(cift).sum(),
        gercek_cift: grup_boyu.values().map(cift).sum(),
    };
    let mut satirin_gruplari: BTreeMap<usize, Vec<&'static str>> = BTreeMap::new();
    let mut grubun_satirlari: BTreeMap<&'static str, usize> = BTreeMap::new();
    for &(satir, grup) in kesisim.keys() {
        let grup = grubu.iter().copied().find(|ad| *ad == grup).unwrap();
        satirin_gruplari.entry(satir).or_default().push(grup);
        *grubun_satirlari.entry(grup).or_default() += 1;
    }
    let birlesen: BTreeSet<Vec<&'static str>> = (satirin_gruplari.into_values())
        .filter(|gruplar| gruplar.len() > 1)
        .collect();
    let mut aileler: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    for (hata, &grup) in hatalar.iter().zip(&grubu) {
        if hata.grup == grup {
            let tam = grubun_satirlari[grup] == 1
                && !birlesen.iter().any(|gruplar| gruplar.contains(&grup));
            let aile = aileler.entry(hata.aile).or_default();
            aile.0 += usize::from(tam);
            aile.1 += 1;
        }
    }
    Olcum {
        kayit: sira.len(),
        hepsi,
        birlesen,
        bolunen: (grubun_satirlari.into_iter())
            .filter(|&(_, satir)| satir > 1)
            .collect(),
        aileler,
    }
}

/// Bir setin birkaç tohumla ölçümü: (birleşenler, bölünenler). Ayrıntı `--nocapture` ile görülür.
fn set_olc(
    ad: &str,
    metin: &'static str,
    bicim: Bicim,
) -> (BTreeSet<Vec<&'static str>>, BTreeSet<&'static str>) {
    let hatalar = tablo(metin);
    let (mut birlesen, mut bolunen) = (BTreeSet::new(), BTreeSet::new());
    let mut toplam = Sonuc::default();
    let mut kayit = 0;
    let mut aileler: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for tohum in 1..=10 {
        let olcum = olc(&hatalar, bicim, tohum);
        toplam.dogru_cift += olcum.hepsi.dogru_cift;
        toplam.bulunan_cift += olcum.hepsi.bulunan_cift;
        toplam.gercek_cift += olcum.hepsi.gercek_cift;
        kayit += olcum.kayit;
        birlesen.extend(olcum.birlesen);
        bolunen.extend(olcum.bolunen.into_keys());
        for (aile, (tam, hepsi)) in olcum.aileler {
            let yer = aileler.entry(aile).or_default();
            yer.0 += tam;
            yer.1 += hepsi;
        }
    }
    let (kesinlik, duyarlilik) = (toplam.kesinlik(), toplam.duyarlilik());
    println!(
        "{ad} {bicim:?}: {kayit} kayıt, kesinlik {kesinlik:.4}, duyarlılık {duyarlilik:.4}, F1 {:.4}",
        2.0 * kesinlik * duyarlilik / (kesinlik + duyarlilik)
    );
    for (aile, (tam, hepsi)) in &aileler {
        if tam < hepsi {
            println!("  {aile}: {hepsi} grubun {tam} tanesi tam");
        }
    }
    println!("  birleşen {birlesen:?}\n  bölünen {bolunen:?}");
    (birlesen, bolunen)
}

/// Setin birleşen grupları tam olarak `birlesen`, hiçbiri de bölünmüyor. Bir kusur düzelirse liste
/// kısaltılır; uzarsa bir gerilemedir.
fn denetle(ad: &str, metin: &'static str, bicim: Bicim, birlesen: &[&[&'static str]]) {
    let (olculen, bolunen) = set_olc(ad, metin, bicim);
    let beklenen: BTreeSet<Vec<&str>> = birlesen.iter().map(|gruplar| gruplar.to_vec()).collect();
    assert_eq!(
        olculen, beklenen,
        "{ad} {bicim:?}: aynı satırda toplananlar"
    );
    assert!(bolunen.is_empty(), "{ad} {bicim:?}: bölünen {bolunen:?}");
}

#[test]
fn gelistirme_seti() {
    for bicim in [Bicim::Satir, Bicim::Json] {
        let birlesen: [&[&str]; 1] = [&["kargo-404", "kargo-500"]];
        denetle("geliştirme", GELISTIRME, bicim, &birlesen);
    }
}

#[test]
fn degerlendirme_seti() {
    for bicim in [Bicim::Satir, Bicim::Json] {
        let birlesen: [&[&str]; 1] = [&["partner-api-401", "partner-api-502"]];
        denetle("değerlendirme", DEGERLENDIRME, bicim, &birlesen);
    }
}
