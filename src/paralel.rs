//! Girdiyi birden çok çekirdekle okur; sonuç tek iş parçacığıyla okunmuş gibidir (`okuyucu::oku`).
//!
//! Bir kaydın işi ikiye ayrılır. Satırları ayırmak, kaydı ayrıştırmak, mesajını maskelemek ve
//! istisnasını bulmak yalnızca kaydın kendisine bağlıdır ve sürenin büyük kısmıdır: bunu işçi
//! iş parçacıkları yapar. Drain'in kümeleri, numaralar, bellek bütçesi ve seyrek dizin ise
//! kayıtların sırasına bağlıdır: işlenmiş kayıtları depoya ana iş parçacığı, logdaki sırayla katar
//! (`Depo::parcayi_kat`). İş parçacığı sayısı bu yüzden sonucu değiştirmez.
//!
//! **Nereden bölünür?** Bir satırın ne olduğu önceki satırlara bağlı olabilir. Girdi, yeni bir
//! kaydın başladığı bir satırdan bölünür (`Bas`):
//!
//! - Metin biçiminde bir başlık satırı önceki her şeyi kapatır; ondan sonrası öncekilere bağlı
//!   değildir.
//! - Öteki biçimlerde (JSON satırları, erişim logları) satır, ancak öncekilerin bağlamı biliniyorsa
//!   bir kaydın başıdır. Bağlam son katılan parçadan **tahmin edilir**, parça katılırken denetlenir.
//!   Tutmadıysa (log ortasında biçim değiştirdi, satır açık bir JSON nesnesinin içindeydi) işçinin
//!   sonucu atılır, parça önceki parçanın bıraktığı yerden satır satır okunur.
//!
//! Bölünecek yer bulunamazsa (megabaytlarca süren tek bir kayıt) parça yine satır satır okunur.
//!
//! **Okuma.** Girdiyi (boruyu, sıkıştırılmış dosyayı açanı) bir başka iş parçacığı önden okur
//! (`OnOkuyan`): kayıtlar katılırken boruya yazan program beklemez.
//!
//! **Bellek.** Aynı anda en çok işçi sayısının iki katı kadar parça vardır; ana iş parçacığı yenisini
//! almadan önce sıradakini katar. Önden okunan da sınırlıdır.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::io::{self, BufRead, Cursor, Read};
use std::num::NonZeroU32;
use std::ops::Range;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Mutex, PoisonError};
use std::thread;

use crate::datetime::{self, DateTime, TimeZone, ZoneConverter};
use crate::depo::Depo;
use crate::distinct::{self, IdentityHasher};
use crate::filtre::CozulmusFiltre;
use crate::kayit::{
    BASLIK_SINIRI, Baglam, Kayit, KayitAlici, KayitBilgisi, KayitToplayici, Seviye, bayt_siniri,
    satir_basi,
};
use crate::mask::Masker;
use crate::ogrenme::Ogrenilen;
use crate::okuyucu::{self, OkumaSonucu, SatirOkuyucu};
use crate::parmak_izi::{Istisna, IstisnaTaslagi, gosterilecek_metin};
use crate::satir_bicimi::{SatirBicimi, Tanima};
use crate::zincir::Zincir;

/// Bir parçanın boyu, bayt olarak.
const PARCA: usize = 1 << 20;
/// Girdinin bu kadarlık başı tek başına okunur: bağlam öğrenilir, küçük bir log için iş parçacığı
/// başlatılmaz.
const ILK_PARCA: usize = 256 << 10;
/// Önden okunan bir blok parçanın dörtte biridir; en çok bu kadarı bekler.
const EN_COK_BLOK: usize = 16;
/// İşçi sayısının sınırı. Sıralı iş toplamın onda biri kadardır, daha çoğu onu bekler; bellek de
/// işçiyle birlikte artar.
const EN_COK_ISCI: usize = 8;
/// Bölünecek yer parçanın sonundan geriye doğru en çok bu kadar satırda aranır.
const ARANAN_SATIR: usize = 1 << 14;
/// Metin biçiminde olmayan bir satırın kayıt başlatıp başlatmadığını anlamak ayrıştırmayı gerektirir:
/// o kadar pahalı bir bakış en çok bu kadar satıra yapılır.
const AYRISTIRILAN_SATIR: usize = 256;

/// Girdiyi baştan sona okuyup kayıtlarını depoya verir: `okuyucu::oku` gibi, birden çok çekirdekle.
pub fn oku<R: BufRead + Send>(
    girdi: R,
    bicim: &SatirBicimi,
    depo: &mut Depo,
) -> io::Result<OkumaSonucu> {
    // İşletim sistemi süreci birkaç çekirdeğe sınırladıysa (`taskset`, cgroup) o kadar
    let cekirdek = thread::available_parallelism().map_or(1, usize::from);
    oku_ile(
        girdi,
        bicim,
        depo,
        cekirdek.min(EN_COK_ISCI),
        PARCA,
        ILK_PARCA,
    )
}

/// Bir parçanın ilk satırı neden bir kaydın başıdır?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bas {
    /// Metin biçiminde bir başlık: önceki satırlar ne olursa olsun.
    Baslik,
    /// Önceki satırların bağlamı buysa ve açık bir JSON nesnesi yoksa.
    Tahmin(Baglam),
    /// Değildir ya da bilinmiyor: parça satır satır okunur.
    Belirsiz,
}

/// İşçiye verilen bir parça.
struct Is {
    no: usize,
    metin: Vec<u8>,
    konum: u64,
    bas: Bas,
    /// Tahmin: önceki satırlarda log karışık mı (`KayitToplayici::karisik`)?
    karisik: bool,
    cevirici: ZoneConverter,
}

/// Bir parçanın işlenmiş kayıtları.
pub struct Islenmis {
    pub kayitlar: Vec<IslenmisKayit>,
    /// Parçanın birbirinden farklı kayıtları: aynı seviye, maskeli mesaj, istisna, istisna metni ve
    /// önceki istisnalar.
    pub cesitler: Vec<Cesit>,
    /// Çeşitlerin istisnaları, her biri bir kez: aynı istisna başka mesajlarla ve metinlerle de gelir,
    /// yığın izi ise bir kaydın en uzun parçasıdır.
    pub istisnalar: Vec<IstisnaTaslagi>,
    /// İstisnaların önceki istisnaları, her biri bir kez.
    zincirler: Vec<Zincir<'static>>,
    /// Çeşitlerin maskeli mesajları ve istisna metinleri art arda.
    pub maskeliler: String,
    /// Filtreye uymadığı için burada elenen kayıtların en yenisi, raporun saat diliminde.
    pub elenen_en_yeni: Option<DateTime>,
    /// Onların zaman sınırlarına uyup yalnızca seviyesiyle elenenlerinden en eskisi ve en yenisi,
    /// logdaki sırayla. Ötekiler raporun baktığı süreyi (`depo::Aralik`) değiştiremez.
    pub elenenler: Vec<Elenen>,
    /// Kullanıcısı yazan kayıtlar: (`kayitlar`daki sırası, `Kayit::kullanici`).
    pub kullanicilar: Vec<(u32, u64)>,
    /// Bozuk JSON kayıtlarının zamanları: (`kayitlar`daki sırası, zaman).
    bozuk_zamanlari: Vec<(u32, String)>,
    /// Elenen kayıtlardan da.
    pub ogrenilen: Ogrenilen,
    metin: Vec<u8>,
    konum: u64,
    bicim: SatirBicimi,
}

pub struct IslenmisKayit {
    /// Logda yazıldığı gibi; raporun saat dilimine ana iş parçacığı çevirir.
    pub zaman: DateTime,
    pub dilim: Option<TimeZone>,
    /// Ham (güvenli raporda maskeli) mesajın özeti (`distinct::hash`).
    pub ozet: u64,
    pub cesit: u32,
    /// Satırının parçadaki yeri.
    konum: u32,
    parca: u32,
    baglam: Baglam,
}

pub struct Cesit {
    pub seviye: Seviye,
    /// `Islenmis::maskeliler`deki yeri.
    maskeli: Range<usize>,
    /// Maskeleme mesajı değiştirdi mi?
    pub maskelendi: bool,
    /// `Islenmis::istisnalar`daki sırası.
    pub istisna: Option<u32>,
    /// `Islenmis::zincirler`deki sırası, birden başlayarak: sıfır olmayan bir sayının yokluğu yer tutmaz.
    zincir: Option<NonZeroU32>,
    /// İstisnanın mesajın söylemediği metninin `Islenmis::maskeliler`deki yeri; yoksa boş.
    istisna_metni: Range<usize>,
}

impl Islenmis {
    pub fn maskeli(&self, cesit: &Cesit) -> &str {
        &self.maskeliler[cesit.maskeli.clone()]
    }

    pub fn istisna_metni(&self, cesit: &Cesit) -> Option<&str> {
        let metin = &self.maskeliler[cesit.istisna_metni.clone()];
        (!metin.is_empty()).then_some(metin)
    }

    pub fn zincir(&self, cesit: &Cesit) -> Option<&Zincir<'static>> {
        (cesit.zincir).map(|no| &self.zincirler[no.get() as usize - 1])
    }

    /// Kaydın girdideki yeri ve bozuk bir JSON kaydıysa zamanı.
    pub fn yeri(&self, sira: usize) -> (KayitBilgisi, &str) {
        let kayit = &self.kayitlar[sira];
        let bilgi = KayitBilgisi {
            sira,
            konum: self.konum + u64::from(kayit.konum),
            parca: kayit.parca,
            baglam: kayit.baglam,
        };
        let bozuk = (self.bozuk_zamanlari)
            .binary_search_by_key(&sira, |&(no, _)| no as usize)
            .map_or("", |yer| self.bozuk_zamanlari[yer].1.as_str());
        (bilgi, bozuk)
    }

    /// Kaydın ham mesajı. Seyrek gerekir (yeni bir alt grubun örneği): işçiler saklamaz, kayıt
    /// parçanın metninden yeniden okunur.
    pub fn mesaj(&self, sira: usize) -> String {
        struct Aranan {
            parca: u32,
            konum: u64,
            mesaj: Option<String>,
        }
        impl KayitAlici for Aranan {
            fn kayit(&mut self, kayit: &Kayit<'_>, bilgi: KayitBilgisi) {
                if (bilgi.konum, bilgi.parca) == (self.konum, self.parca) {
                    self.mesaj = Some(kayit.mesaj().to_owned());
                }
            }
        }
        let (bilgi, bozuk_zamani) = self.yeri(sira);
        let mut aranan = Aranan {
            parca: bilgi.parca,
            konum: bilgi.konum,
            mesaj: None,
        };
        let metin = &self.metin[self.kayitlar[sira].konum as usize..];
        let mut okuyucu = SatirOkuyucu::konumdan(metin, bilgi.konum);
        let mut toplayici = KayitToplayici::ortadan(self.bicim.clone(), bilgi.baglam, bozuk_zamani);
        while aranan.mesaj.is_none() {
            let satir = okuyucu.sonraki().expect("bellekteki bir metin okunur");
            let Some((satir, konum)) = satir else {
                toplayici.bitir(&mut aranan);
                break;
            };
            toplayici.satir(&satir, konum, &mut aranan);
        }
        aranan.mesaj.unwrap_or_default()
    }
}

/// Bir işçinin bir parçadan çıkardığı.
struct Sonuc {
    no: usize,
    bas: Bas,
    karisik: bool,
    islenmis: Islenmis,
    /// Parçanın sonundaki durum. Son kayıt burada bekler: devamı sonraki parçada olabilir.
    toplayici: KayitToplayici,
    gecersiz_utf8: bool,
}

/// Ana iş parçacığının durumu: kayıtları sırayla depoya katar.
struct Katan<'d> {
    depo: &'d mut Depo,
    toplayici: KayitToplayici,
    /// Önceki toplayıcıların satır sayıları.
    toplam: OkumaSonucu,
}

impl Katan<'_> {
    /// Satırları toplayıcının bıraktığı yerden okur.
    fn satir_satir(&mut self, metin: &[u8], konum: u64) -> io::Result<()> {
        let mut okuyucu = SatirOkuyucu::konumdan(metin, konum);
        while let Some((satir, konum)) = okuyucu.sonraki()? {
            self.toplayici.satir(&satir, konum, self.depo);
        }
        self.toplam.gecersiz_utf8 |= okuyucu.gecersiz_utf8();
        Ok(())
    }

    fn kat(&mut self, sonuc: Sonuc) -> io::Result<Vec<u8>> {
        let gecerli = match sonuc.bas {
            Bas::Baslik => true,
            Bas::Tahmin(baglam) => self.toplayici.baglam() == baglam && !self.toplayici.blok_acik(),
            Bas::Belirsiz => false,
        };
        if !gecerli || sonuc.karisik != self.toplayici.karisik() {
            self.satir_satir(&sonuc.islenmis.metin, sonuc.islenmis.konum)?;
            return Ok(sonuc.islenmis.metin);
        }
        // Parçanın ilk satırı yeni bir kayıttı: bekleyen kayıt bitti
        self.toplayici.bitir(self.depo);
        self.depo.parcayi_kat(&sonuc.islenmis);
        self.toplam.ekle(OkumaSonucu {
            sayilar: self.toplayici.sayilar(),
            gecersiz_utf8: sonuc.gecersiz_utf8,
        });
        self.toplayici = sonuc.toplayici;
        Ok(sonuc.islenmis.metin)
    }

    fn bitir(mut self) -> OkumaSonucu {
        self.toplayici.bitir(self.depo);
        self.toplam.ekle(OkumaSonucu {
            sayilar: self.toplayici.sayilar(),
            gecersiz_utf8: false,
        });
        self.toplam
    }
}

/// `oku`; testlerde küçük parçalarla ve belli sayıda işçiyle.
fn oku_ile<R: BufRead + Send>(
    mut girdi: R,
    bicim: &SatirBicimi,
    depo: &mut Depo,
    isci_sayisi: usize,
    parca_boyu: usize,
    ilk_parca: usize,
) -> io::Result<OkumaSonucu> {
    if isci_sayisi < 2 {
        return okuyucu::oku(girdi, bicim, depo);
    }
    let mut metin = Vec::new();
    let mut bitti = ekle(&mut girdi, &mut metin, ilk_parca)?;
    if bitti {
        return okuyucu::oku(Cursor::new(metin), bicim, depo);
    }
    let (maskeleyici, filtre) = (depo.maskeleyici().clone(), depo.filtre().copied());
    let mut katan = Katan {
        depo,
        toplayici: KayitToplayici::new(bicim.clone()),
        toplam: OkumaSonucu::default(),
    };
    let (is_ver, isler) = mpsc::channel::<Is>();
    let isler = &Mutex::new(isler);
    let (sonuc_ver, sonuclar) = mpsc::channel();
    thread::scope(move |alan| {
        // Hata olunca ve sonda düşer: işçiler biter
        let is_ver = is_ver;
        for _ in 0..isci_sayisi {
            let isci = Isci {
                bicim: bicim.clone(),
                maskeleyici: maskeleyici.clone(),
                filtre,
                sozluk: HashMap::default(),
                istisna_sirasi: HashMap::default(),
                zincir_sirasi: HashMap::default(),
                metinler: MetinHafizasi::default(),
            };
            let sonuc_ver = sonuc_ver.clone();
            alan.spawn(move || isci.calis(isler, &sonuc_ver));
        }
        drop(sonuc_ver);
        let mut girdi = OnOkuyan::baslat(alan, girdi, parca_boyu.div_ceil(4));
        let mut yolda = Yolda {
            sonuclar,
            hazir: BTreeMap::new(),
            verilen: 0,
            katilan: 0,
        };
        // Katılmış parçaların tamponları yeniden kullanılır
        let mut bos_tamponlar: Vec<Vec<u8>> = Vec::new();
        let mut konum = 0;
        let mut bas = Bas::Belirsiz;
        loop {
            let (kesim, sonraki_bas) = if bitti {
                (metin.len(), Bas::Belirsiz)
            } else {
                bolunecek_yer(bicim, katan.toplayici.baglam(), &metin, konum)
            };
            if bas == Bas::Belirsiz || kesim == 0 {
                while let Some(sonuc) = yolda.sonraki() {
                    bos_tamponlar.push(katan.kat(sonuc)?);
                }
            }
            if kesim == 0 && !bitti {
                // Satır parçadan uzun: sonuna kadar okunur (`SATIR_SINIRI`na kadar saklanır)
                let mut okuyucu =
                    SatirOkuyucu::konumdan(Cursor::new(&metin[..]).chain(&mut girdi), konum);
                if let Some((satir, konum)) = okuyucu.sonraki()? {
                    katan.toplayici.satir(&satir, konum, katan.depo);
                }
                katan.toplam.gecersiz_utf8 |= okuyucu.gecersiz_utf8();
                konum = okuyucu.konum();
                metin.clear();
            } else {
                let mut kalan = bos_tamponlar.pop().unwrap_or_default();
                kalan.clear();
                kalan.extend_from_slice(&metin[kesim..]);
                metin.truncate(kesim);
                if bas == Bas::Belirsiz {
                    katan.satir_satir(&metin, konum)?;
                    bos_tamponlar.push(metin);
                } else {
                    let cevirici = katan.depo.cevirici();
                    yolda.verilen += 1;
                    let parca = Is {
                        no: yolda.verilen,
                        metin,
                        konum,
                        bas,
                        karisik: katan.toplayici.karisik(),
                        cevirici,
                    };
                    is_ver.send(parca).expect("işçiler iş bekler");
                }
                metin = kalan;
                konum += kesim as u64;
            }
            if bitti {
                break;
            }
            bas = sonraki_bas;
            while yolda.verilen - yolda.katilan >= 2 * isci_sayisi {
                let sonuc = yolda.sonraki().expect("yolda parça var");
                bos_tamponlar.push(katan.kat(sonuc)?);
            }
            bitti = ekle(&mut girdi, &mut metin, parca_boyu)?;
        }
        while let Some(sonuc) = yolda.sonraki() {
            katan.kat(sonuc)?;
        }
        Ok(katan.bitir())
    })
}

/// Başka bir iş parçacığında önden okunan girdi.
struct OnOkuyan {
    bloklar: Receiver<io::Result<Vec<u8>>>,
    /// Okunmuş bloklar yeniden doldurulmak üzere geri verilir.
    bosalan: Sender<Vec<u8>>,
    blok: Vec<u8>,
    yer: usize,
    bitti: bool,
}

impl OnOkuyan {
    fn baslat<'a, R: BufRead + Send + 'a>(
        alan: &'a thread::Scope<'a, '_>,
        girdi: R,
        boy: usize,
    ) -> Self {
        let (blok_ver, bloklar) = mpsc::sync_channel(EN_COK_BLOK);
        let (bosalan, boslar) = mpsc::channel();
        alan.spawn(move || Self::doldur(girdi, boy, &blok_ver, &boslar));
        OnOkuyan {
            bloklar,
            bosalan,
            blok: Vec::new(),
            yer: 0,
            bitti: false,
        }
    }

    /// Girdiyi sonuna ya da ilk hataya kadar okur; sonunu boş bir blok bildirir.
    fn doldur<R: BufRead>(
        mut girdi: R,
        boy: usize,
        blok_ver: &SyncSender<io::Result<Vec<u8>>>,
        boslar: &Receiver<Vec<u8>>,
    ) {
        loop {
            let mut blok = boslar.try_recv().unwrap_or_default();
            blok.clear();
            // Bitmiş bir girdi bir daha okunmaz: terminal yeni satırlar beklerdi
            let sonuc = ekle(&mut girdi, &mut blok, boy);
            let son = !matches!(sonuc, Ok(false));
            // Alan kalmadıysa okuma yarıda bırakılmıştır
            if blok_ver.send(sonuc.map(|_| blok)).is_err() || son {
                let _ = blok_ver.send(Ok(Vec::new()));
                return;
            }
        }
    }
}

impl Read for OnOkuyan {
    fn read(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
        let okunan = self.fill_buf()?.read(hedef)?;
        self.consume(okunan);
        Ok(okunan)
    }
}

impl BufRead for OnOkuyan {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.yer == self.blok.len() && !self.bitti {
            // Kanal ancak okuyan çöktüyse son blok gelmeden kapanır
            let yeni = self.bloklar.recv().expect("okuyan son bloğu bildirir")?;
            self.bitti = yeni.is_empty();
            let eski = std::mem::replace(&mut self.blok, yeni);
            self.yer = 0;
            // Okuyan bittiyse geri verilecek kimse yoktur
            let _ = self.bosalan.send(eski);
        }
        Ok(&self.blok[self.yer..])
    }

    fn consume(&mut self, adet: usize) {
        self.yer += adet;
    }
}

/// Tampona en çok `boy` bayt ekler; girdi bittiyse true.
fn ekle<R: BufRead>(girdi: &mut R, tampon: &mut Vec<u8>, boy: usize) -> io::Result<bool> {
    tampon.reserve(boy);
    let okunan = girdi.take(boy as u64).read_to_end(tampon)?;
    Ok(okunan < boy)
}

/// İşçilere verilmiş, henüz depoya katılmamış parçalar.
struct Yolda {
    sonuclar: Receiver<thread::Result<Sonuc>>,
    /// Sırası gelmemiş sonuçlar.
    hazir: BTreeMap<usize, Sonuc>,
    verilen: usize,
    katilan: usize,
}

impl Yolda {
    /// Sıradaki parçanın sonucu; gerekirse beklenir. Yolda parça yoksa None.
    fn sonraki(&mut self) -> Option<Sonuc> {
        if self.katilan == self.verilen {
            return None;
        }
        self.katilan += 1;
        loop {
            if let Some(sonuc) = self.hazir.remove(&self.katilan) {
                return Some(sonuc);
            }
            match self.sonuclar.recv().expect("işçiler çalışıyor") {
                Ok(sonuc) => self.hazir.insert(sonuc.no, sonuc),
                // İşçideki bir programlama hatası tek iş parçacığındaki gibi programı durdurur
                Err(hata) => panic::resume_unwind(hata),
            };
        }
    }
}

/// Parçanın nereden bölüneceği ve sonraki parçanın ilk satırının ne olduğu. Tam bir satır yoksa 0.
fn bolunecek_yer(bicim: &SatirBicimi, baglam: Baglam, metin: &[u8], konum: u64) -> (usize, Bas) {
    let satir_basi_yeri = |son: usize| {
        let onceki = metin[..son].iter().rposition(|&bayt| bayt == b'\n');
        onceki.map(|yer| yer + 1)
    };
    let Some(tam_satirlar) = satir_basi_yeri(metin.len()) else {
        return (0, Bas::Belirsiz);
    };
    let mut son = tam_satirlar - 1;
    for no in 0..ARANAN_SATIR {
        let Some(yer) = satir_basi_yeri(son) else {
            break;
        };
        let satir = &metin[yer..son];
        let satir = satir.strip_suffix(b"\r").unwrap_or(satir);
        if let Ok(satir) = std::str::from_utf8(satir)
            && let satir = bicim.gizle(satir)
            && let Some(bas) = baslik_mi(bicim, &satir).or_else(|| {
                (no < AYRISTIRILAN_SATIR)
                    .then(|| kayit_basi(bicim, baglam, &satir, konum + yer as u64))?
            })
        {
            return (yer, bas);
        }
        son = yer - 1;
    }
    (tam_satirlar, Bas::Belirsiz)
}

/// Satır metin biçiminde bir kaydın başlığı mı?
fn baslik_mi(bicim: &SatirBicimi, satir: &str) -> Option<Bas> {
    let tanima = bicim.tani(bayt_siniri(satir_basi(satir), BASLIK_SINIRI));
    matches!(tanima, Tanima::Baslik(_)).then_some(Bas::Baslik)
}

/// Bu bağlamdan sonra gelen, başlık olmayan satır yeni bir kayıt mı başlatır?
fn kayit_basi(bicim: &SatirBicimi, baglam: Baglam, satir: &str, konum: u64) -> Option<Bas> {
    let temiz = satir_basi(satir);
    // Metin kaydının devamında ancak tam bir JSON kaydı yeni bir kayıttır
    if !temiz.starts_with('{') && (baglam == Baglam::Metin || bicim.desenli()) {
        return None;
    }
    #[derive(Default)]
    struct Bozuk(bool);
    impl KayitAlici for Bozuk {
        fn kayit(&mut self, kayit: &Kayit<'_>, _: KayitBilgisi) {
            // Bozuk bir JSON satırının zamanı önceki kaydınkidir: bölünecek yer olamaz
            self.0 |= kayit.bozuk();
        }
    }
    let mut bozuk = Bozuk::default();
    let mut toplayici = KayitToplayici::ortadan(bicim.clone(), baglam, "");
    toplayici.satir(satir, konum, &mut bozuk);
    toplayici.bitir(&mut bozuk);
    let sayilar = toplayici.sayilar();
    // Yetim satır yok: ilk kayıttan önce bir şey gelmedi
    (sayilar.kayit > 0 && sayilar.yetim == 0 && !bozuk.0).then_some(Bas::Tahmin(baglam))
}

struct Isci {
    bicim: SatirBicimi,
    maskeleyici: Masker,
    filtre: Option<CozulmusFiltre>,
    /// Parçanın çeşitlerinin özetleri → sıraları.
    sozluk: Sozluk,
    /// Parçanın istisnalarının özetleri → sıraları.
    istisna_sirasi: Sozluk,
    /// Parçanın zincirlerinin özetleri → sıraları.
    zincir_sirasi: Sozluk,
    metinler: MetinHafizasi,
}

type Sozluk = HashMap<u64, u32, BuildHasherDefault<IdentityHasher>>;

/// Son görülen istisna metinleri. Bir hatanın metni logda binlerce kez gelir, maskelemek ise kaydın
/// okunmasının en uzun adımıdır. Metnin maskelenmiş hali yalnızca kendisine bağlıdır: hatırlamak
/// sonucu değiştirmez.
///
/// Metnin yeri özetinden bellidir ve yeni gelen eskisinin yerine yazılır: hepsi başka olan metinler
/// (sipariş numaraları) sürekli yinelenenlerin yerini tutamaz, saklamak için yer de ayrılmaz.
#[derive(Default)]
struct MetinHafizasi {
    yerler: Vec<Hatirlanan>,
    /// Hatırlanmayacak kadar uzun son metin.
    uzun: Hatirlanan,
}

#[derive(Default)]
struct Hatirlanan {
    ham: String,
    maskeli: String,
    /// İşlenen parçada onu taşıyan son kaydın çeşidi.
    cesit: Option<u32>,
}

/// Hatırlanan en fazla metin ve birinin en fazla boyu: bir işçide en çok birkaç yüz KB.
const HAFIZA_YERI: usize = 256;
const HAFIZA_METNI: usize = 512;

impl MetinHafizasi {
    /// Çeşitlerin sıraları parçanındır, maskelenmiş metinler sonrakinde de geçerlidir.
    fn yeni_parca(&mut self) {
        for yer in &mut self.yerler {
            yer.cesit = None;
        }
    }

    /// Metnin yeri, maskelenmiş haliyle.
    fn hatirla(&mut self, metin: &str, maskeleyici: &Masker) -> &mut Hatirlanan {
        let kisa = metin.len() <= HAFIZA_METNI;
        let yer = if kisa {
            self.yerler.resize_with(HAFIZA_YERI, Hatirlanan::default);
            let mut ozetleyici = HizliOzet::default();
            metin.hash(&mut ozetleyici);
            &mut self.yerler[ozetleyici.finish() as usize % HAFIZA_YERI]
        } else {
            &mut self.uzun
        };
        if yer.ham != metin {
            yer.ham.clear();
            yer.maskeli.clear();
            yer.cesit = None;
            yer.maskeli.push_str(&maskeleyici.mask(metin));
            if kisa {
                yer.ham.push_str(metin);
            }
        }
        yer
    }
}

impl Isci {
    fn calis(mut self, isler: &Mutex<Receiver<Is>>, sonuc_ver: &Sender<thread::Result<Sonuc>>) {
        loop {
            let is = isler.lock().unwrap_or_else(PoisonError::into_inner).recv();
            let Ok(is) = is else { return };
            let sonuc = panic::catch_unwind(AssertUnwindSafe(|| self.isle(is)));
            let coktu = sonuc.is_err();
            if sonuc_ver.send(sonuc).is_err() || coktu {
                return;
            }
        }
    }

    fn isle(&mut self, is: Is) -> Sonuc {
        self.sozluk.clear();
        self.istisna_sirasi.clear();
        self.zincir_sirasi.clear();
        self.metinler.yeni_parca();
        let baglam = match is.bas {
            Bas::Tahmin(baglam) => baglam,
            Bas::Baslik | Bas::Belirsiz => Baglam::Yok,
        };
        let mut toplayici = KayitToplayici::ortadan(self.bicim.clone(), baglam, "");
        toplayici.karisik_say(is.karisik);
        let mut isleyen = Isleyen {
            kayitlar: Vec::new(),
            cesitler: Vec::new(),
            istisnalar: Vec::new(),
            zincirler: Vec::new(),
            maskeliler: String::new(),
            elenen_en_yeni: None,
            elenen_uclar: None,
            kullanicilar: Vec::new(),
            bozuk_zamanlari: Vec::new(),
            ogrenilen: Ogrenilen::default(),
            konum: is.konum,
            cevirici: is.cevirici,
            isci: self,
        };
        let mut okuyucu = SatirOkuyucu::konumdan(&is.metin[..], is.konum);
        while let Some((satir, konum)) = okuyucu.sonraki().expect("bellekteki bir metin okunur") {
            toplayici.satir(&satir, konum, &mut isleyen);
        }
        let gecersiz_utf8 = okuyucu.gecersiz_utf8();
        let Isleyen {
            kayitlar,
            cesitler,
            istisnalar,
            zincirler,
            maskeliler,
            elenen_en_yeni,
            elenen_uclar,
            kullanicilar,
            bozuk_zamanlari,
            ogrenilen,
            ..
        } = isleyen;
        let mut elenenler = elenen_uclar.map_or(Vec::new(), |(ilk, son)| vec![ilk, son]);
        elenenler.sort_by_key(|elenen| elenen.yer);
        Sonuc {
            no: is.no,
            bas: is.bas,
            karisik: is.karisik,
            islenmis: Islenmis {
                kayitlar,
                cesitler,
                istisnalar,
                zincirler,
                maskeliler,
                elenen_en_yeni,
                elenenler,
                kullanicilar,
                bozuk_zamanlari,
                ogrenilen,
                metin: is.metin,
                konum: is.konum,
                bicim: self.bicim.clone(),
            },
            toplayici,
            gecersiz_utf8,
        }
    }
}

/// Seviyesi filtreye uymadığı için işçinin elediği bir kayıt.
#[derive(Debug, Clone, Copy)]
pub struct Elenen {
    pub zaman: DateTime,
    /// Ondan önce `kayitlar`a giren kayıtların sayısı.
    pub yer: u32,
}

/// Bir parçanın kayıtlarını alan ve kaydın kendisine bağlı işi yapan alıcı.
struct Isleyen<'i> {
    kayitlar: Vec<IslenmisKayit>,
    cesitler: Vec<Cesit>,
    istisnalar: Vec<IstisnaTaslagi>,
    zincirler: Vec<Zincir<'static>>,
    maskeliler: String,
    elenen_en_yeni: Option<DateTime>,
    /// Yalnızca seviyesiyle elenenlerin en eskisi ve en yenisi: aynı andakilerin ilki ve sonuncusu.
    elenen_uclar: Option<(Elenen, Elenen)>,
    kullanicilar: Vec<(u32, u64)>,
    bozuk_zamanlari: Vec<(u32, String)>,
    ogrenilen: Ogrenilen,
    konum: u64,
    cevirici: ZoneConverter,
    isci: &'i mut Isci,
}

impl KayitAlici for Isleyen<'_> {
    fn kayit(&mut self, kayit: &Kayit<'_>, bilgi: KayitBilgisi) {
        let (zaman, dilim) = datetime::record_parts(kayit.zaman());
        let seviye = kayit.seviye();
        self.ogrenilen.baglamdan(kayit);
        // Raporun dilimi henüz bilinmiyorsa dilimli bir kaydı ana iş parçacığı süzer
        if let Some(filtre) = &self.isci.filtre
            && (dilim.is_none() || self.cevirici.zone().is_some())
        {
            let (zaman, _) = self.cevirici.convert_parts(zaman, dilim);
            if !filtre.gecer(zaman.epoch_seconds(), seviye) {
                self.ogrenilen.metinden(kayit.mesaj());
                self.elenen_en_yeni = self.elenen_en_yeni.max(Some(zaman));
                if filtre.zamana_uyar(zaman.epoch_seconds()) {
                    let yer = kucuk(self.kayitlar.len());
                    let elenen = Elenen { zaman, yer };
                    let (ilk, son) = self.elenen_uclar.get_or_insert((elenen, elenen));
                    if zaman < ilk.zaman {
                        *ilk = elenen;
                    }
                    if zaman >= son.zaman {
                        *son = elenen;
                    }
                }
                return;
            }
        }
        let (maskeli, adli) = self.isci.maskeleyici.mask_noting(kayit.mesaj());
        if adli {
            self.ogrenilen.metinden(kayit.mesaj());
        }
        let ozet = distinct::hash(if self.isci.maskeleyici.safe {
            &maskeli
        } else {
            kayit.mesaj()
        });
        let istisna = Istisna::kayittan(kayit);
        let cesit = self.cesit(
            seviye,
            kayit.mesaj(),
            &maskeli,
            matches!(maskeli, Cow::Owned(_)),
            istisna.as_ref(),
        );
        if !self.isci.maskeleyici.safe
            && let Some(kullanici) = kayit.kullanici()
        {
            let sira = kucuk(self.kayitlar.len());
            self.kullanicilar.push((sira, kullanici));
        }
        if kayit.bozuk() {
            let sira = kucuk(self.kayitlar.len());
            self.bozuk_zamanlari.push((sira, kayit.zaman().to_owned()));
        }
        self.kayitlar.push(IslenmisKayit {
            zaman,
            dilim,
            ozet,
            cesit,
            konum: kucuk((bilgi.konum - self.konum) as usize),
            parca: bilgi.parca,
            baglam: bilgi.baglam,
        });
    }
}

impl Isleyen<'_> {
    /// Kaydın çeşidinin sırası. İki çeşit aynı olabilir (özetleri çakıştıysa): çeşitler yalnızca
    /// ana iş parçacığının işini azaltır, sonucu değiştirmez. `mesaj`: kaydın ham mesajı.
    ///
    /// Mesajın olduğu gibi söylemediği bir istisna metninin raporda gösterilip gösterilmeyeceği yalnızca
    /// maskeli mesajla metne bağlıdır (`gosterilecek_metin`): ikisi de bu parçadaki son kaydınkiyle
    /// aynıysa çeşidi de aynıdır.
    fn cesit(
        &mut self,
        seviye: Seviye,
        mesaj: &str,
        maskeli: &str,
        maskelendi: bool,
        istisna: Option<&Istisna<'_>>,
    ) -> u32 {
        let istisna_no = istisna.map(|istisna| self.istisna_no(istisna));
        let zincir = istisna.and_then(Istisna::onceki);
        let zincir = zincir.map(|zincir| self.zincir_no(zincir));
        let mut ozetleyici = HizliOzet::default();
        maskeli.hash(&mut ozetleyici);
        ozetleyici.write_u8(seviye as u8);
        istisna_no.hash(&mut ozetleyici);
        if let Some(zincir) = zincir {
            zincir.hash(&mut ozetleyici);
        }
        let ayni = |cesit: &Cesit, maskeliler: &str| {
            (cesit.seviye, cesit.maskelendi, cesit.istisna) == (seviye, maskelendi, istisna_no)
                && cesit.zincir == zincir
                && maskeliler[cesit.maskeli.clone()] == *maskeli
        };

        let Isci {
            maskeleyici,
            metinler,
            sozluk,
            ..
        } = &mut *self.isci;
        let mut hatirlanan = None;
        let mut istisna_metni = None;
        if let Some(istisna) = istisna
            && let Some(satir) = istisna.soylenmeyen_satir(mesaj, maskeleyici.safe)
        {
            let yer = metinler.hatirla(&satir, maskeleyici);
            if let Some(no) = yer.cesit
                && ayni(&self.cesitler[no as usize], &self.maskeliler)
            {
                return no;
            }
            hatirlanan = Some(&mut yer.cesit);
            istisna_metni = gosterilecek_metin(&yer.maskeli, maskeli, maskeleyici.safe);
        }

        // Kayıtların çoğunda metin yoktur: boş metinleri özetlemek ve karşılaştırmak ölçülür bir
        // süreydi
        if let Some(metin) = &istisna_metni {
            metin.hash(&mut ozetleyici);
        }
        let ozet = ozetleyici.finish();
        let bulunan = sozluk.get(&ozet).copied().filter(|&no| {
            let cesit = &self.cesitler[no as usize];
            ayni(cesit, &self.maskeliler)
                && match &istisna_metni {
                    None => cesit.istisna_metni.is_empty(),
                    Some(metin) => self.maskeliler[cesit.istisna_metni.clone()] == **metin,
                }
        });
        let no = bulunan.unwrap_or_else(|| {
            let no = kucuk(self.cesitler.len());
            let bas = self.maskeliler.len();
            self.maskeliler.push_str(maskeli);
            let son = self.maskeliler.len();
            self.maskeliler
                .push_str(istisna_metni.as_deref().unwrap_or_default());
            self.cesitler.push(Cesit {
                seviye,
                maskeli: bas..son,
                istisna_metni: son..self.maskeliler.len(),
                maskelendi,
                istisna: istisna_no,
                zincir,
            });
            sozluk.insert(ozet, no);
            no
        });
        if let Some(hatirlanan) = hatirlanan {
            *hatirlanan = Some(no);
        }
        no
    }

    /// İstisnanın parçadaki sırası. Çeşitler gibi, iki istisna aynı olabilir (özetleri çakıştıysa).
    fn istisna_no(&mut self, istisna: &Istisna<'_>) -> u32 {
        let mut ozetleyici = HizliOzet::default();
        istisna.hash(&mut ozetleyici);
        let ozet = ozetleyici.finish();
        if let Some(&no) = self.isci.istisna_sirasi.get(&ozet)
            && self.istisnalar[no as usize].ayni(istisna)
        {
            return no;
        }
        let no = kucuk(self.istisnalar.len());
        self.istisnalar.push(istisna.taslak());
        self.isci.istisna_sirasi.insert(ozet, no);
        no
    }

    /// Zincirin parçadaki sırası, `istisna_no` gibi ama birden başlayarak (`Cesit::zincir`).
    fn zincir_no(&mut self, zincir: &Zincir<'_>) -> NonZeroU32 {
        let mut ozetleyici = HizliOzet::default();
        zincir.hash(&mut ozetleyici);
        let ozet = ozetleyici.finish();
        let birden = |no: u32| NonZeroU32::MIN.saturating_add(no);
        if let Some(&no) = self.isci.zincir_sirasi.get(&ozet)
            && self.zincirler[no as usize] == *zincir
        {
            return birden(no);
        }
        let no = kucuk(self.zincirler.len());
        self.zincirler.push(zincir.sahiplen());
        self.isci.zincir_sirasi.insert(ozet, no);
        birden(no)
    }
}

/// Parçanın içindeki bir sayı; bir parça 4 GB'a varamaz.
fn kucuk(sayi: usize) -> u32 {
    u32::try_from(sayi).expect("parça 4 GB'tan küçük")
}

/// Çeşitlerin özeti: sekiz baytı bir çarpmayla karıştırır (FxHash'inki gibi). Çakışma yalnızca bir
/// çeşidi iki kez yazdırır; standart kütüphanenin saldırıya dayanıklı özeti burada gerekmez.
#[derive(Clone, Copy, Default)]
struct HizliOzet(u64);

impl Hasher for HizliOzet {
    fn write(&mut self, baytlar: &[u8]) {
        let (parcalar, kalan) = baytlar.as_chunks::<8>();
        for &parca in parcalar {
            self.write_u64(u64::from_le_bytes(parca));
        }
        if !kalan.is_empty() {
            let mut son = [0; 8];
            son[..kalan.len()].copy_from_slice(kalan);
            self.write_u64(u64::from_le_bytes(son));
        }
    }

    fn write_u8(&mut self, sayi: u8) {
        self.write_u64(u64::from(sayi));
    }

    fn write_u64(&mut self, sayi: u64) {
        self.0 = (self.0.rotate_left(5) ^ sayi).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn finish(&self) -> u64 {
        // Sözlük özetin alt bitlerine bakar, çarpma üst bitleri karıştırır
        self.0 ^ (self.0 >> 32)
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::datetime::TimePoint;
    use crate::depo::DepoAyarlari;
    use crate::filtre::Filtre;

    /// Deponun rapora giren her şeyi.
    fn icerik(depo: &Depo, sonuc: OkumaSonucu) -> String {
        let istisnalar = depo.istisnalar();
        format!(
            "{sonuc:?}\n{:?}\n{:#?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}\n{:?}",
            depo.ogrenilenler(),
            depo.alt_gruplar(),
            depo.kumeler(),
            depo.kayitlar().collect::<Vec<_>>(),
            depo.maskeli_mesajlar(),
            istisnalar.parmak_izleri,
            depo.dizin(),
            (depo.ham_mesajlar().count(), depo.maskeli_mesaj_sayisi()),
            depo.seviye_sayilari(),
            (depo.zaman_araligi(), depo.okunan_en_yeni(), depo.aralik()),
            (depo.saat_dilimi(), depo.dilim_sayilari()),
            (depo.eksikler(), depo.taniklar(), depo.kullanicilar()),
            (depo.alt_gruplar().iter())
                .map(|alt| (depo.istisna_metni(alt), istisnalar.zincir(alt)))
                .collect::<Vec<_>>(),
        )
    }

    /// Log, parça boyu ve işçi sayısı ne olursa olsun tek iş parçacığındaki gibi mi okunuyor?
    fn ayni_mi(log: &[u8], ayarlar: &DepoAyarlari, ad: &str) {
        let oku = |isci, parca, ilk| {
            let mut depo = Depo::new(ayarlar.clone());
            let bicim = depo.satir_bicimi().clone();
            let sonuc = oku_ile(log, &bicim, &mut depo, isci, parca, ilk).expect("bellekte");
            depo.okuma_bitti(sonuc);
            icerik(&depo, sonuc)
        };
        let beklenen = oku(1, 0, 0);
        for (isci, parca, ilk) in [(2, 700, 1), (3, 97, 400), (2, 5_000, 2_000)] {
            let bulunan = oku(isci, parca, ilk);
            if let Some((eski, yeni)) =
                (beklenen.lines().zip(bulunan.lines())).find(|(a, b)| a != b)
            {
                panic!("{ad}, {isci} işçi, {parca} baytlık parça:\n{eski}\n{yeni}");
            }
            assert_eq!(beklenen.len(), bulunan.len(), "{ad}");
        }
    }

    struct Rastgele(u64);
    impl Rastgele {
        fn altinda(&mut self, sinir: usize) -> usize {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005) + 1;
            (self.0 >> 33) as usize % sinir
        }
    }

    /// `S`: artan saniye, `N`: rastgele bir sayı, `K`: rastgele bir kelime.
    fn log(sablonlar: &[&str], satir: usize, tohum: u64) -> Vec<u8> {
        let mut rastgele = Rastgele(tohum);
        let mut log = Vec::new();
        for no in 0..satir {
            let sablon = sablonlar[rastgele.altinda(sablonlar.len())];
            let kelime: String = (0..6)
                .map(|_| char::from(b'a' + rastgele.altinda(26) as u8))
                .collect();
            let saniye = format!("{:02}:{:02}", no / 60 % 60, no % 60);
            let sayi = rastgele.altinda(40).to_string();
            let metin = sablon.replace("$S", &saniye).replace("$N", &sayi);
            log.extend_from_slice(metin.replace("$K", &kelime).as_bytes());
            log.extend_from_slice(if tohum % 3 == 2 { b"\r\n" } else { b"\n" });
        }
        log
    }

    const METIN: &[&str] = &[
        "[2026-10-24 10:$S] production.INFO: Kullanıcı $N giriş yaptı {\"ip\":\"10.0.0.$N\"}",
        "[2026-10-24 10:$S] production.INFO: Sepet $K güncellendi",
        "[2026-10-24 10:$S] production.CRITICAL: Kuyruk durdu",
        "[2026-10-24T10:$S.123456+03:00] production.WARNING: Yavaş sorgu $N ms",
        "[2026-10-24T10:$S+00:00] production.DEBUG: Önbellek $K",
        "[2026-10-24 10:$S] production.ERROR: Undefined index $N {\"userId\":$N,\"exception\":\"[object] (ErrorException(code: 0): Undefined index at /var/www/magaza/app/Sepet.php:$N)\n[stacktrace]\n#0 /var/www/magaza/app/Http/Odeme.php($N): App\\\\Sepet->toplam()\n#1 /var/www/magaza/vendor/laravel/framework/src/Kernel.php(12): handle()\n#2 {main}\n\"} ",
        "[2026-10-24 10:$S] production.ERROR: RuntimeException: bitti $N in /srv/app/Is.php:$N\nStack trace:\n#0 {main}",
        "[2026-10-24 10:$S] production.ERROR: Sipariş tamamlanamadı {\"exception\":\"[object] (App\\\\Hata(code: 0): Kart $K reddedildi at /var/www/magaza/app/Sepet.php:7)\n[stacktrace]\n#0 {main}\n\"} ",
        "[2026-10-24 10:$S] production.ERROR: Sipariş tamamlanamadı {\"exception\":\"[object] (App\\\\Hata(code: 0): Kart $N reddedildi at /var/www/magaza/app/Sepet.php:7)\n[stacktrace]\n#0 {main}\n\"} {\"user_id\":\"$K\"}",
        "[2026-10-24 10:$S] production.ERROR: Sorgu olmadı {\"exception\":\"[object] (App\\\\Hata(code: 0): Sorgu olmadı at /var/www/magaza/releases/$N/app/Sepet.php:7)\n[stacktrace]\n#0 {main}\n\n[previous exception] [object] (App\\\\$K(code: 0): x at /var/www/magaza/app/Db.php:$N)\n[stacktrace]\n#0 {main}\n\"} ",
        "[2026-10-24 10:$S] production.ERROR: Sorgu olmadı {\"exception\":\"[object] (App\\\\Hata(code: 0): Sorgu olmadı at /var/www/magaza/app/Sepet.php:7)\n[previous exception] [object] (PDOException(code: 0): x at /var/www/magaza/app/Db.php:$N)\n[previous exception] [object] (RuntimeException(code: 0): x at /var/www/magaza/app/Db.php:1)\"} ",
        "devam satırı $K",
        "",
    ];
    const JSON: &[&str] = &[
        r#"{"message":"Kullanıcı $N giriş yaptı","context":{},"level":200,"level_name":"INFO","channel":"local","datetime":"2026-10-24T10:$S.000000+03:00","extra":{"user_id":$N}}"#,
        r#"{"message":"Ödeme $K reddedildi","context":{"userId":$N,"exception":{"class":"PDOException","message":"x","code":0,"file":"/var/www/app/Db.php:$N"}},"level":400,"level_name":"ERROR","channel":"local","datetime":"2026-10-24T10:$S+00:00","extra":{}}"#,
        r#"{"message":"Ödeme alınamadı","context":{"exception":{"class":"PDOException","message":"bağlantı $K koptu","code":0,"file":"/var/www/app/Db.php:9"}},"level":400,"level_name":"ERROR","channel":"local","datetime":"2026-10-24T10:$S+00:00","extra":{}}"#,
        r#"{"message":"Ödeme alınamadı","context":{"exception":{"class":"App\\Hata","message":"bağlantı koptu","code":0,"file":"/var/www/app/Db.php:9","previous":{"class":"PDOException","message":"$K","code":0,"file":"/var/www/app/Db.php:$N"}}},"level":400,"level_name":"ERROR","channel":"local","datetime":"2026-10-24T10:$S+00:00","extra":{}}"#,
        r#"{"message":"yarım kalan $K","context":{},"level":400,"level_name":"ERR"#,
        r#"{"message":"bir{"message":"Yapışık $N","context":{},"level":300,"level_name":"WARNING","channel":"local","datetime":"2026-10-24T10:$S+03:00","extra":{}}"#,
    ];
    const GENEL: &[&str] = &[
        r#"10.0.0.$N - - [24/Oct/2026:10:$S +0300] "GET /urun/$N HTTP/1.1" 200 512 "-" "Mozilla/5.0""#,
        r#"10.0.0.$N - - [24/Oct/2026:10:$S +0300] "GET /$K HTTP/1.1" 500 12 "-" "curl/8""#,
        r#"{"time":"2026-10-24T10:$SZ","level":"error","msg":"bağlantı $N koptu"}"#,
        "{\n  \"time\": \"2026-10-24T10:$SZ\",\n  \"level\": \"warn\",\n  \"msg\": \"yayık $K\",\n  \"ic\":\n{\"time\":\"2026-10-24T10:$SZ\",\"level\":\"info\",\"msg\":\"iç $N\"}\n}",
        "2026-10-24 10:$S,123 ERROR [main] com.magaza.Odeme - Başarısız $N\njava.lang.IllegalStateException: olmadı\n\tat com.magaza.Odeme.ode(Odeme.java:$N)",
        "2026-10-24T10:$SZ INFO worker: iş $N bitti",
        "biçimsiz satır $K",
    ];

    #[test]
    fn sonuc_is_parcacigi_sayisina_bagli_degil() {
        let varsayilan = DepoAyarlari::default();
        let hepsi: Vec<&str> = [METIN, JSON, GENEL].concat();
        let genel_ve_json: Vec<&str> = [GENEL, JSON].concat();
        for tohum in 0..12 {
            for (ad, sablonlar) in [
                ("metin", METIN),
                ("json", JSON),
                ("genel", GENEL),
                ("genel ve json", &genel_ve_json),
                ("hepsi", &hepsi),
            ] {
                ayni_mi(&log(sablonlar, 300, tohum), &varsayilan, ad);
            }
        }
    }

    /// Parça sınırı da gizlenmiş satırda aranır: `<SECRET>` bu desenin kanalına uymaz, gizlenince başlık
    /// olmaktan çıkan bir satır önceki kaydın devamıdır.
    #[test]
    fn gizli_degerler_parcalarda_da_gizlenir() {
        let degerler = crate::gizli::metinden("DB_PASSWORD=kiraz-bahcesi\nA_SECRET=sunflower\n");
        let ayarlar = |bicim: SatirBicimi| DepoAyarlari {
            satir_bicimi: bicim.gizleyen(degerler.clone()),
            ..DepoAyarlari::default()
        };
        let desen = r"^\[(?P<zaman>[^\]]+)\] \w+\.(?P<seviye>\w+): (?P<mesaj>.*)";
        let desenli = ayarlar(SatirBicimi::new(Some(desen), None).expect("geçerli"));
        let ayarlar = ayarlar(SatirBicimi::default());
        let gizli: &[&str] = &[
            "[2026-10-24 10:$S] sunflower.ERROR: bitti $N",
            "[2026-10-24 10:$S] production.ERROR: kiraz-bahcesi $K",
            r#"{"message":"$K sunflower","context":{},"level":400,"level_name":"ERROR","channel":"local","datetime":"2026-10-24T10:$S+03:00","extra":{}}"#,
        ];
        for tohum in 0..6 {
            ayni_mi(&log(&gizli[..2], 300, tohum), &desenli, "desenli");
            for (ad, sablonlar) in [("metin", METIN), ("json", JSON), ("genel", GENEL)] {
                let log = log(&[sablonlar, gizli].concat(), 300, tohum);
                ayni_mi(&log, &ayarlar, ad);
                let mut depo = Depo::new(ayarlar.clone());
                let bicim = depo.satir_bicimi().clone();
                let sonuc = oku_ile(&log[..], &bicim, &mut depo, 2, 700, 1).expect("bellekte");
                let icerik = icerik(&depo, sonuc);
                assert!(icerik.contains("<SECRET>"), "{ad}");
                assert!(
                    !icerik.contains("kiraz-") && !icerik.contains("sunflower"),
                    "{ad}"
                );
            }
        }
    }

    /// Hatırlanan bir metin sonucu değiştirmez: mesajı, istisnası ya da parçası başka olsa da, hafızada
    /// yerine başkası yazılmış olsa da.
    #[test]
    fn hatirlanan_istisna_metni_kaydina_gore() {
        let mut metin = String::new();
        for no in 0..3_000 {
            // Metin ikinci mesajda geçer: orada gösterilmez. Sınırdan uzun olan hatırlanmaz
            let mesaj = ["Olmadı", "Olmadı: Kart yok", "Başka"][no % 3];
            let uzun = "uzun ".repeat(150);
            // Hafızadaki yerlerden çok, yinelenen metin
            let baska = format!("Neden-{}", no * 7 % (HAFIZA_YERI + 44));
            let neden = ["Kart yok", "Banka yok", "Kart 17 yok", &uzun, &baska][no / 3 % 5];
            let sinif = ["Bir", "Iki"][no / 15 % 2];
            metin += &format!(
                "[2026-10-24 10:{:02}:{:02}] a.ERROR: {mesaj} {{\"exception\":\"[object] ({sinif}(code: 0): {neden} at /srv/app/A.php:7)\\n[stacktrace]\\n#0 {{main}}\\n\"}} \n",
                no / 60,
                no % 60
            );
        }
        for guvenli in [false, true] {
            let ayarlar = DepoAyarlari {
                guvenli,
                ..DepoAyarlari::default()
            };
            ayni_mi(metin.as_bytes(), &ayarlar, "hatırlanan metin");
        }
    }

    /// Aynı istisna bir parçada çok mesajla, metinle ve her seviyeyle gelir; yeri bir kez aranır. Ama
    /// bellek dolarken bir seviyeye sığmayan ötekine sığar: burada istisnalar bilinir, yeni bir sürümün
    /// klasörü (kök) ise yalnızca önemli bir kayıttan öğrenilir. vendor'ı olmayan izler onu gösterir.
    #[test]
    fn istisnanin_yeri_her_seviyede_kendi_payiyla() {
        let mut r = Rastgele(17);
        for tur in 0..25 {
            let mut metin = String::new();
            for no in 0..300 {
                let zaman = format!("2026-10-24 10:{:02}:{:02}", no / 60, no % 60);
                // Belleği önemsiz kayıtlar doldurur
                if r.altinda(3) == 0 {
                    let kelime = "ab".repeat(no);
                    metin += &format!("[{zaman}] a.DEBUG: {kelime}\n");
                    continue;
                }
                let seviye = ["DEBUG", "CRITICAL"][r.altinda(2)];
                let neden = ["bir", "iki", "üç"][r.altinda(3)];
                let surum = no / 12;
                let vendor = match r.altinda(4) {
                    0 => String::new(),
                    _ => format!("#0 /srv/{surum}/vendor/a/K.php(12): App\\\\Is->calis()\n"),
                };
                metin += &format!(
                    "[{zaman}] a.{seviye}: Olmadı {{\"exception\":\"[object] (Hata(code: 0): {neden} at /srv/{surum}/app/A.php:7)\n[stacktrace]\n{vendor}#1 {{main}}\n\"}} \n"
                );
            }
            let ayarlar = DepoAyarlari {
                bellek_siniri: Some(10_000 + tur * 1_500),
                ..DepoAyarlari::default()
            };
            ayni_mi(metin.as_bytes(), &ayarlar, &format!("sınır {tur}"));
        }
    }

    /// Gizli değerler mesajda, bağlamda, JSON alanında, bir adreste ve filtreye uymayan kayıtlarda
    /// adıyla geçer; sınır logun ortasında dolar.
    #[test]
    fn ogrenilen_degerler() {
        let filtre = Filtre {
            seviye: Some(Seviye::Error),
            ..Filtre::default()
        };
        let filtreli = DepoAyarlari {
            filtre: Some(filtre.coz(None).unwrap()),
            ..DepoAyarlari::default()
        };
        for tohum in 0..3 {
            let mut rastgele = Rastgele(tohum);
            let mut metin = String::new();
            for no in 0..900 {
                let an = format!("2026-10-24 10:{:02}:{:02}", no / 60, no % 60);
                let seviye = ["INFO", "ERROR"][rastgele.altinda(2)];
                let deger = format!(
                    "kvz-{}x{}",
                    rastgele.altinda(700),
                    "y9".repeat(rastgele.altinda(20))
                );
                metin += &match rastgele.altinda(6) {
                    0 => format!("[{an}] a.{seviye}: giriş password={deger} olmadı\n"),
                    1 => format!(
                        "[{an}] a.{seviye}: giriş {{\"id\":4,\"api_token\":\"{deger}\"}} \n"
                    ),
                    2 => format!("[{an}] a.{seviye}: mysql://app:{deger}@db/x açılmadı\n"),
                    3 => format!(
                        "{{\"message\":\"kayıt\",\"context\":{{\"db\":{{\"password\":\"{deger}\"}}}},\"level_name\":\"{seviye}\",\"level\":200,\"channel\":\"a\",\"datetime\":\"{an}\",\"extra\":{{}}}}\n"
                    ),
                    4 => format!(
                        "2026-10-24T10:{:02}:{:02}Z web1 api[4]: {{\"level\":\"{}\",\"msg\":\"a\",\"secret_key\":\"{deger}\"}}\n",
                        no / 60,
                        no % 60,
                        seviye.to_lowercase()
                    ),
                    _ => format!("[{an}] a.{seviye}: giden {deger}\n"),
                };
            }
            let mut depo = Depo::new(DepoAyarlari::default());
            oku_ile(
                metin.as_bytes(),
                &depo.satir_bicimi().clone(),
                &mut depo,
                1,
                0,
                0,
            )
            .unwrap();
            assert!(
                depo.ogrenilenler().len() > 300,
                "{}",
                depo.ogrenilenler().len()
            );
            let uyari = depo.gizleyici().unwrap().uyari();
            assert!(uyari.is_some(), "sınır dolmalı");
            for ayarlar in [&DepoAyarlari::default(), &filtreli] {
                ayni_mi(metin.as_bytes(), ayarlar, "öğrenilen");
            }
        }
    }

    #[test]
    fn bicim_log_ortasinda_degisse_de() {
        let mut metin = log(GENEL, 120, 1);
        for (sablonlar, tohum) in [(JSON, 4), (METIN, 5), (JSON, 6), (GENEL, 7)] {
            metin.extend(log(sablonlar, 120, tohum));
        }
        ayni_mi(&metin, &DepoAyarlari::default(), "değişen");
    }

    /// Seviyesiz ve seviyesi tanınmayan satırlar bağlamı değiştirebilir ya da değiştirmez: parça
    /// sınırı nereye düşerse düşsün karar aynıdır.
    #[test]
    fn seviyesiz_satirlar_parcalarda_da_ayni() {
        let seviyesiz: &[&str] = &[
            "[2026-10-24 10:$S] uygulama $K basladi",
            "\u{feff}[2026-10-24 10:$S] sunucu $N",
        ];
        let taninmayan: &[&str] = &["[2026-10-24 10:$S] production.TRACE: $K"];
        for tohum in 0..5 {
            for (ad, sablonlar) in [
                ("genel", [GENEL, seviyesiz].concat()),
                (
                    "genel ve tanınmayan",
                    [GENEL, seviyesiz, taninmayan].concat(),
                ),
                ("metin", [METIN, seviyesiz, taninmayan].concat()),
                ("json", [JSON, seviyesiz, taninmayan].concat()),
            ] {
                let govde = log(&sablonlar, 200, tohum);
                ayni_mi(&govde, &DepoAyarlari::default(), ad);
                for bas in [seviyesiz, taninmayan] {
                    let mut metin = log(bas, 30, tohum);
                    metin.extend_from_slice(&govde);
                    metin.extend(log(METIN, 60, tohum));
                    metin.extend(log(GENEL, 60, tohum));
                    ayni_mi(&metin, &DepoAyarlari::default(), ad);
                }
            }
        }
    }

    /// Laravel'in syslog'a yazdığı bir yığın izinin satırları kaydın devamıdır; parça sınırı onların
    /// arasına düşse de.
    #[test]
    fn syslogdaki_yigin_izi_parcalarda_da_ayni() {
        let sablonlar: &[&str] = &[
            "2026-10-24T10:$SZ web1 laravel[1]: a.ERROR: Odeme $N {\"exception\":\"[object] (A\\\\B(code: 0): x at /srv/vendor/a/Z.php:8)",
            "2026-10-24T10:$SZ web1 laravel[2]: a.ERROR: Kargo $K {\"exception\":\"[object] (A\\\\C(code: 0): x at /srv/vendor/a/Z.php:8)",
            "2026-10-24T10:$SZ web1 laravel[1]: [stacktrace]",
            "2026-10-24T10:$SZ web1 laravel[2]: [stacktrace]",
            "2026-10-24T10:$SZ web1 laravel[1]: #1 /srv/app/K$N.php(3): a()",
            "2026-10-24T10:$SZ web1 laravel[2]: #1 /srv/app/L$N.php(3): a()",
            "2026-10-24T10:$SZ web1 sshd[7]: error: kex $N",
            "#2 /srv/app/M$N.php(3): a()",
        ];
        for tohum in 0..20 {
            let log = log(sablonlar, 400, tohum);
            ayni_mi(&log, &DepoAyarlari::default(), "syslog");
        }
    }

    /// Birbirine benzeyen cümlelerde kalıplar okundukça genişler: aynı mesaj bir parçanın içinde
    /// bir kümeden ötekine geçer, yeni alt grubunun örneği o kaydın kendi mesajıdır.
    #[test]
    fn mesaj_parca_icinde_kume_degistirir() {
        let kelimeler = ["alis", "satis", "iade", "stok"];
        for tohum in 0..20 {
            let mut rastgele = Rastgele(tohum);
            let mut metin = String::new();
            for no in 0..600 {
                metin += &format!("[2026-10-24 10:{:02}:{:02}] a.INFO:", no / 60, no % 60);
                for yer in 0..6 {
                    metin.push(' ');
                    metin += kelimeler[rastgele.altinda(if yer == 0 { 1 } else { 4 })];
                }
                metin += &format!(" {}\n", rastgele.altinda(1_000));
            }
            ayni_mi(metin.as_bytes(), &DepoAyarlari::default(), "küme değişimi");
        }
    }

    #[test]
    fn filtre_saat_dilimi_ve_bellek_siniri() {
        let filtreli = |filtre: &Filtre| DepoAyarlari {
            filtre: Some(filtre.coz(None).expect("sona bağlı değil")),
            ..DepoAyarlari::default()
        };
        let filtre = Filtre {
            seviye: Some(Seviye::Warning),
            ..Filtre::default()
        };
        let ayarlar = [
            filtreli(&filtre),
            DepoAyarlari {
                saat_dilimi: TimeZone::parse("+05:30"),
                ..filtreli(&filtre)
            },
            DepoAyarlari {
                guvenli: true,
                ..DepoAyarlari::default()
            },
            // Sınır okumanın ortasında dolar: mesajlar saklanmaz, kayıtlar `DIGER`e gider
            DepoAyarlari {
                bellek_siniri: Some(20_000),
                ..DepoAyarlari::default()
            },
            DepoAyarlari {
                bellek_siniri: Some(4_000),
                ..DepoAyarlari::default()
            },
        ];
        for (no, ayarlar) in ayarlar.iter().enumerate() {
            for tohum in 0..6 {
                for sablonlar in [METIN, JSON, GENEL] {
                    ayni_mi(&log(sablonlar, 300, tohum), ayarlar, &format!("ayar {no}"));
                }
            }
        }
    }

    /// Seviyesiyle elenen kayıtlar da raporun baktığı süreyi belirler. Zamanlar az sayıda andan
    /// seçilir: aynı andaki kayıtlardan hangisinin sayıldığı logdaki sıralarına bağlıdır.
    #[test]
    fn elenen_kayitlar_araligi_ayni_genisletir() {
        let mut r = Rastgele(11);
        for tohum in 0..60 {
            let mut metin = String::new();
            for _ in 0..80 {
                let seviye = ["INFO", "ERROR", "DEBUG"][r.altinda(3)];
                let saniye = r.altinda(4);
                metin += &format!("[2026-10-24 10:00:0{saniye}] production.{seviye}: kayit\n");
            }
            let baslangic = (tohum % 2 == 0).then(|| TimePoint::parse("10:00:01").unwrap());
            let filtre = Filtre {
                seviye: Some(Seviye::Error),
                baslangic,
                ..Filtre::default()
            };
            let son = DateTime::from_record("2026-10-24 10:00:03");
            let ayarlar = DepoAyarlari {
                filtre: Some(filtre.coz(Some(son)).unwrap()),
                ..DepoAyarlari::default()
            };
            ayni_mi(metin.as_bytes(), &ayarlar, &format!("elenen {tohum}"));
        }
    }

    #[test]
    fn uzun_ve_bozuk_satirlar() {
        let mut metin = log(METIN, 40, 3);
        // Parçalardan uzun satırlar, çok uzun bir kayıt, geçersiz UTF-8, satır sonu olmayan son
        metin.extend_from_slice(b"[2026-10-24 11:00:00] production.ERROR: ");
        metin.extend(vec![b'x'; 20_000]);
        metin.extend_from_slice(b"\n");
        for no in 0..2_000 {
            metin.extend_from_slice(format!("#{no} satir\n").as_bytes());
        }
        metin.extend_from_slice(b"[2026-10-24 11:00:01] production.ERROR: bozuk \xff\xfe bayt\n");
        metin.extend(log(METIN, 40, 4));
        metin.extend_from_slice(b"[2026-10-24 11:00:02] production.INFO: son");
        ayni_mi(&metin, &DepoAyarlari::default(), "uzun");
        ayni_mi(b"", &DepoAyarlari::default(), "boş");
        ayni_mi(
            &vec![b'\n'; 3_000],
            &DepoAyarlari::default(),
            "satır sonları",
        );
    }

    /// Okumanın ortasında bir hata: program beklemede kalmaz, hatayı bildirir.
    #[test]
    fn okuma_hatasi() {
        struct Kirik(usize);
        impl Read for Kirik {
            fn read(&mut self, tampon: &mut [u8]) -> io::Result<usize> {
                if self.0 == 0 {
                    return Err(io::Error::other("koptu"));
                }
                self.0 -= 1;
                let satir = b"[2026-10-24 10:00:00] production.INFO: kayit\n";
                tampon[..satir.len()].copy_from_slice(satir);
                Ok(satir.len())
            }
        }
        let mut depo = Depo::new(DepoAyarlari::default());
        let girdi = io::BufReader::new(Kirik(500));
        let bicim = SatirBicimi::default();
        let sonuc = oku_ile(girdi, &bicim, &mut depo, 3, 1_000, 200);
        assert_eq!(sonuc.expect_err("hata").to_string(), "koptu");
    }

    /// Olağan loglar gerçekten işçilerde işlenir: satır satır okunan yol yalnızca yedektir.
    #[test]
    fn bolunecek_yer_bulunur() {
        let bicim = SatirBicimi::default();
        for (sablonlar, baglam) in [
            (METIN, Baglam::Metin),
            (JSON, Baglam::Json),
            (GENEL, Baglam::Genel),
        ] {
            let log = log(sablonlar, 100, 9);
            let (yer, bas) = bolunecek_yer(&bicim, baglam, &log[..log.len() - 5], 0);
            assert!(yer > log.len() / 2, "{baglam:?}: {yer}");
            let beklenen = match baglam {
                Baglam::Metin => Bas::Baslik,
                _ => Bas::Tahmin(baglam),
            };
            assert_eq!(bas, beklenen);
        }
        assert_eq!(bolunecek_yer(&bicim, Baglam::Yok, b"satir", 0).0, 0);
    }
}
