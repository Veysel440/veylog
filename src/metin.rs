//! Kısa metinlerde alt dizgi arama.
//!
//! `str::split_once("] ")` her çağrıda bir arama hazırlığı yapar; kısa bir satırda bu hazırlık
//! aramanın kendisinden uzun sürer. Her satır ve yığın izinin her çerçevesi için yapılan aramalar
//! bu yüzden önce ilk harfi arar, sonra gerisini karşılaştırır. Sonuç aynıdır.

/// `metin.split_once(ayrac)` ile aynı. `ayrac` boş olamaz ve bir ASCII karakteriyle başlar.
pub fn bol<'a>(metin: &'a str, ayrac: &str) -> Option<(&'a str, &'a str)> {
    let konum = konumu(metin, ayrac)?;
    Some((&metin[..konum], &metin[konum + ayrac.len()..]))
}

/// `metin.find(aranan)` ile aynı. `aranan` boş olamaz ve bir ASCII karakteriyle başlar.
fn konumu(metin: &str, aranan: &str) -> Option<usize> {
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
}
