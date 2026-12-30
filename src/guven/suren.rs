//! Süren artışlar: hiçbir dilimi tek başına sıçramadan yükselip kalan kalıplar.
//!
//! `ani_artis` bir dilimi logun medyanıyla karşılaştırır. Logun yarısından çoğunu kaplayan bir sorunda medyan
//! sorunun kendi düzeyidir; yavaşça yükselen ya da dilim başına bir iki kayıt yazan bir hatanın da hiçbir
//! dilimi eşiği geçmez. Burada tek dilimlere değil, art arda dilimlerin toplamına bakılır: `EN_KISA` dilimden
//! başlayıp ikiye katlanan uzunluklarda pencereler, kalıbın kaydı olan her dilimde başlatılıp hemen
//! önlerindeki dilimlerle karşılaştırılır.
//!
//! **Sınama.** Pencerede `a`, `u` dilimlik tabanında `b` kayıt varsa ve kalıbın düzeyi değişmediyse, `a + b`
//! kaydın her biri pencereye `p = k·w / (k·w + u)` ihtimalle düşer (`w` pencerenin dilimleri, `k` trafiğin
//! katı): `a`, binom dağılır. Kalıbın gerçek sıklığı bu dağılımda yer almaz; onu bilmemek sonucu bozmaz.
//! `P(Binom(a + b, p) ≥ a)`, bakılan pencere sayısına bölünmüş `ANLAMLILIK`tan küçük olmalıdır. Kayıtları
//! birbirinden bağımsız gelen ve düzeyi değişmeyen bir kalıpta bütün logda tek bir yanlış bulma ihtimali bu
//! yüzden en çok `ANLAMLILIK`tır (birleşim sınırı); öteki koşullar bunu yalnızca azaltır.
//!
//! **Dalga.** Kayıtları kümeler hâlinde gelen bir kalıbın sayıları daha çok oynar (`Dalga`). Oynaklık,
//! sınanan yükselişle bulunmuş öteki artışların dışında kalandan ölçülür (`Olagan`): saatlerce süren bir olay
//! ölçüyü büyütüp kendini de, aynı günün öteki olaylarını da gizleyemez. Pencerenin karşılaştırdığı
//! uzunluklarda kalıp dalgalıysa pencere, logun öteki parçalarının aynı uzunluktaki tepelerinden de belirgin
//! olmalı ve böyle bir yükselme onların birçoğunda görülmemelidir. Öteki günlerin aynı saatinde de görülen
//! bir yükselme günlük bir iştir, olay değildir.
//!
//! **Zaman.** Logun hiçbir kaydının olmadığı uzun aralıklar (gece kapanan bir uygulama) zamandan çıkarılır;
//! sabahın ilk saati gecenin sessizliğiyle değil, önceki akşamla karşılaştırılır.
//!
//! **Seçim.** Pencereler olabilirlik oranı en büyük olandan başlayarak yargılanır. Kabul edilen, artışın
//! yalnızca yerini gösterir; başı ve sonu en olası kesitten bulunur (`Pencere::kesit`). Üstüne düşen öteki
//! pencerelere bakılmaz, değen artışlar birleşir. Bir artış bulunduysa elenenlere, ölçü ondan arınmışken bir
//! kez daha bakılır.
//!
//! Aday aramanın işi, kalıbın dolu dilimi başına uzunluk sayısı kadardır (en çok altı); boş dilimler gezilmez.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;
use std::ops::Range;

use super::tepeler::{Gumbel, yukseklik};
use super::{
    ANLAMLILIK, BENZER, Dilim, EN_AZ_KAT, EN_AZ_ONCE, EN_AZ_PENCERE, EN_AZ_TABAN, EN_COK_PARCA,
    EN_COK_TRAFIK, PARCA, PENCERE_DAKIKA, Zemin,
};
use crate::ani_artis::ESIK;
use crate::stats::binomial_tail_is_below;

/// En kısa pencere, dilim. Daha kısa bir artış tek dilimlerinden bulunur.
const EN_KISA: usize = 4;
/// En uzun pencere, dakika. Daha uzun süren bir artışın bir yeri bulunur, gerisi uzatılarak.
const EN_UZUN_DAKIKA: usize = 128;
/// Trafik bilinmiyorsa en uzun pencere: günün yavaş inişi çıkışı bir olaydan ayrılamaz.
const TRAFIKSIZ_EN_UZUN_DAKIKA: usize = 32;
/// Süren bir artış en az bu kadar kayıttır. Nadir bir hatanın birkaç yeniden denemesi değildir.
const EN_AZ_KAYIT: usize = 10;
/// Kayıtsız bir aralığın tesadüf olma ihtimali bundan küçükse logun sustuğu kabul edilir.
const SESSIZLIK: f64 = 1e-6;
/// Dalga, komşu öbek çiftleri bundan azsa ölçülemez.
const EN_AZ_CIFT: usize = 6;
/// Dalga, pencerenin kenarları dışında kalan çift kümeleri bundan azsa ölçülemez.
const EN_AZ_KUME: usize = 6;
/// Dalga, bağımsız kayıtlarda bu kadar standart sapmada bir görülecek kadar büyükse vardır.
const DALGA_SAPMASI: f64 = 3.0;
/// Az çiftten ölçülen dalga 1'e çekilir: kayıtların bağımsız olduğu ön bilgisi bu kadar serbestlik derecesi
/// değerindedir.
const ON_BILGI: f64 = 5.0;
/// Tepelerin dağılımı bundan az parçadan çıkarılmaz.
const EN_AZ_PARCA: usize = 8;
/// Logun sonundaki düşüşün puanı bundan küçükse artışın bittiği söylenemez: sürseydi de yirmide bir
/// görülürdü (e⁻³).
const BITIS_PUANI: f64 = 3.0;
/// Günlük bir iş mi diye, önceki ve sonraki bu kadar günün aynı saatine bakılır.
const YAKIN_GUN: usize = 3;
/// O günde aynı saatte en az bu oranda bir yükselme (logaritmayla) varsa benzeridir. Bakılan pencere kendi
/// gününün en belirgini olduğu için öteki günlerdeki benzerleri ondan biraz alçaktır.
const GUN_BENZERI: f64 = 0.6;
/// Bundan az gün sorulabiliyorsa alışkanlık denemez.
const EN_AZ_GUN: usize = 2;
const GUN_DAKIKASI: usize = 24 * 60;

/// Süren bir artış.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Suren {
    /// Logun dilimleri, `ilk..son`; ikisinin de ucunda kalıbın kaydı vardır.
    pub ilk: usize,
    pub son: usize,
    /// Öncesinde dilim başına düşen kayıt.
    pub olagan: f64,
    /// En belirgin penceresinin kayıtları, öncesine göre beklenenden kaç standart sapma çok?
    pub puan: f64,
    /// Logun sonunda da sürüyor mu?
    pub bitmedi: bool,
}

/// Bir logun süren artışlarını arar. Bütün kalıplar için bir kez kurulur.
#[derive(Debug)]
pub struct Arayici {
    eksen: Eksen,
    trafik: Birikim,
    /// WARNING'in altındaki kayıtlar trafiği gösterecek kadar çok mu?
    trafik_biliniyor: bool,
    dilim_dakika: usize,
    /// Logun dilimleri, çıkarılan sessizliklerle birlikte.
    logun_dilimi: usize,
    /// Tabanın en az dilimi.
    pencere: usize,
    /// Denenen pencerelerin dilimleri, kısadan uzuna. Log kısaysa boş.
    uzunluklar: Vec<usize>,
}

impl Arayici {
    /// `dolular`: logun herhangi bir kaydı olan dilimleri, sırayla ve yinelenmeden.
    pub fn new(zemin: &Zemin<'_>, dolular: &[usize]) -> Arayici {
        let eksen = Eksen::new(dolular, zemin.toplam);
        let trafik = Birikim::new(&eksen, zemin.trafik);
        let dilim_dakika = usize::from(zemin.dilim_dakika.max(1));
        let trafik_biliniyor = 2 * trafik.toplam() >= eksen.toplam;
        let en_uzun = if trafik_biliniyor {
            EN_UZUN_DAKIKA
        } else {
            TRAFIKSIZ_EN_UZUN_DAKIKA
        };
        let uzunluklar = std::iter::successors(Some(EN_KISA), |uzunluk| Some(2 * uzunluk))
            .take_while(|uzunluk| uzunluk * dilim_dakika <= en_uzun && 8 * uzunluk <= eksen.toplam)
            .collect();
        Arayici {
            eksen,
            trafik,
            trafik_biliniyor,
            dilim_dakika,
            logun_dilimi: zemin.toplam,
            pencere: (PENCERE_DAKIKA / dilim_dakika).max(EN_AZ_PENCERE),
            uzunluklar,
        }
    }

    /// Kalıbın süren artışları, zaman sırasıyla. `dilimler`: dolu dilimleri, sırayla.
    pub fn ara(&self, dilimler: &[Dilim]) -> Vec<Suren> {
        let kayit: usize = dilimler.iter().map(|dilim| dilim.adet).sum();
        if self.uzunluklar.is_empty() || kayit < EN_AZ_KAYIT {
            return Vec::new();
        }
        let kalip = Birikim::new(&self.eksen, dilimler);
        let adaylar = self.adaylar(&kalip);
        // Çoğu kalıpta hiç aday yoktur; olağan oynaklık yalnızca varsa ölçülür
        if adaylar.is_empty() {
            return Vec::new();
        }
        sec(Olagan::new(self, &kalip), &adaylar)
            .into_iter()
            .map(|(ilk, artis)| Suren {
                ilk: self.eksen.asil(ilk),
                son: self.eksen.asil(artis.son - 1) + 1,
                olagan: artis.olagan,
                puan: artis.puan,
                bitmedi: artis.bitmedi,
            })
            .collect()
    }

    /// Bir pencerenin tesadüf olma ihtimali bundan küçük olmalıdır.
    fn sinir(&self) -> f64 {
        ANLAMLILIK / (self.eksen.toplam * self.uzunluklar.len()) as f64
    }

    /// Düzeyi değişmeyen bir kalıpta tesadüfen görülmeyecek pencereler, en belirginden başlayarak.
    fn adaylar(&self, kalip: &Birikim) -> Vec<Aday> {
        let sinir = self.sinir();
        // Trafiğin katı 1'den küçük olmaz: trafiksiz yetmeyen pencere onunla da yetmez
        let yeterli = |pencere: &Pencere| pencere.adet >= EN_AZ_KAYIT && pencere.yeterince_kat();
        let mut adaylar = Vec::new();
        for &uzunluk in &self.uzunluklar {
            adaylar.extend(
                self.pencereler(kalip, uzunluk, yeterli)
                    .map(|(_, pencere)| pencere)
                    .filter(|pencere| {
                        yeterli(pencere)
                            && pencere.tesaduf_degil(1.0, sinir)
                            && (self.trafik_biliniyor || pencere.birden_yukseldi(kalip))
                    })
                    .map(Aday::new),
            );
        }
        adaylar.sort_unstable_by(|a, b| {
            b.olabilirlik
                .total_cmp(&a.olabilirlik)
                .then(b.pencere.uzunluk.cmp(&a.pencere.uzunluk))
                .then(a.pencere.bas.cmp(&b.pencere.bas))
        });
        adaylar
    }

    /// Kalıbın kaydı olan dilimlerde başlayan pencereler, sırayla; o dilimin kalıbın kaçıncı dolu dilimi
    /// olduğuyla. Önünde yeterli dilim olmayanlar ve trafiği hesaba katılmadan `istenen`e uymayanlar atlanır.
    fn pencereler<'a>(
        &'a self,
        kalip: &'a Birikim,
        uzunluk: usize,
        istenen: impl Fn(&Pencere) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, Pencere)> + 'a {
        let genislik = self.taban_dilimi(uzunluk);
        // Sınırların her biri hep ileri gider
        let (mut kalipta, mut trafikte) = ([0; 2], [0; 3]);
        kalip
            .siralar
            .iter()
            .enumerate()
            .take_while(move |&(_, &bas)| bas + uzunluk <= self.eksen.toplam)
            .filter_map(move |(yer, &bas)| {
                if !self.tabani_var(bas, uzunluk) {
                    return None;
                }
                let (ilk, son) = (bas.saturating_sub(genislik), bas + uzunluk);
                let [k0, k2] = kalip.oncekiler([ilk, son], &mut kalipta);
                let k1 = kalip.toplamlar[yer];
                let mut pencere = Pencere {
                    bas,
                    uzunluk,
                    adet: k2 - k1,
                    once: k1 - k0,
                    onceki: bas - ilk,
                    kat: 1.0,
                };
                if !istenen(&pencere) {
                    return None;
                }
                let [t0, t1, t2] = self.trafik.oncekiler([ilk, bas, son], &mut trafikte);
                pencere.kat = trafik_kati(t2 - t1, uzunluk, t1 - t0, pencere.onceki);
                Some((yer, pencere))
            })
    }

    /// Bu uzunlukta bir pencerenin tabanı en çok kaç dilim?
    fn taban_dilimi(&self, uzunluk: usize) -> usize {
        self.pencere.max(2 * uzunluk)
    }

    /// Burada başlayan bir pencerenin önünde karşılaştırılacak kadar dilim var mı?
    fn tabani_var(&self, bas: usize, uzunluk: usize) -> bool {
        let onceki = bas.min(self.taban_dilimi(uzunluk));
        onceki >= EN_AZ_ONCE && 2 * onceki >= uzunluk
    }
}

/// Olağan oynaklıkla açıklanamayan, birbirine değmeyen artışlar, başlarına göre.
fn sec(mut olagan: Olagan<'_>, adaylar: &[Aday]) -> BTreeMap<usize, Artis> {
    // Birbirine değmezler: bir aralığa değebilecekler hep komşularıdır
    let mut artislar: BTreeMap<usize, Artis> = BTreeMap::new();
    for _ in 0..2 {
        for aday in adaylar {
            let Pencere { bas, uzunluk, .. } = aday.pencere;
            let soldaki = artislar.range(..bas + uzunluk).next_back();
            if soldaki.is_some_and(|(_, artis)| artis.son > bas) {
                continue;
            }
            if let Some((ilk, artis)) = olagan.yargila(aday) {
                ekle(&mut artislar, ilk, artis);
                olagan.disla(&artislar);
            }
        }
        // Ölçü değişmediyse ikinci bakış aynı sonucu verir
        if artislar.is_empty() {
            break;
        }
    }
    artislar
}

/// Yeni artışı ekler, değdikleriyle birleştirir.
fn ekle(artislar: &mut BTreeMap<usize, Artis>, bas: usize, mut artis: Artis) {
    let mut ilk = bas;
    let degenler: Vec<usize> = artislar
        .range(..=artis.son)
        .rev()
        .take_while(|(_, oteki)| oteki.son >= bas)
        .map(|(&ilk, _)| ilk)
        .collect();
    for oteki_ilk in degenler {
        let Some(oteki) = artislar.remove(&oteki_ilk) else {
            continue;
        };
        if oteki_ilk < ilk {
            (ilk, artis.olagan) = (oteki_ilk, oteki.olagan);
        }
        if oteki.son > artis.son {
            (artis.son, artis.bitmedi) = (oteki.son, oteki.bitmedi);
        }
        if oteki.olabilirlik >= artis.olabilirlik {
            (artis.olabilirlik, artis.uzunluk, artis.puan) =
                (oteki.olabilirlik, oteki.uzunluk, oteki.puan);
        }
    }
    artislar.insert(ilk, artis);
}

/// Düzeyi değişmeyen bir kalıpta tesadüfen görülmeyecek bir pencere.
#[derive(Debug, Clone, Copy)]
struct Aday {
    pencere: Pencere,
    /// Düzeyin değiştiği varsayımının değişmediğine göre olabilirliği, logaritmayla.
    olabilirlik: f64,
}

impl Aday {
    fn new(pencere: Pencere) -> Aday {
        let (adet, once) = (pencere.adet as f64, pencere.once as f64);
        let (toplam, pay) = (adet + once, pencere.pay());
        let terim = |sayi: f64, beklenen: f64| match sayi > 0.0 {
            true => sayi * (sayi / beklenen).ln(),
            false => 0.0,
        };
        Aday {
            pencere,
            olabilirlik: terim(adet, toplam * pay) + terim(once, toplam * (1.0 - pay)),
        }
    }
}

/// Kabul edilmiş bir artış.
#[derive(Debug, Clone, Copy)]
struct Artis {
    /// Başında, hemen öncesinde dilim başına düşen kayıt.
    olagan: f64,
    /// En belirgin penceresinin olabilirliği, dilimleri ve puanı.
    olabilirlik: f64,
    uzunluk: usize,
    puan: f64,
    son: usize,
    bitmedi: bool,
}

/// Kalıbın olağan oynaklığı: sınanan pencerenin kendi yükselişi ve inişi dışında kalan.
struct Olagan<'a> {
    arayici: &'a Arayici,
    kalip: &'a Birikim,
    /// Tek dilimin ve her pencere uzunluğunun dalgası, kısadan uzuna. Çift azsa None.
    dalgalar: Vec<(usize, Option<Dalga>)>,
    /// Her pencere uzunluğunda bütün pencerelerin yükseklikleri; gerekirse ölçülür.
    yukseklikler: Vec<OnceCell<Yukseklikler>>,
}

/// Bir uzunluktaki pencerelerin yükseklikleri (`tepeler::yukseklik`).
struct Yukseklikler {
    /// Kalıbın dolu dilimlerinin sırasıyla: trafiğe göre düzeltilmişi ve düzü. Ölçülemeyenler 0.
    hepsi: Vec<[f64; 2]>,
    /// Logun parçalarında başlayanların düzeltilmişlerinin en büyüğü. Beklenenin altındakiler 0 sayılır.
    /// Parçalar pencereye göre kısaysa boş.
    tepeler: Vec<f64>,
}

impl<'a> Olagan<'a> {
    fn new(arayici: &'a Arayici, kalip: &'a Birikim) -> Olagan<'a> {
        let toplam = arayici.eksen.toplam;
        let trafik = arayici.trafik_biliniyor.then_some(&arayici.trafik);
        Olagan {
            arayici,
            kalip,
            dalgalar: std::iter::once(&1)
                .chain(&arayici.uzunluklar)
                .map(|&uzunluk| (uzunluk, Dalga::olc(kalip, trafik, toplam, uzunluk)))
                .collect(),
            yukseklikler: arayici.uzunluklar.iter().map(|_| OnceCell::new()).collect(),
        }
    }

    /// Kalıbın olağan oynaklığı pencereyi açıklamıyorsa gösterdiği artış ve başı.
    fn yargila(&self, aday: &Aday) -> Option<(usize, Artis)> {
        let pencere = &aday.pencere;
        let uzunluk = pencere.uzunluk;
        let Kesit { ilk, son, bitmedi } = pencere.kesit(self.kalip, self.arayici.eksen.toplam);
        let kenarlar = self.kenarlar(ilk, son, uzunluk);
        let (mut kat, mut en_cok, mut dalgali) = (1.0, 1.0_f64, false);
        // Tabanı kendisinin iki katı: daha uzun dalgalar, örneğin başka bir olayın ölçüleri, onu etkilemez
        let etkileyen = self.dalgalar.iter().filter(|(boy, _)| *boy <= 2 * uzunluk);
        for (boy, dalga) in etkileyen {
            let olcu = dalga.as_ref().and_then(|dalga| dalga.disinda(&kenarlar));
            if let Some(olcu) = &olcu {
                dalgali |= olcu.dalgali();
                en_cok = en_cok.max(olcu.cekilmis());
            }
            if *boy == uzunluk {
                // Ölçülemeyen uzunlukta kısaların en büyüğü
                kat = olcu.map_or(en_cok, |olcu| olcu.cekilmis().max(1.0));
            }
        }
        if kat > 1.0 && !pencere.tesaduf_degil(kat, self.arayici.sinir()) {
            return None;
        }
        if dalgali && !self.tepeleri_asiyor(pencere, ilk) {
            return None;
        }
        let puan = pencere.puan(kat);
        if puan <= ESIK || self.her_gun(pencere) {
            return None;
        }
        // Pencerenin tabanına artışın başı karışmış olabilir
        let onceki = ilk.min(self.arayici.taban_dilimi(uzunluk));
        let olagan = if onceki >= EN_AZ_ONCE {
            self.kalip.aradakiler(ilk - onceki, ilk) as f64 / onceki as f64
        } else {
            pencere.taban()
        };
        let artis = Artis {
            olagan,
            olabilirlik: aday.olabilirlik,
            uzunluk,
            puan,
            son,
            bitmedi,
        };
        Some((ilk, artis))
    }

    /// Bulunmuş artışların kenarları bundan sonra ölçülere girmez.
    fn disla(&mut self, artislar: &BTreeMap<usize, Artis>) {
        let kenarlar: Vec<Range<usize>> = artislar
            .iter()
            .flat_map(|(&ilk, artis)| self.kenarlar(ilk, artis.son, artis.uzunluk))
            .collect();
        for dalga in self
            .dalgalar
            .iter_mut()
            .filter_map(|(_, dalga)| dalga.as_mut())
        {
            for kume in dalga.kumeler.iter_mut().flatten() {
                kume.olayda = kume.degiyor(&kenarlar);
            }
        }
    }

    /// Bir artışın yükselişi ve inişi: düzeyin değiştiği, dalganın büyük göründüğü yerler. Logun sonunda
    /// inişi yoktur.
    fn kenarlar(&self, ilk: usize, son: usize, uzunluk: usize) -> [Range<usize>; 2] {
        let inis = if son < self.arayici.eksen.toplam {
            son - uzunluk / 4..son + uzunluk / 4
        } else {
            0..0
        };
        [ilk.saturating_sub(uzunluk)..ilk + uzunluk, inis]
    }

    /// `ilk`te başlayan artışın penceresi, dalganın logun öteki parçalarındaki tepelerinden belirgin mi ve
    /// benzeri onlarda seyrek mi?
    fn tepeleri_asiyor(&self, pencere: &Pencere, ilk: usize) -> bool {
        let uzunluk = pencere.uzunluk;
        let toplam = self.arayici.eksen.toplam;
        let tepeler = &self.yukseklikler(uzunluk).tepeler;
        // Tabanı yükselişten öncesine uzanan pencereler bu artışın kendi tepeleridir
        let yukselis = ilk.saturating_sub(uzunluk)..ilk + self.arayici.taban_dilimi(uzunluk);
        let parca = tepeler.len();
        let mut oteki: Vec<f64> = (0..parca)
            .filter(|no| {
                no * toplam >= yukselis.end * parca || (no + 1) * toplam <= yukselis.start * parca
            })
            .map(|no| tepeler[no])
            .collect();
        if oteki.len() < EN_AZ_PARCA {
            return false;
        }
        let yukseklik = pencere.yukseklik();
        let sinir = ANLAMLILIK / self.arayici.uzunluklar.len() as f64;
        Gumbel::new(&mut oteki, uzunluk).ihtimal(yukseklik) < sinir
            && oteki
                .iter()
                .filter(|&&tepe| tepe >= BENZER * yukseklik)
                .count()
                < EN_COK_PARCA
    }

    /// Yakın günlerin çoğunda aynı saatte benzeri var mı?
    fn her_gun(&self, pencere: &Pencere) -> bool {
        let uzunluk = pencere.uzunluk;
        let (eksen, dakika) = (&self.arayici.eksen, self.arayici.dilim_dakika);
        let an = eksen.asil(pencere.bas);
        let en_az = [pencere.yukseklik(), pencere.duz_yukseklik()].map(|y| GUN_BENZERI * y);
        let (mut gun, mut benzer) = (0, 0);
        for uzaklik in 1..=YAKIN_GUN {
            // Dilimler günü tam bölmüyorsa en yakını
            let dilim = (2 * uzaklik * GUN_DAKIKASI + dakika) / (2 * dakika);
            let once = an.checked_sub(dilim);
            let sonra = Some(an + dilim).filter(|&an| an < self.arayici.logun_dilimi);
            for an in once.into_iter().chain(sonra) {
                let yer = eksen.yeri(an);
                let ilk = yer.saturating_sub(uzunluk);
                let son = (yer + uzunluk).min(eksen.toplam - uzunluk);
                if ilk > son || !self.arayici.tabani_var(son, uzunluk) {
                    continue;
                }
                let yukseklikler = &self.yukseklikler(uzunluk).hepsi;
                let siralar = &self.kalip.siralar;
                let yakinlar = siralar.partition_point(|&sira| sira < ilk)
                    ..siralar.partition_point(|&sira| sira <= son);
                // Hafta sonu trafik sabahları daha az arttığından aynı işin düzeltilmiş yüksekliği farklıdır
                let gibi = |yukseklikler: &[f64; 2]| {
                    yukseklikler
                        .iter()
                        .zip(en_az)
                        .any(|(&yukseklik, en_az)| yukseklik >= en_az)
                };
                gun += 1;
                benzer += usize::from(yukseklikler[yakinlar].iter().any(gibi));
            }
        }
        gun >= EN_AZ_GUN && 3 * benzer >= 2 * gun
    }

    fn yukseklikler(&self, uzunluk: usize) -> &Yukseklikler {
        // Uzunluklar ikinin art arda kuvvetleridir
        let no = (uzunluk / EN_KISA).ilog2() as usize;
        self.yukseklikler[no].get_or_init(|| {
            let toplam = self.arayici.eksen.toplam;
            let parca = PARCA.min(toplam / (2 * uzunluk));
            let mut hepsi = vec![[0.0; 2]; self.kalip.siralar.len()];
            let mut tepeler = vec![0.0_f64; if parca < EN_AZ_PARCA { 0 } else { parca }];
            for (yer, pencere) in self.arayici.pencereler(self.kalip, uzunluk, |_| true) {
                let yukseklik = pencere.yukseklik();
                hepsi[yer] = [yukseklik, pencere.duz_yukseklik()];
                if let Some(tepe) = tepeler.get_mut(pencere.bas * parca / toplam) {
                    *tepe = tepe.max(yukseklik);
                }
            }
            Yukseklikler { hepsi, tepeler }
        })
    }
}

/// Trafik pencerede tabandakinin en az kaç katı? Az kayıtta rastgele bir artış bir hatayı gizlemesin diye
/// sayının iki standart sapma altı alınır. Azalan trafik tabanı küçültmez.
fn trafik_kati(adet: usize, uzunluk: usize, once: usize, onceki: usize) -> f64 {
    let (adet, uzunluk) = (adet as f64, uzunluk as f64);
    let olagan = (once as f64 / onceki as f64).max(1.0 / uzunluk);
    ((adet - 2.0 * adet.sqrt()) / uzunluk / olagan).clamp(1.0, EN_COK_TRAFIK)
}

/// Bir pencere ve hemen önündeki taban.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pencere {
    bas: usize,
    uzunluk: usize,
    adet: usize,
    /// Tabandaki kayıtlar ve tabanın dilimleri.
    once: usize,
    onceki: usize,
    /// Trafik kaç katına çıktı?
    kat: f64,
}

impl Pencere {
    /// Öncesinde dilim başına kayıt.
    fn taban(&self) -> f64 {
        self.once as f64 / self.onceki as f64
    }

    fn yeterince_kat(&self) -> bool {
        self.adet as f64
            >= EN_AZ_KAT * self.kat * self.uzunluk as f64 * self.taban().max(EN_AZ_TABAN)
    }

    /// Hemen önündeki, kendisi kadar uzun aralığın da iki katı mı? Sabahın yoğunlaşması da saatler içinde
    /// katlanır, ama bu kadar birden değil.
    fn birden_yukseldi(&self, kalip: &Birikim) -> bool {
        let dilim = self.uzunluk.min(self.bas);
        let once = kalip.aradakiler(self.bas - dilim, self.bas);
        (self.adet * dilim) as f64 >= EN_AZ_KAT * (self.uzunluk * once) as f64
    }

    /// Kalıbın düzeyi değişmediyse bir kaydın tabana değil pencereye düşme ihtimali.
    fn pay(&self) -> f64 {
        let agirlik = self.kat * self.uzunluk as f64;
        agirlik / (agirlik + self.onceki as f64)
    }

    /// Pencerede bu kadar kayıt olma ihtimali `sinir`dan küçük mü? Sayılar Poisson'dan `dalga` kat çok
    /// oynuyorsa ona bölünür; yuvarlamalar farkı küçültür.
    fn tesaduf_degil(&self, dalga: f64, sinir: f64) -> bool {
        let adet = (self.adet as f64 / dalga * (1.0 + 1e-9)) as usize;
        let once = (self.once as f64 / dalga * (1.0 - 1e-9)).ceil() as usize;
        binomial_tail_is_below(adet + once, adet, self.pay(), sinir)
    }

    /// Kayıtları, öncesine göre beklenenden kaç standart sapma çok?
    fn puan(&self, dalga: f64) -> f64 {
        let toplam = (self.adet + self.once) as f64;
        let pay = self.pay();
        (self.adet as f64 - toplam * pay) / (dalga * toplam * pay * (1.0 - pay)).sqrt()
    }

    /// Trafiğe göre beklenen sayının ne kadar üstünde (`tepeler::yukseklik`).
    fn yukseklik(&self) -> f64 {
        yukseklik(self.adet, self.taban() * self.kat * self.uzunluk as f64)
    }

    /// Trafik hiç hesaba katılmadan.
    fn duz_yukseklik(&self) -> f64 {
        yukseklik(self.adet, self.taban() * self.uzunluk as f64)
    }

    /// Pencerenin gösterdiği artışın en olası başı ve sonu.
    ///
    /// Her dilim, düzeyin penceredeki gibi olmasını tabandaki gibi olmasına göre ne kadar olası kılıyorsa o
    /// kadar puan ekler (Poisson olabilirlik oranının logaritması; az kayıtlı dilim puanı düşürür). Artış,
    /// pencereye değen kesitlerden puanı en yüksek olanıdır: 100 dakikalık bir olay, onu bulan 128 dakikalık
    /// pencereden böyle ayrılır. Pencerenin dışında puan en yükseğinden `ln(toplam / ANLAMLILIK)` düşünce aramaktan
    /// vazgeçilir. Pencerenin düzeyi sürerken bir yerden başlayarak bu kadar düşmenin ihtimali en çok
    /// `ANLAMLILIK / toplam`dır (Ville eşitsizliği): süren bir artışın erken kesilmesi bütün logda
    /// `ANLAMLILIK`.
    fn kesit(&self, kalip: &Birikim, toplam: usize) -> Kesit {
        let duzey = self.adet as f64 / self.uzunluk as f64;
        let once = self.kat * self.taban().max(EN_AZ_TABAN);
        let (kaydin_puani, dilimin_kaybi) = ((duzey / once).ln(), duzey - once);
        let en_cok_dusus = (toplam as f64 / ANLAMLILIK).ln();
        let pencerenin_sonu = self.bas + self.uzunluk;
        let siralar = &kalip.siralar;
        let bastaki = siralar.partition_point(|&sira| sira < self.bas);
        // Pencerenin başından `sira`ya kadarki dilimlerin puanı; `sira`nın önünde kalıbın `yer` dolu dilimi var
        let puan = |yer: usize, sira: usize| {
            let kayit = kalip.toplamlar[yer] as f64 - kalip.toplamlar[bastaki] as f64;
            kaydin_puani * kayit - dilimin_kaybi * (sira as f64 - self.bas as f64)
        };

        // Puan yalnızca kaydı olan bir dilimde artar: boş dilimlerin yalnızca sonuncusuna bakılır
        let (mut son, mut en_yuksek) = (pencerenin_sonu, f64::NEG_INFINITY);
        let mut dustu = false;
        for (yer, &sira) in siralar.iter().enumerate().skip(bastaki) {
            let bitti = |sira, puan| sira > pencerenin_sonu && en_yuksek - puan > en_cok_dusus;
            let simdi = puan(yer + 1, sira + 1);
            if bitti(sira, puan(yer, sira)) || bitti(sira + 1, simdi) {
                dustu = true;
                break;
            }
            if simdi > en_yuksek {
                (son, en_yuksek) = (sira + 1, simdi);
            }
        }
        let bitmedi = !dustu && en_yuksek - puan(siralar.len(), toplam) < BITIS_PUANI;

        let (mut ilk, mut en_dusuk) = (self.bas, f64::INFINITY);
        let sondaki = siralar.partition_point(|&sira| sira < son.min(pencerenin_sonu));
        for yer in (0..sondaki).rev() {
            let sira = siralar[yer];
            let basladi = |sira, puan| sira < self.bas && puan - en_dusuk > en_cok_dusus;
            let simdi = puan(yer, sira);
            if sira < self.bas - self.onceki
                || basladi(sira + 1, puan(yer + 1, sira + 1))
                || basladi(sira, simdi)
            {
                break;
            }
            if simdi < en_dusuk {
                (ilk, en_dusuk) = (sira, simdi);
            }
        }
        Kesit { ilk, son, bitmedi }
    }
}

/// Bir artışın başı, sonu ve logun sonunda da sürüp sürmediği. İlk ve son diliminde kalıbın kaydı vardır.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Kesit {
    ilk: usize,
    son: usize,
    bitmedi: bool,
}

/// Bir uzunlukta kalıbın sayıları bağımsız kayıtlarınkinden kaç kat çok oynuyor?
///
/// Komşu iki öbeğin sayıları `a` ve `b` ise `(a − b)² / (a + b)`'nin beklenen değeri, kayıtlar bağımsız ve düzey
/// sabitken 1'dir (Allan oranı). Kalıbın düzeyi trafikle birlikte değişiyorsa beklenen pay yarım değil, öbeğin
/// trafikteki payıdır: ona göre düzeltilmişi de ölçülür, küçüğü alınır.
///
/// Çiftler öbeğin dörtte biri kadar kaydırılarak alınır ve en çok `PARCA` kümeye bölünür; kümelerin
/// ortalamalarının ortancası, birkaçına sığan bir olayla değişmez.
struct Dalga {
    /// Aynı kümeler, oranı küçük olandan başlayarak: düz ve trafik biliniyorsa düzeltilmiş oranla.
    kumeler: Vec<Vec<Kume>>,
    /// Çiftler örtüştüğü için ilkinden sonraki her çiftin eklediği serbestlik derecesi 1'den azdır.
    ek: f64,
    /// Bir kümenin ortalamasının ortancası, ortalaması 1 iken.
    ortanca: f64,
}

/// Art arda çiftler: `bas..son` dilimleri, çiftlerin sayısı ve oranlarının ortalaması.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Kume {
    bas: usize,
    son: usize,
    cift: usize,
    oran: f64,
    /// Bulunmuş bir artışın kenarına değiyor mu?
    olayda: bool,
}

/// Ölçülmüş bir dalga: sayılar Poisson'dan kaç kat çok oynuyor ve bu kaç serbestlik derecesiyle biliniyor?
#[derive(Debug, Clone, Copy)]
struct Olcu {
    kat: f64,
    serbestlik: f64,
}

impl Olcu {
    /// Bağımsız kayıtlarda tesadüfen bu kadar büyük çıkmaz mı?
    fn dalgali(&self) -> bool {
        self.kat > ki_kare_orani(self.serbestlik, DALGA_SAPMASI)
    }

    /// Az veriyle ölçüldüyse 1'e çekilmişi.
    fn cekilmis(&self) -> f64 {
        (self.serbestlik * self.kat + ON_BILGI) / (self.serbestlik + ON_BILGI)
    }
}

/// Ortalaması 1 olan ki-karenin (`χ²/serbestlik`), normal dağılımın `sapma` standart sapmasına karşılık gelen
/// değeri (Wilson ve Hilferty, 1931). Sıfırda ortancasıdır.
fn ki_kare_orani(serbestlik: f64, sapma: f64) -> f64 {
    let varyans = 2.0 / (9.0 * serbestlik);
    (1.0 - varyans + sapma * varyans.sqrt()).powi(3)
}

impl Kume {
    fn degiyor(&self, araliklar: &[Range<usize>]) -> bool {
        araliklar
            .iter()
            .any(|aralik| self.bas < aralik.end && self.son > aralik.start)
    }
}

impl Dalga {
    fn olc(
        kalip: &Birikim,
        trafik: Option<&Birikim>,
        toplam: usize,
        uzunluk: usize,
    ) -> Option<Dalga> {
        let adim = (uzunluk / 4).max(1);
        let ciftler = Dalga::ciftler(kalip, trafik, toplam, uzunluk, adim);
        let cift = ciftler.len();
        if cift < EN_AZ_CIFT {
            return None;
        }
        let kume = PARCA.min(cift / 2);
        let kumeler = (0..1 + usize::from(trafik.is_some()))
            .map(|tur| {
                let mut kumeler: Vec<Kume> = (0..kume)
                    .map(|no| &ciftler[no * cift / kume..(no + 1) * cift / kume])
                    .map(|ciftler| Kume {
                        bas: ciftler[0].0,
                        son: ciftler[ciftler.len() - 1].0 + 2 * uzunluk,
                        cift: ciftler.len(),
                        oran: ciftler.iter().map(|(_, oranlar)| oranlar[tur]).sum::<f64>()
                            / ciftler.len() as f64,
                        olayda: false,
                    })
                    .collect();
                kumeler.sort_unstable_by(|a, b| a.oran.total_cmp(&b.oran));
                kumeler
            })
            .collect();
        // Örtüşen farkların serbestlik derecesi (Allan varyansı, beyaz gürültü; NIST SP 1065, tablo 5)
        let ortusme = (uzunluk / adim) as f64;
        let ek = 6.0 * ortusme / (4.0 * ortusme * ortusme + 5.0);
        let serbestlik = 1.0 + ek * (cift as f64 / kume as f64 - 1.0);
        Some(Dalga {
            kumeler,
            ek,
            ortanca: ki_kare_orani(serbestlik, 0.0),
        })
    }

    /// Komşu iki öbekten en az birinde kayıt olan çiftler: başı, düz ve trafiğe göre düzeltilmiş oranı.
    fn ciftler(
        kalip: &Birikim,
        trafik: Option<&Birikim>,
        toplam: usize,
        uzunluk: usize,
        adim: usize,
    ) -> Vec<(usize, [f64; 2])> {
        let mut ciftler = Vec::new();
        let (mut kalipta, mut trafikte) = ([0; 3], [0; 3]);
        let mut bas = 0;
        while bas + 2 * uzunluk <= toplam {
            let sinirlar = [bas, bas + uzunluk, bas + 2 * uzunluk];
            let [k0, k1, k2] = kalip.oncekiler(sinirlar, &mut kalipta);
            if k0 == k2 {
                // İkisi de boş: kaydı olan ilk çifte atla
                let Some(dolu) = kalip.siralar.get(kalipta[2]) else {
                    break;
                };
                bas = (dolu + 1 - 2 * uzunluk).next_multiple_of(adim);
                continue;
            }
            let (a, b) = ((k1 - k0) as f64, (k2 - k1) as f64);
            let duz = (a - b).powi(2) / (a + b);
            let mut duzeltilmis = duz;
            if let Some(trafik) = trafik {
                let [t0, t1, t2] = trafik.oncekiler(sinirlar, &mut trafikte);
                let (p, q) = ((t1 - t0) as f64, (t2 - t1) as f64);
                if p > 0.0 && q > 0.0 {
                    duzeltilmis = (a * q - b * p).powi(2) / ((a + b) * p * q);
                }
            }
            ciftler.push((bas, [duz, duzeltilmis]));
            bas += adim;
        }
        ciftler
    }

    /// Bu kenarlara ve bulunmuş artışlara değmeyen kümelerden ölçülen dalga. Kalan küme azsa None.
    fn disinda(&self, kenarlar: &[Range<usize>]) -> Option<Olcu> {
        let (mut en_kucuk, mut cift) = (f64::INFINITY, 0);
        for kumeler in &self.kumeler {
            let mut kalan = [0.0; PARCA];
            let mut kume = 0;
            cift = 0;
            for disaridaki in kumeler {
                if !disaridaki.olayda && !disaridaki.degiyor(kenarlar) {
                    kalan[kume] = disaridaki.oran;
                    kume += 1;
                    cift += disaridaki.cift;
                }
            }
            if kume < EN_AZ_KUME {
                return None;
            }
            en_kucuk = en_kucuk.min((kalan[(kume - 1) / 2] + kalan[kume / 2]) / 2.0);
        }
        Some(Olcu {
            kat: en_kucuk / self.ortanca,
            // Ortancanın verimi ortalamanınkinin 2/π'si kadardır
            serbestlik: (1.0 + self.ek * (cift as f64 - 1.0)) / FRAC_PI_2,
        })
    }
}

/// Logun uzun sessizlikleri çıkarılmış zamanı.
#[derive(Debug)]
struct Eksen {
    /// Çıkarılan aralıklar, sırayla.
    sessizlikler: Vec<Sessizlik>,
    toplam: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sessizlik {
    /// Logdaki ilk dilimi.
    bas: usize,
    /// Kısalmış zamanda yeri: önündeki dilimlerin sayısı.
    yer: usize,
    /// Kendisiyle birlikte o ana kadar çıkarılan dilimler.
    cikan: usize,
}

impl Eksen {
    fn new(dolular: &[usize], toplam: usize) -> Eksen {
        // Dilimlerin bu oranı boşken art arda n boş dilimin ihtimali oranⁿ'dir
        let en_kisa = SESSIZLIK.ln() / (-(dolular.len() as f64) / toplam as f64).ln_1p();
        let mut sessizlikler: Vec<Sessizlik> = Vec::new();
        let mut cikan = 0;
        for cift in dolular.windows(2) {
            let bos = cift[1] - cift[0] - 1;
            if bos > 0 && bos as f64 >= en_kisa {
                let bas = cift[0] + 1;
                cikan += bos;
                sessizlikler.push(Sessizlik {
                    bas,
                    yer: bas - (cikan - bos),
                    cikan,
                });
            }
        }
        Eksen {
            sessizlikler,
            toplam: toplam - cikan,
        }
    }

    /// Logdaki sırası verilen dolu dilimin kısalmış zamandaki sırası.
    fn kisa(&self, sira: usize) -> usize {
        let onceki = self.sessizlikler.partition_point(|s| s.bas <= sira);
        sira - onceki
            .checked_sub(1)
            .map_or(0, |yer| self.sessizlikler[yer].cikan)
    }

    /// Logdaki herhangi bir dilimin yeri; çıkarılmış bir sessizliğin içindeyse ondan sonraki ilk dilimin.
    fn yeri(&self, sira: usize) -> usize {
        let onceki = self.sessizlikler.partition_point(|s| s.bas <= sira);
        match onceki.checked_sub(1).map(|yer| self.sessizlikler[yer]) {
            Some(sessizlik) => sira.saturating_sub(sessizlik.cikan).max(sessizlik.yer),
            None => sira,
        }
    }

    /// `kisa`nın tersi.
    fn asil(&self, sira: usize) -> usize {
        let onceki = self.sessizlikler.partition_point(|s| s.yer <= sira);
        sira + onceki
            .checked_sub(1)
            .map_or(0, |yer| self.sessizlikler[yer].cikan)
    }
}

/// Dolu dilimler (kısalmış zamanda) ve kayıtlarının birikimli toplamı.
#[derive(Debug)]
struct Birikim {
    siralar: Vec<usize>,
    /// Her dolu dilimden öncekilerin toplamı, sonunda da hepsininki.
    toplamlar: Vec<usize>,
}

impl Birikim {
    fn new(eksen: &Eksen, dilimler: &[Dilim]) -> Birikim {
        let mut toplam = 0;
        let mut toplamlar = Vec::with_capacity(dilimler.len() + 1);
        toplamlar.push(0);
        toplamlar.extend(dilimler.iter().map(|dilim| {
            toplam += dilim.adet;
            toplam
        }));
        Birikim {
            siralar: dilimler
                .iter()
                .map(|dilim| eksen.kisa(dilim.sira))
                .collect(),
            toplamlar,
        }
    }

    fn toplam(&self) -> usize {
        self.toplamlar[self.toplamlar.len() - 1]
    }

    /// `sinirlar`ın her birinden önceki kayıtlar. `yerler` önceki sorgunun bittiği yerlerdir; sınırlar
    /// sorgudan sorguya küçülmez. Atlanan dilim sayısının logaritması kadar iş yapar.
    fn oncekiler<const N: usize>(
        &self,
        sinirlar: [usize; N],
        yerler: &mut [usize; N],
    ) -> [usize; N] {
        let mut sonuc = [0; N];
        for ((sonuc, sinir), yer) in sonuc.iter_mut().zip(sinirlar).zip(yerler) {
            let kalan = &self.siralar[*yer..];
            let mut uzunluk = 1;
            while uzunluk <= kalan.len() && kalan[uzunluk - 1] < sinir {
                uzunluk *= 2;
            }
            // İlk yarısının sınırdan önce olduğu bilinir
            let bilinen = uzunluk / 2;
            *yer += bilinen
                + kalan[bilinen..(uzunluk - 1).min(kalan.len())]
                    .partition_point(|&sira| sira < sinir);
            *sonuc = self.toplamlar[*yer];
        }
        sonuc
    }

    /// `bas..son` dilimlerindeki kayıtlar.
    fn aradakiler(&self, bas: usize, son: usize) -> usize {
        let onceki = |sinir| self.toplamlar[self.siralar.partition_point(|&sira| sira < sinir)];
        onceki(son) - onceki(bas)
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Yinelenebilir rastgele sayılar: 0 ile 1 arasında (SplitMix64).
    struct Rastgele(u64);

    impl Rastgele {
        fn sayi(&mut self) -> f64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut karma = self.0;
            karma = (karma ^ (karma >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            karma = (karma ^ (karma >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((karma ^ (karma >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
        }

        /// Ortalaması `ortalama` olan bir Poisson sayısı (Knuth).
        fn poisson(&mut self, ortalama: f64) -> usize {
            let sinir = (-ortalama).exp();
            let (mut carpim, mut adet) = (self.sayi(), 0);
            while carpim > sinir {
                carpim *= self.sayi();
                adet += 1;
            }
            adet
        }
    }

    fn dolu_dilimler(adetler: impl IntoIterator<Item = usize>) -> Vec<Dilim> {
        adetler
            .into_iter()
            .enumerate()
            .filter(|&(_, adet)| adet > 0)
            .map(|(sira, adet)| Dilim { sira, adet })
            .collect()
    }

    /// Bir kalıbın ve trafiğin dilim dilim sayılarından süren artışlar.
    fn bul(dilim_dakika: u16, kalip: &[usize], trafik: &[usize]) -> Vec<Suren> {
        let dilimler = dolu_dilimler(kalip.iter().copied());
        let trafik_dilimleri = dolu_dilimler(trafik.iter().copied());
        let zemin = Zemin {
            dilim_dakika,
            toplam: kalip.len(),
            trafik: &trafik_dilimleri,
        };
        let dolular: Vec<usize> = (0..kalip.len())
            .filter(|&sira| kalip[sira] + trafik.get(sira).unwrap_or(&0) > 0)
            .collect();
        Arayici::new(&zemin, &dolular).ara(&dilimler)
    }

    /// Bir gün, dakika dakika: kalıbın ve trafiğin beklenen sayıları.
    fn gun(
        tohum: u64,
        kalip: impl Fn(usize) -> f64,
        trafik: impl Fn(usize) -> f64,
    ) -> (Vec<usize>, Vec<usize>) {
        let mut rastgele = Rastgele(tohum);
        (0..1_440)
            .map(|dakika| {
                (
                    rastgele.poisson(kalip(dakika)),
                    rastgele.poisson(trafik(dakika)),
                )
            })
            .unzip()
    }

    #[test]
    fn logun_cogunu_kaplayan_yukselme_bulunur() {
        // 08:20'den gün sonuna kadar üç katı: medyan artık yeni düzeydir, hiçbir dilim sıçramaz
        let mut suruyor = 0;
        for tohum in 0..20 {
            let (kalip, trafik) = gun(tohum, |i| if i < 500 { 0.5 } else { 1.5 }, |_| 40.0);
            let artislar = bul(1, &kalip, &trafik);
            let [artis] = artislar[..] else {
                panic!("{tohum}: {artislar:?}")
            };
            assert!((470..560).contains(&artis.ilk), "{tohum}: {artis:?}");
            assert!(artis.son > 1_400, "{tohum}: {artis:?}");
            suruyor += usize::from(artis.bitmedi);
            assert!((0.2..0.9).contains(&artis.olagan), "{tohum}: {artis:?}");
            assert!(artis.puan > ESIK, "{tohum}: {artis:?}");
        }
        // Son dakikaları tesadüfen seyrek olanda bitmiş sanılır: yirmide bir
        assert!(suruyor >= 17, "{suruyor}");
    }

    #[test]
    fn yavas_yukselme_ve_seyrek_uzun_olay_bulunur() {
        for tohum in 0..20 {
            // İki saatte dakikada 0,5'ten 5'e
            let yukselen = |i: usize| match i {
                0..600 => 0.5,
                600..720 => 0.5 + 4.5 * (i - 600) as f64 / 120.0,
                720..900 => 5.0,
                _ => 0.5,
            };
            let (kalip, trafik) = gun(tohum, yukselen, |_| 40.0);
            let artislar = bul(1, &kalip, &trafik);
            assert_eq!(artislar.len(), 1, "{tohum}: {artislar:?}");
            assert!((560..690).contains(&artislar[0].ilk), "{artislar:?}");
            assert!((890..915).contains(&artislar[0].son), "{artislar:?}");
            assert!((0.2..0.9).contains(&artislar[0].olagan), "{artislar:?}");
            assert!(!artislar[0].bitmedi, "{artislar:?}");
            // Üç saat boyunca iki dakikada bir kayıt: hiçbir dakika sıradan değil ama hiçbiri sıçramaz
            let seyrek = |i: usize| if (700..880).contains(&i) { 0.5 } else { 0.02 };
            let (kalip, trafik) = gun(100 + tohum, seyrek, |_| 40.0);
            let artislar = bul(1, &kalip, &trafik);
            assert_eq!(artislar.len(), 1, "{tohum}: {artislar:?}");
            assert!((690..760).contains(&artislar[0].ilk), "{artislar:?}");
            assert!((870..890).contains(&artislar[0].son), "{artislar:?}");
        }
    }

    #[test]
    fn kesit_dilim_dilim_arananla_aynidir() {
        let mut rastgele = Rastgele(23);
        let eksen = Eksen {
            sessizlikler: Vec::new(),
            toplam: 600,
        };
        let (mut bitmeyen, mut disari_tasan) = (0, 0);
        for _ in 0..400 {
            // Rastgele bir yerde rastgele uzunlukta bir artış
            let bas = 150 + rastgele.poisson(60.0);
            let son = bas + rastgele.poisson(80.0) * rastgele.poisson(2.0);
            let (once, sonra) = (rastgele.sayi(), 1.5 + 2.0 * rastgele.sayi());
            let adetler: Vec<usize> = (0..600)
                .map(|i| rastgele.poisson(if (bas..son).contains(&i) { sonra } else { once }))
                .collect();
            let kalip = Birikim::new(&eksen, &dolu_dilimler(adetler.iter().copied()));
            let sayi = |ilk: usize, son: usize| adetler[ilk..son].iter().sum::<usize>();
            let uzunluk = 32;
            let Some(bas) = (bas..600 - uzunluk).find(|&i| adetler[i] > 0) else {
                continue;
            };
            let pencere = Pencere {
                bas,
                uzunluk,
                adet: sayi(bas, bas + uzunluk),
                once: sayi(bas - 100, bas),
                onceki: 100,
                kat: 1.0,
            };
            if !pencere.yeterince_kat() {
                continue;
            }

            let duzey = pencere.adet as f64 / 32.0;
            let taban = pencere.taban().max(EN_AZ_TABAN);
            let puan = |ilk: usize, son: usize| {
                (duzey / taban).ln() * sayi(ilk, son) as f64 - (duzey - taban) * (son - ilk) as f64
            };
            let dusus = (600.0 / ANLAMLILIK).ln();
            let (mut son, mut en_yuksek) = (bas + 1, puan(bas, bas + 1));
            let mut bitmedi = true;
            for sinir in bas + 2..=600 {
                let simdi = puan(bas, sinir);
                if simdi > en_yuksek {
                    (son, en_yuksek) = (sinir, simdi);
                } else if sinir > bas + 32 && en_yuksek - simdi > dusus {
                    bitmedi = false;
                    break;
                }
            }
            bitmedi &= en_yuksek - puan(bas, 600) < BITIS_PUANI;
            // Sona doğru: en yüksek puan, başın solunda da aranır
            let ust = son.min(bas + 32);
            let (mut ilk, mut en_iyi) = (ust - 1, puan(ust - 1, ust));
            for sinir in (bas - 100..ust - 1).rev() {
                let simdi = puan(sinir, ust);
                if simdi > en_iyi {
                    (ilk, en_iyi) = (sinir, simdi);
                } else if sinir < bas && en_iyi - simdi > dusus {
                    break;
                }
            }
            assert_eq!(pencere.kesit(&kalip, 600), Kesit { ilk, son, bitmedi });
            bitmeyen += usize::from(bitmedi);
            disari_tasan += usize::from(ilk < bas && son > bas + 32);
        }
        assert!(
            bitmeyen > 10 && disari_tasan > 10,
            "{bitmeyen} {disari_tasan}"
        );
    }

    #[test]
    fn ayni_gunde_birkac_olay_birbirini_gizlemez() {
        // 05:00, 11:40 ve 18:20'de yüzer dakika beş katı
        let olaylar = [300..400, 700..800, 1_100..1_200];
        let olayda = |i: usize| olaylar.iter().any(|olay| olay.contains(&i));
        let mut bulunan = 0;
        for tohum in 0..20 {
            let (kalip, trafik) = gun(tohum, |i| if olayda(i) { 2.5 } else { 0.5 }, |_| 40.0);
            let artislar = bul(1, &kalip, &trafik);
            for artis in &artislar {
                // Pencereler 4, 8 … 128 dakikadır, artışın kendisi 100
                let kendisi = |olay: &Range<usize>| {
                    artis.ilk.abs_diff(olay.start) <= 25 && artis.son.abs_diff(olay.end) <= 25
                };
                assert!(olaylar.iter().any(kendisi), "{artislar:?}");
            }
            bulunan += artislar.len();
        }
        assert!((57..=60).contains(&bulunan), "{bulunan}");
    }

    #[test]
    fn basamak_basamak_yukselenin_olagani_ilk_basamagin_oncesidir() {
        for tohum in 0..10 {
            let basamak = |i: usize| match i {
                500..800 => 1.5,
                800..1_000 => 6.0,
                _ => 0.3,
            };
            let (kalip, trafik) = gun(tohum, basamak, |_| 40.0);
            let artislar = bul(1, &kalip, &trafik);
            assert_eq!(artislar.len(), 1, "{tohum}: {artislar:?}");
            assert!((480..530).contains(&artislar[0].ilk), "{artislar:?}");
            assert!((990..1_030).contains(&artislar[0].son), "{artislar:?}");
            // En belirgin pencere ikinci basamaktadır, onun öncesi 1,5'tir
            assert!((0.15..0.5).contains(&artislar[0].olagan), "{artislar:?}");
        }
    }

    #[test]
    fn duzeyi_degismeyende_yanlis_bulma_yuzde_birin_altinda() {
        // Bağımsız kayıtlar: kalıp başına bütün günde en çok %1; 600 günde 6 beklenir, 14'ü geçme
        // ihtimali binde birdir
        let mut bulunan = 0;
        for tohum in 0..600 {
            let siklik = [0.1, 1.0, 6.0][tohum as usize % 3];
            let (kalip, trafik) = gun(1_000 + tohum, |_| siklik, |_| 40.0);
            bulunan += usize::from(!bul(1, &kalip, &trafik).is_empty());
        }
        assert!(bulunan <= 14, "{bulunan}");
    }

    #[test]
    fn trafikle_artan_kalip_olay_degildir() {
        for tohum in 0..20 {
            let kat = |i: usize| if i < 700 { 1.0 } else { 6.0 };
            let (kalip, trafik) = gun(tohum, kat, |i| 40.0 * kat(i));
            assert_eq!(bul(1, &kalip, &trafik), [], "{tohum}");
            // Aynı kalıp, trafik artmadan
            let (kalip, trafik) = gun(tohum, kat, |_| 40.0);
            assert_eq!(bul(1, &kalip, &trafik).len(), 1, "{tohum}");
        }
    }

    #[test]
    fn gece_kapanan_uygulamanin_sabahi_olay_degildir() {
        // Dört gün, yalnızca 08:00–19:00; düzey hep aynı
        for tohum in 0..10 {
            let mut rastgele = Rastgele(tohum);
            let acik = |i: usize| (480..1_140).contains(&(i % 1_440));
            let kalip: Vec<usize> = (480..5_400)
                .map(|i| if acik(i) { rastgele.poisson(1.0) } else { 0 })
                .collect();
            let trafik: Vec<usize> = (480..5_400)
                .map(|i| if acik(i) { rastgele.poisson(30.0) } else { 0 })
                .collect();
            assert_eq!(bul(1, &kalip, &trafik), [], "{tohum}");
        }
    }

    #[test]
    fn kumeler_halinde_gelen_kayitlar_olay_degildir() {
        // Saat başı 20 kayıtlık bir iş: kümeler kalıbın olağanıdır
        let saatlik: Vec<usize> = (0..1_440)
            .map(|dakika| if dakika % 60 < 2 { 10 } else { 0 })
            .collect();
        assert_eq!(bul(1, &saatlik, &[40; 1_440]), []);
        // Arasındaki üç saatlik gerçek bir artış yine bulunur
        let mut olayli = saatlik;
        for (dakika, adet) in olayli.iter_mut().enumerate() {
            if (610..790).contains(&dakika) {
                *adet += 9;
            }
        }
        let artislar = bul(1, &olayli, &[40; 1_440]);
        assert_eq!(artislar.len(), 1, "{artislar:?}");
        assert!(artislar[0].ilk >= 600 && artislar[0].son <= 800);
    }

    #[test]
    fn az_kayit_ve_kisa_log_aranmaz() {
        // Dokuz kayıt süren bir artış değildir, on kayıt olabilir
        let kume = |adet: usize| -> Vec<usize> {
            (0..1_440)
                .map(|dakika| usize::from((700..700 + adet).contains(&dakika)))
                .collect()
        };
        assert_eq!(bul(1, &kume(9), &[40; 1_440]), []);
        assert_eq!(bul(1, &kume(10), &[40; 1_440]).len(), 1);
        // En kısa pencerenin sekiz katından kısa log
        let mut kisa = [0; 31];
        kisa[20..25].fill(50);
        assert_eq!(bul(1, &kisa, &[40; 31]), []);
        // Saatlik dilimde en kısa pencere bile dört saattir
        let mut saatlik = [1; 240];
        saatlik[100..130].fill(30);
        assert_eq!(bul(60, &saatlik, &[900; 240]), []);
    }

    #[test]
    fn sessizlikler_zamandan_cikar_ve_geri_gelir() {
        // 0–9 dolu, 10–109 boş, 110–119 dolu, 120–121 boş, 122–129 dolu
        let dolular: Vec<usize> = (0..10).chain(110..120).chain(122..130).collect();
        let eksen = Eksen::new(&dolular, 130);
        assert_eq!(
            eksen.sessizlikler,
            [Sessizlik {
                bas: 10,
                yer: 10,
                cikan: 100
            }]
        );
        assert_eq!(eksen.toplam, 30);
        assert_eq!(eksen.kisa(9), 9);
        assert_eq!(eksen.kisa(110), 10);
        assert_eq!(eksen.kisa(129), 29);
        for sira in dolular {
            assert_eq!(eksen.asil(eksen.kisa(sira)), sira);
            assert_eq!(eksen.yeri(sira), eksen.kisa(sira));
        }
        // Sessizliğin içi, ondan sonraki ilk dilimdir
        assert_eq!([10, 50, 109].map(|sira| eksen.yeri(sira)), [10; 3]);
        // Her dilimi dolu bir logda ve tek dilimlikte çıkarılacak bir şey yoktur
        assert_eq!(Eksen::new(&[0, 1, 2], 3).toplam, 3);
        assert_eq!(Eksen::new(&[0], 1).toplam, 1);
    }

    #[test]
    fn birikimli_sayilar_tek_tek_toplananla_aynidir() {
        let mut rastgele = Rastgele(5);
        let adetler: Vec<usize> = (0..2_000)
            .map(|_| rastgele.poisson(0.3) * rastgele.poisson(2.0))
            .collect();
        let eksen = Eksen {
            sessizlikler: Vec::new(),
            toplam: adetler.len(),
        };
        let birikim = Birikim::new(&eksen, &dolu_dilimler(adetler.iter().copied()));
        let mut yerler = [0; 2];
        let mut sinir = 0;
        while sinir + 40 < adetler.len() {
            let beklenen = [sinir, sinir + 40].map(|son| adetler[..son].iter().sum::<usize>());
            assert_eq!(
                birikim.oncekiler([sinir, sinir + 40], &mut yerler),
                beklenen
            );
            assert_eq!(
                birikim.aradakiler(sinir, sinir + 40),
                beklenen[1] - beklenen[0]
            );
            sinir += rastgele.poisson(20.0);
        }
        assert_eq!(birikim.toplam(), adetler.iter().sum::<usize>());
    }

    #[test]
    fn dalga_bagimsiz_kayitlarda_bir_kumelerde_buyuktur() {
        let mut rastgele = Rastgele(11);
        let eksen = Eksen {
            sessizlikler: Vec::new(),
            toplam: 1_440,
        };
        let olc = |kalip: &Birikim, trafik: Option<&Birikim>, uzunluk| {
            let dalga = Dalga::olc(kalip, trafik, 1_440, uzunluk).unwrap();
            dalga.disinda(&[]).unwrap()
        };
        let (mut toplam, mut dalgali) = ([0.0; 4], 0);
        for _ in 0..60 {
            let bagimsiz = dolu_dilimler((0..1_440).map(|_| rastgele.poisson(0.4)));
            let birikim = Birikim::new(&eksen, &bagimsiz);
            for (toplam, uzunluk) in toplam.iter_mut().zip([1, 4, 16, 64]) {
                let olcu = olc(&birikim, None, uzunluk);
                *toplam += olcu.kat / 60.0;
                dalgali += usize::from(olcu.dalgali());
            }
            // Aynı kayıtlar beşer beşer gelince beş kat
            let kumeler = dolu_dilimler((0..1_440).map(|_| 5 * rastgele.poisson(0.08)));
            let birikim = Birikim::new(&eksen, &kumeler);
            for uzunluk in [4, 8] {
                let olcu = olc(&birikim, None, uzunluk);
                assert!((2.5..9.0).contains(&olcu.kat), "{olcu:?}");
                assert!((2.0..olcu.kat).contains(&olcu.cekilmis()), "{olcu:?}");
                assert!(olcu.dalgali(), "{olcu:?}");
            }
        }
        for ortalama in toplam {
            assert!((0.9..1.2).contains(&ortalama), "{toplam:?}");
        }
        // Bağımsız kayıtlar seyrek olarak dalgalı görünür; o zaman yalnızca koşul ağırlaşır
        assert!(dalgali <= 4, "{dalgali}");

        // Trafikle birlikte inip çıkan bir kalıbın kendi dalgası yoktur
        let trafik: Vec<usize> = (0..1_440)
            .map(|i| rastgele.poisson(if i / 60 % 2 == 0 { 10.0 } else { 60.0 }))
            .collect();
        let kalip: Vec<usize> = trafik
            .iter()
            .map(|&adet| rastgele.poisson(adet as f64 / 20.0))
            .collect();
        let [kalip, trafik] =
            [kalip, trafik].map(|adetler| Birikim::new(&eksen, &dolu_dilimler(adetler)));
        assert!(olc(&kalip, None, 32).kat > 3.0);
        assert!(olc(&kalip, Some(&trafik), 32).kat < 1.6);

        // Birkaç çiftten dalga ölçülmez
        let az = dolu_dilimler([0, 3, 0, 0, 0, 0, 0, 2]);
        assert!(Dalga::olc(&Birikim::new(&eksen, &az), None, 8, 1).is_none());
    }

    #[test]
    fn seyrek_kalipta_bos_ciftler_atlanir() {
        let mut rastgele = Rastgele(17);
        let eksen = Eksen {
            sessizlikler: Vec::new(),
            toplam: 3_000,
        };
        for siklik in [0.001, 0.01, 0.2] {
            let adetler: Vec<usize> = (0..3_000).map(|_| rastgele.poisson(siklik)).collect();
            let birikim = Birikim::new(&eksen, &dolu_dilimler(adetler.iter().copied()));
            for uzunluk in [1, 4, 8, 32, 128] {
                let adim = (uzunluk / 4).max(1);
                let beklenen: Vec<(usize, f64)> = (0..=3_000 - 2 * uzunluk)
                    .step_by(adim)
                    .filter_map(|bas| {
                        let [a, b] = [bas, bas + uzunluk]
                            .map(|bas| adetler[bas..bas + uzunluk].iter().sum::<usize>() as f64);
                        (a + b > 0.0).then(|| (bas, (a - b).powi(2) / (a + b)))
                    })
                    .collect();
                let ciftler: Vec<(usize, f64)> =
                    Dalga::ciftler(&birikim, None, 3_000, uzunluk, adim)
                        .into_iter()
                        .map(|(bas, [duz, _])| (bas, duz))
                        .collect();
                assert_eq!(ciftler, beklenen, "{siklik} {uzunluk}");
            }
        }
    }

    /// Dört haftaya kadar günler: her dakikanın beklenen sayısı, trafiğin günlük dalgasıyla.
    fn gunler(
        tohum: u64,
        gun: usize,
        kalip: impl Fn(usize, usize) -> f64,
        trafik: f64,
    ) -> (Vec<usize>, Vec<usize>) {
        let mut rastgele = Rastgele(tohum);
        (0..gun * 1_440)
            .map(|i| {
                let aci = (i % 1_440) as f64 / 1_440.0 * std::f64::consts::TAU;
                let gunluk = 1.0 - 0.7 * aci.cos();
                (
                    rastgele.poisson(gunluk * kalip(i / 1_440, i % 1_440)),
                    rastgele.poisson(gunluk * trafik),
                )
            })
            .unzip()
    }

    #[test]
    fn gunluk_trafik_dalgasi_olayi_gizlemez() {
        let mut bulunan = 0;
        for tohum in 0..12 {
            // Beşinci gün 13:20'den 16:20'ye üç katı
            let olay = |gun: usize, dakika: usize| gun == 4 && (800..980).contains(&dakika);
            let kalip = |gun, dakika| if olay(gun, dakika) { 1.5 } else { 0.5 };
            let (kalip, trafik) = gunler(tohum, 7, kalip, 20.0);
            let artislar = bul(5, &beser(&kalip), &beser(&trafik));
            let olayin = |artis: &&Suren| {
                artis.ilk < (4 * 1_440 + 980) / 5 && artis.son > (4 * 1_440 + 800) / 5
            };
            assert_eq!(artislar.iter().filter(|artis| !olayin(artis)).count(), 0);
            bulunan += usize::from(artislar.iter().any(|artis| olayin(&artis)));
        }
        assert!(bulunan >= 11, "{bulunan}");
    }

    /// Dakikalık sayılardan beş dakikalık dilimler.
    fn beser(adetler: &[usize]) -> Vec<usize> {
        adetler.chunks(5).map(|dilim| dilim.iter().sum()).collect()
    }

    #[test]
    fn her_gun_yinelenen_is_olay_degildir() {
        // Gece 02:00–04:00 arası altı kat
        let gece = |dakika: usize| (120..240).contains(&dakika);
        for tohum in 0..6 {
            let kalip = |_, dakika| if gece(dakika) { 6.0 } else { 1.0 };
            let (kalip, trafik) = gunler(tohum, 5, kalip, 20.0);
            assert_eq!(bul(5, &beser(&kalip), &beser(&trafik)), [], "{tohum}");
            // Dördüncü gece başlayan yeni bir iş yalnızca ilk gecelerinde yazılır, düzene girince değil
            let kalip = |gun, dakika| if gun >= 3 && gece(dakika) { 6.0 } else { 1.0 };
            let (kalip, trafik) = gunler(tohum, 7, kalip, 20.0);
            let artislar = bul(5, &beser(&kalip), &beser(&trafik));
            let geceler: Vec<usize> = artislar.iter().map(|artis| artis.ilk / 288).collect();
            assert!(
                matches!(geceler[..], [3] | [3, 4] | [3, 4, 5]),
                "{tohum}: {artislar:?}"
            );
        }
    }

    #[test]
    fn trafik_bilinmiyorsa_sabahin_yogunlasmasi_olay_degildir() {
        let (mut sabah, mut olay) = (0, 0);
        for tohum in 0..40 {
            // 06:00'dan 12:00'ye beş katına çıkar
            let gunluk = |i: usize| {
                3.0 + 12.0 * (((i as f64 - 360.0) / 1_440.0 * std::f64::consts::TAU).sin()).max(0.0)
            };
            let (kalip, _) = gun(tohum, gunluk, |_| 0.0);
            sabah += bul(1, &kalip, &[]).len();
            // Birden üç katına çıkması ise olaydır
            let (kalip, _) = gun(tohum, |i| if i < 900 { 1.0 } else { 3.0 }, |_| 0.0);
            olay += bul(1, &kalip, &[]).len();
        }
        assert!(sabah <= 3 && (38..=40).contains(&olay), "{sabah} {olay}");
    }
}
