//! Girdiyi satır satır okur: dosya ya da standart girdi, baştan sona tek geçişte.
//!
//! Dosyanın tamamı belleğe alınmaz. Her satır okunur, kayıt toplayıcıya verilir ve bırakılır;
//! bellekte o an okunan satır ve toplanmakta olan kayıt durur. Satır sonları `str::lines` gibi
//! ele alınır: `\n` ya da `\r\n`.
//!
//! Geçersiz UTF-8 baytları dosyanın tamamını reddetmek yerine � ile değiştirilir. `\n` hiçbir
//! çok baytlı UTF-8 karakterinin parçası olamayacağı için bu, satır satır yapılınca da dosyanın
//! tamamına yapılmış gibi sonuç verir.
//!
//! Bir kaydın mesajı sonradan gerekirse (ani artışın örneği) kayıt yeniden okunur: her
//! `DIZIN_ARALIGI` kayıtta bir, kaydın girdideki bayt konumu saklanır (seyrek dizin). Aranan
//! kaydın bloğunun başına atlanır, oradan en fazla o kadar kayıt okunur. Kayıtlar ilk okumadaki
//! gibi, devam satırlarıyla birlikte toplanır: PHP'nin istisna metninde kaydın mesajı devam
//! satırlarındadır. Bulunan kaydın maskeli mesajı ve seviyesi depodakiyle karşılaştırılır:
//! girdi okunduktan sonra değiştiyse (ör. log döndürülürken `copytruncate` ile kesilip yeniden
//! yazıldıysa) yanlış bir kayıt örnek olmaz.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{self, BufRead, Read, Seek, SeekFrom, Write};

use crate::datetime::{DateTime, TimeZone, ZoneConverter};
use crate::filtre::{CozulmusFiltre, LogunSonu};
use crate::kayit::{
    Baglam, BaslangicTarayici, Kayit, KayitAlici, KayitBilgisi, KayitToplayici, SatirSayilari,
    Seviye,
};
use crate::mask::Masker;
use crate::satir_bicimi::SatirBicimi;

/// Bir satırın en fazla bu kadar baytı (256 MB) okunur; ötesi atlanır. Gerçek bir logda en
/// uzun satırlar, bağlamında dev bir SQL sorgusu taşıyan istisnalardır; onlar da bunun çok
/// altındadır. Sınır, satır sonu olmayan dev bir dosyanın belleği doldurmasını önler.
pub const SATIR_SINIRI: usize = 256 << 20;

/// Seyrek dizinin ilk aralığı: her bu kadar kayıtta bir kaydın konumu saklanır.
pub const DIZIN_ARALIGI: usize = 1024;
/// Dizin bu kadar kayda varınca aralık iki katına çıkar. İlk aralıkla 67 milyon kayıt.
const DIZIN_YERI: usize = 1 << 16;

/// Seyrek dizin: bazı kayıtların depodaki sıra numarası ve başlık satırının girdideki konumu,
/// sıra numarasına göre artan. Her `aralik` kayıtta bir kayıt girer; canlı izlemede
/// döndürülen dosyanın ilk kaydı da (`Depo::yeni_girdi`): konumlar yeni dosyada sıfırdan
/// sayılır, onun bloğundaki kayıtlar eski dosyanın konumlarıyla aranamaz. Birden çok dosya
/// okunurken her dosyanın ilk kaydı da girer (`Depo::yeni_dosya`) ve her dizin kaydı hangi
/// dosyada olduğunu bilir: bir blok hep tek bir dosyadadır. Bir kayıt, sırası
/// ondan büyük olmayan en son dizin kaydından başlanarak bulunur.
///
/// Dizin logla birlikte büyümez: `DIZIN_YERI` kayda varınca aralık iki katına çıkar, dizin kayıtlarının
/// yarısı atılır. Bir kaydı bulmak için okunan blok o kadar uzar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeyrekDizin {
    kayitlar: Vec<DizinKaydi>,
    aralik: usize,
    /// `kayitlar` bu boya varınca seyreltilir.
    yer: usize,
}

impl Default for SeyrekDizin {
    fn default() -> Self {
        SeyrekDizin {
            kayitlar: Vec::new(),
            aralik: DIZIN_ARALIGI,
            yer: DIZIN_YERI,
        }
    }
}

/// Dizindeki bir kayıt ve okumaya ondan başlamak için gerekenler. Satırın nasıl okunacağı
/// önceki satırlara da bağlıdır; onlar yeniden okunmadığı için bağlamı saklanır.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct DizinKaydi {
    sira: usize,
    /// Kaydın dosyası: okunma sırasıyla kaçıncı.
    dosya: usize,
    /// Bir girdinin ilk kaydı mı? Seyreltilirken kalır: blok başka bir dosyadan başlayamaz.
    girdi_basi: bool,
    konum: u64,
    /// Kaydın satırındaki yeri: aynı satırda ondan önce başka kayıtlar olabilir.
    parca: u32,
    baglam: Baglam,
    /// Bozuk bir JSON kaydının önceki kayıttan aldığı zaman; öteki kayıtlarda boş.
    zaman: String,
}

impl SeyrekDizin {
    /// Sırası bu olan kaydın konumu, dosyanın ilk kaydı olmasa da saklanır mı?
    pub fn sirasi_geldi(&self, sira: usize) -> bool {
        // Aralık ikinin kuvvetidir; her kayıtta sorulur, bölme pahalıdır
        sira & (self.aralik - 1) == 0
    }

    /// Bir kaydı ekler; sıra numaraları artarak eklenir. `dosya`: kaydın okunan kaçıncı
    /// dosyada olduğu. `girdi_basi`: kayıt o girdinin ilk kaydı mı? `bozuk_zamani`: kayıt bozuk bir
    /// JSON satırıysa (`Kayit::bozuk`) zamanı, değilse boş.
    pub fn ekle(
        &mut self,
        sira: usize,
        dosya: usize,
        girdi_basi: bool,
        bozuk_zamani: &str,
        bilgi: KayitBilgisi,
    ) {
        self.dizine(DizinKaydi {
            sira,
            dosya,
            girdi_basi,
            konum: bilgi.konum,
            parca: bilgi.parca,
            baglam: bilgi.baglam,
            zaman: bozuk_zamani.to_owned(),
        });
    }

    fn dizine(&mut self, kayit: DizinKaydi) {
        debug_assert!(
            self.kayitlar
                .last()
                .is_none_or(|onceki| onceki.sira < kayit.sira),
            "dizin sıraya göre artmalı"
        );
        if self.kayitlar.len() >= self.yer {
            self.aralik *= 2;
            let aralik = self.aralik;
            self.kayitlar
                .retain(|kayit| kayit.girdi_basi || kayit.sira.is_multiple_of(aralik));
            // Çok sayıda dosyanın ilk kayıtları atılamaz: her eklemede yeniden denenmez
            self.yer = DIZIN_YERI.max(2 * self.kayitlar.len());
        }
        self.kayitlar.push(kayit);
    }

    /// `sira`. kaydı içeren bloğun başı: sırası `sira`dan büyük olmayan en son dizin kaydı.
    /// Dizin boşsa ya da ilk kaydı `sira`dan sonraysa None.
    fn blok(&self, sira: usize) -> Option<&DizinKaydi> {
        let sonraki = self.kayitlar.partition_point(|kayit| kayit.sira <= sira);
        sonraki.checked_sub(1).map(|no| &self.kayitlar[no])
    }

    /// Dizindeki kayıtlar: (sıra, konum).
    #[cfg(test)]
    pub fn kayitlar(&self) -> Vec<(usize, u64)> {
        self.kayitlar
            .iter()
            .map(|kayit| (kayit.sira, kayit.konum))
            .collect()
    }
}

#[cfg(test)]
impl FromIterator<(usize, u64)> for SeyrekDizin {
    fn from_iter<T: IntoIterator<Item = (usize, u64)>>(kayitlar: T) -> Self {
        let mut dizin = SeyrekDizin::default();
        for (sira, konum) in kayitlar {
            dizin.dizine(DizinKaydi {
                sira,
                konum,
                ..DizinKaydi::default()
            });
        }
        dizin
    }
}

/// Satır okuyucu: satırları ve başlarının girdideki bayt konumunu verir.
pub struct SatirOkuyucu<R> {
    girdi: R,
    /// Son okunan satırın baytları; satırdan satıra yeniden kullanılır.
    tampon: Vec<u8>,
    /// Bir sonraki satırın başının konumu.
    konum: u64,
    /// Satırın en fazla okunacak baytı: `SATIR_SINIRI` (testlerde daha küçük).
    sinir: usize,
    gecersiz_utf8: bool,
}

impl<R: BufRead> SatirOkuyucu<R> {
    /// Girdinin başından okur.
    pub fn new(girdi: R) -> Self {
        SatirOkuyucu::konumdan(girdi, 0)
    }

    /// Girdinin içinde bir yerden okur; konumlar `konum`dan başlayarak sayılır.
    pub fn konumdan(girdi: R, konum: u64) -> Self {
        SatirOkuyucu {
            girdi,
            tampon: Vec::new(),
            konum,
            sinir: SATIR_SINIRI,
            gecersiz_utf8: false,
        }
    }

    /// Satırların en fazla `sinir` baytını okuyan bir okuyucu (testler için).
    #[cfg(test)]
    pub(crate) fn sinirli(girdi: R, sinir: usize) -> Self {
        SatirOkuyucu {
            sinir,
            ..SatirOkuyucu::new(girdi)
        }
    }

    /// Şimdiye kadar geçersiz UTF-8 baytı görüldü mü?
    pub fn gecersiz_utf8(&self) -> bool {
        self.gecersiz_utf8
    }

    /// Bir sonraki satırın başının konumu.
    pub fn konum(&self) -> u64 {
        self.konum
    }

    /// Bir sonraki satır (satır sonu olmadan) ve başının konumu; girdi bittiyse None.
    pub fn sonraki(&mut self) -> io::Result<Option<(Cow<'_, str>, u64)>> {
        self.tampon.clear();
        let bas = self.konum;
        // `take`: en fazla sınır kadar oku. `&mut` ile: okuyucu tüketilmez, ödünç alınır.
        let okunan = (&mut self.girdi)
            .take(self.sinir as u64)
            .read_until(b'\n', &mut self.tampon)?;
        if okunan == 0 {
            return Ok(None);
        }
        self.konum += okunan as u64;
        let mut satir_sonu = self.tampon.last() == Some(&b'\n');
        if !satir_sonu && okunan == self.sinir {
            if self.girdi.fill_buf()?.first() == Some(&b'\n') {
                // Satır sınıra tam sığdı; satır sonu hemen arkasında
                self.girdi.consume(1);
                self.konum += 1;
                satir_sonu = true;
            } else {
                // Satır sınırı aştı: kalanı satır sonuna kadar atlanır
                let atlanan = self.girdi.skip_until(b'\n')?;
                self.konum += atlanan as u64;
                // Kesilen yerde yarım kalan bir UTF-8 karakteri atılır; geçersiz bayt
                // sayılmasın. Girdi tam sınırda bittiyse satır kesilmemiştir.
                if atlanan > 0
                    && let Err(hata) = std::str::from_utf8(&self.tampon)
                    && hata.error_len().is_none()
                {
                    self.tampon.truncate(hata.valid_up_to());
                }
            }
        }
        // `str::lines` gibi: satır sonu `\n` ya da `\r\n`
        if satir_sonu {
            if self.tampon.last() == Some(&b'\n') {
                self.tampon.pop();
            }
            if self.tampon.last() == Some(&b'\r') {
                self.tampon.pop();
            }
        }
        Ok(Some((
            utf8_metin(&self.tampon, &mut self.gecersiz_utf8),
            bas,
        )))
    }
}

/// Baytların metni: geçerli UTF-8 ise kopyalanmadan; değilse geçersiz baytlar � olur ve
/// `gecersiz` işaretlenir.
///
/// Önce `str::from_utf8` denenir: geçerli metinde (hemen her satır) ASCII baytları sekizer
/// sekizer geçen hızlı bir denetimdir. `String::from_utf8_lossy` geçerli metni de bayt bayt
/// dolaşır; okumanın üçte biri kadar sürüyordu.
pub(crate) fn utf8_metin<'a>(baytlar: &'a [u8], gecersiz: &mut bool) -> Cow<'a, str> {
    match std::str::from_utf8(baytlar) {
        Ok(metin) => Cow::Borrowed(metin),
        Err(_) => {
            *gecersiz = true;
            String::from_utf8_lossy(baytlar)
        }
    }
}

/// Okumanın sonucu: satır sayıları ve geçersiz UTF-8 baytı görülüp görülmediği.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OkumaSonucu {
    pub sayilar: SatirSayilari,
    pub gecersiz_utf8: bool,
}

impl OkumaSonucu {
    /// Başka bir dosyanın sonucunu ekler.
    pub fn ekle(&mut self, oteki: OkumaSonucu) {
        // Alanlar tek tek açılır: yeni bir sayı eklenince burada unutulmasın
        let SatirSayilari {
            satir,
            kayit,
            devam,
            yetim,
            taninmayan_seviye,
            baska_bicim,
        } = oteki.sayilar;
        self.sayilar.satir += satir;
        self.sayilar.kayit += kayit;
        self.sayilar.devam += devam;
        self.sayilar.yetim += yetim;
        self.sayilar.taninmayan_seviye += taninmayan_seviye;
        self.sayilar.baska_bicim += baska_bicim;
        self.gecersiz_utf8 |= oteki.gecersiz_utf8;
    }
}

/// Girdiyi baştan sona okur; her kaydı tamamlanınca `alici`ya verir. `bicim`: satırların
/// biçimi.
pub fn oku<R: BufRead, A: KayitAlici + ?Sized>(
    girdi: R,
    bicim: &SatirBicimi,
    alici: &mut A,
) -> io::Result<OkumaSonucu> {
    let mut okuyucu = SatirOkuyucu::new(girdi);
    let mut toplayici = KayitToplayici::new(bicim.clone());
    while let Some((satir, konum)) = okuyucu.sonraki()? {
        toplayici.satir(&satir, konum, alici);
    }
    toplayici.bitir(alici);
    Ok(OkumaSonucu {
        sayilar: toplayici.sayilar(),
        gecersiz_utf8: okuyucu.gecersiz_utf8,
    })
}

/// Girdiyi baştan sona tarar ve en yeni kaydın zamanını, raporun saat diliminde bulur. Dosyanın
/// tarihinden (`SatirBicimi::tarih`) ileride olan kayıtlar ayrı tutulur (`LogunSonu`).
/// `dilim`: `--saat-dilimi`; None ise depodaki gibi logdan belirlenir.
///
/// Logun sonuna göre çözülen filtreler (`--son 2sa`, `--baslangic 15:00`) için bir ön taramadır.
/// Kayıtlar toplanmaz: yalnızca bir kaydın başladığı satırlara bakılır.
pub fn en_yeni_zaman<R: BufRead>(
    girdi: R,
    bicim: &SatirBicimi,
    dilim: Option<TimeZone>,
) -> io::Result<LogunSonu> {
    dosyadaki_en_yeni_zaman(girdi, bicim, &mut ZoneConverter::new(dilim))
}

/// `en_yeni_zaman`, birden çok dosyanın her biri için: dosyalar depodaki sırayla ve aynı
/// çeviriciyle taranır, raporun saat dilimi öncekilerden bulunmuş olabilir.
pub fn dosyadaki_en_yeni_zaman<R: BufRead>(
    girdi: R,
    bicim: &SatirBicimi,
    cevirici: &mut ZoneConverter,
) -> io::Result<LogunSonu> {
    let mut okuyucu = SatirOkuyucu::new(girdi);
    let mut tarayici = BaslangicTarayici::new(bicim);
    let sinir = bicim.tarih().map(LogunSonu::siniri);
    let mut sonu = LogunSonu::default();
    while let Some((satir, konum)) = okuyucu.sonraki()? {
        tarayici.satir(&satir, konum, |kayit| {
            let (zaman, _) = cevirici.convert(kayit.zaman());
            sonu.ekle(zaman, sinir);
        });
    }
    Ok(sonu)
}

/// Girdinin ilk kaydının zamanı; hiç kayıt yoksa None. Kaydın başladığı satırdan sonrası
/// okunmaz.
pub fn ilk_zaman<R: BufRead>(
    girdi: R,
    bicim: &SatirBicimi,
    cevirici: &mut ZoneConverter,
) -> io::Result<Option<DateTime>> {
    let mut okuyucu = SatirOkuyucu::new(girdi);
    let mut tarayici = BaslangicTarayici::new(bicim);
    let mut ilk = None;
    while let Some((satir, konum)) = okuyucu.sonraki()? {
        tarayici.satir(&satir, konum, |kayit| {
            ilk.get_or_insert_with(|| cevirici.convert(kayit.zaman()).0);
        });
        if ilk.is_some() {
            break;
        }
    }
    Ok(ilk)
}

/// Okunan her baytı bir kopyaya da yazan okuyucu. Standart girdi yalnızca bir kez
/// okunabildiği için, sonradan yeniden okunması gerekecekse geçici bir dosyaya kopyalanır.
///
/// Kopyaya yazmak başarısız olursa (disk dolu) okuma sürer, hata `bitir`de döner.
pub struct Kopyalayan<R, W> {
    ic: R,
    kopya: W,
    hata: Option<io::Error>,
}

impl<R: BufRead, W: Write> Kopyalayan<R, W> {
    pub fn new(ic: R, kopya: W) -> Self {
        Kopyalayan {
            ic,
            kopya,
            hata: None,
        }
    }

    /// Kopyayı döndürür; yazılırken bir hata olduysa o hatayı.
    pub fn bitir(self) -> io::Result<W> {
        match self.hata {
            Some(hata) => Err(hata),
            None => Ok(self.kopya),
        }
    }
}

impl<R: BufRead, W: Write> Read for Kopyalayan<R, W> {
    fn read(&mut self, tampon: &mut [u8]) -> io::Result<usize> {
        let okunan = self.ic.read(tampon)?;
        if self.hata.is_none()
            && let Err(hata) = self.kopya.write_all(&tampon[..okunan])
        {
            self.hata = Some(hata);
        }
        Ok(okunan)
    }
}

impl<R: BufRead, W: Write> BufRead for Kopyalayan<R, W> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.ic.fill_buf()
    }

    /// Tüketilen baytlar tüketilmeden önce kopyaya yazılır. `fill_buf` burada yeni bir şey
    /// okumaz: tamponda daha önce verilen baytlar durmaktadır. Hiçbir şey tüketilmiyorsa
    /// tampona hiç bakılmaz: tampon boşken `fill_buf` girdiden okurdu (terminalde bir satır
    /// daha beklerdi).
    fn consume(&mut self, miktar: usize) {
        if miktar == 0 {
            return;
        }
        if self.hata.is_none() {
            // Alanlar ayrı ayrı ödünç alınır: tampon `ic`ten, yazılan `kopya`ya
            match self.ic.fill_buf() {
                Ok(tampon) => {
                    if let Err(hata) = self.kopya.write_all(&tampon[..miktar]) {
                        self.hata = Some(hata);
                    }
                }
                Err(hata) => self.hata = Some(hata),
            }
        }
        self.ic.consume(miktar);
    }
}

/// Girdiden yeniden okunacak bir kayıt: sıra numarası ve depodaki halinden bilinenler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrnekIstegi<'a> {
    pub sira: usize,
    /// Kaydın maskeli mesajı.
    pub maskeli: &'a str,
    pub seviye: Seviye,
}

/// Bir kaydın mesajını sonradan bulmak için girdiyi yeniden okuyan kaynak.
pub trait OrnekKaynagi {
    /// İstenen kayıtların maskelenmemiş mesajları, sıra numaralarıyla. Bulunamayan kayıt
    /// sonuçta yer almaz: girdi bu arada kısaldıysa ya da o sıradaki kaydın maskeli mesajı ve
    /// seviyesi istenene uymuyorsa (girdi bu arada değiştiyse).
    fn mesajlar(&mut self, istekler: &[OrnekIstegi<'_>]) -> io::Result<HashMap<usize, String>>;

    /// Yeniden okunurken girdinin okunduktan sonra değiştiği anlaşıldı mı?
    fn degisti(&self) -> bool {
        false
    }
}

/// Okunan kaçıncı dosyanın açılacağını alıp o dosyayı baştan açan işlev.
type DosyaAcan<'d, R> = Box<dyn FnMut(usize) -> io::Result<R> + 'd>;

/// Yeniden okunabilen bir girdi (dosya ya da kopyası; ya da birden çoğu) ve seyrek dizini.
pub struct YenidenOkuyucu<'d, R> {
    /// Açık olan dosya ve okunan kaçıncı dosya olduğu.
    acik: Option<(usize, R)>,
    /// Öteki dosyaları açar; tek girdide yoktur.
    ac: Option<DosyaAcan<'d, R>>,
    dizin: SeyrekDizin,
    /// Depo filtreliyse aynı filtre: sıra numaraları yalnızca filtreye uyan kayıtlar
    /// arasındadır, yeniden okurken de öyle sayılır.
    filtre: Option<CozulmusFiltre>,
    /// Filtre raporun saat dilimindedir: kayıtlar depodaki gibi çevrilir. Çevirici deponun
    /// bulduğu dilimle başlar; dilim belliyken her kaydın zamanı yalnızca kendisine bağlıdır,
    /// logun ortasından okumaya başlamak sonucu değiştirmez.
    cevirici: ZoneConverter,
    /// Satırların biçimi: ilk okumadaki gibi, dosya dosya.
    bicimler: Vec<SatirBicimi>,
    /// Bulunan kayıt istenen mi diye mesajı maskeler; depodaki gibi.
    maskeleyici: Masker,
    degisti: bool,
}

impl<'d, R: BufRead + Seek> YenidenOkuyucu<'d, R> {
    /// `dilim`: deponun saat dilimi (`Depo::saat_dilimi`).
    pub fn new(
        girdi: R,
        dizin: SeyrekDizin,
        filtre: Option<CozulmusFiltre>,
        dilim: Option<TimeZone>,
    ) -> Self {
        YenidenOkuyucu {
            acik: Some((0, girdi)),
            ac: None,
            dizin,
            filtre,
            cevirici: ZoneConverter::new(dilim),
            bicimler: Vec::new(),
            maskeleyici: Masker::default(),
            degisti: false,
        }
    }

    /// Birden çok dosyayı yeniden okur. `ac`: okunan kaçıncı dosyanın gerektiğini alır, onu
    /// baştan açar; aynı anda yalnızca biri açıktır.
    pub fn cok_dosyali(
        ac: impl FnMut(usize) -> io::Result<R> + 'd,
        dizin: SeyrekDizin,
        filtre: Option<CozulmusFiltre>,
        dilim: Option<TimeZone>,
    ) -> Self {
        YenidenOkuyucu {
            acik: None,
            ac: Some(Box::new(ac)),
            dizin,
            filtre,
            cevirici: ZoneConverter::new(dilim),
            bicimler: Vec::new(),
            maskeleyici: Masker::default(),
            degisti: false,
        }
    }

    /// İstenen dosyayı açar (zaten açıksa bir şey yapmaz). Dosya bu arada silindiyse false.
    fn dosyaya_gec(&mut self, no: usize) -> io::Result<bool> {
        if let Some(ac) = &mut self.ac
            && self.acik.as_ref().is_none_or(|(acik, _)| *acik != no)
        {
            self.acik = match ac(no) {
                Ok(dosya) => Some((no, dosya)),
                Err(hata) if hata.kind() == io::ErrorKind::NotFound => None,
                Err(hata) => return Err(hata),
            };
        }
        Ok(self.acik.is_some())
    }

    /// Satırları Laravel'inkinden başka bir biçimde okur (`--desen`, `--zaman-bicimi`).
    pub fn bicimle(self, bicim: SatirBicimi) -> Self {
        self.bicimlerle(vec![bicim])
    }

    /// `bicimle`, okunan her dosyanın biçimiyle: dosyaların tarihleri farklıdır.
    pub fn bicimlerle(self, bicimler: Vec<SatirBicimi>) -> Self {
        YenidenOkuyucu { bicimler, ..self }
    }

    /// Mesajları deponun maskelediği gibi maskeler (`Depo::maskeleyici`).
    pub fn maskeyle(self, maskeleyici: Masker) -> Self {
        YenidenOkuyucu {
            maskeleyici,
            ..self
        }
    }
}

/// Bir bloğun kayıtlarını sırayla sayıp istenenleri bulan alıcı. Sıra numaraları yalnızca
/// depoya giren kayıtlar arasındadır.
struct Arayan<'b, 'i> {
    filtre: Option<&'b CozulmusFiltre>,
    maskeleyici: &'b Masker,
    cevirici: &'b mut ZoneConverter,
    /// Bloğun ilk kaydının satırı ve o satırdaki yeri: satırın ondan önceki kayıtları önceki
    /// bloktadır.
    bas: (u64, u32),
    /// Bir sonraki kaydın sıra numarası.
    siradaki: usize,
    /// Bloktaki, henüz gelmemiş istekler; sıralı.
    aranan: &'b [&'b OrnekIstegi<'i>],
    bulunanlar: &'b mut HashMap<usize, String>,
    degisti: &'b mut bool,
}

impl KayitAlici for Arayan<'_, '_> {
    fn kayit(&mut self, kayit: &Kayit<'_>, bilgi: KayitBilgisi) {
        if (bilgi.konum, bilgi.parca) < self.bas {
            return;
        }
        let Some((istek, kalan)) = self.aranan.split_first() else {
            return;
        };
        if !depoda_mi(self.filtre, self.cevirici, kayit) {
            return;
        }
        if self.siradaki == istek.sira {
            if kayit.seviye() == istek.seviye
                && self.maskeleyici.mask(kayit.mesaj()) == istek.maskeli
            {
                self.bulunanlar.insert(istek.sira, kayit.mesaj().to_owned());
            } else {
                *self.degisti = true;
            }
            self.aranan = kalan;
        }
        self.siradaki += 1;
    }
}

/// Kayıt depoya girmiş miydi? Filtre yoksa her kayıt girer.
fn depoda_mi(
    filtre: Option<&CozulmusFiltre>,
    cevirici: &mut ZoneConverter,
    kayit: &Kayit<'_>,
) -> bool {
    filtre.is_none_or(|filtre| {
        let (zaman, _) = cevirici.convert(kayit.zaman());
        filtre.gecer(zaman.epoch_seconds(), kayit.seviye())
    })
}

impl<R: BufRead + Seek> OrnekKaynagi for YenidenOkuyucu<'_, R> {
    fn mesajlar(&mut self, istekler: &[OrnekIstegi<'_>]) -> io::Result<HashMap<usize, String>> {
        let mut istenenler: Vec<&OrnekIstegi<'_>> = istekler.iter().collect();
        istenenler.sort_unstable_by_key(|istek| istek.sira);
        istenenler.dedup_by_key(|istek| istek.sira);
        let mut bulunanlar = HashMap::new();
        // Aynı bloktaki kayıtlar tek okumada bulunur
        let bloklar: Vec<_> = istenenler
            .chunk_by(|a, b| self.dizin.blok(a.sira) == self.dizin.blok(b.sira))
            .collect();
        for blok in bloklar {
            let Some(ilk) = self.dizin.blok(blok[0].sira).cloned() else {
                continue;
            };
            if !self.dosyaya_gec(ilk.dosya)? {
                self.degisti = true;
                continue;
            }
            let (_, girdi) = self.acik.as_mut().expect("dosyaya_gec açtı");
            girdi.seek(SeekFrom::Start(ilk.konum))?;
            let mut okuyucu = SatirOkuyucu::konumdan(girdi, ilk.konum);
            // Tek biçim verildiyse bütün dosyalarındır (canlı izlemede döndürülen dosya)
            let bicim = self.bicimler.get(ilk.dosya).or(self.bicimler.last());
            let bicim = bicim.cloned().unwrap_or_default();
            let mut toplayici = KayitToplayici::ortadan(bicim, ilk.baglam, &ilk.zaman);
            // Alanlar ayrı ayrı ödünç alınır: okuyucu girdiyi, arayan çeviriciyi
            let mut arayan = Arayan {
                filtre: self.filtre.as_ref(),
                maskeleyici: &self.maskeleyici,
                cevirici: &mut self.cevirici,
                bas: (ilk.konum, ilk.parca),
                siradaki: ilk.sira,
                aranan: blok,
                bulunanlar: &mut bulunanlar,
                degisti: &mut self.degisti,
            };
            // Bir kayıt, ardından gelen kayıt başlayınca tamamlanır: aranan son kayıttan
            // sonraki kaydın başlığına kadar okunur
            while !arayan.aranan.is_empty() {
                match okuyucu.sonraki()? {
                    Some((satir, konum)) => toplayici.satir(&satir, konum, &mut arayan),
                    None => {
                        toplayici.bitir(&mut arayan);
                        // Girdi kısalmış
                        if !arayan.aranan.is_empty() {
                            *arayan.degisti = true;
                        }
                        break;
                    }
                }
            }
        }
        Ok(bulunanlar)
    }

    fn degisti(&self) -> bool {
        self.degisti
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::kayit::deneme::ToplananKayit;
    use crate::mask::mask;
    use crate::saatli::gunleri_bul;
    use std::io::Cursor;

    /// Girdiyi satırlarına ayırır: (satır, konum)
    fn satirlar(girdi: &[u8]) -> (Vec<(String, u64)>, bool) {
        let mut okuyucu = SatirOkuyucu::new(girdi);
        let mut satirlar = Vec::new();
        while let Some((satir, konum)) = okuyucu.sonraki().unwrap() {
            satirlar.push((satir.into_owned(), konum));
        }
        (satirlar, okuyucu.gecersiz_utf8)
    }

    #[test]
    fn satir_sonlari_lines_gibi() {
        for metin in [
            "",
            "a",
            "a\n",
            "a\r\n",
            "a\r",
            "a\r\r\n",
            "\n",
            "\r\n",
            "a\nb",
            "a\n\nb\n",
            "a\rb\n",
            "a\n\r",
            "ş\r\nğ\nü",
        ] {
            let (okunan, gecersiz) = satirlar(metin.as_bytes());
            let beklenen: Vec<&str> = metin.lines().collect();
            let okunan_metinler: Vec<&str> =
                okunan.iter().map(|(satir, _)| satir.as_str()).collect();
            assert_eq!(okunan_metinler, beklenen, "{metin:?}");
            assert!(!gecersiz);
        }
        // Konumlar satırların ilk baytıdır
        let (okunan, _) = satirlar("ab\r\nç\n\nd".as_bytes());
        let konumlar: Vec<u64> = okunan.iter().map(|&(_, konum)| konum).collect();
        assert_eq!(konumlar, [0, 4, 7, 8]);
    }

    #[test]
    fn gecersiz_utf8_satir_satir_degistirilir() {
        // Bozuk baytlar: tek başına devam baytı, yarım kalmış üç baytlık karakter (satır
        // sonundan önce), geçersiz başlangıç baytı
        let girdi: &[u8] = b"a\x80b\n\xe2\x82\nok\n\xff";
        let (okunan, gecersiz) = satirlar(girdi);
        assert!(gecersiz);
        let tamami = String::from_utf8_lossy(girdi);
        let beklenen: Vec<&str> = tamami.lines().collect();
        let okunan_metinler: Vec<&str> = okunan.iter().map(|(satir, _)| satir.as_str()).collect();
        assert_eq!(okunan_metinler, beklenen);
    }

    /// Girdiyi satırların en fazla `sinir` baytını okuyarak satırlarına ayırır.
    fn sinirli_satirlar(girdi: &[u8], sinir: usize) -> (Vec<(String, u64)>, bool) {
        let mut okuyucu = SatirOkuyucu::sinirli(girdi, sinir);
        let mut satirlar = Vec::new();
        while let Some((satir, konum)) = okuyucu.sonraki().unwrap() {
            satirlar.push((satir.into_owned(), konum));
        }
        (satirlar, okuyucu.gecersiz_utf8)
    }

    #[test]
    fn uzun_satir_kesilir_konumlar_bozulmaz() {
        const SINIR: usize = 64;
        // Sınırı aşan satır: ilk SINIR baytı kalır, kalanı atlanır; sonraki satırın konumu
        // yine doğrudur. Kesilen yerde yarım kalan "ş" (2 bayt) atılır.
        let mut girdi = vec![b'x'; SINIR - 1];
        girdi.extend_from_slice("şyyy\nsonraki\n".as_bytes());
        let (okunan, gecersiz) = sinirli_satirlar(&girdi, SINIR);
        assert!(!gecersiz);
        assert_eq!(okunan.len(), 2);
        assert_eq!(okunan[0].0.len(), SINIR - 1);
        assert_eq!(okunan[1], ("sonraki".to_string(), (SINIR + 5) as u64));

        // Sınır tam satır sonuna denk gelirse satır kesilmez
        let mut girdi = vec![b'x'; SINIR - 1];
        girdi.extend_from_slice(b"\nsonraki");
        let (okunan, _) = sinirli_satirlar(&girdi, SINIR);
        assert_eq!(okunan[0].0.len(), SINIR - 1);
        assert_eq!(okunan[1], ("sonraki".to_string(), SINIR as u64));

        // Satır sınıra tam sığıyor, satır sonu hemen arkasında: kesilmiş sayılmaz. CRLF'deki
        // \r de `str::lines`'taki gibi atılır.
        for son in ["\n", "\r\n"] {
            let mut girdi = vec![b'x'; SINIR + 1 - son.len()];
            girdi.extend_from_slice(son.as_bytes());
            girdi.extend_from_slice(b"sonraki");
            let (okunan, _) = sinirli_satirlar(&girdi, SINIR);
            let beklenen: Vec<&str> = std::str::from_utf8(&girdi).unwrap().lines().collect();
            let metinler: Vec<&str> = okunan.iter().map(|(satir, _)| satir.as_str()).collect();
            assert_eq!(metinler, beklenen, "{son:?}");
            assert_eq!(okunan[1].1, girdi.len() as u64 - 7);
        }

        // Girdi tam sınırda bitiyor: satır kesilmemiştir, sondaki yarım karakter de geçersiz
        // UTF-8 olarak kalır (dosyanın tamamı okunsaydı da öyle olurdu)
        let mut girdi = vec![b'x'; SINIR - 1];
        girdi.push("ş".as_bytes()[0]);
        let (okunan, gecersiz) = sinirli_satirlar(&girdi, SINIR);
        assert!(gecersiz);
        assert_eq!(okunan.len(), 1);
        assert!(okunan[0].0.ends_with('\u{fffd}'));
    }

    #[test]
    fn oku_kayitlari_ve_sayilari_verir() {
        let metin = "#1 yetim\n[2026-10-24 10:00:00] local.ERROR: Bir\nayrıntı\n\
                     [2026-10-24 10:00:01] local.INFO: İki";
        let mut kayitlar: Vec<ToplananKayit> = Vec::new();
        let sonuc = oku(metin.as_bytes(), &SatirBicimi::default(), &mut kayitlar).unwrap();
        assert_eq!(
            sonuc.sayilar,
            SatirSayilari {
                satir: 4,
                kayit: 2,
                devam: 1,
                yetim: 1,
                taninmayan_seviye: 0,
                baska_bicim: 0,
            }
        );
        assert!(!sonuc.gecersiz_utf8);
        assert_eq!(kayitlar[0].devam, ["ayrıntı"]);
        assert_eq!(
            kayitlar[1].bilgi.konum,
            metin.find("[2026-10-24 10:00:01]").unwrap() as u64
        );
    }

    #[test]
    fn kopyalayan_her_bayti_kopyalar() {
        // Kopya girdinin aynısıdır: konumlar kopyada da geçerli
        let mut girdi = b"[2026-10-24 10:00:00] local.INFO: a\r\n".to_vec();
        girdi.extend(vec![b'z'; 300_000]);
        girdi.extend_from_slice(b"\n[2026-10-24 10:00:01] local.INFO: b");
        let mut kopyalayan = Kopyalayan::new(io::BufReader::new(&girdi[..]), Vec::new());
        let mut kayitlar: Vec<ToplananKayit> = Vec::new();
        oku(&mut kopyalayan, &SatirBicimi::default(), &mut kayitlar).unwrap();
        assert_eq!(kayitlar.len(), 2);
        assert_eq!(kopyalayan.bitir().unwrap(), girdi);

        // Sınırı aşan satırın atlanan kalanı da kopyalanır
        let mut kopyalayan = Kopyalayan::new(io::BufReader::new(&girdi[..]), Vec::new());
        let mut okuyucu = SatirOkuyucu::sinirli(&mut kopyalayan, 1_000);
        let mut satir_sayisi = 0;
        while okuyucu.sonraki().unwrap().is_some() {
            satir_sayisi += 1;
        }
        assert_eq!(satir_sayisi, 3);
        assert_eq!(kopyalayan.bitir().unwrap(), girdi);
    }

    /// `fill_buf` çağrılarını sayan bir okuyucu.
    struct SayanOkuyucu<'a> {
        ic: &'a [u8],
        doldurma: usize,
    }

    impl Read for SayanOkuyucu<'_> {
        fn read(&mut self, tampon: &mut [u8]) -> io::Result<usize> {
            self.ic.read(tampon)
        }
    }

    impl BufRead for SayanOkuyucu<'_> {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            self.doldurma += 1;
            Ok(self.ic)
        }

        fn consume(&mut self, miktar: usize) {
            self.ic = &self.ic[miktar..];
        }
    }

    #[test]
    fn kopyalayan_bos_tuketimde_girdiye_bakmaz() {
        // Girdi bittikten sonra `consume(0)` girdiden yeniden okumamalı: terminalden okunurken
        // bu, Ctrl+D'ye ikinci kez basmayı gerektirirdi
        let mut kopyalayan = Kopyalayan::new(
            SayanOkuyucu {
                ic: b"",
                doldurma: 0,
            },
            Vec::new(),
        );
        kopyalayan.consume(0);
        assert_eq!(kopyalayan.ic.doldurma, 0);
        let mut kayitlar: Vec<ToplananKayit> = Vec::new();
        oku(&mut kopyalayan, &SatirBicimi::default(), &mut kayitlar).unwrap();
        // `read_until` girdinin sonunu bir kez görür
        assert_eq!(kopyalayan.ic.doldurma, 1);
    }

    /// `adet` kayıtlık bir log; arada devam satırları, JSON kayıtları ve BOM'lu satırlar.
    fn uzun_log(adet: usize) -> String {
        let mut satirlar = vec!["öncesinden kalma bir satır".to_string()];
        for sira in 0..adet {
            match sira % 4 {
                0 => satirlar.push(format!(
                    "[2026-10-24 10:00:00] local.ERROR: Hata {sira} {{\"exception\":\"x\"}}\n[stacktrace]\n#0 {{main}}"
                )),
                1 => satirlar.push(format!(
                    r#"{{"message":"JSON \"{sira}\"\nikinci satır","level_name":"INFO","datetime":"2026-10-24T10:00:00+00:00"}}"#
                )),
                2 => satirlar.push(format!("\u{feff}[2026-10-24 10:00:00] local.INFO: BOM {sira}")),
                _ => satirlar.push(format!("[2026-10-24 10:00:00] local.DEBUG: Düz {sira}\r")),
            }
        }
        satirlar.join("\n")
    }

    /// Bir logun kayıtlarını okur; seyrek dizini de kurar.
    fn dizinle_oku(metin: &str) -> (Vec<ToplananKayit>, SeyrekDizin) {
        let mut kayitlar: Vec<ToplananKayit> = Vec::new();
        oku(metin.as_bytes(), &SatirBicimi::default(), &mut kayitlar).unwrap();
        let dizin = kayitlar
            .iter()
            .filter(|kayit| kayit.bilgi.sira.is_multiple_of(DIZIN_ARALIGI))
            .map(|kayit| (kayit.bilgi.sira, kayit.bilgi.konum))
            .collect();
        (kayitlar, dizin)
    }

    /// Kayıtların maskeli mesajları; istekler bunları ödünç alır.
    fn maskeliler(kayitlar: &[ToplananKayit]) -> Vec<String> {
        kayitlar
            .iter()
            .map(|kayit| mask(&kayit.mesaj).into_owned())
            .collect()
    }

    /// Sıra numaraları verilen kayıtların istekleri.
    fn istekler<'a>(
        siralar: &[usize],
        kayitlar: &[ToplananKayit],
        maskeliler: &'a [String],
    ) -> Vec<OrnekIstegi<'a>> {
        siralar
            .iter()
            .map(|&sira| OrnekIstegi {
                sira,
                maskeli: &maskeliler[sira.min(maskeliler.len() - 1)],
                seviye: kayitlar[sira.min(kayitlar.len() - 1)].seviye,
            })
            .collect()
    }

    #[test]
    fn kayitlar_seyrek_dizinle_yeniden_bulunur() {
        let metin = uzun_log(3 * DIZIN_ARALIGI + 7);
        let (kayitlar, dizin) = dizinle_oku(&metin);
        assert_eq!(dizin.kayitlar().len(), 4);
        let maskeliler = maskeliler(&kayitlar);
        let mut kaynak = YenidenOkuyucu::new(Cursor::new(metin.as_bytes()), dizin, None, None);
        // Blok sınırları, ilk ve son kayıt, aynı bloktan birkaç kayıt, tekrar ve sırasızlık
        let aranan = [
            0,
            1,
            DIZIN_ARALIGI - 1,
            DIZIN_ARALIGI,
            DIZIN_ARALIGI + 1,
            2 * DIZIN_ARALIGI + 500,
            2 * DIZIN_ARALIGI + 3,
            3 * DIZIN_ARALIGI + 6,
            DIZIN_ARALIGI,
        ];
        let bulunan = kaynak
            .mesajlar(&istekler(&aranan, &kayitlar, &maskeliler))
            .unwrap();
        assert_eq!(bulunan.len(), 8);
        for sira in aranan {
            assert_eq!(bulunan[&sira], kayitlar[sira].mesaj, "{sira}");
        }
        // Bütün kayıtlar tek tek de bulunur
        let hepsi: Vec<usize> = (0..kayitlar.len()).collect();
        let bulunan = kaynak
            .mesajlar(&istekler(&hepsi, &kayitlar, &maskeliler))
            .unwrap();
        assert!(
            hepsi
                .iter()
                .all(|sira| bulunan[sira] == kayitlar[*sira].mesaj)
        );
        assert!(!kaynak.degisti());
    }

    /// Dizin büyüyünce seyrelir: yeri aşmaz, girdilerin ilk kayıtları kalır, her kaydın bloğu yine
    /// kendi dosyasında ve kayıttan öncedir.
    #[test]
    fn dizin_kayit_sayisiyla_buyumez() {
        let mut dizin = SeyrekDizin::default();
        // Üç dosya: ikincisi ve üçüncüsü aralığın ortasında başlar
        let baslar = [0, 70_000_001, 200_000_123];
        let dosyasi = |sira| baslar.partition_point(|&bas| bas <= sira) - 1;
        for sira in (0..400_000_000_usize).step_by(DIZIN_ARALIGI) {
            for bas in baslar {
                if bas > sira.saturating_sub(DIZIN_ARALIGI) && bas < sira {
                    dizin.dizine(DizinKaydi {
                        sira: bas,
                        dosya: dosyasi(bas),
                        girdi_basi: true,
                        ..DizinKaydi::default()
                    });
                }
            }
            if dizin.sirasi_geldi(sira) {
                dizin.dizine(DizinKaydi {
                    sira,
                    dosya: dosyasi(sira),
                    ..DizinKaydi::default()
                });
            }
        }
        assert!(dizin.kayitlar.len() < DIZIN_YERI);
        assert_eq!(dizin.aralik, 8 * DIZIN_ARALIGI);
        for sira in (0..400_000_000)
            .step_by(1_234_567)
            .chain(baslar)
            .chain(baslar.map(|bas| bas + 1))
        {
            let blok = dizin.blok(sira).unwrap();
            assert!(
                blok.sira <= sira && sira - blok.sira < dizin.aralik,
                "{sira}"
            );
            assert_eq!(blok.dosya, dosyasi(sira), "{sira}");
        }
    }

    /// Her kaydı ayrı bir blok olarak dizine yazan alıcı.
    #[derive(Default)]
    struct HerKayitDizinde {
        kayitlar: Vec<(String, Seviye, bool, String)>,
        dizin: SeyrekDizin,
    }

    impl KayitAlici for HerKayitDizinde {
        fn kayit(&mut self, kayit: &Kayit<'_>, bilgi: KayitBilgisi) {
            let bozuk_zamani = if kayit.bozuk() { kayit.zaman() } else { "" };
            self.dizin
                .ekle(self.kayitlar.len(), 0, false, bozuk_zamani, bilgi);
            self.kayitlar.push((
                kayit.mesaj().to_owned(),
                kayit.seviye(),
                kayit.bozuk(),
                kayit.zaman().to_owned(),
            ));
        }
    }

    /// Metin, JSON, yarım ve alıntı satırların rastgele bitiştiği loglarda her kayıt, okumaya
    /// ondan başlanınca da aynı kayıttır; ön tarama da aynı tam kayıtları görür. Logların yarısı
    /// Laravel'in yazmadığı satırlarla başlar.
    #[test]
    fn her_kayit_kendi_yerinden_yeniden_okunur() {
        let tam = |no: usize| {
            format!(
                r#"{{"message":"tam {no}","context":{{}},"level_name":"ERROR","channel":"l","datetime":"2026-10-24T09:{:02}:{:02}+00:00"}}"#,
                no / 60 % 60,
                no % 60
            )
        };
        let mut saatli = 0;
        for tohum in 1..=240_u64 {
            let mut durum = tohum.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut rastgele = |sinir: usize| {
                durum ^= durum << 13;
                durum ^= durum >> 7;
                durum ^= durum << 17;
                usize::try_from(durum % sinir as u64).unwrap()
            };
            let (mut metin, mut genel_son) = (String::new(), 0);
            for no in 0..80 {
                let genel = tohum > 60 && no < 60 + rastgele(20);
                metin.push_str(&match if genel { 9 + rastgele(18) } else { rastgele(9) } {
                    9 | 10 => format!(
                        r#"203.0.113.7 - - [24/Oct/2026:10:00:{:02} +0000] "GET /a/{no}?b HTTP/1.1" {} 5"#,
                        no % 60,
                        200 + rastgele(399)
                    ),
                    11 => format!(r#"{{"time":{},"level":50,"msg":"genel {no}"}}"#, 1_792_836_000 + no),
                    12 => format!("2026/10/24 10:00:{:02} [error] 1#1: *2 hata {no}", no % 60),
                    13 => format!(r#"{{"time":{},"level":50,"ms"#, 1_792_836_000 + no),
                    14 => "    at a.b.C.d(C.java:7)".to_owned(),
                    16 => format!("Oct 24 10:00:{:02} web1 sshd[{no}]: hata {no}", no % 60),
                    // Satırlara yayılmış JSON: tam, yarım, dizi, aynı satırda biten ve başlayan
                    17 | 18 => format!("{{\n  \"time\": {},\n  \"msg\": \"yayılmış {no}\"\n}}", 1_792_836_000 + no),
                    19 => format!("{{\n  \"time\": {},\n  \"a\": {{", 1_792_836_000 + no),
                    20 => format!(r#"[{{"time":{},"msg":"dizi {no}"}},{{"b":1}},{{"time":1792836000,"msg":"ikinci {no}"}}]"#, 1_792_836_000 + no),
                    21 => "}, {".to_owned(),
                    22 => format!("  \"time\": {}, \"msg\": \"alan {no}\"", 1_792_836_000 + no),
                    23 => format!(r#""c": 1}}, {{"time":{},"msg":"bitişik {no}"}}"#, 1_792_836_000 + no),
                    24 => format!("Oct 24, 2026 10:00:{:02} AM a.B c\nSEVERE: iki satırlık {no}", no % 60),
                    25 => format!("2026-10-24 10:00:{:02} ERROR [a] b.C - izli {no}\nb.D: x\n\tat b.C.d(C.java:7)", no % 60),
                    26 => format!("{:02}:00:{:02}.5 ERROR saatli {no}", rastgele(24), no % 60),
                    15 => format!(r#"203.0.113.7 - - [24/Oct/2026:10:00:01 +0000] "GET /{no}"#),
                    0..=2 => tam(no),
                    3 => tam(no)[..1 + rastgele(60)].to_owned(),
                    4 => format!("\n[2026-10-24 10:00:{:02}] l.ERROR: metin {no}", no % 60),
                    5 => format!("Payload: {}", tam(no)),
                    6 => "çöp ".to_owned(),
                    7 => format!(r#"{{"message":"y","context":{{"a":[{}]}}"#, tam(no)),
                    _ => r#"{"message":"Unauthenticated."}"#.to_owned(),
                });
                metin.push_str(["", "\n", "\n", "\0\0", "\u{feff}", "\n "][rastgele(6)]);
                if no == 50 {
                    genel_son = metin.len();
                }
            }
            let mut bicim =
                SatirBicimi::default().tarihli(DateTime::from_record("2026-12-29 00:00:00"));
            // Bir kısmı yalnızca saat yazan bir log
            if tohum % 2 == 0 {
                metin.insert_str(0, "10:00:00 ERROR ilk\n");
                let bas = &metin.as_bytes()[..genel_son];
                if let Some(gunler) = gunleri_bul(bas, &bicim).unwrap() {
                    saatli += 1;
                    bicim = bicim.gunlu(gunler.into());
                }
            }
            let mut alici = HerKayitDizinde::default();
            oku(metin.as_bytes(), &bicim, &mut alici).unwrap();
            let kayitlar = alici.kayitlar;

            let mut tarayici = BaslangicTarayici::new(&bicim);
            let mut tamlar = Vec::new();
            let mut konum = 0;
            for satir in metin.split_inclusive('\n') {
                let yazilan = satir.strip_suffix('\n').unwrap_or(satir);
                tarayici.satir(yazilan, konum, |kayit| {
                    tamlar.push(kayit.zaman().to_owned())
                });
                konum += satir.len() as u64;
            }
            let beklenen: Vec<&String> = kayitlar
                .iter()
                .filter(|kayit| !kayit.2)
                .map(|kayit| &kayit.3)
                .collect();
            assert_eq!(tamlar.iter().collect::<Vec<_>>(), beklenen, "tohum {tohum}");

            let maskeliler: Vec<String> = kayitlar
                .iter()
                .map(|kayit| mask(&kayit.0).into_owned())
                .collect();
            let mut kaynak =
                YenidenOkuyucu::new(Cursor::new(metin.as_bytes()), alici.dizin, None, None)
                    .bicimle(bicim);
            for (sira, kayit) in kayitlar.iter().enumerate() {
                let istek = OrnekIstegi {
                    sira,
                    maskeli: &maskeliler[sira],
                    seviye: kayit.1,
                };
                let bulunan = kaynak.mesajlar(&[istek]).unwrap();
                assert_eq!(bulunan.get(&sira), Some(&kayit.0), "tohum {tohum}, {sira}");
            }
            assert!(!kaynak.degisti());
        }
        assert!(saatli > 80, "{saatli}");
    }

    #[test]
    fn en_yeni_zaman_kayit_baslangiclarindan_bulunur() {
        assert_eq!(
            en_yeni_zaman("".as_bytes(), &SatirBicimi::default(), None)
                .unwrap()
                .zaman(),
            None
        );
        // Sırasız kayıtlar, JSON, BOM; bilinmeyen seviyeli satır ve devam satırları kayıt değil
        let metin = "#0 yetim\n\
                     [2026-10-24 10:00:05] local.INFO: a\n\
                     {\"message\":\"b\",\"level_name\":\"INFO\",\"datetime\":\"2026-10-24T11:00:00+03:00\"}\n\
                     \u{feff}[2026-10-24 10:30:00] local.INFO: c\n\
                     [2026-10-24 12:00:00] local.HATA: kayıt değil\n\
                     [2026-10-24 09:00:00] local.INFO: d";
        assert_eq!(
            en_yeni_zaman(metin.as_bytes(), &SatirBicimi::default(), None)
                .unwrap()
                .zaman(),
            Some(DateTime::from_record("2026-10-24 11:00:00"))
        );

        // Zamanlar raporun saat diliminde karşılaştırılır: 09:30+00:00, 12:30+03:00'dır
        let metin = "[2026-10-24T11:00:00+03:00] local.INFO: a\n\
                     [2026-10-24T09:30:00+00:00] local.INFO: b";
        assert_eq!(
            en_yeni_zaman(metin.as_bytes(), &SatirBicimi::default(), None)
                .unwrap()
                .zaman(),
            Some(DateTime::from_record("2026-10-24 12:30:00"))
        );
        assert_eq!(
            en_yeni_zaman(
                metin.as_bytes(),
                &SatirBicimi::default(),
                TimeZone::parse("Z")
            )
            .unwrap()
            .zaman(),
            Some(DateTime::from_record("2026-10-24 09:30:00"))
        );
    }

    #[test]
    fn yeniden_okuma_deponun_saat_dilimiyle_suzer() {
        use crate::datetime::TimePoint;
        use crate::depo::{Depo, DepoAyarlari};
        use crate::filtre::Filtre;
        // Çift kayıtlar 10:00+03:00, tekler 08:30+00:00 (11:30+03:00). Raporun dilimi ilk
        // kaydınki (+03:00); 11:00'dan sonrası yalnızca tek kayıtlardır. Yeniden okuma logun
        // ortasındaki bir bloktan başlasa da kayıtları aynı dilimle çevirmeli: ilk gördüğü kayıt
        // +00:00'dır.
        let satirlar: Vec<String> = (0..3 * DIZIN_ARALIGI)
            .map(|sira| {
                let zaman = if sira % 2 == 0 {
                    "2026-10-24T10:00:00+03:00"
                } else {
                    "2026-10-24T08:30:00+00:00"
                };
                format!("[{zaman}] local.WARNING: Kayıt {sira}")
            })
            .collect();
        let metin = satirlar.join("\n");
        let filtre = Filtre {
            baslangic: TimePoint::parse("2026-10-24 11:00"),
            ..Filtre::default()
        }
        .coz(None)
        .unwrap();
        let ayarlar = DepoAyarlari {
            filtre: Some(filtre),
            ..DepoAyarlari::default()
        };
        let depo = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
        assert_eq!(depo.kayit_sayisi(), 3 * DIZIN_ARALIGI / 2);
        let mut kaynak = YenidenOkuyucu::new(
            Cursor::new(metin.as_bytes()),
            depo.dizin().clone(),
            Some(filtre),
            depo.saat_dilimi(),
        );
        let aranan = [0, 1, DIZIN_ARALIGI, DIZIN_ARALIGI + 5];
        let istekler: Vec<OrnekIstegi<'_>> = aranan
            .iter()
            .map(|&sira| OrnekIstegi {
                sira,
                maskeli: "Kayıt <NUM>",
                seviye: Seviye::Warning,
            })
            .collect();
        let bulunan = kaynak.mesajlar(&istekler).unwrap();
        for sira in aranan {
            assert_eq!(bulunan[&sira], format!("Kayıt {}", 2 * sira + 1), "{sira}");
        }
        assert!(!kaynak.degisti());
    }

    #[test]
    fn filtreli_depodaki_kayitlar_yeniden_bulunur() {
        use crate::depo::{Depo, DepoAyarlari};
        use crate::filtre::Filtre;
        // Kayıtların yarısı WARNING: depodaki sıra numaraları dosyadakilerin yarısı
        let satirlar: Vec<String> = (0..3 * DIZIN_ARALIGI)
            .map(|sira| {
                let seviye = if sira % 2 == 0 { "INFO" } else { "WARNING" };
                format!("[2026-10-24 10:00:00] local.{seviye}: Kayıt {sira}")
            })
            .collect();
        let metin = satirlar.join("\n");
        let filtre = Filtre {
            seviye: Some(Seviye::Warning),
            ..Filtre::default()
        }
        .coz(None)
        .unwrap();
        let ayarlar = DepoAyarlari {
            filtre: Some(filtre),
            ..DepoAyarlari::default()
        };
        let depo = Depo::doldur(ayarlar, metin.as_bytes()).unwrap();
        assert_eq!(depo.kayit_sayisi(), 3 * DIZIN_ARALIGI / 2);
        let mut kaynak = YenidenOkuyucu::new(
            Cursor::new(metin.as_bytes()),
            depo.dizin().clone(),
            Some(filtre),
            depo.saat_dilimi(),
        );
        let aranan = [0, 1, DIZIN_ARALIGI - 1, DIZIN_ARALIGI, DIZIN_ARALIGI + 100];
        let istekler: Vec<OrnekIstegi<'_>> = aranan
            .iter()
            .map(|&sira| OrnekIstegi {
                sira,
                maskeli: "Kayıt <NUM>",
                seviye: Seviye::Warning,
            })
            .collect();
        let bulunan = kaynak.mesajlar(&istekler).unwrap();
        for sira in aranan {
            assert_eq!(bulunan[&sira], format!("Kayıt {}", 2 * sira + 1), "{sira}");
        }
        assert!(!kaynak.degisti());
    }

    #[test]
    fn olmayan_kayit_sonucta_yer_almaz() {
        let metin = uzun_log(10);
        let (kayitlar, dizin) = dizinle_oku(&metin);
        let maskeliler = maskeliler(&kayitlar);
        let mut kaynak =
            YenidenOkuyucu::new(Cursor::new(metin.as_bytes()), dizin.clone(), None, None);
        let bulunan = kaynak
            .mesajlar(&istekler(
                &[9, 10, DIZIN_ARALIGI + 3],
                &kayitlar,
                &maskeliler,
            ))
            .unwrap();
        assert_eq!(bulunan.keys().copied().collect::<Vec<_>>(), [9]);
        // Girdi sonradan kısaldıysa (döndürülen log) bulunamayan kayıt yine yoktur
        let kisa = &metin.as_bytes()[..metin.len() / 2];
        let mut kaynak = YenidenOkuyucu::new(Cursor::new(kisa), dizin, None, None);
        let bulunan = kaynak
            .mesajlar(&istekler(&[0, 9], &kayitlar, &maskeliler))
            .unwrap();
        assert!(bulunan.contains_key(&0));
        assert!(!bulunan.contains_key(&9));
        assert!(kaynak.degisti());
    }

    #[test]
    fn degisen_girdideki_baska_kayit_ornek_olmaz() {
        // Log okunduktan sonra kesilip yeniden yazıldı (`copytruncate`): aynı sırada başka bir
        // kalıbın ya da seviyenin kaydı var. Örnek olarak verilmez; değiştiği bildirilir.
        let metin = "[2026-10-24 10:00:00] local.ERROR: Kuyruk 1 dolu\n\
                     [2026-10-24 10:00:01] local.ERROR: Kuyruk 2 dolu\n\
                     [2026-10-24 10:00:02] local.WARNING: Kuyruk 3 dolu";
        let (kayitlar, dizin) = dizinle_oku(metin);
        let maskeliler = maskeliler(&kayitlar);
        let istekler = istekler(&[1, 2], &kayitlar, &maskeliler);
        let yeni = "[2026-10-25 00:00:00] local.ERROR: Döndürüldü\n\
                    [2026-10-25 00:00:01] local.ERROR: Kuyruk 9 dolu\n\
                    [2026-10-25 00:00:02] local.ERROR: Kuyruk 7 dolu";
        let mut kaynak =
            YenidenOkuyucu::new(Cursor::new(yeni.as_bytes()), dizin.clone(), None, None);
        let bulunan = kaynak.mesajlar(&istekler).unwrap();
        // 1. sıradaki kayıt aynı kalıp ve seviyede: o da bu kalıbın bir örneğidir. 2.'nin seviyesi
        // farklı.
        assert_eq!(bulunan.len(), 1);
        assert_eq!(bulunan[&1], "Kuyruk 9 dolu");
        assert!(kaynak.degisti());
        // Değişmemiş girdide değişiklik bildirilmez
        let mut kaynak = YenidenOkuyucu::new(Cursor::new(metin.as_bytes()), dizin, None, None);
        assert_eq!(kaynak.mesajlar(&istekler).unwrap().len(), 2);
        assert!(!kaynak.degisti());
    }

    #[test]
    fn istisna_metninin_mesaji_yeniden_okununca_da_ayni() {
        // Her üçüncü kayıt `Log::error($e)` ile loglanmış: mesajı devam satırlarındaki
        // dıştaki istisnanın mesajıdır. Bloğun son kaydının devamı bir sonraki bloğun
        // başlığına kadar sürer; logun son kaydı girdi bitince tamamlanır.
        let satirlar: Vec<String> = (0..2 * DIZIN_ARALIGI + 10)
            .map(|sira| {
                if sira % 3 == 0 {
                    format!(
                        "[2026-10-24 10:00:00] local.ERROR: PDOException: Bağlantı {sira} reddedildi in /var/www/magaza/vendor/a/B.php:3\n\
                         Stack trace:\n#0 {{main}}\n\n\
                         Next RuntimeException: Sorgu {sira} yapılamadı in /var/www/magaza/app/C.php:9\n\
                         Stack trace:\n#0 {{main}}"
                    )
                } else {
                    format!("[2026-10-24 10:00:00] local.INFO: Kayıt {sira}")
                }
            })
            .collect();
        let metin = satirlar.join("\n");
        let (kayitlar, dizin) = dizinle_oku(&metin);
        assert_eq!(kayitlar[0].mesaj, "Sorgu 0 yapılamadı");
        let maskeliler = maskeliler(&kayitlar);
        let son = 2 * DIZIN_ARALIGI + 9;
        let aranan = [0, 3, DIZIN_ARALIGI - 1, DIZIN_ARALIGI + 2, son - 1, son];
        let mut kaynak = YenidenOkuyucu::new(Cursor::new(metin.as_bytes()), dizin, None, None);
        let bulunan = kaynak
            .mesajlar(&istekler(&aranan, &kayitlar, &maskeliler))
            .unwrap();
        for sira in aranan {
            assert_eq!(bulunan[&sira], kayitlar[sira].mesaj, "{sira}");
        }
        assert_eq!(bulunan[&(DIZIN_ARALIGI - 1)], "Sorgu 1023 yapılamadı");
        assert!(!kaynak.degisti());
    }

    #[test]
    fn desenle_okunan_log_ayni_desenle_yeniden_okunur() {
        use crate::time_format::TimeFormat;
        let bicim = SatirBicimi::new(
            Some("%datetime% %level_name% %message%"),
            Some(TimeFormat::compile("d.m.Y H:i:s").unwrap()),
        )
        .unwrap();
        let satirlar: Vec<String> = (0..DIZIN_ARALIGI + 5)
            .map(|sira| format!("24.10.2026 10:00:00 WARNING Kayıt {sira}\n  ayrıntı"))
            .collect();
        let metin = satirlar.join("\n");
        let mut kayitlar: Vec<ToplananKayit> = Vec::new();
        oku(metin.as_bytes(), &bicim, &mut kayitlar).unwrap();
        assert_eq!(kayitlar.len(), DIZIN_ARALIGI + 5);
        let dizin: SeyrekDizin = kayitlar
            .iter()
            .filter(|kayit| kayit.bilgi.sira.is_multiple_of(DIZIN_ARALIGI))
            .map(|kayit| (kayit.bilgi.sira, kayit.bilgi.konum))
            .collect();
        let maskeliler = maskeliler(&kayitlar);
        let istekler = istekler(&[1, DIZIN_ARALIGI + 4], &kayitlar, &maskeliler);
        let mut kaynak =
            YenidenOkuyucu::new(Cursor::new(metin.as_bytes()), dizin.clone(), None, None)
                .bicimle(bicim.clone());
        let bulunan = kaynak.mesajlar(&istekler).unwrap();
        assert_eq!(bulunan[&1], "Kayıt 1");
        assert_eq!(
            bulunan[&(DIZIN_ARALIGI + 4)],
            format!("Kayıt {}", DIZIN_ARALIGI + 4)
        );
        assert!(!kaynak.degisti());
        // Laravel'in biçimiyle okuyan bu logda kayıt bulamaz
        let mut kaynak = YenidenOkuyucu::new(Cursor::new(metin.as_bytes()), dizin, None, None);
        assert!(kaynak.mesajlar(&istekler).unwrap().is_empty());
        assert!(kaynak.degisti());
        // Ön tarama da desenle okur
        assert_eq!(
            en_yeni_zaman(metin.as_bytes(), &bicim, None)
                .unwrap()
                .zaman(),
            Some(DateTime::from_record("2026-10-24 10:00:00"))
        );
        assert_eq!(
            en_yeni_zaman(metin.as_bytes(), &SatirBicimi::default(), None)
                .unwrap()
                .zaman(),
            None
        );
    }
}
