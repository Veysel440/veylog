//! lz4'ün çerçeve biçimi (`lz4` aracının yazdığı `.lz4`; LZ4 Frame Format 1.6).
//!
//! Dosya art arda çerçevelerdir. Çerçeve bir başlık, bloklar ve boyu sıfır olan bir bloktur. Blok ya
//! hamdır ya da "şu kadar bayt, ardından şu kadar geriden şu kadar bayt kopyala" diyen sıralardır;
//! kopyalar en fazla 64 KB geriye bakar, istenmişse önceki bloklara da.
//!
//! Başlığın, istenmişse blokların ve bütün metnin sağlaması XXH32'dir. `lz4` aracı metninkini
//! kendiliğinden yazar.
//!
//! Eski biçim (`lz4 -l`) ve sözlükler okunmaz.

use std::io::{self, Read};

use super::ortak::{Baytlar, Cikti, Cozucu};
use super::{AciciHatasi, geriden_kopyala};

pub const BASI: [u8; 4] = [0x04, 0x22, 0x4d, 0x18];
const PENCERE: usize = 64 << 10;

#[derive(Default)]
pub struct Lz4 {
    cerceve: Option<Cerceve>,
    blok: Vec<u8>,
}

struct Cerceve {
    en_buyuk_blok: usize,
    bagimsiz: bool,
    blok_saglamasi: bool,
    /// Başlıkta yazan açılmış boy.
    boy: Option<u64>,
    saglama: Option<Xxh32>,
    yazilan: u64,
}

impl Cozucu for Lz4 {
    fn coz<R: Read>(&mut self, girdi: &mut Baytlar<R>, cikti: &mut Cikti) -> io::Result<bool> {
        let cerceve = match &mut self.cerceve {
            Some(cerceve) => cerceve,
            None => {
                if girdi.bitti_mi()? {
                    return Ok(false);
                }
                self.cerceve = cerceve_basligi(girdi)?;
                cikti.yeni_akis(PENCERE);
                return Ok(true);
            }
        };
        let baslik = u32::from_le_bytes(girdi.dizi()?);
        if baslik == 0 {
            if let Some(saglama) = &cerceve.saglama
                && u32::from_le_bytes(girdi.dizi()?) != saglama.bitir()
            {
                return Err(AciciHatasi::Bozuk.into());
            }
            if cerceve.boy.is_some_and(|boy| boy != cerceve.yazilan) {
                return Err(AciciHatasi::Bozuk.into());
            }
            self.cerceve = None;
            return Ok(true);
        }
        let (ham, boy) = (baslik >> 31 == 1, (baslik & 0x7fff_ffff) as usize);
        if boy > cerceve.en_buyuk_blok {
            return Err(AciciHatasi::Bozuk.into());
        }
        self.blok.resize(boy, 0);
        girdi.doldur(&mut self.blok)?;
        if cerceve.blok_saglamasi && u32::from_le_bytes(girdi.dizi()?) != xxh32(&self.blok) {
            return Err(AciciHatasi::Bozuk.into());
        }
        cikti.yer_ac(cerceve.en_buyuk_blok);
        if cerceve.bagimsiz {
            cikti.taban = cikti.son;
        }
        let bas = cikti.son;
        if ham {
            cikti.ekle(&self.blok);
        } else {
            blogu_coz(&self.blok, cikti, bas + cerceve.en_buyuk_blok)?;
        }
        let yeni = &cikti.veri[bas..cikti.son];
        cerceve.yazilan += yeni.len() as u64;
        if let Some(saglama) = &mut cerceve.saglama {
            saglama.ekle(yeni);
        }
        Ok(true)
    }
}

/// Atlanan bir çerçeveyse (içinde kullanıcının verisi vardır) None.
fn cerceve_basligi<R: Read>(girdi: &mut Baytlar<R>) -> io::Result<Option<Cerceve>> {
    let imza: [u8; 4] = girdi.dizi()?;
    if imza[0] & 0xf0 == 0x50 && imza[1..] == [0x2a, 0x4d, 0x18] {
        for _ in 0..u32::from_le_bytes(girdi.dizi()?) {
            girdi.bayt()?;
        }
        return Ok(None);
    }
    if imza != BASI {
        return Err(AciciHatasi::Bozuk.into());
    }
    // Bayraklar, blok boyu, varsa açılmış boy ve sözlüğün numarası; sonra bunların sağlaması
    let mut baslik = [0; 14];
    girdi.doldur(&mut baslik[..2])?;
    let bayrak = |no: u8| baslik[0] >> no & 1 == 1;
    let (sozluk, boylu) = (bayrak(0), bayrak(3));
    let cerceve = Cerceve {
        en_buyuk_blok: match baslik[1] >> 4 {
            no @ 4..=7 => 1 << (8 + 2 * no),
            _ => return Err(AciciHatasi::Bozuk.into()),
        },
        bagimsiz: bayrak(5),
        blok_saglamasi: bayrak(4),
        boy: None,
        saglama: bayrak(2).then(Xxh32::default),
        yazilan: 0,
    };
    if baslik[0] >> 6 != 1 || bayrak(1) || baslik[1] & 0x8f != 0 {
        return Err(AciciHatasi::Bozuk.into());
    }
    let son = 2 + 8 * usize::from(boylu) + 4 * usize::from(sozluk);
    girdi.doldur(&mut baslik[2..son])?;
    if girdi.bayt()? != (xxh32(&baslik[..son]) >> 8) as u8 {
        return Err(AciciHatasi::Bozuk.into());
    }
    if sozluk {
        return Err(AciciHatasi::Desteklenmez.into());
    }
    let boy = boylu.then(|| u64::from_le_bytes(baslik[2..10].try_into().expect("sekiz bayt")));
    Ok(Some(Cerceve { boy, ..cerceve }))
}

/// Sıkışık bir bloğu açar; çıktı `sinir`ı geçemez. Bloğun boyu bellidir, içindeki her tutarsızlık
/// bozukluktur.
fn blogu_coz(blok: &[u8], cikti: &mut Cikti, sinir: usize) -> Result<(), AciciHatasi> {
    let mut yer = 0;
    loop {
        let simge = *blok.get(yer).ok_or(AciciHatasi::Bozuk)?;
        yer += 1;
        let adet = uzunluk(blok, &mut yer, simge >> 4)?;
        let ham = yer
            .checked_add(adet)
            .and_then(|son| blok.get(yer..son))
            .ok_or(AciciHatasi::Bozuk)?;
        if ham.len() > sinir - cikti.son {
            return Err(AciciHatasi::Bozuk);
        }
        cikti.ekle(ham);
        yer += adet;
        // Son sıranın kopyası yoktur
        if yer == blok.len() {
            return Ok(());
        }
        let uzaklik = blok.get(yer..yer + 2).ok_or(AciciHatasi::Bozuk)?;
        let uzaklik = usize::from(u16::from_le_bytes([uzaklik[0], uzaklik[1]]));
        yer += 2;
        let adet = uzunluk(blok, &mut yer, simge & 0xf)?.saturating_add(4);
        if uzaklik == 0 || uzaklik > cikti.gecmis() || adet > sinir - cikti.son {
            return Err(AciciHatasi::Bozuk);
        }
        geriden_kopyala(&mut cikti.veri, cikti.son, uzaklik, adet);
        cikti.son += adet;
    }
}

/// Dört bitlik bir uzunluk; 15 ise ardındaki baytlar, 255 olmayan ilk bayta kadar, eklenir.
#[inline]
fn uzunluk(blok: &[u8], yer: &mut usize, bas: u8) -> Result<usize, AciciHatasi> {
    let mut toplam = usize::from(bas);
    if bas == 15 {
        loop {
            let bayt = *blok.get(*yer).ok_or(AciciHatasi::Bozuk)?;
            *yer += 1;
            toplam += usize::from(bayt);
            if bayt != 255 {
                break;
            }
        }
    }
    Ok(toplam)
}

const P1: u32 = 0x9e37_79b1;
const P2: u32 = 0x85eb_ca77;
const P3: u32 = 0xc2b2_ae3d;
const P4: u32 = 0x27d4_eb2f;
const P5: u32 = 0x1656_67b1;

/// XXH32, tohumu sıfır.
struct Xxh32 {
    durum: [u32; 4],
    tampon: [u8; 16],
    boy: u64,
}

impl Default for Xxh32 {
    fn default() -> Self {
        Xxh32 {
            durum: [P1.wrapping_add(P2), P2, 0, P1.wrapping_neg()],
            tampon: [0; 16],
            boy: 0,
        }
    }
}

impl Xxh32 {
    #[inline]
    fn serit(durum: &mut [u32; 4], serit: &[u8; 16]) {
        for (durum, dort) in durum.iter_mut().zip(serit.as_chunks().0) {
            *durum = durum
                .wrapping_add(u32::from_le_bytes(*dort).wrapping_mul(P2))
                .rotate_left(13)
                .wrapping_mul(P1);
        }
    }

    fn ekle(&mut self, mut veri: &[u8]) {
        let dolu = (self.boy % 16) as usize;
        self.boy += veri.len() as u64;
        if dolu > 0 {
            let adet = veri.len().min(16 - dolu);
            self.tampon[dolu..dolu + adet].copy_from_slice(&veri[..adet]);
            veri = &veri[adet..];
            if dolu + adet < 16 {
                return;
            }
            Xxh32::serit(&mut self.durum, &self.tampon);
        }
        let (seritler, kalan) = veri.as_chunks();
        for serit in seritler {
            Xxh32::serit(&mut self.durum, serit);
        }
        self.tampon[..kalan.len()].copy_from_slice(kalan);
    }

    fn bitir(&self) -> u32 {
        let [a, b, c, d] = self.durum;
        let mut ozet = if self.boy >= 16 {
            a.rotate_left(1)
                .wrapping_add(b.rotate_left(7))
                .wrapping_add(c.rotate_left(12))
                .wrapping_add(d.rotate_left(18))
        } else {
            P5
        };
        ozet = ozet.wrapping_add(self.boy as u32);
        let (dortler, baytlar) = self.tampon[..(self.boy % 16) as usize].as_chunks();
        for dort in dortler {
            ozet = ozet
                .wrapping_add(u32::from_le_bytes(*dort).wrapping_mul(P3))
                .rotate_left(17)
                .wrapping_mul(P4);
        }
        for &bayt in baytlar {
            ozet = ozet
                .wrapping_add(u32::from(bayt).wrapping_mul(P5))
                .rotate_left(11)
                .wrapping_mul(P1);
        }
        ozet = (ozet ^ ozet >> 15).wrapping_mul(P2);
        ozet = (ozet ^ ozet >> 13).wrapping_mul(P3);
        ozet ^ ozet >> 16
    }
}

pub fn xxh32(veri: &[u8]) -> u32 {
    let mut ozet = Xxh32::default();
    ozet.ekle(veri);
    ozet.bitir()
}

#[cfg(test)]
mod testler {
    use std::io::Cursor;

    use super::*;
    use crate::acici::{borudan, hata_nedeni};

    fn ac(veri: &[u8]) -> Result<Vec<u8>, AciciHatasi> {
        let mut acik = Vec::new();
        borudan(Box::new(Cursor::new(veri.to_vec())))
            .and_then(|mut akis| akis.read_to_end(&mut acik))
            .map_err(|hata| hata_nedeni(&hata).unwrap())?;
        Ok(acik)
    }

    /// Bir bloğu sıkıştırır: her yerde, aynı dört baytla başlayan son yere bakar. `bas`tan önceki
    /// metin de kopyalanabilir.
    fn sikistir(metin: &[u8], bas: usize, son: usize) -> Vec<u8> {
        let uzun = |cikti: &mut Vec<u8>, mut kalan: usize| {
            while kalan >= 255 {
                cikti.push(255);
                kalan -= 255;
            }
            cikti.push(kalan as u8);
        };
        let mut gorulen = std::collections::HashMap::new();
        let ilk = bas.saturating_sub(0xffff);
        for yer in ilk..bas.min(metin.len().saturating_sub(3)) {
            gorulen.insert(&metin[yer..yer + 4], yer);
        }
        let (mut cikti, mut ham, mut yer) = (Vec::new(), bas, bas);
        while yer + 12 < son {
            let onceki = gorulen.insert(&metin[yer..yer + 4], yer);
            let Some(onceki) = onceki.filter(|onceki| yer - onceki <= 0xffff) else {
                yer += 1;
                continue;
            };
            let boy = (4..son - 5 - yer)
                .find(|&boy| metin[onceki + boy] != metin[yer + boy])
                .unwrap_or(son - 5 - yer);
            let (ham_boyu, kopya) = (yer - ham, boy - 4);
            cikti.push((ham_boyu.min(15) << 4 | kopya.min(15)) as u8);
            if ham_boyu >= 15 {
                uzun(&mut cikti, ham_boyu - 15);
            }
            cikti.extend(&metin[ham..yer]);
            cikti.extend(((yer - onceki) as u16).to_le_bytes());
            if kopya >= 15 {
                uzun(&mut cikti, kopya - 15);
            }
            yer += boy;
            ham = yer;
        }
        cikti.push(((son - ham).min(15) << 4) as u8);
        if son - ham >= 15 {
            uzun(&mut cikti, son - ham - 15);
        }
        cikti.extend(&metin[ham..son]);
        cikti
    }

    #[derive(Clone, Copy, Debug)]
    struct Secenek {
        bagimsiz: bool,
        blok_saglamasi: bool,
        boylu: bool,
        saglamali: bool,
        /// Bir blokta açılmış bayt.
        blok: usize,
    }

    fn cerceve(metin: &[u8], secenek: Secenek) -> Vec<u8> {
        let bayraklar = 0x40
            | u8::from(secenek.bagimsiz) << 5
            | u8::from(secenek.blok_saglamasi) << 4
            | u8::from(secenek.boylu) << 3
            | u8::from(secenek.saglamali) << 2;
        let mut baslik = vec![bayraklar, 0x40];
        if secenek.boylu {
            baslik.extend((metin.len() as u64).to_le_bytes());
        }
        let mut dosya = [&BASI[..], &baslik, &[(xxh32(&baslik) >> 8) as u8]].concat();
        for (no, blok) in metin.chunks(secenek.blok).enumerate() {
            let bas = no * secenek.blok;
            let sikisik = if secenek.bagimsiz {
                sikistir(blok, 0, blok.len())
            } else {
                sikistir(metin, bas, bas + blok.len())
            };
            let (veri, ham) = if sikisik.len() < blok.len() {
                (&sikisik[..], 0)
            } else {
                (blok, 1 << 31)
            };
            dosya.extend((veri.len() as u32 | ham).to_le_bytes());
            dosya.extend(veri);
            if secenek.blok_saglamasi {
                dosya.extend(xxh32(veri).to_le_bytes());
            }
        }
        dosya.extend([0; 4]);
        if secenek.saglamali {
            dosya.extend(xxh32(metin).to_le_bytes());
        }
        dosya
    }

    fn secenekler(kucuk: usize) -> impl Iterator<Item = Secenek> {
        (0..16).map(move |no| Secenek {
            bagimsiz: no & 1 != 0,
            blok_saglamasi: no & 2 != 0,
            boylu: no & 4 != 0,
            saglamali: no & 8 != 0,
            blok: if no % 3 == 0 { kucuk } else { 64 << 10 },
        })
    }

    fn metin(satir: usize) -> Vec<u8> {
        let satirlar = (0..satir).map(|no| {
            let sayi = no * 7919 % 100_003;
            let cizgi = "=".repeat(if no % 50 == 0 { 700 } else { 3 });
            format!("[2026-12-29 10:00:00] a.ERROR: odeme {sayi} reddedildi {cizgi}\n")
        });
        satirlar.collect::<String>().into_bytes()
    }

    #[test]
    fn xxh32_bilinen_degerler() {
        for (metin, ozet) in [
            ("", 0x02cc_5d05),
            ("a", 0x550d_7456),
            ("abc", 0x32d1_53ff),
            ("Nobody inspects the spammish repetition", 0xe229_3b2f),
        ] {
            assert_eq!(xxh32(metin.as_bytes()), ozet, "{metin}");
        }
    }

    #[test]
    fn aracin_bos_dosyasi() {
        let bos = b"\x04\x22\x4d\x18\x64\x40\xa7\0\0\0\0\x05\x5d\xcc\x02";
        assert_eq!(ac(bos), Ok(Vec::new()));
    }

    #[test]
    fn her_secenekle_acilir() {
        for satir in [0, 1, 40, 5000] {
            let metin = metin(satir);
            for secenek in secenekler(30_000) {
                let dosya = cerceve(&metin, secenek);
                assert!(ac(&dosya).unwrap() == metin, "{satir} {secenek:?}");
                // Art arda iki çerçeve, arada atlanan bir çerçeve
                let iki = [&dosya[..], b"\x51\x2a\x4d\x18\x03\0\0\0abc", &dosya].concat();
                assert!(ac(&iki).unwrap() == metin.repeat(2), "{satir} {secenek:?}");
            }
        }
    }

    /// Kesilen dosya hatadır; bir baytı bozulan, metnin sağlaması yazılmışsa, yanlış metin vermez.
    #[test]
    fn yarim_ve_bozuk() {
        let metin = metin(4);
        for secenek in secenekler(700).step_by(3) {
            let dosya = cerceve(&metin, secenek);
            for son in 4..dosya.len() {
                assert_eq!(
                    ac(&dosya[..son]),
                    Err(AciciHatasi::Yarim),
                    "{son} {secenek:?}"
                );
            }
            for yer in 4..dosya.len() {
                for bozan in [1, 0x80, 0xff] {
                    let mut bozuk = dosya.clone();
                    bozuk[yer] ^= bozan;
                    if let Ok(acik) = ac(&bozuk) {
                        assert!(!secenek.saglamali || acik == metin, "{yer} {secenek:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn okunmayan_ozellikler() {
        // Sözlüklü bir çerçeve
        let baslik = [0x41, 0x40, 1, 0, 0, 0];
        let sozluklu = [&BASI[..], &baslik, &[(xxh32(&baslik) >> 8) as u8]].concat();
        assert_eq!(ac(&sozluklu), Err(AciciHatasi::Desteklenmez));
        // Başka bir sürüm; ayrılmış bayrak; blok boyu
        for baslik in [[0x80, 0x40], [0x42, 0x40], [0x40, 0x30], [0x40, 0x41]] {
            let dosya = [&BASI[..], &baslik, &[(xxh32(&baslik) >> 8) as u8]].concat();
            assert_eq!(ac(&dosya), Err(AciciHatasi::Bozuk), "{baslik:x?}");
        }
    }
}
