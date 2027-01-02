//! Kendi satırı olmayan önemli kayıtların maskeli listesi, kullanıcının adını verdiği dosyada
//! (`--ayri-yaz`).
//!
//! Uyarı (`gorunmeyen`) böyle kayıtları sayar; burada mesajları da yazılır. Log bunun için ikinci kez
//! okunmaz:
//!
//! - Karışık satırlardaki mesajlar depodadır: okuma bitince sayıları ve zamanlarıyla yazılır.
//! - Bellek sınırından sonra gelip mesajı saklanmayan kayıtlar geldikleri anda yazılır (`kayit`).
//!   Hangilerinin olduğu sonradan bulunamazdı: bir mesajın sığıp sığmadığı o anki belleğe bağlıdır.
//!
//! Boru da bu yüzden dosya gibidir: logun bir kopyası hiçbir yere yazılmaz, diske yalnızca istenen
//! dosya ve içine yalnızca maskeli mesajlar girer. Okurken değişen bir log da listeyi bozamaz.
//!
//! Logdan öğrenilen gizli değerler (`ogrenme`) listede de gizlenir. Bir değer, geçtiği mesaj dosyaya
//! yazıldıktan sonra öğrenilebilir: okuma bitince yazılmış satırlar yerlerinde yeniden gizlenir
//! (`yerinde_gizle`).
//!
//! Dosya baştan oluşturulur: yazılamayacağı uzun bir okumadan önce anlaşılır. İlk satırı bitene kadar
//! listenin bitmediğini söyler, bitince yerine sonucu yazılır: yarıda kalan bir dosya tam görünmez.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::TAMPON;
use crate::datetime::DateTime;
use crate::depo::Depo;
use crate::gorunmeyen::Sayim;
use crate::kayit::Seviye;
use crate::lang::{self, Lang};
use crate::ogrenme::{Gizleyici, Ornekte};
use crate::rapor::{KalipAnalizi, gorunur};

/// Dosyanın en büyük boyu, bayt: her hatası farklı, çok büyük bir log diski doldurmasın.
const SINIR: u64 = 1 << 30;
/// Okunurken gelen mesajlar bu kadar bayta kadar bellekte bekler: aynı mesajın kayıtları bir satırda
/// toplanır, mesajları az olan bir listenin tamamı sıralı yazılır.
const BEKLEYEN_SINIRI: usize = 8 << 20;
/// Bekleyen bir mesajın metninden başka kapladığı yer, yaklaşık.
const BEKLEYEN_PAYI: usize = 150;
/// Dosyanın başında sonuca ayrılan yer, bayt: satırlar yazılırken daha bilinmez.
const BASLIK_BOYU: usize = 768;

/// Yazılmakta olan liste. Bitmeden düşürülürse dosyayı siler.
#[derive(Debug)]
pub struct AyriListe {
    yol: PathBuf,
    /// Liste bitince ya da bir yazma hatasında None.
    dosya: Option<BufWriter<File>>,
    sinir: u64,
    bayt: u64,
    satir: usize,
    bekleyen: Bekleyenler,
    bekleyen_siniri: usize,
    /// Okunurken yazılan satırlardan mesajı sınırda kesilmiş olanların sıraları.
    kesikler: Vec<usize>,
    siniflar: [Sinif; 2],
    durum: Durum,
}

#[derive(Debug)]
enum Durum {
    Yaziliyor,
    Bitti(Sonuc),
    Hata(io::Error),
}

/// CRITICAL ve üstünün ya da ERROR'un yazılanları.
#[derive(Debug, Default)]
struct Sinif {
    yazilan: usize,
    /// Dosyanın sınırından sonra gelenler ve ilkiyle sonuncusunun zamanı.
    sigmayan: Option<(usize, DateTime, DateTime)>,
    /// Bir satırı sığmadı: daha kısa olan sonrakiler de yazılmaz, liste bir yerde durur.
    durdu: bool,
}

/// Biten bir listenin sayıları.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sonuc {
    /// Raporun saydığı, kendi satırı olmayan kayıtlar.
    beklenen: usize,
    yazilan: usize,
    satir: usize,
    /// Dosyanın sınırı yüzünden yazılmayanlar.
    sigmayan: usize,
    /// Yazılanlardan raporda sonradan bir satırı olanlar.
    fazla: usize,
    sinir: u64,
}

/// Dosyanın bir satırı.
#[derive(Debug, Clone, Copy)]
struct Satir<'a> {
    seviye: Seviye,
    mesaj: &'a str,
    /// Kayıtların kendi mesajı saklanmadı: `mesaj` onlara benzeyen bir mesajdır.
    benzer: bool,
    /// Öğrenilen değerler `mesaj`da nasıl aranacak?
    ornekte: Ornekte,
    adet: usize,
    ilk: DateTime,
    son: DateTime,
}

fn sinif(seviye: Seviye) -> usize {
    usize::from(seviye == Seviye::Error)
}

impl AyriListe {
    /// Dosyayı oluşturur. Bu adda bir dosya, klasör ya da bağlantı varsa `AlreadyExists`.
    pub fn ac(yol: &Path) -> io::Result<AyriListe> {
        // Windows, gösterdiği dosya olmayan bir bağlantıyı izleyip dosyayı orada oluşturur
        if fs::symlink_metadata(yol).is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let mut secenekler = OpenOptions::new();
        secenekler.read(true).write(true).create_new(true);
        // Mesajlar maskeli de olsa kişisel bilgi içerebilir: Unix'te yalnızca sahibi okur
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut secenekler, 0o600);
        let mut liste = AyriListe::dosyaya(yol, secenekler.open(yol)?, SINIR);
        match std::mem::replace(&mut liste.durum, Durum::Yaziliyor) {
            Durum::Hata(hata) => Err(hata),
            _ => Ok(liste),
        }
    }

    fn dosyaya(yol: &Path, dosya: File, sinir: u64) -> AyriListe {
        let mut liste = AyriListe {
            yol: yol.to_owned(),
            dosya: Some(BufWriter::with_capacity(TAMPON, dosya)),
            sinir,
            bayt: 0,
            satir: 0,
            bekleyen: Bekleyenler::default(),
            bekleyen_siniri: BEKLEYEN_SINIRI,
            kesikler: Vec::new(),
            siniflar: [Sinif::default(), Sinif::default()],
            durum: Durum::Yaziliyor,
        };
        liste.yaz(&basligi(None));
        // Hemen diske: durdurulan program boş bir dosya bırakmasın, dolu disk okumadan önce anlaşılsın
        let sonuc = liste.dosya.as_mut().map_or(Ok(()), BufWriter::flush);
        liste.hataya_bak(sonuc);
        liste
    }

    /// Mesajı saklanmayacak bir kayıt. Maskeli mesajı şimdi alınır. `kesik`: kendisi sınırda kesilmiş mi?
    pub fn kayit(&mut self, seviye: Seviye, maskeli: &str, zaman: DateTime, kesik: bool) {
        if self.dosya.is_none() {
            return;
        }
        self.bekleyen.ekle(seviye, maskeli, zaman, kesik);
        if self.bekleyen.bayt > self.bekleyen_siniri {
            let bekleyen = std::mem::take(&mut self.bekleyen);
            for satir in bekleyen.satirlari() {
                self.satiri_yaz(&satir, true);
            }
        }
    }

    /// Okuma bitti: kalan mesajları yazar, başlığa sonucu koyar. `analiz`: bu deponun satırları.
    pub fn bitir(&mut self, depo: &Depo, analiz: &KalipAnalizi) {
        let bekleyen = std::mem::take(&mut self.bekleyen);
        let gizleyici = depo.gizleyici();
        let gizlenenler: Vec<Option<String>>;
        let mut satirlar: Vec<Satir<'_>> = bekleyen.satirlari().collect();
        if analiz.gorunmeyenler.is_some() {
            satirlar.extend(saklananlar(depo, analiz, gizleyici.as_deref()));
        }
        if let Some(gizleyici) = &gizleyici {
            self.yazilanlari_gizle(gizleyici);
            gizlenenler = (satirlar.iter())
                .map(|satir| gizlenmisi(gizleyici, satir.mesaj, satir.ornekte))
                .collect();
            for (satir, gizlenen) in satirlar.iter_mut().zip(&gizlenenler) {
                satir.mesaj = gizlenen.as_deref().unwrap_or(satir.mesaj);
            }
        }
        birlestir(&mut satirlar);
        self.siniflar[sinif(Seviye::Error)].durdu = false;
        let benzer = satirlar.iter().any(|satir| satir.benzer);
        for satir in &satirlar {
            self.satiri_yaz(satir, false);
        }

        let sayimlar = (analiz.gorunmeyenler.as_ref())
            .map_or([None; 2], |uyari| [uyari.kritik, uyari.hata])
            .map(|sayim| sayim.as_ref().map_or(0, Sayim::adet));
        let mut sonuc = Sonuc {
            beklenen: sayimlar.iter().sum(),
            yazilan: 0,
            satir: self.satir,
            sigmayan: 0,
            fazla: 0,
            sinir: self.sinir,
        };
        for (sinif, beklenen) in self.siniflar.iter().zip(sayimlar) {
            let sigmayan = sinif.sigmayan.map_or(0, |(adet, ..)| adet);
            sonuc.yazilan += sinif.yazilan;
            sonuc.sigmayan += sigmayan;
            sonuc.fazla += (sinif.yazilan + sigmayan).saturating_sub(beklenen);
        }
        let kalanlar = self.durma_satirlari();
        self.yaz(&kalanlar);
        self.kapat(&basligi(Some((&sonuc, benzer))));
        if matches!(self.durum, Durum::Yaziliyor) {
            self.durum = Durum::Bitti(sonuc);
        }
    }

    /// Okunurken yazılmış satırlarda da öğrenilen değerleri gizler.
    fn yazilanlari_gizle(&mut self, gizleyici: &Gizleyici) {
        let Some(dosya) = self.dosya.as_mut().filter(|_| self.satir > 0) else {
            return;
        };
        let sonuc = (dosya.flush())
            .and_then(|()| yerinde_gizle(dosya.get_mut(), gizleyici, &self.kesikler))
            .map(|bayt| self.bayt = bayt);
        self.hataya_bak(sonuc);
    }

    /// Sınıra gelindiyse listenin sonundaki not: neyin yazılmadığı.
    fn durma_satirlari(&self) -> String {
        let mut metin = String::new();
        let adlar = [
            lang::pick("CRITICAL ve üstü", "CRITICAL and above"),
            Seviye::Error.ad(),
        ];
        for (sinif, ad) in self.siniflar.iter().zip(adlar) {
            let Some((adet, ilk, son)) = sinif.sigmayan else {
                continue;
            };
            let sinir = boy(self.sinir);
            metin += &match lang::current() {
                Lang::Tr => format!(
                    "# BURADA DURDU ({ad}): dosya {sinir} sınırına geldi, {adet} kayıt daha yazılmadı ({ilk} → {son}).\n"
                ),
                Lang::En => format!(
                    "# STOPPED HERE ({ad}): the file reached its limit of {sinir}, {} ({ilk} → {son}).\n",
                    lang::counted(
                        adet,
                        "",
                        "more record is not written",
                        "more records are not written"
                    )
                ),
            };
        }
        metin
    }

    /// Bir satırı sınıra sığıyorsa yazar. `okunurken`: okuma bitmeden.
    fn satiri_yaz(&mut self, satir: &Satir<'_>, okunurken: bool) {
        let no = sinif(satir.seviye);
        // Önemliler son bayta kadar; ERROR'lar onlara yer bırakır. Okunurken gelen ERROR'lar da okuma
        // bitince yazılacak, daha çok görülmüş olanlara
        let yer = match (satir.seviye > Seviye::Error, okunurken) {
            (true, _) => self.sinir,
            (false, true) => self.sinir / 2,
            (false, false) => self.sinir - self.sinir / 8,
        };
        let metin = satir.metni();
        let sinif = &mut self.siniflar[no];
        sinif.durdu |= self.bayt + metin.len() as u64 > yer;
        if sinif.durdu {
            let (adet, ilk, son) = sinif.sigmayan.unwrap_or((0, satir.ilk, satir.son));
            sinif.sigmayan = Some((adet + satir.adet, ilk.min(satir.ilk), son.max(satir.son)));
            return;
        }
        sinif.yazilan += satir.adet;
        if okunurken && satir.ornekte.kesik() {
            self.kesikler.push(self.satir);
        }
        self.satir += 1;
        self.yaz(&metin);
    }

    fn yaz(&mut self, metin: &str) {
        self.bayt += metin.len() as u64;
        let sonuc = (self.dosya.as_mut()).map_or(Ok(()), |dosya| dosya.write_all(metin.as_bytes()));
        self.hataya_bak(sonuc);
    }

    /// Yazılanlar diske ulaştıktan sonra başlığı değiştirir ve dosyayı kapatır.
    fn kapat(&mut self, baslik: &str) {
        let Some(mut dosya) = self.dosya.take() else {
            return;
        };
        let sonuc = (|| {
            dosya.flush()?;
            dosya.get_ref().sync_all()?;
            dosya.seek(SeekFrom::Start(0))?;
            dosya.write_all(baslik.as_bytes())?;
            dosya.flush()?;
            dosya.get_ref().sync_all()
        })();
        drop(dosya);
        self.hataya_bak(sonuc);
    }

    /// Yazılamayan bir liste silinir; rapor yine çıkar, hata ondan sonra bildirilir.
    fn hataya_bak(&mut self, sonuc: io::Result<()>) {
        if let Err(hata) = sonuc {
            self.durum = Durum::Hata(hata);
            self.sil();
        }
    }

    fn sil(&mut self) {
        // Önce kapat: Windows açık bir dosyayı silmeyebilir. Tampondakiler yazılmadan bırakılır
        if let Some(dosya) = self.dosya.take() {
            drop(dosya.into_parts().0);
        }
        // Bir kez: silindikten sonra bu adla başkasının oluşturduğu bir dosyaya dokunulmaz
        let _ = fs::remove_file(std::mem::take(&mut self.yol));
    }

    /// Rapor yazılmayacak: biten liste de silinir.
    pub fn vazgec(mut self) {
        self.durum = Durum::Yaziliyor;
    }

    /// Standart hataya yazılacak not; liste yazılamadıysa nedeni. `yol`: dosyanın gösterilen adı.
    pub fn notu(mut self, yol: &str) -> io::Result<String> {
        match std::mem::replace(&mut self.durum, Durum::Yaziliyor) {
            Durum::Bitti(sonuc) => {
                self.durum = Durum::Bitti(sonuc);
                Ok(sonuc.notu(yol))
            }
            Durum::Hata(hata) => Err(hata),
            Durum::Yaziliyor => unreachable!("liste raporla birlikte biter"),
        }
    }
}

impl Drop for AyriListe {
    fn drop(&mut self) {
        if matches!(self.durum, Durum::Yaziliyor) {
            self.sil();
        }
    }
}

/// Mesajın öğrenilen değerleri gizlenmiş hali; içinde yoklarsa None.
fn gizlenmisi(gizleyici: &Gizleyici, mesaj: &str, ornekte: Ornekte) -> Option<String> {
    let gizlenen = gizleyici.maskeliyi_gizle(mesaj, ornekte);
    (gizlenen != mesaj).then_some(gizlenen)
}

/// Başlıktan sonraki satırların mesajlarında öğrenilen değerleri gizler, dosyanın yeni boyunu döndürür.
/// Başka bir dosya oluşturmaz: değişen satırlar okunmuş yerin üzerine yazılır. Uzayan bir satırın
/// sığmayan sonu bellekte bekler. `kesikler`: mesajı kesik satırların sıraları, küçükten büyüğe.
fn yerinde_gizle(dosya: &mut File, gizleyici: &Gizleyici, kesikler: &[usize]) -> io::Result<u64> {
    let (mut okunan, mut yazilan) = (BASLIK_BOYU as u64, BASLIK_BOYU as u64);
    let (mut girdi, mut cikti) = (Vec::new(), Vec::new());
    let mut kesikler = kesikler.iter().peekable();
    let mut no = 0;
    // Baştaki boya kadar: kendi yazdığını okuyan bir döngü diski doldurana kadar bitmezdi
    let son = dosya.metadata()?.len();
    loop {
        dosya.seek(SeekFrom::Start(okunan))?;
        let boy = Read::by_ref(dosya)
            .take(son.saturating_sub(okunan).min(TAMPON as u64))
            .read_to_end(&mut girdi)?;
        okunan += boy as u64;
        let tam = (girdi.iter().rposition(|&bayt| bayt == b'\n')).map_or(0, |yer| yer + 1);
        let satirlar = std::str::from_utf8(&girdi[..tam])
            .map_err(|hata| io::Error::new(io::ErrorKind::InvalidData, hata))?;
        for satir in satirlar.split_inclusive('\n') {
            let kesik = kesikler.next_if_eq(&&no).is_some();
            cikti.extend_from_slice(satiri_gizle(satir, gizleyici, kesik).as_bytes());
            no += 1;
        }
        girdi.drain(..tam);
        // Daha okunmamış bir bayt ezilmez
        let yer = match boy {
            0 => cikti.len(),
            _ => cikti.len().min((okunan - yazilan) as usize),
        };
        dosya.seek(SeekFrom::Start(yazilan))?;
        dosya.write_all(&cikti[..yer])?;
        cikti.drain(..yer);
        yazilan += yer as u64;
        if boy == 0 {
            dosya.set_len(yazilan)?;
            return Ok(yazilan);
        }
    }
}

/// Yazılmış bir satır, mesajında öğrenilen değerler gizlenmiş olarak.
fn satiri_gizle<'s>(satir: &'s str, gizleyici: &Gizleyici, kesik: bool) -> Cow<'s, str> {
    let Some((yer, _)) = satir.match_indices('\t').nth(3) else {
        return Cow::Borrowed(satir);
    };
    let (sutunlar, mesaj) = satir.split_at(yer + 1);
    let mesaj = lang::stored_placeholders(mesaj.trim_end_matches('\n'));
    match gizlenmisi(gizleyici, &mesaj, Ornekte::orneksiz(kesik)) {
        Some(mesaj) => Cow::Owned(format!("{sutunlar}{}\n", lang::placeholders(&mesaj))),
        None => Cow::Borrowed(satir),
    }
}

/// Aynı mesajın istisnası farklı alt gruplarını ve hâlâ bekleyen kayıtlarını tek satır yapar; satırları
/// yazılacakları sıraya koyar.
fn birlestir(satirlar: &mut Vec<Satir<'_>>) {
    satirlar.sort_unstable_by_key(|satir| (satir.mesaj, satir.seviye, satir.benzer));
    satirlar.dedup_by(|sonraki, satir| {
        let ayni = (satir.mesaj, satir.seviye, satir.benzer)
            == (sonraki.mesaj, sonraki.seviye, sonraki.benzer);
        if ayni {
            satir.adet += sonraki.adet;
            satir.ilk = satir.ilk.min(sonraki.ilk);
            satir.son = satir.son.max(sonraki.son);
        }
        ayni
    });
    // Önemliden önemsize, sonra çok görülenden aza; eşitler geldikleri sırada
    satirlar.sort_by(|a, b| {
        (b.seviye, b.adet, a.ilk, a.mesaj).cmp(&(a.seviye, a.adet, b.ilk, b.mesaj))
    });
}

/// Mesajları depoda olan, kendi satırı olmayan önemli kayıtlar. Okunurken aktarılanlar dışında hepsi.
fn saklananlar<'a>(
    depo: &'a Depo,
    analiz: &'a KalipAnalizi,
    gizleyici: Option<&'a Gizleyici>,
) -> impl Iterator<Item = Satir<'a>> {
    let gruplar = depo.alt_gruplar().iter().zip(&analiz.alt_grup_satiri);
    let diger = (gruplar.clone())
        .find(|(alt, _)| depo.digerinde(alt))
        .map(|(_, &satir)| satir);
    gruplar
        .filter(move |&(alt, &satir)| {
            alt.seviye() >= Seviye::Error
                && !alt.aktarildi()
                && (analiz.satirlar[satir].karisik || diger == Some(satir))
        })
        .map(move |(alt, _)| Satir {
            seviye: alt.seviye(),
            mesaj: depo.maskeli_mesaj(alt.maskeli()),
            benzer: alt.eksik(),
            ornekte: gizleyici.map_or_else(Ornekte::default, |g| g.ornegi_gizle(alt.ornek()).1),
            adet: alt.adet(),
            ilk: alt.ilk(),
            son: alt.son(),
        })
}

impl Satir<'_> {
    /// Sekmeyle ayrılmış sütunlar. Sekme ve satır sonu mesajda sembol olur: kayıt satırdan taşamaz.
    fn metni(&self) -> String {
        let mesaj = lang::placeholders(self.mesaj);
        let mesaj = gorunur(&mesaj);
        let on = match mesaj.chars().next() {
            _ if self.benzer => "≈ ",
            // Tablo programları böyle başlayan bir hücreyi formül sayıp çalıştırır
            Some('=' | '+' | '-' | '@') => "'",
            _ => "",
        };
        format!(
            "{}\t{}\t{}\t{}\t{on}{mesaj}\n",
            self.seviye.ad(),
            self.adet,
            self.ilk,
            self.son
        )
    }
}

/// Okunurken gelen, daha yazılmamış mesajlar; ilk geldikleri sırada.
#[derive(Debug, Default)]
struct Bekleyenler {
    satirlar: Vec<Bekleyen>,
    /// Mesajın `satirlar`daki yeri, `Seviye`nin sırasıyla her seviye için.
    yeri: [HashMap<Rc<str>, usize>; 8],
    bayt: usize,
}

#[derive(Debug)]
struct Bekleyen {
    seviye: Seviye,
    mesaj: Rc<str>,
    adet: usize,
    ilk: DateTime,
    son: DateTime,
    kesik: bool,
}

impl Bekleyenler {
    fn ekle(&mut self, seviye: Seviye, mesaj: &str, zaman: DateTime, kesik: bool) {
        let yeri = &mut self.yeri[seviye as usize];
        if let Some(&no) = yeri.get(mesaj) {
            let satir = &mut self.satirlar[no];
            satir.adet += 1;
            satir.ilk = satir.ilk.min(zaman);
            satir.son = satir.son.max(zaman);
            satir.kesik |= kesik;
            return;
        }
        let mesaj: Rc<str> = Rc::from(mesaj);
        self.bayt += mesaj.len() + BEKLEYEN_PAYI;
        yeri.insert(Rc::clone(&mesaj), self.satirlar.len());
        self.satirlar.push(Bekleyen {
            seviye,
            mesaj,
            adet: 1,
            ilk: zaman,
            son: zaman,
            kesik,
        });
    }

    fn satirlari(&self) -> impl Iterator<Item = Satir<'_>> {
        self.satirlar.iter().map(|satir| Satir {
            seviye: satir.seviye,
            mesaj: &satir.mesaj,
            benzer: false,
            ornekte: Ornekte::orneksiz(satir.kesik),
            adet: satir.adet,
            ilk: satir.ilk,
            son: satir.son,
        })
    }
}

/// Dosyanın başı, hep aynı boyda. None: liste daha bitmedi. Sonucun yanındaki: `≈` ile başlayan bir
/// satır var mı?
fn basligi(sonuc: Option<(&Sonuc, bool)>) -> String {
    let mut metin = match (sonuc, lang::current()) {
        (None, Lang::Tr) => {
            "# BİTMEDİ: veylog bu listeyi yazıyor ya da yazarken durduruldu.".to_owned()
        }
        (None, Lang::En) => {
            "# NOT FINISHED: veylog is writing this list or was stopped while writing it."
                .to_owned()
        }
        (Some((sonuc, _)), dil) => sonuc.basligi(dil),
    };
    if let Some((sonuc, benzer)) = sonuc {
        metin += lang::pick(
            "\n# seviye\tadet\tilk kayıt\tson kayıt\tmaskeli mesaj",
            "\n# level\tcount\tfirst record\tlast record\tmasked message",
        );
        if benzer {
            metin += lang::pick(
                "\n# ≈: bu kayıtların kendi mesajı saklanmadı; onlara benzeyen bir mesaj yazıldı.",
                "\n# ≈: the messages of these records were not kept; this is one that resembles them.",
            );
        }
        if sonuc.fazla > 0 {
            let fazla = sonuc.fazla;
            metin += &match lang::current() {
                Lang::Tr => format!(
                    "\n# {fazla} kayıt fazladır: yazıldıktan sonra raporda karışık sayılmayan bir satıra girdi."
                ),
                Lang::En => format!(
                    "\n# {} too many: after being written here, they got a row in the report that is not a mixed one.",
                    lang::counted(fazla, "", "record is", "records are")
                ),
            };
        }
    }
    let bos = BASLIK_BOYU.saturating_sub(metin.len() + 1);
    debug_assert!(bos > 0, "başlık ayrılan yere sığar");
    metin.extend(std::iter::repeat_n(' ', bos));
    metin.push('\n');
    metin
}

impl Sonuc {
    fn eksik(&self) -> usize {
        self.beklenen
            .saturating_sub(self.yazilan)
            .max(self.sigmayan)
    }

    /// Raporun saydıklarından kaçı neden yok? Hepsi buradaysa boş.
    fn nedeni(&self, dil: Lang) -> String {
        let (beklenen, yazilan, sinir) = (self.beklenen, self.yazilan, boy(self.sinir));
        // Yazılacaklar: fazla olanlar da
        let hepsi = yazilan + self.sigmayan;
        match (dil, self.sigmayan > 0) {
            (Lang::Tr, true) => {
                format!("{hepsi} kayıttan {yazilan} tanesi yazıldı, dosya {sinir} sınırına geldi")
            }
            (Lang::Tr, false) => format!("raporda {beklenen} kayıt var, {yazilan} tanesi bulundu"),
            (Lang::En, true) => format!(
                "{yazilan} of {hepsi} records written, the file reached its limit of {sinir}"
            ),
            (Lang::En, false) => {
                format!("the report has {beklenen} records, {yazilan} were found")
            }
        }
    }

    /// Dosyanın ilk satırı.
    fn basligi(&self, dil: Lang) -> String {
        let (beklenen, yazilan, satir) = (self.beklenen, self.yazilan, self.satir);
        match (dil, self.eksik()) {
            (Lang::Tr, 0) if yazilan == 0 => {
                "# TAMAM: ERROR ve üstündeki her kaydın raporda kendi satırı var; liste boş.".to_owned()
            }
            (Lang::En, 0) if yazilan == 0 => {
                "# COMPLETE: every record of ERROR or above has its own row in the report; the list is empty."
                    .to_owned()
            }
            (Lang::Tr, 0) => format!(
                "# TAMAM: raporda kendi satırı olmayan, ERROR ve üstündeki {beklenen} kayıt; {satir} satır."
            ),
            (Lang::En, 0) => format!(
                "# COMPLETE: the {} without a separate row in the report; {}.",
                lang::counted(beklenen, "", "record of ERROR or above", "records of ERROR or above"),
                lang::counted(satir, "", "line", "lines")
            ),
            (Lang::Tr, _) => format!(
                "# EKSİK: raporda kendi satırı olmayan, ERROR ve üstündeki kayıtlar; {}; {satir} satır.",
                self.nedeni(dil)
            ),
            (Lang::En, _) => format!(
                "# INCOMPLETE: records of ERROR or above without a separate row in the report; {}; {}.",
                self.nedeni(dil),
                lang::counted(satir, "", "line", "lines")
            ),
        }
    }

    fn notu(&self, yol: &str) -> String {
        let (beklenen, yazilan) = (self.beklenen, self.yazilan);
        let fazla = match (lang::current(), self.fazla) {
            (_, 0) => String::new(),
            (Lang::Tr, fazla) => format!(", {fazla} kayıt fazlasıyla"),
            (Lang::En, fazla) => format!(", with {fazla} too many"),
        };
        match (lang::current(), self.eksik()) {
            (Lang::Tr, 0) if yazilan == 0 => {
                format!("Not: ERROR ve üstündeki her kaydın kendi satırı var, liste boş: {yol}")
            }
            (Lang::En, 0) if yazilan == 0 => format!(
                "Note: every record of ERROR or above has its own row, the list is empty: {yol}"
            ),
            (Lang::Tr, 0) => {
                format!(
                    "Not: kendi satırı olmayan {beklenen} önemli kaydın maskeli listesi{fazla}: {yol}"
                )
            }
            (Lang::En, 0) => format!(
                "Note: masked list of the {} without a separate row{fazla}: {yol}",
                lang::counted(beklenen, "", "severe record", "severe records")
            ),
            (Lang::Tr, _) => format!("Uyarı: {yol} eksik: {}.", self.nedeni(Lang::Tr)),
            (Lang::En, _) => format!("Warning: {yol} is incomplete: {}.", self.nedeni(Lang::En)),
        }
    }
}

/// "1 GB", "512 bayt": tam olmayan bir boy bayt olarak.
fn boy(bayt: u64) -> String {
    match bayt >> 30 << 30 == bayt && bayt > 0 {
        true => format!("{} GB", bayt >> 30),
        false => format!("{bayt} {}", lang::pick("bayt", "bytes")),
    }
}

#[cfg(test)]
mod testler {
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::depo::DepoAyarlari;
    use crate::gorunmeyen::testler::{DOLU, dolu_bellek, ilgisiz, rastgele_log, satirla};
    use crate::rapor::{RaporAyarlari, kaliplari_cikar};

    /// Testin kendi klasöründe, daha olmayan bir dosya; klasör testin sonunda silinir.
    struct Yer(PathBuf);

    impl Yer {
        fn yeni() -> Yer {
            static SIRA: AtomicU32 = AtomicU32::new(0);
            let sira = SIRA.fetch_add(1, Ordering::Relaxed);
            let klasor = std::env::temp_dir()
                .join(format!("veylog-ayri-liste-{}-{sira}", std::process::id()));
            fs::create_dir_all(&klasor).unwrap();
            Yer(klasor.join("liste.txt"))
        }

        fn ac(&self) -> AyriListe {
            AyriListe::ac(&self.0).unwrap()
        }

        fn metin(&self) -> String {
            fs::read_to_string(&self.0).unwrap()
        }
    }

    impl Drop for Yer {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    /// Logu listeyle birlikte okur; dönen liste bitmiştir.
    fn listele(
        metin: &str,
        ayarlar: &RaporAyarlari,
        liste: AyriListe,
    ) -> (Depo, KalipAnalizi, AyriListe) {
        let mut depo = Depo::new(DepoAyarlari {
            drain: ayarlar.drain.clone(),
            guvenli: ayarlar.guvenli,
            maskeler: ayarlar.maskeler.clone(),
            bellek_siniri: ayarlar.bellek_siniri,
            ..DepoAyarlari::default()
        });
        depo.listeye_yaz(Some(liste));
        depo.oku(metin.as_bytes()).unwrap();
        let analiz = kaliplari_cikar(&depo, ayarlar);
        let mut liste = depo.listeyi_al().unwrap();
        liste.bitir(&depo, &analiz);
        (depo, analiz, liste)
    }

    fn sinirli(bellek_siniri: Option<usize>) -> RaporAyarlari {
        RaporAyarlari {
            bellek_siniri,
            ..RaporAyarlari::default()
        }
    }

    type Sayilar = BTreeMap<(String, String), (usize, DateTime, DateTime)>;

    fn ekle(
        sayilar: &mut Sayilar,
        anahtar: (&str, &str),
        (adet, ilk, son): (usize, DateTime, DateTime),
    ) {
        let yeri = sayilar
            .entry((anahtar.0.to_owned(), anahtar.1.to_owned()))
            .or_insert((0, ilk, son));
        *yeri = (yeri.0 + adet, yeri.1.min(ilk), yeri.2.max(son));
    }

    /// Dosyanın satırları: (seviye, mesaj) başına sayılar. Aynı mesaj birkaç satırda olabilir.
    fn satirlari(metin: &str) -> Sayilar {
        let mut sayilar = Sayilar::new();
        for satir in metin.lines().filter(|satir| !satir.starts_with('#')) {
            let [seviye, adet, ilk, son, mesaj] = satir.split('\t').collect::<Vec<_>>()[..] else {
                panic!("beş sütun: {satir:?}");
            };
            let zaman = |metin: &str| DateTime::from_record(metin);
            let sayi = (adet.parse().unwrap(), zaman(ilk), zaman(son));
            ekle(&mut sayilar, (seviye, mesaj), sayi);
        }
        sayilar
    }

    /// Log metninden, kayıt kayıt: kendi satırı olmayan önemli kayıtların listede olması gerekenler.
    fn gorunmeyenler(metin: &str, depo: &Depo, analiz: &KalipAnalizi) -> Sayilar {
        let mut sayilar = Sayilar::new();
        let basliklar = metin.lines().filter(|satir| satir.starts_with("[20"));
        for (baslik, (_, alt)) in basliklar.zip(depo.kayitlar()) {
            let satir = &analiz.satirlar[analiz.alt_grup_satiri[alt as usize]];
            let (seviye, mesaj) = baslik[28..].split_once(": ").unwrap();
            if !["ERROR", "CRITICAL", "ALERT", "EMERGENCY"].contains(&seviye)
                || !(satir.karisik || satir.kalip == crate::depo::DIGER)
            {
                continue;
            }
            let mesaj = mesaj.split(" {\"exception\"").next().unwrap();
            let maskeli = depo.maskeleyici().mask(mesaj);
            let an = DateTime::from_record(&baslik[1..20]);
            let gosterilen = lang::placeholders(&maskeli);
            ekle(&mut sayilar, (seviye, &gorunur(&gosterilen)), (1, an, an));
        }
        sayilar
    }

    /// Değişkenleri kelime olan kalıplar: Drain değişken konumlar bulup kayıtları ikinci kez kümeler.
    /// Sel belleği doldurduktan sonra da yeni değerler gelir.
    fn kelimeli_log(tohum: u64) -> String {
        let mut durum = tohum.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut sayi = |ust: usize| {
            durum ^= durum >> 12;
            durum ^= durum << 25;
            durum ^= durum >> 27;
            (durum.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % ust
        };
        // Her kalıbın her konumunda kaç farklı kelime var?
        let kaliplar: Vec<(usize, Vec<usize>)> = (0..6)
            .map(|_| {
                let boy = 3 + sayi(3);
                let konumlar = (0..boy).map(|_| [1, 1, 3, 150, 2_000][sayi(5)]).collect();
                (sayi(4), konumlar)
            })
            .collect();
        let mut metin = String::new();
        for no in 0..3_000 {
            let mesaj = if sayi(5) == 0 {
                format!("INFO: {}", ilgisiz(no, 30))
            } else {
                let (seviye, konumlar) = &kaliplar[sayi(6)];
                let kelimeler: Vec<String> = (konumlar.iter().enumerate())
                    .map(|(yer, &adet)| ilgisiz(1_000_000 + yer * 10_000 + sayi(adet), 1))
                    .collect();
                let seviye = ["ERROR", "ERROR", "CRITICAL", "WARNING"][*seviye];
                format!("{seviye}: {}", kelimeler.join(" "))
            };
            metin += &satirla(no, &mesaj);
        }
        metin
    }

    fn durumu(liste: &AyriListe) -> Sonuc {
        match &liste.durum {
            Durum::Bitti(sonuc) => *sonuc,
            diger => panic!("bitmedi: {diger:?}"),
        }
    }

    /// Kısa, ilgisiz mesajlar: bellek dolmadan yaprak dolar, sonrakiler taşma kümesine girer.
    fn kisa_sel() -> String {
        (0..3_000)
            .map(|no| {
                let seviye = ["ERROR", "ERROR", "ERROR", "CRITICAL", "INFO"][no % 5];
                satirla(no, &format!("{seviye}: {}", ilgisiz(no, 3)))
            })
            .collect()
    }

    /// Hataların istisnaları, iki farklı istisnadan birini sarar: aynı mesaj iki alt gruptadır.
    fn zincirli(metin: &str) -> String {
        let mut no = 0;
        let parcalar: Vec<String> = (metin.split_inclusive('\n'))
            .map(|satir| {
                let Some(bas) = satir.strip_suffix(")\"}\n") else {
                    return satir.to_owned();
                };
                no += 1;
                format!("{bas})\n\n[previous exception] [object] (App\\\\Onceki{}(code: 0): kiraz at /srv/B.php:7)\"}}\n", no % 2)
            })
            .collect();
        assert!(no > 100, "{no}");
        parcalar.concat()
    }

    #[test]
    fn listedekiler_gorunmeyenlerin_hepsidir() {
        let (mut karisik, mut diger, mut tasan) = (0, 0, 0);
        let rastgele = (1..=6).map(rastgele_log);
        let rastgele = rastgele.chain((7..=9).map(|tohum| zincirli(&rastgele_log(tohum))));
        let loglar = (rastgele.chain((1..=6).map(kelimeli_log)))
            .map(|metin| (metin, [None, Some(900_000), Some(150_000)]))
            .chain([(kisa_sel(), [None, Some(2_000_000), Some(1_250_000)])]);
        for (no, (metin, sinirlar)) in loglar.enumerate() {
            for sinir in sinirlar {
                let yer = Yer::yeni();
                let (depo, analiz, liste) = listele(&metin, &sinirli(sinir), yer.ac());
                let durum = format!("log {no}, sınır {sinir:?}");
                let (yazilan, sonuc) = (yer.metin(), durumu(&liste));
                assert_eq!(
                    satirlari(&yazilan),
                    gorunmeyenler(&metin, &depo, &analiz),
                    "{durum}"
                );
                let sayimlar = (analiz.gorunmeyenler.iter())
                    .flat_map(|uyari| [uyari.kritik, uyari.hata])
                    .flatten();
                let (mut beklenen, mut satirda) = (0, 0);
                for sayim in sayimlar {
                    karisik += sayim.karisik;
                    diger += sayim.diger;
                    beklenen += sayim.adet();
                }
                tasan += (depo.alt_gruplar().iter())
                    .filter(|alt| alt.aktarildi() && !depo.digerinde(alt))
                    .map(|alt| {
                        if alt.seviye() >= Seviye::Error {
                            alt.adet()
                        } else {
                            0
                        }
                    })
                    .sum::<usize>();
                for (seviye, adet) in depo.seviye_sayilari() {
                    satirda += if seviye >= Seviye::Error { adet } else { 0 };
                }
                // Kendi satırı olanlar ve listedekiler, o seviyelerdeki bütün kayıtlardır
                let satirlilar = (depo.kayitlar())
                    .map(|(_, alt)| {
                        (
                            alt as usize,
                            &analiz.satirlar[analiz.alt_grup_satiri[alt as usize]],
                        )
                    })
                    .filter(|(alt, satir)| {
                        depo.alt_gruplar()[*alt].seviye() >= Seviye::Error
                            && !satir.karisik
                            && satir.kalip != crate::depo::DIGER
                    })
                    .count();
                assert_eq!(satirlilar + sonuc.yazilan, satirda, "{durum}");
                assert_eq!(
                    (sonuc.beklenen, sonuc.sigmayan, sonuc.fazla),
                    (beklenen, 0, 0),
                    "{durum}"
                );
                assert!(yazilan.starts_with("# TAMAM: "), "{durum}: {yazilan}");
            }
        }
        // Üç yol da gerçekten sınandı
        let durum = format!("{karisik} {diger} {tasan}");
        assert!(karisik > 1_000 && diger > 5_000 && tasan > 100, "{durum}");
    }

    /// İkinci tur, okunurken listeye geçen bir kaydı karışık sayılmayan bir satıra koyabilir. Liste o
    /// zaman fazla içerir ve bunu söyler; eksik hiç içermez.
    #[test]
    fn ikinci_turdan_sonra_liste_eksik_kalmaz() {
        // İlgisiz kısa mesajlar yaprağı doldurur; "giris yapamadi"lar ikinci turda birleşince yer açılır
        let metin: String = (0..3_000)
            .map(|no| {
                let seviye = ["ERROR", "ERROR", "ERROR", "CRITICAL", "INFO"][(no + no / 7) % 5];
                let mesaj = match no % 2 {
                    1 => format!("{} giris yapamadi", ilgisiz(50_000 + no % 900, 1)),
                    _ => ilgisiz(no, 3),
                };
                satirla(no, &format!("{seviye}: {mesaj}"))
            })
            .collect();
        let mut fazla = 0;
        for sinir in [1_375_000, 1_500_000, 1_750_000] {
            let yer = Yer::yeni();
            let (depo, analiz, liste) = listele(&metin, &sinirli(Some(sinir)), yer.ac());
            let (metni, sonuc) = (yer.metin(), durumu(&liste));
            let yazilan = satirlari(&metni);
            let dogru = gorunmeyenler(&metin, &depo, &analiz);
            for (anahtar, (adet, ilk, son)) in &dogru {
                let bulunan = yazilan.get(anahtar);
                assert!(
                    bulunan.is_some_and(|b| b.0 >= *adet && b.1 <= *ilk && b.2 >= *son),
                    "{sinir} {anahtar:?}: {bulunan:?}"
                );
            }
            let adedi = |sayilar: &Sayilar| sayilar.values().map(|(adet, ..)| adet).sum::<usize>();
            assert_eq!(sonuc.beklenen, adedi(&dogru), "{sinir}");
            assert_eq!(sonuc.yazilan, adedi(&yazilan), "{sinir}");
            assert_eq!(sonuc.fazla, sonuc.yazilan - sonuc.beklenen, "{sinir}");
            assert!(sonuc.fazla > 0, "{sinir}");
            assert!(metni.starts_with(&format!(
                "# TAMAM: raporda kendi satırı olmayan, ERROR ve üstündeki {} kayıt; ",
                sonuc.beklenen
            )));
            assert!(metni.contains(&format!("\n# {} kayıt fazladır: ", sonuc.fazla)));
            fazla += sonuc.fazla;
        }
        assert!(fazla > 10, "{fazla}");
    }

    #[test]
    fn ayni_mesajlar_birlesir_ve_siralanir() {
        let an = |saniye: i64| DateTime::from_epoch_seconds(1_790_000_000 + saniye);
        let satir = |seviye, mesaj, adet, ilk, son| Satir {
            seviye,
            mesaj,
            benzer: false,
            ornekte: Ornekte::default(),
            adet,
            ilk: an(ilk),
            son: an(son),
        };
        let mut satirlar = vec![
            satir(Seviye::Error, "a", 1, 5, 9),
            satir(Seviye::Critical, "a", 1, 7, 7),
            satir(Seviye::Error, "a", 2, 6, 7),
            satir(Seviye::Error, "a", 1, 2, 3),
            satir(Seviye::Error, "c", 4, 8, 8),
            satir(Seviye::Error, "b", 4, 1, 1),
            satir(Seviye::Error, "d", 9, 9, 9),
        ];
        satirlar.push(Satir {
            benzer: true,
            ..satirlar[0]
        });
        birlestir(&mut satirlar);
        let gorulen: Vec<_> = (satirlar.iter())
            .map(|s| (s.seviye, s.mesaj, s.benzer, s.adet, s.ilk, s.son))
            .collect();
        assert_eq!(
            gorulen,
            [
                (Seviye::Critical, "a", false, 1, an(7), an(7)),
                (Seviye::Error, "d", false, 9, an(9), an(9)),
                (Seviye::Error, "b", false, 4, an(1), an(1)),
                (Seviye::Error, "a", false, 4, an(2), an(9)),
                (Seviye::Error, "c", false, 4, an(8), an(8)),
                (Seviye::Error, "a", true, 1, an(5), an(9)),
            ]
        );
    }

    /// Aynı log, hangi iş parçacığı okursa okusun ve kaç kez yazılırsa yazılsın.
    #[test]
    fn sira_sira_okunan_log_ayni_listeyi_verir() {
        let metin = rastgele_log(3);
        let ayarlar = sinirli(Some(150_000));
        let yer = Yer::yeni();
        listele(&metin, &ayarlar, yer.ac());
        let paralel = yer.metin();

        let yer = Yer::yeni();
        let mut depo = Depo::new(DepoAyarlari {
            bellek_siniri: ayarlar.bellek_siniri,
            ..DepoAyarlari::default()
        });
        depo.listeye_yaz(Some(yer.ac()));
        let bicim = depo.satir_bicimi().clone();
        let sonuc = crate::okuyucu::oku(metin.as_bytes(), &bicim, &mut depo).unwrap();
        depo.okuma_bitti(sonuc);
        let analiz = kaliplari_cikar(&depo, &ayarlar);
        depo.listeyi_al().unwrap().bitir(&depo, &analiz);
        assert!(paralel.lines().count() > 1_000);
        assert_eq!(yer.metin(), paralel);
    }

    #[test]
    fn bellekte_bekleyenler_sinirlidir() {
        let metin = dolu_bellek(120, "CRITICAL");
        let yer = Yer::yeni();
        let (_, _, liste) = listele(&metin, &sinirli(DOLU), yer.ac());
        let (bir, sonuc) = (satirlari(&yer.metin()), durumu(&liste));
        // Her hata iki kez, art arda değil: küçük bir bekleme yeri ikisini ayrı satırlara yazar
        let yer = Yer::yeni();
        let mut dar = yer.ac();
        dar.bekleyen_siniri = 2_000;
        let (_, _, liste) = listele(&metin, &sinirli(DOLU), dar);
        assert_eq!(satirlari(&yer.metin()), bir);
        assert!(durumu(&liste).satir > sonuc.satir);
        assert_eq!(durumu(&liste).yazilan, sonuc.yazilan);

        let mut bekleyen = Bekleyenler::default();
        let an = DateTime::from_record("2026-10-24 10:00:00");
        for _ in 0..3 {
            bekleyen.ekle(Seviye::Error, "aynı mesaj", an, false);
        }
        assert_eq!(bekleyen.bayt, "aynı mesaj".len() + BEKLEYEN_PAYI);
        // Aynı mesaj başka bir seviyede ayrı satırdır
        bekleyen.ekle(Seviye::Alert, "aynı mesaj", an, false);
        let adetler: Vec<usize> = bekleyen.satirlari().map(|satir| satir.adet).collect();
        assert_eq!(adetler, [3, 1]);
    }

    /// Log değeri en sonda adıyla yazınca, mesajı bellekte duran ve okunurken dosyaya yazılmış
    /// kayıtlarda da gizlenir; listede başka hiçbir şey değişmez.
    #[test]
    fn logdan_ogrenilen_deger_listede_de_gizlenir() {
        // `ad`: sonda adıyla yazılan
        let log = |deger: &str, ad: &str| -> String {
            let hatalar = (0..3_000).map(|no| {
                // Yaprak dolduktan sonra: daha önce geçse sonrakiler onun satırına katılırdı
                let mesaj = match no % 200 {
                    199 if no > 2_000 => {
                        format!("{} {deger} {}", ilgisiz(no, 15), ilgisiz(50_000 + no, 14))
                    }
                    _ => ilgisiz(no, 30),
                };
                satirla(no, &format!("ERROR: {mesaj}"))
            });
            hatalar.collect::<String>() + &satirla(3_000, &format!("INFO: password={ad} ile"))
        };
        for (deger, ogrenilmeyen) in [
            ("kiraz-vkq!zz", "kirazbahcesi"),
            ("kiraz-20245!", "kirazbahcesi"),
        ] {
            let mut okunurken = 0;
            for sinir in [None, DOLU] {
                for bekleyen_siniri in [BEKLEYEN_SINIRI, 40_000, 0] {
                    let durum = format!("{deger} {sinir:?} {bekleyen_siniri}");
                    let yap = |ad: &str| {
                        let yer = Yer::yeni();
                        let mut liste = yer.ac();
                        liste.bekleyen_siniri = bekleyen_siniri;
                        let (depo, _, liste) = listele(&log(deger, ad), &sinirli(sinir), liste);
                        let boy = fs::metadata(&yer.0).unwrap().len();
                        assert_eq!(liste.bayt, boy, "{durum}");
                        (depo, yer.metin(), durumu(&liste))
                    };
                    let (depo, acik, acik_sonuc) = yap(ogrenilmeyen);
                    let (_, gizli, sonuc) = yap(deger);
                    let maskeli = depo.maskeleyici().mask(deger).into_owned();
                    let gosterilen = lang::placeholders(&maskeli);
                    let acikta = acik.matches(&*gosterilen).count();
                    assert!(acikta >= 3, "{durum}: {acikta}");
                    assert!(!gizli.contains(&*gosterilen), "{durum}");
                    let mut beklenen = Sayilar::new();
                    for ((seviye, mesaj), sayi) in satirlari(&acik) {
                        let mesaj = mesaj.replace(&*gosterilen, "<GIZLI>");
                        ekle(&mut beklenen, (&seviye, &mesaj), sayi);
                    }
                    assert_eq!(satirlari(&gizli), beklenen, "{durum}");
                    assert_eq!(sonuc, acik_sonuc, "{durum}");
                    okunurken += usize::from(sinir.is_some() && bekleyen_siniri == 0);
                }
            }
            assert_eq!(okunurken, 1);
        }
    }

    /// Yerinde gizleme parça sınırlarında satır bölmez, uzayan satırlarda sonrakini ezmez.
    #[test]
    fn yazilmis_satirlar_yerinde_gizlenir() {
        let mut depo = Depo::new(DepoAyarlari::default());
        let log =
            satirla(1, "INFO: password=kiraz-vkq!zz ile") + &satirla(2, "INFO: pwd=elma-20245!");
        depo.oku(log.as_bytes()).unwrap();
        let gizleyici = depo.gizleyici().unwrap();
        let bas = "ERROR\t1\t2026-10-24 10:00:00\t2026-10-24 10:00:00\t";
        let uzun = "ğ".repeat(TAMPON / 2 - 40);
        let satirlar: Vec<(String, String)> = (0..400)
            .map(|no| match no % 8 {
                0 => ("'=kiraz-vkq!zz <SAYI>", "'=<GIZLI> <SAYI>"),
                1 => ("kiraz-vkq!zz", "<GIZLI>"),
                // Kesik: değerin yalnızca başı kalmış
                2 => ("son kira", "son <GIZLI>"),
                3 => ("son kira", "son kira"),
                4 => ("elma-<SAYI>! ve erik-<SAYI>", "<GIZLI> ve erik-<SAYI>"),
                5 if no % 80 == 5 => (&*uzun, &*uzun),
                _ => ("hiçbir şey <EPOSTA>", "hiçbir şey <EPOSTA>"),
            })
            .map(|(once, sonra)| (format!("{bas}{once}\n"), format!("{bas}{sonra}\n")))
            .collect();
        let kesikler: Vec<usize> = (0..400).filter(|no| no % 8 == 2).collect();
        let yer = Yer::yeni();
        let mut dosya = (OpenOptions::new().read(true).write(true))
            .create_new(true)
            .open(&yer.0)
            .unwrap();
        let baslik = basligi(None);
        let hepsi = |sec: fn(&(String, String)) -> &str| -> String {
            baslik.clone() + &satirlar.iter().map(sec).collect::<String>()
        };
        dosya.write_all(hepsi(|satir| &satir.0).as_bytes()).unwrap();
        let bayt = yerinde_gizle(&mut dosya, &gizleyici, &kesikler).unwrap();
        // Sonrakiler kaldığı yerden yazılır
        dosya.write_all("son\n".as_bytes()).unwrap();
        let beklenen = hepsi(|satir| &satir.1);
        assert_eq!(bayt, beklenen.len() as u64);
        assert!(yer.metin() == beklenen + "son\n");

        // Her satır uzasa da sonraki satır ezilmez
        let yer = Yer::yeni();
        let mut dosya = (OpenOptions::new().read(true).write(true))
            .create_new(true)
            .open(&yer.0)
            .unwrap();
        let (once, sonra) = (format!("{bas}kira\n"), format!("{bas}<GIZLI>\n"));
        dosya
            .write_all((baslik.clone() + &once.repeat(5_000)).as_bytes())
            .unwrap();
        let hepsi: Vec<usize> = (0..5_000).collect();
        yerinde_gizle(&mut dosya, &gizleyici, &hepsi).unwrap();
        assert!(yer.metin() == baslik + &sonra.repeat(5_000));
    }

    /// İkinci kümeleme turu, okunurken yazılan bir kaydı sonradan kendi satırına koyabilir.
    #[test]
    fn sonradan_satiri_olan_kayitlar_sayilir() {
        let yer = Yer::yeni();
        let mut liste = yer.ac();
        let an = DateTime::from_record("2026-10-24 10:00:00");
        liste.kayit(Seviye::Error, "Disk doldu", an, false);
        liste.kayit(Seviye::Error, "Disk doldu", an, false);
        let (_, _, liste) = listele(&satirla(0, "ERROR: Disk doldu"), &sinirli(None), liste);
        let sonuc = durumu(&liste);
        assert_eq!((sonuc.beklenen, sonuc.yazilan, sonuc.fazla), (0, 2, 2));
        assert_eq!(sonuc.eksik(), 0);
        let yazilan = yer.metin();
        assert!(yazilan.contains("\n# 2 kayıt fazladır: "), "{yazilan}");
        assert_eq!(satirlari(&yazilan).len(), 1);
    }

    #[test]
    fn sinira_gelen_liste_bunu_soyler() {
        // ERROR seli, sonra CRITICAL'lar: sel dosyayı doldursa da onlara yer kalır. Her ERROR iki kez:
        // sığmayan bir satır iki kayıttır
        let metin: String = (dolu_bellek(120, "CRITICAL").split_inclusive('\n'))
            .map(|satir| match satir.contains("local.INFO") {
                true => satir.replace("local.INFO", "local.ERROR").repeat(2),
                false => satir.to_owned(),
            })
            .collect();
        let yer = Yer::yeni();
        let (_, _, tam) = listele(&metin, &sinirli(Some(300_000)), yer.ac());
        let tam = durumu(&tam);

        const SINIRI: u64 = 160_000;
        let yer = Yer::yeni();
        let dosya = File::create_new(&yer.0).unwrap();
        let mut liste = AyriListe::dosyaya(&yer.0, dosya, SINIRI);
        liste.bekleyen_siniri = 10_000;
        let (_, analiz, liste) = listele(&metin, &sinirli(Some(300_000)), liste);
        let (yazilan, sonuc) = (yer.metin(), durumu(&liste));
        let uyari = analiz.gorunmeyenler.unwrap();
        let (kritik, hata) = (uyari.kritik.unwrap(), uyari.hata.unwrap());
        assert_eq!(sonuc.beklenen, tam.yazilan);
        assert_eq!(sonuc.yazilan + sonuc.sigmayan, sonuc.beklenen);
        let seviyesi = |ad: &str| -> usize {
            (satirlari(&yazilan).iter())
                .filter(|((seviye, _), _)| seviye == ad)
                .map(|(_, (adet, ..))| adet)
                .sum()
        };
        assert_eq!(seviyesi("CRITICAL"), kritik.adet());
        assert!((50..hata.adet()).contains(&seviyesi("ERROR")));
        // Yalnızca sonundaki not sınırın dışındadır
        assert!(yazilan.len() as u64 <= SINIRI + 200, "{}", yazilan.len());
        let (bas, son) = (
            yazilan.lines().next().unwrap(),
            yazilan.lines().last().unwrap(),
        );
        assert_eq!(
            bas.trim_end(),
            format!(
                "# EKSİK: raporda kendi satırı olmayan, ERROR ve üstündeki kayıtlar; {} kayıttan {} tanesi yazıldı, dosya 160000 bayt sınırına geldi; {} satır.",
                sonuc.beklenen, sonuc.yazilan, sonuc.satir
            )
        );
        let kalan = format!(
            "# BURADA DURDU (ERROR): dosya 160000 bayt sınırına geldi, {} kayıt daha yazılmadı (2026-10-24 ",
            sonuc.sigmayan
        );
        assert!(son.starts_with(&kalan), "{son}");
        assert_eq!(
            liste.notu("liste.txt").unwrap(),
            format!(
                "Uyarı: liste.txt eksik: {} kayıttan {} tanesi yazıldı, dosya 160000 bayt sınırına geldi.",
                sonuc.beklenen, sonuc.yazilan
            )
        );
    }

    /// Yarıda kalan bir liste ne tam görünür ne de geride kalır.
    #[test]
    fn bitmeyen_liste_silinir() {
        let metin = dolu_bellek(60, "CRITICAL");
        let yer = Yer::yeni();
        let liste = yer.ac();
        // Program burada öldürülseydi dosya böyle kalırdı
        assert!(yer.metin().starts_with("# BİTMEDİ: "));
        assert_eq!(yer.metin().len(), BASLIK_BOYU);
        assert_eq!(
            AyriListe::ac(&yer.0).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        drop(liste);
        assert!(!yer.0.exists());

        let (_, _, liste) = listele(&metin, &sinirli(DOLU), yer.ac());
        assert!(yer.0.exists());
        liste.vazgec();
        assert!(!yer.0.exists());

        let (_, _, liste) = listele(&metin, &sinirli(DOLU), yer.ac());
        assert!(liste.notu("liste.txt").unwrap().starts_with("Not: kendi"));
        assert!(yer.metin().starts_with("# TAMAM: "));
    }

    #[test]
    fn yazilamayan_liste_hata_verir_ve_silinir() {
        // Disk dolmuş gibi: yazılamayan bir dosya
        let yer = Yer::yeni();
        fs::write(&yer.0, "").unwrap();
        let salt_okunur = File::open(&yer.0).unwrap();
        let liste = AyriListe::dosyaya(&yer.0, salt_okunur, SINIR);
        assert!(!yer.0.exists());
        // Rapor yine çıkar
        let metin = dolu_bellek(60, "CRITICAL");
        let (_, analiz, liste) = listele(&metin, &sinirli(DOLU), liste);
        assert!(analiz.gorunmeyenler.is_some());
        assert!(liste.notu("liste.txt").is_err());
    }

    #[test]
    fn satir_kaydin_disina_tasmaz() {
        let an = DateTime::from_record("2026-10-24 10:00:00");
        let yaz = |mesaj: &str, benzer: bool| {
            let satir = Satir {
                seviye: Seviye::Error,
                mesaj,
                benzer,
                ornekte: Ornekte::default(),
                adet: 2,
                ilk: an,
                son: an,
            };
            let metin = satir.metni();
            let bas = "ERROR\t2\t2026-10-24 10:00:00\t2026-10-24 10:00:00\t";
            metin.strip_prefix(bas).unwrap().to_owned()
        };
        for (mesaj, beklenen) in [
            ("Sipariş <NUM> alınamadı", "Sipariş <SAYI> alınamadı\n"),
            ("a\tb\r\nCRITICAL\t9\n\u{1b}[2J", "a␉b␍␊CRITICAL␉9␊␛[2J\n"),
            ("ad\u{202e}min", "ad\\u{202e}min\n"),
            // Tablo programında formül olmasın
            ("=HYPERLINK(\"x\")", "'=HYPERLINK(\"x\")\n"),
            ("+1", "'+1\n"),
            ("-1", "'-1\n"),
            ("@SUM(A1)", "'@SUM(A1)\n"),
            ("# yorum", "# yorum\n"),
            ("", "\n"),
        ] {
            assert_eq!(yaz(mesaj, false), beklenen);
        }
        assert_eq!(yaz("=1", true), "≈ =1\n");
    }

    #[test]
    fn baslik_her_zaman_ayni_boydadir() {
        let cok = usize::MAX;
        let sonuclar = [
            (0, 0, 0, 0),
            (1, 1, 1, 0),
            (12, 12, 7, 0),
            (cok, cok, cok, cok),
            (cok, cok - 1, cok, 1),
            (5, 3, 3, 0),
        ];
        for dil in [Lang::Tr, Lang::En] {
            let _dil = lang::scoped(dil);
            assert_eq!(basligi(None).len(), BASLIK_BOYU);
            for (beklenen, yazilan, satir, fazla) in sonuclar {
                let sonuc = Sonuc {
                    beklenen,
                    yazilan,
                    satir,
                    sigmayan: beklenen - yazilan,
                    fazla,
                    sinir: u64::MAX,
                };
                for benzer in [false, true] {
                    let metin = basligi(Some((&sonuc, benzer)));
                    assert_eq!(metin.len(), BASLIK_BOYU, "{metin}");
                    assert!(metin.ends_with(" \n"));
                    assert!(metin.lines().all(|satir| satir.starts_with("# ")));
                    let tam = beklenen == yazilan;
                    let ilk = match (dil, tam) {
                        (Lang::Tr, true) => "# TAMAM: ",
                        (Lang::Tr, false) => "# EKSİK: ",
                        (Lang::En, true) => "# COMPLETE: ",
                        (Lang::En, false) => "# INCOMPLETE: ",
                    };
                    assert!(metin.starts_with(ilk), "{metin}");
                    assert_eq!(metin.contains("# ≈"), benzer);
                }
            }
        }
        let _dil = lang::scoped(Lang::En);
        let sonuc = |beklenen, yazilan, sigmayan| Sonuc {
            beklenen,
            yazilan,
            satir: 1,
            sigmayan,
            fazla: 0,
            sinir: SINIR,
        };
        assert_eq!(
            sonuc(1, 1, 0).basligi(Lang::En),
            "# COMPLETE: the 1 record of ERROR or above without a separate row in the report; 1 line."
        );
        let fazlali = Sonuc {
            fazla: 2,
            ..sonuc(9, 11, 0)
        };
        assert_eq!(
            fazlali.notu("list.txt"),
            "Note: masked list of the 9 severe records without a separate row, with 2 too many: list.txt"
        );
        assert_eq!(
            sonuc(9, 4, 5).notu("list.txt"),
            "Warning: list.txt is incomplete: 4 of 9 records written, the file reached its limit of 1 GB."
        );
        assert_eq!(
            sonuc(9, 4, 0).notu("list.txt"),
            "Warning: list.txt is incomplete: the report has 9 records, 4 were found."
        );
        assert_eq!(
            sonuc(0, 0, 0).notu("list.txt"),
            "Note: every record of ERROR or above has its own row, the list is empty: list.txt"
        );
    }

    /// Mesajı saklanmayan kayıtlar da güvenli raporun ve maskelerin kurallarına uyar.
    #[test]
    fn saklanmayan_mesajlar_da_gizlenir() {
        // Güvenli raporda yalnızca bilinen kelimeler kalır: mesajlar orada da farklı olsun
        const BILINEN: [&str; 16] = [
            "account", "backup", "cache", "database", "email", "gateway", "image", "job", "key",
            "network", "package", "queue", "record", "table", "user", "value",
        ];
        let mut metin = String::new();
        for no in 0..940 {
            let kelimeler: Vec<&str> = (0..40)
                .map(|yer| {
                    BILINEN[ilgisiz(no * 40 + yer, 1)
                        .bytes()
                        .map(usize::from)
                        .sum::<usize>()
                        % 16]
                })
                .collect();
            let bas = match no < 700 {
                true => "INFO:",
                false => {
                    "CRITICAL: payment failed Zeynep-Kaya ali@ornek.com password=kiraz-bahcesi"
                }
            };
            metin += &satirla(no, &format!("{bas} {}", kelimeler.join(" ")));
        }
        let maske = crate::mask::CustomMask::parse("MUSTERI=Zeynep-\\w+").unwrap();
        for (guvenli, maskeler, beklenen) in [
            (
                false,
                vec![],
                "payment failed Zeynep-Kaya <EPOSTA> password=<GIZLI> ",
            ),
            (
                false,
                vec![maske],
                "payment failed <MUSTERI> <EPOSTA> password=<GIZLI> ",
            ),
            (true, vec![], "payment failed <*> <EPOSTA> "),
        ] {
            let yer = Yer::yeni();
            let ayarlar = RaporAyarlari {
                guvenli,
                maskeler: maskeler.into(),
                ..sinirli(DOLU)
            };
            let (_, analiz, _) = listele(&metin, &ayarlar, yer.ac());
            let sayim = analiz.gorunmeyenler.and_then(|uyari| uyari.kritik);
            assert!(
                sayim.is_some_and(|sayim| sayim.diger > 50),
                "{beklenen}: {sayim:?}"
            );
            let yazilan = yer.metin();
            assert!(!yazilan.contains("kiraz") && !yazilan.contains("ali@"));
            for (_, mesaj) in satirlari(&yazilan).keys() {
                assert!(mesaj.starts_with(beklenen), "{mesaj}");
            }
        }
    }
}
