//! `<OTHER>` satırının içinden örnekler: bellek sınırından sonra hiçbir yere sığmayan kayıtlar
//! neydi?
//!
//! Bu kayıtların mesajları saklanmaz; hepsi tek satırda sayılır. Burada her seviye için en çok
//! `YER` mesaj türü izlenir ve rapor bunlardan `GOSTERILEN` kadarını yazar.
//!
//! **Tür.** İstisna sınıfı, kelime sayısı ve ilk `EN_COK_BOY` baytındaki kelimelerinin en az yarısı
//! aynı olan mesajlar. Farklı kelimelerin yerine `<*>` yazılır; bir türün kelimelerinin en az yarısı
//! bu yüzden hep durur.
//!
//! **Yer açma.** Yerlerin en az `YENILERE` kadarı bir kez görülmüş türlerindir. Yer kalmadığında,
//! onlar bundan çoksa en eskileri silinir: hep değişen bir sel, tekrar eden hataların yerini alamaz.
//! Değilse tekrar etmişlerin en az görüleni, eşitlerde en uzun zamandır görülmeyeni silinir: sonradan
//! başlayan bir hata, eskiden iki kez görülmüş türler yüzünden dışarıda kalmaz. Bir türün korunması
//! için ikinci kaydının, birincinin ardından gelen `YENILERE` yeni türden önce gelmesi yeter; seyrek
//! gelen birkaç kayıt bu yüzden kaçabilir.
//!
//! **Sayı.** Türün sayısı, izlenmeye başladığından beri ona katılan kayıtlardır. Seviyede hiçbir tür
//! silinmediyse tamdır; silindiyse türün önceki kayıtları unutulmuş olabilir ve sayı bir alt
//! sınırdır (`tam`).
//!
//! **Bellek.** Loga bağlı değildir: `YER` × seviye × (`EN_COK_BOY` + sınıf + kelime yerleri), en çok
//! birkaç MB. Bütçeye (`butce`) bu yüzden katılmaz. **Süre.** Kayıt başına, aynı uzunluktaki en çok
//! `YER` türün kelime özetleriyle karşılaştırma; yalnızca bu satıra düşen kayıtlarda.
//!
//! Yalnızca maskelenmiş metin saklanır, kalıplar gibi. Güvenli raporda o metinde listedeki
//! kelimelerden başkası yoktur; sınıf adı verilmez.

use std::mem;

use crate::datetime::DateTime;
use crate::filtre::CozulmusFiltre;
use crate::kayit::Seviye;

/// Her seviyede izlenen tür sayısı.
const YER: usize = 64;

/// Yerlerin bu kadarı her zaman bir kez görülmüş türlere kalır.
const YENILERE: usize = YER / 2;

/// Raporun satırda gösterdiği tür sayısı.
pub const GOSTERILEN: usize = 5;

/// Bir türün saklanan metninin en büyük boyu, bayt olarak. Sınıf adı için de geçerlidir.
const EN_COK_BOY: usize = 400;

/// `<OTHER>` satırındaki bir mesaj türü.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tanik {
    pub seviye: Seviye,
    /// Maskelenmiş mesajı; kayıtlarında değişen kelimelerin yerinde `<*>`. Uzunsa kısaltılmıştır.
    pub kalip: String,
    /// İstisnasının sınıfı.
    pub sinif: Option<String>,
    pub adet: usize,
    /// Sayı tam mı? Değilse en az bu kadardır.
    pub tam: bool,
}

/// Bir mesajın karşılaştırılan parçaları. Bellek ayırmamak için yeniden kullanılır.
#[derive(Debug, Clone, Default)]
struct Parcalar {
    /// Saklanan kelimeler, aralarında birer boşlukla.
    metin: String,
    /// Kelimelerin `metin`deki yeri; `JOKER`: türün kayıtlarında değişen kelime.
    yerler: Vec<(u32, u32)>,
    /// Kelimelerin özetleri: karşılaştırma bunlarladır. Jokerinki hiçbir kelimeninkine eşit değildir.
    ozetler: Vec<u64>,
    /// İlk kelimelerin özetlerinin birer baytı, ön eleme için: joker ve boş yerler 0, kelimeler değil.
    izler: [u8; IZ],
    /// Mesajın bütün kelimeleri: saklanmayanlarla birlikte.
    kelime_sayisi: usize,
    sinif: Option<String>,
    /// Kelime sayılarının ve sınıfın özeti: başka olan mesajlar aynı türden değildir.
    bicim: u64,
}

const JOKER: (u32, u32) = (0, 0);
const JOKER_OZETI: u64 = 0;

/// Ön elemede bakılan kelime sayısı.
const IZ: usize = 32;

/// FNV-1a. Çakışma yalnızca bir mesajı benzemediği bir türe katar; değişen kelimeleri yine `<*>`
/// olur, çünkü `kat` metinlere bakar.
fn ozet(bas: u64, metin: &str) -> u64 {
    let karistir = |ozet: u64, bayt: &u8| (ozet ^ u64::from(*bayt)).wrapping_mul(0x0100_0000_01b3);
    // Tek sayı: `JOKER_OZETI` olamaz
    metin.as_bytes().iter().fold(bas, karistir) | 1
}

const OZET_BASI: u64 = 0xcbf2_9ce4_8422_2325;

impl Parcalar {
    fn doldur(&mut self, maskeli: &str, sinif: Option<&str>) {
        self.metin.clear();
        self.yerler.clear();
        self.ozetler.clear();
        self.izler = [0; IZ];
        self.kelime_sayisi = 0;
        for kelime in maskeli.split_whitespace() {
            // Sığmayan ilk kelimeden sonrası saklanmaz; ilk kelimenin başı hep saklanır
            if self.yerler.len() == self.kelime_sayisi {
                let kelime = match self.kelime_sayisi {
                    0 => basi(kelime),
                    _ => kelime,
                };
                if self.metin.len() + kelime.len() < EN_COK_BOY || self.kelime_sayisi == 0 {
                    if !self.metin.is_empty() {
                        self.metin.push(' ');
                    }
                    // Sığar: metin en çok `EN_COK_BOY` bayttır
                    let bas = self.metin.len() as u32;
                    self.metin.push_str(kelime);
                    self.yerler.push((bas, self.metin.len() as u32));
                    let ozet = ozet(OZET_BASI, kelime);
                    if let Some(iz) = self.izler.get_mut(self.ozetler.len()) {
                        *iz = (ozet >> 56) as u8 | 1;
                    }
                    self.ozetler.push(ozet);
                }
            }
            self.kelime_sayisi += 1;
        }
        let sinif = sinif.map(basi);
        self.bicim = ozet(OZET_BASI ^ self.kelime_sayisi as u64, sinif.unwrap_or(" "))
            .wrapping_add(self.yerler.len() as u64);
        match (&mut self.sinif, sinif) {
            (Some(eski), Some(yeni)) => {
                eski.clear();
                eski.push_str(yeni);
            }
            (eski, yeni) => *eski = yeni.map(str::to_owned),
        }
    }

    fn kelime(&self, (bas, son): (u32, u32)) -> &str {
        &self.metin[bas as usize..son as usize]
    }

    /// Mesajla aynı olan kelimelerin sayısı; mesaj bu türden değilse None.
    fn benzerlik(&self, mesaj: &Parcalar) -> Option<usize> {
        if self.bicim != mesaj.bicim || self.ozetler.len() != mesaj.ozetler.len() {
            return None;
        }
        // Ön eleme: aynı kelimelerin izi de aynıdır, yani ilk `IZ` kelimeden en çok bu kadarı aynı
        // olabilir. Ötekilerin hepsi aynı olsa da yarıya ulaşılmıyorsa tek tek bakılmaz
        let boy = self.ozetler.len();
        let iz_ayni = self.izler.iter().zip(&mesaj.izler);
        let iz_ayni: u8 = iz_ayni.map(|(bu, o)| u8::from(bu == o)).sum();
        let bos = IZ.saturating_sub(boy);
        if (usize::from(iz_ayni) - bos + boy.saturating_sub(IZ)) * 2 < boy {
            return None;
        }
        let ciftler = || self.ozetler.iter().zip(&mesaj.ozetler);
        let ayni: usize = ciftler().map(|(bu, o)| usize::from(bu == o)).sum();
        if ayni * 2 < self.ozetler.len() {
            return None;
        }
        // Yer tutucular neyin yazıldığını söylemez: `<NUM> silindi` ile `<NUM> eklendi` başkadır
        let anlamli = || {
            ciftler()
                .zip(&mesaj.yerler)
                .any(|((bu, o), &yer)| bu == o && !mesaj.kelime(yer).starts_with('<'))
        };
        (ayni == self.ozetler.len() || anlamli()).then_some(ayni)
    }

    /// Mesajda başka olan kelimeler joker olur.
    fn kat(&mut self, mesaj: &Parcalar) {
        for no in 0..self.yerler.len() {
            let ayni = self.kelime(self.yerler[no]) == mesaj.kelime(mesaj.yerler[no]);
            if !ayni {
                self.yerler[no] = JOKER;
                self.ozetler[no] = JOKER_OZETI;
                if let Some(iz) = self.izler.get_mut(no) {
                    *iz = 0;
                }
            }
        }
    }

    fn kalip(&self) -> String {
        let mut kalip = String::with_capacity(self.metin.len() + 8);
        for &yer in &self.yerler {
            if !kalip.is_empty() {
                kalip.push(' ');
            }
            kalip.push_str(if yer == JOKER {
                "<*>"
            } else {
                self.kelime(yer)
            });
        }
        if self.yerler.len() < self.kelime_sayisi {
            kalip.push_str(" …");
        }
        kalip
    }
}

/// İzlenen bir tür.
#[derive(Debug, Clone)]
struct Tur {
    parcalar: Parcalar,
    adet: usize,
    tam: bool,
    ilk: DateTime,
    son: DateTime,
    /// Son kaydının sırası: eşitlerde hangisi silinecek?
    son_sira: usize,
}

/// Metnin en çok `EN_COK_BOY` baytlık başı.
fn basi(metin: &str) -> &str {
    let mut son = metin.len().min(EN_COK_BOY);
    while !metin.is_char_boundary(son) {
        son -= 1;
    }
    &metin[..son]
}

/// Bir seviyede izlenen türler.
#[derive(Debug, Clone, Default)]
struct SeviyeTurleri {
    turler: Vec<Tur>,
    /// Yer açmak için bir tür silindi mi? Sonra gelenlerin sayısı tam sayılmaz.
    silindi: bool,
}

/// `<OTHER>` satırının izlenen mesaj türleri.
#[derive(Debug, Clone, Default)]
pub struct Taniklar {
    /// `Seviye`nin sırasıyla.
    seviyeler: [SeviyeTurleri; 8],
    /// Gelen kayıt sayısı.
    sira: usize,
    /// Gelen mesajın parçaları.
    mesaj: Parcalar,
}

impl Taniklar {
    /// Satıra düşen bir kayıt. `maskeli`: rapora yazılabilecek mesajı.
    pub fn ekle(&mut self, maskeli: &str, sinif: Option<&str>, seviye: Seviye, zaman: DateTime) {
        self.sira += 1;
        let mesaj = &mut self.mesaj;
        mesaj.doldur(maskeli, sinif);
        let SeviyeTurleri { turler, silindi } = &mut self.seviyeler[seviye as usize];
        // En benzeri; eşitlerde listede önce geleni
        let mut en_iyi: Option<(usize, usize)> = None;
        for (no, tur) in turler.iter().enumerate() {
            if let Some(ayni) = tur.parcalar.benzerlik(mesaj)
                && en_iyi.is_none_or(|(onceki, _)| ayni > onceki)
            {
                en_iyi = Some((ayni, no));
            }
        }
        if let Some((_, no)) = en_iyi {
            let tur = &mut turler[no];
            tur.parcalar.kat(mesaj);
            tur.adet += 1;
            tur.ilk = tur.ilk.min(zaman);
            tur.son = tur.son.max(zaman);
            tur.son_sira = self.sira;
            return;
        }
        *silindi = *silindi || turler.len() == YER;
        let mut yeni = Tur {
            parcalar: Parcalar::default(),
            adet: 1,
            tam: !*silindi,
            ilk: zaman,
            son: zaman,
            son_sira: self.sira,
        };
        if turler.len() < YER {
            yeni.parcalar = mesaj.clone();
            turler.push(yeni);
            return;
        }
        // Bir kez görülmüşler payından çok yer tutuyorsa onlardan biri, değilse tekrar etmişlerden
        let yeniler = turler.iter().filter(|tur| tur.adet == 1).count();
        let yeniden = yeniler >= YENILERE;
        let silinecek = turler
            .iter_mut()
            .filter(|tur| (tur.adet == 1) == yeniden)
            .min_by_key(|tur| (tur.adet, tur.son_sira))
            .expect("iki türden biri hep vardır");
        // Silinenin belleği sonraki mesajda kullanılır
        mem::swap(&mut yeni.parcalar, mesaj);
        *mesaj = mem::replace(silinecek, yeni).parcalar;
    }

    /// Yalnızca filtreye uyan kayıtların türleri (canlı izlemede zaman penceresi). Kayıtlarının bir
    /// kısmı pencerenin dışında kalan bir türün penceredeki sayısı bilinmez: o tür alınmaz.
    pub fn pencere(&self, filtre: &CozulmusFiltre) -> Taniklar {
        let mut pencere = self.clone();
        for (seviye, turler) in Seviye::HEPSI.into_iter().zip(&mut pencere.seviyeler) {
            let icinde = |zaman: DateTime| filtre.gecer(zaman.epoch_seconds(), seviye);
            turler
                .turler
                .retain(|tur| icinde(tur.ilk) && icinde(tur.son));
        }
        pencere
    }

    /// Raporda gösterilecek türler, çok görülenden aza. Önce her seviyenin en çok görüleni alınır,
    /// önemli seviyeden başlayarak; kalan yerler en çok görülenlerindir. Binlerce ERROR arasındaki
    /// tek bir CRITICAL böylece listeden düşmez.
    pub fn sec(&self) -> Vec<Tanik> {
        let mut birinciler: Vec<(Seviye, &Tur)> = Vec::new();
        let mut kalanlar: Vec<(Seviye, &Tur)> = Vec::new();
        for (seviye, SeviyeTurleri { turler, .. }) in
            Seviye::HEPSI.into_iter().zip(&self.seviyeler).rev()
        {
            let mut turler: Vec<&Tur> = turler.iter().collect();
            turler.sort_by_key(|tur| (usize::MAX - tur.adet, tur.son_sira));
            let mut turler = turler.into_iter().map(|tur| (seviye, tur));
            birinciler.extend(turler.next());
            kalanlar.extend(turler);
        }
        // `sort_by_key` sırayı korur: eşitlerde önemli seviye önde kalır
        kalanlar.sort_by_key(|(_, tur)| usize::MAX - tur.adet);
        let mut secilen = birinciler;
        secilen.extend(kalanlar);
        secilen.truncate(GOSTERILEN);
        secilen.sort_by_key(|(_, tur)| usize::MAX - tur.adet);
        secilen
            .into_iter()
            .map(|(seviye, tur)| Tanik {
                seviye,
                kalip: tur.parcalar.kalip(),
                sinif: tur.parcalar.sinif.clone(),
                adet: tur.adet,
                tam: tur.tam,
            })
            .collect()
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::filtre::Filtre;

    fn an(saniye: i64) -> DateTime {
        DateTime::from_epoch_seconds(1_790_000_000 + saniye)
    }

    fn kelime(sayi: usize) -> String {
        let mut kalan = (sayi * 7_654_321 + 11) % 26usize.pow(5);
        let mut kelime = String::new();
        for _ in 0..5 {
            kelime.push(char::from(b'a' + (kalan % 26) as u8));
            kalan /= 26;
        }
        kelime
    }

    /// Hiçbiri birbirine benzemeyen mesajlar.
    fn sel_mesaji(sira: usize) -> String {
        let kelimeler = (0..4).map(|i| kelime(sira * 4 + i));
        kelimeler.collect::<Vec<_>>().join(" ")
    }

    /// ERROR mesajları, saniyede bir.
    fn hatalar<'m>(mesajlar: impl IntoIterator<Item = &'m str>) -> Taniklar {
        let mut taniklar = Taniklar::default();
        for (sira, mesaj) in mesajlar.into_iter().enumerate() {
            taniklar.ekle(mesaj, None, Seviye::Error, an(sira as i64));
        }
        taniklar
    }

    fn secilenler(taniklar: &Taniklar) -> Vec<(String, usize, bool)> {
        let secilen = taniklar.sec().into_iter();
        secilen.map(|t| (t.kalip, t.adet, t.tam)).collect()
    }

    #[test]
    fn benzer_mesajlar_tek_turdur() {
        let taniklar = hatalar([
            "Kupon yaz20 geçersiz",
            "Disk doldu",
            "Kupon kis30 geçersiz",
            "<NUM> silindi",
            "Kupon bahar geçersiz",
            // Ortak kelime yalnızca bir yer tutucu: başka bir tür
            "<NUM> eklendi",
            "Disk doldu",
            // Uzunluğu başka
            "Kupon geçersiz",
        ]);
        let beklenen = [
            ("Kupon <*> geçersiz", 3),
            ("Disk doldu", 2),
            ("<NUM> silindi", 1),
            ("<NUM> eklendi", 1),
            ("Kupon geçersiz", 1),
        ];
        let beklenen = beklenen.map(|(kalip, adet)| (kalip.to_owned(), adet, true));
        assert_eq!(secilenler(&taniklar), beklenen);
    }

    #[test]
    fn on_eleme_benzer_turu_atlamaz() {
        // Az sayıda kelimeden kurulmuş, her uzunlukta mesajlar: jokerli türlerle karşılaştırılır
        let mut durum = 5u32;
        let mut sayi = |ust: u32| {
            durum = durum.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (durum >> 16) % ust
        };
        let (mut benzer, mut baska) = (0, 0);
        for _ in 0..20_000 {
            let boy = 1 + sayi(48);
            let [mut tur, ikinci, mesaj] = [(); 3].map(|()| {
                let kelimeler = (0..boy).map(|yer| match sayi(4) {
                    0 => format!("k{}", sayi(50)),
                    _ => format!("s{yer}"),
                });
                let mut parcalar = Parcalar::default();
                parcalar.doldur(&kelimeler.collect::<Vec<_>>().join(" "), None);
                parcalar
            });
            if sayi(2) == 0 {
                tur.kat(&ikinci);
            }
            let ayni = (0..tur.yerler.len())
                .filter(|&no| tur.yerler[no] != JOKER)
                .filter(|&no| tur.kelime(tur.yerler[no]) == mesaj.kelime(mesaj.yerler[no]))
                .count();
            let beklenen = (ayni * 2 >= tur.yerler.len()).then_some(ayni);
            assert_eq!(
                tur.benzerlik(&mesaj),
                beklenen,
                "{} / {}",
                tur.kalip(),
                mesaj.metin
            );
            match beklenen {
                Some(_) => benzer += 1,
                None => baska += 1,
            }
        }
        assert!(benzer > 2_000 && baska > 2_000, "{benzer} {baska}");
    }

    #[test]
    fn istisna_sinifi_baska_olan_baska_turdur() {
        let mut taniklar = Taniklar::default();
        for sinif in [Some("App\\A"), Some("App\\B"), None, Some("App\\A")] {
            taniklar.ekle("Hata", sinif, Seviye::Error, an(0));
        }
        let secilen = taniklar.sec();
        let secilen: Vec<_> = (secilen.iter())
            .map(|tanik| (tanik.sinif.as_deref(), tanik.adet))
            .collect();
        assert_eq!(
            secilen,
            [(Some("App\\A"), 2), (Some("App\\B"), 1), (None, 1)]
        );
    }

    #[test]
    fn seldeki_tekrar_eden_hatalar_gorunur() {
        // 20 000 farklı mesaj arasında: logun her yerine dağılmış 100 kayıt, art arda 3 kayıt ve
        // her mesajı iki kez gelen, bütün yerleri tekrar etmiş türlerle dolduran bir bölüm
        let mut mesajlar = Vec::new();
        let mut durum = 7u32;
        for sira in 0..20_000 {
            let mesaj = sel_mesaji(sira);
            if sira < 5_000 {
                mesajlar.push(mesaj.clone());
            }
            mesajlar.push(mesaj);
            durum = durum.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if (durum >> 16) % 200 == 0 {
                mesajlar.push(format!("Kupon {} geçersiz", kelime(sira)));
            }
            if (12_000..12_003).contains(&sira) {
                mesajlar.push(format!("Ödeme servisi yanıt vermiyor: {}", kelime(sira)));
            }
        }
        let taniklar = hatalar(mesajlar.iter().map(String::as_str));
        let secilen = secilenler(&taniklar);
        assert_eq!(secilen.len(), GOSTERILEN);
        let (kalip, adet, tam) = &secilen[0];
        assert_eq!(kalip, "Kupon <*> geçersiz");
        // Baştaki birkaç kaydı unutulmuş olabilir
        let gelen = mesajlar.iter().filter(|m| m.starts_with("Kupon")).count();
        assert!((gelen / 2..=gelen).contains(adet) && !tam, "{adet}/{gelen}");
        assert_eq!(
            secilen[1],
            ("Ödeme servisi yanıt vermiyor: <*>".to_owned(), 3, false)
        );
    }

    #[test]
    fn onemli_seviyenin_tek_kaydi_listeden_dusmez() {
        let mut taniklar = Taniklar::default();
        for sira in 0..20_000 {
            // On ayrı tür, hepsi çok görülür
            let tur = format!("{0} {0} {0}", kelime(sira % 10));
            taniklar.ekle(&tur, None, Seviye::Error, an(0));
            if sira == 9_000 {
                taniklar.ekle("Veritabanı kapandı", None, Seviye::Critical, an(0));
            }
        }
        let secilen = taniklar.sec();
        assert_eq!(secilen.len(), GOSTERILEN);
        let son = secilen.last().unwrap();
        assert_eq!((son.seviye, son.adet), (Seviye::Critical, 1));
        assert_eq!(son.kalip, "Veritabanı kapandı");
        assert!(son.tam && secilen[..4].iter().all(|tanik| tanik.adet == 2_000));
    }

    #[test]
    fn bellek_kayit_sayisiyla_ve_mesaj_boyuyla_buyumez() {
        let mut taniklar = Taniklar::default();
        // Boşluksuz tek kelime, çok kelime, çok baytlı harfler
        let dolgular = [
            "x".repeat(60_000),
            "ab ".repeat(20_000),
            "ş ".repeat(20_000),
        ];
        for sira in 0..600 {
            let mesaj = format!("{} {}", kelime(sira), dolgular[sira % 3]);
            let mesaj = if sira % 4 == 0 {
                mesaj.replace(' ', "")
            } else {
                mesaj
            };
            let sinif = kelime(sira).repeat(200);
            for seviye in Seviye::HEPSI {
                taniklar.ekle(&mesaj, Some(&sinif), seviye, an(0));
            }
        }
        for SeviyeTurleri { turler, .. } in &taniklar.seviyeler {
            assert_eq!(turler.len(), YER);
            for tur in turler {
                let Parcalar { metin, sinif, .. } = &tur.parcalar;
                assert!(metin.len() <= EN_COK_BOY);
                assert!(sinif.as_ref().is_some_and(|s| s.len() <= EN_COK_BOY));
            }
        }
        // Kısaltılan mesaj sonunda belli olur
        let uzun = hatalar(["Sorgu ".repeat(500).trim_end(), "", &"ş".repeat(300)]);
        let secilen = uzun.sec();
        assert!(
            secilen[0].kalip.ends_with("Sorgu …"),
            "{}",
            secilen[0].kalip
        );
        assert_eq!(secilen[1].kalip, "");
        assert_eq!(secilen[2].kalip, "ş".repeat(200));
    }

    #[test]
    fn pencerede_sayisi_bilinmeyen_tur_yoktur() {
        // Disk 0–3. saniyelerde, Kupon 2–5. saniyelerde, Kuyruk 4. saniyede
        let mut taniklar = hatalar(["Disk doldu", "Disk doldu", "Kupon a b", "Disk doldu"]);
        taniklar.ekle("Kuyruk durdu", None, Seviye::Error, an(4));
        taniklar.ekle("Kupon a b", None, Seviye::Error, an(5));
        let pencere = |saniye| {
            let filtre = Filtre {
                son: Some(saniye),
                ..Filtre::default()
            };
            secilenler(&taniklar.pencere(&filtre.coz_bos_olabilir(Some(an(5)))))
                .into_iter()
                .map(|(kalip, ..)| kalip)
                .collect::<Vec<_>>()
        };
        assert_eq!(pencere(100), ["Disk doldu", "Kupon a b", "Kuyruk durdu"]);
        assert_eq!(pencere(4), ["Kupon a b", "Kuyruk durdu"]);
        assert_eq!(pencere(2), ["Kuyruk durdu"]);
    }
}
