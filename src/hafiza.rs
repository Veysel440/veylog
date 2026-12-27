//! Hafıza (`--hafiza`): önceki raporlarda görülen hata gruplarını bir dosyada tutar ve bu
//! raporda ilk kez görülenleri ayırır.
//!
//! ```text
//! veylog --hafiza veylog-hafiza.json laravel.log                     # karşılaştır ve güncelle
//! veylog --hafiza veylog-hafiza.json --hata-ver ilk-kez laravel.log  # CI: yeni hata varsa 3
//! veylog --hafiza veylog-hafiza.json --hafiza-salt-okunur laravel.log
//! ```
//!
//! `--karsilastir` tek bir logun iki yarısına bakar; hafıza ise ayrı çalıştırmaları birbirine
//! bağlar: dünkü logda görülen bir hata bugünkü logda "ilk kez" değildir.
//!
//! **Kimlik.** Bir grup, raporun bir satırıdır: kalıbı ve (istisnaysa) parmak izi. Kalıp loga
//! göre değişebilir: dünkü logda tek bir kuyruk adı geçtiyse kalıp `Kuyruk durdu: emails`,
//! bugün yüzlercesi geçtiyse `Kuyruk durdu: <*>` olur. Bu yüzden iki kalıp, belirteç sayıları
//! aynıysa ve her konumda ya aynıysalar ya da birinin `<*>`ı ötekini de anlatıyorsa aynı
//! sayılır (`kullanıcı=<*>`, `kullanıcı=ayşe`yi anlatır, `kuyruk=ayşe`yi anlatmaz). İstisnası
//! olmayan gruplarda ayrıca en az bir ortak kelime aranır, yoksa `<*> <*>` her iki kelimelik
//! mesajı bilinen sayardı. Parmak izinin fonksiyonu yalnızca bir tarafta biliniyorsa (JSON
//! satırlarının yığın izinde çağrılar yazmaz) dosyanın aynı olması yeter.
//!
//! **Dosya.** Düz bir JSON'dur; grupları kimliklerine göre dizilidir, böylece depoya konursa
//! farkları okunur. İçinde ham örnek mesaj ve kayıt sayısı yoktur. Sayı tutulmadığı için aynı
//! logu iki kez özetlemek hafızayı değiştirmez. Yazılırken önce yanına geçici bir dosya
//! yazılır, sonra adı değiştirilir: yarıda kesilen bir yazma eskisini bozmaz.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process;

use crate::datetime::{DateTime, is_record_time};
use crate::drain::{WILDCARD_DISPLAY as WILDCARD, has_word};
use crate::json::Json;
use crate::json_okuyucu::{Deger, oku};
use crate::kayit::Seviye;
use crate::lang::{self, Lang};
use crate::parmak_izi::{KonumTuru, ParmakIzi};
use crate::rapor::{KalipAnalizi, RaporAyarlari, gorunur, ondalik};

/// Dosyanın türü: `"format"` alanı. Başka bir JSON dosyası yanlışlıkla verilirse üzerine
/// yazılmaz.
const TUR: &str = "veylog-memory";

/// Dosya biçiminin sürümü. Yalnızca eski bir veylog'un yanlış okuyacağı bir değişiklikte artar.
const BICIM_SURUMU: u32 = 1;

/// Hafızada en fazla bu kadar grup tutulur; aşılırsa en uzun süredir görülmeyenler atılır.
/// Olağan bir uygulamanın grubu yüzlercedir; sınır, her mesajı farklı bir logun dosyayı
/// sınırsız büyütmesini önler.
const EN_COK_GRUP: usize = 50_000;

/// Bundan büyük bir dosya hafıza değildir: okunmaz.
const EN_BUYUK_DOSYA: u64 = 256 * 1024 * 1024;

/// `--hafiza` ve `--hafiza-salt-okunur`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HafizaSecenegi {
    pub dosya: PathBuf,
    /// Dosya yalnızca okunur: rapor onunla karşılaştırılır, hafıza değişmez.
    pub salt_okunur: bool,
}

/// Bir istisnanın raporlar arasında değişmeyen kimliği.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Istisna {
    sinif: String,
    dosya: Option<String>,
    /// Sınıfsız fonksiyon adı (`toplam`); bilinmiyorsa None.
    uye: Option<String>,
    /// Yalnızca konum satırla belirleniyorsa.
    satir: Option<u32>,
}

impl Istisna {
    fn parmak_izinden(parmak_izi: &ParmakIzi) -> Istisna {
        let (dosya, uye, satir) = parmak_izi.kimlik_yeri().map_or((None, None, None), |yer| {
            (Some(yer.0.to_owned()), yer.1.map(str::to_owned), yer.2)
        });
        Istisna {
            sinif: parmak_izi.sinif(),
            dosya,
            uye,
            satir,
        }
    }

    /// Aynı hatanın yeri olabilir mi? Sınıf ve dosya zaten aynıdır (`Dizin` onlara göre arar).
    fn ayni_yer(&self, diger: &Istisna) -> bool {
        match (&self.uye, &diger.uye) {
            (Some(bu), Some(o)) => bu == o,
            (None, None) => self.satir == diger.satir,
            _ => true,
        }
    }
}

/// Hafızadaki bir hata grubu.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Grup {
    kalip: String,
    istisna: Option<Istisna>,
    /// Bugüne kadar görülen en yüksek seviyesi.
    seviye: Seviye,
    /// İlk ve son görülme, görüldüğü raporun saat diliminde.
    ilk: DateTime,
    son: DateTime,
}

/// Hafıza hangi ayarlarla dolduruldu? Başka ayarlar başka kalıplar üretir; o zaman uyarılır.
#[derive(Debug, Clone, PartialEq)]
struct Ayarlar {
    esik: f64,
    konum: KonumTuru,
    /// Hatırlanan en düşük seviye; None ise hepsi.
    seviye: Option<Seviye>,
    /// `--maskele` kuralları: kalıpların yazılışını değiştirir.
    maskeler: Vec<String>,
}

impl Ayarlar {
    fn rapordan(ayarlar: &RaporAyarlari) -> Ayarlar {
        Ayarlar {
            esik: ayarlar.drain.similarity_threshold,
            konum: ayarlar.konum_turu,
            seviye: ayarlar.filtre.seviye,
            maskeler: ayarlar
                .maskeler
                .iter()
                .map(|kural| kural.text().to_owned())
                .collect(),
        }
    }
}

/// Okunan hafıza.
#[derive(Debug)]
pub struct Hafiza {
    secenek: HafizaSecenegi,
    /// Dosyanın okunan metni; dosya yoktuysa None.
    metin: Option<String>,
    ayarlar: Option<Ayarlar>,
    gruplar: Vec<Grup>,
}

/// Raporun hafızayla karşılaştırması: çıktıların yazdığı özet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HafizaOzeti {
    /// Dosyanın yazıldığı haliyle yolu.
    pub dosya: String,
    /// Dosya yoktu: karşılaştırılacak bir şey yok, `ilk_kez` boştur.
    pub yeni_dosya: bool,
    /// Hafızada olmayan satırlar: `KalipAnalizi::satirlar` içindeki sıraları, tablonun sırasıyla.
    pub ilk_kez: Vec<usize>,
    /// Hafızadaki grupların bu raporda da görülenleri ve görülmeyenleri.
    pub gorulen: usize,
    pub gorulmeyen: usize,
}

impl HafizaOzeti {
    /// Bölümün başlığı; metin, Markdown ve HTML aynı başlığı kullanır. `dosya`: dosyanın
    /// gösterilecek adı.
    pub fn basligi(&self, dosya: &str, satir_sayisi: usize) -> String {
        let bilinen = self.gorulen + self.gorulmeyen;
        match (lang::current(), self.yeni_dosya) {
            (Lang::Tr, true) => format!(
                "Hafıza ({dosya}): dosya yeni, karşılaştırılacak eski rapor yok; {satir_sayisi} grup kaydediliyor"
            ),
            (Lang::En, true) => format!(
                "Memory ({dosya}): new file, no earlier report to compare with; saving {}",
                lang::counted(satir_sayisi, "", "group", "groups")
            ),
            (Lang::Tr, false) => format!(
                "Hafıza ({dosya}): önceden bilinen {bilinen} grup; bu raporda görülen {}, görülmeyen {}",
                self.gorulen, self.gorulmeyen
            ),
            (Lang::En, false) => format!(
                "Memory ({dosya}): {} known before; {} seen in this report, {} not seen",
                lang::counted(bilinen, "", "group", "groups"),
                self.gorulen,
                self.gorulmeyen
            ),
        }
    }

    /// İlk kez görülenler listesinin başlığı.
    pub fn liste_basligi() -> &'static str {
        lang::pick("İlk kez görülenler", "First seen")
    }
}

/// Hafıza dosyası kullanılamadı.
#[derive(Debug)]
pub enum HafizaHatasi {
    Okuma(io::Error),
    Yazma(io::Error),
    /// Dosya bir hafıza dosyası değil ya da bozuk. Neden, Türkçe ve İngilizce.
    Bozuk([String; 2]),
    /// Dosya daha yeni bir veylog'un.
    YeniSurum,
}

impl fmt::Display for HafizaHatasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let klasor = |hata: &io::Error| hata.kind() == io::ErrorKind::IsADirectory;
        match (self, lang::current()) {
            (HafizaHatasi::Okuma(hata) | HafizaHatasi::Yazma(hata), dil) if klasor(hata) => f
                .write_str(match dil {
                    Lang::Tr => "bu bir klasör; bir dosya verin",
                    Lang::En => "this is a directory; give a file",
                }),
            (HafizaHatasi::Okuma(hata), Lang::Tr) => write!(f, "okunamadı: {hata}"),
            (HafizaHatasi::Okuma(hata), Lang::En) => write!(f, "cannot be read: {hata}"),
            (HafizaHatasi::Yazma(hata), Lang::Tr) => write!(f, "yazılamadı: {hata}"),
            (HafizaHatasi::Yazma(hata), Lang::En) => write!(f, "cannot be written: {hata}"),
            (HafizaHatasi::Bozuk([tr, _]), Lang::Tr) => write!(
                f,
                "geçerli bir veylog hafızası değil ({tr}); dosyaya dokunulmadı"
            ),
            (HafizaHatasi::Bozuk([_, en]), Lang::En) => {
                write!(
                    f,
                    "not a valid veylog memory ({en}); the file was not changed"
                )
            }
            (HafizaHatasi::YeniSurum, Lang::Tr) => {
                f.write_str("daha yeni bir veylog ile yazılmış; veylog'u güncelleyin")
            }
            (HafizaHatasi::YeniSurum, Lang::En) => {
                f.write_str("written by a newer veylog; update veylog")
            }
        }
    }
}

impl std::error::Error for HafizaHatasi {}

fn bozuk(tr: impl Into<String>, en: impl Into<String>) -> HafizaHatasi {
    HafizaHatasi::Bozuk([tr.into(), en.into()])
}

impl Hafiza {
    /// Hafızayı okur. Dosya yoksa boş bir hafızayla başlanır; salt okunur istendiyse hatadır:
    /// karşılaştırılacak bir şey yokken "yeni hata yok" demek yanıltırdı.
    pub fn ac(secenek: &HafizaSecenegi) -> Result<Hafiza, HafizaHatasi> {
        let mut hafiza = Hafiza {
            secenek: secenek.clone(),
            metin: None,
            ayarlar: None,
            gruplar: Vec::new(),
        };
        if secenek.dosya.is_dir() {
            return Err(HafizaHatasi::Okuma(io::ErrorKind::IsADirectory.into()));
        }
        let dosya = match File::open(&secenek.dosya) {
            Ok(dosya) => dosya,
            Err(hata) if hata.kind() == io::ErrorKind::NotFound && !secenek.salt_okunur => {
                return Ok(hafiza);
            }
            Err(hata) => return Err(HafizaHatasi::Okuma(hata)),
        };
        let mut baytlar = Vec::new();
        // Sınırdan bir bayt fazlası istenir: aşıldığı böyle anlaşılır
        dosya
            .take(EN_BUYUK_DOSYA + 1)
            .read_to_end(&mut baytlar)
            .map_err(HafizaHatasi::Okuma)?;
        if baytlar.len() as u64 > EN_BUYUK_DOSYA {
            return Err(bozuk("dosya çok büyük", "the file is too large"));
        }
        let metin =
            String::from_utf8(baytlar).map_err(|_| bozuk("UTF-8 değil", "it is not UTF-8"))?;
        let (ayarlar, gruplar) = coz(&metin)?;
        hafiza.ayarlar = Some(ayarlar);
        hafiza.gruplar = gruplar;
        hafiza.metin = Some(metin);
        Ok(hafiza)
    }

    /// Hafıza başka ayarlarla doldurulduysa uyarı: kalıplar değişeceği için bilinen gruplar
    /// yeni görünebilir. Aynıysa ya da dosya yeniyse None.
    pub fn ayar_uyarisi(&self, rapor: &RaporAyarlari) -> Option<String> {
        let eski = self.ayarlar.as_ref()?;
        let yeni = Ayarlar::rapordan(rapor);
        let mut farklar = Vec::new();
        if eski.esik != yeni.esik {
            farklar.push(format!(
                "{} {} → {}",
                lang::option_name("--esik"),
                ondalik(eski.esik),
                ondalik(yeni.esik)
            ));
        }
        if eski.konum != yeni.konum {
            farklar.push(format!(
                "{} {} → {}",
                lang::option_name("--konum"),
                eski.konum.gosterilen_ad(),
                yeni.konum.gosterilen_ad()
            ));
        }
        // Hafıza daha düşük seviyeleri de tanıyorsa sorun yoktur
        if let Some(seviye) = eski.seviye
            && yeni.seviye.is_none_or(|yeni| yeni < seviye)
        {
            farklar.push(format!(
                "{} {} → {}",
                lang::option_name("--seviye"),
                seviye.ad().to_lowercase(),
                yeni.seviye.map_or_else(
                    || lang::pick("yok", "none").to_owned(),
                    |seviye| seviye.ad().to_lowercase()
                )
            ));
        }
        // Kuralların sırası da sonucu değiştirir
        if eski.maskeler != yeni.maskeler {
            let yaz = |kurallar: &[String]| match kurallar {
                [] => lang::pick("yok", "none").to_owned(),
                _ => gorunur(&kurallar.join(" ")).into_owned(),
            };
            farklar.push(format!(
                "{} {} → {}",
                lang::option_name("--maskele"),
                yaz(&eski.maskeler),
                yaz(&yeni.maskeler)
            ));
        }
        if farklar.is_empty() {
            return None;
        }
        let (dosya, farklar) = (self.yolu(), farklar.join(", "));
        Some(match lang::current() {
            Lang::Tr => format!(
                "Uyarı: {dosya} başka ayarlarla doldurulmuş ({farklar}); bilinen hatalar ilk kez görülmüş gibi çıkabilir."
            ),
            Lang::En => format!(
                "Warning: {dosya} was filled with other settings ({farklar}); known errors may appear as first seen."
            ),
        })
    }

    /// Dosyanın mesajlarda gösterilecek yolu.
    pub fn yolu(&self) -> String {
        gorunur(&self.secenek.dosya.display().to_string()).into_owned()
    }

    /// Rapordaki satırları hafızayla karşılaştırır. `--ilk` sınırına bakılmaz: gösterilmeyen
    /// satırlar da karşılaştırılır ve hatırlanır.
    pub fn karsilastir(&self, analiz: &KalipAnalizi) -> HafizaOzeti {
        let dizin = Dizin::new(&self.gruplar);
        let mut gorulen = HashSet::new();
        let mut ilk_kez = Vec::new();
        for (sira, satir) in satirlar(analiz).enumerate() {
            let eslesen = dizin.bul(&satir);
            if eslesen.is_empty() {
                ilk_kez.push(sira);
            }
            gorulen.extend(eslesen);
        }
        let yeni_dosya = self.metin.is_none();
        if yeni_dosya {
            ilk_kez.clear();
        }
        HafizaOzeti {
            dosya: self.secenek.dosya.display().to_string(),
            yeni_dosya,
            ilk_kez,
            gorulen: gorulen.len(),
            gorulmeyen: self.gruplar.len() - gorulen.len(),
        }
    }

    /// Raporu hafızaya katar ve dosyayı yazar; salt okunursa hiçbir şey yapmaz. Dönen sayı:
    /// sınır aşıldığı için atılan eski gruplar.
    pub fn guncelle(
        self,
        analiz: &KalipAnalizi,
        rapor: &RaporAyarlari,
    ) -> Result<usize, HafizaHatasi> {
        if self.secenek.salt_okunur {
            return Ok(0);
        }
        let mut ayarlar = Ayarlar::rapordan(rapor);
        if let Some(eski) = &self.ayarlar {
            // En geniş kapsam: bir kez bütün seviyelerle doldurulduysa öyle kalır
            ayarlar.seviye = eski.seviye.min(ayarlar.seviye);
        }
        let (gruplar, atilan) = sinirla(katistir(&self.gruplar, analiz), EN_COK_GRUP);
        let yeni = yaz(&ayarlar, &gruplar);
        // Değişmeyen dosyaya dokunulmaz
        if self.metin.as_deref() != Some(yeni.as_str()) {
            dosyayi_yaz(&self.secenek.dosya, yeni.as_bytes()).map_err(HafizaHatasi::Yazma)?;
        }
        Ok(atilan)
    }
}

/// Raporun satırları hafızadaki halleriyle, tablonun sırasında.
fn satirlar(analiz: &KalipAnalizi) -> impl Iterator<Item = Grup> {
    analiz.satirlar.iter().map(|satir| Grup {
        kalip: satir.kalip.clone(),
        istisna: satir.parmak_izi.as_ref().map(Istisna::parmak_izinden),
        seviye: satir.seviye,
        ilk: satir.ilk,
        son: satir.son,
    })
}

/// Raporun satırlarını eski gruplara katar.
///
/// Yeni bir kalıp hiçbir zaman uydurulmaz: hafızada yalnızca bir raporda görülmüş kalıplar
/// durur. Satır hafızadaki bir grubun kapsamındaysa o grup güncellenir. Satırın kalıbı daha
/// genelse kendi grubu olur; ilk görülme zamanını eşleştiği eski gruplardan alır ve onun
/// kapsadıkları silinir.
fn katistir(eski: &[Grup], analiz: &KalipAnalizi) -> Vec<Grup> {
    let dizin = Dizin::new(eski);
    let mut gruplar: Vec<Grup> = eski.to_vec();
    let mut guncellenen = HashSet::new();
    let mut kapsanan = HashSet::new();
    let mut eklenen: HashMap<(Option<Istisna>, String), Grup> = HashMap::new();
    for mut satir in satirlar(analiz) {
        let eslesen = dizin.bul(&satir);
        let kapsar = |genis: &Grup, dar: &Grup| {
            genis.istisna == dar.istisna && kapsar(&genis.kalip, &dar.kalip)
        };
        let hedef = eslesen
            .iter()
            .copied()
            .find(|&sira| eski[sira].kalip == satir.kalip && eski[sira].istisna == satir.istisna)
            .or_else(|| {
                let mut adaylar = eslesen.iter().copied();
                adaylar.find(|&sira| kapsar(&eski[sira], &satir))
            });
        if let Some(hedef) = hedef {
            gruplar[hedef].kat(&satir);
            guncellenen.insert(hedef);
            continue;
        }
        for &sira in &eslesen {
            satir.kat(&eski[sira]);
            if kapsar(&satir, &eski[sira]) {
                kapsanan.insert(sira);
            }
        }
        eklenen
            .entry((satir.istisna.clone(), satir.kalip.clone()))
            .and_modify(|grup| grup.kat(&satir))
            .or_insert(satir);
    }
    let mut sira = 0;
    gruplar.retain(|_| {
        sira += 1;
        !kapsanan.contains(&(sira - 1)) || guncellenen.contains(&(sira - 1))
    });
    gruplar.extend(eklenen.into_values());
    gruplar
}

impl Grup {
    /// Aynı grubun başka bir görülmesi: seviye yükselebilir, zaman aralığı genişleyebilir.
    fn kat(&mut self, diger: &Grup) {
        self.seviye = self.seviye.max(diger.seviye);
        self.ilk = self.ilk.min(diger.ilk);
        self.son = self.son.max(diger.son);
    }

    /// Dosyadaki sırası: istisnalar sınıf, dosya ve fonksiyona göre; sonra kalıba göre.
    fn anahtar(&self) -> (&Option<Istisna>, &str) {
        (&self.istisna, &self.kalip)
    }
}

/// Sınırı aşan grupların en uzun süredir görülmeyenlerini atar, kalanları dosyadaki sırasına
/// dizer. Dönen sayı atılanlarınkidir.
fn sinirla(mut gruplar: Vec<Grup>, sinir: usize) -> (Vec<Grup>, usize) {
    let atilan = gruplar.len().saturating_sub(sinir);
    gruplar.sort_by(|a, b| {
        b.son
            .cmp(&a.son)
            .then_with(|| a.anahtar().cmp(&b.anahtar()))
    });
    gruplar.truncate(sinir);
    gruplar.sort_by(|a, b| a.anahtar().cmp(&b.anahtar()));
    (gruplar, atilan)
}

/// Eşleşebilecek grupları birbirine bağlayan anahtar: istisnanın sınıfı ve dosyası, kalıbın
/// belirteç sayısı.
type Kova<'g> = (Option<(&'g str, Option<&'g str>)>, usize);

/// Hafızadaki grupların arama dizini.
struct Dizin<'g> {
    gruplar: &'g [Grup],
    /// Her grubun belirteçleri: arama sırasında yeniden bölünmesinler.
    belirtecler: Vec<Vec<&'g str>>,
    kovalar: HashMap<Kova<'g>, Vec<usize>>,
}

fn kova(grup: &Grup, belirtec_sayisi: usize) -> Kova<'_> {
    let istisna = grup.istisna.as_ref();
    (
        istisna.map(|istisna| (istisna.sinif.as_str(), istisna.dosya.as_deref())),
        belirtec_sayisi,
    )
}

impl<'g> Dizin<'g> {
    fn new(gruplar: &'g [Grup]) -> Dizin<'g> {
        let mut kovalar: HashMap<Kova<'g>, Vec<usize>> = HashMap::new();
        let mut belirtecler = Vec::with_capacity(gruplar.len());
        for (sira, grup) in gruplar.iter().enumerate() {
            let bolunmus: Vec<&str> = grup.kalip.split_whitespace().collect();
            kovalar
                .entry(kova(grup, bolunmus.len()))
                .or_default()
                .push(sira);
            belirtecler.push(bolunmus);
        }
        Dizin {
            gruplar,
            belirtecler,
            kovalar,
        }
    }

    /// Aynı hata sayılan gruplar, dosyadaki sıralarıyla.
    fn bul(&self, aranan: &Grup) -> Vec<usize> {
        let belirtecler: Vec<&str> = aranan.kalip.split_whitespace().collect();
        let Some(adaylar) = self.kovalar.get(&kova(aranan, belirtecler.len())) else {
            return Vec::new();
        };
        adaylar
            .iter()
            .copied()
            .filter(|&sira| {
                let yer = match (&self.gruplar[sira].istisna, &aranan.istisna) {
                    (Some(bu), Some(o)) => bu.ayni_yer(o),
                    // Kova ikisinin de istisnasız olduğunu söyler
                    _ => true,
                };
                yer && ayni_kalip(
                    &self.belirtecler[sira],
                    &belirtecler,
                    aranan.istisna.is_some(),
                )
            })
            .collect()
    }
}

/// Belirteçteki `<*>`ın iki yanındaki sabit metin: `kullanıcı=<*>,` → `kullanıcı=` ve `,`.
fn joker_yanlari(belirtec: &str) -> Option<(&str, &str)> {
    belirtec.split_once(WILDCARD)
}

/// İki belirteç aynı konumun iki hali olabilir mi? Aynıdırlar ya da birinin `<*>`ı ötekini de
/// anlatır. İkisinde de `<*>` varsa sabit yanları çelişmemelidir: `a=<*>` ile `<*>` olabilir,
/// `a=<*>` ile `b=<*>` olamaz.
fn ayni_konum(a: &str, b: &str) -> bool {
    a == b
        || match (joker_yanlari(a), joker_yanlari(b)) {
            (Some((a_bas, a_son)), Some((b_bas, b_son))) => {
                (a_bas.starts_with(b_bas) || b_bas.starts_with(a_bas))
                    && (a_son.ends_with(b_son) || b_son.ends_with(a_son))
            }
            _ => belirteci_kapsar(a, b) || belirteci_kapsar(b, a),
        }
}

/// `genis` belirtecinin `<*>`ı `dar`ı da anlatıyor mu?
fn belirteci_kapsar(genis: &str, dar: &str) -> bool {
    genis == dar
        || joker_yanlari(genis).is_some_and(|(bas, son)| {
            dar.strip_prefix(bas)
                .is_some_and(|kalan| kalan.ends_with(son))
        })
}

/// Aynı uzunluktaki iki kalıp aynı mesajları anlatıyor olabilir mi? Her konumda aynı şeyi
/// anlatabilirler (`ayni_konum`). `istisna`: kimliği istisna da belirliyorsa ortak kelime
/// aranmaz.
fn ayni_kalip(a: &[&str], b: &[&str], istisna: bool) -> bool {
    let mut ortak_kelime = false;
    for (a, b) in a.iter().zip(b) {
        if a == b {
            ortak_kelime |= has_word(a);
        } else if !ayni_konum(a, b) {
            return false;
        }
    }
    ortak_kelime || istisna || a == b
}

/// `genis` kalıbı `dar`ın anlattığı her mesajı anlatıyor mu? Belirteç sayıları aynıdır.
fn kapsar(genis: &str, dar: &str) -> bool {
    genis
        .split_whitespace()
        .zip(dar.split_whitespace())
        .all(|(genis, dar)| belirteci_kapsar(genis, dar))
}

/// Hafıza dosyasının metni.
fn yaz(ayarlar: &Ayarlar, gruplar: &[Grup]) -> String {
    let metin = |metin: &str| Json::Metin(metin.to_owned());
    let varsa = |deger: Option<&str>| deger.map_or(Json::Yok, metin);
    let gruplar = gruplar
        .iter()
        .map(|grup| {
            let istisna = grup.istisna.as_ref().map_or(Json::Yok, |istisna| {
                Json::Nesne(vec![
                    ("class", metin(&istisna.sinif)),
                    ("file", varsa(istisna.dosya.as_deref())),
                    ("function", varsa(istisna.uye.as_deref())),
                    (
                        "line",
                        istisna
                            .satir
                            .map_or(Json::Yok, |satir| Json::Sayi(satir as usize)),
                    ),
                ])
            });
            Json::Nesne(vec![
                ("pattern", metin(&grup.kalip)),
                ("exception", istisna),
                ("level", metin(grup.seviye.ad())),
                ("first", Json::Metin(grup.ilk.to_string())),
                ("last", Json::Metin(grup.son.to_string())),
            ])
        })
        .collect();
    let belge = Json::Nesne(vec![
        ("format", metin(TUR)),
        ("format_version", Json::Sayi(BICIM_SURUMU as usize)),
        (
            "settings",
            Json::Nesne(vec![
                ("threshold", Json::Ondalik(ayarlar.esik)),
                ("location", metin(ayarlar.konum.ingilizce_ad())),
                ("min_level", varsa(ayarlar.seviye.map(|seviye| seviye.ad()))),
                (
                    "masks",
                    Json::Dizi(ayarlar.maskeler.iter().map(|kural| metin(kural)).collect()),
                ),
            ]),
        ),
        ("groups", Json::Dizi(gruplar)),
    ]);
    let mut cikti = Vec::new();
    belge.yaz(&mut cikti, 0).expect("belleğe yazma");
    cikti.push(b'\n');
    String::from_utf8(cikti).expect("JSON yazıcı UTF-8 yazar")
}

/// Hafıza dosyasını okur. Tanınmayan alanlar yok sayılır; eksik ya da yanlış türde bir alan
/// hatadır: yarım okunan bir hafıza sonraki yazmada geri kalanını silerdi.
fn coz(metin: &str) -> Result<(Ayarlar, Vec<Grup>), HafizaHatasi> {
    // Bazı düzenleyiciler dosyanın başına BOM koyar
    let metin = metin.strip_prefix('\u{feff}').unwrap_or(metin);
    let belge = oku(metin).map_err(|hata| {
        bozuk(
            format!("geçerli JSON değil, {}. bayt", hata.konum),
            format!("not valid JSON, byte {}", hata.konum),
        )
    })?;
    if belge.alan("format").and_then(Deger::ham_metin) != Some(TUR) {
        return Err(bozuk(
            format!("\"format\" alanı \"{TUR}\" değil"),
            format!("\"format\" is not \"{TUR}\""),
        ));
    }
    let surum = belge.alan("format_version").and_then(sayi);
    match surum {
        Some(BICIM_SURUMU) => {}
        Some(surum) if surum > BICIM_SURUMU => return Err(HafizaHatasi::YeniSurum),
        _ => return Err(eksik("format_version")),
    }
    let ayarlar = belge.alan("settings").ok_or_else(|| eksik("settings"))?;
    let ayarlar = Ayarlar {
        esik: match ayarlar.alan("threshold") {
            Some(Deger::Sayi(yazi)) => yazi.parse().map_err(|_| eksik("threshold"))?,
            _ => return Err(eksik("threshold")),
        },
        konum: ayarlar
            .alan("location")
            .and_then(Deger::ham_metin)
            .and_then(KonumTuru::ayristir)
            .ok_or_else(|| eksik("location"))?,
        seviye: match ayarlar.alan("min_level") {
            Some(Deger::Yok) => None,
            deger => Some(seviye(deger).ok_or_else(|| eksik("min_level"))?),
        },
        maskeler: ayarlar
            .alan("masks")
            .and_then(Deger::ogeler)
            .and_then(|kurallar| {
                kurallar
                    .iter()
                    .map(|kural| Some(kural.metin()?.to_string()))
                    .collect()
            })
            .ok_or_else(|| eksik("masks"))?,
    };
    let gruplar = belge
        .alan("groups")
        .and_then(Deger::ogeler)
        .ok_or_else(|| eksik("groups"))?;
    let gruplar = gruplar.iter().enumerate().map(|(sira, grup)| {
        grup_coz(grup).ok_or_else(|| {
            bozuk(
                format!("{}. grup okunamadı", sira + 1),
                format!("group {} cannot be read", sira + 1),
            )
        })
    });
    Ok((ayarlar, gruplar.collect::<Result<_, _>>()?))
}

fn eksik(alan: &str) -> HafizaHatasi {
    bozuk(
        format!("\"{alan}\" alanı yok ya da geçersiz"),
        format!("\"{alan}\" is missing or not valid"),
    )
}

fn sayi(deger: &Deger<'_>) -> Option<u32> {
    match deger {
        Deger::Sayi(yazi) => yazi.parse().ok(),
        _ => None,
    }
}

fn seviye(deger: Option<&Deger<'_>>) -> Option<Seviye> {
    let ad = deger?.ham_metin()?;
    Seviye::HEPSI.into_iter().find(|seviye| seviye.ad() == ad)
}

fn grup_coz(grup: &Deger<'_>) -> Option<Grup> {
    let metin = |deger: Option<&Deger<'_>>| Some(deger?.metin()?.into_owned());
    // Dışarıdaki Option alanın geçerli olduğunu, içerideki dolu olduğunu söyler
    let varsa = |deger: Option<&Deger<'_>>| match deger? {
        Deger::Yok => Some(None),
        deger => Some(Some(deger.metin()?.into_owned())),
    };
    let zaman = |deger: Option<&Deger<'_>>| {
        let yazi = deger?.ham_metin()?;
        is_record_time(yazi).then(|| DateTime::from_record(yazi))
    };
    let istisna = match grup.alan("exception")? {
        Deger::Yok => None,
        istisna => Some(Istisna {
            sinif: metin(istisna.alan("class"))?,
            dosya: varsa(istisna.alan("file"))?,
            uye: varsa(istisna.alan("function"))?,
            satir: match istisna.alan("line")? {
                Deger::Yok => None,
                satir => Some(sayi(satir)?),
            },
        }),
    };
    Some(Grup {
        kalip: metin(grup.alan("pattern"))?,
        istisna,
        seviye: seviye(grup.alan("level"))?,
        ilk: zaman(grup.alan("first"))?,
        son: zaman(grup.alan("last"))?,
    })
}

/// Dosyayı bütün halinde değiştirir: önce aynı klasörde geçici bir dosya, sonra yeniden
/// adlandırma. Yarıda kesilirse eski dosya olduğu gibi kalır.
fn dosyayi_yaz(yol: &Path, icerik: &[u8]) -> io::Result<()> {
    // Bir bağlantıysa gösterdiği dosya değişsin, bağlantının kendisi değil
    let hedef = match fs::canonicalize(yol) {
        Ok(hedef) => hedef,
        Err(hata) if hata.kind() == io::ErrorKind::NotFound => yol.to_path_buf(),
        Err(hata) => return Err(hata),
    };
    let ad = hedef.file_name().unwrap_or_default().to_string_lossy();
    let gecici = hedef.with_file_name(format!(".{ad}.{}.tmp", process::id()));
    let mut secenekler = OpenOptions::new();
    secenekler.write(true).create_new(true);
    // Kalıplar kişisel bilgi içerebilir: yeni dosyayı yalnızca sahibi okur. Var olan dosyanın
    // izinleri korunur.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut secenekler, 0o600);
    let mut dosya = secenekler.open(&gecici)?;
    let sonuc = dosya
        .write_all(icerik)
        .and_then(|()| match fs::metadata(&hedef) {
            Ok(eski) => dosya.set_permissions(eski.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|()| dosya.sync_all());
    drop(dosya);
    sonuc
        .and_then(|()| fs::rename(&gecici, &hedef))
        .inspect_err(|_| {
            let _ = fs::remove_file(&gecici);
        })
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::mask::CustomMask;
    use crate::rapor::Ozet;

    const ORNEK_LOG: &str = include_str!("../ornekler/laravel.log");

    fn ozet(log: &str) -> Ozet {
        ayarla(log, &RaporAyarlari::default())
    }

    fn ayarla(log: &str, ayarlar: &RaporAyarlari) -> Ozet {
        Ozet::metinden("laravel.log", log, ayarlar).unwrap()
    }

    /// Bellekteki bir hafıza: `metin` None ise dosya henüz yoktur.
    fn hafiza(metin: Option<&str>) -> Hafiza {
        let cozulen = metin.map(|metin| coz(metin).unwrap());
        let (ayarlar, gruplar) = cozulen.unzip();
        Hafiza {
            secenek: HafizaSecenegi {
                dosya: PathBuf::from("hafiza.json"),
                salt_okunur: false,
            },
            metin: metin.map(str::to_owned),
            ayarlar,
            gruplar: gruplar.unwrap_or_default(),
        }
    }

    /// Loglar sırayla özetlenip hafızaya katılınca dosyanın metni.
    fn doldur(loglar: &[&str]) -> String {
        let mut metin: Option<String> = None;
        for log in loglar {
            let ozet = ozet(log);
            let eski = hafiza(metin.as_deref());
            let (gruplar, _) = sinirla(katistir(&eski.gruplar, &ozet.analiz), EN_COK_GRUP);
            metin = Some(yaz(&Ayarlar::rapordan(&ozet.ayarlar), &gruplar));
        }
        metin.unwrap()
    }

    /// `bilinen` loglardan sonra `yeni` logda ilk kez görülen kalıplar.
    fn ilk_kez(bilinen: &[&str], yeni: &str) -> Vec<String> {
        let ozet = ozet(yeni);
        let sonuc = hafiza(Some(&doldur(bilinen))).karsilastir(&ozet.analiz);
        let kalip = |&sira: &usize| ozet.analiz.satirlar[sira].kalip.clone();
        sonuc.ilk_kez.iter().map(kalip).collect()
    }

    fn satir(saat: u32, seviye: &str, mesaj: &str) -> String {
        format!(
            "[2026-10-24 10:{:02}:{:02}] local.{seviye}: {mesaj}\n",
            saat / 60,
            saat % 60
        )
    }

    /// Uygulama kodunda, verilen satırda ve fonksiyonda oluşan bir hata.
    fn istisna(no: u32, fonksiyon: &str) -> String {
        format!(
            "[2026-10-24 10:00:00] local.ERROR: Sepet boş {{\"exception\":\"[object] (App\\\\Hatalar\\\\SepetHatasi(code: 0): Sepet boş at /var/www/app/Services/Sepet.php:{no})\n[stacktrace]\n#0 /var/www/vendor/laravel/framework/src/a.php(5): App\\\\Services\\\\Sepet->{fonksiyon}()\n#1 {{main}}\n\"}}\n"
        )
    }

    #[test]
    fn ayni_log_hafizayi_degistirmez_ve_ilk_kez_sayilmaz() {
        let bir = doldur(&[ORNEK_LOG]);
        assert_eq!(doldur(&[ORNEK_LOG, ORNEK_LOG]), bir);
        assert!(ilk_kez(&[ORNEK_LOG], ORNEK_LOG).is_empty());
        let ozet = ozet(ORNEK_LOG);
        let sonuc = hafiza(Some(&bir)).karsilastir(&ozet.analiz);
        assert_eq!(
            (sonuc.gorulen, sonuc.gorulmeyen, sonuc.yeni_dosya),
            (ozet.analiz.satirlar.len(), 0, false)
        );
    }

    #[test]
    fn yazilan_dosya_aynen_okunur() {
        // Tırnak, ters bölü, kontrol karakteri ve Türkçe harf taşıyan kalıplar da
        let log =
            satir(0, "ERROR", "Yol \"C:\\proje\" \u{1b}[31m açılamadı ş") + &istisna(12, "topla");
        let ozet = ozet(&log);
        let gruplar: Vec<Grup> = satirlar(&ozet.analiz).collect();
        let ayarlar = Ayarlar {
            esik: 0.7,
            konum: KonumTuru::Satir,
            seviye: Some(Seviye::Warning),
            maskeler: vec!["KOD=\\d\"ş".to_owned(), "B=x".to_owned()],
        };
        assert_eq!(coz(&yaz(&ayarlar, &gruplar)).unwrap(), (ayarlar, gruplar));
        // Çıktı geçerli JSON'dur
        let json: serde_json::Value = serde_json::from_str(&doldur(&[&log])).unwrap();
        assert_eq!(json["format"], "veylog-memory");
        assert_eq!(json["groups"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn hafizada_ham_ornek_ve_sayi_yoktur() {
        let log = satir(0, "INFO", "Kullanıcı ali@example.com 381 giriş yaptı");
        let metin = doldur(&[&log]);
        assert!(!metin.contains("ali@") && !metin.contains("381"), "{metin}");
        assert!(
            metin.contains("Kullanıcı <EMAIL> <NUM> giriş yaptı"),
            "{metin}"
        );
    }

    #[test]
    fn yeni_dosyada_ilk_kez_listesi_bostur() {
        let ozet = ozet(ORNEK_LOG);
        let sonuc = hafiza(None).karsilastir(&ozet.analiz);
        assert!(sonuc.yeni_dosya && sonuc.ilk_kez.is_empty());
    }

    #[test]
    fn yeni_hata_bulunur_eskisi_unutulmaz() {
        let eski = satir(0, "ERROR", "Ödeme servisi yanıt vermedi");
        let yeni = satir(5, "ERROR", "Kargo servisi kapalı");
        let ikisi = eski.clone() + &yeni;
        assert_eq!(ilk_kez(&[&eski], &ikisi), ["Kargo servisi kapalı"]);
        // Arada görülmeyen hata da bilinir
        assert!(ilk_kez(&[&eski, &yeni], &eski).is_empty());
    }

    /// Bir günün logunda tek değer gören kalıp ertesi gün `<*>` olabilir, tersi de.
    #[test]
    fn kalip_genelleserek_de_ozelleserek_de_taninir() {
        let is = |ad: &str| {
            satir(
                0,
                "ERROR",
                &format!("Zamanlanmış görev başarısız oldu: {ad}"),
            )
        };
        let bir = is("App\\Jobs\\RaporGonder");
        let cok: String = ["Bir", "Iki", "Uc", "Dort"]
            .iter()
            .map(|ad| is(&format!("App\\Jobs\\{ad}")))
            .collect();
        let genel = "Zamanlanmış görev başarısız oldu: <*>";
        assert_eq!(ozet(&cok).analiz.satirlar[0].kalip, genel);
        assert!(ilk_kez(&[&bir], &cok).is_empty());
        assert!(ilk_kez(&[&cok], &bir).is_empty());
        // Genel kalıp özel olanı kapsar: hafızada yalnızca genel kalıp kalır
        for sira in [[bir.as_str(), &cok], [&cok, &bir]] {
            let metin = doldur(&sira);
            assert_eq!(metin.matches("\"pattern\"").count(), 1, "{metin}");
            assert!(metin.contains(genel), "{metin}");
        }
    }

    #[test]
    fn genellesen_kalip_ilk_gorulme_zamanini_korur() {
        let zaman = |gun: u32, ad: &str| {
            format!(
                "[2026-10-{gun} 10:00:00] local.ERROR: Zamanlanmış görev başarısız oldu: App\\Jobs\\{ad}\n"
            )
        };
        let cok = zaman(24, "Bir") + &zaman(24, "Iki") + &zaman(24, "Uc");
        let metin = doldur(&[&zaman(20, "Eski"), &cok]);
        assert!(
            metin.contains("\"first\": \"2026-10-20 10:00:00\""),
            "{metin}"
        );
        assert!(
            metin.contains("\"last\": \"2026-10-24 10:00:00\""),
            "{metin}"
        );
    }

    #[test]
    fn yalnizca_jokerlerden_olusan_kalip_her_seyi_bilmez() {
        assert!(!ayni_kalip(&["<*>", "<*>"], &["Disk", "dolu"], false));
        assert!(!ayni_kalip(&["<*>", "<NUM>"], &["Hata", "<NUM>"], false));
        assert!(ayni_kalip(&["<*>", "<*>"], &["<*>", "<*>"], false));
        assert!(ayni_kalip(&["Disk", "<*>"], &["Disk", "dolu"], false));
        assert!(!ayni_kalip(&["Disk", "boş"], &["Disk", "dolu"], false));
        // İstisnanın sınıfı ve yeri kimliği zaten belirler
        assert!(ayni_kalip(&["<*>", "<*>"], &["Disk", "dolu"], true));
    }

    #[test]
    fn jokerin_yanindaki_sabit_metin_kimligin_parcasidir() {
        let ayni = |a: &str, b: &str| ayni_kalip(&["Giriş", a], &["Giriş", b], false);
        // Dün tek kullanıcı, bugün çok; başka bir gün anahtarsız bir değer de geldi
        assert!(ayni("kullanıcı=<*>,", "kullanıcı=ayşe,"));
        assert!(ayni("kullanıcı=<*>,", "<*>"));
        assert!(ayni("kullanıcı=<*>,", "kullanıcı=<*>"));
        // Anahtarı ya da noktalaması başka olan başka bir konumdur
        assert!(!ayni("kullanıcı=<*>", "kuyruk=ayşe"));
        assert!(!ayni("kullanıcı=<*>", "kuyruk=<*>"));
        assert!(!ayni("kullanıcı=<*>,", "kullanıcı=ayşe"));
        assert!(kapsar("Giriş <*>", "Giriş kullanıcı=<*>"));
        assert!(kapsar("Giriş kullanıcı=<*>", "Giriş kullanıcı=ayşe"));
        assert!(!kapsar("Giriş kullanıcı=<*>", "Giriş <*>"));
        // Ortak olan yalnızca noktalama: hiçbir şey bildirmez
        assert!(!ayni_kalip(&["'<*>'", "<*>"], &["'<*>'", "dolu"], false));
    }

    #[test]
    fn istisnanin_satiri_degil_fonksiyonu_kimliktir() {
        assert!(ilk_kez(&[&istisna(12, "topla")], &istisna(40, "topla")).is_empty());
        assert_eq!(
            ilk_kez(&[&istisna(12, "topla")], &istisna(12, "bosalt")),
            ["Sepet boş"]
        );
    }

    #[test]
    fn fonksiyonu_bilinmeyen_yer_dosyayla_taninir() {
        let yer = |uye: Option<&str>, satir| Istisna {
            sinif: "E".to_owned(),
            dosya: Some("app/A.php".to_owned()),
            uye: uye.map(str::to_owned),
            satir,
        };
        assert!(yer(Some("a"), None).ayni_yer(&yer(None, Some(3))));
        assert!(!yer(Some("a"), None).ayni_yer(&yer(Some("b"), None)));
        assert!(!yer(None, Some(3)).ayni_yer(&yer(None, Some(4))));
    }

    #[test]
    fn sinir_en_eski_gorulenleri_atar() {
        let grup = |kalip: &str, gun: u32| Grup {
            kalip: kalip.to_owned(),
            istisna: None,
            seviye: Seviye::Error,
            ilk: DateTime::from_record("2026-10-01 00:00:00"),
            son: DateTime::from_record(&format!("2026-10-{gun:02} 00:00:00")),
        };
        let (kalan, atilan) = sinirla(vec![grup("c", 3), grup("a", 1), grup("b", 2)], 2);
        let kalan: Vec<&str> = kalan.iter().map(|grup| grup.kalip.as_str()).collect();
        assert_eq!((kalan, atilan), (vec!["b", "c"], 1));
    }

    #[test]
    fn bozuk_dosyalar_reddedilir() {
        let gecerli = doldur(&[ORNEK_LOG]);
        for bozuk in [
            String::new(),
            "{}".to_owned(),
            "[]".to_owned(),
            gecerli[..gecerli.len() / 2].to_owned(),
            gecerli.replace("veylog-memory", "baska"),
            gecerli.replace("\"format_version\": 1", "\"format_version\": \"1\""),
            gecerli.replace("\"format_version\": 1", "\"format_version\": 0"),
            gecerli.replacen("\"level\": \"", "\"level\": \"YOK", 1),
            gecerli.replacen("\"first\": \"2026", "\"first\": \"x", 1),
            gecerli.replacen("\"first\": \"2026-10", "\"first\": \"2026-13", 1),
            gecerli.replacen("\"pattern\"", "\"baska\"", 1),
            gecerli.replace("\"groups\"", "\"baska\""),
            gecerli.replace("\"location\": \"method\"", "\"location\": \"yok\""),
        ] {
            assert!(
                matches!(coz(&bozuk), Err(HafizaHatasi::Bozuk(_))),
                "{}",
                &bozuk[..bozuk.len().min(300)]
            );
        }
        let yeni = gecerli.replace("\"format_version\": 1", "\"format_version\": 2");
        assert!(matches!(coz(&yeni), Err(HafizaHatasi::YeniSurum)));
        // Tanınmayan bir alan ve BOM sorun değildir
        let ek = gecerli.replace("\"groups\"", "\"note\": \"x\",\n  \"groups\"");
        assert!(coz(&ek).is_ok() && coz(&format!("\u{feff}{gecerli}")).is_ok());
    }

    #[test]
    fn ayar_farklari_uyarilir() {
        let mut ayarlar = RaporAyarlari::default();
        let metin = doldur(&[ORNEK_LOG]);
        assert_eq!(hafiza(Some(&metin)).ayar_uyarisi(&ayarlar), None);
        assert_eq!(hafiza(None).ayar_uyarisi(&ayarlar), None);
        // Hafıza bütün seviyeleri biliyorsa daha dar bir filtre sorun değildir
        ayarlar.filtre.seviye = Some(Seviye::Error);
        assert_eq!(hafiza(Some(&metin)).ayar_uyarisi(&ayarlar), None);
        let dar = metin.replace("\"min_level\": null", "\"min_level\": \"CRITICAL\"");
        ayarlar.drain.similarity_threshold = 0.8;
        ayarlar.konum_turu = KonumTuru::Satir;
        ayarlar.maskeler = [CustomMask::parse("kod=S[0-9]").unwrap()].into();
        assert_eq!(
            hafiza(Some(&dar)).ayar_uyarisi(&ayarlar).unwrap(),
            "Uyarı: hafiza.json başka ayarlarla doldurulmuş (--esik 0,7 → 0,8, --konum metot → satir, --seviye critical → error, --maskele yok → KOD=S[0-9]); bilinen hatalar ilk kez görülmüş gibi çıkabilir."
        );
        let _ingilizce = lang::scoped(Lang::En);
        assert_eq!(
            hafiza(Some(&dar))
                .ayar_uyarisi(&RaporAyarlari::default())
                .unwrap(),
            "Warning: hafiza.json was filled with other settings (--level critical → none); known errors may appear as first seen."
        );
    }

    #[test]
    fn dosya_butun_halinde_degisir() {
        let klasor = std::env::temp_dir().join(format!("veylog-hafiza-{}", process::id()));
        fs::create_dir_all(&klasor).unwrap();
        let yol = klasor.join("h.json");
        let secenek = |salt_okunur| HafizaSecenegi {
            dosya: yol.clone(),
            salt_okunur,
        };
        let ozet = ozet(ORNEK_LOG);
        // Olmayan dosya: salt okunurda hata, yoksa oluşturulur
        assert!(matches!(
            Hafiza::ac(&secenek(true)),
            Err(HafizaHatasi::Okuma(_))
        ));
        let hafiza = Hafiza::ac(&secenek(false)).unwrap();
        hafiza.guncelle(&ozet.analiz, &ozet.ayarlar).unwrap();
        let ilk = fs::read_to_string(&yol).unwrap();
        assert_eq!(ilk, doldur(&[ORNEK_LOG]));
        // Salt okunurda başka bir log dosyayı değiştirmez
        let baska = ayarla(&satir(0, "ERROR", "Başka bir hata"), &ozet.ayarlar);
        let salt_okunur = Hafiza::ac(&secenek(true)).unwrap();
        salt_okunur.guncelle(&baska.analiz, &baska.ayarlar).unwrap();
        assert_eq!(fs::read_to_string(&yol).unwrap(), ilk);
        let hafiza = Hafiza::ac(&secenek(false)).unwrap();
        hafiza.guncelle(&baska.analiz, &baska.ayarlar).unwrap();
        assert!(fs::read_to_string(&yol).unwrap().contains("Başka bir hata"));
        // Geçici dosya geride kalmaz
        assert_eq!(fs::read_dir(&klasor).unwrap().count(), 1);
        assert!(matches!(
            Hafiza::ac(&HafizaSecenegi {
                dosya: klasor.clone(),
                salt_okunur: false
            }),
            Err(HafizaHatasi::Okuma(_))
        ));
        fs::remove_dir_all(&klasor).unwrap();
    }

    /// Bütün seviyelerle doldurulan hafıza dar bir raporla güncellenince kapsamı daralmaz.
    #[test]
    fn seviye_kapsami_en_genisi_kalir() {
        let klasor = std::env::temp_dir().join(format!("veylog-kapsam-{}", process::id()));
        fs::create_dir_all(&klasor).unwrap();
        let secenek = HafizaSecenegi {
            dosya: klasor.join("h.json"),
            salt_okunur: false,
        };
        let mut ayarlar = RaporAyarlari::default();
        let mut kapsam = Vec::new();
        for seviye in [Some(Seviye::Error), None, Some(Seviye::Critical)] {
            ayarlar.filtre.seviye = seviye;
            let ozet = ayarla(ORNEK_LOG, &ayarlar);
            let hafiza = Hafiza::ac(&secenek).unwrap();
            hafiza.guncelle(&ozet.analiz, &ayarlar).unwrap();
            kapsam.push(Hafiza::ac(&secenek).unwrap().ayarlar.unwrap().seviye);
        }
        fs::remove_dir_all(&klasor).unwrap();
        assert_eq!(kapsam, [Some(Seviye::Error), None, None]);
    }
}
