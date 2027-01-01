//! Düzenli tekrarlayan hatalar: zamanlanmış bir işin hatası her saatin yedinci dakikasında, her gece
//! 03:02'de ya da beş dakikada bir gelir. Böyle bir satırın nedeni kullanıcıların yaptıklarında değil,
//! o saatte çalışan iştedir.
//!
//! Bir iş bir çalışmada bir kayıt da yazabilir, iki bin kayıt da. Bu yüzden kayıtlara değil
//! *çalışmalara* bakılır: aralarındaki boşluk belli bir süreyi geçmeyen kayıtlar tek bir çalışmadır.
//! Bir çalışmanın başladığı an, sınanan döneme göre bir *evredir*: 03:02'de başlayan bir çalışmanın bir
//! günlük dönemdeki evresi 03:02'dir. Çalışmalar gelişigüzel başlıyorsa evreleri dönemin her yerine
//! dağılır; düzenli bir işinkiler dar bir pencerede toplanır.
//!
//! **Sınama.** Her dönem (cron'un kurabildikleri: `DONEMLER`), iki boşluk ve her pencere genişliği için en
//! çok çalışmanın başladığı pencere bulunur. `R` çalışmanın `k`'sı `w` genişliğindeki bir penceredeyse,
//! bunun tesadüf olma olasılığı en çok
//!
//! ```text
//! R · exp(−(R−1) · KL((k−1)/(R−1) ‖ p)),   p = D · w / dönem
//! ```
//!
//! olur (Chernoff sınırı; pencere çalışmalardan birinin evresiyle başlar, ötekilerin her biri ona en çok
//! `p` olasılıkla düşer). Bu, sınamaların ve satırların sayısıyla çarpılır; `YANLIS_ALARM`'dan küçükse
//! satır düzenlidir. İspatı ve ölçümü: `docs/ALGORITMA-MATEMATIK-RAPORU.md`.
//!
//! Gelişigüzel hatalar da günün her saatine eşit dağılmaz. İki düzeltme bunun içindir:
//!
//! - **Trafik.** Hatalar logun yoğun saatlerinde çoktur. Logun öteki kayıtları pencerenin saatlerinde
//!   ortalamanın kaç katıysa `D` onun bir buçuk katıdır; en az `YOGUNLUK` ya da `GUNLUK_YOGUNLUK`.
//! - **Açılış.** Yalnızca mesai saatlerinde çalışan bir sitede sık görülen bir hatanın her günkü ilk kaydı
//!   09:00'dan hemen sonradır. Bu, 09:00'da çalışan bir iş değildir. Bir işin kayıtları kısa sürede biter;
//!   çalışmaları dönemin onda birinden uzun süren bir satırda `p`, satırın kendi hızıyla ilk kaydın pencereye
//!   düşme olasılığından küçük alınmaz (`Aranan::ilk_kayit_olasiligi`).
//!
//! Saate bağlı olmayan işler (bitince 90 saniye bekleyip yeniden çalışan bir döngü) her turda biraz kayar,
//! evreleri dağılır. Onlar için art arda gelen çalışmaların arası sınanır (`Aranan::aralik`).

use crate::ani_artis::EN_DUSUK_SEVIYE;
use crate::columns::Summary;
use crate::datetime::format_duration_full;
use crate::depo::Depo;
use crate::lang::{self, Lang};
use crate::rapor::KalipAnalizi;

const DAKIKA: u32 = 60;
const SAAT: u32 = 3_600;
const GUN: u32 = 86_400;
const HAFTA: u32 = 7 * GUN;
const HAFTANIN_SAATI: usize = 168;

/// Sınanan dönemler: cron'un ve Laravel'in zamanlayıcısının her saat ya da her gün aynı anlara kurabildikleri.
const DONEMLER: [u32; 20] = [
    DAKIKA,
    2 * DAKIKA,
    3 * DAKIKA,
    4 * DAKIKA,
    5 * DAKIKA,
    6 * DAKIKA,
    10 * DAKIKA,
    12 * DAKIKA,
    15 * DAKIKA,
    20 * DAKIKA,
    30 * DAKIKA,
    SAAT,
    2 * SAAT,
    3 * SAAT,
    4 * SAAT,
    6 * SAAT,
    8 * SAAT,
    12 * SAAT,
    GUN,
    HAFTA,
];
/// Bir dönemin boşlukları: dönemin yirmide biri ve dörtte biri.
const BOSLUKLAR: [u32; 2] = [20, 4];
/// Pencerelerin genişliği, saniye. Dönemin dörtte birinden geniş olan sınanmaz.
const GENISLIKLER: [u32; 11] = [3, 10, 30, 60, 120, 300, 900, 1_800, 3_600, 7_200, 14_400];
/// Sabit aralık aranırken çalışmaları ayıran boşluklar, saniye, ve aralığın oynayabileceği pay.
const ARALIK_BOSLUKLARI: [u32; 4] = [2, 10, 60, 600];
const ARALIK_PAYLARI: [f64; 2] = [0.02, 0.1];
/// Sabit bir aralık en çok bu kadar uzundur, art arda en az bu kadar kez görülür.
const EN_UZUN_ARALIK: u32 = 3 * SAAT;
const EN_AZ_SIRA: usize = 8;

/// Düzensiz satırlardan oluşan bir logda tek bir satırın bile düzenli denmesinin en büyük olasılığı.
const YANLIS_ALARM: f64 = 0.01;
/// Bir düzen en az bu kadar turda görülür.
const EN_AZ_TUR: usize = 3;
/// Çalışmaların en az yarısı düzene uyar; ilk ve son görüldüğü turun arasındaki turların en az dörtte
/// birinde görülür.
const EN_AZ_PAY: f64 = 0.5;
const EN_AZ_KAPSAMA: f64 = 0.25;
/// Trafik bilinmezken evrelerin bir yerde en çok kaç kat sık olabileceği; altı saat ve üstü dönemlerde
/// günün saatleri farklı olduğu için daha büyüktür.
const YOGUNLUK: f64 = 1.5;
const GUNLUK_YOGUNLUK: f64 = 3.0;

/// Trafik dakika dakika tutulur; iki yıldan uzun bir logda daha uzun dilimlerle, en çok bu kadar.
const EN_COK_DILIM: u32 = 1 << 20;
/// Bellekte aynı anda en çok bu kadar olay durur; her dilimde bir olaya yeter.
const EN_COK_OLAY: usize = 2 * EN_COK_DILIM as usize;

/// Bir satırın tekrar etme düzeni.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duzen {
    /// Saate bağlı: `donem` saniyede bir, dönemin başından `faz` saniye sonra. En geç başlayan çalışma
    /// bundan `yayilma` saniye sonradır. Dönemler 1970-01-01 00:00'dan sayılır.
    Takvim { donem: u32, faz: u32, yayilma: u32 },
    /// Bir öncekinden yaklaşık bu kadar saniye sonra.
    Aralik { saniye: u32 },
}

/// Düzenli tekrarlayan bir satır.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuzenliHata {
    /// Satırın `KalipAnalizi::satirlar` içindeki sırası.
    pub satir: usize,
    pub duzen: Duzen,
    /// Kaç turda görüldü ve ilk görüldüğü turdan sonuncusuna kaç tur var. Sabit aralıkta: çalışmaların
    /// aralarından kaçı bu uzunlukta ve hepsi kaç tane.
    pub gorulen: usize,
    pub tur: usize,
    /// Satırın WARNING ve üstündeki kayıtları ve bunlardan düzenli çalışmalarda olanlar.
    pub kayit: usize,
    pub duzenli_kayit: usize,
}

/// Logun düzenli tekrarlayan satırları.
#[derive(Debug, Default)]
pub struct Duzenliler {
    /// Rapordaki sırayla.
    pub hatalar: Vec<DuzenliHata>,
    /// Logun süresinin yettiği en uzun dönem, saniye. Hiçbirine yetmiyorsa ya da kayıt yoksa None.
    pub en_uzun: Option<u32>,
}

/// Bir satırın birbirine yakın kayıtları. Zamanlar logun ilk dakikasının başından bu yana saniyedir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Olay {
    ilk: u32,
    son: u32,
    adet: u32,
}

impl Olay {
    /// En çok `bosluk` saniye sonra başlayan bir olayı içine alır; daha uzaktaysa false.
    fn kat(&mut self, sonraki: &Olay, bosluk: u32) -> bool {
        let yakin = (self.ilk..=self.son.saturating_add(bosluk)).contains(&sonraki.ilk);
        if yakin {
            self.son = self.son.max(sonraki.son);
            self.adet = self.adet.saturating_add(sonraki.adet);
        }
        yakin
    }
}

/// Bir satırın olayları. Aynı dilimdeki (`Trafik::dilim`), aralarında en çok `bosluk` saniye olan kayıtlar
/// tek bir olaydır: sınanan en kısa boşluk da bu kadardır, çalışmalar değişmez.
#[derive(Debug)]
struct Olaylar {
    liste: Vec<Olay>,
    bosluk: u32,
    dilim: u32,
    /// Bundan çok olay birikirse kısa boşluklar kapanır; en az iki katı dilim sayısının.
    sinir: usize,
}

impl Olaylar {
    fn new(sayi: usize, dilim: u32, sinir: usize) -> Olaylar {
        Olaylar {
            liste: Vec::with_capacity(sayi.min(sinir) + 1),
            bosluk: ARALIK_BOSLUKLARI[0],
            dilim,
            sinir,
        }
    }

    fn ekle(&mut self, olay: Olay) {
        if let Some(son) = self.liste.last_mut()
            && son.ilk / self.dilim == olay.ilk / self.dilim
            && son.kat(&olay, self.bosluk)
        {
            return;
        }
        self.liste.push(olay);
        if self.liste.len() > self.sinir {
            // Yıllarca birkaç saniyede bir gelen bir satır: kısa boşlukları sınanmaz
            self.duzenle();
            while self.liste.len() > self.sinir / 2 {
                self.bosluk *= 2;
                self.duzenle();
            }
        }
    }

    /// Olayları zaman sırasına koyar: birkaç sürecin ya da dosyanın kayıtları sırasız gelebilir.
    fn duzenle(&mut self) {
        self.liste.sort_unstable();
        let (bosluk, dilim) = (self.bosluk, self.dilim);
        self.liste.dedup_by(|sonraki, onceki| {
            onceki.ilk / dilim == sonraki.ilk / dilim && onceki.kat(sonraki, bosluk)
        });
    }
}

/// Bütün logun kayıtları.
#[derive(Debug)]
struct Trafik {
    /// Logun ilk dakikasının başı, 1970'ten bu yana saniye; oradan logun sonuna kadar kaç saniye olduğu.
    baslangic: i64,
    sure: u32,
    /// Bir dilimin uzunluğu ve her dilimden önceki kayıtların sayısı.
    dilim: u32,
    onceki: Vec<u64>,
    /// Haftanın saatlerine göre; ilki 1970'in ilk saatininki (perşembe).
    saatler: [u64; HAFTANIN_SAATI],
}

impl Trafik {
    fn new(baslangic: i64, sure: u32) -> Trafik {
        let dilim = DAKIKA * (sure / DAKIKA / EN_COK_DILIM + 1);
        Trafik {
            baslangic,
            sure,
            dilim,
            onceki: vec![0; (sure / dilim) as usize + 2],
            saatler: [0; HAFTANIN_SAATI],
        }
    }

    /// Kayıtları ekler; bitince `topla` çağrılır.
    fn ekle(&mut self, an: u32, adet: usize) {
        self.onceki[(an / self.dilim) as usize + 1] += adet as u64;
        self.saatler[self.haftanin_saati(an)] += adet as u64;
    }

    fn topla(&mut self) {
        let mut toplam = 0;
        for sayi in &mut self.onceki {
            toplam += *sayi;
            *sayi = toplam;
        }
    }

    fn haftanin_saati(&self, an: u32) -> usize {
        let saat = (self.baslangic + i64::from(an)).div_euclid(i64::from(SAAT));
        saat.rem_euclid(HAFTANIN_SAATI as i64) as usize
    }

    /// Logun başının bir dönemdeki evresi.
    fn baslangicin_evresi(&self, donem: u32) -> u32 {
        self.baslangic.rem_euclid(i64::from(donem)) as u32
    }
}

/// Bir düzenin tesadüf olma olasılığının logaritması ve ne kadar uyduğu.
#[derive(Debug, Clone, Copy)]
struct Bulgu {
    ln: f64,
    /// Düzene uyan çalışmaların payı ile görüldüğü turların payının çarpımı.
    uyum: f64,
    /// Düzenin ilk görüldüğü tur (`turu`).
    ilk_tur: i64,
    hata: DuzenliHata,
}

/// Bir anın kaçıncı turda olduğu; ilk turun penceresi `evre` saniyede açılır.
fn turu(an: u32, donem: u32, evre: i64) -> i64 {
    (i64::from(an) - evre).div_euclid(i64::from(donem))
}

/// ln P(Bin(n, p) ≥ k) için bir üst sınır (Chernoff): −n · KL(k/n ‖ p).
fn ln_kuyruk(n: usize, k: usize, p: f64) -> f64 {
    let q = k as f64 / n.max(1) as f64;
    if n == 0 || q <= p {
        return 0.0;
    }
    let kalan = if k < n {
        (1.0 - q) * ((1.0 - q) / (1.0 - p)).ln()
    } else {
        0.0
    };
    -(n as f64) * (q * (q / p).ln() + kalan)
}

/// Bir satır için yapılan sınamaların sayısı: her birinin yanılma payı eşittir.
fn sinama_sayisi() -> usize {
    let takvim: usize = (DONEMLER.iter())
        .map(|&donem| genislikler(donem).count() * BOSLUKLAR.len())
        .sum();
    takvim + ARALIK_BOSLUKLARI.len() * ARALIK_PAYLARI.len()
}

fn genislikler(donem: u32) -> impl Iterator<Item = u32> {
    GENISLIKLER
        .into_iter()
        .take_while(move |&genislik| genislik <= donem / 4)
}

/// Olaylardan ya da daha küçük bir boşluğun çalışmalarından bu boşluğun çalışmaları.
fn birlestir(calismalar: &mut Vec<Olay>, bosluk: u32) {
    calismalar.dedup_by(|sonraki, onceki| onceki.kat(sonraki, bosluk));
}

/// Düzeni aranan bir satır.
struct Aranan<'a> {
    satir: usize,
    /// Zaman sırasıyla.
    olaylar: &'a [Olay],
    /// Olaylarda bundan kısa boşluklar kapanmış.
    en_az_bosluk: u32,
    /// Her olaydan önceki kayıtların sayısı; sonunda hepsi.
    onceki: Vec<u64>,
    /// Logun öteki kayıtları, haftanın saatlerine göre.
    saatler: [u64; HAFTANIN_SAATI],
    trafik: &'a Trafik,
    /// Bir bulgunun geçmesi gereken eşik: ln(yanılma payı / (sınama sayısı · satır sayısı)).
    esik: f64,
}

impl<'a> Aranan<'a> {
    fn new(
        satir: usize,
        Olaylar {
            liste: olaylar,
            bosluk: en_az_bosluk,
            ..
        }: &'a Olaylar,
        trafik: &'a Trafik,
        satir_sayisi: usize,
    ) -> Self {
        let mut onceki = Vec::with_capacity(olaylar.len() + 1);
        let mut toplam = 0;
        let mut saatler = trafik.saatler;
        for olay in olaylar {
            onceki.push(toplam);
            toplam += u64::from(olay.adet);
            let saat = &mut saatler[trafik.haftanin_saati(olay.ilk)];
            *saat = saat.saturating_sub(u64::from(olay.adet));
        }
        onceki.push(toplam);
        Aranan {
            satir,
            olaylar,
            en_az_bosluk: *en_az_bosluk,
            onceki,
            saatler,
            trafik,
            esik: YANLIS_ALARM.ln() - ((sinama_sayisi() * satir_sayisi.max(1)) as f64).ln(),
        }
    }

    fn ara(&self) -> Option<DuzenliHata> {
        if self.olaylar.len() < EN_AZ_TUR {
            return None;
        }
        self.takvim().or_else(|| self.aralik())
    }

    /// Satırın bu andan önceki kayıtlarının sayısı; dilimlerin başında kesin, bir olayın içinde kayıtlar
    /// düzgün dağılmış sayılır.
    fn kendi_onceki(&self, an: i64) -> f64 {
        let sira = (self.olaylar).partition_point(|olay| i64::from(olay.ilk) < an);
        let Some(son) = sira.checked_sub(1) else {
            return 0.0;
        };
        let olay = &self.olaylar[son];
        let gecen = (an - i64::from(olay.ilk)) as f64 / f64::from(olay.son - olay.ilk + 1);
        self.onceki[son] as f64 + f64::from(olay.adet) * gecen.min(1.0)
    }

    /// Logun bu andan önceki öteki kayıtları. Bir dilimin içinde düzgün dağılmış sayılırlar.
    fn oteki_onceki(&self, an: i64) -> f64 {
        let dilim = i64::from(self.trafik.dilim);
        let an = an.clamp(0, i64::from(self.trafik.sure) + 1);
        let sira = an / dilim;
        let oteki = |sira: i64| {
            let onceki = &self.trafik.onceki;
            // Dilimin başından önceki olaylar tamamdır: hiçbiri bir dilimi aşmaz
            let kendi = (self.olaylar).partition_point(|olay| i64::from(olay.ilk) < sira * dilim);
            onceki[(sira as usize).min(onceki.len() - 1)].saturating_sub(self.onceki[kendi])
        };
        let (bas, son) = (oteki(sira) as f64, oteki(sira + 1) as f64);
        bas + (son - bas).max(0.0) * (an - sira * dilim) as f64 / dilim as f64
    }

    /// Her boşlukta (küçükten büyüğe) kaç çalışma olduğu. Bir olay, kendinden öncekilerin en geç bitenine
    /// boşluktan uzaksa bir çalışma başlatır.
    fn calisma_sayilari(&self, bosluklar: &[u32]) -> Vec<usize> {
        let mut sayilar = vec![0; bosluklar.len() + 1];
        let mut son: Option<u32> = None;
        for olay in self.olaylar {
            let ara = son.map_or(u32::MAX, |son| olay.ilk.saturating_sub(son));
            sayilar[bosluklar.partition_point(|&bosluk| bosluk < ara)] += 1;
            son = Some(son.map_or(olay.son, |son| son.max(olay.son)));
        }
        // Bir boşlukta çalışma başlatan olay, daha kısalarında da başlatır
        for sira in (1..sayilar.len()).rev() {
            sayilar[sira - 1] += sayilar[sira];
        }
        sayilar.remove(0);
        sayilar
    }

    /// Saate bağlı düzen. Birkaç dönem uyuyorsa (her saatin işi iki saatte bir de görünür) en çok çalışmayı
    /// ve turu açıklayan, eşitse en kısası.
    fn takvim(&self) -> Option<DuzenliHata> {
        // Boşluklar küçükten büyüğe: her birinin çalışmaları bir öncekininkilerden bulunur
        let mut duzeyler: Vec<(u32, usize)> = (DONEMLER.iter().enumerate())
            .flat_map(|(sira, donem)| BOSLUKLAR.map(|bolen| (donem / bolen, sira)))
            .collect();
        duzeyler.sort_unstable();
        let bosluklar: Vec<u32> = duzeyler.iter().map(|&(bosluk, _)| bosluk).collect();
        let sayilar = self.calisma_sayilari(&bosluklar);
        let mut calismalar = self.olaylar.to_vec();
        let mut bulgular: [Option<Bulgu>; DONEMLER.len()] = [None; DONEMLER.len()];
        for ((bosluk, sira), hepsi) in duzeyler.into_iter().zip(sayilar) {
            let donem = DONEMLER[sira];
            let tur_sayisi = f64::from(self.trafik.sure) / f64::from(donem);
            // Düzene uyan çalışmalar turlardan çok olamaz: ötekiler fazlaysa payı tutmaz
            if tur_sayisi < EN_AZ_TUR as f64
                || hepsi < EN_AZ_TUR
                || EN_AZ_PAY * hepsi as f64 > tur_sayisi + 2.0
                || bosluk < self.en_az_bosluk
            {
                continue;
            }
            birlestir(&mut calismalar, bosluk);
            debug_assert_eq!(calismalar.len(), hepsi);
            self.donemi_sina(donem, bosluk, &calismalar, &mut bulgular[sira]);
        }
        let mut en_iyi: Option<Bulgu> = None;
        for bulgu in bulgular.into_iter().flatten() {
            if en_iyi.is_none_or(|onceki| bulgu.uyum > onceki.uyum + 1e-9) {
                en_iyi = Some(bulgu);
            }
        }
        en_iyi.map(|bulgu| DuzenliHata {
            gorulen: self.gorulen_turlar(&bulgu),
            ..bulgu.hata
        })
    }

    /// Düzenin turlarının kaçında, penceresinde bir kayıt var. Çalışmalardan sayılsa eksik çıkabilirdi: işten
    /// hemen önce gelen gelişigüzel bir kayıt, o turun çalışmasını pencereden önce başlatır.
    fn gorulen_turlar(&self, bulgu: &Bulgu) -> usize {
        let DuzenliHata {
            duzen,
            gorulen,
            tur,
            ..
        } = bulgu.hata;
        let Duzen::Takvim {
            donem,
            faz,
            yayilma,
        } = duzen
        else {
            return gorulen;
        };
        let evre = i64::from(faz) - i64::from(self.trafik.baslangicin_evresi(donem));
        let (mut sayilan, mut sonraki) = (0, bulgu.ilk_tur);
        for olay in self.olaylar {
            let olayin_turu = turu(olay.son, donem, evre);
            let son = olayin_turu * i64::from(donem) + evre + i64::from(yayilma);
            if (sonraki..bulgu.ilk_tur + tur as i64).contains(&olayin_turu)
                && i64::from(olay.ilk) <= son
            {
                sayilan += 1;
                sonraki = olayin_turu + 1;
            }
        }
        sayilan.max(gorulen)
    }

    /// Bir dönemin bir boşlukla bulunan çalışmalarını bütün genişliklerde sınar; `en_iyi`, dönemin şimdiye
    /// kadarki tesadüfe en uzak penceresidir.
    fn donemi_sina(
        &self,
        donem: u32,
        bosluk: u32,
        calismalar: &[Olay],
        en_iyi: &mut Option<Bulgu>,
    ) {
        let hepsi = calismalar.len();
        let kayma = self.trafik.baslangicin_evresi(donem);
        let mut evreler: Vec<(u32, Olay)> = (calismalar.iter())
            .map(|&calisma| {
                let evre = (u64::from(calisma.ilk) + u64::from(kayma)) % u64::from(donem);
                (evre as u32, calisma)
            })
            .collect();
        evreler.sort_unstable_by_key(|&(evre, calisma)| (evre, calisma.ilk));
        for genislik in genislikler(donem) {
            // En çok evrenin düştüğü pencere; dönemin sonundan başına sarabilir
            let uzaklik = |i: usize, j: usize| {
                let sarma = if j >= hepsi { donem } else { 0 };
                evreler[j % hepsi].0 + sarma - evreler[i].0
            };
            let (mut yeri, mut adet, mut j) = (0, 0, 0);
            for i in 0..hepsi {
                j = j.max(i);
                while j + 1 < i + hepsi && uzaklik(i, j + 1) < genislik {
                    j += 1;
                }
                if j - i + 1 > adet {
                    (yeri, adet) = (i, j - i + 1);
                }
            }
            let oran = f64::from(genislik) / f64::from(donem);
            let ln = |tur: usize, p: f64| {
                (hepsi as f64).ln() + ln_kuyruk(hepsi - 1, tur - 1, p.min(1.0))
            };
            let gecti = |ln: f64, en_iyi: &Option<Bulgu>| {
                ln <= self.esik && en_iyi.is_none_or(|onceki| ln < onceki.ln)
            };
            if adet < EN_AZ_TUR || !gecti(ln(adet, YOGUNLUK * oran), en_iyi) {
                continue;
            }
            let faz = evreler[yeri].0;
            let evre = i64::from(faz) - i64::from(kayma);
            let icinde: Vec<Olay> = (yeri..yeri + adet).map(|i| evreler[i % hepsi].1).collect();
            // Boşluk pencereden kısaysa bir turda birden çok çalışma başlayabilir: turlar sayılır
            let mut turlar: Vec<i64> = (icinde.iter())
                .map(|calisma| turu(calisma.ilk, donem, evre))
                .collect();
            turlar.sort_unstable();
            turlar.dedup();
            let gorulen = turlar.len();
            let tur = (turlar[gorulen - 1] - turlar[0]) as usize + 1;
            let (pay, kapsama) = (gorulen as f64 / hepsi as f64, gorulen as f64 / tur as f64);
            if gorulen < EN_AZ_TUR || pay < EN_AZ_PAY || kapsama < EN_AZ_KAPSAMA {
                continue;
            }
            let p = self.yogunluk(donem, genislik, faz) * oran;
            let mut olasilik = ln(gorulen, p);
            if !gecti(olasilik, en_iyi) {
                continue;
            }
            if donem > SAAT {
                let kisa = (icinde.iter())
                    .filter(|calisma| calisma.son - calisma.ilk < donem / 10)
                    .count();
                // Çalışmaları kısaysa satır, site ne zaman açılırsa açılsın o saatlere bağlıdır
                if (kisa as f64) < 0.9 * icinde.len() as f64 {
                    // Turların pencerelerinin logdaki başı
                    let baslar: Vec<i64> = (turlar.iter())
                        .map(|&tur| tur * i64::from(donem) + evre)
                        .collect();
                    let ilk_kayit = self.ilk_kayit_olasiligi(&baslar, bosluk, genislik);
                    olasilik = ln(gorulen, p.max(ilk_kayit));
                    if !gecti(olasilik, en_iyi) {
                        continue;
                    }
                }
            }
            *en_iyi = Some(Bulgu {
                ln: olasilik,
                uyum: pay * kapsama,
                ilk_tur: turlar[0],
                hata: DuzenliHata {
                    satir: self.satir,
                    duzen: Duzen::Takvim {
                        donem,
                        faz,
                        yayilma: uzaklik(yeri, yeri + adet - 1),
                    },
                    gorulen,
                    tur,
                    kayit: self.kayit_sayisi(),
                    duzenli_kayit: icinde.iter().map(|calisma| calisma.adet as usize).sum(),
                },
            });
        }
    }

    fn kayit_sayisi(&self) -> usize {
        self.onceki[self.olaylar.len()] as usize
    }

    /// Evrelerin pencerede en çok kaç kat sık olabileceği. İki saat ve üstü dönemlerde logun öteki
    /// kayıtlarının o saatlerdeki payına bakılır.
    fn yogunluk(&self, donem: u32, genislik: u32, faz: u32) -> f64 {
        let en_az = if donem >= 6 * SAAT {
            GUNLUK_YOGUNLUK
        } else {
            YOGUNLUK
        };
        let saat_sayisi = (donem / SAAT) as usize;
        if saat_sayisi < 2 {
            return en_az;
        }
        let mut katlanmis = [0u64; HAFTANIN_SAATI];
        for (saat, &adet) in self.saatler.iter().enumerate() {
            katlanmis[saat % saat_sayisi] += adet;
        }
        let toplam: u64 = katlanmis.iter().sum();
        // Saat başına on kayıttan azı günün biçimini göstermez
        if toplam < 10 * saat_sayisi as u64 {
            return en_az;
        }
        ((faz / SAAT)..=((faz + genislik - 1) / SAAT))
            .map(|saat| {
                let kat = katlanmis[saat as usize % saat_sayisi] as f64 * saat_sayisi as f64;
                YOGUNLUK * (kat / toplam as f64).min(6.0)
            })
            .fold(en_az, f64::max)
    }

    /// Site pencerenin başında açılsaydı satırın ilk kaydının pencereye düşme olasılığı. Hızı, açılıştan sonraki
    /// boşluk boyunca ölçülenin iki katı sayılır; öteki kayıtlar açılışta yığılıyorsa bir de o kadar katı.
    ///
    /// Logun öteki kayıtlarının pencereden önce sürmesi sitenin açık olduğunu göstermez: gece de çalışan
    /// zamanlanmış işler her sitede vardır.
    ///
    /// `baslar`: çalışma görülen turlarda pencerelerin başı.
    fn ilk_kayit_olasiligi(&self, baslar: &[i64], bosluk: u32, genislik: u32) -> f64 {
        let (bosluk, yakin) = (i64::from(bosluk), i64::from(genislik.max(300)));
        let arasi = |bas: i64, son: i64| self.oteki_onceki(son) - self.oteki_onceki(bas);
        let topla =
            |aralik: &dyn Fn(i64) -> f64| baslar.iter().map(|&bas| aralik(bas)).sum::<f64>();
        let sonra = topla(&|bas| arasi(bas, bas + bosluk));
        let kendi = topla(&|bas| self.kendi_onceki(bas + bosluk) - self.kendi_onceki(bas));
        let acilista = topla(&|bas| arasi(bas, bas + yakin));
        let yigilma = if yakin < bosluk && acilista >= 10.0 {
            ((acilista / yakin as f64) / (sonra / bosluk as f64)).max(1.0)
        } else {
            1.0
        };
        let hiz = 2.0 * kendi * yigilma / (bosluk as f64 * baslar.len() as f64);
        -(-hiz * f64::from(genislik)).exp_m1()
    }

    /// Sabit aralık: art arda başlayan çalışmaların arası dar bir pencerede toplanıyor.
    ///
    /// Gelişigüzel gelen bir satırda bir aralığın [a, a(1+g)) içinde olma olasılığı, satırın hızı ne olursa
    /// olsun (1+g)^(−1/g) · g/(1+g)'yi geçmez.
    fn aralik(&self) -> Option<DuzenliHata> {
        // Zamanlar saniyeye yuvarlanmıştır: bir saniye fazlası da aynı aralıktır
        let sonu = |ara: u32, oynama: f64| f64::from(ara) * (1.0 + oynama) + 1.0;
        let mut calismalar = self.olaylar.to_vec();
        let mut en_iyi: Option<(f64, DuzenliHata)> = None;
        for bosluk in ARALIK_BOSLUKLARI {
            if bosluk < self.en_az_bosluk {
                continue;
            }
            birlestir(&mut calismalar, bosluk);
            let aralar: Vec<u32> = (calismalar.windows(2))
                .map(|ikisi| ikisi[1].ilk - ikisi[0].ilk)
                .collect();
            if aralar.len() < EN_AZ_SIRA {
                break;
            }
            // Aralıkların yarısından çoğunu içeren bir pencere ortancayı da içerir: ortancaya uzak olanlar
            // sıralanmaz
            let mut sirali = aralar.clone();
            let ortanca = *sirali.select_nth_unstable(aralar.len() / 2).1;
            let oynama = ARALIK_PAYLARI[1];
            let en_kisa = ((f64::from(ortanca) - 1.0) / (1.0 + oynama)).max(f64::from(4 * bosluk));
            let en_uzun = sonu(ortanca, oynama).min(f64::from(EN_UZUN_ARALIK));
            sirali.retain(|&ara| (en_kisa..=en_uzun).contains(&f64::from(ara)));
            if 2 * sirali.len() <= aralar.len() {
                continue;
            }
            sirali.sort_unstable();
            for oynama in ARALIK_PAYLARI {
                let sonu = |ara: u32| sonu(ara, oynama);
                let (mut yeri, mut adet, mut j) = (0, 0, 0);
                for i in 0..sirali.len() {
                    while j < sirali.len() && f64::from(sirali[j]) <= sonu(sirali[i]) {
                        j += 1;
                    }
                    if j - i > adet {
                        (yeri, adet) = (i, j - i);
                    }
                }
                if 2 * adet <= aralar.len() {
                    continue;
                }
                let pay = adet as f64 / aralar.len() as f64;
                let (ilk, son) = (sirali[yeri], sonu(sirali[yeri]));
                let g = (son + 1.0) / f64::from(ilk) - 1.0;
                let p = (2.0 * (1.0 + g).powf(-1.0 / g) * g / (1.0 + g)).min(1.0);
                let ln = (aralar.len() as f64).ln() + ln_kuyruk(aralar.len() - 1, adet - 1, p);
                let uyar = |ara: &u32| *ara >= ilk && f64::from(*ara) <= son;
                let art_arda = (aralar.chunk_by(|a, b| uyar(a) && uyar(b)))
                    .filter(|grup| uyar(&grup[0]))
                    .map(<[u32]>::len)
                    .max();
                if ln > self.esik || art_arda.is_none_or(|sira| sira < EN_AZ_SIRA) {
                    continue;
                }
                if en_iyi.is_none_or(|(onceki, _)| pay > onceki + 1e-9) {
                    let hata = DuzenliHata {
                        satir: self.satir,
                        duzen: Duzen::Aralik {
                            saniye: sirali[yeri + adet / 2],
                        },
                        gorulen: adet,
                        tur: aralar.len(),
                        kayit: self.kayit_sayisi(),
                        duzenli_kayit: self.kayit_sayisi(),
                    };
                    en_iyi = Some((pay, hata));
                }
            }
        }
        en_iyi.map(|(_, hata)| hata)
    }
}

impl Duzen {
    /// Saate bağlı bir düzenin dönemin başından uzaklığı, saniye; haftanın başı pazartesidir. Sabit aralıkta
    /// None.
    pub fn evresi(self) -> Option<u32> {
        match self {
            // 1970-01-01 perşembeydi
            Duzen::Takvim {
                donem: HAFTA, faz, ..
            } => Some((faz + 3 * GUN) % HAFTA),
            Duzen::Takvim { faz, .. } => Some(faz),
            Duzen::Aralik { .. } => None,
        }
    }

    /// "her gün, 03:02", "5 dakikada bir (:02, :07, :12…)", "yaklaşık 1 dk 31 sn arayla"; İngilizcede
    /// "every day, 03:02", "every 5 minutes (:02, :07, :12…)", "about every 1 min 31 s".
    pub fn metni(self) -> String {
        let (donem, faz, yayilma) = match self {
            Duzen::Aralik { saniye } => {
                let sure = format_duration_full(u64::from(saniye));
                return match lang::current() {
                    Lang::Tr => format!("yaklaşık {sure} arayla"),
                    Lang::En => format!("about every {sure}"),
                };
            }
            Duzen::Takvim {
                donem,
                faz,
                yayilma,
            } => (donem, faz, yayilma),
        };
        if donem == DAKIKA {
            return lang::pick("her dakika", "every minute").to_owned();
        }
        // Saatin içindeki dakika ya da günün saati
        let ust = if donem <= SAAT { SAAT } else { GUN };
        let an = |saniye: u32| {
            let (saat, dakika) = (saniye % GUN / SAAT, saniye % SAAT / DAKIKA);
            if ust == SAAT {
                format!(":{dakika:02}")
            } else {
                format!("{saat:02}:{dakika:02}")
            }
        };
        if donem < ust {
            let kez = ust / donem;
            let mut anlar: Vec<String> = (0..kez.min(4)).map(|i| an(faz + i * donem)).collect();
            if kez > 4 {
                anlar.truncate(3);
                anlar[2].push('…');
            }
            let anlar = anlar.join(", ");
            let (dakika, saat) = (donem / DAKIKA, donem / SAAT);
            return match (lang::current(), ust == SAAT) {
                (Lang::Tr, true) => format!("{dakika} dakikada bir ({anlar})"),
                (Lang::Tr, false) => format!("{saat} saatte bir ({anlar})"),
                (Lang::En, true) => format!("every {dakika} minutes ({anlar})"),
                (Lang::En, false) => format!("every {saat} hours ({anlar})"),
            };
        }
        let siklik = match donem {
            SAAT => lang::pick("her saat", "every hour").to_owned(),
            GUN => lang::pick("her gün", "every day").to_owned(),
            _ => format!("{} {}", lang::pick("her", "every"), haftanin_gunu(faz)),
        };
        let mut anlar = an(faz);
        let son = an(faz + yayilma);
        if yayilma >= DAKIKA && son != anlar {
            anlar = format!("{anlar}–{son}");
        }
        format!("{siklik}, {anlar}")
    }
}

/// Haftalık bir evrenin günü. 1970-01-01 perşembeydi.
fn haftanin_gunu(faz: u32) -> &'static str {
    let gun = (faz / GUN) as usize % 7;
    lang::pick(
        [
            "perşembe",
            "cuma",
            "cumartesi",
            "pazar",
            "pazartesi",
            "salı",
            "çarşamba",
        ],
        [
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
        ],
    )[gun]
}

impl DuzenliHata {
    /// Düzen, kaç turda görüldüğü ve kayıtların hepsi düzenli çalışmalarda değilse payları: "her saat, :07;
    /// 168 turda 112 kez; kayıtlardaki payı %62". İngilizcede "every hour, :07; 112 of 168 times; 62% of
    /// the records".
    pub fn aciklamasi(&self) -> String {
        let (gorulen, tur) = (self.gorulen, self.tur);
        let mut metin = self.duzen.metni();
        metin += &match lang::current() {
            Lang::Tr => format!("; {tur} turda {gorulen} kez"),
            Lang::En => format!("; {gorulen} of {tur} times"),
        };
        if self.duzenli_kayit < self.kayit {
            // Aşağı yuvarlanır: hepsi değilse %100 yazılmaz
            let yuzde = lang::percent(&(100 * self.duzenli_kayit / self.kayit).to_string());
            metin += &match lang::current() {
                Lang::Tr => format!("; kayıtlardaki payı {yuzde}"),
                Lang::En => format!("; {yuzde} of the records"),
            };
        }
        metin
    }
}

impl Duzenliler {
    /// "Düzenli tekrarlayan hatalar (WARNING ve üstü): 3"; İngilizcede "Periodic errors (WARNING and above): 3".
    pub fn basligi(&self) -> String {
        let seviye = EN_DUSUK_SEVIYE.ad();
        let sonuc = match (self.en_uzun, self.hatalar.len()) {
            (None, _) => match lang::current() {
                Lang::Tr => format!("en az {EN_AZ_TUR} dakikalık bir log gerekir"),
                Lang::En => format!("a log of at least {EN_AZ_TUR} minutes is needed"),
            },
            (_, 0) => lang::pick("yok", "none").to_owned(),
            (_, sayi) => sayi.to_string(),
        };
        // Bir haftalık logda ayda bir gelen bir hata aranamaz: neyin arandığı da yazılır
        let sinir = self.en_uzun.map_or(String::new(), |donem| {
            let sure = format_duration_full(u64::from(donem));
            match lang::current() {
                Lang::Tr => format!(", en uzun dönem {sure}"),
                Lang::En => format!(", periods up to {sure}"),
            }
        });
        match lang::current() {
            Lang::Tr => {
                format!("Düzenli tekrarlayan hatalar ({seviye} ve üstü{sinir}): {sonuc}")
            }
            Lang::En => format!("Periodic errors ({seviye} and above{sinir}): {sonuc}"),
        }
    }

    /// Her satırın WARNING ve üstündeki kayıtlarında bir düzen arar.
    pub fn hesapla(depo: &Depo, analiz: &KalipAnalizi) -> Duzenliler {
        let (Some(ilk), Some(son)) = (depo.en_eski(), depo.en_yeni()) else {
            return Duzenliler::default();
        };
        let baslangic = ilk.epoch_seconds().div_euclid(60) * 60;
        // Yüzyıldan uzun bir logun zamanları zaten bozuktur
        let Ok(sure) = u32::try_from(son.epoch_seconds() - baslangic) else {
            return Duzenliler::default();
        };
        let en_uzun = (DONEMLER.iter().copied())
            .rfind(|donem| u64::from(sure) >= EN_AZ_TUR as u64 * u64::from(*donem));
        if en_uzun.is_none() {
            return Duzenliler::default();
        }
        let olayi = |ozet: &Summary| {
            let ani = |saniye: i64| (saniye - baslangic).clamp(0, i64::from(sure)) as u32;
            Olay {
                ilk: ani(ozet.min_time),
                son: ani(ozet.max_time),
                adet: u32::try_from(ozet.count).unwrap_or(u32::MAX),
            }
        };

        // Her satırın WARNING ve üstündeki kayıtları ve olaylarının sayısı; sayılırken yalnızca son olayı
        // bellekte durur
        #[derive(Clone, Default)]
        struct Sayac {
            kayit: usize,
            olay: usize,
            son: Option<Olay>,
        }
        let mut trafik = Trafik::new(baslangic, sure);
        let mut sayaclar = vec![Sayac::default(); analiz.satirlar.len()];
        for ozet in depo.kayit_ozetleri() {
            let olay = olayi(&ozet);
            trafik.ekle(olay.ilk, ozet.count);
            if depo.alt_grup_seviyesi(ozet.subgroup) < EN_DUSUK_SEVIYE {
                continue;
            }
            let sayac = &mut sayaclar[analiz.alt_grup_satiri[ozet.subgroup as usize]];
            sayac.kayit += ozet.count;
            if !(sayac.son.as_mut()).is_some_and(|son| {
                son.ilk / trafik.dilim == olay.ilk / trafik.dilim
                    && son.kat(&olay, ARALIK_BOSLUKLARI[0])
            }) {
                sayac.olay += 1;
                sayac.son = Some(olay);
            }
        }
        trafik.topla();

        let adaylar: Vec<usize> = (0..sayaclar.len())
            .filter(|&satir| sayaclar[satir].kayit >= EN_AZ_TUR)
            .collect();
        let mut hatalar = Vec::new();
        // Olaylar bellekte az yer tutsun diye satırlar toplu toplu toplanır; çoğu logda tek geçiş yeter
        let mut kalan = &adaylar[..];
        while !kalan.is_empty() {
            let mut toplam = 0;
            let kacar = (kalan.iter())
                .take_while(|&&satir| {
                    toplam += sayaclar[satir].olay.min(EN_COK_OLAY);
                    toplam <= EN_COK_OLAY
                })
                .count();
            let (simdi, sonra) = kalan.split_at(kacar);
            let mut yeri = vec![usize::MAX; analiz.satirlar.len()];
            for (sira, &satir) in simdi.iter().enumerate() {
                yeri[satir] = sira;
            }
            let mut toplanan: Vec<Olaylar> = (simdi.iter())
                .map(|&satir| Olaylar::new(sayaclar[satir].olay, trafik.dilim, EN_COK_OLAY))
                .collect();
            for ozet in depo.kayit_ozetleri() {
                let sira = yeri[analiz.alt_grup_satiri[ozet.subgroup as usize]];
                if sira != usize::MAX && depo.alt_grup_seviyesi(ozet.subgroup) >= EN_DUSUK_SEVIYE {
                    toplanan[sira].ekle(olayi(&ozet));
                }
            }
            for (&satir, mut olaylar) in simdi.iter().zip(toplanan) {
                olaylar.duzenle();
                hatalar.extend(Aranan::new(satir, &olaylar, &trafik, adaylar.len()).ara());
            }
            kalan = sonra;
        }
        Duzenliler { hatalar, en_uzun }
    }
}

/// Beş günlük bir log: her gece 03:02'de iki kayıt yazan bir iş, her saatin yedinci dakikasında çalışıp
/// dört saatte bir başaran bir iş, gelişigüzel gelen bir hata ve bilgi kayıtları.
#[cfg(test)]
pub fn deneme_logu() -> String {
    let bas = crate::datetime::DateTime::from_record("2026-10-19 00:00:00").epoch_seconds();
    let mut r = testler::Rastgele(7);
    let mut kayitlar: Vec<(u32, &str)> = Vec::new();
    for gun in 0..5 {
        let an = gun * GUN + 10_923 + gun % 3;
        kayitlar.extend([an, an + 2].map(|an| (an, "ERROR: Gece raporu yazılamadı")));
    }
    let saatler = (0..120).filter(|saat| saat % 4 != 3);
    kayitlar
        .extend(saatler.map(|saat| (saat * SAAT + 421 + saat % 5, "WARNING: Stok eşitlenemedi")));
    kayitlar.extend((0..40).map(|_| (r.sayi(0, 5 * GUN - 1), "ERROR: Ödeme reddedildi")));
    kayitlar.extend((0..400).map(|_| (r.sayi(0, 5 * GUN - 1), "INFO: Sepet açıldı")));
    kayitlar.sort_unstable();
    let mut log = String::new();
    for (an, kayit) in kayitlar {
        let zaman = crate::datetime::DateTime::from_epoch_seconds(bas + i64::from(an));
        log += &format!("[{zaman}] local.{kayit}\n");
    }
    log
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Her koşuda aynı sayılar (splitmix64).
    pub(super) struct Rastgele(pub(super) u64);

    impl Rastgele {
        /// 0 ile 1 arası; 1 olmaz.
        fn oran(&mut self) -> f64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut x = self.0;
            x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
        }

        pub(super) fn sayi(&mut self, en_az: u32, en_cok: u32) -> u32 {
            en_az + (self.oran() * f64::from(en_cok - en_az + 1)) as u32
        }

        /// Birbirinden bağımsız gelen kayıtlar: `toplam` beklenen sayıları, `yogunluk` (0..1) günün
        /// saatlerine göre biçimleri.
        fn gelisiguzel(
            &mut self,
            sure: u32,
            toplam: f64,
            yogunluk: impl Fn(u32) -> f64,
        ) -> Vec<u32> {
            let ortalama =
                (0..sure).step_by(60).map(&yogunluk).sum::<f64>() / f64::from(sure.div_ceil(60));
            let hiz = toplam / f64::from(sure) / ortalama;
            let mut anlar = Vec::new();
            let mut an = 0.0;
            loop {
                an -= (1.0 - self.oran()).ln() / hiz;
                if an >= f64::from(sure) {
                    return anlar;
                }
                if self.oran() < yogunluk(an as u32) {
                    anlar.push(an as u32);
                }
            }
        }

        /// `donem` saniyede bir çalışan bir iş: `dusme` olasılıkla hata verir, başlaması en çok `gecikme`
        /// saniye sürer, `kayit` tane kaydı `sacilma` saniyeye yayılır.
        fn is(
            &mut self,
            anlar: impl Iterator<Item = u32>,
            dusme: f64,
            gecikme: u32,
            (kayit, sacilma): (u32, u32),
        ) -> Vec<u32> {
            let mut kayitlar = Vec::new();
            for an in anlar {
                if self.oran() >= dusme {
                    continue;
                }
                let bas = an + self.sayi(0, gecikme);
                kayitlar.push(bas);
                for _ in 1..kayit {
                    kayitlar.push(bas + self.sayi(0, sacilma));
                }
            }
            kayitlar
        }
    }

    fn duz(_: u32) -> f64 {
        1.0
    }

    fn saati(an: u32) -> f64 {
        f64::from(an % GUN) / f64::from(SAAT)
    }

    fn gunduz(an: u32) -> f64 {
        0.15 + 0.85 * (-((saati(an) - 14.0) / 4.0).powi(2)).exp()
    }

    /// Hafta içi 09:00–17:00 arası açık.
    fn mesai(an: u32) -> f64 {
        let acik = an / GUN % 7 < 5 && (9.0..17.0).contains(&saati(an));
        f64::from(u8::from(acik))
    }

    fn ogle_arasi_bos(an: u32) -> f64 {
        if (12.0..13.25).contains(&saati(an)) {
            0.0
        } else {
            mesai(an)
        }
    }

    fn sekiz_yirmi_iki(an: u32) -> f64 {
        f64::from(u8::from((8.0..22.0).contains(&saati(an))))
    }

    /// Satırın düzeni; `oteki`: logun öteki kayıtları.
    fn duzeni(sure: u32, mut kendi: Vec<u32>, oteki: &[u32]) -> Option<DuzenliHata> {
        kendi.retain(|&an| an <= sure);
        kendi.sort_unstable();
        gelen_duzeni(sure, &kendi, oteki, EN_COK_OLAY).0
    }

    /// Kayıtları verilen sırayla gelen bir satırın düzeni ve bellekte kalan olayları. Log 1970'in ilk
    /// pazartesisinde başlar.
    fn gelen_duzeni(
        sure: u32,
        kendi: &[u32],
        oteki: &[u32],
        sinir: usize,
    ) -> (Option<DuzenliHata>, Olaylar) {
        let mut trafik = Trafik::new(i64::from(4 * GUN), sure);
        for &an in kendi.iter().chain(oteki) {
            trafik.ekle(an, 1);
        }
        trafik.topla();
        let mut olaylar = Olaylar::new(kendi.len(), trafik.dilim, sinir);
        for &an in kendi {
            olaylar.ekle(Olay {
                ilk: an,
                son: an,
                adet: 1,
            });
            assert!(olaylar.liste.len() <= sinir);
        }
        olaylar.duzenle();
        (Aranan::new(0, &olaylar, &trafik, 50).ara(), olaylar)
    }

    fn donemi(hata: Option<DuzenliHata>) -> Option<u32> {
        hata.map(|hata| match hata.duzen {
            Duzen::Takvim { donem, .. } => donem,
            Duzen::Aralik { saniye } => saniye,
        })
    }

    /// Haftada bu kadar öteki kayıt: sessiz, seyrek ve yoğun loglar.
    const TRAFIKLER: [f64; 4] = [0.0, 100.0, 3_000.0, 30_000.0];

    #[test]
    fn zamanlanmis_islerin_donemi_bulunur() {
        type Uretec = fn(&mut Rastgele) -> (u32, Vec<u32>);
        let isler: [(&str, u32, Uretec); 14] = [
            ("her saat, üçte biri düşer", SAAT, |r| {
                let sure = 7 * GUN;
                let anlar = (420..sure).step_by(SAAT as usize);
                (sure, r.is(anlar, 0.33, 20, (1, 0)))
            }),
            ("her saat, bir o kadar da gelişigüzel", SAAT, |r| {
                let sure = 7 * GUN;
                let mut kayitlar = r.is((420..sure).step_by(SAAT as usize), 1.0, 3, (1, 0));
                kayitlar.extend(r.gelisiguzel(sure, 135.0, duz));
                (sure, kayitlar)
            }),
            ("her saat, 100 kayıt beş dakikaya yayılı", SAAT, |r| {
                let anlar = (600..2 * GUN).step_by(SAAT as usize);
                (2 * GUN, r.is(anlar, 1.0, 3, (100, 300)))
            }),
            ("beş dakikada bir, yedi günün birinde", 5 * DAKIKA, |r| {
                let anlar = (3 * GUN..4 * GUN).step_by(300);
                (7 * GUN, r.is(anlar, 0.9, 3, (1, 0)))
            }),
            ("dakikada bir, iki saat", DAKIKA, |r| {
                let anlar = (10 * SAAT..12 * SAAT).step_by(60);
                (2 * GUN, r.is(anlar, 1.0, 3, (1, 0)))
            }),
            ("her gece 03:00, on dakika oynar", GUN, |r| {
                let anlar = (3 * SAAT..7 * GUN).step_by(GUN as usize);
                (7 * GUN, r.is(anlar, 1.0, 600, (1, 0)))
            }),
            ("üç gece, saniyesi aynı", GUN, |r| {
                let anlar = (7_320..3 * GUN).step_by(GUN as usize);
                (3 * GUN, r.is(anlar, 1.0, 1, (1, 0)))
            }),
            ("günde iki kez", 12 * SAAT, |r| {
                let anlar = (SAAT..7 * GUN).step_by(12 * SAAT as usize);
                (7 * GUN, r.is(anlar, 1.0, 60, (1, 0)))
            }),
            ("hafta içi 09:00", GUN, |r| {
                let anlar = (9 * SAAT..14 * GUN)
                    .step_by(GUN as usize)
                    .filter(|an| an / GUN % 7 < 5);
                (14 * GUN, r.is(anlar, 1.0, 120, (1, 0)))
            }),
            ("altı hafta, haftada bir", HAFTA, |r| {
                let anlar = (3 * GUN + 5 * SAAT..42 * GUN).step_by(HAFTA as usize);
                (42 * GUN, r.is(anlar, 1.0, 60, (1, 0)))
            }),
            ("her gece 02:00–05:00 arasında bir kez", GUN, |r| {
                let anlar = (2 * SAAT..30 * GUN).step_by(GUN as usize);
                (30 * GUN, r.is(anlar, 1.0, 3 * SAAT, (1, 0)))
            }),
            ("gece işi, 50 kayıt yirmi dakikada", GUN, |r| {
                let anlar = (2 * SAAT..7 * GUN).step_by(GUN as usize);
                (7 * GUN, r.is(anlar, 1.0, 90, (50, 1_200)))
            }),
            ("on saniyede bir yoklar", 10, |r| {
                let anlar = (9 * SAAT..12 * SAAT).step_by(10);
                (GUN, r.is(anlar, 1.0, 1, (1, 0)))
            }),
            ("bitince 90 saniye bekler, kayar", 91, |r| {
                let mut kayitlar = vec![5 * SAAT];
                while kayitlar[kayitlar.len() - 1] < 11 * SAAT {
                    let sonraki = kayitlar[kayitlar.len() - 1] + r.sayi(90, 93);
                    kayitlar.push(sonraki);
                }
                (GUN, kayitlar)
            }),
        ];
        for (ad, donem, uret) in isler {
            for haftalik in TRAFIKLER {
                for tohum in 0..5 {
                    let mut r = Rastgele(tohum * 1_000 + haftalik as u64);
                    let (sure, kendi) = uret(&mut r);
                    let oteki = if haftalik > 0.0 {
                        let toplam = haftalik * f64::from(sure) / f64::from(HAFTA);
                        r.gelisiguzel(sure, toplam, gunduz)
                    } else {
                        Vec::new()
                    };
                    let bulunan = donemi(duzeni(sure, kendi, &oteki));
                    let yakin = bulunan.is_some_and(|b| b.abs_diff(donem) * 20 <= donem);
                    assert!(
                        yakin,
                        "{ad}: haftada {haftalik} öteki kayıt, tohum {tohum}: {bulunan:?}"
                    );
                }
            }
        }
    }

    /// Gelişigüzel gelen satırların en çok `YANLIS_ALARM` kadarı düzenli denir; burada 50 satırlık bir
    /// logdan biriymiş gibi sınanırlar.
    #[test]
    fn gelisiguzel_hatalar_duzenli_denmez() {
        type Yogunluk = fn(u32) -> f64;
        let bicimler: [(&str, Yogunluk); 5] = [
            ("sabit", duz),
            ("gündüz trafiği", gunduz),
            ("mesai saatleri", mesai),
            ("mesai, öğle arası boş", ogle_arasi_bos),
            ("8–22 arası", sekiz_yirmi_iki),
        ];
        let mut yanlis = Vec::new();
        for (ad, yogunluk) in bicimler {
            for haftalik in TRAFIKLER {
                for tohum in 0..12 {
                    let mut r = Rastgele(tohum * 7_919 + haftalik as u64);
                    let sure = 14 * GUN;
                    let toplam = 5.0 + 6_000.0 * r.oran().powi(3);
                    let kendi = r.gelisiguzel(sure, toplam, yogunluk);
                    let mut oteki = if haftalik > 0.0 {
                        r.gelisiguzel(sure, 2.0 * haftalik, yogunluk)
                    } else {
                        Vec::new()
                    };
                    // Logların yarısında gece de beş dakikada bir çalışan bir iş var
                    if tohum % 2 == 1 {
                        oteki.extend(r.is((0..sure).step_by(300), 1.0, 5, (1, 0)));
                    }
                    if let Some(hata) = duzeni(sure, kendi, &oteki) {
                        yanlis.push(format!("{ad}, {haftalik}, {toplam:.0} kayıt: {hata:?}"));
                    }
                }
            }
        }
        assert!(
            yanlis.is_empty(),
            "240 satırın {}'i: {yanlis:#?}",
            yanlis.len()
        );
    }

    #[test]
    fn kumeler_ve_yeniden_denemeler_duzenli_denmez() {
        for tohum in 0..60 {
            let mut r = Rastgele(tohum + 77);
            let sure = 7 * GUN;
            let oteki = r.gelisiguzel(sure, 3_000.0, gunduz);
            // Birkaç arıza: her birinde bir saat içinde onlarca kayıt
            let mut kumeler = Vec::new();
            for _ in 0..r.sayi(2, 8) {
                let bas = r.sayi(0, sure - 7_200);
                for _ in 0..r.sayi(5, 200) {
                    kumeler.push(bas + r.sayi(0, 3_600));
                }
            }
            assert_eq!(duzeni(sure, kumeler, &oteki), None, "kümeler, {tohum}");
            // Her hatadan sonra birer dakika arayla en çok üç kez yeniden denenir
            let mut denemeler = Vec::new();
            for an in r.gelisiguzel(sure, 40.0, duz) {
                denemeler.extend((0..=r.sayi(0, 3)).map(|sira| an + 60 * sira));
            }
            assert_eq!(duzeni(sure, denemeler, &oteki), None, "denemeler, {tohum}");
        }
    }

    /// Birkaç sunucunun ya da dosyanın kayıtları sırasız gelir; düzen, sıralı bir logdakiyle aynıdır.
    #[test]
    fn kayitlarin_gelis_sirasi_sonucu_degistirmez() {
        for tohum in 0..20 {
            let mut r = Rastgele(tohum + 11);
            let sure = 3 * GUN;
            let mut kendi = r.is((420..sure).step_by(SAAT as usize), 0.9, 5, (4, 40));
            kendi.extend(r.gelisiguzel(sure, 30.0, duz));
            let oteki = r.gelisiguzel(sure, 500.0, gunduz);
            kendi.sort_unstable();
            let (sirali, olaylar) = gelen_duzeni(sure, &kendi, &oteki, EN_COK_OLAY);
            assert_eq!(donemi(sirali), Some(SAAT), "{tohum}");
            for sira in (1..kendi.len()).rev() {
                kendi.swap(sira, r.sayi(0, sira as u32) as usize);
            }
            let (sirasiz, karisik) = gelen_duzeni(sure, &kendi, &oteki, EN_COK_OLAY);
            assert_eq!(sirasiz, sirali, "{tohum}");
            assert_eq!(karisik.liste, olaylar.liste, "{tohum}");
        }
    }

    /// İşten hemen önce gelen gelişigüzel bir kayıt o turu eksiltmez; düzenin görülmeye başladığı turdan önceki
    /// kayıtlar ise sayılmaz.
    #[test]
    fn turlar_pencerelerindeki_kayitlardan_sayilir() {
        // Üçüncü günden sonra her saat :07'de; dört turun birinde otuz saniye önce başka bir kayıt var
        let sure = 7 * GUN;
        let isin = (3 * GUN + 420..sure).step_by(SAAT as usize);
        let mut kendi: Vec<u32> = isin.collect();
        assert_eq!(kendi.len(), 96);
        kendi.extend((0..24).map(|sira| 3 * GUN + (4 * sira + 2) * SAAT + 390));
        // Penceredeymiş gibi görünen ama düzenden önce, başka bir çalışmanın içinde gelen bir kayıt
        kendi.extend([GUN + 400, GUN + 420]);
        let hata = duzeni(sure, kendi, &[]).unwrap();
        assert_eq!((hata.gorulen, hata.tur), (96, 96), "{hata:?}");
        assert!(
            matches!(
                hata.duzen,
                Duzen::Takvim {
                    donem: SAAT,
                    faz: 420,
                    ..
                }
            ),
            "{hata:?}"
        );
    }

    /// Bellekteki olaylar sınırı aşmaz: aşacakken kısa boşluklar kapanır. Kayıtların sayısı ve uzun dönemler
    /// bundan etkilenmez.
    #[test]
    fn olaylar_sinirda_birlesir() {
        // On dakikada bir çalışıp 160 saniye boyunca dört saniyede bir yazan bir iş
        let sure = 10 * SAAT;
        let kendi: Vec<u32> = (0..60)
            .flat_map(|tur| (0..40).map(move |sira| 600 * tur + 30 + 4 * sira))
            .collect();
        let (hata, olaylar) = gelen_duzeni(sure, &kendi, &[], EN_COK_OLAY);
        assert_eq!((olaylar.liste.len(), olaylar.bosluk), (2_400, 2));
        let (sinirli_hata, sinirli) = gelen_duzeni(sure, &kendi, &[], 1_300);
        assert!(sinirli.liste.len() < 300 && sinirli.bosluk == 4);
        assert_eq!(
            sinirli.liste.iter().map(|olay| olay.adet).sum::<u32>(),
            2_400
        );
        assert_eq!(donemi(hata), Some(600));
        assert_eq!(sinirli_hata, hata);
    }

    /// Chernoff sınırı tam kuyruğun üstündedir.
    #[test]
    fn kuyruk_siniri_tam_degerin_altina_inmez() {
        for n in [1usize, 2, 5, 20, 100, 400] {
            for k in 0..=n {
                for p in [0.001, 0.05, 0.3, 0.9] {
                    let tam = crate::stats::binomial_upper_tail(n, k, p);
                    let sinir = ln_kuyruk(n, k, p).exp();
                    assert!(
                        sinir >= tam * (1.0 - 1e-9),
                        "n={n} k={k} p={p}: {sinir} < {tam}"
                    );
                }
            }
        }
    }

    #[test]
    fn duzenlerin_metni() {
        let takvim = |donem, faz, yayilma| Duzen::Takvim {
            donem,
            faz,
            yayilma,
        };
        let metinler = [
            (takvim(DAKIKA, 5, 2), "her dakika", "every minute"),
            (
                takvim(300, 121, 2),
                "5 dakikada bir (:02, :07, :12…)",
                "every 5 minutes (:02, :07, :12…)",
            ),
            (
                takvim(1_800, 0, 2),
                "30 dakikada bir (:00, :30)",
                "every 30 minutes (:00, :30)",
            ),
            (takvim(SAAT, 421, 9), "her saat, :07", "every hour, :07"),
            (
                takvim(SAAT, 3_540, 300),
                "her saat, :59–:04",
                "every hour, :59–:04",
            ),
            (
                takvim(6 * SAAT, 3_600, 0),
                "6 saatte bir (01:00, 07:00, 13:00, 19:00)",
                "every 6 hours (01:00, 07:00, 13:00, 19:00)",
            ),
            (
                takvim(GUN, 10_920, 40),
                "her gün, 03:02",
                "every day, 03:02",
            ),
            (
                takvim(GUN, 10_800, 600),
                "her gün, 03:00–03:10",
                "every day, 03:00–03:10",
            ),
            (
                takvim(HAFTA, 4 * GUN + 7_200, 0),
                "her pazartesi, 02:00",
                "every Monday, 02:00",
            ),
            (
                Duzen::Aralik { saniye: 91 },
                "yaklaşık 1 dk 31 sn arayla",
                "about every 1 min 31 s",
            ),
        ];
        for (duzen, turkce, ingilizce) in metinler {
            assert_eq!(duzen.metni(), turkce);
            let _dil = lang::scoped(Lang::En);
            assert_eq!(duzen.metni(), ingilizce);
        }
        // Dönemin başından uzaklık: haftanın başı pazartesidir
        assert_eq!(takvim(HAFTA, 4 * GUN + 7_200, 0).evresi(), Some(7_200));
        assert_eq!(takvim(HAFTA, 3 * GUN, 0).evresi(), Some(6 * GUN));
        assert_eq!(takvim(SAAT, 421, 9).evresi(), Some(421));
        assert_eq!(Duzen::Aralik { saniye: 91 }.evresi(), None);
    }
}
