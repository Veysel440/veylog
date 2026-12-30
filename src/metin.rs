//! Kısa metinlerde alt dizgi arama.
//!
//! `str::split_once("] ")` her çağrıda bir arama hazırlığı yapar; kısa bir satırda bu hazırlık
//! aramanın kendisinden uzun sürer. Her satır ve yığın izinin her çerçevesi için yapılan aramalar
//! bu yüzden önce ilk harfi arar, sonra gerisini karşılaştırır. Sonuç aynıdır.

use std::iter;

/// `metin.split_once(ayrac)` ile aynı. `ayrac` boş olamaz ve bir ASCII karakteriyle başlar.
pub fn bol<'a>(metin: &'a str, ayrac: &str) -> Option<(&'a str, &'a str)> {
    let konum = konumu(metin, ayrac)?;
    Some((&metin[..konum], &metin[konum + ayrac.len()..]))
}

/// `metin.find(aranan)` ile aynı. `aranan` boş olamaz ve bir ASCII karakteriyle başlar.
pub fn konumu(metin: &str, aranan: &str) -> Option<usize> {
    let (baytlar, aranan) = (metin.as_bytes(), aranan.as_bytes());
    let ilk = aranan[0];
    debug_assert!(ilk.is_ascii());
    let mut bas = 0;
    loop {
        bas += baytlar[bas..].iter().position(|&bayt| bayt == ilk)?;
        if baytlar[bas..].starts_with(aranan) {
            return Some(bas);
        }
        bas += 1;
    }
}

/// Yolda bir dağıtımın klasörü varsa onun sonuna kadarki kısım, ayraçla:
/// `/srv/magaza/releases/20261024090000/app/x.php` → `/srv/magaza/releases/20261024090000/`.
///
/// Sıfır kesintili dağıtım araçları (Capistrano, Deployer, Envoyer) kodu her seferinde yeni bir klasöre
/// koyar; adı bir zaman ya da sıra numarasıdır. `releases/v2/` ya da bir şablon klasörünün içindeki
/// `releases/2026/` uygulamanın kendi klasörüdür.
pub fn dagitim_koku(yol: &str) -> Option<&str> {
    ["/releases/", "\\releases\\"].iter().find_map(|klasor| {
        let konum = konumu(yol, klasor)?;
        let ad = konum + klasor.len();
        let son = ad + yol[ad..].find(['/', '\\'])?;
        let sayi = son > ad && yol[ad..son].bytes().all(|bayt| bayt.is_ascii_digit());
        let sablonda = yol[..konum]
            .split(['/', '\\'])
            .any(|parca| parca == "views");
        (sayi && !sablonda).then(|| &yol[..=son])
    })
}

/// `metin.rfind(aranan)` ile aynı. `aranan` boş olamaz ve bir ASCII karakteriyle başlar.
pub fn son_konumu(metin: &str, aranan: &str) -> Option<usize> {
    let (baytlar, aranan) = (metin.as_bytes(), aranan.as_bytes());
    let ilk = aranan[0];
    debug_assert!(ilk.is_ascii());
    let mut son = (baytlar.len() + 1).checked_sub(aranan.len())?;
    loop {
        son = baytlar[..son].iter().rposition(|&bayt| bayt == ilk)?;
        if baytlar[son..].starts_with(aranan) {
            return Some(son);
        }
    }
}

/// `metin.rmatch_indices(aranan)`'ın konumları: sağdan sola, birbirine binmeyenler. `aranan` boş
/// olamaz ve bir ASCII karakteriyle başlar.
pub fn sagdan_konumlar(metin: &str, aranan: &str) -> impl Iterator<Item = usize> {
    let mut kalan = metin;
    iter::from_fn(move || {
        let konum = son_konumu(kalan, aranan)?;
        kalan = &kalan[..konum];
        Some(konum)
    })
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn split_once_ile_ayni() {
        for metin in [
            "", "]", "] ", "a] b] c", "]] x", "ş] ğ", "x]", "] ] ", "): a): b", ")): ", "):",
        ] {
            for ayrac in ["] ", "): ", "x"] {
                assert_eq!(
                    bol(metin, ayrac),
                    metin.split_once(ayrac),
                    "{metin:?} {ayrac:?}"
                );
            }
        }
    }

    /// Aranan metinlerin harflerinden kurulabilen, yedi parçaya kadar bütün metinler.
    #[test]
    fn sagdan_ve_soldan_arama_standart_kitaplikla_ayni() {
        const PARCALAR: [&str; 5] = [" ", "a", "at", "t", "ş"];
        let mut metinler = vec![String::new()];
        let mut bas = 0;
        for _ in 0..7 {
            let son = metinler.len();
            for no in bas..son {
                for parca in PARCALAR {
                    metinler.push(format!("{}{parca}", metinler[no]));
                }
            }
            bas = son;
        }
        for metin in &metinler {
            for aranan in [" at ", "at", "a", "tat"] {
                assert_eq!(konumu(metin, aranan), metin.find(aranan), "{metin:?}");
                assert_eq!(son_konumu(metin, aranan), metin.rfind(aranan), "{metin:?}");
                assert!(
                    sagdan_konumlar(metin, aranan)
                        .eq(metin.rmatch_indices(aranan).map(|(konum, _)| konum)),
                    "{metin:?} {aranan:?}"
                );
            }
        }
    }
}
