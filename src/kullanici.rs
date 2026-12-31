//! Bir hata kaç kullanıcının başına geldi? 5000 kayıt, bir döngüye girmiş tek bir kullanıcı da olabilir
//! 5000 kullanıcı da; adet ikisini ayırmaz. Laravel istisna kayıtlarına oturumdaki kullanıcının
//! numarasını yazar (`{"userId":2210,"exception":...`); burada her alt grubun farklı kullanıcıları
//! sayılır.
//!
//! Numaralar saklanmaz, 64 bitlik özetleri saklanır: her alt grupta en küçük `EN_COK_OZET` tanesi
//! ("bottom-k", "k minimum values": Bar-Yossef ve ötekiler, 2002; Beyer ve ötekiler, 2007). O kadar
//! kullanıcıya kadar sayı kesindir. Daha çoğunda tahmindir: özetler [0, 1) aralığına eşit dağılmış
//! sayılar gibidir, k'ıncı en küçüğü `x` ise kullanıcı sayısı yaklaşık `(k - 1) / x`; standart hatası
//! `1 / √(k - 2)`, 1024 özetle %3. Alt gruplar tabloda bir satırda birleşince kümeler de birleşir: hiçbir
//! kümenin atmadığı en büyük özete kadar birleşim eksiksizdir.
//!
//! Bütün alt grupların özetleri birlikte `TOPLAM` taneyi geçerse k yarılanır: çok kullanıcılı satırların
//! tahmini kabalaşır, az kullanıcılılar kesin kalır.

const EN_COK_OZET: usize = 1024;
/// k bundan küçük olmaz.
const EN_AZ_OZET: usize = 16;
/// Saklanan özetler (8 MB).
const TOPLAM: usize = 1 << 20;

/// Bir satırın kullanıcıları.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KullaniciSayisi {
    pub adet: usize,
    /// `adet` bir tahmin mi?
    pub yaklasik: bool,
    /// Satırın, kullanıcısı yazan kayıtları.
    pub kayit: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Kume {
    /// Artan sırada, her biri bir kez.
    ozetler: Vec<u64>,
    /// Daha büyük özetler atıldı mı?
    tasti: bool,
    kayit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kullanicilar {
    /// Alt grupların kümeleri, numara sırasıyla; kullanıcısı olmayan son alt gruplar listede yoktur.
    kumeler: Vec<Kume>,
    /// İkinci kümeleme turu alt grupları yeniden kurduysa kümelerin kayıtlarının düştüğü yeni alt
    /// gruplar.
    hedefler: Option<Vec<Vec<u32>>>,
    toplam: usize,
    k: usize,
}

impl Default for Kullanicilar {
    fn default() -> Self {
        Kullanicilar {
            kumeler: Vec::new(),
            hedefler: None,
            toplam: 0,
            k: EN_COK_OZET,
        }
    }
}

impl Kullanicilar {
    pub fn bos(&self) -> bool {
        self.kumeler.is_empty()
    }

    /// Alt grubun bir kaydı, kullanıcısının özetiyle (`distinct::hash`).
    pub fn ekle(&mut self, alt_grup: u32, ozet: u64) {
        let alt_grup = alt_grup as usize;
        if alt_grup >= self.kumeler.len() {
            self.kumeler.resize_with(alt_grup + 1, Kume::default);
        }
        let kume = &mut self.kumeler[alt_grup];
        kume.kayit += 1;
        let dolu = kume.ozetler.len() >= self.k;
        if dolu && kume.ozetler.last().is_some_and(|&son| ozet > son) {
            kume.tasti = true;
            return;
        }
        let Err(yer) = kume.ozetler.binary_search(&ozet) else {
            return;
        };
        kume.ozetler.insert(yer, ozet);
        if dolu {
            kume.ozetler.pop();
            kume.tasti = true;
            return;
        }
        self.toplam += 1;
        if self.toplam > TOPLAM && self.k > EN_AZ_OZET {
            self.kisalt(self.k / 2);
        }
    }

    fn kisalt(&mut self, k: usize) {
        self.k = k;
        self.toplam = 0;
        for kume in &mut self.kumeler {
            if kume.ozetler.len() > k {
                kume.ozetler.truncate(k);
                kume.ozetler.shrink_to_fit();
                kume.tasti = true;
            }
            self.toplam += kume.ozetler.len();
        }
    }

    /// Alt gruplar yeniden kuruluyor (`Depo::bolerek_kur`): `eski`nin bazı kayıtları `yeni`ye düştü.
    pub fn tasi(&mut self, eski: u32, yeni: u32) {
        let sayi = self.kumeler.len();
        let hedefler = self
            .hedefler
            .get_or_insert_with(|| vec![Vec::new(); sayi])
            .get_mut(eski as usize);
        if let Some(hedefler) = hedefler
            && !hedefler.contains(&yeni)
        {
            hedefler.push(yeni);
        }
    }

    /// Her tablo satırının kullanıcıları; hiçbir kaydında kullanıcı yazmayan satırınki None. Bir alt
    /// grubun kayıtları birden çok satıra dağıldıysa hangi kullanıcının nereye düştüğü bilinmez: o
    /// satırlarınki de None, tahmin edilmez. `alt_grup_satiri`: alt grupların satırları.
    pub fn satirlara(
        &self,
        alt_grup_satiri: &[usize],
        satir_sayisi: usize,
    ) -> Vec<Option<KullaniciSayisi>> {
        let mut satirlar: Vec<Vec<&Kume>> = vec![Vec::new(); satir_sayisi];
        let mut belirsiz = vec![false; satir_sayisi];
        for (no, kume) in self.kumeler.iter().enumerate() {
            if kume.kayit == 0 {
                continue;
            }
            let kendisi = [no as u32];
            let hedefler = match &self.hedefler {
                Some(hedefler) => &hedefler[no][..],
                None => &kendisi,
            };
            let mut yerler = hedefler.iter().map(|&no| alt_grup_satiri[no as usize]);
            let Some(ilk) = yerler.next() else { continue };
            satirlar[ilk].push(kume);
            for yer in yerler.filter(|&yer| yer != ilk) {
                belirsiz[ilk] = true;
                belirsiz[yer] = true;
            }
        }
        let sayilar = satirlar.iter().zip(belirsiz);
        sayilar
            .map(|(kumeler, belirsiz)| (!belirsiz).then(|| birlestir(kumeler)).flatten())
            .collect()
    }
}

/// Kümelerin birleşimindeki kullanıcı sayısı.
fn birlestir(kumeler: &[&Kume]) -> Option<KullaniciSayisi> {
    let kayit: usize = kumeler.iter().map(|kume| kume.kayit).sum();
    if kayit == 0 {
        return None;
    }
    let mut ozetler: Vec<u64> = (kumeler.iter())
        .flat_map(|kume| &kume.ozetler)
        .copied()
        .collect();
    ozetler.sort_unstable();
    ozetler.dedup();
    // Taşan bir kümenin son özetinden sonrası bilinmez
    let tasanlar = kumeler.iter().filter(|kume| kume.tasti);
    let sinir = tasanlar.filter_map(|kume| kume.ozetler.last()).min();
    let adet = match sinir {
        None => ozetler.len(),
        Some(&sinir) => {
            let bilinen = ozetler.partition_point(|&ozet| ozet <= sinir);
            let x = sinir as f64 / 2f64.powi(64);
            // Bilinen farklı kullanıcılardan az, kayıtlardan çok olamaz
            (((bilinen - 1) as f64 / x).round() as usize).clamp(ozetler.len(), kayit)
        }
    };
    Some(KullaniciSayisi {
        adet,
        yaklasik: sinir.is_some(),
        kayit,
    })
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::distinct;
    use std::collections::HashSet;

    fn ozet(kullanici: usize) -> u64 {
        distinct::hash(&kullanici.to_string())
    }

    /// Az kullanıcıda sayı kesindir: alt gruplar birleşse, bölünse de. Birden çok satıra dağılan bir
    /// alt grubun satırları yazılmaz.
    #[test]
    fn az_kullanicida_tek_tek_sayilanla_aynidir() {
        let mut durum = 7_u64;
        let mut sayi = |sinir: usize| {
            durum ^= durum << 13;
            durum ^= durum >> 7;
            durum ^= durum << 17;
            (durum % sinir as u64) as usize
        };
        let mut belirsizler = 0;
        for deneme in 0..300 {
            let mut kullanicilar = Kullanicilar::default();
            let kisi = 1 + sayi(60);
            // (eski alt grup, yeni alt grup, kullanıcı); alt grup 3 bölünür, 4 ile 5 birleşir
            let kayitlar: Vec<(u32, u32, usize)> = (0..1 + sayi(400))
                .map(|_| {
                    let eski = sayi(6) as u32;
                    let yeni = match eski {
                        3 => [3, 5][sayi(2)],
                        5 => 4,
                        eski => eski,
                    };
                    (eski, yeni, sayi(kisi))
                })
                .collect();
            for &(eski, _, kullanici) in &kayitlar {
                kullanicilar.ekle(eski, ozet(kullanici));
            }
            for &(eski, yeni, _) in &kayitlar {
                kullanicilar.tasi(eski, yeni);
            }
            // Satır 2: 3 ile 5. Tek sayılı denemelerde 5 başka bir satırdadır
            let satiri = match deneme % 2 {
                0 => [0, 1, 1, 2, 0, 2],
                _ => [0, 1, 1, 2, 0, 3],
            };
            let bulunan = kullanicilar.satirlara(&satiri, 4);
            for (satir, bulunan) in bulunan.into_iter().enumerate() {
                let onlar = || (kayitlar.iter()).filter(|k| satiri[k.1 as usize] == satir);
                let farkli: HashSet<usize> = onlar().map(|k| k.2).collect();
                let bolundu = [3, 5].map(|yeni| kayitlar.iter().any(|k| k.1 == yeni));
                let beklenen = (!farkli.is_empty()).then(|| KullaniciSayisi {
                    adet: farkli.len(),
                    yaklasik: false,
                    kayit: onlar().count(),
                });
                if deneme % 2 == 1 && satir >= 2 && bolundu == [true, true] {
                    belirsizler += 1;
                    assert_eq!(bulunan, None);
                } else {
                    assert_eq!(bulunan, beklenen, "{deneme}: {satir}");
                }
            }
        }
        assert!(belirsizler > 0);
    }

    #[test]
    fn cok_kullanicida_tahmin_kuramsal_hatanin_icindedir() {
        for kisi in [1_024, 1_025, 5_000, 200_000] {
            let mut kullanicilar = Kullanicilar::default();
            for no in 0..2 * kisi {
                // İki alt grup, aynı kullanıcılar
                kullanicilar.ekle((no / kisi) as u32, ozet(no % kisi));
            }
            let tek = kullanicilar.satirlara(&[0, 1], 2)[0].unwrap();
            let ikisi = kullanicilar.satirlara(&[0, 0], 1)[0].unwrap();
            for bulunan in [tek, ikisi] {
                assert_eq!(bulunan.yaklasik, kisi > EN_COK_OZET);
                let hata = bulunan.adet as f64 / kisi as f64 - 1.0;
                // Dört standart hata
                assert!(hata.abs() < 0.125, "{kisi}: {bulunan:?}");
                if kisi <= EN_COK_OZET {
                    assert_eq!(bulunan.adet, kisi);
                }
            }
        }
    }

    /// Tahminin ortalaması gerçek sayıdır, yayılımı `1 / √(k - 2)`.
    #[test]
    fn tahmin_yansizdir() {
        let kisi = 20_000;
        let hatalar: Vec<f64> = (0..200)
            .map(|deneme| {
                let mut kullanicilar = Kullanicilar::default();
                // Tahmin kayıt sayısıyla sınırlanır; o sınır burada etkisizdir
                for no in 0..2 * kisi {
                    kullanicilar.ekle(0, ozet(deneme * kisi + no % kisi));
                }
                let adet = kullanicilar.satirlara(&[0], 1)[0].unwrap().adet;
                adet as f64 / kisi as f64 - 1.0
            })
            .collect();
        let ortalama = hatalar.iter().sum::<f64>() / 200.0;
        let yayilim = (hatalar.iter().map(|hata| hata * hata).sum::<f64>() / 200.0).sqrt();
        assert!(ortalama.abs() < 0.01, "{ortalama}");
        assert!((0.024..0.038).contains(&yayilim), "{yayilim}");
    }

    #[test]
    fn toplam_sinirlidir_az_kullanicili_satirlar_kesin_kalir() {
        let mut kullanicilar = Kullanicilar::default();
        for alt_grup in 0..3_000 {
            kullanicilar.ekle(alt_grup, 1);
            for no in 0..600 {
                kullanicilar.ekle(3_000 + alt_grup, ozet(no));
            }
            assert!(kullanicilar.toplam <= TOPLAM);
        }
        let kimlik: Vec<usize> = (0..6_000).collect();
        let satirlar = kullanicilar.satirlara(&kimlik, 6_000);
        assert!(kullanicilar.k < EN_COK_OZET);
        for (no, satir) in satirlar.iter().enumerate() {
            let satir = satir.unwrap();
            assert_eq!(satir.yaklasik, no >= 3_000);
            if no < 3_000 {
                assert_eq!(satir.adet, 1);
            } else {
                assert!((300..1_200).contains(&satir.adet), "{satir:?}");
            }
        }
    }
}
