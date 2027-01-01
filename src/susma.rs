//! Düzeltildiği söylenen bir hatanın o andan beri görülmemesi şansla açıklanabilir mi?
//!
//! Dakikada bir görülen bir hatanın bir gün susması çok şey söyler, haftada bir görüleninki hiçbir şey. Aradaki
//! hataları bir hesap ayırır. İşaretin anından önceki süre `DILIM` eşit dilime bölünür ve hatanın bunların
//! kaçında görüldüğü sayılır; sonraki süre aynı boydaki dilimlerle ölçülür. Hiçbir şey değişmeseydi, bu kadar
//! dilimde görülen bir hatanın sonra hiç görülmeme ihtimali `stats::one_sided_p_values`tır. Kayıtlar değil
//! dilimler sayıldığı için bir anda gelen yüz kayıt tek bir olaydır.
//!
//! Kanıt ancak dördü birden doğruysa güçlüdür:
//!
//! 1. Bu ihtimal en çok `ANLAMLILIK`tır. Sessizliğin `GECMIS_KATI` katından eskisine bakılmaz: bir aylık bir
//!    logun dilimleri günlerce sürer, bir günlük sessizlik onların yanında hep kısa kalırdı.
//! 2. Hata bu logda daha önce bu kadar uzun susmamıştır.
//! 3. Log, hatanın sustuğu saatleri bir gün önce de içerir: hata yalnızca mesaide görülüyor olabilir.
//! 4. Sessizlik hafta sonuna değiyorsa log bir hafta öncesini de içerir.
//!
//! Hepsi yalnızca "güçlü" demeyi zorlaştırır. Günlerce süren bir olay yine de yanıltabilir: dört günde bir gün
//! görülen bir hata, sustuğu dört günde düzelmiş görünür.

use crate::columns::Summary;
use crate::datetime::DateTime;
use crate::depo::{Aralik, Depo};
use crate::karsilastirma::{ANLAMLILIK, genel};
use crate::rapor::KalipAnalizi;
use crate::stats::one_sided_p_values;

/// İşaretten önceki süre bu kadar dilime bölünür.
const DILIM: usize = 12;
/// Sessizliğin en çok bu kadar katı geçmişe bakılır. Sessizlik o zaman en az 2,4 dilimdir; on iki dilimin on birinde
/// görülmüş bir hatanın bu kadar susma ihtimali en çok %0,6'dır.
const GECMIS_KATI: i64 = 5;
/// Güçlü bir kanıt en az iki ayrı dilimdendir: tek bir olay, sonrası ne kadar uzun olursa olsun tek bir olaydır.
const EN_AZ_DOLU: u32 = 2;
/// En uzun sessizlik, logun süresi bu kadar kutuya bölünerek bulunur.
const KUTU: usize = 1024;
/// Kayıtların üzerinden bir geçişte en çok bu kadar an hesaplanır: satır başına bellek onlarla büyür.
const BIRLIKTE: usize = 8;
/// Bir gün, saniye.
const GUN: i64 = 86_400;

/// Bir andan beri görülmeyen satırlar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Susanlar {
    pub an: DateTime,
    /// Görülmemesi şansla açıklanamayanlar: `KalipAnalizi::satirlar` içindeki sıraları, küçükten büyüğe.
    pub guclu: Vec<usize>,
}

impl Susanlar {
    /// Logun sonrasını da içerdiği her an için. `anlar`: eskiden yeniye.
    pub fn hesapla(depo: &Depo, analiz: &KalipAnalizi, anlar: &[DateTime]) -> Vec<Susanlar> {
        let Some(Aralik { ilk, son, .. }) = depo.aralik() else {
            return Vec::new();
        };
        let log = [ilk, son].map(DateTime::epoch_seconds);
        let son_gorulme = |satir: usize| analiz.satirlar[satir].son.epoch_seconds();
        let icindekiler = &anlar[..anlar.partition_point(|&an| an < son)];
        let mut susanlar: Vec<Susanlar> = (icindekiler.chunks(BIRLIKTE))
            .flat_map(|anlar| anlar.iter().zip(sasirtanlar(depo, analiz, anlar, log)))
            .map(|(&an, mut guclu)| {
                guclu.retain(|&satir| saatleri_biliniyor(son_gorulme(satir), log));
                Susanlar { an, guclu }
            })
            .collect();
        // Bir satırın önceki sessizlikleri hangi andan beri sustuğuna bağlı değildir: bir kez bulunur
        let mut adaylar: Vec<usize> = (susanlar.iter())
            .flat_map(|susanlar| susanlar.guclu.iter().copied())
            .collect();
        adaylar.sort_unstable();
        adaylar.dedup();
        if !adaylar.is_empty() {
            let onceki = onceki_sessizlikler(depo, analiz, &adaylar, log);
            let hic_bu_kadar_susmadi = |satir: &usize| {
                let sira = adaylar.binary_search(satir).expect("aday");
                log[1] - son_gorulme(*satir) >= onceki[sira]
            };
            for susanlar in &mut susanlar {
                susanlar.guclu.retain(hic_bu_kadar_susmadi);
            }
        }
        susanlar
    }
}

/// İşaretin anı, ondan sonra geçen süre ve ondan önce bakılan süre; saniye.
#[derive(Debug, Clone, Copy)]
struct Isaret {
    an: i64,
    sonra: i64,
    once: i64,
}

impl Isaret {
    /// İşaretten bu kadar uzak bir anın dilimi; 64'üncüden sonrası ayırt edilmez.
    fn dilim(self, uzaklik: i64) -> u32 {
        (uzaklik * DILIM as i64 / self.once).min(64) as u32
    }

    /// Sonraki dilimlerin ilk anları, 64'üncüyle birlikte; işaretin kendisi bir dilimde değildir.
    fn sonraki_dilimler(self) -> impl Iterator<Item = i64> {
        let dilim = DILIM as i64;
        (0..=64).map(move |sira| self.an + 1 + (sira * self.once + dilim - 1) / dilim)
    }
}

/// Zaman ekseni, sınırlarından bölünmüş. Art arda gelen kayıtlar çoğunlukla aynı parçadadır.
struct Eksen {
    /// Parçaların ilk anları, küçükten büyüğe; ilki her andan küçüktür.
    sinirlar: Vec<i64>,
    sonuncu: usize,
}

impl Eksen {
    fn new(sinirlar: impl Iterator<Item = i64>) -> Eksen {
        let mut sinirlar: Vec<i64> = std::iter::once(i64::MIN).chain(sinirlar).collect();
        sinirlar.sort_unstable();
        sinirlar.dedup();
        Eksen {
            sinirlar,
            sonuncu: 0,
        }
    }

    /// `an`ın parçası.
    fn parca(&mut self, an: i64) -> usize {
        let sonraki = self.sinirlar.get(self.sonuncu + 1);
        if an < self.sinirlar[self.sonuncu] || sonraki.is_some_and(|&sonraki| an >= sonraki) {
            self.sonuncu = self.sinirlar.partition_point(|&sinir| sinir <= an) - 1;
        }
        self.sonuncu
    }
}

/// Her an için, ondan beri görülmeyen satırlardan yalnızca şansla en çok `ANLAMLILIK` ihtimalle susacak olanlar.
/// `anlar`: logun sonundan önce, eskiden yeniye.
fn sasirtanlar(
    depo: &Depo,
    analiz: &KalipAnalizi,
    anlar: &[DateTime],
    [ilk, son]: [i64; 2],
) -> Vec<Vec<usize>> {
    let isaretler: Vec<Isaret> = (anlar.iter())
        .map(|an| {
            let (an, sonra) = (an.epoch_seconds(), son - an.epoch_seconds());
            let once = (an - ilk).min(GECMIS_KATI * sonra);
            Isaret { an, sonra, once }
        })
        .collect();
    let eskiler = isaretler.partition_point(|isaret| isaret.once <= 0);
    let isaretler = &isaretler[eskiler..];
    let mut bulunan = vec![Vec::new(); eskiler];
    if isaretler.is_empty() {
        return bulunan;
    }
    // Logun hangi dilimlerde bir kaydı var? Eksen her işaretin dilimlerinden bölünür: bir parça hiçbirini aşmaz
    let mut dilimler = Eksen::new((isaretler.iter()).flat_map(|isaret| isaret.sonraki_dilimler()));
    let mut dolu = vec![false; dilimler.sinirlar.len()];
    // Her satırın, işaretlerin iki yanındaki sürelerin her parçasında kaç kaydı var?
    let mut sureler = Eksen::new(
        (isaretler.iter()).flat_map(|isaret| [isaret.an - isaret.once + 1, isaret.an + 1]),
    );
    let sure_sayisi = sureler.sinirlar.len();
    let satir_sayisi = analiz.satirlar.len();
    let mut adetler = vec![0; satir_sayisi * sure_sayisi];
    // Her satırın görüldüğü önceki dilimler, işaret başına birer bit; yalnızca o işaretten beri susanların
    let susma = |satir: usize| {
        let son_gorulme = analiz.satirlar[satir].son.epoch_seconds();
        isaretler.partition_point(|isaret| isaret.an < son_gorulme)
    };
    let susmalar: Vec<usize> = (0..satir_sayisi).map(susma).collect();
    let mut gorulen = vec![0_u16; satir_sayisi * isaretler.len()];
    for kayitlar in depo.kayit_ozetleri() {
        let satir = analiz.alt_grup_satiri[kayitlar.subgroup as usize];
        adetler[satir * sure_sayisi + sureler.parca(kayitlar.min_time)] += kayitlar.count;
        // Çok uzun bir logda bir özetin aradaki kayıtlarının zamanı bilinmez: dilimleri eksik sayılır, hiç fazla değil
        for an in uclari(&kayitlar) {
            dolu[dilimler.parca(an)] = true;
            for (sira, isaret) in isaretler.iter().enumerate().skip(susmalar[satir]) {
                // Logun başını ve işaretin anını birer kayıt belirlemiştir; rastgele düşmeyen o anlar sayılmaz
                let uzaklik = isaret.an - an;
                if uzaklik > 0 && uzaklik < isaret.once {
                    gorulen[satir * isaretler.len() + sira] |= 1 << isaret.dilim(uzaklik);
                }
            }
        }
    }
    bulunan.extend(isaretler.iter().enumerate().map(|(sira, isaret)| {
        // Log yazılmadıysa hatanın görülmemesi bir şey söylemez
        let sonra_dolu = (dilimler.sinirlar.iter().zip(&dolu))
            .filter(|&(&bas, &dolu)| dolu && bas > isaret.an)
            .map(|(&bas, _)| 1_u64.checked_shl(isaret.dilim(bas - isaret.an - 1)))
            .fold(0, |bitler, bit| bitler | bit.unwrap_or(0));
        let arasindakiler = |bas: i64, son: i64| -> Vec<usize> {
            let parca = |an: i64| sureler.sinirlar.partition_point(|&sinir| sinir <= an);
            let parcalar = parca(bas)..parca(son);
            (adetler.chunks(sure_sayisi))
                .map(|adetler| adetler[parcalar.clone()].iter().sum())
                .collect()
        };
        let once = arasindakiler(isaret.an - isaret.once, isaret.an);
        let sonra = arasindakiler(isaret.an, i64::MAX);
        let pay = once_payi(analiz, &[once, sonra], sonra_dolu, *isaret);
        let p_degerleri = one_sided_p_values(DILIM, pay);
        (0..satir_sayisi)
            .filter(|&satir| susmalar[satir] <= sira)
            .filter(|&satir| {
                let dolu = gorulen[satir * isaretler.len() + sira].count_ones();
                dolu >= EN_AZ_DOLU && p_degerleri[dolu as usize] <= ANLAMLILIK
            })
            .collect()
    }));
    bulunan
}

/// Bir özetin en erken ve en geç kaydının zamanları; tek bir zamansa bir kez.
fn uclari(kayitlar: &Summary) -> impl Iterator<Item = i64> {
    let (ilk, son) = (kayitlar.min_time, kayitlar.max_time);
    [Some(ilk), (son != ilk).then_some(son)]
        .into_iter()
        .flatten()
}

/// Öncenin, sonrayla birlikte içindeki payı: süreden ve ölçülebildiyse trafikten bulunanların büyüğü. Sonranın
/// süresinden yalnızca kaydı olan dilimler sayılır.
fn once_payi(
    analiz: &KalipAnalizi,
    [once_adetleri, sonra_adetleri]: &[Vec<usize>; 2],
    sonra_dolu: u64,
    isaret: Isaret,
) -> f64 {
    let uzunluk = isaret.sonra as f64 * DILIM as f64 / isaret.once as f64;
    // Son dilim yarım kalmış olabilir; logun son kaydı onun içindedir
    let tam = uzunluk.min(64.0).floor();
    let bos = (0..tam as u32)
        .filter(|&dilim| sonra_dolu >> dilim & 1 == 0)
        .count();
    let uzunluk = uzunluk.min(64.0) - bos as f64;
    let sure = DILIM as f64 / (DILIM as f64 + uzunluk);
    let (_, trafik) = genel(analiz, once_adetleri, sonra_adetleri, 1.0 - sure);
    trafik.map_or(sure, |(sonranin, _)| sure.max(1.0 - sonranin))
}

/// Log, `son_gorulme`den beri geçen saatleri bir gün önce de içeriyor mu? Arada hafta sonu varsa bir hafta önce de.
fn saatleri_biliniyor(son_gorulme: i64, [ilk, son]: [i64; 2]) -> bool {
    let iceriyor = |sure: i64| son - son_gorulme >= sure || son_gorulme - sure >= ilk;
    // 1 Ocak 1970 perşembeydi
    let hafta_sonu = |gun: i64| (gun + 3).rem_euclid(7) >= 5;
    let gunler = son_gorulme.div_euclid(GUN)..=son.div_euclid(GUN);
    iceriyor(GUN) && (iceriyor(7 * GUN) || !gunler.into_iter().any(hafta_sonu))
}

/// Satırların son kayıtlarından önceki en uzun sessizlikleri, saniye: gerçeğinden kısa değil, en çok iki kutu uzun.
/// Logun başından ilk kaydına kadarki süre de bir sessizliktir.
fn onceki_sessizlikler(
    depo: &Depo,
    analiz: &KalipAnalizi,
    satirlar: &[usize],
    [ilk, son]: [i64; 2],
) -> Vec<i64> {
    let kutu = (son - ilk) / KUTU as i64 + 1;
    let mut sirasi = vec![None; analiz.satirlar.len()];
    for (sira, &satir) in satirlar.iter().enumerate() {
        sirasi[satir] = Some(sira);
    }
    let mut dolu = vec![[0_u64; KUTU / 64]; satirlar.len()];
    for kayitlar in depo.kayit_ozetleri() {
        if let Some(sira) = sirasi[analiz.alt_grup_satiri[kayitlar.subgroup as usize]] {
            for an in uclari(&kayitlar) {
                let yer = ((an - ilk) / kutu) as usize;
                dolu[sira][yer / 64] |= 1 << (yer % 64);
            }
        }
    }
    let en_uzun_bosluk = |dolu: &[u64; KUTU / 64]| {
        let (mut bos, mut en_uzun) = (0, 0);
        for yer in 0..KUTU {
            if dolu[yer / 64] >> (yer % 64) & 1 == 1 {
                en_uzun = en_uzun.max(bos);
                bos = 0;
            } else {
                bos += 1;
            }
        }
        en_uzun
    };
    dolu.iter()
        .map(|dolu| (en_uzun_bosluk(dolu) + 2) * kutu)
        .collect()
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::columns::{Detail, Sizes, Slices};
    use crate::depo::DepoAyarlari;
    use crate::rapor::{RaporAyarlari, kaliplari_cikar};

    /// Dakikalarla bir satır: mesajı, seviyesi, ilk kaydı, sonu (içinde değil) ve kayıtlarının arası.
    type Satir = (&'static str, &'static str, i64, i64, i64);

    const SAAT: i64 = 60;
    const GUNU: i64 = 24 * SAAT;
    const HATA: &str = "Ödeme reddedildi";

    /// On dakikada bir bir INFO kaydı, `bas`tan `son`a.
    fn trafik(bas: i64, son: i64) -> Satir {
        ("Sepet açıldı", "INFO", bas, son + 1, 10)
    }

    /// Satırların logu; 0, `ilk_gun`ün başıdır.
    fn log_metni(ilk_gun: &str, satirlar: &[Satir]) -> String {
        let bas = DateTime::from_record(&format!("{ilk_gun} 00:00:00")).epoch_seconds();
        let mut kayitlar: Vec<(i64, String)> = Vec::new();
        for &(mesaj, seviye, ilk, son, ara) in satirlar {
            for dakika in (ilk..son).step_by(ara as usize) {
                kayitlar.push((dakika, format!("local.{seviye}: {mesaj}\n")));
            }
        }
        kayitlar.sort();
        let satir = |(dakika, gerisi): &(i64, String)| {
            format!(
                "[{}] {gerisi}",
                DateTime::from_epoch_seconds(bas + dakika * 60)
            )
        };
        kayitlar.iter().map(satir).collect()
    }

    /// `isaret`inci dakikadan beri görülmemesi şansla açıklanamayan kalıplar.
    fn guclu(metin: &str, sutunlar: Detail, ilk_gun: &str, isaret: i64) -> Option<Vec<String>> {
        let ayarlar = DepoAyarlari {
            sutunlar,
            ..DepoAyarlari::default()
        };
        let depo = Depo::doldur(ayarlar, metin.as_bytes()).expect("bellekten okuma");
        let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
        let bas = DateTime::from_record(&format!("{ilk_gun} 00:00:00")).epoch_seconds();
        let an = DateTime::from_epoch_seconds(bas + isaret * 60);
        let susanlar = Susanlar::hesapla(&depo, &analiz, &[an]).pop()?;
        assert_eq!(susanlar.an, an);
        let kalip = |&satir: &usize| analiz.satirlar[satir].kalip.clone();
        Some(susanlar.guclu.iter().map(kalip).collect())
    }

    /// 5 Ekim 2026 pazartesi başlayan bir logda `HATA`nın susması şansla açıklanamaz mı?
    fn sasirtir(isaret: i64, satirlar: &[Satir]) -> bool {
        const PAZARTESI: &str = "2026-10-05";
        let metin = log_metni(PAZARTESI, satirlar);
        guclu(&metin, Detail::EveryRecord, PAZARTESI, isaret)
            .expect("log işaretten sonra sürüyor")
            .contains(&HATA.to_owned())
    }

    /// Dokuz gün boyunca saatte bir görülen bir hata onuncu gün susar; iki buçuk günde bir görülen de, ama onunki
    /// bir şey söylemez.
    #[test]
    fn sik_gorulenin_susmasi_sasirtir() {
        const PAZARTESI: &str = "2026-10-05";
        let (isaret, son) = (9 * GUNU, 10 * GUNU);
        let metin = log_metni(
            PAZARTESI,
            &[
                trafik(0, son),
                (HATA, "ERROR", 30, isaret, SAAT),
                ("Stok servisi yavaş", "ERROR", 30, isaret, 60 * SAAT),
                ("Kargo servisi kapalı", "ERROR", 30, son, SAAT),
            ],
        );
        let guclu = |isaret| guclu(&metin, Detail::EveryRecord, PAZARTESI, isaret);
        assert_eq!(guclu(isaret), Some(vec![HATA.to_owned()]));
        // İşaretten sonra kayıt yoksa sınanacak bir şey de yoktur; işaret logdan eskiyse hiçbir satır susmamıştır
        assert_eq!(guclu(son), None);
        assert_eq!(guclu(son + 1), None);
        assert_eq!(guclu(0), Some(Vec::new()));
        assert_eq!(guclu(-5), Some(Vec::new()));
    }

    /// Otuz günlük bir logda da bir günlük sessizlik yeter: dilimler bütün logun değil, son beş günündür.
    #[test]
    fn eski_kayitlar_kaniti_zayiflatmaz() {
        let (isaret, son) = (29 * GUNU, 30 * GUNU);
        let satirlar = |ilk| [trafik(0, son), (HATA, "ERROR", ilk, isaret, SAAT)];
        assert!(sasirtir(isaret, &satirlar(30)));
        // İlk kez görüldüğü güne kadarki süre de bir sessizliktir
        assert!(sasirtir(isaret, &satirlar(20 * SAAT)));
        assert!(!sasirtir(isaret, &satirlar(30 * SAAT)));
    }

    #[test]
    fn daha_once_bu_kadar_sustuysa_sasirtmaz() {
        let (isaret, son) = (9 * GUNU, 10 * GUNU);
        let satirlar = |ara: i64| {
            [
                trafik(0, son),
                (HATA, "ERROR", 30, 2 * GUNU, SAAT),
                (HATA, "ERROR", 2 * GUNU + ara, isaret, SAAT),
            ]
        };
        assert!(sasirtir(isaret, &satirlar(20 * SAAT)));
        assert!(!sasirtir(isaret, &satirlar(28 * SAAT)));

        // Yalnızca mesaide görülen bir hata her akşam susar. Bir saatlik sessizlik için bakılan son beş saatte
        // ise hep görülmüştür
        let aksam = 9 * GUNU + 18 * SAAT;
        let mut satirlar = vec![trafik(0, aksam + SAAT)];
        satirlar.extend((0..=9).map(|gun| {
            let gun = gun * GUNU;
            (HATA, "ERROR", gun + 9 * SAAT, gun + 18 * SAAT, 5)
        }));
        assert!(!sasirtir(aksam, &satirlar));
    }

    /// Yüz kayıt tek bir saatteyse tek bir olaydır: sonrası ne kadar uzun olursa olsun yinelenmeyebilir.
    #[test]
    fn tek_bir_olay_guclu_kanit_degildir() {
        let satirlar = |son| {
            [
                trafik(0, 20 * GUNU),
                (HATA, "ERROR", SAAT, 2 * SAAT, 1),
                (HATA, "ERROR", 20 * SAAT, son, 1),
            ]
        };
        assert!(!sasirtir(GUNU, &satirlar(0)));
        assert!(sasirtir(GUNU, &satirlar(21 * SAAT)));
    }

    /// Sekizde başlayan bir logda akşamüstü susan bir hata yalnızca mesaide görülüyor olabilir.
    #[test]
    fn saatleri_bilinmeyen_sasirtmaz() {
        let satirlar = |bas| {
            [
                trafik(bas, GUNU + 2 * SAAT),
                (HATA, "ERROR", bas + 5, 18 * SAAT, 15),
            ]
        };
        assert!(!sasirtir(18 * SAAT, &satirlar(8 * SAAT)));
        // Log bir önceki akşamı da içeriyor, hata o zaman da görülmüş
        assert!(sasirtir(18 * SAAT, &satirlar(-22 * SAAT)));
    }

    /// Yalnızca hafta içi görülen bir hata cuma akşamı susar. Log bir önceki hafta sonunu içermiyorsa düzeldiği
    /// söylenemez; içeriyorsa hatanın o zaman da sustuğu görülür.
    #[test]
    fn hafta_sonu_susan_sasirtmaz() {
        let (cuma, pazar) = (5 * GUNU, 7 * GUNU);
        let hafta = |bas| (HATA, "ERROR", bas + 30, bas + cuma, SAAT);
        assert!(!sasirtir(cuma, &[trafik(0, pazar), hafta(0)]));
        let once = trafik(-pazar, pazar);
        assert!(!sasirtir(cuma, &[once, hafta(-pazar), hafta(0)]));
        // Bir önceki hafta sonu da görülmüş
        let hep = (HATA, "ERROR", 30 - pazar, cuma, SAAT);
        assert!(sasirtir(cuma, &[once, hep]));
        // Hafta içi iki gün susması için bir hafta beklenmez
        let sali = (HATA, "ERROR", 30, 2 * GUNU, SAAT);
        assert!(sasirtir(2 * GUNU, &[trafik(0, 4 * GUNU), sali]));
    }

    /// Log işaretten hemen sonra kesilip günler sonra bir kayıtla bitiyorsa hata yazılamamış olabilir.
    #[test]
    fn log_yazilmadiysa_sasirtmaz() {
        let (isaret, son) = (3 * GUNU, 4 * GUNU);
        let hata = (HATA, "ERROR", 30, isaret, SAAT);
        assert!(sasirtir(isaret, &[trafik(0, son), hata]));
        let sonuncu = ("Sepet açıldı", "INFO", son, son + 1, 1);
        assert!(!sasirtir(isaret, &[trafik(0, isaret), sonuncu, hata]));
    }

    /// Trafik yirmide birine indiyse hatanın görülme ihtimali de öyledir.
    #[test]
    fn trafik_azaldiysa_sasirtmaz() {
        let (isaret, son) = (3 * GUNU, 4 * GUNU);
        // Trafik en az altı satırdan ölçülür
        const ISLER: [&str; 6] = ["Giriş", "Çıkış", "Arama", "Sepet", "Ödeme", "Kargo"];
        let satirlar = |ara| {
            let once = ISLER.map(|is| (is, "INFO", 0, isaret, 5));
            let sonra = ISLER.map(|is| (is, "INFO", isaret + 1, son, ara));
            let hata = (HATA, "ERROR", 30, isaret, SAAT);
            [&once[..], &sonra, &[hata]].concat()
        };
        assert!(sasirtir(isaret, &satirlar(5)));
        assert!(!sasirtir(isaret, &satirlar(100)));
    }

    /// Her anın sonucu yalnızca kendisine bağlıdır; logun sonundaki ve ondan sonraki anların sonucu yoktur.
    #[test]
    fn anlar_birbirini_etkilemez() {
        let son = 10 * GUNU;
        let metin = log_metni(
            "2026-10-05",
            &[
                trafik(0, son),
                (HATA, "ERROR", 30, 2 * GUNU, SAAT),
                ("Stok servisi yavaş", "ERROR", 30, 9 * GUNU, SAAT),
                ("Kargo servisi kapalı", "ERROR", 30, son, SAAT),
            ],
        );
        let depo = crate::depo::metinden(&metin);
        let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
        let bas = DateTime::from_record("2026-10-05 00:00:00").epoch_seconds();
        // On iki saatte bir: logun başından bir gün sonrasına
        let anlar: Vec<DateTime> = (0..23)
            .map(|sira| DateTime::from_epoch_seconds(bas + sira * 43_200))
            .collect();
        let birlikte = Susanlar::hesapla(&depo, &analiz, &anlar);
        let ayri: Vec<Susanlar> = (anlar.iter())
            .flat_map(|&an| Susanlar::hesapla(&depo, &analiz, &[an]))
            .collect();
        assert_eq!(birlikte, ayri);
        assert!(birlikte.len() > 2 * BIRLIKTE, "{}", birlikte.len());
        // Her anın güçlülerinin baş harfleri: ödeme hatası iki gün, stok hatası dokuz gün sürdü
        let mut guclu = String::new();
        for susanlar in &birlikte {
            let harf = |satir: &usize| analiz.satirlar[*satir].kalip.chars().next().unwrap();
            guclu.extend(susanlar.guclu.iter().map(harf));
            guclu.extend(susanlar.guclu.is_empty().then_some('-'));
        }
        assert_eq!(guclu, "----ÖÖÖÖÖÖÖÖ------S-");
    }

    /// Çok uzun loglarda kayıtların özeti kalır. Kanıt o zaman ancak zayıflar.
    #[test]
    fn ozetlenen_kayitlar_kaniti_guclendirmez() {
        const PAZARTESI: &str = "2026-10-05";
        let (isaret, son) = (9 * GUNU, 10 * GUNU);
        let at = DateTime::from_record("2026-10-14 00:00:01");
        let sutunlar = Detail::Summaries(
            Slices {
                at: Some(crate::datetime::TimePoint::Full(at)),
                ..Slices::default()
            },
            Sizes {
                chunk: 100,
                exact: 2,
                summaries: 1 << 20,
            },
        );
        let mut sayilar = [0, 0];
        for ara in [10, 45, 90, 180, 300, 420, 600, 900] {
            let satirlar = [trafik(0, son), (HATA, "ERROR", 30, isaret, ara)];
            let metin = log_metni(PAZARTESI, &satirlar);
            let [tam, ozetli] = [Detail::EveryRecord, sutunlar]
                .map(|sutunlar| guclu(&metin, sutunlar, PAZARTESI, isaret).unwrap().len());
            assert!(ozetli <= tam, "{ara}");
            sayilar[0] += tam;
            sayilar[1] += ozetli;
        }
        assert_eq!(sayilar, [7, 7]);
    }
}
