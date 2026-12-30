//! Sıkıştırılmış loglar: döndürülen loglar çoğu zaman `.gz`, indirilenler `.zip`tir.
//!
//! Dosya okunurken açılır: açılmış hali diske yazılmaz (yeniden okunacak bir boru dışında: o düz de olsa
//! geçici bir dosyaya kopyalanır), bellekte yalnızca son `PENCERE + PARCA`
//! baytı durur. Türü adından değil ilk baytlarından anlaşılır.
//!
//! - **gzip** (RFC 1952): art arda eklenmiş üyeleriyle (`cat a.gz b.gz > c.gz`) birlikte.
//! - **zip**: içindeki her dosya ayrı bir logdur (`uyeler`).
//! - **xz**, **bzip2**, **zstd**, **lz4**: aynı adlı modüller.
//! - **tar**, sıkıştırılmış ya da düz: içindeki her dosya ayrı bir logdur (`tar` modülü).
//!
//! Açılan veri de sıkıştırılmışsa (zip'in içindeki `laravel.log.gz`) o da açılır, en fazla
//! `EN_COK_KAT` kez.
//!
//! gzip'in ve çoğu zip'in içi DEFLATE'tir (RFC 1951): bir bayt ya da "şu kadar geriden şu kadar bayt
//! kopyala" diyen, Huffman kodlarıyla yazılmış simgeler. Kodlar bir tablodan çözülür: sıradaki
//! `BIRINCIL` bit tabloda simgeyi verir, daha uzun kodlar ikinci bir tabloya gönderir.
//!
//! **Bozuk dosya.** Açılan verinin CRC-32'si ve boyu dosyada yazanla karşılaştırılır. Tutmuyorsa ya
//! da dosya yarımsa okuma hata verir: eksik bir log tam gibi raporlanmaz.
//!
//! **Geri sarma.** Örnekler için log bir yerinden yeniden okunabilir (`YenidenOkuyucu`). Sıkıştırılmış
//! bir dosyanın ortasına gidilemez: geriye gitmek baştan açmaktır, ileriye gitmek açıp atmak.

mod bzip2;
mod lz4;
mod ortak;
mod tar;
#[cfg(test)]
mod testler;
mod xz;
mod zstd;

use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::sync::Arc;

use crate::TAMPON;
use crate::datetime::DateTime;
use crate::lang::{self, Lang};
use crate::zarf;
use bzip2::Bzip2;
use lz4::Lz4;
use ortak::{Acik, EN_BUYUK_PENCERE};
use tar::{TarArsivi, TarMetni, TarUyesi, tar_mi};
use xz::Xz;
use zstd::Zstd;

/// Sıkıştırılmış bir dosyanın içi de sıkıştırılmış olabilir.
const EN_COK_KAT: usize = 3;
/// Bir kopyalama en fazla bu kadar geriye bakar (RFC 1951).
const PENCERE: usize = 32 * 1024;
/// Bir seferde açılan bayt.
const PARCA: usize = 128 * 1024;
/// En uzun kopyalama 258 bayttır; kopyalar 16'şar bayt yazılır, sonuncusu taşabilir.
const PAY: usize = 258 + 16;

const GZIP: [u8; 3] = [0x1f, 0x8b, 8];
const ZIP: [u8; 4] = *b"PK\x03\x04";

/// Sıkıştırılmış dosya neden okunamadı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AciciHatasi {
    Bozuk,
    Yarim,
    Sifreli,
    /// Zip'in bilinmeyen bir sıkıştırma yöntemi.
    Yontem(u16),
    /// Arşivin içinde bir değil, bu kadar dosya var ve hangisinin okunacağı söylenmedi.
    DosyaSayisi(usize),
    /// Loglarda kullanılmayan bir özellik: sözlük, süzgeç, delikli dosya.
    Desteklenmez,
    /// Açmak için saklanandan çok geçmiş gerekiyor.
    BuyukPencere,
    /// Zip'in dizini sonundadır: baştan sona okunan bir veriden (boru, başka bir arşiv) açılamaz.
    ZipAkisi,
    /// Arşivin içinde bir tar var.
    IcIceTar,
    /// Borudan gelen tar'ın içinde sıkıştırılmış bir dosya var.
    TarBorusu,
    /// Canlı izlenmek istendi.
    Izlenemez,
}

impl fmt::Display for AciciHatasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self, lang::current()) {
            (AciciHatasi::Bozuk, Lang::Tr) => f.write_str("sıkıştırılmış veri bozuk"),
            (AciciHatasi::Bozuk, Lang::En) => f.write_str("the compressed data is damaged"),
            (AciciHatasi::Yarim, Lang::Tr) => f.write_str("sıkıştırılmış dosya yarım, sonu yok"),
            (AciciHatasi::Yarim, Lang::En) => {
                f.write_str("the compressed file is cut off before its end")
            }
            (AciciHatasi::Sifreli, Lang::Tr) => f.write_str("zip dosyası parolalı"),
            (AciciHatasi::Sifreli, Lang::En) => f.write_str("the zip file has a password"),
            (AciciHatasi::Yontem(no), Lang::Tr) => {
                write!(f, "zip'in sıkıştırma yöntemi ({no}) desteklenmiyor")
            }
            (AciciHatasi::Yontem(no), Lang::En) => {
                write!(
                    f,
                    "the compression method of the zip ({no}) is not supported"
                )
            }
            (AciciHatasi::Izlenemez, Lang::Tr) => {
                f.write_str("sıkıştırılmış dosya canlı izlenemez, --izle olmadan okunur")
            }
            (AciciHatasi::Izlenemez, Lang::En) => {
                f.write_str("a compressed file cannot be watched live, it is read without --watch")
            }
            (AciciHatasi::DosyaSayisi(0), Lang::Tr) => f.write_str("arşivin içinde dosya yok"),
            (AciciHatasi::DosyaSayisi(0), Lang::En) => f.write_str("the archive has no file in it"),
            (AciciHatasi::DosyaSayisi(sayi), Lang::Tr) => write!(
                f,
                "arşivin içinde {sayi} dosya var; standart girdi yerine dosyanın adını verin"
            ),
            (AciciHatasi::DosyaSayisi(sayi), Lang::En) => write!(
                f,
                "the archive has {sayi} files in it; give the name of the file instead of standard input"
            ),
            (AciciHatasi::Desteklenmez, Lang::Tr) => {
                f.write_str("sıkıştırma desteklenmeyen bir özellik kullanıyor (sözlük, süzgeç, delikli dosya)")
            }
            (AciciHatasi::Desteklenmez, Lang::En) => {
                f.write_str("the compression uses an unsupported feature (dictionary, filter, sparse file)")
            }
            (AciciHatasi::BuyukPencere, Lang::Tr) => write!(
                f,
                "açmak için {} MB'tan çok bellek gerekiyor; açıp verin",
                EN_BUYUK_PENCERE >> 20
            ),
            (AciciHatasi::BuyukPencere, Lang::En) => write!(
                f,
                "decompressing it needs more than {} MB of memory; decompress it first",
                EN_BUYUK_PENCERE >> 20
            ),
            (AciciHatasi::ZipAkisi, Lang::Tr) => {
                f.write_str("zip borudan ya da başka bir arşivin içinden okunamaz; dosyayı verin")
            }
            (AciciHatasi::ZipAkisi, Lang::En) => f.write_str(
                "a zip cannot be read from a pipe or from inside another archive; give the file itself",
            ),
            (AciciHatasi::IcIceTar, Lang::Tr) => {
                f.write_str("arşivin içinde bir tar var; onu çıkarıp verin")
            }
            (AciciHatasi::IcIceTar, Lang::En) => {
                f.write_str("the archive has a tar in it; extract it and give that file")
            }
            (AciciHatasi::TarBorusu, Lang::Tr) => f.write_str(
                "borudan gelen tar'ın içinde sıkıştırılmış bir dosya var; tar dosyasının adını verin",
            ),
            (AciciHatasi::TarBorusu, Lang::En) => f.write_str(
                "the tar from the pipe has a compressed file in it; give the name of the tar file",
            ),
        }
    }
}

impl std::error::Error for AciciHatasi {}

impl From<AciciHatasi> for io::Error {
    fn from(hata: AciciHatasi) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, hata)
    }
}

/// Okunup yeniden okunabilen bir veri.
pub trait Okunan: BufRead + Seek + Send {}

impl<T: BufRead + Seek + Send> Okunan for T {}

/// Yeniden okunabilen bir log dosyası: düz ya da açılarak okunan (sıkıştırılmış, zarflı).
pub enum Akis {
    Duz(BufReader<File>),
    Sikisik(Box<dyn Okunan>, Option<DateTime>),
}

/// Verinin sıkıştırılma biçimi, ilk altı baytından.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tur {
    Gzip,
    Zip,
    Xz,
    Bzip2,
    Zstd,
    Lz4,
}

impl Tur {
    fn bul(bas: &[u8]) -> Option<Tur> {
        match bas {
            _ if bas.starts_with(&GZIP) => Some(Tur::Gzip),
            _ if bas.starts_with(&ZIP) => Some(Tur::Zip),
            _ if bas.starts_with(&xz::BASI) => Some(Tur::Xz),
            // Bir log satırı da "BZh" ile başlayabilir, ardından blok boyu ve bir blok gelir
            [b'B', b'Z', b'h', b'1'..=b'9', 0x31, 0x41, ..]
            | [b'B', b'Z', b'h', b'1'..=b'9', 0x17, 0x72, ..] => Some(Tur::Bzip2),
            _ if zstd::zstd_mi(bas) => Some(Tur::Zstd),
            _ if bas.starts_with(&lz4::BASI) => Some(Tur::Lz4),
            _ => None,
        }
    }
}

impl Akis {
    /// Dosyanın başında durur. Bir arşivin içinde tek dosya olmalıdır; birden çoksa `arsiv_uyeleri`.
    /// Açılan logun zarfları da soyulur (`zarf`). `desenli`: `--desen` verildi.
    pub fn ac(dosya: File, desenli: bool) -> io::Result<Akis> {
        Akis::zarfli_ac(dosya)?.soy(desenli)
    }

    fn soy(self, desenli: bool) -> io::Result<Akis> {
        Ok(match self {
            Akis::Duz(mut dosya) => match zarf::basina_bak(&mut dosya, desenli)? {
                Some(zarf) => Akis::Sikisik(zarf::soy(dosya, zarf, desenli)?, None),
                None => Akis::Duz(dosya),
            },
            Akis::Sikisik(mut acik, tarih) => match zarf::basina_bak(&mut *acik, desenli)? {
                Some(zarf) => Akis::Sikisik(zarf::soy(acik, zarf, desenli)?, tarih),
                None => Akis::Sikisik(acik, tarih),
            },
        })
    }

    fn zarfli_ac(mut dosya: File) -> io::Result<Akis> {
        let tur = turu(&mut dosya)?;
        if tur == (None, false) {
            return Ok(Akis::Duz(BufReader::with_capacity(TAMPON, dosya)));
        }
        if tur.0 == Some(Tur::Zip) {
            let uyeler = uyeler(&mut dosya)?;
            return match &uyeler[..] {
                [uye] => Akis::zip_uyesi(dosya, uye),
                _ => Err(AciciHatasi::DosyaSayisi(uyeler.len()).into()),
            };
        }
        let (acik, tar) = acik_hali(dosya)?;
        if !tar {
            return Ok(Akis::Sikisik(acik, None));
        }
        let (arsiv, uyeler) = TarArsivi::new(acik)?;
        match &uyeler[..] {
            [uye] => Akis::tar_uyesi(&arsiv, uye, || Err(io::ErrorKind::Unsupported.into())),
            _ => Err(AciciHatasi::DosyaSayisi(uyeler.len()).into()),
        }
    }

    fn tar_uyesi(
        arsiv: &Arc<TarArsivi>,
        uye: &TarUyesi,
        ac: impl FnOnce() -> io::Result<File>,
    ) -> io::Result<Akis> {
        let acik = arsiv.uye(uye, || Ok(acik_hali(ac()?)?.0))?;
        Ok(Akis::Sikisik(tarsiz(Box::new(acik))?, uye.tarih))
    }

    /// Zip'in içindeki bir dosya.
    fn zip_uyesi(mut zip: File, uye: &ZipUyesi) -> io::Result<Akis> {
        let (girdi, yontem) = uye_verisi(&mut zip, uye)?;
        let beklenen = Some((girdi.crc, girdi.boy));
        let dilim = |zip| Dilim::new(zip, girdi.yer, girdi.sikisik);
        let acik: Box<dyn Okunan> = match yontem {
            12 => Box::new(Acik::<Bzip2, _>::new(dilim(zip)?, beklenen)),
            93 => Box::new(Acik::<Zstd, _>::new(dilim(zip)?, beklenen)),
            95 => Box::new(Acik::<Xz, _>::new(dilim(zip)?, beklenen)),
            _ => Box::new(Acici::zip(zip, girdi)?),
        };
        Ok(Akis::Sikisik(tarsiz(acik)?, uye.tarih))
    }

    /// Arşivde yazan, içindeki logun son değiştiği an: arşivin kendisi sonradan yapılmıştır.
    pub fn tarih(&self) -> Option<DateTime> {
        match self {
            Akis::Duz(_) => None,
            Akis::Sikisik(_, tarih) => *tarih,
        }
    }
}

fn turu_ac<K: Read + Seek + Send + 'static>(kaynak: K, tur: Tur) -> io::Result<Box<dyn Okunan>> {
    Ok(match tur {
        Tur::Gzip => Box::new(Acici::gzip(kaynak)),
        Tur::Xz => Box::new(Acik::<Xz, _>::new(kaynak, None)),
        Tur::Bzip2 => Box::new(Acik::<Bzip2, _>::new(kaynak, None)),
        Tur::Zstd => Box::new(Acik::<Zstd, _>::new(kaynak, None)),
        Tur::Lz4 => Box::new(Acik::<Lz4, _>::new(kaynak, None)),
        Tur::Zip => return Err(AciciHatasi::ZipAkisi.into()),
    })
}

/// Verinin sıkıştırılma biçimi; sıkıştırılmamışsa bir tar mı? Başında durur.
fn turu(akis: &mut (impl Read + Seek + ?Sized)) -> io::Result<(Option<Tur>, bool)> {
    let mut bas = [0; tar::PARCA];
    let okunan = bas_oku(akis, &mut bas)?;
    akis.seek(SeekFrom::Start(0))?;
    let bas = &bas[..okunan];
    let tur = Tur::bul(bas);
    Ok((tur, tur.is_none() && tar_mi(bas)))
}

/// Dosyanın açılmış hali ve onun bir tar olup olmadığı.
fn acik_hali(mut dosya: File) -> io::Result<(Box<dyn Okunan>, bool)> {
    match turu(&mut dosya)? {
        (None, tar) => Ok((Box::new(BufReader::with_capacity(TAMPON, dosya)), tar)),
        (Some(tur), _) => icini_ac(turu_ac(dosya, tur)?),
    }
}

/// Açılan veri de sıkıştırılmışsa onu da açar. En içteki bir tar mı?
fn icini_ac(mut acik: Box<dyn Okunan>) -> io::Result<(Box<dyn Okunan>, bool)> {
    for _ in 1..EN_COK_KAT {
        match turu(&mut *acik)? {
            (None, tar) => return Ok((acik, tar)),
            (Some(tur), _) => acik = turu_ac(acik, tur)?,
        }
    }
    let tar = turu(&mut *acik)?.1;
    Ok((acik, tar))
}

/// Bir arşivin içindeki dosyanın açılmış hali.
fn tarsiz(acik: Box<dyn Okunan>) -> io::Result<Box<dyn Okunan>> {
    match icini_ac(acik)? {
        (acik, false) => Ok(acik),
        (_, true) => Err(AciciHatasi::IcIceTar.into()),
    }
}

/// Bir arşivin içindeki dosya.
#[derive(Debug, Clone)]
pub enum ArsivUyesi {
    Zip(ZipUyesi),
    Tar(Arc<TarArsivi>, TarUyesi),
}

impl ArsivUyesi {
    /// Arşivdeki yolu: `log/laravel.log`.
    pub fn ad(&self) -> &str {
        match self {
            ArsivUyesi::Zip(uye) => &uye.ad,
            ArsivUyesi::Tar(_, uye) => &uye.ad,
        }
    }

    /// Dosyayı okumak için açar. `arsiv`: arşivin dosyasını açar.
    pub fn ac(&self, arsiv: impl FnOnce() -> io::Result<File>, desenli: bool) -> io::Result<Akis> {
        match self {
            ArsivUyesi::Zip(uye) => Akis::zip_uyesi(arsiv()?, uye),
            ArsivUyesi::Tar(acik, uye) => Akis::tar_uyesi(acik, uye, arsiv),
        }?
        .soy(desenli)
    }
}

/// Dosya bir arşivse içindeki dosyalar, değilse None.
pub fn arsiv_uyeleri(mut dosya: File) -> io::Result<Option<Vec<ArsivUyesi>>> {
    match turu(&mut dosya)? {
        (None, false) => return Ok(None),
        (Some(Tur::Zip), _) => {
            let uyeler = uyeler(&mut dosya)?;
            return Ok(Some(uyeler.into_iter().map(ArsivUyesi::Zip).collect()));
        }
        _ => {}
    }
    let (acik, tar) = acik_hali(dosya)?;
    if !tar {
        return Ok(None);
    }
    let (arsiv, uyeler) = TarArsivi::new(acik)?;
    let uye = |uye| ArsivUyesi::Tar(Arc::clone(&arsiv), uye);
    Ok(Some(uyeler.into_iter().map(uye).collect()))
}

/// İşletim sisteminin arşive kendiliğinden eklediği bir dosya mı?
fn eklenen_mi(ad: &[u8]) -> bool {
    let kisa = ad.rsplit(|&bayt| bayt == b'/').next().unwrap_or(ad);
    ad.starts_with(b"__MACOSX/") || kisa == b".DS_Store" || kisa.starts_with(b"._")
}

/// Bir dosyanın `bas`tan başlayan `boy` baytı, tek başına bir dosyaymış gibi.
struct Dilim<R> {
    kaynak: R,
    bas: u64,
    boy: u64,
    yer: u64,
}

impl<R: Read + Seek> Dilim<R> {
    fn new(mut kaynak: R, bas: u64, boy: u64) -> io::Result<Self> {
        kaynak.seek(SeekFrom::Start(bas))?;
        Ok(Dilim {
            kaynak,
            bas,
            boy,
            yer: 0,
        })
    }
}

impl<R: Read> Read for Dilim<R> {
    fn read(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
        let kalan = usize::try_from(self.boy - self.yer).unwrap_or(usize::MAX);
        let sinir = hedef.len().min(kalan);
        let okunan = self.kaynak.read(&mut hedef[..sinir])?;
        self.yer += okunan as u64;
        Ok(okunan)
    }
}

impl<R: Seek> Seek for Dilim<R> {
    /// Açıcılar yalnızca başa döner.
    fn seek(&mut self, yer: SeekFrom) -> io::Result<u64> {
        let SeekFrom::Start(yer) = yer else {
            return Err(io::ErrorKind::Unsupported.into());
        };
        self.yer = yer.min(self.boy);
        self.kaynak.seek(SeekFrom::Start(self.bas + self.yer))?;
        Ok(self.yer)
    }
}

impl Read for Akis {
    fn read(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
        match self {
            Akis::Duz(dosya) => dosya.read(hedef),
            Akis::Sikisik(acici, _) => acici.read(hedef),
        }
    }
}

impl BufRead for Akis {
    #[inline]
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        match self {
            Akis::Duz(dosya) => dosya.fill_buf(),
            Akis::Sikisik(acici, _) => acici.fill_buf(),
        }
    }

    #[inline]
    fn consume(&mut self, adet: usize) {
        match self {
            Akis::Duz(dosya) => dosya.consume(adet),
            Akis::Sikisik(acici, _) => acici.consume(adet),
        }
    }
}

impl Seek for Akis {
    fn seek(&mut self, yer: SeekFrom) -> io::Result<u64> {
        match self {
            Akis::Duz(dosya) => dosya.seek(yer),
            Akis::Sikisik(acici, _) => acici.seek(yer),
        }
    }
}

/// Dosya sıkıştırılmışsa ya da bir arşivse canlı izlenemez: sonuna satır eklenmez. Dosyanın
/// başında durur.
pub fn izlenebilir_mi(dosya: &mut File) -> io::Result<()> {
    if turu(dosya)? != (None, false) {
        return Err(AciciHatasi::Izlenemez.into());
    }
    Ok(())
}

/// Bir kez okunabilen bir akış (boru): sıkıştırılmışsa açılır, tar ise içindeki metinler art arda
/// okunur. Zip borudan okunamaz.
pub fn borudan<'a>(
    mut akis: Box<dyn BufRead + Send + 'a>,
) -> io::Result<Box<dyn BufRead + Send + 'a>> {
    for kat in 0..=EN_COK_KAT {
        let mut bas = [0; tar::PARCA];
        let okunan = bas_oku(&mut akis, &mut bas)?;
        let tamami = io::Cursor::new(bas).take(okunan as u64).chain(akis);
        akis = match Tur::bul(&bas[..okunan]).filter(|_| kat < EN_COK_KAT) {
            None if tar_mi(&bas[..okunan]) => return Ok(Box::new(TarMetni::new(tamami))),
            None => return Ok(Box::new(tamami)),
            Some(Tur::Gzip) => Box::new(Acici::gzip(tamami)),
            Some(Tur::Xz) => Box::new(Acik::<Xz, _>::new(tamami, None)),
            Some(Tur::Bzip2) => Box::new(Acik::<Bzip2, _>::new(tamami, None)),
            Some(Tur::Zstd) => Box::new(Acik::<Zstd, _>::new(tamami, None)),
            Some(Tur::Lz4) => Box::new(Acik::<Lz4, _>::new(tamami, None)),
            Some(Tur::Zip) => return Err(AciciHatasi::ZipAkisi.into()),
        };
    }
    Ok(akis)
}

/// Akışın ilk baytları; daha kısaysa olduğu kadarı.
pub fn bas_oku(akis: &mut (impl Read + ?Sized), bas: &mut [u8]) -> io::Result<usize> {
    let mut okunan = 0;
    while okunan < bas.len() {
        match akis.read(&mut bas[okunan..]) {
            Ok(0) => break,
            Ok(adet) => okunan += adet,
            Err(hata) if hata.kind() == io::ErrorKind::Interrupted => {}
            Err(hata) => return Err(hata),
        }
    }
    Ok(okunan)
}

/// Sıkıştırılmış veri: bayt bayt okunur, bit bit tüketilir.
struct Bitler<R> {
    kaynak: R,
    tampon: Box<[u8]>,
    yer: usize,
    son: usize,
    /// Kaynaktan en fazla bu kadar bayt daha okunur: zip'te logun arkasında başka şeyler vardır.
    kalan: u64,
    /// Sıradaki bitler, en anlamsızdan başlayarak; `adet` tanesi sayılır. Onların üstündekiler
    /// ya sıfırdır ya da tampondaki sıradaki bitler: yeniden VEYA'lanınca değişmezler.
    bitler: u64,
    adet: u32,
}

impl<R: Read> Bitler<R> {
    fn new(kaynak: R, kalan: u64) -> Self {
        Bitler {
            kaynak,
            tampon: vec![0; TAMPON].into(),
            yer: 0,
            son: 0,
            kalan,
            bitler: 0,
            adet: 0,
        }
    }

    /// Bundan sonra en az 56 bit vardır; veri bitiyorsa kalanların hepsi.
    #[inline]
    fn doldur(&mut self) -> io::Result<()> {
        if self.son - self.yer >= 8
            && let Some(sekiz) = self.tampon.get(self.yer..self.yer + 8)
        {
            let sekiz = u64::from_le_bytes(sekiz.try_into().expect("sekiz bayt"));
            self.bitler |= sekiz << self.adet;
            self.yer += ((63 - self.adet) >> 3) as usize;
            self.adet |= 56;
            return Ok(());
        }
        self.bayt_bayt_doldur()
    }

    #[cold]
    fn bayt_bayt_doldur(&mut self) -> io::Result<()> {
        while self.adet < 56 {
            if self.yer == self.son && !self.oku()? {
                break;
            }
            self.bitler |= u64::from(self.tampon[self.yer]) << self.adet;
            self.yer += 1;
            self.adet += 8;
        }
        Ok(())
    }

    /// Tamponu kaynaktan doldurur; veri bittiyse false.
    fn oku(&mut self) -> io::Result<bool> {
        let sinir = usize::try_from(self.kalan).map_or(TAMPON, |kalan| kalan.min(TAMPON));
        self.yer = 0;
        self.son = 0;
        self.son = bas_oku(&mut self.kaynak, &mut self.tampon[..sinir])?;
        self.kalan -= self.son as u64;
        Ok(self.son > 0)
    }

    /// `doldur`dan sonra: ilk `adet` biti atar. O kadar bit yoksa dosya yarımdır.
    #[inline]
    fn at(&mut self, adet: u32) -> Result<(), AciciHatasi> {
        if adet > self.adet {
            return Err(AciciHatasi::Yarim);
        }
        self.bitler >>= adet;
        self.adet -= adet;
        Ok(())
    }

    /// `doldur`dan sonra: sıradaki en fazla 32 bit.
    #[inline]
    fn al(&mut self, adet: u32) -> Result<u32, AciciHatasi> {
        let deger = (self.bitler & ((1 << adet) - 1)) as u32;
        self.at(adet)?;
        Ok(deger)
    }

    fn oku_bit(&mut self, adet: u32) -> io::Result<u32> {
        self.doldur()?;
        Ok(self.al(adet)?)
    }

    /// Baytın kalan bitlerini atar.
    fn bayta_hizala(&mut self) {
        self.bitler >>= self.adet % 8;
        self.adet -= self.adet % 8;
    }

    /// Bayta hizalıyken: `hedef`e en az bir bayt kopyalar. Veri bittiyse dosya yarımdır.
    fn baytlar(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
        if self.adet >= 8 {
            hedef[0] = self.bitler as u8;
            self.at(8)?;
            return Ok(1);
        }
        // Bitlerin üstünde tampondakilerin kopyası olabilir: doğrudan tampondan okunacaklar
        self.bitler = 0;
        if self.yer == self.son && !self.oku()? {
            return Err(AciciHatasi::Yarim.into());
        }
        let adet = hedef.len().min(self.son - self.yer);
        hedef[..adet].copy_from_slice(&self.tampon[self.yer..self.yer + adet]);
        self.yer += adet;
        Ok(adet)
    }
}

/// Huffman tablosunun bir satırı: `değer << 16 | tür << 12 | ek bitler << 8 | kodun boyu`.
type Giris = u32;

const BAYT: u32 = 0;
/// Bir kopyalamanın boyu ya da uzaklığı: değer + ek bitler.
const SAYI: u32 = 1;
const BLOK_SONU: u32 = 2;
/// Kod daha uzun: değer ikinci tablodaki yeri, ek bitler onun boyu.
const UZUN: u32 = 3;
const YOK: u32 = 4;

const fn giris(deger: u16, tur: u32, ek: u8) -> Giris {
    (deger as u32) << 16 | tur << 12 | (ek as u32) << 8
}

const fn tur(giris: Giris) -> u32 {
    giris >> 12 & 0xf
}

const fn ek(giris: Giris) -> u32 {
    giris >> 8 & 0xf
}

const fn boy(giris: Giris) -> u32 {
    giris & 0xff
}

const BIRINCIL: u32 = 10;
const BIRINCIL_BOY: usize = 1 << BIRINCIL;
const EN_UZUN_KOD: usize = 15;

/// Bir Huffman kodunun çözme tablosu.
struct Huffman {
    birincil: Box<[Giris; BIRINCIL_BOY]>,
    ikincil: Vec<Giris>,
}

impl Huffman {
    fn new() -> Self {
        Huffman {
            birincil: Box::new([giris(0, YOK, 0); BIRINCIL_BOY]),
            ikincil: Vec::new(),
        }
    }

    /// Tabloyu simgelerin kod boylarından kurar; `simge`: her simgenin tablodaki satırı.
    ///
    /// Kodlar kanoniktir: aynı boydakiler simge sırasıyla ardışıktır. Bit uzayını aşan ya da
    /// boşluk bırakan boylar bozuktur; tek istisna tek bir 1 bitlik koddur (RFC 1951, 3.2.7).
    fn kur(&mut self, boylar: &[u8], simge: impl Fn(usize) -> Giris) -> Result<(), AciciHatasi> {
        self.birincil.fill(giris(0, YOK, 0));
        self.ikincil.clear();
        let mut sayilar = [0_u32; EN_UZUN_KOD + 1];
        for &boy in boylar {
            sayilar[usize::from(boy)] += 1;
        }
        sayilar[0] = 0;
        let mut sonraki = [0_u32; EN_UZUN_KOD + 1];
        let mut bos = 1_i64;
        for boy in 1..=EN_UZUN_KOD {
            bos = bos * 2 - i64::from(sayilar[boy]);
            if bos < 0 {
                return Err(AciciHatasi::Bozuk);
            }
            if boy < EN_UZUN_KOD {
                sonraki[boy + 1] = (sonraki[boy] + sayilar[boy]) << 1;
            }
        }
        let toplam: u32 = sayilar.iter().sum();
        if bos > 0 && toplam > 0 && !(toplam == 1 && sayilar[1] == 1) {
            return Err(AciciHatasi::Bozuk);
        }
        // Kodlar en anlamlı bitten yazılır, bitler en anlamsızdan okunur: ters çevrilirler
        let mut kod = |boy: u32| {
            let sirasi = &mut sonraki[boy as usize];
            *sirasi += 1;
            (*sirasi - 1).reverse_bits() >> (32 - boy)
        };
        // Aynı birincil satıra düşen uzun kodların en uzunu ikinci tablolarının boyudur: hepsi
        // görülmeden tablolar kurulamaz
        let mut uzunlar: Vec<(u32, u32, Giris)> = Vec::new();
        for (no, &uzunluk) in boylar.iter().enumerate() {
            let uzunluk = u32::from(uzunluk);
            if uzunluk == 0 {
                continue;
            }
            let kod = kod(uzunluk);
            let satir = simge(no) | uzunluk;
            if uzunluk > BIRINCIL {
                uzunlar.push((kod, uzunluk, satir));
                continue;
            }
            for yer in (kod as usize..BIRINCIL_BOY).step_by(1 << uzunluk) {
                self.birincil[yer] = satir;
            }
        }
        for &(kod, uzunluk, _) in &uzunlar {
            let satir = &mut self.birincil[kod as usize % BIRINCIL_BOY];
            let gereken = uzunluk - BIRINCIL;
            if tur(*satir) != UZUN || ek(*satir) < gereken {
                *satir = giris(0, UZUN, gereken as u8);
            }
        }
        for &(kod, uzunluk, satir) in &uzunlar {
            let bas = &mut self.birincil[kod as usize % BIRINCIL_BOY];
            let bitler = ek(*bas);
            // Yeri henüz verilmemiş tabloların boyu 0'dır
            if boy(*bas) == 0 {
                let yer = u16::try_from(self.ikincil.len()).map_err(|_| AciciHatasi::Bozuk)?;
                *bas = giris(yer, UZUN, bitler as u8) | BIRINCIL;
                self.ikincil
                    .resize(self.ikincil.len() + (1 << bitler), giris(0, YOK, 0));
            }
            let bas = (*bas >> 16) as usize;
            let ust = (kod >> BIRINCIL) as usize;
            for yer in (ust..1 << bitler).step_by(1 << (uzunluk - BIRINCIL)) {
                self.ikincil[bas + yer] = satir;
            }
        }
        Ok(())
    }

    #[inline]
    fn bul(&self, bitler: u64) -> Giris {
        self.birincil[bitler as usize % BIRINCIL_BOY]
    }

    /// `bul`un verdiği satır `UZUN` ise ikinci tablodan simgenin satırı.
    #[inline]
    fn uzunsa(&self, satir: Giris, bitler: u64) -> Giris {
        if tur(satir) != UZUN {
            return satir;
        }
        let yer = (bitler >> BIRINCIL) as usize & ((1 << ek(satir)) - 1);
        self.ikincil[(satir >> 16) as usize + yer]
    }
}

/// Bayt ve boy simgeleri (RFC 1951, 3.2.5).
fn boy_simgesi(no: usize) -> Giris {
    const TABAN: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const EK: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    match no {
        0..256 => giris(no as u16, BAYT, 0),
        256 => giris(0, BLOK_SONU, 0),
        257..=285 => giris(TABAN[no - 257], SAYI, EK[no - 257]),
        _ => giris(0, YOK, 0),
    }
}

fn uzaklik_simgesi(no: usize) -> Giris {
    match no {
        0..4 => giris(no as u16 + 1, SAYI, 0),
        4..30 => {
            let ek = no / 2 - 1;
            giris(((2 + no % 2) << ek) as u16 + 1, SAYI, ek as u8)
        }
        _ => giris(0, YOK, 0),
    }
}

/// Zip'in içindeki bir dosya, dizininde yazdığı gibi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipUyesi {
    /// Zip'teki yolu: `log/laravel.log`.
    pub ad: String,
    bayraklar: u64,
    yontem: u16,
    tarih: Option<DateTime>,
    /// `yer`: dosyanın başlığının zip'teki yeri.
    girdi: ZipGirdisi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ZipGirdisi {
    /// Verisinin zip'teki yeri ve sıkışık boyu.
    yer: u64,
    sikisik: u64,
    boy: u64,
    crc: u32,
    /// Sıkıştırılmadan konmuş.
    ham: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asama {
    /// Bir gzip üyesinin başı.
    Uye,
    BlokBasi,
    /// Sıkıştırılmamış, bu kadar baytı kalan bir blok.
    Ham(u64),
    Huffman,
    /// Üyenin son bloğu bitti.
    UyeSonu,
    Bitti,
    Hatali(AciciHatasi),
}

pub struct Acici<R> {
    girdi: Bitler<R>,
    zip: Option<ZipGirdisi>,
    /// Açılmış veri. `[..bas]` verildi, `[bas..son]` sırada.
    cikti: Box<[u8]>,
    bas: usize,
    son: usize,
    /// `bas`ın açılmış verideki yeri.
    konum: u64,
    asama: Asama,
    son_blok: bool,
    /// Üyenin `cikti`da başladığı yer: kopyalar ondan geriye bakamaz.
    uye_basi: usize,
    /// Üyenin `ozetlenen`e kadarki CRC'si ve boyu.
    crc: u32,
    boy: u64,
    ozetlenen: usize,
    boylar: Huffman,
    uzakliklar: Huffman,
}

impl<R: Read> Acici<R> {
    pub fn gzip(kaynak: R) -> Self {
        Acici::kur(Bitler::new(kaynak, u64::MAX), None)
    }

    fn kur(girdi: Bitler<R>, zip: Option<ZipGirdisi>) -> Self {
        Acici {
            girdi,
            zip,
            cikti: vec![0; PENCERE + PARCA + PAY].into(),
            bas: 0,
            son: 0,
            konum: 0,
            asama: ilk_asama(zip),
            son_blok: zip.is_some_and(|girdi| girdi.ham),
            uye_basi: 0,
            crc: 0,
            boy: 0,
            ozetlenen: 0,
            boylar: Huffman::new(),
            uzakliklar: Huffman::new(),
        }
    }

    /// Verilecek bayt kalmayınca sıradaki parçayı açar; veri bittiyse hiçbir şey eklenmez.
    #[cold]
    fn sonraki_parca(&mut self) -> io::Result<()> {
        const SINIR: usize = PENCERE + PARCA;
        if self.son >= SINIR {
            // Sonraki kopyalar yalnızca son pencereye bakabilir
            let kayan = self.son - PENCERE;
            self.cikti.copy_within(kayan..self.son, 0);
            self.uye_basi = self.uye_basi.saturating_sub(kayan);
            self.son = PENCERE;
            self.bas = PENCERE;
            self.ozetlenen = PENCERE;
        }
        while self.son < SINIR {
            match self.asama {
                Asama::Uye => self.uye_basligi()?,
                Asama::BlokBasi if self.son_blok => self.asama = Asama::UyeSonu,
                Asama::BlokBasi => self.blok_basligi()?,
                Asama::Ham(0) => self.asama = Asama::BlokBasi,
                Asama::Ham(kalan) => {
                    let yer = usize::try_from(kalan)
                        .map_or(SINIR, |kalan| SINIR.min(self.son.saturating_add(kalan)));
                    let adet = self.girdi.baytlar(&mut self.cikti[self.son..yer])?;
                    self.son += adet;
                    self.asama = Asama::Ham(kalan - adet as u64);
                }
                Asama::Huffman => self.huffman_blogu(SINIR)?,
                Asama::UyeSonu => self.uye_sonu()?,
                Asama::Bitti => break,
                Asama::Hatali(hata) => return Err(hata.into()),
            }
        }
        self.ozetle();
        Ok(())
    }

    /// Açılan yeni baytları CRC'ye ve boya katar.
    fn ozetle(&mut self) {
        let yeni = &self.cikti[self.ozetlenen..self.son];
        self.crc = crc32(self.crc, yeni);
        self.boy += yeni.len() as u64;
        self.ozetlenen = self.son;
    }

    fn uye_basligi(&mut self) -> io::Result<()> {
        let mut baslik = [0; 10];
        for bayt in &mut baslik {
            *bayt = self.girdi.oku_bit(8)? as u8;
        }
        let bayraklar = baslik[3];
        if !baslik.starts_with(&GZIP) || bayraklar & 0xe0 != 0 {
            return Err(AciciHatasi::Bozuk.into());
        }
        if bayraklar & 4 != 0 {
            for _ in 0..self.girdi.oku_bit(16)? {
                self.girdi.oku_bit(8)?;
            }
        }
        // Dosyanın adı ve bir açıklama, sonlarında sıfır
        for bayrak in [8, 16] {
            while bayraklar & bayrak != 0 && self.girdi.oku_bit(8)? != 0 {}
        }
        if bayraklar & 2 != 0 {
            self.girdi.oku_bit(16)?;
        }
        self.uye_basi = self.son;
        self.ozetlenen = self.son;
        self.crc = 0;
        self.boy = 0;
        self.son_blok = false;
        self.asama = Asama::BlokBasi;
        Ok(())
    }

    /// CRC ve boy denetlenir; ardında başka bir üye olabilir.
    fn uye_sonu(&mut self) -> io::Result<()> {
        self.ozetle();
        self.girdi.bayta_hizala();
        let (crc, boy_tutar) = match self.zip {
            Some(zip) => (zip.crc, zip.boy == self.boy),
            None => {
                let crc = self.girdi.oku_bit(32)?;
                (crc, self.girdi.oku_bit(32)? == self.boy as u32)
            }
        };
        if crc != self.crc || !boy_tutar {
            return Err(AciciHatasi::Bozuk.into());
        }
        self.asama = Asama::Bitti;
        if self.zip.is_none() {
            // Teyp blokları gibi yerlerde arkası sıfırla doldurulur
            loop {
                self.girdi.doldur()?;
                if self.girdi.adet == 0 {
                    return Ok(());
                }
                if self.girdi.bitler as u8 != 0 {
                    break;
                }
                self.girdi.at(8)?;
            }
            self.asama = Asama::Uye;
        }
        Ok(())
    }

    fn blok_basligi(&mut self) -> io::Result<()> {
        self.son_blok = self.girdi.oku_bit(1)? == 1;
        self.asama = match self.girdi.oku_bit(2)? {
            0 => {
                self.girdi.bayta_hizala();
                let boy = self.girdi.oku_bit(16)?;
                if self.girdi.oku_bit(16)? != boy ^ 0xffff {
                    return Err(AciciHatasi::Bozuk.into());
                }
                Asama::Ham(u64::from(boy))
            }
            1 => {
                let mut boylar = [8; 288];
                boylar[144..256].fill(9);
                boylar[256..280].fill(7);
                self.boylar.kur(&boylar, boy_simgesi)?;
                self.uzakliklar.kur(&[5; 32], uzaklik_simgesi)?;
                Asama::Huffman
            }
            2 => {
                self.kodlari_oku()?;
                Asama::Huffman
            }
            _ => return Err(AciciHatasi::Bozuk.into()),
        };
        Ok(())
    }

    /// Bloğun kendi kodları: kod boyları da bir Huffman koduyla yazılmıştır.
    fn kodlari_oku(&mut self) -> io::Result<()> {
        const SIRA: [usize; 19] = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
        ];
        let girdi = &mut self.girdi;
        let boy_sayisi = girdi.oku_bit(5)? as usize + 257;
        let uzaklik_sayisi = girdi.oku_bit(5)? as usize + 1;
        let kod_sayisi = girdi.oku_bit(4)? as usize + 4;
        if boy_sayisi > 286 || uzaklik_sayisi > 30 {
            return Err(AciciHatasi::Bozuk.into());
        }
        let mut kodlar = [0; 19];
        for &yer in &SIRA[..kod_sayisi] {
            kodlar[yer] = girdi.oku_bit(3)? as u8;
        }
        self.boylar.kur(&kodlar, |no| giris(no as u16, SAYI, 0))?;
        let mut boylar = [0; 286 + 30];
        let toplam = boy_sayisi + uzaklik_sayisi;
        let mut yer = 0;
        while yer < toplam {
            girdi.doldur()?;
            let satir = self.boylar.bul(girdi.bitler);
            if tur(satir) != SAYI {
                return Err(girdi.gecersiz_kod().into());
            }
            girdi.at(boy(satir))?;
            let (deger, adet) = match satir >> 16 {
                16 => {
                    let onceki = yer.checked_sub(1).ok_or(AciciHatasi::Bozuk)?;
                    (boylar[onceki], 3 + girdi.al(2)?)
                }
                17 => (0, 3 + girdi.al(3)?),
                18 => (0, 11 + girdi.al(7)?),
                boy => (boy as u8, 1),
            };
            let son = yer + adet as usize;
            if son > toplam {
                return Err(AciciHatasi::Bozuk.into());
            }
            boylar[yer..son].fill(deger);
            yer = son;
        }
        // Bitişi yazılamayan bir blok
        if boylar[256] == 0 {
            return Err(AciciHatasi::Bozuk.into());
        }
        self.boylar.kur(&boylar[..boy_sayisi], boy_simgesi)?;
        self.uzakliklar
            .kur(&boylar[boy_sayisi..toplam], uzaklik_simgesi)?;
        Ok(())
    }

    /// Simgeleri bloğun sonuna ya da çıktı `sinir`a gelene kadar çözer.
    fn huffman_blogu(&mut self, sinir: usize) -> io::Result<()> {
        let Acici {
            girdi,
            cikti,
            boylar,
            uzakliklar,
            uye_basi,
            ..
        } = self;
        let mut son = self.son;
        while son < sinir {
            girdi.doldur()?;
            // Bir simge en fazla 15 + 5 + 15 + 13 = 48 bittir, 56 bit yeter
            let mut satir = boylar.uzunsa(boylar.bul(girdi.bitler), girdi.bitler);
            if tur(satir) == BAYT {
                girdi.at(boy(satir))?;
                cikti[son] = (satir >> 16) as u8;
                son += 1;
                satir = boylar.uzunsa(boylar.bul(girdi.bitler), girdi.bitler);
                if tur(satir) == BAYT {
                    girdi.at(boy(satir))?;
                    cikti[son] = (satir >> 16) as u8;
                    son += 1;
                    continue;
                }
                girdi.doldur()?;
            }
            match tur(satir) {
                SAYI => {}
                BLOK_SONU => {
                    girdi.at(boy(satir))?;
                    self.asama = Asama::BlokBasi;
                    break;
                }
                _ => return Err(girdi.gecersiz_kod().into()),
            }
            girdi.at(boy(satir))?;
            let uzunluk = (satir >> 16) as usize + girdi.al(ek(satir))? as usize;
            let satir = uzakliklar.uzunsa(uzakliklar.bul(girdi.bitler), girdi.bitler);
            if tur(satir) != SAYI {
                return Err(girdi.gecersiz_kod().into());
            }
            girdi.at(boy(satir))?;
            let uzaklik = (satir >> 16) as usize + girdi.al(ek(satir))? as usize;
            if uzaklik > son - *uye_basi {
                return Err(AciciHatasi::Bozuk.into());
            }
            geriden_kopyala(cikti, son, uzaklik, uzunluk);
            son += uzunluk;
        }
        self.son = son;
        Ok(())
    }
}

impl<R> Bitler<R> {
    /// Kodda olmayan bitler: veri bittiği için eksik bitler de böyle görünür.
    fn gecersiz_kod(&self) -> AciciHatasi {
        if self.adet < EN_UZUN_KOD as u32 {
            AciciHatasi::Yarim
        } else {
            AciciHatasi::Bozuk
        }
    }
}

/// `veri[son - uzaklik..]`ten `uzunluk` baytı `son`a kopyalar. Uzaklık uzunluktan kısaysa aradaki
/// baytlar yinelenir (RFC 1951, 3.2.3). `son + uzunluk`tan sonraki 16 bayt bozulabilir.
#[inline]
fn geriden_kopyala(veri: &mut [u8], son: usize, uzaklik: usize, uzunluk: usize) {
    let bas = son - uzaklik;
    if uzaklik >= 16 {
        let mut yer = 0;
        while yer < uzunluk {
            let parca: [u8; 16] = veri[bas + yer..bas + yer + 16]
                .try_into()
                .expect("on altı bayt");
            veri[son + yer..son + yer + 16].copy_from_slice(&parca);
            yer += 16;
        }
        return;
    }
    // Her turda kopyalanan kısım iki katına çıkar: `veri[bas..]` hep aynı dizinin yinelenmesidir
    let (mut yer, mut hazir) = (0, uzaklik);
    while yer < uzunluk {
        let adet = hazir.min(uzunluk - yer);
        veri.copy_within(bas..bas + adet, son + yer);
        yer += adet;
        hazir += adet;
    }
}

impl<R: Read> BufRead for Acici<R> {
    #[inline]
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.bas == self.son
            && let Err(hata) = self.sonraki_parca()
        {
            // Yeniden çağrılırsa bozuk yerin ardından sürmesin
            if let Some(nedeni) = hata_nedeni(&hata) {
                self.asama = Asama::Hatali(nedeni);
            }
            return Err(hata);
        }
        Ok(&self.cikti[self.bas..self.son])
    }

    #[inline]
    fn consume(&mut self, adet: usize) {
        let adet = adet.min(self.son - self.bas);
        self.bas += adet;
        self.konum += adet as u64;
    }
}

impl<R: Read> Read for Acici<R> {
    fn read(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
        let hazir = self.fill_buf()?;
        let adet = hazir.len().min(hedef.len());
        hedef[..adet].copy_from_slice(&hazir[..adet]);
        self.consume(adet);
        Ok(adet)
    }
}

impl<R: Read + Seek> Seek for Acici<R> {
    fn seek(&mut self, yer: SeekFrom) -> io::Result<u64> {
        git(self, yer)
    }
}

fn hata_nedeni(hata: &io::Error) -> Option<AciciHatasi> {
    hata.get_ref()?.downcast_ref().copied()
}

/// Yalnızca baştan sona açılabilen bir veri.
trait Sarilan: BufRead {
    /// Sıradaki baytın açılmış verideki yeri.
    fn konum(&self) -> u64;
    /// Son verilen `adet` bayt hâlâ duruyorsa onları geri alır, yoksa false.
    fn geri(&mut self, adet: usize) -> bool;
    fn bastan(&mut self) -> io::Result<()>;
}

/// Geriye gitmek, baytlar durmuyorsa, baştan açmaktır; ileriye gitmek açıp atmak.
fn git(veri: &mut impl Sarilan, yer: SeekFrom) -> io::Result<u64> {
    let hedef = match yer {
        SeekFrom::Start(hedef) => hedef,
        SeekFrom::Current(fark) => (veri.konum())
            .checked_add_signed(fark)
            .ok_or(io::ErrorKind::InvalidInput)?,
        // Açılmış boy açmadan bilinmez
        SeekFrom::End(_) => return Err(io::ErrorKind::Unsupported.into()),
    };
    if let Some(geri) = veri.konum().checked_sub(hedef)
        && !usize::try_from(geri).is_ok_and(|geri| veri.geri(geri))
    {
        veri.bastan()?;
    }
    while veri.konum() < hedef {
        let hazir = veri.fill_buf()?.len();
        if hazir == 0 {
            break;
        }
        let kalan = usize::try_from(hedef - veri.konum()).unwrap_or(usize::MAX);
        veri.consume(hazir.min(kalan));
    }
    Ok(veri.konum())
}

fn ilk_asama(zip: Option<ZipGirdisi>) -> Asama {
    match zip {
        None => Asama::Uye,
        Some(ZipGirdisi {
            ham: true, sikisik, ..
        }) => Asama::Ham(sikisik),
        Some(_) => Asama::BlokBasi,
    }
}

impl<R: Read + Seek> Acici<R> {
    fn zip(mut kaynak: R, girdi: ZipGirdisi) -> io::Result<Self> {
        kaynak.seek(SeekFrom::Start(girdi.yer))?;
        Ok(Acici::kur(Bitler::new(kaynak, girdi.sikisik), Some(girdi)))
    }
}

impl<R: Read + Seek> Sarilan for Acici<R> {
    fn konum(&self) -> u64 {
        self.konum
    }

    fn geri(&mut self, adet: usize) -> bool {
        let olur = adet <= self.bas;
        if olur {
            self.bas -= adet;
            self.konum -= adet as u64;
        }
        olur
    }

    /// Tamponlar yeniden kullanılır.
    fn bastan(&mut self) -> io::Result<()> {
        let bas = self.zip.map_or(0, |girdi| girdi.yer);
        self.girdi.kaynak.seek(SeekFrom::Start(bas))?;
        self.girdi.kalan = self.zip.map_or(u64::MAX, |girdi| girdi.sikisik);
        (self.girdi.yer, self.girdi.son) = (0, 0);
        (self.girdi.bitler, self.girdi.adet) = (0, 0);
        self.asama = ilk_asama(self.zip);
        self.son_blok = self.zip.is_some_and(|girdi| girdi.ham);
        (self.bas, self.son, self.konum) = (0, 0, 0);
        (self.uye_basi, self.ozetlenen, self.boy, self.crc) = (0, 0, 0, 0);
        Ok(())
    }
}

/// Zip'in sonundaki dizinden içindeki dosyalar. Klasörler ve işletim sistemlerinin eklediği
/// dosyalar (`__MACOSX/`, `.DS_Store`) sayılmaz.
fn uyeler(zip: &mut (impl Read + Seek)) -> io::Result<Vec<ZipUyesi>> {
    /// Dizinin sonu: 22 bayt ve en fazla 64 KB'lık bir açıklama.
    const SON: usize = 22;
    /// Bundan büyük bir dizin on binlerce dosyadır; bir log değildir.
    const EN_BUYUK_DIZIN: u64 = 16 << 20;
    const BUYUK: u64 = 0xffff_ffff;

    let bozuk = || io::Error::from(AciciHatasi::Bozuk);
    let dosya_boyu = zip.seek(SeekFrom::End(0))?;
    let kuyruk_bas = dosya_boyu.saturating_sub((SON + 0xffff) as u64);
    let kuyruk = parca_oku(zip, kuyruk_bas, dosya_boyu - kuyruk_bas)?;
    let yer = (0..=kuyruk.len().saturating_sub(SON))
        .rev()
        .find(|&yer| {
            kuyruk[yer..].starts_with(b"PK\x05\x06")
                && sayi(&kuyruk, yer + 20, 2)
                    .is_some_and(|aciklama| yer + SON + aciklama as usize == kuyruk.len())
        })
        .ok_or(AciciHatasi::Yarim)?;
    let mut dizin_boyu = sayi(&kuyruk, yer + 12, 4).ok_or_else(bozuk)?;
    let mut dizin_yeri = sayi(&kuyruk, yer + 16, 4).ok_or_else(bozuk)?;
    // 4 GB'ı aşan zip'lerde (zip64) sayılar başka bir yerdedir
    if let Some(bulucu) = yer.checked_sub(20)
        && kuyruk[bulucu..].starts_with(b"PK\x06\x07")
    {
        let yer = sayi(&kuyruk, bulucu + 8, 8).ok_or_else(bozuk)?;
        let son = parca_oku(zip, yer, 56)?;
        if !son.starts_with(b"PK\x06\x06") {
            return Err(bozuk());
        }
        dizin_boyu = sayi(&son, 40, 8).ok_or_else(bozuk)?;
        dizin_yeri = sayi(&son, 48, 8).ok_or_else(bozuk)?;
    }
    if dizin_boyu > EN_BUYUK_DIZIN {
        return Err(bozuk());
    }
    let dizin = parca_oku(zip, dizin_yeri, dizin_boyu)?;
    let (mut yer, mut bulunan) = (0, Vec::new());
    while yer < dizin.len() {
        if !dizin[yer..].starts_with(b"PK\x01\x02") {
            return Err(bozuk());
        }
        let alan = |kayma, boy| sayi(&dizin, yer + kayma, boy).ok_or_else(bozuk);
        let (ad_boyu, ek_boyu) = (alan(28, 2)? as usize, alan(30, 2)? as usize);
        let ad = dizin.get(yer + 46..yer + 46 + ad_boyu).ok_or_else(bozuk)?;
        if !ad.ends_with(b"/") && !eklenen_mi(ad) {
            let ekler = dizin
                .get(yer + 46 + ad_boyu..yer + 46 + ad_boyu + ek_boyu)
                .ok_or_else(bozuk)?;
            let mut buyukler = zip64_eki(ekler);
            let mut buyukse = |deger| match deger {
                BUYUK => buyukler.next().ok_or_else(bozuk),
                deger => Ok(deger),
            };
            // Ekteki sıra: açılmış boy, sıkışık boy, yer
            let boy = buyukse(alan(24, 4)?)?;
            let sikisik = buyukse(alan(20, 4)?)?;
            let yer = buyukse(alan(42, 4)?)?;
            bulunan.push(ZipUyesi {
                ad: String::from_utf8_lossy(ad).into_owned(),
                bayraklar: alan(8, 2)?,
                yontem: alan(10, 2)? as u16,
                tarih: dos_tarihi(alan(14, 2)? as u16, alan(12, 2)? as u16),
                girdi: ZipGirdisi {
                    yer,
                    sikisik,
                    boy,
                    crc: alan(16, 4)? as u32,
                    ham: false,
                },
            });
        }
        yer += 46 + ad_boyu + ek_boyu + alan(32, 2)? as usize;
    }
    if bulunan.is_empty() {
        return Err(AciciHatasi::DosyaSayisi(0).into());
    }
    Ok(bulunan)
}

/// Zip'teki bir dosyanın verisi ve sıkıştırma yöntemi: 0 ham, 8 DEFLATE, 12 bzip2, 93 zstd,
/// 95 xz.
fn uye_verisi(zip: &mut (impl Read + Seek), uye: &ZipUyesi) -> io::Result<(ZipGirdisi, u16)> {
    let &ZipUyesi {
        bayraklar,
        yontem,
        girdi,
        ..
    } = uye;
    let bozuk = || io::Error::from(AciciHatasi::Bozuk);
    if bayraklar & 1 != 0 {
        return Err(AciciHatasi::Sifreli.into());
    }
    if !matches!(yontem, 0 | 8 | 12 | 93 | 95) {
        return Err(AciciHatasi::Yontem(yontem).into());
    }
    // Verinin önündeki başlığın boyu dizindekinden farklı olabilir
    let baslik = parca_oku(zip, girdi.yer, 30)?;
    let (Some(ad), Some(ek)) = (sayi(&baslik, 26, 2), sayi(&baslik, 28, 2)) else {
        return Err(bozuk());
    };
    if !baslik.starts_with(&ZIP) || (yontem == 0 && girdi.boy != girdi.sikisik) {
        return Err(bozuk());
    }
    let girdi = ZipGirdisi {
        yer: girdi.yer.checked_add(30 + ad + ek).ok_or_else(bozuk)?,
        ham: yontem == 0,
        ..girdi
    };
    Ok((girdi, yontem))
}

/// Dosyanın bir parçası; o kadar baytı yoksa dosya yarımdır.
fn parca_oku(kaynak: &mut (impl Read + Seek), yer: u64, boy: u64) -> io::Result<Vec<u8>> {
    kaynak.seek(SeekFrom::Start(yer))?;
    let mut parca = Vec::new();
    kaynak.take(boy).read_to_end(&mut parca)?;
    if parca.len() as u64 != boy {
        return Err(AciciHatasi::Yarim.into());
    }
    Ok(parca)
}

/// `boy` baytlık, en anlamsız baytı önde bir sayı.
fn sayi(veri: &[u8], yer: usize, boy: usize) -> Option<u64> {
    let baytlar = veri.get(yer..yer.checked_add(boy)?)?;
    Some(
        baytlar
            .iter()
            .rev()
            .fold(0, |sayi, &bayt| sayi << 8 | u64::from(bayt)),
    )
}

/// Ek alanlardan zip64'ünkinin (1 numaralı) sekizer baytlık sayıları.
fn zip64_eki(mut ekler: &[u8]) -> impl Iterator<Item = u64> {
    let mut bulunan: &[u8] = &[];
    while let (Some(no), Some(boy)) = (sayi(ekler, 0, 2), sayi(ekler, 2, 2)) {
        let son = 4 + boy as usize;
        let Some(ek) = ekler.get(4..son) else { break };
        if no == 1 {
            bulunan = ek;
            break;
        }
        ekler = &ekler[son..];
    }
    let (sekizler, _) = bulunan.as_chunks();
    sekizler.iter().copied().map(u64::from_le_bytes)
}

/// MS-DOS'un tarihi: yıl 1980'den, saniye ikişer. Yazılmamışsa None.
fn dos_tarihi(gun: u16, saat: u16) -> Option<DateTime> {
    DateTime::from_parts(
        1980 + (gun >> 9),
        gun >> 5 & 0xf,
        gun & 0x1f,
        saat >> 11,
        saat >> 5 & 0x3f,
        (saat & 0x1f) * 2,
    )
}

/// CRC-32 (RFC 1952, 8): sekizer bayt, sekiz tabloyla.
fn crc32(crc: u32, veri: &[u8]) -> u32 {
    static TABLOLAR: [[u32; 256]; 8] = crc_tablolari();
    let mut crc = !crc;
    let (sekizler, kalan) = veri.as_chunks();
    for &sekiz in sekizler {
        let sayi = u64::from_le_bytes(sekiz) ^ u64::from(crc);
        crc = (0..8).fold(0, |crc, no| {
            crc ^ TABLOLAR[7 - no][(sayi >> (8 * no)) as usize & 0xff]
        });
    }
    for &bayt in kalan {
        crc = crc >> 8 ^ TABLOLAR[0][(crc as u8 ^ bayt) as usize];
    }
    !crc
}

/// `[k][b]`: `b` baytının, ardından `k` sıfır bayt gelince CRC'si.
const fn crc_tablolari() -> [[u32; 256]; 8] {
    let mut tablolar = [[0; 256]; 8];
    let mut bayt = 0;
    while bayt < 256 {
        let mut crc = bayt as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = crc >> 1 ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
            bit += 1;
        }
        tablolar[0][bayt] = crc;
        bayt += 1;
    }
    let mut no = 1;
    while no < 8 {
        let mut bayt = 0;
        while bayt < 256 {
            let onceki = tablolar[no - 1][bayt];
            tablolar[no][bayt] = onceki >> 8 ^ tablolar[0][(onceki & 0xff) as usize];
            bayt += 1;
        }
        no += 1;
    }
    tablolar
}

#[cfg(test)]
mod deflate_testleri {
    use std::io::Cursor;

    use super::*;

    /// `0..sinir` arasında, tohumdan hep aynı sırayla (xorshift).
    fn rastgele_uret(tohum: u64) -> impl FnMut(usize) -> usize {
        let mut durum = tohum.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        move |sinir| {
            durum ^= durum << 13;
            durum ^= durum >> 7;
            durum ^= durum << 17;
            (durum >> 11) as usize % sinir
        }
    }

    /// DEFLATE yazan, çözücüden bağımsız basit bir yazıcı.
    #[derive(Default)]
    struct Yazici {
        baytlar: Vec<u8>,
        bit: u32,
    }

    impl Yazici {
        fn yaz(&mut self, deger: usize, adet: u32) {
            for no in 0..adet {
                if self.bit == 0 {
                    self.baytlar.push(0);
                }
                *self.baytlar.last_mut().unwrap() |= ((deger >> no & 1) as u8) << self.bit;
                self.bit = (self.bit + 1) % 8;
            }
        }

        fn kod(&mut self, (kod, boy): (usize, u8)) {
            for no in (0..boy).rev() {
                self.yaz(kod >> no & 1, 1);
            }
        }

        fn ham_blok(&mut self, veri: &[u8], son: bool) {
            self.yaz(usize::from(son), 1);
            self.yaz(0, 2);
            self.bit = 0;
            for deger in [veri.len(), !veri.len()] {
                self.yaz(deger, 16);
            }
            self.baytlar.extend(veri);
        }
    }

    /// Kanonik kodlar, RFC'deki tanımla: boyuna, sonra simgesine göre sıralı ardışık sayılar.
    fn kodlar(boylar: &[u8]) -> Vec<(usize, u8)> {
        let mut sira: Vec<usize> = (0..boylar.len()).filter(|&no| boylar[no] > 0).collect();
        sira.sort_by_key(|&no| (boylar[no], no));
        let mut kodlar = vec![(0, 0); boylar.len()];
        let (mut kod, mut onceki) = (0, 0);
        for no in sira {
            kod <<= boylar[no] - onceki;
            onceki = boylar[no];
            kodlar[no] = (kod, onceki);
            kod += 1;
        }
        kodlar
    }

    /// `simgeler`e rastgele, bit uzayını tam dolduran kod boyları.
    fn rastgele_boylar(
        simgeler: &[usize],
        hepsi: usize,
        rastgele: &mut impl FnMut(usize) -> usize,
    ) -> Vec<u8> {
        let mut yapraklar = vec![u8::from(simgeler.len() == 1)];
        while yapraklar.len() < simgeler.len() {
            // Çoğunlukla son yaprak bölünür: uzun kodlar böyle oluşur
            let yer = match rastgele(3) {
                0 => rastgele(yapraklar.len()),
                _ => yapraklar.len() - 1,
            };
            if yapraklar[yer] < 15 {
                yapraklar[yer] += 1;
                yapraklar.insert(yer, yapraklar[yer]);
            }
        }
        let mut boylar = vec![0; hepsi];
        for (no, &simge) in simgeler.iter().enumerate() {
            boylar[simge] = yapraklar[no];
        }
        boylar
    }

    /// `0..hepsi`nden rastgele `adet` farklı simge, karışık sırada.
    fn sec(hepsi: usize, adet: usize, rastgele: &mut impl FnMut(usize) -> usize) -> Vec<usize> {
        let mut simgeler: Vec<usize> = (0..hepsi).collect();
        for yer in 0..adet {
            simgeler.swap(yer, yer + rastgele(hepsi - yer));
        }
        simgeler.truncate(adet);
        simgeler
    }

    /// Rastgele simgelerden bir blok; açılmış hali `acik`a eklenir.
    fn huffman_blogu(
        yazici: &mut Yazici,
        acik: &mut Vec<u8>,
        son: bool,
        rastgele: &mut impl FnMut(usize) -> usize,
    ) {
        yazici.yaz(usize::from(son), 1);
        let (boylar, uzakliklar) = if rastgele(4) == 0 {
            yazici.yaz(1, 2);
            let mut boylar = vec![8; 288];
            boylar[144..256].fill(9);
            boylar[256..280].fill(7);
            (boylar, vec![5; 32])
        } else {
            yazici.yaz(2, 2);
            let adet = 1 + rastgele(285);
            let mut simgeler = sec(286, adet, rastgele);
            if !simgeler.contains(&256) {
                simgeler.push(256);
            }
            let adet = 1 + rastgele(30);
            let uzakliklar = sec(30, adet, rastgele);
            let boylar = rastgele_boylar(&simgeler, 286, rastgele);
            let uzakliklar = rastgele_boylar(&uzakliklar, 30, rastgele);
            yazici.yaz(29, 5);
            yazici.yaz(29, 5);
            // 0–15 boyları dörder bitle yazılır; yineleme kodları (16–18) kullanılmaz
            yazici.yaz(15, 4);
            for no in [
                16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
            ] {
                yazici.yaz(if no < 16 { 4 } else { 0 }, 3);
            }
            for &boy in boylar.iter().chain(&uzakliklar) {
                yazici.kod((usize::from(boy), 4));
            }
            (boylar, uzakliklar)
        };
        let (kod, uzaklik_kodu) = (kodlar(&boylar), kodlar(&uzakliklar));
        let var = |kodlar: &[(usize, u8)], sinir| -> Vec<usize> {
            (0..sinir).filter(|&no| kodlar[no].1 > 0).collect()
        };
        let (simgeler, uzaklik_simgeleri) = (var(&kod, 286), var(&uzaklik_kodu, 30));
        for _ in 0..rastgele(3000) {
            let simge = simgeler[rastgele(simgeler.len())];
            if simge == 256 {
                continue;
            }
            if simge < 256 {
                yazici.kod(kod[simge]);
                acik.push(simge as u8);
                continue;
            }
            let no = uzaklik_simgeleri[rastgele(uzaklik_simgeleri.len())];
            let (boy, uzaklik) = (boy_simgesi(simge), uzaklik_simgesi(no));
            let (boy_eki, uzaklik_eki) = (rastgele(1 << ek(boy)), rastgele(1 << ek(uzaklik)));
            let geri = (uzaklik >> 16) as usize + uzaklik_eki;
            if geri > acik.len() {
                continue;
            }
            yazici.kod(kod[simge]);
            yazici.yaz(boy_eki, ek(boy));
            yazici.kod(uzaklik_kodu[no]);
            yazici.yaz(uzaklik_eki, ek(uzaklik));
            for _ in 0..(boy >> 16) as usize + boy_eki {
                acik.push(acik[acik.len() - geri]);
            }
        }
        yazici.kod(kod[256]);
    }

    fn yavas_crc(veri: &[u8]) -> u32 {
        !veri.iter().fold(!0, |crc, &bayt| {
            (0..8).fold(crc ^ u32::from(bayt), |crc, _| {
                crc >> 1 ^ if crc & 1 == 1 { 0xedb8_8320 } else { 0 }
            })
        })
    }

    /// Rastgele bloklar: (DEFLATE, açılmış hali).
    fn rastgele_deflate(
        blok: usize,
        rastgele: &mut impl FnMut(usize) -> usize,
    ) -> (Vec<u8>, Vec<u8>) {
        let (mut yazici, mut acik) = (Yazici::default(), Vec::new());
        for no in 1..=blok {
            if rastgele(5) == 0 {
                let veri: Vec<u8> = (0..rastgele(5000)).map(|_| rastgele(256) as u8).collect();
                yazici.ham_blok(&veri, no == blok);
                acik.extend(veri);
            } else {
                huffman_blogu(&mut yazici, &mut acik, no == blok, rastgele);
            }
        }
        (yazici.baytlar, acik)
    }

    fn gzip(deflate: &[u8], acik: &[u8]) -> Vec<u8> {
        let mut uye = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
        uye.extend(deflate);
        uye.extend(yavas_crc(acik).to_le_bytes());
        uye.extend((acik.len() as u32).to_le_bytes());
        uye
    }

    fn ac(sikisik: &[u8]) -> io::Result<Vec<u8>> {
        let mut acik = Vec::new();
        Acici::gzip(sikisik).read_to_end(&mut acik)?;
        Ok(acik)
    }

    fn hatasi(sonuc: io::Result<Vec<u8>>) -> AciciHatasi {
        *sonuc
            .unwrap_err()
            .get_ref()
            .unwrap()
            .downcast_ref()
            .unwrap()
    }

    /// gzip'in yazdığı bir dosya (-9, kendi Huffman kodlarıyla).
    #[test]
    fn gzipin_yazdigi_acilir() {
        const HEX: &str = "1f8b080000000000020a85d6bd4a43511045e1dea7b82f1039b367e6fca4b716d2062b6f8a801a09fafe62a9\
         c51a38ed82537c0cfbaca67e301db4366bc7f6fb5eb6cffb6dff7efdbade3e1e9f4ea7e7d371bbed97f7cbd6\
         b6fb65df2ffbf56dbf3e9cffa586e9b245b1309e3e29768c470e8a03e33e3ac58971aea4b8736c41f1c038dc\
         299e187b8ae285b186416ceccb16093316668d84190b13013306b6828019039b9d8019031b938019031b8d80\
         1903eb2260c6c032089831b0e8044c0ccc27011303d322602a801909130b332761626149c0c4c0d620606260\
         73113031b069044c0c6c38011303eb49c09c81e52060cec06212306760d10898333017017306a62061cec2ac\
         93302f8411306760c4cb99d712f1f255fc997805f31a9d7885155b8678858a2d43bcc28b2d43bc228a2d43bc\
         228b2d43bca2175b867cc528b60c090b166646c2828539014b06b69280a5155b8680a58a2d43c0b2d8f88d80\
         65b1f145c0b2d8f841c0b2175b86806571c02601cb62e3370296c5c6d71f613fa9619229440e0000";
        let sikisik: Vec<u8> = (0..HEX.len() / 2)
            .map(|no| u8::from_str_radix(&HEX[2 * no..2 * no + 2], 16).unwrap())
            .collect();
        let beklenen: String = (0..60)
            .map(|no| {
                let sayi = no * 7919 % 1000;
                format!("[2026-12-29 10:{no:02}:00] production.ERROR: odeme {sayi} reddedildi\n")
            })
            .collect();
        assert_eq!(String::from_utf8(ac(&sikisik).unwrap()).unwrap(), beklenen);

        // Nereden kesilirse kesilsin yarımdır
        for son in 0..sikisik.len() {
            assert_eq!(hatasi(ac(&sikisik[..son])), AciciHatasi::Yarim, "{son}");
        }
        // Hangi baytı bozulursa bozulsun ya hata verir ya da (başlığın kullanılmayan alanları)
        // aynı metni; yanlış metin vermez
        for yer in 0..sikisik.len() {
            for bozan in [1, 0x10, 0x80, 0xff] {
                let mut bozuk = sikisik.clone();
                bozuk[yer] ^= bozan;
                if let Ok(acik) = ac(&bozuk) {
                    assert!(acik == beklenen.as_bytes(), "{yer}");
                }
            }
        }
    }

    #[test]
    fn rastgele_kodlar_acilir() {
        for tohum in 1..=60_u64 {
            let mut rastgele = rastgele_uret(tohum);
            let (mut sikisik, mut beklenen) = (Vec::new(), Vec::new());
            // Art arda üyeler; sonda sıfırlar olabilir
            for _ in 0..1 + rastgele(3) {
                let (deflate, acik) = rastgele_deflate(1 + rastgele(8), &mut rastgele);
                sikisik.extend(gzip(&deflate, &acik));
                beklenen.extend(acik);
            }
            sikisik.extend(vec![0; rastgele(20)]);
            assert!(ac(&sikisik).unwrap() == beklenen, "{tohum}");

            // Herhangi bir yere gidilebilir
            let mut acici = Acici::gzip(Cursor::new(&sikisik));
            for _ in 0..12 {
                let yer = rastgele(beklenen.len() + 1);
                assert_eq!(acici.seek(SeekFrom::Start(yer as u64)).unwrap(), yer as u64);
                let mut parca = vec![0; rastgele(300_000).min(beklenen.len() - yer)];
                acici.read_exact(&mut parca).unwrap();
                assert!(parca == beklenen[yer..yer + parca.len()], "{tohum}: {yer}");
            }
        }
    }

    #[test]
    fn gzip_basligi() {
        let (deflate, acik) = rastgele_deflate(2, &mut rastgele_uret(7));
        let duz = gzip(&deflate, &acik);
        // Ek alan, dosya adı, açıklama ve başlığın CRC'si
        let mut uzun = duz[..10].to_vec();
        uzun[3] = 2 | 4 | 8 | 16;
        uzun.extend(b"\x03\0abclaravel.log\0not\0zz");
        uzun.extend(&duz[10..]);
        assert!(ac(&uzun).unwrap() == acik);
        // Ardında gzip olmayan veri, bilinmeyen bayrak
        assert_eq!(
            hatasi(ac(&[&duz[..], b"abcdefghijkl"].concat())),
            AciciHatasi::Bozuk
        );
        uzun[3] = 0x20;
        assert_eq!(hatasi(ac(&uzun)), AciciHatasi::Bozuk);
        assert!(ac(&gzip(&[3, 0], b"")).unwrap().is_empty());
        // Hata yeniden sorulunca da hatadır, veri sürmez
        let mut acici = Acici::gzip(&duz[..duz.len() - 1]);
        for _ in 0..3 {
            assert!(acici.read_to_end(&mut Vec::new()).is_err());
        }
    }

    #[test]
    fn bozuk_kod_boylari_reddedilir() {
        let mut huffman = Huffman::new();
        for (boylar, olur) in [
            (&[1, 1][..], true),
            (&[2, 1, 3, 3], true),
            (&[1], true),
            (&[0, 0], true),
            (&[1, 1, 1], false),
            (&[2, 2, 2], false),
            (&[2], false),
        ] {
            assert_eq!(
                huffman.kur(boylar, uzaklik_simgesi).is_ok(),
                olur,
                "{boylar:?}"
            );
        }
        // Tek kodun kullanılmayan yarısı
        huffman.kur(&[1], uzaklik_simgesi).unwrap();
        assert_eq!(tur(huffman.bul(1)), YOK);
    }

    struct ZipDosyasi<'a> {
        ad: &'a str,
        yontem: u16,
        bayrak: u16,
        sikisik: &'a [u8],
        acik: &'a [u8],
    }

    fn zip(dosyalar: &[ZipDosyasi<'_>], zip64: bool) -> Vec<u8> {
        let (mut zip, mut dizin) = (Vec::new(), Vec::new());
        let iki = |sayi: usize| (sayi as u16).to_le_bytes();
        let dort = |sayi: usize| (sayi as u32).to_le_bytes();
        for dosya in dosyalar {
            let yer = zip.len();
            // Tarih 2026-12-29 10:00:02
            let ortak = [
                &iki(20)[..],
                &iki(dosya.bayrak.into()),
                &iki(dosya.yontem.into()),
                &iki(10 << 11 | 1),
                &iki(46 << 9 | 12 << 5 | 29),
                &yavas_crc(dosya.acik).to_le_bytes(),
            ]
            .concat();
            let boylar = [dort(dosya.sikisik.len()), dort(dosya.acik.len())].concat();
            zip.extend(b"PK\x03\x04");
            // Boylar verinin ardına yazılmış olabilir: yalnızca dizindekilere güvenilir
            zip.extend([&ortak[..], &[0; 8], &iki(dosya.ad.len()), &iki(5)].concat());
            zip.extend([dosya.ad.as_bytes(), b"\x09\x00\x01\x00z", dosya.sikisik].concat());
            let ek = [
                &iki(9)[..],
                &iki(1),
                b"z",
                &iki(1),
                &iki(24),
                &(dosya.acik.len() as u64).to_le_bytes(),
                &(dosya.sikisik.len() as u64).to_le_bytes(),
                &(yer as u64).to_le_bytes(),
            ]
            .concat();
            let (boylar, yer, ek) = if zip64 {
                (vec![0xff; 8], [0xff; 4], &ek[..])
            } else {
                (boylar, dort(yer), &[][..])
            };
            dizin.extend([b"PK\x01\x02", &iki(20)[..], &ortak, &boylar].concat());
            dizin.extend([iki(dosya.ad.len()), iki(ek.len())].concat());
            dizin.extend([&[0; 10][..], &yer, dosya.ad.as_bytes(), ek].concat());
        }
        let yer = zip.len();
        zip.extend(&dizin);
        if zip64 {
            let son = zip.len() as u64;
            zip.extend([&b"PK\x06\x06"[..], &[0; 36]].concat());
            zip.extend((dizin.len() as u64).to_le_bytes());
            zip.extend((yer as u64).to_le_bytes());
            zip.extend([&b"PK\x06\x07"[..], &[0; 4], &son.to_le_bytes(), &[0; 4]].concat());
        }
        zip.extend([&b"PK\x05\x06"[..], &[0; 8], &dort(dizin.len()), &dort(yer)].concat());
        zip.extend(b"\x03\0not");
        zip
    }

    type TekUye<'a> = (Acici<Cursor<&'a [u8]>>, Option<DateTime>);

    fn tek_uye(zip: &[u8]) -> io::Result<TekUye<'_>> {
        let mut zip = Cursor::new(zip);
        let uyeler = uyeler(&mut zip)?;
        let [uye] = &uyeler[..] else {
            return Err(AciciHatasi::DosyaSayisi(uyeler.len()).into());
        };
        let (girdi, _) = uye_verisi(&mut zip, uye)?;
        Ok((Acici::zip(zip, girdi)?, uye.tarih))
    }

    fn zip_ac(zip: &[u8]) -> io::Result<Vec<u8>> {
        let mut acik = Vec::new();
        tek_uye(zip)?.0.read_to_end(&mut acik)?;
        Ok(acik)
    }

    #[test]
    fn tek_dosyali_zip_acilir() {
        let (deflate, acik) = rastgele_deflate(4, &mut rastgele_uret(11));
        let dosya = |ad, yontem, bayrak| ZipDosyasi {
            ad,
            yontem,
            bayrak,
            sikisik: if yontem == 0 { &acik } else { &deflate },
            acik: &acik,
        };
        let klasor = |ad| ZipDosyasi {
            ad,
            yontem: 0,
            bayrak: 0,
            sikisik: b"",
            acik: b"",
        };
        for zip64 in [false, true] {
            for yontem in [0, 8] {
                let icerik = [
                    klasor("log/"),
                    dosya("log/a.log", yontem, 8),
                    klasor("__MACOSX/a"),
                ];
                let zip = zip(&icerik, zip64);
                assert!(zip_ac(&zip).unwrap() == acik, "{zip64} {yontem}");
                let (mut acici, tarih) = tek_uye(&zip).unwrap();
                assert_eq!(tarih, Some(DateTime::from_record("2026-12-29 10:00:02")));
                for yer in [acik.len(), 0, acik.len() / 2] {
                    acici.seek(SeekFrom::Start(yer as u64)).unwrap();
                    let mut kalan = Vec::new();
                    acici.read_to_end(&mut kalan).unwrap();
                    assert!(kalan == acik[yer..], "{yer}");
                }
                for son in (0..zip.len()).step_by(37) {
                    assert!(zip_ac(&zip[..son]).is_err(), "{son}");
                }
            }
        }
        for (icerik, beklenen) in [
            (vec![klasor("log/")], AciciHatasi::DosyaSayisi(0)),
            (
                vec![dosya("a.log", 8, 0), dosya("b.log", 0, 0)],
                AciciHatasi::DosyaSayisi(2),
            ),
            (vec![dosya("a.log", 8, 1)], AciciHatasi::Sifreli),
            (vec![dosya("a.log", 14, 0)], AciciHatasi::Yontem(14)),
        ] {
            assert_eq!(hatasi(zip_ac(&zip(&icerik, false))), beklenen);
        }
        // Hangi baytı bozulursa bozulsun yanlış metin çıkmaz, program çökmez
        let kucuk = ZipDosyasi {
            ad: "a",
            yontem: 0,
            bayrak: 0,
            sikisik: b"kisa bir log",
            acik: b"kisa bir log",
        };
        for zip64 in [false, true] {
            let zip = zip(std::slice::from_ref(&kucuk), zip64);
            for yer in 0..zip.len() {
                for bozan in [1, 0x80, 0xff] {
                    let mut bozuk = zip.clone();
                    bozuk[yer] ^= bozan;
                    if let Ok(acik) = zip_ac(&bozuk) {
                        assert_eq!(acik, b"kisa bir log", "{yer}");
                    }
                }
            }
        }
    }

    #[test]
    fn boru_ilk_baytlarindan_taninir() {
        let oku = |veri: &[u8]| {
            let mut okunan = Vec::new();
            borudan(Box::new(Cursor::new(veri.to_vec())))
                .and_then(|mut akis| akis.read_to_end(&mut okunan))
                .map(|_| okunan)
        };
        let (deflate, acik) = rastgele_deflate(2, &mut rastgele_uret(3));
        assert!(oku(&gzip(&deflate, &acik)).unwrap() == acik);
        for duz in [
            &b""[..],
            b"a",
            b"\x1f\x8b",
            b"[2026-10-24 10:00:00] a.INFO: b\n",
        ] {
            assert_eq!(oku(duz).unwrap(), duz);
        }
    }
}
