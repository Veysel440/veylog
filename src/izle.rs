//! Canlı izleme (`--izle`): log sonuna kadar okunur ve rapor yazılır; sonra eklenen kayıtlar
//! okunmaya devam eder, yeni kayıt geldikçe rapor yeniden çizilir.
//!
//! **Artımlı depo.** Girdi yeniden okunmaz: her çizimde yalnızca o çizimden beri eklenen baytlar
//! işlenir. Depo okuma durumunu çizimler arasında korur (`Depo::ara_durum`); Drain değişken
//! bir konum bulduysa kayıtlar o çizimde yeniden kümelenir. Rapor (`Ozet`) her çizimde depodan
//! yeniden üretilir; maliyeti alt grupların sayısıyla orantılıdır, dosyanın boyuyla değil.
//! Zaman penceresi ve ani artışlar kayıt sütunlarını da dolaşır: onlarla kayıt sayısıyla.
//!
//! **Kayıt tamamlanma kuralı.** Bir kaydın devam satırları (yığın izi) başlığından sonra gelir
//! ve yazan süreç onları birkaç yazma işlemiyle yazabilir. Okunan son kayıt bu yüzden hemen
//! depoya alınmaz: ondan sonra bir kayıt başlığı gelince ya da girdi bir aralık boyunca sessiz
//! kalınca (hiç bayt gelmeyince) tamamlanmış sayılır. `\n` ile bitmemiş son satır da bekletilir
//! (`SatirTamponu`): bir yazma işlemi satırın ortasında bitebilir. Sessizlikte o da son satır
//! sayılır. Böylece girdi bir aralık sessiz kaldıktan sonraki rapor, o ana kadar gelen baytların
//! bir kerede özetlenmesiyle aynıdır. İzleme başlarken dosya bir aralıktan uzun süredir
//! değişmemişse sessizlik o zamandan sayılır: durgun bir logun son kaydı ilk çizimde görünür.
//!
//! **Döndürme.** Her aralıkta önce eldeki dosyanın sonuna kadar okunur, sonra yolundaki dosyayla
//! karşılaştırılır: yolda artık başka bir dosya varsa (Unix'te aygıt ve düğüm numarası,
//! Windows'ta oluşturulma zamanı değişmişse) ya da dosya kısalmışsa (copytruncate) eskisi
//! bitmiş sayılır, yenisi baştan okunur. Eski dosyaya döndürülmeden hemen önce yazılanlar
//! böylece kaybolmaz. Depo korunur: eski dosyanın kayıtları raporda kalır, yalnızca örnekleri
//! artık yeniden okunamaz; yeni dosyanın kayıtları dizine yeni dosyadaki konumlarıyla yazılır
//! (`Depo::yeni_girdi`). Yol geçici olarak yoksa (döndürmenin ortasında) eldeki dosya okunmaya
//! devam eder, sonraki aralıkta yeniden bakılır.
//!
//! **Kayan pencere.** Zaman filtreleri (`--son 1sa`, `--baslangic 15:00`) okunurken değil her
//! çizimde, o ana kadar okunan en yeni kayda göre uygulanır (`Depo::pencere`): rapor hep son bir
//! saati gösterir. En yeni kayıt seviye filtresine uymayanlarla birlikte bulunur, toplu
//! okumadaki gibi. Seviye filtresi okunurken uygulanır; filtreye uymayan kayıt depoya girmez.
//! Log ilerledikçe aralık boşalabilir: o zaman pencerede kayıt kalmaz, izleme sürer.
//!
//! **Standart girdi.** Ayrı bir iş parçacığı okur; ana döngü parçaları bir kanaldan alır ve
//! bir aralık boyunca parça gelmezse sessizlik sayar. Girdi bitince son rapor yazılır ve
//! çıkılır (`tail -f laravel.log | veylog --izle -`). Dosya Ctrl+C'ye kadar izlenir.
//!
//! **Çizim.** Çıktı bir terminalse her çizimde ekran temizlenir, durum satırı ve uyarılar en
//! alttadır; değilse (bir dosyaya ya da boruya yazılıyorsa) çizimler bir ayırıcı satırla art arda
//! yazılır, durum satırı başlarındadır. Geri kalanı olağan metin raporudur.
//!
//! **Arayüz.** `--arayuz` ile rapor yazılmaz: izleyici çizici yerine her değişiklikte bir
//! `Goruntu` üretir, onu `tui::live` gösterir. Okuma, döndürme, sessizlik ve pencere kuralları
//! aynıdır.

use std::borrow::Cow;
use std::collections::HashMap;
#[cfg(any(unix, test))]
use std::fs;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, IsTerminal, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::acici::{self, Akis, Okunan};
use crate::columns::Detail;
use crate::datetime::format_duration_full;
use crate::depo::{Depo, DepoAyarlari};
use crate::filtre::Filtre;
use crate::kayit::{KayitToplayici, SatirSayilari};
use crate::komut_satiri::{Izleme, Secenekler};
use crate::lang::{self, Lang};
use crate::okuyucu::{OkumaSonucu, OrnekIstegi, OrnekKaynagi, SATIR_SINIRI, YenidenOkuyucu};
use crate::rapor::{self, Ozet, OzetHatasi};
use crate::saatli::{Gunler, gunleri_bul};
use crate::zarf::CanliSoyucu;
use crate::{GeciciDosya, Hata, OkunamazKaynak, TAMPON, dosyayi_ac, duz_dosya_mi};

/// `--aralik`ın en küçük değeri: daha sık bakmak işlemciyi boşuna yorar.
pub const EN_KISA_ARALIK: Duration = Duration::from_millis(100);

/// `--aralik`ın en büyük değeri: bir saatten seyrek bakan bir izleme izleme sayılmaz.
pub const EN_UZUN_ARALIK: Duration = Duration::from_secs(3_600);

/// `--aralik` verilmezse.
pub const VARSAYILAN_ARALIK: Duration = Duration::from_secs(2);

/// Çıktı terminal değilse art arda yazılan çizimlerin arasına konan satır.
pub const AYIRICI: &str = "────────────────────────────────────────";

/// Aralığı okunur yazar: `2 sn`, `500 ms`, `1 sn 500 ms`, `1 dk 30 sn`.
pub fn aralik_yaz(aralik: Duration) -> String {
    let saniye = aralik.as_secs();
    let milisaniye = aralik.subsec_millis();
    match (saniye, milisaniye) {
        (0, milisaniye) => format!("{milisaniye} ms"),
        (saniye, 0) => format_duration_full(saniye),
        (saniye, milisaniye) => format!("{} {milisaniye} ms", format_duration_full(saniye)),
    }
}

/// Sessizlikte, satır sonu gelmemiş yarım bir JSON satırının kaç aralık bekletileceği.
const YARIM_BEKLEME: u32 = 10;

/// Parçalar halinde gelen baytları satırlara ayırır. `\n` ile bitmemiş son satır bekletilir;
/// kalanı gelince verilir. Satır sonları `str::lines` gibidir: `\n` ya da `\r\n`. Bir satırın
/// en fazla `sinir` baytı tutulur (`SATIR_SINIRI`); ötesi satır sonuna kadar atılır.
pub struct SatirTamponu {
    /// Bekleyen (henüz bitmemiş) satırın baytları; sınırı aşanlar yok.
    bekleyen: Vec<u8>,
    /// Bekleyen satır için şimdiye kadar gelen bayt sayısı, atılanlarla birlikte.
    bekleyen_bayt: u64,
    /// Bekleyen satırın başının girdideki konumu.
    konum: u64,
    sinir: usize,
    /// Bekleyen satır sınırı aştı: satır sonuna kadar gelenler atılıyor.
    kesildi: bool,
    gecersiz_utf8: bool,
}

impl Default for SatirTamponu {
    fn default() -> Self {
        SatirTamponu::sinirli(SATIR_SINIRI)
    }
}

impl SatirTamponu {
    /// Satırların en fazla `sinir` baytını tutan bir tampon.
    pub fn sinirli(sinir: usize) -> Self {
        SatirTamponu {
            bekleyen: Vec::new(),
            bekleyen_bayt: 0,
            konum: 0,
            sinir,
            kesildi: false,
            gecersiz_utf8: false,
        }
    }

    /// Bir parçayı ekler; tamamlanan her satırı (satır sonu olmadan) başının girdideki
    /// konumuyla `satir`a verir.
    pub fn ekle(&mut self, mut parca: &[u8], mut satir: impl FnMut(&str, u64)) {
        while let Some(sonu) = parca.iter().position(|&bayt| bayt == b'\n') {
            let (govde, kalan) = (&parca[..sonu], &parca[sonu + 1..]);
            let bas = self.konum;
            // Satırın önceki parçalardan gelen baytları da (atılanlar dahil) geçildi
            self.konum += self.bekleyen_bayt + sonu as u64 + 1;
            if self.bekleyen.is_empty() && !self.kesildi {
                // Satırın tamamı bu parçada: kopyalanmadan verilir
                if govde.len() > self.sinir {
                    self.ver(&govde[..self.sinir], true, false, bas, &mut satir);
                } else {
                    self.ver(govde, false, true, bas, &mut satir);
                }
            } else {
                self.biriktir(govde);
                let bekleyen = std::mem::take(&mut self.bekleyen);
                self.ver(&bekleyen, self.kesildi, !self.kesildi, bas, &mut satir);
                // Tampon satırdan satıra yeniden kullanılır
                self.bekleyen = bekleyen;
                self.bekleyen.clear();
            }
            self.bekleyen_bayt = 0;
            self.kesildi = false;
            parca = kalan;
        }
        self.biriktir(parca);
    }

    /// Parçanın satır sonu içermeyen kalanını bekletir; sınırı aşan kısım atılır.
    fn biriktir(&mut self, baytlar: &[u8]) {
        self.bekleyen_bayt += baytlar.len() as u64;
        if self.kesildi || baytlar.is_empty() {
            return;
        }
        let yer = self.sinir - self.bekleyen.len();
        if baytlar.len() <= yer {
            self.bekleyen.extend_from_slice(baytlar);
        } else {
            self.bekleyen.extend_from_slice(&baytlar[..yer]);
            self.kesildi = true;
        }
    }

    /// Girdi bitti ya da bir süre sessiz kaldı: `\n` ile bitmemiş bekleyen satır son satır
    /// sayılır ve verilir (`SatirOkuyucu` girdinin son satırını da satır sonu olmadan verir).
    pub fn bitir(&mut self, mut satir: impl FnMut(&str, u64)) {
        if self.bekleyen_bayt == 0 {
            return;
        }
        let bas = self.konum;
        self.konum += self.bekleyen_bayt;
        let bekleyen = std::mem::take(&mut self.bekleyen);
        self.ver(&bekleyen, self.kesildi, false, bas, &mut satir);
        self.bekleyen = bekleyen;
        self.bekleyen.clear();
        self.bekleyen_bayt = 0;
        self.kesildi = false;
    }

    /// Tamamlanan satırı verir. `kesildi`: satır sınırı aştı; kesilen yerde yarım kalan bir
    /// UTF-8 karakteri atılır, geçersiz bayt sayılmaz. `satir_sonu`: satır `\n` ile bitti;
    /// öyleyse sondaki `\r` de atılır (`\r\n`).
    fn ver(
        &mut self,
        mut baytlar: &[u8],
        kesildi: bool,
        satir_sonu: bool,
        bas: u64,
        satir: &mut impl FnMut(&str, u64),
    ) {
        if kesildi {
            if let Err(hata) = std::str::from_utf8(baytlar)
                && hata.error_len().is_none()
            {
                baytlar = &baytlar[..hata.valid_up_to()];
            }
        } else if satir_sonu && baytlar.last() == Some(&b'\r') {
            baytlar = &baytlar[..baytlar.len() - 1];
        }
        let metin = crate::okuyucu::utf8_metin(baytlar, &mut self.gecersiz_utf8);
        satir(&metin, bas);
    }

    /// Satır sonu gelmemiş, kesilmemiş satır.
    fn bekleyen_satir(&self) -> Option<Cow<'_, str>> {
        (self.bekleyen_var() && !self.kesildi).then(|| String::from_utf8_lossy(&self.bekleyen))
    }

    /// Satır sonu gelmemiş baytlar bekliyor mu?
    pub fn bekleyen_var(&self) -> bool {
        self.bekleyen_bayt > 0
    }

    /// Bir sonraki satırın (ya da bekleyen satırın) başının girdideki konumu.
    #[cfg(test)]
    fn konum(&self) -> u64 {
        self.konum
    }

    /// Şimdiye kadar geçersiz UTF-8 baytı görüldü mü?
    pub fn gecersiz_utf8(&self) -> bool {
        self.gecersiz_utf8
    }

    /// Yeni bir girdiye (döndürülen dosyaya) geçer: konumlar sıfırdan sayılır. Bekleyen satır
    /// önce `bitir` ile verilmiş olmalı.
    pub fn sifirla(&mut self) {
        debug_assert!(!self.bekleyen_var(), "bekleyen satır önce verilmeli");
        self.konum = 0;
    }
}

/// Bir dosyanın kimliği (Unix): aygıt ve düğüm (inode) numarası. Yolda hâlâ aynı dosya var
/// mı diye buna bakılır.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Kimlik {
    aygit: u64,
    dugum: u64,
}

#[cfg(unix)]
impl Kimlik {
    fn new(bilgi: &fs::Metadata) -> Kimlik {
        use std::os::unix::fs::MetadataExt;
        Kimlik {
            aygit: bilgi.dev(),
            dugum: bilgi.ino(),
        }
    }
}

/// Açık bir dosyanın kimliği (Windows): birimin seri numarası ve dosyanın birimdeki numarası.
/// NTFS'te dosya numarası dosya silinene kadar değişmez; yeniden adlandırılan dosya numarasını
/// korur, yerine açılan yeni dosya başka bir numara alır. Dosya sistemi numara vermiyorsa (0)
/// ya da bilgi okunamazsa `None`.
#[cfg(windows)]
fn dosya_kimligi(dosya: &File) -> Option<(u32, u64)> {
    use std::os::windows::io::AsRawHandle;
    /// Windows'un `BY_HANDLE_FILE_INFORMATION` yapısı (52 bayt). Üç zaman (`FILETIME`) ikişer
    /// u32'dir; boy ve dosya numarası üst ve alt yarılarıyla yazılır.
    #[repr(C)]
    struct DosyaBilgisi {
        _oznitelikler: u32,
        _zamanlar: [u32; 6],
        birim_seri_numarasi: u32,
        _boy: [u32; 2],
        _bag_sayisi: u32,
        numara_ust: u32,
        numara_alt: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandle(
            dosya: *mut std::ffi::c_void,
            bilgi: *mut DosyaBilgisi,
        ) -> i32;
    }
    let mut bilgi = std::mem::MaybeUninit::<DosyaBilgisi>::uninit();
    // SAFETY: tutamaç `dosya` yaşadıkça açıktır; `bilgi` Windows'un beklediği düzende ve
    // boyuttadır. İşlev başarılıysa (0 döndürmezse) yapının tamamını doldurur; başarısızsa
    // yapı okunmaz.
    let bilgi = unsafe {
        if GetFileInformationByHandle(dosya.as_raw_handle(), bilgi.as_mut_ptr()) == 0 {
            return None;
        }
        bilgi.assume_init()
    };
    let numara = (u64::from(bilgi.numara_ust) << 32) | u64::from(bilgi.numara_alt);
    (numara != 0).then_some((bilgi.birim_seri_numarasi, numara))
}

/// Unix'te ve Windows'ta olmayan sistemlerde dosya kimliği okunmaz.
#[cfg(not(any(unix, windows)))]
fn dosya_kimligi(_: &File) -> Option<(u32, u64)> {
    None
}

/// İzlenen dosya: açık tutulur, her aralıkta kaldığı yerden sonuna kadar okunur.
pub struct DosyaKaynagi {
    yol: PathBuf,
    dosya: File,
    #[cfg(unix)]
    kimlik: Option<Kimlik>,
    /// Okunan bayt sayısı: dosyadaki konum.
    konum: u64,
    parca: Vec<u8>,
}

/// Döndürme denetiminin sonucu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dondurme {
    Yok,
    /// Yolda başka bir dosya var ya da dosya kısaldı: baştan okunacak.
    Donduruldu,
}

impl DosyaKaynagi {
    #[cfg(test)]
    pub fn ac(yol: &Path) -> io::Result<DosyaKaynagi> {
        Ok(DosyaKaynagi::new(yol, dosyayi_ac(yol)?))
    }

    /// `yol`daki, zaten açılmış dosya. Dosya bir kez açılır: ikinci bir tutamaç döndürülen
    /// dosyanın diskteki yerini program kapanana kadar tutardı.
    pub fn new(yol: &Path, dosya: File) -> DosyaKaynagi {
        DosyaKaynagi {
            yol: yol.to_path_buf(),
            #[cfg(unix)]
            kimlik: dosya.metadata().ok().map(|bilgi| Kimlik::new(&bilgi)),
            dosya,
            konum: 0,
            parca: vec![0; TAMPON],
        }
    }

    /// Yoldaki dosya değişmiş (döndürülmüş) ya da kısalmış mı? Öyleyse baştan okumaya hazırlar.
    ///
    /// Unix'te yolun düğüm numarasına bakılır: değiştiyse yeni dosya açılır. Kısalma eldeki
    /// dosyanın boyundan anlaşılır (copytruncate aynı düğümü kısaltır).
    #[cfg(unix)]
    pub fn dondurme_denetle(&mut self) -> Dondurme {
        // Yol geçici olarak yoksa (döndürmenin ortası) eldeki dosya okunmaya devam eder
        let Ok(bilgi) = fs::metadata(&self.yol) else {
            return Dondurme::Yok;
        };
        let kimlik = Kimlik::new(&bilgi);
        if self.kimlik.is_some_and(|eski| eski != kimlik) {
            // Yeni dosya açılamazsa (yarım kalmış bir döndürme) eskisi okunmaya devam eder
            let Ok(dosya) = File::open(&self.yol) else {
                return Dondurme::Yok;
            };
            self.dosya = dosya;
            self.kimlik = Some(kimlik);
            self.konum = 0;
            return Dondurme::Donduruldu;
        }
        self.kisalmis_mi()
    }

    /// Windows'ta yoldaki dosya her seferinde yeniden açılır ve eldekiyle kimliğinden (birimin
    /// seri numarası ve dosyanın numarası) karşılaştırılır. Oluşturulma zamanı güvenilir
    /// değildir: NTFS, yeniden adlandırılan ya da silinen bir dosyanın yerine 15 saniye içinde
    /// aynı adla açılan dosyaya eskisinin oluşturulma zamanını verir (dosya adı tünellemesi).
    /// Kimlik okunamazsa (dosya numarası vermeyen bir ağ sürücüsü) oluşturulma zamanı başkaysa
    /// ya da yoldaki dosya eldekinden kısaysa yolda başka bir dosya vardır. İki tutamacın
    /// boyları güvenilirdir; yolun boyu ise dosyayı yazan süreç tutamacını kapatana kadar
    /// güncellenmeyebilir.
    #[cfg(not(unix))]
    pub fn dondurme_denetle(&mut self) -> Dondurme {
        let Ok(yeni) = File::open(&self.yol) else {
            return Dondurme::Yok;
        };
        let baska = match (dosya_kimligi(&yeni), dosya_kimligi(&self.dosya)) {
            (Some(yeni_kimlik), Some(eski_kimlik)) => yeni_kimlik != eski_kimlik,
            _ => {
                let (Ok(yeni_bilgi), Ok(eski_bilgi)) = (yeni.metadata(), self.dosya.metadata())
                else {
                    return Dondurme::Yok;
                };
                yeni_bilgi.created().ok() != eski_bilgi.created().ok()
                    || yeni_bilgi.len() < eski_bilgi.len()
            }
        };
        if baska {
            self.dosya = yeni;
            self.konum = 0;
            return Dondurme::Donduruldu;
        }
        self.kisalmis_mi()
    }

    /// Eldeki dosya okunandan kısaysa (copytruncate) başa sarılır.
    fn kisalmis_mi(&mut self) -> Dondurme {
        let Ok(bilgi) = self.dosya.metadata() else {
            return Dondurme::Yok;
        };
        if bilgi.len() < self.konum && self.dosya.seek(SeekFrom::Start(0)).is_ok() {
            self.konum = 0;
            return Dondurme::Donduruldu;
        }
        Dondurme::Yok
    }

    /// Dosyayı kaldığı yerden sonuna kadar okur; her parçayı `isle`ye verir. Hiç bayt
    /// gelmediyse false.
    #[cfg(test)]
    pub fn oku(&mut self, isle: impl FnMut(&[u8])) -> io::Result<bool> {
        self.oku_surdukce(&|| true, isle)
    }

    /// `oku` gibi; `surer` false döndürünce parçalar arasında bırakır. Kalan baytlar bir sonraki
    /// okumada gelir.
    fn oku_surdukce(
        &mut self,
        surer: &dyn Fn() -> bool,
        mut isle: impl FnMut(&[u8]),
    ) -> io::Result<bool> {
        let mut geldi = false;
        loop {
            if !surer() {
                return Ok(geldi);
            }
            match self.dosya.read(&mut self.parca) {
                Ok(0) => return Ok(geldi),
                Ok(okunan) => {
                    self.konum += okunan as u64;
                    geldi = true;
                    isle(&self.parca[..okunan]);
                }
                Err(hata) if hata.kind() == io::ErrorKind::Interrupted => {}
                Err(hata) => return Err(hata),
            }
        }
    }

    /// Eldeki dosyanın son değiştirilmesinden bu yana geçen süre. Bilinmiyorsa (ya da
    /// değiştirilme zamanı gelecekteyse: saatler uyuşmuyor) None.
    pub fn degismeden_gecen(&self) -> Option<Duration> {
        let degisti = self
            .dosya
            .metadata()
            .and_then(|bilgi| bilgi.modified())
            .ok()?;
        SystemTime::now().duration_since(degisti).ok()
    }

    /// Dosyadaki konum: okunan bayt sayısı.
    #[cfg(test)]
    fn konum(&self) -> u64 {
        self.konum
    }
}

/// Bir akışı (standart girdi, boru) ayrı bir iş parçacığında okur; parçaları kanaldan verir.
/// Akış bitince kanal kapanır. Kanal sınırlıdır: ana döngü yavaş kalırsa okuma bekler, bellek
/// parçalarla dolmaz.
pub fn akis_baslat(mut okuyucu: impl Read + Send + 'static) -> Receiver<io::Result<Vec<u8>>> {
    let (gonderen, alan) = mpsc::sync_channel(8);
    thread::spawn(move || {
        let mut parca = vec![0u8; TAMPON];
        loop {
            match okuyucu.read(&mut parca) {
                Ok(0) => break,
                Ok(okunan) => {
                    if gonderen.send(Ok(parca[..okunan].to_vec())).is_err() {
                        break;
                    }
                }
                Err(hata) if hata.kind() == io::ErrorKind::Interrupted => {}
                Err(hata) => {
                    let _ = gonderen.send(Err(hata));
                    break;
                }
            }
        }
    });
    alan
}

/// Deponun penceresi için örnek kaynağı: pencerenin sıra numaralarını deponun sıra numaralarına
/// çevirir (`Depo::pencere`), bulunanları geri çevirir.
struct CevrilmisKaynak<'a> {
    ic: &'a mut dyn OrnekKaynagi,
    /// Pencerenin k. kaydının depodaki sıra numarası.
    tam_sira: &'a [usize],
}

impl OrnekKaynagi for CevrilmisKaynak<'_> {
    fn mesajlar(&mut self, istekler: &[OrnekIstegi<'_>]) -> io::Result<HashMap<usize, String>> {
        let cevrilen: Vec<OrnekIstegi<'_>> = istekler
            .iter()
            .map(|istek| OrnekIstegi {
                sira: self.tam_sira[istek.sira],
                ..*istek
            })
            .collect();
        let bulunanlar = self.ic.mesajlar(&cevrilen)?;
        Ok(istekler
            .iter()
            .filter_map(|istek| {
                let mesaj = bulunanlar.get(&self.tam_sira[istek.sira])?;
                Some((istek.sira, mesaj.clone()))
            })
            .collect())
    }

    fn degisti(&self) -> bool {
        self.ic.degisti()
    }
}

/// Örneklerin çizimler arasında saklandığı kaynak. Kayan bir pencerede (`--son 1sa`) ilk kaydı
/// pencerenin dışında kalan her alt grubun örneği, pencerenin içindeki ilk kaydının mesajıdır
/// ve girdiden yeniden okunur. Pencere her çizimde biraz kaydığı için istenenlerin çoğu bir
/// önceki çizimde de istenmiştir: onlar yeniden okunmaz. Bir çizimde istenmeyenler unutulur;
/// saklananlar en fazla bir çizimin istediği kadardır. Sıra numarası bir kaydı hep gösterir:
/// döndürmeden önce okunanlar, eski dosya artık okunamasa da doğrudur.
struct OnbellekliKaynak<'a> {
    ic: &'a mut dyn OrnekKaynagi,
    /// Önceki çizimde okunanlar.
    onceki: &'a HashMap<usize, String>,
    /// Bu çizimde istenenler.
    simdiki: &'a mut HashMap<usize, String>,
}

impl OrnekKaynagi for OnbellekliKaynak<'_> {
    fn mesajlar(&mut self, istekler: &[OrnekIstegi<'_>]) -> io::Result<HashMap<usize, String>> {
        let mut bulunanlar = HashMap::with_capacity(istekler.len());
        let mut eksikler = Vec::new();
        for istek in istekler {
            match self
                .simdiki
                .get(&istek.sira)
                .or_else(|| self.onceki.get(&istek.sira))
            {
                Some(mesaj) => {
                    bulunanlar.insert(istek.sira, mesaj.clone());
                }
                None => eksikler.push(*istek),
            }
        }
        if !eksikler.is_empty() {
            bulunanlar.extend(self.ic.mesajlar(&eksikler)?);
        }
        for (sira, mesaj) in &bulunanlar {
            self.simdiki.insert(*sira, mesaj.clone());
        }
        Ok(bulunanlar)
    }

    fn degisti(&self) -> bool {
        self.ic.degisti()
    }
}

/// Döndürmeden sonraki örnek kaynağı: eski dosyanın kayıtları (sırası `ilk`ten küçük olanlar)
/// yeni dosyadan okunamaz; onlar istenmez.
struct SinirliKaynak<'a> {
    ic: &'a mut dyn OrnekKaynagi,
    ilk: usize,
}

impl OrnekKaynagi for SinirliKaynak<'_> {
    fn mesajlar(&mut self, istekler: &[OrnekIstegi<'_>]) -> io::Result<HashMap<usize, String>> {
        let okunabilenler: Vec<OrnekIstegi<'_>> = istekler
            .iter()
            .copied()
            .filter(|istek| istek.sira >= self.ilk)
            .collect();
        if okunabilenler.is_empty() {
            return Ok(HashMap::new());
        }
        self.ic.mesajlar(&okunabilenler)
    }

    fn degisti(&self) -> bool {
        self.ic.degisti()
    }
}

/// Girdinin yeniden okunabilen hali: örnekler için.
enum Yeniden {
    /// İzlenen dosyanın kendisi; her çizimde yeniden açılır.
    Dosya(PathBuf),
    /// Standart girdinin geçici kopyası; parçalar geldikçe ona da yazılır.
    Kopya(GeciciDosya),
    /// Yeniden okunamaz: örnekler depodakilerden seçilir.
    Yok,
}

/// Raporu çizen: terminalde ekranı temizleyerek, başka bir çıktıda ayırıcıyla.
pub struct Cizici {
    cikti: Box<dyn Write>,
    terminal: bool,
    cizildi: bool,
}

impl Cizici {
    /// Standart çıktıya çizer. Windows'un eski konsolunda ekranı temizleyen kaçış dizileri
    /// ancak açılırsa çalışır (`sanal_terminali_ac`); açılamazsa çıktı terminal değilmiş gibi
    /// ayırıcıyla çizilir.
    pub fn standart_cikti() -> Cizici {
        let terminal = io::stdout().is_terminal() && sanal_terminali_ac();
        Cizici::new(Box::new(BufWriter::new(io::stdout())), terminal)
    }

    pub fn new(cikti: Box<dyn Write>, terminal: bool) -> Cizici {
        Cizici {
            cikti,
            terminal,
            cizildi: false,
        }
    }

    /// Durum satırını ve raporu yazar.
    ///
    /// Terminalde ekran ve kaydırma geçmişi temizlenir, durum satırı en alta yazılır: rapor
    /// ekrandan uzunsa başı yukarı kayar, durum satırı hep görünür. Uyarılar da (standart
    /// hataya yazılır yazılmaz ekran temizlendiği için) durum satırının üstünde tekrarlanır.
    /// Başka bir çıktıda (dosya, boru) çizimler bir ayırıcıyla art arda yazılır, durum satırı
    /// başlarındadır; uyarılar yalnızca standart hatadadır.
    pub fn ciz(&mut self, durum: &str, uyarilar: &[String], ozet: &Ozet) -> io::Result<()> {
        let cikti = &mut self.cikti;
        if self.terminal {
            // İmleci sol üste al, ekranı ve kaydırma geçmişini temizle
            write!(cikti, "\x1b[H\x1b[2J\x1b[3J")?;
            rapor::metin_yaz(cikti, ozet)?;
            writeln!(cikti)?;
            for uyari in uyarilar {
                writeln!(cikti, "{uyari}")?;
            }
            writeln!(cikti, "{durum}")?;
        } else {
            if self.cizildi {
                writeln!(cikti, "{AYIRICI}")?;
            }
            writeln!(cikti, "{durum}")?;
            rapor::metin_yaz(cikti, ozet)?;
        }
        cikti.flush()?;
        self.cizildi = true;
        Ok(())
    }
}

/// Windows'un konsolunda ekranı temizleyen kaçış dizilerini (sanal terminal işlemeyi) açar.
/// Windows Terminal'de zaten açıktır; eski konsolda (conhost) program açmalıdır, yoksa
/// `\x1b[2J` ekrana olduğu gibi yazılır. Açılamazsa false.
#[cfg(windows)]
fn sanal_terminali_ac() -> bool {
    use std::os::windows::io::AsRawHandle;
    type Tutamac = *mut std::ffi::c_void;
    const SANAL_TERMINAL_ISLEME: u32 = 0x0004; // ENABLE_VIRTUAL_TERMINAL_PROCESSING
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleMode(konsol: Tutamac, kip: *mut u32) -> i32;
        fn SetConsoleMode(konsol: Tutamac, kip: u32) -> i32;
    }
    let konsol = io::stdout().as_raw_handle();
    let mut kip = 0u32;
    // SAFETY: tutamaç standart çıktınındır ve program boyunca açıktır; `kip` yazılabilir bir
    // u32'dir. İki işlev de başarısızlıkta 0 döndürür, belleğe başka bir şey yazmaz.
    unsafe {
        GetConsoleMode(konsol, &mut kip) != 0
            && (kip & SANAL_TERMINAL_ISLEME != 0
                || SetConsoleMode(konsol, kip | SANAL_TERMINAL_ISLEME) != 0)
    }
}

/// Unix terminalleri kaçış dizilerini her zaman işler.
#[cfg(not(windows))]
fn sanal_terminali_ac() -> bool {
    true
}

/// İzlemenin bir anı: arayüzün gösterdiği her şey.
pub struct Goruntu {
    pub ozet: Ozet,
    /// Log en az bir kez döndürüldü.
    pub donduruldu: bool,
    /// Şimdiye kadarki uyarılar, çıkış sırasıyla.
    pub uyarilar: Vec<String>,
}

/// İzlemenin durumu: depo, toplanmakta olan kayıt, bekleyen satır ve çizim.
pub struct Izleyici<'a> {
    secenekler: &'a Secenekler,
    aralik: Duration,
    yol_metni: &'a str,
    gosterilen_yol: &'a str,
    depo: Depo,
    toplayici: KayitToplayici,
    soyucu: CanliSoyucu,
    tampon: SatirTamponu,
    yeniden: Yeniden,
    /// Döndürmeden sonra: bu sıradan önceki kayıtlar artık yeniden okunamaz.
    ilk_okunabilir: usize,
    donduruldu: bool,
    /// Raporu yazan; arayüzde None (rapor yazılmaz, `goruntu_adimi` ile alınır).
    cizici: Option<Cizici>,
    /// Son çizimdeki satır sayıları ve depodaki kayıt sayısı: değişmediyse çizilmez.
    son_cizilen: Option<(SatirSayilari, usize)>,
    /// Girdiden en son bayt gelen an.
    son_veri: Instant,
    uyarildi: Uyarilar,
    /// Yazılan uyarılar: terminalde her çizimde durum satırının üstünde tekrarlanır.
    uyarilar: Vec<String>,
    /// Önceki çizimde okunan örnekler (`OnbellekliKaynak`).
    ornekler: HashMap<usize, String>,
    /// Standart girdinin geçici kopyasına yazılan bayt sayısı ve en fazla yazılabilecek
    /// (`KOPYA_SINIRI`; testlerde daha küçük).
    kopyalanan: u64,
    kopya_siniri: u64,
}

/// Standart girdi izlenirken geçici kopyanın en büyük boyu (256 MB). Kopya yalnızca ani
/// artışların örnekleri için tutulur ve izleme sürdükçe büyür; `/tmp` birçok dağıtımda
/// bellektedir. Sınır aşılınca kopya bırakılır: daha önce okunan örnekler saklanır, yenileri
/// aynı kalıpta aynı seviyedeki ilk kaydın mesajı olur.
const KOPYA_SINIRI: u64 = 256 << 20;

/// Bir kez yazılan uyarılar.
#[derive(Default)]
struct Uyarilar {
    gecersiz_utf8: bool,
    kayit_yok: bool,
    taninmayan_seviye: bool,
    baska_bicim: bool,
    kopya: bool,
    ogrenme_siniri: bool,
}

impl<'a> Izleyici<'a> {
    /// `yeniden_okunabilir`: dosya izleniyorsa yolu (örnekler ondan okunur); standart girdide
    /// None (ani artış istendiyse geçici bir kopya tutulmaya çalışılır). `cizici` None ise ne
    /// rapor ne uyarı yazılır: ikisi de `Goruntu` ile verilir.
    pub fn new(
        secenekler: &'a Secenekler,
        izleme: Izleme,
        yol_metni: &'a str,
        gosterilen_yol: &'a str,
        yeniden_okunabilir: Option<&Path>,
        cizici: Option<Cizici>,
    ) -> Izleyici<'a> {
        let rapor = &secenekler.rapor;
        // Zaman sınırları her çizimde uygulanır; okunurken yalnızca seviye süzülür
        let seviye = Filtre {
            seviye: rapor.filtre.seviye,
            ..Filtre::default()
        };
        let filtre =
            (!seviye.bos_mu()).then(|| seviye.coz(None).expect("yalnızca seviye: aralık yok"));
        let depo = Depo::new(DepoAyarlari {
            drain: rapor.drain.clone(),
            filtre,
            saat_dilimi: rapor.saat_dilimi,
            satir_bicimi: rapor.satir_bicimi.clone(),
            konum_turu: rapor.konum_turu,
            maskeler: rapor.maskeler.clone(),
            guvenli: rapor.guvenli,
            bellek_siniri: rapor.bellek_siniri,
            // Kayan pencere herhangi bir saniyede başlayabilir: her kayıt gerekir
            sutunlar: Detail::EveryRecord,
        });
        let mut uyarildi = Uyarilar::default();
        let mut uyarilar = Vec::new();
        let yeniden = match yeniden_okunabilir {
            Some(yol) => Yeniden::Dosya(yol.to_path_buf()),
            None if rapor.ani_artis.is_some() => match GeciciDosya::olustur() {
                Ok(gecici) => Yeniden::Kopya(gecici),
                Err(hata) => {
                    let uyari = crate::kopya_uyarisi(&hata);
                    eprintln!("{uyari}");
                    uyarilar.push(uyari);
                    uyarildi.kopya = true;
                    Yeniden::Yok
                }
            },
            None => Yeniden::Yok,
        };
        let mut toplayici = KayitToplayici::new(rapor.satir_bicimi.clone());
        toplayici.canli(None);
        Izleyici {
            secenekler,
            aralik: izleme.aralik,
            yol_metni,
            gosterilen_yol,
            depo,
            toplayici,
            soyucu: CanliSoyucu::new(rapor.satir_bicimi.desenli()),
            tampon: SatirTamponu::default(),
            yeniden,
            ilk_okunabilir: 0,
            donduruldu: false,
            cizici,
            son_cizilen: None,
            son_veri: Instant::now(),
            uyarildi,
            uyarilar,
            ornekler: HashMap::new(),
            kopyalanan: 0,
            kopya_siniri: KOPYA_SINIRI,
        }
    }

    /// Dosyanın şimdiye kadar yazılmış satırları yalnızca saat yazıyor; günleri bunlar.
    pub fn gunler_ver(&mut self, gunler: Gunler) {
        self.uyari(crate::saatli_notu(self.gosterilen_yol, &gunler));
        self.toplayici.canli(Some(gunler));
    }

    /// Şimdiye kadarki uyarılar.
    pub fn uyarilar(&self) -> &[String] {
        &self.uyarilar
    }

    /// Bir uyarı: standart hataya yazılır; terminalde ekran her çizimde temizlendiği için
    /// çizimlerde de gösterilir. Arayüz açıkken yazılmaz, ekranı bozardı.
    fn uyari(&mut self, uyari: String) {
        if self.cizici.is_some() {
            eprintln!("{uyari}");
        }
        self.uyarilar.push(uyari);
    }

    /// Girdiden gelen bir parçayı işler: tamamlanan satırlar kayıt toplayıcıya, tamamlanan
    /// kayıtlar depoya gider.
    pub fn isle(&mut self, parca: &[u8]) {
        self.son_veri = Instant::now();
        let soyulan = self.soyucu.ekle(parca);
        self.soyulani_isle(&soyulan);
    }

    /// Zarfları (`zarf`) soyulmuş bir parça.
    fn soyulani_isle(&mut self, parca: &[u8]) {
        if parca.is_empty() {
            return;
        }
        // Kopyanın konumu örnekler okunurken (`YenidenOkuyucu`, aynı dosya tutamacı) değişir:
        // her parça dosyanın sonuna yazılır
        if let Yeniden::Kopya(gecici) = &self.yeniden {
            let sonuc = if self.kopyalanan + parca.len() as u64 > self.kopya_siniri {
                Err(None)
            } else {
                gecici
                    .dosya()
                    .seek(SeekFrom::End(0))
                    .and_then(|_| gecici.dosya().write_all(parca))
                    .map_err(Some)
            };
            match sonuc {
                Ok(()) => self.kopyalanan += parca.len() as u64,
                // Kopya yazılamıyor (disk dolu) ya da sınırı aştı: bırakılır, bundan sonra
                // örnekler depodakilerden seçilir
                Err(hata) => {
                    self.yeniden = Yeniden::Yok;
                    if !self.uyarildi.kopya {
                        self.uyarildi.kopya = true;
                        let uyari = match hata {
                            Some(hata) => crate::kopya_uyarisi(&hata),
                            None => kopya_siniri_uyarisi(self.kopya_siniri),
                        };
                        self.uyari(uyari);
                    }
                }
            }
        }
        let simdi = crate::simdi();
        self.toplayici.tarih_ver(simdi);
        self.depo.simdi_ver(simdi);
        self.tampon.ekle(parca, |satir, konum| {
            self.toplayici.satir(satir, konum, &mut self.depo);
        });
    }

    /// Girdi bir aralık boyunca sessiz kaldıysa bekleyen satır ve toplanmakta olan kayıt
    /// tamamlanmış sayılır. Ortasında kesilen bir JSON satırı `YARIM_BEKLEME` aralık bekler:
    /// tamponlu bir boru (`tail -f | grep | veylog`) satırları ortalarından böler.
    pub fn sessizligi_denetle(&mut self) {
        let sessiz = self.son_veri.elapsed();
        let blok_acik = self.toplayici.blok_acik();
        let bekleyen = blok_acik
            || self.toplayici.bekliyor()
            || self.tampon.bekleyen_var()
            || self.soyucu.kararsiz();
        if !bekleyen || sessiz < self.aralik {
            return;
        }
        let bas = self.soyucu.sessiz();
        self.soyulani_isle(&bas);
        let blok_acik = self.toplayici.blok_acik();
        let yarim = sessiz < self.aralik.saturating_mul(YARIM_BEKLEME)
            && (blok_acik
                || self
                    .tampon
                    .bekleyen_satir()
                    .is_some_and(|satir| self.toplayici.yarim_json_mu(&satir)));
        if !yarim {
            self.bitir();
        } else if !blok_acik && !self.toplayici.metin_bekliyor() {
            // Bir metin kaydı ise satırıyla birlikte bekler: satır onun devamı olabilir
            self.toplayici.bitir(&mut self.depo);
        }
    }

    /// Girdi sonuna kadar okundu: standart girdi kapandı ya da dosya döndürüldü.
    fn girdi_bitti(&mut self) {
        let kalan = self.soyucu.bitir();
        self.soyulani_isle(&kalan);
        self.bitir();
    }

    /// Girdi bitti ya da sessiz kaldı: bekleyen her şey depoya alınır.
    pub fn bitir(&mut self) {
        let bas = self.soyucu.sessiz();
        self.soyulani_isle(&bas);
        self.tampon.bitir(|satir, konum| {
            self.toplayici.satir(satir, konum, &mut self.depo);
        });
        self.toplayici.bitir(&mut self.depo);
    }

    /// Dosya döndürüldü: eski dosya bitmiştir, bekleyen satırı ve kaydı depoya alınır; yeni
    /// dosyanın konumları sıfırdan sayılır.
    pub fn donduruldu(&mut self) {
        self.girdi_bitti();
        self.tampon.sifirla();
        self.toplayici.yeni_girdi();
        self.toplayici.canli(None);
        self.depo.yeni_girdi();
        self.ilk_okunabilir = self.depo.kayit_sayisi();
        self.donduruldu = true;
    }

    /// Son çizimden beri satır ya da kayıt sayısı değişti mi?
    pub fn degisti(&self) -> bool {
        self.son_cizilen != Some(self.durum())
    }

    fn durum(&self) -> (SatirSayilari, usize) {
        (self.toplayici.sayilar(), self.depo.kayit_sayisi())
    }

    /// Depodaki kayıt sayısı.
    #[cfg(test)]
    pub fn kayit_sayisi(&self) -> usize {
        self.depo.kayit_sayisi()
    }

    /// Raporu depodan üretip çizer.
    pub fn ciz(&mut self) -> Result<(), Hata> {
        let ozet = self.ozetle()?;
        let durum = self.durum_satiri();
        if let Some(cizici) = &mut self.cizici {
            cizici
                .ciz(&durum, &self.uyarilar, &ozet)
                .map_err(Hata::Yazma)?;
        }
        Ok(())
    }

    /// Raporu depodan üretir. Bundan sonra yeni bir şey okunana kadar `degisti` false döner.
    fn ozetle(&mut self) -> Result<Ozet, Hata> {
        self.depo.ara_durum(OkumaSonucu {
            sayilar: self.toplayici.sayilar(),
            gecersiz_utf8: self.tampon.gecersiz_utf8(),
        });
        self.uyar();
        let rapor = &self.secenekler.rapor;
        let dizin = self.depo.dizin().clone();
        let (filtre, dilim) = (self.depo.filtre().copied(), self.depo.saat_dilimi());
        let bicim = self.toplayici.bicim().tarihli(crate::simdi());
        let maskeleyici = self.depo.maskeleyici().clone();
        let yeniden_okuyucu = |girdi: Box<dyn Okunan>| {
            YenidenOkuyucu::new(girdi, dizin, filtre, dilim)
                .bicimle(bicim)
                .maskeyle(maskeleyici)
        };
        let tamponlu = |dosya| BufReader::with_capacity(TAMPON, dosya);
        let mut kaynak: Box<dyn OrnekKaynagi> = match &self.yeniden {
            Yeniden::Dosya(yol) => match File::open(yol) {
                Ok(dosya) => Box::new(yeniden_okuyucu(self.soyucu.ac(tamponlu(dosya)))),
                Err(_) => Box::new(OkunamazKaynak),
            },
            // Kopyaya soyulmuş metin yazılır
            Yeniden::Kopya(gecici) => match gecici.dosya().try_clone() {
                Ok(dosya) => Box::new(yeniden_okuyucu(Box::new(tamponlu(dosya)))),
                Err(_) => Box::new(OkunamazKaynak),
            },
            Yeniden::Yok => Box::new(OkunamazKaynak),
        };
        let mut sinirli = SinirliKaynak {
            ic: kaynak.as_mut(),
            ilk: self.ilk_okunabilir,
        };
        let onceki = std::mem::take(&mut self.ornekler);
        let mut sinirli = OnbellekliKaynak {
            ic: &mut sinirli,
            onceki: &onceki,
            simdiki: &mut self.ornekler,
        };
        let ozet = if rapor.filtre.zaman_sinirli() {
            // Pencere okunan en yeni kayda göre çözülür, seviye filtresine uymasa da: toplu
            // okumadaki ön tarama da bütün kayıtlara bakar. Log ilerledikçe aralık boşalabilir
            // (`--bitis 2026-10-25`): o zaman pencerede kayıt yoktur, izleme sürer.
            let cozulmus = rapor.filtre.coz_bos_olabilir(self.depo.okunan_en_yeni());
            // Deponun örnekleri önce tamamlanır: pencere onları paylaşır, bir kez okunur
            self.depo
                .ornekleri_tamamla(&mut sinirli)
                .map_err(|hata| Hata::Ozet(OzetHatasi::Okuma(hata)))?;
            let (mut pencere, tam_sira) = self.depo.pencere(cozulmus);
            let mut cevrilmis = CevrilmisKaynak {
                ic: &mut sinirli,
                tam_sira: &tam_sira,
            };
            Ozet::hesapla(
                self.yol_metni.to_owned(),
                &mut pencere,
                rapor,
                &mut cevrilmis,
            )
        } else {
            Ozet::hesapla(
                self.yol_metni.to_owned(),
                &mut self.depo,
                rapor,
                &mut sinirli,
            )
        }
        .map_err(Hata::Ozet)?;
        self.son_cizilen = Some(self.durum());
        Ok(ozet)
    }

    /// Raporun başındaki satır:
    /// "İzleniyor: laravel.log · her 2 sn · 1234 kayıt · son kayıt 2026-10-24 14:03:11";
    /// İngilizcede "Watching: laravel.log · every 2 s · 1234 records · last record ..."
    fn durum_satiri(&self) -> String {
        let (yol, aralik, sayi) = (
            (self.depo.gizleyici()).map_or_else(
                || self.gosterilen_yol.to_owned(),
                |gizleyici| gizleyici.gizle(self.gosterilen_yol),
            ),
            aralik_yaz(self.aralik),
            self.depo.kayit_sayisi(),
        );
        let mut parcalar = match lang::current() {
            Lang::Tr => vec![format!("İzleniyor: {yol}"), format!("her {aralik}")],
            Lang::En => vec![format!("Watching: {yol}"), format!("every {aralik}")],
        };
        parcalar.push(lang::counted(sayi, "kayıt", "record", "records"));
        parcalar.push(match self.depo.okunan_en_yeni() {
            Some(en_yeni) => format!("{} {en_yeni}", lang::pick("son kayıt", "last record")),
            None => lang::pick("henüz kayıt yok", "no records yet").to_owned(),
        });
        if self.donduruldu {
            parcalar.push(lang::pick("döndürüldü", "rotated").to_owned());
        }
        parcalar.join(" · ")
    }

    /// Bir kez yazılan uyarılar: geçersiz UTF-8, biçimi uymayan log, seviyesi tanınmayan
    /// satırlar.
    fn uyar(&mut self) {
        if self.depo.gecersiz_utf8() && !self.uyarildi.gecersiz_utf8 {
            self.uyarildi.gecersiz_utf8 = true;
            self.uyari(crate::gecersiz_utf8_uyarisi(self.gosterilen_yol));
        }
        let sayilar = self.depo.sayilar();
        if sayilar.kayit == 0 && sayilar.satir > 0 && !self.uyarildi.kayit_yok {
            self.uyarildi.kayit_yok = true;
            let uyari =
                crate::kayit_yok_uyarisi(self.gosterilen_yol, &self.secenekler.rapor.satir_bicimi);
            self.uyari(uyari);
        }
        if sayilar.taninmayan_seviye > 0 && !self.uyarildi.taninmayan_seviye {
            self.uyarildi.taninmayan_seviye = true;
            self.uyari(crate::taninmayan_seviye_uyarisi(
                self.gosterilen_yol,
                sayilar.taninmayan_seviye,
                self.depo.satir_bicimi().desenli(),
            ));
        }
        if !self.uyarildi.ogrenme_siniri
            && let Some(uyari) = self.depo.gizleyici().and_then(|g| g.uyari())
        {
            self.uyarildi.ogrenme_siniri = true;
            self.uyari(uyari.to_owned());
        }
        if sayilar.baska_bicim > 0 && !self.uyarildi.baska_bicim {
            self.uyarildi.baska_bicim = true;
            self.uyari(crate::baska_bicim_uyarisi(
                self.gosterilen_yol,
                sayilar.baska_bicim,
            ));
        }
    }

    /// Dosyayı Ctrl+C'ye kadar izler.
    pub fn dosya_izle(mut self, mut kaynak: DosyaKaynagi) -> Result<(), Hata> {
        self.dosya_adimi(&mut kaynak, true)?;
        loop {
            thread::sleep(self.aralik);
            self.dosya_adimi(&mut kaynak, false)?;
        }
    }

    /// Dosya izlemenin bir adımı: yeni ne varsa okunur; bir şey değiştiyse (ilk adımda her
    /// zaman) rapor çizilir.
    fn dosya_adimi(&mut self, kaynak: &mut DosyaKaynagi, ilk: bool) -> Result<(), Hata> {
        if self.oku_adimi(kaynak, ilk, &|| true)? {
            self.ciz()?;
        }
        Ok(())
    }

    /// `dosya_adimi`nin arayüzdeki hali: çizilecek bir şey varsa görüntüsünü verir. `surer`
    /// false döndürürse okuma bırakılır ve görüntü üretilmez.
    pub fn goruntu_adimi(
        &mut self,
        kaynak: &mut DosyaKaynagi,
        ilk: bool,
        surer: &dyn Fn() -> bool,
    ) -> Result<Option<Goruntu>, Hata> {
        if !self.oku_adimi(kaynak, ilk, surer)? || !surer() {
            return Ok(None);
        }
        Ok(Some(Goruntu {
            ozet: self.ozetle()?,
            donduruldu: self.donduruldu,
            uyarilar: self.uyarilar.clone(),
        }))
    }

    /// Eldeki dosyada yeni ne varsa okunur; yolda artık başka bir dosya varsa (döndürme) eskisi
    /// bitmiş sayılır ve yenisi baştan okunur; sessizlik denetlenir. Rapor yeniden üretilmeli mi?
    fn oku_adimi(
        &mut self,
        kaynak: &mut DosyaKaynagi,
        ilk: bool,
        surer: &dyn Fn() -> bool,
    ) -> Result<bool, Hata> {
        kaynak
            .oku_surdukce(surer, |parca| self.isle(parca))
            .map_err(Hata::Okuma)?;
        // Yarıda bırakılan dosyanın kalanı bir döndürmede kaybolurdu: adım burada biter
        if !surer() {
            return Ok(false);
        }
        if kaynak.dondurme_denetle() == Dondurme::Donduruldu {
            self.donduruldu();
            kaynak
                .oku_surdukce(surer, |parca| self.isle(parca))
                .map_err(Hata::Okuma)?;
        }
        if ilk && let Some(gecen) = kaynak.degismeden_gecen() {
            match Instant::now().checked_sub(gecen) {
                // Dosya bir süredir değişmiyorsa sessizlik o zamandan sayılır
                Some(degisti) => self.son_veri = self.son_veri.min(degisti),
                // Makine açılmadan önce değişmiş: `Instant` o kadar geriye gidemez, sessizlik
                // çoktan doldu
                None => self.bitir(),
            }
        }
        self.sessizligi_denetle();
        Ok(ilk || self.degisti())
    }

    /// Bir akışı (standart girdi) bitene kadar izler; bitince son raporu çizer.
    pub fn akis_izle(mut self, alan: Receiver<io::Result<Vec<u8>>>) -> Result<(), Hata> {
        let mut son_cizim: Option<Instant> = None;
        loop {
            match alan.recv_timeout(self.aralik) {
                Ok(Ok(parca)) => self.isle(&parca),
                Ok(Err(hata)) => return Err(Hata::Okuma(hata)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.girdi_bitti();
                    return self.ciz();
                }
            }
            self.sessizligi_denetle();
            if (son_cizim.is_none() || self.degisti())
                && son_cizim.is_none_or(|an| an.elapsed() >= self.aralik)
            {
                self.ciz()?;
                son_cizim = Some(Instant::now());
            }
        }
    }
}

/// Standart girdinin geçici kopyası sınırını (`KOPYA_SINIRI`) aştı.
fn kopya_siniri_uyarisi(sinir: u64) -> String {
    let mb = sinir >> 20;
    match lang::current() {
        Lang::Tr => format!(
            "Uyarı: girdinin geçici kopyası {mb} MB'ı aştı ve bırakıldı; bundan sonraki bazı örnekler aynı kalıpta aynı seviyedeki ilk kaydın mesajı olacak."
        ),
        Lang::En => format!(
            "Warning: the temporary copy of the input exceeded {mb} MB and was dropped; some later samples will be the message of the first record with the same pattern and level."
        ),
    }
}

/// `--izle`: girdiyi canlı izler. Dosyaysa Ctrl+C'ye kadar; standart girdiyse (ya da boru,
/// aygıt gibi normal olmayan bir dosyaysa) girdi bitene kadar.
pub fn calistir(
    secenekler: &Secenekler,
    izleme: Izleme,
    standart_girdi: bool,
    yol_metni: &str,
    gosterilen_yol: &str,
) -> Result<(), Hata> {
    if standart_girdi {
        let izleyici = Izleyici::new(
            secenekler,
            izleme,
            yol_metni,
            gosterilen_yol,
            None,
            Some(Cizici::standart_cikti()),
        );
        return izleyici.akis_izle(akis_baslat(io::stdin()));
    }
    let mut dosya = dosyayi_ac(&secenekler.dosya).map_err(Hata::Okuma)?;
    if duz_dosya_mi(&dosya) {
        acici::izlenebilir_mi(&mut dosya).map_err(Hata::Okuma)?;
        let bicim = (secenekler.rapor.satir_bicimi).tarihli(crate::son_yazma(&dosya));
        let kopyasi = dosya.try_clone().map_err(Hata::Okuma)?;
        let gunler = Akis::ac(kopyasi, bicim.desenli())
            .and_then(|girdi| gunleri_bul(girdi, &bicim))
            .map_err(Hata::Okuma)?;
        dosya.seek(SeekFrom::Start(0)).map_err(Hata::Okuma)?;
        let kaynak = DosyaKaynagi::new(&secenekler.dosya, dosya);
        let mut izleyici = Izleyici::new(
            secenekler,
            izleme,
            yol_metni,
            gosterilen_yol,
            Some(&secenekler.dosya),
            Some(Cizici::standart_cikti()),
        );
        if let Some(gunler) = gunler {
            izleyici.gunler_ver(gunler);
        }
        izleyici.dosya_izle(kaynak)
    } else {
        // Boru ya da aygıt: standart girdi gibi bir kez, bitene kadar okunur
        let izleyici = Izleyici::new(
            secenekler,
            izleme,
            yol_metni,
            gosterilen_yol,
            None,
            Some(Cizici::standart_cikti()),
        );
        izleyici.akis_izle(akis_baslat(dosya))
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::ani_artis::ilgisiz_sel;
    use crate::komut_satiri::{self, Komut};
    use std::ffi::OsString;
    use std::sync::{Arc, Mutex};

    /// Parçaları ekler; satırları ve konumlarını toplar.
    fn satirlar(tampon: &mut SatirTamponu, parcalar: &[&[u8]]) -> Vec<(String, u64)> {
        let mut toplanan = Vec::new();
        for parca in parcalar {
            tampon.ekle(parca, |satir, konum| {
                toplanan.push((satir.to_owned(), konum))
            });
        }
        toplanan
    }

    #[test]
    fn satirlar_parca_sinirlarindan_bagimsiz() {
        let metin = b"ilk satir\nikinci\r\n\nson";
        let butun = {
            let mut tampon = SatirTamponu::default();
            let bulunan = satirlar(&mut tampon, &[metin]);
            assert!(tampon.bekleyen_var());
            // Bekleyen "son"un başı
            assert_eq!(tampon.konum(), 19);
            bulunan
        };
        assert_eq!(
            butun,
            vec![
                ("ilk satir".to_owned(), 0),
                ("ikinci".to_owned(), 10),
                (String::new(), 18)
            ]
        );
        // Her bayt sınırından bölünmüş parçalar aynı satırları verir
        for bolme in 1..metin.len() {
            let mut tampon = SatirTamponu::default();
            let parcalar: Vec<&[u8]> = vec![&metin[..bolme], &metin[bolme..]];
            assert_eq!(satirlar(&mut tampon, &parcalar), butun, "bölme: {bolme}");
            assert_eq!(tampon.konum(), 19);
        }
        // Bekleyen son satır, satır sonu gelince verilir
        let mut tampon = SatirTamponu::default();
        satirlar(&mut tampon, &[metin]);
        assert_eq!(
            satirlar(&mut tampon, &[b" satir\n"]),
            vec![("son satir".to_owned(), 19)]
        );
        assert!(!tampon.bekleyen_var());
        assert_eq!(tampon.konum(), 29);
        // Girdi biterse (ya da sessiz kalırsa) satır sonu olmadan verilir; sondaki \r kalır
        let mut tampon = SatirTamponu::default();
        assert_eq!(
            butun_satirlar(&mut tampon, &[b"bir\nson\r"]),
            vec![("bir".to_owned(), 0), ("son\r".to_owned(), 4)]
        );
        assert_eq!(tampon.konum(), 8);
        // Bekleyen yoksa bitir bir şey vermez
        tampon.bitir(|_, _| panic!("satır beklenmiyordu"));
    }

    /// Parçalar ve son `bitir`: tampon girdinin bütün satırlarını verir.
    fn butun_satirlar(tampon: &mut SatirTamponu, parcalar: &[&[u8]]) -> Vec<(String, u64)> {
        let mut toplanan = satirlar(tampon, parcalar);
        tampon.bitir(|satir, konum| toplanan.push((satir.to_owned(), konum)));
        assert!(!tampon.bekleyen_var());
        toplanan
    }

    #[test]
    fn tampon_parcalarla_satir_okuyucuyla_ayni_satirlari_verir() {
        // Rastgele baytlar (satır sonları, CR, iki baytlı Ö'nün yarıları, geçersiz bayt) rastgele
        // parçalara bölünür; satırlar, konumları ve geçersiz UTF-8 bilgisi girdinin bir kerede
        // okunmasıyla (`SatirOkuyucu`) aynı olmalı. Küçük satır sınırlarıyla da.
        let harfler: [&[u8]; 7] = [
            b"a",
            b"\n",
            b"\r",
            b"\r\n",
            "Ö".as_bytes(),
            b"\xff",
            b"\xc3",
        ];
        let mut tohum: u64 = 0x5eed;
        let mut rastgele = |ust: usize| {
            tohum = tohum
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (tohum >> 33) as usize % ust
        };
        for deneme in 0..3_000 {
            let mut girdi = Vec::new();
            for _ in 0..rastgele(24) {
                girdi.extend_from_slice(harfler[rastgele(harfler.len())]);
            }
            let sinir = [1, 2, 3, 4, 7, SATIR_SINIRI][rastgele(6)];
            let mut okuyucu = crate::okuyucu::SatirOkuyucu::sinirli(io::Cursor::new(&girdi), sinir);
            let mut beklenen = Vec::new();
            while let Some((satir, konum)) = okuyucu.sonraki().unwrap() {
                beklenen.push((satir.into_owned(), konum));
            }
            let mut parcalar: Vec<&[u8]> = Vec::new();
            let mut kalan = &girdi[..];
            while !kalan.is_empty() {
                let (parca, geri) = kalan.split_at(1 + rastgele(kalan.len()));
                parcalar.push(parca);
                kalan = geri;
            }
            let mut tampon = SatirTamponu::sinirli(sinir);
            assert_eq!(
                butun_satirlar(&mut tampon, &parcalar),
                beklenen,
                "deneme {deneme}: {girdi:?}, sınır {sinir}, parçalar {parcalar:?}"
            );
            assert_eq!(
                tampon.gecersiz_utf8(),
                okuyucu.gecersiz_utf8(),
                "deneme {deneme}"
            );
        }
    }

    #[test]
    fn cok_baytli_karakter_parca_sinirinda_bolunebilir() {
        let metin = "Ödeme alındı: ürün\n".as_bytes();
        let mut tampon = SatirTamponu::default();
        // "Ö" iki bayttır: ilk baytı birinci parçada
        let bulunan = satirlar(&mut tampon, &[&metin[..1], &metin[1..]]);
        assert_eq!(bulunan, vec![("Ödeme alındı: ürün".to_owned(), 0)]);
        assert!(!tampon.gecersiz_utf8());
        // Gerçekten geçersiz bayt � olur ve işaretlenir
        let mut tampon = SatirTamponu::default();
        let bulunan = satirlar(&mut tampon, &[b"a\xffb\n"]);
        assert_eq!(bulunan, vec![("a\u{FFFD}b".to_owned(), 0)]);
        assert!(tampon.gecersiz_utf8());
    }

    #[test]
    fn siniri_asan_satir_kesilir_sonrasi_atilir() {
        let mut tampon = SatirTamponu::sinirli(4);
        let bulunan = satirlar(&mut tampon, &[b"abc", b"defgh\nxy\n"]);
        assert_eq!(bulunan, vec![("abcd".to_owned(), 0), ("xy".to_owned(), 9)]);
        assert!(!tampon.bekleyen_var());
        // Tam sınıra sığan satır kesilmiş sayılmaz: sondaki \r atılır
        let mut tampon = SatirTamponu::sinirli(4);
        assert_eq!(
            satirlar(&mut tampon, &[b"abc\r\n"]),
            vec![("abc".to_owned(), 0)]
        );
        // Kesilen yerde yarım kalan UTF-8 karakteri atılır, geçersiz sayılmaz
        let mut tampon = SatirTamponu::sinirli(2);
        assert_eq!(
            satirlar(&mut tampon, &["aÖb\n".as_bytes()]),
            vec![("a".to_owned(), 0)]
        );
        assert!(!tampon.gecersiz_utf8());
        // Kesilmiş bir satır beklerken girdi biterse kesilmiş haliyle verilir; yeni girdinin
        // (döndürülen dosyanın) konumları sıfırdan sayılır
        let mut tampon = SatirTamponu::sinirli(4);
        satirlar(&mut tampon, &[b"abcdefg"]);
        assert!(tampon.bekleyen_var());
        assert_eq!(
            butun_satirlar(&mut tampon, &[]),
            vec![("abcd".to_owned(), 0)]
        );
        assert_eq!(tampon.konum(), 7);
        tampon.sifirla();
        assert_eq!(tampon.konum(), 0);
        assert_eq!(
            satirlar(&mut tampon, &[b"hi\n"]),
            vec![("hi".to_owned(), 0)]
        );
    }

    #[test]
    fn aralik_okunur_yazilir() {
        assert_eq!(aralik_yaz(Duration::from_millis(500)), "500 ms");
        assert_eq!(aralik_yaz(Duration::from_secs(2)), "2 sn");
        assert_eq!(aralik_yaz(Duration::from_millis(1_500)), "1 sn 500 ms");
        assert_eq!(aralik_yaz(Duration::from_secs(90)), "1 dk 30 sn");
    }

    /// Testin geçici dosyası: her test kendi adını verir.
    fn gecici_yol(ad: &str) -> PathBuf {
        std::env::temp_dir().join(format!("veylog-izle-{}-{ad}", std::process::id()))
    }

    #[test]
    fn dosya_kaldigi_yerden_okunur_kisalirsa_bastan() {
        let yol = gecici_yol("kisalan.log");
        fs::write(&yol, b"bir\n").unwrap();
        let mut kaynak = DosyaKaynagi::ac(&yol).unwrap();
        let mut okunan = Vec::new();
        assert!(kaynak.oku(|parca| okunan.extend_from_slice(parca)).unwrap());
        assert_eq!(okunan, b"bir\n");
        // Yeni bir şey yoksa hiçbir parça gelmez
        assert!(!kaynak.oku(|_| panic!("parça beklenmiyordu")).unwrap());
        assert_eq!(kaynak.dondurme_denetle(), Dondurme::Yok);
        // Eklenen kısım kaldığı yerden okunur
        fs::OpenOptions::new()
            .append(true)
            .open(&yol)
            .unwrap()
            .write_all(b"iki\n")
            .unwrap();
        okunan.clear();
        assert!(kaynak.oku(|parca| okunan.extend_from_slice(parca)).unwrap());
        assert_eq!(okunan, b"iki\n");
        assert_eq!(kaynak.konum(), 8);
        // Dosya kısaldı (copytruncate): baştan okunur
        fs::write(&yol, b"uc\n").unwrap();
        assert_eq!(kaynak.dondurme_denetle(), Dondurme::Donduruldu);
        assert_eq!(kaynak.konum(), 0);
        okunan.clear();
        kaynak.oku(|parca| okunan.extend_from_slice(parca)).unwrap();
        assert_eq!(okunan, b"uc\n");
        fs::remove_file(&yol).ok();
    }

    #[test]
    fn yolda_baska_dosya_varsa_donduruldu() {
        let yol = gecici_yol("donen.log");
        fs::write(&yol, b"eski\n").unwrap();
        let mut kaynak = DosyaKaynagi::ac(&yol).unwrap();
        kaynak.oku(|_| {}).unwrap();
        // Yol geçici olarak yok: döndürme sayılmaz, eldeki dosya okunur
        let yedek = gecici_yol("donen.log.1");
        fs::rename(&yol, &yedek).unwrap();
        assert_eq!(kaynak.dondurme_denetle(), Dondurme::Yok);
        // Eskisiyle aynı boyda yeni bir dosya: baştan okunur. Windows'ta (NTFS) yeni dosya
        // eskisinin oluşturulma zamanını da alır (dosya adı tünellemesi); ayırt eden kimliktir.
        fs::write(&yol, b"yeni\n").unwrap();
        assert_eq!(kaynak.dondurme_denetle(), Dondurme::Donduruldu);
        let mut okunan = Vec::new();
        kaynak.oku(|parca| okunan.extend_from_slice(parca)).unwrap();
        assert_eq!(okunan, b"yeni\n");
        // Konumlar yeni dosyada sıfırdan sayılır
        assert_eq!(kaynak.konum(), 5);
        fs::remove_file(&yol).ok();
        fs::remove_file(&yedek).ok();
    }

    /// Windows'ta dosyanın kimliği tutamaçtan bağımsızdır ve dosya yeniden adlandırılınca
    /// değişmez; yerine aynı adla açılan dosyanınki başkadır.
    #[cfg(windows)]
    #[test]
    fn dosya_kimligi_yeniden_adlandirilinca_korunur() {
        let yol = gecici_yol("kimlik.log");
        fs::write(&yol, b"eski\n").unwrap();
        let eski = File::open(&yol).unwrap();
        let kimlik = dosya_kimligi(&eski).expect("NTFS dosya numarası verir");
        assert_eq!(dosya_kimligi(&File::open(&yol).unwrap()), Some(kimlik));
        let yedek = gecici_yol("kimlik.log.1");
        fs::rename(&yol, &yedek).unwrap();
        fs::write(&yol, b"yeni\n").unwrap();
        assert_eq!(dosya_kimligi(&File::open(&yedek).unwrap()), Some(kimlik));
        assert_ne!(dosya_kimligi(&File::open(&yol).unwrap()), Some(kimlik));
        drop(eski);
        fs::remove_file(&yol).ok();
        fs::remove_file(&yedek).ok();
    }

    #[test]
    fn akis_parcalar_halinde_gelir_bitince_kanal_kapanir() {
        let alan = akis_baslat(io::Cursor::new(b"abc\ndef".to_vec()));
        let mut toplanan = Vec::new();
        for parca in alan.iter() {
            toplanan.extend_from_slice(&parca.unwrap());
        }
        assert_eq!(toplanan, b"abc\ndef");
    }

    /// Testlerde çizimin yazıldığı yer.
    #[derive(Clone, Default)]
    struct Yazilan(Arc<Mutex<Vec<u8>>>);

    impl Write for Yazilan {
        fn write(&mut self, tampon: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(tampon);
            Ok(tampon.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Yazilan {
        fn metin(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    fn secenekler(argumanlar: &[&str]) -> Secenekler {
        match komut_satiri::ayristir(argumanlar.iter().map(OsString::from)) {
            Ok(Komut::Ozet(secenekler)) => *secenekler,
            diger => panic!("özet bekleniyordu: {diger:?}"),
        }
    }

    fn izleyici<'a>(secenekler: &'a Secenekler, yazilan: &Yazilan) -> Izleyici<'a> {
        Izleyici::new(
            secenekler,
            secenekler.izleme.expect("--izle"),
            "deneme.log",
            "deneme.log",
            None,
            Some(Cizici::new(Box::new(yazilan.clone()), false)),
        )
    }

    const KAYIT: &str = "[2026-10-24 10:00:00] production.ERROR: Ödeme alınamadı\n";
    const DEVAM: &str = "#0 /var/www/magaza/app/Odeme.php(12): odeme()\n";

    #[test]
    fn son_kayit_baslik_gelince_ya_da_sessizlikte_tamamlanir() {
        let secenekler = secenekler(&["--izle", "--aralik", "100ms", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        izleyici.isle(KAYIT.as_bytes());
        // Kayıt henüz depoda değil: devam satırları gelebilir
        assert_eq!(izleyici.kayit_sayisi(), 0);
        // Sessizlik son baytın gelişinden sayılır: eski bir an, veri gelince unutulur
        izleyici.son_veri = Instant::now() - Duration::from_millis(150);
        izleyici.isle(DEVAM.as_bytes());
        izleyici.sessizligi_denetle();
        assert_eq!(izleyici.kayit_sayisi(), 0, "sessizlik süresi dolmadı");
        // Yeni bir başlık öncekini tamamlar
        izleyici.isle(KAYIT.as_bytes());
        assert_eq!(izleyici.kayit_sayisi(), 1);
        // Bir aralık boyunca sessizlik: ikinci kayıt da tamamlanır
        izleyici.son_veri = Instant::now() - Duration::from_millis(150);
        izleyici.sessizligi_denetle();
        assert_eq!(izleyici.kayit_sayisi(), 2);
        // Satır sonu gelmemiş bir başlık: sessizlik dolmadan beklenir
        izleyici.isle(b"[2026-10-24 10:00:02] production.ERROR: yarim");
        izleyici.sessizligi_denetle();
        assert_eq!(izleyici.kayit_sayisi(), 2);
        // Başlığın satırı bitti, kaydı toplanıyor; arkasındaki başlığın satırı bitmedi
        izleyici.isle(b" kayit\n[2026-10-24 10:00:03] production.ERROR: son");
        assert_eq!(izleyici.kayit_sayisi(), 2);
        // Sessizlikte satır sonu gelmemiş satır da son satır sayılır: rapor, gelen baytların
        // bir kerede özetlenmesiyle aynı olur
        izleyici.son_veri = Instant::now() - Duration::from_millis(150);
        izleyici.sessizligi_denetle();
        assert_eq!(izleyici.kayit_sayisi(), 4);
        assert!(!izleyici.tampon.bekleyen_var());
        // Toplanan kayıt yokken de satır sonu gelmemiş satır sessizlikte okunur
        izleyici.isle(b"[2026-10-24 10:00:04] production.ERROR: tek");
        assert_eq!(izleyici.kayit_sayisi(), 4);
        izleyici.son_veri = Instant::now() - Duration::from_millis(150);
        izleyici.sessizligi_denetle();
        assert_eq!(izleyici.kayit_sayisi(), 5);
    }

    /// Yalnızca saat yazan bir logun yeni satırları şimdiki gündendir; ilk kaydı tarihli bir logda
    /// saatli bir satır kayıt değildir. Dosya döndürülünce yeniden bakılır.
    #[test]
    fn yalnizca_saat_yazan_log_canli_izlenir() {
        let secenekler = secenekler(&["--izle", "--aralik", "100ms", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        izleyici.isle(b"acilis\n10:00:01.123 [main] ERROR a.B - koptu 1\n\tat a.B.c(B.java:7)\n");
        izleyici.isle(b"2026-01-01 10:00:01 ERROR a.B - koptu 2\n10:00:02 ERROR a.B - koptu 3\n");
        izleyici.bitir();
        assert_eq!(izleyici.kayit_sayisi(), 3);
        let Ok(ozet) = izleyici.ozetle() else {
            panic!("özetlenemedi")
        };
        let son = ozet.zaman_araligi.unwrap().1;
        let fark = son.epoch_seconds() - crate::simdi().epoch_seconds();
        assert!(fark.abs() <= 86_400 / 2 + 60, "{son}");

        izleyici.donduruldu();
        izleyici.isle(b"2026-01-01 10:00:01 ERROR a.B - koptu 4\n10:00:02 ERROR a.B - koptu 5\n");
        izleyici.isle(b"10:00:03 ERROR a.B - koptu 6\n");
        izleyici.bitir();
        assert_eq!(izleyici.kayit_sayisi(), 4);
    }

    #[test]
    fn ortasindan_bolunen_json_satiri_sessizlikte_beklenir() {
        let secenekler = secenekler(&["--izle", "--aralik", "100ms", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        let satir = r#"{"message":"Ödeme","context":{},"level_name":"ERROR","datetime":"2026-10-24T10:00:00+00:00"}"#;
        let sus = |izleyici: &mut Izleyici<'_>, ms| {
            izleyici.son_veri = Instant::now() - Duration::from_millis(ms);
            izleyici.sessizligi_denetle();
        };
        // "Ö"nün ortasından bölünür
        izleyici.isle(format!("{satir}\n").as_bytes());
        izleyici.isle(&satir.as_bytes()[..13]);
        sus(&mut izleyici, 150);
        assert_eq!(izleyici.kayit_sayisi(), 1, "tamamlanan kayıt beklemez");
        assert!(izleyici.tampon.bekleyen_var());
        izleyici.isle(&satir.as_bytes()[13..]);
        izleyici.isle(b"\n");
        sus(&mut izleyici, 150);
        assert_eq!(izleyici.kayit_sayisi(), 2);
        let sayilar = izleyici.toplayici.sayilar();
        assert_eq!((sayilar.kayit, sayilar.devam), (2, 0));
        // Devamı hiç gelmezse yarım kayıt da rapora girer
        izleyici.isle(&satir.as_bytes()[..30]);
        sus(&mut izleyici, 5_000);
        assert_eq!(izleyici.kayit_sayisi(), 3);
        // Satır sonu eksik ama tam bir satır beklemez
        izleyici.isle(b"\n");
        izleyici.isle(satir.as_bytes());
        sus(&mut izleyici, 150);
        assert_eq!(izleyici.kayit_sayisi(), 4);
    }

    /// Laravel'in yazmadığı bir logda satır nerede bölünürse bölünsün tek kayıttır: baştaki yarısı
    /// da bir kayıt gibi okunabilir (`... 500 1`).
    #[test]
    fn genel_logun_satiri_her_baytindan_bolunebilir() {
        let secenekler = secenekler(&["--izle", "--aralik", "100ms", "deneme.log"]);
        let yazilan = Yazilan::default();
        for satir in [
            r#"203.0.113.7 - - [24/Oct/2026:10:00:05 +0300] "GET /ş HTTP/1.1" 500 12 "-" "-""#,
            r#"{"time":"2026-10-24T10:00:05Z","level":"error","msg":"ş"}"#,
            "Oct 24 10:00:05 web1 sshd[8]: ş",
            "2026-10-24 10:00:05,123 - a.b - ERROR - ş",
            "[2026-10-24 10:00:05] [ERROR] ş",
            "[24-Oct-2026 10:00:05 UTC] PHP Warning:  ş",
            "{\n  \"time\": \"2026-10-24T10:00:05Z\",\n  \"msg\": \"ş\"\n}",
            "2026-10-24 10:00:05 10.0.0.1 GET /ş - 443 - 203.0.113.7 curl - 500 0 0 1",
            "123:M 24 Oct 2026 10:00:05.123 # ş",
            "E1024 10:00:05.123456 1 a.go:5] ş",
            r#"{"log":"[2026-10-24 10:00:05] a.ERROR: ş\n","stream":"stderr","time":"2026-10-24T10:00:05Z"}"#,
            "2026-10-24T10:00:05.123456789Z stderr F ERROR:root:ş",
            "app-1  | [2026-10-24 10:00:05] a.ERROR: ş",
        ] {
            let satir_sayisi = satir.lines().count();
            for yer in 1..satir.len() {
                let mut izleyici = izleyici(&secenekler, &yazilan);
                izleyici.isle(format!("{satir}\n").as_bytes());
                izleyici.isle(&satir.as_bytes()[..yer]);
                izleyici.son_veri = Instant::now() - Duration::from_millis(150);
                izleyici.sessizligi_denetle();
                izleyici.isle(&satir.as_bytes()[yer..]);
                izleyici.isle(b"\n");
                izleyici.bitir();
                let sayilar = izleyici.toplayici.sayilar();
                assert_eq!(
                    (sayilar.satir, sayilar.kayit, sayilar.devam),
                    (2 * satir_sayisi, 2, 2 * (satir_sayisi - 1)),
                    "{yer}: {satir}"
                );
            }
        }
    }

    /// Satır hangi baytından bölünürse bölünsün, arada sessizlik de olsa, sonuç satırın bir
    /// kerede okunmasıyla aynıdır.
    #[test]
    fn json_satiri_her_baytindan_bolunebilir() {
        let secenekler = secenekler(&["--izle", "--aralik", "100ms", "deneme.log"]);
        let yazilan = Yazilan::default();
        let tam = r#"{"message":"Ö\u001b[1m","context":{"a":[null,true,-1.5e3,{}],"b":false},"level":400,"level_name":"ERROR","channel":"l","datetime":"2026-10-24T10:00:00+00:00"}"#;
        for (once, onu) in [
            ("", ""),
            (tam, ""),
            (tam, tam),
            (tam, r#"{"message":"bir"#),
            (tam, r#"{"message":"bir","context":{},"le"#),
            (tam, r#"{"message":"bir","#),
            (tam, r#"{"message":"bir: "#),
            (tam, r#"{"message":"bir","context":"#),
            (tam, "PHP Warning: foo"),
            (tam, "PHP Warning: "),
            ("", "foo "),
            ("", r#"{"message":"bir","context":"#),
            ("[2026-10-24 10:00:00] l.INFO: metin", r#"{"message":"bir"#),
        ] {
            let bas = format!("{once}\n{onu}");
            let butun = format!("{bas}{tam}\n");
            let (beklenen, sayilar) = crate::kayit::deneme::topla(&butun);
            for bolme in bas.len() + 1..butun.len() - 1 {
                let mut izleyici = izleyici(&secenekler, &yazilan);
                izleyici.isle(&butun.as_bytes()[..bolme]);
                izleyici.son_veri = Instant::now() - Duration::from_millis(150);
                izleyici.sessizligi_denetle();
                izleyici.isle(&butun.as_bytes()[bolme..]);
                izleyici.bitir();
                let yer = String::from_utf8_lossy(&butun.as_bytes()[bas.len()..bolme]);
                // Sessizlikte tamamlanan kaydın ardından gelen metin devam değil yetimdir
                let say = |s: SatirSayilari| (s.satir, s.kayit, s.devam + s.yetim);
                let bulunan = izleyici.toplayici.sayilar();
                assert_eq!(say(bulunan), say(sayilar), "{onu} | {yer}");
                assert_eq!(izleyici.kayit_sayisi(), beklenen.len());
            }
        }
    }

    /// Bir metin kaydının devamı olan yarım gövde, beklerken kaydından ayrılmaz.
    #[test]
    fn bekletilen_govde_metin_kaydinin_devamidir() {
        let secenekler = secenekler(&["--izle", "--aralik", "100ms", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        izleyici.isle(b"[2026-10-24 10:00:00] l.ERROR: HTTP 422:\n{\"message\":\"Gecersiz\",\"er");
        for (ms, kayit, devam) in [(150, 0, 0), (2_000, 1, 1)] {
            izleyici.son_veri = Instant::now() - Duration::from_millis(ms);
            izleyici.sessizligi_denetle();
            let sayilar = izleyici.toplayici.sayilar();
            assert_eq!((sayilar.devam, sayilar.yetim), (devam, 0), "{ms} ms");
            assert_eq!(izleyici.kayit_sayisi(), kayit, "{ms} ms");
        }
    }

    #[test]
    fn cizim_durum_satiriyla_baslar_ve_degismedikce_cizilmez() {
        let secenekler = secenekler(&["--izle", "--aralik", "500ms", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        assert!(izleyici.degisti(), "hiç çizilmedi");
        izleyici.ciz().ok().unwrap();
        let ilk = yazilan.metin();
        assert!(
            ilk.starts_with("İzleniyor: deneme.log · her 500 ms · 0 kayıt · henüz kayıt yok\n"),
            "{ilk}"
        );
        assert!(ilk.contains("deneme.log: 0 satır\n"), "{ilk}");
        assert!(!ilk.contains(AYIRICI));
        assert!(!izleyici.degisti());
        izleyici.isle(KAYIT.as_bytes());
        assert!(izleyici.degisti(), "satır sayısı değişti");
        izleyici.bitir();
        izleyici.ciz().ok().unwrap();
        let ikinci = &yazilan.metin()[ilk.len()..];
        assert!(ikinci.starts_with(&format!("{AYIRICI}\n")), "{ikinci}");
        assert!(
            ikinci.contains("· 1 kayıt · son kayıt 2026-10-24 10:00:00\n"),
            "{ikinci}"
        );
        assert!(ikinci.contains("Ödeme alınamadı"), "{ikinci}");
        // Bekleyen kaydın tamamlanması satır sayısını değil depodaki kayıt sayısını değiştirir;
        // o da yeniden çizilmeyi gerektirir
        izleyici.isle(KAYIT.as_bytes());
        izleyici.ciz().ok().unwrap();
        assert!(!izleyici.degisti());
        izleyici.bitir();
        assert!(izleyici.degisti(), "depoya giren kayıt çizimi değiştirir");
    }

    #[test]
    fn ingilizce_durum_satiri() {
        let _dil = lang::scoped(Lang::En);
        let secenekler = secenekler(&["--watch", "--interval", "1500ms", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        izleyici.ciz().ok().unwrap();
        assert!(
            yazilan.metin().starts_with(
                "Watching: deneme.log · every 1 s 500 ms · 0 records · no records yet\n"
            ),
            "{}",
            yazilan.metin()
        );
        izleyici.isle(KAYIT.as_bytes());
        izleyici.donduruldu();
        izleyici.ciz().ok().unwrap();
        let metin = yazilan.metin();
        let son = metin.rsplit_once(AYIRICI).unwrap().1;
        assert!(
            son.starts_with(
                "\nWatching: deneme.log · every 1 s 500 ms · 1 record · last record 2026-10-24 10:00:00 · rotated\n"
            ),
            "{son}"
        );
        assert_eq!(aralik_yaz(Duration::from_millis(500)), "500 ms");
        assert_eq!(aralik_yaz(Duration::from_secs(90)), "1 min 30 s");
    }

    #[test]
    fn seviye_filtresi_okunurken_uygulanir() {
        let secenekler = secenekler(&["--izle", "--seviye", "error", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        izleyici.isle(
            "[2026-10-24 10:00:00] production.INFO: Kullanıcı 7 giriş yaptı\n\
             [2026-10-24 10:00:01] production.ERROR: Ödeme alınamadı\n"
                .as_bytes(),
        );
        izleyici.bitir();
        assert_eq!(izleyici.kayit_sayisi(), 1);
        izleyici.ciz().ok().unwrap();
        let metin = yazilan.metin();
        assert!(metin.contains("ERROR ve üstü: 1 kayıt"), "{metin}");
        assert!(!metin.contains("giriş yaptı"), "{metin}");
    }

    #[test]
    fn terminalde_ekran_temizlenir() {
        let yazilan = Yazilan::default();
        let secenekler = secenekler(&["--izle", "deneme.log"]);
        let mut cizici = Cizici::new(Box::new(yazilan.clone()), true);
        let mut depo = crate::depo::metinden("");
        let ozet = Ozet::hesapla(
            "deneme.log".to_owned(),
            &mut depo,
            &secenekler.rapor,
            &mut OkunamazKaynak,
        )
        .unwrap();
        let uyarilar = ["Uyarı: bir şey".to_owned()];
        cizici.ciz("durum", &[], &ozet).unwrap();
        cizici.ciz("durum", &uyarilar, &ozet).unwrap();
        let metin = yazilan.metin();
        // Ekran ve kaydırma geçmişi temizlenir; durum satırı en altta, uyarılar onun üstünde
        let temizle = "\x1b[H\x1b[2J\x1b[3J";
        assert!(metin.starts_with(temizle), "{metin:?}");
        assert_eq!(metin.matches(temizle).count(), 2);
        let (ilk, ikinci) = metin[temizle.len()..].split_once(temizle).unwrap();
        assert!(ilk.starts_with("deneme.log: 0 satır\n"), "{ilk:?}");
        assert!(ilk.ends_with("\n\ndurum\n"), "{ilk:?}");
        assert!(
            ikinci.ends_with("\n\nUyarı: bir şey\ndurum\n"),
            "{ikinci:?}"
        );
        assert!(!metin.contains(AYIRICI));
    }

    #[test]
    fn dondurmede_eski_dosyanin_bekleyenleri_tamamlanir() {
        let secenekler = secenekler(&["--izle", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        izleyici.isle(KAYIT.as_bytes());
        izleyici.isle(b"[2026-10-24 10:00:01] production.ERROR: yarim");
        izleyici.donduruldu();
        // Eski dosya bitti: satır sonu olmayan son satırı da bir kayıt
        assert_eq!(izleyici.kayit_sayisi(), 2);
        assert_eq!(izleyici.ilk_okunabilir, 2);
        assert!(izleyici.donduruldu);
        assert!(!izleyici.tampon.bekleyen_var());
        // Yeni dosyanın ilk satırı sıfırıncı konumdan sayılır ve dizine yazılır
        izleyici.isle(KAYIT.as_bytes());
        izleyici.bitir();
        assert_eq!(izleyici.kayit_sayisi(), 3);
        assert_eq!(izleyici.tampon.konum(), KAYIT.len() as u64);
        assert_eq!(izleyici.depo.dizin().kayitlar(), [(0, 0), (2, 0)]);
        izleyici.ciz().ok().unwrap();
        assert!(yazilan.metin().contains("· döndürüldü\n"));
    }

    /// Bir dosyayı izleyen izleyici; örnekler dosyanın kendisinden okunur.
    fn dosya_izleyicisi<'a>(
        secenekler: &'a Secenekler,
        yol: &'a Path,
        yazilan: &Yazilan,
    ) -> Izleyici<'a> {
        Izleyici::new(
            secenekler,
            secenekler.izleme.expect("--izle"),
            "deneme.log",
            "deneme.log",
            Some(yol),
            Some(Cizici::new(Box::new(yazilan.clone()), false)),
        )
    }

    #[test]
    fn durgun_dosyanin_son_kaydi_ilk_cizimde_gorunur() {
        let secenekler = secenekler(&["--izle", "deneme.log"]);
        // Az önce yazılmış dosya: son kayıt bir aralık bekletilir
        let yol = gecici_yol("taze.log");
        fs::write(&yol, KAYIT).unwrap();
        let yazilan = Yazilan::default();
        let mut izleyici = dosya_izleyicisi(&secenekler, &yol, &yazilan);
        let mut kaynak = DosyaKaynagi::ac(&yol).unwrap();
        izleyici.dosya_adimi(&mut kaynak, true).ok().unwrap();
        assert_eq!(izleyici.kayit_sayisi(), 0);
        assert!(
            yazilan.metin().contains(" · 0 kayıt · "),
            "{}",
            yazilan.metin()
        );
        fs::remove_file(&yol).ok();
        // Bir saattir değişmeyen dosya: son kaydı tamamdır
        let yol = gecici_yol("durgun.log");
        fs::write(&yol, KAYIT).unwrap();
        File::options()
            .write(true)
            .open(&yol)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(3_600))
            .unwrap();
        let yazilan = Yazilan::default();
        let mut izleyici = dosya_izleyicisi(&secenekler, &yol, &yazilan);
        let mut kaynak = DosyaKaynagi::ac(&yol).unwrap();
        izleyici.dosya_adimi(&mut kaynak, true).ok().unwrap();
        assert_eq!(izleyici.kayit_sayisi(), 1);
        let metin = yazilan.metin();
        assert!(
            metin.contains(" · 1 kayıt · son kayıt 2026-10-24 10:00:00\n"),
            "{metin}"
        );
        assert!(metin.contains("Ödeme alınamadı"), "{metin}");
        fs::remove_file(&yol).ok();
    }

    /// Arayüzün aldığı görüntüler: yalnızca bir şey değişince gelir, yarım kalan bir kaydı
    /// içermez, döndürmeyi söyler; rapor metin izlemesindekiyle aynıdır.
    #[test]
    fn goruntu_yalnizca_degisince_verilir() {
        let secenekler = secenekler(&["--izle", "--arayuz", "deneme.log"]);
        let yol = gecici_yol("goruntu.log");
        let ekle = |metin: &str| {
            let mut dosya = fs::OpenOptions::new().append(true).open(&yol).unwrap();
            dosya.write_all(metin.as_bytes()).unwrap();
        };
        fs::write(&yol, "").unwrap();
        let mut izleyici = Izleyici::new(
            &secenekler,
            secenekler.izleme.expect("--izle"),
            "deneme.log",
            "deneme.log",
            Some(&yol),
            None,
        );
        let mut kaynak = DosyaKaynagi::ac(&yol).unwrap();
        let mut adim = |izleyici: &mut Izleyici, ilk: bool| {
            let goruntu = izleyici.goruntu_adimi(&mut kaynak, ilk, &|| true);
            goruntu.ok().unwrap()
        };
        // İlki boş bir dosyada da verilir
        assert_eq!(adim(&mut izleyici, true).unwrap().ozet.kayit_sayisi, 0);
        assert!(adim(&mut izleyici, false).is_none());
        // İkinci kaydın yığın izi yarım: kayıt sessizliğe kadar raporda yok
        ekle(&format!("{KAYIT}{KAYIT}{}", &DEVAM[..20]));
        let goruntu = adim(&mut izleyici, false).unwrap();
        assert_eq!(goruntu.ozet.analiz.satirlar[0].adet, 1);
        assert!(adim(&mut izleyici, false).is_none());
        ekle(&DEVAM[20..]);
        adim(&mut izleyici, false);
        izleyici.son_veri = Instant::now() - Duration::from_secs(3);
        let goruntu = adim(&mut izleyici, false).unwrap();
        assert_eq!(goruntu.ozet.analiz.satirlar[0].adet, 2);
        assert!(!goruntu.donduruldu);
        assert!(goruntu.uyarilar.is_empty());
        let butun = Ozet::metinden(
            "deneme.log",
            &format!("{KAYIT}{KAYIT}{DEVAM}"),
            &secenekler.rapor,
        );
        let metni = |ozet: &Ozet| {
            let mut metin = Vec::new();
            rapor::metin_yaz(&mut metin, ozet).unwrap();
            String::from_utf8(metin).unwrap()
        };
        assert_eq!(metni(&goruntu.ozet), metni(&butun.unwrap()));
        // Kısalan dosya: eski kayıtlar kalır, uyarı görüntüyle gelir
        fs::write(&yol, b"\xff\n").unwrap();
        let goruntu = adim(&mut izleyici, false).unwrap();
        assert!(goruntu.donduruldu);
        assert_eq!(goruntu.ozet.analiz.satirlar[0].adet, 2);
        assert_eq!(goruntu.uyarilar.len(), 1);
        assert_eq!(izleyici.uyarilar(), goruntu.uyarilar);
        fs::remove_file(&yol).ok();
    }

    /// Arayüz kapanınca uzun bir okuma parçalar arasında bırakılır.
    #[test]
    fn goruntu_okumasi_birakilabilir() {
        let secenekler = secenekler(&["--izle", "--arayuz", "deneme.log"]);
        let yol = gecici_yol("birakilan.log");
        fs::write(&yol, KAYIT.repeat(5 * TAMPON / KAYIT.len())).unwrap();
        let mut izleyici = Izleyici::new(
            &secenekler,
            secenekler.izleme.expect("--izle"),
            "deneme.log",
            "deneme.log",
            Some(&yol),
            None,
        );
        let mut kaynak = DosyaKaynagi::ac(&yol).unwrap();
        let sorulan = std::cell::Cell::new(0);
        let surer = || {
            sorulan.set(sorulan.get() + 1);
            sorulan.get() <= 2
        };
        let goruntu = izleyici.goruntu_adimi(&mut kaynak, false, &surer);
        assert!(goruntu.ok().unwrap().is_none());
        assert_eq!(kaynak.konum(), 2 * TAMPON as u64);
        fs::remove_file(&yol).ok();
    }

    #[cfg(unix)]
    #[test]
    fn dondurmeden_once_eski_dosyaya_yazilanlar_kaybolmaz() {
        let secenekler = secenekler(&["--izle", "deneme.log"]);
        let yol = gecici_yol("dondurulen.log");
        fs::write(&yol, KAYIT).unwrap();
        let yazilan = Yazilan::default();
        let mut izleyici = dosya_izleyicisi(&secenekler, &yol, &yazilan);
        let mut kaynak = DosyaKaynagi::ac(&yol).unwrap();
        izleyici.dosya_adimi(&mut kaynak, true).ok().unwrap();
        // Son okumadan sonra eski dosyaya bir kayıt daha yazılır, sonra dosya döndürülür
        fs::OpenOptions::new()
            .append(true)
            .open(&yol)
            .unwrap()
            .write_all(b"[2026-10-24 10:00:01] production.ERROR: Son eski hata\n")
            .unwrap();
        let yedek = gecici_yol("dondurulen.log.1");
        fs::rename(&yol, &yedek).unwrap();
        fs::write(&yol, "[2026-10-24 10:00:02] production.ERROR: Yeni hata\n").unwrap();
        izleyici.dosya_adimi(&mut kaynak, false).ok().unwrap();
        // Eski dosyanın iki kaydı alındı; yeni dosyanınki bekliyor
        assert_eq!(izleyici.kayit_sayisi(), 2);
        assert!(izleyici.donduruldu);
        izleyici.son_veri = Instant::now() - Duration::from_secs(3);
        izleyici.sessizligi_denetle();
        assert_eq!(izleyici.kayit_sayisi(), 3);
        assert_eq!(izleyici.depo.dizin().kayitlar(), [(0, 0), (2, 0)]);
        izleyici.ciz().ok().unwrap();
        let son = yazilan.metin();
        let son = son.rsplit_once(AYIRICI).map_or(&son[..], |(_, son)| son);
        assert!(
            son.contains(" · 3 kayıt · son kayıt 2026-10-24 10:00:02 · döndürüldü\n"),
            "{son}"
        );
        assert!(
            son.contains("Son eski hata") && son.contains("Yeni hata"),
            "{son}"
        );
        fs::remove_file(&yol).ok();
        fs::remove_file(&yedek).ok();
    }

    /// Bir kapsayıcının izlenen logu: parçalar her yerden bölünür, örnekler dosyadan yeniden okunur,
    /// döndürülen dosyanın yerine gelen sarılı olmayabilir.
    #[test]
    fn kapsayici_logu_canli_izlenir() {
        let secenekler = secenekler(&["--izle", "-a", "1", "deneme.log"]);
        let yol = gecici_yol("kapsayici.log");
        let satir = |no: usize| {
            let zaman = format!("2026-10-24T10:{:02}:{:02}.123456789Z", no / 60, no % 60);
            let seviye = if no > 1_100 { "ERROR" } else { "INFO" };
            format!(
                "{{\"log\":\"{seviye}:magaza:sipariş {no} \\\"x\\\"\\n\",\"stream\":\"stderr\",\"time\":\"{zaman}\"}}\n"
            )
        };
        let log: String = (0..1_200).map(satir).collect();
        let (bas, son) = log.as_bytes().split_at(log.len() / 2 + 7);
        fs::write(&yol, bas).unwrap();
        let yazilan = Yazilan::default();
        let mut izleyici = dosya_izleyicisi(&secenekler, &yol, &yazilan);
        let mut kaynak = DosyaKaynagi::ac(&yol).unwrap();
        izleyici.dosya_adimi(&mut kaynak, true).ok().unwrap();
        fs::OpenOptions::new()
            .append(true)
            .open(&yol)
            .unwrap()
            .write_all(son)
            .unwrap();
        izleyici.dosya_adimi(&mut kaynak, false).ok().unwrap();
        izleyici.bitir();
        assert_eq!(izleyici.kayit_sayisi(), 1_200);
        izleyici.ciz().ok().unwrap();
        let cizilen = yazilan.metin();
        assert!(cizilen.contains("magaza: sipariş 1101 \"x\""), "{cizilen}");
        let yedek = gecici_yol("kapsayici.log.1");
        fs::rename(&yol, &yedek).unwrap();
        fs::write(&yol, "[2026-10-24 10:30:02] production.ERROR: Yeni hata\n").unwrap();
        izleyici.dosya_adimi(&mut kaynak, false).ok().unwrap();
        izleyici.bitir();
        assert_eq!(izleyici.kayit_sayisi(), 1_201);
        fs::remove_file(&yol).ok();
        fs::remove_file(&yedek).ok();
    }

    #[test]
    fn selden_ayrilan_hatalar_izlenirken_de_bir_kerede_okunandaki_gibidir() {
        // Hata selin içinde önce bir, sonraki parçada bir kez daha görülür; sel bitmeden pencere
        // de ilkini geride bırakır
        let mut satirlar = ilgisiz_sel(6_000, "ERROR");
        let hata = |saat: &str| {
            format!("[2026-10-24 {saat}] local.ERROR: diskdolu yazma durdu sunucu kapandi hemen\n")
        };
        satirlar.insert(2_500, hata("10:41:40"));
        satirlar.insert(3_500, hata("10:58:20"));
        let satiri = |ozet: &Ozet| {
            (ozet.analiz.satirlar.iter())
                .find(|satir| satir.kalip.starts_with("diskdolu"))
                .map(|satir| satir.adet)
        };
        let hepsi = |ozet: &Ozet| -> Vec<(String, usize, bool)> {
            (ozet.analiz.satirlar.iter())
                .map(|satir| (satir.kalip.clone(), satir.adet, satir.karisik))
                .collect()
        };

        let butun = secenekler(&["--izle", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici_ = izleyici(&butun, &yazilan);
        let mut adetler = Vec::new();
        for (sira, parca) in satirlar.chunks(1_500).enumerate() {
            izleyici_.isle(parca.concat().as_bytes());
            izleyici_.bitir();
            let ozet = izleyici_.ozetle().ok().unwrap();
            adetler.push(satiri(&ozet));
            // Her çizim, o ana kadar okunanın bir kerede okunmasıyla aynıdır
            let okunan = satirlar[..satirlar.len().min((sira + 1) * 1_500)].concat();
            let beklenen = Ozet::metinden("deneme.log", &okunan, &butun.rapor).unwrap();
            assert_eq!(hepsi(&ozet), hepsi(&beklenen), "{sira}. çizim");
        }
        assert_eq!(adetler, [None, None, Some(2), Some(2), Some(2)]);

        // Pencerede yalnızca ikincisi kalır: orada bir kez görülen bir mesajdır
        let pencere = secenekler(&["--izle", "--son", "45dk", "deneme.log"]);
        let mut izleyici_ = izleyici(&pencere, &yazilan);
        izleyici_.isle(satirlar.concat().as_bytes());
        izleyici_.bitir();
        let ozet = izleyici_.ozetle().ok().unwrap();
        assert_eq!(satiri(&ozet), None);
        assert_eq!(ozet.analiz.karisiklar().map(|k| k.satir), Some(1));
    }

    #[test]
    fn kendi_satiri_olmayan_hatalar_her_cizimde_sayilir() {
        let satirlar = crate::ani_artis::ilgisiz_sel(3_000, "ERROR");
        let son = crate::datetime::DateTime::from_record("2026-10-24 10:49:59");
        let yazilan = Yazilan::default();

        let butun = secenekler(&["--izle", "deneme.log"]);
        let mut izleyici_ = izleyici(&butun, &yazilan);
        let mut adetler = Vec::new();
        for parca in satirlar.chunks(1_000) {
            izleyici_.isle(parca.concat().as_bytes());
            izleyici_.bitir();
            let ozet = izleyici_.ozetle().ok().unwrap();
            let uyari = ozet.analiz.gorunmeyenler;
            adetler.push(uyari.as_ref().map_or(0, |uyari| uyari.adet()));
            assert_eq!(adetler.len() < 2, uyari.is_none());
        }
        assert!(adetler[1] < adetler[2], "{adetler:?}");

        // Pencerenin dışında kalanlar uyarıdan da çıkar
        let pencere = secenekler(&["--izle", "--son", "20dk", "deneme.log"]);
        let mut izleyici_ = izleyici(&pencere, &yazilan);
        izleyici_.isle(satirlar.concat().as_bytes());
        izleyici_.bitir();
        let ozet = izleyici_.ozetle().ok().unwrap();
        let hata = ozet.analiz.gorunmeyenler.as_ref().unwrap().hata.unwrap();
        let satirdakiler = (ozet.analiz.satirlar.iter()).filter(|satir| !satir.karisik);
        let satirdakiler: usize = satirdakiler.map(|satir| satir.adet).sum();
        assert_eq!(hata.adet() + satirdakiler, 1_201);
        assert!(hata.ilk.epoch_seconds() >= son.epoch_seconds() - 1_200);
        assert_eq!(hata.son, son);
        let mut rapor = Vec::new();
        crate::rapor::metin_yaz(&mut rapor, &ozet).unwrap();
        let rapor = String::from_utf8(rapor).unwrap();
        assert!(
            rapor.contains("Seviye filtresi ERROR kayıtlarını ayırmaz"),
            "{rapor}"
        );
    }

    #[test]
    fn kayan_pencere_her_cizimde_en_yeni_kayda_gore() {
        let secenekler = secenekler(&["--izle", "--son", "1sa", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        izleyici.isle(
            "[2026-10-24 10:00:00] production.ERROR: eski hata\n\
             [2026-10-24 10:30:00] production.ERROR: orta hata\n"
                .as_bytes(),
        );
        izleyici.bitir();
        izleyici.ciz().ok().unwrap();
        let ilk = yazilan.metin();
        assert!(
            ilk.contains("2026-10-24 09:30:00 ve sonrası (son 1 sa): 2 kayıt"),
            "{ilk}"
        );
        assert!(ilk.contains("eski hata"), "{ilk}");
        izleyici.isle("[2026-10-24 11:15:00] production.ERROR: yeni hata\n".as_bytes());
        izleyici.bitir();
        izleyici.ciz().ok().unwrap();
        let ikinci = &yazilan.metin()[ilk.len()..];
        // 10:15'ten eski olan ilk kayıt pencerenin dışında; depo onu hâlâ tutar
        assert!(
            ikinci.contains("2026-10-24 10:15:00 ve sonrası (son 1 sa): 2 kayıt"),
            "{ikinci}"
        );
        assert!(!ikinci.contains("eski hata"), "{ikinci}");
        assert!(
            ikinci.contains("orta hata") && ikinci.contains("yeni hata"),
            "{ikinci}"
        );
        assert!(ikinci.contains("· 3 kayıt ·"), "{ikinci}");
    }

    #[test]
    fn pencere_seviyeye_uymayan_kayitlarla_da_kayar() {
        // Toplu okumadaki gibi: `--son` logun en yeni kaydına göredir, seviyeye uymasa da
        let secenekler = secenekler(&["--izle", "--seviye", "error", "--son", "1sa", "deneme.log"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        izleyici.isle(
            "[2026-10-24 10:00:00] local.ERROR: Odeme alinamadi\n\
             [2026-10-24 10:30:00] local.ERROR: Odeme alinamadi\n\
             [2026-10-24 12:00:00] local.INFO: Kullanici girdi\n\
             [2026-10-24 15:00:00] local.INFO: Kullanici girdi\n"
                .as_bytes(),
        );
        izleyici.bitir();
        izleyici.ciz().ok().unwrap();
        let metin = yazilan.metin();
        assert!(
            metin.contains("ERROR ve üstü, 2026-10-24 14:00:00 ve sonrası (son 1 sa): 0 kayıt"),
            "{metin}"
        );
        // Durum satırındaki son kayıt da logun son kaydı
        assert!(metin.contains("· son kayıt 2026-10-24 15:00:00"), "{metin}");
    }

    #[test]
    fn izlemede_bosalan_aralik_hata_degildir() {
        let secenekler = secenekler(&[
            "--izle",
            "--baslangic",
            "09:00",
            "--bitis",
            "2026-10-25",
            "deneme.log",
        ]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        // Kayıt yokken sona göre sınır çözülmez: 1970'e göre bir tarih de yazılmaz
        izleyici.ciz().ok().unwrap();
        let ilk = yazilan.metin();
        assert!(ilk.contains("2026-10-25 00:00:00 öncesi: 0 kayıt"), "{ilk}");
        assert!(!ilk.contains("1970") && !ilk.contains("1969"), "{ilk}");
        izleyici.isle("[2026-10-24 10:00:00] local.ERROR: dun\n".as_bytes());
        izleyici.bitir();
        izleyici.ciz().ok().unwrap();
        // Log 25 Ekim'e geçti: başlangıç (25 Ekim 09:00) bitişten sonra, pencere boş
        izleyici.isle("[2026-10-25 10:00:00] local.ERROR: bugun\n".as_bytes());
        izleyici.bitir();
        assert!(izleyici.ciz().is_ok());
        let son = &yazilan.metin()[ilk.len()..];
        assert!(
            son.contains("2026-10-25 09:00:00 ile 2026-10-25 00:00:00 arası: 0 kayıt"),
            "{son}"
        );
    }

    #[test]
    fn penceredeki_saat_dilimi_cumlesi_okunan_kayitlara_gore() {
        // Kayıtların hiçbirinde dilim yazılmamış: pencerede de "yazılı değil" denir, okunan
        // bütün kayıtların sayısı pencerenin kayıtlarınınkiyle karışmaz
        let secenekler = secenekler(&[
            "--izle",
            "--son",
            "1sa",
            "--saat-dilimi",
            "+03:00",
            "deneme.log",
        ]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        let log: String = (0..60)
            .map(|dakika| {
                format!(
                    "[2026-10-24 {:02}:{:02}:00] local.ERROR: Hata\n",
                    8 + dakika / 6,
                    dakika % 6 * 10
                )
            })
            .collect();
        izleyici.isle(log.as_bytes());
        izleyici.bitir();
        izleyici.ciz().ok().unwrap();
        let metin = yazilan.metin();
        assert!(
            metin.contains("kayıtlarda saat dilimi yazılı değil, zamanlar logdaki gibi"),
            "{metin}"
        );
    }

    #[test]
    fn izlemede_seviyesi_taninmayan_satirlar_uyarilir() {
        let secenekler = secenekler(&[
            "--izle",
            "--desen",
            r"(?P<zaman>\S+ \S+) \[(?P<seviye>\w+)\] (?P<mesaj>.*)",
            "deneme.log",
        ]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        izleyici.isle(b"2026-10-24 10:00:00 [ERROR] Bir\n2026-10-24 10:00:01 [XYZ] Iki\n");
        izleyici.bitir();
        izleyici.ciz().ok().unwrap();
        assert_eq!(izleyici.kayit_sayisi(), 1);
        assert_eq!(izleyici.uyarilar.len(), 1, "{:?}", izleyici.uyarilar);
        assert!(
            izleyici.uyarilar[0].starts_with(
                "Uyarı: deneme.log içinde --desen'e uyan 1 satırın seviyesi tanınmadı"
            ),
            "{:?}",
            izleyici.uyarilar
        );
        // Uyarı bir kez yazılır
        izleyici.isle(b"2026-10-24 10:00:02 [XYZ] Uc\n");
        izleyici.bitir();
        izleyici.ciz().ok().unwrap();
        assert_eq!(izleyici.uyarilar.len(), 1);
    }

    #[test]
    fn standart_girdinin_kopyasi_sinirda_birakilir() {
        // Standart girdi ve ani artışlar: örnekler için girdinin geçici bir kopyası tutulur
        let secenekler = secenekler(&["--izle", "--ani-artis", "1", "-"]);
        let yazilan = Yazilan::default();
        let mut izleyici = izleyici(&secenekler, &yazilan);
        assert!(matches!(izleyici.yeniden, Yeniden::Kopya(_)));
        let parca = KAYIT.len() as u64;
        izleyici.kopya_siniri = 2 * parca;
        izleyici.isle(KAYIT.as_bytes());
        izleyici.isle(KAYIT.as_bytes());
        // Sınıra kadar yazılır
        assert!(matches!(izleyici.yeniden, Yeniden::Kopya(_)));
        assert_eq!(izleyici.kopyalanan, 2 * parca);
        assert!(izleyici.uyarilar.is_empty());
        // Sınırı aşacak parça kopyayı bıraktırır; uyarı bir kez yazılır ve çizimde de görünür
        izleyici.isle(KAYIT.as_bytes());
        assert!(matches!(izleyici.yeniden, Yeniden::Yok));
        izleyici.isle(KAYIT.as_bytes());
        assert_eq!(izleyici.uyarilar.len(), 1);
        assert!(
            izleyici.uyarilar[0].starts_with("Uyarı: girdinin geçici kopyası 0 MB'ı aştı"),
            "{:?}",
            izleyici.uyarilar
        );
        // Kayıtlar okunmaya devam eder
        izleyici.bitir();
        assert_eq!(izleyici.kayit_sayisi(), 4);
    }

    #[test]
    fn ornekler_cizimler_arasinda_saklanir() {
        struct Sayan(usize);
        impl OrnekKaynagi for Sayan {
            fn mesajlar(
                &mut self,
                istekler: &[OrnekIstegi<'_>],
            ) -> io::Result<HashMap<usize, String>> {
                self.0 += istekler.len();
                Ok(istekler
                    .iter()
                    .map(|istek| (istek.sira, format!("kayıt {}", istek.sira)))
                    .collect())
            }
        }
        let istek = |sira| OrnekIstegi {
            sira,
            maskeli: "x",
            seviye: crate::kayit::Seviye::Error,
        };
        let mut ic = Sayan(0);
        let mut onceki = HashMap::new();
        for (cizim, siralar) in [[1, 2], [2, 3], [3, 4]].into_iter().enumerate() {
            let mut simdiki = HashMap::new();
            let mut kaynak = OnbellekliKaynak {
                ic: &mut ic,
                onceki: &onceki,
                simdiki: &mut simdiki,
            };
            let istekler: Vec<OrnekIstegi<'_>> = siralar.iter().map(|&sira| istek(sira)).collect();
            let bulunanlar = kaynak.mesajlar(&istekler).unwrap();
            assert_eq!(bulunanlar.len(), 2);
            assert_eq!(bulunanlar[&siralar[1]], format!("kayıt {}", siralar[1]));
            // İlk çizimde ikisi de okunur, sonrakilerde yalnızca yenisi
            assert_eq!(ic.0, 2 + cizim);
            // Bu çizimde istenmeyenler unutulur
            assert_eq!(simdiki.len(), 2);
            onceki = simdiki;
        }
    }

    #[test]
    fn pencere_kaynagi_siralari_cevirir() {
        struct Sayan(Vec<usize>);
        impl OrnekKaynagi for Sayan {
            fn mesajlar(
                &mut self,
                istekler: &[OrnekIstegi<'_>],
            ) -> io::Result<HashMap<usize, String>> {
                self.0 = istekler.iter().map(|istek| istek.sira).collect();
                Ok(istekler
                    .iter()
                    .map(|istek| (istek.sira, format!("kayıt {}", istek.sira)))
                    .collect())
            }
        }
        let mut ic = Sayan(Vec::new());
        let tam_sira = [5, 7, 9];
        let istek = |sira| OrnekIstegi {
            sira,
            maskeli: "m",
            seviye: crate::kayit::Seviye::Error,
        };
        let mut sinirli = SinirliKaynak {
            ic: &mut ic,
            ilk: 7,
        };
        let mut kaynak = CevrilmisKaynak {
            ic: &mut sinirli,
            tam_sira: &tam_sira,
        };
        let bulunan = kaynak.mesajlar(&[istek(0), istek(2)]).unwrap();
        // Pencerenin 0. kaydı deponun 5. kaydıdır: döndürmeden önce, istenmez
        assert_eq!(ic.0, vec![9]);
        assert_eq!(bulunan, HashMap::from([(2, "kayıt 9".to_owned())]));
    }
}
