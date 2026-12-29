//! `.xz` dosyaları (The .xz File Format, 1.2.1): bir ya da birkaç akış, her biri bloklar, blokların
//! dizini ve bir son.
//!
//! Blokların içi LZMA2'dir: en fazla 2 MB açılan parçalar. Bir LZMA parçasındaki her karar (sıradaki
//! bir bayt mı bir kopya mı, baytın bitleri, kopyanın boyu ve uzaklığı) bir aralık koduyla
//! yazılmış bir bittir; olasılıklar, benzer yerlerdeki önceki bitlerden öğrenilir.
//!
//! Her bloğun ve dizinin denetim toplamı tutmalıdır. Loglarda kullanılmayan süzgeçler (BCJ, delta)
//! desteklenmez.

use std::io::{self, Read};

use super::ortak::{Baytlar, Cikti, Cozucu, EN_BUYUK_PENCERE};
use super::{AciciHatasi, crc32, geriden_kopyala};

pub const BASI: [u8; 6] = *b"\xfd7zXZ\0";
const SONU: [u8; 2] = *b"YZ";
const LZMA2: u64 = 0x21;

#[derive(Default)]
pub struct Xz {
    asama: Asama,
    /// Akışın denetim türü.
    denetim: u8,
    blok: Blok,
    dizin: Dizin,
    lzma: Lzma,
    /// Okunmakta olan parçanın sıkışık hali.
    parca: Vec<u8>,
}

#[derive(Default, Clone, Copy)]
enum Asama {
    #[default]
    AkisBasi,
    /// Akışın ilk altı baytı okundu.
    AkisBasliyor,
    BlokBasi,
    Parca,
}

/// Okunmakta olan blok.
#[derive(Default)]
struct Blok {
    baslik: u64,
    sikisik: u64,
    boy: u64,
    /// Başlığında yazıyorsa sıkışık ve açılmış boyu.
    yazan: [Option<u64>; 2],
    toplam: Toplam,
    /// Sözlük sıfırlandığından beri açılan.
    konum: usize,
    /// Sözlük sıfırlanmadan, özellikler ve durum verilmeden LZMA parçası olamaz.
    sozluk_gerekir: bool,
    ozellik_gerekir: bool,
    /// Başlığında yazan sözlük saklanandan büyük.
    buyuk_sozluk: bool,
}

/// Blokların boyları: akışın dizininde de aynıları yazmalıdır.
#[derive(Default, PartialEq, Eq)]
struct Dizin {
    adet: u64,
    /// Boyların sırayla CRC'si: bloklar ne kadar çok olursa olsun yer tutmaz.
    ozet: u32,
}

impl Dizin {
    fn ekle(&mut self, sikisik: u64, boy: u64) {
        self.adet += 1;
        self.ozet = crc32(self.ozet, &sikisik.to_le_bytes());
        self.ozet = crc32(self.ozet, &boy.to_le_bytes());
    }
}

impl Cozucu for Xz {
    fn coz<R: Read>(&mut self, girdi: &mut Baytlar<R>, cikti: &mut Cikti) -> io::Result<bool> {
        match self.asama {
            Asama::AkisBasi | Asama::AkisBasliyor => {
                if matches!(self.asama, Asama::AkisBasi) && girdi.dizi()? != BASI {
                    return Err(AciciHatasi::Bozuk.into());
                }
                self.akis_basi(girdi)?;
                self.asama = Asama::BlokBasi;
            }
            Asama::BlokBasi => {
                let boy = girdi.bayt()?;
                if boy == 0 {
                    self.akis_sonu(girdi)?;
                    self.asama = Asama::AkisBasliyor;
                    return sonraki_akisa_gec(girdi);
                }
                self.blok_basi(boy, girdi, cikti)?;
                self.asama = Asama::Parca;
            }
            Asama::Parca => {
                if !self.parca(girdi, cikti)? {
                    self.blok_sonu(girdi)?;
                    self.asama = Asama::BlokBasi;
                }
            }
        }
        Ok(true)
    }
}

/// Akışlar art arda eklenebilir; aralarında dördün katı kadar sıfır olabilir. Sonraki akışın ilk altı
/// baytını okur; başka akış yoksa false.
fn sonraki_akisa_gec<R: Read>(girdi: &mut Baytlar<R>) -> io::Result<bool> {
    while !girdi.bitti_mi()? {
        let ilk = girdi.bayt()?;
        if ilk != 0 {
            if ilk != BASI[0] || girdi.dizi::<5>()? != BASI[1..] {
                return Err(AciciHatasi::Bozuk.into());
            }
            return Ok(true);
        }
        if girdi.dizi::<3>()? != [0; 3] {
            return Err(AciciHatasi::Bozuk.into());
        }
    }
    Ok(false)
}

fn dort(baytlar: &[u8]) -> u32 {
    u32::from_le_bytes(baytlar.try_into().expect("dört bayt"))
}

/// Yedişer bitle, küçük basamağı önde yazılmış bir sayı.
fn uzun_sayi(mut bayt: impl FnMut() -> io::Result<u8>) -> io::Result<u64> {
    let mut sayi = 0;
    for no in 0..9 {
        let okunan = bayt()?;
        sayi |= u64::from(okunan & 0x7f) << (7 * no);
        if okunan & 0x80 == 0 {
            // Gereksiz uzun yazılamaz
            if okunan == 0 && no > 0 {
                break;
            }
            return Ok(sayi);
        }
    }
    Err(AciciHatasi::Bozuk.into())
}

impl Xz {
    fn akis_basi<R: Read>(&mut self, girdi: &mut Baytlar<R>) -> io::Result<()> {
        let baslik = girdi.dizi::<6>()?;
        if baslik[0] != 0 || baslik[1] > 0xf || crc32(0, &baslik[..2]) != dort(&baslik[2..]) {
            return Err(AciciHatasi::Bozuk.into());
        }
        self.denetim = baslik[1];
        self.dizin = Dizin::default();
        match self.denetim {
            0 | 1 | 4 | 10 => Ok(()),
            _ => Err(AciciHatasi::Desteklenmez.into()),
        }
    }

    fn blok_basi<R: Read>(
        &mut self,
        boy: u8,
        girdi: &mut Baytlar<R>,
        cikti: &mut Cikti,
    ) -> io::Result<()> {
        let boy = (usize::from(boy) + 1) * 4;
        let mut baslik = vec![0; boy];
        baslik[0] = (boy / 4 - 1) as u8;
        girdi.doldur(&mut baslik[1..])?;
        let (baslik, crc) = baslik.split_at(boy - 4);
        if crc32(0, baslik) != dort(crc) {
            return Err(AciciHatasi::Bozuk.into());
        }
        let bayraklar = baslik[1];
        let mut kalan = baslik[2..].iter().copied();
        let mut bayt = || kalan.next().ok_or_else(|| AciciHatasi::Bozuk.into());
        let mut yazan = [None; 2];
        for (no, yazan) in yazan.iter_mut().enumerate() {
            if bayraklar & 0x40 << no != 0 {
                *yazan = Some(uzun_sayi(&mut bayt)?);
            }
        }
        // Tek süzgeç: LZMA2
        if bayraklar & 0x3f != 0 || uzun_sayi(&mut bayt)? != LZMA2 {
            return Err(AciciHatasi::Desteklenmez.into());
        }
        let ozellik_boyu = uzun_sayi(&mut bayt)?;
        let sozluk = sozluk_boyu(bayt()?).filter(|_| ozellik_boyu == 1);
        let Some(sozluk) = sozluk.filter(|_| kalan.all(|bayt| bayt == 0)) else {
            return Err(AciciHatasi::Bozuk.into());
        };
        let pencere =
            usize::try_from(sozluk).map_or(EN_BUYUK_PENCERE, |boy| boy.min(EN_BUYUK_PENCERE));
        cikti.yeni_akis(pencere);
        self.blok = Blok {
            baslik: boy as u64,
            yazan,
            toplam: Toplam::new(self.denetim),
            sozluk_gerekir: true,
            ozellik_gerekir: true,
            buyuk_sozluk: sozluk > pencere as u64,
            ..Blok::default()
        };
        Ok(())
    }

    /// Bloğun sıradaki LZMA2 parçası; blok bittiyse false.
    fn parca<R: Read>(&mut self, girdi: &mut Baytlar<R>, cikti: &mut Cikti) -> io::Result<bool> {
        let tur = girdi.bayt()?;
        self.blok.sikisik += 1;
        if tur == 0 {
            return Ok(false);
        }
        let bozuk = || io::Error::from(AciciHatasi::Bozuk);
        if tur >= 0xe0 || tur == 1 {
            self.blok.sozluk_gerekir = false;
            self.blok.ozellik_gerekir = true;
            self.blok.konum = 0;
            cikti.taban = cikti.son;
        } else if self.blok.sozluk_gerekir {
            return Err(bozuk());
        }
        let boy = girdi.dizi::<2>()?;
        let boy = usize::from(u16::from_be_bytes(boy)) + 1;
        self.blok.sikisik += 2;
        let onceki;
        if tur < 0x80 {
            if tur > 2 {
                return Err(bozuk());
            }
            cikti.yer_ac(boy);
            onceki = cikti.son;
            girdi.doldur(&mut cikti.veri[onceki..onceki + boy])?;
            cikti.son += boy;
            self.blok.sikisik += boy as u64;
        } else {
            let boy = boy + (usize::from(tur & 0x1f) << 16);
            let sikisik = usize::from(u16::from_be_bytes(girdi.dizi()?)) + 1;
            self.blok.sikisik += 2 + sikisik as u64;
            if tur >= 0xc0 {
                self.lzma.ozellikler(girdi.bayt()?)?;
                self.blok.sikisik += 1;
                self.blok.ozellik_gerekir = false;
            } else if self.blok.ozellik_gerekir {
                return Err(bozuk());
            }
            if tur >= 0xa0 {
                self.lzma.sifirla();
            }
            self.parca.resize(sikisik, 0);
            girdi.doldur(&mut self.parca)?;
            cikti.yer_ac(boy);
            onceki = cikti.son;
            (self.lzma.coz(&self.parca, cikti, self.blok.konum, boy)).map_err(
                |hata| match hata {
                    LzmaHatasi::UzakKopya if self.blok.buyuk_sozluk => AciciHatasi::BuyukPencere,
                    _ => AciciHatasi::Bozuk,
                },
            )?;
        }
        let yeni = &cikti.veri[onceki..cikti.son];
        self.blok.konum += yeni.len();
        self.blok.boy += yeni.len() as u64;
        self.blok.toplam.ekle(yeni);
        Ok(true)
    }

    fn blok_sonu<R: Read>(&mut self, girdi: &mut Baytlar<R>) -> io::Result<()> {
        let blok = std::mem::take(&mut self.blok);
        for _ in 0..blok.sikisik.wrapping_neg() % 4 {
            if girdi.bayt()? != 0 {
                return Err(AciciHatasi::Bozuk.into());
            }
        }
        let toplam = blok.toplam.bitir();
        let mut yazan = [0; 32];
        girdi.doldur(&mut yazan[..toplam.len()])?;
        let boylar = [blok.sikisik, blok.boy];
        let boylar_tutar = (blok.yazan.iter().zip(boylar))
            .all(|(yazan, boy)| yazan.is_none_or(|yazan| yazan == boy));
        if yazan[..toplam.len()] != toplam || !boylar_tutar {
            return Err(AciciHatasi::Bozuk.into());
        }
        self.dizin
            .ekle(blok.baslik + blok.sikisik + toplam.len() as u64, blok.boy);
        Ok(())
    }

    /// Blokların dizini ve akışın sonu. Dizinin sıfır olan ilk baytı okunmuştur.
    fn akis_sonu<R: Read>(&mut self, girdi: &mut Baytlar<R>) -> io::Result<()> {
        let bozuk = || io::Error::from(AciciHatasi::Bozuk);
        let (mut crc, mut boy) = (crc32(0, &[0]), 1_u64);
        let mut bayt = || {
            let okunan = girdi.bayt()?;
            crc = crc32(crc, &[okunan]);
            boy += 1;
            Ok(okunan)
        };
        let adet = uzun_sayi(&mut bayt)?;
        if adet != self.dizin.adet {
            return Err(bozuk());
        }
        let mut dizin = Dizin::default();
        for _ in 0..adet {
            dizin.ekle(uzun_sayi(&mut bayt)?, uzun_sayi(&mut bayt)?);
        }
        while boy % 4 != 0 {
            let okunan = girdi.bayt()?;
            crc = crc32(crc, &[okunan]);
            boy += 1;
            if okunan != 0 {
                return Err(bozuk());
            }
        }
        if dizin != self.dizin || dort(&girdi.dizi::<4>()?) != crc {
            return Err(bozuk());
        }
        let son = girdi.dizi::<12>()?;
        let dizin_boyu = (u64::from(dort(&son[4..8])) + 1) * 4;
        if dort(&son[..4]) != crc32(0, &son[4..10])
            || dizin_boyu != boy + 4
            || son[8..10] != [0, self.denetim]
            || son[10..] != SONU
        {
            return Err(bozuk());
        }
        Ok(())
    }
}

fn sozluk_boyu(kod: u8) -> Option<u64> {
    match kod {
        0..40 => Some(u64::from(2 | kod & 1) << (kod / 2 + 11)),
        40 => Some(u64::from(u32::MAX)),
        _ => None,
    }
}

/// Bir bloğun denetim toplamı.
#[derive(Default)]
enum Toplam {
    #[default]
    Yok,
    Crc32(u32),
    Crc64(u64),
    Sha256(Box<Sha256>),
}

impl Toplam {
    fn new(tur: u8) -> Toplam {
        match tur {
            1 => Toplam::Crc32(0),
            4 => Toplam::Crc64(0),
            10 => Toplam::Sha256(Box::default()),
            _ => Toplam::Yok,
        }
    }

    fn ekle(&mut self, veri: &[u8]) {
        match self {
            Toplam::Yok => {}
            Toplam::Crc32(crc) => *crc = crc32(*crc, veri),
            Toplam::Crc64(crc) => *crc = crc64(*crc, veri),
            Toplam::Sha256(sha) => sha.ekle(veri),
        }
    }

    fn bitir(self) -> Vec<u8> {
        match self {
            Toplam::Yok => Vec::new(),
            Toplam::Crc32(crc) => crc.to_le_bytes().into(),
            Toplam::Crc64(crc) => crc.to_le_bytes().into(),
            Toplam::Sha256(mut sha) => sha.bitir().into(),
        }
    }
}

/// CRC-64 (ECMA-182), `crc32` gibi sekizer bayt.
fn crc64(crc: u64, veri: &[u8]) -> u64 {
    static TABLOLAR: [[u64; 256]; 8] = {
        let mut tablolar = [[0; 256]; 8];
        let mut sira = 0;
        while sira < 8 * 256 {
            let (no, bayt) = (sira / 256, sira % 256);
            tablolar[no][bayt] = if no == 0 {
                let mut crc = bayt as u64;
                let mut bit = 0;
                while bit < 8 {
                    crc = crc >> 1 ^ (0xc96c_5795_d787_0f42 & (crc & 1).wrapping_neg());
                    bit += 1;
                }
                crc
            } else {
                let onceki = tablolar[no - 1][bayt];
                onceki >> 8 ^ tablolar[0][(onceki & 0xff) as usize]
            };
            sira += 1;
        }
        tablolar
    };
    let mut crc = !crc;
    let (sekizler, kalan) = veri.as_chunks();
    for &sekiz in sekizler {
        let sayi = u64::from_le_bytes(sekiz) ^ crc;
        crc = (0..8).fold(0, |crc, no| {
            crc ^ TABLOLAR[7 - no][(sayi >> (8 * no)) as usize & 0xff]
        });
    }
    for &bayt in kalan {
        crc = crc >> 8 ^ TABLOLAR[0][(crc as u8 ^ bayt) as usize];
    }
    !crc
}

/// SHA-256 (FIPS 180-4).
struct Sha256 {
    durum: [u32; 8],
    tampon: [u8; 64],
    boy: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Sha256 {
            durum: [
                0x6a09_e667,
                0xbb67_ae85,
                0x3c6e_f372,
                0xa54f_f53a,
                0x510e_527f,
                0x9b05_688c,
                0x1f83_d9ab,
                0x5be0_cd19,
            ],
            tampon: [0; 64],
            boy: 0,
        }
    }
}

impl Sha256 {
    fn ekle(&mut self, mut veri: &[u8]) {
        while !veri.is_empty() {
            let dolu = (self.boy % 64) as usize;
            let adet = veri.len().min(64 - dolu);
            self.tampon[dolu..dolu + adet].copy_from_slice(&veri[..adet]);
            self.boy += adet as u64;
            veri = &veri[adet..];
            if dolu + adet == 64 {
                self.blok();
            }
        }
    }

    fn blok(&mut self) {
        const K: [u32; 64] = [
            0x428a_2f98,
            0x7137_4491,
            0xb5c0_fbcf,
            0xe9b5_dba5,
            0x3956_c25b,
            0x59f1_11f1,
            0x923f_82a4,
            0xab1c_5ed5,
            0xd807_aa98,
            0x1283_5b01,
            0x2431_85be,
            0x550c_7dc3,
            0x72be_5d74,
            0x80de_b1fe,
            0x9bdc_06a7,
            0xc19b_f174,
            0xe49b_69c1,
            0xefbe_4786,
            0x0fc1_9dc6,
            0x240c_a1cc,
            0x2de9_2c6f,
            0x4a74_84aa,
            0x5cb0_a9dc,
            0x76f9_88da,
            0x983e_5152,
            0xa831_c66d,
            0xb003_27c8,
            0xbf59_7fc7,
            0xc6e0_0bf3,
            0xd5a7_9147,
            0x06ca_6351,
            0x1429_2967,
            0x27b7_0a85,
            0x2e1b_2138,
            0x4d2c_6dfc,
            0x5338_0d13,
            0x650a_7354,
            0x766a_0abb,
            0x81c2_c92e,
            0x9272_2c85,
            0xa2bf_e8a1,
            0xa81a_664b,
            0xc24b_8b70,
            0xc76c_51a3,
            0xd192_e819,
            0xd699_0624,
            0xf40e_3585,
            0x106a_a070,
            0x19a4_c116,
            0x1e37_6c08,
            0x2748_774c,
            0x34b0_bcb5,
            0x391c_0cb3,
            0x4ed8_aa4a,
            0x5b9c_ca4f,
            0x682e_6ff3,
            0x748f_82ee,
            0x78a5_636f,
            0x84c8_7814,
            0x8cc7_0208,
            0x90be_fffa,
            0xa450_6ceb,
            0xbef9_a3f7,
            0xc671_78f2,
        ];
        let mut w = [0_u32; 64];
        for (no, dort) in self.tampon.as_chunks().0.iter().enumerate() {
            w[no] = u32::from_be_bytes(*dort);
        }
        for no in 16..64 {
            let (a, b) = (w[no - 15], w[no - 2]);
            w[no] = w[no - 16]
                .wrapping_add(a.rotate_right(7) ^ a.rotate_right(18) ^ a >> 3)
                .wrapping_add(w[no - 7])
                .wrapping_add(b.rotate_right(17) ^ b.rotate_right(19) ^ b >> 10);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.durum;
        for no in 0..64 {
            let bir = h
                .wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
                .wrapping_add(e & f ^ !e & g)
                .wrapping_add(K[no])
                .wrapping_add(w[no]);
            let iki = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22))
                .wrapping_add(a & b ^ a & c ^ b & c);
            (h, g, f, e, d, c, b, a) =
                (g, f, e, d.wrapping_add(bir), c, b, a, bir.wrapping_add(iki));
        }
        for (durum, yeni) in self.durum.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *durum = durum.wrapping_add(yeni);
        }
    }

    fn bitir(&mut self) -> [u8; 32] {
        let bit = self.boy * 8;
        self.ekle(&[0x80]);
        while self.boy % 64 != 56 {
            self.ekle(&[0]);
        }
        self.ekle(&bit.to_be_bytes());
        let mut ozet = [0; 32];
        for (dort, durum) in ozet.as_chunks_mut().0.iter_mut().zip(self.durum) {
            *dort = durum.to_be_bytes();
        }
        ozet
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LzmaHatasi {
    Bozuk,
    /// Bir kopya saklanan geçmişten uzağa bakıyor.
    UzakKopya,
}

/// Bir bitin sıfır olma olasılığı, 2048'de.
type Olasilik = u16;
const YARI: Olasilik = 1024;

/// Aralık çözücü: parçanın baytlarını, olasılıklarına göre bitlere çevirir.
struct Aralik<'a> {
    veri: &'a [u8],
    yer: usize,
    genislik: u32,
    kod: u32,
}

impl<'a> Aralik<'a> {
    fn new(veri: &'a [u8]) -> Option<Self> {
        let (bas, _) = veri.split_first_chunk::<5>()?;
        let kod = u32::from_be_bytes([bas[1], bas[2], bas[3], bas[4]]);
        (bas[0] == 0).then_some(Aralik {
            veri,
            yer: 5,
            genislik: u32::MAX,
            kod,
        })
    }

    /// Verinin sonundan sonrası sıfır okunur; `bitti_mi` bunu yakalar.
    #[inline(always)]
    fn tazele(&mut self) {
        if self.genislik < 1 << 24 {
            self.genislik <<= 8;
            let bayt = self.veri.get(self.yer).copied().unwrap_or(0);
            self.kod = self.kod << 8 | u32::from(bayt);
            self.yer += 1;
        }
    }

    #[inline(always)]
    fn bit(&mut self, olasilik: &mut Olasilik) -> u32 {
        self.tazele();
        let sinir = (self.genislik >> 11) * u32::from(*olasilik);
        if self.kod < sinir {
            self.genislik = sinir;
            *olasilik += (2048 - *olasilik) >> 5;
            0
        } else {
            self.genislik -= sinir;
            self.kod -= sinir;
            *olasilik -= *olasilik >> 5;
            1
        }
    }

    /// `BOY` = 2ⁿ: n bitlik bir sayı, en anlamlı biti önde.
    #[inline(always)]
    fn agac<const BOY: usize>(&mut self, agac: &mut [Olasilik; BOY]) -> usize {
        let mut yer = 1;
        while yer < BOY {
            yer = yer << 1 | self.bit(&mut agac[yer]) as usize;
        }
        yer - BOY
    }

    /// En anlamsız biti önde bir sayı.
    #[inline]
    fn ters_agac(&mut self, agac: &mut [Olasilik], bitler: u32) -> u32 {
        let (mut yer, mut sayi) = (1, 0);
        for no in 0..bitler {
            let bit = self.bit(&mut agac[yer]);
            yer = yer << 1 | bit as usize;
            sayi |= bit << no;
        }
        sayi
    }

    /// Olasılığı yarı yarıya olan bitler.
    #[inline]
    fn dogrudan(&mut self, bitler: u32) -> u32 {
        let mut sayi = 0;
        for _ in 0..bitler {
            self.tazele();
            self.genislik >>= 1;
            let bir = self.kod >= self.genislik;
            if bir {
                self.kod -= self.genislik;
            }
            sayi = sayi << 1 | u32::from(bir);
        }
        sayi
    }

    /// Parça tam sonunda mı bitti?
    fn bitti_mi(&mut self) -> bool {
        self.tazele();
        self.yer == self.veri.len() && self.kod == 0
    }
}

const KONUM_DURUMU: usize = 1 << 4;
const DURUM: usize = 12;

/// Kopyaların boyu: 2–273.
struct BoyKodu {
    uzun: Olasilik,
    cok_uzun: Olasilik,
    kisalar: [[Olasilik; 8]; KONUM_DURUMU],
    ortalar: [[Olasilik; 8]; KONUM_DURUMU],
    uzunlar: [Olasilik; 256],
}

impl BoyKodu {
    const YENI: BoyKodu = BoyKodu {
        uzun: YARI,
        cok_uzun: YARI,
        kisalar: [[YARI; 8]; KONUM_DURUMU],
        ortalar: [[YARI; 8]; KONUM_DURUMU],
        uzunlar: [YARI; 256],
    };

    #[inline]
    fn coz(&mut self, aralik: &mut Aralik<'_>, konum: usize) -> usize {
        if aralik.bit(&mut self.uzun) == 0 {
            2 + aralik.agac(&mut self.kisalar[konum])
        } else if aralik.bit(&mut self.cok_uzun) == 0 {
            10 + aralik.agac(&mut self.ortalar[konum])
        } else {
            18 + aralik.agac(&mut self.uzunlar)
        }
    }
}

/// LZMA'nın öğrenilen olasılıkları ve durumu; parçadan parçaya sürer.
struct Lzma {
    /// Bir baytın kodunu önceki baytın ve konumun kaç biti belirler.
    lc: u32,
    lp: u32,
    pb: u32,
    durum: usize,
    /// Son dört kopyanın uzaklığı, bir eksiği.
    uzakliklar: [u32; 4],
    kopya_mi: [[Olasilik; KONUM_DURUMU]; DURUM],
    yineleme_mi: [Olasilik; DURUM],
    yineleme0_degil: [Olasilik; DURUM],
    yineleme0_uzun: [[Olasilik; KONUM_DURUMU]; DURUM],
    yineleme1_degil: [Olasilik; DURUM],
    yineleme2_degil: [Olasilik; DURUM],
    uzaklik_kodu: [[Olasilik; 64]; 4],
    uzaklik_orta: [[Olasilik; 32]; 10],
    uzaklik_son: [Olasilik; 16],
    boylar: BoyKodu,
    yineleme_boylari: BoyKodu,
    baytlar: Vec<[Olasilik; 0x300]>,
}

impl Default for Lzma {
    fn default() -> Self {
        Lzma {
            lc: 0,
            lp: 0,
            pb: 0,
            durum: 0,
            uzakliklar: [0; 4],
            kopya_mi: [[YARI; KONUM_DURUMU]; DURUM],
            yineleme_mi: [YARI; DURUM],
            yineleme0_degil: [YARI; DURUM],
            yineleme0_uzun: [[YARI; KONUM_DURUMU]; DURUM],
            yineleme1_degil: [YARI; DURUM],
            yineleme2_degil: [YARI; DURUM],
            uzaklik_kodu: [[YARI; 64]; 4],
            uzaklik_orta: [[YARI; 32]; 10],
            uzaklik_son: [YARI; 16],
            boylar: BoyKodu::YENI,
            yineleme_boylari: BoyKodu::YENI,
            baytlar: Vec::new(),
        }
    }
}

impl Lzma {
    fn ozellikler(&mut self, bayt: u8) -> Result<(), AciciHatasi> {
        let (lc, lp, pb) = (bayt % 9, bayt / 9 % 5, bayt / 45);
        // LZMA2'de bir baytın kodu en fazla dört bitle seçilir
        if pb > 4 || lc + lp > 4 {
            return Err(AciciHatasi::Bozuk);
        }
        (self.lc, self.lp, self.pb) = (lc.into(), lp.into(), pb.into());
        Ok(())
    }

    fn sifirla(&mut self) {
        let mut baytlar = std::mem::take(&mut self.baytlar);
        baytlar.clear();
        baytlar.resize(1 << (self.lc + self.lp), [YARI; 0x300]);
        *self = Lzma {
            lc: self.lc,
            lp: self.lp,
            pb: self.pb,
            baytlar,
            ..Lzma::default()
        };
    }

    /// Bir parçayı açar: `boy` bayt, tam olarak. `ilk`: parçanın sözlüğün başından beri yeri.
    fn coz(
        &mut self,
        veri: &[u8],
        cikti: &mut Cikti,
        ilk: usize,
        boy: usize,
    ) -> Result<(), LzmaHatasi> {
        let mut aralik = Aralik::new(veri).ok_or(LzmaHatasi::Bozuk)?;
        let (basi, hedef) = (cikti.son, cikti.son + boy);
        while cikti.son < hedef {
            let konum = ilk + (cikti.son - basi);
            let konum_durumu = konum & ((1 << self.pb) - 1);
            if aralik.bit(&mut self.kopya_mi[self.durum][konum_durumu]) == 0 {
                self.bayt(&mut aralik, cikti, konum)?;
                continue;
            }
            let uzunluk = self.kopya(&mut aralik, konum_durumu)?;
            let uzaklik = self.uzakliklar[0] as usize + 1;
            if uzaklik > cikti.gecmis() {
                return Err(LzmaHatasi::UzakKopya);
            }
            if uzunluk > hedef - cikti.son {
                return Err(LzmaHatasi::Bozuk);
            }
            geriden_kopyala(&mut cikti.veri, cikti.son, uzaklik, uzunluk);
            cikti.son += uzunluk;
        }
        if aralik.bitti_mi() {
            Ok(())
        } else {
            Err(LzmaHatasi::Bozuk)
        }
    }

    #[inline(always)]
    fn bayt(
        &mut self,
        aralik: &mut Aralik<'_>,
        cikti: &mut Cikti,
        konum: usize,
    ) -> Result<(), LzmaHatasi> {
        let onceki = if konum == 0 {
            0
        } else {
            cikti.veri[cikti.son - 1]
        };
        let sira = (konum & ((1 << self.lp) - 1)) << self.lc | usize::from(onceki) >> (8 - self.lc);
        let agac = &mut self.baytlar[sira];
        let mut simge = 1;
        if self.durum >= 7 {
            // Bir kopyadan sonraki bayt, kopyanın sürseydi vereceği bayttan farklıdır
            let uzaklik = self.uzakliklar[0] as usize + 1;
            if uzaklik > cikti.gecmis() {
                return Err(LzmaHatasi::UzakKopya);
            }
            let mut eslesen = usize::from(cikti.veri[cikti.son - uzaklik]) << 1;
            let mut kayma = 0x100;
            while simge < 0x100 {
                let beklenen = eslesen & kayma;
                let bit = aralik.bit(&mut agac[kayma + beklenen + simge]) as usize;
                simge = simge << 1 | bit;
                if (beklenen != 0) != (bit != 0) {
                    kayma = 0;
                }
                eslesen <<= 1;
            }
        } else {
            while simge < 0x100 {
                simge = simge << 1 | aralik.bit(&mut agac[simge]) as usize;
            }
        }
        cikti.veri[cikti.son] = simge as u8;
        cikti.son += 1;
        self.durum = match self.durum {
            0..4 => 0,
            4..10 => self.durum - 3,
            _ => self.durum - 6,
        };
        Ok(())
    }

    /// Bir kopyanın boyu; uzaklığı `uzakliklar[0]`dır.
    #[inline]
    fn kopya(&mut self, aralik: &mut Aralik<'_>, konum: usize) -> Result<usize, LzmaHatasi> {
        let durum = self.durum;
        let bayttan_sonra = durum < 7;
        if aralik.bit(&mut self.yineleme_mi[durum]) == 0 {
            let uzunluk = self.boylar.coz(aralik, konum);
            let uzaklik = self.uzaklik(aralik, uzunluk);
            // LZMA'nın son işareti; LZMA2'de olmaz
            if uzaklik == u32::MAX {
                return Err(LzmaHatasi::Bozuk);
            }
            self.uzakliklar.copy_within(..3, 1);
            self.uzakliklar[0] = uzaklik;
            self.durum = if bayttan_sonra { 7 } else { 10 };
            return Ok(uzunluk);
        }
        if aralik.bit(&mut self.yineleme0_degil[durum]) == 0 {
            if aralik.bit(&mut self.yineleme0_uzun[durum][konum]) == 0 {
                self.durum = if bayttan_sonra { 9 } else { 11 };
                return Ok(1);
            }
        } else {
            let sira = if aralik.bit(&mut self.yineleme1_degil[durum]) == 0 {
                1
            } else {
                2 + aralik.bit(&mut self.yineleme2_degil[durum]) as usize
            };
            self.uzakliklar[..=sira].rotate_right(1);
        }
        self.durum = if bayttan_sonra { 8 } else { 11 };
        Ok(self.yineleme_boylari.coz(aralik, konum))
    }

    #[inline]
    fn uzaklik(&mut self, aralik: &mut Aralik<'_>, uzunluk: usize) -> u32 {
        let kod = aralik.agac(&mut self.uzaklik_kodu[(uzunluk - 2).min(3)]) as u32;
        if kod < 4 {
            return kod;
        }
        let bitler = kod / 2 - 1;
        let bas = (2 | kod & 1) << bitler;
        if kod < 14 {
            bas + aralik.ters_agac(&mut self.uzaklik_orta[kod as usize - 4], bitler)
        } else {
            let ust = aralik.dogrudan(bitler - 4) << 4;
            // En büyük uzaklık sondaki 32 bitlik sayıdır, taşmaz
            bas + ust + aralik.ters_agac(&mut self.uzaklik_son, 4)
        }
    }
}
