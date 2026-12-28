//! Bir ani artışa ne kadar güvenilir: "güçlü" mü, "zayıf" mı?
//!
//! `ani_artis` bir dilimi, kalıbın bütün logdaki medyanından ve MAD'ından uzaksa sıçrama sayar.
//! Dakikada birkaç kayıt yazan bir kalıpta ya da iniş çıkışı bol bir trafikte bu, hiçbir olay
//! yokken de günde onlarca kez olur. Artışların hiçbiri atılmaz; her birine bir etiket verilir.
//! Bir artış iki koşulu da sağlarsa güçlüdür:
//!
//! 1. **Tesadüf değil.** Sıçrayan dilimlerinden en az birinin sayısı, hemen öncesindeki
//!    bir saatin (en az `EN_AZ_PENCERE` dilimin) medyanının en az `EN_AZ_KAT` katıdır ve kayıtlar o sıklıkla birbirinden
//!    bağımsız gelseydi bütün logda böyle bir dilim en çok `ANLAMLILIK` ihtimalle görülürdü
//!    (Poisson dağılımının kuyruğu, dilim sayısına göre düzeltilmiş). Taban yakın geçmişten
//!    alındığı için yoğun saatlere yavaşça çıkan bir kalıbın gündüzü güçlü sayılmaz.
//! 2. **Kalıbın alışkanlığı değil.** Log `PARCA` eşit parçaya bölünür. Benzer bir sıçrama
//!    (olağanı en az `BENZER` katı kadar aşan) başka `EN_COK_PARCA` ya da daha çok parçada da
//!    varsa artış yineleniyordur: saatte bir toplu yazan bir iş gibi. Parçalar sayılır, artışlar
//!    değil: bir saat boyunca kesilip yeniden başlayan tek bir olay kendini "sık" göstermez.
//!    Benzeri `SESSIZ_PARCA` parça boyunca hiç görülmemiş bir artış yeni bir şeyin başlangıcıdır
//!    ve sonra sık yinelense de bu koşulu sağlar.
//!
//! Sabitler yapay loglarla seçildi (`docs/karsilastirma-ve-ani-artis.md`). İş, dolu dilim ve
//! artış sayısıyla doğru orantılıdır; artışlar birbiriyle tek tek karşılaştırılmaz.

use crate::stats::{median, poisson_upper_tail};

/// Taban, dilimden önceki bu kadar dakikanın medyanıdır. Dilim sayısı sabit olsaydı 10
/// dakikalık dilimlerde taban önceki on saatten, sabahınki geceden gelirdi: her sabahın
/// yükselişi güçlü bir artış sayılırdı.
const PENCERE_DAKIKA: usize = 60;
/// Uzun dilimlerde de medyana yetecek kadar dilim.
const EN_AZ_PENCERE: usize = 12;
/// Önünde bundan az dilim varsa taban artıştan sonraki dilimlerden alınır.
const EN_AZ_ONCE: usize = 10;
/// Güçlü bir artış tabanın en az iki katıdır.
const EN_AZ_KAT: f64 = 2.0;
/// Bütün logda tesadüfen böyle bir dilim görülmesinin en yüksek ihtimali.
const ANLAMLILIK: f64 = 0.01;
/// Tabanın alt sınırı, dilim başına kayıt: iki saatte bir kayıtlık bir dakika. Medyanı 0 olan
/// bir kalıp da hiç görülmüyor değildir.
const EN_AZ_TABAN: f64 = 1.0 / 120.0;
const PARCA: usize = 24;
const BENZER: f64 = 0.7;
const EN_COK_PARCA: usize = 6;
const SESSIZ_PARCA: usize = 6;

/// Bir ani artışın etiketi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guven {
    Guclu,
    /// Zayıf: kalıbın hemen önceki düzeyinden tesadüfle açıklanamayacak kadar uzak değil.
    YakinDuzey,
    /// Zayıf: kalıp logun her yanında böyle sıçrıyor.
    Yinelenen,
}

impl Guven {
    pub fn guclu(self) -> bool {
        self == Guven::Guclu
    }
}

/// Bir kalıbın kaydı olan bir dilimi; `sira` logun ilk diliminden sayılır.
#[derive(Debug, Clone, Copy)]
pub struct Dilim {
    pub sira: usize,
    pub adet: usize,
}

/// Bir artış: `dilimler` dizisindeki yeri ve zirvesinin olağanı ne kadar aştığı.
#[derive(Debug, Clone, Copy)]
pub struct Sicrama {
    pub ilk: usize,
    pub son: usize,
    pub fazla: f64,
}

/// Bir kalıbın artışlarının etiketleri, aynı sırada.
///
/// `dilim_dakika`: bir dilimin uzunluğu. `toplam`: logun dilim sayısı. `dilimler`: kalıbın dolu dilimleri, sırayla. `sicradi`:
/// verilen sayı sıçrama eşiğini geçiyor mu?
pub fn etiketle(
    dilim_dakika: u16,
    toplam: usize,
    dilimler: &[Dilim],
    sicramalar: &[Sicrama],
    sicradi: impl Fn(usize) -> bool,
) -> Vec<Guven> {
    let kayit: usize = dilimler.iter().map(|dilim| dilim.adet).sum();
    let en_az_taban = (kayit as f64 / toplam as f64 / 2.0).clamp(EN_AZ_TABAN, 1.0);
    let pencere = (PENCERE_DAKIKA / usize::from(dilim_dakika.max(1))).max(EN_AZ_PENCERE);
    let parca = |sicrama: &Sicrama| {
        // Çarpım taşmasın diye 128 bitle
        let sira = dilimler[sicrama.ilk].sira as u128;
        (sira * PARCA as u128 / toplam as u128) as usize
    };
    // Her parçada başlayan artışların en büyüğü
    let mut en_buyuk = [0.0_f64; PARCA];
    for sicrama in sicramalar {
        let yer = &mut en_buyuk[parca(sicrama)];
        *yer = yer.max(sicrama.fazla);
    }
    sicramalar
        .iter()
        .map(|sicrama| {
            let olagandisi = (sicrama.ilk..=sicrama.son).any(|yer| {
                sicradi(dilimler[yer].adet)
                    && tesaduf_degil(toplam, pencere, dilimler, sicrama, yer, en_az_taban)
            });
            if !olagandisi {
                return Guven::YakinDuzey;
            }
            let parca = parca(sicrama);
            let benzer = |fazla: &f64| *fazla >= BENZER * sicrama.fazla;
            // Kendi parçasında en az kendisi vardır
            let baska = en_buyuk.iter().filter(|fazla| benzer(fazla)).count() - 1;
            let yeni_basladi =
                parca >= SESSIZ_PARCA && !en_buyuk[parca - SESSIZ_PARCA..parca].iter().any(benzer);
            if baska >= EN_COK_PARCA && !yeni_basladi {
                Guven::Yinelenen
            } else {
                Guven::Guclu
            }
        })
        .collect()
}

/// `yer`deki dolu dilimin sayısı, çevresindeki tabana göre tesadüfle açıklanamaz mı?
fn tesaduf_degil(
    toplam: usize,
    pencere: usize,
    dilimler: &[Dilim],
    sicrama: &Sicrama,
    yer: usize,
    en_az_taban: f64,
) -> bool {
    let Dilim { sira, adet } = dilimler[yer];
    let (bas, son) = if sira >= EN_AZ_ONCE {
        (sira.saturating_sub(pencere), sira)
    } else {
        let bas = dilimler[sicrama.son].sira + 1;
        (bas, toplam.min(bas + pencere))
    };
    let komsular = &dilimler[dilimler.partition_point(|dilim| dilim.sira < bas)
        ..dilimler.partition_point(|dilim| dilim.sira < son)];
    let sayilar: Vec<usize> = komsular.iter().map(|dilim| dilim.adet).collect();
    let taban = median(son - bas - sayilar.len(), &sayilar)
        .unwrap_or(0.0)
        .max(en_az_taban);
    adet as f64 >= EN_AZ_KAT * taban && poisson_upper_tail(adet, taban) < ANLAMLILIK / toplam as f64
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Medyanı 0 olan bir kalıpta sıçrama: puan 3,5'i 5,2 kayıtta geçer.
    fn sicradi(adet: usize) -> bool {
        adet >= 6
    }

    /// Verilen (dilim, adet) çiftlerinden, olağanı 0 olan bir kalıbın etiketleri: bitişik
    /// dilimler bir artıştır; içinde sıçrama yoksa artış sayılmaz.
    fn etiketler(toplam: usize, sayilar: &[(usize, usize)]) -> Vec<Guven> {
        let dilimler: Vec<Dilim> = sayilar
            .iter()
            .map(|&(sira, adet)| Dilim { sira, adet })
            .collect();
        let mut sicramalar = Vec::new();
        let mut ilk = 0;
        for grup in dilimler.chunk_by(|a, b| b.sira == a.sira + 1) {
            let en_cok = grup.iter().map(|dilim| dilim.adet).max().unwrap();
            if sicradi(en_cok) {
                sicramalar.push(Sicrama {
                    ilk,
                    son: ilk + grup.len() - 1,
                    fazla: en_cok as f64,
                });
            }
            ilk += grup.len();
        }
        etiketle(1, toplam, &dilimler, &sicramalar, sicradi)
    }

    #[test]
    fn tek_patlama_gucludur() {
        assert_eq!(etiketler(1_440, &[(700, 9)]), [Guven::Guclu]);
        // Logun başında, sonunda ve en kısa logda da
        assert_eq!(etiketler(1_440, &[(0, 9)]), [Guven::Guclu]);
        assert_eq!(etiketler(1_440, &[(1_439, 9)]), [Guven::Guclu]);
        assert_eq!(etiketler(10, &[(4, 9)]), [Guven::Guclu]);
    }

    #[test]
    fn saatlik_is_yineleniyordur() {
        let is: Vec<_> = (0..24).map(|saat| (saat * 60 + 5, 7)).collect();
        assert_eq!(etiketler(1_440, &is), [Guven::Yinelenen; 24]);
        // Aynı kalıbın on katı bir patlaması yine güçlüdür
        let mut olayli = is;
        olayli.insert(12, (690, 70));
        let etiketler = etiketler(1_440, &olayli);
        assert_eq!(etiketler[12], Guven::Guclu);
        assert_eq!(
            etiketler.iter().filter(|etiket| etiket.guclu()).count(),
            1,
            "{etiketler:?}"
        );
    }

    #[test]
    fn kesik_suren_tek_olay_gucludur() {
        // Bir buçuk saat boyunca iki dakikada bir 8 kayıt: 45 ayrı artış, tek olay
        let olay: Vec<_> = (0..45).map(|sira| (600 + sira * 2, 8)).collect();
        let etiketler = etiketler(1_440, &olay);
        assert_eq!(etiketler[0], Guven::Guclu);
        // Sonrakiler olayın kendi düzeyine alışır; ama olay kendini "sık yineleniyor" göstermez
        assert_eq!(etiketler[44], Guven::YakinDuzey);
        assert!(!etiketler.contains(&Guven::Yinelenen), "{etiketler:?}");
    }

    #[test]
    fn sonradan_baslayan_ve_suren_hatanin_basi_gucludur() {
        // 14:00'ten gün sonuna kadar on dakikada bir 8 kayıt
        let hata: Vec<_> = (84..144).map(|sira| (sira * 10, 8)).collect();
        let etiketler = etiketler(1_440, &hata);
        assert_eq!(etiketler[0], Guven::Guclu);
        assert_eq!(etiketler[59], Guven::Yinelenen);
    }

    #[test]
    fn yakin_gecmisine_gore_siradan_olan_tesaduf_olabilir() {
        // Dakikada 4 kayıt yazan bir kalıbın 12'lik bir dakikası; 20'lik olan tesadüf değildir
        let olcu = |zirve: usize| {
            let dilimler: Vec<Dilim> = (0..1_440)
                .map(|sira| Dilim {
                    sira,
                    adet: if sira == 700 { zirve } else { 4 },
                })
                .collect();
            let sicrama = Sicrama {
                ilk: 700,
                son: 700,
                fazla: zirve as f64 - 4.0,
            };
            etiketle(1, 1_440, &dilimler, &[sicrama], |adet| adet > 9)
        };
        assert_eq!(olcu(12), [Guven::YakinDuzey]);
        assert_eq!(olcu(20), [Guven::Guclu]);
    }

    /// Sayıları yavaşça artan bir gündüz, olağan (gece) sayısının kat kat üstüne çıksa da
    /// yakın geçmişine göre sıçramaz.
    #[test]
    fn yavas_yukselis_guclu_degildir() {
        let dilimler: Vec<Dilim> = (0..1_440)
            .map(|sira| Dilim {
                sira,
                adet: 2 + if sira > 800 { (sira - 800) / 20 } else { 0 },
            })
            .collect();
        let sicrama = Sicrama {
            ilk: 820,
            son: 1_439,
            fazla: 31.0,
        };
        assert_eq!(
            etiketle(1, 1_440, &dilimler, &[sicrama], |adet| adet > 7),
            [Guven::YakinDuzey]
        );
    }

    /// Uzun dilimlerde de: 10 dakikada 10 kayıtlık gece, saat 6'dan 12'ye 80'e çıkan sabah.
    #[test]
    fn sabahin_yukselisi_uzun_dilimlerde_de_guclu_degildir() {
        let adet = |sira: usize| match sira {
            0..36 => 10,
            36..72 => 10 + (sira - 36) * 2,
            72..108 => 80 - (sira - 72) * 2,
            _ => 10,
        };
        let olcu = |patlama: usize| {
            let dilimler: Vec<Dilim> = (0..144)
                .map(|sira| Dilim {
                    sira,
                    adet: adet(sira) + if sira == 60 { patlama } else { 0 },
                })
                .collect();
            let sicrama = Sicrama {
                ilk: 37,
                son: 107,
                fazla: (70 + patlama) as f64,
            };
            etiketle(10, 144, &dilimler, &[sicrama], |adet| adet > 20)
        };
        assert_eq!(olcu(0), [Guven::YakinDuzey]);
        assert_eq!(olcu(100), [Guven::Guclu]);
    }

    #[test]
    fn etiketler_artislarin_sayisiyla_yavaslamaz() {
        // 100 bin ayrı artış; ikili karşılaştırma 10 milyar adım olurdu
        let sayilar: Vec<_> = (0..100_000).map(|sira| (sira * 3, 8)).collect();
        assert_eq!(etiketler(300_000, &sayilar).len(), 100_000);
    }
}
