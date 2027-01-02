//! Kendi satırı olmayan önemli kayıtlar: raporun başındaki uyarı.
//!
//! Bellek ve kalıp sayısı sınırlıdır. Çok fazla farklı mesaj gelince bazı kayıtlar karışık bir
//! satırda (`KalipSatiri::karisik`) ya da `<OTHER>` satırında (`depo::DIGER`) sayılır. Sayılar
//! tamdır, ama içlerindeki bir CRITICAL tabloda görünmez. Burada ERROR ve üstündeki böyle
//! kayıtlar sayılır: her önemli kaydın ya kendi satırı vardır ya da bu sayıdadır.
//!
//! Sayılar alt gruplardan toplanır: her alt grubun seviyesi tektir, kayıt sayısı ve zamanları
//! tamdır. Okurken yapılan bir iş yoktur, olağan logda rapor çıkarken de yoktur.
//!
//! Uyarının yanında kayıtları ayıracak yol yazar. Seviye filtresi kaydı kümelemeden önce eler:
//! düşük seviyeli bir sel ne yapraklarda ne bellekte yer tutar. Sel önemli kayıtların kendi
//! seviyesindeyse filtre onu elemez; o zaman rapor bunu söyler, işe yaramayacak bir komut
//! önermez (`Yol`).

use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;

use crate::datetime::DateTime;
use crate::depo::Depo;
use crate::kayit::Seviye;
use crate::lang::{self, Lang};
use crate::rapor::{RaporAyarlari, gorunur};

/// Önerilen komutun en uzun hali, bayt: yüzlerce dosya adı raporun başını doldurmasın.
const EN_UZUN_KOMUT: usize = 1_000;

/// Bellek sınırına ulaşıldıysa filtrenin yeteceği en çok alt grup: 512 MB'ta her birine 50 KB düşer.
/// Daha çoksa belleği bu seviyenin kendisi de doldurmuş olabilir.
const EN_COK_ALT_GRUP: usize = 10_000;

/// Bir seviyenin (ERROR) ya da seviye grubunun (CRITICAL ve üstü) kendi satırı olmayan kayıtları.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sayim {
    /// Karışık satırlardakiler ve `<OTHER>` satırındakiler.
    pub karisik: usize,
    pub diger: usize,
    pub ilk: DateTime,
    pub son: DateTime,
}

impl Sayim {
    pub fn adet(&self) -> usize {
        self.karisik + self.diger
    }

    fn ekle(sayim: &mut Option<Sayim>, (karisik, diger): (usize, usize), zaman: [DateTime; 2]) {
        let [ilk, son] = zaman;
        let sayim = sayim.get_or_insert(Sayim {
            karisik: 0,
            diger: 0,
            ilk,
            son,
        });
        sayim.karisik += karisik;
        sayim.diger += diger;
        sayim.ilk = sayim.ilk.min(ilk);
        sayim.son = sayim.son.max(son);
    }
}

/// Kayıtları ayrı satırlarda gösterebilecek bir yol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Yol {
    /// Aynı logu yalnızca bu seviye ve üstüyle okumak. `yeter`: bu seviyede o kadar az farklı mesaj
    /// var ki ne bir yaprak ne bellek dolar; değilse filtreden sonra da ayrılmayanlar kalabilir.
    Filtrele { seviye: Seviye, yeter: bool },
    /// Raporda bu seviyenin altında kayıt yok: seviye filtresi bir şey değiştirmez.
    Daralt { seviye: Seviye },
}

/// ERROR ve üstündeki, kendi satırı olmayan kayıtlar. Hepsinin satırı varsa bu yapı kurulmaz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gorunmeyenler {
    /// CRITICAL, ALERT ve EMERGENCY.
    pub kritik: Option<Sayim>,
    pub hata: Option<Sayim>,
    /// En az bir, en çok iki yol.
    pub yollar: Vec<Yol>,
}

impl Gorunmeyenler {
    /// `gizli`: bu sıradaki alt grubun satırı karışık mı ya da `<OTHER>` mı?
    pub fn bul(
        depo: &Depo,
        yaprak_siniri: usize,
        gizli: impl Fn(usize) -> bool,
    ) -> Option<Gorunmeyenler> {
        let (mut kritik, mut hata) = (None, None);
        for (no, alt) in depo.alt_gruplar().iter().enumerate() {
            if alt.seviye() < Seviye::Error || !gizli(no) {
                continue;
            }
            let sayim = match alt.seviye() {
                Seviye::Error => &mut hata,
                _ => &mut kritik,
            };
            let yeri = match depo.digerinde(alt) {
                true => (0, alt.adet()),
                false => (alt.adet(), 0),
            };
            Sayim::ekle(sayim, yeri, [alt.ilk(), alt.son()]);
        }
        if kritik.is_none() && hata.is_none() {
            return None;
        }
        let yollar = yollar(depo, yaprak_siniri, kritik.is_some(), hata.is_some());
        Some(Gorunmeyenler {
            kritik,
            hata,
            yollar,
        })
    }

    pub fn adet(&self) -> usize {
        let sayimlar = [&self.kritik, &self.hata].into_iter().flatten();
        sayimlar.map(Sayim::adet).sum()
    }

    /// "2 CRITICAL ve üstü kayıt (… → …) ve 41 ERROR kaydının (…) kendi satırı yok; …"
    pub fn cumlesi(&self) -> String {
        let zamani = |sayim: &Sayim| match sayim.ilk == sayim.son {
            true => format!("({})", sayim.ilk),
            false => format!("({} → {})", sayim.ilk, sayim.son),
        };
        let mut sayilar = Vec::new();
        if let Some(sayim) = &self.kritik {
            let adet = lang::counted(
                sayim.adet(),
                "CRITICAL ve üstü kayıt",
                "record of CRITICAL or above",
                "records of CRITICAL or above",
            );
            sayilar.push(format!("{adet} {}", zamani(sayim)));
        }
        if let Some(sayim) = &self.hata {
            let adet = lang::counted(sayim.adet(), "ERROR kaydı", "ERROR record", "ERROR records");
            sayilar.push(format!("{adet} {}", zamani(sayim)));
        }
        let sayimlar = || [&self.kritik, &self.hata].into_iter().flatten();
        let mut yerler = Vec::new();
        if sayimlar().any(|sayim| sayim.karisik > 0) {
            yerler.push(lang::pick("karışık satırlarda", "in mixed rows"));
        }
        if sayimlar().any(|sayim| sayim.diger > 0) {
            yerler.push(lang::pick("<DIGER> satırında", "in the <OTHER> row"));
        }
        let (sayilar, yerler) = (lang::list(&sayilar), lang::list(&yerler));
        match (lang::current(), self.adet()) {
            (Lang::Tr, _) => {
                format!("{sayilar} tabloda ayrı görünmüyor: kendi satırı yok, {yerler} sayıldı")
            }
            (Lang::En, 1) => {
                format!("{sayilar} has no row of its own in the table; it is counted {yerler}")
            }
            (Lang::En, _) => {
                format!(
                    "{sayilar} have no row of their own in the table; they are counted {yerler}"
                )
            }
        }
    }

    /// Yolların anlatımı, seçili dilde. `cagri`: programın çağrılışı; aynen yinelenemiyorsa None.
    /// `listelendi`: mesajları bu çalıştırmada bir dosyaya da yazılıyor mu (`--ayri-yaz`)?
    pub fn oneriler(&self, cagri: Option<&Cagri>, listelendi: bool) -> Vec<Oneri> {
        let oneri = |yol: &Yol| match *yol {
            Yol::Filtrele { seviye, yeter } => {
                let dil = lang::current();
                let komut = cagri.and_then(|cagri| cagri.komut(seviye, dil));
                let once = match komut {
                    Some(_) => lang::pick("Ayrı görmek için: ", "To see them apart: "),
                    None => lang::pick(
                        "Ayrı görmek için aynı komutu, sonuna şunu ekleyerek yeniden çalıştırın: ",
                        "To see them apart, run the same command again with this added at its end: ",
                    ),
                };
                let sonra = match yeter {
                    true => "",
                    false => lang::pick(
                        " (bu seviyede de çok sayıda farklı mesaj var, hepsi ayrılmayabilir)",
                        " (there are many different messages at this level too, some may stay together)",
                    ),
                };
                Oneri {
                    once: once.to_owned(),
                    kod: Some(komut.unwrap_or_else(|| filtre_secenekleri(seviye, dil))),
                    sonra,
                }
            }
            Yol::Daralt { seviye } => {
                let (ad, ilk, son, yaz) = (
                    seviye.ad(),
                    lang::option_name("--baslangic"),
                    lang::option_name("--bitis"),
                    lang::option_name("--ayri-yaz"),
                );
                let once = match (lang::current(), listelendi) {
                    (Lang::Tr, false) => format!(
                        "Seviye filtresi {ad} kayıtlarını ayırmaz: raporda daha düşük seviyeli kayıt yok. Maskeli mesajlarını {yaz} DOSYA bir dosyaya yazar; {ilk} ve {son} ile daha kısa bir aralık da ayırabilir."
                    ),
                    (Lang::Tr, true) => format!(
                        "Seviye filtresi {ad} kayıtlarını ayırmaz: raporda daha düşük seviyeli kayıt yok. Maskeli mesajları {yaz} ile verilen dosyada; {ilk} ve {son} ile daha kısa bir aralık da ayırabilir."
                    ),
                    (Lang::En, false) => format!(
                        "A level filter does not separate the {ad} records: the report has no record below that level. {yaz} FILE writes their masked messages to a file; a shorter time range ({ilk}, {son}) may separate them too."
                    ),
                    (Lang::En, true) => format!(
                        "A level filter does not separate the {ad} records: the report has no record below that level. Their masked messages are in the file given with {yaz}; a shorter time range ({ilk}, {son}) may separate them too."
                    ),
                };
                Oneri {
                    once,
                    kod: None,
                    sonra: "",
                }
            }
        };
        self.yollar.iter().map(oneri).collect()
    }
}

/// Uyarının altındaki bir satır: düz yazı, içinde bir komut, yine düz yazı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Oneri {
    pub once: String,
    pub kod: Option<String>,
    pub sonra: &'static str,
}

/// Görünmeyen kayıtları ayırabilecek yollar. ERROR'u ayırmaya yeten filtre CRITICAL'ı da ayırır:
/// o zaman tek komut yeter.
fn yollar(depo: &Depo, yaprak_siniri: usize, kritik: bool, hata: bool) -> Vec<Yol> {
    let altinda_kayit_var = |seviye: Seviye| {
        (depo.seviye_sayilari().iter()).any(|&(kendi, adet)| kendi < seviye && adet > 0)
    };
    let yol = |seviye: Seviye| match altinda_kayit_var(seviye) {
        true => Yol::Filtrele {
            seviye,
            yeter: filtre_yeter(depo, seviye, yaprak_siniri),
        },
        false => Yol::Daralt { seviye },
    };
    let hata = hata.then(|| yol(Seviye::Error));
    if let Some(yol @ Yol::Filtrele { yeter: true, .. }) = hata {
        return vec![yol];
    }
    let kritik = kritik.then(|| yol(Seviye::Critical));
    kritik.into_iter().chain(hata).collect()
}

/// Yalnızca bu seviye ve üstü okunursa hepsi kendi satırına sığar mı? Farklı maskeli mesajlar bir
/// yaprağı doldurmayacak kadar azsa sığar; mesajı saklanmamış her kayıt başka bir mesaj sayılır.
fn filtre_yeter(depo: &Depo, seviye: Seviye, yaprak_siniri: usize) -> bool {
    let mut saklanan: Vec<usize> = Vec::new();
    let mut saklanmayan = 0;
    for alt in (depo.alt_gruplar().iter()).filter(|alt| alt.seviye() >= seviye) {
        match alt.eksik() {
            true => saklanmayan += alt.adet(),
            false => saklanan.push(alt.maskeli()),
        }
    }
    if depo.eksikler().is_some() && saklanan.len() + saklanmayan > EN_COK_ALT_GRUP {
        return false;
    }
    saklanan.sort_unstable();
    saklanan.dedup();
    saklanan.len() + saklanmayan <= yaprak_siniri
}

/// Filtrenin seçenekleri: `--seviye error --hepsi`. Ayrılan satırlar tablonun sınırına takılmasın.
pub fn filtre_secenekleri(seviye: Seviye, dil: Lang) -> String {
    let (ad, hepsi) = match dil {
        Lang::Tr => ("--seviye", "--hepsi"),
        Lang::En => ("--level", "--all"),
    };
    format!("{ad} {} {hepsi}", seviye.ad().to_ascii_lowercase())
}

/// Programın çağrılışı: aynı logu aynı biçimde yeniden okuyan bir komut bundan kurulur.
///
/// Yalnızca logun nasıl okunduğunu ve satırların nasıl kurulduğunu belirleyen seçenekler yinelenir
/// (`komut_satiri`). Çıktının biçimi, karşılaştırma, hafıza gibi ötekiler yinelenmez: önerilen
/// komut terminale bir tablo yazar ve hiçbir dosyayı değiştirmez.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cagri {
    secenekler: Vec<OsString>,
    dosyalar: Vec<OsString>,
    /// Yazılan yollardan birinde bir klasör var mı?
    klasorlu: bool,
}

/// Yolda klasör de yazılmış mı?
fn klasoru_var(yol: &OsString) -> bool {
    let ayrac = |bayt: &u8| matches!(bayt, b'/' | b'\\' | b':');
    yol.as_encoded_bytes().iter().any(ayrac)
}

impl Cagri {
    /// Seçenek ve ayrı yazıldıysa değeri. `yol`: değeri bir dosyanın yolu mu?
    pub fn secenek(&mut self, argumanlar: &[OsString], yol: bool) {
        self.klasorlu |= yol && argumanlar.iter().any(klasoru_var);
        self.secenekler.extend_from_slice(argumanlar);
    }

    pub fn dosya(&mut self, ad: &OsString) {
        self.klasorlu |= klasoru_var(ad);
        self.dosyalar.push(ad.clone());
    }

    /// Rapor bu çağrıyı yazabilir mi? Güvenli rapor yolu gizler; bir maskenin deseni ise bir
    /// müşterinin adı olabilir, maskesiz bir komut da onun gizlediğini gösterirdi. İçinde
    /// `--gizli-dosya`nın bir değeri geçen bir ad da yazılmaz.
    pub fn yazilabilir(self, ayarlar: &RaporAyarlari) -> Option<Arc<Cagri>> {
        let yazilir = !ayarlar.guvenli
            && ayarlar.maskeler.is_empty()
            && !self.geciyor(|metin| ayarlar.satir_bicimi.gizle(metin) != metin);
        yazilir.then(|| Arc::new(self))
    }

    /// Argümanlardan birinde gizlenecek bir değer var mı?
    pub fn geciyor(&self, gizli: impl Fn(&str) -> bool) -> bool {
        (self.secenekler.iter().chain(&self.dosyalar))
            .any(|arguman| gizli(&arguman.to_string_lossy()))
    }

    /// Yazılan yollardan birinde bir klasör var mı?
    pub fn klasorlu(&self) -> bool {
        self.klasorlu
    }

    /// Aynı log, yalnızca bu seviye ve üstü. Bir argüman kabuğa güvenle yazılamıyorsa (geçersiz
    /// UTF-8, kontrol karakteri, iki türden tırnak) ya da komut çok uzunsa None.
    pub fn komut(&self, seviye: Seviye, dil: Lang) -> Option<String> {
        let mut komut = String::from("veylog");
        let mut ekle = |parca: &str| {
            komut.push(' ');
            komut.push_str(parca);
        };
        for secenek in &self.secenekler {
            ekle(&tirnakla(secenek.to_str()?)?);
        }
        ekle(&filtre_secenekleri(seviye, dil));
        let tireli = |ad: &OsString| ad.as_encoded_bytes().starts_with(b"-");
        if self.dosyalar.iter().any(tireli) {
            ekle("--");
        }
        for dosya in &self.dosyalar {
            ekle(&tirnakla(dosya.to_str()?)?);
        }
        (komut.len() <= EN_UZUN_KOMUT).then_some(komut)
    }
}

/// Bu addaki log, aynı ad verilerek yeniden okunabilir mi? Standart girdi, boru ve aygıt okunamaz;
/// `/dev` ile `/proc`taki adlar (`/dev/stdin`) başka bir çağrıda başka bir şeydir.
pub fn yeniden_okunur(yol: &Path) -> bool {
    yol.as_os_str() != "-"
        && yol.is_file()
        && !(cfg!(unix) && (yol.starts_with("/dev") || yol.starts_with("/proc")))
}

/// Argümanın kabuğa yazılışı: sh ve PowerShell aynı argümanı okur. Öyle bir yazılışı yoksa None.
///
/// Çift tırnağı cmd de tanır, bu yüzden önce o. İçindeki `$` ile ters tırnağı sh ve PowerShell,
/// `!`ı bash, ters bölüyü Unix kabukları yorumlar: onlarda tek tırnak; o komut cmd'de çalışmaz.
fn tirnakla(arguman: &str) -> Option<String> {
    // PowerShell kıvrık tırnakları da tırnak sayar. `\` ile biten bir argümanda kapanan tırnak
    // Windows'ta argümana katılır, içindeki `"` ise kaybolur
    let yazilamaz = |harf: char| matches!(harf, '\u{2018}'..='\u{201e}');
    if arguman.is_empty()
        || arguman.ends_with('\\')
        || arguman.contains(yazilamaz)
        || cfg!(windows) && arguman.contains('"')
        || gorunur(arguman) != arguman
    {
        return None;
    }
    // PowerShell tireyle başlayan bir argümanı noktasından böler
    let tireli = arguman.starts_with('-');
    let olagan =
        |harf: char| harf.is_alphanumeric() || "-_/:+".contains(harf) || (harf == '.' && !tireli);
    if arguman.chars().all(olagan) {
        return Some(arguman.to_owned());
    }
    let tek = arguman.contains(['$', '`', '!', '"']) || cfg!(unix) && arguman.contains('\\');
    match tek {
        false => Some(format!("\"{arguman}\"")),
        true if arguman.contains('\'') => None,
        true => Some(format!("'{arguman}'")),
    }
}

#[cfg(test)]
pub(crate) mod testler {
    use super::*;
    use crate::ani_artis::{ilgisiz_kelime, ilgisiz_sel};
    use crate::depo::{DIGER, DepoAyarlari};
    use crate::komut_satiri::{self, Komut};
    use crate::rapor::{KalipAnalizi, Ozet, RaporAyarlari, kaliplari_cikar, metin_yaz};

    const ORNEK_LOG: &str = include_str!("../ornekler/laravel.log");

    /// Saniyede bir kayıt; `mesaj` saatten sonrasını yazar: `local.ERROR: …`.
    pub(crate) fn satirla(saniye: usize, mesaj: &str) -> String {
        let an = DateTime::from_record("2026-10-24 10:00:00").epoch_seconds() + saniye as i64;
        format!("[{}] local.{mesaj}\n", DateTime::from_epoch_seconds(an))
    }

    /// Hiçbir mesajda başka kelimeyle geçmeyen, `boy` kelimelik bir mesaj.
    pub(crate) fn ilgisiz(no: usize, boy: usize) -> String {
        let kelimeler: Vec<String> = (0..boy)
            .map(|i| ilgisiz_kelime(3_000_000 + no * boy + i))
            .collect();
        kelimeler.join(" ")
    }

    fn cozumle(metin: &str, ayarlar: &RaporAyarlari) -> (Depo, KalipAnalizi) {
        let filtre = &ayarlar.filtre;
        let depo = Depo::doldur(
            DepoAyarlari {
                drain: ayarlar.drain.clone(),
                filtre: (!filtre.bos_mu()).then(|| filtre.coz(None).unwrap()),
                bellek_siniri: ayarlar.bellek_siniri,
                ..DepoAyarlari::default()
            },
            metin.as_bytes(),
        )
        .unwrap();
        let analiz = kaliplari_cikar(&depo, ayarlar);
        (depo, analiz)
    }

    fn sinirli(bellek_siniri: Option<usize>) -> RaporAyarlari {
        RaporAyarlari {
            bellek_siniri,
            ..RaporAyarlari::default()
        }
    }

    /// Önerilen filtreyle okunmuş gibi.
    fn filtreli(ayarlar: &RaporAyarlari, seviye: Seviye) -> RaporAyarlari {
        let mut ayarlar = ayarlar.clone();
        ayarlar.filtre.seviye = Some(seviye);
        ayarlar
    }

    /// Programın bu argümanlarla kurduğu ayarlar, çağrılışıyla; dosyalara bakılmaz.
    fn ayarlari(argumanlar: &[&str]) -> RaporAyarlari {
        let mut cagri = Cagri::default();
        let argumanlar = argumanlar.iter().map(OsString::from);
        let mut rapor = match komut_satiri::ayristir_kaydederek(argumanlar, &mut cagri) {
            Ok(Komut::Ozet(secenekler)) => secenekler.rapor,
            diger => panic!("özet bekleniyordu: {diger:?}"),
        };
        rapor.cagri = cagri.yazilabilir(&rapor);
        rapor
    }

    /// Bu argümanlarla önerilen komut, CRITICAL için.
    fn komutu(argumanlar: &[&str], dil: Lang) -> Option<String> {
        ayarlari(argumanlar).cagri?.komut(Seviye::Critical, dil)
    }

    /// Log metninden ve kayıtların satırlarından, kayıt kayıt: kendi satırı olmayanlar ve olanların
    /// sayısı. İlki CRITICAL ve üstü, ikincisi ERROR.
    fn tek_tek_say(
        metin: &str,
        depo: &Depo,
        analiz: &KalipAnalizi,
    ) -> ([Option<Sayim>; 2], [usize; 2]) {
        let (mut gizli, mut kendi) = ([None; 2], [0; 2]);
        let basliklar = metin.lines().filter(|satir| satir.starts_with("[2026-"));
        let mut kayitlar = depo.kayitlar();
        for baslik in basliklar {
            let (_, alt) = kayitlar.next().unwrap();
            let seviye = baslik[28..].split(':').next().unwrap();
            let sinif = match seviye {
                "CRITICAL" | "ALERT" | "EMERGENCY" => 0,
                "ERROR" => 1,
                _ => continue,
            };
            let satir = &analiz.satirlar[analiz.alt_grup_satiri[alt as usize]];
            let an = DateTime::from_record(&baslik[1..20]);
            let yeri = match satir.kalip == DIGER {
                true => (0, 1),
                false if satir.karisik => (1, 0),
                false => {
                    kendi[sinif] += 1;
                    continue;
                }
            };
            Sayim::ekle(&mut gizli[sinif], yeri, [an, an]);
        }
        assert!(kayitlar.next().is_none());
        (gizli, kendi)
    }

    /// Rastgele bir log: bir seviyede ilgisiz mesajların seli, içinde tekrar eden kalıplar, istisnalı
    /// hatalar ve bir ya da iki kez görülen önemli mesajlar.
    pub(crate) fn rastgele_log(tohum: u64) -> String {
        let mut durum = tohum.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut sayi = |ust: usize| {
            durum ^= durum >> 12;
            durum ^= durum << 25;
            durum ^= durum >> 27;
            (durum.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % ust
        };
        const SEVIYELER: [&str; 6] = ["INFO", "WARNING", "ERROR", "CRITICAL", "ALERT", "EMERGENCY"];
        let sel = SEVIYELER[sayi(4)];
        let boy = [4, 6, 25][sayi(3)];
        let mut metin = String::new();
        for no in 0..2_200 {
            let onemli = SEVIYELER[2 + sayi(4)];
            let mesaj = match sayi(20) {
                0 => format!("{}: Kuyruk {} dolu", SEVIYELER[sayi(6)], sayi(50)),
                1 => format!(
                    "{onemli}: {} {{\"exception\":\"[object] (App\\\\Hata(code: 0): x at /srv/app/A.php:{})\"}}",
                    ilgisiz(50_000 + no, boy),
                    sayi(3)
                ),
                2 => format!("{onemli}: {}", ilgisiz(70_000 + no / 2, boy)),
                _ => format!("{sel}: {}", ilgisiz(no, boy)),
            };
            metin += &satirla(sayi(20_000), &mesaj);
        }
        metin
    }

    #[test]
    fn her_onemli_kayit_ya_kendi_satirinda_ya_uyaridadir() {
        let (mut karisik, mut diger, mut yeten, mut belirsiz) = (0, 0, 0, 0);
        for tohum in 1..=6 {
            let metin = rastgele_log(tohum);
            for sinir in [None, Some(900_000), Some(150_000)] {
                let ayarlar = sinirli(sinir);
                let (depo, analiz) = cozumle(&metin, &ayarlar);
                let (gizli, kendi) = tek_tek_say(&metin, &depo, &analiz);
                let durum = format!("tohum {tohum}, sınır {sinir:?}");
                let gorunmeyenler = analiz.gorunmeyenler.as_ref();
                let bulunan = gorunmeyenler.map_or([None; 2], |uyari| [uyari.kritik, uyari.hata]);
                assert_eq!(bulunan, gizli, "{durum}");
                // Satırdakiler ve uyarıdakiler, seviye tablosundaki toplamlardır
                let toplam = |alt: Seviye, ust: Seviye| -> usize {
                    (depo.seviye_sayilari().iter())
                        .filter(|(seviye, _)| (alt..=ust).contains(seviye))
                        .map(|(_, adet)| adet)
                        .sum()
                };
                let adet = |sira: usize| gizli[sira].map_or(0, |sayim| sayim.adet());
                assert_eq!(
                    [kendi[0] + adet(0), kendi[1] + adet(1)],
                    [
                        toplam(Seviye::Critical, Seviye::Emergency),
                        toplam(Seviye::Error, Seviye::Error)
                    ],
                    "{durum}"
                );

                let Some(uyari) = gorunmeyenler else {
                    continue;
                };
                for sayim in gizli.iter().flatten() {
                    karisik += sayim.karisik;
                    diger += sayim.diger;
                }
                assert!(matches!(uyari.yollar.len(), 1 | 2), "{durum}");
                for yol in &uyari.yollar {
                    let Yol::Filtrele { seviye, yeter } = *yol else {
                        panic!("{durum}: her seviyeden kayıt var");
                    };
                    belirsiz += usize::from(!yeter);
                    if yeter {
                        // Küçük sınır uzun bir selin yerine geçer: filtreyle okurken gerçek sınır
                        let (_, analiz) = cozumle(&metin, &filtreli(&sinirli(None), seviye));
                        assert_eq!(analiz.gorunmeyenler, None, "{durum}");
                        yeten += 1;
                    }
                }
            }
        }
        // Her durum gerçekten sınandı
        let gorulen = [karisik, diger, yeten, belirsiz];
        assert!(karisik > 500 && diger > 1_000, "{gorulen:?}");
        assert!(yeten > 3 && belirsiz > 3, "{gorulen:?}");
    }

    /// Belleği dolduran bir INFO seli ve sonra gelen `adet` farklı hata, her biri iki kez.
    pub(crate) fn dolu_bellek(adet: usize, seviye: &str) -> String {
        let mut metin = String::new();
        for no in 0..700 {
            metin += &satirla(no, &format!("INFO: {}", ilgisiz(no, 40)));
        }
        for no in 0..2 * adet {
            let hata = ilgisiz(10_000 + no % adet, 40);
            metin += &satirla(1_000 + no, &format!("{seviye}: {hata}"));
        }
        metin
    }

    /// 1 MB: seli alır, `dolu_bellek`teki hataların yarısından çoğunu almaz. Hatalar tek başına sığar.
    pub(crate) const DOLU: Option<usize> = Some(1_000_000);

    #[test]
    fn diger_satirindaki_kritikleri_filtre_ayirir() {
        let metin = dolu_bellek(120, "CRITICAL");
        let (_, analiz) = cozumle(&metin, &sinirli(DOLU));
        let uyari = analiz.gorunmeyenler.unwrap();
        let kritik = uyari.kritik.unwrap();
        assert_eq!((kritik.karisik, uyari.hata), (0, None));
        assert!((100..240).contains(&kritik.diger), "{kritik:?}");
        let yol = Yol::Filtrele {
            seviye: Seviye::Critical,
            yeter: true,
        };
        assert_eq!(uyari.yollar, [yol]);

        // Aynı sınırla: selin kayıtları ne bellekte ne yapraklarda yer tutar
        let (_, analiz) = cozumle(&metin, &filtreli(&sinirli(DOLU), Seviye::Critical));
        assert_eq!(analiz.gorunmeyenler, None);
        let adetler: Vec<usize> = analiz.satirlar.iter().map(|satir| satir.adet).collect();
        assert_eq!(adetler, [2; 120]);
    }

    /// Yaprağı dolduran bir INFO seli ve hepsi aynı istisnayla biten farklı hatalar: parmak izi
    /// aynı olduğu için sonradan ayrılmazlar.
    fn istisnali_hatalar(adet: usize) -> String {
        let mut metin = ilgisiz_sel(1_200, "INFO").concat();
        for no in 0..adet {
            let hata = format!(
                "ERROR: {} {{\"exception\":\"[object] (App\\\\Hata(code: 0): x at /srv/app/A.php:9)\"}}",
                ilgisiz(20_000 + no, 6)
            );
            metin += &satirla(2_000 + no, &hata);
        }
        metin
    }

    #[test]
    fn karisik_satirdaki_istisnali_hatalari_filtre_ayirir() {
        let metin = istisnali_hatalar(900);
        let (_, analiz) = cozumle(&metin, &sinirli(None));
        let uyari = analiz.gorunmeyenler.unwrap();
        let hata = uyari.hata.unwrap();
        assert_eq!((hata.diger, uyari.kritik), (0, None));
        assert!(hata.karisik > 300, "{hata:?}");
        let yol = Yol::Filtrele {
            seviye: Seviye::Error,
            yeter: true,
        };
        assert_eq!(uyari.yollar, [yol]);
        let (_, analiz) = cozumle(&metin, &filtreli(&sinirli(None), Seviye::Error));
        assert_eq!(analiz.gorunmeyenler, None);
        assert_eq!(analiz.satirlar.len(), 900);

        // Yaprağın aldığından bir fazlası: hepsinin ayrılacağı söylenmez
        let sinir = RaporAyarlari::default().drain.leaf_limit();
        for (adet, beklenen) in [(sinir, true), (sinir + 1, false)] {
            let metin = istisnali_hatalar(adet);
            let (_, analiz) = cozumle(&metin, &sinirli(None));
            let [Yol::Filtrele { yeter, .. }] = analiz.gorunmeyenler.unwrap().yollar[..] else {
                panic!("filtre önerilmeli");
            };
            assert_eq!(yeter, beklenen, "{adet}");
        }
    }

    #[test]
    fn sel_ayni_seviyedeyse_filtre_onerilmez() {
        let metin = ilgisiz_sel(3_000, "ERROR").concat();
        let (_, analiz) = cozumle(&metin, &sinirli(None));
        let uyari = analiz.gorunmeyenler.clone().unwrap();
        let yol = Yol::Daralt {
            seviye: Seviye::Error,
        };
        assert_eq!(uyari.yollar, [yol]);
        // Filtre gerçekten bir şey değiştirmez
        let (_, filtreyle) = cozumle(&metin, &filtreli(&sinirli(None), Seviye::Error));
        assert_eq!(filtreyle.gorunmeyenler, analiz.gorunmeyenler);

        // Bir INFO kaydı: filtre onu eler, ama sel yerinde kalır
        let metin = satirla(0, "INFO: Kuyruk boş") + &metin;
        let (_, analiz) = cozumle(&metin, &sinirli(None));
        let yol = Yol::Filtrele {
            seviye: Seviye::Error,
            yeter: false,
        };
        assert_eq!(analiz.gorunmeyenler.unwrap().yollar, [yol]);
    }

    #[test]
    fn kritik_ve_hata_ayri_onerilir() {
        // ERROR seli belleği doldurur; CRITICAL'lar ondan sonra gelir ve tek başına sığar
        let metin = dolu_bellek(120, "CRITICAL").replace("local.INFO", "local.ERROR");
        let (_, analiz) = cozumle(&metin, &sinirli(DOLU));
        let uyari = analiz.gorunmeyenler.unwrap();
        assert!(uyari.kritik.is_some() && uyari.hata.is_some());
        let kritik = Yol::Filtrele {
            seviye: Seviye::Critical,
            yeter: true,
        };
        let hata = Yol::Daralt {
            seviye: Seviye::Error,
        };
        assert_eq!(uyari.yollar, [kritik, hata]);
    }

    #[test]
    fn hatayi_ayiran_filtre_kritige_de_yeter() {
        let mut metin = dolu_bellek(60, "CRITICAL");
        for no in 0..60 {
            metin += &satirla(2_000 + no, &format!("ERROR: {}", ilgisiz(20_000 + no, 40)));
        }
        let (_, analiz) = cozumle(&metin, &sinirli(Some(900_000)));
        let uyari = analiz.gorunmeyenler.unwrap();
        assert!(uyari.kritik.is_some() && uyari.hata.is_some(), "{uyari:?}");
        let yol = Yol::Filtrele {
            seviye: Seviye::Error,
            yeter: true,
        };
        assert_eq!(uyari.yollar, [yol]);
    }

    #[test]
    fn bellegi_hatalarin_kendisi_doldurduysa_yetecegi_soylenmez() {
        // Tek mesaj, her kaydı başka bir dosyadan: yaprak dolmaz ama bellek dolar
        for (adet, beklenen) in [(9_000, true), (EN_COK_ALT_GRUP + 1, false)] {
            let mut metin = String::new();
            for no in 0..adet {
                let hata = format!(
                    "ERROR: Ödeme alınamadı {{\"exception\":\"[object] (App\\\\Hata(code: 0): x at /srv/app/{}.php:9)\"}}",
                    ilgisiz(no, 1)
                );
                metin += &satirla(no, &hata);
            }
            // Sel yalnızca sınıra ulaştırır
            for no in 0..700 {
                metin += &satirla(no, &format!("INFO: {}", ilgisiz(1_000 + no, 300)));
            }
            let (depo, _) = cozumle(&metin, &sinirli(Some(2_000 * adet)));
            let hatalar = depo.alt_gruplar().iter();
            let hatalar = hatalar.filter(|alt| alt.seviye() == Seviye::Error && !alt.eksik());
            assert_eq!(hatalar.count(), adet);
            assert!(depo.eksikler().is_some());
            assert_eq!(
                filtre_yeter(&depo, Seviye::Error, 1_000),
                beklenen,
                "{adet}"
            );
        }
    }

    #[test]
    fn her_kaydin_satiri_varsa_uyari_yok() {
        // Tablonun sınırı yüzünden yazılmayan satırlar uyarıya girmez: satırları vardır
        for ilk in [None, Some(1)] {
            let ayarlar = RaporAyarlari {
                ilk,
                ..RaporAyarlari::default()
            };
            let ozet = Ozet::metinden("ornek.log", ORNEK_LOG, &ayarlar).unwrap();
            assert_eq!(ozet.analiz.gorunmeyenler, None);
            assert!(!metni(&ozet).contains("Uyarı"));
        }
        // Karışık satırda yalnızca selin kayıtları var
        let metin = ilgisiz_sel(3_000, "INFO").concat() + &satirla(1, "CRITICAL: Disk dolu");
        let (_, analiz) = cozumle(&metin, &sinirli(None));
        assert!(analiz.karisiklar().is_some());
        assert_eq!(analiz.gorunmeyenler, None);
    }

    fn yazilan(yaz: impl FnOnce(&mut Vec<u8>) -> std::io::Result<()>) -> String {
        let mut cikti = Vec::new();
        yaz(&mut cikti).unwrap();
        String::from_utf8(cikti).unwrap()
    }

    fn metni(ozet: &Ozet) -> String {
        yazilan(|cikti| metin_yaz(cikti, ozet))
    }

    /// `<DIGER>` satırında CRITICAL kayıtlar olan bir raporun ayarları, programın çağrılışıyla.
    fn cagrili(argumanlar: &[&str]) -> RaporAyarlari {
        RaporAyarlari {
            bellek_siniri: DOLU,
            ..ayarlari(argumanlar)
        }
    }

    #[test]
    fn uyari_her_bicimde_iki_dilde() {
        let metin = dolu_bellek(120, "CRITICAL");
        let ayarlar = cagrili(&["--since", "2026-10-24 09:00", "-n", "3", "a & b.log"]);
        let ozet = Ozet::metinden("a & b.log", &metin, &ayarlar).unwrap();
        let kritik = ozet.analiz.gorunmeyenler.as_ref().unwrap().kritik.unwrap();
        let Sayim {
            diger, ilk, son, ..
        } = kritik;
        let komut = "\"2026-10-24 09:00\" --seviye critical --hepsi \"a & b.log\"";

        let duz = metni(&ozet);
        let beklenen = format!(
            "  Uyarı         : {diger} CRITICAL ve üstü kayıt ({ilk} → {son}) tabloda ayrı görünmüyor: \
             kendi satırı yok, <DIGER> satırında sayıldı\n\
             \x20                 Ayrı görmek için: veylog --since {komut}\n  Zaman aralığı : "
        );
        assert!(duz.contains(&beklenen), "{duz}");
        let markdown = yazilan(|cikti| crate::markdown::yaz(cikti, &ozet));
        let beklenen = format!(
            "- **Uyarı:** {diger} CRITICAL ve üstü kayıt ({ilk} → {son}) tabloda ayrı görünmüyor: \
             kendi satırı yok, `<DIGER>` satırında sayıldı\n  \
             - Ayrı görmek için: `veylog --since {komut}`\n"
        );
        assert!(markdown.contains(&beklenen), "{markdown}");
        let html = yazilan(|cikti| crate::html::yaz(cikti, &ozet));
        let beklenen = format!(
            "kendi satırı yok, &lt;DIGER&gt; satırında sayıldı<br>Ayrı görmek için: \
             <code>veylog --since {}</code></dd></div>\n",
            komut.replace('&', "&amp;").replace('"', "&quot;")
        );
        assert!(html.contains(&beklenen), "{html}");

        let _dil = lang::scoped(Lang::En);
        let duz = metni(&ozet);
        let beklenen = format!(
            "  Warning       : {diger} records of CRITICAL or above ({ilk} → {son}) have no row of \
             their own in the table; they are counted in the <OTHER> row\n\
             \x20                 To see them apart: veylog --since \"2026-10-24 09:00\" \
             --level critical --all \"a & b.log\"\n  Time range    : "
        );
        assert!(duz.contains(&beklenen), "{duz}");
    }

    #[test]
    fn json_dilden_bagimsizdir() {
        let metin = dolu_bellek(120, "CRITICAL");
        let ayarlar = cagrili(&["app.log"]);
        let ozet = Ozet::metinden("app.log", &metin, &ayarlar).unwrap();
        let kritik = ozet.analiz.gorunmeyenler.as_ref().unwrap().kritik.unwrap();
        let json = yazilan(|cikti| crate::json::yaz(cikti, &ozet));
        let rapor: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            rapor["patterns"]["without_own_row"],
            serde_json::json!({
                "critical": {
                    "records": kritik.diger,
                    "mixed": 0,
                    "other": kritik.diger,
                    "first": kritik.ilk.to_string(),
                    "last": kritik.son.to_string(),
                },
                "error": null,
                "separate": [{
                    "level": "CRITICAL",
                    "separates": "all",
                    "command": "veylog --level critical --all app.log",
                }],
            })
        );

        // ERROR seli: iki yol, ikincisi bir şey ayırmaz
        let metin = metin.replace("local.INFO", "local.ERROR");
        let ozet = Ozet::metinden("app.log", &metin, &ayarlar).unwrap();
        let json = yazilan(|cikti| crate::json::yaz(cikti, &ozet));
        let rapor: serde_json::Value = serde_json::from_str(&json).unwrap();
        let alan = &rapor["patterns"]["without_own_row"];
        assert!(alan["error"]["records"].as_u64() > Some(0), "{alan}");
        assert_eq!(
            alan["separate"][1],
            serde_json::json!({ "level": "ERROR", "separates": "none", "command": null })
        );
        let olagan = Ozet::metinden("ornek.log", ORNEK_LOG, &ayarlar).unwrap();
        let json = yazilan(|cikti| crate::json::yaz(cikti, &olagan));
        assert!(!json.contains("without_own_row"));
    }

    #[test]
    fn cumle_sayilara_ve_yerlere_gore_degisir() {
        let an = |saat: &str| DateTime::from_record(&format!("2026-10-24 {saat}"));
        let sayim = |karisik, diger, ilk, son| {
            Some(Sayim {
                karisik,
                diger,
                ilk: an(ilk),
                son: an(son),
            })
        };
        let yollar = vec![
            Yol::Filtrele {
                seviye: Seviye::Critical,
                yeter: false,
            },
            Yol::Daralt {
                seviye: Seviye::Error,
            },
        ];
        let ikisi = Gorunmeyenler {
            kritik: sayim(0, 1, "10:00:00", "10:00:00"),
            hata: sayim(40, 2, "10:00:00", "11:30:00"),
            yollar,
        };
        let tek = Gorunmeyenler {
            hata: None,
            ..ikisi.clone()
        };
        assert_eq!(ikisi.adet(), 43);
        assert_eq!(
            ikisi.cumlesi(),
            "1 CRITICAL ve üstü kayıt (2026-10-24 10:00:00) ve 42 ERROR kaydı (2026-10-24 10:00:00 → 2026-10-24 11:30:00) tabloda ayrı görünmüyor: kendi satırı yok, karışık satırlarda ve <DIGER> satırında sayıldı"
        );
        let satirlari = |listelendi: bool| -> Vec<String> {
            (ikisi.oneriler(None, listelendi).into_iter())
                .map(|Oneri { once, kod, sonra }| once + &kod.unwrap_or_default() + sonra)
                .collect()
        };
        assert_eq!(
            satirlari(false),
            [
                "Ayrı görmek için aynı komutu, sonuna şunu ekleyerek yeniden çalıştırın: --seviye critical --hepsi (bu seviyede de çok sayıda farklı mesaj var, hepsi ayrılmayabilir)",
                "Seviye filtresi ERROR kayıtlarını ayırmaz: raporda daha düşük seviyeli kayıt yok. Maskeli mesajlarını --ayri-yaz DOSYA bir dosyaya yazar; --baslangic ve --bitis ile daha kısa bir aralık da ayırabilir."
            ]
        );
        assert!(satirlari(true)[1].ends_with(
            "yok. Maskeli mesajları --ayri-yaz ile verilen dosyada; --baslangic ve --bitis ile daha kısa bir aralık da ayırabilir."
        ));
        let _dil = lang::scoped(Lang::En);
        assert_eq!(
            tek.cumlesi(),
            "1 record of CRITICAL or above (2026-10-24 10:00:00) has no row of its own in the table; it is counted in the <OTHER> row"
        );
        assert_eq!(
            ikisi.cumlesi(),
            "1 record of CRITICAL or above (2026-10-24 10:00:00) and 42 ERROR records (2026-10-24 10:00:00 → 2026-10-24 11:30:00) have no row of their own in the table; they are counted in mixed rows and in the <OTHER> row"
        );
        assert_eq!(
            satirlari(false),
            [
                "To see them apart, run the same command again with this added at its end: --level critical --all (there are many different messages at this level too, some may stay together)",
                "A level filter does not separate the ERROR records: the report has no record below that level. --write-unshown FILE writes their masked messages to a file; a shorter time range (--since, --until) may separate them too."
            ]
        );
        assert!(satirlari(true)[1].ends_with(
            "level. Their masked messages are in the file given with --write-unshown; a shorter time range (--since, --until) may separate them too."
        ));
    }

    #[test]
    fn komut_ayni_logu_ayni_bicimde_okur() {
        let windows = cfg!(windows);
        let desen = r"^\[(?<time>[^\]]+)\] (?<level>\w+): (?<message>.*)$";
        let desenli = format!("veylog --pattern '{desen}' --level critical --all app.log");
        for (argumanlar, beklenen) in [
            (&["app.log"][..], "veylog --level critical --all app.log"),
            // Seviye, satır sınırı ve çıktının biçimi yeniden verilir ya da bırakılır
            (
                &["-n", "5", "--level", "info", "app.log", "--format=json"],
                "veylog --level critical --all app.log",
            ),
            (
                &["--tui", "--last", "2h", "app.log"],
                "veylog --last 2h --level critical --all app.log",
            ),
            (
                &[
                    "--watch",
                    "--interval",
                    "5s",
                    "--timezone",
                    "+03:00",
                    "app.log",
                ],
                "veylog --timezone +03:00 --level critical --all app.log",
            ),
            (
                &[
                    "--spikes",
                    "1",
                    "--periodic",
                    "--quality",
                    "-k",
                    "12:00",
                    "app.log",
                ],
                "veylog --level critical --all app.log",
            ),
            (
                &[
                    "--memory",
                    "hafiza.json",
                    "--fail-on",
                    "new",
                    "app.log",
                    "-k",
                    "12:00",
                ],
                "veylog --level critical --all app.log",
            ),
            // Ayrı ve bitişik yazılmış değerler; PowerShell tireli bir argümanı noktasından böler
            (
                &[
                    "--since",
                    "2026-10-24 09:00",
                    "--bitiş=2026-10-24 12:00",
                    "app.log",
                ],
                "veylog --since \"2026-10-24 09:00\" \"--bitiş=2026-10-24 12:00\" --level critical --all app.log",
            ),
            (
                &[
                    "-e",
                    "0.5",
                    "--threshold=0.6",
                    "-s",
                    "count",
                    "--location",
                    "line",
                    "--lang",
                    "en",
                    "app.log",
                ],
                "veylog -e 0.5 \"--threshold=0.6\" -s count --location line --lang en --level critical --all app.log",
            ),
            (&["--pattern", desen, "app.log"], &desenli),
            // Komut ilk raporun gizlediği değerleri göstermesin
            (
                &[
                    "--secrets-file",
                    "../.env",
                    "app.log",
                    "--gizli-dosya=b.env",
                ],
                "veylog --secrets-file ../.env \"--gizli-dosya=b.env\" --level critical --all app.log",
            ),
            // Dosyalar yazıldıkları gibi: joker karakterleri kabuk değil veylog açar
            (
                &["web/a b.log", "-n", "5", "logs/*.log"],
                "veylog --level critical --all \"web/a b.log\" \"logs/*.log\"",
            ),
            (
                &["--", "-eski.log", "app.log"],
                "veylog --level critical --all -- \"-eski.log\" app.log",
            ),
            (
                &["müşteri/günlük.log"],
                "veylog --level critical --all müşteri/günlük.log",
            ),
            (
                &["o'brien.log"],
                "veylog --level critical --all \"o'brien.log\"",
            ),
            (&["$ev`!.log"], "veylog --level critical --all '$ev`!.log'"),
            (
                &[r"C:\log\app.log"],
                if windows {
                    r#"veylog --level critical --all "C:\log\app.log""#
                } else {
                    r"veylog --level critical --all 'C:\log\app.log'"
                },
            ),
        ] {
            let komut = komutu(argumanlar, Lang::En);
            assert_eq!(komut.as_deref(), Some(beklenen), "{argumanlar:?}");
        }
        assert_eq!(
            komutu(&["--since", "10:00", "app.log"], Lang::Tr).unwrap(),
            "veylog --since 10:00 --seviye critical --hepsi app.log"
        );
    }

    #[test]
    fn yazilamayan_komut_onerilmez() {
        let uzun = "u".repeat(EN_UZUN_KOMUT);
        for argumanlar in [
            // Kabukların farklı okuduğu, terminalde görünmeyen ya da çok uzun adlar
            &["a'$b.log"][..],
            &["a\u{1b}[31m.log"],
            &["a\nb.log"],
            &["a\u{202e}b.log"],
            &["a\u{201d}b.log"],
            &["log\\"],
            &[&uzun],
            // Maskenin deseni bir müşterinin adı olabilir; güvenli rapor yolu gizler
            &["--mask", "MUSTERI=Ahmet", "app.log"],
            &["--safe", "app.log"],
        ] {
            assert_eq!(komutu(argumanlar, Lang::En), None, "{argumanlar:?}");
        }
        // Adında gizli bir değer geçen bir dosya
        for (ad, yazilir) in [("kiraz-bahcesi.log", false), ("app.log", true)] {
            let mut ayarlar = RaporAyarlari::default();
            let degerler = crate::gizli::metinden("DB_PASSWORD=kiraz-bahcesi");
            ayarlar.satir_bicimi = ayarlar.satir_bicimi.gizleyen(degerler);
            let mut cagri = Cagri::default();
            cagri.dosya(&ad.into());
            assert_eq!(cagri.yazilabilir(&ayarlar).is_some(), yazilir, "{ad}");
        }
        // Adındaki değeri log adıyla yazıyor
        for (ad, yazilir) in [("kiraz-2024.log", false), ("app.log", true)] {
            let mut cagri = Cagri::default();
            cagri.dosya(&ad.into());
            let ayarlar = RaporAyarlari {
                cagri: Some(Arc::new(cagri)),
                ..RaporAyarlari::default()
            };
            let log = satirla(0, "INFO: password=kiraz-2024 yazıldı");
            let ozet = Ozet::metinden("log", &log, &ayarlar).unwrap();
            assert_eq!(ozet.ayarlar.cagri.is_some(), yazilir, "{ad}");
        }
        let tirnakli = komutu(&["a\"b.log"], Lang::En);
        assert_eq!(tirnakli.is_none(), cfg!(windows), "{tirnakli:?}");
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            let mut cagri = Cagri::default();
            cagri.dosya(&OsString::from_vec(b"a\xff.log".to_vec()));
            assert_eq!(cagri.komut(Seviye::Error, Lang::En), None);
        }
    }

    #[test]
    fn yalniz_dosyalar_yeniden_okunur() {
        for (yol, beklenen) in [
            ("Cargo.toml", true),
            ("-", false),
            ("src", false),
            ("olmayan.log", false),
            ("/dev/null", false),
        ] {
            assert_eq!(yeniden_okunur(Path::new(yol)), beklenen, "{yol}");
        }
    }

    #[test]
    fn paylasilan_bicimler_klasoru_yazmaz() {
        let metin = dolu_bellek(120, "CRITICAL");
        let html = |argumanlar: &[&str]| {
            let yol = argumanlar.last().unwrap();
            let ozet = Ozet::metinden(yol, &metin, &cagrili(argumanlar)).unwrap();
            yazilan(|cikti| crate::html::yaz(cikti, &ozet))
        };
        // HTML dosyanın yalnızca adını yazar (`rapor::dosya_adi`)
        for yol in ["/home/zeynepk/app.log", r"C:\Users\zeynepk\app.log"] {
            let html = html(&[yol]);
            assert!(!html.contains("zeynepk"), "{yol}");
            assert!(
                html.contains("<code>--seviye critical --hepsi</code>"),
                "{yol}"
            );
        }
        let env = html(&["--gizli-dosya", "/home/zeynepk/.env", "app.log"]);
        assert!(!env.contains("zeynepk"));
        assert!(
            html(&["app.log"]).contains("<code>veylog --seviye critical --hepsi app.log</code>")
        );
    }
}
