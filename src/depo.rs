//! Özetin deposu: kayıtlar okunurken her birinden özet için gerekenler alınır.
//!
//! Kayıtlar akış halinde, teker teker gelir; kendileri saklanmaz. Depoda kalanlar:
//!
//! - **Alt gruplar.** Maskeli mesajı, Drain kümesi, istisnası (konumun gösterilen satırıyla) ve
//!   seviyesi aynı olan kayıtlar. Her alt grubun kayıt sayısı, ilk kaydının mesajı (örnek), ilk
//!   ve son görüldüğü zaman, en geç kaydının sırası. Kalıp tablosunun satırları alt
//!   gruplardan kurulur; satırın konumu en geç kaydı olan alt grubunkidir.
//! - **Maskeli mesajlar.** Her farklı maskeli mesaj bir kez, ilk görüldüğü sırayla.
//! - **Drain.** Her kaydın maskeli mesajı, logdaki sırasıyla kümelenir (`drain::Clusterer`):
//!   Drain sıraya bağlıdır, aynı mesaj logun farklı yerlerinde farklı kümelere katılabilir. Bir
//!   mesajın tekrarlarında ağaç değişmediyse önceki sonuç kullanılır; arama yapılmaz.
//! - **Kayıt sütunları.** Her kaydın zamanı ve alt grubu, sıkıştırılmış olarak (`columns`
//!   modülü): kayıt başına çoğunlukla 1–3 bayt. İkinci tur, karşılaştırma ve ani artış bunları
//!   okur. Logun ilk on milyonlarca kaydından sonrası teker teker değil, alt grup alt grup
//!   özetlenerek saklanır (`columns::Detail`).
//! - **Seyrek dizin.** Her 1024 kayıtta bir (çok uzun loglarda daha seyrek) kaydın girdideki konumu: bir kaydın
//!   mesajı sonradan gerekirse girdinin yalnızca o kısmı yeniden okunur.
//! - **İstisnalar.** Parmak izleri ve projelerin kökleri. Kökü kendi yollarında olmayan bir
//!   kaydın istisnası taslak olarak saklanır; parmak izi okuma bitince çıkarılır. Konum
//!   fonksiyonla belirleniyorsa yığın izlerinden hangi satırın hangi fonksiyonda olduğu da
//!   öğrenilir (`MetotHaritasi`): çağrıları bilinmeyen kayıtların (JSON'un yığın izi)
//!   konumları okuma bitince bununla tamamlanır.
//! - **İstisnaların metinleri.** Kaydın mesajının söylemediği istisna metni (`Istisna::farkli_metin`)
//!   alt grubun anahtarındadır: metni farklı olan kayıtlar ayrı alt gruplardadır, rapor satırı ise
//!   birdir. Sayıları böylece zaman penceresinde ve ikinci turda da doğrudur. Bir mesajın bir
//!   istisnasıyla en çok `METIN_SAYISI` metin saklanır.
//! - **Sayılar.** Seviyeler, farklı ham mesajlar (`distinct` modülü), en eski ve en yeni
//!   kayıt, kaç kaydın başka bir saat diliminden çevrildiği.
//!
//! Kayıt zamanları raporun saat dilimine çevrilerek alınır (`datetime::ZoneConverter`): sütunlardaki,
//! alt gruplardaki ve filtredeki bütün zamanlar bu dilimdedir.
//!
//! Drain ilk turda bir yaprakta değişken bir konum bulursa (`drain` modülü) kayıtlar okuma
//! bitince ikinci kez kümelenir. Girdi yeniden okunmaz: her kaydın maskeli mesajı sütunlardaki
//! alt grubundan bilinir. Bir alt grubun kayıtları ikinci turda farklı kümelere düşerse alt
//! grup bölünür; bölünen parçanın ilk kaydı alt grubun ilk kaydı değilse mesajı depoda yoktur,
//! girdiden yeniden okunur (`ornekleri_tamamla`).
//!
//! Filtre verildiyse (`filtre` modülü) filtreye uymayan kayıt depoya hiç girmez; yalnızca
//! sayılır. Depodaki kayıtların sıra numaraları da yalnızca filtreye uyanlar arasındadır.
//!
//! Bellek böylece dosyanın boyuyla ya da kayıt sayısıyla değil, farklı mesajların ve alt grupların
//! sayısıyla büyür. Kayıt sayısıyla yalnızca canlı izlemenin ve ani artış aramasının sütunları büyür.
//!
//! O büyümenin de bir sınırı vardır (`butce`). Sınırdan sonra bilinen bir kalıba uyan yeni bir mesaj
//! saklanmaz: kaydı, kalıbın `eksik` bir alt grubunda sayılır. Yedek de bitince kayıt `DIGER`
//! satırında sayılır. Hiçbir kayıt atılmaz; kayıt, seviye ve zaman sayıları tam kalır.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::io::{self, BufRead};
use std::iter;
use std::mem;
use std::rc::Rc;
use std::sync::Arc;

use crate::ayri_liste::AyriListe;
use crate::butce::{self, BELLEK_SINIRI, Butce};
use crate::columns::{Detail, RecordColumns, Summary};
use crate::datetime::{self, DateTime, RecordZone, TimeZone, ZoneConverter};
use crate::distinct::DistinctCounter;
use crate::dosya_payi::DosyaPaylari;
use crate::drain::{self, Cluster, Clusterer, Share};
use crate::filtre::{CozulmusFiltre, LogunSonu};
use crate::kayit::{Kayit, KayitAlici, KayitBilgisi, SatirSayilari, Seviye};
use crate::kullanici::Kullanicilar;
use crate::mask::{self, CustomMask, Masker};
use crate::ogrenme::{self, Gizleyici, Ogrenilen};
use crate::okuyucu::{OkumaSonucu, OrnekIstegi, OrnekKaynagi, SeyrekDizin};
use crate::paralel::{self, Islenmis};
use crate::parmak_izi::{
    Adsizlastirici, Istisna, IstisnaTaslagi, KonumTuru, MetotHaritasi, ParmakIzi, SEMA_ADI_SINIRI,
    koke_gore_zincir, satirlari_esle,
};
use crate::satir_bicimi::SatirBicimi;
use crate::tanik::Taniklar;
use crate::zincir::Zincir;

/// Bellek sınırından sonra hiçbir yere sığmayan kayıtların mesajı.
pub const DIGER: &str = "<OTHER>";

/// Bir kaydın istisnası: yok, parmak izi belli ya da bütün kökler bilinince çıkarılacak.
/// Numaralar depodaki listelerin sırasıdır.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum IstisnaNo {
    Yok,
    Iz(u32),
    Taslak(u32),
}

/// Bir mesajın bir istisnasıyla saklanan en fazla metin (`EkNo`). Her biri bir alt grup açar;
/// raporda en çok görülen birkaçı yazılır.
const METIN_SAYISI: usize = 32;
/// Güvenli raporda istisnalar ayırt edilmez (`Depo::ek_sahibi`): mesaj başına daha çok.
const GUVENLI_METIN_SAYISI: usize = 256;
/// Saklanan en fazla zincir. Yolları logda yazıldığı gibidir: sıfır kesintili dağıtımda her sürüm aynı
/// zinciri yeni bir klasörle yazar, raporda birleşirler.
const ZINCIR_SAYISI: usize = 256;

/// Bir kaydın istisnasında, kimliğine katılmadan saklanan iki şey: kendi metni ve önceki istisnaları.
/// Bir log her kaydına başkasını yazabilir; bir mesajın bir istisnasıyla (`Sahip`) gelenlerin belli bir
/// sayısı saklanır.
#[derive(Debug)]
struct Ekler<T: ?Sized> {
    /// İlk görülme sırasıyla.
    liste: Vec<Rc<T>>,
    sahipleri: HashMap<Sahip, SaklananEkler>,
}

type Sahip = (u32, IstisnaNo);

/// Bir sahibin eklerinin numaraları. Çoğunda tek ek vardır, ilki için ayrıca yer ayrılmaz.
#[derive(Debug)]
struct SaklananEkler {
    ilk: u32,
    kalan: Vec<u32>,
}

impl<T: ?Sized> Default for Ekler<T> {
    fn default() -> Self {
        Ekler {
            liste: Vec::new(),
            sahipleri: HashMap::new(),
        }
    }
}

impl<T: ?Sized> Ekler<T> {
    fn bul(&self, sahip: Sahip, ayni: impl Fn(&T) -> bool) -> Option<u32> {
        let ekler = self.sahipleri.get(&sahip)?;
        (iter::once(&ekler.ilk).chain(&ekler.kalan))
            .copied()
            .find(|&no| ayni(&self.liste[no as usize]))
    }

    fn sayisi(&self, sahip: Sahip) -> usize {
        (self.sahipleri.get(&sahip)).map_or(0, |ekler| 1 + ekler.kalan.len())
    }

    fn ekle(&mut self, sahip: Sahip, ek: Rc<T>) -> u32 {
        let no = numara(self.liste.len());
        self.liste.push(ek);
        match self.sahipleri.entry(sahip) {
            Entry::Occupied(mut ekler) => ekler.get_mut().kalan.push(no),
            Entry::Vacant(yer) => {
                let kalan = Vec::new();
                yer.insert(SaklananEkler { ilk: no, kalan });
            }
        }
        no
    }

    /// Okuma bitince kalan: numaraların gösterdikleri.
    fn yalniz_liste(&self) -> Self {
        Ekler {
            liste: self.liste.clone(),
            sahipleri: HashMap::new(),
        }
    }
}

/// Kaydın bir eki. Dört bayttır: alt grubun anahtarında iki tane vardır, anahtar ise her kayıtla birlikte
/// taşınır ve karşılaştırılır.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EkNo(u32);

impl EkNo {
    /// Yok; metin, kaydın mesajında zaten yazıyorsa da yoktur.
    const YOK: EkNo = EkNo(0);
    /// Var ama saklanmadı: ekler çok ya da bellek sınırına gelindi.
    const SAKLANMADI: EkNo = EkNo(1);

    /// `Ekler::liste`deki sırası verilen ek. Listede iki milyardan çok ek olamaz: her biri yüzlerce
    /// bayttır.
    fn no(sirasi: u32) -> EkNo {
        EkNo(sirasi + 2)
    }

    fn var(self) -> bool {
        self != EkNo::YOK
    }

    /// Listedeki sırası; saklanan bir ek değilse None.
    fn sirasi(self) -> Option<usize> {
        self.0.checked_sub(2).map(|sirasi| sirasi as usize)
    }

    /// Listedeki ek; `Some(None)`: saklanmadı.
    fn bul<T: ?Sized>(self, liste: &[Rc<T>]) -> Option<Option<&T>> {
        (self.var()).then(|| self.sirasi().map(|sirasi| &*liste[sirasi]))
    }
}

/// Alt grubu belirleyenler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AltGrupAnahtari {
    maskeli: u32,
    /// Drain kümesinin numarası.
    kume: u32,
    istisna: IstisnaNo,
    /// Parmak izinin gösterilen satırı. Konum fonksiyonla belirleniyorsa aynı hatanın kayıtları
    /// farklı satırlarda olabilir (kod değişmiş): her satır ayrı bir alt gruptur, özet en yeni
    /// kaydınkini gösterir. Parmak izi okuma bitince çıkarılanlarda (taslaklar) None: taslağın
    /// bütün kayıtlarının satırları aynıdır.
    satir: Option<u32>,
    /// İstisnanın kendi metni (`Depo::istisna_metinleri`).
    metin: EkNo,
    /// Önceki istisnaları (`Depo::zincirler`).
    zincir: EkNo,
    seviye: Seviye,
    /// Bellek sınırından sonra gelen, mesajları saklanmayan kayıtlar mı? `maskeli` o zaman aynı
    /// kümenin saklanan bir mesajıdır, kayıtların kendi mesajı değil.
    eksik: bool,
}

/// Her kayıtta bir kez hesaplanır. Alanlar üç, zinciri olanlarda dört 64 bitlik sayıda toplanır;
/// `derive` her alanı ve her ayırt edici değeri ayrı ayrı yazardı. Eşit anahtarlar aynı sayıları
/// verir; farklı anahtarlar da farklı sayılar verir.
impl Hash for AltGrupAnahtari {
    fn hash<H: Hasher>(&self, ozetleyici: &mut H) {
        let cift = |ust: u32, alt: u32| (u64::from(ust) << 32) | u64::from(alt);
        let (tur, istisna) = match self.istisna {
            IstisnaNo::Yok => (0, 0),
            IstisnaNo::Iz(no) => (1, no),
            IstisnaNo::Taslak(no) => (2, no),
        };
        let turler = (self.seviye as u32) << 4
            | u32::from(self.eksik) << 3
            | tur << 1
            | u32::from(self.satir.is_some());
        ozetleyici.write_u64(cift(self.maskeli, self.kume));
        ozetleyici.write_u64(cift(istisna, turler));
        ozetleyici.write_u64(cift(self.metin.0, self.satir.unwrap_or(0)));
        // Kayıtların çoğunda yoktur
        if self.zincir.var() {
            ozetleyici.write_u64(u64::from(self.zincir.0));
        }
    }
}

/// Maskeli mesajı, Drain kümesi, istisnası (gösterilen satırı ve metniyle) ve seviyesi aynı olan
/// kayıtlar.
#[derive(Debug, Clone)]
pub struct AltGrup {
    anahtar: AltGrupAnahtari,
    adet: usize,
    /// İlk kaydının sıra numarası ve mesajı: değişkenleri yerinde, gizli değerleri ve
    /// kullanıcının maskeledikleri değiştirilmiş (`Masker::sample`); ham mesaj saklanmaz.
    /// Maskeleme mesajı değiştirmediyse
    /// (mesajda sayı, adres... yoksa) örnek, maskeli mesajla aynı metni paylaşır: her mesajı
    /// farklı bir logda metinler iki kez saklanmaz.
    ilk_kayit: usize,
    ornek: Rc<str>,
    /// Örnek ilk kaydın kendi mesajı mı? İkinci kümeleme turunda bölünen bir alt grubun
    /// parçasında, girdi yeniden okunana kadar aynı maskeli mesajlı bir başka kaydınkidir.
    ornek_kesin: bool,
    /// En erken ve en geç kaydının zamanı.
    ilk: DateTime,
    son: DateTime,
    /// En geç kaydının sıra numarası: zamanı `son` olanlardan logda en sonra geleni. Bir
    /// tablo satırının alt gruplarından en yeni kaydı olanı bununla seçilir.
    son_kayit: usize,
    /// Kayıtları hiçbir kalıba benzemeyen, mesajları da saklanmayan bir alt grup: ayrı liste
    /// istendiyse önemli olanlar geldikleri anda oraya geçer (`Depo::aktar`).
    aktarildi: bool,
}

impl AltGrup {
    /// Maskeli mesajın numarası: `Depo::maskeli_mesajlar` listesindeki sırası.
    pub fn maskeli(&self) -> usize {
        self.anahtar.maskeli as usize
    }

    /// Mesajları saklanmayan kayıtlar mı? `maskeli` o zaman onların mesajı değildir: değerleri
    /// bilinmez, örnekleri yeniden okunamaz.
    pub fn eksik(&self) -> bool {
        self.anahtar.eksik
    }

    /// Drain kümesinin numarası: `Depo::kumeler` listesindeki sırası.
    pub fn kume(&self) -> usize {
        self.anahtar.kume as usize
    }

    pub fn seviye(&self) -> Seviye {
        self.anahtar.seviye
    }

    pub fn adet(&self) -> usize {
        self.adet
    }

    pub fn ilk_kayit(&self) -> usize {
        self.ilk_kayit
    }

    pub fn ornek(&self) -> &str {
        &self.ornek
    }

    /// Örnek ilk kaydın kendi mesajı mı? İkinci kümeleme turunda bölünen bir alt grubun
    /// parçasında girdi yeniden okunana kadar değildir.
    #[cfg(test)]
    pub fn ornek_kesin(&self) -> bool {
        self.ornek_kesin
    }

    pub fn ilk(&self) -> DateTime {
        self.ilk
    }

    pub fn son(&self) -> DateTime {
        self.son
    }

    /// En geç kaydının sıra numarası: zamanı `son` olanlardan logda en sonra geleni.
    pub fn son_kayit(&self) -> usize {
        self.son_kayit
    }

    /// Önemli kayıtları geldikleri anda ayrı listeye geçen bir alt grup mu (`Depo::listeye_yaz`)?
    pub fn aktarildi(&self) -> bool {
        self.aktarildi
    }

    /// Alt grubun ilk kaydından sonraki kayıtları katar.
    fn kat(&mut self, kayitlar: &Summary) {
        self.adet += kayitlar.count;
        self.ilk = (self.ilk).min(DateTime::from_epoch_seconds(kayitlar.min_time));
        let son = DateTime::from_epoch_seconds(kayitlar.max_time);
        // Aynı andaki kayıtlardan logda sonra gelen daha yenidir
        (self.son, self.son_kayit) = (self.son, self.son_kayit).max((son, kayitlar.latest));
    }
}

/// Kayıtların saat dilimleri: raporun dilimine nasıl alındıkları.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DilimSayilari {
    /// Başka bir dilimde yazılmış, raporun dilimine çevrilen kayıtlar.
    pub cevrilen: usize,
    /// Çevrilen kayıtların dilimleri, küçükten büyüğe.
    pub cevrilen_dilimler: BTreeSet<TimeZone>,
    /// Saat dilimi yazılmamış, raporun diliminde yazılmış sayılan kayıtlar.
    pub yazilmamis: usize,
}

/// Raporun baktığı süre: zaman sınırlarına uyan kayıtların en eskisi ve en yenisi, seviye filtresine
/// uymasalar da. Aynı andaki kayıtların logda ilk geleni en eski, son geleni en yenidir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aralik {
    pub ilk: DateTime,
    pub son: DateTime,
    /// Bu iki kaydın depodaki sıra numaraları; seviye filtresine uymayan bir kayıt depoda yoktur.
    pub ilk_sira: Option<usize>,
    pub son_sira: Option<usize>,
}

impl Aralik {
    /// Aralığın logda sıradaki kayıtla genişlemiş hali.
    fn genislet(aralik: Option<Aralik>, zaman: DateTime, sira: Option<usize>) -> Aralik {
        let mut aralik = aralik.unwrap_or(Aralik {
            ilk: zaman,
            son: zaman,
            ilk_sira: sira,
            son_sira: sira,
        });
        if zaman < aralik.ilk {
            (aralik.ilk, aralik.ilk_sira) = (zaman, sira);
        }
        if zaman >= aralik.son {
            (aralik.son, aralik.son_sira) = (zaman, sira);
        }
        aralik
    }
}

/// Bellek sınırından sonra eksik saklanan kayıtlar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EksikKayitlar {
    /// Bilinen bir kalıpta sayılan, değerleri listelenmeyenler.
    pub degersiz: usize,
    /// `DIGER` satırında sayılanlar.
    pub diger: usize,
}

/// `Depo::istisnalar`.
pub struct AltGrupIstisnalari {
    /// Alt gruplarla aynı sırada.
    pub parmak_izleri: Vec<Option<ParmakIzi>>,
    /// `Depo::zincirler`in listesiyle aynı sırada; hiçbir alt grupta olmayanlar None.
    zincirler: Vec<Option<Zincir<'static>>>,
}

impl AltGrupIstisnalari {
    /// Alt grubun kayıtlarının önceki istisnaları. None: yok; `Some(None)`: var ama saklanmadı.
    pub fn zincir(&self, alt: &AltGrup) -> Option<Option<&Zincir<'static>>> {
        let no = alt.anahtar.zincir;
        (no.var()).then(|| self.zincirler[no.sirasi()?].as_ref())
    }
}

/// Özetin deposu. Kayıtları `KayitAlici` olarak alır.
#[derive(Debug)]
pub struct Depo {
    maskeleyici: Masker,
    kumeleyici: Clusterer,
    /// Filtre; None ise bütün kayıtlar alınır.
    filtre: Option<CozulmusFiltre>,
    /// Kayıt zamanlarını raporun saat dilimine çevirir.
    cevirici: ZoneConverter,
    /// Satırların biçimi; kayıtlar yeniden okunurken de gerekir.
    satir_bicimi: SatirBicimi,
    /// Parmak izlerinin konumu neyle belirlenir (`--konum`).
    konum_turu: KonumTuru,
    dilimler: DilimSayilari,
    sayilar: SatirSayilari,
    gecersiz_utf8: bool,
    columns: RecordColumns,
    /// Bazı kayıtların girdideki konumu.
    dizin: SeyrekDizin,
    /// Girdi baştan başladı (`yeni_girdi`): gelen ilk kaydın konumu da dizine yazılır.
    yeni_girdi: bool,
    /// Okunmakta olan dosya, okunma sırasıyla kaçıncı.
    dosya: usize,
    dosya_paylari: DosyaPaylari,
    /// Güvenli raporda boştur: sayıları gizlenen değerlere bağlıdır.
    kullanicilar: Kullanicilar,
    /// `Seviye`nin sırasıyla her seviyenin kayıt sayısı.
    seviye_sayilari: [usize; 8],
    /// Logun en eski ve en yeni kaydının zamanı.
    en_eski: Option<DateTime>,
    en_yeni: Option<DateTime>,
    aralik: Option<Aralik>,
    /// Okunan en yeni kaydın zamanı, filtreye uymasa da. Canlı izlemede kayan pencere ona göre
    /// çözülür: seviye filtresine uymayan kayıtlar da logun sonunu ilerletir.
    logun_sonu: LogunSonu,
    /// Bundan sonraki bir kayıt logun sonunu belirlemez (`LogunSonu::siniri`); yalnızca canlı
    /// izlemede bilinir.
    son_siniri: Option<DateTime>,
    /// Saat dilimi sayılarının kaç kayıttan sayıldığı; None ise depodaki kayıtlardan. Zaman
    /// penceresinde (`pencere`) dilim sayıları okunan bütün kayıtlarındır.
    dilim_kapsami: Option<usize>,
    ham_mesajlar: DistinctCounter,
    /// Maskeli mesajlar, ilk görülme sırasıyla; numaraları bu listedeki sıralarıdır. Metinler
    /// `Rc` ile paylaşılır: liste ile sözlük aynı metni gösterir.
    maskeliler: Vec<Rc<str>>,
    maskeli_sirasi: HashMap<Rc<str>, u32>,
    /// Kayıtların kendi yollarında bulunan proje kökleri.
    kokler: BTreeSet<String>,
    izler: Vec<ParmakIzi>,
    iz_sirasi: HashMap<ParmakIzi, u32>,
    /// Yığın izlerinden öğrenilen: hangi satır hangi fonksiyonun içinde. Yalnızca konum
    /// fonksiyonla belirleniyorsa doldurulur.
    metot_haritasi: MetotHaritasi,
    /// İstisnaların kaydın mesajında yazmayan metinleri, maskelenmiş ve kısaltılmış.
    istisna_metinleri: Ekler<str>,
    /// İstisnaların önceki istisnaları, yolları logda yazıldığı gibi.
    zincirler: Ekler<Zincir<'static>>,
    taslaklar: Vec<IstisnaTaslagi>,
    taslak_sirasi: HashMap<IstisnaTaslagi, u32>,
    alt_gruplar: Vec<AltGrup>,
    /// Okunurken: alt grubun anahtarı → numarası. Okuma bitince boşaltılır.
    alt_grup_sirasi: HashMap<AltGrupAnahtari, u32>,
    butce: Butce,
    eksikler: EksikKayitlar,
    /// `DIGER` satırındaki mesaj türlerinden izlenenler.
    taniklar: Taniklar,
    /// Sınırdan sonra farklı maskeli mesajların sayısı: hepsi `maskeliler`de değildir.
    maskeli_sayaci: Option<DistinctCounter>,
    /// Sınırdan sonra: Drain kümesi → saklanan bir mesajı. İkinci turdan sonra yeniden kurulur.
    kume_uyesi: Option<HashMap<u32, u32>>,
    /// `--ayri-yaz` verildiyse yazılmakta olan liste.
    liste: Option<AyriListe>,
    /// Filtreye uymayan kayıtlardan da öğrenilir: bir parola yalnızca onlarda adıyla geçebilir.
    ogrenilen: Ogrenilen,
}

impl KayitAlici for Depo {
    fn kayit(&mut self, kayit: &Kayit<'_>, bilgi: KayitBilgisi) {
        let seviye = kayit.seviye();
        let (yazilan, dilim) = datetime::record_parts(kayit.zaman());
        self.ogrenilen.baglamdan(kayit);
        let Some((sira, zaman)) = self.kaydi_al(yazilan, dilim, seviye) else {
            self.ogrenilen.metinden(kayit.mesaj());
            return;
        };
        let (maskeli, adli) = self.maskeleyici.mask_noting(kayit.mesaj());
        if adli {
            self.ogrenilen.metinden(kayit.mesaj());
        }
        // Güvenli raporda hiçbir sayı listede olmayan kelimelere bağlı değildir: ham mesaj yerine
        // rapora girebilecek hali sayılır
        if self.maskeleyici.safe {
            self.ham_mesajlar.insert(&maskeli);
        } else {
            self.ham_mesajlar.insert(kayit.mesaj());
        }
        let istisna = Istisna::kayittan(kayit);
        let istisna_metni = (istisna.as_ref())
            .and_then(|istisna| istisna.farkli_metin(kayit.mesaj(), &maskeli, &self.maskeleyici));
        let hazir = HazirKayit {
            seviye,
            maskeli: &maskeli,
            maskelendi: matches!(maskeli, Cow::Owned(_)),
            istisna: istisna.as_ref(),
            istisna_yeri: None,
            istisna_metni: istisna_metni.as_deref(),
            zincir: istisna.as_ref().and_then(Istisna::onceki),
            mesaj: &|| Cow::Borrowed(kayit.mesaj()),
        };
        let (no, _) = self.yaz(&hazir, sira, zaman);
        self.columns.push(zaman.epoch_seconds(), no);
        if !self.maskeleyici.safe
            && let Some(kullanici) = kayit.kullanici()
        {
            self.kullanicilar.ekle(no, kullanici);
        }
        if self.dizine_girer(sira) {
            let bozuk_zamani = if kayit.bozuk() { kayit.zaman() } else { "" };
            self.dizine_yaz(sira, bozuk_zamani, bilgi);
        }
    }
}

/// Bir kaydın yalnızca kendisine bağlı işi bitmiş hali: maskelenmiş, istisnası bulunmuş.
struct HazirKayit<'k> {
    seviye: Seviye,
    maskeli: &'k str,
    /// Maskeleme mesajı değiştirdi mi? Değiştirmediyse örnek mesajın kendisidir.
    maskelendi: bool,
    istisna: Option<&'k Istisna<'k>>,
    /// İstisnanın yeri, aynı seviyedeki bir kayıtta bulunduysa.
    istisna_yeri: Option<IstisnaYeri>,
    /// İstisnanın, mesajın söylemediği metni (`Istisna::farkli_metin`).
    istisna_metni: Option<&'k str>,
    /// İstisnanın önceki istisnaları. `istisna`nınkiler değildir: o bir taslaktan geliyor olabilir.
    zincir: Option<&'k Zincir<'k>>,
    /// Ham mesaj; yalnızca yeni bir alt grubun örneği için sorulur.
    mesaj: &'k dyn Fn() -> Cow<'k, str>,
}

/// Bir istisnanın numarası ve parmak izinde gösterilecek satırı (`Depo::istisna_no`). Bir seviyede bir
/// kez bulunduysa o seviyede hep aynıdır: sığan bir istisnanın numarası okuma boyunca değişmez, bütçe
/// yalnızca dolar. Bulunamayan bir istisna ise sonradan, daha önemli bir kayıtla saklanabilir.
type IstisnaYeri = (IstisnaNo, Option<u32>);

/// Bir kaydın yazıldığı yer: aynı mesajlı, aynı istisnalı bir sonraki kayıt bunları yeniden
/// aramaz. Yalnızca mesajı saklananlar için vardır; bir mesajın ve bir istisnanın numarası
/// okuma boyunca değişmez.
#[derive(Debug, Clone, Copy)]
struct Yazilan {
    anahtar: AltGrupAnahtari,
    no: u32,
}

impl Depo {
    /// Okunan bir kaydın zamanını raporun saat dilimine çevirir; filtreye uyuyorsa sayılara katar.
    /// Dönen: depodaki sıra numarası (filtreye uyan kayıtlar arasında kaçıncı olduğu) ve zamanı.
    fn kaydi_al(
        &mut self,
        yazilan: DateTime,
        dilim: Option<TimeZone>,
        seviye: Seviye,
    ) -> Option<(usize, DateTime)> {
        // Zaman raporun saat diliminde: filtre de bu dilimdedir. Dilim, filtreye uymayan
        // kayıtlarla da belirlenir; ön tarama ve yeniden okuma da her kayda bakar.
        let (zaman, dilim) = self.cevirici.convert_parts(yazilan, dilim);
        self.logun_sonu.ekle(zaman, self.son_siniri);
        // Kaydın depodaki sıra numarası: filtreye uyan kayıtlar arasında kaçıncı olduğu
        let sira = self.columns.len();
        let gecer = match &self.filtre {
            None => true,
            Some(filtre) => {
                let saniye = zaman.epoch_seconds();
                if !filtre.zamana_uyar(saniye) {
                    return None;
                }
                filtre.gecer(saniye, seviye)
            }
        };
        let sirasi = gecer.then_some(sira);
        self.aralik = Some(Aralik::genislet(self.aralik, zaman, sirasi));
        if !gecer {
            return None;
        }
        self.seviye_sayilari[seviye as usize] += 1;
        match dilim {
            RecordZone::Missing => self.dilimler.yazilmamis += 1,
            RecordZone::Same => {}
            RecordZone::Other(kendi) => {
                self.dilimler.cevrilen += 1;
                self.dilimler.cevrilen_dilimler.insert(kendi);
            }
        }
        self.en_eski = Some(self.en_eski.map_or(zaman, |en_eski| en_eski.min(zaman)));
        self.en_yeni = Some(self.en_yeni.map_or(zaman, |en_yeni| en_yeni.max(zaman)));
        Some((sira, zaman))
    }

    /// Kaydı alt grubunda, sığmıyorsa `DIGER` satırında sayar; dönen alt grubun numarası.
    fn yaz(
        &mut self,
        kayit: &HazirKayit<'_>,
        sira: usize,
        zaman: DateTime,
    ) -> (u32, Option<Yazilan>) {
        if let Some(yazilan) = self.alt_gruba_yaz(kayit, sira, zaman) {
            let saklandi = !yazilan.anahtar.eksik;
            return (yazilan.no, saklandi.then_some(yazilan));
        }
        if !self.maskeli_sirasi.contains_key(kayit.maskeli) {
            self.maskeli_say(kayit.maskeli);
        }
        (self.digerine_yaz(kayit, sira, zaman), None)
    }

    /// Drain'in başka bir kümeye koyduğu, mesajı ve istisnası bilinen bir kaydı sayar: `yaz` gibi.
    /// `kume`: yeni kümesi; açılması gerekiyor ama sığmıyorsa None.
    fn baska_kumeye_yaz(
        &mut self,
        onceki: AltGrupAnahtari,
        kume: Option<u32>,
        kayit: &HazirKayit<'_>,
        sira: usize,
        zaman: DateTime,
    ) -> (u32, Option<Yazilan>) {
        if let Some(kume) = kume {
            let anahtar = self.ekleriyle(AltGrupAnahtari { kume, ..onceki }, kayit);
            if let Some(no) = self.alt_grupta_say(anahtar, kayit, sira, zaman) {
                return (no, Some(Yazilan { anahtar, no }));
            }
        }
        (self.digerine_yaz(kayit, sira, zaman), None)
    }

    fn dizine_girer(&self, sira: usize) -> bool {
        self.yeni_girdi || self.dizin.sirasi_geldi(sira)
    }

    fn dizine_yaz(&mut self, sira: usize, bozuk_zamani: &str, bilgi: KayitBilgisi) {
        self.dizin
            .ekle(sira, self.dosya, self.yeni_girdi, bozuk_zamani, bilgi);
        self.yeni_girdi = false;
    }

    /// Başka bir iş parçacığının işlediği kayıtları katar (`paralel`): `KayitAlici::kayit` onları
    /// teker teker almış gibi.
    pub fn parcayi_kat(&mut self, parca: &Islenmis) {
        if let Some(zaman) = parca.elenen_en_yeni {
            self.logun_sonu.ekle(zaman, self.son_siniri);
        }
        self.ogrenilen.kat(&parca.ogrenilen);
        let mut yazilanlar: Vec<Option<Yazilan>> = vec![None; parca.cesitler.len()];
        let istisnalar: Vec<Istisna<'_>> =
            (parca.istisnalar.iter().map(IstisnaTaslagi::istisna)).collect();
        // Birçok çeşidin istisnası aynıdır; yeri, son bulunduğu seviyeyle
        let mut istisna_yerleri: Vec<Option<(Seviye, IstisnaYeri)>> = vec![None; istisnalar.len()];
        // İşçinin elediği kayıtlar da logdaki yerlerinde aralığı genişletir
        let mut elenenler = parca.elenenler.iter().peekable();
        let mut kullanicilar = parca.kullanicilar.iter().peekable();
        for (yer, kayit) in parca.kayitlar.iter().enumerate() {
            while let Some(elenen) = elenenler.next_if(|elenen| elenen.yer as usize <= yer) {
                self.aralik = Some(Aralik::genislet(self.aralik, elenen.zaman, None));
            }
            let kullanici = kullanicilar.next_if(|(sira, _)| *sira as usize == yer);
            let cesit = &parca.cesitler[kayit.cesit as usize];
            let Some((sira, zaman)) = self.kaydi_al(kayit.zaman, kayit.dilim, cesit.seviye) else {
                continue;
            };
            self.ham_mesajlar.insert_hash(kayit.ozet);
            let mesaj = || Cow::Owned(parca.mesaj(yer));
            let istisna = cesit.istisna.map(|no| no as usize);
            let istisna_yeri = || {
                let (seviye, yeri) = istisna_yerleri[istisna?]?;
                (seviye == cesit.seviye).then_some(yeri)
            };
            // Yalnızca çeşidin ilk kaydında gerekir
            let hazir = || HazirKayit {
                seviye: cesit.seviye,
                maskeli: parca.maskeli(cesit),
                maskelendi: cesit.maskelendi,
                istisna: istisna.map(|no| &istisnalar[no]),
                istisna_yeri: istisna_yeri(),
                istisna_metni: parca.istisna_metni(cesit),
                zincir: parca.zincir(cesit),
                mesaj: &mesaj,
            };
            let yazilan = &mut yazilanlar[kayit.cesit as usize];
            let no = if let Some(onceki) = *yazilan {
                let kume = self.kumele(onceki.anahtar.maskeli, cesit.seviye);
                if kume == Some(onceki.anahtar.kume) {
                    self.say(onceki.no, sira, zaman);
                    onceki.no
                } else {
                    let (no, yeni) =
                        self.baska_kumeye_yaz(onceki.anahtar, kume, &hazir(), sira, zaman);
                    *yazilan = yeni;
                    no
                }
            } else {
                let (no, yeni) = self.yaz(&hazir(), sira, zaman);
                *yazilan = yeni;
                if let (Some(istisna), Some(Yazilan { anahtar, .. })) = (istisna, yeni) {
                    let yeri = (anahtar.istisna, anahtar.satir);
                    istisna_yerleri[istisna] = Some((cesit.seviye, yeri));
                }
                no
            };
            self.columns.push(zaman.epoch_seconds(), no);
            if let Some(&(_, kullanici)) = kullanici {
                self.kullanicilar.ekle(no, kullanici);
            }
            if self.dizine_girer(sira) {
                let (bilgi, bozuk_zamani) = parca.yeri(yer);
                self.dizine_yaz(sira, bozuk_zamani, bilgi);
            }
        }
        for elenen in elenenler {
            self.aralik = Some(Aralik::genislet(self.aralik, elenen.zaman, None));
        }
    }
}

/// Deponun kayıtları nasıl alacağı.
#[derive(Debug, Clone, Default)]
pub struct DepoAyarlari {
    /// Kayıtların mesajlarının kümeleneceği Drain ayarları.
    pub drain: drain::Settings,
    /// Filtre, logun sonuna göre çözülmüş olarak; None ise bütün kayıtlar alınır.
    pub filtre: Option<CozulmusFiltre>,
    /// Raporun saat dilimi (`--saat-dilimi`); None ise logda saat dilimi yazılı ilk kaydınki.
    pub saat_dilimi: Option<TimeZone>,
    /// Satırların biçimi (`--desen`, `--zaman-bicimi`); varsayılanı Laravel'inki.
    pub satir_bicimi: SatirBicimi,
    /// Parmak izlerinin konumu neyle belirlenir (`--konum`).
    pub konum_turu: KonumTuru,
    /// Kullanıcının maskeleme kuralları (`--maskele`).
    pub maskeler: Arc<[CustomMask]>,
    /// Yalnızca kapalı sözlük (`--guvenli`).
    pub guvenli: bool,
    /// Bellek sınırı, bayt olarak; None ise `BELLEK_SINIRI`.
    pub bellek_siniri: Option<usize>,
    /// Kayıtların zamanları ne kadar ayrıntılı saklanacak; varsayılanı teker teker.
    pub sutunlar: Detail,
}

/// Yarıda kalan ikinci tur (`Depo::ikinci_tur`): `Depo::bolerek_kur` buradan sürer.
struct Kaldigi {
    kumeleyici: Clusterer,
    /// Alt grubun numarası → `sira`dan önceki bütün kayıtlarının düştüğü küme. O ana kadar hiç
    /// kaydı görülmediyse yok.
    kumeler: Vec<Option<u32>>,
    /// Alt grubunun öteki kayıtlarından başka bir kümeye düşen ilk kayıt; o da kümelendi.
    /// Özetlenmiş kayıtlarda özetin ilk kaydı.
    sira: usize,
    /// O kaydın kümesi.
    kume: u32,
}

/// Raporun satırları, yeri kalmamış bir yapraktan taşan önemli hatalara da yeter: bir raporda en çok
/// bu kadarı, birden çok kez görülmüşse, kendi satırını açar.
const TEKRAR_EDENLERE_YER: usize = 50_000;
/// Bir kez görülenlere daha az yer: hep değişen bir selin parçası olmaları daha olasıdır.
const BIR_KEZ_GORULENLERE_YER: usize = 10_000;
/// Bir kez görülen ERROR'lar bir taşma kümesinde bundan çoksa selin kendisi olmaya başlar (`istek`).
/// O kadarı, başka seviyeler yaprağı doldurmasaydı ERROR'un payıyla birlikte yaprağa sığardı.
const BIR_KEZ_GORULEN_ERROR: usize = 500;
/// Selden ayrılanlara bellek bütçesi dolmuş olsa da bu kadar yer vardır (16 MB, on binlerce kısa mesaj).
const AYRILANLARA_BELLEK: usize = 16 << 20;
/// Açılan mesajlar birbirleriyle karşılaştırılır; bütün raporda en çok bu kadar kelime çifti, birkaç
/// saniye. 50 000 mesaj 16 kelimeye kadar sığar; yüzlerce kelimelik on binlerce mesaj dakikalar sürerdi.
const KARSILASTIRMAYA_YER: u64 = 40_000_000_000;

/// Bir seviyenin kayıtları kümedekilerin en çok bu kadarda biriyse azınlıktır
/// (`Depo::onemli_azinliklar`).
const AZINLIK: usize = 20;
/// Azınlığın bundan çok farklı mesajı varsa onlar da değişken bir kalıptır (Drain'in değişken konum sınırı):
/// ayrılsalar tek bir olay yüzlerce satıra bölünürdü.
const EN_COK_AZINLIK: usize = 100;

/// Bir taşma kümesi: dolu bir yaprakta hiçbir kümeye benzemeyen mesajlar.
struct TasmaKumesi<'a> {
    pay: Share,
    /// Her mesajın alt grupları: (küme, maskeli mesaj, alt grup).
    mesajlar: Vec<&'a [(u32, u32, u32)]>,
    uyeler: Vec<drain::Member<'a>>,
    /// Selden ayrılan satırlar, her biri üyeleriyle (`drain::outliers`).
    ayrilan: Vec<Vec<usize>>,
}

impl TasmaKumesi<'_> {
    /// Mesajlarının kelime sayısı: bir kümede hepsininki aynıdır.
    fn kelime(&self) -> usize {
        (self.uyeler.first()).map_or(0, |uye| uye.message.split_whitespace().count())
    }
}

/// Hangi mesajlar karışık satırdan çıkıp kendi satırını açacak? (Taşma kümesi, satırın üyeleri)
/// çiftleri.
///
/// 1. Selden ayrılanlar (`drain::outliers`), her seviyede; bellek bütçesi dolmuşsa da, bir sınıra
///    kadar. Önce ağır seviyeler, içlerinde her kümenin en belirgin satırı, sonra ikincileri: yer
///    kümelere eşit bölünür, sığmayan satır ötekileri engellemez.
/// 2. ERROR ve üstünün geri kalanı, raporda ve bellek bütçesinde yer varsa. Yaprağın payı okurken
///    dağıtılır ve sonra gelecekler bilinmediği için küçüktür; okuma bitince ne kadar yer kaldığı
///    bellidir. Bir kümenin tekrar edenleri ve bir kez görülenleri ayrı birer gruptur; bütünüyle
///    sığan gruplar açılır. Önce CRITICAL ve üstü, sonra ERROR; içlerinde önce küçük gruplar.
/// 3. Sığmayan gruplar, artan yere. Aynı seviyedekiler onu eşit bölüşür, az isteyenin artırdığı
///    ötekilere kalır. Bir gruptan önce en çok görülenler açılır. İkinci adımın açtıklarına
///    dokunmaz: bir grubun büyümesi başkalarının yerini almaz.
fn yer_dagit<'a>(kumeler: &'a [TasmaKumesi<'a>], mut butce: usize) -> Vec<(usize, Vec<usize>)> {
    let mut acilan = Vec::new();
    let kelimeler: Vec<usize> = kumeler.iter().map(TasmaKumesi::kelime).collect();
    let mut ayrilanlara = butce.max(AYRILANLARA_BELLEK);
    let mut satirlar: Vec<(usize, usize)> = (kumeler.iter().enumerate())
        .flat_map(|(no, kume)| (0..kume.ayrilan.len()).map(move |sira| (no, sira)))
        .collect();
    // Eşitlikte küme numarası: sıralama kararlıdır
    satirlar.sort_by_key(|&(no, sira)| (Reverse(kumeler[no].pay as u8), sira));
    for (no, sira) in satirlar {
        let satir = &kumeler[no].ayrilan[sira];
        // Satırın kalıbı ve örneği birdir; öteki üyeleri yalnızca numaralarıyla yer tutar
        let mesaj = kumeler[no].uyeler[satir[0]].message;
        let bayt = butce::ayrilan_payi(mesaj, kelimeler[no]) + size_of_val(&satir[1..]);
        if bayt <= ayrilanlara {
            ayrilanlara -= bayt;
            butce = butce.saturating_sub(bayt);
            acilan.push((no, satir.clone()));
        }
    }

    let mut yer = KalanYer {
        kumeler,
        satir: [TEKRAR_EDENLERE_YER, BIR_KEZ_GORULENLERE_YER],
        bellek: butce,
        is: KARSILASTIRMAYA_YER,
        acik: (kumeler.iter())
            .map(|kume| kume.ayrilan.len() as u64)
            .collect(),
        acilan,
    };
    let mut gruplar = gruplari(kumeler);
    gruplar.sort_by_key(|grup| (grup.sinif, grup.uyeler.len()));
    gruplar.retain(|grup| {
        let adet = grup.uyeler.len();
        let sigmaz = adet > grup.sinir || yer.sigan(grup, 1) < adet;
        if !sigmaz {
            yer.ac(grup, adet);
        }
        sigmaz
    });
    // Azdan çoğa: en az isteyen payını aşmıyorsa istediğinin hepsini alır
    gruplar.sort_by_key(|grup| (grup.sinif, grup.istek()));
    for sinif in gruplar.chunk_by(|grup, sonraki| grup.sinif == sonraki.sinif) {
        for (sira, grup) in sinif.iter().enumerate() {
            let sigan = yer.sigan(grup, sinif.len() - sira);
            yer.ac(grup, sigan.min(grup.istek()));
        }
    }

    // Kümeler numaralarını, içindekiler ilk kayıtlarını izler: sonuç yalnızca loga bağlıdır
    let mut acilan = yer.acilan;
    acilan.sort_by_key(|(no, satir)| (*no, kumeler[*no].uyeler[satir[0]].first));
    acilan
}

/// Bir taşma kümesinin selden ayrılmamış mesajlarından tekrar edenler ya da bir kez görülenler.
struct Grup {
    /// (0: CRITICAL ve üstü, 1: ERROR; 0: tekrar edenler, 1: bir kez görülenler)
    sinif: (usize, usize),
    /// Bundan çoksa selin kendisi olmaya başlar.
    sinir: usize,
    /// Kümenin sırası.
    kume: usize,
    kelime: usize,
    /// Kümedeki sıraları, önce en çok görülenler, sonra ilk gelenler.
    uyeler: Vec<usize>,
}

impl Grup {
    /// Grup en çok kaç satır alır? `sinir`a kadar hepsini; sonra her fazla mesaj bir satır eksiltir ve
    /// sınırın iki katında hiçbiri kalmaz. Grup bir mesaj büyüyünce satırları en çok bir eksilir.
    fn istek(&self) -> usize {
        let adet = self.uyeler.len();
        adet.min((2 * self.sinir).saturating_sub(adet))
    }
}

/// ERROR ve üstünün grupları.
fn gruplari(kumeler: &[TasmaKumesi<'_>]) -> Vec<Grup> {
    let mut gruplar = Vec::new();
    for (no, kume) in kumeler.iter().enumerate() {
        let seviye = match kume.pay {
            Share::Critical => 0,
            Share::Error => 1,
            _ => continue,
        };
        let mut ayrilan = vec![false; kume.uyeler.len()];
        (kume.ayrilan.iter().flatten()).for_each(|&uye| ayrilan[uye] = true);
        for siklik in [0, 1] {
            let uygun =
                |uye: &usize| !ayrilan[*uye] && (kume.uyeler[*uye].count == 1) == (siklik == 1);
            let mut uyeler: Vec<usize> = (0..kume.uyeler.len()).filter(uygun).collect();
            if uyeler.is_empty() {
                continue;
            }
            uyeler.sort_unstable_by_key(|&uye| {
                let drain::Member { count, first, .. } = kume.uyeler[uye];
                (Reverse(count), first)
            });
            gruplar.push(Grup {
                sinif: (seviye, siklik),
                sinir: match (seviye, siklik) {
                    (_, 0) => TEKRAR_EDENLERE_YER,
                    (0, _) => BIR_KEZ_GORULENLERE_YER,
                    _ => BIR_KEZ_GORULEN_ERROR,
                },
                kume: no,
                kelime: kume.kelime(),
                uyeler,
            });
        }
    }
    gruplar
}

/// Okuma bitince kalan yer.
struct KalanYer<'a> {
    kumeler: &'a [TasmaKumesi<'a>],
    /// Tekrar edenlere ve bir kez görülenlere raporda satır.
    satir: [usize; 2],
    /// Bayt.
    bellek: usize,
    /// Kelime çifti: açılan mesajlar kendi aralarında karşılaştırılır.
    is: u64,
    /// Her kümenin açılan satırları.
    acik: Vec<u64>,
    acilan: Vec<(usize, Vec<usize>)>,
}

impl KalanYer<'_> {
    fn bayt(&self, grup: &Grup, uye: usize) -> usize {
        butce::ayrilan_payi(self.kumeler[grup.kume].uyeler[uye].message, grup.kelime)
    }

    /// Grubun başından kaç mesaj, kalan yerin `payda`da birine sığar?
    fn sigan(&self, grup: &Grup, payda: usize) -> usize {
        let cift = self.is / payda as u64 / grup.kelime.max(1) as u64;
        let satir =
            (self.satir[grup.sinif.1] / payda).min(karsilastirilabilen(self.acik[grup.kume], cift));
        let mut bellek = self.bellek / payda;
        let sigar = |&&uye: &&usize| {
            let kalan = bellek.checked_sub(self.bayt(grup, uye));
            bellek = kalan.unwrap_or(0);
            kalan.is_some()
        };
        grup.uyeler.iter().take(satir).take_while(sigar).count()
    }

    /// Grubun ilk `adet` mesajına kendi satırlarını açar; hepsi sığar.
    fn ac(&mut self, grup: &Grup, adet: usize) {
        for &uye in &grup.uyeler[..adet] {
            self.bellek -= self.bayt(grup, uye);
            self.acilan.push((grup.kume, vec![uye]));
        }
        self.satir[grup.sinif.1] -= adet;
        let acik = &mut self.acik[grup.kume];
        self.is -= adet as u64 * (*acik + adet as u64) * grup.kelime as u64;
        *acik += adet as u64;
    }
}

/// Farklı mesajların ve farklı maskeli mesajların sayısından tahmin olanı (ikinci değer true) kesin
/// bilinene uydurur: maskeli mesaj ≤ mesaj ≤ kayıt. Doğru sayılar buna uyduğu için bir tahmini en yakın
/// uygun sayıya çekmek hatasını büyütmez.
fn sayilari_uzlastir(ham: (usize, bool), maskeli: (usize, bool), kayit: usize) -> (usize, usize) {
    let ham = match ham {
        (sayi, true) => sayi.max(if maskeli.1 { 0 } else { maskeli.0 }).min(kayit),
        (sayi, false) => sayi,
    };
    let maskeli = match maskeli {
        (sayi, true) => sayi.min(ham),
        (sayi, false) => sayi,
    };
    (ham, maskeli)
}

/// Aynı yaprakta `acik` mesaj varken en çok kaç mesaj daha `cift` mesaj çiftiyle karşılaştırılır? `r`
/// mesajın çiftleri `r · (acik + r)`yi aşmaz; en büyük `r`, ikinci dereceden denklemin köküdür.
fn karsilastirilabilen(acik: u64, cift: u64) -> usize {
    (((acik * acik + 4 * cift).isqrt() - acik) / 2) as usize
}

/// Taşma kümelerinden ayrılan mesajlar (`Depo::ayrilanlar`).
#[derive(Debug, Default)]
pub struct Ayrilanlar {
    /// Ayrılanların kendi kümeleri.
    pub kumeler: Vec<Cluster>,
    /// Her alt grubun `kumeler`deki kümesi ya da `AYRILMADI`; hiçbiri ayrılmadıysa boş.
    yerler: Vec<u32>,
}

const AYRILMADI: u32 = u32::MAX;

impl Ayrilanlar {
    /// Alt grup ayrıldıysa kümesinin `kumeler`deki sırası.
    pub fn kume(&self, alt_grup: usize) -> Option<usize> {
        let &kume = self.yerler.get(alt_grup)?;
        (kume != AYRILMADI).then_some(kume as usize)
    }
}

const KAYDI_VAR: &str = "her alt grubun en az bir kaydı var";

impl Depo {
    /// Boş bir depo.
    pub fn new(ayarlar: DepoAyarlari) -> Depo {
        Depo {
            maskeleyici: Masker {
                detect: ayarlar.drain.detect(),
                custom: ayarlar.maskeler,
                safe: ayarlar.guvenli,
                hidden_values: ayarlar.satir_bicimi.gizli().is_some(),
            },
            kumeleyici: Clusterer::new(ayarlar.drain),
            filtre: ayarlar.filtre,
            cevirici: ZoneConverter::new(ayarlar.saat_dilimi),
            satir_bicimi: ayarlar.satir_bicimi,
            konum_turu: ayarlar.konum_turu,
            dilimler: DilimSayilari::default(),
            sayilar: SatirSayilari::default(),
            gecersiz_utf8: false,
            columns: RecordColumns::new(ayarlar.sutunlar),
            dizin: SeyrekDizin::default(),
            yeni_girdi: false,
            dosya: 0,
            dosya_paylari: DosyaPaylari::default(),
            kullanicilar: Kullanicilar::default(),
            seviye_sayilari: [0; 8],
            en_eski: None,
            en_yeni: None,
            aralik: None,
            logun_sonu: LogunSonu::default(),
            son_siniri: None,
            dilim_kapsami: None,
            ham_mesajlar: DistinctCounter::default(),
            maskeliler: Vec::new(),
            maskeli_sirasi: HashMap::new(),
            kokler: BTreeSet::new(),
            izler: Vec::new(),
            iz_sirasi: HashMap::new(),
            metot_haritasi: MetotHaritasi::default(),
            istisna_metinleri: Ekler::default(),
            zincirler: Ekler::default(),
            taslaklar: Vec::new(),
            taslak_sirasi: HashMap::new(),
            alt_gruplar: Vec::new(),
            alt_grup_sirasi: HashMap::new(),
            butce: Butce::new(ayarlar.bellek_siniri.unwrap_or(BELLEK_SINIRI)),
            eksikler: EksikKayitlar::default(),
            taniklar: Taniklar::default(),
            ogrenilen: Ogrenilen::default(),
            maskeli_sayaci: None,
            kume_uyesi: None,
            liste: None,
        }
    }

    /// Testler için: girdiyi baştan sona okuyup yeni bir depoyu doldurur.
    #[cfg(test)]
    pub fn doldur(ayarlar: DepoAyarlari, girdi: impl BufRead + Send) -> io::Result<Depo> {
        let mut depo = Depo::new(ayarlar);
        depo.oku(girdi)?;
        Ok(depo)
    }

    /// Girdiyi baştan sona okuyup boş depoyu doldurur.
    pub fn oku(&mut self, girdi: impl BufRead + Send) -> io::Result<()> {
        // Biçim depodan ödünç alınamaz: depo okuma boyunca alıcı olarak değişir
        let bicim = self.satir_bicimi.clone();
        let sonuc = paralel::oku(girdi, &bicim, self)?;
        self.okuma_bitti(sonuc);
        Ok(())
    }

    /// Mesajları saklanmayan önemli kayıtlar bundan sonra bu listeye de yazılır; okumadan önce verilir.
    pub fn listeye_yaz(&mut self, liste: Option<AyriListe>) {
        self.liste = liste;
    }

    /// Okuma bitince listeyi geri verir.
    pub fn listeyi_al(&mut self) -> Option<AyriListe> {
        self.liste.take()
    }

    /// Kayıtları süzen filtre; yoksa None.
    pub fn filtre(&self) -> Option<&CozulmusFiltre> {
        self.filtre.as_ref()
    }

    /// Mesajları maskeleyen: girdiyi yeniden okuyan kaynak da aynı maskelemeyi yapmalıdır.
    pub fn maskeleyici(&self) -> &Masker {
        &self.maskeleyici
    }

    /// Zamanları çevirenin şimdiki hali: raporun dilimi okunurken bulunmuş olabilir.
    pub fn cevirici(&self) -> ZoneConverter {
        self.cevirici
    }

    /// Satırların biçimi.
    pub fn satir_bicimi(&self) -> &SatirBicimi {
        &self.satir_bicimi
    }

    /// Okuma bitince satır sayılarını ve geçersiz UTF-8 bilgisini kaydeder. Drain ilk turda
    /// değişken bir konum bulduysa kayıtları ikinci kez kümeler.
    pub fn okuma_bitti(&mut self, sonuc: OkumaSonucu) {
        // Tek dosyada paylar gerekmez
        if self.dosya > 0 {
            self.dosyayi_say();
        }
        self.ara_durum(sonuc);
        // Yalnızca okunurken gerekir
        self.alt_grup_sirasi = HashMap::new();
        self.istisna_metinleri.sahipleri = HashMap::new();
        self.zincirler.sahipleri = HashMap::new();
    }

    /// Okuma sürerken bir ara rapor için (canlı izleme): satır sayılarını ve geçersiz UTF-8
    /// bilgisini kaydeder, Drain değişken bir konum bulduysa kayıtları yeniden kümeler.
    /// Okuma durumu korunur: sonra kayıt almaya devam edilebilir.
    ///
    /// Yeniden kümelemede alt grupların küme numaraları (bölünürlerse kendileri) değişir;
    /// okunurken kullanılan anahtar → numara sözlüğü yeni anahtarlarla kurulur. Yeni bir
    /// değişken konum sonraki çizimlerde de bulunabilir: her çizimde en fazla bir tur yapılır,
    /// önceki turlarda öğrenilenler unutulmaz (`Clusterer::ikinci_tur`).
    pub fn ara_durum(&mut self, sonuc: OkumaSonucu) {
        self.sayilar = sonuc.sayilar;
        self.gecersiz_utf8 = sonuc.gecersiz_utf8;
        if self.kumeleyici.needs_second_pass() {
            self.ikinci_tur();
            self.kume_uyesi = None;
            self.alt_grup_sirasi = self
                .alt_gruplar
                .iter()
                .enumerate()
                .map(|(no, alt)| (alt.anahtar, numara(no)))
                .collect();
        }
    }

    /// Deponun bir filtreye uyan kayıtlardaki görünümü: canlı izlemede `--son 1sa` gibi
    /// zaman sınırları her çizimde o ana kadar okunan en yeni kayda göre uygulanır. Kalıplar,
    /// maskeli mesajlar, parmak izleri, kökler ve fonksiyon haritası okunan bütün
    /// kayıtlardan gelir (kümeleme yinelenmez, pencerenin dışındakiler de öğretir); alt
    /// grupların sayıları ve zamanları, seviyeler ve zaman aralığı yalnızca filtreye uyan
    /// kayıtlardan toplanır. Farklı ham mesaj ve saat dilimi sayıları da okunan bütün
    /// kayıtlar içindir: kayıt başına saklanmazlar.
    ///
    /// Görünümde kayıtlar yeniden numaralanır. Dönen listede görünümün k. kaydının bu depodaki
    /// sıra numarası vardır; girdiyi yeniden okuyan kaynak istekleri bununla çevirir. Görünümün
    /// seyrek dizini yoktur. Örneği kesin olmayan bir alt grup (pencereye ilk kaydıyla
    /// girmeyen) görünümde de kesin değildir: örneği `ornekleri_tamamla` ile yeniden okunur.
    pub fn pencere(&self, filtre: CozulmusFiltre) -> (Depo, Vec<usize>) {
        // İfade burada kurulur: her çizimde yeni bir pencere için yeniden kurulmasın
        self.gizleyici();
        let mut columns = RecordColumns::default();
        let mut tam_sira = Vec::new();
        let mut alt_gruplar: Vec<AltGrup> = Vec::new();
        let mut yeni_no: Vec<Option<u32>> = vec![None; self.alt_gruplar.len()];
        let mut seviye_sayilari = [0; 8];
        let (mut en_eski, mut en_yeni, mut aralik) = (None, None, None);
        for (sira, (saniye, eski_no)) in self.columns.records().enumerate() {
            let eski = &self.alt_gruplar[eski_no as usize];
            let seviye = eski.anahtar.seviye;
            if !filtre.zamana_uyar(saniye) {
                continue;
            }
            let zaman = DateTime::from_epoch_seconds(saniye);
            let yeni_sira = tam_sira.len();
            let gecer = filtre.gecer(saniye, seviye);
            aralik = Some(Aralik::genislet(aralik, zaman, gecer.then_some(yeni_sira)));
            if !gecer {
                continue;
            }
            tam_sira.push(sira);
            seviye_sayilari[seviye as usize] += 1;
            en_eski = Some(en_eski.map_or(zaman, |en_eski: DateTime| en_eski.min(zaman)));
            en_yeni = Some(en_yeni.map_or(zaman, |en_yeni: DateTime| en_yeni.max(zaman)));
            let no = match yeni_no[eski_no as usize] {
                Some(no) => {
                    let alt = &mut alt_gruplar[no as usize];
                    alt.adet += 1;
                    alt.ilk = alt.ilk.min(zaman);
                    if zaman >= alt.son {
                        alt.son_kayit = yeni_sira;
                    }
                    alt.son = alt.son.max(zaman);
                    no
                }
                None => {
                    let no = numara(alt_gruplar.len());
                    alt_gruplar.push(AltGrup {
                        anahtar: eski.anahtar,
                        adet: 1,
                        ilk_kayit: yeni_sira,
                        ornek: Rc::clone(&eski.ornek),
                        ornek_kesin: eski.ornek_kesin && eski.ilk_kayit == sira,
                        ilk: zaman,
                        son: zaman,
                        son_kayit: yeni_sira,
                        aktarildi: eski.aktarildi,
                    });
                    yeni_no[eski_no as usize] = Some(no);
                    no
                }
            };
            columns.push(saniye, no);
        }
        let taniklar = self.taniklar.pencere(&filtre);
        let depo = Depo {
            maskeleyici: self.maskeleyici.clone(),
            kumeleyici: self.kumeleyici.clusters_only(),
            filtre: Some(filtre),
            cevirici: self.cevirici,
            satir_bicimi: self.satir_bicimi.clone(),
            konum_turu: self.konum_turu,
            dilimler: self.dilimler.clone(),
            sayilar: self.sayilar,
            gecersiz_utf8: self.gecersiz_utf8,
            columns,
            dizin: SeyrekDizin::default(),
            yeni_girdi: false,
            dosya: 0,
            // Canlı izlemede tek dosya okunur
            dosya_paylari: DosyaPaylari::default(),
            // Hangi kullanıcının pencerede kaldığı bilinmez
            kullanicilar: Kullanicilar::default(),
            seviye_sayilari,
            en_eski,
            en_yeni,
            aralik,
            logun_sonu: self.logun_sonu,
            son_siniri: self.son_siniri,
            dilim_kapsami: Some(self.dilim_kapsami()),
            ham_mesajlar: self.ham_mesajlar.clone(),
            maskeliler: self.maskeliler.clone(),
            maskeli_sirasi: HashMap::new(),
            kokler: self.kokler.clone(),
            izler: self.izler.clone(),
            iz_sirasi: HashMap::new(),
            metot_haritasi: self.metot_haritasi.clone(),
            istisna_metinleri: self.istisna_metinleri.yalniz_liste(),
            zincirler: self.zincirler.yalniz_liste(),
            taslaklar: self.taslaklar.clone(),
            taslak_sirasi: HashMap::new(),
            alt_gruplar,
            alt_grup_sirasi: HashMap::new(),
            butce: self.butce,
            eksikler: self.eksikler,
            taniklar,
            maskeli_sayaci: self.maskeli_sayaci.clone(),
            kume_uyesi: None,
            liste: None,
            ogrenilen: self.ogrenilen.clone(),
        };
        (depo, tam_sira)
    }

    /// İkinci kümeleme turu: kayıtlar, logdaki sırasıyla, ilk turda öğrenilen değişken
    /// konumlarla baştan kümelenir. Her kaydın maskeli mesajı sütunlardaki alt grubundan
    /// bilinir. Özetlenmiş kayıtlar özetin yerinde, birlikte kümelenir (`columns`, "Summaries").
    ///
    /// Her alt grubun bütün kayıtları ikinci turda da aynı kümeye düşüyorsa (neredeyse her
    /// zaman) yalnızca alt grupların küme numaraları değişir. Değilse alt gruplar bölünür
    /// (`bolerek_kur`). İki alt grubun anahtarı aynı olursa da alt gruplar yeniden kurulur, bu
    /// kez birleşerek: Drain sıraya bağlı olduğu için aynı maskeli mesaj ilk turda iki kümeye
    /// düşmüş, ikinci turda aynı kümeye düşmüş olabilir.
    ///
    /// Eksik bir alt grubun kayıtları yeniden kümelenemez: mesajları yoktur. Yerlerine eski
    /// kümelerinin saklanan bir mesajı geçer; düştüğü küme, eski kümenin kalıbını da kapsayacak
    /// kadar genişletilir (`Clusterer::widen`). Kalıp böylece saydığı her kayda uyar.
    fn ikinci_tur(&mut self) {
        let mut kumeleyici = self.kumeleyici.second_pass();
        let mut kumeler: Vec<Option<u32>> = vec![None; self.alt_gruplar.len()];
        let mut bolunen = None;
        for kayitlar in self.columns.iter() {
            let no = kayitlar.subgroup;
            let anahtar = &self.alt_gruplar[no as usize].anahtar;
            let metin = &self.maskeliler[anahtar.maskeli as usize];
            let kume = numara(kumeleyici.add_as(
                anahtar.maskeli as usize,
                metin,
                yaprak_payi(anahtar.seviye),
            ));
            if anahtar.eksik && kumeler[no as usize] != Some(kume) {
                let eski = &self.kumeleyici.clusters()[anahtar.kume as usize];
                kumeleyici.widen(kume as usize, eski, metin);
            }
            kumeleyici.add_repeats(kume as usize, kayitlar.count - 1);
            match kumeler[no as usize] {
                None => kumeler[no as usize] = Some(kume),
                Some(onceki) if onceki == kume => {}
                Some(_) => {
                    bolunen = Some((kayitlar.first, kume));
                    break;
                }
            }
        }
        // Bölünen bir alt grup: tur, alt grupları bölerek sürer
        if let Some((sira, kume)) = bolunen {
            let kaldigi = Kaldigi {
                kumeleyici,
                kumeler,
                sira,
                kume,
            };
            return self.bolerek_kur(kaldigi);
        }
        let anahtarlar: Vec<AltGrupAnahtari> = self
            .alt_gruplar
            .iter()
            .zip(&kumeler)
            .map(|(alt, kume)| AltGrupAnahtari {
                kume: kume.expect(KAYDI_VAR),
                ..alt.anahtar
            })
            .collect();
        let mut gorulen = HashSet::with_capacity(anahtarlar.len());
        if !anahtarlar.iter().all(|anahtar| gorulen.insert(*anahtar)) {
            // Bütün kayıtlar kümelendi: yalnızca alt gruplar yeniden kurulur
            let kaldigi = Kaldigi {
                kumeleyici,
                kumeler,
                sira: self.columns.len(),
                kume: 0,
            };
            return self.bolerek_kur(kaldigi);
        }
        for (alt, anahtar) in self.alt_gruplar.iter_mut().zip(anahtarlar) {
            alt.anahtar = anahtar;
        }
        self.kumeleyici = kumeleyici;
    }

    /// Bölünen ya da birleşen alt gruplarla ikinci tur: alt gruplar yeni kümeleriyle, ilk
    /// kayıtlarının sırasıyla yeniden kurulur; sütunlar yeni numaralarla yeniden yazılır.
    ///
    /// Bölünen bir alt grubun parçası: ilk kaydı alt grubun ilk kaydı değilse mesajı depoda
    /// yoktur; örneği şimdilik alt grubunkidir (`ornek_kesin` false).
    ///
    /// `kaldigi`: turun şimdiye kadarki sonucu. O kayda kadar her alt grubun kayıtları tek bir
    /// kümeye düşmüştür; onlar yeniden kümelenmez, tur kaldığı yerden sürer.
    fn bolerek_kur(&mut self, kaldigi: Kaldigi) {
        let mut kumeleyici = kaldigi.kumeleyici;
        let mut alt_gruplar: Vec<AltGrup> = Vec::new();
        let mut sirasi: HashMap<AltGrupAnahtari, u32> = HashMap::new();
        let mut bolme = self.dosya_paylari.bol();
        let columns = mem::take(&mut self.columns).renumber(|kayitlar| {
            let eski_no = kayitlar.subgroup;
            let eski = &self.alt_gruplar[eski_no as usize];
            let maskeli = eski.anahtar.maskeli;
            let kume = match kayitlar.first {
                sira if sira < kaldigi.sira => kaldigi.kumeler[eski_no as usize].expect(KAYDI_VAR),
                sira if sira == kaldigi.sira => kaldigi.kume,
                _ => {
                    let metin = &self.maskeliler[maskeli as usize];
                    let pay = yaprak_payi(eski.anahtar.seviye);
                    let kume = kumeleyici.add_as(maskeli as usize, metin, pay);
                    if eski.anahtar.eksik {
                        let onceki = &self.kumeleyici.clusters()[eski.anahtar.kume as usize];
                        kumeleyici.widen(kume, onceki, metin);
                    }
                    kumeleyici.add_repeats(kume, kayitlar.count - 1);
                    numara(kume)
                }
            };
            let anahtar = AltGrupAnahtari {
                kume,
                ..eski.anahtar
            };
            let no = match sirasi.get(&anahtar) {
                Some(&no) => {
                    let alt = &mut alt_gruplar[no as usize];
                    alt.kat(kayitlar);
                    // Kayıtlarından biri listeye geçmediyse hepsi sonda yazılır: eksik kalmasın
                    alt.aktarildi &= eski.aktarildi;
                    no
                }
                None => {
                    let no = numara(alt_gruplar.len());
                    alt_gruplar.push(AltGrup {
                        anahtar,
                        adet: kayitlar.count,
                        ilk_kayit: kayitlar.first,
                        ornek: Rc::clone(&eski.ornek),
                        ornek_kesin: eski.ornek_kesin && eski.ilk_kayit == kayitlar.first,
                        ilk: DateTime::from_epoch_seconds(kayitlar.min_time),
                        son: DateTime::from_epoch_seconds(kayitlar.max_time),
                        son_kayit: kayitlar.latest,
                        aktarildi: eski.aktarildi,
                    });
                    sirasi.insert(anahtar, no);
                    no
                }
            };
            if let Some(bolme) = &mut bolme {
                bolme.kayit(eski_no, no, kayitlar.first, kayitlar.count);
            }
            if !self.kullanicilar.bos() {
                self.kullanicilar.tasi(eski_no, no);
            }
            no
        });
        if let Some(bolme) = bolme {
            self.dosya_paylari = bolme.bitir();
        }
        self.kumeleyici = kumeleyici;
        self.alt_gruplar = alt_gruplar;
        self.columns = columns;
    }

    /// Örneği kesin olmayan alt grupların (ikinci turda bölünenlerin) ilk kayıtlarını girdiden
    /// yeniden okur. Bulunamayanın örneği aynı maskeli mesajlı ilk kaydınki kalır.
    pub fn ornekleri_tamamla(&mut self, kaynak: &mut dyn OrnekKaynagi) -> io::Result<()> {
        let istekler: Vec<OrnekIstegi<'_>> = self
            .alt_gruplar
            .iter()
            .filter(|alt| !alt.ornek_kesin && !alt.eksik())
            .map(|alt| OrnekIstegi {
                sira: alt.ilk_kayit,
                maskeli: &self.maskeliler[alt.maskeli()],
                seviye: alt.seviye(),
            })
            .collect();
        if istekler.is_empty() {
            return Ok(());
        }
        let mesajlar = kaynak.mesajlar(&istekler)?;
        for alt in &mut self.alt_gruplar {
            if !alt.ornek_kesin
                && let Some(mesaj) = mesajlar.get(&alt.ilk_kayit)
            {
                alt.ornek = Rc::from(self.maskeleyici.sample(mesaj));
                alt.ornek_kesin = true;
            }
        }
        Ok(())
    }

    /// Drain kümeleri, açılış sırasıyla; kalıpları son halleriyle.
    pub fn kumeler(&self) -> &[Cluster] {
        self.kumeleyici.clusters()
    }

    /// Küme, yaprağı dolduğu için kendi kümesi açılamayan mesajların toplandığı küme mi
    /// (`Clusterer::is_overflow`)?
    pub fn tasma_kumesi(&self, kume: usize) -> bool {
        self.kumeleyici.is_overflow(kume)
    }

    /// Taşma kümelerinde selden ayrılan mesajlar (`drain::outliers`), kendi kümeleriyle: selle aynı
    /// seviyedeki nadir bir hata raporda kendi satırını böyle bulur. Depo değişmez; okuma sürerken
    /// de sorulabilir (canlı izleme).
    ///
    /// `parmak_izleri`: alt grupların parmak izleri. İstisnası olanlara bakılmaz: rapor onları
    /// zaten parmak izleriyle ayırır, burada da ayrılsalar tek bir hata satırlara bölünürdü.
    /// Eksik alt grupların mesajları bilinmez; onlar da taşma kümesinde kalır.
    ///
    /// Erişim loglarının istekleri de burada, adreslerine göre ayrılır (`istekleri_ayir`).
    pub fn ayrilanlar(&self, parmak_izleri: &[Option<ParmakIzi>]) -> Ayrilanlar {
        let istek_var = self.kumeler().iter().any(Cluster::merges_requests);
        let mut ayrilanlar = self.selden_ayrilanlar(parmak_izleri, istek_var);
        if istek_var {
            self.istekleri_ayir(&mut ayrilanlar);
        }
        ayrilanlar
    }

    /// Drain bir isteğin adresini tek bir belirteç görür: yüzden çok farklı adresi olan bir logda
    /// bütün istekler `GET <*>` olurdu. Saklanmış bütün istekler burada adreslerinin bölümlerine göre
    /// satırlara ayrılır (`drain::Clusterer::routes`). Eksik alt grupların adresi bilinmez; onlar Drain'in
    /// kümesinde kalır.
    fn istekleri_ayir(&self, ayrilanlar: &mut Ayrilanlar) {
        // Her maskeli mesajın `istekler`deki sırası; yoksa `AYRILMADI`
        let mut siralar = vec![AYRILMADI; self.maskeliler.len()];
        let mut istekler: Vec<drain::Request<'_>> = Vec::new();
        let mut alt_gruplar: Vec<(usize, usize)> = Vec::new();
        for (no, alt) in self.alt_gruplar.iter().enumerate() {
            let mesaj = &self.maskeliler[alt.maskeli()];
            if alt.eksik() || !mask::is_request(mesaj) {
                continue;
            }
            let sira = &mut siralar[alt.maskeli()];
            if *sira == AYRILMADI {
                *sira = numara(istekler.len());
                istekler.push(drain::Request {
                    message: mesaj,
                    counts: Default::default(),
                });
            }
            let sira = *sira as usize;
            istekler[sira].counts[yaprak_payi(alt.seviye()) as usize] += alt.adet;
            alt_gruplar.push((no, sira));
        }
        let mut kumesi = vec![0; istekler.len()];
        for yol in self.kumeleyici.routes(&istekler) {
            let ilk: Rc<str> = Rc::from(istekler[yol.members[0]].message);
            let adet = (yol.members.iter())
                .map(|&uye| istekler[uye].counts.iter().sum::<usize>())
                .sum();
            for &uye in &yol.members {
                kumesi[uye] = numara(ayrilanlar.kumeler.len());
            }
            (ayrilanlar.kumeler).push(Cluster::of_route(&ilk, &yol.values, adet));
        }
        ayrilanlar.yerler.resize(self.alt_gruplar.len(), AYRILMADI);
        for (no, sira) in alt_gruplar {
            ayrilanlar.yerler[no] = kumesi[sira];
        }
    }

    /// `istek_var`: istekler `istekleri_ayir`a kalır.
    fn selden_ayrilanlar(
        &self,
        parmak_izleri: &[Option<ParmakIzi>],
        istek_var: bool,
    ) -> Ayrilanlar {
        // Çoğu konumu joker olan, içinde ERROR ya da üstü bulunan kümeler
        let mut karma = vec![false; self.kumeler().len()];
        for alt in &self.alt_gruplar {
            if alt.seviye() >= Seviye::Error {
                karma[alt.kume()] = true;
            }
        }
        for (no, karma) in karma.iter_mut().enumerate() {
            *karma = *karma && !self.tasma_kumesi(no) && self.kumeler()[no].is_loose();
        }
        // (küme, maskeli mesaj, alt grup), sıralı: bir mesajın alt grupları yan yana
        let mut adaylar: Vec<(u32, u32, u32)> = self
            .alt_gruplar
            .iter()
            .zip(parmak_izleri)
            .enumerate()
            .filter(|(_, (alt, iz))| {
                !alt.eksik()
                    && iz.is_none()
                    && (karma[alt.kume()] || self.tasma_kumesi(alt.kume()))
                    && !(istek_var && mask::is_request(&self.maskeliler[alt.maskeli()]))
            })
            .map(|(no, (alt, _))| (alt.anahtar.kume, alt.anahtar.maskeli, numara(no)))
            .collect();
        if adaylar.is_empty() {
            return Ayrilanlar::default();
        }
        adaylar.sort_unstable();
        let kumeler: Vec<TasmaKumesi<'_>> = adaylar
            .chunk_by(|a, b| a.0 == b.0)
            .flat_map(|kume| {
                let mesajlar: Vec<&[(u32, u32, u32)]> = kume.chunk_by(|a, b| a.1 == b.1).collect();
                if karma[kume[0].0 as usize] {
                    return self.onemli_azinliklar(mesajlar);
                }
                let uyeler = self.uyeler(&mesajlar);
                vec![TasmaKumesi {
                    pay: yaprak_payi(self.alt_gruplar[kume[0].2 as usize].seviye()),
                    ayrilan: drain::outliers(&uyeler),
                    mesajlar,
                    uyeler,
                }]
            })
            .collect();
        let acilan = yer_dagit(&kumeler, self.butce.kalan());
        if acilan.is_empty() {
            return Ayrilanlar::default();
        }
        let mut kumeleyici = self.kumeleyici.for_outliers();
        let mut yerler = vec![AYRILMADI; self.alt_gruplar.len()];
        for (sira, (kume, satir)) in acilan.into_iter().enumerate() {
            let TasmaKumesi {
                pay,
                mesajlar,
                uyeler,
                ..
            } = &kumeler[kume];
            let ilk = &self.maskeliler[mesajlar[satir[0]][0].1 as usize];
            let otekiler = satir[1..].iter().map(|&uye| uyeler[uye].message);
            let yeni = numara(kumeleyici.add_row(sira, ilk, otekiler, *pay));
            for &(.., no) in satir.iter().flat_map(|&uye| mesajlar[uye]) {
                yerler[no as usize] = yeni;
            }
        }
        Ayrilanlar {
            kumeler: kumeleyici.clusters().to_vec(),
            yerler,
        }
    }

    fn uyeler(&self, mesajlar: &[&[(u32, u32, u32)]]) -> Vec<drain::Member<'_>> {
        let uye = |gruplar: &&[(u32, u32, u32)]| {
            let gruplari = || (gruplar.iter()).map(|&(.., no)| &self.alt_gruplar[no as usize]);
            drain::Member {
                message: &self.maskeliler[gruplar[0].1 as usize],
                count: gruplari().map(|alt| alt.adet).sum(),
                first: gruplari().map(|alt| alt.ilk_kayit).min().expect(KAYDI_VAR),
            }
        };
        mesajlar.iter().map(uye).collect()
    }

    /// Çoğu konumu joker olan bir kümede (`Islem <*> <*> <*>`), kayıtların küçük bir kısmı ötekilerden
    /// önemliyse onlar: 150 000 INFO'nun içindeki tek CRITICAL. Kümede kalsaydı satırın tamamı
    /// CRITICAL görünür, hatanın kendisi görünmezdi.
    ///
    /// Aynı mesaj daha düşük bir seviyede de geçiyorsa ayrılmaz: aynı olayın iki seviyesidir.
    fn onemli_azinliklar<'a>(
        &'a self,
        mut mesajlar: Vec<&'a [(u32, u32, u32)]>,
    ) -> Vec<TasmaKumesi<'a>> {
        let payi = |no: u32| yaprak_payi(self.alt_gruplar[no as usize].seviye()) as u8;
        // Bir mesajın payı en düşük seviyesinindir
        let pay_of = |mesaj: &[(u32, u32, u32)]| mesaj.iter().map(|&(.., no)| payi(no)).min();
        let mut ayrilan = Vec::new();
        for pay in [Share::Critical, Share::Error] {
            let azinlik: Vec<_> = (mesajlar.iter().copied())
                .filter(|mesaj| pay_of(mesaj) == Some(pay as u8))
                .collect();
            let uyeler = self.uyeler(&azinlik);
            let kayit =
                |uyeler: &[drain::Member<'_>]| uyeler.iter().map(|uye| uye.count).sum::<usize>();
            // Azınlık kendinden önemlilere göre değil, önemsizlere göre azınlıktır
            let mut hepsi = mesajlar.clone();
            hepsi.retain(|mesaj| pay_of(mesaj) <= Some(pay as u8));
            let hepsi = kayit(&self.uyeler(&hepsi));
            if uyeler.is_empty()
                || uyeler.len() > EN_COK_AZINLIK
                || kayit(&uyeler) * AZINLIK > hepsi
            {
                continue;
            }
            mesajlar.retain(|mesaj| pay_of(mesaj) != Some(pay as u8));
            ayrilan.push(TasmaKumesi {
                pay,
                ayrilan: (0..uyeler.len()).map(|uye| vec![uye]).collect(),
                mesajlar: azinlik,
                uyeler,
            });
        }
        ayrilan
    }

    /// Satır sayıları (okuma bitince).
    pub fn sayilar(&self) -> SatirSayilari {
        self.sayilar
    }

    pub fn gecersiz_utf8(&self) -> bool {
        self.gecersiz_utf8
    }

    /// Depodaki (filtre varsa filtreye uyan) kayıt sayısı. Dosyadaki bütün kayıtlar:
    /// `sayilar().kayit`.
    pub fn kayit_sayisi(&self) -> usize {
        self.columns.len()
    }

    /// Kayıtlar logdaki sırayla: (zaman, alt grup numarası). Zaman 1970'ten bu yana saniyedir.
    #[cfg(test)]
    pub fn kayitlar(&self) -> impl Iterator<Item = (i64, u32)> + '_ {
        self.columns.records()
    }

    /// Kayıtlar logdaki sırayla; büyük bir logun ilk kısmından sonrası alt grup alt grup özetlenmiş
    /// olabilir. Bir özetin kayıtları karşılaştırma noktasının aynı yanında ve aynı ani artış
    /// dilimindedir (`columns::Slices`).
    pub fn kayit_ozetleri(&self) -> impl Iterator<Item = Summary> + '_ {
        self.columns.iter()
    }

    pub fn alt_gruplar(&self) -> &[AltGrup] {
        &self.alt_gruplar
    }

    /// Alt grubun seviyesi; numarası `kayitlar`dan gelir.
    pub fn alt_grup_seviyesi(&self, alt_grup: u32) -> Seviye {
        self.alt_gruplar[alt_grup as usize].anahtar.seviye
    }

    /// Farklı maskeli mesajların sayısı.
    pub fn maskeli_mesaj_sayisi(&self) -> usize {
        match &self.maskeli_sayaci {
            Some(sayac) => sayac.count(),
            // `DIGER` logun bir mesajı değildir
            None => self.maskeliler.len() - usize::from(self.eksikler.diger > 0),
        }
    }

    /// Farklı mesajların ve farklı maskeli mesajların sayısı, raporda gösterildiği gibi. Bir tahmin
    /// (`distinct`, %0,41 yanılabilir) kesin bilinenle çelişemez: farklı mesaj kayıttan çok, farklı
    /// maskeli mesajdan az olamaz.
    pub fn farkli_mesaj_sayilari(&self) -> (usize, usize) {
        let (ham, maskeli) = (self.ham_mesajlar.count(), self.maskeli_mesaj_sayisi());
        let kayit = self.kayit_sayisi();
        sayilari_uzlastir(
            (ham, self.ham_mesajlar.is_approximate()),
            (maskeli, self.maskeli_mesaj_yaklasik()),
            kayit,
        )
    }

    /// `maskeli_mesaj_sayisi` bir tahmin mi? Yalnızca bellek sınırından sonra olabilir.
    pub fn maskeli_mesaj_yaklasik(&self) -> bool {
        (self.maskeli_sayaci.as_ref()).is_some_and(DistinctCounter::is_approximate)
    }

    /// Bellek sınırından sonra eksik saklanan kayıtlar; sınıra ulaşılmadıysa ya da sonrasında
    /// yeni bir mesaj gelmediyse None. Zaman penceresinde okunan bütün kayıtlardandır.
    pub fn eksikler(&self) -> Option<EksikKayitlar> {
        (self.eksikler != EksikKayitlar::default()).then_some(self.eksikler)
    }

    /// `DIGER` satırındaki mesaj türlerinden izlenenler; satır yoksa boş.
    pub fn taniklar(&self) -> &Taniklar {
        &self.taniklar
    }

    /// Logda adıyla geçen gizli değerleri raporda da gizleyen; öyle bir değer geçmediyse None.
    pub fn gizleyici(&self) -> Option<Arc<Gizleyici>> {
        self.ogrenilen.gizleyici(&self.maskeleyici)
    }

    #[cfg(test)]
    pub fn ogrenilenler(&self) -> Vec<&str> {
        self.ogrenilen.degerleri()
    }

    /// Alt grup `DIGER` satırında mı sayıldı (`digerine_yaz`)?
    pub fn digerinde(&self, alt: &AltGrup) -> bool {
        alt.eksik() && self.maskeli_mesaj(alt.maskeli()) == DIGER
    }

    /// Numarası verilen maskeli mesaj (`AltGrup::maskeli`).
    pub fn maskeli_mesaj(&self, no: usize) -> &str {
        &self.maskeliler[no]
    }

    /// Alt grubun kayıtlarının istisnasının kendi metni. None: yok ya da mesajda zaten yazıyor;
    /// `Some(None)`: var ama saklanmadı.
    pub fn istisna_metni(&self, alt: &AltGrup) -> Option<Option<&str>> {
        alt.anahtar.metin.bul(&self.istisna_metinleri.liste)
    }

    /// Farklı maskeli mesajlar, ilk görüldükleri sırayla.
    #[cfg(test)]
    pub fn maskeli_mesajlar(&self) -> Vec<&str> {
        self.maskeliler.iter().map(|mesaj| &**mesaj).collect()
    }

    /// Her alt grubun parmak izi, alt gruplarla aynı sırada.
    #[cfg(test)]
    pub fn parmak_izleri(&self) -> Vec<Option<ParmakIzi>> {
        self.istisnalar().parmak_izleri
    }

    /// Alt grupların istisnaları, rapora yazılacak halleriyle: parmak izleri ve önceki istisnalar.
    pub fn istisnalar(&self) -> AltGrupIstisnalari {
        let mut parmak_izleri = self.parmak_izlerini_cikar();
        let mut zincirler: Vec<Option<Zincir<'static>>> = vec![None; self.zincirler.liste.len()];
        // Alt gruplar ilk kayıtlarının sırasındadır: güvenli raporda numaralar logda ilk görülme
        // sırasıyladır. Önce hataların kendileri numaralanır
        let mut adsiz = (self.maskeleyici.safe).then(Adsizlastirici::default);
        if let Some(adsiz) = &mut adsiz {
            for iz in parmak_izleri.iter_mut().flatten() {
                *iz = adsiz.uygula(iz);
            }
        }
        for alt in &self.alt_gruplar {
            if let Some(no) = alt.anahtar.zincir.sirasi()
                && let yazilan @ None = &mut zincirler[no]
            {
                let zincir = &self.zincirler.liste[no];
                let mut zincir = koke_gore_zincir(zincir, &self.kokler);
                if let Some(adsiz) = &mut adsiz {
                    zincir = adsiz.zinciri_uygula(&zincir);
                }
                *yazilan = Some(zincir);
            }
        }
        AltGrupIstisnalari {
            parmak_izleri,
            zincirler,
        }
    }

    /// Her alt grubun parmak izi, alt gruplarla aynı sırada. Taslakların parmak izi logun
    /// bütün kökleriyle çıkarılır. Konum fonksiyonla belirleniyorsa satırla kalmış konumlar
    /// (çağrıları bilinmeyen kayıtlar) bütün yığın izlerinden öğrenilenle tamamlanır.
    fn parmak_izlerini_cikar(&self) -> Vec<Option<ParmakIzi>> {
        let taslak_istisnalari: Vec<Istisna<'_>> =
            self.taslaklar.iter().map(IstisnaTaslagi::istisna).collect();
        // Taslakların kökü artık bilinir; her birininki bir kez bulunur
        let taslak_kokleri: Vec<Option<&str>> = taslak_istisnalari
            .iter()
            .map(|istisna| istisna.cozulmus_kok(&self.kokler))
            .collect();
        let harita = match self.konum_turu {
            KonumTuru::Metot => {
                // Taslakların yığın izleri de katılır
                let mut harita = self.metot_haritasi.clone();
                for (istisna, &kok) in taslak_istisnalari.iter().zip(&taslak_kokleri) {
                    harita.ogren(istisna, kok);
                }
                Some(harita)
            }
            KonumTuru::Satir => None,
        };
        let tamamla = |mut iz: ParmakIzi| {
            if let Some(harita) = &harita {
                harita.tamamla(&mut iz);
            }
            iz
        };
        let izler: Vec<ParmakIzi> = self.izler.iter().cloned().map(tamamla).collect();
        let taslak_izleri: Vec<ParmakIzi> = taslak_istisnalari
            .iter()
            .zip(&taslak_kokleri)
            .map(|(istisna, &kok)| tamamla(istisna.koke_gore(kok, self.konum_turu)))
            .collect();
        let mut kumeli: Vec<(usize, Option<ParmakIzi>)> = self
            .alt_gruplar
            .iter()
            .map(|alt| match alt.anahtar.istisna {
                IstisnaNo::Yok => None,
                IstisnaNo::Iz(no) => {
                    let mut iz = izler[no as usize].clone();
                    iz.satiri_goster(alt.anahtar.satir);
                    Some(iz)
                }
                IstisnaNo::Taslak(no) => Some(taslak_izleri[no as usize].clone()),
            })
            .zip(self.alt_gruplar.iter().map(AltGrup::kume))
            .map(|(iz, kume)| (kume, iz))
            .collect();
        satirlari_esle(&mut kumeli);
        let mut parmak_izleri: Vec<Option<ParmakIzi>> =
            kumeli.into_iter().map(|(_, iz)| iz).collect();
        for (iz, alt) in parmak_izleri.iter_mut().zip(&self.alt_gruplar) {
            if let Some(iz) = iz
                && !alt.eksik()
            {
                iz.konuyu_bul(self.maskeli_mesaj(alt.maskeli()));
            }
        }
        self.degisken_adlari_unut(&mut parmak_izleri);
        parmak_izleri
    }

    /// Bir kümede çok sayıda farklı tablo, kolon ya da kısıt adı varsa ad bir değişkendir: o kümenin
    /// parmak izlerinden çıkarır (`SEMA_ADI_SINIRI`).
    fn degisken_adlari_unut(&self, parmak_izleri: &mut [Option<ParmakIzi>]) {
        let mut adlar: HashMap<usize, HashSet<&str>> = HashMap::new();
        for (iz, alt) in parmak_izleri.iter().zip(&self.alt_gruplar) {
            if let Some(ad) = iz.as_ref().and_then(ParmakIzi::sema_konusu) {
                adlar.entry(alt.kume()).or_default().insert(ad);
            }
        }
        adlar.retain(|_, adlar| adlar.len() > SEMA_ADI_SINIRI);
        let degiskenler: HashSet<usize> = adlar.into_keys().collect();
        for (iz, alt) in parmak_izleri.iter_mut().zip(&self.alt_gruplar) {
            if degiskenler.contains(&alt.kume())
                && let Some(iz) = iz
                && iz.sema_konusu().is_some()
            {
                iz.konuyu_unut();
            }
        }
    }

    /// Farklı ham (maskelenmemiş) mesajların sayısı.
    pub fn ham_mesajlar(&self) -> &DistinctCounter {
        &self.ham_mesajlar
    }

    /// Her seviyeden kaç kayıt var; en önemli seviye başta, kaydı olmayan seviyeler yok.
    pub fn seviye_sayilari(&self) -> Vec<(Seviye, usize)> {
        Seviye::HEPSI
            .into_iter()
            .rev()
            .map(|seviye| (seviye, self.seviye_sayilari[seviye as usize]))
            .filter(|&(_, adet)| adet > 0)
            .collect()
    }

    /// En eski ve en yeni kaydın zamanı, raporun saat diliminde. Hiç kayıt yoksa None.
    pub fn zaman_araligi(&self) -> Option<(DateTime, DateTime)> {
        Some((self.en_eski?, self.en_yeni?))
    }

    /// En eski kaydın zamanı.
    pub fn en_eski(&self) -> Option<DateTime> {
        self.en_eski
    }

    /// En yeni kaydın zamanı.
    pub fn en_yeni(&self) -> Option<DateTime> {
        self.en_yeni
    }

    /// Raporun baktığı süre. Hiç kayıt yoksa None.
    pub fn aralik(&self) -> Option<Aralik> {
        self.aralik
    }

    /// Okunan en yeni kaydın zamanı, filtreye uymasa da. Şu andan ileri tarihli bir kayıt, başka
    /// kayıt varsa sayılmaz (`LogunSonu`).
    pub fn okunan_en_yeni(&self) -> Option<DateTime> {
        self.logun_sonu.zaman()
    }

    /// Canlı izlemede şu an: bundan ileri tarihli kayıtlar logun sonu sayılmaz.
    pub fn simdi_ver(&mut self, simdi: DateTime) {
        self.son_siniri = Some(LogunSonu::siniri(simdi));
    }

    /// Raporun saat dilimi: verildiyse o, verilmediyse logda saat dilimi yazılı ilk kaydınki.
    /// İkisi de yoksa None: zamanlar logda yazıldığı gibidir.
    pub fn saat_dilimi(&self) -> Option<TimeZone> {
        self.cevirici.zone()
    }

    /// Saat dilimi komut satırında mı verildi?
    pub fn saat_dilimi_verildi(&self) -> bool {
        self.cevirici.is_given()
    }

    /// Depodaki kayıtların saat dilimleri: kaçının çevrildiği, kaçında dilim yazılmadığı.
    /// Zaman penceresinde okunan bütün kayıtlarınkiler (`dilim_kapsami`).
    pub fn dilim_sayilari(&self) -> &DilimSayilari {
        &self.dilimler
    }

    /// Saat dilimi sayılarının kaç kayıttan sayıldığı.
    pub fn dilim_kapsami(&self) -> usize {
        self.dilim_kapsami.unwrap_or_else(|| self.kayit_sayisi())
    }

    /// Seyrek dizin: her `SeyrekDizin::aralik` kayıtta bir kaydın girdideki konumu.
    pub fn dizin(&self) -> &SeyrekDizin {
        &self.dizin
    }

    /// Girdi baştan başlıyor (canlı izlemede döndürülen dosya): bundan sonra gelen kayıtların
    /// konumları yeni girdidedir. Yeni girdinin ilk kaydı dizine yazılır; onun bloğundaki
    /// kayıtlar da yeni girdiden yeniden okunabilsin.
    pub fn yeni_girdi(&mut self) {
        self.yeni_girdi = true
    }

    /// Birden çok dosya okunurken sıradaki dosya başlıyor. `yeni_girdi`den farkı: önceki
    /// dosyalar da yeniden okunabilir, dizin hangi kaydın hangi dosyada olduğunu saklar.
    pub fn yeni_dosya(&mut self) {
        self.dosyayi_say();
        self.yeni_girdi();
        self.dosya += 1;
    }

    /// Biten dosyanın alt gruplardaki payları.
    fn dosyayi_say(&mut self) {
        let adetler = self.alt_gruplar.iter().map(AltGrup::adet);
        self.dosya_paylari
            .dosya_bitti(self.dosya, adetler, self.columns.len());
    }

    /// Birden çok dosya okunduysa alt grupların dosyalardaki payları.
    pub fn dosya_paylari(&self) -> &DosyaPaylari {
        &self.dosya_paylari
    }

    /// Alt grupların kullanıcıları.
    pub fn kullanicilar(&self) -> &Kullanicilar {
        &self.kullanicilar
    }

    /// Kaydı alt grubunda sayar. Alt grup yoksa açılır. Kaydın saklanması gereken bir parçası
    /// bütçeye sığmıyorsa None: kayıt sayılmadı.
    fn alt_gruba_yaz(
        &mut self,
        kayit: &HazirKayit<'_>,
        sira: usize,
        zaman: DateTime,
    ) -> Option<Yazilan> {
        let (istisna, satir) = match kayit.istisna_yeri {
            Some(yeri) => yeri,
            None => self.istisna_no(kayit.istisna, kayit.seviye)?,
        };
        let (maskeli, kume, eksik) = self.yerlestir(kayit.maskeli, kayit.seviye)?;
        let anahtar = AltGrupAnahtari {
            maskeli,
            kume,
            istisna,
            satir,
            metin: EkNo::YOK,
            zincir: EkNo::YOK,
            seviye: kayit.seviye,
            eksik,
        };
        let anahtar = self.ekleriyle(anahtar, kayit);
        let no = self.alt_grupta_say(anahtar, kayit, sira, zaman)?;
        Some(Yazilan { anahtar, no })
    }

    /// `alt_gruba_yaz`, alt grubun anahtarı belliyken.
    fn alt_grupta_say(
        &mut self,
        anahtar: AltGrupAnahtari,
        kayit: &HazirKayit<'_>,
        sira: usize,
        zaman: DateTime,
    ) -> Option<u32> {
        let AltGrupAnahtari {
            maskeli: maskeli_no,
            kume,
            istisna,
            zincir,
            eksik,
            ..
        } = anahtar;
        let no = match self.alt_grup_sirasi.get(&anahtar) {
            Some(&no) => no,
            None => {
                let kendi_ornegi = eksik || kayit.maskelendi && !self.maskeleyici.safe;
                let ornek = match kendi_ornegi {
                    true if self.maskeleyici.safe => Rc::from(kayit.maskeli),
                    true => Rc::from(self.maskeleyici.sample(&(kayit.mesaj)())),
                    false => Rc::clone(&self.maskeliler[maskeli_no as usize]),
                };
                let istisna_boyu = match istisna {
                    IstisnaNo::Yok => None,
                    IstisnaNo::Iz(no) => Some(self.izler[no as usize].boy()),
                    IstisnaNo::Taslak(no) => Some(self.taslaklar[no as usize].boy()),
                };
                // Kendi satırını açarsa zincir de oraya kopyalanır
                let zincir = zincir.sirasi().map(|no| &self.zincirler.liste[no]);
                let zincir_boyu = zincir.map_or(0, |zincir| zincir.boy());
                let istisna_boyu = istisna_boyu.map(|boy| boy + zincir_boyu);
                let ornek_boyu = if kendi_ornegi { ornek.len() } else { 0 };
                let joker = self.kumeleyici.clusters()[kume as usize]
                    .wildcards()
                    .count();
                let pay =
                    butce::alt_grup_payi(ornek_boyu, istisna_boyu, kayit.maskeli.len(), joker);
                if !self.butce.sigar(pay, kayit.seviye) {
                    return None;
                }
                self.butce.harca(pay);
                let no = self.alt_grup_ac(anahtar, ornek, sira, zaman);
                self.alt_gruplar[no as usize].aktarildi =
                    eksik && self.kumeleyici.is_overflow(kume as usize);
                no
            }
        };
        if eksik {
            self.kumeleyici.join(kume as usize, kayit.maskeli);
            self.eksikler.degersiz += 1;
            if self.alt_gruplar[no as usize].aktarildi {
                self.aktar(kayit, zaman);
            }
        }
        self.say(no, sira, zaman);
        Some(no)
    }

    /// Mesajı saklanmayan, kendi satırı da olmayacak önemli bir kaydı listeye yazar.
    fn aktar(&mut self, kayit: &HazirKayit<'_>, zaman: DateTime) {
        if let Some(liste) = &mut self.liste
            && kayit.seviye >= Seviye::Error
        {
            let kesik = ogrenme::kesik_mi(&(kayit.mesaj)());
            liste.kayit(kayit.seviye, kayit.maskeli, zaman, kesik);
        }
    }

    /// Bütçeye sığmayan kaydı `DIGER` satırında, kendi seviyesinde sayar. En fazla seviye sayısı
    /// kadar alt grup açar.
    fn digerine_yaz(&mut self, kayit: &HazirKayit<'_>, sira: usize, zaman: DateTime) -> u32 {
        self.eksikler.diger += 1;
        // Güvenli raporda sınıf adları numaralıdır; numarası olmayan bir ad yazılamaz
        let istisna = kayit.istisna.filter(|_| !self.maskeleyici.safe);
        let sinif = istisna.map(Istisna::sinif);
        self.taniklar
            .ekle(kayit.maskeli, sinif, kayit.seviye, zaman);
        let maskeli = match self.maskeli_sirasi.get(DIGER) {
            Some(&no) => no,
            None => self.maskeli_ekle(DIGER),
        };
        let anahtar = AltGrupAnahtari {
            maskeli,
            kume: self.kumeye_koy(maskeli, kayit.seviye),
            istisna: IstisnaNo::Yok,
            satir: None,
            metin: EkNo::YOK,
            zincir: EkNo::YOK,
            seviye: kayit.seviye,
            eksik: true,
        };
        let no = match self.alt_grup_sirasi.get(&anahtar) {
            Some(&no) => no,
            None => {
                // İlk kaydın mesajı: neyin sığmadığına bir örnek
                let ornek = match self.maskeleyici.safe {
                    true => Rc::from(DIGER),
                    false => Rc::from(self.maskeleyici.sample(&(kayit.mesaj)())),
                };
                let no = self.alt_grup_ac(anahtar, ornek, sira, zaman);
                self.alt_gruplar[no as usize].aktarildi = true;
                no
            }
        };
        self.aktar(kayit, zaman);
        self.say(no, sira, zaman);
        no
    }

    /// Anahtarın, kaydın istisnasının metni ve önceki istisnalarıyla tamamlanmış hali.
    ///
    /// Ekler bir kaydın sayılmasını hiçbir zaman engellemez: bellek sınırına gelindikten sonra ne yeni
    /// bir ek saklanır ne de ek yüzünden yeni bir alt grup açılır, yedek hatalara kalır. Çok farklı
    /// metin varsa ilk `METIN_SAYISI`, çok farklı zincir varsa ilk `ZINCIR_SAYISI` tanesi saklanır. Bu
    /// kararlar geri dönmez: aynı anahtarın aynı ekleri sonradan başka bir sonuç vermez (`Yazilan`).
    fn ekleriyle(&mut self, anahtar: AltGrupAnahtari, kayit: &HazirKayit<'_>) -> AltGrupAnahtari {
        let saklanmadi = |var: bool| if var { EkNo::SAKLANMADI } else { EkNo::YOK };
        let eksiz = AltGrupAnahtari {
            metin: saklanmadi(kayit.istisna_metni.is_some()),
            zincir: saklanmadi(kayit.zincir.is_some()),
            ..anahtar
        };
        if anahtar.eksik || !eksiz.metin.var() && !eksiz.zincir.var() {
            return eksiz;
        }
        let (sahip, en_cok) = self.ek_sahibi(anahtar);
        let dolu = self.butce.dolu();
        let mut yeni = eksiz;
        if let Some(metin) = kayit.istisna_metni {
            let metinler = &mut self.istisna_metinleri;
            if let Some(no) = metinler.bul(sahip, |bilinen| *bilinen == *metin) {
                yeni.metin = EkNo::no(no);
            } else if !dolu && metinler.sayisi(sahip) < en_cok {
                self.butce.harca(butce::istisna_metni_payi(metin));
                yeni.metin = EkNo::no(metinler.ekle(sahip, Rc::from(metin)));
            }
        }
        if let Some(zincir) = kayit.zincir {
            let zincirler = &mut self.zincirler;
            if let Some(no) = zincirler.bul(sahip, |bilinen| bilinen == zincir) {
                yeni.zincir = EkNo::no(no);
            } else if !dolu && zincirler.sayisi(sahip) < ZINCIR_SAYISI {
                self.butce.harca(butce::zincir_payi(zincir.boy()));
                yeni.zincir = EkNo::no(zincirler.ekle(sahip, Rc::new(zincir.sahiplen())));
            }
        }
        match dolu && !self.alt_grup_sirasi.contains_key(&yeni) {
            true => eksiz,
            false => yeni,
        }
    }

    /// Eklerin kimin adına sayılacağı ve onun en çok kaç metninin saklanacağı.
    ///
    /// Hangi kayıtların istisnasının aynı olduğu, sınıfı ve yeri dışında, gizlenen değerlere bağlıdır
    /// (HTTP durumu, yığın izi): güvenli raporda sınır ona bağlı olamaz (`safe`).
    fn ek_sahibi(&self, anahtar: AltGrupAnahtari) -> (Sahip, usize) {
        match self.maskeleyici.safe {
            true => ((anahtar.maskeli, IstisnaNo::Yok), GUVENLI_METIN_SAYISI),
            false => ((anahtar.maskeli, anahtar.istisna), METIN_SAYISI),
        }
    }

    /// Henüz kaydı olmayan bir alt grup açar.
    fn alt_grup_ac(
        &mut self,
        anahtar: AltGrupAnahtari,
        ornek: Rc<str>,
        sira: usize,
        zaman: DateTime,
    ) -> u32 {
        let no = numara(self.alt_gruplar.len());
        self.alt_gruplar.push(AltGrup {
            anahtar,
            adet: 0,
            ilk_kayit: sira,
            ornek,
            ornek_kesin: true,
            ilk: zaman,
            son: zaman,
            son_kayit: sira,
            aktarildi: false,
        });
        self.alt_grup_sirasi.insert(anahtar, no);
        no
    }

    /// Kaydı alt grubuna katar.
    fn say(&mut self, no: u32, sira: usize, zaman: DateTime) {
        let alt = &mut self.alt_gruplar[no as usize];
        alt.adet += 1;
        alt.ilk = alt.ilk.min(zaman);
        // Aynı andaki kayıtlardan logda sonra gelen daha yenidir
        if zaman >= alt.son {
            alt.son_kayit = sira;
        }
        alt.son = alt.son.max(zaman);
    }

    /// Maskeli mesajın numarası, Drain kümesi ve kendisinin saklanmadığı (`eksik`). İlk kez
    /// görülen bir mesaj saklanır; bellek sınırından sonra yalnızca hiçbir kümeye benzemiyorsa.
    /// Mesajın ya da yeni kümesinin payı sığmıyorsa None.
    fn yerlestir(&mut self, maskeli: &str, seviye: Seviye) -> Option<(u32, u32, bool)> {
        if let Some(&no) = self.maskeli_sirasi.get(maskeli) {
            return Some((no, self.kumele(no, seviye)?, false));
        }
        if self.butce.dolu() || self.maskeli_sayaci.is_some() {
            self.maskeli_say(maskeli);
        }
        if self.butce.dolu() {
            let uyeler = self.kume_uyesi.get_or_insert_with(|| {
                let mut uyeler = HashMap::new();
                // Önce eksik alt gruplar: kümenin sonraki kayıtları yenisini açmasın
                let (eksik, tam): (Vec<_>, Vec<_>) =
                    self.alt_gruplar.iter().partition(|alt| alt.eksik());
                for alt in eksik.into_iter().chain(tam) {
                    let AltGrupAnahtari { kume, maskeli, .. } = alt.anahtar;
                    uyeler.entry(kume).or_insert(maskeli);
                }
                uyeler
            });
            if let Some(kume) = self
                .kumeleyici
                .find(maskeli, yaprak_payi(seviye))
                .map(numara)
                && let Some(&uye) = uyeler.get(&kume)
            {
                return Some((uye, kume, true));
            }
        }
        let pay = butce::mesaj_payi(maskeli) + butce::kume_payi(maskeli);
        if !self.butce.sigar(pay, seviye) {
            return None;
        }
        self.butce.harca(butce::mesaj_payi(maskeli));
        let no = self.maskeli_ekle(maskeli);
        Some((no, self.kumeye_koy(no, seviye), false))
    }

    /// Saklanmayabilecek bir maskeli mesajı farklı mesajların sayısına katar.
    fn maskeli_say(&mut self, maskeli: &str) {
        let sayac = self.maskeli_sayaci.get_or_insert_with(|| {
            let mut sayac = DistinctCounter::default();
            for mesaj in self.maskeliler.iter().filter(|mesaj| ***mesaj != *DIGER) {
                sayac.insert(mesaj);
            }
            sayac
        });
        sayac.insert(maskeli);
    }

    /// Yeni bir maskeli mesajı saklar.
    fn maskeli_ekle(&mut self, maskeli: &str) -> u32 {
        let no = numara(self.maskeliler.len());
        let metin: Rc<str> = Rc::from(maskeli);
        self.maskeliler.push(Rc::clone(&metin));
        self.maskeli_sirasi.insert(metin, no);
        no
    }

    /// Saklanan mesajı Drain'e verir; dönen kümesi. `seviye`: bu kaydınki. Bilinen bir mesaj da yeni
    /// bir küme açabilir (dolu bir yaprakta, daha önemli bir seviyeyle): bellek sınırından sonra
    /// onun payı da sorulur, sığmıyorsa None.
    fn kumele(&mut self, maskeli: u32, seviye: Seviye) -> Option<u32> {
        if self.butce.dolu() {
            let (no, pay) = (maskeli as usize, yaprak_payi(seviye));
            let metin = &self.maskeliler[no];
            // Ucuzdan pahalıya: kümesi belli mi, yenisi sığar mı, yenisi gerekli mi?
            if self.kumeleyici.cached(no, pay).is_none()
                && !self.butce.sigar(butce::kume_payi(metin), seviye)
                && self.kumeleyici.find(metin, pay).is_none()
            {
                return None;
            }
        }
        Some(self.kumeye_koy(maskeli, seviye))
    }

    /// `kumele`, yeni bir kümenin payı sorulmadan: çağıran sormuştur ya da küme bir kez açılır
    /// (`DIGER`).
    fn kumeye_koy(&mut self, maskeli: u32, seviye: Seviye) -> u32 {
        let metin = &self.maskeliler[maskeli as usize];
        let onceki = self.kumeleyici.clusters().len();
        let pay = yaprak_payi(seviye);
        let kume = self.kumeleyici.add_as(maskeli as usize, metin, pay);
        if self.kumeleyici.clusters().len() > onceki {
            self.butce.harca(butce::kume_payi(metin));
        }
        if let Some(uyeler) = &mut self.kume_uyesi {
            uyeler.entry(numara(kume)).or_insert(maskeli);
        }
        numara(kume)
    }

    /// Kaydın istisnası ve parmak izinde gösterilecek satırı. Kökü kendi yollarındaysa parmak
    /// izi hemen çıkarılır; değilse istisna taslak olarak saklanır. Kaydın kökü, başka
    /// kayıtlar için bilinen köklere eklenir. İstisna yeniyse ve bütçeye sığmıyorsa None.
    fn istisna_no(
        &mut self,
        istisna: Option<&Istisna<'_>>,
        seviye: Seviye,
    ) -> Option<(IstisnaNo, Option<u32>)> {
        let Some(istisna) = istisna else {
            return Some((IstisnaNo::Yok, None));
        };
        match istisna.kok() {
            Some(kok) => {
                // Bunlar yalnızca başka kayıtların konumlarını iyileştirir: sığmazsa öğrenilmez
                if !kok.is_empty()
                    && !self.kokler.contains(kok)
                    && self.butce.sigar(kok.len(), seviye)
                {
                    self.butce.harca(100 + kok.len());
                    self.kokler.insert(kok.to_owned());
                }
                if self.konum_turu == KonumTuru::Metot && self.butce.sigar(0, seviye) {
                    let onceki = self.metot_haritasi.boy();
                    self.metot_haritasi.ogren(istisna, Some(kok));
                    // Rapor çıkarılırken bir kopyası olur
                    self.butce.harca(2 * (self.metot_haritasi.boy() - onceki));
                }
                let iz = istisna.koke_gore(Some(kok), self.konum_turu);
                let satir = iz.gosterilen_satir();
                let boy = iz.boy();
                let no = numaralandir(
                    &mut self.iz_sirasi,
                    &mut self.izler,
                    &mut self.butce,
                    iz,
                    boy,
                    seviye,
                )?;
                Some((IstisnaNo::Iz(no), satir))
            }
            None => {
                let taslak = istisna.taslak();
                let boy = taslak.boy();
                let no = numaralandir(
                    &mut self.taslak_sirasi,
                    &mut self.taslaklar,
                    &mut self.butce,
                    taslak,
                    boy,
                    seviye,
                )?;
                Some((IstisnaNo::Taslak(no), None))
            }
        }
    }
}

/// Bu seviyedeki bir kaydın dolu bir Drain yaprağındaki payı.
fn yaprak_payi(seviye: Seviye) -> Share {
    match seviye {
        Seviye::Debug | Seviye::Info | Seviye::Notice => Share::Low,
        Seviye::Warning => Share::Warning,
        Seviye::Error => Share::Error,
        Seviye::Critical | Seviye::Alert | Seviye::Emergency => Share::Critical,
    }
}

/// Değerin numarası; listede yoksa sona eklenir. Yeni değer bütçeye sığmıyorsa None.
fn numaralandir<T: Hash + Eq + Clone>(
    sira: &mut HashMap<T, u32>,
    liste: &mut Vec<T>,
    butce: &mut Butce,
    deger: T,
    boy: usize,
    seviye: Seviye,
) -> Option<u32> {
    if let Some(&no) = sira.get(&deger) {
        return Some(no);
    }
    let pay = butce::istisna_payi(boy);
    if !butce.sigar(pay, seviye) {
        return None;
    }
    butce.harca(pay);
    let no = numara(liste.len());
    liste.push(deger.clone());
    sira.insert(deger, no);
    Some(no)
}

/// Listedeki sıradan numara. Numaralar `u32`: depo kayıt başına yer kaplayan yerlerde küçük
/// kalsın diye. Dört milyardan fazla farklı mesaj ya da alt grup belleğe sığmazdı.
fn numara(sira: usize) -> u32 {
    u32::try_from(sira).expect("dört milyardan az farklı değer")
}

/// Testler için: metni okuyup varsayılan Drain ayarlarıyla depoya doldurur.
#[cfg(test)]
pub fn metinden(metin: &str) -> Depo {
    metinden_ayarlarla(metin, &drain::Settings::default())
}

/// Testler için: metni okuyup depoya doldurur.
#[cfg(test)]
pub fn metinden_ayarlarla(metin: &str, ayarlar: &drain::Settings) -> Depo {
    let ayarlar = DepoAyarlari {
        drain: ayarlar.clone(),
        ..DepoAyarlari::default()
    };
    Depo::doldur(ayarlar, metin.as_bytes()).expect("bellekten okuma")
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::columns::{Sizes, Slices};
    use crate::filtre::Filtre;
    use crate::okuyucu;
    use crate::okuyucu::DIZIN_ARALIGI;

    /// `DateTime` olarak: "2026-10-24 10:00:00"
    fn zaman(metin: &str) -> DateTime {
        DateTime::from_record(metin)
    }

    #[test]
    fn zaman_araligi_en_eski_ve_en_yeni_kayittir() {
        // Kayıtlar dosyada her zaman sıralı olmayabilir (aynı anda yazan birden fazla işlem)
        let depo = metinden(
            "[2026-10-24 10:00:05] local.INFO: b\n\
             [2026-10-24 09:59:59] local.INFO: a\n\
             [2026-10-24 10:00:01] local.INFO: c",
        );
        assert_eq!(
            depo.zaman_araligi(),
            Some((zaman("2026-10-24 09:59:59"), zaman("2026-10-24 10:00:05")))
        );
        assert_eq!(metinden("").zaman_araligi(), None);
        assert_eq!(metinden("").en_eski(), None);

        // Metin olarak karşılaştırılsaydı en eski 10:00 olurdu: " " < "T". Saat dilimi +00:00
        // (yazılı ilk kayıttan); 10:00+03:00, 07:00+00:00'dır.
        let depo = metinden(
            "[2026-10-24 10:00:00] local.ERROR: x\n\
             {\"message\":\"y\",\"level_name\":\"INFO\",\"datetime\":\"2026-10-24T09:00:00+00:00\"}\n\
             [2026-10-24 09:00:00] local.INFO: z\n\
             [2026-10-24T10:00:00+03:00] local.INFO: w",
        );
        assert_eq!(
            depo.zaman_araligi(),
            Some((zaman("2026-10-24 07:00:00"), zaman("2026-10-24 10:00:00")))
        );
    }

    #[test]
    fn kayitlar_raporun_saat_dilimine_cevrilir() {
        // Yaz saatinden kış saatine geçen bir log: önce +03:00, sonra +02:00. Raporun dilimi
        // logda yazılı ilk dilim (+03:00); +02:00'daki kayıtlar bir saat ileri alınır. Dilimsiz
        // kayıt raporun diliminde sayılır.
        let metin = "[2026-10-24 23:00:00] local.INFO: Gece görevi\n\
                     [2026-10-25T02:30:00+03:00] local.ERROR: Kuyruk 1 dolu\n\
                     [2026-10-25T02:10:00+02:00] local.ERROR: Kuyruk 2 dolu\n\
                     [2026-10-25T02:40:00+02:00] local.ERROR: Kuyruk 3 dolu";
        let depo = metinden(metin);
        assert_eq!(depo.saat_dilimi(), TimeZone::parse("+03:00"));
        assert!(!depo.saat_dilimi_verildi());
        let iki = TimeZone::parse("+02:00").unwrap();
        assert_eq!(
            depo.dilim_sayilari(),
            &DilimSayilari {
                cevrilen: 2,
                cevrilen_dilimler: BTreeSet::from([iki]),
                yazilmamis: 1,
            }
        );
        // 02:10+02:00 = 03:10+03:00: 02:30'dan sonradır
        let alt = depo.alt_gruplar();
        assert_eq!(alt[1].ilk(), zaman("2026-10-25 02:30:00"));
        assert_eq!(alt[1].son(), zaman("2026-10-25 03:40:00"));
        let saniyeler: Vec<i64> = depo.kayitlar().map(|(saniye, _)| saniye).collect();
        assert_eq!(
            saniyeler,
            [
                "2026-10-24 23:00:00",
                "2026-10-25 02:30:00",
                "2026-10-25 03:10:00",
                "2026-10-25 03:40:00"
            ]
            .map(|metin| zaman(metin).epoch_seconds())
        );

        // Dilim verilirse her kayıt ona çevrilir; filtre de bu dilimdedir
        let ayarlar = DepoAyarlari {
            saat_dilimi: TimeZone::parse("Z"),
            filtre: Some(
                crate::filtre::Filtre {
                    baslangic: crate::datetime::TimePoint::parse("2026-10-25 00:00"),
                    ..crate::filtre::Filtre::default()
                }
                .coz(None)
                .unwrap(),
            ),
            ..DepoAyarlari::default()
        };
        let depo = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
        assert!(depo.saat_dilimi_verildi());
        assert_eq!(depo.kayit_sayisi(), 2);
        assert_eq!(
            depo.zaman_araligi(),
            Some((zaman("2026-10-25 00:10:00"), zaman("2026-10-25 00:40:00")))
        );
        assert_eq!(depo.dilim_sayilari().cevrilen, 2);
        assert_eq!(depo.dilim_sayilari().yazilmamis, 0);
    }

    #[test]
    fn seviyeler_ve_satir_sayilari() {
        let icerik = include_str!("../ornekler/laravel.log");
        let depo = metinden(icerik);
        assert_eq!(depo.kayit_sayisi(), 59);
        assert_eq!(
            depo.sayilar(),
            SatirSayilari {
                satir: 205,
                kayit: 59,
                devam: 143,
                yetim: 3,
                taninmayan_seviye: 0,
                baska_bicim: 0,
            }
        );
        let seviyeler = depo.seviye_sayilari();
        assert_eq!(seviyeler[0], (Seviye::Critical, 2));
        assert_eq!(seviyeler[1], (Seviye::Error, 16));
        assert_eq!(seviyeler.last(), Some(&(Seviye::Debug, 3)));
        assert_eq!(seviyeler.iter().map(|&(_, adet)| adet).sum::<usize>(), 59);
        assert_eq!(
            depo.zaman_araligi(),
            Some((zaman("2026-10-24 08:59:58"), zaman("2026-10-24 18:31:07")))
        );
        // Laravel'in biçiminde saat dilimi yazılmaz
        assert_eq!(depo.saat_dilimi(), None);
        assert_eq!(depo.dilim_sayilari().yazilmamis, 59);
        assert_eq!(depo.ham_mesajlar().count(), 45);
        assert_eq!(depo.maskeli_mesajlar().len(), 27);
        assert!(!depo.gecersiz_utf8());
    }

    #[test]
    fn alt_gruplar_mesaj_istisna_ve_seviyeye_gore() {
        let depo = metinden(
            "[2026-10-24 10:00:05] local.WARNING: Kuyruk 1 dolu\n\
             [2026-10-24 10:00:01] local.WARNING: Kuyruk 2 dolu\n\
             [2026-10-24 10:00:09] local.ERROR: Kuyruk 3 dolu\n\
             [2026-10-24 10:00:09] local.WARNING: Kuyruk 4 dolu\n\
             [2026-10-24 10:00:01] local.WARNING: Kuyruk 5 dolu\n\
             [2026-10-24 10:00:09] local.WARNING: Kuyruk 6 dolu",
        );
        // Aynı maskeli mesaj: seviye alt grupları ayırır
        assert_eq!(depo.maskeli_mesajlar(), ["Kuyruk <NUM> dolu"]);
        let alt = depo.alt_gruplar();
        assert_eq!(alt.len(), 2);
        assert_eq!((alt[0].seviye(), alt[0].adet()), (Seviye::Warning, 5));
        assert_eq!((alt[1].seviye(), alt[1].adet()), (Seviye::Error, 1));
        // Örnek ilk kaydın mesajı; ilk ve son, en erken ve en geç zaman
        assert_eq!(alt[0].ornek(), "Kuyruk 1 dolu");
        assert_eq!(alt[0].ilk_kayit(), 0);
        assert_eq!(
            (alt[0].ilk(), alt[0].son()),
            (zaman("2026-10-24 10:00:01"), zaman("2026-10-24 10:00:09"))
        );
        assert_eq!(alt[1].ilk_kayit(), 2);

        // Sütunlar her kaydın zamanını ve alt grubunu tutar
        let kayitlar: Vec<(i64, u32)> = depo.kayitlar().collect();
        let saniye = |metin| DateTime::from_record(metin).epoch_seconds();
        assert_eq!(
            kayitlar,
            [
                (saniye("2026-10-24 10:00:05"), 0),
                (saniye("2026-10-24 10:00:01"), 0),
                (saniye("2026-10-24 10:00:09"), 1),
                (saniye("2026-10-24 10:00:09"), 0),
                (saniye("2026-10-24 10:00:01"), 0),
                (saniye("2026-10-24 10:00:09"), 0),
            ]
        );
        assert_eq!(depo.alt_grup_seviyesi(1), Seviye::Error);
    }

    /// `SepetHesaplayici->toplam()`'da bir hata: verilen anda, verilen satırda
    fn toplamda(zaman: &str, satir: u32) -> String {
        format!(
            r#"[2026-10-24 {zaman}] production.ERROR: Undefined array key "kargo_ucreti" {{"exception":"[object] (ErrorException(code: 0): Undefined array key \"kargo_ucreti\" at /var/www/magaza/app/Services/SepetHesaplayici.php:{satir})
[stacktrace]
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Foundation/Bootstrap/HandleExceptions.php(256): Illuminate\\Foundation\\Bootstrap\\HandleExceptions->handleError()
#1 /var/www/magaza/app/Services/SepetHesaplayici.php({satir}): Illuminate\\Foundation\\Bootstrap\\HandleExceptions->Illuminate\\Foundation\\Bootstrap\\{{closure}}()
#2 /var/www/magaza/app/Http/Controllers/SepetController.php(41): App\\Services\\SepetHesaplayici->toplam()
#3 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/ControllerDispatcher.php(46): App\\Http\\Controllers\\SepetController->goster()
#4 {{main}}
"}}"#
        )
    }

    /// Aynı hata Monolog'un JSON biçiminde, yığın izi kapalı: yalnızca fırlatıldığı yer
    fn json_toplamda(zaman: &str, satir: u32) -> String {
        format!(
            r#"{{"message":"Undefined array key \"kargo_ucreti\"","context":{{"exception":{{"class":"ErrorException","message":"Undefined array key \"kargo_ucreti\"","code":0,"file":"/var/www/magaza/app/Services/SepetHesaplayici.php:{satir}"}}}},"level":400,"level_name":"ERROR","channel":"production","datetime":"2026-10-24T{zaman}","extra":{{}}}}"#
        )
    }

    #[test]
    fn ayni_hatanin_her_satiri_ayri_alt_gruptur() {
        // Dağıtımdan sonra hata 91. satırda. Log sıralı değil: en yeni kayıt ortada.
        let log = [
            toplamda("10:00:00", 88),
            toplamda("12:00:00", 91),
            toplamda("11:00:00", 88),
        ]
        .join("\n");
        let depo = metinden(&log);
        // Parmak izi aynı; her satır ayrı bir alt grup. Özet en yeni kaydınkini gösterir.
        let izler: Vec<Option<String>> = depo
            .parmak_izleri()
            .iter()
            .map(|iz| iz.as_ref().map(ToString::to_string))
            .collect();
        assert_eq!(
            izler,
            [
                Some("app/Services/SepetHesaplayici.php:88, toplam() (ErrorException)".to_string()),
                Some("app/Services/SepetHesaplayici.php:91, toplam() (ErrorException)".to_string()),
            ]
        );
        assert_eq!(depo.parmak_izleri()[0], depo.parmak_izleri()[1]);
        let alt = depo.alt_gruplar();
        assert_eq!((alt[0].adet(), alt[0].son_kayit()), (2, 2));
        assert_eq!((alt[1].adet(), alt[1].son_kayit()), (1, 1));
        // Aynı andaki kayıtlardan en geç olanı logda sonra geleni
        let depo = metinden(&[toplamda("10:00:00", 88), toplamda("10:00:00", 88)].join("\n"));
        assert_eq!(depo.alt_gruplar()[0].son_kayit(), 1);

        // `--konum satir`: iki ayrı hata
        let satirla = DepoAyarlari {
            konum_turu: KonumTuru::Satir,
            ..DepoAyarlari::default()
        };
        let depo = Depo::doldur(satirla, log.as_bytes()).unwrap();
        let izler = depo.parmak_izleri();
        assert_eq!(izler.len(), 2);
        assert_ne!(izler[0], izler[1]);
        assert_eq!(
            izler[1].as_ref().map(ToString::to_string),
            Some("app/Services/SepetHesaplayici.php:91 (ErrorException)".to_string())
        );
    }

    #[test]
    fn cagrisiz_kaydin_fonksiyonu_okuma_bitince_bulunur() {
        // JSON kaydı önce geliyor; fonksiyonu sonraki metin kaydının yığın izinden öğrenilir.
        // Kökü de ondan bulunur: JSON kaydı bir taslaktır.
        let log = [
            json_toplamda("09:00:00+00:00", 88),
            toplamda("10:00:00", 88),
        ]
        .join("\n");
        let depo = metinden(&log);
        let izler = depo.parmak_izleri();
        assert_eq!(izler.len(), 2);
        assert_eq!(izler[0], izler[1]);
        assert_eq!(
            izler[0].as_ref().and_then(ParmakIzi::metot),
            Some(r"App\Services\SepetHesaplayici->toplam")
        );
        // Kökü kendi yollarında olan bir JSON kaydı (vendor'da fırlatılmış, uygulama satırı
        // yığın izinde) da tamamlanır
        let vendorlu = json_toplamda("09:00:00+00:00", 88).replace(
            r#""file":"/var/www/magaza/app/Services/SepetHesaplayici.php:88""#,
            r#""file":"/var/www/magaza/vendor/laravel/framework/src/Illuminate/Support/Arr.php:5","trace":["/var/www/magaza/app/Services/SepetHesaplayici.php:88"]"#,
        );
        let depo = metinden(&[vendorlu, toplamda("10:00:00", 88)].join("\n"));
        let izler = depo.parmak_izleri();
        assert_eq!(izler[0], izler[1]);

        // `--konum satir`: hiçbir konum fonksiyonla belirlenmez
        let satirla = DepoAyarlari {
            konum_turu: KonumTuru::Satir,
            ..DepoAyarlari::default()
        };
        let depo = Depo::doldur(satirla, log.as_bytes()).unwrap();
        assert!(
            depo.parmak_izleri()
                .iter()
                .all(|iz| iz.as_ref().unwrap().metot().is_none())
        );
    }

    #[test]
    fn koku_sonradan_bulunan_kaydin_yigin_izi_de_ogrenilir() {
        // Metin kaydının yollarında vendor yok: kökü, dolayısıyla yığın izindeki satırların
        // köke göre yolları okuma bitince bilinir. JSON kaydının fonksiyonu ondan öğrenilir.
        let vendorsuz = r#"[2026-10-24 10:00:00] production.ERROR: Ödeme alınamadı {"exception":"[object] (RuntimeException(code: 0): Ödeme alınamadı at /var/www/magaza/app/Services/OdemeServisi.php:64)
[stacktrace]
#0 /var/www/magaza/app/Http/Controllers/OdemeController.php(31): App\\Services\\OdemeServisi->tahsilEt()
#1 {main}
"} "#;
        let json = r#"{"message":"Ödeme alınamadı","context":{"exception":{"class":"RuntimeException","message":"Ödeme alınamadı","code":0,"file":"/var/www/magaza/app/Services/OdemeServisi.php:64"}},"level":400,"level_name":"ERROR","channel":"production","datetime":"2026-10-24T11:00:00+00:00","extra":{}}"#;
        // İlk kayıt kökü verir
        let log = [
            toplamda("09:00:00", 88),
            vendorsuz.to_string(),
            json.to_string(),
        ]
        .join("\n");
        let depo = metinden(&log);
        let izler = depo.parmak_izleri();
        assert_eq!(izler.len(), 3);
        assert_eq!(izler[1], izler[2]);
        assert_eq!(
            izler[2].as_ref().map(ToString::to_string),
            Some("app/Services/OdemeServisi.php:64, tahsilEt() (RuntimeException)".to_string())
        );

        // `--konum satir`: taslakların yığın izleri de konumu fonksiyonla belirlemez
        let satirla = DepoAyarlari {
            konum_turu: KonumTuru::Satir,
            ..DepoAyarlari::default()
        };
        let depo = Depo::doldur(satirla, log.as_bytes()).unwrap();
        assert!(
            depo.parmak_izleri()
                .iter()
                .all(|iz| iz.as_ref().unwrap().metot().is_none())
        );
    }

    #[test]
    fn taslaklar_sonradan_bulunan_kokle_cozulur() {
        // Yığın izi olmayan ölümcül hata önce geliyor; kökü veren vendor'lu kayıt sonra
        let olumcul = r#"[2026-10-26 13:44:17] local.ERROR: Trait "App\Traits\X" not found {"exception":"[object] (Symfony\\Component\\ErrorHandler\\Error\\FatalError(code: 0): Trait \"App\\Traits\\X\" not found at /var/www/magaza/app/Http/Controllers/RaporController.php:5)
[stacktrace]
#0 {main}
"} "#;
        let vendorlu = r#"[2026-10-26 13:45:00] local.ERROR: Hata {"exception":"[object] (RuntimeException(code: 0): Hata at /var/www/magaza/vendor/firma/paket/A.php:3)
[stacktrace]
#0 /var/www/magaza/app/Services/B.php(7): A->b()
#1 {main}
"} "#;
        let depo = metinden(&format!("{olumcul}\n{vendorlu}\n{olumcul}"));
        let izler: Vec<Option<String>> = depo
            .parmak_izleri()
            .iter()
            .map(|iz| iz.as_ref().map(|iz| iz.to_string()))
            .collect();
        // Aynı taslak iki kayıtta: tek alt grup
        assert_eq!(
            izler,
            [
                Some("app/Http/Controllers/RaporController.php:5 (FatalError)".to_string()),
                Some("app/Services/B.php:7 (RuntimeException)".to_string()),
            ]
        );
        assert_eq!(depo.alt_gruplar()[0].adet(), 2);
        assert_eq!(depo.taslaklar.len(), 1);
        assert_eq!(depo.izler.len(), 1);
    }

    #[test]
    fn filtreye_uymayan_kayit_depoya_girmez() {
        use crate::datetime::TimePoint;
        use crate::filtre::Filtre;
        let metin = "[2026-10-24 10:00:00] local.INFO: Başladı\n\
                     [2026-10-24 10:00:01] local.ERROR: Kuyruk 1 dolu\n\
                     [2026-10-24 11:00:00] local.ERROR: Kuyruk 2 dolu\n\
                     [2026-10-24 10:30:00] local.WARNING: Disk doluyor";
        let filtre = Filtre {
            seviye: Some(Seviye::Warning),
            bitis: TimePoint::parse("2026-10-24 11:00"),
            ..Filtre::default()
        }
        .coz(None)
        .unwrap();
        let ayarlar = DepoAyarlari {
            filtre: Some(filtre),
            ..DepoAyarlari::default()
        };
        let depo = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
        // Dosyada 4 kayıt; filtreye uyan 2
        assert_eq!(depo.sayilar().kayit, 4);
        assert_eq!(depo.kayit_sayisi(), 2);
        assert_eq!(
            depo.seviye_sayilari(),
            [(Seviye::Error, 1), (Seviye::Warning, 1)]
        );
        assert_eq!(
            depo.zaman_araligi(),
            Some((zaman("2026-10-24 10:00:01"), zaman("2026-10-24 10:30:00")))
        );
        assert_eq!(
            depo.maskeli_mesajlar(),
            ["Kuyruk <NUM> dolu", "Disk doluyor"]
        );
        // Sıra numaraları ve dizin yalnızca depodaki kayıtlar arasında
        let ilkler: Vec<usize> = depo.alt_gruplar().iter().map(AltGrup::ilk_kayit).collect();
        assert_eq!(ilkler, [0, 1]);
        assert_eq!(
            depo.dizin().kayitlar(),
            [(0, metin.find("[2026-10-24 10:00:01]").unwrap() as u64)]
        );
        assert!(depo.filtre().is_some());
    }

    #[test]
    fn seyrek_dizin_her_araliktaki_kaydin_konumu() {
        let satir = "[2026-10-24 10:00:00] local.INFO: x\n";
        let metin = format!("yetim\n{}", satir.repeat(2 * DIZIN_ARALIGI + 1));
        let depo = metinden(&metin);
        let konum = |sira: usize| (sira, (6 + sira * satir.len()) as u64);
        assert_eq!(
            depo.dizin().kayitlar(),
            [konum(0), konum(DIZIN_ARALIGI), konum(2 * DIZIN_ARALIGI)]
        );
    }

    #[test]
    fn bozuk_json_kaydindan_baslayan_blok_yeniden_okunur() {
        // Filtre ilk kaydı dışarıda bırakır: dizinin ilk kaydı bozuk satırdır. Her blok da bozuk
        // bir satırla başlar
        let bozuk =
            |sira: usize| format!(r#"{{"message":"Yarım {sira}","context":{{}},"level":400,"le"#);
        let mut metin = String::from(
            r#"{"message":"Tam","context":{},"level_name":"INFO","datetime":"2026-10-24T09:00:00+00:00"}"#,
        );
        for sira in 0..=DIZIN_ARALIGI {
            metin.push('\n');
            metin.push_str(&bozuk(sira));
        }
        let filtre = Filtre {
            seviye: Some(Seviye::Error),
            ..Filtre::default()
        }
        .coz(None)
        .unwrap();
        let mut depo = Depo::new(DepoAyarlari {
            filtre: Some(filtre),
            ..DepoAyarlari::default()
        });
        let sonuc = okuyucu::oku(metin.as_bytes(), &SatirBicimi::default(), &mut depo).unwrap();
        depo.okuma_bitti(sonuc);
        assert_eq!(depo.kayit_sayisi(), DIZIN_ARALIGI + 1);
        let mut kaynak = okuyucu::YenidenOkuyucu::new(
            std::io::Cursor::new(metin.as_bytes()),
            depo.dizin().clone(),
            depo.filtre().copied(),
            depo.saat_dilimi(),
        );
        let maskeli = crate::mask::mask(&bozuk(0)).into_owned();
        let istekler = [0, 1, DIZIN_ARALIGI].map(|sira| OrnekIstegi {
            sira,
            maskeli: &maskeli,
            seviye: Seviye::Error,
        });
        let bulunan = kaynak.mesajlar(&istekler).unwrap();
        assert!(!kaynak.degisti());
        for sira in [0, 1, DIZIN_ARALIGI] {
            assert_eq!(bulunan[&sira], bozuk(sira));
        }
    }

    /// Yarım kalan yazmalar, eksik satır sonları ve NUL'larla rastgele bozulan bir JSON logu:
    /// tam yazılan her kayıt ve her yarım yazma sırasıyla, değişmeden bulunur; yeniden okuma aynı
    /// kayıtları görür.
    #[test]
    fn rastgele_bozulan_json_logunda_tam_kayit_kaybolmaz() {
        let baglamlar = [
            r#"{}"#,
            r#"{"ip":"203.0.113.24","dizi":[1,{"a":null}]}"#,
            // Metin ve nesne olarak bir Monolog kaydı
            r#"{"govde":"{\"message\":\"ic\",\"level_name\":\"DEBUG\",\"datetime\":\"2020-01-01T00:00:00+00:00\"}"}"#,
            r#"{"kayit":{"message":"ic","level_name":"DEBUG","datetime":"2020-01-01T00:00:00+00:00"},"son":1}"#,
            r#"{"exception":{"class":"E","message":"m","code":0,"file":"/var/www/app/A.php:3"}}"#,
        ];
        for tohum in 1..=40_u64 {
            let mut durum = tohum.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut rastgele = |sinir: usize| {
                durum ^= durum << 13;
                durum ^= durum >> 7;
                durum ^= durum << 17;
                usize::try_from(durum % sinir as u64).unwrap()
            };
            let (mut metin, mut tamlar) = (String::new(), Vec::new());
            // Beklenen yarım kayıtlar ve satır sonu gelmemiş olanı
            let mut yarimlar: Vec<String> = Vec::new();
            let mut acik = String::new();
            let mut kapat = |acik: &mut String| {
                let yarim = acik.trim_end_matches('\0');
                // `{` ve `{"` başka bir şeyin de başı olabilir
                if yarim.len() > 2 {
                    yarimlar.push(yarim.to_owned());
                }
                acik.clear();
            };
            let adet = if tohum == 1 { 3 * DIZIN_ARALIGI } else { 120 };
            for no in 0..adet {
                let seviye = Seviye::HEPSI[rastgele(8)];
                let mesaj = format!("Kayıt {no} 🚀");
                let kayit = format!(
                    r#"{{"message":"{mesaj}","context":{},"level":400,"level_name":"{}","channel":"l","datetime":"2026-10-24T09:00:00.5+00:00","extra":{{}}}}"#,
                    baglamlar[rastgele(baglamlar.len())],
                    seviye.ad(),
                );
                if no > 0 && rastgele(4) == 0 {
                    let mut kesik = 1 + rastgele(kayit.len() - 1);
                    while !kayit.is_char_boundary(kesik) {
                        kesik -= 1;
                    }
                    let kesik = &kayit[..kesik];
                    metin.push_str(kesik);
                    // Bir değerin beklendiği yerde kesilene yapışan, onun değeri sayılır; başı
                    // tanınmayacak kadar kısa olan da öncekinin devamı
                    if !kesik.starts_with(r#"{"message""#)
                        || acik.trim_end_matches('\0').ends_with([':', '[', ','])
                    {
                        acik.push_str(kesik);
                    } else {
                        kapat(&mut acik);
                        acik.push_str(kesik);
                    }
                } else {
                    kapat(&mut acik);
                    metin.push_str(&kayit);
                    tamlar.push((mesaj, seviye));
                }
                let ara = ["", "\0\0\0", "\0\n", "\n", "\n", "\n"][rastgele(6)];
                metin.push_str(ara);
                if ara.ends_with('\n') {
                    kapat(&mut acik);
                } else if !acik.is_empty() {
                    acik.push_str(ara);
                }
            }
            kapat(&mut acik);
            let (kayitlar, _) = crate::kayit::deneme::topla(&metin);
            let bulunan: Vec<(String, Seviye)> = kayitlar
                .iter()
                .filter(|kayit| !kayit.mesaj.starts_with('{'))
                .map(|kayit| (kayit.mesaj.clone(), kayit.seviye))
                .collect();
            // Listeler uzun: yalnızca ilk fark yazılır
            let fark =
                (0..tamlar.len().max(bulunan.len())).find(|&no| bulunan.get(no) != tamlar.get(no));
            if let Some(no) = fark {
                let satir = metin
                    .lines()
                    .find(|satir| satir.contains(&format!("\"{}\"", tamlar[no].0)));
                panic!(
                    "tohum {tohum}: {:?} beklendi, {:?} bulundu: {satir:?}",
                    tamlar.get(no),
                    bulunan.get(no)
                );
            }
            let bozuklar: Vec<&str> = kayitlar
                .iter()
                .map(|kayit| &*kayit.mesaj)
                .filter(|mesaj| mesaj.starts_with('{'))
                .collect();
            assert_eq!(bozuklar.len(), yarimlar.len(), "tohum {tohum}");
            for (bozuk, yarim) in bozuklar.iter().zip(&yarimlar) {
                assert_eq!(*bozuk, yarim.trim(), "tohum {tohum}");
            }

            let depo = metinden(&metin);
            assert_eq!(depo.kayit_sayisi(), kayitlar.len());
            let maskeliler: Vec<String> = kayitlar
                .iter()
                .map(|kayit| crate::mask::mask(&kayit.mesaj).into_owned())
                .collect();
            let istekler: Vec<OrnekIstegi<'_>> = kayitlar
                .iter()
                .zip(&maskeliler)
                .enumerate()
                .map(|(sira, (kayit, maskeli))| OrnekIstegi {
                    sira,
                    maskeli,
                    seviye: kayit.seviye,
                })
                .collect();
            let mut kaynak = okuyucu::YenidenOkuyucu::new(
                std::io::Cursor::new(metin.as_bytes()),
                depo.dizin().clone(),
                None,
                None,
            );
            let yeniden = kaynak.mesajlar(&istekler).unwrap();
            assert!(!kaynak.degisti(), "tohum {tohum}");
            for (sira, kayit) in kayitlar.iter().enumerate() {
                assert_eq!(yeniden[&sira], kayit.mesaj, "tohum {tohum}");
            }
        }
    }

    #[test]
    fn yeni_girdinin_ilk_kaydi_dizine_yazilir() {
        // Canlı izlemede döndürülen dosya: konumlar yeni dosyada sıfırdan sayılır. Yeni dosyanın
        // ilk kaydı dizinde olmasa onun bloğundaki kayıtlar eski dosyanın konumlarıyla aranırdı.
        let eski = "[2026-10-24 10:00:00] local.ERROR: Eski 1\n\
                    [2026-10-24 10:00:01] local.ERROR: Eski 2\n\
                    [2026-10-24 10:00:02] local.ERROR: Eski 3\n";
        let yeni = "[2026-10-24 10:00:03] local.INFO: Yeni 1\n\
                    [2026-10-24 10:00:04] local.ERROR: Yeni 2\n\
                    [2026-10-24 10:00:05] local.ERROR: Yeni 3\n";
        let ayarlar = DepoAyarlari {
            filtre: Some(
                Filtre {
                    seviye: Some(Seviye::Error),
                    ..Filtre::default()
                }
                .coz(None)
                .unwrap(),
            ),
            ..DepoAyarlari::default()
        };
        let mut depo = Depo::new(ayarlar);
        let bicim = SatirBicimi::default();
        okuyucu::oku(eski.as_bytes(), &bicim, &mut depo).unwrap();
        depo.yeni_girdi();
        let sonuc = okuyucu::oku(yeni.as_bytes(), &bicim, &mut depo).unwrap();
        depo.okuma_bitti(sonuc);
        // Yeni girdinin filtreye uyan ilk kaydı: 3. sırada, yeni dosyanın ikinci satırı
        let ikinci_satir = yeni.find("[2026-10-24 10:00:04]").unwrap() as u64;
        assert_eq!(depo.dizin().kayitlar(), [(0, 0), (3, ikinci_satir)]);
        let mut kaynak = okuyucu::YenidenOkuyucu::new(
            std::io::Cursor::new(yeni.as_bytes()),
            depo.dizin().clone(),
            depo.filtre().copied(),
            None,
        );
        let istek = |sira: usize| OrnekIstegi {
            sira,
            maskeli: &depo.maskeliler[depo.alt_gruplar
                [depo.columns.iter().nth(sira).unwrap().subgroup as usize]
                .maskeli()],
            seviye: Seviye::Error,
        };
        let bulunan = kaynak.mesajlar(&[istek(3), istek(4)]).unwrap();
        assert_eq!(bulunan[&3], "Yeni 2");
        assert_eq!(bulunan[&4], "Yeni 3");
        assert!(!kaynak.degisti());
        // Eski girdinin kaydı yeni girdide aranırsa bulunamaz; aynı istekteki yeni kayıtlar
        // yine kendi bloklarından bulunur
        let bulunan = kaynak.mesajlar(&[istek(1), istek(3), istek(4)]).unwrap();
        assert_eq!(bulunan.len(), 2);
        assert_eq!(bulunan[&3], "Yeni 2");
        assert!(kaynak.degisti());
    }

    /// Aralık zaman sınırlarına uyan her kaydındır; seviye filtresinin elediği bir kaydın depoda
    /// numarası yoktur. Aynı andaki kayıtların ilki ve sonuncusu sayılır.
    #[test]
    fn aralik_seviye_filtresinden_etkilenmez() {
        let metin = "[2026-10-24 09:00:00] production.ERROR: Pencereden önce\n\
                     [2026-10-24 10:00:00] production.INFO: Bir\n\
                     [2026-10-24 10:00:00] production.ERROR: İki\n\
                     [2026-10-24 11:00:00] production.ERROR: Üç\n\
                     [2026-10-24 12:00:00] production.INFO: Dört\n\
                     [2026-10-24 12:00:00] production.ERROR: Beş\n";
        let filtre = |seviye| {
            let filtre = Filtre {
                seviye,
                baslangic: Some(crate::datetime::TimePoint::parse("10:00").unwrap()),
                ..Filtre::default()
            };
            filtre.coz(Some(zaman("2026-10-24 12:00:00"))).unwrap()
        };
        let beklenen = |ilk_sira, son_sira| Aralik {
            ilk: zaman("2026-10-24 10:00:00"),
            son: zaman("2026-10-24 12:00:00"),
            ilk_sira,
            son_sira,
        };
        let tam = metinden(metin);
        for (seviye, sonuc) in [
            (None, beklenen(Some(0), Some(4))),
            (Some(Seviye::Error), beklenen(None, Some(2))),
            (Some(Seviye::Critical), beklenen(None, None)),
        ] {
            let filtre = filtre(seviye);
            let ayarlar = DepoAyarlari {
                filtre: Some(filtre),
                ..DepoAyarlari::default()
            };
            let depo = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
            assert_eq!(depo.aralik(), Some(sonuc), "{seviye:?}");
            // Bütün kayıtları tutan bir depodan alınan pencerede de öyle
            assert_eq!(tam.pencere(filtre).0.aralik(), Some(sonuc), "{seviye:?}");
        }
        assert_eq!(metinden("").aralik(), None);
    }

    #[test]
    fn pencere_yalnizca_filtreye_uyan_kayitlari_toplar() {
        let depo = metinden(
            "[2026-10-24 10:00:00] production.ERROR: Ödeme alınamadı: 1\n\
             [2026-10-24 10:20:00] production.WARNING: Yavaş sorgu (120 ms)\n\
             [2026-10-24 10:40:00] production.ERROR: Ödeme alınamadı: 2\n\
             [2026-10-24 11:00:00] production.INFO: Kullanıcı 7 giriş yaptı\n\
             [2026-10-24 11:30:00] production.ERROR: Ödeme alınamadı: 3\n",
        );
        let filtre = Filtre {
            seviye: Some(Seviye::Warning),
            son: Some(3_600),
            ..Filtre::default()
        }
        .coz(depo.en_yeni())
        .unwrap();
        let (pencere, tam_sira) = depo.pencere(filtre);
        // 10:30'dan sonraki WARNING ve üstü: 10:40 ve 11:30'daki hatalar
        assert_eq!(tam_sira, vec![2, 4]);
        assert_eq!(pencere.kayit_sayisi(), 2);
        assert_eq!(pencere.filtre(), Some(&filtre));
        assert_eq!(
            pencere.zaman_araligi(),
            Some((zaman("2026-10-24 10:40:00"), zaman("2026-10-24 11:30:00")))
        );
        assert_eq!(pencere.seviye_sayilari(), vec![(Seviye::Error, 2)]);
        let kayitlar: Vec<(i64, u32)> = pencere.kayitlar().collect();
        assert_eq!(
            kayitlar,
            vec![
                (zaman("2026-10-24 10:40:00").epoch_seconds(), 0),
                (zaman("2026-10-24 11:30:00").epoch_seconds(), 0)
            ]
        );
        // Alt grup pencerenin kayıtlarıyla: 2 kayıt, ilk kaydı pencerenin 0. kaydı
        let alt = &pencere.alt_gruplar()[0];
        assert_eq!(alt.adet(), 2);
        assert_eq!(alt.ilk_kayit(), 0);
        assert_eq!(alt.son_kayit(), 1);
        assert_eq!(alt.ilk(), zaman("2026-10-24 10:40:00"));
        assert_eq!(alt.son(), zaman("2026-10-24 11:30:00"));
        // Örnek depodaki alt grubun ilk kaydınındır (pencere dışında): kesin değil, yeniden
        // okunacak
        assert_eq!(alt.ornek(), "Ödeme alınamadı: 1");
        assert!(!alt.ornek_kesin());
        // Kalıplar, maskeli mesajlar ve kökler paylaşılır; dizin yok
        assert_eq!(pencere.kumeler().len(), depo.kumeler().len());
        assert_eq!(pencere.maskeli_mesaj_sayisi(), depo.maskeli_mesaj_sayisi());
        assert!(pencere.dizin().kayitlar().is_empty());
        assert_eq!(pencere.sayilar(), depo.sayilar());
        // Deponun kendisi değişmedi
        assert_eq!(depo.kayit_sayisi(), 5);
        assert_eq!(depo.alt_gruplar()[0].adet(), 3);
        // İlk kaydıyla pencereye giren alt grubun örneği kesindir
        let hepsi = Filtre::default().coz(None).unwrap();
        let (pencere, tam_sira) = depo.pencere(hepsi);
        assert_eq!(tam_sira, vec![0, 1, 2, 3, 4]);
        assert!(pencere.alt_gruplar().iter().all(AltGrup::ornek_kesin));
    }

    /// Kümeleri kayıtların sırasına bağlı loglar: kelimelerin bir kısmı birkaç, bir kısmı yüzlerce değer
    /// alır. İkinci turda alt gruplar bölünür ve birleşir.
    fn siraya_bagli_loglar(adet: usize) -> Vec<String> {
        let mut tohum: u64 = 0x1234_5678_9ABC_DEF1;
        let mut sayi = |ust: usize| {
            tohum ^= tohum >> 12;
            tohum ^= tohum << 25;
            tohum ^= tohum >> 27;
            (tohum.wrapping_mul(0x2545_F491_4F6C_DD1D) % ust as u64) as usize
        };
        let ad = |sira: usize| -> String {
            [sira / 676, sira / 26, sira]
                .iter()
                .map(|basamak| char::from(b'a' + (basamak % 26) as u8))
                .collect()
        };
        let kucuk = ["sepet", "ödeme", "kargo", "web"];
        let mut loglar = Vec::new();
        for _ in 0..adet {
            let uzunluk = 4 + sayi(3);
            let buyuk_konum: Vec<usize> = (1..uzunluk).filter(|_| sayi(2) == 0).collect();
            let ad_sayisi = 100 + sayi(300);
            let mut metin = String::new();
            for _ in 0..300 + sayi(1500) {
                let mut parcalar = vec!["X".to_string()];
                for konum in 1..uzunluk {
                    if buyuk_konum.contains(&konum) && sayi(3) != 0 {
                        parcalar.push(ad(sayi(ad_sayisi)));
                    } else {
                        parcalar.push(kucuk[sayi(kucuk.len())].to_string());
                    }
                }
                let saniye = sayi(86_400);
                metin.push_str(&format!(
                    "[2026-10-24 {:02}:{:02}:{:02}] production.{}: {}\n",
                    saniye / 3600,
                    saniye / 60 % 60,
                    saniye % 60,
                    ["INFO", "WARNING"][sayi(2)],
                    parcalar.join(" ")
                ));
            }
            loglar.push(metin);
        }
        loglar
    }

    #[test]
    fn ikinci_turdan_sonra_alt_gruplarin_anahtarlari_tekildir() {
        // Drain sıraya bağlıdır: aynı maskeli mesaj ilk turda iki kümeye düşebilir (arada
        // kalıplar değişti). İkinci turda ikisi aynı kümeye düşerse iki alt grubun anahtarı
        // aynı olur; alt gruplar o zaman birleştirilmelidir.
        let mut birlesen = 0;
        for (deneme, metin) in siraya_bagli_loglar(10).iter().enumerate() {
            let mut depo = Depo::new(DepoAyarlari::default());
            let sonuc = okuyucu::oku(metin.as_bytes(), &SatirBicimi::default(), &mut depo).unwrap();
            let ilk_tur = depo.alt_gruplar.len();
            depo.ara_durum(sonuc);
            let anahtarlar: HashSet<AltGrupAnahtari> =
                depo.alt_gruplar.iter().map(|alt| alt.anahtar).collect();
            assert_eq!(anahtarlar.len(), depo.alt_gruplar.len(), "deneme {deneme}");
            // Okuma durumu da tutarlı: her anahtar kendi alt grubunu gösterir
            for (no, alt) in depo.alt_gruplar.iter().enumerate() {
                assert_eq!(depo.alt_grup_sirasi.get(&alt.anahtar), Some(&numara(no)));
            }
            let toplam: usize = depo.alt_gruplar.iter().map(AltGrup::adet).sum();
            assert_eq!(toplam, depo.kayit_sayisi(), "deneme {deneme}");
            birlesen += usize::from(depo.alt_gruplar.len() < ilk_tur);
        }
        // Senaryo gerçekten sınandı
        assert!(birlesen > 0);
    }

    #[test]
    fn ara_durumdan_sonra_kayit_alinmaya_devam_edilir() {
        // Değişken konum bulunan bir log: ara durumda ikinci tur yapılır, sonra gelen kayıtlar
        // öğrenilen konumla kümelenir ve alt gruplar yeni küme numaralarıyla bulunur
        let mut depo = Depo::new(DepoAyarlari::default());
        let bicim = SatirBicimi::default();
        // 101 farklı, rakamsız ad: "aaa", "aab", ...
        let ad = |sira: usize| -> String {
            [sira / 676, sira / 26, sira]
                .iter()
                .map(|basamak| char::from(b'a' + (basamak % 26) as u8))
                .collect()
        };
        let mut metin = String::new();
        for sira in 0..101 {
            metin.push_str(&format!(
                "[2026-10-24 10:00:00] production.WARNING: Bilinmeyen kullanıcı: {}\n",
                ad(sira)
            ));
        }
        let sonuc = okuyucu::oku(metin.as_bytes(), &bicim, &mut depo).unwrap();
        assert!(depo.kumeleyici.needs_second_pass());
        depo.ara_durum(sonuc);
        assert!(!depo.alt_grup_sirasi.is_empty(), "okuma durumu korunur");
        let kume_sayisi = depo.kumeler().len();
        assert_eq!(kume_sayisi, 1, "ikinci turda adlar tek kalıpta birleşir");
        // Anahtar sözlüğü yeni küme numaralarıyla
        for (no, alt) in depo.alt_gruplar().iter().enumerate() {
            assert_eq!(depo.alt_grup_sirasi.get(&alt.anahtar), Some(&numara(no)));
        }
        let devam = "[2026-10-24 10:00:01] production.WARNING: Bilinmeyen kullanıcı: aac\n\
                     [2026-10-24 10:00:02] production.WARNING: Bilinmeyen kullanıcı: yeni\n";
        let sonuc = okuyucu::oku(devam.as_bytes(), &bicim, &mut depo).unwrap();
        depo.okuma_bitti(sonuc);
        assert_eq!(depo.kayit_sayisi(), 103);
        assert_eq!(depo.kumeler().len(), 1);
        // Tekrar eden mesaj eski alt grubuna katıldı, yenisi yeni bir alt grup açtı
        assert_eq!(depo.alt_gruplar().len(), 102);
        assert_eq!(depo.alt_gruplar()[2].adet(), 2);
    }

    /// Belleği zorlayan rastgele bir log: tekrar eden mesajlar, hep değişen kelimeler, her uzunlukta
    /// mesajlar, istisnalar (köklü ve köksüz). Ortasında yeni bir hata başlar.
    fn zorlu_log(tohum: u64, kayit_sayisi: usize) -> String {
        let mut durum = tohum;
        let mut sayi = |ust: usize| {
            durum ^= durum >> 12;
            durum ^= durum << 25;
            durum ^= durum >> 27;
            (durum.wrapping_mul(0x2545_F491_4F6C_DD1D) % ust as u64) as usize
        };
        let ad = |sira: usize| -> String {
            [sira / 17_576, sira / 676, sira / 26, sira]
                .iter()
                .map(|basamak| char::from(b'a' + (basamak % 26) as u8))
                .collect()
        };
        let mut metin = String::new();
        for sira in 0..kayit_sayisi {
            let kelime = ad(sayi(400_000));
            let mesaj = match sayi(9) {
                0 => "Kuyruk çalışıyor".to_owned(),
                1 | 2 => format!("Bilinmeyen kullanıcı: {kelime}"),
                3 => format!("Sepet '{kelime}', boş: user={}", ad(sayi(400_000))),
                4 => format!("{kelime} {} {}", ad(sayi(90)), ad(sayi(90))),
                5 => format!(
                    "{} bitti",
                    format!("{kelime} ").repeat(1 + sayi(30)).trim_end()
                ),
                6 => format!("Ödeme alınamadı {}", ad(sayi(20))),
                7 => format!(
                    "Hata {{\"exception\":\"[object] (App\\\\{kelime}(code: 0): x at /srv/app/A.php:{})\"}}",
                    sayi(9)
                ),
                _ => format!(
                    "Hata {{\"exception\":\"[object] (App\\\\B(code: 0): x at /srv/app/{kelime}.php:3)\n\
                     [stacktrace]\n#0 /srv/vendor/laravel/x.php(5): App\\\\{kelime}->y()\n#1 {{main}}\n\"}}"
                ),
            };
            let seviye = ["INFO", "WARNING", "ERROR"][sayi(3)];
            let saniye = sayi(86_400);
            metin.push_str(&format!(
                "[2026-10-24 {:02}:{:02}:{:02}] production.{seviye}: {mesaj}\n",
                saniye / 3600,
                saniye / 60 % 60,
                saniye % 60,
            ));
            if sira == kayit_sayisi / 2 {
                metin.push_str(
                    "[2026-10-24 12:00:00] production.CRITICAL: Disk doldu, yazma durdu\n",
                );
            }
        }
        metin
    }

    fn sinirli(metin: &str, sinir: usize, guvenli: bool) -> Depo {
        let ayarlar = DepoAyarlari {
            bellek_siniri: Some(sinir),
            guvenli,
            ..DepoAyarlari::default()
        };
        Depo::doldur(ayarlar, metin.as_bytes()).unwrap()
    }

    /// Kalıbın mesajı kapsadığı: aynı sayıda kelime, joker olmayanlar aynı, jokerlerin iki
    /// yanında gösterilen metin mesajda da var.
    fn kapsar(kume: &Cluster, mesaj: &str) -> bool {
        let (kalip, _) = kume.shown_with_wildcards();
        let kalip: Vec<&str> = kalip.split_whitespace().collect();
        let mesaj: Vec<&str> = mesaj.split_whitespace().collect();
        let mut jokerler = kume.wildcards().peekable();
        kalip.len() == mesaj.len()
            && kalip
                .iter()
                .zip(&mesaj)
                .enumerate()
                .all(|(sira, (kalip, kelime))| {
                    match jokerler.next_if(|joker| joker.index == sira) {
                        None => kalip == kelime,
                        Some(_) => {
                            let (bas, son) = kalip.split_once("<*>").expect("joker");
                            kelime.len() >= bas.len() + son.len()
                                && kelime.starts_with(bas)
                                && kelime.ends_with(son)
                        }
                    }
                })
    }

    /// Hiçbiri birbirine benzemeyen mesajlardan bir sel, içinde ikişer kez görülen nadir hatalar.
    /// Mesajlar `boy` kelimedir; nadirler `nadir` ile başlar.
    fn nadir_hatali_sel(
        sel: usize,
        seviye: &str,
        nadir: usize,
        nadir_seviye: &str,
        boy: usize,
    ) -> String {
        let kelime = |sayi: usize| {
            // 26⁵ ile ortak böleni olmayan bir çarpan: farklı sayılar farklı kelimeler
            let mut kalan = (sayi * 7_654_321 + 11) % 26usize.pow(5);
            let mut kelime = String::new();
            for _ in 0..5 {
                kelime.push(char::from(b'a' + (kalan % 26) as u8));
                kalan /= 26;
            }
            kelime
        };
        let mut metin = String::new();
        let mut sayac = 0;
        let mut satir = |seviye: &str, bas: &str, ilk: usize| {
            metin += &format!(
                "[2026-10-24 10:{:02}:00] local.{seviye}: {bas}",
                sayac / 60 % 60
            );
            sayac += 1;
            for i in 0..boy {
                metin += &format!(" {}", kelime(ilk + i));
            }
            metin.push('\n');
        };
        for i in 0..sel {
            satir(seviye, &kelime(i), 1_000_000 + i * boy);
            if i % (sel / nadir) == sel / nadir / 2 {
                let no = i / (sel / nadir);
                let bas = format!("nadir{}", kelime(no));
                satir(nadir_seviye, &bas, 5_000_000 + no * boy);
                satir(nadir_seviye, &bas, 5_000_000 + no * boy);
            }
        }
        metin
    }

    /// Kaç nadir hata, bütün kayıtlarıyla kendi satırında?
    fn korunan_nadirler(depo: &Depo) -> usize {
        // İstisnasız kayıtlarda her küme bir satırdır
        (depo.kumeler().iter())
            .filter(|kume| kume.shown().starts_with("nadir") && kume.count == 2)
            .count()
    }

    #[test]
    fn dolu_yaprakta_nadir_hatalar_kendi_satirinda_kalir() {
        // Sel yaprağı doldurur (1000 küme); nadir hataların çoğu ondan sonra gelir
        for (sel, nadir_seviye) in [
            ("INFO", "CRITICAL"),
            ("INFO", "ERROR"),
            ("ERROR", "CRITICAL"),
            ("INFO", "WARNING"),
        ] {
            let metin = nadir_hatali_sel(3_000, sel, 200, nadir_seviye, 6);
            let depo = metinden(&metin);
            assert_eq!(depo.kayit_sayisi(), 3_400);
            assert_eq!(korunan_nadirler(&depo), 200, "{sel} içinde {nadir_seviye}");
        }
        // Aynı seviyedeki bir selden ayırt edilemezler: yalnızca yaprak dolmadan gelenler kalır
        let metin = nadir_hatali_sel(3_000, "CRITICAL", 200, "CRITICAL", 6);
        assert!(korunan_nadirler(&metinden(&metin)) < 100);
    }

    #[test]
    fn yedek_bellek_daha_onemli_seviyelere_kalir() {
        // Sel hem sınırı hem kendi payını bitirir; nadir hatalar ondan sonra da sığar. Bir hata
        // yaklaşık 2 KB'tır: 15'i, ERROR selinden CRITICAL'a kalan 44 KB'a (yedeğin dörtte biri) sığar
        for (sel, nadir_seviye) in [
            ("INFO", "CRITICAL"),
            ("ERROR", "CRITICAL"),
            ("INFO", "ERROR"),
        ] {
            let metin = nadir_hatali_sel(900, sel, 15, nadir_seviye, 40);
            let depo = sinirli(&metin, 1_400_000, false);
            let eksik = depo.eksikler().expect("sınıra ulaşıldı");
            assert!(eksik.diger > 100, "{eksik:?}");
            assert_eq!(korunan_nadirler(&depo), 15, "{sel} içinde {nadir_seviye}");
            // <OTHER> satırında yalnızca selin kayıtları var
            for alt in depo.alt_gruplar() {
                if &*depo.maskeliler[alt.anahtar.maskeli as usize] == DIGER {
                    assert_eq!(alt.anahtar.seviye.ad(), sel);
                }
            }
        }
    }

    #[test]
    fn diger_satirinin_icindeki_turler_izlenir() {
        // Sel belleği doldurur; sonra birbirine benzeyen iki hata türü başlar, ikisi de sığmaz
        let mut metin = nadir_hatali_sel(900, "ERROR", 1, "ERROR", 40);
        for (no, kelime) in ["yaz", "kis", "bahar", "guz"].iter().enumerate() {
            metin += &format!(
                "[2026-10-24 11:00:0{no}] local.ERROR: Kupon {kelime} geçersiz {{\"exception\":\"[object] \
                 (App\\\\KuponHatasi(code: 0): x at /srv/app/{kelime}.php:3)\"}}\n\
                 [2026-10-24 11:00:1{no}] local.ERROR: Zxq {kelime} password=gizli{no} yok\n"
            );
        }
        for guvenli in [false, true] {
            // Güvenli raporda selin bütün mesajları aynıdır: sınıra ancak yer yoksa ulaşılır
            let depo = sinirli(&metin, if guvenli { 0 } else { 1_000_000 }, guvenli);
            let eksik = depo.eksikler().expect("sınıra ulaşıldı");
            let turler = depo.taniklar().sec();
            assert!(turler.iter().map(|tur| tur.adet).sum::<usize>() <= eksik.diger);
            let yazilan: Vec<_> = (turler.iter())
                .map(|tur| (&*tur.kalip, tur.sinif.as_deref(), tur.adet))
                .collect();
            if guvenli {
                // Yalnızca listedeki kelimeler; sınıf adı da yazılmaz
                assert!(turler.iter().all(|tur| tur.sinif.is_none()));
                for ozel in ["Kupon", "Zxq", "gizli", "bahar"] {
                    assert!(
                        !yazilan.iter().any(|(kalip, ..)| kalip.contains(ozel)),
                        "{yazilan:?}"
                    );
                }
            } else {
                assert_eq!(turler.len(), crate::tanik::GOSTERILEN);
                assert!(
                    yazilan.contains(&("Kupon <*> geçersiz", Some("App\\KuponHatasi"), 4)),
                    "{yazilan:?}"
                );
                assert!(
                    yazilan.contains(&("Zxq <*> password=<SECRET> yok", None, 4)),
                    "{yazilan:?}"
                );
            }
        }
        // Sınıra ulaşılmadıysa hiçbir şey izlenmez
        assert!(metinden(&metin).taniklar().sec().is_empty());
    }

    #[test]
    fn istisna_satirlarinin_deger_listeleri_butceye_girer() {
        // Her kayıt başka bir istisnadır ve kendi satırını açar; satırların kalıbı ortaktır. Her
        // satır, kalıptaki yedi jokerin her biri için bir değer listesi tutar
        let kelime = |sayi: usize| -> String {
            (0..5)
                .map(|i| char::from(b'a' + (sayi / 26usize.pow(i) % 26) as u8))
                .collect()
        };
        let mut metin = String::new();
        for i in 0..3_000 {
            metin += "[2026-10-24 10:00:00] local.INFO: olay";
            for j in 0..7 {
                metin += &format!(" {}", kelime(i * 7 + j));
            }
            metin += &format!(
                " {{\"exception\":\"[object] (App\\\\Hata{}(code: 0): x at /var/www/app/A.php:12)\n\
                 [stacktrace]\n#0 {{main}}\n\"}} \n",
                kelime(i)
            );
        }
        let sinir = 4_000_000;
        let depo = sinirli(&metin, sinir, false);
        assert!(depo.eksikler().is_some_and(|eksik| eksik.diger > 0));
        let jokerler: Vec<usize> = (depo.kumeler().iter())
            .map(|kume| kume.wildcards().count())
            .collect();
        assert_eq!(jokerler[0], 7);
        let listeler: usize = (depo.alt_gruplar().iter())
            .map(|alt| jokerler[alt.anahtar.kume as usize])
            .sum();
        // Listeler dışında bir satır en az 1000 bayttır
        let boy = depo.alt_gruplar().len() * 1_000 + listeler * 300;
        assert!(boy < sinir + sinir / 8, "{boy} bayt");
    }

    #[test]
    fn sinirli_bellekte_sayilar_tam_kalir_kaliplar_kayitlarini_kapsar() {
        #[derive(Default)]
        struct Mesajlar(Vec<String>);
        impl KayitAlici for Mesajlar {
            fn kayit(&mut self, kayit: &Kayit<'_>, _: KayitBilgisi) {
                self.0.push(kayit.mesaj().to_owned());
            }
        }
        let (mut degersiz, mut diger, mut ikinci_turlu) = (0, 0, 0);
        for deneme in 0..12u64 {
            let metin = zorlu_log(0x9E37_79B9 + deneme * 7919, 1500);
            let guvenli = deneme % 4 == 3;
            let tam = sinirli(&metin, usize::MAX, guvenli);
            assert_eq!(tam.eksikler(), None);
            let mut mesajlar = Mesajlar::default();
            okuyucu::oku(metin.as_bytes(), &SatirBicimi::default(), &mut mesajlar).unwrap();
            for sinir in [0, 20_000, 200_000, 600_000] {
                let mut depo = Depo::new(DepoAyarlari {
                    bellek_siniri: Some(sinir),
                    guvenli,
                    ..DepoAyarlari::default()
                });
                let bicim = SatirBicimi::default();
                let sonuc = okuyucu::oku(metin.as_bytes(), &bicim, &mut depo).unwrap();
                let ikinci_tur = depo.kumeleyici.needs_second_pass();
                depo.okuma_bitti(sonuc);
                let durum = format!("deneme {deneme}, sınır {sinir}");
                assert_eq!(depo.kayit_sayisi(), tam.kayit_sayisi(), "{durum}");
                assert_eq!(depo.seviye_sayilari(), tam.seviye_sayilari(), "{durum}");
                assert_eq!(depo.zaman_araligi(), tam.zaman_araligi(), "{durum}");
                assert_eq!(
                    depo.maskeli_mesaj_sayisi(),
                    tam.maskeli_mesaj_sayisi(),
                    "{durum}"
                );
                let toplam: usize = depo.alt_gruplar().iter().map(AltGrup::adet).sum();
                assert_eq!(toplam, depo.kayit_sayisi(), "{durum}");

                // Sınır, yedeği ve son kaydın payı
                assert!(
                    depo.butce.harcanan() <= sinir + sinir / 8 + 20_000,
                    "{durum}"
                );

                let eksikler = depo.eksikler().unwrap_or_default();
                degersiz += eksikler.degersiz;
                diger += eksikler.diger;
                ikinci_turlu += usize::from(ikinci_tur && eksikler.degersiz > 0);
                let mut sayilan = EksikKayitlar::default();
                for ((_, no), mesaj) in depo.kayitlar().zip(&mesajlar.0) {
                    let alt = &depo.alt_gruplar()[no as usize];
                    let kume = &depo.kumeler()[alt.kume()];
                    if kume.shown() == DIGER {
                        sayilan.diger += 1;
                        continue;
                    }
                    sayilan.degersiz += usize::from(alt.eksik());
                    let maskeli = depo.maskeleyici.mask(mesaj);
                    assert!(
                        kapsar(kume, &maskeli),
                        "{durum}: {} | {maskeli}",
                        kume.shown()
                    );
                }
                assert_eq!(sayilan, eksikler, "{durum}");
            }
        }
        // Üç yol da gerçekten sınandı
        assert!(degersiz > 1000 && diger > 1000, "{degersiz} {diger}");
        assert!(ikinci_turlu > 0);
    }

    /// Adresi saklanamayan istekler `GET <*>` satırında kalır; adresi bilinenler ayrılır, hiçbir kayıt
    /// iki kez sayılmaz.
    #[test]
    fn sinirli_bellekte_istekler_bir_kez_sayilir() {
        let harf = |no: usize| char::from(b'a' + (no % 26) as u8);
        let log: String = (0..4_000)
            .map(|no| {
                let (a, b, c) = (harf(no / 676), harf(no / 26), harf(no));
                let (adres, durum) = match no % 40 {
                    0 => ("/odeme".to_owned(), 500),
                    _ => (format!("/urun/{a}{b}{c}"), 200),
                };
                let (dakika, saniye) = (no / 60 % 60, no % 60);
                format!(
                    "203.0.113.7 - - [08/Dec/2026:1{}:{dakika:02}:{saniye:02} +0300] \"GET {adres} HTTP/1.1\" {durum} 1 \"-\" \"-\"\n",
                    no / 3600
                )
            })
            .collect();
        for (sinir, hepsi_saklanir) in [(usize::MAX, true), (400_000, false)] {
            let depo = sinirli(&log, sinir, false);
            assert_eq!(depo.eksikler().is_none(), hepsi_saklanir);
            let ayrilanlar = depo.ayrilanlar(&vec![None; depo.alt_gruplar().len()]);
            let mut adetler = vec![0; ayrilanlar.kumeler.len()];
            let mut kalan = 0;
            for (no, alt) in depo.alt_gruplar().iter().enumerate() {
                match ayrilanlar.kume(no) {
                    Some(kume) => adetler[kume] += alt.adet(),
                    None => {
                        assert!(alt.eksik(), "{}", depo.maskeli_mesaj(alt.maskeli()));
                        kalan += alt.adet();
                    }
                }
            }
            for (kume, adet) in ayrilanlar.kumeler.iter().zip(&adetler) {
                assert_eq!(kume.count, *adet, "{}", kume.shown());
            }
            assert_eq!(adetler.iter().sum::<usize>() + kalan, 4_000);
            assert_eq!(kalan == 0, hepsi_saklanir);
            let mut kaliplar: Vec<_> = (ayrilanlar.kumeler.iter()).map(Cluster::shown).collect();
            kaliplar.sort_unstable();
            assert_eq!(kaliplar, ["GET /odeme", "GET /urun/<*>"]);
        }
    }

    /// Tek kalıbın, kullanıcı adı her seferinde başka olan kayıtları.
    fn sel(adet: usize) -> String {
        let satir = |sira: usize| {
            let ad: String = [sira / 676, sira / 26, sira]
                .iter()
                .map(|basamak| char::from(b'a' + (basamak % 26) as u8))
                .collect();
            format!("[2026-10-24 10:00:00] production.WARNING: Bilinmeyen kullanıcı: {ad}\n")
        };
        (0..adet).map(satir).collect()
    }

    #[test]
    fn selden_sonraki_yeni_hata_kendi_satirini_acar() {
        // Sınır tek kalıbın değerleriyle dolar; yedek, sonra gelen başka hatalara kalır
        let mut metin = sel(3000);
        metin.push_str("[2026-10-24 11:00:00] production.CRITICAL: Disk doldu, yazma durdu\n");
        let depo = sinirli(&metin, 400_000, false);
        let eksikler = depo.eksikler().unwrap();
        assert!(eksikler.degersiz > 1000);
        assert_eq!(eksikler.diger, 0);
        assert_eq!(depo.maskeli_mesaj_sayisi(), 3001);
        let kaliplar: Vec<String> = depo.kumeler().iter().map(Cluster::shown).collect();
        assert_eq!(
            kaliplar,
            ["Bilinmeyen kullanıcı: <*>", "Disk doldu, yazma durdu"]
        );
        // Selin bütün kayıtları tek kalıptadır
        let sel: usize = (depo.alt_gruplar().iter())
            .filter(|alt| alt.kume() == 0)
            .map(AltGrup::adet)
            .sum();
        assert_eq!(sel, 3000);
    }

    #[test]
    fn ikinci_tur_sinirdan_sonra_degisen_kelimeyi_unutmaz() {
        // "kanal" saklanan mesajların hepsinde web'dir, yalnızca sınırdan sonra değişir: ikinci
        // tur (onu kısa mesajlar başlatır) o mesajları göremez, ama kalıp onları da sayar
        let sel = sel(3000);
        let mut metin = String::new();
        for (sira, satir) in sel.lines().enumerate() {
            let kanal = if sira < 2500 { "web" } else { "mobil" };
            metin.push_str(&format!(
                "{satir}\n{satir} sepet doldu ödeme bekliyor kanal={kanal}\n"
            ));
        }
        let mut depo = Depo::new(DepoAyarlari {
            bellek_siniri: Some(400_000),
            ..DepoAyarlari::default()
        });
        let sonuc = okuyucu::oku(metin.as_bytes(), &SatirBicimi::default(), &mut depo).unwrap();
        assert!(depo.kumeleyici.needs_second_pass());
        assert!(!(depo.maskeliler.iter()).any(|mesaj| mesaj.ends_with("kanal=mobil")));
        depo.okuma_bitti(sonuc);
        let kaliplar: Vec<String> = depo.kumeler().iter().map(Cluster::shown).collect();
        assert_eq!(
            kaliplar,
            [
                "Bilinmeyen kullanıcı: <*>",
                "Bilinmeyen kullanıcı: <*> sepet doldu ödeme bekliyor kanal=<*>"
            ]
        );
    }

    /// Sınırdan sonra gelen kaydın mesajı saklanmaz; kümesinin saklanan mesajından konu uydurulmaz.
    #[test]
    fn mesaji_saklanmayan_hatanin_konusu_bilinmez() {
        let model = |ad: &str| {
            format!(
                "[2026-10-24 11:00:00] local.ERROR: No query results for model [App\\Models\\{ad}] \
                 {{\"exception\":\"[object] (Illuminate\\\\Database\\\\ModelNotFoundException(code: 0): x \
                 at /srv/vendor/laravel/framework/src/Builder.php:3)\"}}\n"
            )
        };
        // INFO seli sınırı doldurur, yedeğin ERROR'a ayrılan yeri kalır
        let sel = nadir_hatali_sel(900, "INFO", 1, "ERROR", 40);
        let metin = model("Siparis") + &model("Urun") + &sel + &model("Fatura").repeat(3);
        let depo = sinirli(&metin, 400_000, false);
        let izler = depo.parmak_izleri();
        let mut eksikler =
            (depo.alt_gruplar().iter().zip(&izler)).filter(|(alt, iz)| alt.eksik() && iz.is_some());
        let (fatura, iz) = eksikler.next().expect("mesajı saklanmadı");
        assert_eq!(fatura.adet, 3);
        assert!(iz != &izler[0] && iz != &izler[1], "{iz:?}");
        assert!(eksikler.next().is_none());
    }

    #[test]
    fn sinirdan_sonra_canli_izleme_surer() {
        // Ara durumdan (ikinci tur) sonra gelen kayıtlar da sınırda kalır
        let metin = sel(3000);
        let (bas, son) = metin.split_at(metin.match_indices("\n[").nth(1500).unwrap().0 + 1);
        let bicim = SatirBicimi::default();
        let mut depo = Depo::new(DepoAyarlari {
            bellek_siniri: Some(200_000),
            ..DepoAyarlari::default()
        });
        let sonuc = okuyucu::oku(bas.as_bytes(), &bicim, &mut depo).unwrap();
        depo.ara_durum(sonuc);
        let ara = depo.eksikler().unwrap();
        let sonuc = okuyucu::oku(son.as_bytes(), &bicim, &mut depo).unwrap();
        depo.ara_durum(sonuc);
        let eksikler = depo.eksikler().unwrap();
        assert!(eksikler.degersiz > ara.degersiz);
        assert_eq!(depo.kayit_sayisi(), 3000);
        let toplam: usize = depo.alt_gruplar().iter().map(AltGrup::adet).sum();
        assert_eq!(toplam, 3000);
        assert_eq!(depo.maskeli_mesaj_sayisi(), 3000);
        assert_eq!(depo.kumeler().len(), 1);
        assert!(depo.butce.harcanan() <= 200_000 + 25_000 + 20_000);
        for (no, alt) in depo.alt_gruplar().iter().enumerate() {
            assert_eq!(depo.alt_grup_sirasi.get(&alt.anahtar), Some(&numara(no)));
        }
    }

    /// Dolu bir yaprakta bilinen bir mesaj da, daha önemli bir seviyeyle gelirse yeni bir küme açar:
    /// onun payı da sorulur, sığmayan kayıt `DIGER` satırında sayılır.
    #[test]
    fn bilinen_mesajlarin_yeni_kumeleri_butceyi_asmaz() {
        // Kelime sayısı başına birkaç küçük yaprak; INFO seli hepsini doldurur, sonra aynı mesajlar
        // CRITICAL olarak gelir
        let sel: String = (3..60)
            .map(|boy| nadir_hatali_sel(120, "INFO", 1, "INFO", boy))
            .collect();
        let kayit = sel.lines().count();
        let metin = sel.clone() + &sel.replace("local.INFO", "local.CRITICAL");
        let mut sigmayan = 0;
        for sinir in [500_000, 2_000_000, 4_000_000, 6_000_000] {
            let ayarlar = DepoAyarlari {
                bellek_siniri: Some(sinir),
                drain: drain::Settings {
                    max_children: 2,
                    ..drain::Settings::default()
                },
                ..DepoAyarlari::default()
            };
            let depo = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
            // Bir kaydın payı 3.000 baytı aşmaz
            let harcanan = depo.butce.harcanan();
            assert!(
                harcanan <= sinir + sinir / 8 + 3_000,
                "sınır {sinir}: {harcanan}"
            );
            assert_eq!(
                depo.seviye_sayilari(),
                [(Seviye::Critical, kayit), (Seviye::Info, kayit)]
            );
            let toplam: usize = depo.alt_gruplar().iter().map(AltGrup::adet).sum();
            assert_eq!(toplam, 2 * kayit);
            sigmayan += (depo.alt_gruplar().iter())
                .filter(|alt| alt.anahtar.seviye == Seviye::Critical)
                .filter(|alt| &*depo.maskeliler[alt.anahtar.maskeli as usize] == DIGER)
                .map(AltGrup::adet)
                .sum::<usize>();
        }
        assert!(sigmayan > 1_000, "{sigmayan}");
    }

    /// Üyelerinin sayıları verilen bir taşma kümesi; hiçbir üyesi selden ayrılmamış.
    fn tasma(pay: Share, sayilar: &[usize]) -> TasmaKumesi<'static> {
        let uye = |(first, &count)| drain::Member {
            message: "a b c",
            count,
            first,
        };
        TasmaKumesi {
            pay,
            mesajlar: Vec::new(),
            uyeler: sayilar.iter().enumerate().map(uye).collect(),
            ayrilan: Vec::new(),
        }
    }

    #[test]
    fn satirlar_once_kritiklere_sonra_hatalara_dagitilir() {
        let bol = usize::MAX;
        let acilan = |kumeler: &[TasmaKumesi<'_>], butce| -> Vec<usize> {
            let acilan = yer_dagit(kumeler, butce);
            assert!(acilan.is_sorted(), "kümelerin ve ilk kayıtların sırasıyla");
            let adedi = |no| acilan.iter().filter(|(kume, _)| *kume == no).count();
            (0..kumeler.len()).map(adedi).collect()
        };

        // Bir kümenin tekrar edenleri ve bir kez görülenleri ayrı birer gruptur; sınırını aşan bir
        // grup her fazla mesajla bir satır yitirir
        let gruplar = |pay, bir_kez, tekrar_eden| {
            let kume = tasma(pay, &[vec![1; bir_kez], vec![7; tekrar_eden]].concat());
            acilan(&[kume], bol)[0]
        };
        for (bir_kez, satir) in [
            (10_000, 10_000),
            (10_001, 9_999),
            (17_000, 3_000),
            (20_000, 0),
        ] {
            assert_eq!(gruplar(Share::Critical, bir_kez, 30_000), 30_000 + satir);
        }
        for (bir_kez, satir) in [(500, 500), (501, 499), (999, 1), (1_000, 0), (60_000, 0)] {
            assert_eq!(gruplar(Share::Error, bir_kez, 20_000), 20_000 + satir);
        }
        for (tekrar_eden, satir) in [(50_000, 50_000), (50_001, 49_999), (100_001, 0)] {
            assert_eq!(gruplar(Share::Error, 0, tekrar_eden), satir);
        }

        // Yer önce CRITICAL'ındır, aynı seviyede küçük grubun; hepsi dolduysa sığmayana kalmaz
        let kumeler = [
            tasma(Share::Error, &[2; 20_001]),
            tasma(Share::Critical, &[3; 25_000]),
            tasma(Share::Critical, &[2; 5_000]),
            tasma(Share::Error, &[2; 20_000]),
        ];
        assert_eq!(acilan(&kumeler, bol), [0, 25_000, 5_000, 20_000]);

        // Uzun mesajların karşılaştırması iş sınırını aşar: sırası sonra gelen kısalar yine açılır,
        // uzunlardan da artan işe sığanlar
        let uzun = ["kelime"; 350].join(" ");
        let uzunlar = |adet| {
            let mut kume = tasma(Share::Critical, &vec![2; adet]);
            kume.uyeler.iter_mut().for_each(|uye| uye.message = &uzun);
            kume
        };
        let kumeler = [uzunlar(12_000), tasma(Share::Error, &[2; 30_000])];
        assert_eq!(acilan(&kumeler, bol), [10_323, 30_000]);
        assert_eq!(acilan(&[uzunlar(10_000)], bol), [10_000]);
        assert_eq!(acilan(&[uzunlar(12_000)], bol), [10_690]);

        // Düşük seviyeler yer almaz; selden ayrılanlar yer de bellek de beklemez
        let mut uyari = tasma(Share::Warning, &[1; 100]);
        assert_eq!(acilan(&[uyari], bol), [0]);
        uyari = tasma(Share::Warning, &[1; 100]);
        uyari.ayrilan = vec![vec![3], vec![8]];
        let pay = butce::ayrilan_payi("a b c", 3);
        let mut ayrilmis = tasma(Share::Critical, &[2; 10]);
        ayrilmis.ayrilan = vec![vec![0], vec![4]];
        // Bellekte on mesajlık yer: dördü ayrılanların, sekizlik grup altıya sığmaz. Artan yer onundur
        let kumeler = [uyari, ayrilmis, tasma(Share::Error, &[2; 6])];
        assert_eq!(acilan(&kumeler, 10 * pay), [2, 2, 6]);
        assert_eq!(acilan(&kumeler, 11 * pay), [2, 3, 6]);
        assert_eq!(acilan(&kumeler, 12 * pay), [2, 10, 0]);
        assert_eq!(acilan(&kumeler, 0), [2, 2, 0]);

        // Ama bütçe dolmuşken onların yeri de sınırlıdır: 16 MB'a 83 satır sığar. Önce kritiklere,
        // kümelere eşit; sığmayan bir satır sonrakini engellemez
        let uzun = "k".repeat(50_000);
        let ayrilan = |pay| {
            let mut kume = tasma(pay, &[1; 50]);
            kume.uyeler.iter_mut().for_each(|uye| uye.message = &uzun);
            kume.ayrilan = (0..50).map(|uye| vec![uye]).collect();
            kume
        };
        let kritik = || ayrilan(Share::Critical);
        let kumeler = [ayrilan(Share::Error), kritik(), kritik()];
        assert_eq!(acilan(&kumeler, 0), [0, 42, 41]);
        assert_eq!(acilan(&kumeler, bol), [50, 50, 50]);
        let mut kisalar = tasma(Share::Error, &[1; 100]);
        kisalar.ayrilan = (0..100).map(|uye| vec![uye]).collect();
        assert_eq!(acilan(&[kisalar, kritik(), kritik()], 0), [100, 42, 41]);
    }

    #[test]
    fn artan_yer_sigmayanlar_arasinda_bolusulur() {
        let acilan = |kumeler: &[TasmaKumesi<'_>], butce| -> Vec<Vec<usize>> {
            let mut acilan = vec![Vec::new(); kumeler.len()];
            for (no, satir) in yer_dagit(kumeler, butce) {
                acilan[no].push(kumeler[no].uyeler[satir[0]].count);
            }
            acilan
        };
        let pay = butce::ayrilan_payi("a b c", 3);
        // Önce en çok görülenler; eşitse ilk gelenler
        let kume = tasma(Share::Error, &[2, 9, 3, 2, 5, 3]);
        assert_eq!(acilan(&[kume], 4 * pay), [[9, 3, 5, 3]]);
        // On satırlık yer: ikilik grup sığar, artan sekizi ötekilerin. Üçe, üçe ve ikiye bölünmez:
        // az isteyen payından önce pay alır, artırdığı ötekilere kalır
        let kume = |adet| tasma(Share::Error, &vec![2; adet]);
        let adetler = |adetler: &[usize], satir| -> Vec<usize> {
            let kumeler: Vec<TasmaKumesi<'_>> = adetler.iter().map(|&adet| kume(adet)).collect();
            let acilan = acilan(&kumeler, satir * pay);
            acilan.iter().map(Vec::len).collect()
        };
        assert_eq!(adetler(&[30, 2, 9, 20], 10), [3, 2, 2, 3]);
        assert_eq!(
            adetler(&[70_000, 99_990, 60_000], 100_000),
            [24_995, 10, 24_995]
        );
    }

    /// Bir grubu ya bütünüyle açan ya hiç açmayan dağıtım: (satır sayısı, küme) çiftleri.
    fn ya_hep_ya_hic(kumeler: &[TasmaKumesi<'_>], mut butce: usize) -> Vec<(usize, Vec<usize>)> {
        let mut acilan = Vec::new();
        let mut yerler = [50_000, 10_000];
        for pay in [Share::Critical, Share::Error] {
            for (siklik, yer) in yerler.iter_mut().enumerate() {
                let mut gruplar: Vec<(usize, Vec<usize>)> = (kumeler.iter().enumerate())
                    .filter(|(_, kume)| kume.pay == pay)
                    .map(|(no, kume)| {
                        let uygun = |uye: &usize| (kume.uyeler[*uye].count == 1) == (siklik == 1);
                        (no, (0..kume.uyeler.len()).filter(uygun).collect())
                    })
                    .collect();
                gruplar.sort_by_key(|(_, uyeler)| uyeler.len());
                for (no, uyeler) in gruplar {
                    let bayt =
                        |&uye: &usize| butce::ayrilan_payi(kumeler[no].uyeler[uye].message, 3);
                    let bayt: usize = uyeler.iter().map(bayt).sum();
                    let sel = pay == Share::Error && siklik == 1 && uyeler.len() > 500;
                    if !sel && uyeler.len() <= *yer && bayt <= butce {
                        *yer -= uyeler.len();
                        butce -= bayt;
                        acilan.extend(uyeler.into_iter().map(|uye| (no, vec![uye])));
                    }
                }
            }
        }
        acilan
    }

    /// Artan yerin bölüşülmesi hiçbir satırı kapatmaz ve hiçbir sınırı aşmaz.
    #[test]
    fn dagitim_butun_gruplari_acmaktan_geri_kalmaz() {
        let mut durum: u64 = 0x2545_F491_4F6C_DD1D;
        let mut sayi = |ust: usize| {
            durum ^= durum << 13;
            durum ^= durum >> 7;
            durum ^= durum << 17;
            (durum >> 16) as usize % ust
        };
        let mesajlar = ["a b c".to_owned(), "k".repeat(400) + " l m"];
        let mut fazla = 0;
        for deneme in 0..60 {
            // Küçük kümeler dar bellekte, büyükler satır sınırlarında yarışır
            let buyukluk = [20, 700, 12_000, 60_000][deneme % 4];
            let kumeler: Vec<TasmaKumesi<'_>> = (0..1 + sayi(6))
                .map(|_| {
                    let pay = [Share::Low, Share::Warning, Share::Error, Share::Critical][sayi(4)];
                    let bir_kez = 1 + sayi(4);
                    let sayilar: Vec<usize> = (0..1 + sayi(buyukluk))
                        .map(|_| (sayi(4) / bir_kez).max(1) + sayi(20) / 19 * sayi(50))
                        .collect();
                    let mut kume = tasma(pay, &sayilar);
                    (kume.uyeler.iter_mut()).for_each(|uye| uye.message = &mesajlar[sayi(9) / 8]);
                    kume
                })
                .collect();
            let bayt = |satirlar: &[(usize, Vec<usize>)]| -> usize {
                let payi = |(no, satir): &(usize, Vec<usize>)| {
                    butce::ayrilan_payi(kumeler[*no].uyeler[satir[0]].message, 3)
                };
                satirlar.iter().map(payi).sum()
            };
            let hepsi: usize = kumeler.iter().map(|kume| kume.uyeler.len()).sum();
            let butce = match sayi(3) {
                0 => usize::MAX,
                _ => sayi(700 * hepsi),
            };
            let eski = ya_hep_ya_hic(&kumeler, butce);
            let yeni = yer_dagit(&kumeler, butce);
            let acik: std::collections::HashSet<(usize, usize)> =
                yeni.iter().map(|(no, satir)| (*no, satir[0])).collect();
            assert_eq!(acik.len(), yeni.len(), "bir mesaj iki kez açılmaz");
            assert!(
                eski.iter()
                    .all(|(no, satir)| acik.contains(&(*no, satir[0])))
            );
            fazla += yeni.len() - eski.len();
            assert!(bayt(&yeni) <= butce);
            let tekrar_eden =
                |(no, satir): &&(usize, Vec<usize>)| kumeler[*no].uyeler[satir[0]].count > 1;
            let tekrar_edenler = yeni.iter().filter(tekrar_eden).count();
            assert!(tekrar_edenler <= 50_000 && yeni.len() - tekrar_edenler <= 10_000);
            assert!((yeni.iter()).all(|(no, _)| kumeler[*no].pay as u8 >= Share::Error as u8));
        }
        assert!(fazla > 10_000, "{fazla}");
    }

    #[test]
    fn karsilastirilabilenler_isi_tam_doldurur() {
        for acik in [0, 1, 7, 500, 3_000, 60_000] {
            for cift in (0..60).chain([1 << 20, KARSILASTIRMAYA_YER]) {
                let r = karsilastirilabilen(acik, cift) as u64;
                assert!(r * (acik + r) <= cift && (r + 1) * (acik + r + 1) > cift);
            }
        }
    }

    #[test]
    fn ortak_satir_bir_satirlik_yer_tutar() {
        // Kalıbı ve örneği birdir; öteki üyelerinin yalnızca numaraları tutulur
        let uzun = "k".repeat(50_000);
        let mut kume = tasma(Share::Warning, &[1; 1_000]);
        kume.uyeler.iter_mut().for_each(|uye| uye.message = &uzun);
        kume.ayrilan = vec![(10..1_000).collect(), vec![3]];
        let kumeler = [kume];
        let acilan = yer_dagit(&kumeler, 0);
        assert_eq!(acilan, [(0, vec![3]), (0, (10..1_000).collect())]);
        // 16 MB'a sığan satırlar, yine
        let mut kume = tasma(Share::Warning, &[1; 200]);
        kume.uyeler.iter_mut().for_each(|uye| uye.message = &uzun);
        kume.ayrilan = (0..100).map(|sira| vec![2 * sira, 2 * sira + 1]).collect();
        assert_eq!(yer_dagit(&[kume], 0).len(), 83);
    }

    /// Birkaç yüz kayıttan sonra özetlemeye, birkaç bininde birleştirmeye başlayan sütunlar.
    fn ozetli(
        every: Option<i64>,
        at: Option<crate::datetime::TimePoint>,
        gap: Option<i64>,
    ) -> DepoAyarlari {
        DepoAyarlari {
            sutunlar: Detail::Summaries(
                Slices { every, at, gap },
                Sizes {
                    chunk: 1_000,
                    exact: 1,
                    summaries: 3_000,
                },
            ),
            ..DepoAyarlari::default()
        }
    }

    /// Okunurken toplananlar özetlemeden etkilenmez; karşılaştırma ve ani artışlar da: özetler
    /// sorulan sınırları aşmaz.
    #[test]
    fn ozetlenen_kayitlar_ayni_raporu_verir() {
        use crate::ani_artis::AniArtislar;
        use crate::datetime::TimePoint;
        use crate::karsilastirma::Karsilastirma;
        use crate::rapor::{RaporAyarlari, kaliplari_cikar};

        let mut durum: u64 = 0x5DEE_CE66_D1CE_4E5B;
        let mut sayi = |ust: i64| {
            durum ^= durum << 13;
            durum ^= durum >> 7;
            durum ^= durum << 17;
            (durum >> 16) as i64 % ust
        };
        let mut artis_sayisi = 0;
        for deneme in 0..6 {
            // İki günlük log: zamanlar ileri geri oynar, bir hata bir ara patlar
            let mut metin = String::new();
            let mut an = 1_792_800_000;
            for sira in 0..6_000 {
                an += sayi(60) - 1;
                let zaman = DateTime::from_epoch_seconds(an - sayi(3) * sayi(40));
                let kalip = match (3_000..3_080).contains(&sira) {
                    true => 5,
                    false => sayi(12),
                };
                let seviye = ["INFO", "WARNING", "ERROR"][kalip as usize % 3];
                let ad = (0..=kalip).map(|i| format!("ad{} ", (b'a' + i as u8) as char));
                metin.push_str(&format!(
                    "[{zaman}] production.{seviye}: Olay {}{}\n",
                    ad.collect::<String>(),
                    sayi(1_000)
                ));
            }
            let tam = Depo::doldur(DepoAyarlari::default(), metin.as_bytes()).unwrap();
            assert!(!tam.kumeleyici.needs_second_pass());
            let nokta = |metin| TimePoint::parse(metin).unwrap();
            let tam_nokta = TimePoint::Full(DateTime::from_epoch_seconds(an - 40_000 - deneme));
            for (dakika, at) in [
                (1, nokta("03:20:10")),
                (7, tam_nokta),
                (60, nokta("23:59:59")),
                (1_440, nokta("00:00")),
            ] {
                let ayarlar = ozetli(Some(i64::from(dakika) * 60), Some(at), None);
                let ozet = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
                // Dakikada iki kayıt özetlenmez, saatte yüz kayıt özetlenir
                let ozetlendi = ozet.kayit_ozetleri().count() < 6_000;
                assert!(ozetlendi || dakika < 60, "{dakika} dk");
                assert_eq!(ozet.kayit_sayisi(), 6_000);
                let raporu = |depo: &Depo| {
                    let analiz = kaliplari_cikar(depo, &RaporAyarlari::default());
                    let girdi = std::io::Cursor::new(metin.as_bytes());
                    let dizin = depo.dizin().clone();
                    let mut kaynak = okuyucu::YenidenOkuyucu::new(girdi, dizin, None, None);
                    let ani = AniArtislar::hesapla(depo, &analiz, dakika, &mut kaynak).unwrap();
                    (
                        ani.artislar.len(),
                        format!(
                            "{ani:?} {:?}",
                            Karsilastirma::hesapla(depo, &analiz, at, None)
                        ),
                    )
                };
                let (artis, beklenen) = raporu(&tam);
                assert_eq!(raporu(&ozet).1, beklenen, "deneme {deneme}, {dakika} dk");
                artis_sayisi += artis;
            }
        }
        assert!(artis_sayisi > 0);
    }

    /// Düzenli tekrarlayan hatalar da: dakikaları aşmayan özetlerde bir işin birkaç saniyede yazdığı kayıtlar
    /// zaten tek bir olaydır.
    #[test]
    fn ozetlenen_kayitlarda_duzenler_aynidir() {
        use crate::duzenli::Duzenliler;
        use crate::rapor::{RaporAyarlari, kaliplari_cikar};

        let mut durum: u64 = 0x2545_F491_4F6C_DD1D;
        let mut sayi = |ust: i64| {
            durum ^= durum << 13;
            durum ^= durum >> 7;
            durum ^= durum << 17;
            (durum >> 16) as i64 % ust
        };
        for deneme in 0..2 {
            // İki haftalık log: her saat altmış kayıt yazan bir iş, beş dakikada bir çalışıp üçte biri düşen
            // bir iş, her gece çalışan bir iş ve gelişigüzel kayıtlar
            const GUN: i64 = 86_400;
            let bas = 1_792_800_000 / GUN * GUN;
            let mut kayitlar: Vec<(i64, &str)> = Vec::new();
            for saat in 0..14 * 24 {
                let an = saat * 3_600 + 420 + sayi(3);
                kayitlar.extend((0..60).map(|sira| (an + sira / 20, "ERROR: Stok eşitlenemedi")));
            }
            for tur in 0..14 * 288 {
                if sayi(3) == 0 {
                    kayitlar.push((tur * 300 + 61 + sayi(2), "WARNING: Nabız gelmedi"));
                }
            }
            kayitlar.extend((0..14).map(|gun| (gun * GUN + 10_920 + sayi(5), "ERROR: Rapor yok")));
            kayitlar.extend((0..500).map(|_| (sayi(14 * GUN), "ERROR: Ödeme reddedildi")));
            kayitlar.extend((0..500).map(|_| (sayi(14 * GUN), "INFO: Sepet açıldı")));
            kayitlar.sort_unstable();
            let metin: String = (kayitlar.iter())
                .map(|&(an, mesaj)| {
                    let zaman = DateTime::from_epoch_seconds(bas + an);
                    format!("[{zaman}] production.{mesaj}\n")
                })
                .collect();
            let duzenler = |ayarlar| {
                let depo = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
                let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
                let duzenliler = Duzenliler::hesapla(&depo, &analiz);
                (depo.kayit_ozetleri().count(), duzenliler)
            };
            let (kayit, tam) = duzenler(DepoAyarlari::default());
            let (parca, ozet) = duzenler(ozetli(Some(60), None, None));
            assert_eq!(kayit, kayitlar.len());
            assert!(parca < kayit / 2, "{parca} / {kayit}");
            assert_eq!(tam.hatalar.len(), 3, "deneme {deneme}: {tam:?}");
            assert_eq!(format!("{ozet:?}"), format!("{tam:?}"), "deneme {deneme}");
        }
    }

    /// Kayıtların zamana nasıl dağıldığı da özetlemeden etkilenmez: karşılaştırmanın dilimleri log
    /// uzadıkça uzar ve özetler onları aşmaz. Yalnızca bir yarıda görülen kalıpların kaç ayrı dilimde
    /// görüldüğü de aynı kalır, o yarı ne kadar kısa olursa olsun.
    #[test]
    fn ozetlenen_kayitlarin_karsilastirmasi_aynidir() {
        use crate::datetime::TimePoint;
        use crate::karsilastirma::Karsilastirma;
        use crate::rapor::{RaporAyarlari, kaliplari_cikar};
        use crate::stats::binomial_upper_tail;
        use crate::surum::Gecis;

        let mut durum: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut sayi = |ust: i64| {
            durum ^= durum << 13;
            durum ^= durum >> 7;
            durum ^= durum << 17;
            (durum >> 16) as i64 % ust
        };
        let (mut duzeltilen, mut guclu, mut zayif, mut aradaki) = (0, 0, 0, 0);
        // Kayıtlar arasında ortalama saniye: günlük, haftalık, aylık ve bir yıllık log. Dilimleri 96'nın
        // altında tutmak için uzunlukları ikiye katlanır: kısa yarının dilimi logun 96'da biri de
        // olabilir, 48'de biri de
        for (adim, sonra) in [
            (30, 2_600),
            (38, 300),
            (60, 700),
            (600, 2_600),
            (600, 350),
            (7_000, 500),
        ] {
            let nokta_sirasi = 8_000 - sonra;
            let mut metin = String::new();
            let (mut an, mut nokta) = (1_792_800_000, 0);
            for sira in 0..8_000 {
                an += sayi(2 * adim);
                if sira == nokta_sirasi {
                    nokta = an;
                }
                let zaman = DateTime::from_epoch_seconds(an);
                let (sonra, uc) = (sira >= nokta_sirasi, sira == 0 || sira == 7_999);
                // Sonra bazı kalıplar sıklaşır; tek numaralılar altışarlı kümelerle gelir. On ikiden
                // büyükler yalnızca bir yarıda görülür, logun ilk ve son kaydı da onlardandır
                let kalip = match sayi(if sonra { 24 } else { 12 }) {
                    _ if uc => 12 + i64::from(sonra),
                    _ if sayi(20) == 0 => 12 + i64::from(sonra) + 2 * sayi(6).min(sayi(6)),
                    no @ 0..12 => no,
                    no => no % 4,
                };
                let ad = (0..=kalip).map(|i| format!("ad{} ", (b'a' + i as u8) as char));
                let ad = ad.collect::<String>();
                for _ in 0..[1, 6][kalip as usize % 2] {
                    metin.push_str(&format!("[{zaman}] production.ERROR: Olay {ad}\n"));
                }
            }
            let at = TimePoint::Full(DateTime::from_epoch_seconds(nokta));
            let sonucu = |ayarlar, gecis: Option<&Gecis>| {
                let depo = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
                let analiz = kaliplari_cikar(&depo, &RaporAyarlari::default());
                let sonuc = Karsilastirma::hesapla(&depo, &analiz, at, gecis).unwrap();
                (depo.kayit_ozetleri().count(), sonuc)
            };
            // Bir geçişte "önce" daha erken biter: arası bir dilimden kısa da olabilir, uzun da
            for aralik in [40, 25 * adim] {
                let gecis = Gecis {
                    klasor: None,
                    eski: String::new(),
                    yeni: String::new(),
                    eskinin_sonu: DateTime::from_epoch_seconds(nokta - aralik),
                    yeninin_ilki: DateTime::from_epoch_seconds(nokta),
                    surenler: Vec::new(),
                };
                let (_, tam) = sonucu(DepoAyarlari::default(), Some(&gecis));
                let ayarlar = ozetli(None, Some(at), Some(nokta - aralik + 1));
                let (_, ozet) = sonucu(ayarlar, Some(&gecis));
                assert_eq!(format!("{ozet:?}"), format!("{tam:?}"), "{adim} {aralik}");
                aradaki += tam.arada;
            }
            let (kayit, tam) = sonucu(DepoAyarlari::default(), None);
            let (parca, ozet) = sonucu(ozetli(None, Some(at), None), None);
            assert!(parca < kayit / 2, "{adim}: {parca} / {kayit}");
            assert_eq!(format!("{ozet:?}"), format!("{tam:?}"), "{adim}");
            let pay = tam.sonra.saniye as f64 / (tam.once.saniye + tam.sonra.saniye) as f64;
            for artan in &tam.artan {
                let duz = binomial_upper_tail(artan.once + artan.sonra, artan.sonra, pay);
                duzeltilen += usize::from(artan.p_degeri > 100.0 * duz);
            }
            for degisim in tam.yeni.iter().chain(&tam.kaybolan) {
                *(if degisim.guclu() {
                    &mut guclu
                } else {
                    &mut zayif
                }) += 1;
            }
        }
        // Kümeli gelenlerin ihtimali düzeltildi: karşılaştırılan yalnızca düz test değildir
        assert!(duzeltilen >= 3, "{duzeltilen}");
        assert!(guclu >= 10 && zayif >= 10, "{guclu} {zayif}");
        assert!(aradaki > 100, "{aradaki}");
    }

    /// İkinci tur özetlenen kayıtlarda, kayıtları parçaların içinde yer değiştirmiş bir logun ikinci
    /// turudur: özetler açılıp kayıtlar teker teker kümelenince aynı kümeler çıkar.
    #[test]
    fn ozetlenen_kayitlarin_ikinci_turu_kesin_bir_turdur() {
        let (mut ikinci_turlu, mut ozetlenen, mut bolunen, mut eksik) = (0, 0, 0, 0);
        let sinirsiz = (siraya_bagli_loglar(10).into_iter()).map(|metin| (metin, usize::MAX));
        let sinirli = (0..6).map(|no| {
            let metin = zorlu_log(0x9E37_79B9 + no * 7919, 1_500);
            (metin, [20_000, 200_000, 600_000][no as usize % 3])
        });
        for (deneme, (metin, sinir)) in sinirsiz.chain(sinirli).enumerate() {
            let oku = || {
                let mut depo = Depo::new(DepoAyarlari {
                    bellek_siniri: Some(sinir),
                    ..DepoAyarlari::default()
                });
                let bicim = SatirBicimi::default();
                let sonuc = okuyucu::oku(metin.as_bytes(), &bicim, &mut depo).unwrap();
                (depo, sonuc)
            };
            let (mut ozet, sonuc) = oku();
            // Dar bütçede yüzüncü değer saklanmayabilir
            if !ozet.kumeleyici.needs_second_pass() {
                continue;
            }
            ikinci_turlu += 1;
            let (mut acik, _) = oku();
            ozet.columns = ozet.columns.summarized_by([40, 300, 3_000][deneme % 3]);
            ozetlenen += usize::from(ozet.columns.iter().any(|kayitlar| kayitlar.count > 1));
            let mut sutunlar = RecordColumns::default();
            for kayitlar in ozet.columns.iter() {
                sutunlar.push(kayitlar.min_time, kayitlar.subgroup);
                for _ in 1..kayitlar.count {
                    sutunlar.push(kayitlar.max_time, kayitlar.subgroup);
                }
            }
            acik.columns = sutunlar;
            let onceki = ozet.alt_gruplar.len();
            ozet.okuma_bitti(sonuc);
            acik.okuma_bitti(sonuc);
            bolunen += usize::from(ozet.alt_gruplar.len() != onceki);
            eksik += ozet.eksikler().map_or(0, |eksik| eksik.degersiz);

            let kumeler = |depo: &Depo| -> Vec<(String, usize)> {
                let kumeler = depo.kumeler().iter();
                kumeler.map(|kume| (kume.shown(), kume.count)).collect()
            };
            assert_eq!(kumeler(&ozet), kumeler(&acik), "deneme {deneme}");
            let gruplar = |depo: &Depo| -> Vec<_> {
                let gruplar = depo.alt_gruplar.iter();
                gruplar
                    .map(|alt| (alt.anahtar, alt.adet, alt.ilk, alt.son))
                    .collect()
            };
            assert_eq!(gruplar(&ozet), gruplar(&acik), "deneme {deneme}");
            let toplam: usize = ozet.alt_gruplar.iter().map(AltGrup::adet).sum();
            assert_eq!(toplam, ozet.kayit_sayisi(), "deneme {deneme}");
            // Sütunlar yeni numaralarla yazıldı: alt grupların sayıları onlardan da çıkar
            let mut adetler = vec![0; ozet.alt_gruplar.len()];
            for kayitlar in ozet.columns.iter() {
                adetler[kayitlar.subgroup as usize] += kayitlar.count;
            }
            assert!(ozet.alt_gruplar.iter().map(|alt| alt.adet).eq(adetler));
        }
        assert!(
            ikinci_turlu >= 8 && ozetlenen >= 6 && bolunen > 0 && eksik > 0,
            "{ikinci_turlu} {ozetlenen} {bolunen} {eksik}"
        );
    }

    /// Alt grupların istisna metinleri ve adetleri; metni olmayanlar yok.
    fn istisna_metinleri(depo: &Depo) -> Vec<(Option<&str>, usize)> {
        (depo.alt_gruplar().iter())
            .filter_map(|alt| Some((depo.istisna_metni(alt)?, alt.adet())))
            .collect()
    }

    fn istisnali(saniye: usize, mesaj: &str, istisna_metni: &str) -> String {
        format!(
            "[2026-10-24 10:{:02}:{:02}] production.ERROR: {mesaj} {{\"exception\":\"[object] (App\\\\Hata(code: 0): {istisna_metni} at /srv/app/A.php:12)\n[stacktrace]\n#0 {{main}}\n\"}} \n",
            saniye / 60,
            saniye % 60
        )
    }

    /// Yalnızca harflerden bir ad: maskelenmez.
    fn ad(sira: usize) -> String {
        [sira / 676, sira / 26, sira]
            .iter()
            .map(|basamak| char::from(b'a' + (basamak % 26) as u8))
            .collect()
    }

    #[test]
    fn istisna_metni_mesajdan_farkliysa_saklanir() {
        for (metin, beklenen) in [
            ("Kart yetersiz", Some("Kart yetersiz")),
            // Yerden önceki ` at ` metnindir
            ("Kurye at noktasi kapali", Some("Kurye at noktasi kapali")),
            (r#"Kart \"A\" yok"#, Some(r#"Kart "A" yok"#)),
            ("Kart 17 yok", Some("Kart <NUM> yok")),
            ("\n\nikinci satir\nucuncu", Some("ikinci satir")),
            ("Olmadi", None),
            ("", None),
        ] {
            let depo = metinden(&istisnali(0, "Olmadi", metin));
            let beklenen: Vec<_> = beklenen.iter().map(|metin| (Some(*metin), 1)).collect();
            assert_eq!(istisna_metinleri(&depo), beklenen, "{metin:?}");
        }
        // Satır sonları kaçışlı: yığın izi de aynı satırda
        let tek_satir = "[2026-10-24 10:00:00] production.ERROR: Olmadi {\"exception\":\"[object] (App\\\\Hata(code: 0): Kart yok at /srv/app/A.php:12)\\n[stacktrace]\\n#0 /srv/app/B.php(3): App\\\\B->b()\\n#1 {main}\\n\"} \n";
        let depo = metinden(tek_satir);
        assert_eq!(istisna_metinleri(&depo), [(Some("Kart yok"), 1)]);
    }

    /// Metin alt grubun anahtarındadır: pencerenin sayıları da kendi kayıtlarınındır.
    #[test]
    fn pencerede_istisna_metinleri_kendi_kayitlariyla_sayilir() {
        let metin: String = (0..6)
            .map(|sira| istisnali(sira * 600, "Olmadi", ["Kart yok", "Banka yok"][sira % 2]))
            .collect();
        let depo = metinden(&metin);
        assert_eq!(
            istisna_metinleri(&depo),
            [(Some("Kart yok"), 3), (Some("Banka yok"), 3)]
        );
        let filtre = Filtre {
            son: Some(1_200),
            ..Filtre::default()
        }
        .coz(depo.en_yeni())
        .unwrap();
        let (pencere, _) = depo.pencere(filtre);
        let mut bulunan = istisna_metinleri(&pencere);
        bulunan.sort();
        assert_eq!(bulunan, [(Some("Banka yok"), 2), (Some("Kart yok"), 1)]);
    }

    /// Bir mesajın her kaydının istisnası başka bir şey söylese de saklananlar sınırlıdır, bütçe
    /// aşılmaz ve her kayıt sayılır.
    #[test]
    fn istisna_metinleri_sinirlidir_ve_kayitlari_disarida_birakmaz() {
        let metin: String = (0..3_000)
            .map(|sira| istisnali(sira, "Olmadi", &ad(sira)))
            .collect();
        let depo = metinden(&metin);
        let metinler = istisna_metinleri(&depo);
        assert_eq!(metinler.len(), METIN_SAYISI + 1);
        let saklanmayan: Vec<_> = (metinler.iter())
            .filter(|(metin, _)| metin.is_none())
            .collect();
        assert_eq!(saklanmayan, [&(None, 3_000 - METIN_SAYISI)]);

        // Her mesajın başka bir metni var; sınır metinlerle de dolar
        let metin: String = (0..3_000)
            .map(|sira| istisnali(sira, &format!("Olmadi {}", ad(sira % 40)), &ad(sira)))
            .collect();
        for sinir in [0, 20_000, 60_000, 200_000] {
            let depo = sinirli(&metin, sinir, false);
            let toplam: usize = depo.alt_gruplar().iter().map(AltGrup::adet).sum();
            assert_eq!(toplam, 3_000, "{sinir}");
            assert!(
                depo.butce.harcanan() <= sinir + sinir / 8 + 20_000,
                "{sinir}: {}",
                depo.butce.harcanan()
            );
        }
    }

    /// Alt grupların önceki istisnaları ve adetleri; zinciri olmayanlar yok.
    fn zincirler(depo: &Depo) -> Vec<(Option<String>, usize)> {
        let istisnalar = depo.istisnalar();
        (depo.alt_gruplar().iter())
            .filter_map(|alt| {
                let zincir = istisnalar.zincir(alt)?;
                Some((zincir.map(Zincir::kisa_metin), alt.adet()))
            })
            .collect()
    }

    fn zincirli(saniye: usize, mesaj: &str, onceki: &str) -> String {
        format!(
            "[2026-10-24 10:{:02}:{:02}] production.ERROR: {mesaj} {{\"exception\":\"[object] (App\\\\Hata(code: 0): {mesaj} at /srv/app/A.php:12)\n[stacktrace]\n#0 {{main}}\n\n[previous exception] [object] ({onceki})\n[stacktrace]\n#0 {{main}}\n\"}} \n",
            saniye / 60,
            saniye % 60
        )
    }

    /// Anahtar her kayıtla birlikte taşınır, özetlenir ve karşılaştırılır: büyümesi bütün okumayı yavaşlatır.
    /// Önceki istisnalar eklenince 44 bayta çıkmıştı.
    #[test]
    fn alt_grubun_anahtari_36_bayttir() {
        assert_eq!(size_of::<AltGrupAnahtari>(), 36);
    }

    /// Zincir alt grubun anahtarındadır: pencerenin sayıları da kendi kayıtlarınındır.
    #[test]
    fn pencerede_onceki_istisnalar_kendi_kayitlariyla_sayilir() {
        let metin: String = (0..6)
            .map(|sira| {
                let onceki = [
                    "PDOException(code: 0): x at /srv/app/P.php:1",
                    "RedisException(code: 0): x at /srv/app/R.php:2",
                ][sira % 2];
                zincirli(sira * 600, "Olmadi", onceki)
            })
            .collect();
        let depo = metinden(&metin);
        let (pdo, redis) = ("PDOException (P.php:1)", "RedisException (R.php:2)");
        assert_eq!(
            zincirler(&depo),
            [(Some(pdo.to_owned()), 3), (Some(redis.to_owned()), 3)]
        );
        let filtre = Filtre {
            son: Some(1_200),
            ..Filtre::default()
        }
        .coz(depo.en_yeni())
        .unwrap();
        let (pencere, _) = depo.pencere(filtre);
        let mut bulunan = zincirler(&pencere);
        bulunan.sort();
        assert_eq!(
            bulunan,
            [(Some(pdo.to_owned()), 1), (Some(redis.to_owned()), 2)]
        );
    }

    /// Her dağıtımın klasörü başkadır: köke göre aynı yol, aynı zincirdir. Kökü bilinmeyen bir yol olduğu
    /// gibi kalır ve hiçbir zincir hatanın kendi kökünü değiştirmez.
    #[test]
    fn zincirlerin_yollari_koke_goredir() {
        let metin: String = (0..4)
            .map(|surum| {
                let onceki = [
                    format!("B(code: 0): x at /srv/magaza/releases/{surum}/vendor/a/B.php:1"),
                    format!("C(code: 0): x at /srv/magaza/releases/{surum}/app/C.php:2"),
                    "D(code: 0): x at /opt/d/D.php:3".to_owned(),
                    r"E(code: 0): x at C:\\inetpub\\magaza\\vendor\\a\\E.php:4".to_owned(),
                ];
                (0..4)
                    .map(|no| zincirli(surum * 4 + no, "Olmadi", &onceki[no]))
                    .collect::<String>()
            })
            .collect();
        let depo = metinden(&metin);
        let istisnalar = depo.istisnalar();
        let yollar: std::collections::BTreeSet<String> = (depo.alt_gruplar().iter())
            .map(|alt| {
                let zincir = istisnalar.zincir(alt).unwrap().unwrap();
                zincir.halkalar()[0].dosya.as_deref().unwrap().to_owned()
            })
            .collect();
        assert_eq!(
            yollar.into_iter().collect::<Vec<_>>(),
            [
                "/opt/d/D.php",
                "app/C.php",
                "vendor/a/B.php",
                "vendor/a/E.php"
            ]
        );
        for iz in istisnalar.parmak_izleri {
            assert_eq!(iz.unwrap().to_string(), "/srv/app/A.php:12 (Hata)");
        }
    }

    /// Her kaydın zinciri başka olsa da saklananlar sınırlıdır, bütçe aşılmaz ve her kayıt sayılır.
    #[test]
    fn zincirler_sinirlidir_ve_kayitlari_disarida_birakmaz() {
        let onceki = |sira: usize| format!("X{}(code: 0): x at /srv/app/X.php:1", ad(sira));
        let metin: String = (0..1_000)
            .map(|sira| zincirli(sira, "Olmadi", &onceki(sira)))
            .collect();
        let bulunan = zincirler(&metinden(&metin));
        assert_eq!(bulunan.len(), ZINCIR_SAYISI + 1);
        let saklanmayan: Vec<_> = (bulunan.iter())
            .filter(|(zincir, _)| zincir.is_none())
            .collect();
        assert_eq!(saklanmayan, [&(None, 1_000 - ZINCIR_SAYISI)]);

        let metin: String = (0..3_000)
            .map(|sira| zincirli(sira, &format!("Olmadi {}", ad(sira % 40)), &onceki(sira)))
            .collect();
        for sinir in [0, 20_000, 60_000, 200_000] {
            let depo = sinirli(&metin, sinir, false);
            let toplam: usize = depo.alt_gruplar().iter().map(AltGrup::adet).sum();
            assert_eq!(toplam, 3_000, "{sinir}");
            assert!(
                depo.butce.harcanan() <= sinir + sinir / 8 + 20_000,
                "{sinir}: {}",
                depo.butce.harcanan()
            );
        }
    }

    /// Bütçeye zincirin bütün kopyaları yazılır: saklanan, köke göre yazılan, satırındaki ikisi.
    #[test]
    fn zincirlerin_boyu_butceye_yazilir() {
        let harcanan = |uzunluk: usize| {
            let klasor = "k".repeat(uzunluk);
            let metin: String = (0..100)
                .map(|sira| {
                    let onceki = format!("X{}(code: 0): x at /srv/app/{klasor}/X.php:1", ad(sira));
                    zincirli(sira, "Olmadi", &onceki)
                })
                .collect();
            metinden(&metin).butce.harcanan()
        };
        assert_eq!(harcanan(501) - harcanan(1), 4 * 500 * 100);
    }

    /// Sınıra gelindikten sonra, bilinen metinlerin ve zincirlerin yeni birleşimleri alt grup açmaz:
    /// kalan yer, henüz görülmemiş bir hataya kalır.
    #[test]
    fn sinirdan_sonra_eklerin_birlesimleri_yeni_hatalarin_yerini_almaz() {
        let kayit = |sira: usize, mesaj: &str, metin: usize, zincir: usize| {
            format!(
                "[2026-10-24 {:02}:{:02}:{:02}] production.ERROR: {mesaj} {{\"exception\":\"[object] (App\\\\Hata(code: 0): Metin {} at /srv/app/A.php:12)\n[previous exception] [object] (X{}(code: 0): x at /srv/app/X.php:1)\"}} \n",
                sira / 3600,
                sira / 60 % 60,
                sira % 60,
                ad(metin),
                ad(zincir)
            )
        };
        let mut metin: String = (0..20).map(|no| kayit(no, "Olmadi", no, no)).collect();
        for no in 0..2_000 {
            let (dakika, saniye) = (no / 60, no % 60);
            metin += &format!(
                "[2026-10-24 01:{dakika:02}:{saniye:02}] production.INFO: {}\n",
                ad(no)
            );
        }
        for no in 0..400 {
            metin += &kayit(7_200 + no, "Olmadi", no / 20, no % 20);
        }
        metin += &kayit(8_000, "Yepyeni", 0, 0);

        let depo = sinirli(&metin, 200_000, false);
        assert!(depo.butce.dolu());
        let gruplari = |ornek: &str| {
            let gruplar = depo.alt_gruplar().iter();
            let adetler = gruplar.filter(|alt| alt.ornek() == ornek);
            adetler.map(AltGrup::adet).collect::<Vec<_>>()
        };
        // Bilinen yirmi çift ve ötekilerin hepsi bir arada
        let mut beklenen = vec![2; 20];
        beklenen.push(380);
        assert_eq!(gruplari("Olmadi"), beklenen);
        assert_eq!(gruplari("Yepyeni"), [1]);
    }
}

/// Kani ile denetlenen sınırlı kanıtlar (`docs/KANI-DOGRULAMA.md`); başka derlemelere girmez.
#[cfg(kani)]
mod kanitlar {
    use super::*;

    /// `istek` yalnızca üyelerin sayısına bakar.
    fn grup(adet: usize, sinir: usize) -> Grup {
        Grup {
            sinif: (0, 0),
            sinir,
            kume: 0,
            kelime: 1,
            uyeler: vec![0; adet],
        }
    }

    /// Bir mesaj daha gelince satırlar en çok bir değişir; sınıra kadar hepsi açılır, iki katında
    /// hiçbiri. Kullanılan en büyük sınırın iki katından büyük gruplar da içindedir.
    #[kani::proof]
    fn istek_bir_mesajla_en_cok_bir_degisir() {
        let (adet, sinir): (usize, usize) = (kani::any(), kani::any());
        kani::assume(adet <= 3 * TEKRAR_EDENLERE_YER && sinir <= TEKRAR_EDENLERE_YER);
        let istek = grup(adet, sinir).istek();
        assert!(istek.abs_diff(grup(adet + 1, sinir).istek()) <= 1);
        assert!(istek <= adet && istek <= sinir);
        assert!(adet > sinir || istek == adet);
        assert!(adet < 2 * sinir || istek == 0);
    }

    /// `r · (acik + r) <= cift` olan en büyük `r`. 8 bitlik `acik`, 16 bitlik `cift`.
    #[kani::proof]
    #[kani::unwind(6)]
    fn karsilastirilabilen_en_buyuk_degerdir() {
        let acik = u64::from(kani::any::<u8>());
        let cift = u64::from(kani::any::<u16>());
        let r = karsilastirilabilen(acik, cift) as u64;
        assert!(r * (acik + r) <= cift);
        assert!((r + 1) * (acik + r + 1) > cift);
    }

    #[test]
    fn yaklasik_sayilar_kesinlerle_celismez() {
        let uzlastir = sayilari_uzlastir;
        // Tahmin kayıttan çok ya da maskeli mesajdan az
        assert_eq!(
            uzlastir((300_981, true), (300_000, false), 300_000),
            (300_000, 300_000)
        );
        assert_eq!(
            uzlastir((269_552, true), (270_000, false), 300_000),
            (270_000, 270_000)
        );
        assert_eq!(
            uzlastir((280_000, true), (281_000, true), 300_000),
            (280_000, 280_000)
        );
        // Çelişmeyen tahmin ve kesin sayılar değişmez
        assert_eq!(uzlastir((280_000, true), (9, false), 300_000), (280_000, 9));
        assert_eq!(uzlastir((45, false), (3, false), 60), (45, 3));
    }
}
