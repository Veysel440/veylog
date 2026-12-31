//! Kayan satırlar: aynı hatanın iki sürümdeki satırları.
//!
//! JSON'un yığın izinde çağrılar yazılmaz; konum satırla belirlenir. Yeni bir sürüm dosyanın üstüne üç
//! satır eklediyse aynı hata üç satır aşağıda görünür ve başka bir hata sanılır. Sıfır kesintili
//! dağıtımlarda her sürüm kendi klasöründedir (`releases/41/`, `releases/42/`): hangi kaydın hangi
//! sürümden geldiği yolunda yazar. Burada iki sürümün satırları eşlenir.
//!
//! Bir dosyada aynı kalıptan ve aynı sınıftan hatalar (`Hata`) iki sürümde de aynı sayıda satırdaysa
//! satırlar sırayla birbirinin adayıdır. Kod değiştirmek satırları kaydırır ama kalanların sırasını
//! bozmaz: `a < a'` ise `b < b'`. Birbiriyle çelişen adaylardan en çoğunu bir arada tutan seçim alınır
//! (en uzun artan altdizi, `diff`in yaptığı gibi). Böyle birden çok seçim varsa yalnızca hepsinde olan
//! adaylar alınır: kuşkulu bir satır eşlenmez, hata eskisi gibi iki satırda kalır.
//!
//! Eşlenen satırların kimliği ilk görüldükleri sürümün satırıdır. Bir hata düzeltilip aynı dosyada aynı
//! mesajla başka bir hata çıkmışsa ve sıra bunu ele vermiyorsa ikisi birleşir.
//!
//! Süre n satır için O(n log n)'dir.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::ParmakIzi;

/// Bir hatanın satırdan başka her şeyi: Drain kümesi, sınıfı ve HTTP durumu.
type Hata<'a> = (usize, &'a str, Option<u16>);

/// Satırların sürümlerdeki yeri. Sürümler ilk görüldükleri sıradadır.
#[derive(Default)]
struct Dosya<'a> {
    surumler: Vec<&'a str>,
    /// Sürüm → hata → satırları, artan sırada ve tekil.
    hatalar: Vec<BTreeMap<Hata<'a>, Vec<u32>>>,
}

/// Satırla belirlenen konumlarda aynı hatanın başka sürümlerdeki satırlarına tek bir kimlik verir ve
/// sürümleri siler: bundan sonra sürüm kimliğe katılmaz. `izler`: Drain kümesi ve parmak izi, ilk
/// kayıtlarının sırasında.
pub fn satirlari_esle(izler: &mut [(usize, Option<ParmakIzi>)]) {
    let mut dosyalar: BTreeMap<&str, Dosya<'_>> = BTreeMap::new();
    for (kume, iz) in izler.iter() {
        let Some((iz, dosya, surum, satir)) = iz.as_ref().and_then(surumlu) else {
            continue;
        };
        let dosya = dosyalar.entry(dosya).or_default();
        let no =
            (dosya.surumler.iter().rposition(|&bilinen| bilinen == surum)).unwrap_or_else(|| {
                dosya.surumler.push(surum);
                dosya.hatalar.push(BTreeMap::new());
                dosya.surumler.len() - 1
            });
        let hata = (*kume, iz.sinif.as_str(), iz.http_durumu);
        dosya.hatalar[no].entry(hata).or_default().push(satir);
    }
    if dosyalar.is_empty() {
        return;
    }
    // (dosya, sürüm, satır) → kimliği; yalnızca değişenler
    let mut kimlikler: HashMap<(String, String, u32), u32> = HashMap::new();
    for (ad, mut dosya) in dosyalar {
        if dosya.surumler.len() < 2 {
            continue;
        }
        for satirlar in dosya.hatalar.iter_mut().flat_map(BTreeMap::values_mut) {
            satirlar.sort_unstable();
            satirlar.dedup();
        }
        for (no, satirlar) in dosyanin_kimlikleri(&dosya.hatalar).into_iter().enumerate() {
            for (satir, kimlik) in satirlar {
                let surum = dosya.surumler[no].to_owned();
                kimlikler.insert((ad.to_owned(), surum, satir), kimlik);
            }
        }
    }
    for konum in izler
        .iter_mut()
        .filter_map(|(_, iz)| iz.as_mut()?.konum.as_mut())
    {
        if let (Some(surum), Some(satir)) = (konum.surum.take(), &mut konum.kimlik_satiri)
            && let Some(&kimlik) = kimlikler.get(&(konum.dosya.clone(), surum.into(), *satir))
        {
            *satir = kimlik;
        }
    }
}

/// Konumu satırla belirlenen ve sürümü bilinen bir parmak izinin dosyası, sürümü ve satırı.
fn surumlu(iz: &ParmakIzi) -> Option<(&ParmakIzi, &str, &str, u32)> {
    let konum = iz.konum.as_ref()?;
    Some((
        iz,
        &konum.dosya,
        konum.surum.as_deref()?,
        konum.kimlik_satiri?,
    ))
}

/// Her sürümde kimliği kendinden başka olan satırlar.
fn dosyanin_kimlikleri(surumler: &[BTreeMap<Hata<'_>, Vec<u32>>]) -> Vec<BTreeMap<u32, u32>> {
    let mut kimlikler: Vec<BTreeMap<u32, u32>> = Vec::with_capacity(surumler.len());
    // Hata → en son görüldüğü sürüm: araya onu hiç yazmayan sürümler girebilir
    let mut son_surum: HashMap<Hata<'_>, usize> = HashMap::new();
    for (no, hatalar) in surumler.iter().enumerate() {
        let mut adaylar: BTreeMap<usize, Vec<(u32, u32)>> = BTreeMap::new();
        for (hata, satirlar) in hatalar {
            if let Some(onceki) = son_surum.insert(*hata, no) {
                let eskiler = &surumler[onceki][hata];
                if eskiler.len() == satirlar.len() {
                    let ciftler = eskiler.iter().copied().zip(satirlar.iter().copied());
                    adaylar.entry(onceki).or_default().extend(ciftler);
                }
            }
        }
        let mut bulunan: BTreeMap<u32, u32> = BTreeMap::new();
        for (onceki, ciftler) in adaylar {
            for (eski, yeni) in tartismasizlar(ciftler) {
                let kimlik = kimlikler[onceki].get(&eski).copied().unwrap_or(eski);
                bulunan.entry(yeni).or_insert(kimlik);
            }
        }
        // Eşlenmeyen bir satır, eşlenen bir başkasının kimliğiyle karışmasın
        let eslenmeyen: HashSet<u32> = (hatalar.values().flatten().copied())
            .filter(|satir| !bulunan.contains_key(satir))
            .collect();
        bulunan.retain(|satir, kimlik| satir != kimlik && !eslenmeyen.contains(kimlik));
        kimlikler.push(bulunan);
    }
    kimlikler
}

/// (Eski satır, yeni satır) çiftlerinden sırası bozulmayan en büyük seçimlerin hepsinde olanlar.
fn tartismasizlar(mut ciftler: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    // Aynı eski satırın iki yenisi arka arkaya artan sayılmasın: yeniler azalan sırada
    ciftler.sort_unstable_by_key(|&(eski, yeni)| (eski, std::cmp::Reverse(yeni)));
    ciftler.dedup();
    let bastan = artan_boylari(ciftler.iter().map(|&(_, yeni)| i64::from(yeni)));
    let mut sondan = artan_boylari(ciftler.iter().rev().map(|&(_, yeni)| -i64::from(yeni)));
    sondan.reverse();
    let en_uzun = bastan.iter().copied().max().unwrap_or(0);
    // En uzun bir seçimde olan çiftler ve seçimdeki sıraları; bir sırada tek çift varsa o her seçimdedir
    let secimde = |i: &usize| bastan[*i] + sondan[*i] == en_uzun + 1;
    let mut sirada = vec![0_usize; en_uzun + 1];
    for i in (0..ciftler.len()).filter(secimde) {
        sirada[bastan[i]] += 1;
    }
    (0..ciftler.len())
        .filter(|i| secimde(i) && sirada[bastan[*i]] == 1)
        .map(|i| ciftler[i])
        .collect()
}

/// Her sayıda biten en uzun artan altdizinin boyu.
fn artan_boylari(sayilar: impl Iterator<Item = i64>) -> Vec<usize> {
    // Her boydaki altdizilerin en küçük son sayısı
    let mut sonlar: Vec<i64> = Vec::new();
    sayilar
        .map(|sayi| {
            let yer = sonlar.partition_point(|&son| son < sayi);
            if yer == sonlar.len() {
                sonlar.push(sayi);
            } else {
                sonlar[yer] = sayi;
            }
            yer + 1
        })
        .collect()
}

#[cfg(test)]
mod testler {
    use super::*;

    fn kimlikler(surumler: &[&[(usize, &[u32])]]) -> Vec<Vec<(u32, u32)>> {
        let surumler: Vec<BTreeMap<Hata<'_>, Vec<u32>>> = (surumler.iter())
            .map(|hatalar| {
                (hatalar.iter())
                    .map(|&(kume, satirlar)| ((kume, "Hata", None), satirlar.to_vec()))
                    .collect()
            })
            .collect();
        (dosyanin_kimlikleri(&surumler).into_iter())
            .map(|satirlar| satirlar.into_iter().collect())
            .collect()
    }

    #[test]
    fn kayan_satirlar_eslenir() {
        // Kayma hep aynı olmak zorunda değildir: araya da kod girmiş olabilir
        assert_eq!(
            kimlikler(&[&[(1, &[10]), (2, &[20, 30])], &[(1, &[13]), (2, &[23, 41])]]),
            [vec![], vec![(13, 10), (23, 20), (41, 30)]]
        );
        // Eski ve yeni satırların kesişmesi yanıltmaz
        assert_eq!(
            kimlikler(&[&[(1, &[10, 13])], &[(1, &[13, 16])]]),
            [vec![], vec![(13, 10), (16, 13)]]
        );
        // Üçüncü sürümün kimliği de ilkinin satırıdır; ikincide hiç görülmemiş olsa bile
        assert_eq!(
            kimlikler(&[&[(1, &[10])], &[(1, &[13])], &[(1, &[15])]])[2],
            [(15, 10)]
        );
        assert_eq!(
            kimlikler(&[&[(1, &[10])], &[(2, &[5])], &[(1, &[15])]])[2],
            [(15, 10)]
        );
    }

    #[test]
    fn kuskulu_satirlar_eslenmez() {
        // Biri düzelmiş, öteki yeni: 25 → 50 ötekilerin sırasını bozar
        assert_eq!(
            kimlikler(&[
                &[(1, &[19]), (2, &[25]), (3, &[30]), (4, &[40])],
                &[(1, &[22]), (2, &[50]), (3, &[33]), (4, &[43])]
            ])[1],
            [(22, 19), (33, 30), (43, 40)]
        );
        // 40. satır olmasa 25 → 50 de 30 → 33 kadar olasıdır: ikisi de alınmaz
        assert_eq!(
            kimlikler(&[
                &[(1, &[19]), (2, &[25]), (3, &[30])],
                &[(1, &[22]), (2, &[50]), (3, &[33])]
            ])[1],
            [(22, 19)]
        );
        // İki aday çelişiyor, hangisinin doğru olduğu bilinmez
        assert!(kimlikler(&[&[(1, &[10]), (2, &[20])], &[(1, &[30]), (2, &[23])]])[1].is_empty());
        // Sayıları farklı
        assert!(kimlikler(&[&[(1, &[10])], &[(1, &[13, 40])]])[1].is_empty());
        // Eşlenmeyen 10. satır, 13'ün kimliğiyle karışırdı
        assert!(kimlikler(&[&[(1, &[10])], &[(1, &[13]), (2, &[10])]])[1].is_empty());
        assert!(tartismasizlar(Vec::new()).is_empty());
    }

    /// Bütün küçük girdilerde tanımla aynı: en büyük artan seçimlerin kesişimi.
    #[test]
    fn tartismasizlar_tanimiyla_ayni() {
        const CIFTLER: [(u32, u32); 9] = [
            (1, 1),
            (1, 2),
            (1, 3),
            (2, 1),
            (2, 2),
            (2, 3),
            (3, 1),
            (3, 2),
            (3, 3),
        ];
        let secilen = |maske: usize| -> Vec<(u32, u32)> {
            (0..CIFTLER.len())
                .filter(|i| maske >> i & 1 == 1)
                .map(|i| CIFTLER[i])
                .collect()
        };
        let artan =
            |secim: &[(u32, u32)]| secim.windows(2).all(|c| c[0].0 < c[1].0 && c[0].1 < c[1].1);
        for maske in 0..1_usize << CIFTLER.len() {
            let gecerliler = (0..=maske).filter(|alt| alt & maske == *alt && artan(&secilen(*alt)));
            let gecerliler: Vec<usize> = gecerliler.collect();
            let boy = gecerliler.iter().map(|alt| alt.count_ones()).max().unwrap();
            let kesisim = (gecerliler.iter())
                .filter(|alt| alt.count_ones() == boy)
                .fold(usize::MAX, |ortak, alt| ortak & alt);
            assert_eq!(tartismasizlar(secilen(maske)), secilen(kesisim & maske));
        }
    }
}
