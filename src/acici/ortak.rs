//! xz, bzip2 ve zstd açıcılarının ortak kısmı: girdinin baytları, açılan verinin penceresi ve
//! okuma arayüzü. Her biçim yalnızca sıradaki parçayı açmayı bilir (`Cozucu`).

use std::io::{self, BufRead, Read, Seek, SeekFrom};

use super::{AciciHatasi, bas_oku, crc32, git, hata_nedeni};
use crate::TAMPON;

/// Bundan geriye bakan bir kopya açılmaz: `xz -9` 64, `zstd --long` 128 MB kullanır.
pub const EN_BUYUK_PENCERE: usize = 128 << 20;
/// Kopyalar 16'şar bayt yazılır, sonuncusu taşabilir (`geriden_kopyala`).
const PAY: usize = 16;

/// Sıkıştırılmış veri, bayt bayt.
pub struct Baytlar<R> {
    kaynak: R,
    tampon: Box<[u8]>,
    yer: usize,
    son: usize,
}

impl<R: Read> Baytlar<R> {
    fn new(kaynak: R) -> Self {
        Baytlar {
            kaynak,
            tampon: vec![0; TAMPON].into(),
            yer: 0,
            son: 0,
        }
    }

    /// Kaynakta okunacak bayt kalmadı mı?
    pub fn bitti_mi(&mut self) -> io::Result<bool> {
        if self.yer == self.son {
            (self.yer, self.son) = (0, 0);
            self.son = bas_oku(&mut self.kaynak, &mut self.tampon)?;
        }
        Ok(self.yer == self.son)
    }

    pub fn bayt(&mut self) -> io::Result<u8> {
        if self.bitti_mi()? {
            return Err(AciciHatasi::Yarim.into());
        }
        self.yer += 1;
        Ok(self.tampon[self.yer - 1])
    }

    pub fn doldur(&mut self, hedef: &mut [u8]) -> io::Result<()> {
        let mut dolu = 0;
        while dolu < hedef.len() {
            if self.bitti_mi()? {
                return Err(AciciHatasi::Yarim.into());
            }
            let adet = (self.son - self.yer).min(hedef.len() - dolu);
            hedef[dolu..dolu + adet].copy_from_slice(&self.tampon[self.yer..self.yer + adet]);
            self.yer += adet;
            dolu += adet;
        }
        Ok(())
    }

    pub fn dizi<const BOY: usize>(&mut self) -> io::Result<[u8; BOY]> {
        let mut dizi = [0; BOY];
        self.doldur(&mut dizi)?;
        Ok(dizi)
    }
}

/// Açılmış veri: verilmiş son `pencere` bayt ve sıradaki parça.
///
/// Tampon gerektikçe büyür: 64 MB'lık bir pencere yazan küçük bir dosya o kadar yer tutmaz. Dolunca
/// son pencere başa kaydırılır; bu en az pencerenin yarısı kadar yeni veride bir olur.
#[derive(Default)]
pub struct Cikti {
    pub veri: Vec<u8>,
    /// `[..bas]` verildi, `[bas..son]` sırada.
    bas: usize,
    pub son: usize,
    /// Kopyalar bundan öncesine bakamaz: orası başka bir akışındır.
    pub taban: usize,
    pub pencere: usize,
}

impl Cikti {
    /// `adet` yeni bayta yer açar. Önceki baytların hepsi verilmiş olmalıdır.
    pub fn yer_ac(&mut self, adet: usize) {
        debug_assert_eq!(self.bas, self.son);
        if self.son >= self.pencere + (self.pencere / 2).max(2 * TAMPON) {
            let kayan = self.son - self.pencere;
            self.veri.copy_within(kayan..self.son, 0);
            self.taban = self.taban.saturating_sub(kayan);
            self.son = self.pencere;
            self.bas = self.son;
        }
        let gereken = self.son + adet + PAY;
        if gereken > self.veri.len() {
            let en_cok = self.pencere + (self.pencere / 2).max(2 * TAMPON) + adet + PAY;
            let yeni = gereken.max((2 * self.veri.len()).min(en_cok));
            self.veri.reserve_exact(yeni - self.veri.len());
            self.veri.resize(yeni, 0);
        }
    }

    pub fn ekle(&mut self, baytlar: &[u8]) {
        self.veri[self.son..self.son + baytlar.len()].copy_from_slice(baytlar);
        self.son += baytlar.len();
    }

    /// Yeni bir akış başlıyor.
    pub fn yeni_akis(&mut self, pencere: usize) {
        self.pencere = pencere;
        self.taban = self.son;
    }

    /// Bir kopya en fazla bu kadar geriye bakabilir.
    #[inline]
    pub fn gecmis(&self) -> usize {
        (self.son - self.taban).min(self.pencere)
    }
}

/// Bir sıkıştırma biçimi. `Default`: verinin başı.
pub trait Cozucu: Default {
    /// Sıradaki parçayı `cikti`ya açar. Hiçbir şey eklememesi verinin bittiği anlamına gelmez;
    /// veri bittiyse false.
    fn coz<R: Read>(&mut self, girdi: &mut Baytlar<R>, cikti: &mut Cikti) -> io::Result<bool>;
}

/// Bir biçimin okuma arayüzü; `Acici` gibi.
pub struct Acik<C, R> {
    girdi: Baytlar<R>,
    cozucu: C,
    cikti: Cikti,
    konum: u64,
    /// Zip'in dizininde yazan CRC ve boy.
    beklenen: Option<(u32, u64)>,
    crc: u32,
    hata: Option<AciciHatasi>,
    bitti: bool,
}

impl<C: Cozucu, R: Read> Acik<C, R> {
    pub fn new(kaynak: R, beklenen: Option<(u32, u64)>) -> Self {
        Acik {
            girdi: Baytlar::new(kaynak),
            cozucu: C::default(),
            cikti: Cikti::default(),
            konum: 0,
            beklenen,
            crc: 0,
            hata: None,
            bitti: false,
        }
    }

    #[cold]
    fn sonraki_parca(&mut self) -> io::Result<()> {
        if let Some(hata) = self.hata {
            return Err(hata.into());
        }
        while self.cikti.bas == self.cikti.son && !self.bitti {
            self.bitti = !self.cozucu.coz(&mut self.girdi, &mut self.cikti)?;
        }
        if let Some((crc, boy)) = self.beklenen {
            let yeni = &self.cikti.veri[self.cikti.bas..self.cikti.son];
            self.crc = crc32(self.crc, yeni);
            let okunan = self.konum + yeni.len() as u64;
            if okunan > boy || (self.bitti && (okunan, self.crc) != (boy, crc)) {
                return Err(AciciHatasi::Bozuk.into());
            }
        }
        Ok(())
    }
}

impl<C: Cozucu, R: Read> BufRead for Acik<C, R> {
    #[inline]
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.cikti.bas == self.cikti.son
            && !self.bitti
            && let Err(hata) = self.sonraki_parca()
        {
            // Yeniden çağrılırsa bozuk yerin ardından sürmesin; yarım açılan parça verilmez
            self.hata = hata_nedeni(&hata);
            self.cikti.son = self.cikti.bas;
            return Err(hata);
        }
        Ok(&self.cikti.veri[self.cikti.bas..self.cikti.son])
    }

    #[inline]
    fn consume(&mut self, adet: usize) {
        let adet = adet.min(self.cikti.son - self.cikti.bas);
        self.cikti.bas += adet;
        self.konum += adet as u64;
    }
}

impl<C: Cozucu, R: Read> Read for Acik<C, R> {
    fn read(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
        let adet = {
            let hazir = self.fill_buf()?;
            let adet = hazir.len().min(hedef.len());
            hedef[..adet].copy_from_slice(&hazir[..adet]);
            adet
        };
        self.consume(adet);
        Ok(adet)
    }
}

impl<C: Cozucu, R: Read + Seek> Seek for Acik<C, R> {
    fn seek(&mut self, yer: SeekFrom) -> io::Result<u64> {
        git(self, yer)
    }
}

impl<C: Cozucu, R: Read + Seek> super::Sarilan for Acik<C, R> {
    fn konum(&self) -> u64 {
        self.konum
    }

    fn geri(&mut self, adet: usize) -> bool {
        // Zip'in CRC'si baştan sona sırayla hesaplanır, geri verilen baytlar ona yeniden girmez
        let olur = adet <= self.cikti.bas;
        if olur {
            self.cikti.bas -= adet;
            self.konum -= adet as u64;
        }
        olur
    }

    fn bastan(&mut self) -> io::Result<()> {
        self.girdi.kaynak.seek(SeekFrom::Start(0))?;
        (self.girdi.yer, self.girdi.son) = (0, 0);
        self.cozucu = C::default();
        (self.cikti.bas, self.cikti.son, self.cikti.taban) = (0, 0, 0);
        (self.konum, self.crc, self.bitti, self.hata) = (0, 0, false, None);
        Ok(())
    }
}
