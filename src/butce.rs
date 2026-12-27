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
//!    sel başladıktan sonra çıkan yeni bir hata yine kendi satırını açar. Yedek de bitince (`sigar`)
//!    kayıt, seviyesiyle birlikte `<OTHER>` satırında sayılır.
//!
//! Harcanan hiçbir zaman sınır + yedek + tek bir kaydın payını aşmaz: `sigar` denmeden bir şey
//! saklanmaz; kaydın kendi payı da mesajın (64 KB) ve yığın izinin sınırlarıyla bellidir.
//!
//! Boylar ölçülmez, hesaplanır: aynı log her bilgisayarda aynı yerde sınıra ulaşsın, rapor aynı
//! olsun diye. Sabitler, raporun kurulması dahil gerçek bellekle karşılaştırılarak seçildi
//! (`docs/nasil-calisir.md`, "Bellek sınırı").
//!
//! Kayıt sütunları bütçede değildir: kayıt başına birkaç bayttır ve atılırlarsa sayılar yanlış
//! olurdu.

/// Verilmezse sınır, bayt olarak.
pub const BELLEK_SINIRI: usize = 512 * 1024 * 1024;

/// Yedek, sınırın bu kadarda biridir.
const YEDEK: usize = 8;

/// Farklı bir maskeli mesaj: metni, sözlükteki ve listedeki yeri, Drain'in önbelleği.
pub fn mesaj_payi(metin: &str) -> usize {
    160 + metin.len()
}

/// Bir Drain kümesi: belirteçlerinin yerleri, yapraktaki izleri, rapordaki kalıbı ve örneği.
pub fn kume_payi(metin: &str) -> usize {
    400 + 2 * metin.len() + 10 * metin.split_whitespace().count()
}

/// Bir istisna ya da taslağı; `boy` metinlerinin boyu.
pub fn istisna_payi(boy: usize) -> usize {
    400 + 3 * boy
}

/// Bir alt grup. `ornek`: kendi örneğinin boyu; maskeli mesajla paylaşıyorsa 0. `istisna`:
/// istisnası varsa boyu; o zaman kendi satırını açabilir, kalıp ve örnek o satıra kopyalanır.
pub fn alt_grup_payi(ornek: usize, istisna: Option<usize>, maskeli: usize) -> usize {
    400 + ornek + istisna.map_or(0, |boy| 400 + 2 * boy + maskeli + ornek.max(maskeli))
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

    /// Bu kadarı yedekle birlikte sığar mı?
    pub fn sigar(&self, pay: usize) -> bool {
        self.harcanan.saturating_add(pay) <= self.sinir.saturating_add(self.sinir / YEDEK)
    }

    pub fn harca(&mut self, pay: usize) {
        self.harcanan = self.harcanan.saturating_add(pay);
    }

    #[cfg(test)]
    pub fn harcanan(&self) -> usize {
        self.harcanan
    }
}
