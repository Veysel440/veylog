//! `.bz2` dosyaları: 100–900 KB'lık bloklar, her biri Burrows–Wheeler dönüşümünden geçmiş, "öne taşı"
//! sırasıyla ve Huffman kodlarıyla yazılmış.
//!
//! Her bloğun CRC'si ve akıştaki blokların birleşik CRC'si tutmalıdır. Akışlar art arda eklenebilir
//! (`pbzip2`, `cat a.bz2 b.bz2`).

use std::io::{self, Read};

use super::AciciHatasi;
use super::ortak::{Baytlar, Cikti, Cozucu};

/// Bir blok ve akışın sonu: π'nin ve √π'nin basamakları.
const BLOK: u64 = 0x3141_5926_5359;
const SON: u64 = 0x1772_4538_5090;
/// Bir seferde açılan bayt.
const PARCA: usize = 128 * 1024;
const EN_UZUN_KOD: usize = 20;
/// Bir kodla yazılan simge.
const OBEK: usize = 50;
/// Bir blokta en fazla 900 000 simge vardır; fazla seçiciler okunur, kullanılmaz.
const EN_COK_SECICI: usize = 18_002;

#[derive(Default)]
pub struct Bzip2 {
    asama: Asama,
    bitler: Bitler,
    /// Bir bloğun en fazla baytı.
    sinir: usize,
    birlesik_crc: u32,
    blok: Blok,
}

#[derive(Default, Clone, Copy)]
enum Asama {
    #[default]
    AkisBasi,
    BlokBasi,
    Blok,
}

/// Çözülmüş, çıktısı verilmekte olan blok.
#[derive(Default)]
struct Blok {
    /// `sonraki baytın yeri << 8 | bayt`
    sira: Vec<u32>,
    yer: u32,
    kalan: usize,
    /// Art arda kaç aynı bayt verildi? Dörtten sonraki bayt yineleme sayısıdır.
    ayni: u8,
    onceki: u8,
    crc: u32,
    yazan_crc: u32,
}

/// En anlamlı biti önde okunan bitler.
#[derive(Default)]
struct Bitler {
    bitler: u64,
    adet: u32,
    /// `bitler`in sonundakilerden bu kadarı verinin sonundan sonrası için eklenen sıfırdır.
    eklenen: u32,
}

impl Bitler {
    /// Sıradaki en fazla 48 bit, atılmadan.
    #[inline]
    fn bak<R: Read>(&mut self, girdi: &mut Baytlar<R>, adet: u32) -> io::Result<u64> {
        while self.adet < adet {
            let bayt = if self.eklenen > 0 || girdi.bitti_mi()? {
                self.eklenen += 8;
                0
            } else {
                girdi.bayt()?
            };
            self.bitler = self.bitler << 8 | u64::from(bayt);
            self.adet += 8;
        }
        Ok(self.bitler >> (self.adet - adet) & ((1 << adet) - 1))
    }

    #[inline]
    fn at(&mut self, adet: u32) -> Result<(), AciciHatasi> {
        self.adet -= adet;
        if self.adet < self.eklenen {
            return Err(AciciHatasi::Yarim);
        }
        Ok(())
    }

    #[inline]
    fn oku<R: Read>(&mut self, girdi: &mut Baytlar<R>, adet: u32) -> io::Result<u64> {
        let deger = self.bak(girdi, adet)?;
        self.at(adet)?;
        Ok(deger)
    }

    /// Bayta hizalar; veri bittiyse true.
    fn bitti_mi<R: Read>(&mut self, girdi: &mut Baytlar<R>) -> io::Result<bool> {
        self.adet -= self.adet % 8;
        Ok(self.adet == self.eklenen && (self.eklenen > 0 || girdi.bitti_mi()?))
    }
}

const BIRINCIL: u32 = 10;

/// Bir Huffman kodu: kısa kodlar tablodan, uzunlar kanonik sınırlardan çözülür.
struct Kod {
    /// `simge << 8 | kodun boyu`; 0: daha uzun ya da geçersiz.
    tablo: [u32; 1 << BIRINCIL],
    /// Boyu bu olan ilk kod ve `simgeler`deki yeri, son koddan bir fazlası.
    ilk: [u32; EN_UZUN_KOD + 1],
    yer: [u32; EN_UZUN_KOD + 1],
    son: [u32; EN_UZUN_KOD + 1],
    simgeler: Vec<u16>,
}

impl Kod {
    fn new(boylar: &[u8]) -> Result<Kod, AciciHatasi> {
        let mut kod = Kod {
            tablo: [0; 1 << BIRINCIL],
            ilk: [0; EN_UZUN_KOD + 1],
            yer: [0; EN_UZUN_KOD + 1],
            son: [0; EN_UZUN_KOD + 1],
            simgeler: Vec::with_capacity(boylar.len()),
        };
        let mut sonraki = 0_u32;
        for boy in 1..=EN_UZUN_KOD {
            sonraki <<= 1;
            kod.ilk[boy] = sonraki;
            kod.yer[boy] = kod.simgeler.len() as u32;
            for simge in (0..boylar.len()).filter(|&no| usize::from(boylar[no]) == boy) {
                if sonraki >> boy != 0 {
                    return Err(AciciHatasi::Bozuk);
                }
                kod.simgeler.push(simge as u16);
                if boy as u32 <= BIRINCIL {
                    let bosluk = BIRINCIL - boy as u32;
                    let bas = (sonraki << bosluk) as usize;
                    kod.tablo[bas..bas + (1 << bosluk)].fill((simge as u32) << 8 | boy as u32);
                }
                sonraki += 1;
            }
            kod.son[boy] = sonraki;
        }
        Ok(kod)
    }

    #[inline]
    fn simge<R: Read>(&self, bitler: &mut Bitler, girdi: &mut Baytlar<R>) -> io::Result<u16> {
        let sira = bitler.bak(girdi, EN_UZUN_KOD as u32)? as u32;
        let satir = self.tablo[(sira >> (EN_UZUN_KOD as u32 - BIRINCIL)) as usize];
        if satir != 0 {
            bitler.at(satir & 0xff)?;
            return Ok((satir >> 8) as u16);
        }
        for boy in BIRINCIL as usize + 1..=EN_UZUN_KOD {
            let kod = sira >> (EN_UZUN_KOD - boy);
            if (self.ilk[boy]..self.son[boy]).contains(&kod) {
                bitler.at(boy as u32)?;
                return Ok(self.simgeler[(self.yer[boy] + kod - self.ilk[boy]) as usize]);
            }
        }
        // Veri bittiği için eklenen sıfırlar da kodda olmayabilir
        Err(if bitler.eklenen > 0 {
            AciciHatasi::Yarim.into()
        } else {
            AciciHatasi::Bozuk.into()
        })
    }
}

impl Cozucu for Bzip2 {
    fn coz<R: Read>(&mut self, girdi: &mut Baytlar<R>, cikti: &mut Cikti) -> io::Result<bool> {
        match self.asama {
            Asama::AkisBasi => {
                let basi = self.bitler.oku(girdi, 24)?;
                let boy = self.bitler.oku(girdi, 8)?;
                if basi != 0x42_5a68 || !(0x31..=0x39).contains(&boy) {
                    return Err(AciciHatasi::Bozuk.into());
                }
                self.sinir = (boy - 0x30) as usize * 100_000;
                self.birlesik_crc = 0;
                self.asama = Asama::BlokBasi;
            }
            Asama::BlokBasi => match self.bitler.oku(girdi, 48)? {
                BLOK => {
                    self.blok_oku(girdi)?;
                    self.asama = Asama::Blok;
                }
                SON => {
                    if self.bitler.oku(girdi, 32)? as u32 != self.birlesik_crc {
                        return Err(AciciHatasi::Bozuk.into());
                    }
                    self.asama = Asama::AkisBasi;
                    return Ok(!self.bitler.bitti_mi(girdi)?);
                }
                _ => return Err(AciciHatasi::Bozuk.into()),
            },
            Asama::Blok => {
                self.blok.yaz(cikti);
                if self.blok.kalan == 0 {
                    if self.blok.crc != self.blok.yazan_crc {
                        return Err(AciciHatasi::Bozuk.into());
                    }
                    self.birlesik_crc = self.birlesik_crc.rotate_left(1) ^ self.blok.crc;
                    self.asama = Asama::BlokBasi;
                }
            }
        }
        Ok(true)
    }
}

impl Bzip2 {
    fn blok_oku<R: Read>(&mut self, girdi: &mut Baytlar<R>) -> io::Result<()> {
        let bitler = &mut self.bitler;
        let bozuk = || io::Error::from(AciciHatasi::Bozuk);
        let yazan_crc = bitler.oku(girdi, 32)? as u32;
        // Bozulmayı önlemek için karıştırılmış bloklar: 1997'den beri yazılmıyor
        if bitler.oku(girdi, 1)? != 0 {
            return Err(AciciHatasi::Desteklenmez.into());
        }
        let ilk = bitler.oku(girdi, 24)? as usize;
        let mut baytlar = Vec::with_capacity(256);
        let gruplar = bitler.oku(girdi, 16)?;
        for grup in (0..16).filter(|no| gruplar >> (15 - no) & 1 == 1) {
            let var = bitler.oku(girdi, 16)?;
            baytlar.extend(
                (0..16)
                    .filter(|no| var >> (15 - no) & 1 == 1)
                    .map(|no| (grup * 16 + no) as u8),
            );
        }
        let kod_sayisi = bitler.oku(girdi, 3)? as usize;
        let secici_sayisi = bitler.oku(girdi, 15)? as usize;
        if baytlar.is_empty() || !(2..=6).contains(&kod_sayisi) || secici_sayisi == 0 {
            return Err(bozuk());
        }
        let mut seciciler = Vec::with_capacity(secici_sayisi.min(EN_COK_SECICI));
        let mut sirasi = [0_u8, 1, 2, 3, 4, 5];
        for _ in 0..secici_sayisi {
            let mut no = 0;
            while bitler.oku(girdi, 1)? == 1 {
                no += 1;
                if no == kod_sayisi {
                    return Err(bozuk());
                }
            }
            sirasi[..=no].rotate_right(1);
            if seciciler.len() < EN_COK_SECICI {
                seciciler.push(sirasi[0]);
            }
        }
        let simge_sayisi = baytlar.len() + 2;
        let mut kodlar = Vec::with_capacity(kod_sayisi);
        for _ in 0..kod_sayisi {
            let mut boylar = vec![0; simge_sayisi];
            let mut boy = bitler.oku(girdi, 5)? as u8;
            for yer in &mut boylar {
                loop {
                    if !(1..=EN_UZUN_KOD as u8).contains(&boy) {
                        return Err(bozuk());
                    }
                    if bitler.oku(girdi, 1)? == 0 {
                        break;
                    }
                    boy = if bitler.oku(girdi, 1)? == 0 {
                        boy + 1
                    } else {
                        boy - 1
                    };
                }
                *yer = boy;
            }
            kodlar.push(Kod::new(&boylar)?);
        }

        let sira = &mut self.blok.sira;
        sira.clear();
        let mut sayilar = [0_u32; 256];
        // Yinelemenin boyu iki tabanında, basamakları 1 ve 2 olan bir sayıdır
        let (mut yineleme, mut basamak) = (0, 1);
        'blok: for secici in seciciler {
            let kod = &kodlar[usize::from(secici)];
            for _ in 0..OBEK {
                let simge = usize::from(kod.simge(bitler, girdi)?);
                if simge < 2 {
                    yineleme += basamak << simge;
                    basamak <<= 1;
                    if yineleme > self.sinir {
                        return Err(bozuk());
                    }
                    continue;
                }
                if yineleme > 0 {
                    if sira.len() + yineleme > self.sinir {
                        return Err(bozuk());
                    }
                    sira.resize(sira.len() + yineleme, baytlar[0].into());
                    sayilar[usize::from(baytlar[0])] += yineleme as u32;
                    (yineleme, basamak) = (0, 1);
                }
                if simge == simge_sayisi - 1 {
                    break 'blok;
                }
                if sira.len() == self.sinir {
                    return Err(bozuk());
                }
                baytlar[..simge].rotate_right(1);
                sira.push(baytlar[0].into());
                sayilar[usize::from(baytlar[0])] += 1;
            }
            // Bloğun sonu simgesi hiç gelmezse
            if sira.len() > self.sinir {
                return Err(bozuk());
            }
        }
        if ilk >= sira.len() || yineleme > 0 {
            return Err(bozuk());
        }
        let mut toplam = 0;
        for sayi in &mut sayilar {
            toplam += std::mem::replace(sayi, toplam);
        }
        for no in 0..sira.len() {
            let yer = &mut sayilar[(sira[no] & 0xff) as usize];
            sira[*yer as usize] |= (no as u32) << 8;
            *yer += 1;
        }
        self.blok = Blok {
            yer: sira[ilk] >> 8,
            kalan: sira.len(),
            sira: std::mem::take(sira),
            yazan_crc,
            ..Blok::default()
        };
        Ok(())
    }
}

impl Blok {
    /// Bloğun sıradaki parçasını yazar.
    fn yaz(&mut self, cikti: &mut Cikti) {
        cikti.yer_ac(PARCA + 255);
        let bas = cikti.son;
        let mut son = bas;
        while self.kalan > 0 && son < bas + PARCA {
            let satir = self.sira[self.yer as usize];
            self.yer = satir >> 8;
            self.kalan -= 1;
            let bayt = satir as u8;
            if self.ayni == 4 {
                let adet = usize::from(bayt);
                cikti.veri[son..son + adet].fill(self.onceki);
                son += adet;
                self.ayni = 0;
                continue;
            }
            self.ayni = if bayt == self.onceki && self.ayni > 0 {
                self.ayni + 1
            } else {
                1
            };
            self.onceki = bayt;
            cikti.veri[son] = bayt;
            son += 1;
        }
        cikti.son = son;
        self.crc = crc(self.crc, &cikti.veri[bas..son]);
    }
}

/// CRC-32, en anlamlı biti önde (gzip'inkinin tersi).
fn crc(crc: u32, veri: &[u8]) -> u32 {
    static TABLO: [u32; 256] = {
        let mut tablo = [0; 256];
        let mut bayt = 0;
        while bayt < 256 {
            let mut crc = (bayt as u32) << 24;
            let mut bit = 0;
            while bit < 8 {
                crc = crc << 1 ^ (0x04c1_1db7 & (crc >> 31).wrapping_neg());
                bit += 1;
            }
            tablo[bayt] = crc;
            bayt += 1;
        }
        tablo
    };
    !veri.iter().fold(!crc, |crc, &bayt| {
        crc << 8 ^ TABLO[(crc >> 24) as usize ^ usize::from(bayt)]
    })
}
