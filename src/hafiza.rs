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
//! olmayan gruplarda ayrıca konumların en az yarısında aynı metin, birinde de bir kelime aranır:
//! `Aktarım <*> <*> <*>` birçok farklı olayın kalıbı olabilir (`Cluster::is_loose`), her dört
//! kelimelik aktarım hatasını bilinen saymamalıdır. Joker, Drain'in koyduğu `<*>`dır: mesajda
//! yazılı bir `<*>` düz metindir ve yalnızca kendisini anlatır, yoksa loga `Ödeme <*> <*>`
//! yazabilen biri sonraki ödeme hatalarını bilinen saydırırdı. Parmak izinin fonksiyonu yalnızca
//! bir tarafta biliniyorsa (JSON satırlarının yığın izinde çağrılar yazmaz) dosyanın aynı olması
//! yeter.
//!
//! **Gizlenen değer.** Adsız bir parola ancak onu adıyla da yazan bir logda gizlenir (`ogrenme`): dün
//! `Giriş başarısız: <SECRET>` olan hata, bugünkü log değeri adıyla yazmıyorsa
//! `Giriş başarısız: kiraz-vkq!zz`dir. Hafızadaki bir `<SECRET>` bu yüzden yerindeki metni de anlatır,
//! ama yalnızca öğrenilebilecek bir değerse: `Giriş başarısız: timeout` başka bir hatadır. Tersine gerek
//! yoktur: bugünkü log değeri biliyorsa hafızadaki hali de gizlenmiştir (`Hafiza::gizle`).
//!
//! **Seviye.** Bir hatayı ancak hata olarak da görülmüş bir grup bilinen yapar (`onem`): dün INFO
//! olan `Aktarım bitti: <*>`, bugünkü CRITICAL `Aktarım bitti: hatayla`yı gizlemez. Bir grubun
//! seviyesi yalnızca yükselir, o yüzden aynı grup bütün ömründe en çok üç kez ilk kez görülür.
//!
//! **İki güvence** (`katistir`, rastgele gruplarla sınanır). Bilinen sayılan her şey bir raporda
//! görülmüştür: dosyada yalnızca bir rapordan gelmiş bir kalıp, yalnızca onunla gelmiş bir önemle
//! durur. Ve hiçbir şey unutulmaz: raporun her satırı ve dosyadaki her grup, yazılan dosyada
//! bilinir (`EN_COK_GRUP` aşılmadıkça).
//!
//! **Dosya.** Düz bir JSON'dur; grupları kimliklerine göre dizilidir, böylece depoya konursa
//! farkları okunur. İçinde ham örnek mesaj ve kayıt sayısı yoktur. Sayı tutulmadığı için aynı
//! logu iki kez özetlemek hafızayı değiştirmez. Jokerlerin kalıptaki yerleri `"wildcards"`
//! alanındadır (bayt olarak; joker yoksa alan da yoktur). Alanın olmadığı eski dosyalarda hangi
//! `<*>`ın joker olduğu bilinmez, hepsi düz metin sayılır: aynı kalıp yine bilinir, özel bir hali
//! bir kez daha ilk kez görülmüş sayılabilir. Yazılırken önce yanına geçici bir dosya
//! yazılır, sonra adı değiştirilir: yarıda kesilen bir yazma eskisini bozmaz.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process;

use crate::datetime::{DateTime, is_record_time};
use crate::depo::DIGER;
use crate::drain::{self, WILDCARD_DISPLAY as WILDCARD, has_word};
use crate::gizli;
use crate::json::Json;
use crate::json_okuyucu::{Deger, oku};
use crate::kayit::Seviye;
use crate::lang::{self, Lang};
use crate::mask::CustomMask;
use crate::mask::secrets::PLACEHOLDER;
use crate::ogrenme;
use crate::parmak_izi::{KonumTuru, ParmakIzi};
use crate::rapor::{KalipAnalizi, RaporAyarlari, gorunur, ondalik};

pub mod isaret;

use isaret::{Durum, Isaret, IsaretHatasi, Islem, Karar, SatirIsareti};

/// Dosyanın türü: `"format"` alanı. Başka bir JSON dosyası yanlışlıkla verilirse üzerine
/// yazılmaz.
const TUR: &str = "veylog-memory";

/// Dosya biçiminin sürümü. Yalnızca eski bir veylog'un yanlış okuyacağı bir değişiklikte artar.
const BICIM_SURUMU: u32 = 1;

/// İçinde işaret olan dosyanın sürümü: işaretleri tanımayan bir veylog dosyayı yeniden yazarken
/// onları silerdi.
const ISARETLI_SURUM: u32 = 2;

/// Hafızada en fazla bu kadar grup tutulur; aşılırsa en uzun süredir görülmeyenler atılır.
/// Olağan bir uygulamanın grubu yüzlercedir; sınır, her mesajı farklı bir logun dosyayı
/// sınırsız büyütmesini önler.
const EN_COK_GRUP: usize = 50_000;

/// Bundan büyük bir dosya hafıza değildir: okunmaz.
const EN_BUYUK_DOSYA: u64 = 256 * 1024 * 1024;

/// Bir raporu hafızayla karşılaştırırken yapılan işin sınırı (`Dizin`): bakılan belirteç sayısı.
/// Olağan bir raporda bunun yüzde birine ulaşılmaz. Sınır, satırlarının çoğu hafızadaki grupların
/// çoğuna benzeyen (bunun için yazılmış) bir logun aramayı karesel yapmasını önler. Sınıra takılan
/// bir satır için yalnızca birebir aynı grup bulunur: satır ilk kez görülmüş sayılabilir, hiçbir
/// zaman yanlışlıkla bilinen sayılmaz. Süreyle değil işle ölçüldüğü için sonuç her bilgisayarda
/// aynıdır.
const EN_COK_IS: usize = 100_000_000;

/// `--hafiza` ve `--hafiza-salt-okunur`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HafizaSecenegi {
    pub dosya: PathBuf,
    /// Dosya yalnızca okunur: rapor onunla karşılaştırılır, hafıza değişmez.
    pub salt_okunur: bool,
    /// `--biliniyor`, `--duzeltildi` ve `--isareti-kaldir`, komut satırındaki sırayla.
    pub islemler: Vec<Islem>,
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
    /// Kalıptaki jokerlerin başladıkları baytlar, küçükten büyüğe. Burada olmayan bir `<*>`
    /// mesajda yazılıdır.
    jokerler: Vec<usize>,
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
            maskeler: ayarlar.maskeler.iter().map(CustomMask::identity).collect(),
        }
    }
}

/// Dosyadaki bir maskeleme kuralının kimliği (`CustomMask::identity`). Kuralların kendisini yazan
/// eski dosyalardaki `AD=DESEN` de ona çevrilir: aynı kural değişmiş sayılmaz, dosya bir sonraki
/// güncellemede deseni artık taşımaz.
fn maske_kimligi(yazilan: &str) -> String {
    match CustomMask::parse(yazilan) {
        Ok(kural) => kural.identity(),
        Err(_) => yazilan.to_owned(),
    }
}

/// Okunan hafıza.
#[derive(Debug)]
pub struct Hafiza {
    secenek: HafizaSecenegi,
    /// Dosyanın raporda ve mesajlarda yazılan yolu.
    yazilan_yol: String,
    /// Dosyanın okunan metni; dosya yoktuysa None.
    metin: Option<String>,
    ayarlar: Option<Ayarlar>,
    gruplar: Vec<Grup>,
    /// Kullanıcının kararları, gruplarının sırasıyla.
    isaretler: Vec<Isaret>,
}

/// Raporun hafızayla karşılaştırması: çıktıların yazdığı özet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HafizaOzeti {
    /// Dosyanın yazıldığı haliyle yolu.
    pub dosya: String,
    /// Dosya yoktu: karşılaştırılacak bir şey yok, `ilk_kez` boştur.
    pub yeni_dosya: bool,
    /// Hafızanın bilmediği satırlar: `KalipAnalizi::satirlar` içindeki sıraları, tablonun
    /// sırasıyla.
    pub ilk_kez: Vec<usize>,
    /// Hafızadaki grupların bu raporda da görülenleri ve görülmeyenleri.
    pub gorulen: usize,
    pub gorulmeyen: usize,
    /// Dosyadaki işaretlerin sayısı: bilinenler ve düzeltilenler. Hiç işaret yoksa None.
    pub isaretler: Option<[usize; 2]>,
    /// Düzeltilmişken yeniden görülen satırlar, `ilk_kez` gibi.
    pub geri_gelen: Vec<usize>,
    /// Dosya yeniyse içine yazılacak gruplar: raporun birkaç satırı tek bir grup olabilir.
    kaydedilen: usize,
}

impl HafizaOzeti {
    /// Bölümün başlığı; metin, Markdown ve HTML aynı başlığı kullanır. `dosya`: dosyanın
    /// gösterilecek adı.
    pub fn basligi(&self, dosya: &str) -> String {
        let bilinen = self.gorulen + self.gorulmeyen;
        let kaydedilen = self.kaydedilen;
        match (lang::current(), self.yeni_dosya) {
            (Lang::Tr, true) => format!(
                "Hafıza ({dosya}): dosya yeni, karşılaştırılacak eski rapor yok; {kaydedilen} grup kaydediliyor"
            ),
            (Lang::En, true) => format!(
                "Memory ({dosya}): new file, no earlier report to compare with; saving {}",
                lang::counted(kaydedilen, "", "group", "groups")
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

    /// İşaretlerin özeti; işaret yoksa None.
    pub fn isaret_cumlesi(&self) -> Option<String> {
        let [bilinen, duzeltilen] = self.isaretler?;
        Some(match lang::current() {
            Lang::Tr => format!(
                "İşaretler: {bilinen} bilinen, {duzeltilen} düzeltilen grup; bu raporda görülenler tablonun sonunda"
            ),
            Lang::En => format!(
                "Marks: {} known, {duzeltilen} fixed; those seen in this report are at the end of the table",
                lang::counted(bilinen, "", "group", "groups")
            ),
        })
    }

    /// Yazılacak satır listeleri, başlıklarıyla: geri gelenler (düzeltilmiş bir grup varsa) ve
    /// ilk kez görülenler (karşılaştırılacak bir hafıza varsa).
    pub fn listeler(&self) -> impl Iterator<Item = (&'static str, &[usize])> {
        let duzeltilen = self.isaretler.is_some_and(|[_, duzeltilen]| duzeltilen > 0);
        let geri = lang::pick("Geri gelenler", "Came back");
        let ilk = lang::pick("İlk kez görülenler", "First seen");
        [
            (duzeltilen, geri, &self.geri_gelen[..]),
            (!self.yeni_dosya, ilk, &self.ilk_kez[..]),
        ]
        .into_iter()
        .filter_map(|(var, baslik, liste)| var.then_some((baslik, liste)))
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
            yazilan_yol: secenek.dosya.display().to_string(),
            metin: None,
            ayarlar: None,
            gruplar: Vec::new(),
            isaretler: Vec::new(),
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
        let (ayarlar, gruplar, isaretler) = coz(&metin)?;
        hafiza.ayarlar = Some(ayarlar);
        hafiza.gruplar = gruplar;
        hafiza.isaretler = isaretler;
        hafiza.metin = Some(metin);
        Ok(hafiza)
    }

    /// Gizli değerleri (`--gizli-dosya` ve `ogrenme`) dosyanın eski gruplarında, işaretlerinde ve aranacak metinlerde
    /// de gizler: seçenek verilmeden yazılmış bir dosya onları taşıyor olabilir. Kalıplar yeni
    /// raporunkilere benzer, bilinen hata bilinen kalır.
    pub fn gizle(&mut self, gizle: impl Fn(&str) -> String) {
        self.yazilan_yol = gizle(&self.yazilan_yol);
        let isaretlenen = self.isaretler.iter_mut().map(|isaret| &mut isaret.grup);
        for grup in self.gruplar.iter_mut().chain(isaretlenen) {
            grup.gizle(&gizle);
        }
        for islem in &mut self.secenek.islemler {
            let (Islem::Isaretle(_, metin) | Islem::Kaldir(metin)) = islem;
            *metin = gizle(metin);
        }
        // Yalnızca gizlenen değerde ayrılan gruplar ve işaretler artık birdir; son karar geçerlidir
        self.isaretler
            .sort_by(|a, b| (a.grup.anahtar(), b.zaman).cmp(&(b.grup.anahtar(), a.zaman)));
        self.isaretler
            .dedup_by(|sonraki, onceki| sonraki.grup.anahtar() == onceki.grup.anahtar());
        self.gruplar.sort_by(|a, b| a.anahtar().cmp(&b.anahtar()));
        self.gruplar.dedup_by(|sonraki, onceki| {
            let ayni = sonraki.anahtar() == onceki.anahtar();
            if ayni {
                onceki.kat(sonraki);
            }
            ayni
        });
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
        gorunur(&self.yazilan_yol).into_owned()
    }

    /// Komut satırındaki işaretlemeleri uygular; `guncelle` dosyaya yazar. Dönen: her birinin
    /// ne yaptığı. `son`: okunan son kaydın zamanı.
    pub fn isaretle(
        &mut self,
        analiz: &KalipAnalizi,
        son: Option<DateTime>,
    ) -> Result<Vec<String>, IsaretHatasi> {
        let (isaretler, gruplar) = (&mut self.isaretler, &self.gruplar);
        let islemler = self.secenek.islemler.iter();
        islemler
            .map(|islem| isaret::uygula(isaretler, islem, analiz, gruplar, son))
            .collect()
    }

    /// Düzeltildi işaretlerinin zamanları, eskiden yeniye (`RaporAyarlari::duzeltilmeler`).
    pub fn duzeltilmeler(&self) -> Vec<DateTime> {
        let duzeltilen = |isaret: &&Isaret| isaret.karar == Karar::Duzeltildi;
        let mut zamanlar: Vec<DateTime> = (self.isaretler.iter().filter(duzeltilen))
            .map(|isaret| isaret.zaman)
            .collect();
        zamanlar.sort_unstable();
        zamanlar.dedup();
        zamanlar
    }

    /// Raporun her satırının işareti, satırların sırasıyla; hiç işaret yoksa None.
    pub fn satir_isaretleri(&self, analiz: &KalipAnalizi) -> Option<Vec<Option<SatirIsareti>>> {
        (!self.isaretler.is_empty()).then(|| isaret::satir_isaretleri(&self.isaretler, analiz))
    }

    /// Rapordaki satırları hafızayla karşılaştırır; satırlar işaretlerini almış olmalıdır
    /// (`Ozet::isaretle`). `--ilk` sınırına bakılmaz: gösterilmeyen
    /// satırlar da karşılaştırılır ve hatırlanır.
    pub fn karsilastir(&self, analiz: &KalipAnalizi) -> HafizaOzeti {
        let mut dizin = Dizin::new(&self.gruplar);
        let mut gorulen = HashSet::new();
        let mut ilk_kez = Vec::new();
        for (sira, satir) in satirlar(analiz).enumerate() {
            // Belleğe sığmayanlar: aralarında bilinmeyen bir hata olabilir
            if sigmayan(analiz, &satir) {
                ilk_kez.push(sira);
                continue;
            }
            let eslesen = dizin.bul(&satir);
            if !eslesen
                .iter()
                .any(|&grup| yeterince_onemli(&self.gruplar[grup], &satir))
            {
                ilk_kez.push(sira);
            }
            gorulen.extend(eslesen);
        }
        let yeni_dosya = self.metin.is_none();
        if yeni_dosya {
            ilk_kez.clear();
        }
        HafizaOzeti {
            dosya: self.yazilan_yol.clone(),
            yeni_dosya,
            ilk_kez,
            gorulen: gorulen.len(),
            gorulmeyen: self.gruplar.len() - gorulen.len(),
            isaretler: (!self.isaretler.is_empty()).then(|| {
                Karar::HEPSI.map(|karar| {
                    let bunlar = |isaret: &&Isaret| isaret.karar == karar;
                    self.isaretler.iter().filter(bunlar).count()
                })
            }),
            geri_gelen: (analiz.satirlar.iter().enumerate())
                .filter(|(_, satir)| {
                    let isaret = satir.isaret;
                    isaret.is_some_and(|isaret| isaret.durum == Durum::GeriGeldi)
                })
                .map(|(sira, _)| sira)
                .collect(),
            kaydedilen: match yeni_dosya {
                true => katistir(&[], hatirlanan(analiz)).len().min(EN_COK_GRUP),
                false => 0,
            },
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
        let gruplar = katistir(&self.gruplar, hatirlanan(analiz));
        let (gruplar, atilan) = sinirla(gruplar, EN_COK_GRUP);
        let yeni = yaz(&ayarlar, &gruplar, &self.isaretler);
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
        jokerler: satir.jokerler.clone(),
        istisna: satir.parmak_izi.as_ref().map(Istisna::parmak_izinden),
        seviye: satir.seviye,
        ilk: satir.ilk,
        son: satir.son,
    })
}

/// Belleğe sığmayan kayıtların satırı mı? Bir hatanın değil, bilinmeyen birçok hatanın satırıdır:
/// hatırlanmaz. Logda `<OTHER>` diye yazılmış bir mesaj, sınıra ulaşılmadıysa olağan bir mesajdır.
fn sigmayan(analiz: &KalipAnalizi, satir: &Grup) -> bool {
    satir.kalip == DIGER && analiz.eksikler.is_some_and(|eksikler| eksikler.diger > 0)
}

/// Raporun hafızaya katılacak satırları.
fn hatirlanan(analiz: &KalipAnalizi) -> impl Iterator<Item = Grup> {
    satirlar(analiz).filter(|satir| !sigmayan(analiz, satir))
}

/// Bir seviyenin önemi: ERROR'ın altı, ERROR, CRITICAL ve üstü.
fn onem(seviye: Seviye) -> u8 {
    u8::from(seviye >= Seviye::Error) + u8::from(seviye >= Seviye::Critical)
}

/// `bilinen` grubu, aynı kalıptaki `satir`ı bilinen yapacak kadar önemli görüldü mü?
fn yeterince_onemli(bilinen: &Grup, satir: &Grup) -> bool {
    onem(bilinen.seviye) >= onem(satir.seviye)
}

/// Raporun satırlarını eski gruplara katar.
///
/// Yeni bir kalıp hiçbir zaman uydurulmaz: hafızada yalnızca bir raporda görülmüş kalıplar
/// durur. Satır hafızadaki bir grubun kapsamındaysa ve grup onun kadar önemli görüldüyse o grup
/// güncellenir. Yoksa satır kendi grubu olur; ilk görülme zamanını eşleştiği eski gruplardan alır
/// ve onun kapsadıkları silinir. Satırdan önemli görülmüş eski bir grup ise kendi kalır: silinse
/// önemi satırın daha genel kalıbına geçer ve hiç görülmemiş hataları bilinen yapardı.
fn katistir(eski: &[Grup], satirlar: impl Iterator<Item = Grup>) -> Vec<Grup> {
    let mut dizin = Dizin::new(eski);
    let mut gruplar: Vec<Grup> = eski.to_vec();
    let mut guncellenen = HashSet::new();
    let mut kapsanan = HashSet::new();
    let mut eklenen: HashMap<(Option<Istisna>, String, Vec<usize>), Grup> = HashMap::new();
    for mut satir in satirlar {
        // Birebir aynı grup varsa ötekilere bakılmaz
        let ayni = dizin.ayni(&satir);
        let eslesen = match ayni {
            Some(_) => Vec::new(),
            None => dizin.bul(&satir),
        };
        let hedef = ayni.or_else(|| {
            let mut adaylar = eslesen.iter().copied();
            adaylar
                .find(|&sira| yeterince_onemli(&eski[sira], &satir) && kapsar(&eski[sira], &satir))
        });
        if let Some(hedef) = hedef {
            gruplar[hedef].kat(&satir);
            guncellenen.insert(hedef);
            continue;
        }
        for sira in eslesen {
            let grup = &eski[sira];
            if !yeterince_onemli(&satir, grup) {
                continue;
            }
            let kapsar = kapsar(&satir, grup);
            // Daha önemsiz görülmüş bir grup satırın hatasını ilk kez görmedi
            if kapsar || yeterince_onemli(grup, &satir) {
                satir.kat(grup);
            }
            if kapsar {
                kapsanan.insert(sira);
            }
        }
        eklenen
            .entry((
                satir.istisna.clone(),
                satir.kalip.clone(),
                satir.jokerler.clone(),
            ))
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

    fn gizle(&mut self, gizle: impl Fn(&str) -> String) {
        gizli::kalibi_gizle(&mut self.kalip, &mut self.jokerler, &gizle);
        if let Some(istisna) = &mut self.istisna {
            let adlari = [&mut istisna.dosya, &mut istisna.uye].into_iter().flatten();
            for ad in adlari.chain([&mut istisna.sinif]) {
                *ad = gizle(ad);
            }
        }
    }

    /// Kimliği ve dosyadaki sırası: istisnalar sınıf, dosya ve fonksiyona göre; sonra kalıba göre.
    fn anahtar(&self) -> Anahtar<'_> {
        (&self.istisna, &self.kalip, &self.jokerler)
    }

    /// Kalıbının belirteçleri.
    fn belirtecler(&self) -> impl Iterator<Item = Belirtec<'_>> {
        let mut jokerler = self.jokerler.iter().peekable();
        drain::tokens(&self.kalip).map(move |metin| {
            let bas = metin.as_ptr().addr() - self.kalip.as_ptr().addr();
            let joker = jokerler.next_if(|&&joker| joker < bas + metin.len());
            Belirtec {
                metin,
                joker: joker.map(|joker| joker - bas),
            }
        })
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

/// Bir grubun kimliği: istisnası, kalıbı ve kalıbındaki jokerlerin yerleri.
type Anahtar<'g> = (&'g Option<Istisna>, &'g str, &'g [usize]);

/// Eşleşebilecek grupları birbirine bağlayan anahtar: istisnanın sınıfı ve dosyası, kalıbın
/// belirteç sayısı.
type Kova<'g> = (Option<(&'g str, Option<&'g str>)>, usize);

/// Kalıbın bir belirteci.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Belirtec<'g> {
    metin: &'g str,
    /// Jokerinin `metin`de başladığı bayt. None ise belirteç sabittir: içinde `<*>` yazıyorsa da
    /// mesajdan gelmiştir.
    joker: Option<usize>,
}

impl<'g> Belirtec<'g> {
    /// Jokerin iki yanındaki sabit metin: `kullanıcı=<*>,` → `kullanıcı=` ve `,`.
    fn joker_yanlari(&self) -> Option<(&'g str, &'g str)> {
        let joker = self.joker?;
        Some((&self.metin[..joker], &self.metin[joker + WILDCARD.len()..]))
    }
}

/// Aynı kovadaki iki grubun eşleşmesi için bir konumda aynı olması gerekenler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Parca<'g> {
    Belirtec(Belirtec<'g>),
    /// İstisnanın yeri (`Istisna::ayni_yer`). İstisnasız gruplarda hep `Satir(None)`dır.
    Uye(&'g str),
    Satir(Option<u32>),
}

/// Bir grubun hangi parçaları her şeyle eşleşebilir? Jokerli konumlar ve, bir tarafta fonksiyon,
/// ötekinde satır biliniyorsa, istisnanın yeri.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Sekil {
    uye_var: bool,
    /// Jokerli belirteçlerin sıraları, küçükten büyüğe.
    jokerler: Vec<u32>,
    /// İçinde `<SECRET>` yazan, jokersiz belirteçlerinkiler. Yalnızca hafızadaki kalıpta serbesttirler
    /// (`gizli_yerleri`).
    gizliler: Vec<u32>,
}

impl Sekil {
    /// Hafızadaki bu şekilde bir grupla `aranan` şekildekinin eşleşmek için aynı olması gereken
    /// parçalarının sıraları.
    fn ortak_sabitler(&self, aranan: &Sekil, belirtec_sayisi: usize) -> Vec<usize> {
        let mut sabit = vec![true; belirtec_sayisi + 1];
        let serbest = self.jokerler.iter().chain(&self.gizliler);
        for &yer in serbest.chain(&aranan.jokerler) {
            sabit[yer as usize] = false;
        }
        sabit[belirtec_sayisi] = self.uye_var == aranan.uye_var;
        (0..sabit.len()).filter(|&yer| sabit[yer]).collect()
    }
}

/// Bir kovanın aynı şekildeki grupları.
struct Bolum {
    sekil: Sekil,
    /// Dosyadaki sıralarıyla.
    gruplar: Vec<u32>,
    /// Arananın şekline göre: `gruplar`, ortak sabit parçalarının numaralarına göre dizili. İlk
    /// gerektiğinde kurulur.
    dizili: HashMap<Sekil, Vec<u32>>,
}

/// Bu kadar gruba kadar bir bölüm dizilmez, gruplarına tek tek bakılır.
const TEK_TEK: usize = 16;

/// Bir bölümü dizmenin, dizinin boyundan bağımsız işi: bellekteki yerini de sınırlar.
const DIZME_ISI: usize = 256;

/// Bir `<SECRET>`ın yerindeki metne bakmanın (`ogrenilmis_olabilir`) işi.
const GIZLI_ISI: usize = 100;

/// Hafızada olmayan bir parçanın numarası.
const BILINMEYEN: u32 = u32::MAX;

/// Hafızadaki grupların arama dizini.
///
/// `bul`, kovadaki bütün gruplara tek tek bakmakla aynı sonucu verir. İki kalıp eşleşiyorsa
/// ikisinin de jokersiz olduğu, hafızadakinde de `<SECRET>` yazmayan her konumda belirteçleri
/// aynıdır (`ayni_kalip`). Gruplar bu yüzden joker ve `<SECRET>` konumlarına göre bölünür; her
/// bölüm, arananla ortak sabit konumlarına göre dizilir ve adaylar ikili aramayla bulunur. Adaylar
/// sonra her zamanki kuralla denetlenir: dizin yalnızca eşleşemeyecekleri eler.
///
/// `n` grup, `m` satır, kovada `s` ve satırlarda `t` farklı şekil varsa iş
/// O(t · n log n + m · s · log n + aday sayısı) olur; şekillerin sayısı küçük, adayların çoğu
/// eşleşmedir. En kötü durumu `butce` sınırlar.
struct Dizin<'g> {
    gruplar: &'g [Grup],
    /// Her grubun belirteçleri: arama sırasında yeniden bölünmesinler.
    belirtecler: Vec<Vec<Belirtec<'g>>>,
    /// Farklı parçaların numaraları ve her grubun parçalarının numaraları: belirteçleri, sonda
    /// istisnasının yeri.
    numaralar: HashMap<Parca<'g>, u32>,
    parcalar: Vec<Vec<u32>>,
    birebir: HashMap<Anahtar<'g>, usize>,
    /// Kovanın `bolumler`deki sırası.
    kovalar: HashMap<Kova<'g>, usize>,
    bolumler: Vec<Vec<Bolum>>,
    /// Şimdiye kadar yapılan iş ve sınırı (`EN_COK_IS`).
    is: Is,
}

/// Yapılan iş, bakılan belirteç sayısıyla.
struct Is {
    yapilan: usize,
    butce: usize,
}

impl Is {
    /// İş bütçeye sığıyorsa yapılmış sayar; None ise yapılmamalıdır.
    fn harca(&mut self, is: usize) -> Option<()> {
        let toplam = self.yapilan.checked_add(is)?;
        (toplam <= self.butce).then(|| self.yapilan = toplam)
    }
}

/// `n` ögede ikili aramanın adım sayısı.
fn adim(n: usize) -> usize {
    n.checked_ilog2().unwrap_or(0) as usize + 1
}

fn kova(grup: &Grup, belirtec_sayisi: usize) -> Kova<'_> {
    let istisna = grup.istisna.as_ref();
    (
        istisna.map(|istisna| (istisna.sinif.as_str(), istisna.dosya.as_deref())),
        belirtec_sayisi,
    )
}

/// Grubun parçaları: belirteçleri, sonda istisnasının yeri.
fn parcalar<'a>(grup: &'a Grup, belirtecler: &[Belirtec<'a>]) -> impl Iterator<Item = Parca<'a>> {
    let istisna = grup.istisna.as_ref();
    let yer = match istisna.and_then(|istisna| istisna.uye.as_deref()) {
        Some(uye) => Parca::Uye(uye),
        None => Parca::Satir(istisna.and_then(|istisna| istisna.satir)),
    };
    let belirtecler = belirtecler.iter().copied().map(Parca::Belirtec);
    belirtecler.chain([yer])
}

fn sekil(grup: &Grup, belirtecler: &[Belirtec<'_>]) -> Sekil {
    let istisna = grup.istisna.as_ref();
    let secilen = |sec: fn(&Belirtec<'_>) -> bool| {
        let secilen = (0..).zip(belirtecler).filter(|(_, belirtec)| sec(belirtec));
        secilen.map(|(yer, _)| yer).collect()
    };
    Sekil {
        uye_var: istisna.is_some_and(|istisna| istisna.uye.is_some()),
        jokerler: secilen(|belirtec| belirtec.joker.is_some()),
        gizliler: match grup.kalip.contains(PLACEHOLDER) {
            true => {
                secilen(|belirtec| belirtec.joker.is_none() && belirtec.metin.contains(PLACEHOLDER))
            }
            false => Vec::new(),
        },
    }
}

impl<'g> Dizin<'g> {
    fn new(gruplar: &'g [Grup]) -> Dizin<'g> {
        let mut dizin = Dizin {
            gruplar,
            belirtecler: Vec::with_capacity(gruplar.len()),
            numaralar: HashMap::new(),
            parcalar: Vec::with_capacity(gruplar.len()),
            birebir: HashMap::with_capacity(gruplar.len()),
            kovalar: HashMap::new(),
            bolumler: Vec::new(),
            is: Is {
                yapilan: 0,
                butce: EN_COK_IS,
            },
        };
        // (kova, şekil) → bölümün kovadaki sırası
        let mut bolum_sirasi: HashMap<(usize, Sekil), usize> = HashMap::new();
        for (sira, grup) in gruplar.iter().enumerate() {
            let belirtecler: Vec<Belirtec<'g>> = grup.belirtecler().collect();
            let yeni_kova = dizin.kovalar.len();
            let kova = *dizin
                .kovalar
                .entry(kova(grup, belirtecler.len()))
                .or_insert(yeni_kova);
            if kova == dizin.bolumler.len() {
                dizin.bolumler.push(Vec::new());
            }
            let bolumler = &mut dizin.bolumler[kova];
            let sekil = sekil(grup, &belirtecler);
            let bolum = *bolum_sirasi
                .entry((kova, sekil.clone()))
                .or_insert_with(|| {
                    bolumler.push(Bolum {
                        sekil,
                        gruplar: Vec::new(),
                        dizili: HashMap::new(),
                    });
                    bolumler.len() - 1
                });
            bolumler[bolum].gruplar.push(sira as u32);
            let parcalar = parcalar(grup, &belirtecler).map(|parca| {
                let yeni = dizin.numaralar.len() as u32;
                *dizin.numaralar.entry(parca).or_insert(yeni)
            });
            dizin.parcalar.push(parcalar.collect());
            dizin.birebir.entry(grup.anahtar()).or_insert(sira);
            dizin.belirtecler.push(belirtecler);
        }
        dizin
    }

    /// Kimliği birebir aynı olan grup.
    fn ayni(&self, aranan: &Grup) -> Option<usize> {
        self.birebir.get(&aranan.anahtar()).copied()
    }

    /// Aynı hata sayılan gruplar, dosyadaki sıralarıyla. İş bütçeye sığmazsa yalnızca birebir
    /// aynı olan.
    fn bul(&mut self, aranan: &Grup) -> Vec<usize> {
        match self.ara(aranan) {
            Some(eslesen) => eslesen,
            None => self.ayni(aranan).into_iter().collect(),
        }
    }

    /// `bul`un araması; None ise bütçeye sığmadı.
    fn ara(&mut self, aranan: &Grup) -> Option<Vec<usize>> {
        let belirtecler: Vec<Belirtec<'_>> = aranan.belirtecler().collect();
        let uzunluk = belirtecler.len();
        let mut eslesen = Vec::new();
        let Some(&kova) = self.kovalar.get(&kova(aranan, uzunluk)) else {
            return Some(eslesen);
        };
        let sekil = sekil(aranan, &belirtecler);
        let numaralar = &self.numaralar;
        let numara = |parca| numaralar.get(&parca).copied().unwrap_or(BILINMEYEN);
        let aranan_parcalar: Vec<u32> = parcalar(aranan, &belirtecler).map(numara).collect();
        let parcalar = &self.parcalar;
        for bolum in &mut self.bolumler[kova] {
            self.is.harca(uzunluk + 1)?;
            let sabitler = bolum.sekil.ortak_sabitler(&sekil, uzunluk);
            if sabitler
                .iter()
                .any(|&yer| aranan_parcalar[yer] == BILINMEYEN)
            {
                continue;
            }
            // Ortak kelime yalnızca ortak bir sabitte, bir `<SECRET>`ın yanında ya da iki tarafta da
            // jokerli bir konumda olabilir; aynı kalıpta aranmaz
            if aranan.istisna.is_none()
                && bolum.sekil != sekil
                && bolum.sekil.gizliler.is_empty()
                && !(sabitler.iter().filter_map(|&yer| belirtecler.get(yer)))
                    .any(|belirtec| has_word(belirtec.metin))
                && !(bolum.sekil.jokerler.iter())
                    .any(|yer| sekil.jokerler.binary_search(yer).is_ok())
            {
                continue;
            }
            let adet = bolum.gruplar.len();
            let adaylar = if adet <= TEK_TEK || sabitler.is_empty() {
                &bolum.gruplar[..]
            } else {
                let anahtar = |grup: u32| {
                    sabitler
                        .iter()
                        .map(move |&yer| parcalar[grup as usize][yer])
                };
                let dizili = match bolum.dizili.entry(sekil.clone()) {
                    Entry::Occupied(dizili) => dizili.into_mut(),
                    Entry::Vacant(yer) => {
                        self.is
                            .harca(DIZME_ISI + adet * adim(adet) * sabitler.len())?;
                        let mut dizili = bolum.gruplar.clone();
                        dizili.sort_by(|&a, &b| anahtar(a).cmp(anahtar(b)));
                        yer.insert(dizili)
                    }
                };
                self.is.harca(2 * adim(adet) * sabitler.len())?;
                let aranan = || sabitler.iter().map(|&yer| aranan_parcalar[yer]);
                let bas = dizili.partition_point(|&grup| anahtar(grup).lt(aranan()));
                let kalan = &dizili[bas..];
                &kalan[..kalan.partition_point(|&grup| anahtar(grup).le(aranan()))]
            };
            self.is.harca(adaylar.len() * (uzunluk + 1))?;
            for sira in adaylar.iter().map(|&sira| sira as usize) {
                let aday = &self.belirtecler[sira];
                if !ayni_bicim((&self.gruplar[sira], aday), (aranan, &belirtecler)) {
                    continue;
                }
                if !bolum.sekil.gizliler.is_empty() {
                    self.is.harca(bolum.sekil.gizliler.len() * GIZLI_ISI)?;
                    if !gizlileri_uyar(aday, &belirtecler) {
                        continue;
                    }
                }
                eslesen.push(sira);
            }
        }
        eslesen.sort_unstable();
        Some(eslesen)
    }
}

/// Hafızadaki bir grup ile aynı kovada aranan bir grup, belirteçleriyle, aynı hata mı?
#[cfg(test)]
fn ayni_hata(bilinen: (&Grup, &[Belirtec<'_>]), aranan: (&Grup, &[Belirtec<'_>])) -> bool {
    ayni_bicim(bilinen, aranan) && gizlileri_uyar(bilinen.1, aranan.1)
}

/// Aynı hatanın, `<SECRET>`ların yerinde yazanlara (`gizlileri_uyar`) bakmadan denetimi.
fn ayni_bicim(a: (&Grup, &[Belirtec<'_>]), b: (&Grup, &[Belirtec<'_>])) -> bool {
    let yer = match (&a.0.istisna, &b.0.istisna) {
        (Some(a), Some(b)) => a.ayni_yer(b),
        // Kova ikisinin de istisnasız olduğunu söyler
        _ => true,
    };
    yer && ayni_kalip(a.1, b.1, b.0.istisna.is_some())
}

/// Hafızadaki bir kalıbın `<SECRET>`larının yerinde, aranan kalıpta hep öğrenilebilecek değerler mi
/// yazıyor?
fn gizlileri_uyar(bilinen: &[Belirtec<'_>], aranan: &[Belirtec<'_>]) -> bool {
    let mut konumlar = bilinen.iter().zip(aranan);
    konumlar.all(|(bilinen, aranan)| {
        let yazanlar = gizli_yerleri(bilinen, aranan);
        yazanlar.is_none_or(|yazanlar| yazanlar.into_iter().all(gizli_olabilir))
    })
}

fn gizli_olabilir(yazan: &str) -> bool {
    yazan == PLACEHOLDER || ogrenme::ogrenilmis_olabilir(yazan)
}

/// `genis` belirtecindeki `<SECRET>`ların yerinde `dar`da yazanlar: `k=<SECRET>,` ile
/// `k=kiraz-vkq!zz,` → `kiraz-vkq!zz`. Geri kalanları aynı değilse, `<SECRET>` ya da bir joker yoksa
/// None.
fn gizli_yerleri<'d>(genis: &Belirtec<'_>, dar: &Belirtec<'d>) -> Option<Vec<&'d str>> {
    if genis.joker.or(dar.joker).is_some() {
        return None;
    }
    let (bas, son) = genis.metin.rsplit_once(PLACEHOLDER)?;
    let mut sabitler = bas.split(PLACEHOLDER);
    let mut kalan = dar.metin.strip_prefix(sabitler.next()?)?;
    let mut yazanlar = Vec::new();
    for sabit in sabitler {
        let (yazan, sonra) = kalan.split_once(sabit)?;
        yazanlar.push(yazan);
        kalan = sonra;
    }
    yazanlar.push(kalan.strip_suffix(son)?);
    Some(yazanlar)
}

/// İki belirteç aynı konumun iki hali olabilir mi? Aynıdırlar ya da birinin jokeri ötekini de
/// anlatır. İkisinde de joker varsa sabit yanları çelişmemelidir: `a=<*>` ile `<*>` olabilir,
/// `a=<*>` ile `b=<*>` olamaz.
fn ayni_konum(a: &Belirtec<'_>, b: &Belirtec<'_>) -> bool {
    a == b
        || match (a.joker_yanlari(), b.joker_yanlari()) {
            (Some((a_bas, a_son)), Some((b_bas, b_son))) => {
                (a_bas.starts_with(b_bas) || b_bas.starts_with(a_bas))
                    && (a_son.ends_with(b_son) || b_son.ends_with(a_son))
            }
            _ => belirteci_kapsar(a, b) || belirteci_kapsar(b, a),
        }
}

/// `genis` belirtecinin jokeri `dar`ı da anlatıyor mu?
fn belirteci_kapsar(genis: &Belirtec<'_>, dar: &Belirtec<'_>) -> bool {
    let Some((bas, son)) = genis.joker_yanlari() else {
        return genis == dar;
    };
    match dar.joker_yanlari() {
        // `dar`ın jokeri her değeri alabilir: sabit metin onun yanlarında olmalıdır
        Some((dar_bas, dar_son)) => dar_bas.starts_with(bas) && dar_son.ends_with(son),
        None => dar
            .metin
            .strip_prefix(bas)
            .is_some_and(|kalan| kalan.ends_with(son)),
    }
}

/// Aynı konumun iki hali olan iki belirtecin (`ayni_konum`) ortak metni bir şey söylüyor mu?
/// `kullanıcı=<*>` ile `kullanıcı=ayşe`ninki `kullanıcı=`dir; iki `<*>`ınki yoktur.
fn ortak_metni_var(a: &Belirtec<'_>, b: &Belirtec<'_>) -> bool {
    // İkisinde de yazan, kısa olanıdır
    let kisa = |a: &'_ str, b: &'_ str| has_word(if a.len() < b.len() { a } else { b });
    match (a.joker_yanlari(), b.joker_yanlari()) {
        (None, None) => true,
        (Some((bas, son)), None) | (None, Some((bas, son))) => has_word(bas) || has_word(son),
        (Some(a), Some(b)) => kisa(a.0, b.0) || kisa(a.1, b.1),
    }
}

/// Aynı uzunluktaki iki kalıp aynı mesajları anlatıyor olabilir mi? Her konumda aynı şeyi
/// anlatabilirler (`ayni_konum`), biri ötekini bütünüyle kapsar, konumların en az yarısında ortak
/// bir metinleri vardır ve en az birinde aynı kelimeyi yazarlar. Kapsama olmadan
/// `Kart <*> kullanıcı ayşe`, hiç görülmemiş `Kart bulunamadı kullanıcı <*>`yı bilinen yapardı.
/// `a` hafızadaki kalıptır: bir `<SECRET>`ının yerindeki metin onunla aynı sayılır.
/// `istisna`: kimliği istisna da belirliyorsa yalnızca konumlara bakılır.
fn ayni_kalip(a: &[Belirtec<'_>], b: &[Belirtec<'_>], istisna: bool) -> bool {
    let (mut ortak_kelime, mut ortak) = (false, 0);
    let (mut a_genis, mut b_genis) = (true, true);
    for (a, b) in a.iter().zip(b) {
        if a == b || gizli_yerleri(a, b).is_some() {
            // Değerin kendisi ortak kelime değildir, yanındaki metin olabilir
            ortak_kelime |= has_word(a.metin);
        } else if !ayni_konum(a, b) {
            return false;
        } else {
            a_genis &= belirteci_kapsar(a, b);
            b_genis &= belirteci_kapsar(b, a);
        }
        ortak += usize::from(ortak_metni_var(a, b));
    }
    istisna || a == b || ((a_genis || b_genis) && ortak_kelime && 2 * ortak >= a.len())
}

/// `genis`, aynı istisnanın `dar` kalıbının anlattığı her mesajı anlatıyor mu? Belirteç sayıları
/// aynıdır.
fn kapsar(genis: &Grup, dar: &Grup) -> bool {
    genis.istisna == dar.istisna && kalibi_kapsar(genis, dar)
}

/// `genis`in kalıbı `dar`ınkinin anlattığı her mesajı anlatıyor mu? İkisi aynı hatanın kalıplarıdır
/// (`ayni_hata`): belirteç sayıları aynıdır, `<SECRET>`ların yerinde yazanlara bakılmıştır.
fn kalibi_kapsar(genis: &Grup, dar: &Grup) -> bool {
    (genis.belirtecler().zip(dar.belirtecler()))
        .all(|(genis, dar)| belirteci_kapsar(&genis, &dar) || gizli_yerleri(&genis, &dar).is_some())
}

/// Hafıza dosyasının metni.
fn yaz(ayarlar: &Ayarlar, gruplar: &[Grup], isaretler: &[Isaret]) -> String {
    let metin = |metin: &str| Json::Metin(metin.to_owned());
    let varsa = |deger: Option<&str>| deger.map_or(Json::Yok, metin);
    let grup_alanlari = |grup: &Grup| {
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
        let mut alanlar = vec![("pattern", metin(&grup.kalip))];
        if !grup.jokerler.is_empty() {
            let yerler = grup.jokerler.iter().map(|&yer| Json::Sayi(yer));
            alanlar.push(("wildcards", Json::Dizi(yerler.collect())));
        }
        alanlar.extend([
            ("exception", istisna),
            ("level", metin(grup.seviye.ad())),
            ("first", Json::Metin(grup.ilk.to_string())),
            ("last", Json::Metin(grup.son.to_string())),
        ]);
        alanlar
    };
    let surum = match isaretler {
        [] => BICIM_SURUMU,
        _ => ISARETLI_SURUM,
    };
    let mut belge = vec![
        ("format", metin(TUR)),
        ("format_version", Json::Sayi(surum as usize)),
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
    ];
    if !isaretler.is_empty() {
        let isaretler = isaretler.iter().map(|isaret| {
            let mut alanlar = vec![
                ("mark", metin(isaret.karar.dosyadaki_ad())),
                ("as_of", Json::Metin(isaret.zaman.to_string())),
            ];
            alanlar.extend(grup_alanlari(&isaret.grup));
            Json::Nesne(alanlar)
        });
        belge.push(("marks", Json::Dizi(isaretler.collect())));
    }
    let gruplar = gruplar.iter().map(|grup| Json::Nesne(grup_alanlari(grup)));
    belge.push(("groups", Json::Dizi(gruplar.collect())));
    let belge = Json::Nesne(belge);
    let mut cikti = Vec::new();
    belge.yaz(&mut cikti, 0).expect("belleğe yazma");
    cikti.push(b'\n');
    String::from_utf8(cikti).expect("JSON yazıcı UTF-8 yazar")
}

/// Hafıza dosyasını okur. Tanınmayan alanlar yok sayılır; eksik ya da yanlış türde bir alan
/// hatadır: yarım okunan bir hafıza sonraki yazmada geri kalanını silerdi.
fn coz(metin: &str) -> Result<(Ayarlar, Vec<Grup>, Vec<Isaret>), HafizaHatasi> {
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
        Some(BICIM_SURUMU | ISARETLI_SURUM) => {}
        Some(surum) if surum > ISARETLI_SURUM => return Err(HafizaHatasi::YeniSurum),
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
                    .map(|kural| Some(maske_kimligi(&kural.metin()?)))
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
    let gruplar = gruplar.collect::<Result<_, _>>()?;
    let isaretler = match belge.alan("marks") {
        None => Vec::new(),
        Some(isaretler) => {
            let isaretler = isaretler.ogeler().ok_or_else(|| eksik("marks"))?;
            let isaretler = isaretler.iter().enumerate().map(|(sira, isaret)| {
                isaret_coz(isaret).ok_or_else(|| {
                    bozuk(
                        format!("{}. işaret okunamadı", sira + 1),
                        format!("mark {} cannot be read", sira + 1),
                    )
                })
            });
            isaretler.collect::<Result<_, _>>()?
        }
    };
    Ok((ayarlar, gruplar, isaretler))
}

fn isaret_coz(isaret: &Deger<'_>) -> Option<Isaret> {
    let ad = isaret.alan("mark")?.ham_metin()?;
    Some(Isaret {
        karar: (Karar::HEPSI.into_iter()).find(|karar| karar.dosyadaki_ad() == ad)?,
        zaman: zaman(isaret.alan("as_of"))?,
        grup: grup_coz(isaret)?,
    })
}

fn zaman(deger: Option<&Deger<'_>>) -> Option<DateTime> {
    let yazi = deger?.ham_metin()?;
    is_record_time(yazi).then(|| DateTime::from_record(yazi))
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
    let kalip = metin(grup.alan("pattern"))?;
    let jokerler = match grup.alan("wildcards") {
        None => Vec::new(),
        Some(yerler) => jokerleri_coz(&kalip, yerler)?,
    };
    Some(Grup {
        kalip,
        jokerler,
        istisna,
        seviye: seviye(grup.alan("level"))?,
        ilk: zaman(grup.alan("first"))?,
        son: zaman(grup.alan("last"))?,
    })
}

/// Jokerlerin kalıptaki yerleri. Her biri kalıptaki bir `<*>`ı göstermeli, bir belirteçte en çok
/// bir joker olmalıdır.
fn jokerleri_coz(kalip: &str, yerler: &Deger<'_>) -> Option<Vec<usize>> {
    let yerler: Vec<usize> = yerler
        .ogeler()?
        .iter()
        .map(|yer| Some(sayi(yer)? as usize))
        .collect::<Option<_>>()?;
    let gosterir = |&yer: &usize| {
        let kalan = kalip.get(yer..);
        kalan.is_some_and(|kalan| kalan.starts_with(WILDCARD))
    };
    let baslar: Vec<usize> = drain::tokens(kalip)
        .map(|belirtec| belirtec.as_ptr().addr() - kalip.as_ptr().addr())
        .collect();
    let belirteci = |yer: usize| baslar.partition_point(|&bas| bas <= yer);
    let ayri = |cift: &[usize]| cift[0] < cift[1] && belirteci(cift[0]) != belirteci(cift[1]);
    (yerler.iter().all(gosterir) && yerler.windows(2).all(ayri)).then_some(yerler)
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
    let mut secenekler = OpenOptions::new();
    secenekler.write(true).create_new(true);
    // Kalıplar kişisel bilgi içerebilir: yeni dosyayı yalnızca sahibi okur. Var olan dosyanın
    // izinleri korunur.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut secenekler, 0o600);
    // Yarıda kesilen bir çalıştırmanın geçici dosyası kalmış, numarası da bizimkiyle aynı olabilir:
    // kapsayıcılarda her çalıştırmanın numarası aynıdır. Ona dokunulmaz, başka bir ad denenir
    let mut deneme = 0;
    let (gecici, mut dosya) = loop {
        let gecici = hedef.with_file_name(format!(".{ad}.{}-{deneme}.tmp", process::id()));
        match secenekler.open(&gecici) {
            Ok(dosya) => break (gecici, dosya),
            Err(hata) if hata.kind() == io::ErrorKind::AlreadyExists && deneme < 99 => deneme += 1,
            Err(hata) => return Err(hata),
        }
    };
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
    use crate::ani_artis::ilgisiz_sel;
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
        let (ayarlar, gruplar, isaretler) = match metin.map(|metin| coz(metin).unwrap()) {
            Some((ayarlar, gruplar, isaretler)) => (Some(ayarlar), gruplar, isaretler),
            None => (None, Vec::new(), Vec::new()),
        };
        Hafiza {
            secenek: HafizaSecenegi {
                dosya: PathBuf::from("hafiza.json"),
                salt_okunur: false,
                islemler: Vec::new(),
            },
            yazilan_yol: "hafiza.json".to_owned(),
            metin: metin.map(str::to_owned),
            ayarlar,
            gruplar,
            isaretler,
        }
    }

    /// Loglar sırayla özetlenip hafızaya katılınca dosyanın metni.
    fn doldur(loglar: &[&str]) -> String {
        let mut metin: Option<String> = None;
        for log in loglar {
            let ozet = ozet(log);
            let eski = hafiza(metin.as_deref());
            let (gruplar, _) = sinirla(
                katistir(&eski.gruplar, hatirlanan(&ozet.analiz)),
                EN_COK_GRUP,
            );
            metin = Some(yaz(&Ayarlar::rapordan(&ozet.ayarlar), &gruplar, &[]));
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

    /// Seçenek verilmeden doldurulmuş bir dosya gizlenince, baştan beri gizlenen loglardan doldurulmuş
    /// gibi olur: yalnızca değerde ayrılan gruplar birleşir, `<*>` yerleri kaymaz.
    #[test]
    fn eski_dosyadaki_degerler_gizlenir() {
        let degerler = crate::gizli::metinden("DB_PASSWORD=kiraz-bahcesi\nA_SECRET=sunflower\n");
        let mut log =
            istisna(12, "sunflower") + &istisna(12, "topla").replace("Sepet.php", "sunflower.php");
        for (no, kelime) in ["ali", "ayse", "veli", "can"].into_iter().enumerate() {
            let mesaj = format!(
                "sunflower ile {kelime} girdi, sonra kiraz-bahcesi denendi ve {kelime} atıldı"
            );
            log += &satir(no as u32, "ERROR", &mesaj);
        }
        log += &satir(8, "ERROR", "parola sunflower yanlış");
        log += &satir(9, "ERROR", "parola kiraz-bahcesi yanlış");
        let gizlenen = doldur(&[&degerler.gizle(&log)]);
        assert!(
            gizlenen.contains("<*>") && !gizlenen.contains("sunflower"),
            "{gizlenen}"
        );

        let eski = doldur(&[&log]);
        assert!(
            eski.contains("sunflower") && eski.contains("kiraz-bahcesi"),
            "{eski}"
        );
        let mut hafiza = hafiza(Some(&eski));
        hafiza.secenek.islemler = vec![Islem::Kaldir("sunflower ile".to_owned())];
        hafiza.yazilan_yol = "sunflower.json".to_owned();
        hafiza.gizle(|metin| degerler.gizle(metin).into_owned());
        let ayarlar = hafiza.ayarlar.as_ref().unwrap();
        assert_eq!(yaz(ayarlar, &hafiza.gruplar, &[]), gizlenen);
        assert_eq!(hafiza.yolu(), "<SECRET>.json");
        assert_eq!(
            hafiza.secenek.islemler,
            [Islem::Kaldir("<SECRET> ile".to_owned())]
        );
    }

    /// Bir gün adıyla da yazıldığı için gizlenen değer, ertesi gün adsız geçince hata yeni sayılmaz; değer
    /// dosyaya yine yazılmaz ve ikinci bir grup açılmaz.
    #[test]
    fn gizlenmisken_hatirlanan_hata_degeriyle_de_bilinir() {
        let adiyla = |deger: &str| satir(9, "INFO", &format!("bağlandı password={deger} ile"));
        for deger in ["kiraz-vkq!zz", "kiraz-20245!", "admin@12345", "aB3xK9vTq2"] {
            for mesaj in [
                "Giriş başarısız: {}",
                "Giriş başarısız ({}).",
                "Giriş başarısız k=ali,p={},d=1",
                "Giriş:{}",
                "Giriş {} ile {} arasında",
            ] {
                let hata = satir(1, "ERROR", &mesaj.replace("{}", deger));
                let ilk = hata.clone() + &adiyla(deger);
                let dosya = doldur(&[&ilk]);
                assert!(dosya.matches(PLACEHOLDER).count() > 1, "{dosya}");
                assert!(ilk_kez(&[&ilk], &hata).is_empty(), "{hata}");
                assert_eq!(doldur(&[&ilk, &hata]), dosya);
                assert_eq!(doldur(&[&ilk, &hata, &ilk]), dosya);
            }
        }
        // Bir istisnanın mesajında, ve bugün bir jokere dönüşen bir kelimenin yanında
        let hata = istisna(12, "topla").replace("Sepet boş", "kiraz-vkq!zz");
        let ilk = hata.clone() + &adiyla("kiraz-vkq!zz");
        assert!(ilk_kez(&[&ilk], &hata).is_empty());
        let kuyruklar = |adlar: &[&str]| -> String {
            let hata = |ad| satir(1, "ERROR", &format!("Kuyruk {ad} giriş kiraz-vkq!zz"));
            adlar.iter().map(hata).collect()
        };
        let adlar = [
            "ali", "veli", "can", "ece", "oya", "naz", "su", "ada", "ali",
        ];
        let (ilk, bugun) = (kuyruklar(&["mail"]), kuyruklar(&adlar));
        assert!(ozet(&bugun).analiz.satirlar[0].kalip.contains(WILDCARD));
        assert!(ilk_kez(&[&(ilk + &adiyla("kiraz-vkq!zz"))], &bugun).is_empty());
    }

    /// `<SECRET>`ın yerindeki her metin o değer değildir.
    #[test]
    fn gizli_degerin_yerindeki_baska_bir_hata_bilinmez() {
        let ilk = satir(1, "INFO", "bağlandı password=kiraz-vkq!zz ile")
            + &satir(2, "ERROR", "Giriş başarısız: kiraz-vkq!zz")
            + &satir(3, "INFO", "Aktarım bitti: kiraz-vkq!zz");
        for mesaj in [
            "Giriş başarısız: timeout",
            "Giriş başarısız: zaman-aşımı",
            "Giriş başarısız: ApiZamanAsimi",
            "Giriş başarısız: SQLSTATE[42S02]:",
            "Giriş başarısız: E-20245",
            "Ödeme başarısız: kiraz-vkq!zz",
            "Giriş başarısız: kiraz-vkq!zz yine",
            "kiraz-vkq!zz",
        ] {
            assert_eq!(
                ilk_kez(&[&ilk], &satir(5, "ERROR", mesaj)).len(),
                1,
                "{mesaj}"
            );
        }
        // Önemi artan hata her zamanki gibi yeniden bildirilir
        let bitti = satir(5, "ERROR", "Aktarım bitti: kiraz-vkq!zz");
        assert_eq!(ilk_kez(&[&ilk], &bitti).len(), 1);
        // Bugünkü logun bildiği bir değer, hafızadaki başka bir metnin yerini tutmaz
        let eski = satir(1, "ERROR", "Giriş başarısız: elma-mvr!88");
        assert_eq!(ilk_kez(&[&eski], &ilk).len(), 3);
    }

    /// Hafıza HTTP durumunu saklamaz: raporun iki satırı dosyada bir gruptur, başlık onu söyler.
    #[test]
    fn yeni_dosyanin_basligi_kaydedilen_gruplari_sayar() {
        let durumlu = |kod| istisna(12, "topla").replace("code: 0", &format!("code: {kod}"));
        let log = durumlu(404) + &durumlu(500);
        let ozet = ozet(&log);
        assert_eq!(ozet.analiz.satirlar.len(), 2);
        let baslik = hafiza(None).karsilastir(&ozet.analiz).basligi("h.json");
        assert!(baslik.ends_with("; 1 grup kaydediliyor"), "{baslik}");
        let baslik = (hafiza(Some(&doldur(&[&log]))).karsilastir(&ozet.analiz)).basligi("h.json");
        assert!(baslik.contains("bilinen 1 grup"), "{baslik}");
    }

    #[test]
    fn bellege_sigmayanlar_hatirlanmaz_ve_hep_ilk_kez_sayilir() {
        let (mesaj, diger) = (satir(1, "ERROR", "Disk doldu"), satir(2, "ERROR", DIGER));
        let ozet_al = |log: &str, bellek_siniri| {
            let ayarlar = RaporAyarlari {
                bellek_siniri,
                ..RaporAyarlari::default()
            };
            Ozet::metinden("ornek.log", log, &ayarlar).unwrap()
        };
        // Sınır 0: bütün kayıtlar sığmaz
        let ozet = ozet_al(&mesaj, Some(0));
        assert_eq!(ozet.analiz.satirlar[0].kalip, DIGER);
        assert!(katistir(&[], hatirlanan(&ozet.analiz)).is_empty());
        let sonuc = hafiza(Some(&doldur(&[&mesaj]))).karsilastir(&ozet.analiz);
        assert_eq!((sonuc.ilk_kez, sonuc.gorulen), (vec![0], 0));
        // Logda böyle yazılmış bir mesaj olağan bir mesajdır
        let ozet = ozet_al(&diger, None);
        assert_eq!(katistir(&[], hatirlanan(&ozet.analiz)).len(), 1);
        assert!(ilk_kez(&[&diger], &diger).is_empty());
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
            maskeler: vec![
                "KOD#908eda611463c26e".to_owned(),
                "B#15ac4219b0725cf0".to_owned(),
            ],
        };
        let isaretsiz = yaz(&ayarlar, &gruplar, &[]);
        assert!(isaretsiz.contains("\"format_version\": 1") && !isaretsiz.contains("marks"));
        // İşaretli dosyanın sürümü başkadır: eski bir veylog onu okuyup işaretleri silmez
        let zaman = DateTime::from_record("2026-10-02 03:04:05");
        let isaretler: Vec<Isaret> = (gruplar.iter().zip(Karar::HEPSI.into_iter().cycle()))
            .map(|(grup, karar)| Isaret {
                karar,
                zaman,
                grup: grup.clone(),
            })
            .collect();
        let isaretli = yaz(&ayarlar, &gruplar, &isaretler);
        assert!(isaretli.contains("\"format_version\": 2"));
        for bozuk in [
            isaretli.replacen("\"mark\": \"known\"", "\"mark\": \"yok\"", 1),
            isaretli.replacen("\"as_of\": \"2026-10", "\"as_of\": \"2026-13", 1),
            isaretli.replacen("\"marks\": [", "\"marks\": 1, \"x\": [", 1),
        ] {
            assert!(matches!(coz(&bozuk), Err(HafizaHatasi::Bozuk(_))));
        }
        assert_eq!(
            coz(&isaretsiz).unwrap(),
            (ayarlar.clone(), gruplar.clone(), Vec::new())
        );
        assert_eq!(coz(&isaretli).unwrap(), (ayarlar, gruplar, isaretler));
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
    fn selden_ayrilan_hata_buyuyen_logda_yeniden_ilk_kez_sayilmaz() {
        let nadir = |ad: &str| satir(0, "ERROR", &format!("{ad} b{ad} c{ad} d{ad} e{ad} f{ad}"));
        let sel = ilgisiz_sel(3_000, "ERROR");
        // Hata iki kez görülünce selden ayrılır; sonra sel büyür
        let ilk = sel[..2_000].concat() + &nadir("diskdolu") + &nadir("diskdolu");
        let buyuyen = ilk.clone() + &sel[2_000..].concat();
        assert!(ilk_kez(&[&ilk], &buyuyen).is_empty());
        assert!(ilk_kez(&[&buyuyen], &buyuyen).is_empty());
        // Sele yeni karışan bir hata bilinmiyordu
        let yeni = buyuyen + &nadir("kuyrukdurdu") + &nadir("kuyrukdurdu");
        assert_eq!(
            ilk_kez(&[&ilk], &yeni),
            ["kuyrukdurdu bkuyrukdurdu ckuyrukdurdu dkuyrukdurdu ekuyrukdurdu fkuyrukdurdu"]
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

    /// Yazılan her `<*>`ın joker olduğu belirteçler.
    fn jokerli<'a>(metinler: &[&'a str]) -> Vec<Belirtec<'a>> {
        let belirtec = |&metin: &&'a str| Belirtec {
            metin,
            joker: metin.find(WILDCARD),
        };
        metinler.iter().map(belirtec).collect()
    }

    fn ayni_kalip(a: &[&str], b: &[&str], istisna: bool) -> bool {
        super::ayni_kalip(&jokerli(a), &jokerli(b), istisna)
    }

    /// Yazılan her `<*>`ın joker olduğu bir grup.
    fn grup(kalip: &str) -> Grup {
        let zaman = DateTime::from_record("2026-10-01 00:00:00");
        Grup {
            kalip: kalip.to_owned(),
            jokerler: kalip.match_indices(WILDCARD).map(|(yer, _)| yer).collect(),
            istisna: None,
            seviye: Seviye::Error,
            ilk: zaman,
            son: zaman,
        }
    }

    fn kapsar(genis: &str, dar: &str) -> bool {
        super::kapsar(&grup(genis), &grup(dar))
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
    fn konumlarin_yarisi_ortak_olmayan_kaliplar_ayri_hatalardir() {
        let ayni = |a: &str, b: &str| {
            let (a, b): (Vec<_>, Vec<_>) = (a.split(' ').collect(), b.split(' ').collect());
            ayni_kalip(&a, &b, false)
        };
        assert!(ayni("Disk <*> dolu", "Disk sda dolu"));
        assert!(ayni("Kuyruk <*> durdu <*>", "Kuyruk emails durdu yine"));
        assert!(!ayni("Aktarım <*> <*>", "Aktarım disk dolu"));
        assert!(!ayni("Kuyruk <*> durdu <*>", "Kuyruk emails <*> yine"));
        // Adıyla yazılan bir değer konumunu belli eder
        assert!(ayni("Giriş ad=<*> rol=<*>", "Giriş ad=ayşe rol=<*>,"));
        assert!(!ayni("Giriş ad=<*> <*>", "Giriş <*> <*>"));
        assert!(!ayni("Giriş ad=<*> rol", "Giriş <*>= <*>"));
        // İkisi de ötekinde olmayan bir şey söylüyor: hiçbiri ötekinin genel hali değil
        assert!(!ayni(
            "Kart <*> kullanıcı ayşe no 5",
            "Kart bulunamadı kullanıcı <*> no 5"
        ));
        assert!(!ayni("Giriş ad=<*> rol=yazar", "Giriş ad=ayşe rol=<*>"));
        assert!(ayni("Giriş ad=<*> rol=yazar", "Giriş <*> rol=<*>"));
        // Aynı kalıp ne kadar genel olursa olsun kendisidir
        assert!(ayni("Aktarım <*> <*>", "Aktarım <*> <*>"));
    }

    /// Kelimeleri hep başka olan `adet` mesaj: hepsinin tek ortak kelimesi vardır.
    fn genel_sel(seviye: &str, adet: usize, tohum: usize) -> String {
        let kelime = |no: usize| -> String {
            let harf = |sira: u32| char::from(b'a' + (no / 26_usize.pow(sira) % 26) as u8);
            (0..6).map(harf).collect()
        };
        let mesaj = |no: usize| {
            let kelimeler = [1, 2, 3, 4].map(|yer| kelime((no * 7 + yer) * 1_000_003 + tohum));
            satir(0, seviye, &format!("Aktarım {}", kelimeler.join(" ")))
        };
        (0..adet).map(mesaj).collect()
    }

    #[test]
    fn genel_kalip_uydugu_yeni_hatayi_bilinen_yapmaz() {
        let genel = "Aktarım <*> <*> <*> <*>";
        for seviye in ["INFO", "ERROR", "CRITICAL"] {
            let sel = genel_sel(seviye, 101, 5);
            assert_eq!(ozet(&sel).analiz.satirlar[0].kalip, genel);
            let yeni = satir(5, seviye, "Aktarım durdu çünkü disk doldu");
            let mesaj = "Aktarım durdu çünkü disk doldu";
            assert_eq!(ilk_kez(&[&sel], &yeni), [mesaj], "{seviye}");
            // Bildirilen hata artık bilinir; selin kendisi, kelimeleri değişse de
            assert!(ilk_kez(&[&sel, &yeni], &yeni).is_empty());
            assert!(ilk_kez(&[&sel, &yeni], &genel_sel(seviye, 101, 999)).is_empty());
            // Genel kalıp sonradan gelirse de bilinen hatayı içine almaz
            let metin = doldur(&[&yeni, &sel]);
            assert!(metin.contains(mesaj) && metin.contains(genel), "{metin}");
        }
    }

    /// Dün bir kullanıcının birkaç hatası tek kalıp oldu, bugün birkaç kullanıcı yeni bir hata aldı.
    #[test]
    fn birbirini_kapsamayan_kaliplar_yeni_hatayi_gizlemez() {
        let kart =
            |ne: &str, kim: &str| satir(0, "ERROR", &format!("Kart {ne} kullanıcı {kim} son"));
        let dun = ["reddedildi", "kilitlendi", "çakıştı"].map(|ne| kart(ne, "ayşe"));
        let bugun = ["ali", "veli", "ece"].map(|kim| kart("bulunamadı", kim));
        let (dun, bugun) = (dun.concat(), bugun.concat());
        let kalip = |log: &str| ozet(log).analiz.satirlar[0].kalip.clone();
        assert_eq!(kalip(&dun), "Kart <*> kullanıcı ayşe son");
        let yeni = "Kart bulunamadı kullanıcı <*> son";
        assert_eq!(kalip(&bugun), yeni);
        assert_eq!(ilk_kez(&[&dun], &bugun).len(), 1);
        // Bildirilince bilinir, ikisi de hafızada kalır
        assert!(ilk_kez(&[&dun, &bugun], &bugun).is_empty());
        assert!(ilk_kez(&[&dun, &bugun], &dun).is_empty());
    }

    #[test]
    fn hata_ancak_hata_olarak_gorulduyse_bilinir() {
        let biten =
            |seviye: &str, sonuc: &str| satir(0, seviye, &format!("Aktarım bitti, sonuç: {sonuc}"));
        let olagan = ["tamam", "bos", "eksik"].map(|sonuc| biten("INFO", sonuc));
        let olagan = olagan.concat() + &biten("WARNING", "yavas");
        assert_eq!(
            ozet(&olagan).analiz.satirlar[0].kalip,
            "Aktarım bitti, sonuç: <*>"
        );
        assert!(ilk_kez(&[&olagan], &biten("WARNING", "baska")).is_empty());
        let hata = biten("ERROR", "hatayla");
        let kritik = biten("CRITICAL", "kayipla");
        let yeni = ["Aktarım bitti, sonuç: hatayla"];
        assert_eq!(ilk_kez(&[&olagan], &hata), yeni);
        // Bir kez bildirilir ve genel kalıbın önemini yükseltmez
        assert!(ilk_kez(&[&olagan, &hata], &hata).is_empty());
        assert_eq!(
            ilk_kez(&[&olagan, &hata], &kritik),
            ["Aktarım bitti, sonuç: kayipla"]
        );
        assert_eq!(ilk_kez(&[&olagan, &kritik], &hata), yeni);
        // Sırası değişince de: olağan kalıp bilinen hatayı içine alıp önemini devralmaz
        assert_eq!(ilk_kez(&[&kritik, &olagan], &hata), yeni);
        assert!(ilk_kez(&[&kritik, &olagan], &kritik).is_empty());
        // Önemli görülen, önemsizken de bilinir; aynı kalıp önemi yükseldikçe yeniden bildirilir
        assert!(ilk_kez(&[&hata], &biten("INFO", "hatayla")).is_empty());
        assert_eq!(ilk_kez(&[&hata], &biten("CRITICAL", "hatayla")), yeni);
        assert!(ilk_kez(&[&hata, &biten("CRITICAL", "hatayla")], &hata).is_empty());
    }

    /// Modülün başındaki iki güvence: hiçbir grup unutulmaz, hiçbir önem uydurulmaz.
    #[test]
    fn katistirma_ne_unutur_ne_uydurur() {
        let (silinen, ayri_kalan) = katistirmayi_sina(&BELIRTECLER);
        // Sınama boş değildir
        assert!(silinen > 100 && ayri_kalan > 500, "{silinen} {ayri_kalan}");
        let (silinen, ayri_kalan) = katistirmayi_sina(&GIZLI_BELIRTECLER);
        assert!(silinen > 100 && ayri_kalan > 500, "{silinen} {ayri_kalan}");
    }

    /// Dönenler: daha genel bir satırın yerine geçtiği gruplar ve önemi yüzünden ayrı kalanlar.
    fn katistirmayi_sina(belirtecler: &[&str]) -> (usize, usize) {
        let seviyeler = [
            Seviye::Info,
            Seviye::Warning,
            Seviye::Error,
            Seviye::Critical,
            Seviye::Emergency,
        ];
        let mut rastgele = Rastgele(0x2545_f491_4f6c_dd1d);
        let (mut silinen, mut ayri_kalan) = (0, 0);
        for tur in 0..600 {
            let mut hafiza: Vec<Grup> = Vec::new();
            let mut gorulen: Vec<Grup> = Vec::new();
            for _ in 0..4 {
                let adet = rastgele.sec(&[1, 4, 16]);
                let rapor: Vec<Grup> = (0..adet)
                    .map(|_| Grup {
                        seviye: rastgele.sec(&seviyeler),
                        ..rastgele.grup(belirtecler, &[1, 2, 2, 4], tur % 3 == 0)
                    })
                    .collect();
                let yeni = katistir(&hafiza, rapor.iter().cloned());
                let mut dizin = Dizin::new(&yeni);
                for grup in rapor.iter().chain(&hafiza) {
                    let mut eslesen = dizin.bul(grup).into_iter();
                    let bilinir = eslesen.any(|sira| yeterince_onemli(&yeni[sira], grup));
                    assert!(bilinir, "{grup:?} unutuldu: {yeni:?}");
                }
                gorulen.extend(rapor);
                for grup in &yeni {
                    let raporda = |bu: &&Grup| bu.anahtar() == grup.anahtar();
                    let onemler = gorulen.iter().filter(raporda).map(|bu| onem(bu.seviye));
                    assert!(onemler.max() >= Some(onem(grup.seviye)), "{grup:?}");
                }
                let kalan = |grup: &&Grup| yeni.iter().any(|bu| bu.anahtar() == grup.anahtar());
                silinen += hafiza.iter().filter(|grup| !kalan(grup)).count();
                ayri_kalan += (hafiza.iter().filter(kalan))
                    .filter(|eski| {
                        let mut yeniler = yeni.iter();
                        yeniler.any(|bu| kapsar_ama_onemsiz(bu, eski))
                    })
                    .count();
                hafiza = yeni;
            }
        }
        (silinen, ayri_kalan)
    }

    fn kapsar_ama_onemsiz(genis: &Grup, dar: &Grup) -> bool {
        let ayri = genis.kalip != dar.kalip && !yeterince_onemli(genis, dar);
        let uzunluk = |grup: &Grup| grup.belirtecler().count();
        ayri && uzunluk(genis) == uzunluk(dar) && super::kapsar(genis, dar)
    }

    /// Loga `<*>` yazmak joker üretmez: yazılan kalıp yalnızca kendisini tanır.
    #[test]
    fn mesajda_yazili_joker_baska_hatalari_bilinen_yapmaz() {
        let sahte = satir(0, "INFO", "Payment <*> <*> <*>");
        let gercek = satir(5, "CRITICAL", "Payment gateway signature forged");
        assert_eq!(
            ilk_kez(&[&sahte], &gercek),
            ["Payment gateway signature forged"]
        );
        assert!(ilk_kez(&[&sahte], &sahte).is_empty());
        assert!(!doldur(&[&sahte]).contains("\"wildcards\""));
        // Belirtecin içinde, bir istisnada ve gerçek bir jokerin yanında da
        let sahte = satir(0, "INFO", "Payment key=<*> x");
        assert_eq!(
            ilk_kez(&[&sahte], &satir(5, "ERROR", "Payment key=forged x")),
            ["Payment key=forged x"]
        );
        let sahte = istisna(12, "topla").replace("Sepet boş", "<*> <*>");
        assert_eq!(ilk_kez(&[&sahte], &istisna(12, "topla")), ["Sepet boş"]);
        // Aynı belirteçte ikisi de varsa joker olan bellidir
        let jokeri = |kalip: &str, yer: usize| Grup {
            jokerler: vec![yer],
            ..grup(kalip)
        };
        let sahte = jokeri("Payment a=<*>(<*>", "Payment a=<*>(".len());
        assert!(!super::kapsar(&sahte, &jokeri("Payment a=<*>(b", 10)));
        assert!(Dizin::new(&[sahte]).bul(&grup("Payment a=x(b")).is_empty());
    }

    /// Mesajda yazılı bir `<EMAIL>`, oraya bir adres yazmaktan fazlasını yapmaz: yer tutucu
    /// yalnızca kendisiyle eşleşir.
    #[test]
    fn mesajda_yazili_yer_tutucu_joker_degildir() {
        let sahte = satir(0, "INFO", "Payment <EMAIL> <NUM> <UUID>");
        assert_eq!(
            ilk_kez(
                &[&sahte],
                &satir(5, "ERROR", "Payment gateway signature forged")
            ),
            ["Payment gateway signature forged"]
        );
        let adres = |adres: &str| satir(0, "INFO", &format!("Giriş {adres}"));
        assert_eq!(doldur(&[&adres("<EMAIL>")]), doldur(&[&adres("a@b.com")]));
    }

    /// Bir adresin her bölümü ayrı bir belirteçtir (`drain::tokens`), başka bir kelimenin içi değildir.
    #[test]
    fn bir_belirtecte_en_cok_bir_joker_vardir() {
        for (kalip, yerler, gecerli) in [
            ("GET /uye/<*>/siparis/<*>", "[9, 21]", true),
            ("GET /<*>/<*>", "[5, 9]", true),
            ("GET /<*>-<*>", "[5, 9]", false),
            ("GET /<*>/<*>", "[9, 5]", false),
            ("GET /<*>/<*>", "[5, 5]", false),
            ("dosya /<*>/<*>", "[7, 11]", false),
            ("Kullanıcı <*> <*>", "[12, 16]", true),
        ] {
            let yerler_degeri = oku(yerler).unwrap();
            let okunan = jokerleri_coz(kalip, &yerler_degeri);
            assert_eq!(okunan.is_some(), gecerli, "{kalip} {yerler}");
        }
    }

    /// `"wildcards"` alanı olmayan eski bir dosya okunur; `<*>`larına joker diye güvenilmez.
    #[test]
    fn eski_dosyanin_jokerleri_duz_metin_sayilir() {
        let is = |ad: &str| {
            satir(
                0,
                "ERROR",
                &format!("Zamanlanmış görev durdu: App\\Jobs\\{ad}"),
            )
        };
        let cok = ["Bir", "Iki", "Uc", "Dort"].map(is).concat();
        let metin = doldur(&[&cok]);
        assert!(
            metin.contains("\"pattern\": \"Zamanlanmış görev durdu: <*>\""),
            "{metin}"
        );
        let yer = "Zamanlanmış görev durdu: ".len();
        let alan = format!("\"wildcards\": [\n        {yer}\n      ],\n      ");
        assert!(metin.contains(&alan), "{metin}");
        let eski = metin.replace(&alan, "");
        assert!(coz(&eski).is_ok());
        let bilinmeyen = |hafiza_metni: &str, log: &str| {
            let sonuc = hafiza(Some(hafiza_metni)).karsilastir(&ozet(log).analiz);
            sonuc.ilk_kez.len()
        };
        assert_eq!(bilinmeyen(&metin, &is("Bes")), 0);
        assert_eq!(bilinmeyen(&eski, &is("Bes")), 1);
        // Aynı kalıp bilinir ve yazılınca jokeri de kaydedilir
        assert_eq!(bilinmeyen(&eski, &cok), 0);
        let eski = hafiza(Some(&eski));
        assert_eq!(
            katistir(&eski.gruplar, hatirlanan(&ozet(&cok).analiz)),
            hafiza(Some(&metin)).gruplar
        );
        // Jokerin yeri bir `<*>`ı göstermiyorsa dosya bozuktur
        for yerler in ["27", "999", "28, 28", "-1", "\"28\"", "null"] {
            let bozuk = metin.replace(&alan, &format!("\"wildcards\": [{yerler}], "));
            assert!(
                matches!(coz(&bozuk), Err(HafizaHatasi::Bozuk(_))),
                "{yerler}"
            );
        }
    }

    /// Dizinsiz arama: kovadaki her gruba tek tek bakılır. `Dizin::bul`un doğruluğunun ölçüsü.
    fn tek_tek(gruplar: &[Grup], aranan: &Grup) -> Vec<usize> {
        let belirtecler: Vec<_> = aranan.belirtecler().collect();
        let aranan_kova = kova(aranan, belirtecler.len());
        let eslesir = |&sira: &usize| {
            let bu: Vec<_> = gruplar[sira].belirtecler().collect();
            kova(&gruplar[sira], bu.len()) == aranan_kova
                && ayni_hata((&gruplar[sira], &bu), (aranan, &belirtecler))
        };
        (0..gruplar.len()).filter(eslesir).collect()
    }

    /// Kuralın metinlerle yazılmış hali: metindeki ilk `<*>` jokerdir.
    fn metinle_kural(a: &str, b: &str, istisna: bool) -> bool {
        let yanlar = |belirtec: &str| {
            let (bas, son) = belirtec.split_once(WILDCARD)?;
            Some((bas.to_owned(), son.to_owned()))
        };
        let kapsar = |genis: &str, dar: &str| {
            yanlar(genis).is_some_and(|(bas, son)| {
                let kalan = dar.strip_prefix(bas.as_str());
                kalan.is_some_and(|kalan| kalan.ends_with(&son))
            })
        };
        let harf = |metin: &str| metin.contains(char::is_alphabetic);
        // Jokerlerin yanındaki metin de kapsanmalıdır
        let genis = |genis: &str, dar: &str| match (yanlar(genis), yanlar(dar)) {
            (Some((bas, son)), Some((dar_bas, dar_son))) => {
                dar_bas.starts_with(&bas) && dar_son.ends_with(&son)
            }
            _ => genis == dar || kapsar(genis, dar),
        };
        let belirtecler = || a.split_whitespace().zip(b.split_whitespace());
        let kapsanan =
            belirtecler().all(|(a, b)| genis(a, b)) || belirtecler().all(|(a, b)| genis(b, a));
        let (mut ortak_kelime, mut ortak, mut uzunluk) = (false, 0, 0);
        for (a, b) in belirtecler() {
            uzunluk += 1;
            ortak += i32::from(match (yanlar(a), yanlar(b)) {
                (None, None) => true,
                (Some((bas, son)), None) | (None, Some((bas, son))) => harf(&bas) || harf(&son),
                (Some((a_bas, a_son)), Some((b_bas, b_son))) => {
                    harf(&a_bas) && harf(&b_bas) || harf(&a_son) && harf(&b_son)
                }
            });
            let uyar = match (yanlar(a), yanlar(b)) {
                (Some((a_bas, a_son)), Some((b_bas, b_son))) => {
                    (a_bas.starts_with(&b_bas) || b_bas.starts_with(&a_bas))
                        && (a_son.ends_with(&b_son) || b_son.ends_with(&a_son))
                }
                _ => kapsar(a, b) || kapsar(b, a),
            };
            if a == b {
                ortak_kelime |= has_word(a);
            } else if !uyar {
                return false;
            }
        }
        istisna || a == b || (kapsanan && ortak_kelime && 2 * ortak >= uzunluk)
    }

    /// Rastgele kalıpların belirteçleri.
    const BELIRTECLER: [&str; 15] = [
        "a", "b", "c", "d", "1", "<NUM>", "a=b", "a=c,", "b=c", "<*>", "<*>", "a=<*>", "a=<*>,",
        "b=<*>", "<*>,",
    ];
    /// Gizlenmiş bir değer, onun yerinde olabilecek ve olamayacak metinler.
    const GIZLI_BELIRTECLER: [&str; 15] = [
        "a",
        "b",
        "a=b",
        "<*>",
        "a=<*>",
        "<SECRET>",
        "<SECRET>",
        "a=<SECRET>",
        "a=<SECRET>&b=<SECRET>",
        "kiraz-vkq!zz",
        "kiraz-<NUM>",
        "a=kiraz-vkq!zz",
        "a=elma-mvr!8",
        "a=kiraz-vkq!zz&b=elma-mvr!8",
        "a=<SECRET>&b=elma-mvr!8",
    ];

    /// Tekrarlanabilir sayılar (xorshift).
    struct Rastgele(u64);

    impl Rastgele {
        fn sec<T: Clone>(&mut self, secenekler: &[T]) -> T {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            secenekler[(self.0 >> 20) as usize % secenekler.len()].clone()
        }

        /// Küçük bir kalıp. `yazili`: bazı `<*>`lar joker değil, mesajda yazılıdır.
        fn grup(&mut self, belirtecler: &[&str], uzunluklar: &[usize], yazili: bool) -> Grup {
            let uzunluk = self.sec(uzunluklar);
            let kalip: Vec<&str> = (0..uzunluk).map(|_| self.sec(belirtecler)).collect();
            let mut grup = grup(&kalip.join(" "));
            if yazili {
                grup.jokerler.retain(|_| self.sec(&[true, true, false]));
            }
            if self.sec(&[true, false]) {
                let uye = self.sec(&[None, Some("f"), Some("g")]);
                grup.istisna = Some(Istisna {
                    sinif: self.sec(&["E", "E", "F"]).to_owned(),
                    dosya: Some("app/A.php".to_owned()),
                    uye: uye.map(str::to_owned),
                    satir: uye.is_none().then(|| self.sec(&[1, 2])),
                });
            }
            grup
        }
    }

    #[test]
    fn dizin_tek_tek_aramayla_ayni_gruplari_bulur() {
        for belirtecler in [&BELIRTECLER, &GIZLI_BELIRTECLER] {
            let (bulunan, dizilen) = dizini_sina(belirtecler);
            // Sınama boş değildir: eşleşme de var, dizili arama da
            assert!(bulunan > 5_000 && dizilen > 500, "{bulunan} {dizilen}");
        }
    }

    /// Dönenler: bulunan grupların ve dizilen bölümlerin sayısı.
    fn dizini_sina(belirtecler: &[&str]) -> (usize, usize) {
        let gizlisi_var = belirtecler.contains(&PLACEHOLDER);
        let mut rastgele = Rastgele(0x9e37_79b9_7f4a_7c15);
        let (mut bulunan, mut dizilen) = (0, 0);
        for tur in 0..24 {
            // Kısa kalıplarda kovalar kalabalıktır, uzunlarda şekiller çok
            let (adet, uzunluklar): (usize, &[usize]) = match tur % 3 {
                0 => (40, &[1, 2, 3]),
                1 => (400, &[1, 2]),
                _ => (800, &[3, 4]),
            };
            let yazili = tur % 2 == 0;
            let gruplar: Vec<Grup> = (0..adet)
                .map(|_| rastgele.grup(belirtecler, uzunluklar, yazili))
                .collect();
            let mut dizin = Dizin::new(&gruplar);
            for _ in 0..100 {
                let aranan = rastgele.grup(belirtecler, uzunluklar, yazili);
                let beklenen = tek_tek(&gruplar, &aranan);
                assert_eq!(dizin.bul(&aranan), beklenen, "{aranan:?}");
                bulunan += beklenen.len();
                let birebir = |grup: &Grup| grup.anahtar() == aranan.anahtar();
                assert_eq!(dizin.ayni(&aranan), gruplar.iter().position(birebir));
                // Her `<*>` jokerse kural metinle de yazılabilir
                let metinle = !yazili && !gizlisi_var;
                for grup in gruplar.iter().filter(|_| metinle).take(100) {
                    let (a, b) = (grup.belirtecler(), aranan.belirtecler());
                    let (a, b): (Vec<_>, Vec<_>) = (a.collect(), b.collect());
                    if a.len() == b.len() {
                        for istisna in [false, true] {
                            assert_eq!(
                                super::ayni_kalip(&a, &b, istisna),
                                metinle_kural(&grup.kalip, &aranan.kalip, istisna),
                                "{} / {}",
                                grup.kalip,
                                aranan.kalip
                            );
                        }
                    }
                }
            }
            let bolumler = dizin.bolumler.iter().flatten();
            dizilen += bolumler.map(|bolum| bolum.dizili.len()).sum::<usize>();
        }
        (bulunan, dizilen)
    }

    /// Hafızada `adet` tek kelimelik mesaj varken bir o kadar başkasını aramanın işi.
    fn tek_kelime_isi(adet: usize) -> usize {
        let kelime = |bas: char, no: usize| grup(&format!("{bas}{no:x}"));
        let gruplar: Vec<Grup> = (0..adet).map(|no| kelime('x', no)).collect();
        let mut dizin = Dizin::new(&gruplar);
        for no in 0..adet {
            assert!(dizin.bul(&kelime('y', no)).is_empty());
            assert_eq!(dizin.bul(&kelime('x', no)), [no]);
        }
        dizin.is.yapilan
    }

    /// Süre değil iş ölçülür. Tek tek bakmak 2 · adet² karşılaştırmadır: 20 000 grupta 800 milyon.
    #[test]
    fn cok_sayida_tek_kelimelik_grupta_is_karesel_buyumez() {
        let (az, cok) = (tek_kelime_isi(5_000), tek_kelime_isi(20_000));
        assert!(cok < 20_000 * 100, "{cok}");
        assert!(cok < az * 5, "{az} → {cok}");
    }

    /// `<SECRET>`ın yerindeki metne bakmak pahalıdır: bütçeden düşmezse çok gruplu bir hafıza aramayı
    /// yavaşlatırdı.
    #[test]
    fn gizli_degerlerin_yerlerine_bakmak_butceden_duser() {
        let yer = |uye: Option<String>| Istisna {
            sinif: "E".to_owned(),
            dosya: Some("app/A.php".to_owned()),
            satir: uye.is_none().then_some(7),
            uye,
        };
        let hatali = |kalip: &str, uye| Grup {
            istisna: Some(yer(uye)),
            ..grup(kalip)
        };
        let gruplar: Vec<Grup> = (0..300)
            .map(|no| hatali("Giriş <SECRET>", Some(format!("f{no}"))))
            .collect();
        let mut dizin = Dizin::new(&gruplar);
        let bulunan = dizin.bul(&hatali("Giriş kiraz-vkq!zz", None));
        assert_eq!(bulunan.len(), 300);
        assert!(dizin.is.yapilan >= 300 * GIZLI_ISI, "{}", dizin.is.yapilan);
    }

    #[test]
    fn butce_bitince_yalnizca_birebir_ayni_grup_bilinir() {
        let kalip = |no: usize| match no % 2 {
            0 => grup(&format!("Sepet dolu {}<*>", "k".repeat(no + 1))),
            _ => grup(&format!("Sepet dolu <*>{}", "k".repeat(no + 1))),
        };
        let gruplar: Vec<Grup> = (0..400).map(kalip).collect();
        // Her satır yüzlerce gruba uyar; yarısı hafızada birebir de var
        let aranan: Vec<Grup> = (200..600).map(kalip).collect();
        let hepsi: Vec<Vec<usize>> = aranan.iter().map(|grup| tek_tek(&gruplar, grup)).collect();
        for butce in [0, 1_000, 20_000, 100_000, usize::MAX] {
            let ara = || {
                let mut dizin = Dizin::new(&gruplar);
                dizin.is.butce = butce;
                let sonuc: Vec<Vec<usize>> = aranan.iter().map(|grup| dizin.bul(grup)).collect();
                assert!(dizin.is.yapilan <= butce);
                sonuc
            };
            let sonuc = ara();
            assert_eq!(sonuc, ara());
            let mut eksik = 0;
            for ((sonuc, hepsi), grup) in sonuc.iter().zip(&hepsi).zip(&aranan) {
                if sonuc != hepsi {
                    eksik += 1;
                    let birebir = gruplar.iter().position(|bu| bu.kalip == grup.kalip);
                    assert_eq!(*sonuc, Vec::from_iter(birebir));
                }
            }
            assert_eq!(eksik > 0, butce != usize::MAX, "{butce}");
        }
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
            son: DateTime::from_record(&format!("2026-10-{gun:02} 00:00:00")),
            ..grup(kalip)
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
        let yeni = gecerli.replace("\"format_version\": 1", "\"format_version\": 3");
        assert!(matches!(coz(&yeni), Err(HafizaHatasi::YeniSurum)));
        // Tanınmayan bir alan ve BOM sorun değildir
        let ek = gecerli.replace("\"groups\"", "\"note\": \"x\",\n  \"groups\"");
        assert!(coz(&ek).is_ok() && coz(&format!("\u{feff}{gecerli}")).is_ok());
    }

    /// Desen dosyaya yazılmaz; onu yazmış eski bir dosyada da aynı kural aynı sayılır.
    #[test]
    fn maskeleme_kurali_kimligiyle_saklanir() {
        assert_eq!(maske_kimligi("kod=S[0-9]"), "KOD#0d63873425a3a5b7");
        assert_eq!(
            maske_kimligi("KOD#0d63873425a3a5b7"),
            "KOD#0d63873425a3a5b7"
        );
        assert_ne!(maske_kimligi("KOD=S[0-8]"), maske_kimligi("KOD=S[0-9]"));
        assert_ne!(maske_kimligi("KOT=S[0-9]"), maske_kimligi("KOD=S[0-9]"));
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
            "Uyarı: hafiza.json başka ayarlarla doldurulmuş (--esik 0,7 → 0,8, --konum metot → satir, --seviye critical → error, --maskele yok → KOD#0d63873425a3a5b7); bilinen hatalar ilk kez görülmüş gibi çıkabilir."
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
            islemler: Vec::new(),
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
        // Aynı numaralı, yarıda kesilmiş bir çalıştırmanınki kaldıysa hafıza yine yazılır
        let kalan = klasor.join(format!(".h.json.{}-0.tmp", process::id()));
        fs::write(&kalan, "yarım").unwrap();
        let hafiza = Hafiza::ac(&secenek(false)).unwrap();
        let ucuncu = ayarla(&satir(0, "ERROR", "Üçüncü bir hata"), &ozet.ayarlar);
        hafiza.guncelle(&ucuncu.analiz, &ucuncu.ayarlar).unwrap();
        assert!(
            fs::read_to_string(&yol)
                .unwrap()
                .contains("Üçüncü bir hata")
        );
        assert_eq!(fs::read_to_string(&kalan).unwrap(), "yarım");
        assert_eq!(fs::read_dir(&klasor).unwrap().count(), 2);
        assert!(matches!(
            Hafiza::ac(&HafizaSecenegi {
                dosya: klasor.clone(),
                salt_okunur: false,
                islemler: Vec::new(),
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
            islemler: Vec::new(),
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
