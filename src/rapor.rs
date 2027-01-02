//! Özet raporu: genel sayılar, seviyeler ve kalıp tablosu.
//!
//! Kayıtlar okunurken depoya alınır (`depo` modülü): maskeli mesajları logdaki sırayla Drain'le
//! kümelenir; maskeli mesajı, Drain kümesi, istisnası ve seviyesi aynı olan kayıtlar bir alt
//! grup olur. Drain yalnızca metinle ilgilenir; seviyeyi, zamanı ve yığın izini bilmez. Bu modül
//! alt grupları iki şeye göre birleştirir: Drain'deki küme numaraları ve parmak izleri. Aynı
//! kalıptaki kayıtlar kodun farklı yerlerinden geliyorsa böylece ayrı satırlarda görünür.
//!
//! Özet (`Ozet`) bir kez hesaplanır; bütün çıktı biçimleri aynı özeti yazar.
//! `--karsilastir` verildiyse özet, logun iki yarısının karşılaştırmasını da içerir
//! (`karsilastirma` modülü); `--ani-artis` verildiyse kalıpların olağan seviyesinden sıçradığı
//! anları (`ani_artis` modülü).
//!
//! Logdan gelen metinler (mesajlar, yollar) güvenilmezdir: kullanıcının bir forma yazdığı şey
//! olduğu gibi loga düşebilir. Metin ve Markdown çıktısı bu metinleri `gorunur` işlevinden
//! geçirir; içlerindeki kontrol karakterleri terminale komut olarak ulaşmaz.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;

use crate::ani_artis::{AniArtis, AniArtislar, EN_AZ_DILIM, EN_DUSUK_SEVIYE, ESIK};
use crate::datetime::{DateTime, TimeZone, format_duration, format_duration_full};
use crate::depo::{AltGrup, Depo, DilimSayilari, EksikKayitlar};
use crate::dosya_payi::DosyaPaylari;
use crate::drain::{Cluster, Settings, Wildcard};
use crate::duzenli::Duzenliler;
use crate::filtre::Filtre;
use crate::gizli;
use crate::gorunmeyen::{Cagri, Gorunmeyenler, Oneri};
use crate::guven::Guven;
use crate::hafiza::HafizaOzeti;
use crate::hafiza::isaret::SatirIsareti;
use crate::kalite::Kalite;
use crate::karsilastirma::{
    ANLAMLILIK, ARTIS_KATI, Degisim, Kanit, Karsilastirma, KarsilastirmaHatasi, Nokta, Pencere,
};
use crate::kayit::{SatirSayilari, Seviye};
use crate::kullanici::KullaniciSayisi;
use crate::lang::{self, Lang};
use crate::mask::CustomMask;
use crate::ogrenme::Gizleyici;
use crate::okuyucu::OrnekKaynagi;
use crate::parmak_izi::{KonumTuru, ParmakIzi};
use crate::satir_bicimi::SatirBicimi;
use crate::surum::Suren;
use crate::susma::Susanlar;
use crate::tanik::Tanik;
use crate::zincir::{OncekiIstisnalar, Zincir, onceki_etiketi};

/// Tabloda varsayılan olarak gösterilecek satır sayısı.
pub const VARSAYILAN_ILK: usize = 10;
/// Uzun kalıplar ve örnekler bu kadar karakterden sonra kesilir (metin ve Markdown).
pub const KALIP_GENISLIGI: usize = 80;
/// Bir `<*>` konumu için gösterilecek en fazla değer sayısı; kalanı "+N başka" olur.
pub const EN_COK_DEGER: usize = 5;
/// Bir satırın istisnalarının gösterilecek en fazla farklı metni ve önceki istisnaları; kalanı
/// "+N başka" olur.
pub const EN_COK_ISTISNA_METNI: usize = 3;
/// Yenisinden sonra da yazan eski sürümlerden adı yazılacak olanlar; kalanı "N sürüm daha" olur.
const EN_COK_SUREN: usize = 3;
/// PHP bir bağlantının nereye gittiğini bu kadar saniye saklar (`realpath_cache_ttl`): `current`
/// yenisine çevrildikten sonra eski sürüm o sırada olağan olarak da yazar.
const YOL_ONBELLEGI: i64 = 120;

/// Tablonun sırası.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Siralama {
    /// Önce seviye, aynı seviyede adet: en ciddi sorun en üstte.
    Onem,
    /// Önce adet, aynı adette seviye: en sık tekrar eden en üstte.
    Adet,
    /// İlk görülme zamanı en yeni olan en üstte: en son ortaya çıkan sorunlar.
    Yeni,
    /// Önce farklı kullanıcı sayısı: en çok kişinin karşılaştığı en üstte.
    Kullanici,
}

impl Siralama {
    /// Bütün sıralamalar. Yardım metni ve hata mesajları bu listeden üretilir.
    pub const HEPSI: [Siralama; 4] = [
        Siralama::Onem,
        Siralama::Adet,
        Siralama::Yeni,
        Siralama::Kullanici,
    ];

    /// Komut satırındaki Türkçe adı.
    pub fn ad(self) -> &'static str {
        match self {
            Siralama::Onem => "onem",
            Siralama::Adet => "adet",
            Siralama::Yeni => "yeni",
            Siralama::Kullanici => "kullanici",
        }
    }

    /// Komut satırındaki İngilizce adı; JSON'da da bu yazılır.
    pub fn ingilizce_ad(self) -> &'static str {
        match self {
            Siralama::Onem => "severity",
            Siralama::Adet => "count",
            Siralama::Yeni => "newest",
            Siralama::Kullanici => "users",
        }
    }

    /// Seçili dildeki adı: yardım metni ve hata mesajları için.
    pub fn gosterilen_ad(self) -> &'static str {
        lang::pick(self.ad(), self.ingilizce_ad())
    }

    /// Yardım metnindeki açıklaması.
    pub fn aciklama(self) -> &'static str {
        match self {
            Siralama::Onem => lang::pick("önce seviye, sonra adet", "level first, then count"),
            Siralama::Adet => lang::pick("önce adet, sonra seviye", "count first, then level"),
            Siralama::Yeni => lang::pick(
                "ilk görülme zamanı en yeni olan önce",
                "most recently first seen first",
            ),
            Siralama::Kullanici => lang::pick(
                "en çok kullanıcının karşılaştığı önce",
                "seen by the most users first",
            ),
        }
    }

    /// Komut satırındaki adından (Türkçe ya da İngilizce) sıralamaya çevirir: "adet" →
    /// Siralama::Adet
    ///
    /// Adlar `ad` ve `ingilizce_ad` metotlarından alınır; böylece ad yalnızca bir yerde yazılır.
    pub fn ayristir(ad: &str) -> Option<Siralama> {
        Siralama::HEPSI
            .into_iter()
            .find(|siralama| siralama.ad() == ad || siralama.ingilizce_ad() == ad)
    }

    /// Bir sonraki sıralama, sondan başa dönerek: arayüzde `s` tuşu.
    pub fn sonraki(self) -> Siralama {
        match self {
            Siralama::Onem => Siralama::Adet,
            Siralama::Adet => Siralama::Yeni,
            Siralama::Yeni => Siralama::Kullanici,
            Siralama::Kullanici => Siralama::Onem,
        }
    }

    /// Satırların sırasını bu sıralamaya göre dizer: `sira`, `satirlar` içindeki sıra
    /// numaralarıdır. Sıralama kararlıdır: eşit olanlar ilk görüldükleri sırada kalır.
    fn uygula(self, sira: &mut [usize], satirlar: &[KalipSatiri]) {
        let satir = |numara: &usize| &satirlar[*numara];
        match self {
            Siralama::Onem => sira.sort_by_key(|numara| {
                let satir = satir(numara);
                Reverse((satir.seviye, satir.adet))
            }),
            Siralama::Adet => sira.sort_by_key(|numara| {
                let satir = satir(numara);
                Reverse((satir.adet, satir.seviye))
            }),
            Siralama::Yeni => sira.sort_by_key(|numara| {
                let satir = satir(numara);
                Reverse((satir.ilk, satir.seviye))
            }),
            Siralama::Kullanici => sira.sort_by_key(|numara| {
                let satir = satir(numara);
                let kullanici = satir.kullanicilar.map_or(0, |sayi| sayi.adet);
                Reverse((kullanici, satir.seviye, satir.adet))
            }),
        }
    }
}

/// Raporun nasıl üretileceği: kalıp çıkarma ayarları, tablonun sırası ve uzunluğu.
#[derive(Debug, Clone)]
pub struct RaporAyarlari {
    pub drain: Settings,
    pub siralama: Siralama,
    /// Tabloda gösterilecek en fazla satır; None ise hepsi.
    pub ilk: Option<usize>,
    /// Logun ikiye bölünüp karşılaştırılacağı yer: bir an ya da bir sürümden yenisine geçiş. None ise
    /// karşılaştırma yok.
    pub karsilastir: Option<Nokta>,
    /// Ani artışların arandığı dilimlerin uzunluğu, dakika; None ise ani artış aranmaz.
    pub ani_artis: Option<u16>,
    /// Düzenli tekrarlayan hatalar aransın mı (`--duzenli`).
    pub duzenli: bool,
    /// Logda yazmayanlar ve logun kapsamı yazılsın mı (`--kalite`).
    pub kalite: bool,
    /// Hafızadaki `--duzeltildi` işaretlerinin zamanları, eskiden yeniye: o zamandan beri görülmeyen satırların
    /// sessizliği sınanır.
    pub duzeltilmeler: Vec<DateTime>,
    /// Hangi kayıtların özetleneceği; boşsa hepsi.
    pub filtre: Filtre,
    /// Raporun saat dilimi (`--saat-dilimi`); None ise logda saat dilimi yazılı ilk kaydınki.
    pub saat_dilimi: Option<TimeZone>,
    /// Satırların biçimi (`--desen`, `--zaman-bicimi`); varsayılanı Laravel'inki.
    pub satir_bicimi: SatirBicimi,
    /// Parmak izlerinin konumu neyle belirlenir (`--konum`).
    pub konum_turu: KonumTuru,
    /// Kullanıcının maskeleme kuralları (`--maskele`), verildikleri sırada.
    pub maskeler: Arc<[CustomMask]>,
    /// Paylaşılabilir rapor (`--guvenli`): logdan yalnızca listedeki kelimeler (`mask::safe`).
    pub guvenli: bool,
    /// Deponun bellek sınırı, bayt olarak; None ise varsayılanı (`butce`). Seçeneği yoktur,
    /// testler küçültür.
    pub bellek_siniri: Option<usize>,
    /// Programın çağrılışı: rapor aynı logu yeniden okuyan bir komut önerebilsin. Aynen
    /// yinelenemiyorsa (boru) ya da komut raporda gizlenen bir şeyi yazardıysa None.
    pub cagri: Option<Arc<Cagri>>,
    /// Kendi satırı olmayan önemli kayıtların yazılacağı dosya (`--ayri-yaz`); verilmediyse None.
    pub ayri_yaz: Option<PathBuf>,
}

impl Default for RaporAyarlari {
    fn default() -> Self {
        RaporAyarlari {
            drain: Settings::default(),
            siralama: Siralama::Onem,
            ilk: Some(VARSAYILAN_ILK),
            karsilastir: None,
            ani_artis: None,
            duzenli: false,
            kalite: false,
            duzeltilmeler: Vec::new(),
            filtre: Filtre::default(),
            saat_dilimi: None,
            satir_bicimi: SatirBicimi::default(),
            konum_turu: KonumTuru::default(),
            maskeler: Arc::default(),
            guvenli: false,
            bellek_siniri: None,
            cagri: None,
            ayri_yaz: None,
        }
    }
}

/// Tablodaki bir satır: bir kalıp, bir parmak izi ve onlara uyan kayıtlar hakkındaki bilgiler.
#[derive(Debug)]
pub struct KalipSatiri {
    /// Kalıbın son hali: "Zamanlanmış görev başladı: <*>"
    pub kalip: String,
    /// Kalıptaki jokerlerin başladıkları baytlar. Mesajda yazılı bir `<*>` kalıpta aynı görünür
    /// ama burada yoktur.
    pub jokerler: Vec<usize>,
    pub adet: usize,
    /// Satırdaki kayıtların en önemli seviyesi.
    pub seviye: Seviye,
    /// İlk ve son görülme zamanı, raporun saat diliminde.
    pub ilk: DateTime,
    pub son: DateTime,
    /// Satırdaki ilk kaydın maskelenmemiş mesajı: "Kullanıcı 381 giriş yaptı"
    pub ornek: String,
    /// Kayıtlar bir istisnadan geliyorsa: istisnanın sınıfı ve uygulama kodundaki yeri.
    pub parmak_izi: Option<ParmakIzi>,
    /// İstisnaların kayıtların mesajlarında yazmayan metinleri; yoksa boş.
    pub istisna_metinleri: IstisnaMetinleri,
    /// İstisnaların sardığı önceki istisnalar; yoksa boş.
    pub onceki_istisnalar: OncekiIstisnalar,
    /// Kalıptaki her `<*>` konumunun satırdaki kayıtlarda aldığı değerler, kalıptaki sırayla.
    /// Kalıpta `<*>` yoksa boş.
    pub degiskenler: Vec<DegiskenKonum>,
    /// Satırda birbirine benzemeyen mesajlar var: çok fazla farklı mesaj geldiği için kendi
    /// kalıpları açılamadı (`Depo::tasma_kumesi`).
    pub karisik: bool,
    /// Bellek sınırından sonra hiçbir yere sığmayan kayıtların satırıysa (`depo::DIGER`) içindeki
    /// mesaj türlerinden birkaçı, çok görülenden aza. Öteki satırlarda boş.
    pub taniklar: Vec<Tanik>,
    /// Kayıtlarında yazan farklı kullanıcılar; hiçbirinde yazmıyorsa, bilinmiyorsa ya da rapor
    /// güvenliyse None.
    pub kullanicilar: Option<KullaniciSayisi>,
    /// Birden çok dosya okunduysa kayıtların hangilerinden geldiği.
    pub dosyalar: SatirDosyalari,
    /// Hafızadaki işareti (`Ozet::isaretle`).
    pub isaret: Option<SatirIsareti>,
}

impl KalipSatiri {
    /// Öğrenilen gizli değerleri satırın metinlerinde gizler (`Ozet::ogrenilenleri_gizle`).
    fn gizle(&mut self, gizleyici: &Gizleyici) {
        let (ornek, ornekte) = gizleyici.ornegi_gizle(&self.ornek);
        let maskeli = |metin: &str| gizleyici.maskeliyi_gizle(metin, ornekte);
        gizli::kalibi_gizle(&mut self.kalip, &mut self.jokerler, maskeli);
        let degerler = (self.degiskenler.iter_mut()).flat_map(|konum| &mut konum.degerler);
        for (metin, _) in degerler.chain(&mut self.istisna_metinleri.metinler) {
            *metin = maskeli(metin);
        }
        for tanik in &mut self.taniklar {
            tanik.kalip = maskeli(&tanik.kalip);
            tanik.sinif = tanik.sinif.as_deref().map(maskeli);
        }
        if let Some(izi) = &mut self.parmak_izi {
            izi.gizle(maskeli);
        }
        for (zincir, _) in &mut self.onceki_istisnalar.zincirler {
            zincir.gizle(maskeli);
        }
        self.ornek = ornek;
    }
}

/// Bir satırın kayıtlarının geldiği dosyalar. Tek dosya okunduysa, ya da paylar bilinmiyorsa
/// (`dosya_payi`) boştur.
#[derive(Debug, Clone, Default)]
pub struct SatirDosyalari {
    /// Dosyanın `Ozet::dosyalar` listesindeki yeri ve oradaki kayıt sayısı, liste sırasıyla.
    paylar: Vec<(usize, usize)>,
    adlar: Arc<DosyaAdlari>,
}

impl SatirDosyalari {
    /// `Ozet::dosyalar`da yazılan adlar ve kayıt sayıları.
    pub fn tam(&self) -> impl ExactSizeIterator<Item = (&str, usize)> {
        let ad = |&(dosya, adet): &(usize, usize)| (self.adlar.tam[dosya].as_str(), adet);
        self.paylar.iter().map(ad)
    }

    /// En çok kaydı olan dosyalar, ortak klasörleri atılmış adlarıyla; `degerler_metni` için.
    pub fn kisa(&self) -> Vec<DegiskenKonum> {
        self.en_cok(&self.adlar.kisa)
    }

    /// `kisa` gibi, hiç klasörsüz.
    pub fn yalin(&self) -> Vec<DegiskenKonum> {
        self.en_cok(&self.adlar.yalin)
    }

    fn en_cok(&self, adlar: &[String]) -> Vec<DegiskenKonum> {
        if self.paylar.is_empty() {
            return Vec::new();
        }
        let mut paylar = self.paylar.clone();
        paylar.sort_by_key(|&(_, adet)| Reverse(adet));
        let degerler = (paylar.iter().take(EN_COK_DEGER))
            .map(|&(dosya, adet)| (adlar[dosya].clone(), adet))
            .collect();
        vec![DegiskenKonum {
            konum: 0,
            degerler,
            baska: paylar.len().saturating_sub(EN_COK_DEGER),
        }]
    }
}

/// Okunan dosyaların raporda yazılan adları, okundukları sırada.
#[derive(Debug, Default)]
pub struct DosyaAdlari {
    pub tam: Vec<String>,
    /// Hepsinin içinde olduğu klasör atılmış: `web1/laravel.log`, `web2/laravel.log`.
    pub kisa: Vec<String>,
    /// Klasörsüz; aynı olanlar numaralı: `laravel.log`, `laravel.log (2)`.
    pub yalin: Vec<String>,
}

impl DosyaAdlari {
    pub fn yeni(dosyalar: &[DosyaOzeti]) -> DosyaAdlari {
        let tam: Vec<String> = dosyalar.iter().map(|dosya| dosya.ad.clone()).collect();
        let ortak = ortak_klasor(&tam);
        let mut yalin: Vec<String> = tam.iter().map(|ad| dosya_adi(ad).to_owned()).collect();
        numarala(&mut yalin);
        DosyaAdlari {
            kisa: tam.iter().map(|ad| ad[ortak..].to_owned()).collect(),
            yalin,
            tam,
        }
    }
}

/// Yolun klasörsüz hali: klasörler kullanıcının ya da sunucunun adını taşıyabilir.
pub fn dosya_adi(yol: &str) -> &str {
    yol.rsplit(['/', '\\'])
        .find(|parca| !parca.is_empty())
        .unwrap_or(yol)
}

/// Bütün yolların başındaki ortak klasörün boyu, sonundaki ayraçla.
fn ortak_klasor(yollar: &[String]) -> usize {
    let Some(ilk) = yollar.first() else { return 0 };
    let ortak = yollar.iter().fold(ilk.len(), |ortak, yol| {
        let ayni = ilk.bytes().zip(yol.bytes()).take_while(|(a, b)| a == b);
        ortak.min(ayni.count())
    });
    let ayrac = ilk.as_bytes()[..ortak]
        .iter()
        .rposition(|bayt| b"/\\".contains(bayt));
    ayrac.map_or(0, |yer| yer + 1)
}

/// Yinelenen adların ikincisinden sonrakilere sırasını ekler.
pub fn numarala(adlar: &mut [String]) {
    let mut gorulen: HashMap<String, usize> = HashMap::new();
    for ad in adlar {
        let sira = gorulen.entry(ad.clone()).or_insert(0);
        *sira += 1;
        if *sira > 1 {
            *ad = format!("{ad} ({sira})");
        }
    }
}

/// Bir satırdaki istisnaların kendi metinleri: `Log::error('Siparis tamamlanamadi', ['exception' =>
/// $e])` kaydında nedeni yalnızca onlar söyler. Mesajda zaten yazan bir metin burada yoktur
/// (`Istisna::farkli_metin`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IstisnaMetinleri {
    /// En çok görülenler, maskelenmiş: metin ve kayıt adedi, adede göre azalan.
    pub metinler: Vec<(String, usize)>,
    /// Listelenmeyen, saklanmış farklı metin sayısı.
    pub baska: usize,
    /// Metni saklanmamış kayıtlar: bir istisnanın metinleri çok fazlaydı ya da bellek sınırına
    /// gelindi.
    pub saklanmayan: usize,
}

impl IstisnaMetinleri {
    pub fn bos(&self) -> bool {
        self.metinler.is_empty() && self.saklanmayan == 0
    }

    /// Metinler, her biri adediyle yazılmış, sonra listelenmeyenler: `Kart limiti yetersiz ×3`,
    /// `+2 başka`. Satırın bütün kayıtlarının metni aynıysa (`adet`: satırınki) adet yazılmaz.
    /// `bicimle`: her metnin yazılışı.
    pub fn parcalar(&self, adet: usize, bicimle: impl Fn(&str) -> String) -> Vec<String> {
        let mut parcalar: Vec<String> = (self.metinler.iter())
            .map(|(metin, kac)| match *kac == adet {
                true => bicimle(metin),
                false => format!("{} ×{kac}", bicimle(metin)),
            })
            .collect();
        if self.baska > 0 {
            parcalar.push(format!("+{} {}", self.baska, lang::pick("başka", "more")));
        }
        if self.saklanmayan > 0 {
            let kayit = self.saklanmayan;
            parcalar.push(match lang::current() {
                Lang::Tr => format!("{kayit} kayıtta listelenmeyen metinler"),
                Lang::En => format!(
                    "texts not listed in {}",
                    lang::counted(kayit, "", "record", "records")
                ),
            });
        }
        parcalar
    }
}

/// İstisna metinlerinin etiketi.
pub fn istisna_etiketi() -> &'static str {
    lang::pick("istisna", "exception")
}

/// Karışık satırlar (`KalipSatiri::karisik`) ve kayıtları.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Karisiklar {
    pub satir: usize,
    pub kayit: usize,
}

/// Kalıptaki bir `<*>` konumunun aldığı değerler: en çok görülen `EN_COK_DEGER` değer ve kaç
/// farklı değerin daha görüldüğü.
///
/// Değerler depodaki maskeli mesajlardan rapor zamanında sayılır: her farklı maskeli mesaj zaten
/// bir alt gruptur, ek bellek gerekmez. Bütün mesajlarda aynı olan anahtar ve cümleden gelen
/// ayraç ve noktalama değere katılmaz (`drain::Wildcard::value`): kalıpta `kullanıcı=<*>,`
/// yazan yerde `kullanıcı=Ayşe,` belirtecinin değeri `Ayşe`dir. Kategorik bir konumun
/// (`drain` modülündeki "aynı biçimdeki kodsal değerler") değerleri hangi işlerin, olayların ya
/// da durumların görüldüğünü söyler; rakamlı bir konumda (`Yanıt süresi <*>`) en sık değerler
/// görünür.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DegiskenKonum {
    /// Konumun kalıptaki sırası, 1'den: `Kullanıcı <SAYI> <*> yaptı` kalıbında 3.
    pub konum: usize,
    /// Değer ve kayıt adedi, adede göre azalan; eşitlikte logda önce görülen önce.
    pub degerler: Vec<(String, usize)>,
    /// Listelenmeyen farklı değer sayısı.
    pub baska: usize,
}

/// Farklı değerleri sayar: bir `<*>` konumununkileri, istisnaların metinlerini, zincirlerini.
#[derive(Debug)]
struct DegerSayaci<'d, T: ?Sized = str> {
    /// Değerler ve kayıt adetleri, ilk görüldükleri sırayla.
    adetler: Vec<(&'d T, usize)>,
    /// Değerin `adetler`deki yeri. Yalnızca `ARANAN_DEGER`den çok değer varsa doldurulur:
    /// konumların çoğu birkaç değer alır, onlarda listeye bakmak tablo kurmaktan ucuzdur.
    yerler: HashMap<&'d T, usize>,
}

impl<T: ?Sized> Default for DegerSayaci<'_, T> {
    fn default() -> Self {
        DegerSayaci {
            adetler: Vec::new(),
            yerler: HashMap::new(),
        }
    }
}

/// Bu kadar değere kadar aranan değer listede tek tek aranır (`DegerSayaci`).
const ARANAN_DEGER: usize = 16;

impl<'d, T: Hash + Eq + ToOwned + ?Sized> DegerSayaci<'d, T> {
    fn say(&mut self, deger: &'d T, adet: usize) {
        let yer = if self.yerler.is_empty() {
            self.adetler.iter().position(|&(bu, _)| bu == deger)
        } else {
            self.yerler.get(deger).copied()
        };
        if let Some(yer) = yer {
            self.adetler[yer].1 += adet;
            return;
        }
        self.adetler.push((deger, adet));
        if !self.yerler.is_empty() {
            self.yerler.insert(deger, self.adetler.len() - 1);
        } else if self.adetler.len() > ARANAN_DEGER {
            let degerler = self.adetler.iter().enumerate();
            self.yerler = degerler.map(|(yer, &(deger, _))| (deger, yer)).collect();
        }
    }

    /// En çok görülen `sinir` değer, adetleriyle, ve kaç farklı değerin daha görüldüğü.
    fn en_cok(&self, sinir: usize) -> (Vec<(T::Owned, usize)>, usize) {
        // Birkaçı gösterilir: hepsini sıralamak yerine şimdiye kadarkilerin en çok görülenleri
        // sıralı tutulur. Aynı adetteki değerler ilk görülme sırasını korur.
        let mut en_cok: Vec<(&T, usize)> = Vec::with_capacity(sinir + 1);
        for &(deger, adet) in &self.adetler {
            let yer = en_cok.partition_point(|&(_, onceki)| onceki >= adet);
            if yer < sinir {
                en_cok.insert(yer, (deger, adet));
                en_cok.truncate(sinir);
            }
        }
        let baska = self.adetler.len() - en_cok.len();
        let en_cok = en_cok
            .into_iter()
            .map(|(deger, adet)| (deger.to_owned(), adet));
        (en_cok.collect(), baska)
    }
}

impl DegerSayaci<'_> {
    /// En çok görülen değerler. `konum`: konumun kalıptaki sırası, 1'den.
    fn ozetle(&self, konum: usize) -> DegiskenKonum {
        let (degerler, baska) = self.en_cok(EN_COK_DEGER);
        DegiskenKonum {
            konum,
            degerler,
            baska,
        }
    }
}

/// Kalıp çıkarmanın sonucu.
#[derive(Debug)]
pub struct KalipAnalizi {
    /// Maskelemeden önce kaç farklı mesaj vardı?
    pub ham_mesaj_sayisi: usize,
    /// Farklı mesaj sayısı bir tahmin mi? Çok sayıda farklı mesajda sayı HyperLogLog ile
    /// tahmin edilir (`distinct` modülü).
    pub ham_mesaj_yaklasik: bool,
    /// Maskelemeden sonra kaç farklı mesaj kaldı?
    pub maskeli_mesaj_sayisi: usize,
    /// `maskeli_mesaj_sayisi` tahmin mi? Yalnızca bellek sınırına ulaşıldıysa olabilir.
    pub maskeli_mesaj_yaklasik: bool,
    /// Bellek sınırına ulaşıldıysa eksik saklanan kayıtlar.
    pub eksikler: Option<EksikKayitlar>,
    /// Drain kaç kalıp buldu? Parmak izi bir kalıbı birden çok satıra bölebilir.
    pub kalip_sayisi: usize,
    /// Ayarlardaki sıralamaya göre dizilmiş satırlar.
    pub satirlar: Vec<KalipSatiri>,
    /// Her alt grubun satırı: `satirlar` içindeki sırası. Karşılaştırma ve ani artış kayıtları
    /// bununla satırlara sayar.
    pub alt_grup_satiri: Vec<usize>,
    /// ERROR ve üstündeki, kendi satırı olmayan kayıtlar; hepsinin satırı varsa None.
    pub gorunmeyenler: Option<Gorunmeyenler>,
}

impl KalipAnalizi {
    /// Karışık satırlar; yoksa None.
    pub fn karisiklar(&self) -> Option<Karisiklar> {
        let karisik = self.satirlar.iter().filter(|satir| satir.karisik);
        let toplam = karisik.fold(Karisiklar { satir: 0, kayit: 0 }, |toplam, satir| {
            Karisiklar {
                satir: toplam.satir + 1,
                kayit: toplam.kayit + satir.adet,
            }
        });
        (toplam.satir > 0).then_some(toplam)
    }

    /// Satırların başka bir sıralamadaki sırası: `satirlar` içindeki sıra numaraları. Rapor o
    /// sıralamayla çıkarılsaydı satırlar bu sırada olurdu: eşit satırlar `satirlar`daki değil,
    /// logda ilk görüldükleri sırada kalır. O sırayı alt grupların sırası verir.
    pub fn sirala(&self, siralama: Siralama) -> Vec<usize> {
        let mut goruldu = vec![false; self.satirlar.len()];
        let mut sira: Vec<usize> = self
            .alt_grup_satiri
            .iter()
            .copied()
            .filter(|&satir| !std::mem::replace(&mut goruldu[satir], true))
            .collect();
        siralama.uygula(&mut sira, &self.satirlar);
        sira
    }
}

/// Kalıp çıkarılırken her grup için biriktirilen bilgiler. Bir grup, mesajları aynı Drain
/// kümesine düşen ve aynı parmak izini taşıyan alt gruplardır.
struct Grup<'d> {
    /// Drain'deki küme numarası; kalıp metni en sonda bununla alınır.
    kume: usize,
    parmak_izi: Option<&'d ParmakIzi>,
    adet: usize,
    seviye: Seviye,
    ilk: DateTime,
    son: DateTime,
    /// En geç kaydının sıra numarası: zamanı `son` olanlardan logda en sonra geleni.
    son_kayit: usize,
    ornek: &'d str,
    /// Kalıptaki her `<*>` konumunun değerleri, `jokerler` ile aynı sırada.
    degerler: Vec<DegerSayaci<'d>>,
    /// İstisnaların mesajlarda yazmayan metinleri ve metni saklanmamış kayıtlar.
    istisna_metinleri: DegerSayaci<'d>,
    metinsiz: usize,
    /// Önceki istisnalar ve onları saklanmamış kayıtlar.
    zincirler: DegerSayaci<'d, Zincir<'static>>,
    zincirsiz: usize,
    /// İlk alt grubun maskeli mesajının numarası.
    maskeli: usize,
    /// Grupta başka bir maskeli mesaj da var mı?
    cok_mesajli: bool,
    /// `<OTHER>` satırı mı?
    diger: bool,
}

impl<'d> Grup<'d> {
    /// Grubu ilk alt grubuyla açar. Alt gruplar ilk kayıtlarının sırasıyla geldiği için grubun
    /// ilk kaydı, dolayısıyla örneği de bu alt gruptadır. Alt grubun kendisini saymak
    /// `ekle`nin işidir. `joker_sayisi`: kalıptaki `<*>` sayısı.
    fn yeni(
        kume: usize,
        parmak_izi: Option<&'d ParmakIzi>,
        ilk_alt_grup: &'d AltGrup,
        joker_sayisi: usize,
    ) -> Grup<'d> {
        Grup {
            kume,
            parmak_izi,
            adet: 0,
            seviye: ilk_alt_grup.seviye(),
            ilk: ilk_alt_grup.ilk(),
            son: ilk_alt_grup.son(),
            son_kayit: ilk_alt_grup.son_kayit(),
            ornek: ilk_alt_grup.ornek(),
            degerler: (0..joker_sayisi).map(|_| DegerSayaci::default()).collect(),
            istisna_metinleri: DegerSayaci::default(),
            metinsiz: 0,
            zincirler: DegerSayaci::default(),
            zincirsiz: 0,
            maskeli: ilk_alt_grup.maskeli(),
            cok_mesajli: false,
            diger: false,
        }
    }

    /// Alt grubu gruba katar: adedi artırır, en yüksek seviyeyi ve zaman aralığını günceller,
    /// `<*>` konumlarındaki değerlerini sayar. `parmak_izi`: alt grubun parmak izi.
    /// Gruptakilerin hepsi aynı hatanındır; satırları farklı olabilir (konum fonksiyonla
    /// belirlenir). Gösterilen satır en yeni kaydınki olsun: kod değiştiyse güncel satır. Aynı
    /// andaki kayıtlardan logda sonra gelen daha yenidir. `maskeli`: alt grubun maskeli mesajı;
    /// `jokerler`: kalıptaki `<*>`lar, artan sırada, `kume`nin.
    fn ekle(
        &mut self,
        alt_grup: &'d AltGrup,
        parmak_izi: Option<&'d ParmakIzi>,
        maskeli: &'d str,
        (kume, jokerler): (&Cluster, &[Wildcard]),
    ) {
        if (alt_grup.son(), alt_grup.son_kayit()) >= (self.son, self.son_kayit) {
            self.parmak_izi = parmak_izi;
            self.son_kayit = alt_grup.son_kayit();
        }
        self.adet += alt_grup.adet();
        self.seviye = self.seviye.max(alt_grup.seviye());
        self.ilk = self.ilk.min(alt_grup.ilk());
        self.son = self.son.max(alt_grup.son());
        // Eksik alt grubun mesajları saklanmadı: birbirlerinden farklı olabilirler
        self.cok_mesajli |= alt_grup.maskeli() != self.maskeli || alt_grup.eksik();
        // Kendi değerleri de saklanmadı
        if jokerler.is_empty() || alt_grup.eksik() {
            return;
        }
        // Maskeli mesaj kalıpla aynı sayıda belirteçtir (Drain yalnızca aynı uzunluktakileri
        // bir kümeye koyar); belirteçler sırayla gezilir, joker konumlarındakiler sayılır
        let mut jokerler = jokerler.iter().zip(&mut self.degerler).peekable();
        for (sira, belirtec) in kume.tokens_of(maskeli).enumerate() {
            if let Some((joker, sayac)) = jokerler.next_if(|(joker, _)| joker.index == sira) {
                sayac.say(joker.value(belirtec), alt_grup.adet());
            }
        }
    }
}

/// Alt grupları kalıp satırlarına toplar: küme ve parmak izine göre birleştirir, satırları
/// ayarlardaki sıraya dizer.
pub fn kaliplari_cikar(depo: &Depo, ayarlar: &RaporAyarlari) -> KalipAnalizi {
    // Parmak izleri de bütün log okununca çıkarılır: bir kaydın proje kökü başka kayıtlardan
    // bulunabilir
    let istisnalar = depo.istisnalar();
    let parmak_izleri = &istisnalar.parmak_izleri;
    // Kayıtlar okunurken kümelendi; kalıplar bütün kayıtlar kümelenince son hallerindedir. Taşma
    // kümelerinde selden ayrılanlar kendi kümeleriyle sona eklenir
    let ayrilanlar = depo.ayrilanlar(parmak_izleri);
    let drain_kumeleri = depo.kumeler().len();
    let kumeler: Vec<&Cluster> = depo.kumeler().iter().chain(&ayrilanlar.kumeler).collect();

    // Her kümenin kalıbındaki `<*>`lar; kalıplar son hallerinde
    let jokerler: Vec<Vec<Wildcard>> = kumeler
        .iter()
        .map(|kume| kume.wildcards().collect())
        .collect();

    let mut gruplar: Vec<Grup<'_>> = Vec::new();
    // (küme numarası, parmak izi) → grubun `gruplar` listesindeki sırası
    let mut grup_sirasi: HashMap<(usize, Option<&ParmakIzi>), usize> = HashMap::new();
    let mut alt_grup_grubu = Vec::with_capacity(depo.alt_gruplar().len());
    // `<OTHER>` satırının grubu
    let mut diger_grubu = None;
    for (no, (alt_grup, parmak_izi)) in depo.alt_gruplar().iter().zip(parmak_izleri).enumerate() {
        let kume = match ayrilanlar.kume(no) {
            Some(ayrilan) => drain_kumeleri + ayrilan,
            None => alt_grup.kume(),
        };
        let parmak_izi = parmak_izi.as_ref();
        // Bu küme ve parmak izi ilk kez görülüyorsa yeni bir grup aç, sonra alt grubu ona kat
        let sira = *grup_sirasi.entry((kume, parmak_izi)).or_insert_with(|| {
            gruplar.push(Grup::yeni(kume, parmak_izi, alt_grup, jokerler[kume].len()));
            gruplar.len() - 1
        });
        gruplar[sira].ekle(
            alt_grup,
            parmak_izi,
            depo.maskeli_mesaj(alt_grup.maskeli()),
            (kumeler[kume], &jokerler[kume]),
        );
        match depo.istisna_metni(alt_grup) {
            None => {}
            Some(Some(metin)) => gruplar[sira].istisna_metinleri.say(metin, alt_grup.adet()),
            Some(None) => gruplar[sira].metinsiz += alt_grup.adet(),
        }
        match istisnalar.zincir(alt_grup) {
            None => {}
            Some(Some(zincir)) => gruplar[sira].zincirler.say(zincir, alt_grup.adet()),
            Some(None) => gruplar[sira].zincirsiz += alt_grup.adet(),
        }
        if depo.digerinde(alt_grup) {
            diger_grubu = Some(sira);
            gruplar[sira].diger = true;
        }
        alt_grup_grubu.push(sira);
    }

    let kullanicilar = depo
        .kullanicilar()
        .satirlara(&alt_grup_grubu, gruplar.len());

    // Kalıp metni yeni mesajlar geldikçe değiştiği için bütün mesajlar kümelendikten sonra alınır
    let satirlar: Vec<KalipSatiri> = gruplar
        .iter()
        .enumerate()
        .map(|(no, grup)| {
            let (kalip, joker_yerleri) = kumeler[grup.kume].shown_with_wildcards();
            let (metinler, baska) = grup.istisna_metinleri.en_cok(EN_COK_ISTISNA_METNI);
            let (zincirler, baska_zincir) = grup.zincirler.en_cok(EN_COK_ISTISNA_METNI);
            KalipSatiri {
                kalip,
                jokerler: joker_yerleri,
                adet: grup.adet,
                seviye: grup.seviye,
                ilk: grup.ilk,
                son: grup.son,
                ornek: grup.ornek.to_owned(),
                parmak_izi: grup.parmak_izi.cloned(),
                istisna_metinleri: IstisnaMetinleri {
                    metinler,
                    baska,
                    saklanmayan: grup.metinsiz,
                },
                onceki_istisnalar: OncekiIstisnalar {
                    zincirler,
                    baska: baska_zincir,
                    saklanmayan: grup.zincirsiz,
                },
                degiskenler: grup
                    .degerler
                    .iter()
                    .zip(&jokerler[grup.kume])
                    // Değerlerinin hiçbiri saklanmamış konum listelenmez
                    .filter(|(sayac, _)| !sayac.adetler.is_empty())
                    .map(|(sayac, joker)| sayac.ozetle(joker.index + 1))
                    .collect(),
                karisik: grup.cok_mesajli && depo.tasma_kumesi(grup.kume),
                taniklar: match diger_grubu == Some(no) {
                    true => depo.taniklar().sec(),
                    false => Vec::new(),
                },
                kullanicilar: kullanicilar[no],
                isaret: None,
                dosyalar: SatirDosyalari::default(),
            }
        })
        .collect();
    // Olağan logda böyle bir satır yoktur: alt gruplar bir kez daha gezilmez
    let gizli = |grup: usize| satirlar[grup].karisik || gruplar[grup].diger;
    let gorunmeyenler = (0..satirlar.len()).any(gizli).then(|| {
        Gorunmeyenler::bul(depo, ayarlar.drain.leaf_limit(), |no| {
            gizli(alt_grup_grubu[no])
        })
    });
    let mut sira: Vec<usize> = (0..satirlar.len()).collect();
    ayarlar.siralama.uygula(&mut sira, &satirlar);
    // Grubun sıralanmış listedeki yeri
    let mut yeri = vec![0; satirlar.len()];
    for (yer, &grup) in sira.iter().enumerate() {
        yeri[grup] = yer;
    }
    let mut satirlar: Vec<Option<KalipSatiri>> = satirlar.into_iter().map(Some).collect();
    let sirali = sira
        .iter()
        .map(|&grup| satirlar[grup].take().expect("her grup bir kez"))
        .collect();

    let (ham_mesaj_sayisi, maskeli_mesaj_sayisi) = depo.farkli_mesaj_sayilari();
    KalipAnalizi {
        ham_mesaj_sayisi,
        ham_mesaj_yaklasik: depo.ham_mesajlar().is_approximate(),
        maskeli_mesaj_sayisi,
        maskeli_mesaj_yaklasik: depo.maskeli_mesaj_yaklasik(),
        eksikler: depo.eksikler(),
        kalip_sayisi: kumeler.len(),
        satirlar: sirali,
        alt_grup_satiri: alt_grup_grubu.iter().map(|&grup| yeri[grup]).collect(),
        gorunmeyenler: gorunmeyenler.flatten(),
    }
}

/// Özet çıkarılamadı.
#[derive(Debug)]
pub enum OzetHatasi {
    /// `--karsilastir` noktası bu loga uymuyor: bir kullanım hatası.
    Karsilastirma(KarsilastirmaHatasi),
    /// Bir kaydın mesajı için girdi yeniden okunamadı.
    Okuma(io::Error),
}

impl fmt::Display for OzetHatasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OzetHatasi::Karsilastirma(hata) => write!(f, "{hata}"),
            OzetHatasi::Okuma(hata) => write!(f, "{hata}"),
        }
    }
}

impl std::error::Error for OzetHatasi {}

/// Raporun hangi kayıtlarla çıkarıldığı: verilen filtre, logun sonuna göre çözülmüş
/// sınırları ve filtreye uyan kayıt sayısı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiltreOzeti {
    /// `--seviye` verildiyse en düşük seviye.
    pub seviye: Option<Seviye>,
    /// Zaman sınırları: başlangıç dahil, bitiş hariç.
    pub baslangic: Option<DateTime>,
    pub bitis: Option<DateTime>,
    /// `--son` verildiyse süresi, saniye.
    pub son: Option<u64>,
    pub kayit_sayisi: usize,
}

impl FiltreOzeti {
    /// Metin ve Markdown'daki açıklaması:
    /// "WARNING ve üstü, 2026-10-24 16:31:07 ve sonrası (son 2 sa): 12 kayıt"; İngilizcede
    /// "WARNING and above, from 2026-10-24 16:31:07 (last 2 h): 12 records"
    pub fn aciklama(&self) -> String {
        let ingilizce = lang::current() == Lang::En;
        let mut parcalar = Vec::new();
        if let Some(seviye) = self.seviye {
            parcalar.push(format!(
                "{} {}",
                seviye.ad(),
                lang::pick("ve üstü", "and above")
            ));
        }
        let son = self
            .son
            .map(|saniye| {
                format!(
                    " ({} {})",
                    lang::pick("son", "last"),
                    format_duration_full(saniye)
                )
            })
            .unwrap_or_default();
        match (self.baslangic, self.bitis, ingilizce) {
            (Some(bas), Some(bit), false) => parcalar.push(format!("{bas} ile {bit} arası")),
            (Some(bas), Some(bit), true) => parcalar.push(format!("{bas} to {bit}")),
            (Some(bas), None, false) => parcalar.push(format!("{bas} ve sonrası{son}")),
            (Some(bas), None, true) => parcalar.push(format!("from {bas}{son}")),
            (None, Some(bit), false) => parcalar.push(format!("{bit} öncesi")),
            (None, Some(bit), true) => parcalar.push(format!("before {bit}")),
            // Logda kayıt yoksa sona göre sınırlar çözülmez: yalnızca süre yazılır
            (None, None, _) => {
                if let Some(saniye) = self.son {
                    parcalar.push(format!(
                        "{} {}",
                        lang::pick("son", "last"),
                        format_duration_full(saniye)
                    ));
                }
            }
        }
        let sayi = lang::counted(self.kayit_sayisi, "kayıt", "record", "records");
        if parcalar.is_empty() {
            return sayi;
        }
        format!("{}: {sayi}", parcalar.join(", "))
    }
}

/// Raporun saat dilimi ve kayıtların ona nasıl alındığı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaatDilimiOzeti {
    /// Raporun saat dilimi: bütün zamanlar bu dilimdedir.
    pub dilim: TimeZone,
    /// Komut satırında mı verildi (`--saat-dilimi`), logda yazılı ilk dilim mi?
    pub verildi: bool,
    /// Kayıtların dilimleri: kaçı çevrildi, kaçında dilim yazılmamış.
    pub sayilar: DilimSayilari,
    /// Dilim sayılarının sayıldığı kayıtlar: rapordaki (filtre varsa filtreye uyan) kayıtlar;
    /// canlı izlemenin zaman penceresinde okunan bütün kayıtlar.
    pub kayit_sayisi: usize,
}

impl SaatDilimiOzeti {
    /// Metin ve Markdown'daki açıklaması:
    /// "+03:00 (--saat-dilimi); 1534597 kayıt +00:00 diliminden çevrildi"
    pub fn aciklama(&self) -> String {
        let ingilizce = lang::current() == Lang::En;
        let mut parcalar = vec![if self.verildi {
            format!("{} ({})", self.dilim, lang::option_name("--saat-dilimi"))
        } else {
            self.dilim.to_string()
        }];
        let sayilar = &self.sayilar;
        if sayilar.cevrilen > 0 {
            let dilimler: Vec<String> = sayilar
                .cevrilen_dilimler
                .iter()
                .map(ToString::to_string)
                .collect();
            let cevrilen = lang::counted(sayilar.cevrilen, "kayıt", "record", "records");
            parcalar.push(match (dilimler.as_slice(), ingilizce) {
                ([dilim], false) => format!("{cevrilen} {dilim} diliminden çevrildi"),
                ([dilim], true) => format!("{cevrilen} converted from {dilim}"),
                (_, false) => format!(
                    "{cevrilen} başka dilimlerden çevrildi ({})",
                    liste_yaz(&dilimler, 3)
                ),
                (_, true) => format!(
                    "{cevrilen} converted from other time zones ({})",
                    liste_yaz(&dilimler, 3)
                ),
            });
        }
        if sayilar.yazilmamis > 0 {
            parcalar.push(match (sayilar.yazilmamis == self.kayit_sayisi, ingilizce) {
                (true, false) => {
                    "kayıtlarda saat dilimi yazılı değil, zamanlar logdaki gibi".to_string()
                }
                (true, true) => "the records have no time zone; times as in the log".to_string(),
                (false, false) => format!(
                    "{} kaydın saat dilimi yazılmamış, bu dilimde sayıldı",
                    sayilar.yazilmamis
                ),
                (false, true) => format!(
                    "{} without a time zone, counted in this one",
                    lang::counted(sayilar.yazilmamis, "kayıt", "record", "records")
                ),
            });
        }
        parcalar.join("; ")
    }
}

/// Saat dilimlerinin listesi: "a", "a ve b", "a, b ve c". `sinir`'dan fazla öge varsa ilk
/// `sinir` tanesi ve kalanların sayısı: "a, b, c ve 2 dilim daha" ("a, b, c and 2 more").
/// Yalnızca bir öge fazlaysa o da yazılır; "1 dilim daha" demek onu yazmaktan uzundur.
fn liste_yaz(ogeler: &[String], sinir: usize) -> String {
    if ogeler.len() > sinir + 1 {
        let kalan = ogeler.len() - sinir;
        match lang::current() {
            Lang::Tr => format!("{} ve {kalan} dilim daha", ogeler[..sinir].join(", ")),
            Lang::En => format!("{} and {kalan} more", ogeler[..sinir].join(", ")),
        }
    } else {
        lang::list(ogeler)
    }
}

/// Raporun bütün bilgileri. Bir kez hesaplanır; metin, JSON, Markdown ve HTML çıktıları
/// aynı özeti yazar. Böylece bütün biçimlerdeki sayılar aynıdır.
pub struct Ozet {
    /// Dosyanın yolu, ekranda gösterileceği haliyle.
    pub dosya: String,
    /// Birden çok dosya okunduysa hepsi, okundukları sırada; tek dosyada boş.
    pub dosyalar: Vec<DosyaOzeti>,
    /// Dosyanın satır ve kayıt sayıları; filtre verilse de dosyanın tamamınındır.
    pub satir_sayisi: usize,
    pub kayit_sayisi: usize,
    pub devam_satiri_sayisi: usize,
    pub yetim_satir_sayisi: usize,
    /// Filtre verildiyse açıklaması; özetin geri kalanı yalnızca filtreye uyan kayıtlardandır.
    pub filtre: Option<FiltreOzeti>,
    /// En eski ve en yeni kaydın zamanı, raporun saat diliminde; hiç kayıt yoksa None.
    pub zaman_araligi: Option<(DateTime, DateTime)>,
    /// Raporun saat dilimi; logda saat dilimi yazılmamışsa ve verilmediyse None.
    pub saat_dilimi: Option<SaatDilimiOzeti>,
    /// Her seviyeden kaç kayıt var; en önemli seviye başta.
    pub seviyeler: Vec<(Seviye, usize)>,
    pub analiz: KalipAnalizi,
    /// `--karsilastir` verildiyse logun iki yarısının karşılaştırması.
    pub karsilastirma: Option<Karsilastirma>,
    /// `--ani-artis` verildiyse kalıpların ani artışları.
    pub ani_artislar: Option<AniArtislar>,
    /// `--duzenli` verildiyse düzenli tekrarlayan hatalar.
    pub duzenliler: Option<Duzenliler>,
    /// `--kalite` verildiyse logda yazmayanlar ve logun kapsamı.
    pub kalite: Option<Kalite>,
    /// Her düzeltilme zamanından (`RaporAyarlari::duzeltilmeler`) beri görülmeyen satırlar; log o zamandan
    /// sonrasını içermiyorsa yoktur. Satırlara işaretleriyle birlikte konur (`isaretle`).
    pub susanlar: Vec<Susanlar>,
    /// `--hafiza` verildiyse önceki raporlarla karşılaştırma; özet çıkarıldıktan sonra konur.
    pub hafiza: Option<HafizaOzeti>,
    pub ayarlar: RaporAyarlari,
    /// Logda adıyla geçen gizli değerler (`ogrenme`): yukarıdaki metinlerde gizlendiler. Sonradan
    /// konacak adlar ve hafıza için de gerekir.
    pub gizleyici: Option<Arc<Gizleyici>>,
}

/// Birden çok dosya okunduysa her birinin payı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DosyaOzeti {
    /// Dosyanın yolu, ekranda gösterileceği haliyle.
    pub ad: String,
    pub sayilar: SatirSayilari,
}

impl Ozet {
    /// Deponun özeti. `dosya`: dosyanın ekranda gösterilecek yolu. `ornekler`: bir örnek mesaj
    /// depoda yoksa (ani artışlar, ikinci kümeleme turunda bölünen alt gruplar) girdiyi yeniden
    /// okuyan kaynak.
    ///
    /// Karşılaştırma noktası logun dışındaysa (ör. bütün kayıtlardan önce) özet çıkarılamaz.
    pub fn hesapla(
        dosya: String,
        depo: &mut Depo,
        ayarlar: &RaporAyarlari,
        ornekler: &mut dyn OrnekKaynagi,
    ) -> Result<Ozet, OzetHatasi> {
        depo.ornekleri_tamamla(ornekler)
            .map_err(OzetHatasi::Okuma)?;
        let depo = &*depo;
        let analiz = kaliplari_cikar(depo, ayarlar);
        // Option<Result<K, H>> → Result<Option<K>, H>: `transpose`. Böylece `?` yalnızca
        // karşılaştırma istendiyse ve başarısız olduysa erken döner.
        let karsilastirma = (ayarlar.karsilastir.as_ref())
            .and_then(Nokta::cozulmus)
            .map(|(nokta, gecis)| Karsilastirma::hesapla(depo, &analiz, nokta, gecis))
            .transpose()
            .map_err(OzetHatasi::Karsilastirma)?;
        // Log kısaysa ani artış bölümü bunu söyler; yalnızca örnekler için girdi yeniden
        // okunamazsa başarısız olur
        let ani_artislar = ayarlar
            .ani_artis
            .map(|dakika| AniArtislar::hesapla(depo, &analiz, dakika, ornekler))
            .transpose()
            .map_err(OzetHatasi::Okuma)?;
        let duzenliler = (ayarlar.duzenli).then(|| Duzenliler::hesapla(depo, &analiz));
        let kalite = (ayarlar.kalite).then(|| Kalite::hesapla(depo, &analiz, ayarlar));
        let susanlar = Susanlar::hesapla(depo, &analiz, &ayarlar.duzeltilmeler);
        let sayilar = depo.sayilar();
        let mut ozet = Ozet {
            dosya,
            dosyalar: Vec::new(),
            satir_sayisi: sayilar.satir,
            kayit_sayisi: sayilar.kayit,
            devam_satiri_sayisi: sayilar.devam,
            yetim_satir_sayisi: sayilar.yetim,
            filtre: depo.filtre().map(|cozulmus| FiltreOzeti {
                seviye: ayarlar.filtre.seviye,
                baslangic: cozulmus.baslangic(),
                bitis: cozulmus.bitis(),
                son: ayarlar.filtre.son,
                kayit_sayisi: depo.kayit_sayisi(),
            }),
            zaman_araligi: depo.zaman_araligi(),
            saat_dilimi: depo.saat_dilimi().map(|dilim| SaatDilimiOzeti {
                dilim,
                verildi: depo.saat_dilimi_verildi(),
                sayilar: depo.dilim_sayilari().clone(),
                kayit_sayisi: depo.dilim_kapsami(),
            }),
            seviyeler: depo.seviye_sayilari(),
            analiz,
            karsilastirma,
            ani_artislar,
            duzenliler,
            kalite,
            susanlar,
            hafiza: None,
            ayarlar: ayarlar.clone(),
            gizleyici: depo.gizleyici(),
        };
        ozet.ogrenilenleri_gizle();
        Ok(ozet)
    }

    /// Öğrenilen gizli değerleri logdan gelen bütün metinlerde gizler. Hesap bitmiştir: satırlar,
    /// sayıları ve sıraları değişmez.
    fn ogrenilenleri_gizle(&mut self) {
        let Some(gizleyici) = &self.gizleyici else {
            return;
        };
        let yalin = |metin: &str| gizleyici.gizle(metin);
        self.dosya = yalin(&self.dosya);
        for satir in &mut self.analiz.satirlar {
            satir.gizle(gizleyici);
        }
        for artis in (self.ani_artislar.iter_mut()).flat_map(|artislar| &mut artislar.artislar) {
            artis.ornek = yalin(&artis.ornek);
        }
        let gecis = self.karsilastirma.as_mut().and_then(|k| k.gecis.as_mut());
        if let Some(gecis) = gecis {
            gecis.gizle(yalin);
        }
        // Önerilen komut: içinde değer geçen bir ad gizlenirse komut çalışmaz, yazılmaz
        let degeri_var = |cagri: &mut Arc<Cagri>| cagri.geciyor(|metin| yalin(metin) != metin);
        self.ayarlar.cagri.take_if(degeri_var);
    }

    /// Raporda yazacak dosya adını değiştirir.
    pub fn dosyayi_koy(&mut self, ad: String) {
        self.dosya = match &self.gizleyici {
            Some(gizleyici) => gizleyici.gizle(&ad),
            None => ad,
        };
    }

    /// Okunan dosyaları ve her satırın kayıtlarının hangilerinden geldiğini koyar.
    pub fn dosyalari_koy(&mut self, dosyalar: Vec<DosyaOzeti>, paylar: &DosyaPaylari) {
        let analiz = &mut self.analiz;
        let paylar = paylar.satirlara(&analiz.alt_grup_satiri, analiz.satirlar.len());
        for (satir, paylar) in analiz.satirlar.iter_mut().zip(paylar) {
            satir.dosyalar.paylar = paylar;
        }
        self.dosyalar = dosyalar;
        self.dosya_adlari_degisti();
    }

    /// `dosyalar`daki adlar değişti: satırlar da yenilerini yazsın.
    pub fn dosya_adlari_degisti(&mut self) {
        if let Some(gizleyici) = &self.gizleyici {
            for dosya in &mut self.dosyalar {
                dosya.ad = gizleyici.gizle(&dosya.ad);
            }
        }
        let adlar = Arc::new(DosyaAdlari::yeni(&self.dosyalar));
        for satir in &mut self.analiz.satirlar {
            satir.dosyalar.adlar = Arc::clone(&adlar);
        }
    }

    /// Satırlara hafızadaki işaretlerini koyar. Bilinenler ve düzeltilenler, kendi aralarındaki
    /// sıraları bozulmadan tablonun sonuna geçer.
    pub fn isaretle(&mut self, mut isaretler: Vec<Option<SatirIsareti>>) {
        let susanlar = std::mem::take(&mut self.susanlar);
        for (satir, isaret) in isaretler.iter_mut().enumerate() {
            let Some(isaret) = isaret else { continue };
            let susanlar = susanlar.iter().find(|susanlar| susanlar.an == isaret.zaman);
            isaret.guclu = susanlar.map(|susanlar| susanlar.guclu.binary_search(&satir).is_ok());
        }
        let sona = |isaret: &Option<SatirIsareti>| isaret.is_some_and(SatirIsareti::sona);
        let (sonda, basta): (Vec<usize>, Vec<usize>) =
            (0..isaretler.len()).partition(|&sira| sona(&isaretler[sira]));
        // Satırın eski sırası → yenisi
        let mut yeri = vec![0; isaretler.len()];
        for (yeni, eski) in basta.into_iter().chain(sonda).enumerate() {
            yeri[eski] = yeni;
        }
        let satirlar = std::mem::take(&mut self.analiz.satirlar);
        let mut sirali: Vec<(usize, KalipSatiri)> = (yeri.iter().copied().zip(satirlar))
            .zip(isaretler)
            .map(|((yer, satir), isaret)| (yer, KalipSatiri { isaret, ..satir }))
            .collect();
        sirali.sort_by_key(|&(yer, _)| yer);
        self.analiz.satirlar = sirali.into_iter().map(|(_, satir)| satir).collect();
        for satir in &mut self.analiz.alt_grup_satiri {
            *satir = yeri[*satir];
        }
        if let Some(Karsilastirma {
            yeni,
            kaybolan,
            artan,
            azalan,
            ..
        }) = &mut self.karsilastirma
        {
            for degisim in [yeni, kaybolan, artan, azalan].into_iter().flatten() {
                degisim.satir = yeri[degisim.satir];
            }
        }
        for artis in (self.ani_artislar.iter_mut()).flat_map(|artislar| &mut artislar.artislar) {
            artis.satir = yeri[artis.satir];
        }
        if let Some(Duzenliler { hatalar, .. }) = &mut self.duzenliler {
            for hata in &mut *hatalar {
                hata.satir = yeri[hata.satir];
            }
            hatalar.sort_unstable_by_key(|hata| hata.satir);
        }
    }

    /// Tabloda zamanların nasıl gösterileceği: bütün kayıtlar aynı gündeyse saat yeter, aynı
    /// yıldaysa ay ve gün de, birden çok yıla yayılıyorsa yıl da gösterilir.
    pub fn zaman_gosterimi(&self) -> ZamanGosterimi {
        match self.zaman_araligi {
            Some((en_eski, en_yeni)) if en_eski.same_day(en_yeni) => ZamanGosterimi::Saat,
            Some((en_eski, en_yeni)) if !en_eski.same_year(en_yeni) => ZamanGosterimi::Tarih,
            _ => ZamanGosterimi::AyGun,
        }
    }

    /// Bir listenin gösterilecek kısmı: en fazla `--ilk` kadarı (`--hepsi` ile hepsi).
    ///
    /// Genel (generic) bir metottur: `T` kalıp satırı da olabilir, karşılaştırmadaki bir
    /// değişim de. Dönen dilim `self`'ten değil listeden ödünç alındığı için yaşam süresi
    /// (`'b`) açıkça yazılır; yazılmasa derleyici onu `&self`'e bağlardı.
    pub fn sinirla<'b, T>(&self, liste: &'b [T]) -> &'b [T] {
        // None (--hepsi): sınır yok
        let sinir = self.ayarlar.ilk.unwrap_or(usize::MAX);
        &liste[..liste.len().min(sinir)]
    }

    /// `--ilk` sınırı yüzünden listenin dışarıda kalan kısmının uzunluğu.
    pub fn disarida_kalan<T>(&self, liste: &[T]) -> usize {
        liste.len() - self.sinirla(liste).len()
    }

    /// Tabloda gösterilecek satırlar: en fazla `--ilk` kadar.
    pub fn gosterilecek_satirlar(&self) -> &[KalipSatiri] {
        self.sinirla(&self.analiz.satirlar)
    }

    /// `--ilk` sınırı yüzünden gösterilmeyen satır sayısı.
    pub fn gosterilmeyen(&self) -> usize {
        self.disarida_kalan(&self.analiz.satirlar)
    }

    /// Kalıp çıkarmanın adımları tek cümlede: "45 farklı mesaj → maskeleyince 27 → ..."
    /// Farklı mesaj sayısı bir tahminse önünde ≈ yazar.
    pub fn kalip_cumlesi(&self) -> String {
        let analiz = &self.analiz;
        let isaret = |yaklasik| if yaklasik { "≈" } else { "" };
        let yaklasik = isaret(analiz.ham_mesaj_yaklasik);
        let maskeli = format!(
            "{}{}",
            isaret(analiz.maskeli_mesaj_yaklasik),
            analiz.maskeli_mesaj_sayisi
        );
        let esik = ondalik(self.ayarlar.drain.similarity_threshold);
        match lang::current() {
            Lang::Tr => format!(
                "{yaklasik}{} farklı mesaj → maskeleyince {maskeli} → Drain ile {} kalıp (eşik {esik}) → parmak iziyle {} grup",
                analiz.ham_mesaj_sayisi,
                analiz.kalip_sayisi,
                analiz.satirlar.len()
            ),
            Lang::En => format!(
                "{yaklasik}{} → {maskeli} after masking → {} (threshold {esik}) → {} by fingerprint",
                lang::counted(
                    analiz.ham_mesaj_sayisi,
                    "",
                    "distinct message",
                    "distinct messages"
                ),
                lang::counted(analiz.kalip_sayisi, "", "Drain pattern", "Drain patterns"),
                lang::counted(analiz.satirlar.len(), "", "group", "groups")
            ),
        }
    }
}

/// Güvenli raporun başındaki açıklama: `<*>`ın ve numaralı adların ne olduğu.
pub fn guvenli_aciklamasi() -> &'static str {
    lang::pick(
        "yalnızca bilinen kelimeler; öteki her şey <*>, dosya ve sınıflar numaralı",
        "only known words; everything else is <*>, files and classes are numbered",
    )
}

/// Karışık satırlar varsa raporun başındaki açıklama.
pub fn karisik_aciklamasi(karisiklar: Karisiklar) -> String {
    let Karisiklar { satir, kayit } = karisiklar;
    match lang::current() {
        Lang::Tr => format!(
            "{satir} satırda {kayit} kayıt; çok fazla farklı mesaj olduğu için toplandılar, aynı hata olmayabilirler"
        ),
        Lang::En => format!(
            "{} in {}; put together because there were too many different messages, they may not be the same error",
            lang::counted(kayit, "", "record", "records"),
            lang::counted(satir, "", "row", "rows")
        ),
    }
}

/// Karışık bir satırın kendi açıklaması.
pub fn karisik_notu() -> &'static str {
    lang::pick(
        "birbirinden farklı mesajlar, tek bir hata olmayabilir",
        "different messages, may not be one error",
    )
}

/// Karışık satır açıklamasının etiketi: `karışık: birbirinden...`.
pub fn karisik_etiketi() -> &'static str {
    lang::pick("karışık", "mixed")
}

/// `<OTHER>` satırındaki mesaj türlerinin etiketi: `içinde: Kupon <*> geçersiz (ERROR, 3 kayıt)`.
pub fn tanik_etiketi() -> &'static str {
    lang::pick("içinde", "includes")
}

/// Türün mesajından sonra yazılanlar: seviyesi, kısa sınıf adı ve sayısı.
pub fn tanik_notu(tanik: &Tanik) -> String {
    let sayi = match lang::current() {
        Lang::Tr => format!("{} kayıt", tanik.adet),
        Lang::En => lang::counted(tanik.adet, "", "record", "records"),
    };
    let en_az = match tanik.tam {
        true => "",
        false => lang::pick("en az ", "at least "),
    };
    let sinif = tanik.sinif.as_deref().map(|sinif| {
        let kisa = sinif.rsplit('\\').next().unwrap_or(sinif);
        format!("{}, ", gorunur(kisa))
    });
    let sinif = sinif.unwrap_or_default();
    format!("{}, {sinif}{en_az}{sayi}", tanik.seviye.ad())
}

/// Bellek sınırına ulaşıldığında raporun başındaki açıklama.
pub fn bellek_aciklamasi(eksikler: &EksikKayitlar) -> String {
    let EksikKayitlar { degersiz, diger } = *eksikler;
    let mut parcalar = Vec::new();
    if degersiz > 0 {
        parcalar.push(match lang::current() {
            Lang::Tr => format!("{degersiz} kaydın değerleri listelenmedi"),
            Lang::En => format!(
                "the values of {} are not listed",
                lang::counted(degersiz, "", "record", "records")
            ),
        });
    }
    if diger > 0 {
        parcalar.push(match lang::current() {
            Lang::Tr => format!("{diger} kayıt <DIGER> satırında"),
            Lang::En => format!(
                "{} in the <OTHER> row",
                lang::counted(diger, "", "record", "records")
            ),
        });
    }
    format!(
        "{}: {}; {}",
        lang::pick("ulaşıldı", "reached"),
        parcalar.join(", "),
        lang::pick("kayıt sayıları tamdır", "the record counts are exact")
    )
}

/// Özeti terminal için düz metin olarak yazar: ekrana (stdout) ya da testlerde bir bayt dizisine.
///
/// Logdan ve dosya adından gelen her metin `gorunur`dan geçer. Sayılar, seviye adları ve
/// (biçimi denetlenmiş) zamanlar kontrol karakteri içeremez.
pub fn metin_yaz(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    writeln!(
        cikti,
        "{}: {}",
        gorunur(&ozet.dosya),
        lang::counted(ozet.satir_sayisi, "satır", "line", "lines")
    )?;
    // Etiketler 14 karakter genişliğinde: iki nokta alt alta gelsin
    let etiket = |tr, en| format!("  {:<14}: ", lang::pick(tr, en));
    writeln!(cikti, "{}{}", etiket("Kayıt", "Records"), ozet.kayit_sayisi)?;
    writeln!(
        cikti,
        "{}{}",
        etiket("Devam satırı", "Continuations"),
        ozet.devam_satiri_sayisi
    )?;
    writeln!(
        cikti,
        "{}{}",
        etiket("Yetim satır", "Orphan lines"),
        ozet.yetim_satir_sayisi
    )?;
    if let Some(filtre) = &ozet.filtre {
        writeln!(cikti, "{}{}", etiket("Filtre", "Filter"), filtre.aciklama())?;
    }
    if ozet.ayarlar.guvenli {
        writeln!(
            cikti,
            "{}{}",
            etiket("Güvenli", "Safe"),
            guvenli_aciklamasi()
        )?;
    }
    if let Some(eksikler) = &ozet.analiz.eksikler {
        writeln!(
            cikti,
            "{}{}",
            etiket("Bellek sınırı", "Memory limit"),
            bellek_aciklamasi(eksikler)
        )?;
    }
    if let Some(karisiklar) = ozet.analiz.karisiklar() {
        writeln!(
            cikti,
            "{}{}",
            etiket("Karışık", "Mixed"),
            karisik_aciklamasi(karisiklar)
        )?;
    }
    if let Some(gorunmeyenler) = &ozet.analiz.gorunmeyenler {
        writeln!(
            cikti,
            "{}{}",
            etiket("Uyarı", "Warning"),
            gorunmeyenler.cumlesi()
        )?;
        for Oneri { once, kod, sonra } in gorunmeyenler.oneriler(
            ozet.ayarlar.cagri.as_deref(),
            ozet.ayarlar.ayri_yaz.is_some(),
        ) {
            // Değerlerin sütununda; komut tek satırdadır, olduğu gibi kopyalanabilsin
            let kod = kod.unwrap_or_default();
            writeln!(cikti, "{:18}{once}{kod}{sonra}", "")?;
        }
    }
    if let Some((en_eski, en_yeni)) = &ozet.zaman_araligi {
        writeln!(
            cikti,
            "{}{en_eski} → {en_yeni}",
            etiket("Zaman aralığı", "Time range")
        )?;
    }
    if let Some(dilim) = &ozet.saat_dilimi {
        writeln!(
            cikti,
            "{}{}",
            etiket("Saat dilimi", "Time zone"),
            dilim.aciklama()
        )?;
    }
    if !ozet.dosyalar.is_empty() {
        dosyalari_yaz(cikti, ozet)?;
    }

    writeln!(cikti)?;
    writeln!(cikti, "{}", lang::pick("Seviyeler:", "Levels:"))?;
    // Sayılar sağa yaslanır; sütun en az 4, en uzun sayı kadar geniştir
    let genislik = ozet
        .seviyeler
        .iter()
        .map(|(_, adet)| adet.to_string().len())
        .fold(4, usize::max);
    for (seviye, adet) in &ozet.seviyeler {
        writeln!(cikti, "  {:<10}{adet:>genislik$}", seviye.ad())?;
    }

    writeln!(cikti)?;
    writeln!(
        cikti,
        "{} {}",
        lang::pick("Kalıplar:", "Patterns:"),
        ozet.kalip_cumlesi()
    )?;

    let satirlar = ozet.gosterilecek_satirlar();
    let gosterim = ozet.zaman_gosterimi();
    if !satirlar.is_empty() {
        let hucreler: Vec<[String; 1]> = satirlar
            .iter()
            .map(|satir| [satir.adet.to_string()])
            .collect();
        let (baslik, sayilar) = sayi_sutunlari([lang::pick("adet", "count")], &hucreler);
        baslik_yaz(cikti, &baslik, gosterim)?;
        for (satir, sayilar) in satirlar.iter().zip(&sayilar) {
            satir_yaz(
                cikti,
                sayilar,
                satir,
                &Hucreler::satirdan(satir),
                None,
                gosterim,
            )?;
        }
        gizlenen_yaz(cikti, ozet.gosterilmeyen())?;
    }

    if let Some(karsilastirma) = &ozet.karsilastirma {
        karsilastirma_yaz(cikti, ozet, karsilastirma, gosterim)?;
    }
    if let Some(ani_artislar) = &ozet.ani_artislar {
        ani_artis_yaz(cikti, ozet, ani_artislar, gosterim)?;
    }
    if let Some(duzenliler) = &ozet.duzenliler {
        duzenli_yaz(cikti, ozet, duzenliler, gosterim)?;
    }
    if let Some(hafiza) = &ozet.hafiza {
        hafiza_yaz(cikti, ozet, hafiza, gosterim)?;
    }
    if let Some(kalite) = &ozet.kalite {
        let (baslik, satirlar) = kalite.bolum();
        writeln!(cikti, "\n{baslik}")?;
        for satir in satirlar {
            writeln!(cikti, "  {}\n      {}", satir.baslik, satir.aciklama)?;
        }
    }
    Ok(())
}

/// Okunan dosyaların tablosu: satır ve kayıt sayıları, adları.
fn dosyalari_yaz(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    writeln!(cikti)?;
    writeln!(cikti, "{}", lang::pick("Dosyalar:", "Files:"))?;
    let dosyalar = ozet.sinirla(&ozet.dosyalar);
    let hucreler: Vec<[String; 2]> = dosyalar
        .iter()
        .map(|dosya| [dosya.sayilar.satir, dosya.sayilar.kayit].map(|sayi| sayi.to_string()))
        .collect();
    let basliklar = lang::pick(["satır", "kayıt"], ["lines", "records"]);
    let (baslik, sayilar) = sayi_sutunlari(basliklar, &hucreler);
    writeln!(cikti, "  {baslik}  {}", lang::pick("dosya", "file"))?;
    for (dosya, sayilar) in dosyalar.iter().zip(&sayilar) {
        writeln!(cikti, "  {sayilar}  {}", gorunur(&dosya.ad))?;
    }
    gizlenen_yaz(cikti, ozet.disarida_kalan(&ozet.dosyalar))
}

/// Hafıza bölümü: kaç grup biliniyordu ve hangileri ilk kez görüldü.
fn hafiza_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    hafiza: &HafizaOzeti,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    writeln!(cikti)?;
    writeln!(cikti, "{}", hafiza.basligi(&gorunur(&hafiza.dosya)))?;
    if let Some(cumle) = hafiza.isaret_cumlesi() {
        writeln!(cikti, "{cumle}")?;
    }
    for (baslik, liste) in hafiza.listeler() {
        writeln!(cikti)?;
        hafiza_listesi_yaz(cikti, ozet, baslik, liste, gosterim)?;
    }
    Ok(())
}

/// Hafıza bölümünün bir listesi: başlığı ve satırları.
fn hafiza_listesi_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    baslik: &str,
    liste: &[usize],
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    if liste.is_empty() {
        return writeln!(cikti, "{baslik}: {}", lang::pick("yok", "none"));
    }
    writeln!(cikti, "{baslik}: {}", liste.len())?;
    let satirlar: Vec<&KalipSatiri> = ozet
        .sinirla(liste)
        .iter()
        .map(|&sira| &ozet.analiz.satirlar[sira])
        .collect();
    let hucreler: Vec<[String; 1]> = satirlar
        .iter()
        .map(|satir| [satir.adet.to_string()])
        .collect();
    let (baslik, sayilar) = sayi_sutunlari([lang::pick("adet", "count")], &hucreler);
    baslik_yaz(cikti, &baslik, gosterim)?;
    for (satir, sayilar) in satirlar.into_iter().zip(&sayilar) {
        let hucreler = Hucreler::satirdan(satir);
        satir_yaz(cikti, sayilar, satir, &hucreler, None, gosterim)?;
    }
    gizlenen_yaz(cikti, ozet.disarida_kalan(liste))
}

/// Karşılaştırma bölümü: iki yarının özeti, sonra yeni çıkan, kaybolan, artan ve azalan kalıplar.
fn karsilastirma_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    karsilastirma: &Karsilastirma,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    writeln!(cikti)?;
    writeln!(cikti, "{}", karsilastirma_basligi(karsilastirma))?;
    let klasor = (karsilastirma.gecis.as_ref()).and_then(|gecis| gecis.klasor.as_deref());
    if let Some(klasor) = klasor {
        let ad = lang::pick("klasör", "folder");
        writeln!(cikti, "  {ad:<6}: {}", gorunur(klasor))?;
    }
    let yarilar = [
        (lang::pick("önce", "before"), &karsilastirma.once),
        (lang::pick("sonra", "after"), &karsilastirma.sonra),
    ];
    for (sira, (ad, pencere)) in yarilar.into_iter().enumerate() {
        if sira == 1
            && let Some(arada) = arada_metni(karsilastirma)
        {
            writeln!(cikti, "  {:<6}: {arada}", lang::pick("arada", "gap"))?;
        }
        let saatlik = ondalik_kisa(pencere.saatlik(pencere.kayit_sayisi));
        let (bas, bit) = (
            zaman_goster(pencere.baslangic, gosterim),
            zaman_goster(pencere.bitis, gosterim),
        );
        let sure = format_duration(pencere.saniye);
        let sayi = pencere.kayit_sayisi;
        match lang::current() {
            Lang::Tr => writeln!(
                cikti,
                "  {ad:<6}: {bas} → {bit}   {sure:<11}{sayi:>5} kayıt, saatte {saatlik}"
            )?,
            Lang::En => writeln!(
                cikti,
                "  {ad:<6}: {bas} → {bit}   {sure:<11}{sayi:>5} {}, {saatlik} per hour",
                if sayi == 1 { "record" } else { "records" }
            )?,
        }
    }
    for cumle in [
        suren_cumlesi(karsilastirma),
        genel_degisim_cumlesi(karsilastirma),
    ]
    .into_iter()
    .flatten()
    {
        writeln!(cikti, "  {cumle}")?;
    }

    for (baslik, degisimler) in karsilastirma_bolumleri(karsilastirma) {
        writeln!(cikti)?;
        writeln!(cikti, "{baslik}: {}", degisim_sayisi(degisimler))?;
        if degisimler.is_empty() {
            continue;
        }
        let gosterilenler = ozet.sinirla(degisimler);
        let hucreler: Vec<[String; 2]> = gosterilenler
            .iter()
            .map(|degisim| [degisim.once.to_string(), degisim.sonra.to_string()])
            .collect();
        let (sutun_basligi, sayilar) = sayi_sutunlari(
            [lang::pick("önce", "before"), lang::pick("sonra", "after")],
            &hucreler,
        );
        baslik_yaz(cikti, &sutun_basligi, gosterim)?;
        for (degisim, sayilar) in gosterilenler.iter().zip(&sayilar) {
            let satir = &ozet.analiz.satirlar[degisim.satir];
            // Artan ve azalanlarda sıklığın nasıl değiştiği, ötekilerde kanıtın gücü de yazılır
            let etiket = match degisim.dolu {
                Some(_) => lang::pick("kanıt", "evidence"),
                None if degisim.kat < 1.0 => lang::pick("azalış", "decrease"),
                None => lang::pick("artış", "increase"),
            };
            let aciklama = format!("{etiket}: {}", kanit_metni(degisim, karsilastirma));
            satir_yaz(
                cikti,
                sayilar,
                satir,
                &Hucreler::satirdan(satir),
                Some(&aciklama),
                gosterim,
            )?;
        }
        gizlenen_yaz(cikti, ozet.disarida_kalan(degisimler))?;
    }
    Ok(())
}

/// Karşılaştırma bölümünün başlığı: "Karşılaştırma: 2026-10-24 15:00:00 öncesi ve sonrası", bir geçişte
/// "Karşılaştırma: sürüm 41 → 42". Metin, Markdown ve HTML aynı başlığı kullanır.
pub fn karsilastirma_basligi(karsilastirma: &Karsilastirma) -> String {
    format!(
        "{}: {}",
        lang::pick("Karşılaştırma", "Comparison"),
        karsilastirilan(karsilastirma)
    )
}

/// Neyin iki yanı karşılaştırıldı: "2026-10-24 15:00:00 öncesi ve sonrası", "sürüm 41 → 42".
fn karsilastirilan(karsilastirma: &Karsilastirma) -> String {
    let nokta = karsilastirma.nokta;
    match (&karsilastirma.gecis, lang::current()) {
        (None, Lang::Tr) => format!("{nokta} öncesi ve sonrası"),
        (None, Lang::En) => format!("before and after {nokta}"),
        (Some(gecis), Lang::Tr) => format!("sürüm {} → {}", gecis.eski, gecis.yeni),
        (Some(gecis), Lang::En) => format!("release {} → {}", gecis.eski, gecis.yeni),
    }
}

/// Bir değişim, bölümünden ayrı yazıldığında: "sürüm 41 → 42, önce 0, sonra 12 kayıt; kanıt: güçlü (40
/// zaman diliminin 11 tanesinde görüldü)".
pub fn degisim_metni(degisim: &Degisim, karsilastirma: &Karsilastirma) -> String {
    let (once, sonra) = (degisim.once, degisim.sonra);
    let adetler = match lang::current() {
        Lang::Tr => format!("önce {once}, sonra {sonra} kayıt"),
        Lang::En => format!(
            "{} before, {sonra} after",
            lang::counted(once, "", "record", "records")
        ),
    };
    // İki yarıda da görülenlerinki kanıttan söz eden bir cümledir
    let etiket = match degisim.dolu {
        Some(_) => lang::pick("kanıt: ", "evidence: "),
        None => "",
    };
    format!(
        "{}, {adetler}; {etiket}{}",
        karsilastirilan(karsilastirma),
        kanit_metni(degisim, karsilastirma)
    )
}

/// Bir geçişin iki yanı arasında kalan kayıtlar: "2 kayıt sayılmadı; hangi sürümün yazdığı
/// bilinmiyor". Yoksa None.
pub fn arada_metni(karsilastirma: &Karsilastirma) -> Option<String> {
    let arada = karsilastirma.arada;
    (arada > 0).then(|| match lang::current() {
        Lang::Tr => format!("{arada} kayıt sayılmadı; hangi sürümün yazdığı bilinmiyor"),
        Lang::En => format!(
            "{} not counted; which release wrote {} is not known",
            lang::counted(arada, "", "record", "records"),
            if arada == 1 { "it" } else { "them" }
        ),
    })
}

/// Yalnızca bir yarıda görülen bir kalıbın arada kalan kayıtları: "arada 2 kez"; yoksa boş.
pub fn arada_kez(degisim: &Degisim) -> String {
    match (degisim.arada, lang::current()) {
        (0, _) => String::new(),
        (arada, Lang::Tr) => format!("arada {arada} kez"),
        (arada, Lang::En) => {
            format!("{} in the gap", lang::counted(arada, "", "time", "times"))
        }
    }
}

/// Yenisinin ilk kaydından sonra da yazan eski sürümler; yoksa None. Metin, Markdown ve HTML aynı cümleyi
/// kullanır.
pub fn suren_cumlesi(karsilastirma: &Karsilastirma) -> Option<String> {
    let gecis = karsilastirma.gecis.as_ref()?;
    let son = gecis.surenler.first()?.son;
    let mut adlar: Vec<String> = (gecis.surenler.iter().take(EN_COK_SUREN))
        .map(|Suren { ad, adet, son }| {
            let kayit = lang::counted(*adet, "kayıt", "record", "records");
            match lang::current() {
                Lang::Tr => format!("{ad} ({kayit}, sonuncusu {son})"),
                Lang::En => format!("{ad} ({kayit}, the last at {son})"),
            }
        })
        .collect();
    let kalan = gecis.surenler.len() - adlar.len();
    if kalan > 0 {
        adlar.push(match lang::current() {
            Lang::Tr => format!("{kalan} sürüm daha"),
            Lang::En => format!("{kalan} more"),
        });
    }
    let adlar = lang::list(&adlar);
    let uzun = son.epoch_seconds() - gecis.yeninin_ilki.epoch_seconds() > YOL_ONBELLEGI;
    Some(match lang::current() {
        Lang::Tr => {
            let neden = if uzun {
                " Yeniden başlatılmamış bir kuyruk işçisi ya da eski sürümde kalmış bir sunucu olabilir."
            } else {
                ""
            };
            format!("Eski sürüm yenisinden sonra da yazmış: {adlar}.{neden}")
        }
        Lang::En => {
            let neden = if uzun {
                " A queue worker may not have been restarted, or a server may still run it."
            } else {
                ""
            };
            format!("The old release still wrote after the new one: {adlar}.{neden}")
        }
    })
}

/// Kalıpların genelindeki değişim ve artanlara ya da azalanlara etkisi; yuvarlanınca 1 kat görünüyorsa
/// None. Metin, Markdown ve HTML aynı cümleyi kullanır.
pub fn genel_degisim_cumlesi(karsilastirma: &Karsilastirma) -> Option<String> {
    let genel = karsilastirma.genel;
    // Artış payın alt, azalış üst sınırındandır: en çok biri 1'den büyüktür
    let artti = genel.kat > 1.0;
    let (kat, gereken) = if artti {
        (genel.kat, genel.gereken_kat())
    } else {
        (genel.azalis, genel.gereken_azalis())
    };
    let kat = kat_yaz(kat);
    if kat == kat_yaz(1.0) {
        return None;
    }
    let esik = ondalik(ARTIS_KATI);
    let katildi = gereken > ARTIS_KATI;
    Some(match lang::current() {
        Lang::Tr => {
            let ne_zaman = if artti { "sonra" } else { "önce" };
            let neden = match (genel.trafik, artti) {
                (true, true) => ": trafik artmış",
                (true, false) => ": trafik azalmış",
                (false, _) => "",
            };
            let etki = match (katildi, artti) {
                (true, true) => format!("Artanlar bunun da en az {esik} katı artanlardır."),
                (true, false) => format!("Azalanlar bunun da en az {esik} katı azalanlardır."),
                (false, _) => {
                    "Trafiği gösterecek INFO kaydı az, nedeni bir olay da olabilir.".to_owned()
                }
            };
            format!("Kalıpların geneli {ne_zaman} {kat} sık{neden}. {etki}")
        }
        Lang::En => {
            let (fiil, yari) = if artti {
                ("are", "after")
            } else {
                ("were", "before")
            };
            let neden = match (genel.trafik, artti) {
                (true, true) => ": there is more traffic",
                (true, false) => ": there is less traffic now",
                (false, _) => "",
            };
            let etki = match (katildi, artti) {
                (true, true) => format!("The increased ones rose at least {esik}× beyond that."),
                (true, false) => format!("The decreased ones fell at least {esik}× beyond that."),
                (false, _) => {
                    "Too few INFO records show the traffic, the cause may be an incident."
                        .to_owned()
                }
            };
            format!("Patterns in general {fiil} {kat} as frequent {yari}{neden}. {etki}")
        }
    })
}

/// Bir bölümdeki değişimlerin sayısı: "yok" ya da "3 (1 güçlü)". Metin, Markdown ve HTML aynı sayıyı
/// kullanır.
pub fn degisim_sayisi(degisimler: &[Degisim]) -> String {
    if degisimler.is_empty() {
        return lang::pick("yok", "none").to_owned();
    }
    let sayi = degisimler.len();
    let guclu = degisimler.iter().filter(|degisim| degisim.guclu()).count();
    format!("{sayi} ({guclu} {})", lang::pick("güçlü", "strong"))
}

/// Bir değişimin yanına yazılan açıklama. İki yarıda da görülen kalıplarda sıklık ve kanıt: "saatte 0,1 →
/// 2,1 (15,4 kat); kanıtı zayıf (birkaç olaydan gelebilir)". Yalnızca birinde görülenlerde kanıt: "zayıf,
/// tesadüf olabilir (10 zaman diliminin 1 tanesinde görüldü)". İngilizcede "0.1 → 2.1 per hour (15.4×);
/// weak evidence (may be a few bursts)" ve "weak, may be chance (seen in 1 of 10 time slices)".
pub fn kanit_metni(degisim: &Degisim, karsilastirma: &Karsilastirma) -> String {
    let (once, sonra) = (&karsilastirma.once, &karsilastirma.sonra);
    let Some(dolu) = degisim.dolu else {
        let kanit = match degisim.kanit {
            Kanit::Guclu => lang::pick("kanıtı güçlü", "strong evidence"),
            Kanit::Tesaduf => lang::pick(
                "kanıtı zayıf (tesadüf olabilir)",
                "weak evidence (may be chance)",
            ),
            Kanit::Genel if degisim.kat > 1.0 => lang::pick(
                "kanıtı zayıf (genel artıştan olabilir)",
                "weak evidence (may be the general increase)",
            ),
            Kanit::Genel => lang::pick(
                "kanıtı zayıf (genel azalıştan olabilir)",
                "weak evidence (may be the general decrease)",
            ),
            Kanit::Olaylar => lang::pick(
                "kanıtı zayıf (birkaç olaydan gelebilir)",
                "weak evidence (may be a few bursts)",
            ),
        };
        return format!("{}; {kanit}", siklik_yaz(degisim, once, sonra));
    };
    let guc = if degisim.guclu() {
        lang::pick("güçlü", "strong")
    } else {
        lang::pick("zayıf, tesadüf olabilir", "weak, may be chance")
    };
    let arada = arada_kez(degisim);
    if (degisim.once, degisim.sonra) == (0, 0) {
        return format!("{guc} ({} {arada})", lang::pick("yalnızca", "only"));
    }
    let arada = if arada.is_empty() {
        arada
    } else {
        format!("; {arada}")
    };
    let dilim = if degisim.once == 0 {
        sonra.dilim_sayisi
    } else {
        once.dilim_sayisi
    };
    match lang::current() {
        Lang::Tr => format!("{guc} ({dilim} zaman diliminin {dolu} tanesinde görüldü{arada})"),
        Lang::En => format!(
            "{guc} (seen in {dolu} of {}{arada})",
            lang::counted(dilim, "", "time slice", "time slices")
        ),
    }
}

/// Karşılaştırmanın dört bölümü, başlıklarıyla. Metin, Markdown ve HTML aynı başlıkları kullanır.
pub fn karsilastirma_bolumleri(karsilastirma: &Karsilastirma) -> [(String, &[Degisim]); 4] {
    // Eşikler hesaplananlardır; metin onlarla çelişemez
    let kat = |gereken: f64| {
        if gereken > ARTIS_KATI {
            ondalik_kisa(gereken)
        } else {
            ondalik(ARTIS_KATI)
        }
    };
    let artis = kat(karsilastirma.genel.gereken_kat());
    let azalis = kat(karsilastirma.genel.gereken_azalis());
    let anlamlilik = lang::percent(&ondalik(ANLAMLILIK * 100.0));
    let ingilizce = lang::current() == Lang::En;
    [
        (
            lang::pick("Yeni çıkanlar (yalnızca sonra)", "New (only after)").to_string(),
            karsilastirma.yeni.as_slice(),
        ),
        (
            lang::pick("Kaybolanlar (yalnızca önce)", "Gone (only before)").to_string(),
            karsilastirma.kaybolan.as_slice(),
        ),
        (
            if ingilizce {
                format!("Increased (after ≥ {artis}× as frequent, chance < {anlamlilik})")
            } else {
                format!("Artanlar (sonra ≥ {artis} kat sık, tesadüf ihtimali < {anlamlilik})")
            },
            karsilastirma.artan.as_slice(),
        ),
        (
            if ingilizce {
                format!("Decreased (before ≥ {azalis}× as frequent, chance < {anlamlilik})")
            } else {
                format!("Azalanlar (önce ≥ {azalis} kat sık, tesadüf ihtimali < {anlamlilik})")
            },
            karsilastirma.azalan.as_slice(),
        ),
    ]
}

/// İki yarıda da görülen bir kalıbın sıklığı: "saatte 0,1 → 2,1 (15,4 kat)"; İngilizcede
/// "0.1 → 2.1 per hour (15.4×)". Azalanlarda da sık yarının ötekine oranı yazılır: "saatte 2,1 → 0,1
/// (15,4 kat)"
fn siklik_yaz(degisim: &Degisim, once: &Pencere, sonra: &Pencere) -> String {
    let (once, sonra, kat) = (
        ondalik_kisa(once.saatlik(degisim.once)),
        ondalik_kisa(sonra.saatlik(degisim.sonra)),
        kat_yaz(degisim.sik_kat()),
    );
    match lang::current() {
        Lang::Tr => format!("saatte {once} → {sonra} ({kat})"),
        Lang::En => format!("{once} → {sonra} per hour ({kat})"),
    }
}

/// Kaç kat: "15,4 kat"; İngilizcede "15.4×".
pub fn kat_yaz(kat: f64) -> String {
    match lang::current() {
        Lang::Tr => format!("{} kat", ondalik_kisa(kat)),
        Lang::En => format!("{}×", ondalik_kisa(kat)),
    }
}

/// Ani artış bölümü: puanı en yüksek olan artışlar. Satırın seviyesi, ilk ve son zamanı ve
/// örneği kalıbın değil, artışın kayıtlarındandır.
fn ani_artis_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    ani_artislar: &AniArtislar,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    writeln!(cikti)?;
    writeln!(cikti, "{}", ani_artis_basligi(ani_artislar))?;
    if ani_artislar.artislar.is_empty() {
        return Ok(());
    }
    let gosterilenler = ozet.sinirla(&ani_artislar.artislar);
    let hucreler: Vec<[String; 3]> = gosterilenler
        .iter()
        .map(|artis| {
            [
                artis.zirve_adet.to_string(),
                ondalik(artis.olagan),
                ondalik_kisa(artis.puan),
            ]
        })
        .collect();
    let (baslik, sayilar) = sayi_sutunlari(
        [
            lang::pick("zirve", "peak"),
            lang::pick("olağan", "usual"),
            lang::pick("puan", "score"),
        ],
        &hucreler,
    );
    baslik_yaz(cikti, &baslik, gosterim)?;
    for (artis, sayilar) in gosterilenler.iter().zip(&sayilar) {
        let aciklama = format!(
            "{}: {}; {}",
            lang::pick("artış", "spike"),
            ani_artis_aciklamasi(artis, gosterim),
            guven_metni(artis)
        );
        satir_yaz(
            cikti,
            sayilar,
            &ozet.analiz.satirlar[artis.satir],
            &Hucreler::artistan(artis),
            Some(&aciklama),
            gosterim,
        )?;
    }
    gizlenen_yaz(cikti, ozet.disarida_kalan(&ani_artislar.artislar))
}

/// Düzenli tekrarlayan hatalar bölümü: satırlar tablodaki sırayla, her birinin düzeniyle.
fn duzenli_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    duzenliler: &Duzenliler,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    writeln!(cikti)?;
    writeln!(cikti, "{}", duzenliler.basligi())?;
    if duzenliler.hatalar.is_empty() {
        return Ok(());
    }
    let gosterilenler = ozet.sinirla(&duzenliler.hatalar);
    let hucreler: Vec<[String; 1]> = gosterilenler
        .iter()
        .map(|hata| [hata.kayit.to_string()])
        .collect();
    let (baslik, sayilar) = sayi_sutunlari([lang::pick("adet", "count")], &hucreler);
    baslik_yaz(cikti, &baslik, gosterim)?;
    for (hata, sayilar) in gosterilenler.iter().zip(&sayilar) {
        let satir = &ozet.analiz.satirlar[hata.satir];
        let aciklama = format!("{}: {}", lang::pick("düzen", "schedule"), hata.aciklamasi());
        satir_yaz(
            cikti,
            sayilar,
            satir,
            &Hucreler::satirdan(satir),
            Some(&aciklama),
            gosterim,
        )?;
    }
    gizlenen_yaz(cikti, ozet.disarida_kalan(&duzenliler.hatalar))
}

/// Ani artış bölümünün başlığı; metin ve Markdown aynı başlığı kullanır. Eşikler sabitlerden
/// okunur:
/// "Ani artışlar (WARNING ve üstü, 10 dakikalık 59 dilim, puan > 3,5): 1 (1 güçlü)"; İngilizcede
/// "Spikes (WARNING and above, 59 slices of 10 min, score > 3.5): 1 (1 strong)"
pub fn ani_artis_basligi(ani_artislar: &AniArtislar) -> String {
    let seviye = EN_DUSUK_SEVIYE.ad();
    let dakika = ani_artislar.dilim_dakika;
    let dilim_sayisi = ani_artislar.dilim_sayisi;
    let esik = ondalik(ESIK);
    let ingilizce = lang::current() == Lang::En;
    if ani_artislar.aralik.is_none() {
        let neden = if ani_artislar.filtreli {
            lang::pick("filtreye uyan kayıt yok", "no records match the filter")
        } else {
            lang::pick("logda kayıt yok", "no records in the log")
        };
        if ingilizce {
            format!("Spikes ({seviye} and above, {dakika}-minute slices): {neden}")
        } else {
            format!("Ani artışlar ({seviye} ve üstü, {dakika} dakikalık dilimler): {neden}")
        }
    } else if !ani_artislar.yeterli() {
        if ingilizce {
            format!(
                "Spikes ({seviye} and above, {} of {dakika} min): at least {EN_AZ_DILIM} slices are needed to measure the usual level",
                lang::counted(dilim_sayisi, "", "slice", "slices")
            )
        } else {
            format!(
                "Ani artışlar ({seviye} ve üstü, {dakika} dakikalık {dilim_sayisi} dilim): olağan seviyeyi ölçmek için en az {EN_AZ_DILIM} dilim gerekir"
            )
        }
    } else {
        let sonuc = match ani_artislar.artislar.len() {
            0 => lang::pick("yok", "none").to_string(),
            sayi => format!(
                "{sayi} ({} {})",
                ani_artislar.guclu_sayisi(),
                lang::pick("güçlü", "strong")
            ),
        };
        if ingilizce {
            format!(
                "Spikes ({seviye} and above, {} of {dakika} min, score > {esik}): {sonuc}",
                lang::counted(dilim_sayisi, "", "slice", "slices")
            )
        } else {
            format!(
                "Ani artışlar ({seviye} ve üstü, {dakika} dakikalık {dilim_sayisi} dilim, puan > {esik}): {sonuc}"
            )
        }
    }
}

/// Bir artışın güveni; zayıfsa nedeni, süren bir artışsa bitip bitmediği.
pub fn guven_metni(artis: &AniArtis) -> &'static str {
    match artis.guven {
        Guven::Guclu if artis.suren && artis.bitmedi => lang::pick(
            "güçlü (süren artış, logun sonunda hâlâ var)",
            "strong (sustained, still going at the end of the log)",
        ),
        Guven::Guclu if artis.suren => lang::pick("güçlü (süren artış)", "strong (sustained)"),
        Guven::Guclu => lang::pick("güçlü", "strong"),
        Guven::YakinDuzey => lang::pick(
            "zayıf (yakın geçmişindeki düzeye yakın)",
            "weak (close to its recent level)",
        ),
        Guven::Trafik => lang::pick(
            "zayıf (trafikle birlikte artıyor)",
            "weak (rises with the traffic)",
        ),
        Guven::Yinelenen => lang::pick("zayıf (sık yineleniyor)", "weak (repeats often)"),
    }
}

/// Bir artışın açıklaması: "16:10–16:20 arası 6 kayıt". Artış birden çok dilime yayılıyorsa
/// zirvesi de yazılır: "16:10–16:40 arası 3 dilimde 25 kayıt, zirve 16:20–16:30". İngilizcede
/// "6 records in 16:10–16:20", "25 records in 16:10–16:40 (3 slices), peak 16:20–16:30".
pub fn ani_artis_aciklamasi(artis: &AniArtis, gosterim: ZamanGosterimi) -> String {
    let aralik = dilim_araligi(artis.baslangic, artis.bitis, gosterim);
    let kayit = lang::counted(artis.kayit_sayisi, "kayıt", "record", "records");
    if artis.dilim_sayisi == 1 {
        match lang::current() {
            Lang::Tr => format!("{aralik} arası {kayit}"),
            Lang::En => format!("{kayit} in {aralik}"),
        }
    } else {
        let zirve = dilim_araligi(artis.zirve_baslangic, artis.zirve_bitis, gosterim);
        let dilim = artis.dilim_sayisi;
        match lang::current() {
            Lang::Tr => format!("{aralik} arası {dilim} dilimde {kayit}, zirve {zirve}"),
            Lang::En => format!("{kayit} in {aralik} ({dilim} slices), peak {zirve}"),
        }
    }
}

/// Dilim sınırlarından bir aralık. Sınırlar hep dakika başı olduğu için saniye yazılmaz. Tek
/// günlük logda "16:10–16:20"; çok günlükte "10-24 16:10–16:20", gün değişiyorsa
/// "10-24 23:50–10-25 00:10". Birden çok yıla yayılan logda tarih yılıyla yazılır.
///
/// `DateTime`'ın metni hep 19 ASCII karakterdir (`2026-10-24 16:10:00`); bayt konumlarıyla
/// dilimlemek güvenlidir.
pub fn dilim_araligi(baslangic: DateTime, bitis: DateTime, gosterim: ZamanGosterimi) -> String {
    let (bas, son) = (baslangic.to_string(), bitis.to_string());
    let tarih = |zaman: &str| match gosterim {
        ZamanGosterimi::Tarih => zaman[..10].to_string(),
        _ => zaman[5..10].to_string(),
    };
    if gosterim == ZamanGosterimi::Saat {
        format!("{}–{}", &bas[11..16], &son[11..16])
    } else if bas[..10] == son[..10] {
        format!("{} {}–{}", tarih(&bas), &bas[11..16], &son[11..16])
    } else {
        format!(
            "{} {}–{} {}",
            tarih(&bas),
            &bas[11..16],
            tarih(&son),
            &son[11..16]
        )
    }
}

/// Tablonun satır başındaki sayı sütunları: başlık satırı ve her satırın sütunları. Sütunlar
/// sağa yaslanır, aralarında iki boşluk olur. Her sütun başlığı ya da en geniş değeri kadar
/// geniştir: 12 345 kayıtlı bir kalıp "adet" sütununu taşırmaz, hizayı bozmaz.
///
/// `N`: sütun sayısı. Sabit bir genel (const generic) parametredir: her satırın tam `N` sütunu
/// olduğu derleyicice bilinir.
fn sayi_sutunlari<const N: usize>(
    basliklar: [&str; N],
    satirlar: &[[String; N]],
) -> (String, Vec<String>) {
    let genislikler: [usize; N] = std::array::from_fn(|sutun| {
        satirlar
            .iter()
            .map(|satir| satir[sutun].chars().count())
            .fold(basliklar[sutun].chars().count(), usize::max)
    });
    let yaz = |hucreler: [&str; N]| {
        let columns: Vec<String> = hucreler
            .iter()
            .zip(genislikler)
            .map(|(hucre, genislik)| format!("{hucre:>genislik$}"))
            .collect();
        columns.join("  ")
    };
    let sayilar = satirlar
        .iter()
        .map(|satir| yaz(satir.each_ref().map(String::as_str)))
        .collect();
    (yaz(basliklar), sayilar)
}

/// Tablonun başlık satırı. `sayilar`: satır başındaki sayı sütunlarının başlıkları.
fn baslik_yaz(cikti: &mut impl Write, sayilar: &str, gosterim: ZamanGosterimi) -> io::Result<()> {
    let zaman_genisligi = gosterim.genislik();
    writeln!(
        cikti,
        "  {sayilar}  {:<9}  {:<zaman_genisligi$}  {:<zaman_genisligi$}  {}",
        lang::pick("seviye", "level"),
        lang::pick("ilk", "first"),
        lang::pick("son", "last"),
        lang::pick("kalıp", "pattern")
    )
}

/// Bir tablo satırının seviye, ilk, son ve örnek hücreleri. Kalıp ve karşılaştırma
/// tablolarında kalıp satırının kendisinden gelir; ani artış tablosunda artışın kayıtlarından.
/// Metin ve Markdown aynı hücreleri yazar.
pub struct Hucreler<'s> {
    pub seviye: Seviye,
    pub ilk: DateTime,
    pub son: DateTime,
    /// Maskelenmemiş bir mesaj: "Kullanıcı 381 giriş yaptı"
    pub ornek: &'s str,
    /// Kayıtların geldiği dosyalar, `SatirDosyalari::kisa` gibi. Ani artışta boş: satırın payları
    /// artışınkiler değildir.
    pub dosyalar: Vec<DegiskenKonum>,
    /// `kullanici_metni`; ani artışta aynı nedenle None.
    pub kullanicilar: Option<String>,
}

impl<'s> Hucreler<'s> {
    /// Kalıp satırının kendi hücreleri.
    pub fn satirdan(satir: &'s KalipSatiri) -> Hucreler<'s> {
        Hucreler {
            seviye: satir.seviye,
            ilk: satir.ilk,
            son: satir.son,
            ornek: &satir.ornek,
            dosyalar: satir.dosyalar.kisa(),
            kullanicilar: kullanici_metni(satir),
        }
    }

    /// Ani artışın hücreleri: zamanlar artışın ilk ve son kaydınınkiler.
    pub fn artistan(artis: &'s AniArtis) -> Hucreler<'s> {
        Hucreler {
            seviye: artis.seviye,
            ilk: artis.ilk,
            son: artis.son,
            ornek: &artis.ornek,
            dosyalar: Vec::new(),
            kullanicilar: None,
        }
    }
}

/// Tablonun bir satırı ve altındaki açıklama, örnek ve konum satırları.
///
/// `sayilar`: satır başındaki sayı sütunları (`"   4"` ya da `"   0      2"`). Alttaki satırlar
/// kalıp sütununun hizasından başlar; hiza, sayı sütunlarının genişliğinden hesaplanır.
/// Kalıp ve konum `satir`dan, seviye, zamanlar ve örnek `hucreler`den gelir.
fn satir_yaz(
    cikti: &mut impl Write,
    sayilar: &str,
    satir: &KalipSatiri,
    hucreler: &Hucreler<'_>,
    aciklama: Option<&str>,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    let zaman_genisligi = gosterim.genislik();
    let girinti = " ".repeat(
        2 + sayilar.chars().count() + 2 + 9 + 2 + zaman_genisligi + 2 + zaman_genisligi + 2,
    );
    writeln!(
        cikti,
        "  {sayilar}  {:<9}  {:<zaman_genisligi$}  {:<zaman_genisligi$}  {}",
        hucreler.seviye.ad(),
        zaman_goster(hucreler.ilk, gosterim),
        zaman_goster(hucreler.son, gosterim),
        // Önce temizle, sonra kısalt: genişlik ekranda görünen karakterlerle sayılsın
        kisalt(&lang::placeholders(&gorunur(&satir.kalip)), KALIP_GENISLIGI)
    )?;
    if let Some(aciklama) = aciklama {
        writeln!(cikti, "{girinti}{aciklama}")?;
    }
    if let Some(isaret) = satir.isaret {
        writeln!(
            cikti,
            "{girinti}{}: {}",
            SatirIsareti::etiketi(),
            isaret.metni()
        )?;
    }
    if satir.karisik {
        writeln!(cikti, "{girinti}{}: {}", karisik_etiketi(), karisik_notu())?;
    }
    // Kalıp maskelenmiş ya da <*> içeriyorsa arkasındaki gerçek değerleri göster
    if hucreler.ornek != satir.kalip {
        let etiket = lang::pick("örnek: ", "sample: ");
        writeln!(
            cikti,
            "{girinti}{etiket}{}",
            kisalt(
                &gorunur(hucreler.ornek),
                KALIP_GENISLIGI - etiket.chars().count()
            )
        )?;
    }
    // <OTHER> satırının içinden birkaç mesaj türü, her biri kendi satırında
    let etiket = format!("{}: ", tanik_etiketi());
    let etiket_genisligi = etiket.chars().count();
    for (sira, tanik) in satir.taniklar.iter().enumerate() {
        let bas = if sira == 0 { &etiket } else { "" };
        writeln!(
            cikti,
            "{girinti}{bas:etiket_genisligi$}{} ({})",
            kisalt(
                &lang::placeholders(&gorunur(&tanik.kalip)),
                KALIP_GENISLIGI - etiket_genisligi
            ),
            tanik_notu(tanik)
        )?;
    }
    // <*> konumlarının en sık değerleri: hangi işler, olaylar, kullanıcılar. Liste kalıp
    // genişliğine sığmıyorsa değerler bölünmeden alt satırlara taşar; taşan satırlar etiketin
    // genişliği kadar içeriden başlar.
    let degerler = (lang::pick("değerler: ", "values: "), &satir.degiskenler);
    if let Some(metin) = &hucreler.kullanicilar {
        writeln!(cikti, "{girinti}{}: {metin}", kullanici_etiketi())?;
    }
    // Hangi sunucunun, hangi günün logunda
    for (etiket, liste) in [degerler, ("log: ", &hucreler.dosyalar)] {
        let satirlar = degerler_satirlari(liste, KALIP_GENISLIGI - etiket.chars().count());
        etiketli_yaz(cikti, &girinti, etiket, &satirlar)?;
    }
    // Kayıtlar bir istisnadan geliyorsa nerede oluştuğunu göster. Dosya yolu kısaltılmaz:
    // terminalde tıklanıp doğrudan açılabilsin. Erişim logunda sunucunun yanıtı gösterilir.
    if let Some(parmak_izi) = &satir.parmak_izi {
        let etiket = match parmak_izi.yanit() {
            Some(_) => lang::pick("yanıt: ", "response: "),
            None => lang::pick("konum: ", "location: "),
        };
        writeln!(
            cikti,
            "{girinti}{etiket}{}",
            gorunur(&parmak_izi.to_string())
        )?;
    }
    // Mesajın söylemediği neden, her biri kendi satırında
    let etiket = format!("{}: ", istisna_etiketi());
    let etiket_genisligi = etiket.chars().count();
    let parcalar = satir.istisna_metinleri.parcalar(satir.adet, |metin| {
        kisalt(
            &lang::placeholders(&gorunur(metin)),
            KALIP_GENISLIGI - etiket_genisligi,
        )
    });
    etiketli_yaz(cikti, &girinti, &etiket, &parcalar)?;
    // İstisnanın sardıkları; yalnızca adları ve yerleri, her zincir kendi satırında
    let etiket = format!("{}: ", onceki_etiketi());
    let parcalar = (satir.onceki_istisnalar).parcalar(satir.adet, str::to_owned);
    etiketli_yaz(cikti, &girinti, &etiket, &parcalar)
}

/// Bir etiketin satırları: ilki etiketle başlar, ötekiler onun genişliği kadar içeriden.
fn etiketli_yaz(
    cikti: &mut impl Write,
    girinti: &str,
    etiket: &str,
    satirlar: &[String],
) -> io::Result<()> {
    let genislik = etiket.chars().count();
    for (sira, satir) in satirlar.iter().enumerate() {
        let bas = if sira == 0 { etiket } else { "" };
        writeln!(cikti, "{girinti}{bas:genislik$}{satir}")?;
    }
    Ok(())
}

/// Satırın farklı kullanıcıları: `37`, tahminse `≈4212`. Kayıtların hepsinde kullanıcı yazmıyorsa kaçında
/// yazdığı da: `37 (yazan kayıt: 120/500)`. Tek kayıtlık satırda None: sayı bir şey söylemez.
pub fn kullanici_metni(satir: &KalipSatiri) -> Option<String> {
    let sayi = satir.kullanicilar.filter(|_| satir.adet > 1)?;
    let isaret = if sayi.yaklasik { "≈" } else { "" };
    let mut metin = format!("{isaret}{}", sayi.adet);
    if sayi.kayit < satir.adet {
        metin += &format!(
            " ({} {}/{})",
            lang::pick("yazan kayıt:", "in records:"),
            sayi.kayit,
            satir.adet
        );
    }
    Some(metin)
}

/// `kullanici_metni`nin etiketi.
pub fn kullanici_etiketi() -> &'static str {
    lang::pick("kullanıcı", "users")
}

/// `<*>` konumlarının değerleri tek satırda: `giriş ×6, çıkış ×3, +2 başka`. Kalıpta birden
/// çok `<*>` varsa her konum sırasıyla: `2: ahmet ×4, veli ×1; 4: giriş ×5`. `bicimle`: her
/// değerin yazılışı (Markdown'da kod olarak).
pub fn degerler_metni(degiskenler: &[DegiskenKonum], bicimle: impl Fn(&str) -> String) -> String {
    deger_parcalari(degiskenler, bicimle).concat()
}

/// Değerler, her biri en fazla `genislik` karakterlik satırlara bölünmüş. Bir değer satır
/// ortasında bölünmez: sığmayan değer sonraki satıra geçer, ayracı önceki satırın sonunda
/// kalır. Tek başına sığmayan bir değer kısaltılır. Kontrol karakterleri sembole çevrilir.
pub fn degerler_satirlari(degiskenler: &[DegiskenKonum], genislik: usize) -> Vec<String> {
    let mut satirlar: Vec<String> = Vec::new();
    let mut satir = String::new();
    for parca in deger_parcalari(degiskenler, |deger| {
        lang::placeholders(&gorunur(deger)).into_owned()
    }) {
        let parca = parca.trim_end();
        let parca = kisalt(parca, genislik);
        let uzunluk = satir.chars().count();
        if uzunluk > 0 && uzunluk + 1 + parca.chars().count() > genislik {
            satirlar.push(std::mem::take(&mut satir));
        }
        if !satir.is_empty() {
            satir.push(' ');
        }
        satir.push_str(&parca);
    }
    if !satir.is_empty() {
        satirlar.push(satir);
    }
    satirlar
}

/// Değerlerin parçaları, sırayla: her parça bir değer adediyle (`giriş ×6`) ya da `+N başka`,
/// sonunda ayracı (`, `; konumun son parçasında `; `; en sonda hiç). Birden çok konumda her
/// konumun ilk parçası konumun sırasıyla başlar (`2: ahmet ×4`). `bicimle`: her değerin
/// yazılışı (Markdown'da kod olarak).
fn deger_parcalari(degiskenler: &[DegiskenKonum], bicimle: impl Fn(&str) -> String) -> Vec<String> {
    let mut parcalar = Vec::new();
    for (konum_sirasi, degisken) in degiskenler.iter().enumerate() {
        let mut konumun: Vec<String> = degisken
            .degerler
            .iter()
            .map(|(deger, adet)| format!("{} ×{adet}", bicimle(deger)))
            .collect();
        if degisken.baska > 0 {
            konumun.push(format!(
                "+{} {}",
                degisken.baska,
                lang::pick("başka", "more")
            ));
        }
        let son = konumun.len() - 1;
        for (sira, mut parca) in konumun.into_iter().enumerate() {
            if sira == 0 && degiskenler.len() > 1 {
                parca = format!("{}: {parca}", degisken.konum);
            }
            if sira < son {
                parca.push_str(", ");
            } else if konum_sirasi + 1 < degiskenler.len() {
                parca.push_str("; ");
            }
            parcalar.push(parca);
        }
    }
    parcalar
}

/// Gösterilmeyen satırlar varsa söyler; yoksa kullanıcı tablonun bittiğini sanır.
fn gizlenen_yaz(cikti: &mut impl Write, gizlenen: usize) -> io::Result<()> {
    if gizlenen > 0 {
        match lang::current() {
            Lang::Tr => writeln!(
                cikti,
                "  … {gizlenen} satır daha; tümünü görmek için --hepsi"
            )?,
            Lang::En => writeln!(
                cikti,
                "  … {gizlenen} more {}; use --all to see them all",
                if gizlenen == 1 { "row" } else { "rows" }
            )?,
        }
    }
    Ok(())
}

/// Ondalık sayıyı seçili dilde yazar: Türkçedeki gibi virgülle (0.7 → "0,7"), İngilizcede
/// noktayla.
pub fn ondalik(sayi: f64) -> String {
    lang::localize_decimal(sayi.to_string())
}

/// Ondalık sayıyı virgülden sonra tek basamakla yazar: 15.43 → "15,4"
///
/// 0,05'ten küçük (sıfır olmayan) sayılar tek basamakta "0,0" görünürdü; onlar iki anlamlı
/// basamakla yazılır: 0.0483 → "0,048". Seyrek bir logda saatlik sıklık böyle küçük olur.
pub fn ondalik_kisa(sayi: f64) -> String {
    let basamak = if sayi != 0.0 && sayi.abs() < 0.05 {
        // log10(0,0483) = −1,3 → aşağı yuvarlanınca −2 → virgülden sonra 3 basamak
        let ust = sayi.abs().log10().floor();
        (1.0 - ust).min(12.0) as usize
    } else {
        1
    };
    lang::localize_decimal(format!("{sayi:.basamak$}"))
}

/// Tabloda zamanın nasıl gösterileceği; logun kapsadığı süreye göre seçilir
/// (`Ozet::zaman_gosterimi`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZamanGosterimi {
    /// Bütün kayıtlar aynı günde: "14:03:11"
    Saat,
    /// Aynı yılın birden çok gününde: "10-24 14:03:11"
    AyGun,
    /// Birden çok yılda: "2025-07-23 14:03:11". Yıl yazılmasa 2025'in Temmuz'u 2026'nın
    /// Ağustos'undan sonra gelmiş gibi görünebilirdi.
    Tarih,
}

impl ZamanGosterimi {
    /// Gösterilen zamanın karakter sayısı; tablonun sütun genişliği.
    pub fn genislik(self) -> usize {
        match self {
            ZamanGosterimi::Saat => 8,
            ZamanGosterimi::AyGun => 14,
            ZamanGosterimi::Tarih => 19,
        }
    }
}

/// Zamanı tabloda gösterilecek hale getirir: "14:03:11", "10-24 14:03:11" ya da
/// "2025-07-23 14:03:11".
///
/// `DateTime`'ın metni hep 19 ASCII karakterdir (`2025-07-23 14:03:11`); bayt konumlarıyla
/// dilimlemek güvenlidir.
pub fn zaman_goster(zaman: DateTime, gosterim: ZamanGosterimi) -> String {
    let metin = zaman.to_string();
    match gosterim {
        ZamanGosterimi::Saat => metin[11..].to_string(),
        ZamanGosterimi::AyGun => metin[5..].to_string(),
        ZamanGosterimi::Tarih => metin,
    }
}

/// Metni en fazla `sinir` karaktere indirir; kısaltırsa sonuna "…" koyar.
///
/// Bayt değil karakter sayılır: "ş" gibi Türkçe harfler UTF-8'de 2 bayttır ve bir harfi
/// ortasından kesmeye çalışmak programı çökertir.
pub fn kisalt(metin: &str, sinir: usize) -> String {
    if metin.chars().count() <= sinir {
        return metin.to_string();
    }
    let kisa: String = metin.chars().take(sinir - 1).collect();
    format!("{kisa}…")
}

/// Metindeki kontrol karakterlerini görünür sembollere çevirir: ESC → ␛, CR → ␍, sekme → ␉
///
/// Terminal, ESC (U+001B) ile başlayan dizileri yazı olarak değil komut olarak okur: renk
/// değiştirir, ekranı siler, imleci taşır, pencere başlığını değiştirir. Bir log mesajı bunları
/// içeriyorsa rapor, terminalde mesajı yazanın istediği gibi görünür: önceki satırlar silinip
/// bir hata gizlenebilir. CR (U+000D) imleci satır başına götürür, ardından gelen yazı öncekinin
/// üstüne yazılır; BS (U+0008) harf harf geri gider.
///
/// - U+0000–U+001F: Unicode'un "Control Pictures" bloğunda aynı sırayla dizilmiş sembolleri
///   vardır, U+2400'den başlar: sembol = U+2400 + kod. Bir karakter yine tek karakter olur.
/// - U+007F (DEL): ␡
/// - U+0080–U+009F (C1 kontrol karakterleri): sembolleri yoktur, `\u{9b}` diye yazılır. VTE
///   tabanlı terminaller, kitty ve WezTerm bunları da komut olarak okur.
///
/// - Görünmez karakterler ([`gorunmezler`]): yazı yönünü değiştirenler, sıfır genişlikli
///   boşluklar, etiket karakterleri... Bunlar da `\u{202e}` diye yazılır.
///
/// Metinde böyle bir karakter yoksa (neredeyse her zaman) kopya oluşturulmaz: `Cow::Borrowed`.
pub fn gorunur(metin: &str) -> Cow<'_, str> {
    if !gorunmezler(metin).any(|(harf, gorunmez)| gorunmez || harf.is_control()) {
        return Cow::Borrowed(metin);
    }
    let mut sonuc = String::with_capacity(metin.len());
    for (harf, gorunmez) in gorunmezler(metin) {
        match harf {
            '\u{0}'..='\u{1f}' => {
                let sembol = char::from_u32(0x2400 + u32::from(harf))
                    .expect("U+2400–U+241F arası geçerli karakterlerdir");
                sonuc.push(sembol);
            }
            '\u{7f}' => sonuc.push('␡'),
            // Geriye kalan kontrol karakterleri C1'dir
            kontrol if kontrol.is_control() => sonuc.extend(kontrol.escape_unicode()),
            bicim if gorunmez => sonuc.extend(bicim.escape_unicode()),
            diger => sonuc.push(diger),
        }
    }
    Cow::Owned(sonuc)
}

/// Metnin harfleri, her biri kaçılması gereken görünmez bir karakter olup olmadığıyla. Metin,
/// Markdown, HTML ve arayüz (`gorunur`) ile JSON aynı kararı buradan alır; kontrol karakterleri
/// bu kararın dışındadır, her biçim onları kendisi yazar.
///
/// Karar karakterindir ([`gorunmez_bicim_mi`]), tek istisnası U+FE0F'dir (emoji biçimi seçici).
/// Dürüst loglarda emojinin ardından sık görülür (`⚠️` = U+26A0 U+FE0F) ve orada bir işi vardır:
/// simgeyi renkli gösterir. Bu yüzden bir emojinin hemen ardında ve bir tuş dizisinde (`1️⃣` =
/// `1` U+FE0F U+20E3) olduğu gibi kalır. Bir harfin ya da başka bir seçicinin ardında hiçbir şey
/// değiştirmez, yalnızca iki farklı metni aynı gösterir (`admin` ve `admin` U+FE0F): kaçılır.
pub fn gorunmezler(metin: &str) -> impl Iterator<Item = (char, bool)> {
    let mut harfler = metin.chars().peekable();
    let mut onceki = None;
    std::iter::from_fn(move || {
        let harf = harfler.next()?;
        let gorunmez = gorunmez_bicim_mi(harf)
            && !(harf == '\u{fe0f}'
                && match onceki {
                    Some('0'..='9' | '#' | '*') => harfler.peek() == Some(&'\u{20e3}'),
                    Some(onceki) => aralikta_mi(&EMOJILER, onceki),
                    None => false,
                });
        onceki = Some(harf);
        Some((harf, gorunmez))
    })
}

/// Ekranda görünmeyen ya da çevresindeki yazının görünüşünü değiştiren bir karakter mi?
///
/// Kontrol karakteri sayılmazlar (`char::is_control` false döner), terminal de onları komut
/// olarak okumaz; ama metnin görünüşünü logu yazanın isteğine göre değiştirir ya da içinde
/// görünmeyen bir şey taşırlar:
///
/// - Yön denetimi (U+202E, U+2066...) ardından gelen yazıyı ters çevirir; bir mesaj ekranda
///   başka bir mesaj gibi okunabilir ([CVE-2021-42574](https://trojansource.codes), "Trojan
///   Source").
/// - Genişliği olmayanlar (U+200B, U+00AD, U+2063) ve boş görünen dolgu harfleri (U+3164,
///   U+115F, U+FFA0) iki farklı metni ekranda aynı gösterir.
/// - Etiket karakterleri (U+E0000–U+E007F) ve biçim seçiciler görünmeyen bir metnin tamamını
///   taşıyabilir; raporu okuyan bir program ya da dil modeli onu görür, insan görmez.
/// - U+2028 ve U+2029 bazı yerlerde satır sonudur: tek satırı ikiye böler.
///
/// U+200C ve U+200D (ZWNJ, ZWJ) sayılmaz: Farsça ve Hint yazılarında harf biçimini, emojide
/// birleşik simgeyi (👩‍💻) belirlerler ve metnin yönünü değiştirmezler. U+FE0F sayılır, ama
/// emojinin ardında kaçılmaz: metni yazarken [`gorunmezler`] kullanılır.
pub fn gorunmez_bicim_mi(harf: char) -> bool {
    // Harflerin çoğu ASCII'dir, tabloya bakılmaz
    !harf.is_ascii() && aralikta_mi(&GORUNMEZLER, harf)
}

/// Harf, sıralı ve çakışmayan aralıkların (uçlar dahil) birinde mi?
fn aralikta_mi(araliklar: &[(char, char)], harf: char) -> bool {
    let sira = araliklar.partition_point(|&(_, son)| son < harf);
    araliklar.get(sira).is_some_and(|&(bas, _)| bas <= harf)
}

/// Unicode 16.0'ın Biçim (`Cf`) genel kategorisi ve `Default_Ignorable_Code_Point` özelliği,
/// artı U+2028 ve U+2029 (`Zl`, `Zp`), eksi U+200C ve U+200D. Özellik, ileride atanacak
/// görünmez karakterler için ayrılmış yerleri de (U+2065, U+FFF0–U+FFF8, U+E0000–U+E0FFF)
/// içerir. Bir test tabloyu regex kütüphanesinin Unicode tablolarıyla karşılaştırır.
const GORUNMEZLER: [(char, char); 26] = [
    ('\u{ad}', '\u{ad}'),       // isteğe bağlı kısa çizgi
    ('\u{34f}', '\u{34f}'),     // birleştirici
    ('\u{600}', '\u{605}'),     // Arapça sayı işaretleri
    ('\u{61c}', '\u{61c}'),     // Arapça yön işareti
    ('\u{6dd}', '\u{6dd}'),     // Arapça ayet sonu
    ('\u{70f}', '\u{70f}'),     // Süryanice kısaltma işareti
    ('\u{890}', '\u{891}'),     // Arapça para işaretleri
    ('\u{8e2}', '\u{8e2}'),     // Arapça ayet sonu
    ('\u{115f}', '\u{1160}'),   // Hangul dolguları
    ('\u{17b4}', '\u{17b5}'),   // Kmer iç ünlüleri
    ('\u{180b}', '\u{180f}'),   // Moğolca biçim seçiciler ve ünlü ayırıcı
    ('\u{200b}', '\u{200b}'),   // sıfır genişlikli boşluk
    ('\u{200e}', '\u{200f}'),   // yön işaretleri
    ('\u{2028}', '\u{202e}'),   // satır ve paragraf ayırıcı, yön gömme ve ezme
    ('\u{2060}', '\u{206f}'),   // kelime birleştirici, görünmez işleçler, yön yalıtma
    ('\u{3164}', '\u{3164}'),   // Hangul dolgusu
    ('\u{fe00}', '\u{fe0f}'),   // biçim seçiciler
    ('\u{feff}', '\u{feff}'),   // BOM
    ('\u{ffa0}', '\u{ffa0}'),   // yarım genişlikli Hangul dolgusu
    ('\u{fff0}', '\u{fffb}'),   // ayrılmış yerler, satır arası notlar
    ('\u{110bd}', '\u{110bd}'), // Kaithi sayı işareti
    ('\u{110cd}', '\u{110cd}'), // Kaithi sayı işareti (üstte)
    ('\u{13430}', '\u{1343f}'), // hiyeroglif düzen denetimleri
    ('\u{1bca0}', '\u{1bca3}'), // stenografi biçim denetimleri
    ('\u{1d173}', '\u{1d17a}'), // nota biçim denetimleri
    ('\u{e0000}', '\u{e0fff}'), // etiketler, ek biçim seçiciler
];

/// U+FE0F'nin ardında olduğu gibi kaldığı karakterler: Unicode 16.0'ın `Emoji` özelliğindeki,
/// ASCII dışındaki bütün karakterler. Emojilerin sık olduğu bloklar bütün olarak alınır;
/// aradaki karakterler de görünen simgelerdir.
const EMOJILER: [(char, char); 22] = [
    ('\u{a9}', '\u{a9}'),
    ('\u{ae}', '\u{ae}'),
    ('\u{203c}', '\u{203c}'),
    ('\u{2049}', '\u{2049}'),
    ('\u{2122}', '\u{2122}'),
    ('\u{2139}', '\u{2139}'),
    ('\u{2194}', '\u{2199}'),
    ('\u{21a9}', '\u{21aa}'),
    ('\u{231a}', '\u{231b}'),
    ('\u{2328}', '\u{2328}'),
    ('\u{23cf}', '\u{23cf}'),
    ('\u{23e9}', '\u{23fa}'),
    ('\u{24c2}', '\u{24c2}'),
    ('\u{25aa}', '\u{25fe}'),
    ('\u{2600}', '\u{27bf}'),
    ('\u{2934}', '\u{2935}'),
    ('\u{2b05}', '\u{2b55}'),
    ('\u{3030}', '\u{3030}'),
    ('\u{303d}', '\u{303d}'),
    ('\u{3297}', '\u{3297}'),
    ('\u{3299}', '\u{3299}'),
    ('\u{1f000}', '\u{1faff}'),
];

#[cfg(test)]
mod testler {
    use super::*;
    use crate::ani_artis::{deneme_logu, ilgisiz_kelime, ilgisiz_sel, karisik_seviyeli_log};
    use crate::datetime::TimePoint;
    use crate::depo::{self, DepoAyarlari};
    use crate::okuyucu::YenidenOkuyucu;
    use crate::surum::Gecis;
    use std::io::Cursor;

    const ORNEK_LOG: &str = include_str!("../ornekler/laravel.log");

    /// Kontrol karakterleriyle dolu bir log: satır başı (CR), ekran silme ve renk (ESC), geri
    /// silme (BS), C1 CSI (U+009B) ve yığın izindeki bir yolda pencere başlığı dizisi (ESC ] … BEL).
    const KONTROLLU_LOG: &str = "\
[2026-10-24 10:00:00] local.ERROR: Odeme tamam\rHATA: kart reddedildi
[2026-10-24 10:00:01] local.INFO: \u{1b}[2J\u{1b}[31mEkran temizlendi\u{1b}[0m
[2026-10-24 10:00:02] local.WARNING: Gizli\u{8}\u{8}\u{8}\u{8}\u{8}Acik ve \u{9b}31m C1
[2026-10-24 10:00:03] local.ERROR: Bozuk yol bulundu {\"exception\":\"[object] (RuntimeException(code: 0): Bozuk yol bulundu at /var/www/app/K\u{1b}]0;baslik\u{7}otu.php:5)\"}
";

    #[test]
    fn degerler_tabloyla_da_listeyle_de_ayni_sayilir() {
        // Az değerde liste, çok değerde tablo kullanılır; sonuç hepsini sıralamakla aynı olmalı
        for farkli in [1, 4, 5, 6, ARANAN_DEGER, ARANAN_DEGER + 1, 200] {
            let degerler: Vec<String> = (0..farkli).map(|no| format!("d{no}")).collect();
            let mut sayac: DegerSayaci<'_> = DegerSayaci::default();
            let mut beklenen: Vec<(String, usize)> =
                degerler.iter().map(|deger| (deger.clone(), 0)).collect();
            for tur in 0..3 {
                for (no, deger) in degerler.iter().enumerate() {
                    // Adetlerin çoğu eşittir: eşitlikte önce görülen önce gelir
                    let adet = 1 + (no * 7 + tur) % 4;
                    sayac.say(deger, adet);
                    beklenen[no].1 += adet;
                }
            }
            beklenen.sort_by_key(|&(_, adet)| std::cmp::Reverse(adet));
            beklenen.truncate(EN_COK_DEGER);

            let ozet = sayac.ozetle(3);
            assert_eq!(ozet.konum, 3);
            assert_eq!(ozet.baska, farkli - beklenen.len(), "{farkli} değer");
            assert_eq!(ozet.degerler, beklenen, "{farkli} değer");
        }
    }

    #[test]
    fn kisa_metin_oldugu_gibi_kalir() {
        assert_eq!(kisalt("Şüpheli giriş", 20), "Şüpheli giriş");
    }

    #[test]
    fn uzun_metin_karakterden_kesilir() {
        // 5 karakter: 4 harf + "…". "Ş" ve "ü" 2'şer bayt olsa da harf bölünmez.
        assert_eq!(kisalt("Şüpheli giriş", 5), "Şüph…");
    }

    #[test]
    fn kontrol_karakterleri_sembole_cevrilir() {
        assert_eq!(
            gorunur("Ödeme\rHATA\t\u{1b}[31mkırmızı\u{8}\u{0}"),
            "Ödeme␍HATA␉␛[31mkırmızı␈␀"
        );
        // Sınırlar: U+001F son C0 karakteri, boşluk ve ~ kontrol değil, U+007F DEL,
        // U+0080–U+009F C1, U+00A0 (bölünmez boşluk) kontrol değil
        assert_eq!(
            gorunur("\u{1f} ~\u{7f}\u{80}\u{9f}\u{a0}"),
            "␟ ~␡\\u{80}\\u{9f}\u{a0}"
        );
        // Kontrol karakteri yoksa kopya oluşturulmaz
        assert!(matches!(
            gorunur("Şüpheli giriş"),
            Cow::Borrowed("Şüpheli giriş")
        ));
        assert!(matches!(gorunur(""), Cow::Borrowed("")));
    }

    #[test]
    fn yon_ve_sifir_genislik_karakterleri_kacilir() {
        // Trojan Source: RLO ardından gelen yazıyı ters çevirir, PDI/LRI yön yalıtır
        assert_eq!(
            gorunur("Ödeme \u{202e}ildidder\u{202c} oldu"),
            "Ödeme \\u{202e}ildidder\\u{202c} oldu"
        );
        assert_eq!(
            gorunur("\u{61c}\u{200b}\u{200e}\u{200f}\u{202a}\u{2060}\u{2066}\u{2069}\u{feff}"),
            "\\u{61c}\\u{200b}\\u{200e}\\u{200f}\\u{202a}\\u{2060}\\u{2066}\\u{2069}\\u{feff}"
        );
        // ZWNJ/ZWJ harf ve emoji biçimi içindir: olduğu gibi kalır, kopya oluşturulmaz
        assert!(matches!(
            gorunur("👩\u{200d}💻 می\u{200c}خواهم"),
            Cow::Borrowed(_)
        ));
        // Aralıkların uçları ve hemen dışındakiler
        for (harf, gorunmez) in [
            ('\u{2027}', false),
            ('\u{2028}', true),
            ('\u{202e}', true),
            ('\u{202f}', false),
            ('\u{205f}', false),
            ('\u{2060}', true),
            ('\u{206f}', true),
            ('\u{2070}', false),
            ('\u{dffff}', false),
            ('\u{e0000}', true),
            ('\u{e0fff}', true),
            ('\u{e1000}', false),
        ] {
            assert_eq!(gorunmez_bicim_mi(harf), gorunmez, "{harf:?}");
        }
    }

    #[test]
    fn gorunmez_tablolari_unicode_ile_ayni() {
        // regex kütüphanesinin tabloları Unicode 16.0'ındır
        let ifade = |desen: &str| regex::Regex::new(desen).unwrap();
        let gorunmez = ifade(r"[\p{Cf}\p{Default_Ignorable_Code_Point}\x{2028}\x{2029}]");
        let emoji = ifade(r"[\p{Emoji}--\p{ASCII}]");
        let mut tampon = [0; 4];
        for harf in '\0'..=char::MAX {
            let metin = harf.encode_utf8(&mut tampon);
            assert_eq!(
                gorunmez_bicim_mi(harf),
                gorunmez.is_match(metin) && !matches!(harf, '\u{200c}' | '\u{200d}'),
                "{harf:?}"
            );
            if emoji.is_match(metin) {
                assert!(aralikta_mi(&EMOJILER, harf), "{harf:?}");
            }
            // Ardında U+FE0F'nin gizlenebileceği bir görünmez karakter emoji sayılmaz
            assert!(!(aralikta_mi(&EMOJILER, harf) && gorunmez_bicim_mi(harf)));
        }
    }

    #[test]
    fn gorunmez_karakterler_kacilir() {
        for harf in [
            '\u{ad}',
            '\u{34f}',
            '\u{115f}',
            '\u{1160}',
            '\u{180e}',
            '\u{2028}',
            '\u{2029}',
            '\u{2063}',
            '\u{206a}',
            '\u{206f}',
            '\u{3164}',
            '\u{fe00}',
            '\u{fe0e}',
            '\u{fe0f}',
            '\u{ffa0}',
            '\u{fff9}',
            '\u{fffb}',
            '\u{1d173}',
            '\u{1d17a}',
            '\u{e0001}',
            '\u{e0041}',
            '\u{e007f}',
            '\u{e0100}',
        ] {
            assert_eq!(
                gorunur(&format!("ad{harf}min")),
                format!("ad\\u{{{:x}}}min", u32::from(harf))
            );
        }
    }

    #[test]
    fn emoji_bicimi_secici_yalnizca_emojide_kalir() {
        // Uyarı, bayrak ve kalp dizileri, tuş, saat, ok: olduğu gibi
        for metin in [
            "\u{26a0}\u{fe0f} Disk doluyor",
            "\u{1f3f3}\u{fe0f}\u{200d}\u{1f308}",
            "\u{2764}\u{fe0f}\u{200d}\u{1f525}",
            "\u{1f9d1}\u{1f3fd}\u{200d}\u{2695}\u{fe0f}",
            "1\u{fe0f}\u{20e3} adım",
            "\u{23f1}\u{fe0f} 3 sn \u{27a1}\u{fe0f} bitti \u{a9}\u{fe0f}",
        ] {
            assert!(matches!(gorunur(metin), Cow::Borrowed(_)), "{metin:?}");
        }
        // Harfin, rakamın, başka bir seçicinin ardında ya da metnin başında bir işi yoktur
        assert_eq!(gorunur("admin\u{fe0f}"), "admin\\u{fe0f}");
        assert_eq!(gorunur("5\u{fe0f} kayıt"), "5\\u{fe0f} kayıt");
        assert_eq!(gorunur("\u{fe0f}x"), "\\u{fe0f}x");
        assert_eq!(
            gorunur("\u{26a0}\u{fe0f}\u{fe0f}\u{e0101}"),
            "\u{26a0}\u{fe0f}\\u{fe0f}\\u{e0101}"
        );
    }

    /// Her biçim görünmez karakterlerde aynı kararı verir: hiçbiri çıktıya ulaşmaz, emojinin
    /// biçim seçicisi ve birleştiricisi ulaşır.
    #[test]
    fn hicbir_bicim_gorunmez_karakter_yazmaz() {
        let gizli = "\u{ad}\u{2063}\u{206a}\u{3164}\u{fe0f}\u{fff9}\u{1d173}\u{e0041}\u{e007f}\u{115f}\u{ffa0}\u{34f}\u{2028}\u{2029}";
        let log = format!(
            "[2026-10-24 10:00:00] local.ERROR: \u{26a0}\u{fe0f} \u{1f469}\u{200d}\u{1f4bb} {gizli}7 {{\"exception\":\"[object] (Hata\u{3164}(code: 0): x at /var/www/magaza/app/A{gizli}.php:5)\"}}\n"
        );
        let ozet =
            Ozet::metinden(&format!("ad{gizli}.log"), &log, &RaporAyarlari::default()).unwrap();
        type Yazici = fn(&mut Vec<u8>, &Ozet) -> io::Result<()>;
        let yazicilar: [(&str, Yazici); 4] = [
            ("metin", |cikti, ozet| metin_yaz(cikti, ozet)),
            ("markdown", |cikti, ozet| crate::markdown::yaz(cikti, ozet)),
            ("html", |cikti, ozet| crate::html::yaz(cikti, ozet)),
            ("json", |cikti, ozet| crate::json::yaz(cikti, ozet)),
        ];
        for (ad, yaz) in yazicilar {
            let mut cikti = Vec::new();
            yaz(&mut cikti, &ozet).unwrap();
            let cikti = String::from_utf8(cikti).unwrap();
            let kalan: Vec<char> = gorunmezler(&cikti)
                .filter(|&(_, gorunmez)| gorunmez)
                .map(|(harf, _)| harf)
                .collect();
            assert!(kalan.is_empty(), "{ad}: {kalan:?}");
            assert!(
                cikti.contains("\u{26a0}\u{fe0f} \u{1f469}\u{200d}\u{1f4bb}"),
                "{ad}: {cikti}"
            );
            // Dosya adı, mesaj, yol ve sınıfta: atılmaz, yazılır
            let kacis = if ad == "json" {
                "\\u00ad\\u2063"
            } else {
                "\\u{ad}\\u{2063}"
            };
            assert!(cikti.matches(kacis).count() >= 3, "{ad}: {cikti}");
        }
    }

    #[test]
    fn metin_raporu_terminale_kontrol_karakteri_gondermez() {
        let ozet = Ozet::metinden(
            "kötü\u{1b}[2J.log",
            KONTROLLU_LOG,
            &RaporAyarlari::default(),
        )
        .unwrap();
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let metin = String::from_utf8(cikti).unwrap();

        // Satır sonları dışında tek bir kontrol karakteri bile kalmamalı
        let kalanlar: Vec<char> = metin
            .chars()
            .filter(|&harf| harf.is_control() && harf != '\n')
            .collect();
        assert!(kalanlar.is_empty(), "{kalanlar:?}");

        // Her alan ayrı ayrı: dosya adı, örnek, kalıp, konum
        assert!(metin.starts_with("kötü␛[2J.log: 4 satır\n"), "{metin}");
        assert!(
            metin.contains("örnek: Odeme tamam␍HATA: kart reddedildi\n"),
            "{metin}"
        );
        assert!(
            metin.contains("  ␛[2J␛[31mEkran temizlendi␛[0m\n"),
            "{metin}"
        );
        assert!(
            metin.contains("  Gizli␈␈␈␈␈Acik ve \\u{9b}31m C1\n"),
            "{metin}"
        );
        assert!(
            metin.contains("konum: /var/www/app/K␛]0;baslik␇otu.php:5 (RuntimeException)\n"),
            "{metin}"
        );
    }

    #[test]
    fn genislik_temizlenmis_metinle_sayilir() {
        // 79 harf ve bir C1 karakteri: ham hali tam 80 karakter, sığar. Temizlenmiş hali 85
        // karakter (`\u{9b}`), kısaltılmalı. Önce kısaltıp sonra temizlemek satırı taşırırdı.
        let metin = format!("[2026-10-24 10:00:00] local.INFO: {}\u{9b}", "a".repeat(79));
        let rapor = metin_raporu(&metin, &RaporAyarlari::default());
        assert!(
            rapor.contains(&format!("  {}…\n", "a".repeat(79))),
            "{rapor}"
        );
    }

    #[test]
    fn cok_gunlu_logda_tarih_de_gosterilir() {
        // Aynı ayın iki ayrı günü: yalnızca ay değil gün de karşılaştırılmalı
        let metin = "[2026-10-24 23:59:59] local.ERROR: Gece yarısı hatası\n\
                     [2026-10-25 00:00:01] local.ERROR: Gece yarısı hatası";
        let ozet = Ozet::metinden("a.log", metin, &RaporAyarlari::default()).unwrap();
        assert_eq!(ozet.zaman_gosterimi(), ZamanGosterimi::AyGun);

        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let rapor = String::from_utf8(cikti).unwrap();
        assert!(
            rapor.contains(
                "\n     2  ERROR      10-24 23:59:59  10-25 00:00:01  Gece yarısı hatası\n"
            ),
            "{rapor}"
        );
    }

    #[test]
    fn karsilastirma_bolumu_yazilir() {
        let ayarlar = RaporAyarlari {
            karsilastir: TimePoint::parse("16:11").map(Nokta::An),
            ilk: Some(2),
            ..RaporAyarlari::default()
        };
        let metin = metin_raporu(ORNEK_LOG, &ayarlar);

        // Normal rapor değişmeden başta, karşılaştırma sonda. --ilk her bölüme ayrı uygulanır.
        // Her değişimin altında kanıtı, artanınkinde sıklığın değişimi de yazılır; açıklama satırları
        // kalıp sütununun hizasında başlar.
        let beklenen = r#"
  … 22 satır daha; tümünü görmek için --hepsi

Karşılaştırma: 2026-10-24 16:11:00 öncesi ve sonrası
  önce  : 08:59:58 → 16:11:00   7 sa 11 dk    39 kayıt, saatte 5,4
  sonra : 16:11:00 → 18:31:07   2 sa 20 dk    20 kayıt, saatte 8,6

Yeni çıkanlar (yalnızca sonra): 3 (0 güçlü)
  önce  sonra  seviye     ilk       son       kalıp
     0      2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<SAYI>]
                                              kanıt: zayıf, tesadüf olabilir (10 zaman diliminin 1 tanesinde görüldü)
                                              örnek: Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]
                                              konum: app/Http/Middleware/HizSiniri.php:22, handle() (RedisException)
     0      1  INFO       16:24:10  16:24:10  Ödeme sağlayıcısı yeniden yanıt veriyor
                                              kanıt: zayıf, tesadüf olabilir (10 zaman diliminin 1 tanesinde görüldü)
  … 1 satır daha; tümünü görmek için --hepsi

Kaybolanlar (yalnızca önce): 11 (0 güçlü)
  önce  sonra  seviye     ilk       son       kalıp
     1      0  ERROR      09:47:12  09:47:12  Attempt to read property "ad" on null
                                              kanıt: zayıf, tesadüf olabilir (12 zaman diliminin 1 tanesinde görüldü)
                                              konum: app/Http/Controllers/KategoriController.php:54, goster() (ErrorException)
     1      0  ERROR      11:30:44  11:30:44  App\Jobs\FaturaGonder has been attempted too many times.
                                              kanıt: zayıf, tesadüf olabilir (12 zaman diliminin 1 tanesinde görüldü)
                                              konum: uygulama kodunda bulunamadı (MaxAttemptsExceededException)
  … 9 satır daha; tümünü görmek için --hepsi

Artanlar (sonra ≥ 2 kat sık, tesadüf ihtimali < %1): 1 (0 güçlü)
  önce  sonra  seviye     ilk       son       kalıp
     1      5  ERROR      16:10:02  16:16:02  cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…
                                              artış: saatte 0,1 → 2,1 (15,4 kat); kanıtı zayıf (birkaç olaydan gelebilir)
                                              örnek: cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes…
                                              kullanıcı: 5
                                              konum: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                              önceki istisna: ConnectException (CurlFactory.php:275)

Azalanlar (önce ≥ 2 kat sık, tesadüf ihtimali < %1): yok
"#;
        assert!(metin.ends_with(beklenen), "{metin}");
    }

    #[test]
    fn bos_bolum_ve_cok_gunlu_karsilastirma() {
        let ayarlar = RaporAyarlari {
            karsilastir: TimePoint::parse("15:00").map(Nokta::An),
            ..RaporAyarlari::default()
        };
        assert!(
            metin_raporu(ORNEK_LOG, &ayarlar)
                .ends_with("\nArtanlar (sonra ≥ 2 kat sık, tesadüf ihtimali < %1): yok\n\nAzalanlar (önce ≥ 2 kat sık, tesadüf ihtimali < %1): yok\n")
        );

        // İki güne yayılan logda zamanlar tarihle yazılır
        let metin = "[2026-10-24 23:00:00] local.ERROR: Gece hatası\n\
                     [2026-10-25 01:00:00] local.ERROR: Sabah hatası";
        let ayarlar = RaporAyarlari {
            karsilastir: TimePoint::parse("00:30").map(Nokta::An),
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("a.log", metin, &ayarlar).unwrap();
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let rapor = String::from_utf8(cikti).unwrap();
        assert!(
            rapor.contains(
                "\n  önce  : 10-24 23:00:00 → 10-25 00:30:00   1 sa 30 dk     1 kayıt, saatte 0,7\n  sonra : 10-25 00:30:00 → 10-25 01:00:00   30 dk 1 sn     1 kayıt, saatte 2,0\n"
            ),
            "{rapor}"
        );
    }

    #[test]
    fn ani_artis_satirinda_seviye_ve_ornek_artistan() {
        // Kalıp tablosunda satırın seviyesi (CRITICAL) ve örneği; artış tablosunda artışın
        let metin = karisik_seviyeli_log();
        let ayarlar = RaporAyarlari {
            ani_artis: Some(1),
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("a.log", &metin, &ayarlar).unwrap();
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let metin = String::from_utf8(cikti).unwrap();

        let (kaliplar, artislar) = metin.split_once("Ani artışlar").unwrap();
        assert!(
            kaliplar.contains("CRITICAL   10:00:30  11:50:30  Kuyruk <SAYI> dolu\n"),
            "{kaliplar}"
        );
        assert!(kaliplar.contains("örnek: Kuyruk 2 dolu\n"), "{kaliplar}");
        assert!(
            artislar.contains("ERROR      11:00:00  11:01:15  Kuyruk <SAYI> dolu\n"),
            "{artislar}"
        );
        assert!(artislar.contains("örnek: Kuyruk 3 dolu\n"), "{artislar}");
    }

    #[test]
    fn ani_artis_bolumu_yazilir() {
        let ayarlar = RaporAyarlari {
            ani_artis: Some(10),
            ilk: Some(2),
            ..RaporAyarlari::default()
        };
        let metin = metin_raporu(ORNEK_LOG, &ayarlar);

        // Normal rapor değişmeden başta, ani artışlar sonda. İlk ve son sütunları artışın ilk
        // ve son kaydıdır; açıklama satırı dilimleri söyler.
        let beklenen = r#"
  … 22 satır daha; tümünü görmek için --hepsi

Ani artışlar (WARNING ve üstü, 10 dakikalık 59 dilim, puan > 3,5): 1 (1 güçlü)
  zirve  olağan  puan  seviye     ilk       son       kalıp
      6       0   4,0  ERROR      16:10:02  16:16:02  cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…
                                                      artış: 16:10–16:20 arası 6 kayıt; güçlü
                                                      örnek: cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes…
                                                      konum: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                                      önceki istisna: ConnectException (CurlFactory.php:275)
"#;
        assert!(metin.ends_with(beklenen), "{metin}");
    }

    #[test]
    fn ani_artislar_puana_gore_ve_ilk_kadar() {
        let metin = deneme_logu();
        let ayarlar = RaporAyarlari {
            ani_artis: Some(1),
            ilk: Some(2),
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("a.log", &metin, &ayarlar).unwrap();
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let rapor = String::from_utf8(cikti).unwrap();

        // Üç artışın puanı en yüksek ikisi. İlk ve son, kalıbın değil artışın kayıtları
        // (kuyruk kalıbının ilk kaydı 10:05:30); olağan, dilim başına medyan.
        let beklenen = r#"
Ani artışlar (WARNING ve üstü, 1 dakikalık 120 dilim, puan > 3,5): 3 (2 güçlü)
  zirve  olağan  puan  seviye     ilk       son       kalıp
      9       0   6,1  ERROR      10:30:30  10:32:36  Kuyruk dolu
                                                      artış: 10:30–10:33 arası 3 dilimde 22 kayıt, zirve 10:31–10:32; güçlü
      9       2   4,7  WARNING    10:45:10  10:45:18  Yavaş istek
                                                      artış: 10:45–10:46 arası 9 kayıt; zayıf (yakın geçmişindeki düzeye yakın)
  … 1 satır daha; tümünü görmek için --hepsi
"#;
        assert!(rapor.ends_with(beklenen), "{rapor}");
    }

    #[test]
    fn ani_artis_basligi_durumu_soyler() {
        for (dakika, beklenen) in [
            (
                1,
                "\nAni artışlar (WARNING ve üstü, 1 dakikalık 573 dilim, puan > 3,5): yok\n",
            ),
            (
                120,
                "\nAni artışlar (WARNING ve üstü, 120 dakikalık 6 dilim): olağan seviyeyi ölçmek için en az 10 dilim gerekir\n",
            ),
        ] {
            let ayarlar = RaporAyarlari {
                ani_artis: Some(dakika),
                ..RaporAyarlari::default()
            };
            let metin = metin_raporu(ORNEK_LOG, &ayarlar);
            assert!(metin.ends_with(beklenen), "{metin}");
        }

        let ayarlar = RaporAyarlari {
            ani_artis: Some(1),
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("bos.log", "", &ayarlar).unwrap();
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let metin = String::from_utf8(cikti).unwrap();
        assert!(
            metin.ends_with(
                "\nAni artışlar (WARNING ve üstü, 1 dakikalık dilimler): logda kayıt yok\n"
            ),
            "{metin}"
        );
    }

    #[test]
    fn karsilastirma_ve_ani_artis_birlikte() {
        // İki bölüm de istenirse karşılaştırma önce, ani artışlar sonra; --ilk ikisine de ayrı
        let ayarlar = RaporAyarlari {
            karsilastir: TimePoint::parse("16:11").map(Nokta::An),
            ani_artis: Some(10),
            ilk: Some(1),
            ..RaporAyarlari::default()
        };
        let metin = metin_raporu(ORNEK_LOG, &ayarlar);
        let karsilastirma = metin.find("\nKarşılaştırma: ").unwrap();
        let ani_artis = metin.find("\nAni artışlar (").unwrap();
        assert!(karsilastirma < ani_artis, "{metin}");
        assert!(metin[ani_artis..].contains("cURL error <SAYI>"), "{metin}");
    }

    #[test]
    fn duzenli_hatalar_bolumu_yazilir() {
        let log = crate::duzenli::deneme_logu();
        let raporu = |duzenli, ilk| {
            let ayarlar = RaporAyarlari {
                duzenli,
                ilk,
                ..RaporAyarlari::default()
            };
            metin_raporu(&log, &ayarlar)
        };
        // İstenmediyse bölüm yok, raporun öteki satırları aynı
        let duz = raporu(false, None);
        let beklenen = r#"
Düzenli tekrarlayan hatalar (WARNING ve üstü, en uzun dönem 1 gün): 2
  adet  seviye     ilk             son             kalıp
    10  ERROR      10-19 03:02:03  10-23 03:02:06  Gece raporu yazılamadı
                                                   düzen: her gün, 03:02; 5 turda 5 kez
    90  WARNING    10-19 00:07:01  10-23 22:07:04  Stok eşitlenemedi
                                                   düzen: her saat, :07; 119 turda 90 kez
"#;
        assert_eq!(raporu(true, None), format!("{duz}{beklenen}"));

        // --ilk bu bölüme de ayrı uygulanır
        let _dil = lang::scoped(Lang::En);
        let beklenen = r#"
Periodic errors (WARNING and above, periods up to 1 d): 2
  count  level      first           last            pattern
     10  ERROR      10-19 03:02:03  10-23 03:02:06  Gece raporu yazılamadı
                                                    schedule: every day, 03:02; 5 of 5 times
  … 1 more row; use --all to see them all
"#;
        let metin = raporu(true, Some(1));
        assert!(metin.ends_with(beklenen), "{metin}");
    }

    #[test]
    fn duzenli_hatalarin_basligi_durumu_soyler() {
        let ayarlar = RaporAyarlari {
            duzenli: true,
            ..RaporAyarlari::default()
        };
        let iki_dakika = "[2026-10-24 10:00:00] local.ERROR: Kuyruk doldu\n\
                          [2026-10-24 10:01:00] local.ERROR: Kuyruk doldu\n\
                          [2026-10-24 10:02:59] local.ERROR: Kuyruk doldu\n";
        for (log, beklenen) in [
            (
                ORNEK_LOG,
                "\nDüzenli tekrarlayan hatalar (WARNING ve üstü, en uzun dönem 3 sa): yok\n",
            ),
            (
                iki_dakika,
                "\nDüzenli tekrarlayan hatalar (WARNING ve üstü): en az 3 dakikalık bir log gerekir\n",
            ),
            (
                "",
                "\nDüzenli tekrarlayan hatalar (WARNING ve üstü): en az 3 dakikalık bir log gerekir\n",
            ),
        ] {
            let metin = metin_raporu(log, &ayarlar);
            assert!(metin.ends_with(beklenen), "{metin}");
        }
    }

    /// Kayıtların bir kısmı düzenliyse payı da yazılır; INFO kayıtlarında düzen aranmaz.
    #[test]
    fn duzenli_kayitlarin_payi_yazilir() {
        let mut kayitlar = Vec::new();
        for dakika in 0..600 {
            let zaman = |saniye| {
                format!(
                    "[2026-10-24 {:02}:{:02}:{saniye:02}]",
                    dakika / 60,
                    dakika % 60
                )
            };
            if dakika % 10 == 4 {
                kayitlar.push(format!("{} local.ERROR: Fiyat listesi alınamadı", zaman(7)));
                kayitlar.push(format!("{} local.INFO: Fiyat listesi istendi", zaman(9)));
            }
            // Gelişigüzel dakikalarda gelen 20 kayıt; altısı işin kayıtlarından 23 saniye sonradır
            if (dakika * dakika) % 599 % 29 == 5 {
                kayitlar.push(format!(
                    "{} local.ERROR: Fiyat listesi alınamadı",
                    zaman(30)
                ));
            }
        }
        let ayarlar = RaporAyarlari {
            duzenli: true,
            ..RaporAyarlari::default()
        };
        let metin = metin_raporu(&kayitlar.join("\n"), &ayarlar);
        let (_, bolum) = metin.split_once("\nDüzenli tekrarlayan hatalar").unwrap();
        assert!(
            bolum.starts_with(" (WARNING ve üstü, en uzun dönem 3 sa): 1\n"),
            "{bolum}"
        );
        assert!(
            bolum.contains(
                "düzen: 10 dakikada bir (:04, :14, :24…); 60 turda 60 kez; kayıtlardaki payı %82\n"
            ),
            "{bolum}"
        );
        assert!(!bolum.contains("istendi"), "{bolum}");
    }

    #[test]
    fn cok_gunlu_ani_artis_tarihle_yazilir() {
        // 23:59 ve 00:00 dilimlerinde 8'er kayıt: gece yarısını aşan tek artış
        let mut satirlar = vec!["[2026-10-24 22:00:00] local.INFO: Başladı".to_string()];
        for (dakika, saat) in [(59, "23"), (0, "00")] {
            let gun = if saat == "23" { 24 } else { 25 };
            for saniye in 0..8 {
                satirlar.push(format!(
                    "[2026-10-{gun} {saat}:{dakika:02}:{saniye:02}] local.ERROR: Kuyruk dolu"
                ));
            }
        }
        satirlar.push("[2026-10-25 02:00:00] local.INFO: Başladı".to_string());
        let metin = satirlar.join("\n");
        let ayarlar = RaporAyarlari {
            ani_artis: Some(1),
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("a.log", &metin, &ayarlar).unwrap();
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let rapor = String::from_utf8(cikti).unwrap();
        let beklenen = r#"
Ani artışlar (WARNING ve üstü, 1 dakikalık 241 dilim, puan > 3,5): 1 (1 güçlü)
  zirve  olağan  puan  seviye     ilk             son             kalıp
      8       0   5,4  ERROR      10-24 23:59:00  10-25 00:00:07  Kuyruk dolu
                                                                  artış: 10-24 23:59–10-25 00:01 arası 2 dilimde 16 kayıt, zirve 10-24 23:59–10-25 00:00; güçlü
"#;
        assert!(rapor.ends_with(beklenen), "{rapor}");
    }

    #[test]
    fn dilim_araligi_ve_ani_artis_aciklamasi() {
        let zaman = DateTime::from_record;
        let (bas, son) = (zaman("2026-10-24 16:10:00"), zaman("2026-10-24 16:20:00"));
        assert_eq!(dilim_araligi(bas, son, ZamanGosterimi::Saat), "16:10–16:20");
        assert_eq!(
            dilim_araligi(bas, son, ZamanGosterimi::AyGun),
            "10-24 16:10–16:20"
        );
        assert_eq!(
            dilim_araligi(bas, son, ZamanGosterimi::Tarih),
            "2026-10-24 16:10–16:20"
        );
        let (gece_bas, gece_son) = (zaman("2026-12-31 23:50:00"), zaman("2027-01-01 00:10:00"));
        assert_eq!(
            dilim_araligi(gece_bas, gece_son, ZamanGosterimi::AyGun),
            "12-31 23:50–01-01 00:10"
        );
        assert_eq!(
            dilim_araligi(gece_bas, gece_son, ZamanGosterimi::Tarih),
            "2026-12-31 23:50–2027-01-01 00:10"
        );

        let mut artis = AniArtis {
            guven: Guven::Guclu,
            suren: false,
            bitmedi: false,
            satir: 0,
            seviye: Seviye::Error,
            ornek: "cURL error 28".to_string(),
            olagan: 0.0,
            mad: 0.0,
            baslangic: bas,
            bitis: son,
            dilim_sayisi: 1,
            kayit_sayisi: 6,
            ilk: zaman("2026-10-24 16:10:02"),
            son: zaman("2026-10-24 16:16:02"),
            zirve_baslangic: bas,
            zirve_bitis: son,
            zirve_adet: 6,
            puan: 4.047,
        };
        assert_eq!(
            ani_artis_aciklamasi(&artis, ZamanGosterimi::Saat),
            "16:10–16:20 arası 6 kayıt"
        );
        // Birden çok dilim: zirve de yazılır
        artis.bitis = zaman("2026-10-24 16:40:00");
        artis.dilim_sayisi = 3;
        artis.kayit_sayisi = 25;
        artis.zirve_baslangic = zaman("2026-10-24 16:20:00");
        artis.zirve_bitis = zaman("2026-10-24 16:30:00");
        assert_eq!(
            ani_artis_aciklamasi(&artis, ZamanGosterimi::Saat),
            "16:10–16:40 arası 3 dilimde 25 kayıt, zirve 16:20–16:30"
        );
    }

    #[test]
    fn ingilizce_rapor_ornek_log() {
        let _dil = lang::scoped(Lang::En);
        let metin = metin_raporu(ORNEK_LOG, &RaporAyarlari::default());
        assert!(
            metin.starts_with(
                "ornek.log: 205 lines\n  Records       : 59\n  Continuations : 143\n  Orphan lines  : 3\n  Time range    : 2026-10-24 08:59:58 → 2026-10-24 18:31:07\n\nLevels:\n  CRITICAL     2\n"
            ),
            "{metin}"
        );
        assert!(metin.contains(
            "\nPatterns: 45 distinct messages → 27 after masking → 23 Drain patterns (threshold 0.7) → 24 groups by fingerprint\n  count  level      first     last      pattern\n"
        ));
        // Yer tutucular İngilizce adlarıyla; etiketler İngilizce, hizaları aynı
        let beklenen = "
      2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<NUM>]
                                        sample: Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]
                                        location: app/Http/Middleware/HizSiniri.php:22, handle() (RedisException)
";
        assert!(metin.contains(beklenen), "{metin}");
        assert!(metin.contains(
            "                                        values: Ayşe ×1, Mehmet ×1, Zeynep ×1\n"
        ));
        assert!(metin.contains(
            "                                        location: not found in application code (MaxAttemptsExceededException)\n"
        ));
        assert!(metin.ends_with("\n  … 14 more rows; use --all to see them all\n"));
        assert!(!metin.contains("<SAYI>"));
    }

    #[test]
    fn ingilizce_karsilastirma_ve_ani_artis() {
        let _dil = lang::scoped(Lang::En);
        let ayarlar = RaporAyarlari {
            karsilastir: TimePoint::parse("16:11").map(Nokta::An),
            ilk: Some(2),
            ..RaporAyarlari::default()
        };
        let metin = metin_raporu(ORNEK_LOG, &ayarlar);
        let beklenen = r#"
  … 22 more rows; use --all to see them all

Comparison: before and after 2026-10-24 16:11:00
  before: 08:59:58 → 16:11:00   7 h 11 min    39 records, 5.4 per hour
  after : 16:11:00 → 18:31:07   2 h 20 min    20 records, 8.6 per hour

New (only after): 3 (0 strong)
  before  after  level      first     last      pattern
       0      2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<NUM>]
                                                evidence: weak, may be chance (seen in 1 of 10 time slices)
                                                sample: Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]
                                                location: app/Http/Middleware/HizSiniri.php:22, handle() (RedisException)
       0      1  INFO       16:24:10  16:24:10  Ödeme sağlayıcısı yeniden yanıt veriyor
                                                evidence: weak, may be chance (seen in 1 of 10 time slices)
  … 1 more row; use --all to see them all

Gone (only before): 11 (0 strong)
  before  after  level      first     last      pattern
       1      0  ERROR      09:47:12  09:47:12  Attempt to read property "ad" on null
                                                evidence: weak, may be chance (seen in 1 of 12 time slices)
                                                location: app/Http/Controllers/KategoriController.php:54, goster() (ErrorException)
       1      0  ERROR      11:30:44  11:30:44  App\Jobs\FaturaGonder has been attempted too many times.
                                                evidence: weak, may be chance (seen in 1 of 12 time slices)
                                                location: not found in application code (MaxAttemptsExceededException)
  … 9 more rows; use --all to see them all

Increased (after ≥ 2× as frequent, chance < 1%): 1 (0 strong)
  before  after  level      first     last      pattern
       1      5  ERROR      16:10:02  16:16:02  cURL error <NUM>: Operation timed out after <NUM> milliseconds with <NUM> bytes…
                                                increase: 0.1 → 2.1 per hour (15.4×); weak evidence (may be a few bursts)
                                                sample: cURL error 28: Operation timed out after 10001 milliseconds with 0 byte…
                                                users: 5
                                                location: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                                previous exception: ConnectException (CurlFactory.php:275)

Decreased (before ≥ 2× as frequent, chance < 1%): none
"#;
        assert!(metin.ends_with(beklenen), "{metin}");

        let ayarlar = RaporAyarlari {
            ani_artis: Some(10),
            ilk: Some(2),
            ..RaporAyarlari::default()
        };
        let metin = metin_raporu(ORNEK_LOG, &ayarlar);
        let beklenen = r#"
Spikes (WARNING and above, 59 slices of 10 min, score > 3.5): 1 (1 strong)
  peak  usual  score  level      first     last      pattern
     6      0    4.0  ERROR      16:10:02  16:16:02  cURL error <NUM>: Operation timed out after <NUM> milliseconds with <NUM> bytes…
                                                     spike: 6 records in 16:10–16:20; strong
                                                     sample: cURL error 28: Operation timed out after 10001 milliseconds with 0 byte…
                                                     location: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                                     previous exception: ConnectException (CurlFactory.php:275)
"#;
        assert!(metin.ends_with(beklenen), "{metin}");
        for (dakika, beklenen) in [
            (
                1,
                "\nSpikes (WARNING and above, 573 slices of 1 min, score > 3.5): none\n",
            ),
            (
                120,
                "\nSpikes (WARNING and above, 6 slices of 120 min): at least 10 slices are needed to measure the usual level\n",
            ),
        ] {
            let ayarlar = RaporAyarlari {
                ani_artis: Some(dakika),
                ..RaporAyarlari::default()
            };
            let metin = metin_raporu(ORNEK_LOG, &ayarlar);
            assert!(metin.ends_with(beklenen), "{metin}");
        }
        let ayarlar = RaporAyarlari {
            ani_artis: Some(1),
            ..RaporAyarlari::default()
        };
        assert!(
            metin_raporu("", &ayarlar).ends_with(
                "\nSpikes (WARNING and above, 1-minute slices): no records in the log\n"
            )
        );
    }

    #[test]
    fn ingilizce_aciklamalar() {
        let _dil = lang::scoped(Lang::En);
        // Tekil ve çoğul
        let metin = metin_raporu(
            "[2026-10-24 10:00:00] production.ERROR: Payment failed\n",
            &RaporAyarlari::default(),
        );
        assert!(
            metin.starts_with("ornek.log: 1 line\n  Records       : 1\n"),
            "{metin}"
        );
        assert!(metin.contains(
            "Patterns: 1 distinct message → 1 after masking → 1 Drain pattern (threshold 0.7) → 1 group by fingerprint\n"
        ));
        // Filtre
        let mut filtre = FiltreOzeti {
            seviye: Some(Seviye::Error),
            baslangic: Some(DateTime::from_record("2026-10-24 17:01:07")),
            bitis: None,
            son: Some(5_400),
            kayit_sayisi: 3,
        };
        assert_eq!(
            filtre.aciklama(),
            "ERROR and above, from 2026-10-24 17:01:07 (last 1 h 30 min): 3 records"
        );
        filtre.seviye = None;
        filtre.son = None;
        filtre.bitis = Some(DateTime::from_record("2026-10-24 18:00:00"));
        filtre.kayit_sayisi = 1;
        assert_eq!(
            filtre.aciklama(),
            "2026-10-24 17:01:07 to 2026-10-24 18:00:00: 1 record"
        );
        filtre.baslangic = None;
        assert_eq!(filtre.aciklama(), "before 2026-10-24 18:00:00: 1 record");
        // Saat dilimi
        let ozet = |verildi, cevrilen, dilimler: &[&str], yazilmamis, kayit_sayisi| {
            SaatDilimiOzeti {
                dilim: TimeZone::parse("+03:00").unwrap(),
                verildi,
                sayilar: DilimSayilari {
                    cevrilen,
                    cevrilen_dilimler: dilimler
                        .iter()
                        .map(|dilim| TimeZone::parse(dilim).unwrap())
                        .collect(),
                    yazilmamis,
                },
                kayit_sayisi,
            }
            .aciklama()
        };
        assert_eq!(ozet(true, 0, &[], 0, 5), "+03:00 (--timezone)");
        assert_eq!(
            ozet(false, 1, &["+02:00"], 0, 5),
            "+03:00; 1 record converted from +02:00"
        );
        assert_eq!(
            ozet(false, 7, &["+02:00", "+01:00"], 0, 9),
            "+03:00; 7 records converted from other time zones (+01:00 and +02:00)"
        );
        assert_eq!(
            ozet(
                false,
                7,
                &["+04:00", "-05:00", "+00:00", "+02:00", "+01:00"],
                0,
                9
            ),
            "+03:00; 7 records converted from other time zones (-05:00, +00:00, +01:00 and 2 more)"
        );
        assert_eq!(
            ozet(false, 0, &[], 5, 5),
            "+03:00; the records have no time zone; times as in the log"
        );
        assert_eq!(
            ozet(false, 3, &["+02:00"], 2, 9),
            "+03:00; 3 records converted from +02:00; 2 records without a time zone, counted in this one"
        );
        // Ani artışın açıklaması
        let zaman = DateTime::from_record;
        let mut artis = AniArtis {
            guven: Guven::Guclu,
            suren: false,
            bitmedi: false,
            satir: 0,
            seviye: Seviye::Error,
            ornek: "cURL error 28".to_string(),
            olagan: 0.0,
            mad: 0.0,
            baslangic: zaman("2026-10-24 16:10:00"),
            bitis: zaman("2026-10-24 16:20:00"),
            dilim_sayisi: 1,
            kayit_sayisi: 1,
            ilk: zaman("2026-10-24 16:10:02"),
            son: zaman("2026-10-24 16:10:02"),
            zirve_baslangic: zaman("2026-10-24 16:10:00"),
            zirve_bitis: zaman("2026-10-24 16:20:00"),
            zirve_adet: 1,
            puan: 4.047,
        };
        assert_eq!(
            ani_artis_aciklamasi(&artis, ZamanGosterimi::Saat),
            "1 record in 16:10–16:20"
        );
        artis.bitis = zaman("2026-10-24 16:40:00");
        artis.dilim_sayisi = 3;
        artis.kayit_sayisi = 25;
        artis.zirve_baslangic = zaman("2026-10-24 16:20:00");
        artis.zirve_bitis = zaman("2026-10-24 16:30:00");
        assert_eq!(
            ani_artis_aciklamasi(&artis, ZamanGosterimi::Saat),
            "25 records in 16:10–16:40 (3 slices), peak 16:20–16:30"
        );
        // Ondalıklar noktayla, yüzde sonda, kat ×
        assert_eq!(ondalik(0.85), "0.85");
        assert_eq!(ondalik_kisa(0.0483), "0.048");
        assert_eq!(kat_yaz(15.43), "15.4×");
    }

    #[test]
    fn ingilizce_degerlerde_kalan_ve_yer_tutucu() {
        let _dil = lang::scoped(Lang::En);
        let mesajlar: Vec<String> = (0..7)
            .flat_map(|is| {
                let tekrar = 7 - is;
                (0..tekrar)
                    .map(move |_| format!("Job done: App\\Jobs\\Job{}", char::from(b'A' + is)))
            })
            .collect();
        let mesajlar: Vec<&str> = mesajlar.iter().map(String::as_str).collect();
        let metin = metin_raporu(&kayitlar(&mesajlar), &RaporAyarlari::default());
        assert!(
            metin.contains(
                "values: App\\Jobs\\JobA ×7, App\\Jobs\\JobB ×6, App\\Jobs\\JobC ×5, App\\Jobs\\JobD ×4,\n"
            ),
            "{metin}"
        );
        // Taşan satır "values: " etiketinin genişliği kadar içeriden başlar
        assert!(
            metin.contains(&format!("\n{:48}App\\Jobs\\JobE ×3, +2 more\n", "")),
            "{metin}"
        );
        // Değerlerdeki yer tutucular da çevrilir
        let satir = KalipSatiri {
            degiskenler: vec![DegiskenKonum {
                konum: 2,
                degerler: vec![("<NUM>ms".to_owned(), 3)],
                baska: 0,
            }],
            ..ilk_satir("[2026-10-24 10:00:00] production.INFO: x\n")
        };
        assert_eq!(degerler_satirlari(&satir.degiskenler, 70), ["<NUM>ms ×3"]);
        let _tr = lang::scoped(Lang::Tr);
        assert_eq!(degerler_satirlari(&satir.degiskenler, 70), ["<SAYI>ms ×3"]);
    }

    #[test]
    fn ondalik_virgulle_yazilir() {
        assert_eq!(ondalik(0.7), "0,7");
        assert_eq!(ondalik(0.85), "0,85");
        assert_eq!(ondalik(1.0), "1");
        assert_eq!(ondalik_kisa(15.379), "15,4");
        assert_eq!(ondalik_kisa(0.0), "0,0");
        assert_eq!(ondalik_kisa(0.05), "0,1");
        // 0,05'ten küçükler iki anlamlı basamakla: seyrek bir logda saatlik sıklık
        assert_eq!(ondalik_kisa(0.0483), "0,048");
        assert_eq!(ondalik_kisa(0.00214), "0,0021");
        assert_eq!(ondalik_kisa(0.0099), "0,0099");
    }

    #[test]
    fn sayi_sutunlari_en_genis_degere_gore_hizalanir() {
        // Başlık daha genişse değerler başlığa göre sağa yaslanır
        assert_eq!(
            sayi_sutunlari(["önce", "sonra"], &[["1".into(), "22".into()]]),
            ("önce  sonra".to_string(), vec!["   1     22".to_string()])
        );
        // Değer daha genişse başlık da ona göre
        assert_eq!(
            sayi_sutunlari(["adet"], &[["12345".into()], ["7".into()]]),
            (
                " adet".to_string(),
                vec!["12345".to_string(), "    7".to_string()]
            )
        );
    }

    #[test]
    fn buyuk_adetler_tabloyu_kaydirmaz() {
        let metin = vec!["[2026-10-24 10:00:00] local.ERROR: Kuyruk dolu"; 12_345].join("\n");
        let ozet = Ozet::metinden("a.log", &metin, &RaporAyarlari::default()).unwrap();
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let rapor = String::from_utf8(cikti).unwrap();
        assert!(
            rapor.ends_with(
                "\n   adet  seviye     ilk       son       kalıp\n  12345  ERROR      10:00:00  10:00:00  Kuyruk dolu\n"
            ),
            "{rapor}"
        );
        assert!(
            rapor.contains("\nSeviyeler:\n  ERROR     12345\n"),
            "{rapor}"
        );
    }

    #[test]
    fn karisik_zaman_bicimlerinde_ilk_son_ve_siralama_dogru() {
        // Aynı günde metin ve JSON kayıtları: metin olarak karşılaştırılsa " " < "T" olduğu
        // için metin biçimindeki her kayıt JSON'dakilerden eski sayılırdı. Raporun saat dilimi
        // JSON'daki +00:00; dilimsiz kayıtlar bu dilimde sayılır.
        let metin = [
            "[2026-10-24 10:00:00] local.ERROR: Önbellek dolu",
            r#"{"message":"Önbellek dolu","context":{},"level_name":"ERROR","datetime":"2026-10-24T09:00:00+00:00"}"#,
            r#"{"message":"Kuyruk durdu","context":{},"level_name":"ERROR","datetime":"2026-10-24T11:00:00+00:00"}"#,
            "[2026-10-24 09:30:00] local.ERROR: Disk doldu",
        ]
        .join("\n");
        let ayarlar = RaporAyarlari {
            siralama: Siralama::Yeni,
            ..RaporAyarlari::default()
        };
        let analiz = kaliplari_cikar(&depo::metinden(&metin), &ayarlar);
        let satirlar: Vec<(&str, String, String)> = analiz
            .satirlar
            .iter()
            .map(|satir| {
                (
                    satir.kalip.as_str(),
                    satir.ilk.to_string(),
                    satir.son.to_string(),
                )
            })
            .collect();
        let satir = |kalip, ilk: &str, son: &str| (kalip, ilk.to_string(), son.to_string());
        assert_eq!(
            satirlar,
            [
                satir("Kuyruk durdu", "2026-10-24 11:00:00", "2026-10-24 11:00:00"),
                satir("Disk doldu", "2026-10-24 09:30:00", "2026-10-24 09:30:00"),
                satir(
                    "Önbellek dolu",
                    "2026-10-24 09:00:00",
                    "2026-10-24 10:00:00"
                ),
            ]
        );
    }

    #[test]
    fn saat_dilimi_aciklamasi() {
        let ozet = |verildi, cevrilen, dilimler: &[&str], yazilmamis, kayit_sayisi| {
            SaatDilimiOzeti {
                dilim: TimeZone::parse("+03:00").unwrap(),
                verildi,
                sayilar: DilimSayilari {
                    cevrilen,
                    cevrilen_dilimler: dilimler
                        .iter()
                        .map(|dilim| TimeZone::parse(dilim).unwrap())
                        .collect(),
                    yazilmamis,
                },
                kayit_sayisi,
            }
            .aciklama()
        };
        assert_eq!(ozet(false, 0, &[], 0, 5), "+03:00");
        assert_eq!(ozet(true, 0, &[], 0, 5), "+03:00 (--saat-dilimi)");
        assert_eq!(
            ozet(false, 420, &["+02:00"], 0, 500),
            "+03:00; 420 kayıt +02:00 diliminden çevrildi"
        );
        // Dilimler küçükten büyüğe; üçten fazlası sayılır
        assert_eq!(
            ozet(false, 7, &["+02:00", "+01:00"], 0, 9),
            "+03:00; 7 kayıt başka dilimlerden çevrildi (+01:00 ve +02:00)"
        );
        assert_eq!(
            ozet(false, 7, &["+04:00", "-05:00", "+00:00", "+01:00"], 0, 9),
            "+03:00; 7 kayıt başka dilimlerden çevrildi (-05:00, +00:00, +01:00 ve +04:00)"
        );
        assert_eq!(
            ozet(
                false,
                7,
                &["+04:00", "-05:00", "+00:00", "+02:00", "+01:00"],
                0,
                9
            ),
            "+03:00; 7 kayıt başka dilimlerden çevrildi (-05:00, +00:00, +01:00 ve 2 dilim daha)"
        );
        assert_eq!(
            ozet(true, 0, &[], 5, 5),
            "+03:00 (--saat-dilimi); kayıtlarda saat dilimi yazılı değil, zamanlar logdaki gibi"
        );
        assert_eq!(
            ozet(false, 3, &["+02:00"], 2, 9),
            "+03:00; 3 kayıt +02:00 diliminden çevrildi; 2 kaydın saat dilimi yazılmamış, bu dilimde sayıldı"
        );
    }

    #[test]
    fn son_suresi_raporun_dilimindeki_en_yeni_kayittan() {
        // 12:00+03:00 en yeni gibi görünür ama 09:00+00:00'dır. En yeni kayıt 11:00; son bir
        // saat 10:00'dan başlar.
        let metin = "[2026-10-24T10:00:00+00:00] local.ERROR: Bir\n\
                     [2026-10-24T12:00:00+03:00] local.ERROR: İki\n\
                     [2026-10-24T11:00:00+00:00] local.ERROR: Üç";
        let ayarlar = RaporAyarlari {
            filtre: Filtre {
                son: Some(3_600),
                ..Filtre::default()
            },
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("a.log", metin, &ayarlar).unwrap();
        let filtre = ozet.filtre.as_ref().unwrap();
        assert_eq!(
            filtre.baslangic,
            Some(DateTime::from_record("2026-10-24 10:00:00"))
        );
        assert_eq!(filtre.kayit_sayisi, 2);
        // Dilim verilirse sınır da o dilimdedir
        let ayarlar = RaporAyarlari {
            saat_dilimi: TimeZone::parse("+03:00"),
            ..ayarlar
        };
        let ozet = Ozet::metinden("a.log", metin, &ayarlar).unwrap();
        let filtre = ozet.filtre.as_ref().unwrap();
        assert_eq!(
            filtre.baslangic,
            Some(DateTime::from_record("2026-10-24 13:00:00"))
        );
        assert_eq!(filtre.kayit_sayisi, 2);
        assert_eq!(
            ozet.zaman_araligi,
            Some((
                DateTime::from_record("2026-10-24 13:00:00"),
                DateTime::from_record("2026-10-24 14:00:00")
            ))
        );
    }

    #[test]
    fn her_siralama_adindan_geri_bulunur() {
        for siralama in Siralama::HEPSI {
            assert_eq!(Siralama::ayristir(siralama.ad()), Some(siralama));
        }
        assert_eq!(Siralama::ayristir("rastgele"), None);
    }

    #[test]
    fn zaman_tek_gunde_saat_cok_gunde_tarihle_gosterilir() {
        let zaman = DateTime::from_record;
        assert_eq!(
            zaman_goster(zaman("2026-10-24 14:03:11"), ZamanGosterimi::Saat),
            "14:03:11"
        );
        assert_eq!(
            zaman_goster(zaman("2026-10-24 14:03:11"), ZamanGosterimi::AyGun),
            "10-24 14:03:11"
        );
        assert_eq!(
            zaman_goster(zaman("2025-07-23 14:03:11"), ZamanGosterimi::Tarih),
            "2025-07-23 14:03:11"
        );
        assert_eq!(
            ZamanGosterimi::Tarih.genislik(),
            "2025-07-23 14:03:11".len()
        );
    }

    #[test]
    fn cok_yillik_logda_yil_da_gosterilir() {
        // Yıl dönümünde de (31 Aralık → 1 Ocak) yıl gösterilir: "12-31" ile "01-01" yanıltırdı
        for (metin, gosterim) in [
            (
                "[2025-07-23 08:37:53] local.ERROR: Eski\n[2026-08-06 10:23:59] local.ERROR: Yeni",
                ZamanGosterimi::Tarih,
            ),
            (
                "[2025-12-31 23:59:59] local.ERROR: a\n[2026-01-01 00:00:01] local.ERROR: b",
                ZamanGosterimi::Tarih,
            ),
            (
                "[2026-01-01 00:00:01] local.ERROR: a\n[2026-12-31 23:59:59] local.ERROR: b",
                ZamanGosterimi::AyGun,
            ),
        ] {
            let ozet = Ozet::metinden("a.log", metin, &RaporAyarlari::default()).unwrap();
            assert_eq!(ozet.zaman_gosterimi(), gosterim, "{metin}");
        }

        let metin = "[2025-07-23 08:37:53] local.ERROR: Göç başarısız\n\
                     [2026-08-06 10:23:59] local.ERROR: Göç başarısız";
        let ozet = Ozet::metinden("a.log", metin, &RaporAyarlari::default()).unwrap();
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let rapor = String::from_utf8(cikti).unwrap();
        assert!(
            rapor.ends_with(
                "  adet  seviye     ilk                  son                  kalıp\n     2  ERROR      2025-07-23 08:37:53  2026-08-06 10:23:59  Göç başarısız\n"
            ),
            "{rapor}"
        );
    }

    #[test]
    fn ayni_kalipta_en_yuksek_seviye_ve_zaman_araligi_tutulur() {
        let metin = [
            "[2026-10-24 10:00:05] local.WARNING: Kuyruk dolu",
            "[2026-10-24 10:00:01] local.ERROR: Kuyruk dolu",
            "[2026-10-24 10:00:09] local.INFO: Kuyruk dolu",
        ]
        .join("\n");
        let analiz = kaliplari_cikar(&depo::metinden(&metin), &RaporAyarlari::default());

        assert_eq!(analiz.satirlar.len(), 1);
        let satir = &analiz.satirlar[0];
        assert_eq!(satir.adet, 3);
        assert_eq!(satir.seviye, Seviye::Error);
        assert_eq!(satir.ilk, DateTime::from_record("2026-10-24 10:00:01"));
        assert_eq!(satir.son, DateTime::from_record("2026-10-24 10:00:09"));
    }

    /// Tekrarlanabilir sözde rastgele sayılar (xorshift64*).
    struct Rastgele(u64);

    impl Rastgele {
        /// 0 ile `ust` arasında (`ust` hariç) bir sayı.
        fn sayi(&mut self, ust: usize) -> usize {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            (x.wrapping_mul(0x2545_F491_4F6C_DD1D) % ust as u64) as usize
        }

        fn sec<'a>(&mut self, secenekler: &[&'a str]) -> &'a str {
            secenekler[self.sayi(secenekler.len())]
        }
    }

    /// Bir kalıp satırının karşılaştırılan alanları: kalıp, adet, seviye, ilk, son, örnek ve
    /// konum.
    type Satir = (
        String,
        usize,
        Seviye,
        String,
        String,
        String,
        Option<String>,
    );

    /// `rastgele_log`'un yazdığı istisnalar: `app/Services`'teki sınıf (dosyanın adı da odur),
    /// istisnanın sınıfı, uygulama kodundaki satırın fonksiyonu ve satırları. Kod değişmiş gibi
    /// aynı hata iki satırda görünür.
    const ISTISNALAR: [(&str, &str, &str, [u32; 2]); 2] = [
        ("Sepet1", "RuntimeException", "olustur", [12, 15]),
        ("Sepet2", "LogicException", "iptal", [20, 24]),
    ];

    /// Başvuru tablosunda bir grup: küme, parmak izinin satırsız hali (dosya ve gerisi), en
    /// yeni kaydın zamanı ve satırı, tablo satırı.
    type BasvuruGrubu = (usize, Option<(String, String)>, (DateTime, u32), Satir);

    /// v0.1.0'ın kalıp tablosu (`rastgele_log`'un logları için): her kaydın maskeli mesajı
    /// logdaki sırayla, önbelleksiz Drain'den geçer; kayıtlar küme numarasına ve parmak izine
    /// göre gruplanır. Grubun ilk ve son zamanı zamanı en küçük ve en büyük olan ilk kayıttan,
    /// örneği ilk kaydından. Parmak izi satıra bağlı değildir; gösterilen satır en yeni
    /// kaydınkidir, aynı andakilerden logda sonra gelenin.
    fn kayit_kayit_tablo(metin: &str, ayarlar: &Settings) -> Vec<Satir> {
        let (kayitlar, _) = crate::kayit::deneme::topla(metin);
        let maskeliler: Vec<String> = kayitlar
            .iter()
            .map(|kayit| crate::mask::mask(&kayit.mesaj).into_owned())
            .collect();
        let (kumeler, numaralar) = crate::drain::cluster(ayarlar, &maskeliler);
        let mut gruplar: Vec<BasvuruGrubu> = Vec::new();
        for (kayit, kume) in kayitlar.iter().zip(numaralar) {
            let zaman = DateTime::from_record(&kayit.zaman);
            // Yığın izindeki uygulama satırı: `#0 /var/www/magaza/app/Services/Sepet1.php(15): ...`
            let istisna = ISTISNALAR.iter().find_map(|&(sinif_adi, sinif, metot, _)| {
                let cerceve = format!("/app/Services/{sinif_adi}.php(");
                kayit.devam.iter().find_map(|satir| {
                    let (_, sonrasi) = satir.split_once(&cerceve)?;
                    let satir_no: u32 = sonrasi.split(')').next()?.parse().ok()?;
                    let dosya = format!("app/Services/{sinif_adi}.php");
                    Some(((dosya, format!(", {metot}() ({sinif})")), satir_no))
                })
            });
            let (kimlik, satir_no) = match istisna {
                Some((kimlik, satir_no)) => (Some(kimlik), satir_no),
                None => (None, 0),
            };
            match gruplar
                .iter_mut()
                .find(|(numara, grup_kimligi, _, _)| *numara == kume && *grup_kimligi == kimlik)
            {
                Some((_, _, en_yeni, satir)) => {
                    satir.1 += 1;
                    satir.2 = satir.2.max(kayit.seviye);
                    if zaman < DateTime::from_record(&satir.3) {
                        satir.3 = kayit.zaman.clone();
                    }
                    if zaman > DateTime::from_record(&satir.4) {
                        satir.4 = kayit.zaman.clone();
                    }
                    // Kayıtlar logdaki sırayla: aynı andaki kayıt daha yenidir
                    if zaman >= en_yeni.0 {
                        *en_yeni = (zaman, satir_no);
                    }
                }
                None => gruplar.push((
                    kume,
                    kimlik,
                    (zaman, satir_no),
                    (
                        kumeler[kume].text(),
                        1,
                        kayit.seviye,
                        kayit.zaman.clone(),
                        kayit.zaman.clone(),
                        kayit.mesaj.clone(),
                        None,
                    ),
                )),
            }
        }
        let mut satirlar: Vec<Satir> = gruplar
            .into_iter()
            .map(|(_, kimlik, (_, satir_no), mut satir)| {
                satir.6 = kimlik.map(|(dosya, gerisi)| format!("{dosya}:{satir_no}{gerisi}"));
                satir
            })
            .collect();
        satirlar.sort();
        satirlar
    }

    /// Rastgele bir log. `bolunmeye_yatkin`: mesajların çoğu üç konumu yüzlerce farklı ad
    /// alan, sonu sayılı uzun mesajlardır; bazı ad üçlüleri sık tekrarlanır. İlk turda bu
    /// konumlar değişken bulunur, ikinci turda aynı mesajın kayıtları sıraya bağlı olarak farklı
    /// kümelere düşebilir: alt gruplar bölünür. Değilse birkaç türden karışık mesajlar.
    /// `istisnali`: uzun mesajların yarısı iki istisnadan birini (`ISTISNALAR`) taşır.
    fn rastgele_log(
        rastgele: &mut Rastgele,
        adet: usize,
        ad_sayisi: usize,
        bolunmeye_yatkin: bool,
        istisnali: bool,
    ) -> String {
        let a = [
            "güncellenemedi",
            "boşaltılamadı",
            "kaydedilemedi",
            "silinemedi",
        ];
        let b = ["web", "mobil", "api"];
        let c = ["tarayıcı", "uygulama"];
        let d = ["kapalı", "açık"];
        let ad = |sira: usize| -> String {
            [sira / 676, sira / 26, sira]
                .iter()
                .map(|basamak| char::from(b'a' + (basamak % 26) as u8))
                .collect()
        };
        let kucuk_havuz = 1 + rastgele.sayi(3);
        let mut satirlar = Vec::with_capacity(adet);
        let mut saniye = 36_000;
        for _ in 0..adet {
            saniye += rastgele.sayi(4) as i64;
            let tur = if bolunmeye_yatkin {
                if rastgele.sayi(5) == 0 { 2 } else { 4 }
            } else {
                rastgele.sayi(5)
            };
            let mesaj = match tur {
                0 => format!(
                    "Sepet {} kullanıcı {} oturumu {} {}",
                    rastgele.sec(&a),
                    rastgele.sayi(999),
                    rastgele.sec(&d),
                    rastgele.sec(&b)
                ),
                1 => format!("Bilinmeyen kullanıcı: {}", ad(rastgele.sayi(ad_sayisi))),
                2 => format!("Kuyruk {} dolu", rastgele.sayi(50)),
                3 => format!(
                    "Ödeme {} {} {} reddedildi",
                    rastgele.sec(&b),
                    rastgele.sec(&d),
                    ad(rastgele.sayi(30))
                ),
                _ => {
                    let havuz = if rastgele.sayi(3) == 0 {
                        kucuk_havuz
                    } else {
                        ad_sayisi
                    };
                    format!(
                        "Sepet {} {} {} {} {} {} {}",
                        ad(rastgele.sayi(havuz)),
                        ad(rastgele.sayi(havuz)),
                        ad(rastgele.sayi(havuz)),
                        rastgele.sec(&d),
                        rastgele.sec(&b),
                        rastgele.sec(&c),
                        rastgele.sayi(999)
                    )
                }
            };
            let seviye = rastgele.sec(&["ERROR", "WARNING", "INFO"]);
            let mut kayit = format!(
                "[{}] local.{seviye}: {mesaj}",
                DateTime::from_epoch_seconds(saniye)
            );
            if istisnali && tur == 4 && rastgele.sayi(2) == 0 {
                let (sinif_adi, sinif, metot, satirlar) = ISTISNALAR[rastgele.sayi(2)];
                // Satır zamandan seçilir: rastgele sayıların sırası değişmesin
                let satir = satirlar[usize::from(saniye % 3 == 0)];
                kayit.push_str(&format!(
                    " {{\"exception\":\"[object] ({sinif}(code: 0): {mesaj} at /var/www/magaza/vendor/firma/paket/src/A.php:3)\n[stacktrace]\n#0 /var/www/magaza/app/Services/{sinif_adi}.php({satir}): A->b()\n#1 /var/www/magaza/vendor/firma/paket/src/C.php(9): App\\\\Services\\\\{sinif_adi}->{metot}()\n#2 {{main}}\n\"}} "
                ));
            }
            satirlar.push(kayit);
        }
        // Biraz karışık sıra: ilk ve son zamanlar sıraya bakılarak seçilir
        for _ in 0..adet / 20 {
            let (x, y) = (rastgele.sayi(adet), rastgele.sayi(adet));
            satirlar.swap(x, y);
        }
        satirlar.join("\n")
    }

    /// Logun kalıp tablosunu her kaydı önbelleksiz kümeleyen başvuru tablosuyla karşılaştırır.
    /// Özet, ikinci turda bölünen alt grupların örneklerini yeniden okuyarak tamamlar. Bölünen
    /// (örneği tamamlanan) alt grup sayısını döndürür.
    fn tablo_kayit_kayit_ayni_mi(metin: &str) -> usize {
        let ayarlar = RaporAyarlari {
            ilk: None,
            ..RaporAyarlari::default()
        };
        let bolunen = depo::metinden_ayarlarla(metin, &ayarlar.drain)
            .alt_gruplar()
            .iter()
            .filter(|alt| !alt.ornek_kesin())
            .count();
        let ozet = Ozet::metinden("a.log", metin, &ayarlar).unwrap();
        assert_eq!(
            tablo(&ozet.analiz),
            kayit_kayit_tablo(metin, &ayarlar.drain)
        );
        bolunen
    }

    /// Kalıp tablosunun karşılaştırılan alanları, sıralanmış olarak.
    fn tablo(analiz: &KalipAnalizi) -> Vec<Satir> {
        let mut satirlar: Vec<Satir> = analiz
            .satirlar
            .iter()
            .map(|satir| {
                (
                    satir.kalip.clone(),
                    satir.adet,
                    satir.seviye,
                    satir.ilk.to_string(),
                    satir.son.to_string(),
                    satir.ornek.clone(),
                    satir.parmak_izi.as_ref().map(ToString::to_string),
                )
            })
            .collect();
        satirlar.sort();
        satirlar
    }

    #[test]
    fn kalip_tablosu_kayit_kayit_kumelemeyle_ayni() {
        // Depo kayıtları okunurken önbellekli Drain'le kümeler; Drain değişken bir konum
        // bulursa okuma bitince ikinci kez. Tablo, her kaydı önbelleksiz kümelemekle birebir
        // aynı olmalı.
        let mut rastgele = Rastgele(0x9E37_79B9_7F4A_7C15);
        for deneme in 0..16 {
            let ad_sayisi = [20, 150, 400][deneme % 3];
            let adet = 200 + rastgele.sayi(500);
            let metin = rastgele_log(
                &mut rastgele,
                adet,
                ad_sayisi,
                deneme % 2 == 0,
                deneme % 4 < 2,
            );
            tablo_kayit_kayit_ayni_mi(&metin);
        }
    }

    #[test]
    fn ikinci_turda_bolunen_alt_grubun_ornegi_yeniden_okunur() {
        // Bu tohumla üretilen logda Drain ikinci tura girer ve beş alt grup bölünür
        let mut rastgele = Rastgele(116u64.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let adet = 150 + rastgele.sayi(250);
        let ad_sayisi = 120 + rastgele.sayi(300);
        let metin = rastgele_log(&mut rastgele, adet, ad_sayisi, true, false);
        let (kayitlar, _) = crate::kayit::deneme::topla(&metin);

        let mut depo = depo::metinden(&metin);
        let tahmini: Vec<(usize, String)> = depo
            .alt_gruplar()
            .iter()
            .filter(|alt| !alt.ornek_kesin())
            .map(|alt| (alt.ilk_kayit(), alt.ornek().to_owned()))
            .collect();
        assert_eq!(tahmini.len(), 5);
        let mut kaynak = YenidenOkuyucu::new(
            Cursor::new(metin.as_bytes()),
            depo.dizin().clone(),
            None,
            None,
        );
        depo.ornekleri_tamamla(&mut kaynak).unwrap();
        // Bölünen parçanın örneği artık ilk kaydının kendi mesajı; tahmini örnek (aynı maskeli
        // mesajlı ilk kaydınki) en az birinde farklıydı
        let mut farkli = 0;
        for (kayit, tahmin) in &tahmini {
            let alt = depo
                .alt_gruplar()
                .iter()
                .find(|alt| alt.ilk_kayit() == *kayit)
                .unwrap();
            assert!(alt.ornek_kesin());
            assert_eq!(alt.ornek(), kayitlar[*kayit].mesaj);
            farkli += usize::from(alt.ornek() != tahmin);
        }
        assert!(farkli > 0);
        assert_eq!(tablo_kayit_kayit_ayni_mi(&metin), 5);
    }

    /// Logun bütün kayıtlarını aynı ana taşır: `[1970-01-01 10:00:00]`.
    fn ayni_anda(metin: &str) -> String {
        metin
            .lines()
            .map(|satir| match satir.get(20..) {
                Some(geri) if satir.as_bytes().get(20) == Some(&b']') => {
                    format!("[1970-01-01 10:00:00{geri}")
                }
                _ => satir.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn bolunen_alt_grubun_en_gec_kaydi_da_bulunur() {
        // Bütün kayıtlar aynı anda: bir satırın konumu logda en sonra gelen kaydınınkidir.
        // Bu tohumlarla üretilen loglarda ikinci turda bölünen alt gruplar var; parçaların en
        // geç kayıtları da yeniden bulunmalı.
        for tohum in [4u64, 17, 37] {
            let mut rastgele = Rastgele(tohum.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let adet = 150 + rastgele.sayi(250);
            let ad_sayisi = 120 + rastgele.sayi(300);
            let metin = ayni_anda(&rastgele_log(&mut rastgele, adet, ad_sayisi, true, true));
            assert!(metin.starts_with("[1970-01-01 10:00:00] "), "{tohum}");
            assert!(tablo_kayit_kayit_ayni_mi(&metin) > 0, "{tohum}");
        }
    }

    #[test]
    fn bolunen_parcanin_ornegi_satirin_ornegi_olabilir() {
        // Bu tohumla üretilen logda ikinci turda bölünen bir parça, kendi satırının (küme ve
        // parmak izi) ilk kaydını taşır: satırın örneği yeniden okunan mesajdır. Özet örnekleri
        // tamamlamasaydı tablo başvurudan ayrılırdı.
        let mut rastgele = Rastgele(254u64.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let adet = 150 + rastgele.sayi(250);
        let ad_sayisi = 120 + rastgele.sayi(300);
        let metin = rastgele_log(&mut rastgele, adet, ad_sayisi, true, true);
        let ayarlar = RaporAyarlari {
            ilk: None,
            ..RaporAyarlari::default()
        };
        let tamamlanmadan = tablo(&kaliplari_cikar(&depo::metinden(&metin), &ayarlar));
        let ozet = Ozet::metinden("a.log", &metin, &ayarlar).unwrap();
        assert_ne!(tamamlanmadan, tablo(&ozet.analiz));
        assert!(tablo_kayit_kayit_ayni_mi(&metin) > 0);
    }

    #[test]
    fn farkli_dilimli_kayitlarda_ilk_ve_son_cevrilmis_zamana_gore() {
        // Aynı kalıbın iki seviyesi iki alt gruptur. Raporun saat dilimi JSON kaydındaki
        // +00:00: 10:09+03:00'daki WARNING kaydı 07:09'dur, kalıbın ilk kaydı odur. Metin
        // olarak ya da saat dilimi yok sayılarak karşılaştırılsaydı en son o görünürdü.
        let metin = [
            "[2026-10-24 10:05:00] local.INFO: Kuyruk dolu",
            r#"{"message":"Kuyruk dolu","level_name":"WARNING","datetime":"2026-10-24T10:00:00.5+00:00"}"#,
            "[2026-10-24 10:00:00] local.INFO: Kuyruk dolu",
            "[2026-10-24T10:09:00+03:00] local.WARNING: Kuyruk dolu",
            "[2026-10-24 10:09:00] local.INFO: Kuyruk dolu",
        ]
        .join("\n");
        let analiz = kaliplari_cikar(&depo::metinden(&metin), &RaporAyarlari::default());
        assert_eq!(analiz.satirlar.len(), 1);
        let satir = &analiz.satirlar[0];
        assert_eq!(satir.adet, 5);
        assert_eq!(satir.seviye, Seviye::Warning);
        assert_eq!(satir.ilk, DateTime::from_record("2026-10-24 07:09:00"));
        assert_eq!(satir.son, DateTime::from_record("2026-10-24 10:09:00"));
        assert_eq!(analiz.alt_grup_satiri, [0, 0]);
    }

    #[test]
    fn siralama_secenegi_tabloyu_dizer() {
        // Beş kalıp. Eşitlikler bilerek kuruldu: her sıralamanın ikinci ölçütü, satırların
        // ilk görülme sırasından farklı bir sonuç verir; ikinci ölçüt silinirse test bozulur.
        //
        //   kalıp               seviye   adet  ilk
        //   Stok azaldı         WARNING  1     10:00:00
        //   Sepet güncellendi   INFO     3     10:00:01
        //   Kargo hazırlandı    INFO     1     10:00:04
        //   Ödeme reddedildi    ERROR    1     10:00:04
        //   Disk doluyor        WARNING  2     10:00:05
        let metin = [
            "[2026-10-24 10:00:00] local.WARNING: Stok azaldı",
            "[2026-10-24 10:00:01] local.INFO: Sepet güncellendi",
            "[2026-10-24 10:00:02] local.INFO: Sepet güncellendi",
            "[2026-10-24 10:00:03] local.INFO: Sepet güncellendi",
            "[2026-10-24 10:00:04] local.INFO: Kargo hazırlandı",
            "[2026-10-24 10:00:04] local.ERROR: Ödeme reddedildi",
            "[2026-10-24 10:00:05] local.WARNING: Disk doluyor",
            "[2026-10-24 10:00:06] local.WARNING: Disk doluyor",
        ]
        .join("\n");

        for (siralama, beklenen) in [
            // Seviye; aynı seviyede adet (Disk 2 > Stok 1, Sepet 3 > Kargo 1)
            (
                Siralama::Onem,
                [
                    "Ödeme reddedildi",
                    "Disk doluyor",
                    "Stok azaldı",
                    "Sepet güncellendi",
                    "Kargo hazırlandı",
                ],
            ),
            // Adet; aynı adette seviye (Ödeme > Stok > Kargo)
            (
                Siralama::Adet,
                [
                    "Sepet güncellendi",
                    "Disk doluyor",
                    "Ödeme reddedildi",
                    "Stok azaldı",
                    "Kargo hazırlandı",
                ],
            ),
            // İlk görülme, en yeni önce; aynı anda seviye (Ödeme > Kargo)
            (
                Siralama::Yeni,
                [
                    "Disk doluyor",
                    "Ödeme reddedildi",
                    "Kargo hazırlandı",
                    "Sepet güncellendi",
                    "Stok azaldı",
                ],
            ),
        ] {
            // Yapı güncelleme sözdizimi: siralama dışındaki alanlar varsayılandan gelir
            let ayarlar = RaporAyarlari {
                siralama,
                ..RaporAyarlari::default()
            };
            let analiz = kaliplari_cikar(&depo::metinden(&metin), &ayarlar);
            let kaliplar: Vec<&str> = analiz
                .satirlar
                .iter()
                .map(|satir| satir.kalip.as_str())
                .collect();
            assert_eq!(kaliplar, beklenen, "{siralama:?}");
        }
    }

    #[test]
    fn ayni_kalip_farkli_konumda_ayri_satirlara_bolunur() {
        // Aynı mesaj: ikisi aynı denetleyiciden, biri bir servisten, biri istisnasız
        let metin = r#"[2026-10-24 10:00:00] local.ERROR: Undefined array key "id" {"exception":"[object] (ErrorException(code: 0): Undefined array key \"id\" at /var/www/app/Http/Controllers/SepetController.php:30)"}
[2026-10-24 10:05:00] local.ERROR: Undefined array key "id" {"exception":"[object] (ErrorException(code: 0): Undefined array key \"id\" at /var/www/app/Services/FaturaServisi.php:12)"}
[2026-10-24 10:09:00] local.ERROR: Undefined array key "id" {"exception":"[object] (ErrorException(code: 0): Undefined array key \"id\" at /var/www/app/Http/Controllers/SepetController.php:30)"}
[2026-10-24 10:10:00] local.ERROR: Undefined array key "id""#;
        let analiz = kaliplari_cikar(&depo::metinden(metin), &RaporAyarlari::default());

        assert_eq!(analiz.kalip_sayisi, 1);
        let satirlar: Vec<(usize, Option<String>)> = analiz
            .satirlar
            .iter()
            .map(|satir| {
                (
                    satir.adet,
                    satir.parmak_izi.as_ref().map(|iz| iz.to_string()),
                )
            })
            .collect();
        assert_eq!(
            satirlar,
            [
                (
                    2,
                    Some(
                        "/var/www/app/Http/Controllers/SepetController.php:30 (ErrorException)"
                            .to_string()
                    )
                ),
                (
                    1,
                    Some("/var/www/app/Services/FaturaServisi.php:12 (ErrorException)".to_string())
                ),
                (1, None),
            ]
        );
    }

    #[test]
    fn ornek_logda_kalip_bilgileri_dogru() {
        let analiz = kaliplari_cikar(&depo::metinden(ORNEK_LOG), &RaporAyarlari::default());

        assert_eq!(analiz.ham_mesaj_sayisi, 45);
        assert_eq!(analiz.maskeli_mesaj_sayisi, 27);
        assert_eq!(analiz.kalip_sayisi, 23);
        // Bir kalıp iki farklı yerden geldiği için iki satıra bölünür
        assert_eq!(analiz.satirlar.len(), 24);

        // En önemli kalıp başta: 17:05'teki Redis çöküşü
        let ilk = &analiz.satirlar[0];
        assert_eq!(ilk.seviye, Seviye::Critical);
        assert!(ilk.kalip.starts_with("Redis bağlantısı kurulamadı"));
        assert_eq!(
            (ilk.ilk.to_string(), ilk.son.to_string()),
            (
                "2026-10-24 17:05:13".to_string(),
                "2026-10-24 17:06:45".to_string()
            )
        );
        assert!(ilk.ornek.contains("10.0.3.12:6379"));
        assert_eq!(
            ilk.parmak_izi.as_ref().map(|iz| iz.to_string()).as_deref(),
            Some("app/Http/Middleware/HizSiniri.php:22, handle() (RedisException)")
        );

        // Aynı PHP mesajı iki ayrı denetleyiciden geliyor: iki ayrı hata
        let konumlar: Vec<String> = analiz
            .satirlar
            .iter()
            .filter(|satir| satir.kalip == r#"Attempt to read property "ad" on null"#)
            .filter_map(|satir| satir.parmak_izi.as_ref().map(|iz| iz.to_string()))
            .collect();
        assert_eq!(
            konumlar,
            [
                "app/Http/Controllers/KategoriController.php:54, goster() (ErrorException)",
                "app/Http/Controllers/UrunController.php:72, goster() (ErrorException)",
            ]
        );

        // 15:00'teki deploy'dan hemen sonra başlayan hata
        let kargo = analiz
            .satirlar
            .iter()
            .find(|satir| satir.kalip.contains("kargo_ucreti"))
            .unwrap();
        assert_eq!(kargo.adet, 4);
        assert_eq!(kargo.ilk, DateTime::from_record("2026-10-24 15:02:11"));

        // 16:10–16:16 arasındaki ödeme zaman aşımı patlaması
        let curl = analiz
            .satirlar
            .iter()
            .find(|satir| satir.kalip.starts_with("cURL error"))
            .unwrap();
        assert_eq!(curl.adet, 6);
        assert_eq!(
            (curl.ilk, curl.son),
            (
                DateTime::from_record("2026-10-24 16:10:02"),
                DateTime::from_record("2026-10-24 16:16:02")
            )
        );
    }

    #[test]
    fn ozet_ornek_log_icin_dogru_yazilir() {
        let metin = metin_raporu(ORNEK_LOG, &RaporAyarlari::default());

        assert!(metin.starts_with("ornek.log: 205 satır\n"));
        assert!(metin.contains("\nSeviyeler:\n  CRITICAL     2\n  ERROR       16\n"));
        assert!(metin.contains(
            "Kalıplar: 45 farklı mesaj → maskeleyince 27 → Drain ile 23 kalıp (eşik 0,7) → parmak iziyle 24 grup\n"
        ));
        assert!(metin.contains("\n  adet  seviye     ilk       son       kalıp\n"));
        assert!(metin.contains("\n     2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı"));
        assert!(metin.contains(
            "örnek: Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]"
        ));
        // Konum satırı da kalıp sütununun hizasında başlar
        assert!(metin.contains(
            "\n                                       konum: app/Http/Middleware/HizSiniri.php:22, handle() (RedisException)\n"
        ));
        // 24 satırın 10'u gösterildi; kalanlar söylenir
        assert!(metin.ends_with("\n  … 14 satır daha; tümünü görmek için --hepsi\n"));
    }

    #[test]
    fn ilk_ve_hepsi_tablonun_uzunlugunu_belirler() {
        let ilk_uc = metin_raporu(
            ORNEK_LOG,
            &RaporAyarlari {
                ilk: Some(3),
                ..RaporAyarlari::default()
            },
        );
        assert!(ilk_uc.contains("\n  … 21 satır daha; tümünü görmek için --hepsi\n"));
        // Üçüncü satır gösterilir, dördüncü (SQLSTATE) gösterilmez
        assert!(ilk_uc.contains("kargo_ucreti"));
        assert!(!ilk_uc.contains("SQLSTATE"));

        let hepsi = metin_raporu(
            ORNEK_LOG,
            &RaporAyarlari {
                ilk: None,
                ..RaporAyarlari::default()
            },
        );
        assert!(!hepsi.contains("satır daha"));
        // Önem sırasında en altta kalan DEBUG kalıbı da gösterilir
        assert!(hepsi.contains("Sepet önbellekten okundu"));
        assert!(!ilk_uc.contains("Sepet önbellekten okundu"));
    }

    /// Özetin hiçbir alanında kalmaz: satırlarda, değerlerinde, konumlarında, önceki istisnalarda,
    /// `<DIGER>`in içindekilerde, ani artışlarda, sürüm klasöründe, dosya adlarında.
    #[test]
    fn ogrenilen_deger_ozetin_hicbir_alaninda_kalmaz() {
        const DEGER: &str = "kvz!Bahcesi";
        let kayit = |sira: usize, mesaj: &str, son: &str| {
            let (saat, dakika, saniye) = (10 + sira / 3600, sira / 60 % 60, sira % 60);
            format!("[2026-10-24 {saat}:{dakika:02}:{saniye:02}] a.ERROR: {mesaj}{son}\n")
        };
        let istisna = |sira: usize, surum: &str| {
            let yer = format!("/srv/{DEGER}/releases/{surum}/app/{DEGER}");
            kayit(
                sira,
                "Ödeme reddedildi",
                &format!(
                    " {{\"exception\":\"[object] (App\\\\Hata(code: 0): giden {DEGER} at {yer}/A.php:3)\n[stacktrace]\n#0 {yer}/B.php(5): App\\\\B->calis()\n#1 {{main}}\n\n[previous exception] [object] (App\\\\Ic(code: 0): giden {DEGER} at {yer}/C.php:3)\n[stacktrace]\n#0 {{main}}\n\"}}"
                ),
            )
        };
        // Hiçbir kalıba uymayan uzun mesajlar belleği bitirir, sonrakiler `<DIGER>`e girer
        let sel = |sira: usize| {
            let kelime = format!("k{}z ", sira * 7919);
            kayit(sira, &format!("{DEGER} {}", kelime.repeat(sira - 150)), "")
        };
        let duz = |sira: usize| kayit(sira, &format!("giden {DEGER} ve {}", sira % 7), "");
        let surumler: String = (0..150)
            .map(|sira| istisna(sira, if sira < 75 { "41" } else { "42" }))
            .collect();
        let metin = surumler
            + &(150..500)
                .map(sel)
                .chain((500..620).map(duz))
                .collect::<String>();
        let an = |metin: &str| DateTime::from_record(metin);
        let surum = Nokta::Surum(Some(Gecis {
            klasor: Some(format!("/srv/{DEGER}/releases")),
            eski: "41".to_owned(),
            yeni: "42".to_owned(),
            eskinin_sonu: an("2026-10-24 10:01:14"),
            yeninin_ilki: an("2026-10-24 10:01:15"),
            surenler: Vec::new(),
        }));
        let alanlari = |ozet: &Ozet| {
            let bolumler = (&ozet.karsilastirma, &ozet.ani_artislar);
            format!("{} {:?} {bolumler:?}", ozet.dosya, ozet.analiz)
        };
        let artisli = deneme_logu().replace("Kuyruk dolu", &format!("Kuyruk {DEGER} dolu")) + "\n";
        let sinirli = RaporAyarlari {
            bellek_siniri: Some(200_000),
            ..RaporAyarlari::default()
        };
        let artis = RaporAyarlari {
            ani_artis: Some(1),
            ..RaporAyarlari::default()
        };
        let karsilastirma = RaporAyarlari {
            karsilastir: Some(surum),
            ..RaporAyarlari::default()
        };
        // Öğrenilmezse değerin her çalıştırmada asıl bakılan yerde de görünmesi beklenir
        let tanikta: fn(&Ozet) -> String = |ozet| {
            let satirlar = ozet.analiz.satirlar.iter();
            format!(
                "{:?}",
                satirlar.flat_map(|s| &s.taniklar).collect::<Vec<_>>()
            )
        };
        let artista: fn(&Ozet) -> String = |ozet| format!("{:?}", ozet.ani_artislar);
        let geciste: fn(&Ozet) -> String = |ozet| format!("{:?}", ozet.karsilastirma);
        for (metin, ayarlar, yeri) in [
            (&metin, sinirli, tanikta),
            (&artisli, artis, artista),
            (&metin, karsilastirma, geciste),
        ] {
            let dosya = format!("{DEGER}.log");
            let adsiz = Ozet::metinden(&dosya, metin, &ayarlar).unwrap();
            assert!(yeri(&adsiz).contains(DEGER));

            let adi = format!(" {{\"password\":\"{DEGER}\"}} ");
            let adli = metin.clone() + &kayit(7_200, "kaydedildi", &adi);
            let ozet = Ozet::metinden(&dosya, &adli, &ayarlar).unwrap();
            let yazilan = alanlari(&ozet);
            let parca = |yer: usize| yazilan.get(yer.saturating_sub(200)..yer + 20);
            assert_eq!(yazilan.find(DEGER).map(parca), None);
        }
    }

    #[test]
    fn bellek_siniri_her_bicimde_aciklanir() {
        // Bir sel, sonra hiçbir kalıba uymayan ve yedeği de bitiren mesajlar
        let ad = |sira: usize| -> String {
            [sira / 676, sira / 26, sira]
                .iter()
                .map(|basamak| char::from(b'a' + (basamak % 26) as u8))
                .collect()
        };
        let mut metin = String::new();
        for sira in 0..900 {
            let mesaj = match sira {
                0..600 => format!("Bilinmeyen kullanıcı: {}", ad(sira)),
                _ => format!("{} ", ad(sira)).repeat(sira - 550),
            };
            metin.push_str(&format!(
                "[2026-10-24 10:{:02}:{:02}] local.ERROR: {}\n",
                sira / 60,
                sira % 60,
                mesaj.trim_end()
            ));
        }
        let ayarlar = RaporAyarlari {
            bellek_siniri: Some(200_000),
            ani_artis: Some(1),
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("ornek.log", &metin, &ayarlar).unwrap();
        let eksikler = ozet.analiz.eksikler.unwrap();
        assert!(eksikler.degersiz > 0 && eksikler.diger > 0, "{eksikler:?}");
        let toplam: usize = ozet.analiz.satirlar.iter().map(|satir| satir.adet).sum();
        assert_eq!(toplam, 900);
        assert_eq!(ozet.analiz.maskeli_mesaj_sayisi, 900);

        // Değerler yalnızca saklanan mesajlardan sayılır
        let sel = (ozet.analiz.satirlar.iter())
            .find(|satir| satir.kalip == "Bilinmeyen kullanıcı: <*>")
            .unwrap();
        assert_eq!(sel.adet, 600);
        let [degisken] = &sel.degiskenler[..] else {
            panic!("tek joker: {:?}", sel.degiskenler);
        };
        let listelenen = degisken.degerler.len() + degisken.baska;
        assert_eq!(listelenen, 600 - eksikler.degersiz);

        let yazilan = |yaz: &dyn Fn(&mut Vec<u8>) -> io::Result<()>| {
            let mut cikti = Vec::new();
            yaz(&mut cikti).unwrap();
            String::from_utf8(cikti).unwrap()
        };
        let aciklama = format!(
            "ulaşıldı: {} kaydın değerleri listelenmedi, {} kayıt <DIGER> satırında; \
             kayıt sayıları tamdır",
            eksikler.degersiz, eksikler.diger
        );
        let duz = yazilan(&|cikti| metin_yaz(cikti, &ozet));
        assert!(
            duz.contains(&format!("  Bellek sınırı : {aciklama}\n")),
            "{duz}"
        );
        let markdown = yazilan(&|cikti| crate::markdown::yaz(cikti, &ozet));
        let beklenen = aciklama.replace("<DIGER>", "`<DIGER>`");
        assert!(markdown.contains(&format!("- **Bellek sınırı:** {beklenen}\n")));
        let html = yazilan(&|cikti| crate::html::yaz(cikti, &ozet));
        assert!(html.contains(&aciklama.replace('<', "&lt;").replace('>', "&gt;")));
        let json = yazilan(&|cikti| crate::json::yaz(cikti, &ozet));
        assert!(json.contains("\"memory_limit\""));
        assert!(json.contains(&format!("\"values_not_listed\": {}", eksikler.degersiz)));
        assert!(json.contains("\"<OTHER>\""));

        // <OTHER> satırı içindeki türlerden birkaçını gösterir, öteki satırlar göstermez
        let (diger, otekiler): (Vec<_>, Vec<_>) =
            (ozet.analiz.satirlar.iter()).partition(|satir| satir.kalip == depo::DIGER);
        let [diger] = diger[..] else {
            panic!("tek satır: {diger:?}");
        };
        assert!(otekiler.iter().all(|satir| satir.taniklar.is_empty()));
        assert_eq!(diger.taniklar.len(), crate::tanik::GOSTERILEN);
        let ilk = &diger.taniklar[0];
        let not = format!("({})", tanik_notu(ilk));
        assert!(
            ["(ERROR, 1 kayıt)", "(ERROR, en az 1 kayıt)"].contains(&&*not),
            "{not}"
        );
        let bas = format!("  içinde: {}", &ilk.kalip[..20]);
        assert!(
            duz.lines()
                .any(|satir| satir.contains(&bas) && satir.ends_with(&not)),
            "{duz}"
        );
        assert!(
            markdown.contains(&format!("| *içinde:* `{}", &ilk.kalip[..20])),
            "{markdown}"
        );
        assert!(html.contains("<p class=\"inside\">içinde: <code class=\"find\">"));
        // Ani artış listesi de aynı satırı yazar
        let satirlari = json.matches("\"pattern\": \"<OTHER>\"").count();
        assert_eq!(json.matches("\"includes\": [").count(), satirlari);
        let turleri = json.matches("\"count_exact\"").count();
        assert_eq!(turleri, satirlari * diger.taniklar.len());

        // Sınıra ulaşılmadıysa hiçbiri yazmaz
        let ozet = Ozet::metinden("ornek.log", &metin, &RaporAyarlari::default()).unwrap();
        assert_eq!(ozet.analiz.eksikler, None);
        assert!(!yazilan(&|cikti| metin_yaz(cikti, &ozet)).contains("Bellek sınırı"));
        let json = yazilan(&|cikti| crate::json::yaz(cikti, &ozet));
        assert!(!json.contains("memory_limit") && !json.contains("includes"));
    }

    /// Kalıbı `bas` ile başlayan satırların kalıbı, sayısı ve seviyesi.
    fn baslayanlar<'o>(ozet: &'o Ozet, bas: &str) -> Vec<(&'o str, usize, Seviye)> {
        (ozet.analiz.satirlar.iter())
            .filter(|satir| satir.kalip.starts_with(bas))
            .map(|satir| (&*satir.kalip, satir.adet, satir.seviye))
            .collect()
    }

    /// Yaprağın payından çok kritik hata da kendi satırını açar: payı INFO seli değil, kendileri
    /// doldurmuştur. Bir kez görülenleri de.
    #[test]
    fn selden_sonra_gelen_kritik_hatalarin_hepsi_kendi_satirini_bulur() {
        const NADIR: usize = 1_600;
        let mut satirlar = ilgisiz_sel(3_000, "INFO");
        for no in 0..NADIR {
            let kelime = ilgisiz_kelime(1_000_000 + no);
            let satir = format!(
                "[2026-10-24 23:00:00] local.CRITICAL: nadir{kelime} b{kelime} c{kelime} d{kelime} e{kelime} f{kelime}\n"
            );
            satirlar.extend(vec![satir; 1 + no % 2]);
        }
        let metin = satirlar.concat();
        let ozet = Ozet::metinden("ornek.log", &metin, &RaporAyarlari::default()).unwrap();
        let bulunan = baslayanlar(&ozet, "nadir");
        assert_eq!(bulunan.len(), NADIR);
        assert_eq!(
            bulunan.iter().map(|&(_, adet, _)| adet).sum::<usize>(),
            NADIR + NADIR / 2
        );
        let toplam: usize = ozet.analiz.satirlar.iter().map(|satir| satir.adet).sum();
        assert_eq!(toplam, satirlar.len());
        // Selin kendisi karışık satırda kalır
        assert_eq!(ozet.analiz.karisiklar().map(|k| k.satir), Some(1));

        // Bellek bütçesi dolmuşsa yeni satır açılmaz: sınır aşılmaz, sayılar yine tamdır
        let ayarlar = RaporAyarlari {
            bellek_siniri: Some(400_000),
            ..RaporAyarlari::default()
        };
        let dar = Ozet::metinden("ornek.log", &metin, &ayarlar).unwrap();
        assert!(baslayanlar(&dar, "nadir").len() < NADIR);
        let toplam: usize = dar.analiz.satirlar.iter().map(|satir| satir.adet).sum();
        assert_eq!(toplam, satirlar.len());
    }

    /// Çoğu konumu joker olan bir kalıba düşen önemli hatalar kendi satırlarını açar; yoksa bütün satır
    /// CRITICAL görünür, hatanın kendisi görünmezdi.
    #[test]
    fn gevsek_kalibin_onemli_azinligi_ayrilir() {
        let satir = |seviye: &str, mesaj: &str| {
            format!("[2026-10-24 23:00:00] local.{seviye}: Islem {mesaj}\n")
        };
        let olagan: String = (0..2_000)
            .map(|no| {
                let kelime = ilgisiz_kelime(no);
                satir("INFO", &format!("a{kelime} b{kelime} c{kelime}"))
            })
            .collect();
        let satirlari = |ek: &[String]| -> Vec<(String, usize, Seviye)> {
            let metin = olagan.clone() + &ek.concat();
            let ozet = Ozet::metinden("a.log", &metin, &RaporAyarlari::default()).unwrap();
            (ozet.analiz.satirlar.iter())
                .map(|satir| (satir.kalip.clone(), satir.adet, satir.seviye))
                .collect()
        };
        let gevsek = |adet, seviye| ("Islem <*> <*> <*>".to_owned(), adet, seviye);
        let diski = satir("CRITICAL", "disk doldu durdu");
        let kuyrugu = satir("ERROR", "kuyruk doldu bekliyor");
        assert_eq!(satirlari(&[]), [gevsek(2_000, Seviye::Info)]);
        assert_eq!(
            satirlari(&[diski.clone(), kuyrugu.clone(), kuyrugu]),
            [
                ("Islem disk doldu durdu".to_owned(), 1, Seviye::Critical),
                ("Islem kuyruk doldu bekliyor".to_owned(), 2, Seviye::Error),
                gevsek(2_000, Seviye::Info),
            ]
        );
        // Aynı mesaj INFO olarak da yazılmış: aynı olaydır
        let info = satir("INFO", "disk doldu durdu");
        let birlikte = [gevsek(2_002, Seviye::Critical)];
        assert_eq!(satirlari(&[diski.clone(), info]), birlikte);
        // Kayıtların yirmide birinden çoğu: azınlık değil
        let cok = vec![diski; 106];
        assert_eq!(satirlari(&cok), [gevsek(2_106, Seviye::Critical)]);
        // Yüzden çok farklı hali olan bir hata da değişken bir kalıptır
        let farkli: Vec<String> = (0..101)
            .map(|no| {
                satir(
                    "ERROR",
                    &format!("disk {} doldu", ilgisiz_kelime(5_000 + no)),
                )
            })
            .collect();
        assert_eq!(satirlari(&farkli), [gevsek(2_101, Seviye::Error)]);

        // Kendisinden önemli kayıtların içindeki bir hata ayrılmaz: satır onu zaten küçük göstermez
        let kritik_sel =
            olagan.replace("INFO", "CRITICAL") + &satir("ERROR", "kuyruk doldu bekliyor");
        let ozet = Ozet::metinden("a.log", &kritik_sel, &RaporAyarlari::default()).unwrap();
        assert_eq!(ozet.analiz.satirlar.len(), 1);
    }

    #[test]
    fn ayni_seviyedeki_selde_nadir_hata_kendi_satirini_bulur() {
        // Yaprak nadir hatalar gelmeden dolar; hepsi iki kez görülür. 100'den fazladırlar: her
        // konumda yüzden çok değer olsa da yeniden tek kalıpta birleşmezler
        const NADIR: usize = 150;
        let mut satirlar = ilgisiz_sel(6_000, "ERROR");
        let nadir = |no: usize| {
            let kelime = ilgisiz_kelime(1_000_000 + no);
            format!(
                "[2026-10-24 23:00:00] local.ERROR: nadir{kelime} b{kelime} c{kelime} d{kelime} e{kelime} f{kelime}\n"
            )
        };
        for no in 0..NADIR {
            satirlar.insert(2_000 + 20 * no, nadir(no));
            satirlar.push(nadir(no));
        }
        let ayarlar = RaporAyarlari::default();
        let ozet = Ozet::metinden("ornek.log", &satirlar.concat(), &ayarlar).unwrap();
        let bulunan = baslayanlar(&ozet, "nadir");
        assert_eq!(bulunan.len(), NADIR);
        assert!(
            (bulunan.iter()).all(|&(kalip, adet, seviye)| !kalip.contains("<*>")
                && (adet, seviye) == (2, Seviye::Error))
        );
        // Hiçbir kayıt kaybolmaz, iki kez de sayılmaz; kalanlar karışık satırdadır
        let toplam: usize = ozet.analiz.satirlar.iter().map(|satir| satir.adet).sum();
        assert_eq!(toplam, 6_000 + 2 * NADIR);
        let karisik = Karisiklar {
            satir: 1,
            kayit: 6_000 - 1_099,
        };
        assert_eq!(ozet.analiz.karisiklar(), Some(karisik));
        assert_eq!(ozet.analiz.kalip_sayisi, 1_099 + 1 + NADIR);
        // Alt grupların satırları da ayrılanları gösterir (karşılaştırma ve ani artış)
        let mut sayilan = vec![0; ozet.analiz.satirlar.len()];
        let depo = depo::metinden(&satirlar.concat());
        for (alt, &satir) in depo.alt_gruplar().iter().zip(&ozet.analiz.alt_grup_satiri) {
            sayilan[satir] += alt.adet();
        }
        let adetler: Vec<usize> = ozet
            .analiz
            .satirlar
            .iter()
            .map(|satir| satir.adet)
            .collect();
        assert_eq!(sayilan, adetler);
    }

    #[test]
    fn mesajina_ad_yazan_hata_selden_tek_satirda_ayrilir() {
        // Aynı hatanın her kaydında başka bir ad vardır: hiçbiri tekrar etmez, her biri bir kez
        // görülür. Kelimelerinin yarısından çoğu ortaktır
        for (ad, seviye) in [("ERROR", Seviye::Error), ("WARNING", Seviye::Warning)] {
            let mut satirlar = ilgisiz_sel(6_000, ad);
            for no in 0..12 {
                let urun = ilgisiz_kelime(3_000_000 + no);
                let satir = format!(
                    "[2026-10-24 23:00:00] local.{ad}: stok servisi {urun} için yanıt vermedi\n"
                );
                satirlar.insert(2_000 + 300 * no, satir);
            }
            let ayarlar = RaporAyarlari::default();
            let ozet = Ozet::metinden("ornek.log", &satirlar.concat(), &ayarlar).unwrap();
            let bulunan = baslayanlar(&ozet, "stok");
            assert_eq!(
                bulunan,
                [("stok servisi <*> için yanıt vermedi", 12, seviye)]
            );
            let toplam: usize = ozet.analiz.satirlar.iter().map(|satir| satir.adet).sum();
            assert_eq!(toplam, 6_000 + 12);
        }
    }

    #[test]
    fn istisnasi_olan_hata_selden_ayrilirken_bolunmez() {
        // Aynı yerdeki istisnanın mesajları başka başka; biri iki kez görülür. Parmak izi onları
        // zaten tek satırda toplar
        let istisna = |mesaj: &str| {
            format!(
                "[2026-10-24 23:00:00] local.ERROR: {mesaj} {{\"exception\":\"[object] (RuntimeException(code: 0): {mesaj} at /var/www/app/A.php:7)\n\"}}\n"
            )
        };
        let mut satirlar = ilgisiz_sel(3_000, "ERROR");
        for sira in [0, 1, 2, 2] {
            let k = ilgisiz_kelime(2_000_000 + sira);
            satirlar.push(istisna(&format!("a{k} b{k} c{k} d{k} e{k} f{k}")));
        }
        let ayarlar = RaporAyarlari::default();
        let ozet = Ozet::metinden("ornek.log", &satirlar.concat(), &ayarlar).unwrap();
        let adetler: Vec<usize> = (ozet.analiz.satirlar.iter())
            .filter(|satir| satir.parmak_izi.is_some())
            .map(|satir| satir.adet)
            .collect();
        assert_eq!(adetler, [4]);
    }

    #[test]
    fn karisik_satirlar_her_bicimde_aciklanir() {
        // İlk 99 mesaj kendi yaprağını alır (ilk kelimesi), ötekilerin ortak yaprağı 1000 kümede
        // dolar, kalan 101'i toplanır
        let sel = |adet| ilgisiz_sel(adet, "INFO").concat();
        let ayarlar = RaporAyarlari {
            ilk: None,
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("ornek.log", &sel(1_200), &ayarlar).unwrap();
        let toplanan = Karisiklar {
            satir: 1,
            kayit: 101,
        };
        assert_eq!(ozet.analiz.karisiklar(), Some(toplanan));
        assert_eq!(ozet.analiz.satirlar.len(), 1_100);

        let yazilan = |ozet: &Ozet, yaz: fn(&mut Vec<u8>, &Ozet) -> io::Result<()>| {
            let mut cikti = Vec::new();
            yaz(&mut cikti, ozet).unwrap();
            String::from_utf8(cikti).unwrap()
        };
        let aciklama = karisik_aciklamasi(toplanan);
        assert_eq!(
            aciklama,
            "1 satırda 101 kayıt; çok fazla farklı mesaj olduğu için toplandılar, \
             aynı hata olmayabilirler"
        );
        let not = karisik_notu();
        let duz = yazilan(&ozet, metin_yaz);
        assert!(duz.contains(&format!("  Karışık       : {aciklama}\n")));
        assert_eq!(duz.matches(&format!(" karışık: {not}\n")).count(), 1);
        let markdown = yazilan(&ozet, crate::markdown::yaz);
        assert!(markdown.contains(&format!("- **Karışık:** {aciklama}\n")));
        assert_eq!(markdown.matches(&format!("*karışık:* {not}. ")).count(), 1);
        let html = yazilan(&ozet, crate::html::yaz);
        assert!(html.contains(&aciklama));
        assert_eq!(html.matches(&format!("karışık: {not}<")).count(), 1);
        let json = yazilan(&ozet, crate::json::yaz);
        let json: serde_json::Value = serde_json::from_str(&json).unwrap();
        let kaliplar = &json["patterns"];
        assert_eq!(kaliplar["mixed"]["rows"], 1);
        assert_eq!(kaliplar["mixed"]["records"], 101);
        let satirlar = kaliplar["rows"].as_array().unwrap();
        let karisik: Vec<_> = (satirlar.iter())
            .filter(|satir| satir.get("mixed").is_some())
            .collect();
        assert_eq!(karisik.len(), 1);
        assert_eq!(karisik[0]["mixed"], true);
        assert_eq!(karisik[0]["count"], 101);

        // Yaprak dolmadıysa ya da toplama kümesinde tek bir mesaj varsa hiçbiri yazmaz
        for adet in [1_099, 1_100] {
            let ozet = Ozet::metinden("ornek.log", &sel(adet), &ayarlar).unwrap();
            assert_eq!(ozet.analiz.karisiklar(), None, "{adet}");
            let duz = yazilan(&ozet, metin_yaz);
            assert!(!duz.to_lowercase().contains("karışık"));
            let json = yazilan(&ozet, crate::json::yaz);
            assert!(!json.contains("\"mixed\""));
        }
    }

    #[test]
    fn tahmin_olan_farkli_mesaj_sayisi_isaretlenir() {
        let mut ozet = Ozet::metinden("ornek.log", ORNEK_LOG, &RaporAyarlari::default()).unwrap();
        assert!(ozet.kalip_cumlesi().starts_with("45 farklı mesaj → "));
        ozet.analiz.ham_mesaj_sayisi = 348_597;
        ozet.analiz.ham_mesaj_yaklasik = true;
        assert!(
            ozet.kalip_cumlesi()
                .starts_with("≈348597 farklı mesaj → maskeleyince 27 → "),
            "{}",
            ozet.kalip_cumlesi()
        );
    }

    #[test]
    fn filtre_raporda_yazilir() {
        use crate::filtre::Filtre;
        let ayarlar = RaporAyarlari {
            filtre: Filtre {
                seviye: Some(Seviye::Error),
                son: Some(5_400),
                ..Filtre::default()
            },
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("ornek.log", ORNEK_LOG, &ayarlar).unwrap();
        // Dosyanın sayıları değişmez; filtre satırı onların altında
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        let metin = String::from_utf8(cikti).unwrap();
        assert!(
            metin.starts_with(
                "ornek.log: 205 satır\n  Kayıt         : 59\n  Devam satırı  : 143\n  Yetim satır   : 3\n  Filtre        : ERROR ve üstü, 2026-10-24 17:01:07 ve sonrası (son 1 sa 30 dk): 3 kayıt\n  Zaman aralığı : 2026-10-24 17:05:13 → 2026-10-24 17:55:03\n"
            ),
            "{metin}"
        );
        assert!(metin.contains("\nSeviyeler:\n  CRITICAL     2\n  ERROR        1\n\n"));

        // Öteki açıklamalar
        let mut filtre = FiltreOzeti {
            seviye: None,
            baslangic: Some(DateTime::from_record("2026-10-24 16:00:00")),
            bitis: Some(DateTime::from_record("2026-10-24 17:00:00")),
            son: None,
            kayit_sayisi: 13,
        };
        assert_eq!(
            filtre.aciklama(),
            "2026-10-24 16:00:00 ile 2026-10-24 17:00:00 arası: 13 kayıt"
        );
        filtre.baslangic = None;
        assert_eq!(filtre.aciklama(), "2026-10-24 17:00:00 öncesi: 13 kayıt");
        filtre.bitis = None;
        filtre.seviye = Some(Seviye::Warning);
        assert_eq!(filtre.aciklama(), "WARNING ve üstü: 13 kayıt");
    }

    #[test]
    fn ozet_sayilari_ve_gosterilecek_satirlar() {
        let ozet = Ozet::metinden("ornek.log", ORNEK_LOG, &RaporAyarlari::default()).unwrap();

        assert_eq!(ozet.satir_sayisi, 205);
        assert_eq!(ozet.kayit_sayisi, 59);
        assert_eq!(ozet.zaman_gosterimi(), ZamanGosterimi::Saat);
        assert_eq!(ozet.seviyeler[0], (Seviye::Critical, 2));
        assert_eq!(ozet.seviyeler.last(), Some(&(Seviye::Debug, 3)));
        assert_eq!(ozet.gosterilecek_satirlar().len(), 10);
        assert_eq!(ozet.gosterilmeyen(), 14);
    }

    impl Ozet {
        /// Bellekteki bir log metninin özeti: okur, depoya doldurur, özetler. Ani artışların
        /// örnekleri gerekirse metin yeniden okunur.
        pub fn metinden(
            dosya: &str,
            log_metni: &str,
            ayarlar: &RaporAyarlari,
        ) -> Result<Ozet, OzetHatasi> {
            let filtre = &ayarlar.filtre;
            let en_yeni = if filtre.sonu_gerekir() {
                crate::okuyucu::en_yeni_zaman(
                    log_metni.as_bytes(),
                    &ayarlar.satir_bicimi,
                    ayarlar.saat_dilimi,
                )
                .unwrap()
                .zaman()
            } else {
                None
            };
            let depo_ayarlari = DepoAyarlari {
                drain: ayarlar.drain.clone(),
                filtre: (!filtre.bos_mu()).then(|| filtre.coz(en_yeni).expect("geçerli filtre")),
                saat_dilimi: ayarlar.saat_dilimi,
                satir_bicimi: ayarlar.satir_bicimi.clone(),
                konum_turu: ayarlar.konum_turu,
                maskeler: ayarlar.maskeler.clone(),
                guvenli: ayarlar.guvenli,
                bellek_siniri: ayarlar.bellek_siniri,
                ..DepoAyarlari::default()
            };
            let mut depo = Depo::doldur(depo_ayarlari, log_metni.as_bytes()).unwrap();
            let mut kaynak = YenidenOkuyucu::new(
                Cursor::new(log_metni.as_bytes()),
                depo.dizin().clone(),
                depo.filtre().copied(),
                depo.saat_dilimi(),
            )
            .bicimle(depo.satir_bicimi().clone());
            Ozet::hesapla(dosya.to_owned(), &mut depo, ayarlar, &mut kaynak)
        }
    }

    /// Metin raporunu ekran yerine bir bayt dizisine yazar ve metin olarak döndürür.
    #[test]
    fn konumun_satiri_gruptaki_en_yeni_kayittan() {
        // Aynı hata üç kayıtta: ikisi metin, biri JSON. JSON kaydının fonksiyonu metin
        // kayıtlarından öğrenilir: üçü tek satırdır. JSON kaydı en yenisi; gösterilen satır
        // onunki.
        let metin_kaydi = |zaman: &str, satir: u32| {
            format!(
                r#"[2026-10-24 {zaman}] production.ERROR: Undefined array key "kargo_ucreti" {{"exception":"[object] (ErrorException(code: 0): Undefined array key \"kargo_ucreti\" at /var/www/magaza/app/Services/SepetHesaplayici.php:{satir})
[stacktrace]
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Foundation/Bootstrap/HandleExceptions.php(256): Illuminate\\Foundation\\Bootstrap\\HandleExceptions->handleError()
#1 /var/www/magaza/app/Services/SepetHesaplayici.php({satir}): Illuminate\\Foundation\\Bootstrap\\HandleExceptions->Illuminate\\Foundation\\Bootstrap\\{{closure}}()
#2 /var/www/magaza/app/Http/Controllers/SepetController.php(41): App\\Services\\SepetHesaplayici->toplam()
#3 {{main}}
"}}"#
            )
        };
        let json_kaydi = r#"{"message":"Undefined array key \"kargo_ucreti\"","context":{"exception":{"class":"ErrorException","message":"Undefined array key \"kargo_ucreti\"","code":0,"file":"/var/www/magaza/app/Services/SepetHesaplayici.php:88"}},"level":400,"level_name":"ERROR","channel":"production","datetime":"2026-10-24T13:00:00+00:00","extra":{}}"#;
        let log = [
            metin_kaydi("10:00:00", 88),
            metin_kaydi("12:00:00", 91),
            json_kaydi.to_string(),
        ]
        .join("\n");
        let ozet = Ozet::metinden("ornek.log", &log, &RaporAyarlari::default()).unwrap();
        let satirlar = &ozet.analiz.satirlar;
        assert_eq!(satirlar.len(), 1);
        assert_eq!(satirlar[0].adet, 3);
        assert_eq!(
            satirlar[0].parmak_izi.as_ref().map(ToString::to_string),
            Some("app/Services/SepetHesaplayici.php:88, toplam() (ErrorException)".to_string())
        );
        // JSON kaydı olmadan en yeni kayıt 91. satırda; log sıralı olmasa da
        let gosterilen = |kayitlar: &[String]| {
            let ozet = Ozet::metinden("ornek.log", &kayitlar.join("\n"), &RaporAyarlari::default())
                .unwrap();
            assert_eq!(ozet.analiz.satirlar.len(), 1);
            ozet.analiz.satirlar[0]
                .parmak_izi
                .as_ref()
                .and_then(ParmakIzi::gosterilen_satir)
        };
        assert_eq!(
            gosterilen(&[
                metin_kaydi("10:00:00", 88),
                metin_kaydi("12:00:00", 91),
                metin_kaydi("11:00:00", 88),
            ]),
            Some(91)
        );
        // Aynı andaki kayıtlardan logda sonra gelen daha yenidir
        assert_eq!(
            gosterilen(&[metin_kaydi("10:00:00", 91), metin_kaydi("10:00:00", 88)]),
            Some(88)
        );
        assert_eq!(
            gosterilen(&[metin_kaydi("10:00:00", 88), metin_kaydi("10:00:00", 91)]),
            Some(91)
        );
        // Eşitlikte alt grubun ilk kaydı değil, en geç kaydı sayılır: 88'in alt grubu önce
        // açıldı ve aynı andaki kaydı logda 91'inkinden sonra
        assert_eq!(
            gosterilen(&[
                metin_kaydi("09:00:00", 88),
                metin_kaydi("10:00:00", 91),
                metin_kaydi("10:00:00", 88),
            ]),
            Some(88)
        );
    }

    #[test]
    fn ayni_fonksiyondaki_farkli_kaliplar_kendi_satirlarini_gosterir() {
        // Rota dosyasındaki iki closure'da iki farklı hata. Konumları aynı (`routes/web.php`,
        // `{closure}`), kalıpları farklı: iki satır, her biri kendi kaydının satırıyla.
        let rota_kaydi = |zaman: &str, mesaj: &str, satir: u32| {
            format!(
                r#"[2026-10-24 {zaman}] production.ERROR: {mesaj} {{"exception":"[object] (RuntimeException(code: 0): {mesaj} at /var/www/magaza/routes/web.php:{satir})
[stacktrace]
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/CallableDispatcher.php(39): Illuminate\\Routing\\RouteFileRegistrar->{{closure}}()
#1 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/Route.php(254): Illuminate\\Routing\\CallableDispatcher->dispatch()
#2 {{main}}
"}}"#
            )
        };
        let log = [
            rota_kaydi("10:00:00", "Kapanış rotasında hata", 21),
            rota_kaydi("11:00:00", "Dize olarak loglanan istisna", 24),
        ]
        .join("\n");
        let ozet = Ozet::metinden("ornek.log", &log, &RaporAyarlari::default()).unwrap();
        let konumlar: Vec<String> = ozet
            .analiz
            .satirlar
            .iter()
            .map(|satir| satir.parmak_izi.as_ref().unwrap().to_string())
            .collect();
        assert_eq!(
            konumlar,
            [
                "routes/web.php:21, {closure} (RuntimeException)",
                "routes/web.php:24, {closure} (RuntimeException)",
            ]
        );
    }

    fn metin_raporu(log_metni: &str, ayarlar: &RaporAyarlari) -> String {
        let ozet = Ozet::metinden("ornek.log", log_metni, ayarlar).unwrap();
        let mut cikti = Vec::new();
        metin_yaz(&mut cikti, &ozet).unwrap();
        String::from_utf8(cikti).unwrap()
    }

    /// Her mesaj için bir INFO kaydı, saniyede bir.
    fn kayitlar(mesajlar: &[&str]) -> String {
        mesajlar
            .iter()
            .enumerate()
            .map(|(sira, mesaj)| {
                format!(
                    "[2026-10-24 10:{:02}:{:02}] production.INFO: {mesaj}\n",
                    sira / 60,
                    sira % 60
                )
            })
            .collect()
    }

    /// Logun ilk kalıp satırı.
    fn ilk_satir(log_metni: &str) -> KalipSatiri {
        let mut ozet = Ozet::metinden("ornek.log", log_metni, &RaporAyarlari::default()).unwrap();
        ozet.analiz.satirlar.remove(0)
    }

    #[test]
    fn joker_konumunun_degerleri_sayilir() {
        // Kategorik konum: aynı biçimdeki sınıf adları birleşir, değerleri adetleriyle sayılır
        let log = kayitlar(&[
            r"İş tamamlandı: App\Jobs\FaturaGonder",
            r"İş tamamlandı: App\Jobs\EpostaGonder",
            r"İş tamamlandı: App\Jobs\FaturaGonder",
            r"İş tamamlandı: App\Jobs\StokGuncelle",
        ]);
        let satir = ilk_satir(&log);
        assert_eq!(satir.kalip, "İş tamamlandı: <*>");
        assert_eq!(
            satir.degiskenler,
            [DegiskenKonum {
                konum: 3,
                degerler: vec![
                    (r"App\Jobs\FaturaGonder".to_owned(), 2),
                    (r"App\Jobs\EpostaGonder".to_owned(), 1),
                    (r"App\Jobs\StokGuncelle".to_owned(), 1),
                ],
                baska: 0,
            }]
        );
        // Metinde değerler satırı örneğin altında, kalıp sütunuyla hizalı
        let metin = metin_raporu(&log, &RaporAyarlari::default());
        let satirlar: Vec<&str> = metin.lines().collect();
        let kalip = satirlar
            .iter()
            .position(|satir| satir.ends_with("  İş tamamlandı: <*>"))
            .unwrap();
        let girinti = " ".repeat(39);
        assert_eq!(
            satirlar[kalip + 1],
            format!("{girinti}örnek: İş tamamlandı: App\\Jobs\\FaturaGonder")
        );
        // Üçüncü değer 70 karaktere sığmaz: bölünmeden alt satıra taşar
        assert_eq!(
            satirlar[kalip + 2],
            format!("{girinti}değerler: App\\Jobs\\FaturaGonder ×2, App\\Jobs\\EpostaGonder ×1,")
        );
        assert_eq!(
            satirlar[kalip + 3],
            format!("{girinti}          App\\Jobs\\StokGuncelle ×1")
        );
        assert_eq!(satirlar.len(), kalip + 4, "{metin}");
        // Joker yoksa değerler satırı da yok
        let metin = metin_raporu(
            &kayitlar(&["Önbellek temizlendi"; 2]),
            &RaporAyarlari::default(),
        );
        assert!(!metin.contains("değerler:"), "{metin}");
        assert!(
            ilk_satir(&kayitlar(&["Önbellek temizlendi"]))
                .degiskenler
                .is_empty()
        );
    }

    #[test]
    fn en_cok_gorulen_bes_deger_gosterilir() {
        // 7 farklı durum; en sık 5'i adede göre azalan, eşitlikte önce görülen önce
        let mut mesajlar = Vec::new();
        for (durum, adet) in [
            ("ORDER_A", 1),
            ("ORDER_B", 3),
            ("ORDER_C", 2),
            ("ORDER_D", 3),
            ("ORDER_E", 1),
            ("ORDER_F", 4),
            ("ORDER_G", 1),
        ] {
            for _ in 0..adet {
                mesajlar.push(format!("Durum: {durum}"));
            }
        }
        let mesajlar: Vec<&str> = mesajlar.iter().map(String::as_str).collect();
        let log = kayitlar(&mesajlar);
        let satir = ilk_satir(&log);
        assert_eq!(satir.kalip, "Durum: <*>");
        assert_eq!(satir.adet, 15);
        let degisken = &satir.degiskenler[0];
        assert_eq!(degisken.konum, 2);
        let degerler: Vec<(&str, usize)> = degisken
            .degerler
            .iter()
            .map(|(deger, adet)| (deger.as_str(), *adet))
            .collect();
        assert_eq!(
            degerler,
            [
                ("ORDER_F", 4),
                ("ORDER_B", 3),
                ("ORDER_D", 3),
                ("ORDER_C", 2),
                ("ORDER_A", 1)
            ]
        );
        assert_eq!(degisken.baska, 2);
        assert_eq!(
            degerler_metni(&satir.degiskenler, str::to_owned),
            "ORDER_F ×4, ORDER_B ×3, ORDER_D ×3, ORDER_C ×2, ORDER_A ×1, +2 başka"
        );
        // Tam beş değer: "başka" yazılmaz
        let bes = ilk_satir(&kayitlar(&[
            "Durum: A_1",
            "Durum: B_2",
            "Durum: C_3",
            "Durum: D_4",
            "Durum: E_5",
        ]));
        assert_eq!(bes.degiskenler[0].degerler.len(), 5);
        assert_eq!(bes.degiskenler[0].baska, 0);
        assert!(!degerler_metni(&bes.degiskenler, str::to_owned).contains("başka"));
    }

    #[test]
    fn birden_cok_joker_konum_sirasiyla_yazilir() {
        // İki <*>: birinde kullanıcı adları (değişken konum, 101 ad), ötekinde sabitler
        let mut mesajlar: Vec<String> = (0..101)
            .map(|sira| format!("Kullanıcı k{sira:03} için ORDER_CREATED işlendi"))
            .collect();
        mesajlar.push("Kullanıcı k000 için ORDER_FAILED işlendi".to_owned());
        let mesajlar: Vec<&str> = mesajlar.iter().map(String::as_str).collect();
        let satir = ilk_satir(&kayitlar(&mesajlar));
        assert_eq!(satir.kalip, "Kullanıcı <*> için <*> işlendi");
        let konumlar: Vec<usize> = satir.degiskenler.iter().map(|d| d.konum).collect();
        assert_eq!(konumlar, [2, 4]);
        assert_eq!(satir.degiskenler[0].degerler[0], ("k000".to_owned(), 2));
        assert_eq!(satir.degiskenler[0].baska, 96);
        assert_eq!(
            satir.degiskenler[1].degerler,
            [
                ("ORDER_CREATED".to_owned(), 101),
                ("ORDER_FAILED".to_owned(), 1)
            ]
        );
        assert_eq!(
            degerler_metni(&satir.degiskenler, str::to_owned),
            "2: k000 ×2, k001 ×1, k002 ×1, k003 ×1, k004 ×1, +96 başka; \
             4: ORDER_CREATED ×101, ORDER_FAILED ×1"
        );
    }

    #[test]
    fn ayni_degerin_alt_gruplari_toplanir() {
        // Aynı değer farklı alt gruplarda (burada farklı seviyelerde): adetleri toplanır
        let log = "\
[2026-10-24 10:00:00] production.INFO: Durum: ORDER_A
[2026-10-24 10:00:01] production.WARNING: Durum: ORDER_A
[2026-10-24 10:00:02] production.WARNING: Durum: ORDER_A
[2026-10-24 10:00:03] production.WARNING: Durum: ORDER_A
[2026-10-24 10:00:04] production.INFO: Durum: ORDER_B
";
        let satir = ilk_satir(log);
        assert_eq!(satir.kalip, "Durum: <*>");
        assert_eq!(satir.adet, 5);
        assert_eq!(
            satir.degiskenler[0].degerler,
            [("ORDER_A".to_owned(), 4), ("ORDER_B".to_owned(), 1)]
        );
    }

    #[test]
    fn deger_cumlenin_ayraci_olmadan_sayilir() {
        // "(Ayşe," belirtecinin değeri "Ayşe"; ayracı başka olan aynı ad aynı değerdir
        let log = kayitlar(&[
            "kayıt eklendi: (Ayşe, 1) tamam",
            "kayıt eklendi: (Mehmet, 2) tamam",
            "kayıt eklendi: Ayşe, 3) tamam",
        ]);
        let satir = ilk_satir(&log);
        assert_eq!(satir.kalip, "kayıt eklendi: <*>, <NUM>) tamam");
        assert_eq!(
            satir.degiskenler[0].degerler,
            [("Ayşe".to_owned(), 2), ("Mehmet".to_owned(), 1)]
        );
    }

    #[test]
    fn degerler_satiri_kisaltilir_ve_temizlenir() {
        // Tek başına sığmayan bir değer kısaltılır; sığan değer alt satıra geçer; değerlerdeki
        // kontrol karakterleri sembol olur
        let uzun_a = format!("Durum: {}_A", "X".repeat(75));
        let uzun_b = format!("Durum: {}_B", "Y".repeat(60));
        let metin = metin_raporu(&kayitlar(&[&uzun_a, &uzun_b]), &RaporAyarlari::default());
        let satirlar: Vec<&str> = metin.lines().collect();
        let ilk = satirlar
            .iter()
            .position(|satir| satir.contains("değerler: "))
            .unwrap();
        let yazilan = satirlar[ilk]
            .trim_start()
            .strip_prefix("değerler: ")
            .unwrap();
        assert_eq!(yazilan.chars().count(), KALIP_GENISLIGI - 10, "{yazilan}");
        assert!(yazilan.ends_with('…'));
        assert_eq!(
            satirlar[ilk + 1].trim_start(),
            format!("{}_B ×1", "Y".repeat(60))
        );
        assert!(satirlar[ilk + 1].starts_with(&" ".repeat(49)));
        // Her satır genişliğe sığar; parçalar virgülden bölünür
        let satirlar = degerler_satirlari(
            &[DegiskenKonum {
                konum: 1,
                degerler: vec![
                    ("aaaa".to_owned(), 10),
                    ("bbbb".to_owned(), 9),
                    ("cccc".to_owned(), 8),
                ],
                baska: 4,
            }],
            20,
        );
        assert_eq!(satirlar, ["aaaa ×10, bbbb ×9,", "cccc ×8, +4 başka"]);
        assert!(degerler_satirlari(&[], 20).is_empty());
        let metin = metin_raporu(
            &kayitlar(&[
                "Durum kodu şimdi ORDER_A\u{1b}[2J",
                "Durum kodu şimdi ORDER_B",
            ]),
            &RaporAyarlari::default(),
        );
        assert!(
            metin.contains("değerler: ORDER_A␛[2J ×1, ORDER_B ×1\n"),
            "{metin}"
        );
    }
}
