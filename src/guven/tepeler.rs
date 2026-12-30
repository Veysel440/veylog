//! Dalgalı bir kalıbın tepeleri ne kadar yükselir?
//!
//! Kayıtları kümeler hâlinde gelen bir kalıpta en yüksek dilimler, varyansın düşündürdüğünden de yüksektir.
//! Kuyruğun biçimini varsaymak yerine tepelerin kendisi ölçülür: log `PARCA` parçaya bölünür, her parçanın
//! tabanını en çok aşan dilimi bulunur. En büyüklerin dağılımı Gumbel'e yaklaşır (uç değer kuramı; Fisher
//! ve Tippett, 1928). Yeri ve ölçeği parçaların çeyreklerinden bulunur: birkaç parçaya sığan bir olay
//! onları değiştirmez. Bir artış, böyle bir tepenin `ANLAMLILIK`tan seyrek ulaşacağı yükseklikteyse
//! dalgayı aşar.
//!
//! Yükseklik, sayının tabana oranının logaritmasıdır; ikisine de 1 eklenir ki seyrek bir kalıbın tek kaydı
//! sonsuz çıkmasın. Tek dilimle birlikte `PENCERELER` kadar ardışık dilimin toplamına da bakılır: süren bir
//! olay, tek tek dilimleri dalganın tepelerini aşmasa da toplamıyla aşabilir.
//!
//! Taban artışlarınkiyle aynıdır (önceki bir saatin medyanı, trafikle büyütülmüş). Kayan medyan bir
//! dilimden ötekine güncellenir; iş dolu dilimlerle doğru orantılıdır.

use super::{
    ANLAMLILIK, Dilim, EN_AZ_ONCE, EN_AZ_PARCA_DILIMI, Kalip, PARCA, adedi, ortanca, parca,
    parca_basi, parcalarin_dilimi, trafik_kati,
};

/// Toplamlarına bakılan ardışık dilimlerin sayıları.
const PENCERELER: [usize; 2] = [1, 3];
/// Dalga, ölçülmesindeki belirsizliğin bu kadar standart sapma üstündeyse vardır.
const DALGA_SAPMASI: f64 = 2.0;
/// Gumbel ölçeğinin alt sınırı: bütün tepeleri aynı olan bir kalıpta da küçük bir fark olay değildir.
const EN_AZ_OLCEK: f64 = 0.05;

/// Her pencere uzunluğu için parça tepelerinin dağılımı.
#[derive(Debug)]
pub struct Tepeler([Gumbel; PENCERELER.len()]);

#[derive(Debug, Clone, Copy)]
pub struct Gumbel {
    yer: f64,
    olcek: f64,
}

impl Gumbel {
    pub fn new(tepeler: &mut [f64], pencere: usize) -> Gumbel {
        // Standart Gumbel'in çeyrekleri arasındaki fark ln(ln 4 / ln(4/3)), medyanı −ln(ln 2)
        let ceyrek = parcalarin_dilimi(tepeler, 0.75) - parcalarin_dilimi(tepeler, 0.25);
        let olcek = (ceyrek / 1.5725).max(EN_AZ_OLCEK / (pencere as f64).sqrt());
        Gumbel {
            yer: parcalarin_dilimi(tepeler, 0.5) - 0.3665 * olcek,
            olcek,
        }
    }

    /// Bir parçanın tepesinin bu yüksekliğe ulaşma ihtimali.
    pub fn ihtimal(self, yukseklik: f64) -> f64 {
        -(-(-(yukseklik - self.yer) / self.olcek).exp()).exp_m1()
    }
}

/// Sayının tabanı ne kadar aştığı.
pub fn yukseklik(adet: usize, taban: f64) -> f64 {
    ((adet + 1) as f64 / (taban + 1.0)).ln()
}

impl Tepeler {
    /// Kalıbın tepeleri; sayıları Poisson'dan ya da trafiğin açıkladığından belirgin biçimde çok
    /// oynamıyorsa None.
    pub fn olc(kalip: &Kalip<'_>) -> Option<Tepeler> {
        let toplam = kalip.zemin.toplam;
        if toplam < PARCA * EN_AZ_PARCA_DILIMI {
            return None;
        }
        // Parçaların varyans / ortalamalarının medyanının standart hatası
        let parca_dilimi = toplam as f64 / PARCA as f64;
        let hata = 1.2533 * (2.0 / (parca_dilimi - 1.0) / PARCA as f64).sqrt();
        let sinir = 1.0 + DALGA_SAPMASI * hata;
        if kalip.dalga <= sinir || trafikten_artan_dalga(kalip) <= sinir {
            return None;
        }

        let mut tepeler = [[0.0_f64; PARCA]; PENCERELER.len()];
        let mut kalibin = KayanOrtanca::new(kalip.dilimler);
        let mut trafigin = KayanOrtanca::new(kalip.zemin.trafik);
        let genislik = kalip.pencere();
        let en_uzun = PENCERELER[PENCERELER.len() - 1];
        let mut sonraki = 0;
        for dolu in kalip.dilimler {
            // Bu dilimi içine alan pencerelerin başları; hiçbirine iki kez bakılmaz
            for bas in sonraki.max((dolu.sira + 1).saturating_sub(en_uzun))..=dolu.sira {
                let no = parca(bas, toplam);
                let parca_sonu = parca_basi(no + 1, toplam);
                let (olagan, trafik) = if bas >= EN_AZ_ONCE {
                    let ilk = bas.saturating_sub(genislik);
                    (kalibin.ortanca(ilk, bas), trafigin.ortanca(ilk, bas))
                } else {
                    let (ilk, son) = (bas + 1, toplam.min(bas + 1 + genislik));
                    (
                        ortanca(kalip.dilimler, ilk, son),
                        ortanca(kalip.zemin.trafik, ilk, son),
                    )
                };
                let olagan = olagan.max(kalip.en_az_taban);
                let (mut adet, mut taban) = (0, 0.0);
                let mut uzunluk = 0;
                for (pencere, tepeler) in PENCERELER.iter().zip(&mut tepeler) {
                    if bas + pencere > parca_sonu {
                        break;
                    }
                    while uzunluk < *pencere {
                        adet += adedi(kalip.dilimler, bas + uzunluk);
                        let kat = trafik_kati(adedi(kalip.zemin.trafik, bas + uzunluk), trafik);
                        taban += olagan * kat.max(1.0);
                        uzunluk += 1;
                    }
                    tepeler[no] = tepeler[no].max(yukseklik(adet, taban));
                }
            }
            sonraki = dolu.sira + 1;
        }
        let mut pencereler = PENCERELER.iter();
        Some(Tepeler(tepeler.map(|mut tepeler| {
            Gumbel::new(&mut tepeler, *pencereler.next().unwrap_or(&1))
        })))
    }

    /// `sira`daki dilimi içine alan pencerelerden biri dalganın tepelerini aşıyor mu? `taban`: bir
    /// dilimde beklenen sayı.
    pub fn asiyor(&self, kalip: &Kalip<'_>, sira: usize, taban: impl Fn(usize) -> f64) -> bool {
        let sinir = ANLAMLILIK / PENCERELER.len() as f64;
        PENCERELER.iter().zip(&self.0).any(|(&pencere, tepeler)| {
            ((sira + 1).saturating_sub(pencere)..=sira)
                .filter(|bas| bas + pencere <= kalip.zemin.toplam)
                .any(|bas| {
                    let dilimler = bas..bas + pencere;
                    let adet = dilimler.clone().map(|k| adedi(kalip.dilimler, k)).sum();
                    let taban = dilimler.map(&taban).sum();
                    tepeler.ihtimal(yukseklik(adet, taban)) < sinir
                })
        })
    }
}

/// `dalga` gibi, ama her dilimde beklenen sayı parçanın ortalaması değil, o dilimdeki trafiğin payıdır:
/// trafikle birlikte dalgalanan bir kalıbın kendi dalgası yoktur.
fn trafikten_artan_dalga(kalip: &Kalip<'_>) -> f64 {
    /// Beklenen sayı sıfıra yakınken tek bir kayıt oranı sonsuza götürmesin.
    const EN_AZ_BEKLENEN: f64 = 0.05;
    let toplam = kalip.zemin.toplam;
    let mut oranlar = [1.0; PARCA];
    for (no, oran) in oranlar.iter_mut().enumerate() {
        let (bas, son) = (parca_basi(no, toplam), parca_basi(no + 1, toplam));
        let (dolular, trafik) = (
            araliktakiler(kalip.dilimler, bas, son),
            araliktakiler(kalip.zemin.trafik, bas, son),
        );
        let toplami = |dilimler: &[Dilim]| dilimler.iter().map(|d| d.adet as f64).sum::<f64>();
        let (kayit, trafik_toplami) = (toplami(dolular), toplami(trafik));
        if kayit == 0.0 {
            continue;
        }
        let uzunluk = (son - bas) as f64;
        let ortalama = kayit / uzunluk;
        let sapma =
            |adet: f64, beklenen: f64| (adet - beklenen).powi(2) / beklenen.max(EN_AZ_BEKLENEN);
        let sapmalar: f64 = if trafik_toplami == 0.0 {
            let bos = uzunluk - dolular.len() as f64;
            let dolu = dolular.iter().map(|d| (d.adet as f64 - ortalama).powi(2));
            (dolu.sum::<f64>() + bos * ortalama * ortalama) / ortalama
        } else {
            // Trafiği olan dilimler, ardından yalnızca kalıbın kaydı olanlar
            let beklenen = |adet: usize| kayit * adet as f64 / trafik_toplami;
            let trafikli = trafik
                .iter()
                .map(|d| sapma(adedi(dolular, d.sira) as f64, beklenen(d.adet)));
            let trafiksiz = dolular
                .iter()
                .filter(|d| adedi(trafik, d.sira) == 0)
                .map(|d| sapma(d.adet as f64, 0.0));
            trafikli.sum::<f64>() + trafiksiz.sum::<f64>()
        };
        *oran = sapmalar / (uzunluk - 1.0);
    }
    parcalarin_dilimi(&mut oranlar, 0.5)
}

fn araliktakiler(dilimler: &[Dilim], bas: usize, son: usize) -> &[Dilim] {
    &dilimler[dilimler.partition_point(|dilim| dilim.sira < bas)
        ..dilimler.partition_point(|dilim| dilim.sira < son)]
}

/// `ortanca`nın aynısı, aralık hep ileri giderken: bir öncekinden farkı kadar iş yapar.
struct KayanOrtanca<'a> {
    dilimler: &'a [Dilim],
    /// Aralıktaki dolu dilimlerin dizideki yerleri: `ilk..son`.
    ilk: usize,
    son: usize,
    /// Onların sayıları, küçükten büyüğe.
    sirali: Vec<usize>,
}

impl<'a> KayanOrtanca<'a> {
    fn new(dilimler: &'a [Dilim]) -> KayanOrtanca<'a> {
        KayanOrtanca {
            dilimler,
            ilk: 0,
            son: 0,
            sirali: Vec::new(),
        }
    }

    fn ortanca(&mut self, bas: usize, son: usize) -> f64 {
        let onceki_son = self.dilimler[..self.son].last().map(|dilim| dilim.sira);
        if onceki_son.is_none_or(|sira| sira < bas) {
            // Aralıkta öncekinden bir şey kalmadı: aradakiler atlanır
            self.sirali.clear();
            self.ilk = self.dilimler.partition_point(|dilim| dilim.sira < bas);
            self.son = self.ilk;
        }
        while self.ilk < self.son && self.dilimler[self.ilk].sira < bas {
            let adet = self.dilimler[self.ilk].adet;
            self.sirali
                .remove(self.sirali.partition_point(|&sayi| sayi < adet));
            self.ilk += 1;
        }
        while let Some(dilim) = self.dilimler.get(self.son).filter(|dilim| dilim.sira < son) {
            let yer = self.sirali.partition_point(|&sayi| sayi < dilim.adet);
            self.sirali.insert(yer, dilim.adet);
            self.son += 1;
        }
        // Boş dilimler dizinin başındaki sıfırlardır
        let (uzunluk, bos) = (son - bas, son - bas - self.sirali.len());
        let sayi = |yer: usize| match yer.checked_sub(bos) {
            Some(yer) => self.sirali[yer] as f64,
            None => 0.0,
        };
        match uzunluk {
            0 => 0.0,
            _ => (sayi((uzunluk - 1) / 2) + sayi(uzunluk / 2)) / 2.0,
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kayan_ortanca_aynisini_verir() {
        // Aralıklı dolu dilimler, tekrar eden sayılar, uzun boşluklar
        let mut tohum = 7_u64;
        let mut sonraki = move |son: u64| {
            tohum = tohum
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (tohum >> 33) % son
        };
        for bosluk in [1, 3, 90] {
            let mut sira = 0;
            let dilimler: Vec<Dilim> = (0..400)
                .map(|_| {
                    sira += 1 + sonraki(bosluk) as usize;
                    Dilim {
                        sira,
                        adet: 1 + sonraki(9) as usize,
                    }
                })
                .collect();
            for genislik in [1, 12, 60] {
                let mut kayan = KayanOrtanca::new(&dilimler);
                let mut son = 1;
                while son < sira + 200 {
                    let bas = son.saturating_sub(genislik);
                    assert_eq!(
                        kayan.ortanca(bas, son),
                        ortanca(&dilimler, bas, son),
                        "{bas}..{son}"
                    );
                    son += 1 + sonraki(4) as usize * sonraki(30) as usize;
                }
            }
        }
        assert_eq!(KayanOrtanca::new(&[]).ortanca(0, 12), 0.0);
    }

    #[test]
    fn gumbel_ceyreklerden_bulunur() {
        // Standart Gumbel'in 24 eşit aralıklı noktası
        let nokta = |sira: usize| -(-((sira as f64 + 0.5) / 24.0).ln()).ln();
        let mut tepeler: Vec<f64> = (0..24).map(nokta).collect();
        let gumbel = Gumbel::new(&mut tepeler, 1);
        assert!((gumbel.olcek - 1.0).abs() < 0.05, "{gumbel:?}");
        assert!(gumbel.yer.abs() < 0.05, "{gumbel:?}");
        assert!((gumbel.ihtimal(4.6) - 0.01).abs() < 0.002);
        // Üç parçadaki dev bir olay tepelerin dağılımını değiştirmez
        tepeler[21..].fill(50.0);
        assert!((Gumbel::new(&mut tepeler, 1).olcek - 1.0).abs() < 0.05);
        // Hepsi aynıysa ölçek sıfır olmaz
        assert_eq!(Gumbel::new(&mut [1.0; 24], 1).olcek, EN_AZ_OLCEK);
    }
}
