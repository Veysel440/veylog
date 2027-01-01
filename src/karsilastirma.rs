//! İki zaman aralığının karşılaştırılması: yeni çıkan, kaybolan, artan ve azalan kalıplar.
//!
//! Log bir anda (`--karsilastir 15:00`) ikiye bölünür: "önce" ilk kayıttan o ana kadar,
//! "sonra" o andan son kayda kadar. Her kalıp satırının kayıtları iki yarıya sayılır:
//!
//! - yalnızca sonra görülenler: yeni çıkan
//! - yalnızca önce görülenler: kaybolan
//! - ikisinde de görülenler: sonra en az iki kat sık görülüyor, sonrada en az iki kaydı var ve
//!   artış tesadüf değilse artan; önce en az iki kat sık görülüyorduysa aynı şartlarla azalan
//!
//! Sıklık saat başına sayılır, çünkü iki yarı farklı uzunlukta olabilir: 6 saatte 3 kez ile
//! 1 saatte 3 kez aynı şey değildir.
//!
//! `--karsilastir surum` ile an logdan bulunur (`surum`). O zaman "önce" eski sürümün son kaydıyla biter,
//! "sonra" yenisinin ilk kaydıyla başlar; hangi sürümden olduğu bilinmeyen aradaki kayıtlar iki yarıya da
//! sayılmaz. Yalnızca arada görülen bir kalıp, eski sürümün son kaydından önce görülmediği için yenidir.
//!
//! Artışın tesadüf olup olmadığı, iki Poisson sıklığını karşılaştıran koşullu binom testiyle
//! (Przyborowski ve Wilenski, 1940) sınanır. Sıklık değişmediyse bir kalıbın n kaydının her
//! biri, "sonra" yarısına o yarının toplam süredeki payı kadar ihtimalle düşer. Sonraya en az
//! gözlenen kadar kaydın düşme ihtimali (p değeri) %1'den küçükse artış tesadüf sayılmaz.
//! Test üç şeyi hesaba katar:
//!
//! - **Trafik (`Genel`).** Önce yarısında gece varsa ya da log haftalar öncesinden kalan tek bir
//!   kayıtla başlıyorsa her kalıp sonra saatte daha sık görülür. Artan bir kalıp, kalıpların geneli ne
//!   kadar arttıysa onun da en az iki katı artmıştır. Trafiği WARNING'in altındaki kalıplar gösterir.
//!   Logda onlar yoksa genel bir artış bir olay da olabilir: iki kata ulaşırsa hesaba katılmaz.
//! - **Kümeli geliş (`dalgalar`).** Hatalar çoğu zaman birlikte gelir: bir kesinti aynı mesajı on kez
//!   yazdırır, o on kayıt tek bir olaydır. Kalıbın sayıları önceki yarıda Poisson'dan kaç kat çok
//!   oynadıysa test o kadar az kayıtla yapılır (McCullagh ve Nelder, 1989, `quasi-likelihood`). Sonraki
//!   yarının oynaması listeyi değiştirmez, kanıtı değiştirir: onunla da %1'in altında kalan artışların
//!   kanıtı güçlüdür, ötekiler birkaç olaydan gelmiş olabilir.
//! - **Çok sayıda kalıp.** Yüz kalıptan birinde ihtimal kendiliğinden %1'in altına iner. Artanların en
//!   çok `YANLIS_PAYI` kadarının tesadüf olması beklenir (Benjamini ve Hochberg, 1995).
//!
//! Azalan için aynı test iki yarının yerleri değiştirilerek yapılır.
//!
//! Yeni çıkan ve kaybolanların hepsi listelenir; az görülen bir kalıp tesadüfen de yalnızca bir yarıda
//! olabilir. Her birinin yanına kanıtının güçlü mü zayıf mı olduğu yazılır (`kanitla`). Kayıtlar değil,
//! görüldüğü yarının en çok on iki diliminden kaçında görüldüğü sayılır: bir kesintinin yazdırdığı on
//! kayıt tek bir dilimdedir.
//!
//! Logun ilk ve son kaydı ise rastgele düşmez: yarıların sınırlarını onlar belirler. Son kayıt
//! "sonra"ya, ilk kayıt "önce"ye kesin düşer. Test bu yüzden onların dışındaki kayıtlarla
//! yapılır: son kaydın satırında bir kayıt sonradan, ilk kaydınkinde bir kayıt önceden
//! çıkarılır. Çıkarılmasa son kaydı taşıyan bir kalıp, sıklığı hiç değişmediği halde
//! %1 yerine %2–%9 ihtimalle artan sayılırdı. Bir geçişin iki yanındaki kayıtlar da böyledir.

use std::fmt;

use crate::columns::burst_slice;
use crate::datetime::{DateTime, TimePoint};
use crate::depo::{Aralik, Depo};
use crate::kayit::Seviye;
use crate::lang::{self, Lang};
use crate::rapor::KalipAnalizi;
use crate::stats::{
    binomial_upper_tail, discovery_threshold, median_lower_bound, one_sided_p_values,
};
use crate::surum::Gecis;

/// Bir kalıbın "artan" sayılması için sonraki saatlik sıklığın öncekine en az oranı; "azalan" sayılması
/// için öncekinin sonrakine.
pub const ARTIS_KATI: f64 = 2.0;
/// Değişimin tesadüf olma ihtimali (p değeri) bundan küçük olmalı: %1.
pub const ANLAMLILIK: f64 = 0.01;
/// "Artan" sayılmak için sonra yarısında, "azalan" sayılmak için önce yarısında en az bu kadar kayıt
/// olmalı. Tek bir kayıttan sıklık çıkarılamaz: sonra yarısı kısaysa (nokta logun sonuna yakınsa) oraya
/// düşen tek bir kayıt bile yüzlerce kat artış gibi görünür. Son kayıt ise pencerenin sonunu kendisi
/// belirlediği için sonraya her zaman düşer.
pub const EN_AZ_KAYIT: usize = 2;
/// Artanların, azalanların ve kanıtı güçlü denenlerin tesadüf olanlarının beklenen payı en çok budur: %5.
pub const YANLIS_PAYI: f64 = 0.05;

/// Kalıpların genelindeki artış, gerçeğinden en çok bu ihtimalle büyük bulunur.
const GENEL_YANILGISI: f64 = 0.025;
/// Genel artış ölçülürken az görülen kalıplar, iki yarıda da bu kadar kayıtları olana kadar
/// birlikte sayılır.
const OBEK_KAYDI: usize = 5;
/// WARNING'in altında bundan az kayıt varsa trafik ölçülemez: `GENEL_YANILGISI` en az altı öbek ister
/// (½⁶ < 0,025 < ½⁵), her öbeğin iki yarıda da `OBEK_KAYDI` kaydı olur.
pub const EN_AZ_TRAFIK: usize = 6 * 2 * OBEK_KAYDI;
/// Kayıtlarının hepsinin tesadüfen aynı yarıya düşme ihtimali bundan küçük olan bir kalıp yeni çıkmış
/// ya da kaybolmuştur; geneli göstermez.
const TEK_YARIDA: f64 = 0.05;

/// Bir yarıda bu kadar dilim (`columns::burst_slice`) yoksa dalgası ölçülemez.
const EN_AZ_DILIM: usize = 4;
/// Dilimler en çok bu kadar kutuda toplanır.
const KUTU: usize = 24;
/// Yarıda bundan az kaydı olan bir kalıbın kendi dalgası ölçülemez...
const EN_AZ_OLCULEN: usize = 5;
/// ...bundan az olanınki de iyi ölçülemez: dalgası en az öteki kalıplarınki kadar sayılır.
const COK_KAYIT: usize = 20;
/// Bir kalıp, kayıtların zamana nasıl dağıldığını en çok bu kadar kaydı gibi belirler.
const EN_COK_AGIRLIK: usize = 100;
/// Bir kutuda beklenen kayıt, kutulara eşit dağılsalardı beklenenin en az bu kadarıdır: kimsenin
/// kaydı olmayan bir andaki tek bir kayıt sonsuz dalga değildir.
const EN_AZ_PAY: f64 = 0.001;

/// Yeni çıkan ve kaybolan kalıpların kaç ayrı dilimde görüldüğü sayılırken her yarı en çok bu kadar
/// dilime bölünür. Bir dilim `columns::burst_slice`tan, yani çeyrek saatten de kısa olmaz: tek bir olay
/// birkaçını doldururdu.
const DILIM: usize = 12;
/// Kanıtı güçlü bir kalıp en az bu kadar ayrı dilimde görülmüştür: tek bir olay, öteki yarı ne kadar
/// uzun olursa olsun tek bir olaydır.
const EN_AZ_DOLU: usize = 2;

/// Logun nerede bölüneceği (`--karsilastir`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nokta {
    /// Kullanıcının yazdığı an.
    An(TimePoint),
    /// Logdaki son sürüm geçişi. None: daha aranmadı ya da bulunamadı.
    Surum(Option<Gecis>),
}

impl Nokta {
    /// "Sonra" yarısının başladığı an; bir geçişse kendisi de. Geçiş bulunamadıysa None.
    pub fn cozulmus(&self) -> Option<(TimePoint, Option<&Gecis>)> {
        match self {
            Nokta::An(an) => Some((*an, None)),
            Nokta::Surum(gecis) => {
                let gecis = gecis.as_ref()?;
                Some((TimePoint::Full(gecis.yeninin_ilki), Some(gecis)))
            }
        }
    }
}

/// Logun iki yarısından biri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pencere {
    pub baslangic: DateTime,
    /// "Önce" yarısında karşılaştırma noktası, bir geçişte eski sürümün son kaydı; "sonra"da logun son
    /// kaydı.
    pub bitis: DateTime,
    /// Yarının süresi, saniye.
    pub saniye: usize,
    pub kayit_sayisi: usize,
    /// Yalnızca bu yarıda görülen kalıpların kaç ayrı zamanda görüldüğü bu dilimlerle sayılır. İlki
    /// karşılaştırma noktasına bitişiktir; sonuncusu, logun ucundaki, kısa kalabilir.
    pub dilim_sayisi: usize,
    pub dilim_saniye: usize,
}

impl Pencere {
    /// `adet` kaydın bu yarıda saatte kaç kez görüldüğü.
    pub fn saatlik(&self, adet: usize) -> f64 {
        adet as f64 * 3_600.0 / self.saniye as f64
    }

    /// Logun `baslangic`tan `bitis`e süren yarısı; kayıtları sonra sayılır. `en_kisa`: bir dilim bundan
    /// kısa olmaz.
    fn yeni(baslangic: DateTime, bitis: DateTime, saniye: usize, en_kisa: usize) -> Pencere {
        let dilim_saniye = saniye.div_ceil(DILIM).max(en_kisa);
        Pencere {
            baslangic,
            bitis,
            saniye,
            kayit_sayisi: 0,
            dilim_sayisi: saniye.div_ceil(dilim_saniye),
            dilim_saniye,
        }
    }
}

/// Bir kalıp satırının iki yarı arasındaki değişimi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Degisim {
    /// Satırın `KalipAnalizi::satirlar` içindeki sırası.
    pub satir: usize,
    pub once: usize,
    /// Bir geçişte iki yarıya da sayılmayan kayıtları.
    pub arada: usize,
    pub sonra: usize,
    /// Sonraki saatlik sıklığın öncekine oranı. Önce hiç görülmediyse sonsuz, sonra hiç
    /// görülmediyse 0.
    pub kat: f64,
    /// Sıklık değişmeseydi en az bu kadar büyük bir değişimi tesadüfen görme ihtimali.
    pub p_degeri: f64,
    pub kanit: Kanit,
    /// Kalıp yalnızca bir yarıda görüldüyse, o yarının `Pencere::dilim_sayisi` diliminden kaçında
    /// görüldüğü.
    pub dolu: Option<usize>,
}

impl Degisim {
    /// Kalıp sık görüldüğü yarıda ötekinden kaç kat sık; yalnızca birinde görüldüyse sonsuz.
    pub fn sik_kat(&self) -> f64 {
        self.kat.max(self.kat.recip())
    }

    pub fn guclu(&self) -> bool {
        self.kanit == Kanit::Guclu
    }
}

/// Bir değişimin kanıtı. Zayıfsa kalıp, kendisinde hiçbir şey değişmeden de böyle görünebilirdi;
/// değişmediği anlamına gelmez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kanit {
    Guclu,
    /// Zayıf: az görülen bir kalıp tesadüfen de yalnızca bir yarıda görülebilir.
    Tesaduf,
    /// Zayıf: kalıpların geneli de o kadar değişmiş; nedeni trafik de olabilir, bir olay da.
    Genel,
    /// Zayıf: kayıtlar yalnızca birkaç olaydan gelmiş olabilir.
    Olaylar,
}

/// Kalıpların genelindeki değişim.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Genel {
    /// Kalıplar genel olarak sonra saatte bu kadar kat sık; genel bir artış ölçülmediyse 1.
    pub kat: f64,
    /// Kalıplar genel olarak önce saatte bu kadar kat sıktı; genel bir azalış ölçülmediyse 1.
    pub azalis: f64,
    /// WARNING'in altındaki kalıplardan mı ölçüldü? Öyleyse artan ya da azalan, trafiktir.
    pub trafik: bool,
}

impl Genel {
    /// Artan bir kalıp sonra saatte en az bu kadar kat sık.
    pub fn gereken_kat(self) -> f64 {
        ARTIS_KATI * self.sayilan(self.kat)
    }

    /// Azalan bir kalıp önce saatte en az bu kadar kat sıktı.
    pub fn gereken_azalis(self) -> f64 {
        ARTIS_KATI * self.sayilan(self.azalis)
    }

    /// Genel değişimin hesaba katılan kısmı. Bir trafik ölçüsü yokken her şeyin birden iki kat artması
    /// bir olay, iki kat azalması bir olayın bitişi de olabilir: hiçbir değişim gizlenmesin diye
    /// katılmaz.
    fn sayilan(self, kat: f64) -> f64 {
        if self.trafik || kat < ARTIS_KATI {
            kat
        } else {
            1.0
        }
    }
}

/// Karşılaştırmanın sonucu. Listeler kalıp satırlarının sırasını (`--siralama`) korur.
#[derive(Debug)]
pub struct Karsilastirma {
    /// Logun ikiye bölündüğü an; bir geçişte yeni sürümün ilk kaydı.
    pub nokta: DateTime,
    /// Nokta logdan bulunduysa geçiş.
    pub gecis: Option<Gecis>,
    pub once: Pencere,
    /// Eski sürümün son kaydı ile yenisinin ilk kaydı arasındaki kayıtlar; `gecis` yoksa 0.
    pub arada: usize,
    pub sonra: Pencere,
    pub genel: Genel,
    pub yeni: Vec<Degisim>,
    pub kaybolan: Vec<Degisim>,
    pub artan: Vec<Degisim>,
    pub azalan: Vec<Degisim>,
}

/// Karşılaştırma yapılamadı.
#[derive(Debug, PartialEq)]
pub enum KarsilastirmaHatasi {
    /// Logda hiç kayıt yok.
    KayitYok,
    /// Filtreye uyan kayıt yok.
    FiltreyeUyanYok,
    /// Nokta ilk kayıttan sonra ve en geç son kayıtla aynı anda değil: yarılardan biri boş
    /// kalırdı.
    AralikDisi {
        nokta: DateTime,
        ilk: DateTime,
        son: DateTime,
    },
}

impl fmt::Display for KarsilastirmaHatasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self, lang::current()) {
            (KarsilastirmaHatasi::KayitYok, Lang::Tr) => {
                write!(f, "karşılaştırma için logda kayıt yok")
            }
            (KarsilastirmaHatasi::KayitYok, Lang::En) => {
                write!(f, "the log has no records to compare")
            }
            (KarsilastirmaHatasi::FiltreyeUyanYok, Lang::Tr) => {
                write!(f, "karşılaştırma için filtreye uyan kayıt yok")
            }
            (KarsilastirmaHatasi::FiltreyeUyanYok, Lang::En) => {
                write!(f, "no records match the filter to compare")
            }
            (KarsilastirmaHatasi::AralikDisi { nokta, ilk, son }, Lang::Tr) => write!(
                f,
                "karşılaştırma noktası {nokta} logun içinde değil: kayıtlar {ilk} ile {son} arasında"
            ),
            (KarsilastirmaHatasi::AralikDisi { nokta, ilk, son }, Lang::En) => write!(
                f,
                "the comparison point {nokta} is not inside the log: records are between {ilk} and {son}"
            ),
        }
    }
}

impl std::error::Error for KarsilastirmaHatasi {}

impl Karsilastirma {
    /// Logu `nokta`da ikiye bölüp kalıp satırlarını karşılaştırır. `gecis`: nokta bir sürüm geçişiyse o.
    pub fn hesapla(
        depo: &Depo,
        analiz: &KalipAnalizi,
        nokta: TimePoint,
        gecis: Option<&Gecis>,
    ) -> Result<Karsilastirma, KarsilastirmaHatasi> {
        // Yarılar logundur: seviye filtresi kayıtları eler, süreyi kısaltmaz
        let aralik = depo.aralik().filter(|_| depo.kayit_sayisi() > 0);
        // let-else: desen tutmazsa `else` bloğu çalışır ve fonksiyondan çıkar
        let Some(aralik) = aralik else {
            return Err(match depo.filtre() {
                Some(_) => KarsilastirmaHatasi::FiltreyeUyanYok,
                None => KarsilastirmaHatasi::KayitYok,
            });
        };
        let Aralik { ilk, son, .. } = aralik;
        let nokta = nokta.resolve(son);
        // Önce [ilk, once_sonu), sonra [nokta, son]: tam noktadaki kayıt "sonra"dadır. İkisi yalnızca bir
        // geçişte ayrıdır
        let (once_bitis, once_sonu) = match gecis {
            Some(Gecis { eskinin_sonu, .. }) => (*eskinin_sonu, eskinin_sonu.epoch_seconds() + 1),
            None => (nokta, nokta.epoch_seconds()),
        };
        // Bir geçiş, log iki okuma arasında değiştiyse dışarıda kalabilir
        if once_sonu <= ilk.epoch_seconds() || nokta > son {
            return Err(KarsilastirmaHatasi::AralikDisi { nokta, ilk, son });
        }

        // Son kaydın saniyesi de sonra yarısına dahil olduğu için bir saniye eklenir
        let once_saniye = saniye_farki(ilk, DateTime::from_epoch_seconds(once_sonu));
        let sonra_saniye = saniye_farki(nokta, son) + 1;
        let en_kisa = burst_slice(son.epoch_seconds() - ilk.epoch_seconds()) as usize;
        let mut once = Pencere::yeni(ilk, once_bitis, once_saniye, en_kisa);
        let mut sonra = Pencere::yeni(nokta, son, sonra_saniye, en_kisa);

        // Takvimde var olan anlarda zamanların sırası saniyelerinin sırasıdır.
        let nokta_saniye = nokta.epoch_seconds();
        let satir_sayisi = analiz.satirlar.len();
        let (mut once_adetleri, mut sonra_adetleri) =
            (vec![0; satir_sayisi], vec![0; satir_sayisi]);
        // Her satırın görüldüğü dilimler, yarısının `DILIM` diliminden birer bit. İki yarıda da görülen
        // bir satırınki karışıktır; ona bakılmaz
        let mut dilimler = vec![0_u16; satir_sayisi];
        let [once_dilimi, sonra_dilimi] = [once.dilim_saniye, sonra.dilim_saniye];
        let dilim = |saniye: i64| match saniye - nokta_saniye {
            uzaklik if uzaklik >= 0 => uzaklik as usize / sonra_dilimi,
            _ => (once_sonu - 1 - saniye) as usize / once_dilimi,
        };
        // Yarıların sınırını belirleyen kayıtların satırları
        let (mut ilk_satiri, mut son_satiri) = (None, None);
        // Bir geçişin iki yanındaki kayıtların satırları. Aynı saniyede başka kayıtlar da varsa hangisinin
        // sınırı belirlediği bilinmez, hepsi öyle sayılır
        let mut gecis_satiri = vec![[false; 2]; satir_sayisi];
        for kayitlar in depo.kayit_ozetleri() {
            let satir = analiz.alt_grup_satiri[kayitlar.subgroup as usize];
            if aralik.ilk_sira == Some(kayitlar.earliest) {
                ilk_satiri = Some(satir);
            }
            if aralik.son_sira == Some(kayitlar.latest) {
                son_satiri = Some(satir);
            }
            // Bir özetin kayıtları sınırların aynı yanındadır (`columns::Slices`)
            if kayitlar.min_time >= nokta_saniye {
                sonra.kayit_sayisi += kayitlar.count;
                sonra_adetleri[satir] += kayitlar.count;
                gecis_satiri[satir][1] |= gecis.is_some() && kayitlar.min_time == nokta_saniye;
            } else if kayitlar.min_time < once_sonu {
                debug_assert!(kayitlar.max_time < once_sonu);
                once.kayit_sayisi += kayitlar.count;
                once_adetleri[satir] += kayitlar.count;
                gecis_satiri[satir][0] |= gecis.is_some() && kayitlar.max_time == once_sonu - 1;
            } else {
                debug_assert!(kayitlar.max_time < nokta_saniye);
                continue;
            }
            // Bir özet `burst_slice`tan, yani bir dilimden uzun sürmez: aradaki kayıtlar da en eskisinin
            // ya da en yenisinin dilimindedir
            for saniye in [kayitlar.min_time, kayitlar.max_time] {
                dilimler[satir] |= 1 << dilim(saniye);
            }
        }
        // Sıklık değişmediyse bir kaydın sonraya düşme ihtimali: sonranın süredeki payı; trafik
        // arttıysa o kadar daha çok
        let sure_payi = sonra.saniye as f64 / (once.saniye + sonra.saniye) as f64;
        let (genel, trafik_payi) = genel(analiz, &once_adetleri, &sonra_adetleri, sure_payi);
        let mut artan = Yon::yeni(genel, genel.kat, sure_payi);
        let mut azalan = Yon::yeni(genel, genel.azalis, 1.0 - sure_payi);

        let (mut yeni, mut kaybolan) = (Vec::new(), Vec::new());
        let adetler = once_adetleri.iter().zip(&sonra_adetleri);
        for (sira, (satir, (&once_adet, &sonra_adet))) in
            analiz.satirlar.iter().zip(adetler).enumerate()
        {
            let tek_yarida = once_adet == 0 || sonra_adet == 0;
            let degisim = Degisim {
                satir: sira,
                once: once_adet,
                arada: satir.adet - once_adet - sonra_adet,
                sonra: sonra_adet,
                // Sonra 0 ise 0
                kat: if once_adet == 0 {
                    f64::INFINITY
                } else {
                    sonra.saatlik(sonra_adet) / once.saatlik(once_adet)
                },
                p_degeri: 1.0,
                kanit: Kanit::Tesaduf,
                dolu: tek_yarida.then(|| dilimler[sira].count_ones() as usize),
            };
            // Test, sınırı belirleyen kayıtlar çıkarılarak yapılır: rastgele düşmezler. Bir geçişinkiler
            // yalnızca sık yarıdan: ötekinden çıkarmak değişimi büyütürdü
            let rastgele_once = once_adet - usize::from(ilk_satiri == Some(sira));
            let rastgele_sonra = sonra_adet - usize::from(son_satiri == Some(sira));
            let [once_siniri, sonra_siniri] = gecis_satiri[sira].map(usize::from);
            if once_adet == 0 {
                yeni.push(degisim);
            } else if sonra_adet == 0 {
                kaybolan.push(degisim);
            } else {
                if sonra_adet >= EN_AZ_KAYIT {
                    artan.sina(degisim, [rastgele_sonra - sonra_siniri, rastgele_once]);
                }
                if once_adet >= EN_AZ_KAYIT {
                    azalan.sina(degisim, [rastgele_once - once_siniri, rastgele_sonra]);
                }
            }
        }
        // Trafik ölçülebildiyse paylardan büyük olanı: kanıt hangisi doğruysa ona göre de güçlü olmalı
        let (sonra_payi, once_payi) = trafik_payi.map_or((sure_payi, 1.0 - sure_payi), |pay| {
            (pay.1.max(sure_payi), (1.0 - pay.0).max(1.0 - sure_payi))
        });
        // Sınırı belirleyen kayıtların dilimleri sayılmaz; geçişinkiler ona bitişik olan ilk dilimdir
        let rastgele = |sinir_satiri: Option<usize>, sinir: DateTime| {
            let (dilimler, gecis_satiri) = (&dilimler, &gecis_satiri);
            move |degisim: &Degisim| {
                let mut dolu = dilimler[degisim.satir];
                if sinir_satiri == Some(degisim.satir) {
                    dolu &= !(1 << dilim(sinir.epoch_seconds()));
                }
                if gecis_satiri[degisim.satir].contains(&true) {
                    dolu &= !1;
                }
                dolu.count_ones() as usize
            }
        };
        let (sondaki, bastaki) = (rastgele(son_satiri, son), rastgele(ilk_satiri, ilk));
        kanitla(&mut yeni, &sonra, sonra_payi, sondaki, satir_sayisi);
        kanitla(&mut kaybolan, &once, once_payi, bastaki, satir_sayisi);

        let mut sonuc = Karsilastirma {
            nokta,
            gecis: gecis.cloned(),
            arada: depo.kayit_sayisi() - once.kayit_sayisi - sonra.kayit_sayisi,
            once,
            sonra,
            genel,
            yeni,
            kaybolan,
            artan: Vec::new(),
            azalan: Vec::new(),
        };
        if artan.adaylar.is_empty() && azalan.adaylar.is_empty() {
            return Ok(sonuc);
        }

        // Kümeler halinde gelen bir kalıbın kayıtları, küme sayısı kadar bağımsız olaydır
        let son_saniye = son.epoch_seconds() + 1;
        let once = [ilk.epoch_seconds(), once_sonu];
        let once = dalgalar(depo, analiz, &once_adetleri, once, en_kisa as i64);
        let sonra = [nokta_saniye, son_saniye];
        let sonra = dalgalar(depo, analiz, &sonra_adetleri, sonra, en_kisa as i64);
        let dalgalar = [once.as_deref(), sonra.as_deref()];
        sonuc.artan = artan.degisenler(dalgalar, sonra.is_some());
        sonuc.azalan = azalan.degisenler(dalgalar, once.is_some());
        Ok(sonuc)
    }
}

/// Bir yönde değişen kalıpların aranması. Sık yarı, kalıbın daha sık görüldüğü yarıdır: artanlarda sonra,
/// azalanlarda önce.
struct Yon {
    /// Sık yarıdaki sıklık ötekinin en az bu kadar katı olmalı; sıklık değişmediyse bir kaydın sık yarıya
    /// düşme ihtimali.
    gereken: (f64, f64),
    /// Nedeni bilinmeyen bir genel değişim de sayılırsa aynı ikisi: güçlü bir kanıt ona göre de güçlüdür.
    genelle: (f64, f64),
    sinanan: usize,
    /// Kayıtlar bağımsız gelseydi değişmiş sayılacaklar; iki yarıdaki rastgele kayıtları, önce sık
    /// yarınınki.
    adaylar: Vec<(Degisim, [usize; 2])>,
}

impl Yon {
    /// `genel_kat`: bütün kalıplar sık yarıda bu kadar kat sık; `sure_payi`: o yarının süredeki payı.
    fn yeni(genel: Genel, genel_kat: f64, sure_payi: f64) -> Yon {
        let sartlar = |genel_kat: f64| {
            let pay = if genel_kat > 1.0 {
                genel_kat * sure_payi / (1.0 - sure_payi + genel_kat * sure_payi)
            } else {
                sure_payi
            };
            (ARTIS_KATI * genel_kat, pay)
        };
        Yon {
            gereken: sartlar(genel.sayilan(genel_kat)),
            genelle: sartlar(genel_kat),
            sinanan: 0,
            adaylar: Vec::new(),
        }
    }

    fn sina(&mut self, degisim: Degisim, [sik, seyrek]: [usize; 2]) {
        self.sinanan += 1;
        let (gereken, pay) = self.gereken;
        if degisim.sik_kat() < gereken {
            return;
        }
        let p_degeri = binomial_upper_tail(sik + seyrek, sik, pay);
        if p_degeri < ANLAMLILIK {
            (self.adaylar).push((
                Degisim {
                    p_degeri,
                    ..degisim
                },
                [sik, seyrek],
            ));
        }
    }

    /// Adaylardan, önceki yarının dalgası ve sınanan kalıpların sayısı hesaba katılınca da tesadüf
    /// sayılmayanlar. Kanıtı güçlü olanlar, genel değişim ve sonraki yarının dalgası sayılınca da öyledir.
    /// `dalgalar`: önceki ve sonraki yarınınkiler; `sik_olculdu`: sık yarınınki ölçülebildi mi?
    fn degisenler(self, dalgalar: [Option<&[f64]>; 2], sik_olculdu: bool) -> Vec<Degisim> {
        let [once, sonra] = dalgalar;
        let p_degeri = |pay: f64, dalgalar: Option<&[f64]>, aday: &(Degisim, [usize; 2])| {
            let (degisim, [sik, seyrek]) = *aday;
            let dalga = dalgalar.map_or(1.0, |dalgalar| dalgalar[degisim.satir]);
            if dalga <= 1.0 {
                return binomial_upper_tail(sik + seyrek, sik, pay);
            }
            // Yuvarlama değişimi büyütmez: sık yarının olayları aşağı, ötekininkiler yukarı. Tam çıkması
            // gereken bir bölümün küsuratı onu değiştirmesin
            let sik = (sik as f64 / dalga * (1.0 + 1e-9)) as usize;
            let seyrek = (seyrek as f64 / dalga * (1.0 - 1e-9)).ceil() as usize;
            binomial_upper_tail(sik + seyrek, sik, pay)
        };
        let gecenler = |p_degerleri: &[f64]| -> Vec<bool> {
            let sinir = tesaduf_siniri(p_degerleri.iter().copied(), self.sinanan);
            p_degerleri.iter().map(|&p| p <= sinir).collect()
        };

        let mut adaylar = self.adaylar;
        for aday in &mut adaylar {
            aday.0.p_degeri = (aday.0.p_degeri).max(p_degeri(self.gereken.1, once, aday));
        }
        let p_degerleri: Vec<f64> = adaylar.iter().map(|(d, _)| d.p_degeri).collect();
        let mut kalan = gecenler(&p_degerleri).into_iter();
        adaylar.retain(|_| kalan.next() == Some(true));

        let (gereken, pay) = self.genelle;
        let genelle: Vec<f64> = (adaylar.iter())
            .map(|aday| {
                if aday.0.sik_kat() < gereken {
                    return 1.0;
                }
                p_degeri(pay, None, aday).max(p_degeri(pay, once, aday))
            })
            .collect();
        let olaylarla: Vec<f64> = (adaylar.iter().zip(&genelle))
            .map(|(aday, &genelle)| genelle.max(p_degeri(pay, sonra, aday)))
            .collect();
        (adaylar
            .into_iter()
            .zip(gecenler(&genelle))
            .zip(gecenler(&olaylarla)))
        .map(|(((degisim, _), genelle), olaylarla)| Degisim {
            kanit: if !genelle {
                Kanit::Genel
            } else if !(olaylarla && sik_olculdu) {
                Kanit::Olaylar
            } else {
                Kanit::Guclu
            },
            ..degisim
        })
        .collect()
    }
}

/// `sinanan` kalıptan bulunan değişimlerin en büyük p değeri: bundan büyük olanlar tesadüf olabilir.
///
/// Zaten anlamlı sayılmayacaklar verilse de bakılmaz. Sınırı onlar yükseltseydi, altında kalanlardan
/// yalnızca anlamlıları seçmek yanlış payının güvencesini bozardı.
fn tesaduf_siniri(p_degerleri: impl Iterator<Item = f64>, sinanan: usize) -> f64 {
    let mut p_degerleri: Vec<f64> = p_degerleri.filter(|&p| p < ANLAMLILIK).collect();
    discovery_threshold(&mut p_degerleri, sinanan, YANLIS_PAYI)
}

/// Yalnızca `yari`da görülen kalıpların p değerleri ve kanıtlarının gücü. `pay`: sürenin ya da
/// trafiğin en çok bu kadarı o yarıdadır. `rastgele`: kalıbın görüldüğü dilimlerin sayısı, yarının
/// ucunu belirleyen kaydınki dışında; o kayıt rastgele düşmez.
///
/// Hiçbir kalıp çıkarılmaz: ilk kez görülen bir hata tek kayıtla bile önemlidir.
fn kanitla(
    degisimler: &mut [Degisim],
    yari: &Pencere,
    pay: f64,
    rastgele: impl Fn(&Degisim) -> usize,
    sinanan: usize,
) {
    if degisimler.is_empty() {
        return;
    }
    let yeterli = |degisim: &&mut Degisim| rastgele(degisim) >= EN_AZ_DOLU;
    let p_degerleri = one_sided_p_values(yari.dilim_sayisi, pay);
    for degisim in &mut *degisimler {
        degisim.p_degeri = p_degerleri[rastgele(degisim)];
    }
    let adaylar = degisimler.iter_mut().filter(yeterli);
    let sinir = tesaduf_siniri(adaylar.map(|degisim| degisim.p_degeri), sinanan);
    for degisim in degisimler.iter_mut().filter(yeterli) {
        if degisim.p_degeri <= sinir {
            degisim.kanit = Kanit::Guclu;
        }
    }
}

/// Kalıplar genel olarak sonra ne kadar sıklaştı ya da seyrekleşti? `sure_payi`: sonranın süredeki
/// payı. Ölçülebildiyse kayıtların sonradaki payının sınırları da döner (`genel_pay`).
pub fn genel(
    analiz: &KalipAnalizi,
    once_adetleri: &[usize],
    sonra_adetleri: &[usize],
    sure_payi: f64,
) -> (Genel, Option<(f64, f64)>) {
    // Çok görülenden aza. Eşitler metinlerinin sırasıyla: rapordaki sıra zamana bağlı olabilir
    let adetler = once_adetleri.iter().zip(sonra_adetleri);
    let mut satirlar: Vec<_> = analiz.satirlar.iter().zip(adetler).collect();
    satirlar.sort_by(|(a, _), (b, _)| b.adet.cmp(&a.adet).then_with(|| a.kalip.cmp(&b.kalip)));
    for trafik in [true, false] {
        let sayilar: Vec<(usize, usize)> = (satirlar.iter())
            .filter(|(satir, _)| !trafik || satir.seviye < Seviye::Warning)
            .map(|&(_, (&once, &sonra))| (once, sonra))
            .collect();
        if let Some((alt, ust)) = genel_pay(&sayilar) {
            // Payların değil, sıklıkların oranı
            let kat = |pay: f64| pay / (1.0 - pay) * (1.0 - sure_payi) / sure_payi;
            let genel = Genel {
                kat: kat(alt).max(1.0),
                azalis: kat(ust).recip().max(1.0),
                trafik,
            };
            return (genel, Some((alt, ust)));
        }
    }
    let genel = Genel {
        kat: 1.0,
        azalis: 1.0,
        trafik: false,
    };
    (genel, None)
}

/// Kalıpların kayıtlarının ne kadarı sonrada? Ortancanın alt ve üst sınırı: gerçeği ancak
/// `GENEL_YANILGISI` ihtimalle alttakinden küçük, o ihtimalle de üsttekinden büyüktür. Kayıt azsa None.
/// `satirlar`: kalıpların önceki ve sonraki kayıtları, çok görülenden aza.
///
/// Az görülen bir kalıbın kendi payı bir şey söylemez: sonra yarısı beş dakikaysa çoğunun orada hiç
/// kaydı yoktur, olanınki ise büyük görünür. Kalıplar bu yüzden iki yarıda da yeterince kayıtları
/// olana kadar birlikte sayılır, ortanca bu öbeklerindir.
fn genel_pay(satirlar: &[(usize, usize)]) -> Option<(f64, f64)> {
    let paylar = |ortanca: Option<f64>| {
        let mut paylar = Vec::new();
        let mut obek = (0, 0);
        for &(once, sonra) in satirlar {
            let tesaduf = match (ortanca, once, sonra) {
                (Some(pay), 0, _) => pay.powf(sonra as f64),
                (Some(pay), _, 0) => (1.0 - pay).powf(once as f64),
                _ => 1.0,
            };
            if tesaduf < TEK_YARIDA {
                continue;
            }
            obek = (obek.0 + once, obek.1 + sonra);
            if obek.0.min(obek.1) >= OBEK_KAYDI {
                paylar.push(obek.1 as f64 / (obek.0 + obek.1) as f64);
                obek = (0, 0);
            }
        }
        paylar
    };
    // Üst sınır, öteki yarının paylarının alt sınırıdır
    let sinirlar = |paylar: &mut [f64]| {
        let alt = median_lower_bound(paylar, GENEL_YANILGISI)?;
        let mut otekiler: Vec<f64> = paylar.iter().map(|pay| 1.0 - pay).collect();
        let ust = 1.0 - median_lower_bound(&mut otekiler, GENEL_YANILGISI)?;
        Some((alt, ust))
    };
    let mut hepsi = paylar(None);
    let ilk = sinirlar(&mut hepsi)?;
    // Yeni çıkan ve kaybolan kalıplar, ilk ortancaya göre belli olur; ikinci kez onlarsız ölçülür
    let orta = hepsi.len() / 2;
    let (_, &mut ortanca, _) = hepsi.select_nth_unstable_by(orta, f64::total_cmp);
    Some(sinirlar(&mut paylar(Some(ortanca))).unwrap_or(ilk))
}

/// Her satırın sayıları bir yarıda Poisson'dan kaç kat çok oynuyor; en az 1. Yarı kısaysa ölçülemez: None.
/// `adetler`: satırların o yarıdaki kayıtları; yarı `bas`tan `son`a sürer, `son` içinde değildir.
/// `uzunluk`: sütunların dilimi (`columns::burst_slice`), özetlenmiş kayıtlar da tam olarak bir
/// dilimdedir.
///
/// Yarı kutulara bölünür. Bir kalıbın kayıtlarının, birbirinden bağımsız gelselerdi kutulara
/// nasıl dağılacağını öteki kalıplar söyler: gece herkes susar. Pearson'ın χ² istatistiğinin
/// serbestlik derecesine oranı o zaman 1 çevresindedir; kayıtlar onarlı kümelerle gelirse 10
/// çevresinde. Kaydı az olan kalıpların kendi oranı güvenilmezdir, onlar için bütün kalıplarınkinin
/// ortancası geçerlidir.
fn dalgalar(
    depo: &Depo,
    analiz: &KalipAnalizi,
    adetler: &[usize],
    [bas, son]: [i64; 2],
    uzunluk: i64,
) -> Option<Vec<f64>> {
    let dilim = |saniye: i64| saniye.div_euclid(uzunluk);
    let ilk_dilim = dilim(bas);
    let dilim_sayisi = (dilim(son - 1) - ilk_dilim) as usize + 1;
    if dilim_sayisi < EN_AZ_DILIM {
        return None;
    }
    let kutu_sayisi = dilim_sayisi.min(KUTU);
    let mut sayilar: Vec<Option<Box<[usize; KUTU]>>> = adetler
        .iter()
        .map(|&adet| (adet >= EN_AZ_OLCULEN).then(Box::default))
        .collect();
    let mut azlar = [0; KUTU];
    for kayitlar in depo.kayit_ozetleri() {
        if (bas..son).contains(&kayitlar.min_time) {
            let kutu = (dilim(kayitlar.min_time) - ilk_dilim) as usize * kutu_sayisi / dilim_sayisi;
            match &mut sayilar[analiz.alt_grup_satiri[kayitlar.subgroup as usize]] {
                Some(sayilar) => sayilar[kutu] += kayitlar.count,
                None => azlar[kutu] += kayitlar.count,
            }
        }
    }

    let agirlik = |adet: usize| adet.min(EN_COK_AGIRLIK) as f64 / adet as f64;
    let mut profil = azlar.map(|adet| adet as f64);
    for (&adet, sayilar) in adetler.iter().zip(&sayilar) {
        for (profil, &sayi) in (profil.iter_mut()).zip(sayilar.iter().flat_map(|s| s.iter())) {
            *profil += agirlik(adet) * sayi as f64;
        }
    }
    // Öteki kalıpların kaydı kutu başına birkaç taneden azsa kutuların süresi
    let mut sureler = [0.0; KUTU];
    for (kutu, sure) in sureler[..kutu_sayisi].iter_mut().enumerate() {
        let basi = |kutu: usize| {
            let dilimler = (kutu * dilim_sayisi).div_ceil(kutu_sayisi) as i64;
            ((ilk_dilim + dilimler) * uzunluk).clamp(bas, son)
        };
        *sure = (basi(kutu + 1) - basi(kutu)) as f64;
    }
    let serbestlik = (kutu_sayisi - 1) as f64;
    let olc = |adet: usize, sayilar: &[usize; KUTU]| {
        let mut beklenen = [0.0; KUTU];
        for (kutu, beklenen) in beklenen.iter_mut().enumerate() {
            *beklenen = (profil[kutu] - agirlik(adet) * sayilar[kutu] as f64).max(0.0);
        }
        if beklenen.iter().sum::<f64>() < (EN_AZ_OLCULEN * kutu_sayisi) as f64 {
            beklenen = sureler;
        }
        let toplam: f64 = beklenen.iter().sum();
        let ki_kare: f64 = (sayilar.iter().zip(&beklenen).take(kutu_sayisi))
            .map(|(&sayi, beklenen)| {
                let pay = (beklenen / toplam).max(EN_AZ_PAY / kutu_sayisi as f64);
                let beklenen = adet as f64 * pay;
                (sayi as f64 - beklenen).powi(2) / beklenen
            })
            .sum();
        // Kayıtların hepsi tek bir olaysa oran sayılarıdır
        (ki_kare / serbestlik).min(adet as f64)
    };
    let kendileri: Vec<Option<f64>> = (adetler.iter().zip(&sayilar))
        .map(|(&adet, sayilar)| sayilar.as_ref().map(|sayilar| olc(adet, sayilar)))
        .collect();

    // Poisson'da oranın standart sapması; medyanınki kalıp sayısının köküyle küçülür
    let sapma = (2.0 / serbestlik).sqrt();
    let mut olculenler: Vec<f64> = kendileri.iter().flatten().copied().collect();
    olculenler.sort_unstable_by(f64::total_cmp);
    let ortak = (olculenler.get(olculenler.len() / 2).copied())
        .filter(|&oran| oran > 1.0 + 4.0 * sapma / (olculenler.len().max(4) as f64).sqrt())
        .unwrap_or(1.0);
    let dalgalar = (adetler.iter().zip(kendileri))
        .map(|(&adet, kendi)| {
            let kendi = kendi.filter(|&oran| oran > 1.0 + 2.0 * sapma);
            let ortak = if adet < COK_KAYIT { ortak } else { 1.0 };
            kendi.unwrap_or(1.0).max(ortak)
        })
        .collect();
    Some(dalgalar)
}

/// `bas`'tan `son`'a kadar geçen saniye.
///
/// Kayıt zamanları ve karşılaştırma noktası takvimde var olan anlardır (`kayit` ve `zaman`
/// modülleri denetler); böyle anlarda sıralama ile saniye uyuşur. Bu yüzden `son`, `bas`'tan önce
/// değilse fark eksi olamaz. `as usize` eksi bir sayıyı sessizce dev bir sayıya çevirirdi;
/// `try_from` çevirmez ve beklenti bozulursa ne olduğunu söyleyerek durur.
fn saniye_farki(bas: DateTime, son: DateTime) -> usize {
    usize::try_from(son.epoch_seconds() - bas.epoch_seconds())
        .expect("bitiş başlangıçtan önce olamaz")
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn hatalar_iki_dilde() {
        let disarida = KarsilastirmaHatasi::AralikDisi {
            nokta: DateTime::from_record("2027-01-01 00:00:00"),
            ilk: DateTime::from_record("2026-10-24 08:00:00"),
            son: DateTime::from_record("2026-10-24 19:00:00"),
        };
        assert_eq!(
            disarida.to_string(),
            "karşılaştırma noktası 2027-01-01 00:00:00 logun içinde değil: kayıtlar 2026-10-24 08:00:00 ile 2026-10-24 19:00:00 arasında"
        );
        let _dil = lang::scoped(Lang::En);
        assert_eq!(
            disarida.to_string(),
            "the comparison point 2027-01-01 00:00:00 is not inside the log: records are between 2026-10-24 08:00:00 and 2026-10-24 19:00:00"
        );
        assert_eq!(
            KarsilastirmaHatasi::KayitYok.to_string(),
            "the log has no records to compare"
        );
        assert_eq!(
            KarsilastirmaHatasi::FiltreyeUyanYok.to_string(),
            "no records match the filter to compare"
        );
    }
    use crate::depo::{self, DepoAyarlari};
    use crate::filtre::Filtre;
    use crate::rapor::{RaporAyarlari, kaliplari_cikar};

    /// Saat ve mesajdan bir log metni: her eleman (zaman, seviye, mesaj, kaç kez, aralık dk).
    /// Aynı mesaj `kac` kez, `aralik` dakika arayla yazılır.
    fn log_metni(kayitlar: &[(&str, &str, &str, u32, u32)]) -> String {
        let mut satirlar = Vec::new();
        for &(baslangic, seviye, mesaj, kac, aralik) in kayitlar {
            let zaman = DateTime::from_record(&format!("2026-10-24 {baslangic}"));
            for tekrar in 0..kac {
                let dakika_sonra = zaman.epoch_seconds() + i64::from(tekrar * aralik * 60);
                satirlar.push(format!(
                    "[{}] local.{seviye}: {mesaj}",
                    DateTime::from_epoch_seconds(dakika_sonra)
                ));
            }
        }
        satirlar.join("\n")
    }

    /// İki yarı tam 2'şer saat: önce 10:00:00–12:00:00, sonra 12:00:00–13:59:59. Bir kaydın
    /// sonraya düşme ihtimali 0,5; p değerleri elle hesaplanabilir.
    fn ornek() -> String {
        log_metni(&[
            // Önce
            ("10:00:00", "INFO", "Kuyruk dolu", 2, 40),
            ("10:10:00", "ERROR", "Eski hata", 2, 40),
            ("10:20:00", "WARNING", "Disk doluyor", 1, 0),
            ("10:30:00", "WARNING", "Ağır sorgu", 2, 30),
            // Sonra: tam 12:00:00'daki kayıt sonraya sayılır
            ("12:00:00", "ERROR", "Yeni hata", 3, 20),
            ("12:05:00", "WARNING", "Disk doluyor", 10, 5),
            ("12:30:00", "WARNING", "Ağır sorgu", 5, 10),
            ("13:00:00", "INFO", "Kuyruk dolu", 2, 10),
            ("13:59:59", "INFO", "Kuyruk dolu", 1, 0),
        ])
    }

    fn karsilastir(metin: &str, nokta: &str) -> Result<Karsilastirma, KarsilastirmaHatasi> {
        let depo = depo::metinden(metin);
        let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
        let nokta = TimePoint::parse(nokta).expect("geçerli nokta");
        Karsilastirma::hesapla(&depo, &analiz, nokta, None)
    }

    /// Kayan noktalı sayılar son basamakta yuvarlanabilir: yakınlıkla karşılaştır.
    fn yakin(gelen: f64, beklenen: f64) -> bool {
        (gelen - beklenen).abs() < 1e-12
    }

    /// Yazılan yedi basamağı aynı mı?
    fn yaklasik(gelen: f64, beklenen: f64) -> bool {
        (gelen / beklenen - 1.0).abs() < 1e-6
    }

    /// Logun yarısındaki 8 dilimin 2'sinde görülen bir kalıbın p değeri (`stats::one_sided_p_values`).
    const P_SEKIZDE_IKI: f64 = 0.102_797_75;

    /// Bir listedeki satırların kalıpları ve sayıları.
    fn ozetle(metin: &str, liste: &[Degisim]) -> Vec<(String, usize, usize)> {
        let analiz = kaliplari_cikar(&depo::metinden(metin), &RaporAyarlari::default());
        liste
            .iter()
            .map(|degisim| {
                (
                    analiz.satirlar[degisim.satir].kalip.clone(),
                    degisim.once,
                    degisim.sonra,
                )
            })
            .collect()
    }

    #[test]
    fn yarilar_ve_sureleri() {
        let sonuc = karsilastir(&ornek(), "12:00").unwrap();
        assert_eq!(sonuc.nokta.to_string(), "2026-10-24 12:00:00");
        assert_eq!(sonuc.once.baslangic.to_string(), "2026-10-24 10:00:00");
        assert_eq!(sonuc.once.bitis.to_string(), "2026-10-24 12:00:00");
        assert_eq!(sonuc.sonra.bitis.to_string(), "2026-10-24 13:59:59");
        assert_eq!((sonuc.once.saniye, sonuc.sonra.saniye), (7_200, 7_200));
        assert_eq!((sonuc.once.kayit_sayisi, sonuc.sonra.kayit_sayisi), (7, 21));
        assert_eq!(sonuc.sonra.saatlik(21), 10.5);
    }

    #[test]
    fn yeni_kaybolan_ve_artan_ayrilir() {
        let metin = ornek();
        let sonuc = karsilastir(&metin, "12:00").unwrap();

        assert_eq!(
            ozetle(&metin, &sonuc.yeni),
            [("Yeni hata".to_string(), 0, 3)]
        );
        assert_eq!(
            ozetle(&metin, &sonuc.kaybolan),
            [("Eski hata".to_string(), 2, 0)]
        );
        // Disk doluyor 1 → 10: 10 kat, tesadüf ihtimali (11 + 1)/2¹¹ ≈ %0,59
        assert_eq!(
            ozetle(&metin, &sonuc.artan),
            [("Disk doluyor".to_string(), 1, 10)]
        );
        // Ağır sorgu 2 → 5 de 2,5 kat ama tesadüf olabilir (29/128 ≈ %23); Kuyruk dolu 2 → 3
        // ise yalnızca 1,5 kat. İkisi de hiçbir listede yok.
    }

    #[test]
    fn p_degerleri_ve_katlar() {
        let sonuc = karsilastir(&ornek(), "12:00").unwrap();
        // Yeni: 3 kayıt, çeyrek saatlik 8 dilimin 3'ünde. Kaybolan: 2 kayıt, 8 dilimin 2'sinde
        assert!(yaklasik(sonuc.yeni[0].p_degeri, 0.035_074_05));
        assert_eq!(sonuc.yeni[0].kat, f64::INFINITY);
        assert!(yaklasik(sonuc.kaybolan[0].p_degeri, P_SEKIZDE_IKI));
        assert_eq!(sonuc.kaybolan[0].kat, 0.0);
        for (degisim, dolu) in [(sonuc.yeni[0], 3), (sonuc.kaybolan[0], 2)] {
            assert_eq!((degisim.dolu, degisim.kanit), (Some(dolu), Kanit::Tesaduf));
        }
        assert_eq!(sonuc.artan[0].dolu, None);
        // Artan: P(X ≥ 10), X ~ Binom(11; 0,5) = 12/2048
        assert!(yakin(sonuc.artan[0].p_degeri, 12.0 / 2048.0));
        assert_eq!(sonuc.artan[0].kat, 10.0);
    }

    #[test]
    fn yarilarin_uzunlugu_farkliysa_sure_payi_kullanilir() {
        // Önce 3 saat (09:00–12:00), sonra 1 saat (12:00–12:59:59). Sıklık değişmediyse bir
        // kayıt sonraya 1/4, önceye 3/4 ihtimalle düşer.
        let metin = log_metni(&[
            ("09:00:00", "ERROR", "Eski hata", 2, 60),
            ("11:00:00", "WARNING", "Disk doluyor", 1, 0),
            ("12:00:00", "WARNING", "Disk doluyor", 6, 10),
            ("12:30:00", "ERROR", "Yeni hata", 1, 0),
            ("12:59:59", "ERROR", "Yeni hata", 1, 0),
        ]);
        let sonuc = karsilastir(&metin, "12:00").unwrap();
        assert_eq!((sonuc.once.saniye, sonuc.sonra.saniye), (10_800, 3_600));

        // Yeni: iki kaydın ikisi de sonraya düştü. Biri logun son kaydı, sonraya kesin düşer:
        // tesadüf ihtimali ötekinin sonraya düşmesi, 1/4
        assert_eq!(sonuc.yeni[0].sonra, 2);
        assert!(yakin(sonuc.yeni[0].p_degeri, 0.25));
        // Kaybolan: ikisi de önceye düştü; biri logun ilk kaydı: 3/4
        assert_eq!(sonuc.kaybolan[0].once, 2);
        assert!(yakin(sonuc.kaybolan[0].p_degeri, 0.75));
        // Artan: saatte 1/3'ten 6'ya, 18 kat. P(X ≥ 6), X ~ Binom(7; 1/4) = 22/16384
        assert_eq!((sonuc.artan[0].once, sonuc.artan[0].sonra), (1, 6));
        assert!(yakin(sonuc.artan[0].kat, 18.0));
        assert!(yakin(sonuc.artan[0].p_degeri, 22.0 / 16_384.0));
    }

    #[test]
    fn artan_icin_iki_kat_ve_anlamlilik_birlikte_gerekir() {
        // Eşit yarılar: 10:00–12:00 ve 12:00–13:59:59
        let metin = log_metni(&[
            ("10:00:00", "ERROR", "Sınırda hata", 20, 6),
            ("10:00:00", "WARNING", "Yavaş istek", 30, 4),
            ("12:00:00", "ERROR", "Sınırda hata", 40, 3),
            ("12:00:00", "WARNING", "Yavaş istek", 55, 2),
            ("13:59:59", "INFO", "Son kayıt", 1, 0),
        ]);
        let sonuc = karsilastir(&metin, "12:00").unwrap();
        // 20 → 40: tam 2 kat, tesadüf ihtimali ≈ %0,67. "En az 2 kat" olduğu için artan.
        // 30 → 55: tesadüf ihtimali ≈ %0,44, yani tesadüf değil; ama 1,8 kat: artan değil.
        assert_eq!(
            ozetle(&metin, &sonuc.artan),
            [("Sınırda hata".to_string(), 20, 40)]
        );
        assert_eq!(sonuc.artan[0].kat, 2.0);
        assert!(sonuc.artan[0].p_degeri < ANLAMLILIK);
    }

    #[test]
    fn tek_kayittan_artis_cikarilmaz() {
        // Son dakika karşılaştırılıyor: önce 10:00–13:59 (14 340 sn), sonra 13:59:00–13:59:59
        // (60 sn). Bir kaydın sonraya düşme ihtimali 1/240.
        let metin = log_metni(&[
            ("10:00:00", "INFO", "Gece görevi", 1, 0),
            ("10:00:00", "WARNING", "Disk doluyor", 1, 0),
            ("13:59:30", "WARNING", "Disk doluyor", 2, 0),
            ("13:59:59", "INFO", "Gece görevi", 1, 0),
        ]);
        let sonuc = karsilastir(&metin, "13:59").unwrap();
        // Gece görevi 1 → 1: saatte 0,25'ten 60'a, 239 kat; tesadüf ihtimali 1 − (239/240)²
        // ≈ %0,83. Ama sonrada tek kayıt var, üstelik pencerenin sonunu o kayıt belirliyor.
        // Disk doluyor 1 → 2: iki kayıt, tesadüf ihtimali ≈ %0,005: artan.
        assert_eq!(
            ozetle(&metin, &sonuc.artan),
            [("Disk doluyor".to_string(), 1, 2)]
        );
    }

    #[test]
    fn son_kaydin_kalibi_kolayca_artan_sayilmaz() {
        // Saatlik bir görev ve sabah bir, akşam iki uyarı. Uyarının son kaydı logun son kaydı:
        // yarıların sınırını o belirler. Sıklık değişmediyse ötekinin son beş dakikaya düşme
        // ihtimali ≈ %2: artış tesadüf olabilir.
        let mut kayitlar = vec![
            ("10:00:00", "INFO", "Zamanlanmış görev", 120, 5),
            ("12:00:00", "WARNING", "Disk dolmak üzere", 1, 0),
            ("19:55:00", "WARNING", "Disk dolmak üzere", 1, 0),
        ];
        let metin = format!(
            "{}\n[2026-10-24 19:59:59] local.WARNING: Disk dolmak üzere",
            log_metni(&kayitlar)
        );
        let sonuc = karsilastir(&metin, "19:54").unwrap();
        assert!(sonuc.artan.is_empty());
        // Son kayıt başka bir kalıbınsa aynı iki uyarı tesadüf değildir
        kayitlar.push(("19:56:00", "WARNING", "Disk dolmak üzere", 1, 0));
        let metin = format!(
            "{}\n[2026-10-24 19:59:59] local.INFO: Zamanlanmış görev",
            log_metni(&kayitlar)
        );
        let sonuc = karsilastir(&metin, "19:54").unwrap();
        assert_eq!(
            ozetle(&metin, &sonuc.artan),
            [("Disk dolmak üzere".to_string(), 1, 2)]
        );
    }

    /// Kanıt sayılmayacak kadar büyük p değerleri sınırı gevşetemez, kaç tane olurlarsa olsunlar.
    #[test]
    fn anlamli_olamayanlar_tesaduf_sinirini_yukseltmez() {
        // On testin beşi %2,5'i geçmez; ama %1'in altında tek değer var, onun sınırı %0,5
        let besi = |ilk: f64| tesaduf_siniri([ilk, 0.02, 0.021, 0.022, 0.023].into_iter(), 10);
        assert_eq!(besi(0.009), 0.0);
        assert_eq!(besi(0.004), 0.004);
        assert_eq!(tesaduf_siniri([0.009, 0.008].into_iter(), 10), 0.009);
    }

    #[test]
    fn sinir_kayitlari_testten_cikarilir() {
        // Eşit yarılar: 10:00–12:00 ve 12:00–13:59:59. Logun ilk kaydı "Kuyruk dolu"nun (aynı
        // saniyedeki kayıtlardan logda önce gelen), son kaydı "Disk doluyor"un: ikisi de
        // yarısına kesin düşer, testte sayılmaz
        let metin = log_metni(&[
            ("10:00:00", "INFO", "Kuyruk dolu", 3, 30),
            ("10:00:00", "ERROR", "Eski hata", 2, 30),
            ("10:20:00", "WARNING", "Disk doluyor", 1, 0),
            ("12:10:00", "WARNING", "Disk doluyor", 10, 10),
            ("13:59:59", "WARNING", "Disk doluyor", 1, 0),
        ]);
        let sonuc = karsilastir(&metin, "12:00").unwrap();
        assert_eq!((sonuc.once.saniye, sonuc.sonra.saniye), (7_200, 7_200));
        let analiz = kaliplari_cikar(&depo::metinden(&metin), &RaporAyarlari::default());
        let p_degeri = |liste: &[Degisim], kalip: &str| {
            liste
                .iter()
                .find(|degisim| analiz.satirlar[degisim.satir].kalip == kalip)
                .map(|degisim| degisim.p_degeri)
                .unwrap_or_else(|| panic!("{kalip} listede yok"))
        };
        // Kaybolan: ilk kayıt dışındaki iki kayıt iki dilimde; aynı saniyedeki öteki kalıbın iki kaydı
        // da rastgeledir, onlar da iki dilimde. Logun ilk kaydını taşıyan kalıp üç dilimde görüldü
        for (kalip, dolu) in [("Kuyruk dolu", 3), ("Eski hata", 2)] {
            assert!(yaklasik(p_degeri(&sonuc.kaybolan, kalip), P_SEKIZDE_IKI));
            let satir = |degisim: &&Degisim| analiz.satirlar[degisim.satir].kalip == kalip;
            let degisim = sonuc.kaybolan.iter().find(satir).unwrap();
            assert_eq!(degisim.dolu, Some(dolu), "{kalip}");
        }
        // Artan: 1 → 11; son kayıt çıkarılınca 1 → 10: P(X ≥ 10), X ~ Binom(11; 0,5) = 12/2048
        assert!(yakin(p_degeri(&sonuc.artan, "Disk doluyor"), 12.0 / 2048.0));
    }

    /// Aynı günde, bulunmuş bir geçişle.
    fn gecisle(metin: &str, eskinin_sonu: &str, yeninin_ilki: &str) -> Karsilastirma {
        let an = |saat: &str| DateTime::from_record(&format!("2026-10-24 {saat}"));
        let nokta = Nokta::Surum(Some(Gecis {
            klasor: None,
            eski: "41".to_owned(),
            yeni: "42".to_owned(),
            eskinin_sonu: an(eskinin_sonu),
            yeninin_ilki: an(yeninin_ilki),
            surenler: Vec::new(),
        }));
        let depo = depo::metinden(metin);
        let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
        let (an, gecis) = nokta.cozulmus().unwrap();
        Karsilastirma::hesapla(&depo, &analiz, an, gecis).unwrap()
    }

    /// Bir sürüm geçişinde hangi sürümden olduğu bilinmeyen kayıtlar iki yarıya da sayılmaz.
    #[test]
    fn gecisin_arasindaki_kayitlar_sayilmaz() {
        let metin = log_metni(&[
            ("10:00:00", "INFO", "Kuyruk dolu", 25, 10),
            ("10:05:00", "ERROR", "Eski hata", 6, 20),
            ("11:59:59", "ERROR", "Eskinin sonu", 1, 0),
            ("12:00:00", "ERROR", "Arada kalan", 3, 5),
            ("12:29:59", "ERROR", "Yeni hata", 4, 20),
            ("12:30:00", "ERROR", "Yeninin ilki", 1, 0),
        ]);
        let sonuc = gecisle(&metin, "11:59:59", "12:30:00");
        // 10:00:00–11:59:59 ve 12:30:00–14:00:00; iki ucun saniyeleri de sayılır
        assert_eq!((sonuc.once.saniye, sonuc.sonra.saniye), (7_200, 5_401));
        assert_eq!(sonuc.once.bitis.to_string(), "2026-10-24 11:59:59");
        assert_eq!(sonuc.nokta.to_string(), "2026-10-24 12:30:00");
        // 12:00, 12:10, 12:20 kuyruk; üç arada kalan; 12:29:59'daki yeni hata
        assert_eq!(
            (
                sonuc.once.kayit_sayisi,
                sonuc.arada,
                sonuc.sonra.kayit_sayisi
            ),
            (19, 7, 14)
        );
        let analiz = kaliplari_cikar(&depo::metinden(&metin), &RaporAyarlari::default());
        let satirlar = |liste: &[Degisim]| -> Vec<(String, usize, usize, usize)> {
            let mut satirlar: Vec<_> = (liste.iter())
                .map(|d| {
                    (
                        analiz.satirlar[d.satir].kalip.clone(),
                        d.once,
                        d.arada,
                        d.sonra,
                    )
                })
                .collect();
            satirlar.sort();
            satirlar
        };
        let satir = |kalip: &str, once, arada, sonra| (kalip.to_owned(), once, arada, sonra);
        // Eski sürümün son kaydından sonra ilk kez görülen her şey yenidir, yalnızca arada görülen de
        assert_eq!(
            satirlar(&sonuc.yeni),
            [
                satir("Arada kalan", 0, 3, 0),
                satir("Yeni hata", 0, 1, 3),
                satir("Yeninin ilki", 0, 0, 1),
            ]
        );
        assert_eq!(
            satirlar(&sonuc.kaybolan),
            [satir("Eski hata", 6, 0, 0), satir("Eskinin sonu", 1, 0, 0)]
        );
        for degisim in &sonuc.yeni {
            assert_eq!(degisim.kat, f64::INFINITY);
            if degisim.arada == 3 {
                // Sonrada hiç görülmedi: kanıtı yoktur
                assert_eq!((degisim.dolu, degisim.p_degeri), (Some(0), 1.0));
                assert!(!degisim.guclu());
            }
        }

        // Bir anda bölününce arada kalanlar "sonra"dadır
        let tek = karsilastir(&metin, "12:00").unwrap();
        assert_eq!((tek.arada, tek.gecis), (0, None));
        assert_eq!(tek.sonra.kayit_sayisi, 21);
    }

    /// Geçişin iki yanındaki kayıtlar sınırı belirler, rastgele düşmezler: testte sayılmazlar.
    #[test]
    fn gecisi_belirleyen_kayitlar_testten_cikarilir() {
        // Eşit yarılar: 10:00:00–11:59:59 ve 12:30:00–14:29:59
        let metin = log_metni(&[
            ("10:00:00", "INFO", "Kuyruk dolu", 1, 0),
            ("10:20:00", "WARNING", "Disk doluyor", 1, 0),
            ("10:10:00", "WARNING", "Bellek azaldı", 10, 10),
            ("11:59:59", "WARNING", "Bellek azaldı", 1, 0),
            ("11:59:59", "ERROR", "Eskinin sonu", 1, 0),
            ("12:30:00", "WARNING", "Disk doluyor", 11, 10),
            ("12:30:00", "ERROR", "Yeninin ilki", 3, 40),
            ("12:40:00", "ERROR", "Yeni hata", 2, 40),
            ("12:50:00", "WARNING", "Bellek azaldı", 1, 0),
            ("14:29:59", "INFO", "Sepet kaydedildi", 1, 0),
        ]);
        let sonuc = gecisle(&metin, "11:59:59", "12:30:00");
        assert_eq!((sonuc.once.saniye, sonuc.sonra.saniye), (7_200, 7_200));
        let analiz = kaliplari_cikar(&depo::metinden(&metin), &RaporAyarlari::default());
        let degisim = |liste: &[Degisim], kalip: &str| {
            let bulunan = (liste.iter()).find(|d| analiz.satirlar[d.satir].kalip == kalip);
            *bulunan.unwrap_or_else(|| panic!("{kalip} listede yok"))
        };
        // 1 → 11 ve 11 → 1: sınırdaki kayıt çıkarılınca 1 → 10, P(X ≥ 10), X ~ Binom(11; 0,5)
        for (liste, kalip) in [
            (&sonuc.artan, "Disk doluyor"),
            (&sonuc.azalan, "Bellek azaldı"),
        ] {
            let p_degeri = degisim(liste, kalip).p_degeri;
            assert!(yakin(p_degeri, 12.0 / 2048.0), "{kalip}: {p_degeri}");
        }
        // Yenilerde görülen dilimler hep yazılır; yeninin ilk kaydının dilimi kanıta sayılmaz
        let (ilk, yeni) = (
            degisim(&sonuc.yeni, "Yeninin ilki"),
            degisim(&sonuc.yeni, "Yeni hata"),
        );
        assert_eq!((ilk.dolu, yeni.dolu), (Some(3), Some(2)));
        assert_eq!(ilk.p_degeri, yeni.p_degeri);
        assert!(yaklasik(yeni.p_degeri, P_SEKIZDE_IKI), "{}", yeni.p_degeri);
        // Eskinin sonu yalnızca sınırda görüldü
        assert_eq!(degisim(&sonuc.kaybolan, "Eskinin sonu").p_degeri, 1.0);
    }

    #[test]
    fn sirasiz_kayitlarda_ilk_ve_son_zamanla_bolunur() {
        // Aynı anda yazan birden fazla işlem yüzünden kayıtlar dosyada sırasız olabilir: ilk
        // satır en eski, son satır en yeni kayıt olmayabilir
        let metin = "[2026-10-24 10:05:00] local.INFO: Sonra yazıldı\n\
                     [2026-10-24 10:00:00] local.INFO: Önce yazıldı\n\
                     [2026-10-24 10:10:00] local.INFO: Sonra yazıldı\n\
                     [2026-10-24 10:02:00] local.INFO: Önce yazıldı";
        let sonuc = karsilastir(metin, "10:03").unwrap();
        assert_eq!(sonuc.once.baslangic.to_string(), "2026-10-24 10:00:00");
        assert_eq!(sonuc.sonra.bitis.to_string(), "2026-10-24 10:10:00");
        assert_eq!(
            ozetle(metin, &sonuc.yeni),
            [("Sonra yazıldı".to_string(), 0, 2)]
        );
        assert_eq!(
            ozetle(metin, &sonuc.kaybolan),
            [("Önce yazıldı".to_string(), 2, 0)]
        );
    }

    /// Beş dakikada bir kayıt yazan kalıpların logu, 24 Ekim 10:00'dan 18:00'e. Her eleman: seviye,
    /// mesaj, 14:00'ten sonra kaç kat sık.
    fn duzenli_log(kaliplar: &[(&str, String, u32)]) -> String {
        log_yaz(&duzenli_kayitlar(kaliplar))
    }

    /// Kayıtlar, zaman sırasıyla: (10:00'dan beri geçen saniye, seviye, mesaj).
    type Kayitlar<'a> = Vec<(u32, &'a str, &'a str)>;

    fn duzenli_kayitlar<'a>(kaliplar: &'a [(&str, String, u32)]) -> Kayitlar<'a> {
        let mut kayitlar = Vec::new();
        for (seviye, mesaj, kat) in kaliplar {
            for sira in 0..48 {
                kayitlar.push((sira * 300, *seviye, mesaj.as_str()));
            }
            for sira in 0..48 * kat {
                kayitlar.push((14_400 + sira * 300 / kat, *seviye, mesaj.as_str()));
            }
        }
        kayitlar.sort_by_key(|&(saniye, _, _)| saniye);
        kayitlar
    }

    fn log_yaz(kayitlar: &Kayitlar) -> String {
        let bas = DateTime::from_record("2026-10-24 10:00:00").epoch_seconds();
        (kayitlar.iter())
            .map(|(saniye, seviye, mesaj)| {
                let zaman = DateTime::from_epoch_seconds(bas + i64::from(*saniye));
                format!("[{zaman}] local.{seviye}: {mesaj}\n")
            })
            .collect()
    }

    /// Zamanı tersine akan log: 14:00'ten sonraki her kayıt o kadar öncedir, önceki o kadar sonra.
    fn ayna(kayitlar: &Kayitlar) -> String {
        let ters = (kayitlar.iter().rev())
            .map(|&(saniye, seviye, mesaj)| (28_799 - saniye, seviye, mesaj))
            .collect();
        log_yaz(&ters)
    }

    /// Kelimeleri başka hiçbirinde olmayan mesajlar.
    fn mesaj(no: usize) -> String {
        let harf = (b'a' + no as u8) as char;
        format!("{harf}ere {harf}oru {harf}ali {harf}ulu")
    }

    fn artanlar(metin: &str, sonuc: &Karsilastirma) -> Vec<String> {
        (ozetle(metin, &sonuc.artan).into_iter())
            .map(|(kalip, _, _)| kalip)
            .collect()
    }

    #[test]
    fn trafik_artinca_yalnizca_ondan_cok_artanlar_artmistir() {
        let kaliplar = |bilgi: &'static str, kat: u32| {
            let mut kaliplar: Vec<_> = (0..8).map(|no| (bilgi, mesaj(no), kat)).collect();
            kaliplar.extend((8..16).map(|no| ("ERROR", mesaj(no), kat)));
            kaliplar.push(("ERROR", mesaj(16), 4 * kat));
            duzenli_log(&kaliplar)
        };
        // Her şey üç kat sık: artan yalnızca on iki kat sık olan
        let metin = kaliplar("INFO", 3);
        let sonuc = karsilastir(&metin, "14:00").unwrap();
        assert!(sonuc.genel.trafik);
        assert!((sonuc.genel.kat - 3.0).abs() < 0.01, "{:?}", sonuc.genel);
        assert_eq!(sonuc.genel.gereken_kat(), 2.0 * sonuc.genel.kat);
        assert_eq!(artanlar(&metin, &sonuc), [mesaj(16)]);

        // Trafiği gösterecek kayıt yoksa bu bir kesinti de olabilir: hepsi listelenir ama yalnızca genel
        // artışı da aşanın kanıtı güçlüdür
        let metin = kaliplar("ERROR", 3);
        let sonuc = karsilastir(&metin, "14:00").unwrap();
        assert!(!sonuc.genel.trafik && sonuc.genel.kat > 2.9);
        assert_eq!(sonuc.genel.gereken_kat(), ARTIS_KATI);
        assert_eq!(sonuc.artan.len(), 17);
        for ((kalip, _, _), degisim) in ozetle(&metin, &sonuc.artan).iter().zip(&sonuc.artan) {
            let beklenen = if *kalip == mesaj(16) {
                Kanit::Guclu
            } else {
                Kanit::Genel
            };
            assert_eq!(degisim.kanit, beklenen, "{kalip}");
        }

        // Genel bir artış yok
        let metin = kaliplar("INFO", 1);
        let sonuc = karsilastir(&metin, "14:00").unwrap();
        assert!(sonuc.genel.kat < 1.01 && sonuc.genel.gereken_kat() < 2.02);
        assert_eq!(artanlar(&metin, &sonuc), [mesaj(16)]);
    }

    /// Zaman tersine akınca artanlar azalan, yeni çıkanlar kaybolan olur; sayıları ve p değerleri aynı
    /// kalır.
    #[test]
    fn azalan_ve_kaybolan_aynadaki_artan_ve_yenidir() {
        for bilgi in ["INFO", "ERROR"] {
            for kat in [1, 3] {
                let mut kaliplar: Vec<_> = (0..8).map(|no| (bilgi, mesaj(no), kat)).collect();
                kaliplar.extend((8..12).map(|no| ("ERROR", mesaj(no), 4 * kat)));
                let yeni: Vec<String> = (12..16).map(mesaj).collect();
                let mut kayitlar = duzenli_kayitlar(&kaliplar);
                // 1, 2, 4 ve 8 ayrı dilimde görülen yeni kalıplar
                for (sira, mesaj) in yeni.iter().enumerate() {
                    let zamanlar = (0..1_u32 << sira).map(|no| 15_000 + no * 1_500);
                    kayitlar.extend(zamanlar.map(|saniye| (saniye, "ERROR", mesaj.as_str())));
                }
                kayitlar.sort_by_key(|&(saniye, _, _)| saniye);

                let (metin, ters_metin) = (log_yaz(&kayitlar), ayna(&kayitlar));
                let duz = karsilastir(&metin, "14:00").unwrap();
                let ters = karsilastir(&ters_metin, "14:00").unwrap();
                assert_eq!(duz.sonra.saniye, ters.once.saniye);
                assert_eq!(duz.sonra.dilim_sayisi, ters.once.dilim_sayisi);
                assert!((duz.genel.kat / ters.genel.azalis - 1.0).abs() < 1e-9);
                assert_eq!(ters.genel.kat, 1.0);
                assert_eq!(duz.azalan.len() + duz.kaybolan.len(), 0);
                assert_eq!(ters.artan.len() + ters.yeni.len(), 0);
                // Trafik ölçülemezse üç kat artış bir olay da olabilir: herkes artan
                let artan = if bilgi == "ERROR" && kat == 3 { 12 } else { 4 };
                assert_eq!((duz.artan.len(), duz.yeni.len()), (artan, 4));
                for (metin, liste, ters_liste) in [
                    (&metin, &duz.artan, &ters.azalan),
                    (&metin, &duz.yeni, &ters.kaybolan),
                ] {
                    let bul = |kalip: &str| {
                        (ozetle(&ters_metin, ters_liste).into_iter().zip(ters_liste))
                            .find(|((ters_kalip, _, _), _)| ters_kalip == kalip)
                            .map(|(_, degisim)| *degisim)
                            .unwrap_or_else(|| panic!("{kalip} aynada yok"))
                    };
                    for ((kalip, once, sonra), degisim) in ozetle(metin, liste).iter().zip(liste) {
                        let ters = bul(kalip);
                        assert_eq!((ters.sonra, ters.once), (*once, *sonra));
                        assert_eq!((ters.dolu, ters.kanit), (degisim.dolu, degisim.kanit));
                        assert!(
                            (ters.p_degeri / degisim.p_degeri - 1.0).abs() < 1e-9,
                            "{kalip}: {} {}",
                            ters.p_degeri,
                            degisim.p_degeri
                        );
                    }
                }
                // Dördü de listelenir. 8 dilimde görülenin kanıtı güçlüdür, ama trafik de üç kat arttıysa
                // ya da INFO kaydı olmadığı için artıp artmadığı belli değilse o da zayıf
                let mut dolu: Vec<_> = (duz.yeni.iter())
                    .map(|degisim| (degisim.dolu.unwrap(), degisim.guclu()))
                    .collect();
                dolu.sort_unstable();
                let guclu = bilgi == "INFO" && kat == 1;
                let beklenen = [(1, false), (2, false), (4, false), (8, guclu)];
                assert_eq!(dolu, beklenen, "{bilgi} {kat}");
            }
        }
    }

    #[test]
    fn kanit_kayitlari_degil_ayri_dilimleri_sayar() {
        // Altışar saatlik iki yarı, yarım saatlik on ikişer dilim
        let metin = log_metni(&[
            ("08:00:00", "INFO", "Kuyruk dolu", 13, 60),
            ("08:10:00", "ERROR", "Eski hata", 7, 50),
            ("14:10:00", "ERROR", "Yeni hata", 6, 60),
            ("15:05:00", "ERROR", "Bağlantı koptu", 40, 0),
        ]);
        let sonuc = karsilastir(&metin, "14:00").unwrap();
        assert_eq!(
            (sonuc.once.dilim_sayisi, sonuc.once.dilim_saniye),
            (12, 1_800)
        );
        assert_eq!(
            (sonuc.sonra.dilim_sayisi, sonuc.sonra.dilim_saniye),
            (12, 1_801)
        );
        let kanitlar = |liste: &[Degisim]| {
            (ozetle(&metin, liste).into_iter().zip(liste))
                .map(|((kalip, _, _), d)| (kalip, d.dolu.unwrap(), d.guclu(), d.p_degeri))
                .collect::<Vec<_>>()
        };
        for (kalip, dolu, guclu, p_degeri) in kanitlar(&sonuc.yeni) {
            // Bir dakikada gelen kırk kayıt tek bir olaydır
            let (beklenen_dolu, beklenen_guclu, beklenen) = match kalip.as_str() {
                "Yeni hata" => (6, true, 0.001_745_67),
                _ => (1, false, 21_601.0 / 43_201.0),
            };
            assert_eq!((dolu, guclu), (beklenen_dolu, beklenen_guclu), "{kalip}");
            assert!(
                (p_degeri / beklenen - 1.0).abs() < 1e-3,
                "{kalip}: {p_degeri}"
            );
        }
        let (kalip, dolu, guclu, p_degeri) = kanitlar(&sonuc.kaybolan).remove(0);
        assert_eq!((kalip.as_str(), dolu, guclu), ("Eski hata", 7, true));
        assert!((p_degeri / 0.000_534_89 - 1.0).abs() < 1e-3, "{p_degeri}");
    }

    /// Sonra yarısı çok kısaysa tek bir olayın oraya düşme ihtimali de %1'in altındadır; yine de tek bir
    /// olaydır.
    #[test]
    fn tek_bir_olay_guclu_kanit_degildir() {
        let metin = "[2026-10-17 10:00:00] local.INFO: Görev bitti\n\
                     [2026-10-24 09:45:00] local.ERROR: Yeni hata\n\
                     [2026-10-24 10:00:00] local.INFO: Görev bitti";
        let sonuc = karsilastir(metin, "2026-10-24 09:40").unwrap();
        let yeni = sonuc.yeni[0];
        assert!(
            yeni.p_degeri < 0.002 && yeni.kanit == Kanit::Tesaduf,
            "{yeni:?}"
        );
    }

    /// Kayıtları tek bir olayda toplanan bir artış da listelenir ama kanıtı zayıftır. Sonra yarısı
    /// `EN_AZ_DILIM` dilimden kısaysa olaylar ayırt edilemez: kanıt orada hiçbir zaman güçlü değildir.
    #[test]
    fn artanin_kaniti_sonraki_yarinin_olaylarina_da_bakar() {
        let etiketler = |metin: &str| -> Vec<(String, Kanit)> {
            let sonuc = karsilastir(metin, "14:00").unwrap();
            let mut etiketler: Vec<_> = (ozetle(metin, &sonuc.artan).into_iter())
                .zip(&sonuc.artan)
                .map(|((kalip, _, _), degisim)| (kalip, degisim.kanit))
                .collect();
            etiketler.sort_by(|(a, _), (b, _)| a.cmp(b));
            etiketler
        };
        let once = [
            ("08:00:00", "INFO", "Kuyruk dolu", 12, 30),
            ("08:10:00", "ERROR", "Ödeme reddedildi", 6, 60),
            ("08:20:00", "ERROR", "Bağlantı koptu", 6, 60),
        ];
        let yayilan = ("Ödeme reddedildi".to_string(), Kanit::Guclu);
        let toplu = ("Bağlantı koptu".to_string(), Kanit::Olaylar);

        // İki kalıp da altı saatte 6 kayıttan 30 kayda çıkıyor
        let uzun = log_metni(
            &[
                &once[..],
                &[
                    ("14:05:00", "ERROR", "Ödeme reddedildi", 30, 11),
                    ("15:05:00", "ERROR", "Bağlantı koptu", 30, 0),
                    ("19:59:59", "INFO", "Kuyruk dolu", 1, 0),
                ],
            ]
            .concat(),
        );
        assert_eq!(etiketler(&uzun), [toplu, yayilan.clone()]);

        let kisa = log_metni(
            &[
                &once[..],
                &[
                    ("14:00:00", "ERROR", "Ödeme reddedildi", 40, 1),
                    ("14:40:00", "INFO", "Kuyruk dolu", 1, 0),
                ],
            ]
            .concat(),
        );
        assert_eq!(etiketler(&kisa), [(yayilan.0, Kanit::Olaylar)]);
    }

    #[test]
    fn haftalar_oncesinden_kalan_bir_kayit_her_kalibi_artirmaz() {
        let kaliplar: Vec<_> = (0..16)
            .map(|no| (["INFO", "ERROR"][no % 2], mesaj(no), 1))
            .collect();
        let metin = format!(
            "[2026-09-01 10:00:00] local.INFO: {}\n{}",
            mesaj(0),
            duzenli_log(&kaliplar)
        );
        let sonuc = karsilastir(&metin, "14:00").unwrap();
        // Önce yarısı 53 gün: her kalıp sonra saatte yüzlerce kat sık
        assert!(sonuc.genel.kat > 300.0, "{:?}", sonuc.genel);
        assert!(sonuc.artan.is_empty());
    }

    #[test]
    fn birlikte_gelen_kayitlar_bir_olaydir() {
        let mut kaliplar: Vec<_> = (0..8).map(|no| ("INFO", mesaj(no), 1)).collect();
        // Eşit aralıklarla 48 → 144 kayıt
        kaliplar.push(("ERROR", mesaj(8), 3));
        // Aynı sayılar on ikişerli kümelerle: 4 küme → 12 küme
        let kume = |saat: &'static str| (saat, "ERROR", "Bağlantı koptu", 12, 0);
        let kumeler = ["10:20:00", "11:35:00", "12:02:00", "13:41:00"].map(kume);
        let sonrakiler = (0..12).map(|no| format!("{}:{}:00", 14 + no / 3, 11 + 17 * (no % 3)));
        let sonrakiler: Vec<String> = sonrakiler.collect();
        let metin = [
            duzenli_log(&kaliplar),
            log_metni(&kumeler),
            "\n".to_owned(),
            log_metni(
                &(sonrakiler.iter())
                    .map(|saat| (saat.as_str(), "ERROR", "Bağlantı koptu", 12, 0))
                    .collect::<Vec<_>>(),
            ),
        ]
        .concat();
        let sonuc = karsilastir(&metin, "14:00").unwrap();
        assert_eq!(ozetle(&metin, &sonuc.artan), [(mesaj(8), 48, 144)]);
        // Kümeler sayılsa bile üç katı tesadüf olabilir, on ikişer kayıt sayılsa olamazdı
        let analiz = kaliplari_cikar(&depo::metinden(&metin), &RaporAyarlari::default());
        let kume = (analiz.satirlar.iter()).find(|satir| satir.kalip == "Bağlantı koptu");
        assert_eq!(kume.unwrap().adet, 192);
        assert!(binomial_upper_tail(192, 144, 0.5) < 1e-9);
    }

    /// Yüzlerce kalıbın çoğu kısa "sonra" yarısında hiç görülmez. Yalnızca görülenlere bakılsa hiçbir
    /// şey değişmediği halde genel bir artış bulunurdu.
    #[test]
    fn az_gorulen_kaliplar_genel_artis_gostermez() {
        let mut durum: u64 = 0x2545_F491_4F6C_DD1D;
        let mut sayi = |ust: u64| {
            durum ^= durum << 13;
            durum ^= durum >> 7;
            durum ^= durum << 17;
            (durum >> 11) % ust
        };
        let (mut toplam, mut gorulenler) = (0.0, 0.0);
        for _ in 0..20 {
            // 3 ile 900 arası kayıt; her biri 1/100 ihtimalle sonrada
            let mut satirlar: Vec<(usize, usize)> = (0..300)
                .map(|_| {
                    let adet = (3.0 * 300_f64.powf(sayi(1_000) as f64 / 1_000.0)) as usize;
                    let sonra = (0..adet).filter(|_| sayi(100) == 0).count();
                    (adet - sonra, sonra)
                })
                .collect();
            satirlar.sort_by_key(|&(once, sonra)| std::cmp::Reverse(once + sonra));
            let (pay, ust) = genel_pay(&satirlar).unwrap();
            assert!((0.005..0.0125).contains(&pay) && ust >= pay, "{pay} {ust}");
            toplam += pay / 20.0;
            let iki_yarida = satirlar
                .iter()
                .filter(|&&(once, sonra)| once.min(sonra) > 0);
            let mut paylar: Vec<f64> = iki_yarida
                .map(|&(once, sonra)| sonra as f64 / (once + sonra) as f64)
                .collect();
            gorulenler += median_lower_bound(&mut paylar, GENEL_YANILGISI).unwrap() / 20.0;
        }
        assert!((0.007..0.0105).contains(&toplam), "{toplam}");
        assert!(gorulenler > 0.0105, "{gorulenler}");

        // Yeni çıkan ve kaybolan kalıplar geneli değiştirmez
        let eskiler = vec![(300, 100); 20];
        let (alt, ust) = genel_pay(&eskiler).unwrap();
        assert!(yakin(alt, 0.25) && yakin(ust, 0.25));
        for tek_yarida in [(0, 900), (900, 0)] {
            let karisik: Vec<_> = eskiler
                .iter()
                .flat_map(|&satir| [tek_yarida, satir])
                .collect();
            let (alt, ust) = genel_pay(&karisik).unwrap();
            assert!(yakin(alt, 0.25) && yakin(ust, 0.25));
        }
        // Paylar 0,1'den 0,9'a eşit aralıklı dokuz kalıp: işaret testiyle ikinci ve sekizinci
        let paylar: Vec<_> = (1..10).map(|onda| (100 - onda * 10, onda * 10)).collect();
        let (alt, ust) = genel_pay(&paylar).unwrap();
        assert!(yakin(alt, 0.2) && yakin(ust, 0.8), "{alt} {ust}");
        assert_eq!(genel_pay(&eskiler[..5]), None);
    }

    /// Altmış kayıt ancak yarılara eşit dağılırsa yeter; daha azı hiçbir dağılışta yetmez.
    #[test]
    fn trafigi_olcmeye_en_az_altmis_kayit_yeter() {
        assert_eq!(EN_AZ_TRAFIK, 60);
        assert!(genel_pay(&[(5, 5); 6]).is_some());
        let mut durum: u64 = 7;
        for _ in 0..2_000 {
            let mut kalan = EN_AZ_TRAFIK - 1;
            let mut satirlar = Vec::new();
            while kalan > 0 {
                durum = durum
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                let adet = 1 + (durum >> 33) as usize % kalan.min(12);
                // Çoğu öbek tam dolsun: yarısı önce, yarısı sonra
                let once = (adet + (durum >> 50) as usize % 2) / 2;
                satirlar.push((once, adet - once));
                kalan -= adet;
            }
            assert_eq!(genel_pay(&satirlar), None, "{satirlar:?}");
        }
    }

    /// Yarılar logundur: seviye filtresi kayıtları eler, süreyi değiştirmez.
    #[test]
    fn seviye_filtresi_yarilari_kisaltmaz() {
        let metin = log_metni(&[
            ("08:00:00", "INFO", "Kuyruk dolu", 11, 60),
            ("09:00:00", "ERROR", "Eski hata", 3, 60),
        ]);
        let hatalar = Filtre {
            seviye: Some(Seviye::Error),
            ..Filtre::default()
        };
        let ayarlar = DepoAyarlari {
            filtre: Some(hatalar.coz(None).unwrap()),
            ..DepoAyarlari::default()
        };
        let depo = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
        let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
        // Son hata 11:00'de; 12:00 logun içindedir ve hata ondan sonra görülmemiştir
        let nokta = TimePoint::parse("12:00").unwrap();
        let sonuc = Karsilastirma::hesapla(&depo, &analiz, nokta, None).unwrap();
        assert_eq!(sonuc.once.baslangic.to_string(), "2026-10-24 08:00:00");
        assert_eq!(sonuc.sonra.bitis.to_string(), "2026-10-24 18:00:00");
        assert_eq!((sonuc.once.kayit_sayisi, sonuc.sonra.kayit_sayisi), (3, 0));
        assert_eq!(sonuc.kaybolan.len(), 1);
        // Yarıların sınırını belirleyen kayıtlar elendi: üç hatanın üçü de rastgele düşmüştür. Önce
        // yarısı logun 14 400 / 36 001'i, 12 diliminin 3'ünde hata var
        assert_eq!(
            (sonuc.once.dilim_sayisi, sonuc.once.dilim_saniye),
            (12, 1_200)
        );
        assert!(yaklasik(sonuc.kaybolan[0].p_degeri, 0.017_458_59));
    }

    #[test]
    fn nokta_logun_icinde_olmali() {
        let metin = ornek();
        // İlk kayıtla aynı an: önce yarısı boş kalırdı
        assert_eq!(
            karsilastir(&metin, "10:00").unwrap_err().to_string(),
            "karşılaştırma noktası 2026-10-24 10:00:00 logun içinde değil: kayıtlar 2026-10-24 10:00:00 ile 2026-10-24 13:59:59 arasında"
        );
        assert!(karsilastir(&metin, "14:00").is_err());
        assert!(karsilastir(&metin, "2026-10-23 12:00").is_err());
        // Son kayıtla aynı an geçerli: sonra yarısında yalnızca o kayıt var
        let sonuc = karsilastir(&metin, "13:59:59").unwrap();
        assert_eq!((sonuc.sonra.kayit_sayisi, sonuc.sonra.saniye), (1, 1));
        assert_eq!(
            karsilastir("", "12:00").unwrap_err(),
            KarsilastirmaHatasi::KayitYok
        );
    }

    #[test]
    fn takvimde_olmayan_zaman_sureleri_bozmaz() {
        // 30 Şubat sıralamada 1 Mart'tan önce gelir ama saniyesi 2 Mart'ınkidir. Başlık
        // sayılsaydı "önce" yarısı ilk kayıttan geriye giden eksi bir süre olurdu. Takvimde
        // olmadığı için başlık değildir: ilk kaydın önündeki yetim satır olur.
        let metin = "[2026-02-30 10:00:00] local.ERROR: Eski hata\n\
                     [2026-03-01 12:00:00] local.ERROR: Yeni hata\n\
                     [2026-03-03 12:00:00] local.ERROR: Yeni hata";
        let sayilar = depo::metinden(metin).sayilar();
        assert_eq!((sayilar.kayit, sayilar.yetim), (2, 1));
        let sonuc = karsilastir(metin, "2026-03-02").unwrap();
        assert_eq!((sonuc.once.saniye, sonuc.sonra.saniye), (43_200, 129_601));
        assert_eq!(saniye_farki(sonuc.once.baslangic, sonuc.nokta), 43_200);
    }

    #[test]
    #[should_panic(expected = "bitiş başlangıçtan önce olamaz")]
    fn ters_aralik_sessizce_dev_sayiya_donmez() {
        let zaman = DateTime::from_record;
        saniye_farki(zaman("2026-03-02 00:00:00"), zaman("2026-03-01 00:00:00"));
    }

    #[test]
    fn yalnizca_saat_logun_son_gunune_uygulanir() {
        let metin = "[2026-10-24 23:00:00] local.ERROR: Gece hatası\n\
                     [2026-10-25 01:00:00] local.ERROR: Sabah hatası";
        // 00:30 son kaydın günü olan 25 Ekim'e uygulanır: iki kayıt iki yarıya düşer
        let sonuc = karsilastir(metin, "00:30").unwrap();
        assert_eq!(sonuc.nokta.to_string(), "2026-10-25 00:30:00");
        assert_eq!((sonuc.once.kayit_sayisi, sonuc.sonra.kayit_sayisi), (1, 1));
        // 23:30 da 25 Ekim'e uygulanır ve son kayıttan sonraya düşer
        assert!(karsilastir(metin, "23:30").is_err());
    }
}
