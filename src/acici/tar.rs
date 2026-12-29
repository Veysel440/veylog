//! tar arşivleri (`.tar`, `.tar.gz`, `.tar.zst`...): içlerindeki her dosya ayrı bir logdur.
//!
//! Arşiv 512 baytlık parçalardan oluşur: her dosyanın bir başlığı, sonra 512'nin katına sıfırla
//! doldurulmuş metni vardır; sonda boş parçalar gelir. Uzun adları ve büyük boyları önündeki
//! başka başlıklar taşır (POSIX'in `pax`ı, GNU'nun `L`si).
//!
//! **Dizin yoktur.** İçindekiler ancak baştan sona bakılarak bulunur, sıkıştırılmışsa hepsi açılır.
//! Dosyaların her birine yeniden baştan açarak gitmek, dosya sayısının karesiyle büyürdü. Bu
//! yüzden bir arşivin dosyaları açık tek bir akışı sırayla kullanır (`TarArsivi`): arşivdeki
//! sıralarıyla okunurlarsa akış hiç geriye dönmez.

use std::fmt;
use std::io::{self, BufRead, Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex, PoisonError};

use super::{AciciHatasi, Okunan, Tur, bas_oku, eklenen_mi};
use crate::datetime::DateTime;

pub const PARCA: usize = 512;
/// Uzun bir adı taşıyan başlığın metni bundan büyük olamaz.
const EN_BUYUK_EK: u64 = 1 << 20;
/// Dosyanın bu kadarı saklanır: okunmadan önce başına birkaç kez bakılır.
const BAS_BOYU: u64 = 64 << 10;

/// Verinin ilk 512 baytı bir tar başlığı mı? Baytlarının toplamı içinde yazar.
pub fn tar_mi(bas: &[u8]) -> bool {
    bas.first_chunk()
        .is_some_and(|baslik| baslik[0] != 0 && toplam_tutar(baslik))
}

fn toplam_tutar(baslik: &[u8; PARCA]) -> bool {
    let toplam = |aralik: &[u8]| aralik.iter().map(|&bayt| u64::from(bayt)).sum::<u64>();
    // Toplamın kendisi boşluk sayılır
    let beklenen = toplam(&baslik[..148]) + 8 * u64::from(b' ') + toplam(&baslik[156..]);
    sayi(&baslik[148..156]) == Some(beklenen)
}

/// Sekizlik düzende bir sayı; sığmayanlar ikilik yazılır, ilk biti 1'dir (GNU).
fn sayi(alan: &[u8]) -> Option<u64> {
    if alan[0] & 0x80 != 0 {
        return alan.iter().enumerate().try_fold(0u64, |sayi, (no, &bayt)| {
            let bayt = if no == 0 { bayt & 0x7f } else { bayt };
            Some(sayi.checked_mul(256)? + u64::from(bayt))
        });
    }
    let metin = std::str::from_utf8(alan).ok()?;
    let metin = metin.trim_matches(['\0', ' ']);
    if metin.is_empty() {
        return Some(0);
    }
    u64::from_str_radix(metin, 8).ok()
}

/// Sıfırla biten bir metin.
fn metin(alan: &[u8]) -> &[u8] {
    alan.split(|&bayt| bayt == 0).next().unwrap_or(alan)
}

/// Arşivin sıradaki girdisi.
struct Girdi {
    ad: Vec<u8>,
    boy: u64,
    /// Bir dosya; klasör, bağlantı ya da aygıt değil.
    dosya: bool,
    tarih: Option<DateTime>,
    /// Başlıklarının tuttuğu bayt.
    baslik_boyu: u64,
}

impl Girdi {
    /// Metni, doldurulmuş haliyle.
    fn dolu_boy(&self) -> Result<u64, AciciHatasi> {
        self.boy
            .checked_next_multiple_of(PARCA as u64)
            .ok_or(AciciHatasi::Bozuk)
    }

    fn log_mu(&self) -> bool {
        self.dosya && !eklenen_mi(&self.ad)
    }
}

/// Sıradaki girdinin başlıklarını okur; arşiv bittiyse None. Sonundaki boş parça yoksa arşiv
/// yarımdır.
fn sonraki(akis: &mut (impl Read + ?Sized)) -> io::Result<Option<Girdi>> {
    let (mut uzun_ad, mut uzun_boy) = (None, None);
    let mut baslik_boyu = 0;
    loop {
        let mut baslik = [0; PARCA];
        if bas_oku(akis, &mut baslik)? < PARCA {
            return Err(AciciHatasi::Yarim.into());
        }
        baslik_boyu += PARCA as u64;
        if baslik == [0; PARCA] {
            return Ok(None);
        }
        if !toplam_tutar(&baslik) {
            return Err(AciciHatasi::Bozuk.into());
        }
        let boy = sayi(&baslik[124..136]).ok_or(AciciHatasi::Bozuk)?;
        let tur = baslik[156];
        if matches!(tur, b'x' | b'L') {
            if boy > EN_BUYUK_EK {
                return Err(AciciHatasi::Bozuk.into());
            }
            let mut ek = vec![0; boy.next_multiple_of(PARCA as u64) as usize];
            if bas_oku(akis, &mut ek)? < ek.len() {
                return Err(AciciHatasi::Yarim.into());
            }
            baslik_boyu += ek.len() as u64;
            let ek = &ek[..boy as usize];
            if tur == b'L' {
                uzun_ad = Some(metin(ek).to_vec());
            } else {
                pax_oku(ek, &mut uzun_ad, &mut uzun_boy)?;
            }
            continue;
        }
        // Delikli dosya: metni parça parça yazılmıştır
        if tur == b'S' {
            return Err(AciciHatasi::Desteklenmez.into());
        }
        let ad = uzun_ad.unwrap_or_else(|| {
            let (ad, onek) = (metin(&baslik[..100]), metin(&baslik[345..500]));
            if baslik[257..263] == *b"ustar\0" && !onek.is_empty() {
                [onek, b"/", ad].concat()
            } else {
                ad.to_vec()
            }
        });
        // Bağlantıların, aygıtların ve klasörlerin boyu yazsa da metni yoktur
        let metinsiz = matches!(tur, b'1'..=b'6');
        return Ok(Some(Girdi {
            dosya: matches!(tur, b'0' | 0 | b'7') && !ad.ends_with(b"/"),
            ad: ad
                .strip_prefix(b"./")
                .map_or_else(|| ad.clone(), <[u8]>::to_vec),
            boy: if metinsiz { 0 } else { uzun_boy.unwrap_or(boy) },
            tarih: sayi(&baslik[136..148])
                .and_then(|an| i64::try_from(an).ok())
                .filter(|an| (0..1 << 37).contains(an))
                .map(DateTime::from_epoch_seconds),
            baslik_boyu,
        }));
    }
}

/// `pax`ın satırları: `30 path=uzun/bir/yol.log\n`, baştaki sayı satırın boyudur.
fn pax_oku(
    mut ek: &[u8],
    ad: &mut Option<Vec<u8>>,
    boy: &mut Option<u64>,
) -> Result<(), AciciHatasi> {
    let oku = |ek: &[u8]| {
        let bosluk = ek.iter().position(|&bayt| bayt == b' ')?;
        let satir_boyu: usize = std::str::from_utf8(&ek[..bosluk]).ok()?.parse().ok()?;
        let satir = ek.get(bosluk + 1..satir_boyu)?.strip_suffix(b"\n")?;
        let esit = satir.iter().position(|&bayt| bayt == b'=')?;
        Some((
            satir_boyu,
            satir[..esit].to_vec(),
            satir[esit + 1..].to_vec(),
        ))
    };
    while !ek.is_empty() {
        let (satir_boyu, anahtar, deger) = oku(ek).ok_or(AciciHatasi::Bozuk)?;
        match &anahtar[..] {
            b"path" => *ad = Some(deger),
            b"size" => {
                let sayi = std::str::from_utf8(&deger)
                    .ok()
                    .and_then(|d| d.parse().ok());
                *boy = Some(sayi.ok_or(AciciHatasi::Bozuk)?);
            }
            anahtar if anahtar.starts_with(b"GNU.sparse.") => {
                return Err(AciciHatasi::Desteklenmez);
            }
            _ => {}
        }
        ek = &ek[satir_boyu..];
    }
    Ok(())
}

/// Arşivin içindeki bir dosya.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TarUyesi {
    pub ad: String,
    pub tarih: Option<DateTime>,
    /// Metninin açılmış arşivdeki yeri.
    yer: u64,
    boy: u64,
}

/// Arşivi baştan sona dolaşıp içindeki logları bulur.
fn uyeler(akis: &mut dyn Okunan) -> io::Result<Vec<TarUyesi>> {
    let (mut yer, mut bulunan) = (0u64, Vec::new());
    akis.seek(SeekFrom::Start(0))?;
    while let Some(girdi) = sonraki(akis)? {
        yer += girdi.baslik_boyu;
        if girdi.log_mu() {
            bulunan.push(TarUyesi {
                ad: String::from_utf8_lossy(&girdi.ad).into_owned(),
                tarih: girdi.tarih,
                yer,
                boy: girdi.boy,
            });
        }
        yer = yer
            .checked_add(girdi.dolu_boy()?)
            .filter(|yer| *yer <= i64::MAX as u64)
            .ok_or(AciciHatasi::Bozuk)?;
        akis.seek(SeekFrom::Start(yer))?;
    }
    if bulunan.is_empty() {
        return Err(AciciHatasi::DosyaSayisi(0).into());
    }
    Ok(bulunan)
}

/// Dosyalarının sırayla kullandığı açık arşiv. Bir dosya okunurken akış ondadır, bitince geri
/// konur; o sırada ikinci bir dosya açılırsa arşiv yeniden açılır.
pub struct TarArsivi {
    bosta: Mutex<Option<Box<dyn Okunan>>>,
}

impl fmt::Debug for TarArsivi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TarArsivi")
    }
}

impl TarArsivi {
    /// `akis`: açılmış arşiv.
    pub fn new(mut akis: Box<dyn Okunan>) -> io::Result<(Arc<TarArsivi>, Vec<TarUyesi>)> {
        let uyeler = uyeler(&mut *akis)?;
        let bosta = Mutex::new(Some(akis));
        Ok((Arc::new(TarArsivi { bosta }), uyeler))
    }

    fn yuva(&self) -> std::sync::MutexGuard<'_, Option<Box<dyn Okunan>>> {
        self.bosta.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Dosyanın başında durur. `ac`: arşivi yeniden açar.
    pub fn uye(
        self: &Arc<Self>,
        uye: &TarUyesi,
        ac: impl FnOnce() -> io::Result<Box<dyn Okunan>>,
    ) -> io::Result<UyeOkuyucu> {
        let bosta = self.yuva().take();
        let mut akis = match bosta {
            Some(akis) => akis,
            None => ac()?,
        };
        akis.seek(SeekFrom::Start(uye.yer))?;
        let mut bas = Vec::new();
        (&mut akis)
            .take(uye.boy.min(BAS_BOYU))
            .read_to_end(&mut bas)?;
        Ok(UyeOkuyucu {
            arsiv: Arc::clone(self),
            akis: Some(akis),
            akis_konumu: bas.len() as u64,
            bas,
            uye: uye.clone(),
            konum: 0,
        })
    }
}

/// Arşivin içindeki bir dosya, tek başına bir dosyaymış gibi.
pub struct UyeOkuyucu {
    arsiv: Arc<TarArsivi>,
    /// Yalnızca bırakılırken None.
    akis: Option<Box<dyn Okunan>>,
    /// Dosyanın ilk `BAS_BOYU` baytı.
    bas: Vec<u8>,
    uye: TarUyesi,
    /// Sıradaki baytın dosyadaki yeri ve akışın durduğu yer; `bas`ın dışına çıkınca eşitlenir.
    konum: u64,
    akis_konumu: u64,
}

impl Drop for UyeOkuyucu {
    fn drop(&mut self) {
        *self.arsiv.yuva() = self.akis.take();
    }
}

impl BufRead for UyeOkuyucu {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if let Some(hazir) = self.bas.get(self.konum as usize..)
            && !hazir.is_empty()
        {
            return Ok(hazir);
        }
        let kalan = self.uye.boy - self.konum;
        if kalan == 0 {
            return Ok(&[]);
        }
        let akis = self.akis.as_mut().expect("bırakılmadı");
        if self.akis_konumu != self.konum {
            akis.seek(SeekFrom::Start(self.uye.yer + self.konum))?;
            self.akis_konumu = self.konum;
        }
        let hazir = akis.fill_buf()?;
        if hazir.is_empty() {
            return Err(AciciHatasi::Yarim.into());
        }
        let adet = usize::try_from(kalan).map_or(hazir.len(), |kalan| hazir.len().min(kalan));
        Ok(&hazir[..adet])
    }

    fn consume(&mut self, adet: usize) {
        if self.konum >= self.bas.len() as u64 {
            self.akis.as_mut().expect("bırakılmadı").consume(adet);
            self.akis_konumu += adet as u64;
        }
        self.konum += adet as u64;
    }
}

impl Read for UyeOkuyucu {
    fn read(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
        let adet = self.fill_buf()?.read(hedef)?;
        self.consume(adet);
        Ok(adet)
    }
}

impl Seek for UyeOkuyucu {
    fn seek(&mut self, yer: SeekFrom) -> io::Result<u64> {
        let hedef = match yer {
            SeekFrom::Start(yer) => Some(yer),
            SeekFrom::Current(fark) => self.konum.checked_add_signed(fark),
            SeekFrom::End(fark) => self.uye.boy.checked_add_signed(fark),
        };
        self.konum = hedef.ok_or(io::ErrorKind::InvalidInput)?.min(self.uye.boy);
        Ok(self.konum)
    }
}

/// Borudan gelen bir arşiv: içindeki dosyaların metinleri, arşivdeki sırayla art arda. Bir
/// dosyanın yarım kalan son satırı sonrakinin ilk satırına yapışmaz.
pub struct TarMetni<R> {
    akis: R,
    /// Sıradaki dosyanın okunmamış baytı ve ardındaki dolgu.
    kalan: u64,
    dolgu: u64,
    /// Verilen son bayt bir satır sonu mu?
    satir_bitti: bool,
    bitti: bool,
}

impl<R: BufRead> TarMetni<R> {
    pub fn new(akis: R) -> Self {
        TarMetni {
            akis,
            kalan: 0,
            dolgu: 0,
            satir_bitti: true,
            bitti: false,
        }
    }

    fn atla(&mut self, adet: u64) -> io::Result<()> {
        let atlanan = io::copy(&mut (&mut self.akis).take(adet), &mut io::sink())?;
        if atlanan < adet {
            return Err(AciciHatasi::Yarim.into());
        }
        Ok(())
    }

    /// Metni olan sıradaki dosyaya geçer.
    fn sonraki_dosya(&mut self) -> io::Result<()> {
        while self.kalan == 0 && !self.bitti {
            self.atla(self.dolgu)?;
            self.dolgu = 0;
            let Some(girdi) = sonraki(&mut self.akis)? else {
                self.bitti = true;
                // Arkasındaki boş parçalar: boruya yazan program hata almasın
                io::copy(&mut self.akis, &mut io::sink())?;
                break;
            };
            let dolu_boy = girdi.dolu_boy()?;
            if girdi.log_mu() {
                self.kalan = girdi.boy;
                self.dolgu = dolu_boy - girdi.boy;
                if self.kalan > 0 && Tur::bul(self.akis.fill_buf()?).is_some() {
                    return Err(AciciHatasi::TarBorusu.into());
                }
            } else {
                self.atla(dolu_boy)?;
            }
        }
        Ok(())
    }
}

impl<R: BufRead> BufRead for TarMetni<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.kalan == 0 {
            if !self.satir_bitti {
                return Ok(b"\n");
            }
            self.sonraki_dosya()?;
            if self.bitti {
                return Ok(&[]);
            }
        }
        let hazir = self.akis.fill_buf()?;
        if hazir.is_empty() {
            return Err(AciciHatasi::Yarim.into());
        }
        let adet = usize::try_from(self.kalan).map_or(hazir.len(), |k| hazir.len().min(k));
        self.satir_bitti = hazir[adet - 1] == b'\n';
        Ok(&hazir[..adet])
    }

    fn consume(&mut self, adet: usize) {
        if self.kalan == 0 {
            // Araya eklenen satır sonu
            self.satir_bitti |= adet > 0;
            return;
        }
        self.akis.consume(adet);
        self.kalan -= adet as u64;
    }
}

impl<R: BufRead> Read for TarMetni<R> {
    fn read(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
        let adet = self.fill_buf()?.read(hedef)?;
        self.consume(adet);
        Ok(adet)
    }
}

#[cfg(test)]
mod testler {
    use std::io::Cursor;

    use super::super::{Acik, borudan, hata_nedeni};
    use super::*;

    fn baslik(ad: &[u8], tur: u8, boy: usize) -> [u8; PARCA] {
        let mut parca = [0; PARCA];
        parca[..ad.len()].copy_from_slice(ad);
        parca[124..135].copy_from_slice(format!("{boy:011o}").as_bytes());
        // 2026-12-29 10:00:00
        parca[136..147].copy_from_slice(format!("{:011o}", 1_798_538_400).as_bytes());
        parca[156] = tur;
        parca[257..265].copy_from_slice(b"ustar\x0000");
        toplam_yaz(&mut parca);
        parca
    }

    fn toplam_yaz(parca: &mut [u8; PARCA]) {
        parca[148..156].fill(b' ');
        let toplam: u32 = parca.iter().map(|&bayt| u32::from(bayt)).sum();
        parca[148..155].copy_from_slice(format!("{toplam:06o}\0").as_bytes());
    }

    fn girdi(ad: &[u8], tur: u8, metin: &[u8]) -> Vec<u8> {
        let mut parca = [&baslik(ad, tur, metin.len())[..], metin].concat();
        parca.resize(parca.len().next_multiple_of(PARCA), 0);
        parca
    }

    fn arsiv(girdiler: &[(&[u8], u8, &[u8])]) -> Vec<u8> {
        let mut arsiv: Vec<u8> = girdiler
            .iter()
            .flat_map(|(ad, tur, metin)| girdi(ad, *tur, metin))
            .collect();
        arsiv.resize(arsiv.len() + 2 * PARCA, 0);
        arsiv
    }

    /// `(ad, metin)`; dosyalar verilen sırayla açılır.
    fn oku(arsiv: &[u8]) -> io::Result<Vec<(String, Vec<u8>)>> {
        let ac = || Box::new(Cursor::new(arsiv.to_vec())) as Box<dyn Okunan>;
        let (acik, uyeler) = TarArsivi::new(ac())?;
        uyeler
            .iter()
            .map(|uye| {
                let mut metin = Vec::new();
                acik.uye(uye, || panic!("arşiv yeniden açıldı"))?
                    .read_to_end(&mut metin)?;
                Ok((uye.ad.clone(), metin))
            })
            .collect()
    }

    fn borudan_oku(arsiv: &[u8]) -> io::Result<Vec<u8>> {
        let mut metin = Vec::new();
        borudan(Box::new(Cursor::new(arsiv.to_vec())))?.read_to_end(&mut metin)?;
        Ok(metin)
    }

    #[test]
    fn dosyalar_bulunur() {
        let uzun = vec![b'x'; 70_000];
        let uzun_ad = format!("{}/a.log", "klasor".repeat(30));
        let pax = |satir: &str| {
            let boy = (satir.len()..).find(|boy| satir.len() + boy.to_string().len() + 2 == *boy);
            format!("{} {satir}\n", boy.unwrap())
        };
        let pax_adi = pax(&format!("path={uzun_ad}")) + &pax("mtime=1.5");
        let arsiv = arsiv(&[
            (b"./", b'5', b""),
            (b"./a.log", b'0', b"bir\n"),
            (b"./._a.log", b'0', b"\0\x05"),
            (b"eski/", 0, b""),
            (b"eski/b.log", 0, b""),
            (b"bag", b'2', b""),
            (b"PaxHeaders/x", b'x', pax_adi.as_bytes()),
            (b"kisa", b'0', &uzun),
            (b"././@LongLink", b'L', format!("{uzun_ad}\0").as_bytes()),
            (b"kisa", b'0', b"uc"),
            (b"g", b'g', pax("comment=a").as_bytes()),
            (b"c.log", b'7', b"dort\n"),
        ]);
        let beklenen = [
            ("a.log", &b"bir\n"[..]),
            ("eski/b.log", b""),
            (&uzun_ad, &uzun),
            (&uzun_ad, b"uc"),
            ("c.log", b"dort\n"),
        ]
        .map(|(ad, metin)| (ad.to_owned(), metin.to_vec()));
        assert!(oku(&arsiv).unwrap() == beklenen);
        // Borudan: art arda, yarım satırlar tamamlanarak
        let metin = [b"bir\n", &uzun[..], b"\nuc\ndort\n"].concat();
        assert!(borudan_oku(&arsiv).unwrap() == metin);
    }

    #[test]
    fn onek_ikilik_boy_ve_tarih() {
        let mut parca = baslik(b"a.log", b'0', 3);
        parca[345..352].copy_from_slice(b"var/log");
        parca[124..136].copy_from_slice(b"\x80\0\0\0\0\0\0\0\0\0\0\x03");
        toplam_yaz(&mut parca);
        let mut arsiv = [&parca[..], b"abc"].concat();
        arsiv.resize(4 * PARCA, 0);
        assert_eq!(
            oku(&arsiv).unwrap(),
            [("var/log/a.log".to_owned(), b"abc".to_vec())]
        );
        let (_, uyeler) = TarArsivi::new(Box::new(Cursor::new(arsiv))).unwrap();
        assert_eq!(uyeler[0].tarih.unwrap().to_string(), "2026-12-29 10:00:00");
    }

    /// Bir dosyanın her yerine gidilebilir; iki dosya aynı anda okunabilir.
    #[test]
    fn dosyada_gezilir() {
        let metin: Vec<u8> = (0..200_000u32).flat_map(|no| no.to_le_bytes()).collect();
        let arsiv = arsiv(&[(b"a", b'0', &metin), (b"b", b'0', &metin[4..])]);
        let ac = || Ok(Box::new(Cursor::new(arsiv.clone())) as Box<dyn Okunan>);
        let (acik, uyeler) = TarArsivi::new(ac().unwrap()).unwrap();
        let mut a = acik.uye(&uyeler[0], ac).unwrap();
        let mut b = acik.uye(&uyeler[1], ac).unwrap();
        for yer in [
            0, 10, 65_535, 65_536, 65_537, 300_000, 5, 799_990, 800_000, 900_000,
        ] {
            for (okuyucu, metin) in [(&mut a, &metin[..]), (&mut b, &metin[4..])] {
                let gidilen = okuyucu.seek(SeekFrom::Start(yer)).unwrap() as usize;
                assert_eq!(gidilen, metin.len().min(yer as usize));
                let mut parca = Vec::new();
                okuyucu.take(100_000).read_to_end(&mut parca).unwrap();
                let son = metin.len().min(gidilen + 100_000);
                assert!(parca == metin[gidilen..son], "{yer}");
            }
        }
    }

    #[test]
    fn yarim_bozuk_ve_okunmayan() {
        let neden = |sonuc: io::Result<Vec<u8>>| hata_nedeni(&sonuc.unwrap_err()).unwrap();
        let tek_tek = |arsiv: &[u8]| oku(arsiv).map(|_| Vec::new());
        let tam = arsiv(&[(b"a", b'0', &[b'a'; 600]), (b"b", b'0', b"b\n")]);
        // İlk başlıktan sonra nereden kesilirse kesilsin
        for son in (PARCA..tam.len() - 2 * PARCA + 1).step_by(37) {
            assert_eq!(neden(tek_tek(&tam[..son])), AciciHatasi::Yarim, "{son}");
            assert_eq!(neden(borudan_oku(&tam[..son])), AciciHatasi::Yarim, "{son}");
        }
        // İkinci başlığın her baytı bozulunca
        for yer in 3 * PARCA..4 * PARCA {
            let mut bozuk = tam.clone();
            bozuk[yer] ^= 0x04;
            if let Err(hata) = tek_tek(&bozuk) {
                assert_eq!(hata_nedeni(&hata), Some(AciciHatasi::Bozuk), "{yer}");
            } else {
                // Toplamın ardındaki dolgu
                assert!((3 * PARCA + 148..3 * PARCA + 156).contains(&yer), "{yer}");
            }
        }
        for (girdiler, beklenen) in [
            (
                &[(&b"a"[..], b'S', &b""[..])][..],
                AciciHatasi::Desteklenmez,
            ),
            (
                &[(b"x", b'x', b"22 GNU.sparse.major=1\n")],
                AciciHatasi::Desteklenmez,
            ),
            (&[(b"x", b'x', b"99 path=a\n")], AciciHatasi::Bozuk),
            (&[(b"x", b'x', b"path")], AciciHatasi::Bozuk),
            (&[(b"a/", b'5', b"")], AciciHatasi::DosyaSayisi(0)),
        ] {
            assert_eq!(neden(tek_tek(&arsiv(girdiler))), beklenen);
        }
        let gzli = arsiv(&[(b"a.gz", b'0', b"\x1f\x8b\x08\0")]);
        assert_eq!(neden(borudan_oku(&gzli)), AciciHatasi::TarBorusu);
        // Boyu taşan bir dosya
        let mut parca = baslik(b"a", b'0', 0);
        parca[124..136].copy_from_slice(&[0xff; 12]);
        toplam_yaz(&mut parca);
        assert_eq!(neden(tek_tek(&parca)), AciciHatasi::Bozuk);
    }

    #[test]
    fn duz_metin_tar_sayilmaz() {
        let satir = "[2026-12-29 10:00:00] a.ERROR: b\n".repeat(40);
        assert!(!tar_mi(satir.as_bytes()));
        assert!(!tar_mi(&[0; PARCA]));
        assert!(!tar_mi(&baslik(b"a", b'0', 0)[..511]));
        assert!(tar_mi(&baslik(b"a", b'0', 0)));
        assert_eq!(borudan_oku(satir.as_bytes()).unwrap(), satir.as_bytes());
    }

    /// Sıkıştırılmış bir arşiv: dosyalar sırayla okununca akış geriye dönmez.
    #[test]
    fn sikistirilmis_arsiv_bir_kez_acilir() {
        struct Sayan(Cursor<Vec<u8>>, Arc<Mutex<u32>>);
        impl Read for Sayan {
            fn read(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
                self.0.read(hedef)
            }
        }
        impl Seek for Sayan {
            fn seek(&mut self, yer: SeekFrom) -> io::Result<u64> {
                *self.1.lock().unwrap() += 1;
                self.0.seek(yer)
            }
        }
        let metinler: Vec<Vec<u8>> = (0..20).map(|no| vec![b'a' + no; 150_000]).collect();
        let girdiler: Vec<(&[u8], u8, &[u8])> =
            metinler.iter().map(|m| (&b"a"[..], b'0', &m[..])).collect();
        let arsiv = arsiv(&girdiler);
        // Ham bloklu bir lz4 çerçevesi
        let mut sikisik = b"\x04\x22\x4d\x18\x60\x40\x82".to_vec();
        for blok in arsiv.chunks(64 << 10) {
            sikisik.extend((blok.len() as u32 | 1 << 31).to_le_bytes());
            sikisik.extend(blok);
        }
        sikisik.extend([0; 4]);
        let sayac = Arc::new(Mutex::new(0));
        let kaynak = Sayan(Cursor::new(sikisik), Arc::clone(&sayac));
        let akis = Acik::<super::super::Lz4, _>::new(kaynak, None);
        let (acik, uyeler) = TarArsivi::new(Box::new(akis)).unwrap();
        for tur in 0..2 {
            for (uye, metin) in uyeler.iter().zip(&metinler) {
                let mut okuyucu = acik.uye(uye, || panic!()).unwrap();
                // Önce başına bakılır, sonra baştan okunur
                okuyucu.read_exact(&mut [0; 1000]).unwrap();
                okuyucu.seek(SeekFrom::Start(0)).unwrap();
                if tur == 1 {
                    let mut okunan = Vec::new();
                    okuyucu.read_to_end(&mut okunan).unwrap();
                    assert!(okunan == *metin);
                }
            }
        }
        // Her dolaşmanın başında bir kez
        assert_eq!(*sayac.lock().unwrap(), 2);
    }
}
