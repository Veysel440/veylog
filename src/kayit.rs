//! Laravel log satırlarını kayıtlara ayırır.
//!
//! Bir Laravel kaydı şöyle bir başlık satırıyla başlar:
//!
//! ```text
//! [2026-10-24 14:03:11] production.ERROR: Mesaj
//! [2026-10-24T14:03:11.123456+03:00] production.ERROR: Mesaj   (ISO 8601)
//! ```
//!
//! Başlıktan sonra gelen satırlar (stack trace, çok satırlı mesajlar) bir sonraki
//! başlığa kadar o kayda aittir.
//!
//! Kanalın biçimlendiricisi Monolog'un `JsonFormatter`'ı ise kayıt tek satırlık bir JSON
//! nesnesidir; iki biçim aynı dosyada karışık olabilir:
//!
//! ```text
//! {"message":"Mesaj","context":{},"level":400,"level_name":"ERROR","channel":"production","datetime":"2026-10-24T14:03:11.123456+00:00","extra":{}}
//! ```
//!
//! Yarım yazılmış bir JSON satırı (disk doldu, süreç yazarken öldü) da bir kayıttır; mesajı
//! satırın kendisidir (`KayitToplayici`).
//!
//! Başlık satırının biçimi `satir_bicimi` modülündedir: varsayılan Laravel'inkidir, başkası
//! `--desen` ile verilir.
//!
//! Satırlar akış halinde, teker teker gelir (`KayitToplayici`). Bir kaydın bittiği ancak bir
//! sonraki kayıt başladığında ya da girdi bittiğinde anlaşılır; bellekte yalnızca o an
//! toplanmakta olan kayıt durur. Tamamlanan kayıt bir `KayitAlici`ya verilir.
//!
//! Kaydın mesajı PHP'nin istisna metniyse (`Log::error($e)`; `istisna_metni` modülü) kaydın
//! mesajı istisnanın mesajıdır: `report($e)` ile loglanan aynı hatanın mesajı gibi.

use std::borrow::Cow;
use std::iter;
use std::mem;
use std::sync::Arc;

use crate::datetime::{self, DateTime};
use crate::distinct;
use crate::genel_log::{self, GenelKayit};
use crate::istisna_metni::{self, IstisnaMetni};
use crate::json_blok::{self, Durum, JsonBlok};
use crate::json_okuyucu::{self, Deger, Onek};
use crate::mask::{DAMAGED_LIMIT, MESSAGE_LIMIT};
use crate::metin::son_konumu;
use crate::metin_logu::{self, IkiSatirinBasi};
use crate::saatli::Gunler;
use crate::satir_bicimi::{Baslik, BaslikYeri, SatirBicimi, Tanima};
use crate::syslog;
use crate::yigin_izi::{self, YabanciIstisna};

/// Laravel log seviyeleri. Sıralama önem sırasıdır: Debug en düşük, Emergency en yüksek.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Seviye {
    Debug,
    Info,
    Notice,
    Warning,
    Error,
    Critical,
    Alert,
    Emergency,
}

impl Seviye {
    /// Bütün seviyeler, önem sırasıyla.
    pub const HEPSI: [Seviye; 8] = [
        Seviye::Debug,
        Seviye::Info,
        Seviye::Notice,
        Seviye::Warning,
        Seviye::Error,
        Seviye::Critical,
        Seviye::Alert,
        Seviye::Emergency,
    ];

    /// Log dosyasındaki yazılışından seviyeye çevirir: "ERROR" → Seviye::Error
    pub(crate) fn ayristir(metin: &str) -> Option<Seviye> {
        Seviye::HEPSI
            .into_iter()
            .find(|seviye| seviye.ad() == metin)
    }

    /// Monolog'un seviye sayısından seviyeye çevirir: "400" → Seviye::Error
    fn monolog_sayisindan(sayi: &str) -> Option<Seviye> {
        Some(match sayi {
            "100" => Seviye::Debug,
            "200" => Seviye::Info,
            "250" => Seviye::Notice,
            "300" => Seviye::Warning,
            "400" => Seviye::Error,
            "500" => Seviye::Critical,
            "550" => Seviye::Alert,
            "600" => Seviye::Emergency,
            _ => return None,
        })
    }

    /// Ekrana yazarken kullanılacak ad.
    pub fn ad(self) -> &'static str {
        match self {
            Seviye::Debug => "DEBUG",
            Seviye::Info => "INFO",
            Seviye::Notice => "NOTICE",
            Seviye::Warning => "WARNING",
            Seviye::Error => "ERROR",
            Seviye::Critical => "CRITICAL",
            Seviye::Alert => "ALERT",
            Seviye::Emergency => "EMERGENCY",
        }
    }
}

/// Tek bir log kaydı: başlık satırından (ya da JSON satırından) okunanlar ve ona ait devam
/// satırları.
///
/// `'a`: kayıt, satırların metnini kopyalamaz, onlardan ödünç alır. İstisnalar kayda aittir
/// (`Cow::Owned`): JSON satırlarındaki kaçışlı mesajların çözülmüş halleri
/// (`Trait \"X\" not found`), `--zaman-bicimi` ile çevrilen zamanlar ve açıklamalı istisna
/// metinlerinden kurulan mesajlar.
///
/// Alanlar gizli, dışarıdan yalnızca okunabilir (aşağıdaki metotlarla). Böylece bir kayıt
/// yalnızca bu modülde, denetlenerek oluşturulabilir.
#[derive(Debug, PartialEq)]
pub struct Kayit<'a> {
    /// İç biçimde: "2026-10-24 14:03:11", varsa kesir ve saat dilimiyle
    zaman: Cow<'a, str>,
    seviye: Seviye,
    /// Bağlam JSON'u olmadan mesajın kendisi: "Kullanıcı 381 giriş yaptı". Mesaj PHP'nin istisna
    /// metniyse istisnanın mesajı.
    mesaj: Cow<'a, str>,
    /// Başlık satırında mesajdan sonra gelen kısım: `{"ip":"203.0.113.24"}`. Yoksa ya da kayıt
    /// bir JSON satırıysa boş.
    baglam: &'a str,
    /// Metin biçiminde başlıkta seviyeden sonra gelen her şey (mesaj ve bağlam); JSON
    /// satırında çözülmüş mesajın tamamı. PHP'nin istisna metni burada başlar.
    govde: Cow<'a, str>,
    /// Başlıktan sonra gelen satırlar: stack trace, çok satırlı mesajlar.
    devam_satirlari: Vec<&'a str>,
    /// Kayıt bir JSON satırı mı?
    json: bool,
    /// Kayıt bir JSON satırıysa bağlamdaki istisna: `{"class":"...","file":"/yol/X.php:26",...}`
    json_istisna: Option<Deger<'a>>,
    /// Kayıt bir JSON satırıysa kullanıcısının özeti (`Kayit::kullanici`).
    json_kullanici: Option<u64>,
    /// Kayıt bir JSON satırıysa ve bir alanının adı bir parolanın ya da anahtarın adıysa satırın
    /// kendisi; değilse boş (`gizli_aranacak`).
    gizli_metin: &'a str,
    /// Mesaj PHP'nin istisna metni mi (`Log::error($e)`)?
    istisna_metni: bool,
    /// Kayıt bozuk bir JSON satırı mı? Zamanı kendisinden önceki kaydınkidir.
    bozuk: bool,
    /// Kayıt bir erişim logunun satırıysa ve yanıt bir hataysa durumu (`genel_log`).
    hata_durumu: Option<u16>,
    /// Laravel'in yazmadığı bir kaydın yığın izi nerede (`yigin_izi`)?
    yigin: Yigin<'a>,
}

/// Laravel'in yazmadığı bir kaydın yığın izi.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Yigin<'a> {
    /// Aranmaz: kayıt Laravel'in, ya da biçiminin yığın izi yok.
    Yok,
    DevamSatirlarinda,
    /// Bir alanının değeri.
    Metin(Cow<'a, str>),
}

impl<'a> Kayit<'a> {
    /// Başlık satırından okunanlarla, devam satırları olmadan.
    fn basliktan(baslik: Baslik<'a>) -> Kayit<'a> {
        Kayit {
            zaman: baslik.zaman,
            seviye: baslik.seviye,
            mesaj: Cow::Borrowed(baslik.mesaj),
            baglam: baslik.baglam,
            govde: Cow::Borrowed(baslik.govde),
            devam_satirlari: Vec::new(),
            json: false,
            json_istisna: None,
            json_kullanici: None,
            gizli_metin: "",
            istisna_metni: false,
            bozuk: false,
            hata_durumu: None,
            yigin: Yigin::Yok,
        }
    }

    /// Laravel'in yazmadığı bir logun satırı, devam satırları olmadan.
    fn genelden(genel: GenelKayit<'a>) -> Kayit<'a> {
        let govde = govde_siniri(genel.mesaj);
        let mut kayit = Kayit {
            zaman: genel.zaman,
            seviye: genel.seviye,
            mesaj: ilk_satir(&govde),
            baglam: "",
            govde,
            devam_satirlari: Vec::new(),
            json: true,
            json_istisna: genel.json_istisna,
            json_kullanici: genel.json_kullanici,
            gizli_metin: genel.gizli_metin,
            istisna_metni: false,
            bozuk: false,
            hata_durumu: genel.hata_durumu,
            yigin: genel.yigin.map_or(Yigin::Yok, Yigin::Metin),
        };
        kayit.istisna_metnine_bak();
        kayit
    }

    /// Kaydın zamanı, iç biçimde. İlk 19 karakteri her zaman takvimde var olan bir
    /// tarih-saattir (`2026-10-24 14:03:11` ya da `2026-10-24T14:03:11`);
    /// `datetime::is_record_time` bunu denetler.
    pub fn zaman(&self) -> &str {
        &self.zaman
    }

    pub fn seviye(&self) -> Seviye {
        self.seviye
    }

    /// Kayıt bozuk bir JSON satırı mı? Böyle bir satır ancak bir JSON kaydından sonra tanınır ve
    /// zamanı onunkidir: yalnızca kendi satırından yeniden okunamaz.
    pub fn bozuk(&self) -> bool {
        self.bozuk
    }

    /// Bağlam JSON'u olmadan mesajın kendisi; en fazla `MESAJ_SINIRI` bayt.
    ///
    /// Dönen metin kayda bağlıdır (`&self` kadar yaşar), satıra değil: JSON satırındaki kaçışlı
    /// bir mesajın çözülmüş hali yalnızca kayıtta vardır.
    pub fn mesaj(&self) -> &str {
        bayt_siniri(&self.mesaj, MESAJ_SINIRI)
    }

    /// Başlık satırında mesajdan sonra gelen bağlam: `{"exception":"[object] (...`
    /// Bağlam yoksa boş metin.
    pub fn baglam(&self) -> &'a str {
        self.baglam
    }

    /// Kaydın, mesajından başka, adıyla yazılmış gizli değerlerin aranacağı metni (`ogrenme`): bağlamı
    /// ya da JSON satırının kendisi. Çoğu kayıtta boştur.
    #[inline]
    pub fn gizli_aranacak(&self) -> &str {
        // Yalnızca istisna olan, satırın sonunda da bitmeyen bir bağlam: metni kaydın mesajındadır
        let yalniz_istisna = || {
            self.baglam.starts_with("{\"exception\":")
                && !self.baglam.trim_ascii_end().ends_with(['}', ']'])
        };
        if self.json {
            self.gizli_metin
        } else if yalniz_istisna() {
            ""
        } else {
            self.baglam
        }
    }

    /// Başlıktan sonra gelen satırlar.
    ///
    /// Dönen dilim kayda aittir (`&self` kadar yaşar); içindeki metinler ise satırlara
    /// (`'a` kadar yaşar).
    pub fn devam_satirlari(&self) -> &[&'a str] {
        &self.devam_satirlari
    }

    /// Kayıt bir JSON satırıysa ve bağlamında bir istisna varsa o istisna: Monolog onu bir
    /// nesne olarak yazar (`class`, `message`, `file`, belki `trace` ve `previous`).
    pub fn json_istisna(&self) -> Option<&Deger<'a>> {
        self.json_istisna.as_ref()
    }

    /// Bağlamda (`userId`, `user_id`) ya da Monolog'un `extra`sında yazan kullanıcı numarasının
    /// özeti (`distinct::hash`). Kayıt Laravel'in değilse None.
    #[inline]
    pub fn kullanici(&self) -> Option<u64> {
        if self.json {
            self.json_kullanici
        } else if self.baglam.is_empty() {
            // Kayıtların çoğu
            None
        } else {
            self.metindeki_kullanici()
        }
    }

    #[inline(never)]
    fn metindeki_kullanici(&self) -> Option<u64> {
        // Yığın izi alt satırlardaysa `extra` sonuncusunun sonundadır: `"} {"user_id":7}`
        let ek = || self.devam_satirlari.last()?.strip_prefix("\"} ");
        json_okuyucu::metindeki_kullanici(self.baglam)
            .or_else(|| json_okuyucu::metindeki_kullanici(ek()?))
            .map(distinct::hash)
    }

    /// Kayıt bir erişim logundansa ve sunucunun yanıtı bir hataysa durumu: 404, 500.
    pub fn hata_durumu(&self) -> Option<u16> {
        self.hata_durumu
    }

    /// Kaydın yığın izi başka bir dilinse (Java, Python, .NET) istisnası.
    pub fn yabanci_istisna(&self) -> Option<YabanciIstisna<'_>> {
        match &self.yigin {
            Yigin::Yok => None,
            Yigin::DevamSatirlarinda => {
                yigin_izi::ayristir(&self.govde, self.devam_satirlari.iter().copied())
            }
            Yigin::Metin(metin) => yigin_izi::ayristir(&self.govde, metin.lines()),
        }
    }

    /// Mesaj PHP'nin istisna metniyse (`Log::error($e)`) en dıştaki istisna.
    pub fn istisna_metni(&self) -> Option<IstisnaMetni<'_>> {
        if !self.istisna_metni {
            return None;
        }
        if self.json {
            istisna_metni::ayristir(self.govde.lines())
        } else {
            istisna_metni::ayristir(
                iter::once(&*self.govde).chain(self.devam_satirlari.iter().copied()),
            )
        }
    }

    /// Mesaj PHP'nin istisna metniyse kaydın mesajını istisnanın mesajı yapar. Metin
    /// biçiminde istisna metni devam satırlarına uzanır: kayıt tamamlanınca çağrılır.
    fn istisna_metnine_bak(&mut self) {
        let mesaj = match &self.govde {
            // Metin biçiminde istisna metni en az bir devam satırına (`Stack trace:`) uzanır
            Cow::Borrowed(_) if !self.json && self.devam_satirlari.is_empty() => return,
            Cow::Borrowed(govde) if !self.json => {
                // Satırlardan ödünç alınan parçalar kayda değil satırlara bağlıdır (`'a`)
                let govde: &'a str = govde;
                let Some(metin) = istisna_metni::ayristir(
                    iter::once(govde).chain(self.devam_satirlari.iter().copied()),
                ) else {
                    return;
                };
                if metin.aciklama.is_empty() {
                    Cow::Borrowed(metin.mesaj.trim())
                } else {
                    Cow::Owned(metin.kayit_mesaji())
                }
            }
            // JSON satırı: istisna metni mesajın tamamındadır
            govde => match istisna_metni::ayristir(govde.lines()) {
                Some(metin) => Cow::Owned(metin.kayit_mesaji()),
                None => return,
            },
        };
        self.mesaj = mesaj;
        self.istisna_metni = true;
    }
}

/// Metni alt satırlarda olan bir kaydın gövdesini tamamlar (`GenelKayit::metin_altta`).
fn alttaki_metni_al(govde: &mut String, satirlar: &[&str]) {
    if yigin_izi::etiketsiz(govde).is_empty() {
        // Rails: `[istek-no] Sinif (mesaj):`, yığın izi onun altında
        let metin = satirlar
            .iter()
            .map(|satir| yigin_izi::etiketsiz(satir))
            .find(|satir| !satir.is_empty());
        if let Some(metin) = metin {
            govde.clear();
            govde.push_str(yigin_izi::rails_basligi(metin).map_or(metin, |(_, mesaj)| mesaj));
        }
    } else if let Some(metin) = satirlar
        .first()
        .and_then(|satir| satir.strip_prefix("      "))
    {
        // .NET metni altı boşluk içeriden yazar
        govde.push_str(": ");
        govde.push_str(metin.trim());
    }
}

/// Tamamlanan bir kaydın logdaki yeri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KayitBilgisi {
    /// Kaydın sıra numarası: logun kaçıncı kaydı olduğu, 0'dan başlayarak.
    pub sira: usize,
    /// Kaydın başlık satırının girdideki bayt konumu. Kayıt sonradan buradan yeniden okunabilir.
    pub konum: u64,
    /// Kayıt satırın kaçıncı parçasıdır (`satirin_parcalari`); satır tek parçaysa 0.
    pub parca: u32,
    /// Satırın geldiği bağlam: parçaların sınırları ve numaraları ona bağlıdır.
    pub baglam: Baglam,
}

/// Bir satırdan önce okunanların biçimi. Başlık olmayan bir satırın neyin parçası olduğunu
/// belirler: bir metin kaydının devamında JSON parçaları kaydın metnidir, bir JSON logunda
/// yarım kalmış kayıtlardır.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Baglam {
    /// Henüz kayıt okunmadı.
    #[default]
    Yok,
    Metin,
    Json,
    /// Laravel'in yazmadığı bir log (`genel_log`). Laravel'in ilk kaydından sonra oradaki
    /// biçimlere bir daha bakılmaz: benzer bir satır o kaydın metnidir.
    Genel,
}

impl Baglam {
    /// Laravel'in hiçbir kaydı okunmadı: satır Laravel'in yazmadığı bir logdan olabilir.
    fn genel_olabilir(self) -> bool {
        matches!(self, Baglam::Yok | Baglam::Genel)
    }

    /// Satırın başlığına bakıldıktan sonraki bağlam. Seviyesi tanınmayan ya da yarım kalmış bir
    /// başlık kayıt sayılmaz ama metin biçimindedir: ardındaki satırlar onun devamıdır.
    ///
    /// Laravel'in hiçbir kaydı okunmadıysa `[zaman] uygulama başladı` da öyle bir satırdır ama
    /// logun Laravel'in olduğunu göstermez: bağlam değişmez, yoksa başka bir programın kayıtları
    /// kaybolurdu. Onu ancak logun başındaki, Laravel'in biçiminde bir başlık gösterir.
    fn baslikla(self, bicim: &SatirBicimi, tanima: &Tanima<'_>, baslik_satiri: &str) -> Baglam {
        match tanima {
            Tanima::Baslik(_) | Tanima::TaninmayanSeviye => Baglam::Metin,
            Tanima::Degil if zamanla_baslar(baslik_satiri) => match self {
                Baglam::Genel if !bicim.desenli() => self,
                Baglam::Yok
                    if !bicim.desenli()
                        && (!laravel_bicimli(baslik_satiri)
                            || metin_logu::ayristir(baslik_satiri).is_some()) =>
                {
                    self
                }
                _ => Baglam::Metin,
            },
            Tanima::Degil => self,
        }
    }
}

/// Tamamlanan kayıtları alan taraf: özetin deposu ya da testlerde bir liste.
///
/// Kayıt ödünç verilir ve yalnızca bu çağrı boyunca yaşar: toplayıcı satırlarını bir sonraki
/// kayıt için yeniden kullanır. Saklanacak bir şey varsa alıcı onu kopyalamalıdır.
pub trait KayitAlici {
    fn kayit(&mut self, kayit: &Kayit<'_>, bilgi: KayitBilgisi);
}

/// Satırların nereye gittiği. Her satır tam olarak bir yere gider: bir kaydın başlığı, bir
/// kaydın devamı ya da hiçbir kayda ait olmayan bir yetim satır.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SatirSayilari {
    pub satir: usize,
    pub kayit: usize,
    pub devam: usize,
    /// İlk kayıttan önce gelen, hiçbir kayda ait olmayan satırlar. Dosya bir kaydın ortasından
    /// başlıyorsa olur (ör. log dosyası döndürüldüğünde).
    pub yetim: usize,
    /// `--desen`'e ve zamana uyduğu halde seviyesi tanınmadığı için kayıt sayılmayan satırlar.
    /// Ayrı bir yer değildir: bu satırlar da yukarıdakiler gibi bir kaydın devamı ya da yetim
    /// sayılır. Kullanıcı uyarılsın diye ayrıca sayılır.
    pub taninmayan_seviye: usize,
    /// Başka bir programın kaydına benzeyen ama Laravel'in bir satırının ardından geldiği için
    /// kayıt sayılmayan satırlar. Yalnızca log karışıksa (`KayitToplayici::karisik`) sayılır; bu
    /// da ayrı bir yer değildir, kullanıcı uyarılsın diye ayrıca sayılır.
    pub baska_bicim: usize,
}

/// Bir kaydın saklanan devam satırlarının toplam boyu en fazla bu kadar bayt (256 MB) olabilir.
/// Sığmayan ilk satırdan sonrakiler sayılır ama saklanmaz: kaydın başı (istisnanın sınıfı ve
/// yeri, uygulama kodunun çerçeveleri) olduğu gibi kalır, sonundan bir kısım eksilir. Gerçek
/// kayıtlar bunun çok altındadır; sınır, sonu gelmeyen bir kaydın (bir döküm, bozuk bir dosya)
/// belleği doldurmasını önler.
const DEVAM_SINIRI: usize = 256 << 20;
/// Bir kaydın saklanan devam satırı sayısı da sınırlıdır (bir milyon): boş satırlar bayt
/// tutmaz, ama her satırın yeri ve kayıt tamamlanırken dilimi bellek tutar. PHP'nin en uzun
/// yığın izleri birkaç yüz satırdır.
const DEVAM_SATIR_SINIRI: usize = 1 << 20;

/// Bir başlık satırının ve bir JSON kaydının mesajının en fazla bu kadar baytı (1 MB) okunur ve
/// saklanır: toplayıcı başlık satırını kayıt tamamlanana kadar kopyalar, 256 MB'lık bir satır
/// belleği ikinci kez tutmasın. Kaydın bütün parçaları satırın başındadır (zaman, seviye,
/// mesaj ve bağlamın başı); istisnanın yığın izi devam satırlarındadır.
pub const BASLIK_SINIRI: usize = 1 << 20;

/// Bir mesajın en fazla bu kadar baytı (64 KB) maskelenir, kümelenir ve örnek olarak saklanır.
/// Satırlar 256 MB'a kadar okunur, ama yüz megabaytlık bir mesajın maskelenmiş kopyaları ve
/// Drain'in belirteçleri gigabaytlar tutardı. Gerçek mesajlar bunun çok altındadır; daha
/// uzunları, ilk 64 KB'ları aynıysa aynı mesaj sayılır.
pub const MESAJ_SINIRI: usize = MESSAGE_LIMIT;

/// Metnin en fazla `sinir` baytlık başı; bir karakter ortadan bölünmez.
pub fn bayt_siniri(metin: &str, sinir: usize) -> &str {
    if metin.len() <= sinir {
        return metin;
    }
    let mut son = sinir;
    while !metin.is_char_boundary(son) {
        son -= 1;
    }
    &metin[..son]
}

/// Satırları teker teker alıp kayıtlara toplar.
///
/// Başlık satırı ya da bir JSON kaydı yeni bir kayıt başlatır; sonraki satırlar bir sonraki
/// kayda kadar o kayda eklenir. Toplanmakta olan kayıt yeni bir kayıt başlayınca ya da `bitir`
/// çağrılınca tamamlanır ve alıcıya verilir.
///
/// Bir JSON kaydından sonra gelen, bir Monolog satırı gibi başlayan ama geçerli JSON olmayan
/// satır yarım yazılmış bir kayıttır ve kendi kaydı olur: mesajı satırın kendisi, zamanı önceki
/// kaydınki, seviyesi okunabiliyorsa satırdakidir (`bozuk_satirin_seviyesi`). Bir metin
/// kaydından sonra gelen aynı satır devam satırıdır: Laravel'in HTTP istemcisi hata mesajına
/// yanıtın gövdesini kısaltarak ekler, o da böyle başlayabilir. Girdinin ilk JSON kaydından önce
/// gelirse zamanı bilinemez, kayıt olmaz.
///
/// Yarım satırın satır sonu da yazılmamıştır: ondan sonraki kayıt aynı satıra yapışır. Böyle bir
/// satır parçalarına ayrılır, içindeki tam kayıtlar kaybolmaz (`satirin_parcalari`).
///
/// Bazı Windows araçları dosyanın başına bir UTF-8 BOM'u (U+FEFF) yazar. Atılmazsa satır `[`
/// ile başlamaz ve kayıt bir önceki kaydın devam satırı sayılır. BOM her satırın başında
/// atılır: birden çok dosya birleştirildiğinde (`cat a.log b.log | veylog -`) her dosyanın
/// BOM'u kendi ilk satırındadır. Satır başındaki NUL baytları da atılır: `logrotate` dosyayı
/// `copytruncate` ile boşaltınca eski konumundan yazmayı sürdüren süreç başta NUL'dan bir boşluk
/// bırakır, elektrik kesintisi de dosyanın sonunda.
#[derive(Debug, Default)]
pub struct KayitToplayici {
    /// Satırların biçimi: hangi satır bir kaydı başlatır.
    bicim: SatirBicimi,
    bekleyen: Bekleyen,
    /// Toplanmakta olan metin kaydının başlık satırı.
    baslik: String,
    /// Son kaydın biçimi. Bekleyen kayıt verildikten sonra da bilinir: canlı izlemede kayıt
    /// sessizlikte tamamlanır.
    baglam: Baglam,
    /// İşlenen satırın geldiği bağlam.
    satir_baglami: Baglam,
    /// Laravel'in ilk kaydından önce başka bir programın bir kaydı ya da seviyesi tanınmayan bir
    /// Laravel başlığı okundu: benzer bir satırın kimin olduğu artık kesin değildir.
    karisik: bool,
    /// Son JSON kaydının zamanı ve toplanmakta olanın çözülmüş mesajının tamamı.
    json_zaman: String,
    json_govde: String,
    /// Toplanmakta olanın `Kayit::gizli_metin`i.
    json_gizli: String,
    /// Toplanmakta olan genel kaydın (`Bekleyen::Genel`) zamanı ve mesajı.
    genel_zaman: String,
    genel_govde: String,
    genel_metni_altta: bool,
    /// `syslog::Ek`: bekleyen kayıt syslog'dansa etiketi ve bağlamı.
    genel_syslog: Option<(String, String)>,
    /// Toplanmakta olan kaydın devam satırları art arda ve her birinin bittiği yer. Tamponlar
    /// kayıttan kayda yeniden kullanılır; her satır için ayrı bir bellek ayrılmaz. Konumlar
    /// `u32`: devam satırları `DEVAM_SINIRI`'nı geçmez.
    devam: String,
    devam_sonlari: Vec<u32>,
    /// Kaydın bir devam satırı sınırlara sığmadı: sonrakiler de saklanmaz.
    devam_kesildi: bool,
    /// Devam satırlarının bayt ve satır sınırları; None ise (`Default`) `DEVAM_SINIRI` ve
    /// `DEVAM_SATIR_SINIRI`. Testlerde daha küçük sınırlar verilir.
    sinirlar: Option<(usize, usize)>,
    bloklar: Bloklar,
    /// Canlı izlemede log yalnızca saat mi yazıyor? Bunu ilk kayıt belirler.
    canli: Canli,
    sayilar: SatirSayilari,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Canli {
    /// Canlı izlenmiyor ya da log yalnızca saat yazmıyor.
    #[default]
    Degil,
    /// Henüz bir kayıt görülmedi.
    Belirsiz,
    Saatli,
}

/// Toplanmakta olan kayıt.
#[derive(Debug, Default)]
enum Bekleyen {
    #[default]
    Yok,
    /// Metin biçiminde bir kayıt; başlık satırı `baslik`ta, parçalarının yerleri burada. Kayıt
    /// tamamlanınca başlık bunlardan kurulur; satır yeniden ayrıştırılmaz.
    Metin(KayitBilgisi, BaslikYeri),
    /// İstisnası olmayan bir JSON kaydı; alanları `json_*`'da. Devam satırları beklenir:
    /// istisna onlarda olabilir.
    /// Sonuncusu kullanıcısının özeti.
    Json(KayitBilgisi, Seviye, Option<u64>),
    /// Laravel'in yazmadığı, yığın izi devam satırlarında olabilen bir kayıt; alanları
    /// `genel_*`'da.
    Genel(KayitBilgisi, Seviye),
    /// İstisnalı ya da bozuk bir JSON kaydı ya da tek satırlık bir genel kayıt. Gereken her şey satırındaydı; satır gelir
    /// gelmez alıcıya verildi. Devam satırları yalnızca sayılır.
    Verildi,
}

impl KayitToplayici {
    /// Satırları verilen biçimde okuyan bir toplayıcı. `KayitToplayici::default()` Laravel'in
    /// biçimini okur.
    pub fn new(bicim: SatirBicimi) -> Self {
        KayitToplayici {
            bicim,
            ..KayitToplayici::default()
        }
    }

    /// Okumaya girdinin ortasından, bir satırın başından başlayan bir toplayıcı. `zaman`: bağlam
    /// JSON'sa önceki JSON kaydının zamanı.
    pub fn ortadan(bicim: SatirBicimi, baglam: Baglam, zaman: &str) -> Self {
        KayitToplayici {
            baglam,
            json_zaman: zaman.to_owned(),
            ..KayitToplayici::new(bicim)
        }
    }

    /// Yeni bir girdi başlıyor (döndürülen dosya): bozuk bir satır önceki girdinin kaydına
    /// bağlanmaz.
    pub fn yeni_girdi(&mut self) {
        self.baglam = Baglam::Yok;
        self.karisik = false;
    }

    /// Log karışık mı (`karisik`)?
    pub fn karisik(&self) -> bool {
        self.karisik
    }

    /// Ortadan başlayan bir okuma için: önceki satırlarda log karışık mıydı?
    pub fn karisik_say(&mut self, karisik: bool) {
        self.karisik = karisik;
    }

    /// Girdi canlı izleniyor ve şimdi başlıyor. `gunler`: yalnızca saat yazıyorsa, şimdiye kadar
    /// yazılmış satırlarının günleri (`saatli`).
    pub fn canli(&mut self, gunler: Option<Gunler>) {
        if self.bicim.desenli() {
            return;
        }
        self.canli = match gunler {
            Some(_) => Canli::Saatli,
            None => Canli::Belirsiz,
        };
        self.bicim = self.bicim.gunlu(Arc::new(gunler.unwrap_or_default()));
    }

    /// Canlı izlenen bir logun satırı, işlenmeden önce: yalnızca saat yazıyorsa günü saklanır.
    #[inline(never)]
    fn canli_satir(&mut self, satir: &str, konum: u64) {
        if let (Some(simdi), Some(gunler)) = (self.bicim.tarih(), self.bicim.gunler_mut())
            && Arc::make_mut(gunler).canli_satir(satir, konum, simdi)
        {
            self.canli = Canli::Saatli;
        }
    }

    /// Son satırdan sonraki bağlam.
    pub fn baglam(&self) -> Baglam {
        self.baglam
    }

    /// Satırların şimdiki biçimi.
    pub fn bicim(&self) -> &SatirBicimi {
        &self.bicim
    }

    /// Canlı izlemede şu an: yılı yazmayan kayıtlar için (`syslog`).
    pub fn tarih_ver(&mut self, simdi: DateTime) {
        self.bicim = self.bicim.tarihli(simdi);
    }

    /// Satır sonu gelmemiş bu satır yazılmakta olan bir JSON kaydının ortasında mı kesiliyor?
    /// Canlı izlemede devamı gelebilir. Laravel'in yazmadığı bir logda her satır ayrı bir kayıttır:
    /// sonu gelmemiş her satır yarım olabilir.
    pub fn yarim_json_mu(&self, satir: &str) -> bool {
        let satir = satir_basi(satir);
        let genel = match self.baglam {
            Baglam::Genel => true,
            Baglam::Yok => satir.starts_with('{') && json_okuyucu::onek(satir) == Onek::Yarim,
            Baglam::Metin | Baglam::Json => false,
        };
        if genel && !self.bicim.desenli() {
            return true;
        }
        let baslik_satiri = bayt_siniri(satir, BASLIK_SINIRI);
        let tanima = self.bicim.tani(baslik_satiri);
        if matches!(tanima, Tanima::Baslik(_)) {
            return false;
        }
        // İlk kayıttan önce de satırın sonunda bir JSON kaydı başlamış olabilir
        let baglam = match self.baglam.baslikla(&self.bicim, &tanima, baslik_satiri) {
            Baglam::Yok => Baglam::Json,
            baglam => baglam,
        };
        let mut son = None;
        satirin_parcalari(satir, baglam, |_, parca| {
            son = match parca {
                Parca::Kayit(_) => None,
                Parca::Diger(metin) => Some(metin),
            };
        });
        son.is_some_and(|parca| {
            (baglam == Baglam::Json || parca.starts_with('{')) && json_ortasinda_mi(parca)
        })
    }

    /// Satırlara yayılmış bir JSON nesnesinin ya da iki satırlık bir kaydın ortasında mı?
    pub fn blok_acik(&self) -> bool {
        self.bloklar.acik.is_some() || self.bloklar.iki_satir.is_some()
    }

    /// Toplanmakta olan kayıt bir metin kaydı mı? Ardından gelen satırlar onun devamı olabilir.
    pub fn metin_bekliyor(&self) -> bool {
        matches!(self.bekleyen, Bekleyen::Metin(..) | Bekleyen::Genel(..))
    }

    /// Bir satırı işler. `konum`: satırın girdideki bayt konumu.
    pub fn satir<A: KayitAlici + ?Sized>(&mut self, satir: &str, konum: u64, alici: &mut A) {
        // Her şeyden önce: bundan sonra satır bölünür, kesilir, saklanır
        if self.bicim.gizli().is_some() {
            let gizlenmis = self.bicim.gizle(satir).into_owned();
            return self.gizlenmis_satir(&gizlenmis, konum, alici);
        }
        self.gizlenmis_satir(satir, konum, alici);
    }

    /// Gizlenecek değeri kalmamış bir satırı işler. Seçenek verilmediyse satır buraya olduğu gibi gelir:
    /// her satırın geçtiği bu yolda gizleme hiçbir iş bırakmaz.
    fn gizlenmis_satir<A: KayitAlici + ?Sized>(&mut self, satir: &str, konum: u64, alici: &mut A) {
        self.sayilar.satir += 1;
        let satir = satir_basi(satir);
        if self.canli != Canli::Degil {
            // İlk kaydı tarihli bir logdaki saatli bir satır, bir kaydın metnidir
            if self.canli == Canli::Belirsiz && self.baglam != Baglam::Yok {
                self.canli = Canli::Degil;
                self.bicim = self.bicim.gunsuz();
            } else {
                self.canli_satir(satir, konum);
            }
        }
        let baslik_satiri = bayt_siniri(satir, BASLIK_SINIRI);
        let tanima = self.bicim.tani(baslik_satiri);
        let onceki = self.baglam;
        self.baglam = onceki.baslikla(&self.bicim, &tanima, baslik_satiri);
        self.satir_baglami = self.baglam;
        match tanima {
            Tanima::Baslik(baslik) => {
                let yer = baslik.yeri(baslik_satiri);
                self.bitir(alici);
                let bilgi = self.yeni_kayit(konum, 0);
                self.baslik.clear();
                self.baslik.push_str(baslik_satiri);
                self.bekleyen = Bekleyen::Metin(bilgi, yer);
                return;
            }
            Tanima::TaninmayanSeviye => self.sayilar.taninmayan_seviye += 1,
            Tanima::Degil if self.baglam.genel_olabilir() => {
                if self.genel_satir(satir, konum, alici) {
                    return;
                }
            }
            Tanima::Degil if self.karisik => self.baska_bicime_bak(satir, konum),
            Tanima::Degil => self.karisik = onceki == Baglam::Yok && !self.bicim.desenli(),
        }
        satirin_parcalari(satir, self.baglam, |no, parca| match parca {
            Parca::Kayit(kayit) => self.json_kaydi(&kayit, konum, no, alici),
            Parca::Diger(metin) => self.diger_parca(metin, konum, no, alici),
        });
    }

    /// Karışık bir logda Laravel'in satırlarının ardından gelen satır: onun devamıdır, ama başka
    /// bir programın kaydına benziyorsa sessizce geçilmez.
    #[inline(never)]
    fn baska_bicime_bak(&mut self, satir: &str, konum: u64) {
        if genel_kayit(&self.bicim, satir, konum, monolog_gibi(satir)).is_some() {
            self.sayilar.baska_bicim += 1;
        }
    }

    /// Laravel'in yazmadığı bir logun satırı (`genel_kayit`); değilse false. Laravel'in
    /// loglarında hiç çağrılmaz, `satir`ın içine yerleştirilirse onu yavaşlatır.
    #[inline(never)]
    fn genel_satir<A: KayitAlici + ?Sized>(
        &mut self,
        satir: &str,
        konum: u64,
        alici: &mut A,
    ) -> bool {
        if self.bicim.desenli() {
            return false;
        }
        // Dışarı alınırlar: olaylar `self`i değiştirir
        let mut bloklar = mem::take(&mut self.bloklar);
        let bicim = mem::take(&mut self.bicim);
        let baglam = self.satir_baglami;
        let islendi = bloklar.satir(&bicim, satir, konum, baglam, |olay| {
            self.genel_olay(olay, alici);
        });
        self.bloklar = bloklar;
        self.bicim = bicim;
        islendi
    }

    fn genel_olay<A: KayitAlici + ?Sized>(&mut self, olay: GenelOlay<'_>, alici: &mut A) {
        match olay {
            GenelOlay::Kayit(kayit, yer, devam) => {
                self.bitir(alici);
                self.satir_baglami = yer.baglam;
                let bilgi = self.yeni_kayit(yer.konum, yer.parca);
                self.baglam = Baglam::Genel;
                self.karisik = true;
                self.sayilar.taninmayan_seviye += usize::from(kayit.taninmayan_seviye);
                self.sayilar.devam += devam;
                if kayit.devamli {
                    self.genel_zaman.clear();
                    self.genel_zaman.push_str(&kayit.zaman);
                    self.genel_govde.clear();
                    self.genel_govde.push_str(&kayit.mesaj);
                    self.genel_metni_altta = kayit.metin_altta;
                    self.genel_syslog = kayit
                        .syslog
                        .map(|ek| (ek.etiket.to_owned(), ek.kalan.into_owned()));
                    self.bekleyen = Bekleyen::Genel(bilgi, kayit.seviye);
                } else {
                    alici.kayit(&Kayit::genelden(kayit), bilgi);
                    self.bekleyen = Bekleyen::Verildi;
                }
            }
            GenelOlay::Kayip(satir) if matches!(self.bekleyen, Bekleyen::Yok) => {
                self.sayilar.yetim += satir;
            }
            GenelOlay::Kayip(satir) => self.sayilar.devam += satir,
        }
    }

    /// Tam bir JSON kaydı.
    fn json_kaydi<A: KayitAlici + ?Sized>(
        &mut self,
        kayit: &Kayit<'_>,
        konum: u64,
        parca: u32,
        alici: &mut A,
    ) {
        self.bitir(alici);
        let bilgi = self.yeni_kayit(konum, parca);
        self.baglam = Baglam::Json;
        self.json_zaman.clear();
        self.json_zaman.push_str(&kayit.zaman);
        if kayit.json_istisna.is_some() {
            alici.kayit(kayit, bilgi);
            self.bekleyen = Bekleyen::Verildi;
        } else {
            self.json_govde.clear();
            self.json_govde.push_str(&kayit.govde);
            self.json_gizli.clear();
            self.json_gizli.push_str(kayit.gizli_metin);
            self.bekleyen = Bekleyen::Json(bilgi, kayit.seviye, kayit.json_kullanici);
        }
    }

    /// Tam bir kayıt olmayan satır ya da satır parçası: bozuk bir JSON kaydı, bir devam satırı
    /// ya da yetim.
    fn diger_parca<A: KayitAlici + ?Sized>(
        &mut self,
        satir: &str,
        konum: u64,
        parca: u32,
        alici: &mut A,
    ) {
        if let Some(seviye) = (self.baglam == Baglam::Json)
            .then(|| bozuk_satirin_seviyesi(satir))
            .flatten()
        {
            self.bitir(alici);
            let bilgi = self.yeni_kayit(konum, parca);
            alici.kayit(&bozuk_kayit(satir, &self.json_zaman, seviye), bilgi);
            self.bekleyen = Bekleyen::Verildi;
        } else if matches!(self.bekleyen, Bekleyen::Yok) {
            self.sayilar.yetim += 1;
        } else {
            self.sayilar.devam += 1;
            if matches!(self.bekleyen, Bekleyen::Verildi) || self.devam_kesildi {
                return;
            }
            let (bayt_siniri, satir_siniri) =
                self.sinirlar.unwrap_or((DEVAM_SINIRI, DEVAM_SATIR_SINIRI));
            if self.devam.len() + satir.len() <= bayt_siniri
                && self.devam_sonlari.len() < satir_siniri
            {
                self.devam.push_str(satir);
                self.devam_sonlari
                    .push(u32::try_from(self.devam.len()).expect("devam satırları 4 GB'ı geçmez"));
            } else {
                self.devam_kesildi = true;
            }
        }
    }

    /// Devam satırlarını daha küçük sınırlarla saklayan bir toplayıcı (testler için).
    #[cfg(test)]
    fn sinirli(bayt_siniri: usize, satir_siniri: usize) -> Self {
        KayitToplayici {
            sinirlar: Some((bayt_siniri, satir_siniri)),
            ..KayitToplayici::default()
        }
    }

    /// Toplanmakta olan kaydı tamamlar ve alıcıya verir. Girdi bitince çağrılır; yeni bir kayıt
    /// başlayınca da kendiliğinden çağrılır.
    pub fn bitir<A: KayitAlici + ?Sized>(&mut self, alici: &mut A) {
        if let Some(kayip) = self.bloklar.birak() {
            self.genel_olay(GenelOlay::Kayip(kayip), alici);
        }
        // Ödünç alma kuralı: kayıt `self`in alanlarından ödünç alırken `self.bekleyen`
        // değiştirilemez; bu yüzden önce dışarı alınır
        let bekleyen = mem::take(&mut self.bekleyen);
        let mut bas = 0;
        // Devam satırları yalnızca alıcıya verilecek bir kayıt varsa dilimlenir
        let mut devam_satirlari = || -> Vec<&str> {
            self.devam_sonlari
                .iter()
                .map(|&son| {
                    let son = son as usize;
                    let satir = &self.devam[bas..son];
                    bas = son;
                    satir
                })
                .collect()
        };
        match bekleyen {
            Bekleyen::Metin(bilgi, yer) => {
                let mut kayit = Kayit::basliktan(yer.baslik(&self.baslik));
                kayit.devam_satirlari = devam_satirlari();
                kayit.istisna_metnine_bak();
                alici.kayit(&kayit, bilgi);
            }
            Bekleyen::Json(bilgi, seviye, json_kullanici) => {
                let mut kayit = Kayit {
                    zaman: Cow::Borrowed(&self.json_zaman),
                    seviye,
                    mesaj: ilk_satir(&Cow::Borrowed(&self.json_govde)),
                    baglam: "",
                    govde: Cow::Borrowed(&self.json_govde),
                    devam_satirlari: devam_satirlari(),
                    json: true,
                    json_istisna: None,
                    json_kullanici,
                    gizli_metin: &self.json_gizli,
                    istisna_metni: false,
                    bozuk: false,
                    hata_durumu: None,
                    yigin: Yigin::Yok,
                };
                kayit.istisna_metnine_bak();
                alici.kayit(&kayit, bilgi);
            }
            Bekleyen::Genel(bilgi, seviye) => {
                let mut devam_satirlari = devam_satirlari();
                let mut baglam = "";
                if let Some((etiket, kalan)) = &self.genel_syslog {
                    let mut satirlar = syslog::satirlari(kalan);
                    baglam = satirlar.next().unwrap_or("");
                    let ardindakiler = devam_satirlari.into_iter();
                    devam_satirlari = satirlar
                        .chain(ardindakiler.filter_map(|satir| syslog::devami(satir, etiket)))
                        .take(DEVAM_SATIR_SINIRI)
                        .collect();
                }
                if self.genel_metni_altta {
                    alttaki_metni_al(&mut self.genel_govde, &devam_satirlari);
                }
                let govde = Cow::Borrowed(bayt_siniri(&self.genel_govde, BASLIK_SINIRI));
                let mut kayit = Kayit {
                    zaman: Cow::Borrowed(&self.genel_zaman),
                    seviye,
                    mesaj: ilk_satir(&govde),
                    baglam,
                    govde,
                    devam_satirlari,
                    json: false,
                    json_istisna: None,
                    json_kullanici: None,
                    gizli_metin: "",
                    istisna_metni: false,
                    bozuk: false,
                    hata_durumu: None,
                    yigin: Yigin::DevamSatirlarinda,
                };
                kayit.istisna_metnine_bak();
                alici.kayit(&kayit, bilgi);
            }
            Bekleyen::Verildi | Bekleyen::Yok => {}
        }
        self.devam.clear();
        self.devam_sonlari.clear();
        self.devam_kesildi = false;
    }

    /// Şimdiye kadarki satır sayıları.
    pub fn sayilar(&self) -> SatirSayilari {
        self.sayilar
    }

    /// Toplanmakta olan, henüz alıcıya verilmemiş bir kayıt var mı? Canlı izlemede girdi bir
    /// süre sessiz kalınca böyle bir kayıt tamamlanmış sayılır (`bitir`).
    pub fn bekliyor(&self) -> bool {
        matches!(
            self.bekleyen,
            Bekleyen::Metin(..) | Bekleyen::Json(..) | Bekleyen::Genel(..)
        )
    }

    /// Yeni başlayan kaydın bilgisi: sıra numarası ve konumu.
    fn yeni_kayit(&mut self, konum: u64, parca: u32) -> KayitBilgisi {
        let bilgi = KayitBilgisi {
            sira: self.sayilar.kayit,
            konum,
            parca,
            baglam: self.satir_baglami,
        };
        self.sayilar.kayit += 1;
        bilgi
    }
}

/// Kayıtların yalnızca başlangıçlarına bakan tarayıcı: devam satırları toplanmaz.
///
/// Toplayıcıyla aynı kararı verir, bozuk JSON satırları dışında: onlar burada kayıt sayılmaz.
/// Zamanları önceki kaydınki olduğu için en yeni zamanı değiştirmezler.
pub struct BaslangicTarayici<'b> {
    bicim: &'b SatirBicimi,
    baglam: Baglam,
    bloklar: Bloklar,
}

impl<'b> BaslangicTarayici<'b> {
    pub fn new(bicim: &'b SatirBicimi) -> Self {
        BaslangicTarayici {
            bicim,
            baglam: Baglam::Yok,
            bloklar: Bloklar::default(),
        }
    }

    /// Şimdiye kadar Laravel'in bir kaydı görüldü mü?
    pub fn laravel_mi(&self) -> bool {
        !self.baglam.genel_olabilir()
    }

    /// Satırda başlayan tam kayıtlar (verilen biçimde bir başlık ya da JSON kayıtları) `alan`a
    /// verilir; devam satırları olmadan. Satır parçalara ayrılmadıysa en fazla bir kayıttır.
    ///
    /// Başlık satırının toplayıcıdaki gibi yalnızca ilk `BASLIK_SINIRI` baytına bakılır. Kaydın
    /// zamanı ve seviyesi kesindir; mesajı ise metin biçiminde PHP'nin istisna metniyse (o devam
    /// satırlarına uzanır) başlıktaki gibidir.
    /// `konum`: satırın girdideki bayt konumu.
    pub fn satir<'a>(&mut self, satir: &'a str, konum: u64, mut alan: impl FnMut(Kayit<'a>)) {
        let satir = satir_basi(satir);
        let baslik_satiri = bayt_siniri(satir, BASLIK_SINIRI);
        let tanima = self.bicim.tani(baslik_satiri);
        self.baglam = self.baglam.baslikla(self.bicim, &tanima, baslik_satiri);
        if let Tanima::Baslik(baslik) = tanima {
            alan(Kayit::basliktan(baslik));
            return;
        }
        if self.baglam.genel_olabilir() && !self.bicim.desenli() {
            let baglam = self.baglam;
            let islendi = self
                .bloklar
                .satir(self.bicim, satir, konum, baglam, |olay| {
                    if let GenelOlay::Kayit(kayit, ..) = olay {
                        self.baglam = Baglam::Genel;
                        // Kayıt bloğun metninden ödünç alıyor olabilir, satırdan değil
                        alan(Kayit::genelden(kayit.sahiplen()));
                    }
                });
            if islendi {
                return;
            }
        }
        satirin_parcalari(satir, self.baglam, |_, parca| {
            if let Parca::Kayit(kayit) = parca {
                self.baglam = Baglam::Json;
                alan(kayit);
            }
        });
    }
}

/// Laravel'in yazmadığı bir logun kayıtları (`genel_log`): toplayıcı ve ön tarama aynı kararı
/// versin diye ortaktır.
#[derive(Debug, Default)]
struct Bloklar {
    /// Satırlara yayılmış, henüz kapanmamış bir JSON nesnesi (`json_blok`) ve başladığı yer.
    acik: Option<(JsonBlok, BlokYeri)>,
    /// `java.util.logging`'in ikinci satırını bekleyen bir kaydı.
    iki_satir: Option<(IkiSatirinBasi, BlokYeri)>,
}

/// Bir kaydın başladığı yer: `KayitBilgisi`ndeki gibi.
#[derive(Debug, Clone, Copy)]
struct BlokYeri {
    konum: u64,
    /// Satırda ondan önce başlayan kayıt sayısı.
    parca: u32,
    baglam: Baglam,
    /// Satır önceki nesnenin son satırı olarak sayıldı mı: `}, {`
    sayildi: bool,
}

// Saklanmaz, yalnızca `al`a verilir: kutulamak her kayıtta bir ayırma olurdu
#[allow(clippy::large_enum_variant)]
enum GenelOlay<'k> {
    /// Bir kayıt ve başladığı satırdan sonra gelen satırlarının sayısı.
    Kayit(GenelKayit<'k>, BlokYeri, usize),
    /// Bir kayda ait çıkmayan bu kadar satır.
    Kayip(usize),
}

impl Bloklar {
    /// Bir satırı işler; kayıtlar ve bırakılan satırlar `al`a verilir. Satır burada
    /// sayılmadıysa false.
    ///
    /// Bir kayıt, başladığı satırın başından yeniden okunabilmelidir: satırın başında önceki
    /// nesnenin alanları varsa (`"a": 1}, {`) ardında başlayan nesneye bakılmaz.
    fn satir(
        &mut self,
        bicim: &SatirBicimi,
        satir: &str,
        konum: u64,
        baglam: Baglam,
        mut al: impl FnMut(GenelOlay<'_>),
    ) -> bool {
        let monolog_gibi = monolog_gibi(satir);
        let mut yeri = BlokYeri {
            konum,
            parca: 0,
            baglam,
            sayildi: false,
        };
        if let Some((basi, yer)) = self.iki_satir.take() {
            if let Some(kayit) = metin_logu::iki_satirin_sonu(basi, satir) {
                al(GenelOlay::Kayit(kayit, yer, 1));
                return true;
            }
            al(GenelOlay::Kayip(1));
        }
        let mut bas = 0;
        let durum = match &mut self.acik {
            Some((blok, _)) if !monolog_gibi => blok.besle(satir),
            _ => Durum::Gecersiz,
        };
        match (durum, self.acik.take()) {
            (Durum::Suruyor, Some((mut blok, yer))) => {
                blok.devam += 1;
                self.acik = Some((blok, yer));
                return true;
            }
            (Durum::Bitti(son), Some((mut blok, yer))) => {
                blok.devam += 1;
                match genel_log::json_satiri(blok.metin()) {
                    Some(kayit) => al(GenelOlay::Kayit(kayit, yer, blok.devam)),
                    None => al(GenelOlay::Kayip(kayip_satir(&blok, yer))),
                }
                yeri.sayildi = true;
                let kapanis = [']', '}', ',', ' ', '\t'];
                if !satir[..son].trim_start_matches(kapanis).is_empty() {
                    return true;
                }
                bas = son;
            }
            (_, acik) => {
                if let Some((blok, yer)) = acik {
                    al(GenelOlay::Kayip(kayip_satir(&blok, yer)));
                }
                if let Some(kayit) = genel_kayit(bicim, satir, konum, monolog_gibi) {
                    al(GenelOlay::Kayit(kayit, yeri, 0));
                    return true;
                }
                if let Some(basi) = metin_logu::iki_satirin_basi(satir) {
                    self.iki_satir = Some((basi, yeri));
                    return true;
                }
                if monolog_gibi {
                    return false;
                }
            }
        }
        while let Some(yer) = json_blok::nesne_basi(&satir[bas..]) {
            bas += yer;
            let mut blok = JsonBlok::default();
            match blok.besle(&satir[bas..]) {
                Durum::Bitti(son) => bas += son,
                Durum::Suruyor => {
                    self.acik = Some((blok, yeri));
                    return true;
                }
                Durum::Gecersiz => break,
            }
            if let Some(kayit) = genel_log::json_satiri(blok.metin()) {
                al(GenelOlay::Kayit(kayit, yeri, 0));
                yeri.parca += 1;
                yeri.sayildi = true;
            }
        }
        yeri.sayildi
    }

    /// Tamamlanmamış kaydı bırakır: kaç satırıydı.
    fn birak(&mut self) -> Option<usize> {
        if self.iki_satir.take().is_some() {
            return Some(1);
        }
        let (blok, yer) = self.acik.take()?;
        Some(kayip_satir(&blok, yer))
    }
}

/// Bırakılan bir nesnenin henüz sayılmamış satırları.
fn kayip_satir(blok: &JsonBlok, yer: BlokYeri) -> usize {
    blok.devam + usize::from(!yer.sayildi)
}

/// Monolog'un satırında da bir zaman ve bir mesaj vardır; o Laravel'in kaydıdır.
fn monolog_gibi(satir: &str) -> bool {
    satir.trim_start().starts_with('{') && kayit_alanlari_var(satir)
}

/// Satırın tamamı Laravel'in yazmadığı bir logun kaydıysa kayıt.
#[inline(never)]
fn genel_kayit<'a>(
    bicim: &SatirBicimi,
    satir: &'a str,
    konum: u64,
    monolog_gibi: bool,
) -> Option<GenelKayit<'a>> {
    let saatli = || bicim.gunler()?.ayristir(satir, konum, bicim.tarih()?);
    let genel = genel_log::ayristir(satir, bicim.tarih()).or_else(saatli)?;
    if monolog_gibi && json_satiri_ayristir(satir).is_some() {
        return None;
    }
    Some(genel)
}

/// Satır köşeli parantez içinde bir zamanla mı başlıyor: `[2026-10-24 14:03:11] ...`
fn zamanla_baslar(satir: &str) -> bool {
    satir
        .strip_prefix('[')
        .and_then(|geri| geri.split_once(']'))
        .is_some_and(|(zaman, _)| datetime::is_record_time(zaman))
}

/// Zamanla başlayan satır, seviyesi ne olursa olsun Laravel'in biçiminde mi:
/// `[2026-10-24 14:03:11] production.TRACE: ...`
fn laravel_bicimli(satir: &str) -> bool {
    let Some((baslik, mesaj)) = satir
        .split_once("] ")
        .and_then(|(_, kalan)| kalan.split_once(':'))
    else {
        return false;
    };
    (mesaj.is_empty() || mesaj.starts_with(' '))
        && baslik.rsplit_once('.').is_some_and(|(kanal, seviye)| {
            !kanal.is_empty()
                && !kanal.contains(char::is_whitespace)
                && !seviye.is_empty()
                && seviye.bytes().all(|bayt| bayt.is_ascii_uppercase())
        })
}

/// Satırın başındaki BOM, NUL ve okunamayan baytlar (`�`) atılmış hali. Yarım kalmış bir yazmadan
/// kalan bozuk baytların ardındaki kayıt, onlarsız başlıyormuş gibi okunur.
pub fn satir_basi(satir: &str) -> &str {
    satir.trim_start_matches(['\u{feff}', '\0', '\u{fffd}'])
}

/// Başlık olmayan bir satırın bir parçası.
enum Parca<'a> {
    /// Tam bir JSON kaydı.
    Kayit(Kayit<'a>),
    /// Geri kalan her şey.
    Diger(&'a str),
}

/// Monolog'un bir JSON satırının başı.
const JSON_BASI: &str = "{\"message\"";

/// Başlık olmayan bir satırı parçalarına ayırır ve sırayla, numaralarıyla `al`a verir.
///
/// Neredeyse her satır tek parçadır. Ama yarım kalan bir yazmanın satır sonu da eksiktir; süreç
/// (ya da başka bir süreç) sonraki kaydı aynı satıra yazar: `{"message":"yar{"message":"tam",...}`.
/// Satırdaki her tam kayıt bir parçadır; kalan kısımlar yarım kayıtlarına ayrılır
/// (`yarimlara_ayir`).
///
/// Bir metin kaydının devamında ise JSON alıntı olabilir (`Payload: {"message":...}`, bir yığın
/// izindeki değer): orada ancak satır bir Monolog satırı gibi başlıyorsa parçalanır. İlk
/// kayıttan önce de öyledir: girdi bir metin kaydının ortasından başlıyor olabilir (`tail`).
///
/// Parçaların sınırları yalnızca satıra ve geldiği bağlama bağlıdır: ikisini bilen, yeniden
/// okuyan taraf da aynı numaraları bulur.
fn satirin_parcalari<'a>(satir: &'a str, mut baglam: Baglam, mut al: impl FnMut(u32, Parca<'a>)) {
    if let Some(kayit) = json_satiri_ayristir(satir) {
        al(0, Parca::Kayit(kayit));
        return;
    }
    let mut no = 0;
    let mut ver = |parca| {
        al(no, parca);
        no += 1;
    };
    // Üç alan adından ilk bitenin son geçtiği yer: ondan sonra tam bir kayıt başlayamaz. Bir kez
    // aranır; her adımda yeniden aransa dev bir satır satırın karesi kadar sürerdi. Yığın izinin
    // her satırında bakılır, orada ilk ad da yoktur: öbürleri aranmaz
    let son_baslangic = ALAN_ADLARI.iter().try_fold(usize::MAX, |en_az, ad| {
        Some(en_az.min(son_konumu(satir, ad)?))
    });
    let mut kalan = satir;
    // Tam bir kaydın arandığı yer; `kalan`ın ondan önceki kısmı henüz verilmedi
    let mut bas = 0;
    // İç içe nesnelerin her biri baştan okunur; gerçek bir satırda birkaç taneyi geçmez.
    // Kayıt çıkmayan okumaların toplamı sınırlıdır: dev, iç içe bir satır dakikalar sürmesin
    let mut hak = satir.len().saturating_mul(8);
    while son_baslangic.is_some_and(|son| satir.len() - kalan.len() + bas <= son) {
        let (bulunan, okunan) = bastaki_json_kaydi(&kalan[bas..]);
        if let Some((kayit, son)) = bulunan {
            let onu = kalan[..bas].trim_end_matches(bosluk_mu);
            let ardi = kalan[bas + son..].trim_start_matches(bosluk_mu);
            if bas == 0 || yapisik_kayit_mi(onu, &kalan[bas..bas + son], ardi, baglam) {
                if !onu.is_empty() {
                    yarimlara_ayir(onu, baglam, |yarim| ver(Parca::Diger(yarim)));
                }
                ver(Parca::Kayit(kayit));
                baglam = Baglam::Json;
                kalan = ardi;
                bas = 0;
                continue;
            }
        }
        let Some(kalan_hak) = hak.checked_sub(okunan) else {
            break;
        };
        hak = kalan_hak;
        // Bakılan nesnenin kendi başı atlanır
        let atla = usize::from(kalan[bas..].starts_with('{'));
        match kalan[bas + atla..].find(JSON_BASI) {
            Some(yer) => bas += atla + yer,
            None => break,
        }
    }
    // Hiç kayıt bulunmadıysa satır boş da olsa verilir: o da bir satırdır
    if kalan.len() == satir.len() || !kalan.is_empty() {
        yarimlara_ayir(kalan, baglam, |yarim| ver(Parca::Diger(yarim)));
    }
}

/// Satırın ortasında bulunan tam nesne satıra yapışmış bir kayıt mı, yoksa oradaki bir metnin
/// ya da bozuk bir satırın bağlamındaki bir değer mi? `onu` ve `ardi`: önündeki ve ardındaki
/// metin.
///
/// Onu kapsayan nesne ardından sürüyorsa değerdir. Bir değerin yerindeyse ya da önündeki metin
/// bir JSON satırının başı değilse ancak Monolog'un her kayda yazdığı kanal adı varsa kayıttır.
/// Bir JSON logu değilse önündeki metin, ne kadar kısa kesilmiş olursa olsun, bir Monolog
/// satırının başı olmalıdır; bir metin kaydının devamında bir değerin yerindeki nesne kayıt
/// sayılmaz.
fn yapisik_kayit_mi(onu: &str, nesne: &str, ardi: &str, baglam: Baglam) -> bool {
    let yarim_satir =
        || onu.starts_with(JSON_BASI) || (!onu.is_empty() && JSON_BASI.starts_with(onu));
    !ardi.starts_with([',', '}', ']'])
        && match baglam {
            Baglam::Json => true,
            Baglam::Yok | Baglam::Genel => yarim_satir(),
            Baglam::Metin => yarim_satir() && !deger_bekliyor(onu),
        }
        && (onu.starts_with('{') && !deger_bekliyor(onu) || nesne.contains("\"channel\""))
}

/// Yarım bir JSON metni bir değerin ya da ögenin beklendiği yerde mi bitiyor?
fn deger_bekliyor(metin: &str) -> bool {
    metin.ends_with([':', '[', ','])
}

/// Bir JSON logunda, içinde tam kayıt olmayan bir JSON metnini art arda yarım kalmış kayıtlarına
/// ayırır: `{"message":"bir{"message":"iki` iki parçadır. Bir değerin yerindeki nesne
/// (`"errors":[{"message":...`) ayrılmaz; tam o yerde kesilmiş bir kayda yapışan ikinci yarım
/// kayıt da ondan ayırt edilemez.
///
/// Başka bir metin tek parçadır: `Response: {"message":"The given data (truncated...)` bir
/// kaydın metnidir, ona yapışmış yarım bir kayıttan ayırt edilemez.
fn yarimlara_ayir<'a>(metin: &'a str, baglam: Baglam, mut al: impl FnMut(&'a str)) {
    let mut kalan = metin.trim_end_matches('\0');
    if baglam != Baglam::Json || !kalan.starts_with('{') {
        al(kalan);
        return;
    }
    let mut bas = 1;
    while let Some(yer) = kalan[bas..].find(JSON_BASI) {
        let onu = kalan[..bas + yer].trim_end_matches(bosluk_mu);
        if deger_bekliyor(onu) {
            bas += yer + 1;
        } else {
            al(onu);
            kalan = &kalan[bas + yer..];
            bas = 1;
        }
    }
    al(kalan);
}

/// Metin bir Monolog satırının ortasında mı bitiyor: ya son baytları böyle bir satırın başı
/// (`...{"mess`) ya da içinde başlayan bir satır bir yanlışlık olmadan, bitmeden kesiliyor.
/// Başlayan her satıra bakılır: sonuncusu, yarım bir satırın değer beklenen yerine yapışmış
/// olabilir (`{"message":"bir",{"message":"iki`).
fn json_ortasinda_mi(metin: &str) -> bool {
    if (1..JSON_BASI.len()).any(|son| metin.ends_with(&JSON_BASI[..son])) {
        return true;
    }
    let metin = yarim_sozcuksuz(metin);
    // `satirin_parcalari`ndaki gibi: dev, iç içe bir satır satırın karesi kadar sürmesin
    let mut hak = metin.len().saturating_mul(8);
    let mut bas = 0;
    while let Some(yer) = metin[bas..].find(JSON_BASI) {
        bas += yer;
        let (onek, okunan) = json_okuyucu::onek_oku(&metin[bas..]);
        if onek == Onek::Yarim {
            return true;
        }
        let Some(kalan_hak) = hak.checked_sub(okunan) else {
            break;
        };
        hak = kalan_hak;
        bas += 1;
    }
    false
}

/// Ortasında kesilmiş bir sabitle (`:tru`) ya da kaçışla (`\u00`) biten metnin ondan önceki kısmı:
/// okuyucu bunlarla biten metne yarım değil geçersiz der.
fn yarim_sozcuksuz(metin: &str) -> &str {
    let harfsiz = metin.trim_end_matches(|harf: char| harf.is_ascii_lowercase());
    let sabit = &metin[harfsiz.len()..];
    if deger_bekliyor(harfsiz)
        && ["true", "false", "null"]
            .iter()
            .any(|s| s.starts_with(sabit))
    {
        return harfsiz;
    }
    match metin.rfind("\\u") {
        Some(yer)
            if metin.len() - yer < 6
                && metin[yer + 2..]
                    .bytes()
                    .all(|bayt| bayt.is_ascii_hexdigit()) =>
        {
            &metin[..yer]
        }
        _ => metin,
    }
}

/// Parçaların arasında atılan karakterler: boşluklar, NUL ve BOM (satır sonu eksik bir dosyanın
/// ardına eklenen dosyanınki).
fn bosluk_mu(harf: char) -> bool {
    matches!(harf, '\0' | '\u{feff}') || harf.is_ascii_whitespace()
}

/// Metnin başında tam bir JSON kaydı varsa kayıt ve bittiği yer; ardından okunan bayt sayısı.
fn bastaki_json_kaydi(metin: &str) -> (Option<(Kayit<'_>, usize)>, usize) {
    if !metin.starts_with('{') {
        return (None, 0);
    }
    let (onek, okunan) = json_okuyucu::onek_oku(metin);
    let kayit = match onek {
        Onek::Tam(son) => json_satiri_ayristir(&metin[..son]).map(|kayit| (kayit, son)),
        Onek::Yarim | Onek::Gecersiz => None,
    };
    (kayit, okunan)
}

/// Bir JSON kaydında bulunması gereken üç alanın adı metinde geçiyor mu? Okumadan önce ucuz bir
/// ön eleme.
fn kayit_alanlari_var(metin: &str) -> bool {
    ALAN_ADLARI.iter().all(|ad| metin.contains(ad))
}

const ALAN_ADLARI: [&str; 3] = ["\"datetime\"", "\"level_name\"", "\"message\""];

/// Satır Monolog'un JSON biçiminde bir kayıtsa ondan yeni bir kayıt oluşturur.
///
/// Satır bir JSON nesnesi olmalı ve en az şu alanları taşımalıdır: `datetime` (geçerli bir
/// zaman), `level_name` (bilinen bir seviye) ve `message`. Biri eksikse satır kayıt değildir;
/// bir önceki kaydın devam satırı sayılır.
fn json_satiri_ayristir(satir: &str) -> Option<Kayit<'_>> {
    // Okumaya çalışmadan önce ucuz bir ön eleme: JSON kaydı `{` ile başlar ve üç alanın
    // adını taşır. Kaydın devam satırlarındaki JSON (bir HTTP yanıtının gövdesi) böylece hiç
    // ayrıştırılmaz.
    if !satir.starts_with('{') || !kayit_alanlari_var(satir) {
        return None;
    }
    let (deger, gizli) = json_okuyucu::kayit_oku(satir).ok()?;
    // Zaman kaçış içeremez (rakamlar, `-`, `:`, `T`, `+`); ham hali doğrudan denetlenir
    let zaman = deger.alan("datetime")?.ham_metin()?;
    if !datetime::is_record_time(zaman) {
        return None;
    }
    let seviye = Seviye::ayristir(deger.alan("level_name")?.ham_metin()?)?;
    let govde = govde_siniri(deger.alan("message")?.metin()?);
    let json_istisna = deger
        .alan("context")
        .and_then(|baglam| baglam.alan("exception"))
        .cloned();
    let json_kullanici = ["context", "extra"]
        .iter()
        .find_map(|ad| json_okuyucu::kullanici(deger.alan(ad)?))
        .map(distinct::hash);

    let mut kayit = Kayit {
        zaman: Cow::Borrowed(zaman),
        seviye,
        mesaj: ilk_satir(&govde),
        baglam: "",
        govde,
        devam_satirlari: Vec::new(),
        json: true,
        json_istisna,
        json_kullanici,
        gizli_metin: if gizli { satir } else { "" },
        istisna_metni: false,
        bozuk: false,
        hata_durumu: None,
        yigin: Yigin::Yok,
    };
    kayit.istisna_metnine_bak();
    Some(kayit)
}

/// Seviye, mesaj, istisna, kullanıcının özeti ve `Kayit::gizli_metin`.
type MonologKaydi<'a> = (
    Seviye,
    Cow<'a, str>,
    Option<Deger<'a>>,
    Option<u64>,
    &'a str,
);

/// Metnin tamamı Laravel'in JSON kaydıysa alanları (`syslog`).
pub fn monolog_jsonu(metin: &str) -> Option<MonologKaydi<'_>> {
    let kayit = json_satiri_ayristir(metin)?;
    Some((
        kayit.seviye,
        kayit.govde,
        kayit.json_istisna,
        kayit.json_kullanici,
        kayit.gizli_metin,
    ))
}

/// Metin Laravel'in yarım kalmış bir JSON kaydıysa seviyesi ve mesajı: syslog uzun satırları
/// keser. Mesajı, kendi dosyasındaki gibi, JSON'un başıdır.
pub fn yarim_monolog_jsonu(metin: &str) -> Option<(Seviye, &str)> {
    let yarim = metin.starts_with(JSON_BASI)
        && metin.contains("\"context\":")
        && matches!(json_okuyucu::onek(metin), Onek::Yarim);
    let seviye = yarim.then(|| bozuk_satirin_seviyesi(metin)).flatten()?;
    Some((seviye, bayt_siniri(metin, BOZUK_MESAJ_SINIRI)))
}

/// Mesajın tamamının en fazla `BASLIK_SINIRI` baytı.
fn govde_siniri(govde: Cow<'_, str>) -> Cow<'_, str> {
    match govde {
        Cow::Borrowed(govde) => Cow::Borrowed(bayt_siniri(govde, BASLIK_SINIRI)),
        Cow::Owned(govde) if govde.len() > BASLIK_SINIRI => {
            Cow::Owned(bayt_siniri(&govde, BASLIK_SINIRI).to_owned())
        }
        govde => govde,
    }
}

/// Satır bozuk bir Monolog satırıysa (onun gibi başlıyor ama geçerli JSON değil) seviyesi.
///
/// Sırasıyla: bozulan yerden önce okunabilen `level_name` ya da `level`; satırın sonu yerindeyse
/// (`}`) oradaki `level_name`; bağlamda bir istisna başlıyorsa ERROR, Laravel'in istisnaları
/// yazdığı seviye. Hiçbiri yoksa WARNING: seviyesi bilinmeyen bir satır DEBUG gibi gizlenmez,
/// ama hata da sayılmaz.
fn bozuk_satirin_seviyesi(satir: &str) -> Option<Seviye> {
    // En az `{"m`: tek başına `{` ya da `{"` başka bir şeyin de başı olabilir
    let kisa = satir.len() > 2 && JSON_BASI.starts_with(satir);
    if !kisa && !satir.starts_with(JSON_BASI) {
        return None;
    }
    let alanlar = json_okuyucu::bozuk_satir(satir)?;
    let ad = alanlar.alan("level_name").and_then(Deger::ham_metin);
    let sayi = match alanlar.alan("level") {
        Some(Deger::Sayi(sayi)) => Some(*sayi),
        _ => None,
    };
    let sondaki_ad = || {
        // Ardından Monolog'un sonraki alanı gelmeli: bağlamda da bu adda bir alan olabilir
        let (_, ardi) = satir
            .trim_end()
            .strip_suffix('}')?
            .rsplit_once("\"level_name\":\"")?;
        let (ad, ardi) = ardi.split_once('"')?;
        [",\"channel\":", ",\"datetime\":"]
            .iter()
            .any(|alan| ardi.starts_with(alan))
            .then_some(ad)
    };
    let istisnali = || satir.contains("\"exception\":{\"class\":\"");
    Some(
        ad.and_then(Seviye::ayristir)
            .or_else(|| sayi.and_then(Seviye::monolog_sayisindan))
            .or_else(|| sondaki_ad().and_then(Seviye::ayristir))
            .or_else(|| istisnali().then_some(Seviye::Error))
            .unwrap_or(Seviye::Warning),
    )
}

/// Bozuk bir JSON kaydının mesajının en fazla baytı. Mesaj burada bir cümle değil ham JSON'dur;
/// ötesi bağlamdır, her satırda başkadır ve kalıba bir şey katmaz.
const BOZUK_MESAJ_SINIRI: usize = DAMAGED_LIMIT;

/// Bozuk bir JSON satırının kaydı: mesajı satırın kendisidir.
fn bozuk_kayit<'a>(satir: &'a str, zaman: &'a str, seviye: Seviye) -> Kayit<'a> {
    let govde = Cow::Borrowed(bayt_siniri(satir, BOZUK_MESAJ_SINIRI));
    Kayit {
        zaman: Cow::Borrowed(zaman),
        seviye,
        mesaj: ilk_satir(&govde),
        baglam: "",
        govde,
        devam_satirlari: Vec::new(),
        json: true,
        json_istisna: None,
        json_kullanici: None,
        gizli_metin: "",
        istisna_metni: false,
        bozuk: true,
        hata_durumu: None,
        yigin: Yigin::Yok,
    }
}

/// Mesajın ilk satırı, baştaki ve sondaki boşluklar atılmış olarak. Metin biçiminde çok
/// satırlı bir mesajın da yalnızca ilk satırı başlıktadır; iki biçimde aynı mesaj böylece aynı
/// kalıba düşer.
fn ilk_satir<'a>(mesaj: &Cow<'a, str>) -> Cow<'a, str> {
    match mesaj {
        Cow::Borrowed(metin) => Cow::Borrowed(metin.lines().next().unwrap_or("").trim()),
        Cow::Owned(metin) => Cow::Owned(metin.lines().next().unwrap_or("").trim().to_owned()),
    }
}

/// Testlerde kayıtları toplamak için: her kaydın sahiplenilmiş bir kopyası.
#[cfg(test)]
pub mod deneme {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    pub struct ToplananKayit {
        pub zaman: String,
        pub seviye: Seviye,
        pub mesaj: String,
        pub baglam: String,
        pub devam: Vec<String>,
        pub json_istisnali: bool,
        pub bilgi: KayitBilgisi,
    }

    impl KayitAlici for Vec<ToplananKayit> {
        fn kayit(&mut self, kayit: &Kayit<'_>, bilgi: KayitBilgisi) {
            self.push(ToplananKayit {
                zaman: kayit.zaman().to_owned(),
                seviye: kayit.seviye(),
                mesaj: kayit.mesaj().to_owned(),
                baglam: kayit.baglam().to_owned(),
                devam: kayit
                    .devam_satirlari()
                    .iter()
                    .map(|satir| satir.to_string())
                    .collect(),
                json_istisnali: kayit.json_istisna().is_some(),
                bilgi,
            });
        }
    }

    /// Metni satır satır toplayıcıdan geçirir: kayıtlar ve satır sayıları.
    pub fn topla(metin: &str) -> (Vec<ToplananKayit>, SatirSayilari) {
        topla_bicimle(metin, SatirBicimi::default())
    }

    /// `topla` gibi, satırları verilen biçimde okuyarak.
    pub fn topla_bicimle(metin: &str, bicim: SatirBicimi) -> (Vec<ToplananKayit>, SatirSayilari) {
        let mut kayitlar = Vec::new();
        let mut toplayici = KayitToplayici::new(bicim);
        let mut konum = 0;
        // `split_inclusive`: satır sonları satırda kalır; konum onlarla birlikte ilerler
        for parca in metin.split_inclusive('\n') {
            let satir = parca
                .strip_suffix('\n')
                .map_or(parca, |satir| satir.strip_suffix('\r').unwrap_or(satir));
            toplayici.satir(satir, konum, &mut kayitlar);
            konum += parca.len() as u64;
        }
        toplayici.bitir(&mut kayitlar);
        (kayitlar, toplayici.sayilar())
    }
}

#[cfg(test)]
mod testler {
    use super::deneme::{ToplananKayit, topla, topla_bicimle};
    use super::*;
    use crate::time_format::TimeFormat;

    /// Satırda başlayan ilk tam kayıt.
    fn kayit_baslangici<'a>(bicim: &SatirBicimi, satir: &'a str) -> Option<Kayit<'a>> {
        let mut ilk = None;
        BaslangicTarayici::new(bicim).satir(satir, 0, |kayit| {
            ilk.get_or_insert(kayit);
        });
        ilk
    }

    /// Laravel'in biçimindeki bir başlık satırından kayıt, devam satırları olmadan.
    fn baslik_ayristir(satir: &str) -> Option<Kayit<'_>> {
        SatirBicimi::default().baslik(satir).map(Kayit::basliktan)
    }

    #[test]
    fn baslik_alanlarina_ayrilir() {
        let kayit = baslik_ayristir("[2026-10-24 14:03:11] production.ERROR: Saat 10:00 raporu");
        assert_eq!(
            kayit,
            Some(Kayit {
                zaman: Cow::Borrowed("2026-10-24 14:03:11"),
                seviye: Seviye::Error,
                mesaj: Cow::Borrowed("Saat 10:00 raporu"),
                baglam: "",
                govde: Cow::Borrowed("Saat 10:00 raporu"),
                devam_satirlari: vec![],
                json: false,
                json_istisna: None,
                json_kullanici: None,
                gizli_metin: "",
                istisna_metni: false,
                bozuk: false,
                hata_durumu: None,
                yigin: Yigin::Yok,
            })
        );
    }

    /// Laravel'in yazmadığı satırlar (`genel_log`).
    const GENEL: [&str; 9] = [
        r#"203.0.113.7 - - [24/Oct/2026:10:00:05 +0300] "GET /a/1?t=2 HTTP/1.1" 500 12 "-" "-""#,
        "2026/10/24 10:00:05 [error] 12#12: *5 a, client: 203.0.113.7",
        r#"{"time":"2026-10-24T10:00:05Z","level":"error","msg":"a"}"#,
        "2026-10-24T10:00:05+03:00 web1 app[7]: error: a",
        "2026-10-24 10:00:05,123 ERROR [main] com.magaza.Odeme - a",
        "[2026-10-24 10:00:05] [ERROR] a",
        "[24-Oct-2026 10:00:05 UTC] ERROR: a",
        "[Sat Oct 24 10:00:05 2026] [core:error] a",
        r#"time=2026-10-24T10:00:05Z level=error msg="a" b=1"#,
    ];

    #[test]
    fn laravelin_yazmadigi_satirlar_da_kayittir() {
        let (kayitlar, sayilar) = topla(&GENEL.join("\n"));
        assert_eq!((sayilar.kayit, sayilar.devam, sayilar.yetim), (9, 0, 0));
        assert!(kayitlar.iter().all(|kayit| kayit.seviye == Seviye::Error));
        assert_eq!(kayitlar[0].mesaj, "GET /a/1");
        // Kaydın ardındaki tanınmayan satır onun devamıdır, ilk kayıttan önceki yetimdir
        let (kayitlar, sayilar) = topla(&format!("önce\n{}\nsonra\n{0}", GENEL[2]));
        assert_eq!(kayitlar.len(), 2);
        assert_eq!((sayilar.devam, sayilar.yetim), (1, 1));
        // JSON'daki çok satırlı mesajın ilk satırı kullanılır
        let (kayitlar, _) = topla(r#"{"ts":1792836005,"msg":"ilk\nikinci"}"#);
        assert_eq!(kayitlar[0].mesaj, "ilk");
    }

    /// JSON nesneleri satırlara yayılabilir; her satır yine tam olarak bir yerde sayılır.
    #[test]
    fn satirlara_yayilmis_json_kayittir() {
        let nesne = |no| {
            format!(
                "{{\n  \"time\": 179283600{no},\n  \"level\": \"error\",\n  \"msg\": \"a{no}\"\n}}"
            )
        };
        let tek = |no| format!("{{\"time\":179283600{no},\"msg\":\"a{no}\"}}");
        let (bir, iki, uc) = (nesne(1), nesne(2), nesne(3));
        for (metin, kayit, devam, yetim) in [
            (format!("{bir}\n{iki}\n{uc}"), 3, 12, 0),
            (format!("[\n{bir},\n{iki},\n{uc}\n]"), 3, 13, 1),
            (
                format!("[\n{},\n{},\n{}\n]", tek(1), tek(2), tek(3)),
                3,
                1,
                1,
            ),
            // Yarım kalan nesne ardındakini yutmaz
            (format!("{bir}\n{{\n  \"time\": 1,\n{iki}\n{uc}"), 3, 14, 0),
            (
                format!("{{\n  \"time\": 1,\n{}\n{}\n{}", tek(1), tek(2), tek(3)),
                3,
                0,
                2,
            ),
            (format!("{bir}\n{iki}\n{uc}\n{{\n  \"time\": 1,"), 3, 14, 0),
            // Kayıt olmayan bir nesne
            (
                format!("{{\n\"a\": 1\n}}\n{bir}\n{{\n}}\n{iki}\n{uc}"),
                3,
                14,
                3,
            ),
        ] {
            let (kayitlar, sayilar) = topla(&metin);
            let mesajlar: Vec<_> = kayitlar.iter().map(|kayit| kayit.mesaj.as_str()).collect();
            assert_eq!(mesajlar, ["a1", "a2", "a3"], "{metin}");
            assert_eq!(
                (sayilar.kayit, sayilar.devam, sayilar.yetim),
                (kayit, devam, yetim),
                "{metin}"
            );
            assert_eq!(sayilar.satir, kayit + devam + yetim, "{metin}");
        }
        // Tek satırda bir dizi; bir nesnenin bittiği satırda sonrakinin başlaması
        let (kayitlar, _) = topla(&format!("[{},{},{}]", tek(1), tek(2), tek(3)));
        assert_eq!(kayitlar.len(), 3);
        let (kayitlar, _) = topla(&format!("[{bir}, {iki}, {uc}]"));
        assert_eq!(kayitlar.len(), 3);
    }

    /// Laravel'in JSON logu yarım bir satırla başlıyorsa kayıtları blok sanılmaz.
    #[test]
    fn yarim_monolog_satiri_ardindaki_kayitlari_yutmaz() {
        let tam = r#"{"message":"a","context":{},"level_name":"ERROR","datetime":"2026-10-24T10:00:01+00:00"}"#;
        for yarim in [
            "{",
            r#"{"message":"b","context":"#,
            r#"{"message":"b","context":["#,
        ] {
            let (kayitlar, sayilar) = topla(&format!("{yarim}\n{tam}\n{tam}"));
            assert_eq!((kayitlar.len(), sayilar.yetim), (2, 1), "{yarim}");
        }
        let metin = "[2026-10-24 10:00:01] local.ERROR: a";
        let (kayitlar, sayilar) = topla(&format!("{{\n\"a\": 1,\n{metin}\n{{\n}}"));
        assert_eq!((kayitlar.len(), sayilar.yetim, sayilar.devam), (1, 2, 2));
    }

    /// Bir Laravel kaydının ardındaki benzer satırlar onun metnidir: bir komutun çıktısı, bir
    /// isteğin gövdesi. Kullanıcı biçimi söylediyse de bakılmaz.
    #[test]
    fn laravel_logunda_genel_satirlar_kayit_degildir() {
        let metin = "[2026-10-24 10:00:01] local.ERROR: a";
        let json = r#"{"message":"a","level_name":"ERROR","datetime":"2026-10-24T10:00:01+00:00"}"#;
        for satir in GENEL {
            for baslik in [metin, json] {
                let (kayitlar, sayilar) = topla(&format!("{baslik}\n{satir}\n{satir}"));
                assert_eq!((kayitlar.len(), sayilar.devam), (1, 2), "{baslik}\n{satir}");
            }
            // Seviyesi tanınmayan bir başlık kayıt değildir ama log Laravel'indir
            let (kayitlar, _) = topla(&format!("[2026-10-24 10:00:01] local.X: a\n{satir}"));
            assert_eq!(kayitlar.len(), 0, "{satir}");
            // Laravel'in kaydı genel satırların ardından da okunur; ondan sonra dönülmez
            let (kayitlar, sayilar) = topla(&format!("{satir}\n{metin}\n{satir}\n{json}\n{satir}"));
            assert_eq!((kayitlar.len(), sayilar.devam), (3, 2), "{satir}");

            let bicim =
                SatirBicimi::new(Some("%datetime% <%level_name%> %message%"), None).unwrap();
            let (kayitlar, sayilar) = topla_bicimle(satir, bicim);
            assert_eq!((kayitlar.len(), sayilar.yetim), (0, 1), "{satir}");
        }
    }

    /// Başka bir programın seviyesi yazmayan satırı: Laravel'in biçimine de benzemez.
    const SEVIYESIZ: &str = "[2026-10-24 10:00:00] uygulama basladi";

    /// Satırların kaydı, devamı ve yetimi. Ön taramanın aynı kayıtları gördüğü de denetlenir.
    fn sayilari(metin: &str) -> (usize, usize, usize) {
        let (kayitlar, sayilar) = topla(metin);
        let bicim = SatirBicimi::default();
        let mut tarayici = BaslangicTarayici::new(&bicim);
        let (mut zamanlar, mut konum) = (Vec::new(), 0);
        for satir in metin.split_inclusive('\n') {
            let yazilan = satir.trim_end_matches(['\r', '\n']);
            tarayici.satir(yazilan, konum, |kayit| {
                zamanlar.push(kayit.zaman().to_owned())
            });
            konum += satir.len() as u64;
        }
        let beklenen: Vec<_> = kayitlar.iter().map(|kayit| kayit.zaman.clone()).collect();
        assert_eq!(zamanlar, beklenen, "{metin}");
        assert_eq!(
            sayilar.satir,
            sayilar.kayit + sayilar.devam + sayilar.yetim,
            "{metin}"
        );
        (sayilar.kayit, sayilar.devam, sayilar.yetim)
    }

    /// Seviyesiz bir satır logu Laravel'in yapmaz: başta, ortada, sonda, art arda, BOM'la.
    #[test]
    fn seviyesiz_satir_genel_kayitlari_susturmaz() {
        for genel in GENEL {
            let uc = [genel; 3].join("\n");
            for (metin, beklenen) in [
                (format!("{SEVIYESIZ}\n{uc}\n{uc}"), (6, 0, 1)),
                (format!("{uc}\n{SEVIYESIZ}\n{uc}\n{genel}"), (7, 1, 0)),
                (format!("{uc}\n{SEVIYESIZ}"), (3, 1, 0)),
                (
                    format!("{SEVIYESIZ}\n{uc}\n{SEVIYESIZ}\n{SEVIYESIZ}\n{uc}\n{SEVIYESIZ}"),
                    (6, 3, 1),
                ),
                (
                    format!("\u{feff}{SEVIYESIZ}\r\n{genel}\r\n\u{feff}{SEVIYESIZ}\r\n{genel}\r\n"),
                    (2, 1, 1),
                ),
            ] {
                assert_eq!(sayilari(&metin), beklenen, "{metin}");
            }
        }
        // Biçimler karışık
        let karisik: String = GENEL
            .iter()
            .map(|genel| format!("{genel}\n{SEVIYESIZ}\n"))
            .collect();
        assert_eq!(sayilari(&karisik), (9, 9, 0));
    }

    /// Laravel'in logunda seviyesiz satır bir şeyi değiştirmez: benzer satırlar devamdır.
    #[test]
    fn seviyesiz_satir_laravel_logunu_degistirmez() {
        let laravel = "[2026-10-24 10:00:01] local.ERROR: a";
        for genel in GENEL {
            for (metin, beklenen) in [
                (format!("{laravel}\n{SEVIYESIZ}\n{genel}"), (1, 2, 0)),
                (
                    format!("{SEVIYESIZ}\n{laravel}\n{genel}\n{SEVIYESIZ}\n{genel}\n{laravel}"),
                    (2, 3, 1),
                ),
                // Seviyesi tanınmayan Laravel başlığının ardındakiler onun devamıdır
                (
                    format!("[2026-10-24 10:00:01] local.TRACE: a\n{genel}\n{laravel}\n{genel}"),
                    (1, 1, 2),
                ),
                (
                    format!("{laravel}\n[2026-10-24 10:00:01] local.TRACE: a\n{genel}"),
                    (1, 2, 0),
                ),
                // Başka bir programın kayıtlarının arasındaysa onları susturmaz
                (
                    format!("{genel}\n[2026-10-24 10:00:01] local.TRACE: a\n{genel}"),
                    (2, 1, 0),
                ),
            ] {
                assert_eq!(sayilari(&metin), beklenen, "{metin}");
            }
        }
    }

    /// Karışık bir logda devam sayılan genel satırlar bildirilmek üzere sayılır; yalnızca
    /// Laravel'in olan bir logda sayılmaz.
    #[test]
    fn karisik_logda_benzer_satirlar_sayilir() {
        let laravel = "[2026-10-24 10:00:01] local.ERROR: a";
        let json = r#"{"message":"a","level_name":"ERROR","datetime":"2026-10-24T10:00:01+00:00"}"#;
        let taninmayan = "[2026-10-24 10:00:01] local.TRACE: a";
        for genel in GENEL {
            for (satirlar, beklenen) in [
                (vec![laravel, genel, json, genel], 0),
                (vec![SEVIYESIZ, laravel, genel], 0),
                (vec![laravel, taninmayan, genel], 0),
                (vec![genel, SEVIYESIZ, genel], 0),
                (
                    vec![genel, laravel, genel, "#0 a", SEVIYESIZ, json, genel],
                    2,
                ),
                (vec![taninmayan, genel, "düz", genel, laravel, genel], 3),
            ] {
                let metin = satirlar.join("\n");
                assert_eq!(topla(&metin).1.baska_bicim, beklenen, "{metin}");
            }
        }
        // Döndürülen dosyada yeniden başlanır
        let mut toplayici = KayitToplayici::default();
        let mut kayitlar = Vec::new();
        toplayici.satir(GENEL[0], 0, &mut kayitlar);
        toplayici.yeni_girdi();
        toplayici.satir(laravel, 0, &mut kayitlar);
        toplayici.satir(GENEL[0], 1, &mut kayitlar);
        assert_eq!(toplayici.sayilar().baska_bicim, 0);
    }

    /// Monolog'un JSON'unda da bir zaman ve bir mesaj vardır: istisnasıyla birlikte Laravel'in
    /// kaydı olarak okunmalıdır.
    #[test]
    fn monolog_satiri_genel_sayilmaz() {
        let satir = r#"{"message":"a","context":{"exception":{"class":"E","file":"/x/a.php:1"}},"level":400,"level_name":"ERROR","datetime":"2026-10-24T10:00:01+00:00"}"#;
        for once in ["", GENEL[2]] {
            let (kayitlar, _) = topla(&format!("{once}\n{satir}"));
            assert!(kayitlar.last().unwrap().json_istisnali, "{once}");
        }
    }

    #[test]
    fn json_satiri_kayittir() {
        let satir = r#"{"message":"Trait \"App\\Traits\\Etiketli\" not found\nikinci satır","context":{"userId":7,"exception":{"class":"Symfony\\Component\\ErrorHandler\\Error\\FatalError","code":0,"file":"C:\\Users\\İrem\\Herd\\magaza\\app\\Models\\Urun.php:12"}},"level":500,"level_name":"CRITICAL","channel":"local","datetime":"2026-10-24T09:02:13.123456+00:00","extra":{}}"#;
        let kayit = json_satiri_ayristir(satir).unwrap();
        assert_eq!(kayit.zaman, "2026-10-24T09:02:13.123456+00:00");
        assert_eq!(kayit.seviye, Seviye::Critical);
        // Kaçışlar çözülür, yalnızca ilk satır alınır
        assert_eq!(kayit.mesaj, r#"Trait "App\Traits\Etiketli" not found"#);
        assert!(matches!(kayit.mesaj, Cow::Owned(_)));
        assert_eq!(kayit.baglam, "");
        let istisna = kayit.json_istisna().unwrap();
        assert_eq!(
            istisna.alan("class").and_then(Deger::ham_metin),
            Some(r"Symfony\\Component\\ErrorHandler\\Error\\FatalError")
        );

        // Kaçışsız mesaj kopyalanmaz; istisnasız bağlamda istisna yok
        let kayit = json_satiri_ayristir(
            r#"{"message":"Kullanıcı 381 giriş yaptı","context":{"ip":"203.0.113.24"},"level":200,"level_name":"INFO","channel":"local","datetime":"2026-10-24T09:02:13+00:00","extra":{}}"#,
        )
        .unwrap();
        assert!(matches!(
            kayit.mesaj,
            Cow::Borrowed("Kullanıcı 381 giriş yaptı")
        ));
        assert_eq!(kayit.json_istisna(), None);

        // Baştaki ve sondaki boşluklar atılır; kaçış yoksa yine kopyalanmaz
        let kayit = json_satiri_ayristir(
            r#"{"message":"  Boşluklu mesaj  ","level_name":"INFO","datetime":"2026-10-24T09:02:13+00:00"}"#,
        )
        .unwrap();
        assert!(matches!(kayit.mesaj, Cow::Borrowed("Boşluklu mesaj")));
    }

    #[test]
    fn kayit_olmayan_json_satirlari() {
        for satir in [
            // Alanlardan biri eksik
            r#"{"message":"x","level_name":"INFO"}"#,
            r#"{"message":"x","datetime":"2026-10-24T09:02:13+00:00"}"#,
            r#"{"level_name":"INFO","datetime":"2026-10-24T09:02:13+00:00"}"#,
            // Alan var ama geçersiz ya da metin değil
            r#"{"message":"x","level_name":"HATA","datetime":"2026-10-24T09:02:13+00:00"}"#,
            r#"{"message":"x","level_name":"INFO","datetime":"dün"}"#,
            r#"{"message":"x","level_name":"INFO","datetime":1761296533}"#,
            r#"{"message":12,"level_name":"INFO","datetime":"2026-10-24T09:02:13+00:00"}"#,
            // Bozuk JSON, JSON dizisi, başta boşluk
            r#"{"message":"x","level_name":"INFO","datetime":"2026-10-24T09:02:13+00:00""#,
            r#"[{"message":"x","level_name":"INFO","datetime":"2026-10-24T09:02:13+00:00"}]"#,
            r#" {"message":"x","level_name":"INFO","datetime":"2026-10-24T09:02:13+00:00"}"#,
            // Metin biçimindeki bir kaydın bağlamının devamı
            r#"{"exception":"[object] (Exception(code: 0): x at /var/www/app/Kod.php:12)"}"#,
            "\"}",
        ] {
            assert!(
                json_satiri_ayristir(satir).is_none(),
                "kayıt sayıldı: {satir}"
            );
        }
        // En az alanlarla yeter; sonda boşluk olabilir
        assert!(
            json_satiri_ayristir(
                r#"{"message":"x","level_name":"INFO","datetime":"2026-10-24T09:02:13+00:00"}  "#
            )
            .is_some()
        );
    }

    #[test]
    fn metin_ve_json_kayitlari_karisik_olabilir() {
        let metin = [
            "[2026-10-24 10:00:00] local.ERROR: Metin biçiminde bir hata",
            "[stacktrace]",
            "#0 /var/www/app/Kod.php(41)",
            r#"{"message":"JSON biçiminde","context":{},"level":200,"level_name":"INFO","channel":"local","datetime":"2026-10-24T09:00:00.5+00:00","extra":{}}"#,
            "JSON kaydından sonra gelen bir satır",
            "[2026-10-24 11:00:00] local.INFO: Yine metin",
        ]
        .join("\n");
        let (kayitlar, sayilar) = topla(&metin);

        assert_eq!(kayitlar.len(), 3);
        assert_eq!(kayitlar[1].mesaj, "JSON biçiminde");
        assert_eq!(kayitlar[1].zaman, "2026-10-24T09:00:00.5+00:00");
        assert_eq!(kayitlar[0].devam.len(), 2);
        assert_eq!(kayitlar[1].devam, ["JSON kaydından sonra gelen bir satır"]);
        assert_eq!(
            sayilar,
            SatirSayilari {
                satir: 6,
                kayit: 3,
                devam: 3,
                yetim: 0,
                taninmayan_seviye: 0,
                baska_bicim: 0,
            }
        );
        // Sıra numaraları logdaki sıradır; konumlar başlık satırlarının baytı
        let bilgiler: Vec<KayitBilgisi> = kayitlar.iter().map(|kayit| kayit.bilgi).collect();
        let konum = |satir: &str| metin.find(satir).unwrap() as u64;
        assert_eq!(
            bilgiler,
            [
                KayitBilgisi {
                    sira: 0,
                    konum: 0,
                    parca: 0,
                    baglam: Baglam::Metin,
                },
                KayitBilgisi {
                    sira: 1,
                    konum: konum("{\"message\""),
                    parca: 0,
                    baglam: Baglam::Metin,
                },
                KayitBilgisi {
                    sira: 2,
                    konum: konum("[2026-10-24 11:00:00]"),
                    parca: 0,
                    baglam: Baglam::Metin,
                },
            ]
        );
    }

    #[test]
    fn bozuk_json_satiri_kendi_kaydidir() {
        let tam = r#"{"message":"Tam","context":{},"level":200,"level_name":"INFO","channel":"local","datetime":"2026-10-24T09:00:00+00:00","extra":{}}"#;
        let istisnali = r#"{"message":"İstisnalı","context":{"exception":{"class":"E","file":"/a.php:3"}},"level_name":"ERROR","datetime":"2026-10-24T09:00:05+00:00"}"#;
        // (satır, beklenen seviye): kesildiği yere göre
        let bozuklar = [
            (r#"{"message":"Ödeme al"#, Seviye::Warning),
            (
                r#"{"message":"x","context":{"level":600,"a":"#,
                Seviye::Warning,
            ),
            (r#"{"message":"x","context":{},"level":50"#, Seviye::Warning),
            (
                r#"{"message":"x","context":{},"level":500,"level_na"#,
                Seviye::Critical,
            ),
            (
                r#"{"message":"x","context":{},"level":400,"level_name":"ERROR","dat"#,
                Seviye::Error,
            ),
        ];
        for (once, zaman) in [
            (tam, "2026-10-24T09:00:00+00:00"),
            (istisnali, "2026-10-24T09:00:05+00:00"),
        ] {
            for (bozuk, seviye) in bozuklar {
                let (kayitlar, sayilar) = topla(&[once, bozuk, "kuyruk", bozuk, tam].join("\n"));
                assert_eq!((sayilar.kayit, sayilar.devam, sayilar.yetim), (4, 1, 0));
                for kayit in &kayitlar[1..3] {
                    assert_eq!(kayit.mesaj, bozuk);
                    assert_eq!(kayit.seviye, seviye, "{bozuk}");
                    assert_eq!(kayit.zaman, zaman);
                }
                // Çevresindeki kayıtlar değişmez
                assert!(kayitlar[0].devam.is_empty());
                assert_eq!(kayitlar[3].mesaj, "Tam");
            }
        }
    }

    /// Bir satırdaki kayıtlar: (mesaj, seviye, parça); ardından devam ve yetim satır sayıları.
    fn ozetle(metin: &str) -> (Vec<(String, Seviye, u32)>, usize, usize) {
        let (kayitlar, sayilar) = topla(metin);
        let kayitlar = kayitlar
            .into_iter()
            .map(|kayit| (kayit.mesaj, kayit.seviye, kayit.bilgi.parca))
            .collect();
        (kayitlar, sayilar.devam, sayilar.yetim)
    }

    #[test]
    fn yapisik_satirdaki_tam_kayitlar_bulunur() {
        let tam = |mesaj: &str| {
            format!(
                r#"{{"message":"{mesaj}","context":{{}},"level":400,"level_name":"ERROR","channel":"l","datetime":"2026-10-24T09:00:00+00:00","extra":{{}}}}"#
            )
        };
        let a = tam("a");
        let (b, e, w) = (tam("b"), Seviye::Error, Seviye::Warning);
        let nul = "\0".repeat(5);
        // (JSON kaydından sonra gelen satır, içindeki kayıtlar, devam sayılan parçalar)
        let ic = r#"{"message":"x","context":{"kayit":"#;
        type Beklenen<'a> = Vec<(&'a str, Seviye, u32)>;
        let ornekler: Vec<(String, Beklenen<'_>, usize)> = vec![
            (format!("{a}{b}"), vec![("a", e, 0), ("b", e, 1)], 0),
            (
                format!(r#"{{"message":"ya{b}"#),
                vec![(r#"{"message":"ya"#, w, 0), ("b", e, 1)],
                0,
            ),
            (
                format!(r#"{{"me{b}"#),
                vec![(r#"{"me"#, w, 0), ("b", e, 1)],
                0,
            ),
            // Yarım satır bir değerin beklendiği yerde kesilmiş: kayıt onun değeri değildir
            (format!("{ic}{b}"), vec![(ic, w, 0), ("b", e, 1)], 0),
            (
                format!(r#"{a}{{"message":"ya"#),
                vec![("a", e, 0), (r#"{"message":"ya"#, w, 1)],
                0,
            ),
            (
                format!(r#"{{"message":"y{nul}{b}{nul}"#),
                vec![(r#"{"message":"y"#, w, 0), ("b", e, 1)],
                0,
            ),
            (format!("{nul}{b}"), vec![("b", e, 0)], 0),
            (format!(r#"{b}evel":200}}"#), vec![("b", e, 0)], 1),
            // Bozuk satırın bağlamındaki kayda benzeyen değer kayıt değildir; satırın kendi
            // seviyesi okunur
            (format!("{ic}{b},\"c\":\t1}},\"level\":550,"), vec![], 0),
        ];
        for (satir, mut beklenen, devam) in ornekler {
            if beklenen.is_empty() {
                beklenen = vec![(&satir, Seviye::Alert, 0)];
            }
            let mut hepsi = vec![("a", e, 0)];
            hepsi.extend(beklenen);
            hepsi.push(("b", e, 0));
            let (kayitlar, bulunan_devam, yetim) = ozetle(&[&*a, &*satir, &*b].join("\n"));
            let kayitlar: Vec<_> = kayitlar.iter().map(|(m, s, p)| (&**m, *s, *p)).collect();
            assert_eq!(kayitlar, hepsi, "{satir}");
            assert_eq!((bulunan_devam, yetim), (devam, 0), "{satir}");
        }
        // Tam kaydın ardında ya da önünde bir JSON satırının başı olmayan metin
        for (ara, devam) in [
            ("\u{feff}", 0),
            ("\u{fffd}", 1),
            ("ğ\"}", 1),
            ("🚀", 1),
            ("x\"}", 1),
        ] {
            let (kayitlar, bulunan, _) = ozetle(&format!("{a}{ara}{b}"));
            assert_eq!((kayitlar.len(), bulunan), (2, devam), "{ara}");
        }
        for onu in ["PHP Warning:  foo", r#"","context":{},"level":400"#, " "] {
            let (kayitlar, ..) = ozetle(&format!("{a}\n{onu}{b}"));
            assert_eq!(kayitlar.len(), 2, "{onu}");
        }
        // Art arda yarım kalanlar ayrı kayıtlardır, her biri kendi seviyesiyle
        let bir = r#"{"message":"bir","context":{},"level":100,"le"#;
        let iki = r#"{"message":"iki","context":{},"level":500,"le"#;
        let (kayitlar, ..) = ozetle(&format!("{a}\n{bir}{iki}{nul}\n"));
        assert_eq!(
            kayitlar[1..],
            [
                (bir.to_owned(), Seviye::Debug, 0),
                (iki.to_owned(), Seviye::Critical, 1)
            ]
        );
        // Değerin yerindeki nesne ayrılmaz
        let hatalar = r#"{"message":"x","context":{"errors":[{"message":"y"},{"message":"z"#;
        assert_eq!(ozetle(&format!("{a}\n{hatalar}")).0.len(), 2);

        // Önünde kayıt yoksa yarım parça yetimdir, tam kayıt yine bulunur. Metin kaydından sonra
        // yarım parça onun devamıdır
        let satir = format!(r#"{{"message":"ya{b}"#);
        assert_eq!(ozetle(&satir), (vec![("b".into(), e, 1)], 0, 1));
        let (kayitlar, devam, _) = ozetle(&format!("[2026-10-24 09:00:00] l.INFO: m\n{satir}"));
        assert_eq!((kayitlar.len(), devam), (2, 1));
        // Metin biçiminde de baştaki NUL atılır
        let (kayitlar, ..) = ozetle(&format!("{nul}[2026-10-24 09:00:00] l.INFO: m"));
        assert_eq!(kayitlar, [("m".to_owned(), Seviye::Info, 0)]);
    }

    #[test]
    fn bozuk_satirin_seviyesi_sondan_ve_istisnadan_da_bulunur() {
        for (satir, seviye) in [
            // Ortası bozuk, sonu yerinde
            (
                "{\"message\":\"a\tb\",\"level\":500,\"level_name\":\"CRITICAL\",\"channel\":\"l\",\"extra\":{}}",
                Seviye::Critical,
            ),
            // Bağlamdaki istisnanın içinde kesilmiş
            (
                r#"{"message":"x","context":{"exception":{"class":"E","trace":["/a.php:1"#,
                Seviye::Error,
            ),
            // Bağlamdaki bir `level_name` satırın seviyesi değildir
            (
                r#"{"message":"x","context":{"exception":{"class":"E"},"is":{"level_name":"DEBUG"}"#,
                Seviye::Error,
            ),
            // Mesajın metninde geçen istisna satırın istisnası değildir
            (
                r#"{"message":"\"exception\":{\"class\":\"E"#,
                Seviye::Warning,
            ),
        ] {
            assert_eq!(bozuk_satirin_seviyesi(satir), Some(seviye), "{satir}");
        }
        for satir in ["{", "{\"", r#"{"a"#, r#"{"message":"x"}"#, "x"] {
            assert_eq!(bozuk_satirin_seviyesi(satir), None, "{satir}");
        }
    }

    #[test]
    fn metin_kaydinin_devamindaki_kayit_alintidir() {
        let g = r#"{"message":"G","context":{},"level_name":"ERROR","channel":"l","datetime":"2026-12-01T10:00:00+05:00"}"#;
        let bas = "[2026-10-24 08:00:00] local.ERROR: Log aktarımı başarısız";
        let son = "[2026-10-24 09:00:00] local.INFO: Son";
        for devam in [
            format!("Payload: {g}"),
            format!("line \"{g}\" rejected"),
            format!("laravel.log:12:{g}"),
            format!("    {g}"),
            format!("#0 /a.php(3): send('{g}')"),
            format!("[2026-10-24 08:00:00] local.TRACE: Gonderilen {g}"),
            format!("{{\"a\":1}} {g}"),
            format!("{{\"error\":\"x\",\"log\":[{g}... (truncated...)"),
            format!("{{\"message\":\"a\",\"log\":{g} (truncated...)"),
        ] {
            let metin = [bas, &devam, "#1 {main}", son].join("\n");
            let (kayitlar, sayilar) = topla(&metin);
            assert_eq!((kayitlar.len(), sayilar.devam), (2, 2), "{devam}");
            assert_eq!(kayitlar[0].devam, [&*devam, "#1 {main}"]);
            // Girdi bir metin kaydının ortasından başlıyorsa da alıntıdır
            if !devam.starts_with(['[', '{']) {
                let kesik = r#"{"message":"Bir","errors":{"em (truncated...)"#;
                let (kayitlar, sayilar) = topla(&[&devam, kesik, "#1 {main}", son].join("\n"));
                assert_eq!((kayitlar.len(), sayilar.yetim), (1, 3), "{devam}");
            }
            // Bir JSON kaydından sonra yapışık bir kayıttır
            let metin = [g, &devam].join("\n");
            if !devam.starts_with('[') && !devam.ends_with(['d', ')']) {
                assert_eq!(topla(&metin).0.len(), 2, "{devam}");
            }
        }
        // Bir JSON satırı gibi başlayan satıra yapışan kayıt metin kaydından sonra da bulunur
        let metin = [bas, &format!("{{\"message\":\"ya{g}")].join("\n");
        assert_eq!(topla(&metin).0.len(), 2);
        // Bir JSON logunda da başka bir metnin içindeki yarım ya da kayıt olmayan JSON o metnindir
        for devam in [
            r#"Response: {"message":"The given data was invalid.","errors":{"em (truncated...)"#,
            r#"Response: {"message":"Unauthenticated."}"#,
            r#"PHP Warning: foo{"message":"bir{"message":"iki"#,
            r#""k":{"message":"a"},"level":400,"level_name":"ERROR","extra":{}}"#,
        ] {
            let (kayitlar, sayilar) = topla(&[g, devam].join("\n"));
            assert_eq!((kayitlar.len(), sayilar.devam), (1, 1), "{devam}");
        }
        // İlk satır yarımsa, bir değerin yerinde ya da ilk baytlarında kesilmiş de olsa, ona
        // yapışan kayıt bulunur
        for yarim in [
            r#"{"message":"ya"#,
            r#"{"message":"ya","context":"#,
            "{\"mess",
            "{",
        ] {
            assert_eq!(topla(&format!("{yarim}{g}")).0.len(), 1, "{yarim}");
        }
        let metin = [bas, &format!("{{\"mess{g}")].join("\n");
        assert_eq!(topla(&metin).0.len(), 2);
    }

    #[test]
    fn bozuk_json_satiri_sayilmayanlar() {
        let json = r#"{"message":"Tam","context":{},"level_name":"INFO","datetime":"2026-10-24T09:00:00+00:00"}"#;
        let metin = "[2026-10-24 10:00:00] local.ERROR: HTTP request returned status code 422:";
        let kesik =
            r#"{"message":"The given data was invalid.","errors":{"email":["The em (truncated...)"#;
        let sayi = |satirlar: &[&str]| {
            let sayilar = topla(&satirlar.join("\n")).1;
            (sayilar.kayit, sayilar.devam, sayilar.yetim)
        };
        // Metin kaydının devamı: Laravel'in kısalttığı bir HTTP yanıtı
        assert_eq!(sayi(&[metin, kesik]), (1, 1, 0));
        assert_eq!(sayi(&[json, metin, kesik]), (2, 1, 0));
        // Ondan önce kayıt yoksa zamanı bilinemez
        assert_eq!(sayi(&[kesik, json]), (1, 0, 1));
        // Geçerli ama kayıt olmayan JSON, başka satırlar
        assert_eq!(
            sayi(&[
                json,
                r#"{"message":"Unauthenticated."}"#,
                "{",
                r#"{"a":"#,
                "düz"
            ]),
            (1, 4, 0)
        );
        assert_eq!(sayi(&[json, "{\"message\":\"U.\"}\0\0"]), (1, 1, 0));
        // Seviyesi tanınmayan bir başlık kayıt değildir ama ardındaki satır metin biçimindedir
        let iz = "[2026-10-24 10:00:00] local.TRACE: HTTP 422:";
        assert_eq!(sayi(&[json, iz, kesik]), (1, 2, 0));
        // Uzun bir satırın yalnızca başı mesaj olur
        let uzun = format!("{{\"message\":\"{}", "ş".repeat(5_000));
        let mesaj = &topla(&[json, &uzun].join("\n")).0[1].mesaj;
        assert_eq!(mesaj, bayt_siniri(&uzun, BOZUK_MESAJ_SINIRI));
        // Kayıt sessizlikte tamamlandıktan sonra da tanınır; yeni bir girdide tanınmaz
        let mut kayitlar = Vec::new();
        let mut toplayici = KayitToplayici::default();
        toplayici.satir(json, 0, &mut kayitlar);
        toplayici.bitir(&mut kayitlar);
        toplayici.satir(kesik, 1, &mut kayitlar);
        assert_eq!(kayitlar.len(), 2);
        toplayici.bitir(&mut kayitlar);
        toplayici.yeni_girdi();
        toplayici.satir(kesik, 0, &mut kayitlar);
        assert_eq!((kayitlar.len(), toplayici.sayilar().yetim), (2, 1));
    }

    #[test]
    fn istisnali_json_kaydi_hemen_verilir_devami_sayilir() {
        // İstisnalı JSON kaydının devam satırlarına bakılmaz: istisnası satırın kendisindedir
        let metin = [
            r#"{"message":"Bağlantı yok","context":{"exception":{"class":"RuntimeException","file":"/var/www/magaza/app/A.php:3"}},"level_name":"ERROR","datetime":"2026-10-24T09:00:00+00:00"}"#,
            "bir devam satırı",
            "ikinci devam satırı",
            r#"{"message":"İstisnasız","context":{},"level_name":"INFO","datetime":"2026-10-24T09:00:01+00:00"}"#,
            "[object] (RuntimeException(code: 0): Devamdaki istisna at /var/www/magaza/app/B.php:4)",
        ]
        .join("\n");
        let (kayitlar, sayilar) = topla(&metin);
        assert_eq!(kayitlar.len(), 2);
        assert!(kayitlar[0].json_istisnali);
        assert!(kayitlar[0].devam.is_empty());
        // İstisnasız JSON kaydının devam satırları saklanır: istisna orada olabilir
        assert!(!kayitlar[1].json_istisnali);
        assert_eq!(kayitlar[1].devam.len(), 1);
        assert_eq!(kayitlar[1].baglam, "");
        assert_eq!(sayilar.devam, 3);
    }

    #[test]
    fn mesaj_baglamdan_ve_bosluklardan_ayrilir() {
        let kayit = baslik_ayristir(
            r#"[2026-10-24 09:02:13] production.INFO: Kullanıcı 381 giriş yaptı {"ip":"203.0.113.24"} "#,
        )
        .unwrap();
        assert_eq!(kayit.mesaj, "Kullanıcı 381 giriş yaptı");
        assert_eq!(kayit.baglam, r#"{"ip":"203.0.113.24"}"#);

        // Mesajın içindeki ":" işaretleri bölmeyi bozmamalı; sondaki boşluklar atılmalı
        let kayit = baslik_ayristir(
            "[2026-10-24 08:59:58] production.INFO: Zamanlanmış görev başladı: kurlar:guncelle  ",
        )
        .unwrap();
        assert_eq!(kayit.mesaj, "Zamanlanmış görev başladı: kurlar:guncelle");
        assert_eq!(kayit.baglam, "");
    }

    #[test]
    fn mesaji_bos_istisnada_baglam_kaybolmaz() {
        // `throw new Exception()` boş mesajla loglanır: seviyeden sonra iki boşluk ve bağlam
        let kayit = baslik_ayristir(
            r#"[2026-10-24 10:00:00] local.ERROR:  {"exception":"[object] (Exception(code: 0):  at /var/www/app/Kod.php:12)"} "#,
        )
        .unwrap();
        assert_eq!(kayit.mesaj, "");
        assert!(
            kayit
                .baglam
                .starts_with(r#"{"exception":"[object] (Exception"#)
        );
    }

    #[test]
    fn koseli_parantezli_diger_satirlar_baslik_degildir() {
        assert!(baslik_ayristir("[stacktrace]").is_none());
        assert!(baslik_ayristir("[previous exception] [object] (x)").is_none());
        assert!(baslik_ayristir("#0 /var/www/app/Kod.php(41)").is_none());
        assert!(baslik_ayristir("").is_none());
    }

    #[test]
    fn bozuk_zaman_reddedilir() {
        assert!(baslik_ayristir("[2026-10-24] local.INFO: x").is_none());
        assert!(baslik_ayristir("[2026/10/24 14:03:11] local.INFO: x").is_none());
        assert!(baslik_ayristir("[2026-10-24 14:03:1x] local.INFO: x").is_none());
    }

    #[test]
    fn iso_8601_ve_kesirli_zamanlar_taninir() {
        for satir in [
            "[2026-10-24T14:03:11+03:00] production.ERROR: x",
            "[2026-10-24T14:03:11.123456+03:00] production.ERROR: x",
            "[2026-10-24 14:03:11.123456] production.ERROR: x",
            "[2026-10-24T14:03:11Z] production.ERROR: x",
            "[2026-10-24T14:03:11+0300] production.ERROR: x",
        ] {
            assert!(baslik_ayristir(satir).is_some(), "tanınmadı: {satir}");
        }
    }

    #[test]
    fn takvimde_olmayan_zaman_baslik_sayilmaz() {
        for zaman in [
            "2026-02-29 10:00:00",
            "2026-02-30 10:00:00",
            "2026-04-31 10:00:00",
            "2026-00-10 10:00:00",
            "2026-13-01 10:00:00",
            "2026-10-00 10:00:00",
            "2026-10-24 24:00:00",
            "2026-10-24 23:60:00",
            "2026-10-24T23:59:60+03:00",
            "2026-10-24T14:03:11+24:00",
            "2026-10-24T14:03:11-03:60",
            "2026-10-24T14:03:11+0390",
        ] {
            let satir = format!("[{zaman}] local.ERROR: x");
            assert!(baslik_ayristir(&satir).is_none(), "{satir}");
            let json = format!(r#"{{"message":"x","level_name":"ERROR","datetime":"{zaman}"}}"#);
            assert!(json_satiri_ayristir(&json).is_none(), "{json}");
        }
        // Artık yılın 29 Şubat'ı ve günün son saniyesi geçerli
        assert!(baslik_ayristir("[2024-02-29 23:59:59] local.ERROR: x").is_some());

        // Önceki kaydın devam satırı olur: loglanan bir girdi başlık taklidi yapamaz
        let (kayitlar, _) = topla(
            "[2026-03-01 12:00:00] local.ERROR: Form gönderildi\n[2026-02-30 10:00:00] local.ERROR: sahte",
        );
        assert_eq!(kayitlar.len(), 1);
        assert_eq!(
            kayitlar[0].devam,
            ["[2026-02-30 10:00:00] local.ERROR: sahte"]
        );
    }

    #[test]
    fn bom_her_dosyanin_ilk_satirinda_atilir() {
        // İki BOM'lu dosya birleştirilmiş (`cat a.log b.log`): ikinci dosyanın BOM'u ortada
        let metin = "\u{feff}[2026-10-24 10:00:00] local.INFO: Birinci gün\n\
                     \u{feff}[2026-10-25 10:00:00] local.CRITICAL: İkinci gün\n\
                     \u{feff}{\"message\":\"Üçüncü\",\"level_name\":\"ERROR\",\"datetime\":\"2026-10-26T10:00:00+00:00\"}";
        let (kayitlar, sayilar) = topla(metin);
        let mesajlar: Vec<&str> = kayitlar.iter().map(|kayit| kayit.mesaj.as_str()).collect();
        assert_eq!(mesajlar, ["Birinci gün", "İkinci gün", "Üçüncü"]);
        assert_eq!(kayitlar[1].seviye, Seviye::Critical);
        assert_eq!(sayilar.yetim, 0);
        // Yeniden okurken de aynı karar verilir
        assert!(
            kayit_baslangici(
                &SatirBicimi::default(),
                "\u{feff}[2026-10-25 10:00:00] local.CRITICAL: x"
            )
            .is_some()
        );
    }

    #[test]
    fn bilinmeyen_seviye_baslik_sayilmaz() {
        assert!(baslik_ayristir("[2026-10-24 14:03:11] local.HATA: x").is_none());
        // Bilinen bütün seviyeler adlarından geri bulunur
        for seviye in Seviye::HEPSI {
            assert_eq!(Seviye::ayristir(seviye.ad()), Some(seviye));
        }
        assert_eq!(Seviye::ayristir("error"), None);
    }

    #[test]
    fn seviyeler_onem_sirasina_gore_karsilastirilir() {
        assert!(Seviye::Error > Seviye::Warning);
        assert!(Seviye::Debug < Seviye::Info);
        assert!(Seviye::HEPSI.is_sorted());
    }

    #[test]
    fn devam_satirlari_onceki_kayda_eklenir() {
        let metin = [
            "[2026-10-24 10:00:00] local.ERROR: Bir hata",
            "[stacktrace]",
            "#0 /var/www/app/Kod.php(41)",
            "",
            "[2026-10-24 10:00:05] local.INFO: Tamam",
        ]
        .join("\n");
        let (kayitlar, sayilar) = topla(&metin);

        assert_eq!(kayitlar.len(), 2);
        assert_eq!(
            kayitlar[0].devam,
            ["[stacktrace]", "#0 /var/www/app/Kod.php(41)", ""]
        );
        assert!(kayitlar[1].devam.is_empty());
        assert_eq!(sayilar.yetim, 0);
        assert_eq!(sayilar.devam, 3);
    }

    #[test]
    fn ilk_kayittan_onceki_satirlar_yetim_kalir() {
        let metin = ["#15 {main}", "\"}", "[2026-10-24 10:00:00] local.INFO: x"].join("\n");
        let (kayitlar, sayilar) = topla(&metin);

        assert_eq!(sayilar.yetim, 2);
        assert_eq!(kayitlar.len(), 1);
        // "#15 {main}\n" 11 bayt, "\"}\n" 3 bayt
        assert_eq!(kayitlar[0].bilgi.konum, 14);
    }

    #[test]
    fn cok_uzun_kaydin_devami_sinira_kadar_saklanir() {
        // Sonu gelmeyen bir kayıt: devam satırları sayılır, belli bir boydan sonra saklanmaz
        const BAYT: usize = 1_000;
        const SATIR: usize = 50;
        // Satırlar sınıra tam sığar: onuncu satırla devam tam 1 000 bayt olur
        let satir = "x".repeat(100);
        let mut toplayici = KayitToplayici::sinirli(BAYT, SATIR);
        let mut kayitlar: Vec<ToplananKayit> = Vec::new();
        toplayici.satir("[2026-10-24 10:00:00] local.ERROR: Döküm", 0, &mut kayitlar);
        for _ in 0..20 {
            toplayici.satir(&satir, 0, &mut kayitlar);
        }
        toplayici.bitir(&mut kayitlar);
        assert_eq!(kayitlar.len(), 1);
        assert_eq!(kayitlar[0].devam.len(), BAYT / satir.len());
        assert_eq!(toplayici.sayilar().devam, 20);

        // Sığmayan ilk satırdan sonrakiler, kısa olsalar da saklanmaz: saklananlar kaydın
        // başıdır, araya boşluk girmez
        let mut toplayici = KayitToplayici::sinirli(BAYT, SATIR);
        let mut kayitlar: Vec<ToplananKayit> = Vec::new();
        toplayici.satir("[2026-10-24 10:00:00] local.ERROR: Döküm", 0, &mut kayitlar);
        toplayici.satir("başı", 0, &mut kayitlar);
        toplayici.satir(&"y".repeat(BAYT), 0, &mut kayitlar);
        toplayici.satir("#0 /var/www/magaza/app/A.php(3): b()", 0, &mut kayitlar);
        toplayici.bitir(&mut kayitlar);
        assert_eq!(kayitlar[0].devam, ["başı"]);
        assert_eq!(toplayici.sayilar().devam, 3);

        // Boş satırlar bayt tutmaz ama satır sayısı da sınırlıdır
        let mut toplayici = KayitToplayici::sinirli(BAYT, SATIR);
        let mut kayitlar: Vec<ToplananKayit> = Vec::new();
        toplayici.satir(
            "[2026-10-24 10:00:00] local.ERROR: Boşluk",
            0,
            &mut kayitlar,
        );
        for _ in 0..SATIR + 5 {
            toplayici.satir("", 0, &mut kayitlar);
        }
        toplayici.bitir(&mut kayitlar);
        assert_eq!(kayitlar[0].devam.len(), SATIR);
        // Tamponlar sonraki kayıt için boşaltılır
        toplayici.satir(
            "[2026-10-24 10:00:01] local.INFO: Sonraki",
            0,
            &mut kayitlar,
        );
        toplayici.bitir(&mut kayitlar);
        assert!(kayitlar[1].devam.is_empty());
    }

    #[test]
    fn ornek_log_dogru_ayrilir() {
        let icerik = include_str!("../ornekler/laravel.log");
        let (kayitlar, sayilar) = topla(icerik);

        assert_eq!(kayitlar.len(), 59);
        assert_eq!(sayilar.kayit, 59);
        assert_eq!(sayilar.yetim, 3);
        // Her satır tam olarak bir yere gider: başlık, devam ya da yetim.
        assert_eq!(
            sayilar.kayit + sayilar.devam + sayilar.yetim,
            icerik.lines().count()
        );
        assert_eq!(sayilar.satir, icerik.lines().count());
        let hatalar = kayitlar
            .iter()
            .filter(|kayit| kayit.seviye == Seviye::Error)
            .count();
        assert_eq!(hatalar, 16);
    }

    #[test]
    fn karisik_ornek_log_dogru_ayrilir() {
        // Önce metin biçimi (12 kayıt), 10:00'dan sonra JSON (9 kayıt); yollar Windows'ta
        let icerik = include_str!("../ornekler/karisik.log");
        let (kayitlar, sayilar) = topla(icerik);

        assert_eq!(kayitlar.len(), 21);
        assert_eq!(sayilar.yetim, 0);
        assert_eq!(
            sayilar.kayit + sayilar.devam + sayilar.yetim,
            icerik.lines().count()
        );
        let json_kayitlari = icerik
            .lines()
            .filter(|satir| satir.starts_with('{'))
            .count();
        assert_eq!(json_kayitlari, 9);
        // JSON kayıtlarının devam satırı yok
        assert!(
            kayitlar
                .iter()
                .filter(|kayit| kayit.zaman.contains('T'))
                .all(|kayit| kayit.devam.is_empty())
        );
    }

    /// `Log::error($e)` ile loglanmış, önceki istisnası olan bir hata
    const ISTISNA_METNI: &str = r"[2026-10-27 14:03:11] production.ERROR: PDOException: SQLSTATE[HY000] [2002] Connection refused in /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connectors/Connector.php:66
Stack trace:
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connectors/Connector.php(66): PDO->__construct()
#1 {main}

Next Illuminate\Database\QueryException: SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `urunler`) in /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connection.php:825
Stack trace:
#0 /var/www/magaza/app/Http/Controllers/UrunController.php(20): Illuminate\Database\Eloquent\Builder->get()
#1 {main}  ";

    #[test]
    fn istisna_metninin_mesaji_distaki_istisnanin_mesajidir() {
        let (kayitlar, _) = topla(&format!(
            "{ISTISNA_METNI}\n[2026-10-27 14:03:12] production.INFO: Sonraki"
        ));
        assert_eq!(
            kayitlar[0].mesaj,
            "SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `urunler`)"
        );
        assert_eq!(kayitlar[0].devam.len(), 8);
        assert_eq!(kayitlar[1].mesaj, "Sonraki");

        // Açıklamalı istisna metni; açıklama yoksa mesaj satırdan ödünç alınır
        let mut toplanan = Vec::new();
        let mut toplayici = KayitToplayici::default();
        let metin = "[2026-10-27 14:03:11] production.ERROR: Ödeme başarısız: RuntimeException: Bağlantı koptu in /var/www/magaza/app/Services/Odeme.php:12\nStack trace:\n#0 {main}";
        for satir in metin.lines() {
            toplayici.satir(satir, 0, &mut toplanan);
        }
        toplayici.bitir(&mut toplanan);
        assert_eq!(toplanan[0].mesaj, "Ödeme başarısız: Bağlantı koptu");

        struct Odunc(Vec<bool>);
        impl KayitAlici for Odunc {
            fn kayit(&mut self, kayit: &Kayit<'_>, _: KayitBilgisi) {
                self.0.push(matches!(kayit.mesaj, Cow::Borrowed(_)));
                assert!(kayit.istisna_metni().is_some());
            }
        }
        let mut odunc = Odunc(Vec::new());
        let mut toplayici = KayitToplayici::default();
        for satir in ISTISNA_METNI.lines() {
            toplayici.satir(satir, 0, &mut odunc);
        }
        toplayici.bitir(&mut odunc);
        assert_eq!(odunc.0, [true]);
    }

    #[test]
    fn json_mesajindaki_istisna_metni() {
        let mesaj = ISTISNA_METNI
            .split_once("ERROR: ")
            .unwrap()
            .1
            .replace('\\', "\\\\")
            .replace('\n', "\\n");
        let satir = format!(
            r#"{{"message":"{mesaj}","context":{{}},"level":400,"level_name":"ERROR","channel":"production","datetime":"2026-10-27T14:03:11+03:00","extra":{{}}}}"#
        );
        let kayit = json_satiri_ayristir(&satir).unwrap();
        assert_eq!(
            kayit.mesaj,
            "SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `urunler`)"
        );
        let metin = kayit.istisna_metni().unwrap();
        assert_eq!(metin.sinif, r"Illuminate\Database\QueryException");
        // Toplayıcıda bekleyen JSON kaydı da aynı mesajı alır
        let (kayitlar, _) = topla(&satir);
        assert_eq!(kayitlar[0].mesaj, kayit.mesaj());
        // İstisna metni olmayan kayıtta None
        let kayit = baslik_ayristir("[2026-10-27 14:03:11] production.ERROR: x").unwrap();
        assert_eq!(kayit.istisna_metni(), None);
    }

    #[test]
    fn desenle_okunan_kayitlar() {
        let bicim = SatirBicimi::new(
            Some("%datetime% [%level_name%] %message% %context%"),
            Some(TimeFormat::compile("d.m.Y H:i:s").unwrap()),
        )
        .unwrap();
        let metin = [
            "27.10.2026 14:03:11 [error] Ödeme alınamadı {\"siparis\":5}",
            "  ayrıntı satırı",
            "[2026-10-27 14:03:12] production.INFO: Laravel'in biçimi artık devam satırı",
            r#"{"message":"JSON kaydı","level_name":"INFO","datetime":"2026-10-27T14:03:13+03:00"}"#,
            "27.10.2026 14:03:14 [warn] Kuyruk dolu",
        ]
        .join("\n");
        let (kayitlar, sayilar) = topla_bicimle(&metin, bicim.clone());
        let ozet: Vec<(&str, Seviye, &str, &str)> = kayitlar
            .iter()
            .map(|kayit| {
                (
                    kayit.zaman.as_str(),
                    kayit.seviye,
                    kayit.mesaj.as_str(),
                    kayit.baglam.as_str(),
                )
            })
            .collect();
        assert_eq!(
            ozet,
            [
                (
                    "2026-10-27 14:03:11",
                    Seviye::Error,
                    "Ödeme alınamadı",
                    "{\"siparis\":5}"
                ),
                ("2026-10-27T14:03:13+03:00", Seviye::Info, "JSON kaydı", ""),
                ("2026-10-27 14:03:14", Seviye::Warning, "Kuyruk dolu", ""),
            ]
        );
        assert_eq!(kayitlar[0].devam.len(), 2);
        assert_eq!(sayilar.kayit, 3);
        // Yeniden okurken de aynı biçim
        assert!(kayit_baslangici(&bicim, "27.10.2026 14:03:14 [warn] x").is_some());
        assert!(kayit_baslangici(&bicim, "[2026-10-27 14:03:12] production.INFO: x").is_none());
        // Çevrilen zaman kayda aittir
        let kayit = kayit_baslangici(&bicim, "27.10.2026 14:03:14 [warn] x").unwrap();
        assert!(matches!(kayit.zaman, Cow::Owned(_)));

        // Desene ve zamana uyan ama seviyesi tanınmayan satırlar kayıt değildir: önceki kaydın
        // devamı sayılırlar, ayrıca da sayılırlar
        let metin = "\
27.10.2026 14:03:14 [warn] Kuyruk dolu
27.10.2026 14:03:15 [uyari] Bilinmeyen
27.10.2026 14:03:16 [INF] Kısaltma tanınır
27.10.2026 14:03:17 [uyari] Bir daha";
        let (kayitlar, sayilar) = topla_bicimle(metin, bicim);
        assert_eq!(kayitlar.len(), 2);
        assert_eq!(kayitlar[1].seviye, Seviye::Info);
        assert_eq!(
            sayilar,
            SatirSayilari {
                satir: 4,
                kayit: 2,
                devam: 2,
                yetim: 0,
                taninmayan_seviye: 2,
                baska_bicim: 0,
            }
        );
    }

    #[test]
    fn dev_basligin_basi_saklanir() {
        // 3 MB'lık bir başlık: toplayıcı ilk 1 MB'ını saklar; yeniden okurken de aynısına
        // bakılır, kayıt aynıdır
        let baglam = format!("{{\"veri\":\"{}\"}}", "ğ".repeat(3 << 19));
        let satir = format!("[2026-10-24 10:00:00] local.ERROR: Dev bağlam {baglam}");
        let (kayitlar, sayilar) = topla(&format!("{satir}\nsonraki satır"));
        assert_eq!(sayilar.kayit, 1);
        let kayit = &kayitlar[0];
        assert_eq!(kayit.mesaj, "Dev bağlam");
        assert!(kayit.baglam.len() <= BASLIK_SINIRI);
        assert!(baglam.starts_with(&kayit.baglam));
        assert_eq!(kayit.devam, ["sonraki satır"]);
        let yeniden = kayit_baslangici(&SatirBicimi::default(), &satir).unwrap();
        assert_eq!(yeniden.mesaj(), kayit.mesaj);
        assert_eq!(yeniden.baglam(), kayit.baglam);
        // JSON kaydının dev mesajı da
        let json = format!(
            r#"{{"message":"{}","level_name":"INFO","datetime":"2026-10-24T10:00:00+00:00"}}"#,
            "ş".repeat(1 << 20)
        );
        let kayit = kayit_baslangici(&SatirBicimi::default(), &json).unwrap();
        assert_eq!(kayit.govde.len(), BASLIK_SINIRI);
        assert_eq!(kayit.mesaj().len(), MESAJ_SINIRI);
    }

    #[test]
    fn dev_mesajin_basi_kullanilir() {
        // İki baytlık harflerle 128 KB'lık bir mesaj: ilk 64 KB'ı kullanılır
        let mesaj = "ç".repeat(MESAJ_SINIRI);
        let satir = format!("[2026-10-24 10:00:00] local.ERROR: {mesaj} {{\"a\":1}}");
        let kayit = baslik_ayristir(&satir).unwrap();
        assert_eq!(kayit.mesaj().len(), MESAJ_SINIRI);
        assert!(mesaj.starts_with(kayit.mesaj()));
        assert_eq!(kayit.baglam(), r#"{"a":1}"#);
        // Bir harf ortasından bölünmez
        let satir = format!("[2026-10-24 10:00:00] local.ERROR: a{mesaj}");
        let kayit = baslik_ayristir(&satir).unwrap();
        assert_eq!(kayit.mesaj().len(), MESAJ_SINIRI - 1);
        assert_eq!(bayt_siniri("abç", 3), "ab");
        assert_eq!(bayt_siniri("abç", 4), "abç");
        assert_eq!(bayt_siniri("abç", 10), "abç");
        assert_eq!(bayt_siniri("", 0), "");
    }
}
