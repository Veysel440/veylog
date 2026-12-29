//! `.zst` dosyaları (RFC 8878): çerçeveler, her biri en fazla 128 KB açılan bloklar.
//!
//! Bir blok, kopyalanmayan baytları (çoğu zaman Huffman koduyla) ve "şu kadar yeni bayt, sonra şu
//! kadar geriden şu kadar bayt" diyen sıraları ayrı ayrı yazar. Sıraların sayıları FSE ile
//! yazılmıştır: bir durum makinesinin her durumu bir simge verir, sıradaki bitler yeni durumu
//! seçer. Huffman ve FSE verileri sondan başa okunur.
//!
//! Çerçevede yazıyorsa açılmış boy ve XXH64 denetlenir. Sözlükle sıkıştırılmış dosyalar sözlük
//! olmadan açılamaz.

use std::io::{self, Read};

use super::ortak::{Baytlar, Cikti, Cozucu, EN_BUYUK_PENCERE};
use super::{AciciHatasi, geriden_kopyala};

pub const BASI: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];
/// Bir bloğun en fazla açılmış baytı.
const BLOK: usize = 128 * 1024;

/// Dosya zstd mi? `pzstd` başa atlanabilir bir çerçeve koyar.
pub fn zstd_mi(bas: &[u8]) -> bool {
    bas.starts_with(&BASI)
        || (bas.len() >= 4 && bas[0] & 0xf0 == 0x50 && bas[1..4] == [0x2a, 0x4d, 0x18])
}

#[derive(Default)]
pub struct Zstd {
    /// Bir çerçevenin içindeyse o.
    cerceve: Option<Cerceve>,
    /// Bloğun sıkışık hali, sonunda okuma payı olarak `PAY` sıfır.
    blok: Vec<u8>,
    baytlar: Vec<u8>,
}

/// Bitler sekizer bayt okunur.
const PAY: usize = 8;

struct Cerceve {
    boy: Option<u64>,
    ozet: Option<Xxh64>,
    acilan: u64,
    /// Yazan pencere saklanandan büyük.
    buyuk_pencere: bool,
    uzakliklar: [usize; 3],
    huffman: Option<Huffman>,
    /// Sırasıyla yeni baytların, uzaklığın ve kopyanın kodları: önceki bloktan kalanlar.
    tablolar: [Option<Fse>; 3],
}

impl Cozucu for Zstd {
    fn coz<R: Read>(&mut self, girdi: &mut Baytlar<R>, cikti: &mut Cikti) -> io::Result<bool> {
        let bozuk = || io::Error::from(AciciHatasi::Bozuk);
        let Some(cerceve) = &mut self.cerceve else {
            self.cerceve = cerceve_basi(girdi, cikti)?;
            // Atlanan bir çerçeveden sonra veri bitebilir
            return Ok(self.cerceve.is_some() || !girdi.bitti_mi()?);
        };
        let [a, b, c] = girdi.dizi()?;
        let baslik = u32::from_le_bytes([a, b, c, 0]);
        let boy = (baslik >> 3) as usize;
        if boy > BLOK {
            return Err(bozuk());
        }
        cikti.yer_ac(BLOK);
        let bas = cikti.son;
        match baslik >> 1 & 3 {
            0 => {
                girdi.doldur(&mut cikti.veri[bas..bas + boy])?;
                cikti.son += boy;
            }
            1 => {
                let bayt = girdi.bayt()?;
                cikti.veri[bas..bas + boy].fill(bayt);
                cikti.son += boy;
            }
            2 => {
                self.blok.clear();
                self.blok.resize(boy + PAY, 0);
                girdi.doldur(&mut self.blok[..boy])?;
                cerceve.blok(&self.blok, &mut self.baytlar, cikti)?;
            }
            _ => return Err(bozuk()),
        }
        let yeni = &cikti.veri[bas..cikti.son];
        cerceve.acilan += yeni.len() as u64;
        if let Some(ozet) = &mut cerceve.ozet {
            ozet.ekle(yeni);
        }
        if cerceve.boy.is_some_and(|boy| cerceve.acilan > boy) {
            return Err(bozuk());
        }
        if baslik & 1 == 1 {
            let tutar = match &cerceve.ozet {
                Some(ozet) => u32::from_le_bytes(girdi.dizi()?) == ozet.bitir() as u32,
                None => true,
            };
            if !tutar || cerceve.boy.is_some_and(|boy| cerceve.acilan != boy) {
                return Err(bozuk());
            }
            self.cerceve = None;
            return Ok(!girdi.bitti_mi()?);
        }
        Ok(true)
    }
}

/// Bir çerçevenin başlığı; atlanabilir bir çerçeveyse atlar, None verir.
fn cerceve_basi<R: Read>(girdi: &mut Baytlar<R>, cikti: &mut Cikti) -> io::Result<Option<Cerceve>> {
    let basi = girdi.dizi::<4>()?;
    if !zstd_mi(&basi) {
        return Err(AciciHatasi::Bozuk.into());
    }
    if basi != BASI {
        for _ in 0..u32::from_le_bytes(girdi.dizi()?) {
            girdi.bayt()?;
        }
        return Ok(None);
    }
    let tanim = girdi.bayt()?;
    if tanim & 8 != 0 {
        return Err(AciciHatasi::Bozuk.into());
    }
    let tek_parca = tanim & 0x20 != 0;
    let mut pencere = 0;
    if !tek_parca {
        let kod = u64::from(girdi.bayt()?);
        let taban = 1 << (10 + (kod >> 3));
        pencere = taban + taban / 8 * (kod & 7);
    }
    let mut sayi = |boy: usize| -> io::Result<u64> {
        let mut baytlar = [0; 8];
        girdi.doldur(&mut baytlar[..boy])?;
        Ok(u64::from_le_bytes(baytlar))
    };
    if sayi([0, 1, 2, 4][usize::from(tanim & 3)])? != 0 {
        return Err(AciciHatasi::Desteklenmez.into());
    }
    let boy = match tanim >> 6 {
        0 if tek_parca => Some(sayi(1)?),
        0 => None,
        1 => Some(sayi(2)? + 256),
        2 => Some(sayi(4)?),
        _ => Some(sayi(8)?),
    };
    if tek_parca {
        pencere = boy.unwrap_or(0);
    }
    let saklanan =
        usize::try_from(pencere).map_or(EN_BUYUK_PENCERE, |boy| boy.min(EN_BUYUK_PENCERE));
    cikti.yeni_akis(saklanan);
    Ok(Some(Cerceve {
        boy,
        ozet: (tanim & 4 != 0).then(Xxh64::default),
        acilan: 0,
        buyuk_pencere: pencere > saklanan as u64,
        uzakliklar: [1, 4, 8],
        huffman: None,
        tablolar: [None, None, None],
    }))
}

impl Cerceve {
    /// Sıkıştırılmış bir bloğu açar. `blok`: verisi ve `PAY` bayt.
    fn blok(
        &mut self,
        blok: &[u8],
        baytlar: &mut Vec<u8>,
        cikti: &mut Cikti,
    ) -> Result<(), AciciHatasi> {
        let son = blok.len() - PAY;
        let yer = self.yeni_baytlar(blok, baytlar)?;
        let al = |yer: usize| blok[..son].get(yer).copied().ok_or(AciciHatasi::Bozuk);
        let (adet, yer) = match usize::from(al(yer)?) {
            adet @ 0..128 => (adet, yer + 1),
            255 => (
                usize::from(al(yer + 1)?) + (usize::from(al(yer + 2)?) << 8) + 0x7f00,
                yer + 3,
            ),
            bas => (((bas - 128) << 8) + usize::from(al(yer + 1)?), yer + 2),
        };
        if adet == 0 {
            if yer != son {
                return Err(AciciHatasi::Bozuk);
            }
            if baytlar.len() > BLOK {
                return Err(AciciHatasi::Bozuk);
            }
            cikti.ekle(baytlar);
            return Ok(());
        }
        let turler = al(yer)?;
        if turler & 3 != 0 {
            return Err(AciciHatasi::Bozuk);
        }
        let mut yer = yer + 1;
        for (no, tablo) in self.tablolar.iter_mut().enumerate() {
            let kod = &KODLAR[no];
            match turler >> (6 - 2 * no) & 3 {
                0 => *tablo = Some(Fse::kur(kod.hazir, kod.hazir_bit)?),
                1 => {
                    let simge = al(yer)?;
                    yer += 1;
                    *tablo = Some(Fse::tek(simge));
                }
                2 => {
                    let (yeni, boy) = Fse::oku(&blok[yer..son], kod.en_cok_bit, kod.simge)?;
                    yer += boy;
                    *tablo = Some(yeni);
                }
                _ if tablo.is_none() => return Err(AciciHatasi::Bozuk),
                _ => {}
            }
        }
        let bitler = Geri::new(blok, yer, son)?;
        self.siralar(bitler, adet, baytlar, cikti)
    }

    fn siralar(
        &mut self,
        mut bitler: Geri<'_>,
        adet: usize,
        baytlar: &[u8],
        cikti: &mut Cikti,
    ) -> Result<(), AciciHatasi> {
        let [Some(yeniler), Some(uzakliklar), Some(kopyalar)] = &self.tablolar else {
            return Err(AciciHatasi::Bozuk);
        };
        let sinir = cikti.son + BLOK;
        let mut durumlar = [
            bitler.oku(yeniler.bit) as usize,
            bitler.oku(uzakliklar.bit) as usize,
            bitler.oku(kopyalar.bit) as usize,
        ];
        let mut kalan = baytlar;
        for no in 1..=adet {
            let [yeni, uzak, kopya] = [
                yeniler.tablo[durumlar[0]],
                uzakliklar.tablo[durumlar[1]],
                kopyalar.tablo[durumlar[2]],
            ];
            // Tablolar bilinmeyen bir kod içermez (`Fse::oku`); tek simgelik tablo içerebilir
            let (Some(&(yeni_taban, yeni_ek)), Some(&(kopya_taban, kopya_ek)), 0..=31) = (
                YENI.get(usize::from(yeni.simge)),
                KOPYA.get(usize::from(kopya.simge)),
                uzak.simge,
            ) else {
                return Err(AciciHatasi::Bozuk);
            };
            let uzaklik = (1_usize << uzak.simge) + bitler.oku(uzak.simge.into()) as usize;
            let uzunluk = kopya_taban as usize + bitler.oku(kopya_ek.into()) as usize;
            let yeni_adet = yeni_taban as usize + bitler.oku(yeni_ek.into()) as usize;
            if no < adet {
                for (durum, satir) in [(0, yeni), (2, kopya), (1, uzak)] {
                    durumlar[durum] =
                        usize::from(satir.taban) + bitler.oku(satir.bit.into()) as usize;
                }
            }
            if bitler.kalan < 0 {
                return Err(AciciHatasi::Bozuk);
            }
            let uzaklik = self.uzakliklar.coz(uzaklik, yeni_adet == 0)?;
            let (Some((simdi, sonra)), true) = (
                kalan.split_at_checked(yeni_adet),
                yeni_adet + uzunluk <= sinir - cikti.son,
            ) else {
                return Err(AciciHatasi::Bozuk);
            };
            cikti.ekle(simdi);
            kalan = sonra;
            if uzaklik > cikti.gecmis() {
                return Err(if self.buyuk_pencere {
                    AciciHatasi::BuyukPencere
                } else {
                    AciciHatasi::Bozuk
                });
            }
            geriden_kopyala(&mut cikti.veri, cikti.son, uzaklik, uzunluk);
            cikti.son += uzunluk;
        }
        if bitler.kalan != 0 || kalan.len() > sinir - cikti.son {
            return Err(AciciHatasi::Bozuk);
        }
        cikti.ekle(kalan);
        Ok(())
    }

    /// Bloğun kopyalanmayan baytları; ardındaki verinin yerini verir.
    fn yeni_baytlar(&mut self, blok: &[u8], baytlar: &mut Vec<u8>) -> Result<usize, AciciHatasi> {
        let son = blok.len() - PAY;
        baytlar.clear();
        let baslik = u64::from_le_bytes(blok[..8].try_into().expect("sekiz bayt"));
        let (tur, bicim) = (baslik & 3, baslik >> 2 & 3);
        let bit = |bas: u32, adet: u32| (baslik >> bas & ((1 << adet) - 1)) as usize;
        let aralik =
            |bas: usize, boy: usize| blok[..son].get(bas..bas + boy).ok_or(AciciHatasi::Bozuk);
        if tur < 2 {
            let (boy, yer) = match bicim {
                0 | 2 => (bit(3, 5), 1),
                1 => (bit(4, 12), 2),
                _ => (bit(4, 20), 3),
            };
            if boy > BLOK {
                return Err(AciciHatasi::Bozuk);
            }
            if tur == 0 {
                baytlar.extend(aralik(yer, boy)?);
                return Ok(yer + boy);
            }
            baytlar.resize(boy, aralik(yer, 1)?[0]);
            return Ok(yer + 1);
        }
        let (boy, sikisik, bas) = match bicim {
            0 | 1 => (bit(4, 10), bit(14, 10), 3),
            2 => (bit(4, 14), bit(18, 14), 4),
            _ => (bit(4, 18), bit(22, 18), 5),
        };
        aralik(bas, sikisik)?;
        let sonu = bas + sikisik;
        if boy > BLOK {
            return Err(AciciHatasi::Bozuk);
        }
        let mut yer = bas;
        if tur == 2 {
            let (huffman, agac_boyu) = Huffman::oku(blok, bas, sonu)?;
            self.huffman = Some(huffman);
            yer += agac_boyu;
        }
        let huffman = self.huffman.as_ref().ok_or(AciciHatasi::Bozuk)?;
        baytlar.resize(boy, 0);
        if bicim == 0 {
            huffman.coz(Geri::new(blok, yer, sonu)?, baytlar)?;
            return Ok(sonu);
        }
        // Dört ayrı akış: ilk üçünün boyları başta yazar
        let akislar = yer + 6;
        if akislar > sonu {
            return Err(AciciHatasi::Bozuk);
        }
        let mut bas = akislar;
        let dortte_bir = boy.div_ceil(4);
        for no in 0..4 {
            let akis_sonu = if no < 3 {
                let iki = yer + 2 * no;
                bas + usize::from(u16::from_le_bytes([blok[iki], blok[iki + 1]]))
            } else {
                sonu
            };
            if akis_sonu > sonu {
                return Err(AciciHatasi::Bozuk);
            }
            let hedef = (no * dortte_bir).min(boy)..if no < 3 {
                ((no + 1) * dortte_bir).min(boy)
            } else {
                boy
            };
            huffman.coz(Geri::new(blok, bas, akis_sonu)?, &mut baytlar[hedef])?;
            bas = akis_sonu;
        }
        Ok(sonu)
    }
}

/// Son üç uzaklık yinelenebilir.
trait Uzakliklar {
    fn coz(&mut self, deger: usize, yeni_bayt_yok: bool) -> Result<usize, AciciHatasi>;
}

impl Uzakliklar for [usize; 3] {
    fn coz(&mut self, deger: usize, yeni_bayt_yok: bool) -> Result<usize, AciciHatasi> {
        if deger > 3 {
            self.rotate_right(1);
            self[0] = deger - 3;
            return Ok(self[0]);
        }
        let sira = deger - 1 + usize::from(yeni_bayt_yok);
        let uzaklik = match sira {
            3 => self[0] - 1,
            sira => self[sira],
        };
        if uzaklik == 0 {
            return Err(AciciHatasi::Bozuk);
        }
        self[..=sira.min(2)].rotate_right(1);
        self[0] = uzaklik;
        Ok(uzaklik)
    }
}

/// Sondan başa okunan bitler. Son bayttaki en yüksek bir, verinin bittiği yerdir.
struct Geri<'a> {
    /// Verinin kendisi `veri[bas..]`tedir; ardında en az `PAY` bayt vardır.
    veri: &'a [u8],
    bas: usize,
    /// Kalan bit. Başından öncesi sıfır okunur, sayı eksiye düşer.
    kalan: i64,
}

impl<'a> Geri<'a> {
    fn new(veri: &'a [u8], bas: usize, son: usize) -> Result<Geri<'a>, AciciHatasi> {
        let sonuncu = match veri.get(bas..son) {
            Some([.., sonuncu]) if *sonuncu != 0 => *sonuncu,
            _ => return Err(AciciHatasi::Bozuk),
        };
        Ok(Geri {
            veri,
            bas,
            kalan: (son - bas) as i64 * 8 - i64::from(sonuncu.leading_zeros()) - 1,
        })
    }

    /// Sıradaki en fazla 56 bit.
    #[inline(always)]
    fn bak(&self, adet: u32) -> u64 {
        let yer = self.kalan - i64::from(adet);
        if yer < 0 {
            return self.bastan_bak(adet);
        }
        let bayt = self.bas + (yer as usize >> 3);
        let sekiz: [u8; 8] = self.veri[bayt..bayt + 8].try_into().expect("sekiz bayt");
        u64::from_le_bytes(sekiz) >> (yer & 7) & ((1 << adet) - 1)
    }

    #[cold]
    fn bastan_bak(&self, adet: u32) -> u64 {
        let Ok(kalan) = u32::try_from(self.kalan) else {
            return 0;
        };
        let sekiz: [u8; 8] = self.veri[self.bas..self.bas + 8]
            .try_into()
            .expect("sekiz bayt");
        (u64::from_le_bytes(sekiz) & ((1 << kalan) - 1)) << (adet - kalan)
    }

    #[inline(always)]
    fn oku(&mut self, adet: u32) -> u64 {
        let deger = self.bak(adet);
        self.kalan -= i64::from(adet);
        deger
    }
}

/// Sıra sayılarının bir türü.
struct KodTuru {
    /// Hazır dağılım ve tablosunun boyu, 2'nin kuvveti olarak.
    hazir: &'static [i16],
    hazir_bit: u32,
    en_cok_bit: u32,
    simge: usize,
}

const KODLAR: [KodTuru; 3] = [
    KodTuru {
        hazir: &[
            4, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 2, 1, 1,
            1, 1, 1, -1, -1, -1, -1,
        ],
        hazir_bit: 6,
        en_cok_bit: 9,
        simge: 36,
    },
    KodTuru {
        hazir: &[
            1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1,
            -1,
        ],
        hazir_bit: 5,
        en_cok_bit: 8,
        simge: 32,
    },
    KodTuru {
        hazir: &[
            1, 4, 3, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
            1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1, -1, -1,
        ],
        hazir_bit: 6,
        en_cok_bit: 9,
        simge: 53,
    },
];

/// Yeni bayt sayısının kodları: taban ve ek bit (RFC 8878, 3.1.1.3.2.1.1).
const YENI: [(u32, u8); 36] = taban_ve_ekler(
    0,
    &[
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 4, 6, 7, 8, 9, 10,
        11, 12, 13, 14, 15, 16,
    ],
);
/// Kopyaların boyunun kodları.
const KOPYA: [(u32, u8); 53] = taban_ve_ekler(
    3,
    &[
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
    ],
);

/// Her kod, öncekinin bittiği yerden başlar.
const fn taban_ve_ekler<const ADET: usize>(ilk: u32, ekler: &[u8; ADET]) -> [(u32, u8); ADET] {
    let mut kodlar = [(0, 0); ADET];
    let (mut taban, mut no) = (ilk, 0);
    while no < ADET {
        kodlar[no] = (taban, ekler[no]);
        taban += 1 << ekler[no];
        no += 1;
    }
    kodlar
}

/// Bir durum: simgesi ve sonraki durum (`taban` + `bit` bit).
#[derive(Clone, Copy, Default)]
struct Durum {
    taban: u16,
    simge: u8,
    bit: u8,
}

/// FSE tablosu (RFC 8878, 4.1).
struct Fse {
    bit: u32,
    tablo: Vec<Durum>,
}

impl Fse {
    /// Hep aynı simge.
    fn tek(simge: u8) -> Fse {
        Fse {
            bit: 0,
            tablo: vec![Durum {
                simge,
                ..Durum::default()
            }],
        }
    }

    /// Simgelerin tablodaki paylarından; `-1`: birden az pay.
    fn kur(paylar: &[i16], bit: u32) -> Result<Fse, AciciHatasi> {
        let boy = 1_usize << bit;
        let mut tablo = vec![Durum::default(); boy];
        let mut sirasi = [0_u32; 256];
        let mut ust = boy;
        for (simge, &pay) in paylar.iter().enumerate() {
            sirasi[simge] = pay.unsigned_abs().into();
            if pay == -1 {
                ust = ust.checked_sub(1).ok_or(AciciHatasi::Bozuk)?;
                tablo[ust].simge = simge as u8;
            }
        }
        if sirasi.iter().sum::<u32>() as usize != boy {
            return Err(AciciHatasi::Bozuk);
        }
        // Paylar tabloya eşit aralıklarla dağıtılır
        let adim = (boy >> 1) + (boy >> 3) + 3;
        let mut yer = 0;
        for (simge, &pay) in paylar.iter().enumerate() {
            for _ in 0..pay.max(0) {
                tablo[yer].simge = simge as u8;
                loop {
                    yer = (yer + adim) & (boy - 1);
                    if yer < ust {
                        break;
                    }
                }
            }
        }
        for durum in &mut tablo {
            let sirasi = &mut sirasi[usize::from(durum.simge)];
            durum.bit = (bit - sirasi.ilog2()) as u8;
            durum.taban = ((*sirasi << durum.bit) - (1 << bit)) as u16;
            *sirasi += 1;
        }
        Ok(Fse { bit, tablo })
    }

    /// Verinin başındaki paylardan tablo ve payların bayt boyu. Bitler baştan sona okunur.
    fn oku(veri: &[u8], en_cok_bit: u32, en_cok_simge: usize) -> Result<(Fse, usize), AciciHatasi> {
        let mut konum = 0_usize;
        let bak = |konum: usize, adet: u32| {
            let dort = (0..4)
                .map(|no| u32::from(veri.get(konum / 8 + no).copied().unwrap_or(0)) << (8 * no));
            (dort.sum::<u32>() >> (konum % 8)) & ((1 << adet) - 1)
        };
        let bit = bak(konum, 4) + 5;
        konum += 4;
        if bit > en_cok_bit {
            return Err(AciciHatasi::Bozuk);
        }
        let mut kalan = 1_u32 << bit;
        let mut paylar: Vec<i16> = Vec::with_capacity(en_cok_simge);
        while kalan > 0 {
            if paylar.len() >= en_cok_simge {
                return Err(AciciHatasi::Bozuk);
            }
            // 0..=kalan+1 arasında bir sayı; küçükler bir bit kısa yazılır
            let adet = (kalan + 1).ilog2() + 1;
            let yari = (1 << (adet - 1)) - 1;
            let esik = (1 << adet) - 1 - (kalan + 1);
            let mut deger = bak(konum, adet);
            if deger & yari < esik {
                deger &= yari;
                konum += adet as usize - 1;
            } else {
                konum += adet as usize;
                if deger > yari {
                    deger -= esik;
                }
            }
            let pay = deger as i32 - 1;
            kalan = kalan
                .checked_sub(pay.unsigned_abs())
                .ok_or(AciciHatasi::Bozuk)?;
            paylar.push(pay as i16);
            // Payı olmayan simgelerin ardından kaç tane daha olduğu ikişer bitle yazar
            let mut suruyor = pay == 0;
            while suruyor {
                let yineleme = bak(konum, 2);
                konum += 2;
                paylar.extend(std::iter::repeat_n(0, yineleme as usize));
                suruyor = yineleme == 3;
                if paylar.len() > en_cok_simge {
                    return Err(AciciHatasi::Bozuk);
                }
            }
        }
        let boy = konum.div_ceil(8);
        if boy > veri.len() || paylar.len() > en_cok_simge {
            return Err(AciciHatasi::Bozuk);
        }
        Ok((Fse::kur(&paylar, bit)?, boy))
    }
}

const EN_UZUN_KOD: u32 = 11;

/// Baytların Huffman kodu: sıradaki `bit` bitten `(bayt, kodun boyu)`.
struct Huffman {
    bit: u32,
    tablo: Vec<(u8, u8)>,
}

impl Huffman {
    /// `blok[bas..son]`un başındaki ağaç ve bayt boyu (RFC 8878, 4.2.1).
    fn oku(blok: &[u8], bas: usize, son: usize) -> Result<(Huffman, usize), AciciHatasi> {
        let veri = &blok[bas..son];
        let baslik = usize::from(*veri.first().ok_or(AciciHatasi::Bozuk)?);
        let mut agirliklar = Vec::with_capacity(256);
        let boy = if baslik >= 128 {
            // Dörder bitle, sıkıştırılmadan
            let adet = baslik - 127;
            let boy = adet.div_ceil(2);
            for &bayt in veri.get(1..=boy).ok_or(AciciHatasi::Bozuk)? {
                agirliklar.extend([bayt >> 4, bayt & 0xf]);
            }
            agirliklar.truncate(adet);
            boy
        } else {
            let paylar = veri.get(1..=baslik).ok_or(AciciHatasi::Bozuk)?;
            let (fse, boy) = Fse::oku(paylar, 6, 256)?;
            agirliklari_coz(
                &fse,
                Geri::new(blok, bas + 1 + boy, bas + 1 + baslik)?,
                &mut agirliklar,
            )?;
            baslik
        };
        Ok((Huffman::kur(agirliklar)?, 1 + boy))
    }

    fn kur(mut agirliklar: Vec<u8>) -> Result<Huffman, AciciHatasi> {
        // Kodun boyu `bit + 1 - ağırlık`tır; son simgenin ağırlığı yazmaz, uzayı tamamlar
        if agirliklar
            .iter()
            .any(|&agirlik| u32::from(agirlik) > EN_UZUN_KOD)
        {
            return Err(AciciHatasi::Bozuk);
        }
        let pay = |agirlik: u8| {
            if agirlik == 0 {
                0
            } else {
                1_usize << (agirlik - 1)
            }
        };
        let toplam: usize = agirliklar.iter().map(|&agirlik| pay(agirlik)).sum();
        if toplam == 0 {
            return Err(AciciHatasi::Bozuk);
        }
        let bit = toplam.ilog2() + 1;
        let kalan = (1_usize << bit) - toplam;
        if bit > EN_UZUN_KOD || !kalan.is_power_of_two() {
            return Err(AciciHatasi::Bozuk);
        }
        agirliklar.push(kalan.ilog2() as u8 + 1);
        let mut tablo = Vec::with_capacity(1 << bit);
        for agirlik in 1..=bit as u8 {
            for (bayt, _) in agirliklar
                .iter()
                .enumerate()
                .filter(|(_, bu)| **bu == agirlik)
            {
                let satir = (bayt as u8, bit as u8 + 1 - agirlik);
                tablo.extend(std::iter::repeat_n(satir, pay(agirlik)));
            }
        }
        if tablo.len() != 1 << bit {
            return Err(AciciHatasi::Bozuk);
        }
        Ok(Huffman { bit, tablo })
    }

    /// Bir akışı çözer: `hedef`i tam doldurmalı, bitleri tam bitmelidir.
    fn coz(&self, mut bitler: Geri<'_>, hedef: &mut [u8]) -> Result<(), AciciHatasi> {
        let tablo = &self.tablo[..1 << self.bit];
        // Bir okuyuşta beş simge: en fazla 55 bit
        let (besler, kalanlar) = hedef.as_chunks_mut::<5>();
        for besli in besler {
            if bitler.kalan < 56 {
                for bayt in besli {
                    *bayt = simge(tablo, self.bit, &mut bitler);
                }
                continue;
            }
            let mut sira = bitler.bak(56) << 8;
            let mut okunan = 0;
            for hedef in besli {
                let (bayt, boy) = tablo[(sira >> (64 - self.bit)) as usize];
                *hedef = bayt;
                sira <<= boy;
                okunan += i64::from(boy);
            }
            bitler.kalan -= okunan;
        }
        for bayt in kalanlar {
            *bayt = simge(tablo, self.bit, &mut bitler);
        }
        if bitler.kalan == 0 {
            Ok(())
        } else {
            Err(AciciHatasi::Bozuk)
        }
    }
}

#[inline]
fn simge(tablo: &[(u8, u8)], bit: u32, bitler: &mut Geri<'_>) -> u8 {
    let (bayt, boy) = tablo[bitler.bak(bit) as usize];
    bitler.kalan -= i64::from(boy);
    bayt
}

/// Ağırlıklar sırayla iki durumdan çıkar; bitler bitince öteki durumunki sonuncudur.
fn agirliklari_coz(
    fse: &Fse,
    mut bitler: Geri<'_>,
    agirliklar: &mut Vec<u8>,
) -> Result<(), AciciHatasi> {
    let mut durumlar = [bitler.oku(fse.bit) as usize, bitler.oku(fse.bit) as usize];
    if bitler.kalan < 0 {
        return Err(AciciHatasi::Bozuk);
    }
    loop {
        for no in 0..2 {
            let durum = fse.tablo[durumlar[no]];
            agirliklar.push(durum.simge);
            durumlar[no] = usize::from(durum.taban) + bitler.oku(durum.bit.into()) as usize;
            if agirliklar.len() > 254 {
                return Err(AciciHatasi::Bozuk);
            }
            if bitler.kalan < 0 {
                agirliklar.push(fse.tablo[durumlar[1 - no]].simge);
                return Ok(());
            }
        }
    }
}

const P1: u64 = 0x9e37_79b1_85eb_ca87;
const P2: u64 = 0xc2b2_ae3d_27d4_eb4f;
const P3: u64 = 0x1656_67b1_9e37_79f9;
const P4: u64 = 0x85eb_ca77_c2b2_ae63;
const P5: u64 = 0x27d4_eb2f_1656_67c5;

/// XXH64, tohumu 0.
struct Xxh64 {
    durum: [u64; 4],
    tampon: [u8; 32],
    boy: u64,
}

impl Default for Xxh64 {
    fn default() -> Self {
        Xxh64 {
            durum: [P1.wrapping_add(P2), P2, 0, P1.wrapping_neg()],
            tampon: [0; 32],
            boy: 0,
        }
    }
}

fn tur(durum: u64, veri: u64) -> u64 {
    (durum.wrapping_add(veri.wrapping_mul(P2)))
        .rotate_left(31)
        .wrapping_mul(P1)
}

impl Xxh64 {
    fn serit(durum: &mut [u64; 4], serit: &[u8; 32]) {
        for (durum, sekiz) in durum.iter_mut().zip(serit.as_chunks().0) {
            *durum = tur(*durum, u64::from_le_bytes(*sekiz));
        }
    }

    fn ekle(&mut self, mut veri: &[u8]) {
        let dolu = (self.boy % 32) as usize;
        self.boy += veri.len() as u64;
        if dolu > 0 {
            let adet = veri.len().min(32 - dolu);
            self.tampon[dolu..dolu + adet].copy_from_slice(&veri[..adet]);
            veri = &veri[adet..];
            if dolu + adet < 32 {
                return;
            }
            Xxh64::serit(&mut self.durum, &self.tampon);
        }
        let (seritler, kalan) = veri.as_chunks();
        for serit in seritler {
            Xxh64::serit(&mut self.durum, serit);
        }
        self.tampon[..kalan.len()].copy_from_slice(kalan);
    }

    fn bitir(&self) -> u64 {
        let mut ozet = if self.boy < 32 {
            P5
        } else {
            let [a, b, c, d] = self.durum;
            let ilk = (a.rotate_left(1).wrapping_add(b.rotate_left(7)))
                .wrapping_add(c.rotate_left(12))
                .wrapping_add(d.rotate_left(18));
            (self.durum.iter()).fold(ilk, |ozet, &durum| {
                (ozet ^ tur(0, durum)).wrapping_mul(P1).wrapping_add(P4)
            })
        };
        ozet = ozet.wrapping_add(self.boy);
        let (sekizler, kalan) = self.tampon[..(self.boy % 32) as usize].as_chunks::<8>();
        for &sekiz in sekizler {
            ozet ^= tur(0, u64::from_le_bytes(sekiz));
            ozet = ozet.rotate_left(27).wrapping_mul(P1).wrapping_add(P4);
        }
        let (dortler, kalan) = kalan.as_chunks::<4>();
        for &dort in dortler {
            ozet ^= u64::from(u32::from_le_bytes(dort)).wrapping_mul(P1);
            ozet = ozet.rotate_left(23).wrapping_mul(P2).wrapping_add(P3);
        }
        for &bayt in kalan {
            ozet = (ozet ^ u64::from(bayt).wrapping_mul(P5))
                .rotate_left(11)
                .wrapping_mul(P1);
        }
        ozet = (ozet ^ ozet >> 33).wrapping_mul(P2);
        ozet = (ozet ^ ozet >> 29).wrapping_mul(P3);
        ozet ^ ozet >> 32
    }
}
