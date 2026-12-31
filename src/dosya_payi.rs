//! Birden çok dosya okunurken bir hatanın hangi dosyalardan geldiği: "Disk dolu" yalnızca `web2`nin
//! logunda mı, bütün sunucularda mı?
//!
//! Kayıt başına hiçbir şey yapılmaz. Dosyalar sırayla okunur ve alt grupların kayıt sayıları zaten
//! tutulur: bir dosya bitince her alt grubun sayısı bir öncekiyle karşılaştırılır, aradaki fark o
//! dosyanın payıdır. Tek dosyada hiç çalışmaz.
//!
//! İkinci kümeleme turu bir alt grubu bölebilir (`Bolme`). Kayıtlar tek tek duruyorsa pay yine
//! kesindir: her kaydın sırası, sırası da dosyasını söyler. Çok büyük bir logda sütunlar özetlenmiş
//! olabilir (`columns`, "Summaries") ve bir özet iki dosyaya yayılabilir; bölünen bir alt grubun payı
//! o zaman bilinemez ve hiç yazılmaz, tahmin edilmez.

use std::collections::HashSet;

/// En çok bu kadar pay saklanır (32 MB). Fazlasında hiçbiri yazılmaz.
const EN_COK_PAY: usize = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Pay {
    alt_grup: u32,
    dosya: u32,
    adet: usize,
}

#[derive(Debug, Clone, Default)]
pub struct DosyaPaylari {
    /// Birinciden sonraki dosyaların ilk kayıtlarının sıraları.
    baslar: Vec<usize>,
    /// Alt grupların son dosya sınırındaki kayıt sayıları.
    sayilan: Vec<usize>,
    paylar: Vec<Pay>,
    /// Payı bilinemeyen alt gruplar.
    belirsiz: HashSet<u32>,
    sigmadi: bool,
}

impl DosyaPaylari {
    /// `dosya` bitti. `adetler`: alt grupların şimdiki kayıt sayıları, numara sırasıyla.
    /// `kayit_sayisi`: şimdiye kadarki bütün kayıtlar.
    pub fn dosya_bitti(
        &mut self,
        dosya: usize,
        adetler: impl ExactSizeIterator<Item = usize>,
        kayit_sayisi: usize,
    ) {
        self.baslar.push(kayit_sayisi);
        self.sayilan.resize(adetler.len(), 0);
        for (no, (sayilan, adet)) in self.sayilan.iter_mut().zip(adetler).enumerate() {
            if adet > *sayilan {
                self.paylar.push(Pay {
                    alt_grup: no as u32,
                    dosya: dosya as u32,
                    adet: adet - *sayilan,
                });
                *sayilan = adet;
            }
        }
        self.sinirla(EN_COK_PAY);
    }

    fn sinirla(&mut self, sinir: usize) {
        if self.sigmadi || self.paylar.len() > sinir {
            self.sigmadi = true;
            self.paylar = Vec::new();
        }
    }

    fn bos(&self) -> bool {
        self.paylar.is_empty()
    }

    fn dosyasi(&self, sira: usize) -> u32 {
        self.baslar.partition_point(|&bas| bas <= sira) as u32
    }

    /// Alt grupların yeniden kurulması başlıyor; saklanan pay yoksa None.
    pub fn bol(&self) -> Option<Bolme<'_>> {
        if self.bos() {
            return None;
        }
        let mut dosya_sayisi = vec![0u32; self.sayilan.len()];
        for pay in &self.paylar {
            dosya_sayisi[pay.alt_grup as usize] += 1;
        }
        Some(Bolme {
            eski: self,
            cok_dosyali: dosya_sayisi.iter().map(|&sayi| sayi > 1).collect(),
            hedef: vec![None; self.sayilan.len()],
            bolunen: HashSet::new(),
            acik: Vec::new(),
            paylar: Vec::new(),
            yayilan: false,
        })
    }

    /// Her tablo satırının dosyaları ve oradaki kayıt sayıları, dosya sırasıyla. Payı bilinmeyen
    /// satırınki boştur. `alt_grup_satiri`: alt grupların satırları.
    pub fn satirlara(
        &self,
        alt_grup_satiri: &[usize],
        satir_sayisi: usize,
    ) -> Vec<Vec<(usize, usize)>> {
        let mut satirlar = vec![Vec::new(); satir_sayisi];
        let mut paylar: Vec<(usize, u32, usize)> = (self.paylar.iter())
            .map(|pay| {
                let satir = alt_grup_satiri[pay.alt_grup as usize];
                (satir, pay.dosya, pay.adet)
            })
            .collect();
        paylar.sort_unstable();
        for (satir, dosya, adet) in paylar {
            let dosyalar: &mut Vec<(usize, usize)> = &mut satirlar[satir];
            match dosyalar.last_mut() {
                Some((son, toplam)) if *son == dosya as usize => *toplam += adet,
                _ => dosyalar.push((dosya as usize, adet)),
            }
        }
        for &alt_grup in &self.belirsiz {
            satirlar[alt_grup_satiri[alt_grup as usize]].clear();
        }
        satirlar
    }
}

/// Alt grupların bölünürken ve birleşirken paylarını taşır (`Depo::bolerek_kur`).
pub struct Bolme<'p> {
    eski: &'p DosyaPaylari,
    /// Eski alt grubun kayıtları birden çok dosyada mı?
    cok_dosyali: Vec<bool>,
    /// Eski alt grubun ilk kaydının düştüğü yeni alt grup.
    hedef: Vec<Option<u32>>,
    /// Eski bir alt grubun kayıtlarını başkalarıyla paylaşan yeni alt gruplar.
    bolunen: HashSet<u32>,
    /// Yeni alt grupların son dosyalarındaki sayıları; dosya değişince `paylar`a yazılır.
    acik: Vec<(u32, usize)>,
    paylar: Vec<Pay>,
    /// Birden çok kaydın özeti, hangi dosyalardan geldiği bilinmeden sayıldı mı?
    yayilan: bool,
}

impl Bolme<'_> {
    /// Eski bir alt grubun `ilk` sıradan başlayan `adet` kaydı yeni bir alt gruba düştü. Kayıtlar
    /// sıralarıyla verilir.
    pub fn kayit(&mut self, eski: u32, yeni: u32, ilk: usize, adet: usize) {
        self.yayilan |= adet > 1 && self.cok_dosyali[eski as usize];
        match self.hedef[eski as usize] {
            None => self.hedef[eski as usize] = Some(yeni),
            Some(onceki) if onceki == yeni => {}
            Some(onceki) => self.bolunen.extend([onceki, yeni]),
        }
        let dosya = self.eski.dosyasi(ilk);
        if yeni as usize == self.acik.len() {
            self.acik.push((dosya, 0));
        }
        let acik = &mut self.acik[yeni as usize];
        if acik.0 != dosya {
            self.paylar.push(Pay {
                alt_grup: yeni,
                dosya: acik.0,
                adet: acik.1,
            });
            *acik = (dosya, 0);
        }
        acik.1 += adet;
    }

    pub fn bitir(mut self) -> DosyaPaylari {
        let mut belirsiz = HashSet::new();
        if self.yayilan {
            // Bölünmeyenlerin payı eskisinden kesin olarak bilinir
            let tasinan = self.eski.paylar.iter().filter_map(|pay| {
                let alt_grup = self.hedef[pay.alt_grup as usize]?;
                Some(Pay { alt_grup, ..*pay })
            });
            self.paylar = tasinan.collect();
            belirsiz = self.bolunen;
        } else {
            for (no, &(dosya, adet)) in self.acik.iter().enumerate() {
                self.paylar.push(Pay {
                    alt_grup: no as u32,
                    dosya,
                    adet,
                });
            }
        }
        let mut yeni = DosyaPaylari {
            baslar: self.eski.baslar.clone(),
            sayilan: Vec::new(),
            paylar: self.paylar,
            belirsiz,
            sigmadi: false,
        };
        yeni.sinirla(EN_COK_PAY);
        yeni
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    struct Rastgele(u64);

    impl Rastgele {
        fn sayi(&mut self, sinir: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % sinir as u64) as usize
        }
    }

    /// Rastgele loglar, dosyalar, bölünmeler ve özetler: pay ya tek tek sayılanla aynıdır ya da hiç
    /// yazılmaz; özet yoksa her zaman yazılır.
    #[test]
    fn paylar_tek_tek_sayilanla_aynidir() {
        let mut rastgele = Rastgele(20261231);
        let mut bilinmeyen = 0;
        for deneme in 0..400 {
            let dosya_sayisi = 2 + rastgele.sayi(5);
            // (dosya, eski alt grup, yeni alt grubun ayırt edeni)
            let mut kayitlar = Vec::new();
            for dosya in 0..dosya_sayisi {
                for _ in 0..rastgele.sayi(40) {
                    let eski = rastgele.sayi(6);
                    // Üçüncü alt grup bölünür, dördüncü ile beşinci birleşir
                    let yeni = match eski {
                        3 => 30 + rastgele.sayi(2),
                        5 => 4,
                        eski => eski,
                    };
                    kayitlar.push((dosya, eski, yeni));
                }
            }
            // Numaralar ilk görülme sırasıyladır
            let mut eskiler = Vec::new();
            let mut adetler = Vec::new();
            let mut paylar = DosyaPaylari::default();
            let mut sira = 0;
            for dosya in 0..dosya_sayisi {
                for &(_, eski, _) in kayitlar.iter().filter(|kayit| kayit.0 == dosya) {
                    let no = eskiler.iter().position(|&bu| bu == eski);
                    let no = no.unwrap_or_else(|| {
                        eskiler.push(eski);
                        adetler.push(0);
                        eskiler.len() - 1
                    });
                    adetler[no] += 1;
                    sira += 1;
                }
                paylar.dosya_bitti(dosya, adetler.iter().copied(), sira);
            }
            let say = |satir_sayisi: usize, satiri: &dyn Fn(&(usize, usize, usize)) -> usize| {
                let mut beklenen = vec![vec![0; dosya_sayisi]; satir_sayisi];
                for kayit in &kayitlar {
                    beklenen[satiri(kayit)][kayit.0] += 1;
                }
                let dolu = |satir: Vec<usize>| -> Vec<(usize, usize)> {
                    satir
                        .into_iter()
                        .enumerate()
                        .filter(|pay| pay.1 > 0)
                        .collect()
                };
                beklenen.into_iter().map(dolu).collect::<Vec<_>>()
            };
            let kimlik: Vec<usize> = (0..eskiler.len()).collect();
            let eski_no = |eski: usize| eskiler.iter().position(|&bu| bu == eski).unwrap();
            assert_eq!(
                paylar.satirlara(&kimlik, eskiler.len()),
                say(eskiler.len(), &|kayit| eski_no(kayit.1))
            );

            // İkinci tur: kayıtlar tek tek ya da `ozet` kayıtlık özetlerle
            let Some(mut bolme) = paylar.bol() else {
                continue;
            };
            let ozet = [1, 1, 7, 30][deneme % 4];
            let mut yeniler = Vec::new();
            for (parca_no, parca) in kayitlar.chunks(ozet).enumerate() {
                let mut gorulen: Vec<(usize, usize)> = Vec::new();
                for (yer, &(_, eski, yeni)) in parca.iter().enumerate() {
                    if gorulen.contains(&(eski, yeni)) {
                        continue;
                    }
                    gorulen.push((eski, yeni));
                    let adet = parca.iter().filter(|k| (k.1, k.2) == (eski, yeni)).count();
                    let no = yeniler.iter().position(|&bu| bu == yeni);
                    let no = no.unwrap_or_else(|| {
                        yeniler.push(yeni);
                        yeniler.len() - 1
                    });
                    bolme.kayit(eski_no(eski) as u32, no as u32, parca_no * ozet + yer, adet);
                }
            }
            let yeni_no = |yeni: usize| yeniler.iter().position(|&bu| bu == yeni).unwrap();
            let kimlik: Vec<usize> = (0..yeniler.len()).collect();
            let bulunan = bolme.bitir().satirlara(&kimlik, yeniler.len());
            let beklenen = say(yeniler.len(), &|kayit| yeni_no(kayit.2));
            for (no, (bulunan, beklenen)) in bulunan.iter().zip(&beklenen).enumerate() {
                if bulunan.is_empty() {
                    assert!(ozet > 1 && yeniler[no] >= 30, "{deneme}");
                    bilinmeyen += 1;
                } else {
                    assert_eq!(bulunan, beklenen, "{deneme}");
                }
            }
        }
        assert!(bilinmeyen > 0);
    }

    #[test]
    fn sinirdan_sonra_hicbir_pay_yazilmaz() {
        let mut paylar = DosyaPaylari::default();
        paylar.dosya_bitti(0, [2, 1].into_iter(), 3);
        paylar.sinirla(1);
        paylar.dosya_bitti(1, [2, 5].into_iter(), 7);
        assert!(paylar.bol().is_none());
        assert_eq!(paylar.satirlara(&[0, 0], 1), [vec![]]);
    }
}
