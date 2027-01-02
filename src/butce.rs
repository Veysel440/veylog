//! Deponun bellek bütçesi: loga bağlı olarak saklanan her şeyin yaklaşık boyu.
//!
//! Depo kayıtları değil, birbirinden farklı mesajları, istisnaları ve kalıpları saklar. Olağan bir
//! logda bunlar azdır; her kaydı başka olan (belki de bunun için yazılmış) bir logda ise dosyayla
//! birlikte, dosyadan hızlı büyürler. Bütçe bu büyümeye bir sınır koyar. İki eşiği vardır:
//!
//! 1. **Sınır.** Aşılınca (`dolu`) bilinen bir kalıba uyan yeni bir mesaj artık saklanmaz, yalnızca
//!    o kalıpta sayılır. Tek kalıbın milyonlarca hali (`Bilinmeyen kullanıcı: …`) böylece yer
//!    kaplamaz.
//! 2. **Yedek.** Sınırın `1/YEDEK`i, hiçbir kalıba uymayan mesajlara ve yeni istisnalara kalır:
//!    sel başladıktan sonra çıkan yeni bir hata yine kendi satırını açar. Yedek seviyeye göre
//!    kademeli açılır (`yedek_payi`): düşük seviyeli bir sel, daha önemli hataların payına
//!    dokunamaz. Kaydın payı da bitince (`sigar`) kayıt, seviyesiyle birlikte `<OTHER>` satırında
//!    sayılır.
//!
//! Harcanan hiçbir zaman sınır + yedek + tek bir kaydın payını aşmaz: sınıra gelindikten sonra
//! `sigar` denmeden bir şey saklanmaz, bilinen bir mesajın yeni kümesi de. Kaydın kendi payı
//! mesajın (64 KB) ve yığın izinin sınırlarıyla bellidir.
//!
//! Boylar ölçülmez, hesaplanır: aynı log her bilgisayarda aynı yerde sınıra ulaşsın, rapor aynı
//! olsun diye. Sabitler, raporun kurulması dahil gerçek bellekle karşılaştırılarak seçildi
//! (`docs/nasil-calisir.md`, "Bellek sınırı").
//!
//! Kayıt sütunları bütçede değildir. Atılırlarsa sayılar yanlış olurdu; onların sınırı ayrıdır
//! (`columns`): yaklaşık 100 MB, `--ani-artis` ile ve canlı izlemede daha çok.

use crate::kayit::Seviye;

/// Verilmezse sınır, bayt olarak.
pub const BELLEK_SINIRI: usize = 512 * 1024 * 1024;

/// Yedek, sınırın bu kadarda biridir.
const YEDEK: usize = 8;

/// Bu seviyedeki kayıtlar yedeğin ne kadarını doldurabilir, dörtte bir olarak? Harcanan tek bir
/// sayıdır: bir seviye kendi eşiğine gelince durur, üstündekiler kalan yeri kullanmayı sürdürür.
/// ERROR seli CRITICAL ve üstüne en az dörtte biri, INFO seli ERROR'a en az yarısı kadar yer
/// bırakır.
fn yedek_payi(seviye: Seviye) -> usize {
    match seviye {
        Seviye::Debug | Seviye::Info => 1,
        Seviye::Notice | Seviye::Warning => 2,
        Seviye::Error => 3,
        Seviye::Critical | Seviye::Alert | Seviye::Emergency => 4,
    }
}

/// Farklı bir maskeli mesaj: metni, sözlükteki ve listedeki yeri, Drain'in önbelleği.
pub fn mesaj_payi(metin: &str) -> usize {
    160 + metin.len()
}

/// Bir Drain kümesi: belirteçlerinin yerleri, yapraktaki izleri, rapordaki kalıbı ve örneği.
pub fn kume_payi(metin: &str) -> usize {
    sayili_kume_payi(metin, metin.split_whitespace().count())
}

fn sayili_kume_payi(metin: &str, kelime: usize) -> usize {
    400 + 2 * metin.len() + 10 * kelime
}

/// Taşma kümesinden ayrılan bir mesaj: kendi kümesi ve raporda kendi satırı. Kelimeleri sayılmıştır.
pub fn ayrilan_payi(metin: &str, kelime: usize) -> usize {
    400 + sayili_kume_payi(metin, kelime) + 2 * metin.len()
}

/// Bir istisna ya da taslağı; `boy` metinlerinin boyu.
pub fn istisna_payi(boy: usize) -> usize {
    400 + 3 * boy
}

/// Bir istisnanın kendi metni: metni, listedeki yeri ve sahibinin numaraları arasındaki yeri.
pub fn istisna_metni_payi(metin: &str) -> usize {
    200 + metin.len()
}

/// Bir istisnanın önceki istisnaları; `boy` adlarının ve yollarının boyu. Raporda bir kopyaları olur.
pub fn zincir_payi(boy: usize) -> usize {
    200 + 2 * boy
}

/// Bir alt grup. `ornek`: kendi örneğinin boyu; maskeli mesajla paylaşıyorsa 0. `istisna`:
/// istisnası varsa boyu; o zaman kendi satırını açabilir, kalıp ve örnek o satıra kopyalanır,
/// kalıptaki `joker` konumun her biri için de bir değer listesi tutulur.
pub fn alt_grup_payi(ornek: usize, istisna: Option<usize>, maskeli: usize, joker: usize) -> usize {
    let satir = |boy| 400 + 2 * boy + maskeli + ornek.max(maskeli) + 300 * joker;
    400 + ornek + istisna.map_or(0, satir)
}

/// Harcanan bellek ve sınırı.
#[derive(Debug, Clone, Copy)]
pub struct Butce {
    harcanan: usize,
    sinir: usize,
}

impl Butce {
    pub fn new(sinir: usize) -> Butce {
        Butce { harcanan: 0, sinir }
    }

    /// Sınır aşıldı mı?
    pub fn dolu(&self) -> bool {
        self.harcanan >= self.sinir
    }

    /// Bu seviyedeki bir kaydın bu kadarlık payı, yedekten seviyesine açılanla birlikte sığar mı?
    pub fn sigar(&self, pay: usize, seviye: Seviye) -> bool {
        let yedek = self.sinir / YEDEK / 4 * yedek_payi(seviye);
        self.harcanan.saturating_add(pay) <= self.sinir.saturating_add(yedek)
    }

    /// Yedekle birlikte kalan yer.
    pub fn kalan(&self) -> usize {
        (self.sinir.saturating_add(self.sinir / YEDEK)).saturating_sub(self.harcanan)
    }

    pub fn harca(&mut self, pay: usize) {
        self.harcanan = self.harcanan.saturating_add(pay);
    }

    #[cfg(test)]
    pub fn harcanan(&self) -> usize {
        self.harcanan
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn yedek_seviyeye_gore_acilir() {
        // Her seviye tek başına bütçeyi doldurur: ne kadarında durur?
        let sinir = 32_000;
        let doldur = |mut butce: Butce, seviye| {
            while butce.sigar(10, seviye) {
                butce.harca(10);
            }
            butce
        };
        for (seviye, beklenen) in Seviye::HEPSI.into_iter().zip([1, 1, 2, 2, 3, 4, 4, 4]) {
            let butce = doldur(Butce::new(sinir), seviye);
            assert!(butce.dolu());
            assert_eq!(butce.harcanan(), sinir + 1_000 * beklenen, "{seviye:?}");
            // Daha önemli kademeye hâlâ yer var, daha önemsize yok
            for diger in Seviye::HEPSI {
                let yer = yedek_payi(diger) > yedek_payi(seviye);
                assert_eq!(butce.sigar(10, diger), yer, "{seviye:?} sonrası {diger:?}");
            }
        }
        // Sınır 0 ise yedek de yoktur: hiçbir seviye sığmaz
        assert!(
            Seviye::HEPSI
                .iter()
                .all(|&seviye| !Butce::new(0).sigar(1, seviye))
        );
    }
}

/// Kani ile denetlenen sınırlı kanıtlar (`docs/KANI-DOGRULAMA.md`); başka derlemelere girmez.
#[cfg(kani)]
mod kanitlar {
    use super::*;

    const EN_UZUN_METIN: usize = 1_024;
    const BAYTLAR: [u8; EN_UZUN_METIN] = [b'a'; EN_UZUN_METIN];

    fn herhangi_seviye() -> Seviye {
        let sira: usize = kani::any();
        kani::assume(sira < Seviye::HEPSI.len());
        Seviye::HEPSI[sira]
    }

    /// Herhangi bir harcama ve sınır: hangi kayıtlardan sonra gelindiği önemli değildir.
    fn herhangi_butce() -> Butce {
        Butce {
            harcanan: kani::any(),
            sinir: kani::any(),
        }
    }

    /// `sigar` denen bir pay harcanınca sınır + yedek aşılmaz; kalan tam pay kadar azalır.
    #[kani::proof]
    fn sigan_pay_siniri_asmaz() {
        let once = herhangi_butce();
        // Sınır + yedek bir `usize`a sığar
        kani::assume(once.sinir <= usize::MAX / 2);
        let (pay, seviye) = (kani::any(), herhangi_seviye());
        kani::assume(once.sigar(pay, seviye));
        kani::cover!(once.dolu() && pay > 0);
        let mut sonra = once;
        sonra.harca(pay);
        assert!(sonra.harcanan <= once.sinir + once.sinir / YEDEK);
        assert!(once.kalan() >= pay && sonra.kalan() == once.kalan() - pay);
        // Yedeğin daha önemli seviyelere ayrılan dörtte birlerine dokunulmaz
        let dortte_bir = once.sinir / YEDEK / 4;
        assert!(sonra.harcanan <= once.sinir + dortte_bir * yedek_payi(seviye));
    }

    /// Sınır + yedek aşılmışsa hiçbir seviyenin hiçbir payı sığmaz: `sigar`da sorulandan çok
    /// harcanırsa aşan, yalnızca o tek harcamadır.
    #[kani::proof]
    fn asilan_butceye_bir_sey_sigmaz() {
        let butce = herhangi_butce();
        kani::assume(butce.sinir <= usize::MAX / 2);
        kani::assume(butce.harcanan > butce.sinir + butce.sinir / YEDEK);
        assert!(butce.dolu() && butce.kalan() == 0);
        assert!(!butce.sigar(kani::any(), herhangi_seviye()));
    }

    /// Bir seviyeye sığan pay, daha önemlisine de, daha küçüğü de sığar. Sınırsız her değer.
    #[kani::proof]
    fn onemli_seviyeye_daha_cok_sigar() {
        let butce = herhangi_butce();
        let (az, cok): (usize, usize) = (kani::any(), kani::any());
        let (dusuk, yuksek) = (herhangi_seviye(), herhangi_seviye());
        kani::assume(az <= cok && dusuk as u8 <= yuksek as u8);
        assert!(!butce.sigar(cok, dusuk) || butce.sigar(az, yuksek));
    }

    /// Payın tam değeri; mesajın bütün okuma sırasındaki payından az değildir. Yalnızca metnin boyu
    /// önemlidir.
    #[kani::proof]
    fn ayrilan_payi_tam_degeri() {
        let boy: usize = kani::any();
        kani::assume(boy <= EN_UZUN_METIN);
        // SAFETY: bütün baytlar ASCII
        let metin = unsafe { std::str::from_utf8_unchecked(&BAYTLAR[..boy]) };
        let kelime: usize = kani::any();
        kani::assume(kelime <= boy);
        let pay = ayrilan_payi(metin, kelime);
        assert_eq!(pay, 800 + 4 * boy + 10 * kelime);
        assert!(pay >= mesaj_payi(metin) + sayili_kume_payi(metin, kelime));
    }
}
