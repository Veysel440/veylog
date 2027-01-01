//! İki zaman aralığının karşılaştırılması: yeni çıkan, kaybolan ve artan kalıplar.
//!
//! Log bir anda (`--karsilastir 15:00`) ikiye bölünür: "önce" ilk kayıttan o ana kadar,
//! "sonra" o andan son kayda kadar. Her kalıp satırının kayıtları iki yarıya sayılır:
//!
//! - yalnızca sonra görülenler: yeni çıkan
//! - yalnızca önce görülenler: kaybolan
//! - ikisinde de görülenler: sonra en az iki kat sık görülüyor, sonrada en az iki kaydı var ve
//!   artış tesadüf değilse artan
//!
//! Sıklık saat başına sayılır, çünkü iki yarı farklı uzunlukta olabilir: 6 saatte 3 kez ile
//! 1 saatte 3 kez aynı şey değildir.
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
//!   oynadıysa test o kadar az kayıtla yapılır (McCullagh ve Nelder, 1989, `quasi-likelihood`).
//! - **Çok sayıda kalıp.** Yüz kalıptan birinde ihtimal kendiliğinden %1'in altına iner. Artanların en
//!   çok `YANLIS_PAYI` kadarının tesadüf olması beklenir (Benjamini ve Hochberg, 1995).
//!
//! Logun ilk ve son kaydı ise rastgele düşmez: yarıların sınırlarını onlar belirler. Son kayıt
//! "sonra"ya, ilk kayıt "önce"ye kesin düşer. Test bu yüzden onların dışındaki kayıtlarla
//! yapılır: son kaydın satırında bir kayıt sonradan, ilk kaydınkinde bir kayıt önceden
//! çıkarılır. Çıkarılmasa son kaydı taşıyan bir kalıp, sıklığı hiç değişmediği halde
//! %1 yerine %2–%9 ihtimalle artan sayılırdı.

use std::fmt;

use crate::columns::burst_slice;
use crate::datetime::{DateTime, TimePoint};
use crate::depo::{Aralik, Depo};
use crate::kayit::Seviye;
use crate::lang::{self, Lang};
use crate::rapor::KalipAnalizi;
use crate::stats::{binomial_upper_tail, discovery_threshold, median_lower_bound};

/// Bir kalıbın "artan" sayılması için sonraki saatlik sıklığın öncekine en az oranı.
pub const ARTIS_KATI: f64 = 2.0;
/// Artışın tesadüf olma ihtimali (p değeri) bundan küçük olmalı: %1.
pub const ANLAMLILIK: f64 = 0.01;
/// "Artan" sayılmak için sonra yarısında en az bu kadar kayıt olmalı. Tek bir kayıttan sıklık
/// çıkarılamaz: sonra yarısı kısaysa (nokta logun sonuna yakınsa) oraya düşen tek bir kayıt
/// bile yüzlerce kat artış gibi görünür. Son kayıt ise pencerenin sonunu kendisi belirlediği
/// için sonraya her zaman düşer.
pub const EN_AZ_KAYIT: usize = 2;
/// Artanların tesadüf olanlarının beklenen payı en çok budur: %5.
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

/// Önceki yarıda bu kadar dilim (`columns::burst_slice`) yoksa dalga ölçülemez.
const EN_AZ_DILIM: usize = 4;
/// Dilimler en çok bu kadar kutuda toplanır.
const KUTU: usize = 24;
/// Önceki yarıda bundan az kaydı olan bir kalıbın kendi dalgası ölçülemez...
const EN_AZ_OLCULEN: usize = 5;
/// ...bundan az olanınki de iyi ölçülemez: dalgası en az öteki kalıplarınki kadar sayılır.
const COK_KAYIT: usize = 20;
/// Bir kalıp, kayıtların zamana nasıl dağıldığını en çok bu kadar kaydı gibi belirler.
const EN_COK_AGIRLIK: usize = 100;
/// Bir kutuda beklenen kayıt, kutulara eşit dağılsalardı beklenenin en az bu kadarıdır: kimsenin
/// kaydı olmayan bir andaki tek bir kayıt sonsuz dalga değildir.
const EN_AZ_PAY: f64 = 0.001;

/// Logun iki yarısından biri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pencere {
    pub baslangic: DateTime,
    pub bitis: DateTime,
    /// Yarının süresi, saniye.
    pub saniye: usize,
    pub kayit_sayisi: usize,
}

impl Pencere {
    /// `adet` kaydın bu yarıda saatte kaç kez görüldüğü.
    pub fn saatlik(&self, adet: usize) -> f64 {
        adet as f64 * 3_600.0 / self.saniye as f64
    }
}

/// Bir kalıp satırının iki yarı arasındaki değişimi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Degisim {
    /// Satırın `KalipAnalizi::satirlar` içindeki sırası.
    pub satir: usize,
    pub once: usize,
    pub sonra: usize,
    /// Sonraki saatlik sıklığın öncekine oranı. Önce hiç görülmediyse sonsuz, sonra hiç
    /// görülmediyse 0.
    pub kat: f64,
    /// Sıklık değişmeseydi en az bu kadar büyük bir değişimi tesadüfen görme ihtimali.
    pub p_degeri: f64,
}

/// Kalıpların genelindeki değişim.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Genel {
    /// Kalıplar genel olarak sonra saatte bu kadar kat sık; genel bir artış ölçülmediyse 1.
    pub kat: f64,
    /// WARNING'in altındaki kalıplardan mı ölçüldü? Öyleyse artan, trafiktir.
    pub trafik: bool,
}

impl Genel {
    /// Artan bir kalıp sonra saatte en az bu kadar kat sık.
    pub fn gereken_kat(self) -> f64 {
        ARTIS_KATI * self.sayilan()
    }

    /// Genel artışın hesaba katılan kısmı. Bir trafik ölçüsü yokken her şeyin birden iki kat artması
    /// bir olay da olabilir: hiçbir artış gizlenmesin diye katılmaz.
    fn sayilan(self) -> f64 {
        if self.trafik || self.kat < ARTIS_KATI {
            self.kat
        } else {
            1.0
        }
    }
}

/// Karşılaştırmanın sonucu. Listeler kalıp satırlarının sırasını (`--siralama`) korur.
#[derive(Debug)]
pub struct Karsilastirma {
    /// Logun ikiye bölündüğü an.
    pub nokta: DateTime,
    pub once: Pencere,
    pub sonra: Pencere,
    pub genel: Genel,
    pub yeni: Vec<Degisim>,
    pub kaybolan: Vec<Degisim>,
    pub artan: Vec<Degisim>,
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
    /// Logu `nokta`da ikiye bölüp kalıp satırlarını karşılaştırır.
    pub fn hesapla(
        depo: &Depo,
        analiz: &KalipAnalizi,
        nokta: TimePoint,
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
        if nokta <= ilk || nokta > son {
            return Err(KarsilastirmaHatasi::AralikDisi { nokta, ilk, son });
        }

        // Tam noktadaki kayıt "sonra"dadır: önce [ilk, nokta), sonra [nokta, son]. Takvimde var
        // olan anlarda zamanların sırası saniyelerinin sırasıdır.
        let nokta_saniye = nokta.epoch_seconds();
        let mut sonra_adetleri = vec![0; analiz.satirlar.len()];
        let mut sonra_kayit = 0;
        // Yarıların sınırını belirleyen kayıtların satırları
        let (mut ilk_satiri, mut son_satiri) = (None, None);
        for kayitlar in depo.kayit_ozetleri() {
            let satir = analiz.alt_grup_satiri[kayitlar.subgroup as usize];
            // Bir özetin kayıtları noktanın aynı yanındadır (`columns::Slices`)
            if kayitlar.min_time >= nokta_saniye {
                sonra_kayit += kayitlar.count;
                sonra_adetleri[satir] += kayitlar.count;
            } else {
                debug_assert!(kayitlar.max_time < nokta_saniye);
            }
            if aralik.ilk_sira == Some(kayitlar.earliest) {
                ilk_satiri = Some(satir);
            }
            if aralik.son_sira == Some(kayitlar.latest) {
                son_satiri = Some(satir);
            }
        }
        // Son kaydın saniyesi de sonra yarısına dahil olduğu için bir saniye eklenir
        let once = Pencere {
            baslangic: ilk,
            bitis: nokta,
            saniye: saniye_farki(ilk, nokta),
            kayit_sayisi: depo.kayit_sayisi() - sonra_kayit,
        };
        let sonra = Pencere {
            baslangic: nokta,
            bitis: son,
            saniye: saniye_farki(nokta, son) + 1,
            kayit_sayisi: sonra_kayit,
        };
        // Sıklık değişmediyse bir kaydın sonraya düşme ihtimali: sonranın süredeki payı; trafik
        // arttıysa o kadar daha çok
        let sure_payi = sonra.saniye as f64 / (once.saniye + sonra.saniye) as f64;
        let genel = genel(analiz, &sonra_adetleri, sure_payi);
        let sonra_payi = match genel.sayilan() {
            artis if artis > 1.0 => artis * sure_payi / (1.0 - sure_payi + artis * sure_payi),
            _ => sure_payi,
        };

        let mut sonuc = Karsilastirma {
            nokta,
            once,
            sonra,
            genel,
            yeni: Vec::new(),
            kaybolan: Vec::new(),
            artan: Vec::new(),
        };
        let mut sinanan = 0;
        for (sira, (satir, &sonra_adet)) in analiz.satirlar.iter().zip(&sonra_adetleri).enumerate()
        {
            let once_adet = satir.adet - sonra_adet;
            // Önce 0 ise sonsuz, sonra 0 ise 0
            let kat = sonra.saatlik(sonra_adet) / once.saatlik(once_adet);
            // Test, sınırı belirleyen kayıtlar çıkarılarak yapılır: rastgele düşmezler
            let rastgele_once = once_adet - usize::from(ilk_satiri == Some(sira));
            let rastgele_sonra = sonra_adet - usize::from(son_satiri == Some(sira));
            // Kapanış (closure): satırın bilgilerini yakalar, yalnızca p değerini bekler
            let degisim = |p_degeri| Degisim {
                satir: sira,
                once: once_adet,
                sonra: sonra_adet,
                kat,
                p_degeri,
            };
            if once_adet == 0 {
                // Kayıtların hepsinin tesadüfen sonraya düşme ihtimali
                let p_degeri = binomial_upper_tail(rastgele_sonra, rastgele_sonra, sonra_payi);
                sonuc.yeni.push(degisim(p_degeri));
            } else if sonra_adet == 0 {
                // Hepsinin tesadüfen önceye düşme ihtimali: önceye düşme ihtimali 1 − pay
                let p_degeri = binomial_upper_tail(rastgele_once, rastgele_once, 1.0 - sure_payi);
                sonuc.kaybolan.push(degisim(p_degeri));
            } else if sonra_adet >= EN_AZ_KAYIT {
                sinanan += 1;
                if kat >= genel.gereken_kat() {
                    let p_degeri = binomial_upper_tail(
                        rastgele_once + rastgele_sonra,
                        rastgele_sonra,
                        sonra_payi,
                    );
                    if p_degeri < ANLAMLILIK {
                        sonuc.artan.push(degisim(p_degeri));
                    }
                }
            }
        }
        if sonuc.artan.is_empty() {
            return Ok(sonuc);
        }

        // Kümeler halinde gelen bir kalıbın kayıtları, küme sayısı kadar bağımsız olaydır
        let once_adetleri: Vec<usize> = (analiz.satirlar.iter().zip(&sonra_adetleri))
            .map(|(satir, sonra)| satir.adet - sonra)
            .collect();
        let dalgalar = dalgalar(depo, analiz, &once_adetleri, nokta, aralik);
        for artan in &mut sonuc.artan {
            let dalga = dalgalar[artan.satir];
            if dalga > 1.0 {
                let once = artan.once - usize::from(ilk_satiri == Some(artan.satir));
                let sonra = artan.sonra - usize::from(son_satiri == Some(artan.satir));
                // Yuvarlama artışı büyütmez: önceki olaylar yukarı, sonrakiler aşağı. Tam çıkması
                // gereken bir bölümün küsuratı onu değiştirmesin
                let once = (once as f64 / dalga * (1.0 - 1e-9)).ceil() as usize;
                let sonra = (sonra as f64 / dalga * (1.0 + 1e-9)) as usize;
                let p_degeri = binomial_upper_tail(once + sonra, sonra, sonra_payi);
                artan.p_degeri = artan.p_degeri.max(p_degeri);
            }
        }
        let mut p_degerleri: Vec<f64> = sonuc.artan.iter().map(|artan| artan.p_degeri).collect();
        let sinir = discovery_threshold(&mut p_degerleri, sinanan, YANLIS_PAYI);
        (sonuc.artan).retain(|artan| artan.p_degeri < ANLAMLILIK && artan.p_degeri <= sinir);
        Ok(sonuc)
    }
}

/// Kalıplar genel olarak sonra ne kadar sıklaştı? `sure_payi`: sonranın süredeki payı.
fn genel(analiz: &KalipAnalizi, sonra_adetleri: &[usize], sure_payi: f64) -> Genel {
    // Çok görülenden aza. Eşitler metinlerinin sırasıyla: rapordaki sıra zamana bağlı olabilir
    let mut satirlar: Vec<_> = analiz.satirlar.iter().zip(sonra_adetleri).collect();
    satirlar.sort_by(|(a, _), (b, _)| b.adet.cmp(&a.adet).then_with(|| a.kalip.cmp(&b.kalip)));
    for trafik in [true, false] {
        let sayilar: Vec<(usize, usize)> = (satirlar.iter())
            .filter(|(satir, _)| !trafik || satir.seviye < Seviye::Warning)
            .map(|&(satir, &sonra)| (satir.adet - sonra, sonra))
            .collect();
        if let Some(pay) = genel_pay(&sayilar) {
            // Payların değil, sıklıkların oranı
            let kat = pay / (1.0 - pay) * (1.0 - sure_payi) / sure_payi;
            return Genel {
                kat: kat.max(1.0),
                trafik,
            };
        }
    }
    Genel {
        kat: 1.0,
        trafik: false,
    }
}

/// Kalıpların kayıtlarının ne kadarı sonrada? Ortancanın alt sınırı: gerçeği ancak
/// `GENEL_YANILGISI` ihtimalle bundan küçüktür. Kayıt azsa None. `satirlar`: kalıpların önceki ve
/// sonraki kayıtları, çok görülenden aza.
///
/// Az görülen bir kalıbın kendi payı bir şey söylemez: sonra yarısı beş dakikaysa çoğunun orada hiç
/// kaydı yoktur, olanınki ise büyük görünür. Kalıplar bu yüzden iki yarıda da yeterince kayıtları
/// olana kadar birlikte sayılır, ortanca bu öbeklerindir.
fn genel_pay(satirlar: &[(usize, usize)]) -> Option<f64> {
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
    let mut hepsi = paylar(None);
    let sinir = median_lower_bound(&mut hepsi, GENEL_YANILGISI)?;
    // Yeni çıkan ve kaybolan kalıplar, ilk ortancaya göre belli olur; ikinci kez onlarsız ölçülür
    let orta = hepsi.len() / 2;
    let (_, &mut ortanca, _) = hepsi.select_nth_unstable_by(orta, f64::total_cmp);
    let sinir_ikinci = median_lower_bound(&mut paylar(Some(ortanca)), GENEL_YANILGISI);
    Some(sinir_ikinci.unwrap_or(sinir))
}

/// Her satırın sayıları önceki yarıda Poisson'dan kaç kat çok oynuyor; en az 1.
///
/// Önceki yarı kutulara bölünür. Bir kalıbın kayıtlarının, birbirinden bağımsız gelselerdi kutulara
/// nasıl dağılacağını öteki kalıplar söyler: gece herkes susar. Pearson'ın χ² istatistiğinin
/// serbestlik derecesine oranı o zaman 1 çevresindedir; kayıtlar onarlı kümelerle gelirse 10
/// çevresinde. Kaydı az olan kalıpların kendi oranı güvenilmezdir, onlar için bütün kalıplarınkinin
/// ortancası geçerlidir.
fn dalgalar(
    depo: &Depo,
    analiz: &KalipAnalizi,
    once_adetleri: &[usize],
    nokta: DateTime,
    aralik: Aralik,
) -> Vec<f64> {
    let [ilk, nokta, son] = [aralik.ilk, nokta, aralik.son].map(DateTime::epoch_seconds);
    // Sütunların dilimleriyle aynı: özetlenmiş kayıtlar da tam olarak bir dilimdedir
    let uzunluk = burst_slice(son - ilk);
    let dilim = |saniye: i64| saniye.div_euclid(uzunluk);
    let ilk_dilim = dilim(ilk);
    let dilim_sayisi = (dilim(nokta - 1) - ilk_dilim) as usize + 1;
    if dilim_sayisi < EN_AZ_DILIM {
        return vec![1.0; once_adetleri.len()];
    }
    let kutu_sayisi = dilim_sayisi.min(KUTU);
    let mut sayilar: Vec<Option<Box<[usize; KUTU]>>> = once_adetleri
        .iter()
        .map(|&adet| (adet >= EN_AZ_OLCULEN).then(Box::default))
        .collect();
    let mut azlar = [0; KUTU];
    for kayitlar in depo.kayit_ozetleri() {
        if kayitlar.min_time < nokta {
            let kutu = (dilim(kayitlar.min_time) - ilk_dilim) as usize * kutu_sayisi / dilim_sayisi;
            match &mut sayilar[analiz.alt_grup_satiri[kayitlar.subgroup as usize]] {
                Some(sayilar) => sayilar[kutu] += kayitlar.count,
                None => azlar[kutu] += kayitlar.count,
            }
        }
    }

    let agirlik = |adet: usize| adet.min(EN_COK_AGIRLIK) as f64 / adet as f64;
    let mut profil = azlar.map(|adet| adet as f64);
    for (&adet, sayilar) in once_adetleri.iter().zip(&sayilar) {
        for (profil, &sayi) in (profil.iter_mut()).zip(sayilar.iter().flat_map(|s| s.iter())) {
            *profil += agirlik(adet) * sayi as f64;
        }
    }
    // Öteki kalıpların kaydı kutu başına birkaç taneden azsa kutuların süresi
    let mut sureler = [0.0; KUTU];
    for (kutu, sure) in sureler[..kutu_sayisi].iter_mut().enumerate() {
        let basi = |kutu: usize| {
            let dilimler = (kutu * dilim_sayisi).div_ceil(kutu_sayisi) as i64;
            ((ilk_dilim + dilimler) * uzunluk).clamp(ilk, nokta)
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
    let kendileri: Vec<Option<f64>> = (once_adetleri.iter().zip(&sayilar))
        .map(|(&adet, sayilar)| sayilar.as_ref().map(|sayilar| olc(adet, sayilar)))
        .collect();

    // Poisson'da oranın standart sapması; medyanınki kalıp sayısının köküyle küçülür
    let sapma = (2.0 / serbestlik).sqrt();
    let mut olculenler: Vec<f64> = kendileri.iter().flatten().copied().collect();
    olculenler.sort_unstable_by(f64::total_cmp);
    let ortak = (olculenler.get(olculenler.len() / 2).copied())
        .filter(|&oran| oran > 1.0 + 4.0 * sapma / (olculenler.len().max(4) as f64).sqrt())
        .unwrap_or(1.0);
    (once_adetleri.iter().zip(kendileri))
        .map(|(&adet, kendi)| {
            let kendi = kendi.filter(|&oran| oran > 1.0 + 2.0 * sapma);
            let ortak = if adet < COK_KAYIT { ortak } else { 1.0 };
            kendi.unwrap_or(1.0).max(ortak)
        })
        .collect()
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
        Karsilastirma::hesapla(&depo, &analiz, nokta)
    }

    /// Kayan noktalı sayılar son basamakta yuvarlanabilir: yakınlıkla karşılaştır.
    fn yakin(gelen: f64, beklenen: f64) -> bool {
        (gelen - beklenen).abs() < 1e-12
    }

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
        // Yeni: 3 kaydın hepsinin sonraya düşme ihtimali 0,5³
        assert!(yakin(sonuc.yeni[0].p_degeri, 0.125));
        assert_eq!(sonuc.yeni[0].kat, f64::INFINITY);
        // Kaybolan: 2 kaydın hepsinin önceye düşme ihtimali 0,5²
        assert!(yakin(sonuc.kaybolan[0].p_degeri, 0.25));
        assert_eq!(sonuc.kaybolan[0].kat, 0.0);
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
        // Kaybolan: ilk kayıt dışındaki iki kaydın önceye düşme ihtimali 0,5²; aynı saniyedeki
        // öteki kalıbın iki kaydı da rastgeledir: 0,5²
        assert!(yakin(p_degeri(&sonuc.kaybolan, "Kuyruk dolu"), 0.25));
        assert!(yakin(p_degeri(&sonuc.kaybolan, "Eski hata"), 0.25));
        // Artan: 1 → 11; son kayıt çıkarılınca 1 → 10: P(X ≥ 10), X ~ Binom(11; 0,5) = 12/2048
        assert!(yakin(p_degeri(&sonuc.artan, "Disk doluyor"), 12.0 / 2048.0));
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
        let mut kayitlar = Vec::new();
        for (seviye, mesaj, kat) in kaliplar {
            for sira in 0..48 {
                kayitlar.push((sira * 300, *seviye, mesaj));
            }
            for sira in 0..48 * kat {
                kayitlar.push((14_400 + sira * 300 / kat, *seviye, mesaj));
            }
        }
        kayitlar.sort_by_key(|&(saniye, _, _)| saniye);
        let bas = DateTime::from_record("2026-10-24 10:00:00").epoch_seconds();
        (kayitlar.iter())
            .map(|(saniye, seviye, mesaj)| {
                let zaman = DateTime::from_epoch_seconds(bas + i64::from(*saniye));
                format!("[{zaman}] local.{seviye}: {mesaj}\n")
            })
            .collect()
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

        // Trafiği gösterecek kayıt yoksa bu bir kesinti de olabilir: hepsi listelenir
        let metin = kaliplar("ERROR", 3);
        let sonuc = karsilastir(&metin, "14:00").unwrap();
        assert!(!sonuc.genel.trafik && sonuc.genel.kat > 2.9);
        assert_eq!(sonuc.genel.gereken_kat(), ARTIS_KATI);
        assert_eq!(sonuc.artan.len(), 17);

        // Genel bir artış yok
        let metin = kaliplar("INFO", 1);
        let sonuc = karsilastir(&metin, "14:00").unwrap();
        assert!(sonuc.genel.kat < 1.01 && sonuc.genel.gereken_kat() < 2.02);
        assert_eq!(artanlar(&metin, &sonuc), [mesaj(16)]);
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
            let pay = genel_pay(&satirlar).unwrap();
            assert!((0.005..0.0125).contains(&pay), "{pay}");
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
        let pay = genel_pay(&eskiler).unwrap();
        assert!(yakin(pay, 0.25));
        for tek_yarida in [(0, 900), (900, 0)] {
            let karisik: Vec<_> = eskiler
                .iter()
                .flat_map(|&satir| [tek_yarida, satir])
                .collect();
            assert!(yakin(genel_pay(&karisik).unwrap(), pay));
        }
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
        let sonuc = Karsilastirma::hesapla(&depo, &analiz, nokta).unwrap();
        assert_eq!(sonuc.once.baslangic.to_string(), "2026-10-24 08:00:00");
        assert_eq!(sonuc.sonra.bitis.to_string(), "2026-10-24 18:00:00");
        assert_eq!((sonuc.once.kayit_sayisi, sonuc.sonra.kayit_sayisi), (3, 0));
        assert_eq!(sonuc.kaybolan.len(), 1);
        // Yarıların sınırını belirleyen kayıtlar elendi: üç hatanın üçü de rastgele düşmüştür
        let once_payi = 14_400.0 / 36_001.0;
        assert!(yakin(sonuc.kaybolan[0].p_degeri, f64::powi(once_payi, 3)));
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
