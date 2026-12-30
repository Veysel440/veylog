//! Bir ani artışa ne kadar güvenilir: "güçlü" mü, "zayıf" mı?
//!
//! `ani_artis` bir dilimi, kalıbın bütün logdaki medyanından ve MAD'ından uzaksa sıçrama sayar.
//! Dakikada birkaç kayıt yazan bir kalıpta ya da iniş çıkışı bol bir trafikte bu, hiçbir olay
//! yokken de günde onlarca kez olur. Artışların hiçbiri atılmaz; her birine bir etiket verilir.
//! Bir artış iki koşulu da sağlarsa güçlüdür:
//!
//! 1. **Tesadüf değil.** Sıçrayan dilimlerinden en az birinin sayısı tabanın en az `EN_AZ_KAT` katıdır
//!    ve bütün logda böyle bir dilim tesadüfen en çok `ANLAMLILIK` ihtimalle görülürdü (Poisson
//!    dağılımının kuyruğu, dilim sayısına göre düzeltilmiş). Taban, hemen öncesindeki bir saatin (en az
//!    `EN_AZ_PENCERE` dilimin) medyanıdır; yoğun saatlere yavaşça çıkan bir kalıbın gündüzü bu yüzden
//!    güçlü sayılmaz. İki şey hesaba katılır:
//!    - *Trafik.* WARNING'in altındaki kayıtlar o dilimde kaç katına çıktıysa taban da o kadar büyür.
//!    - *Dalga.* Kayıtları bağımsız gelmeyen bir kalıbın sayıları Poisson'dan çok oynar. Ne kadar oynadığı
//!      logun parçalarında ölçülür (varyans / ortalama, parçaların medyanı) ve kuyruk ona göre genişler.
//!      Dalganın ara sıra gelen tepeleri bu kuyruktan da uzundur; böyle bir kalıpta artış, parçaların
//!      tepelerinden beklenenin de üstünde olmalıdır (`tepeler`).
//! 2. **Kalıbın alışkanlığı değil.** Log `PARCA` eşit parçaya bölünür. Benzer bir sıçrama başka
//!    `EN_COK_PARCA` ya da daha çok parçada da varsa artış yineleniyordur: saatte bir toplu yazan bir iş
//!    gibi. Benzer: olağanı en az `BENZER` katı kadar aşan ya da farkı tesadüf olabilecek bir sıçrama.
//!    Parçalar sayılır, artışlar değil: bir saat boyunca kesilip yeniden başlayan tek bir olay kendini
//!    "sık" göstermez. Benzeri `SESSIZ_PARCA` parça boyunca hiç görülmemiş bir artış yeni bir şeyin
//!    başlangıcıdır ve sonra sık yinelense de bu koşulu sağlar.
//!
//! Sabitler yapay loglarla seçildi (`docs/karsilastirma-ve-ani-artis.md`). İş, dolu dilim ve
//! artış sayısıyla doğru orantılıdır; artışlar birbiriyle tek tek karşılaştırılmaz.

use std::cell::OnceCell;

use crate::stats::{median, poisson_upper_tail};
use tepeler::Tepeler;

pub mod suren;
mod tepeler;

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
/// Trafiğin tabanı en çok bu kadar büyütmesine izin verilir: bir olay INFO kayıtlarını da çoğaltabilir.
const EN_COK_TRAFIK: f64 = 10.0;
/// Tek başına bu ihtimalden seyrek görülecek bir sıçrama alışkanlık sayılmaya adaydır. Dilim sayısına
/// göre düzeltilmez: amaç onu bildirmek değil, kalıbın sık sık böyle sıçradığını görmek.
const ALISKANLIK: f64 = 0.001;
const PARCA: usize = 24;
/// Dalga, parçalar en az bu kadar dilimse ölçülür.
const EN_AZ_PARCA_DILIMI: usize = 4;
const BENZER: f64 = 0.7;
const EN_COK_PARCA: usize = 6;
const SESSIZ_PARCA: usize = 6;

/// Bir ani artışın etiketi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guven {
    Guclu,
    /// Zayıf: kalıbın hemen önceki düzeyinden tesadüfle açıklanamayacak kadar uzak değil.
    YakinDuzey,
    /// Zayıf: önceki düzeyinden uzak ama öteki kayıtlar da birlikte artmış.
    Trafik,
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

/// Bir artış: `dilimler` dizisindeki yeri, zirvesinin sayısı ve olağanı ne kadar aştığı.
#[derive(Debug, Clone, Copy)]
pub struct Sicrama {
    pub ilk: usize,
    pub son: usize,
    pub zirve: usize,
    pub fazla: f64,
}

/// Bütün kalıplar için aynı olanlar.
#[derive(Debug, Clone, Copy)]
pub struct Zemin<'a> {
    /// Bir dilimin uzunluğu.
    pub dilim_dakika: u16,
    /// Logun dilim sayısı.
    pub toplam: usize,
    /// WARNING'in altındaki kayıtlar, dilim dilim. Logda yoksa boş: trafik bilinmiyor.
    pub trafik: &'a [Dilim],
}

/// Bir kalıbın artışlarının etiketleri, aynı sırada.
///
/// `dilimler`: kalıbın dolu dilimleri, sırayla. `sicradi`: verilen sayı sıçrama eşiğini geçiyor mu?
pub fn etiketle(
    zemin: &Zemin<'_>,
    dilimler: &[Dilim],
    sicramalar: &[Sicrama],
    sicradi: impl Fn(usize) -> bool,
) -> Vec<Guven> {
    let toplam = zemin.toplam;
    let kayit: usize = dilimler.iter().map(|dilim| dilim.adet).sum();
    let kalip = Kalip {
        zemin,
        dilimler,
        en_az_taban: (kayit as f64 / toplam as f64 / 2.0).clamp(EN_AZ_TABAN, 1.0),
        dalga: dalga(toplam, dilimler),
        tepeler: OnceCell::new(),
    };
    let yeri = |sicrama: &Sicrama| parca(dilimler[sicrama.ilk].sira, toplam);
    let sinir = ANLAMLILIK / toplam as f64;
    // Her artışın sıçrayan dilimlerinin en düşük ihtimali; sınırın altına inince aranmaz
    let ihtimaller: Vec<Ihtimal> = sicramalar
        .iter()
        .map(|sicrama| {
            let mut en_az = Ihtimal::KESIN;
            for dilim in &dilimler[sicrama.ilk..=sicrama.son] {
                if sicradi(dilim.adet) {
                    let ihtimal = kalip.ihtimal(sicrama, *dilim);
                    en_az = en_az.en_az(ihtimal);
                    if ihtimal.hepsiyle < sinir && kalip.dalgayi_asiyor(sicrama, dilim.sira) {
                        en_az.dalgayi_asiyor = true;
                        break;
                    }
                }
            }
            en_az
        })
        .collect();
    // Her parçada başlayan artışların olağanı en çok aşanı ve tesadüf olmayanların en yüksek zirvesi
    let mut en_fazla = [0.0_f64; PARCA];
    let mut zirveler = [0_usize; PARCA];
    for (sicrama, ihtimal) in sicramalar.iter().zip(&ihtimaller) {
        let parca = yeri(sicrama);
        en_fazla[parca] = en_fazla[parca].max(sicrama.fazla);
        if ihtimal.hepsiyle < ALISKANLIK {
            zirveler[parca] = zirveler[parca].max(sicrama.zirve);
        }
    }
    sicramalar
        .iter()
        .zip(&ihtimaller)
        .map(|(sicrama, ihtimal)| {
            if ihtimal.hepsiyle >= sinir {
                return if ihtimal.yalin >= sinir {
                    Guven::YakinDuzey
                } else if ihtimal.trafikle >= sinir {
                    Guven::Trafik
                } else {
                    // Kalıp logun yarısından çoğunda böyle dalgalanıyor
                    Guven::Yinelenen
                };
            }
            if !ihtimal.dalgayi_asiyor {
                return Guven::Yinelenen;
            }
            let benzer = |parca: usize| {
                en_fazla[parca] >= BENZER * sicrama.fazla
                    || zirveler[parca] > 0
                        && kuyruk(sicrama.zirve, zirveler[parca] as f64, kalip.dalga)
                            > ANLAMLILIK / PARCA as f64
            };
            // Kendi parçasında en az kendisi vardır
            let baska = (0..PARCA).filter(|&parca| benzer(parca)).count() - 1;
            let parca = yeri(sicrama);
            let yeni_basladi = parca >= SESSIZ_PARCA && !(parca - SESSIZ_PARCA..parca).any(benzer);
            if baska >= EN_COK_PARCA && !yeni_basladi {
                Guven::Yinelenen
            } else {
                Guven::Guclu
            }
        })
        .collect()
}

/// Dilimin, log `PARCA` eşit parçaya bölününce düştüğü parça.
fn parca(sira: usize, toplam: usize) -> usize {
    // Çarpım taşmasın diye 128 bitle
    (sira as u128 * PARCA as u128 / toplam as u128) as usize
}

/// Bir dilimin sayısının tesadüf olma ihtimali.
#[derive(Debug, Clone, Copy)]
struct Ihtimal {
    /// Yalnızca yakın geçmişine göre.
    yalin: f64,
    /// Trafikteki artış da hesaba katılınca.
    trafikle: f64,
    /// Kalıbın dalgası da hesaba katılınca: etiketi bu belirler.
    hepsiyle: f64,
    /// Tesadüf olmayan dilimlerinden biri dalganın tepelerini de aşıyor mu?
    dalgayi_asiyor: bool,
}

impl Ihtimal {
    const KESIN: Ihtimal = Ihtimal {
        yalin: 1.0,
        trafikle: 1.0,
        hepsiyle: 1.0,
        dalgayi_asiyor: false,
    };

    fn en_az(self, oteki: Ihtimal) -> Ihtimal {
        Ihtimal {
            yalin: self.yalin.min(oteki.yalin),
            trafikle: self.trafikle.min(oteki.trafikle),
            hepsiyle: self.hepsiyle.min(oteki.hepsiyle),
            dalgayi_asiyor: self.dalgayi_asiyor || oteki.dalgayi_asiyor,
        }
    }
}

struct Kalip<'a> {
    zemin: &'a Zemin<'a>,
    dilimler: &'a [Dilim],
    en_az_taban: f64,
    /// Sayıların varyansının ortalamasına oranı; Poisson'da 1.
    dalga: f64,
    /// Dalganın tepeleri; ilk gerektiğinde ölçülür. Kalıp dalgalı değilse None.
    tepeler: OnceCell<Option<Tepeler>>,
}

impl Kalip<'_> {
    fn pencere(&self) -> usize {
        (PENCERE_DAKIKA / usize::from(self.zemin.dilim_dakika.max(1))).max(EN_AZ_PENCERE)
    }

    /// `sicrama`nın `sira`daki diliminin tabanı hangi dilimlerden alınır?
    fn taban_araligi(&self, sicrama: &Sicrama, sira: usize) -> (usize, usize) {
        let pencere = self.pencere();
        if sira >= EN_AZ_ONCE {
            (sira.saturating_sub(pencere), sira)
        } else {
            let bas = self.dilimler[sicrama.son].sira + 1;
            (bas, self.zemin.toplam.min(bas + pencere))
        }
    }

    /// Artış, `sira`daki diliminde, kalıbın kendi dalgasının tepelerinden de belirgin mi?
    fn dalgayi_asiyor(&self, sicrama: &Sicrama, sira: usize) -> bool {
        let Some(tepeler) = self.tepeler.get_or_init(|| Tepeler::olc(self)) else {
            return true;
        };
        let (bas, son) = self.taban_araligi(sicrama, sira);
        let taban = ortanca(self.dilimler, bas, son).max(self.en_az_taban);
        let trafik = self.olagan_trafik(sira, bas, son);
        tepeler.asiyor(self, sira, |k| taban * self.trafigin_kati(k, trafik))
    }

    /// `sicrama`nın bu dolu dilimi tesadüf olabilir mi?
    fn ihtimal(&self, sicrama: &Sicrama, Dilim { sira, adet }: Dilim) -> Ihtimal {
        let (bas, son) = self.taban_araligi(sicrama, sira);
        let taban = ortanca(self.dilimler, bas, son).max(self.en_az_taban);
        let trafikli = taban * self.trafigin_kati(sira, self.olagan_trafik(sira, bas, son));
        let olcu = |taban: f64, dalga: f64| match adet as f64 >= EN_AZ_KAT * taban {
            true => kuyruk(adet, taban, dalga),
            false => 1.0,
        };
        Ihtimal {
            yalin: olcu(taban, 1.0),
            trafikle: olcu(trafikli, 1.0),
            hepsiyle: olcu(trafikli, self.dalga),
            dalgayi_asiyor: false,
        }
    }

    /// Tabanı `bas..son`dan alınan `sira`daki dilimin olağan trafiği; hiç dilim yoksa None.
    fn olagan_trafik(&self, sira: usize, bas: usize, son: usize) -> Option<f64> {
        // Artış logun sonuna kadar sürüyorsa ardında dilim yoktur: önündekiler, az da olsa
        let (bas, son) = if bas < son { (bas, son) } else { (0, sira) };
        (bas < son).then(|| ortanca(self.zemin.trafik, bas, son))
    }

    /// WARNING'in altındaki kayıtlar bu dilimde `olagan`ın en az kaç katı? Azalan trafik tabanı
    /// küçültmez.
    fn trafigin_kati(&self, sira: usize, olagan: Option<f64>) -> f64 {
        olagan.map_or(1.0, |olagan| {
            trafik_kati(adedi(self.zemin.trafik, sira), olagan).max(1.0)
        })
    }
}

/// Trafik `adet` kayıtken `olagan`ın en az kaç katı? Az kayıtta rastgele bir artış bir hatayı
/// gizlemesin diye sayının iki standart sapma altı alınır.
fn trafik_kati(adet: usize, olagan: f64) -> f64 {
    let adet = adet as f64;
    ((adet - 2.0 * adet.sqrt()) / olagan.max(1.0)).min(EN_COK_TRAFIK)
}

/// `sira`daki dilimin sayısı.
fn adedi(dilimler: &[Dilim], sira: usize) -> usize {
    dilimler
        .binary_search_by_key(&sira, |dilim| dilim.sira)
        .map_or(0, |yer| dilimler[yer].adet)
}

/// `no`uncu parçanın ilk dilimi.
fn parca_basi(no: usize, toplam: usize) -> usize {
    (no as u128 * toplam as u128).div_ceil(PARCA as u128) as usize
}

/// Ortalaması `taban` olan sayıların `adet`e ulaşma ihtimali; Poisson'dan `dalga` kat geniş.
fn kuyruk(adet: usize, taban: f64, dalga: f64) -> f64 {
    // Tam çıkması gereken bölümün küsuratı onu bir eksiltmesin
    let bolum = (adet as f64 / dalga * (1.0 + 1e-9)) as usize;
    poisson_upper_tail(bolum, taban / dalga)
}

/// `bas..son` dilimlerindeki sayıların medyanı; dizide olmayan dilimler 0'dır.
fn ortanca(dilimler: &[Dilim], bas: usize, son: usize) -> f64 {
    let sayilar: Vec<usize> = dilimler[dilimler.partition_point(|dilim| dilim.sira < bas)
        ..dilimler.partition_point(|dilim| dilim.sira < son)]
        .iter()
        .map(|dilim| dilim.adet)
        .collect();
    median(son - bas - sayilar.len(), &sayilar).unwrap_or(0.0)
}

/// Kalıbın sayıları Poisson'dan kaç kat çok oynuyor: her parçada varyans / ortalama (kaydı yoksa 1),
/// parçaların medyanı. Logun yarısından azına sığan bir olay kendini "dalga" göstermez.
fn dalga(toplam: usize, dilimler: &[Dilim]) -> f64 {
    if toplam < PARCA * EN_AZ_PARCA_DILIMI {
        return 1.0;
    }
    let mut oranlar: Vec<f64> = dilimler
        .chunk_by(|a, b| parca(a.sira, toplam) == parca(b.sira, toplam))
        .map(|dolular| {
            let no = parca(dolular[0].sira, toplam);
            let uzunluk = (parca_basi(no + 1, toplam) - parca_basi(no, toplam)) as f64;
            let toplami: f64 = dolular.iter().map(|dilim| dilim.adet as f64).sum();
            let kareler: f64 = dolular
                .iter()
                .map(|dilim| (dilim.adet as f64).powi(2))
                .sum();
            let ortalama = toplami / uzunluk;
            (kareler - toplami * ortalama) / (uzunluk - 1.0) / ortalama
        })
        .collect();
    oranlar.resize(PARCA, 1.0);
    parcalarin_dilimi(&mut oranlar, 0.5).max(1.0)
}

/// Parçaların değerlerinin `oran` dilimi (0,5: medyan), aradaki değerlere göre orantılı. Diziyi sıralar.
fn parcalarin_dilimi(degerler: &mut [f64], oran: f64) -> f64 {
    degerler.sort_unstable_by(f64::total_cmp);
    let yer = (degerler.len() - 1) as f64 * oran;
    let alt = degerler[yer as usize];
    let ust = degerler[yer.ceil() as usize];
    alt + (ust - alt) * yer.fract()
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Medyanı 0 olan bir kalıpta sıçrama: puan 3,5'i 5,2 kayıtta geçer.
    fn sicradi(adet: usize) -> bool {
        adet >= 6
    }

    /// Trafiği bilinmeyen bir log.
    fn zemin(dilim_dakika: u16, toplam: usize) -> Zemin<'static> {
        Zemin {
            dilim_dakika,
            toplam,
            trafik: &[],
        }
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
                    zirve: en_cok,
                    fazla: en_cok as f64,
                });
            }
            ilk += grup.len();
        }
        etiketle(&zemin(1, toplam), &dilimler, &sicramalar, sicradi)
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
                zirve,
                fazla: zirve as f64 - 4.0,
            };
            etiketle(&zemin(1, 1_440), &dilimler, &[sicrama], |adet| adet > 9)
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
            zirve: 33,
            fazla: 31.0,
        };
        assert_eq!(
            etiketle(&zemin(1, 1_440), &dilimler, &[sicrama], |adet| adet > 7),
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
                zirve: 80 + patlama,
                fazla: (70 + patlama) as f64,
            };
            etiketle(&zemin(10, 144), &dilimler, &[sicrama], |adet| adet > 20)
        };
        assert_eq!(olcu(0), [Guven::YakinDuzey]);
        assert_eq!(olcu(100), [Guven::Guclu]);
    }

    /// Verilen sayıların etiketleri; `trafik` öteki kayıtlardır. Olağanı `olagan`dır.
    fn gunun_etiketleri(
        olagan: usize,
        adet: impl Fn(usize) -> usize,
        trafik: impl Fn(usize) -> usize,
    ) -> Vec<(usize, Guven)> {
        let dolular = |adet: &dyn Fn(usize) -> usize| -> Vec<Dilim> {
            (0..1_440)
                .map(|sira| Dilim {
                    sira,
                    adet: adet(sira),
                })
                .filter(|dilim| dilim.adet > 0)
                .collect()
        };
        let (dilimler, trafik) = (dolular(&adet), dolular(&trafik));
        let sicramalar: Vec<Sicrama> = (0..dilimler.len())
            .filter(|&yer| dilimler[yer].adet > olagan + 5)
            .map(|yer| Sicrama {
                ilk: yer,
                son: yer,
                zirve: dilimler[yer].adet,
                fazla: (dilimler[yer].adet - olagan) as f64,
            })
            .collect();
        let zemin = Zemin {
            trafik: &trafik,
            ..zemin(1, 1_440)
        };
        let etiketler = etiketle(&zemin, &dilimler, &sicramalar, |adet| adet > olagan + 5);
        let siralar = sicramalar.iter().map(|sicrama| dilimler[sicrama.ilk].sira);
        siralar.zip(etiketler).collect()
    }

    #[test]
    fn trafikle_birlikte_artan_hata_zayiftir() {
        let olay = |sira| if sira == 700 { 20 } else { 4 };
        let duz = |_| 40;
        assert_eq!(gunun_etiketleri(4, olay, duz), [(700, Guven::Guclu)]);
        // Öteki kayıtlar da beş katına çıkmış: hata oranı aynı
        let yogun = |sira| if sira == 700 { 200 } else { 40 };
        assert_eq!(gunun_etiketleri(4, olay, yogun), [(700, Guven::Trafik)]);
        // Trafik iki katı, hata on beş katı: trafik bunu açıklamaz
        let buyuk = |sira| if sira == 700 { 60 } else { 4 };
        let iki_kat = |sira| if sira == 700 { 80 } else { 40 };
        assert_eq!(gunun_etiketleri(4, buyuk, iki_kat), [(700, Guven::Guclu)]);
        // Trafik ne kadar artarsa artsın tabanı en çok on katına çıkarır
        let sel = |sira| if sira == 700 { 100_000 } else { 40 };
        let cok_buyuk = |sira| if sira == 700 { 200 } else { 4 };
        assert_eq!(gunun_etiketleri(4, cok_buyuk, sel), [(700, Guven::Guclu)]);
    }

    /// Artış logun sonuna kadar sürüyorsa ardında dilim yoktur; bu, trafik yoktu demek değildir.
    #[test]
    fn sona_kadar_suren_artisin_duz_trafigi_artmis_sayilmaz() {
        let etiket = |adet: usize, trafik: fn(usize) -> usize| {
            let dilimler: Vec<Dilim> = (6..10).map(|sira| Dilim { sira, adet }).collect();
            let trafik: Vec<Dilim> = (0..10)
                .map(|sira| Dilim {
                    sira,
                    adet: trafik(sira),
                })
                .collect();
            let sicrama = Sicrama {
                ilk: 0,
                son: 3,
                zirve: adet,
                fazla: adet as f64,
            };
            let zemin = Zemin {
                trafik: &trafik,
                ..zemin(1, 10)
            };
            etiketle(&zemin, &dilimler, &[sicrama], sicradi)
        };
        for adet in [10, 15, 20] {
            assert_eq!(etiket(adet, |_| 100), [Guven::Guclu], "{adet}");
        }
        // Trafik gerçekten on katına çıktıysa artış yine zayıftır
        let artan = |sira| if sira < 6 { 100 } else { 2_000 };
        assert_eq!(etiket(10, artan), [Guven::Trafik]);
    }

    /// Parçasında tek kaydı olan bir kalıbın dalgası 1'dir; hesabın küsuratı sayıdan bir kayıt düşürmez.
    #[test]
    fn dalga_kusurati_sayiyi_azaltmaz() {
        for adet in 1..1_000 {
            let yaklasik = kuyruk(adet, 0.5, 1.0 + 2.0 * f64::EPSILON);
            let tam = kuyruk(adet, 0.5, 1.0);
            assert!((yaklasik - tam).abs() <= tam * 1e-6, "{adet}");
        }
    }

    /// Bütün gün dalgalanan bir kalıpta olağan dalgalardan biri güçlü değildir; onları aşan bir olay
    /// güçlüdür. Tek bir olay ise kalıbı dalgalı göstermez.
    #[test]
    fn dalgali_kalipta_yalnizca_dalgayi_asan_gucludur() {
        // On dakikada bir 14, arada 2; öğlen 16
        let dalga = |sira: usize| match sira {
            725 => 16,
            _ if sira % 10 == 5 => 14,
            _ => 2,
        };
        let etiketler = gunun_etiketleri(2, dalga, |_| 40);
        assert_eq!(etiketler.len(), 144);
        assert!(
            etiketler
                .iter()
                .all(|(_, guven)| *guven == Guven::Yinelenen),
            "{etiketler:?}"
        );
        let olayli = |sira| if sira == 728 { 120 } else { dalga(sira) };
        let guclu: Vec<usize> = gunun_etiketleri(2, olayli, |_| 40)
            .into_iter()
            .filter(|(_, guven)| guven.guclu())
            .map(|(sira, _)| sira)
            .collect();
        assert_eq!(guclu, [728]);
    }

    /// Dakikada 2 kayıt yazan, saatte bir farklı yüksekte bir tepe yapan kalıp: çoğu 8–30, biri 60.
    fn oynak(sira: usize) -> usize {
        const TEPELER: [usize; 24] = [
            16, 9, 25, 12, 18, 8, 30, 14, 11, 21, 60, 16, 10, 38, 13, 17, 9, 23, 15, 11, 28, 12,
            19, 34,
        ];
        if sira % 60 == 5 {
            TEPELER[sira / 60]
        } else {
            2
        }
    }

    /// Hiçbir tepesi ötekine benzemese de, dalgası ara sıra böyle yükselen bir kalıbın en yüksek tepesi
    /// olay değildir. Tepelerin hepsinden çok yükseği ya da o yükseklikte süreni olaydır.
    #[test]
    fn dalganin_kendi_tepesi_guclu_degildir() {
        let guclu = |adet: &dyn Fn(usize) -> usize| -> Vec<usize> {
            gunun_etiketleri(2, adet, |_| 40)
                .into_iter()
                .filter(|(_, guven)| guven.guclu())
                .map(|(sira, _)| sira)
                .collect()
        };
        assert!(guclu(&oynak).is_empty());
        assert_eq!(
            gunun_etiketleri(2, oynak, |_| 40)[10],
            (605, Guven::Yinelenen)
        );
        assert_eq!(
            guclu(&|sira| if sira == 930 { 600 } else { oynak(sira) }),
            [930]
        );
        assert!(guclu(&|sira| if sira == 930 { 60 } else { oynak(sira) }).is_empty());
        assert_eq!(
            guclu(&|sira| if (930..933).contains(&sira) {
                60
            } else {
                oynak(sira)
            }),
            [930, 931, 932]
        );
    }

    /// Trafikle birlikte dalgalanan bir kalıbın tepeleri kendi dalgası değildir: trafik düzken aynı
    /// yükseklik bir olaydır.
    #[test]
    fn trafigin_dalgasi_kalibin_dalgasi_sayilmaz() {
        let dalga = |sira| oynak(sira).min(20);
        let olayli = |sira| if sira == 930 { 40 } else { dalga(sira) };
        for (sira, guven) in gunun_etiketleri(2, olayli, |sira| 20 * dalga(sira)) {
            assert_eq!(guven.guclu(), sira == 930, "{sira} {guven:?}");
        }
        for (sira, guven) in gunun_etiketleri(2, olayli, |_| 40) {
            assert!(!guven.guclu(), "{sira}");
        }
    }

    /// Saatlik işin rastgele büyük çıkan bir turu da alışkanlıktır.
    #[test]
    fn saatlik_isin_buyuk_turu_yineleniyordur() {
        let tur = |sira: usize| match sira {
            725 => 14,
            _ if sira % 60 == 5 => 8,
            _ => 0,
        };
        let etiketler = gunun_etiketleri(0, tur, |_| 40);
        assert!(
            etiketler.contains(&(725, Guven::Yinelenen)),
            "{etiketler:?}"
        );
    }

    #[test]
    fn etiketler_artislarin_sayisiyla_yavaslamaz() {
        // 100 bin ayrı artış; ikili karşılaştırma 10 milyar adım olurdu
        let sayilar: Vec<_> = (0..100_000).map(|sira| (sira * 3, 8)).collect();
        assert_eq!(etiketler(300_000, &sayilar).len(), 100_000);
        // Dalgalı kalıbın tepeleri ölçülürken de
        let sayilar: Vec<_> = (0..100_000)
            .map(|sira| (sira * 3, if sira % 97 == 0 { 40 } else { 8 }))
            .collect();
        assert_eq!(etiketler(300_000, &sayilar).len(), 100_000);
    }
}
