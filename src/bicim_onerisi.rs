//! Hiç kaydı okunamayan bir logun biçimi: satırlarından çıkarılmış ve denenmiş bir `--desen` ile `--zaman-bicimi`.
//!
//! Zamanın biçimi tahmin edilmez, aranır. Yaygın tarih ve saat yazımları satırların her yerinde denenir; en çok
//! satırı takvimde var olan bir ana çeviren seçilir. `13/10/2026` ay önce okunamaz: günün mü ayın mı önce
//! geldiği çoğu zaman yalnızca bu sayımdan çıkar. Çıkmazsa sırayla şunlara bakılır: log gelecekte yazılmış
//! olamaz, zamanlar ilerler, son kayıt dosyanın son yazıldığı ana yakındır, log gereksiz uzun değildir.
//!
//! Sonra seviyenin yeri aranır: satırların çoğunda aynı iki işaretin arasında duran, bilinen bir seviye adı.
//! Öneri programın kendi ayrıştırıcısıyla (`SatirBicimi`) aynı satırlarda çalıştırılır; zaman yazan satırların
//! yirmide birinden çoğu kayıt olmuyorsa hiçbir şey önerilmez.
//!
//! Öneriye logdan yalnızca noktalama işaretleri geçer: sözcüklerin ve sayıların yerinde `%extra%` yazar.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufReader, Read, Seek, SeekFrom};

use crate::datetime::{self, DateTime};
use crate::kayit::bayt_siniri;
use crate::okuyucu::SatirOkuyucu;
use crate::satir_bicimi::{SatirBicimi, Tanima, seviye_oku};
use crate::time_format::TimeFormat;

/// Girdinin başından ve sonundan okunan en çok bayt.
const BASTAN: u64 = 256 * 1024;
const SONDAN: u64 = 64 * 1024;
/// Başındakilerden ve sonundakilerden denenen en çok satır.
const BASTAN_SATIR: usize = 400;
const SONDAN_SATIR: usize = 200;
/// Bir satırın zaman ve seviye aranan başı, bayt.
const BASI: usize = 240;
/// Zaman yazan satırların en çok bu kadarda biri öneriye uymayabilir.
const UYMAYAN: usize = 20;
/// Bundan az kayıttan biçim çıkarılmaz.
const EN_AZ: usize = 3;
/// Dosyanın yazıldığı yerle logun saat dilimleri arasındaki en büyük fark, saniye.
const DILIM_PAYI: i64 = 26 * 3600;

/// Tarih yazımları: bir ve iki rakamlı gün, ay ve saati aynı harfler okur. Aynı satırları aynı uzunlukta okuyan
/// iki yazımdan, satırlar ayırt ettirmiyorsa önce gelen seçilir.
#[rustfmt::skip]
const TARIHLER: [&str; 34] = [
    "Y-n-j", "Y/n/j", "Y.n.j", "Ymd", "j.n.Y", "j/n/Y", "n/j/Y", "j-n-Y", "n-j-Y", "j.n.y", "y/n/j", "j/n/y",
    "n/j/y", "y-n-j", "j-n-y", "ymd", "j M Y", "j-M-Y", "j/M/Y", "j M y", "j-M-y", "M j, Y", "M j Y", "Y M j",
    "Y-M-j", "D, j M Y", "D j M Y", "D, j M y", "D M j Y", "D, M j, Y", "l, j F Y", "l, F j, Y", "j F Y", "F j, Y",
];
/// Tarih ile saatin arası.
const ARALAR: [&str; 9] = [" ", "\\T", ", ", ":", " - ", "-", "_", ".", "  "];
/// 12 saatlik olanları da okurlar; `AM`/`PM` sonra eklenir (`uzat`).
const SAATLER: [&str; 5] = ["G:i:s", "G.i.s", "G-i-s", "His", "G:i"];
/// Yılın sonda durduğu yazımlar, bitişik rakamlar ve 1970'ten bu yana geçen saniye.
#[rustfmt::skip]
const BUTUNLER: [&str; 7] = [
    "D M j G:i:s Y", "D M j G:i:s.v Y", "D M j G:i:s.u Y", "D M j G:i:s T Y", "M j G:i:s Y", "YmdHis", "U",
];
const KESIRLER: [&str; 6] = ["", ".v", ".u", ",v", ",u", ":v"];
const BOLGELER: [&str; 9] = ["", "P", " P", "O", " O", "p", "T", " T", " e"];
/// Saat dilimi sayılan kısaltmalar; `T` her sözcüğü okurdu.
#[rustfmt::skip]
const KISALTMALAR: [&str; 22] = [
    "UTC", "GMT", "CET", "CEST", "EET", "EEST", "WET", "WEST", "MSK", "TRT", "BST", "IST", "EST", "EDT", "CST",
    "CDT", "MST", "MDT", "PST", "PDT", "JST", "Z",
];
/// Öneriye geçebilen işaretler: sh, PowerShell ve cmd'de çift tırnak içinde olduğu gibi kalanlar.
const ISARETLER: &str = " []{}()<>|,;:=*#/@+&~^.'-_";

/// Denenmiş bir öneri.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Oneri {
    pub desen: String,
    /// ISO 8601 ise yoktur: program onu kendiliğinden okur.
    pub zaman: Option<String>,
    /// Gün ile ayın sırası satırlardan anlaşılmadıysa öteki yazım.
    pub oteki_zaman: Option<String>,
    /// Seviyenin yeri bulundu mu? Bulunmadıysa her kayıt INFO sayılır.
    pub seviyeli: bool,
    /// Denenen satırlar ve bunlardan kayıt olanlar.
    pub denenen: usize,
    pub okunan: usize,
    /// Zaman yazdığı halde kayıt olmayan satırlar; birkaç taneyse 0. Başka bir programın kayıtları olabilir.
    pub baska_zamanli: usize,
}

/// Bir satırda bulunan zaman: satırın sırası, zamanın satırdaki yeri ve kendisi.
#[derive(Debug, Clone)]
struct Yer {
    satir: usize,
    bas: usize,
    son: usize,
    an: i64,
}

/// Bir zaman biçimi ve onunla okunan satırlar.
#[derive(Debug, Clone)]
struct Aday {
    /// Boşsa programın kendiliğinden okuduğu ISO 8601.
    bicim: String,
    yerler: Vec<Yer>,
}

impl Aday {
    /// Yalnızca rakamlardan oluşmuyor: rakamlar başka bir sayı da olabilir.
    fn ayracli(&self) -> bool {
        (self.bicim).contains(|harf: char| !harf.is_alphanumeric())
    }

    /// Okunan zamanların toplam uzunluğu.
    fn uzunluk(&self) -> usize {
        self.yerler.iter().map(|yer| yer.son - yer.bas).sum()
    }
}

/// Logun zamanını yazan biçim.
struct Zaman {
    aday: Aday,
    /// Gün ile ayın yeri satırlardan anlaşılmadıysa öteki yazım.
    oteki: Option<String>,
    /// Herhangi bir biçimle zaman okunan satırlar.
    zamanli: BTreeSet<usize>,
}

/// Girdinin başındaki ve, yerine gidilebiliyorsa, sonundaki satırlardan. `son_yazilma`: logun en geç yazıldığı an.
pub fn girdiden(
    girdi: &mut (impl Read + Seek),
    son_yazilma: Option<DateTime>,
) -> io::Result<Option<Oneri>> {
    girdi.seek(SeekFrom::Start(0))?;
    let mut satirlar = satirlari_oku(girdi.by_ref().take(BASTAN), BASTAN_SATIR)?;
    // Sıkıştırılmış bir girdinin sonuna gidilemez
    if let Ok(boy) = girdi.seek(SeekFrom::End(0))
        && boy > BASTAN + SONDAN
    {
        girdi.seek(SeekFrom::Start(boy - SONDAN))?;
        let sondakiler = satirlari_oku(girdi, usize::MAX)?;
        // İlki yarım bir satırdır
        let atlanan = sondakiler.len().saturating_sub(SONDAN_SATIR).max(1);
        satirlar.extend(sondakiler.into_iter().skip(atlanan));
    }
    let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
    Ok(oner(&satirlar, son_yazilma))
}

fn satirlari_oku(girdi: impl Read, en_cok: usize) -> io::Result<Vec<String>> {
    let mut okuyucu = SatirOkuyucu::new(BufReader::new(girdi));
    let mut satirlar = Vec::new();
    while satirlar.len() < en_cok
        && let Some((satir, _)) = okuyucu.sonraki()?
    {
        if !satir.trim().is_empty() {
            satirlar.push(satir.into_owned());
        }
    }
    Ok(satirlar)
}

/// Satırların biçimi bulunamazsa ya da öneri onları okumuyorsa None.
fn oner(satirlar: &[&str], son_yazilma: Option<DateTime>) -> Option<Oneri> {
    let baslar: Vec<&str> = (satirlar.iter())
        .map(|satir| bayt_siniri(satir, BASI))
        .collect();
    let Zaman {
        aday,
        oteki,
        zamanli,
    } = zamani_bul(&baslar, son_yazilma.map(DateTime::epoch_seconds))?;
    let zaman = (!aday.bicim.is_empty()).then(|| aday.bicim.clone());
    let beklenen: BTreeSet<usize> = aday.yerler.iter().map(|yer| yer.satir).collect();
    // Seviyeli desen satırları okumuyorsa seviyesizi denenir
    let seviyeli = seviyeli_desen(&baslar, &aday).map(|desen| (desen, true));
    let seviyesiz = (seviyesiz_desen(&baslar, &aday), false);
    seviyeli
        .into_iter()
        .chain([seviyesiz])
        .find_map(|(desen, seviyeli)| {
            let zaman_bicimi = (zaman.as_deref().map(TimeFormat::compile).transpose()).ok()?;
            let bicim = SatirBicimi::new(Some(&desen), zaman_bicimi).ok()?;
            let kayitlar: BTreeMap<usize, &str> = (satirlar.iter().enumerate())
                .filter_map(|(sira, satir)| match bicim.tani(satir) {
                    Tanima::Baslik(baslik) => Some((sira, baslik.govde)),
                    Tanima::TaninmayanSeviye | Tanima::Degil => None,
                })
                .collect();
            let okunmayan = |satirlar: &BTreeSet<usize>| {
                (satirlar.iter())
                    .filter(|&sira| !kayitlar.contains_key(sira))
                    .count()
            };
            let dogru = beklenen.len() - okunmayan(&beklenen);
            let yeterli = onemsiz(beklenen.len() - dogru, beklenen.len())
                && onemsiz(kayitlar.len() - dogru, beklenen.len());
            let baska_zamanli = okunmayan(&zamanli);
            // Zaman yazan satırların çoğunu okumuyorsa logun biçimi bu değildir
            let yeterli = yeterli && baska_zamanli <= kayitlar.len();
            (yeterli && (seviyeli || sozlu(kayitlar.values()))).then(|| Oneri {
                desen,
                zaman: zaman.clone(),
                oteki_zaman: oteki.clone(),
                seviyeli,
                denenen: satirlar.len(),
                okunan: kayitlar.len(),
                // Logun kendi kayıtlarından biri bile okunmuyorsa söylenir: seviyesinin adı tanınmamıştır
                baska_zamanli: if dogru == beklenen.len() && onemsiz(baska_zamanli, kayitlar.len())
                {
                    0
                } else {
                    baska_zamanli
                },
            })
        })
}

/// Uymayan satırlar göz ardı edilebilecek kadar az mı?
fn onemsiz(uymayan: usize, hepsi: usize) -> bool {
    uymayan * UYMAYAN <= hepsi
}

/// Seviyesi olmayan kayıtların en az beşte ikisi en az iki sözcük içeriyor mu? Ölçüm tabloları ve veri dökümleri
/// de zamanla başlar, ama log değildir.
fn sozlu<'a>(kayitlar: impl ExactSizeIterator<Item = &'a &'a str>) -> bool {
    let adet = kayitlar.len();
    let sozcuklu = |metin: &&&str| {
        let sozcukler = metin.split(|harf: char| !harf.is_alphabetic());
        sozcukler
            .filter(|sozcuk| sozcuk.chars().count() >= 3)
            .nth(1)
            .is_some()
    };
    kayitlar.filter(sozcuklu).count() * 5 >= adet * 2
}

/// En çok satırı okuyan biçim; eşitse ayraçlı olan, sonra zamanı satırın başına en yakın bulan. Loga uymuyorsa
/// sıradaki.
fn zamani_bul(satirlar: &[&str], son_yazilma: Option<i64>) -> Option<Zaman> {
    let hepsi = zaman_adaylari(satirlar);
    let puan = |aday: &Aday| {
        let bas: usize = aday.yerler.iter().map(|yer| yer.bas).sum();
        (aday.yerler.len(), aday.ayracli(), usize::MAX - bas)
    };
    let puanlar: BTreeSet<_> = hepsi.iter().map(puan).collect();
    let (aday, oteki) = puanlar.iter().rev().find_map(|en_iyi| {
        let adaylar = hepsi.iter().filter(|aday| puan(aday) == *en_iyi);
        let (aday, oteki) = loga_uyan(satirlar, adaylar, son_yazilma)?;
        hepsini_okuyor(satirlar, &aday, &hepsi).then_some((aday, oteki))
    })?;
    let ayraclilar = hepsi.iter().filter(|bulunan| bulunan.ayracli());
    let zamanli = (ayraclilar.chain([&aday]))
        .flat_map(|bulunan| bulunan.yerler.iter().map(|yer| yer.satir))
        .collect();
    Some(Zaman {
        aday,
        oteki,
        zamanli,
    })
}

/// Aynı yerdeki zamanları okuyan yazımlardan logunki, ve gün ile ayın yeri anlaşılmadıysa öteki yazım.
fn loga_uyan<'a>(
    satirlar: &[&str],
    adaylar: impl Iterator<Item = &'a Aday>,
    son_yazilma: Option<i64>,
) -> Option<(Aday, Option<String>)> {
    // Zamanın en uzununu okuyanlar
    let mut adaylar: Vec<Aday> = adaylar
        .filter_map(|aday| Some(uzat(satirlar, yerindekiler(satirlar, aday.clone())?)))
        .collect();
    let en_uzun = adaylar.iter().map(Aday::uzunluk).max()?;
    adaylar.retain(|aday| aday.uzunluk() == en_uzun);

    let anlar = |aday: &Aday| -> Vec<i64> { aday.yerler.iter().map(|yer| yer.an).collect() };
    let kalsin = |adaylar: &mut Vec<Aday>, sart: &dyn Fn(&[i64]) -> bool| {
        if adaylar.iter().any(|aday| sart(&anlar(aday))) {
            adaylar.retain(|aday| sart(&anlar(aday)));
        }
    };
    if let Some(son) = son_yazilma {
        kalsin(&mut adaylar, &|anlar| {
            anlar.iter().all(|&an| an <= son + DILIM_PAYI)
        });
    }
    let en_duzenli = (adaylar.iter())
        .map(|aday| geri_gidis(&anlar(aday)))
        .min()?;
    // Zamanların çoğu ilerlemiyorsa bu bir log değildir
    if !onemsiz(en_duzenli, adaylar[0].yerler.len()) {
        return None;
    }
    kalsin(&mut adaylar, &|anlar| geri_gidis(anlar) == en_duzenli);
    if let Some(son) = son_yazilma {
        kalsin(&mut adaylar, &|anlar| {
            (anlar.iter().max()).is_some_and(|an| (son - an).abs() <= DILIM_PAYI)
        });
    }
    // Yanlış sırada her gün başka bir ay olur ve log uzar
    let sure = |anlar: &[i64]| anlar.iter().max().unwrap_or(&0) - anlar.iter().min().unwrap_or(&0);
    let en_kisa = adaylar.iter().map(|aday| sure(&anlar(aday))).min()?;
    kalsin(&mut adaylar, &|anlar| sure(anlar) < 5 * en_kisa.max(86_400));
    // 12 saatlik saat yazan yerlerde ay öncedir
    if adaylar[0].bicim.contains('A') {
        adaylar.sort_by_key(|aday| !aday.bicim.starts_with(['n', 'm']));
    }
    let mut adaylar = adaylar.into_iter();
    let aday = adaylar.next()?;
    let oteki = adaylar.find(|oteki| anlar(oteki) != anlar(&aday));
    Some((aday, oteki.map(|oteki| oteki.bicim)))
}

/// Aynı yere başka bir biçimle zaman yazan satırlar önemsenmeyecek kadar az mı? Zaman gibi görünüp takvimde
/// olmayanlar da (`[402311.917204]`) sayılır: onlar çoksa okunanlar rastlantıdır.
fn hepsini_okuyor(satirlar: &[&str], aday: &Aday, hepsi: &[Aday]) -> bool {
    let yeri = |satir: usize, bas: usize| satirdaki_yeri(&satirlar[satir][..bas]);
    let Some(yazilan) = aday.yerler.first().map(|yer| yeri(yer.satir, yer.bas)) else {
        return false;
    };
    let okunan: BTreeSet<usize> = aday.yerler.iter().map(|yer| yer.satir).collect();
    let baska_bicimli = |satir: usize| {
        (hepsi.iter().flat_map(|aday| &aday.yerler))
            .any(|yer| yer.satir == satir && yeri(satir, yer.bas) == yazilan)
    };
    let kiliklar: BTreeSet<String> = (aday.yerler.iter())
        .map(|yer| kilik(&satirlar[yer.satir][yer.bas..yer.son]))
        .collect();
    let benzeri_var = |satir: usize| {
        let satirin = kilik(satirlar[satir]);
        kiliklar.iter().any(|aranan| {
            (satirin.match_indices(aranan.as_str())).any(|(bas, _)| yeri(satir, bas) == yazilan)
        })
    };
    let okunmayan = (0..satirlar.len())
        .filter(|satir| !okunan.contains(satir))
        .filter(|&satir| baska_bicimli(satir) || benzeri_var(satir))
        .count();
    onemsiz(okunmayan, okunan.len())
}

/// Metnin, rakamlarının her biri `0` yazılmış hali; baytların yeri değişmez.
fn kilik(metin: &str) -> String {
    metin.replace(|harf: char| harf.is_ascii_digit(), "0")
}

/// Satırlarda görülen yazımlar ve okudukları satırlar, tablolardaki sırayla.
fn zaman_adaylari(satirlar: &[&str]) -> Vec<Aday> {
    let tarihler = TARIHLER.map(TimeFormat::fragment);
    let saatler: Vec<(String, TimeFormat)> = (ARALAR.iter())
        .flat_map(|ara| SAATLER.map(|saat| format!("{ara}{saat}")))
        .map(|saat| {
            let parca = TimeFormat::fragment(&saat);
            (saat, parca)
        })
        .collect();
    let butunler = BUTUNLER.map(TimeFormat::fragment);
    let mut derlenen: BTreeMap<(usize, usize), (TimeFormat, Aday)> = BTreeMap::new();
    for (satir, metin) in satirlar.iter().enumerate() {
        for (bas, harf) in metin.char_indices() {
            if !baslayabilir(&metin[..bas], harf) {
                continue;
            }
            let kalan = &metin[bas..];
            let mut yazimlar = Vec::new();
            for (tarih, parca) in tarihler.iter().enumerate() {
                let Some(boy) = parca.matched_len(kalan) else {
                    continue;
                };
                for (saat, (yazimi, parca)) in saatler.iter().enumerate() {
                    // `27 Oct 14:03:11` yıl yazmaz: 2014, saat 03:11 değildir
                    let yilsiz = yazimi == ":G:i" && TARIHLER[tarih].ends_with('y');
                    if !yilsiz && parca.matched_len(&kalan[boy..]).is_some() {
                        yazimlar.push((tarih, saat));
                    }
                }
            }
            for (sira, parca) in butunler.iter().enumerate() {
                if parca.matched_len(kalan).is_some() {
                    yazimlar.push((TARIHLER.len(), sira));
                }
            }
            for yazim in yazimlar {
                let (derlenmis, aday) = derlenen.entry(yazim).or_insert_with(|| {
                    let bicim = match TARIHLER.get(yazim.0) {
                        Some(tarih) => format!("{tarih}{}", saatler[yazim.1].0),
                        None => BUTUNLER[yazim.1].to_owned(),
                    };
                    let yerler = Vec::new();
                    (TimeFormat::fragment(&bicim), Aday { bicim, yerler })
                });
                // Bir satırda yazımın okuduğu ilk zaman sayılır
                if (aday.yerler.last()).is_none_or(|yer| yer.satir != satir)
                    && let Some((uzunluk, an)) = derlenmis.prefix(kalan)
                    && (1990..2100).contains(&an.year())
                    && !kalan[uzunluk..].starts_with(|harf: char| harf.is_ascii_digit())
                {
                    let (son, an) = (bas + uzunluk, an.epoch_seconds());
                    aday.yerler.push(Yer {
                        satir,
                        bas,
                        son,
                        an,
                    });
                }
            }
        }
    }
    (derlenen.into_values()).map(|(_, aday)| aday).collect()
}

/// Bir sayının ya da bir adın ortasında zaman başlamaz.
fn baslayabilir(once: &str, harf: char) -> bool {
    let onceki = once.chars().next_back().unwrap_or(' ');
    if harf.is_ascii_digit() {
        !onceki.is_ascii_digit()
    } else {
        harf.is_ascii_uppercase() && !onceki.is_alphanumeric()
    }
}

/// Zamanın art arda satırlarda kaç kez beş dakikadan çok geri gittiği; logda yeniler üstteyse ileri gittiği.
fn geri_gidis(anlar: &[i64]) -> usize {
    let say = |sart: fn(i64) -> bool| {
        (anlar.windows(2))
            .filter(|ikili| sart(ikili[1] - ikili[0]))
            .count()
    };
    say(|fark| fark < -300).min(say(|fark| fark > 300))
}

/// Zamanların hepsi ISO 8601 ise, kesirleri ve saat dilimleriyle.
fn iso(satirlar: &[&str], aday: &Aday) -> Option<Aday> {
    /// Saniyeden sonra gelebileceklerin en uzunu: dokuz basamaklı kesir ve `+03:00`.
    const EKI: usize = 16;
    let yerler = (aday.yerler.iter())
        .map(|yer| {
            let metin = &satirlar[yer.satir][yer.bas..];
            let boy = (19..=19 + EKI)
                .rev()
                .find(|&boy| metin.get(..boy).is_some_and(datetime::is_record_time))?;
            Some(Yer {
                son: yer.bas + boy,
                an: DateTime::from_record(&metin[..boy]).epoch_seconds(),
                ..yer.clone()
            })
        })
        .collect::<Option<Vec<Yer>>>()?;
    let bicim = String::new();
    Some(Aday { bicim, yerler })
}

/// Biçime, satırların hepsinde okunuyorsa, saniyenin kesri, `AM`/`PM` ve saat dilimi eklenir: en uzun okuyanlar.
/// Başına sıfır konduğu görülen sayılar PHP'nin iki rakam yazan harfleriyle (`d`, `m`, `H`) yazılır; görülmediyse
/// sonraki satırlarda tek rakamlısı gelebilir.
fn uzat(satirlar: &[&str], aday: Aday) -> Aday {
    if let Some(iso) = iso(satirlar, &aday) {
        return iso;
    }
    let mut en_uzun = aday.clone();
    if aday.bicim.ends_with(['s', 'i', 'U']) {
        let bolge_mi = |metin: &str| {
            let ad = metin.rsplit(|harf: char| harf == ' ' || harf.is_ascii_digit());
            (ad.into_iter().next()).is_some_and(|ad| ad.contains('/') || KISALTMALAR.contains(&ad))
        };
        for ogle in ["", " A", "A"] {
            let govde = match ogle {
                "" => aday.bicim.clone(),
                _ => aday.bicim.replace('G', "g"),
            };
            for (kesir, bolge) in
                (KESIRLER.iter()).flat_map(|kesir| BOLGELER.iter().map(move |bolge| (kesir, bolge)))
            {
                let adli = bolge.ends_with(['T', 'e']);
                let bicim = format!("{govde}{kesir}{ogle}{bolge}");
                let uzatilmis =
                    yeniden_oku(satirlar, &aday, bicim, |metin| !adli || bolge_mi(metin));
                if let Some(uzatilmis) = uzatilmis
                    && uzatilmis.uzunluk() > en_uzun.uzunluk()
                {
                    en_uzun = uzatilmis;
                }
            }
        }
    }
    // Harfler ve sayının `2026-10-07 04:03:11` içindeki yeri. Günü dolduran, ayı da doldurur; `7.01.2026` da yazılır.
    let mut dolduruyor = false;
    for (bir, iki, yeri) in [
        ("j", "d", 8..10),
        ("n", "m", 5..7),
        ("G", "H", 11..13),
        ("g", "h", 11..13),
    ] {
        let tek_rakamli = (en_uzun.yerler.iter()).any(|yer| {
            let an = DateTime::from_epoch_seconds(yer.an).to_string();
            let sayi: u32 = an[yeri.clone()].parse().unwrap_or(0);
            (1..10).contains(&if bir == "g" { sayi % 12 } else { sayi })
        });
        let bicim = en_uzun.bicim.replace(bir, iki);
        if (tek_rakamli || (dolduruyor && bir == "n"))
            && let Some(dar) = yeniden_oku(satirlar, &en_uzun, bicim, |_| true)
        {
            dolduruyor |= bir == "j" && dar.bicim != en_uzun.bicim;
            en_uzun = dar;
        }
    }
    en_uzun
}

/// Aynı yerlerdeki zamanlar başka bir biçimle; biri bile okunamıyorsa None. `uygun`: okunan metin ona göre mi?
fn yeniden_oku(
    satirlar: &[&str],
    aday: &Aday,
    bicim: String,
    uygun: impl Fn(&str) -> bool,
) -> Option<Aday> {
    let derlenmis = TimeFormat::compile(&bicim).ok()?;
    let yerler = (aday.yerler.iter())
        .map(|yer| {
            let metin = &satirlar[yer.satir][yer.bas..];
            let (uzunluk, an) = derlenmis.prefix(metin)?;
            let bitti = !metin[uzunluk..].starts_with(|harf: char| harf.is_ascii_digit());
            (bitti && uygun(&metin[..uzunluk])).then(|| Yer {
                son: yer.bas + uzunluk,
                an: an.epoch_seconds(),
                ..yer.clone()
            })
        })
        .collect::<Option<Vec<Yer>>>()?;
    Some(Aday { bicim, yerler })
}

/// Zamanı en sık görülen yerde yazan satırlar. Bir kaydın devamındaki `"at": "2026-10-27 …"` da zaman yazar; birkaçı
/// logun desenini bozmasın.
///
/// Satırlar, zamandan önceki sözcüklerden çok olmalı: desende her sözcüğün yeri boş kalır, az satıra çok boşluklu bir
/// desen her zaman uyar. Mesajların içinde geçen birkaç zaman böyle elenir.
fn yerindekiler(satirlar: &[&str], mut aday: Aday) -> Option<Aday> {
    let yeri = |yer: &Yer| satirdaki_yeri(&satirlar[yer.satir][..yer.bas]);
    let mut sayilar = BTreeMap::new();
    for yer in &aday.yerler {
        *sayilar.entry(yeri(yer)).or_insert(0) += 1;
    }
    let (yaygin, sayi) = sayilar.into_iter().max_by_key(|&(_, sayi)| sayi)?;
    aday.yerler.retain(|yer| yeri(yer) == yaygin);
    (sayi >= EN_AZ.max(yaygin.0 + 1)).then_some(aday)
}

/// Zamanın satırdaki yeri: kendinden önceki sözcüklerin sayısı ve önceki harf, satırın başında yoktur. Harflerle
/// rakamlar bir sayılır.
fn satirdaki_yeri(once: &str) -> (usize, Option<char>) {
    let onceki = once.chars().next_back();
    (
        once.split_whitespace().count(),
        onceki.map(|harf| if harf.is_alphanumeric() { 'a' } else { harf }),
    )
}

/// Zamandan önceki ve sonraki metinler.
fn iki_yani<'a>(satirlar: &[&'a str], aday: &Aday) -> Vec<(&'a str, &'a str)> {
    (aday.yerler.iter())
        .map(|yer| {
            (
                &satirlar[yer.satir][..yer.bas],
                &satirlar[yer.satir][yer.son..],
            )
        })
        .collect()
}

fn seviyesiz_desen(satirlar: &[&str], aday: &Aday) -> String {
    let (once, sonra): (Vec<&str>, Vec<&str>) = iki_yani(satirlar, aday).into_iter().unzip();
    let once = iskelet(&once);
    // PHP'nin harfleriyle yazılamayan bir kesir (`.1234567`) mesajın başında kalmasın
    let kesirden_sonra: Vec<&str> = (sonra.iter())
        .filter_map(|metin| {
            let kesir = metin.strip_prefix(['.', ',', ':'])?;
            let kalan = kesir.trim_start_matches(|harf: char| harf.is_ascii_digit());
            (kalan.len() < kesir.len()).then_some(kalan)
        })
        .collect();
    let (isaret, ardi) = (ortak_bas(&sonra), ortak_bas(&kesirden_sonra));
    if kesirden_sonra.len() == sonra.len() && !isaret.is_empty() && !ardi.is_empty() {
        let ardi = kapanmayansiz(ardi);
        return format!("{once}%datetime%{isaret}%extra%{ardi}%message%");
    }
    format!("{once}%datetime%{}%message%", kapanmayansiz(isaret))
}

/// Seviye, en çok satırda bulunduğu yerde. Satırların hepsini okuyup okumadığına sonra bakılır.
fn seviyeli_desen(satirlar: &[&str], aday: &Aday) -> Option<String> {
    // Zamandan sonra mı, iki yanındaki harfler
    type Konum = (bool, Option<char>, Option<char>);
    // Satırların seviyeden öncesi, sonrası ve zamanın öteki yanı
    let mut konumlar: BTreeMap<Konum, Vec<[&str; 3]>> = BTreeMap::new();
    for (once, sonra) in iki_yani(satirlar, aday) {
        let mut gorulen: Vec<Konum> = Vec::new();
        for (metin, oteki, sonrada) in [(sonra, once, true), (once, sonra, false)] {
            for (bas, son) in seviyeler(metin) {
                let (bas, son) = (&metin[..bas], &metin[son..]);
                let konum = (sonrada, bas.chars().next_back(), son.chars().next());
                if !gorulen.contains(&konum) {
                    gorulen.push(konum);
                    konumlar.entry(konum).or_default().push([bas, son, oteki]);
                }
            }
        }
    }
    let ((sonrada, ..), bulunan) =
        (konumlar.into_iter()).max_by_key(|(_, bulunan)| bulunan.len())?;
    let parca =
        |sira: usize| -> Vec<&str> { bulunan.iter().map(|parcalar| parcalar[sira]).collect() };
    let (bas, son, oteki) = (iskelet(&parca(0)), parca(1), parca(2));
    Some(if sonrada {
        let (once, son) = (iskelet(&oteki), seviyeden_sonra(&son));
        format!("{once}%datetime%{bas}%level_name%{son}%message%")
    } else {
        let arasi = iskelet(&son);
        let son = kapanmayansiz(ortak_bas(&oteki));
        format!("{bas}%level_name%{arasi}%datetime%{son}%message%")
    })
}

/// Seviyeyle mesajın arasındaki işaretler. `INFO  | Worker started`: adlar boşlukla eşit uzunluğa getirilmişse ayraç
/// mesaja kalmaz.
fn seviyeden_sonra(sonra: &[&str]) -> String {
    let isaret = kapanmayansiz(ortak_bas(sonra));
    let dolgusuz: Vec<&str> = (sonra.iter())
        .map(|metin| metin.trim_start_matches(' '))
        .collect();
    let ayrac = kapanmayansiz(ortak_bas(&dolgusuz));
    if isaret.trim().is_empty() && !ayrac.is_empty() {
        format!("%extra%{ayrac}")
    } else {
        isaret.to_owned()
    }
}

/// Metindeki bilinen seviye adlarının yerleri.
fn seviyeler(metin: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    let mut yer = 0;
    metin
        .split_inclusive(|harf: char| !harf.is_alphanumeric())
        .filter_map(move |parca| {
            let bas = yer;
            yer += parca.len();
            let sozcuk = parca.trim_end_matches(|harf: char| !harf.is_alphanumeric());
            let adi = sozcuk.bytes().all(|harf| harf.is_ascii_alphabetic());
            (adi && seviye_oku(sozcuk).is_some()).then_some((bas, bas + sozcuk.len()))
        })
}

/// Parçaların ortak deseni: boşlukla ayrılan her sözcüğün yerinde ortak işaretleri ve `%extra%`.
fn iskelet(parcalar: &[&str]) -> String {
    let bolunmus: Vec<Vec<&str>> = (parcalar.iter())
        .map(|parca| parca.split(' ').collect())
        .collect();
    let adet = bolunmus.first().map_or(0, Vec::len);
    if bolunmus.iter().any(|sozcukler| sozcukler.len() != adet) {
        return sozcuk_iskeleti(parcalar);
    }
    let sozcukler: Vec<String> = (0..adet)
        .map(|sira| {
            let sozcukler: Vec<&str> = bolunmus.iter().map(|sozcukler| sozcukler[sira]).collect();
            sozcuk_iskeleti(&sozcukler)
        })
        .collect();
    sozcukler.join(" ")
}

/// Hepsinin başındaki ve sonundaki ortak işaretler, arasında `%extra%`; hepsi aynı işaretlerse yalnızca onlar.
fn sozcuk_iskeleti(parcalar: &[&str]) -> String {
    let bas = ortak_bas(parcalar);
    if parcalar.iter().all(|parca| *parca == bas) {
        return bas.to_owned();
    }
    let kalanlar: Vec<&str> = (parcalar.iter()).map(|parca| &parca[bas.len()..]).collect();
    let son = (kalanlar[0].char_indices().rev())
        .map(|(yer, _)| &kalanlar[0][yer..])
        .take_while(|son| {
            son.starts_with(|harf| ISARETLER.contains(harf))
                && kalanlar.iter().all(|kalan| kalan.ends_with(son))
        })
        .last()
        .unwrap_or("");
    format!("{bas}%extra%{son}")
}

/// Mesajdan önceki işaretler, içlerinde kapanmayan ilk ayraca kadar: `[db] Worker started` mesaja bütün geçsin.
fn kapanmayansiz(isaretler: &str) -> &str {
    let mut acik = Vec::new();
    for (yer, harf) in isaretler.char_indices() {
        match harf {
            '[' | '(' | '{' | '<' => acik.push(yer),
            ']' | ')' | '}' | '>' => {
                acik.pop();
            }
            _ => {}
        }
    }
    &isaretler[..acik.first().copied().unwrap_or(isaretler.len())]
}

/// Parçaların hepsinin başındaki işaretler.
fn ortak_bas<'a>(parcalar: &[&'a str]) -> &'a str {
    let ilk = parcalar.first().copied().unwrap_or("");
    (ilk.char_indices())
        .map(|(yer, harf)| &ilk[..yer + harf.len_utf8()])
        .take_while(|bas| {
            bas.ends_with(|harf| ISARETLER.contains(harf))
                && parcalar.iter().all(|parca| parca.starts_with(bas))
        })
        .last()
        .unwrap_or("")
}

#[cfg(test)]
mod testler {
    use std::io::Cursor;

    use super::*;

    const GUN: i64 = 86_400;

    fn an(metin: &str) -> DateTime {
        DateTime::from_record(metin)
    }

    /// Öneri, `Oneri`'nin alanlarıyla kısa yazılmış: desen, zaman, öteki zaman.
    fn onerilen(
        satirlar: &[&str],
        dosya: Option<&str>,
    ) -> Option<(String, String, Option<String>)> {
        let oneri = oner(satirlar, dosya.map(an))?;
        Some((
            oneri.desen,
            oneri.zaman.unwrap_or_else(|| "ISO".to_owned()),
            oneri.oteki_zaman,
        ))
    }

    /// `kalip`taki her `{d}`, `{s}` ve `{m}` yerine sıradaki gün, seviye ve mesaj.
    fn gunluk(kalip: &str) -> Vec<String> {
        let gunler = ["24", "25", "26", "27", "27", "28"];
        let seviyeler = ["INFO", "ERROR", "INFO", "WARNING", "INFO", "INFO"];
        let mesajlar = [
            "Worker started",
            "Payment 12 failed with error 4: card declined",
            "Sipariş 8 kaydedildi",
            "slow query: 1200 ms",
            "User 4 logged in",
            "Worker stopped",
        ];
        (gunler.iter().zip(seviyeler).zip(mesajlar))
            .map(|((gun, seviye), mesaj)| {
                kalip
                    .replace("{d}", gun)
                    .replace("{s}", seviye)
                    .replace("{m}", mesaj)
            })
            .collect()
    }

    #[test]
    fn satirlarin_bicimi_bulunur() {
        for (kalip, desen, zaman) in [
            (
                "{d}.10.2026 04:03:11 {s} {m}",
                "%datetime% %level_name% %message%",
                "j.n.Y H:i:s",
            ),
            (
                "2026/10/{d} 14:03:11.123 [main-1] {s}  com.acme.Shop - {m}",
                "%datetime% [%extra%] %level_name%  %message%",
                "Y/n/j G:i:s.v",
            ),
            (
                "[{s}] 2026-10-{d}T14:03:11.123456789Z {m}",
                "[%level_name%] %datetime% %message%",
                "ISO",
            ),
            (
                "{s}: Oct {d}, 2026 2:03:11,456 PM EET: {m}",
                "%level_name%: %datetime%: %message%",
                "M j, Y g:i:s,v A T",
            ),
            (
                "Sat Oct {d} 14:03:11 2026 | {s} | {m}",
                "%datetime% | %level_name% | %message%",
                "D M j G:i:s Y",
            ),
            (
                "pid=4 [10/{d}/2026 02:03 pm] <{s}> {m}",
                "%extra% [%datetime%] <%level_name%> %message%",
                "n/j/Y h:i A",
            ),
            (
                "202610{d}-140311;web-1;{s};{m}",
                "%datetime%;%extra%;%level_name%;%message%",
                "Ymd-His",
            ),
            (
                "{s}2026/10/{d} 14:03:11 {m}",
                "%level_name%%datetime% %message%",
                "Y/n/j G:i:s",
            ),
            // Mesajda da aynı biçimde bir zaman var
            (
                "{d}.10.2026 04:03:11 {s} backup of 01.10.2026 00:00:00: {m}",
                "%datetime% %level_name% %message%",
                "j.n.Y H:i:s",
            ),
            // Satırın başındaki sayı da Unix zamanı gibi okunur
            (
                "16{d}574{d}0 {d}.10.2026 04:03:11 {s} {m}",
                "%extra% %datetime% %level_name% %message%",
                "j.n.Y H:i:s",
            ),
        ] {
            let satirlar = gunluk(kalip);
            let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
            let beklenen = (desen.to_owned(), zaman.to_owned(), None);
            assert_eq!(onerilen(&satirlar, None), Some(beklenen), "{kalip}");
        }
    }

    /// Aynı dakikada, sayıları verilen günlerde birer kayıt: `{a}/{b}/2026 14:03:11 INFO ...`.
    fn tarihler(gunler: &[(u32, u32)], saat: &str) -> Vec<String> {
        (gunler.iter())
            .map(|(a, b)| format!("{a}/{b}/2026 {saat} INFO Sipariş kaydedildi"))
            .collect()
    }

    fn zamani(satirlar: &[String], dosya: Option<&str>) -> (String, Option<String>) {
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let (_, zaman, oteki) = onerilen(&satirlar, dosya).unwrap();
        (zaman, oteki)
    }

    #[test]
    fn gun_ile_ay_satirlardan_ayrilir() {
        let gun_once = ("j/n/Y G:i:s".to_owned(), None);
        let ay_once = ("n/j/Y G:i:s".to_owned(), None);
        // 13 bir ay olamaz
        let gunler = [(11, 10), (12, 10), (13, 10)];
        assert_eq!(zamani(&tarihler(&gunler, "14:03:11"), None), gun_once);
        let gunler = [(10, 11), (10, 12), (10, 13)];
        assert_eq!(zamani(&tarihler(&gunler, "14:03:11"), None), ay_once);
        // Log gelecekte yazılmış olamaz: 10 Kasım değil 11 Ekim
        let gunler = [(11, 10), (11, 10), (11, 10)];
        let satirlar = tarihler(&gunler, "14:03:11");
        assert_eq!(zamani(&satirlar, Some("2026-10-20 00:00:00")), gun_once);
        // Son kayıt dosyanın yazıldığı gündedir: 10 Kasım
        assert_eq!(zamani(&satirlar, Some("2026-11-10 14:05:00")), ay_once);
        // Log zamanda geri gitmez: 30 Kasım'dan sonra 1 Aralık gelir, 1 Ocak'tan sonra 1 Şubat
        let gunler = [(12, 10), (12, 11), (1, 12), (2, 12), (3, 12)];
        assert_eq!(zamani(&tarihler(&gunler, "14:03:11"), None), gun_once);
        // Sırası yalnızca birinde bozulmuyor; süreleri birbirinin beş katı değil
        let gunler = [(1, 10), (5, 10), (2, 11), (7, 11), (3, 12), (9, 12)];
        assert_eq!(zamani(&tarihler(&gunler, "14:03:11"), None), gun_once);
        // Art arda dört gün, dört ay değil
        let gunler = [(5, 10), (6, 10), (7, 10), (8, 10)];
        assert_eq!(zamani(&tarihler(&gunler, "14:03:11"), None), gun_once);
    }

    #[test]
    fn gun_ile_ay_ayrilmiyorsa_ikisi_de_soylenir() {
        let gunler = [(11, 10), (11, 10), (11, 10)];
        assert_eq!(
            zamani(&tarihler(&gunler, "14:03:11"), None),
            ("j/n/Y G:i:s".to_owned(), Some("n/j/Y G:i:s".to_owned()))
        );
        // 12 saatlik saat yazan yerlerde ay öncedir
        assert_eq!(
            zamani(&tarihler(&gunler, "02:03:11 PM"), None),
            ("n/j/Y h:i:s A".to_owned(), Some("j/n/Y h:i:s A".to_owned()))
        );
        // Aynı günü okuyan iki yazım ayrı sayılmaz: `May` hem kısa hem uzun addır
        let satirlar = gunluk("May {d}, 2026 14:03:11 {s} {m}");
        assert_eq!(zamani(&satirlar, None), ("M j, Y G:i:s".to_owned(), None));
    }

    #[test]
    fn sonraki_gunleri_de_okuyan_harfler_onerilir() {
        // Ayın başında tek rakam gelebilir; sıfır konduğu görülmeden `d` denmez
        let satirlar = gunluk("{d}.10.2026 14:03:11 {s} {m}");
        assert_eq!(zamani(&satirlar, None).0, "j.n.Y G:i:s");
        let mut satirlar = satirlar;
        satirlar.push("04.11.2026 09:03:11 INFO Worker started".to_owned());
        assert_eq!(zamani(&satirlar, None).0, "d.m.Y H:i:s");
        // Tek rakam boşlukla doldurulmuş
        let satirlar: Vec<String> = (["Sat Nov  7", "Sun Nov  8", "Tue Nov 10"].iter())
            .map(|gun| format!("{gun} 14:03:11 2026 INFO Worker started"))
            .collect();
        assert_eq!(zamani(&satirlar, None).0, "D M j G:i:s Y");
    }

    /// Adları boşlukla eşit uzunluğa getirilmiş seviyeler: ayraç mesajın başında kalmaz.
    #[test]
    fn hizalanmis_seviyeler_de_okunur() {
        for (sonra, desen) in [
            (" | ", "%datetime% %level_name%%extra%| %message%"),
            (" [db] ", "%datetime% %level_name% %message%"),
            (" ", "%datetime% %level_name% %message%"),
        ] {
            let satirlar: Vec<String> = (["INFO ", "ERROR", "WARN "].iter())
                .map(|seviye| format!("27.10.2026 14:03:11 {seviye}{sonra}Worker started"))
                .collect();
            let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
            assert_eq!(oner(&satirlar, None).unwrap().desen, desen);
        }
    }

    #[test]
    fn seviyesiz_loglara_da_onerilir() {
        // Her satırda seviye yok: kayıtların bir kısmını kaybetmektense hepsi INFO
        let mut satirlar = gunluk("{d}.10.2026 14:03:11.1234567 {m}");
        satirlar.push("28.10.2026 14:03:12.1234567 ERROR disk is almost full".to_owned());
        satirlar.push("  at Shop.Order.Save()".to_owned());
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let oneri = oner(&satirlar, None).unwrap();
        // Yazımı olmayan kesir mesajın başında kalmaz
        assert_eq!(oneri.desen, "%datetime%.%extra% %message%");
        assert_eq!(oneri.zaman.as_deref(), Some("j.n.Y G:i:s"));
        assert!(!oneri.seviyeli);
        assert_eq!((oneri.denenen, oneri.okunan), (8, 7));
    }

    /// Bütün satırların başında başka bir zaman var ama ilerlemiyor.
    #[test]
    fn satirin_ikinci_zamani_da_olabilir() {
        let satirlar: Vec<String> = ([(3, 24), (1, 25), (9, 26), (2, 27), (7, 28), (4, 29)].iter())
            .map(|(vade, gun)| {
                format!("{vade}.11.2026 10:00:00 2026/10/{gun} 14:03:11 INFO Order is due")
            })
            .collect();
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let desen = "%extra% %extra% %datetime% %level_name% %message%".to_owned();
        let beklenen = Some((desen, "Y/n/j G:i:s".to_owned(), None));
        assert_eq!(onerilen(&satirlar, None), beklenen);
    }

    /// En yeni kaydı üstte olan log.
    #[test]
    fn tersten_yazilan_log_da_okunur() {
        let mut satirlar = tarihler(&[(20, 10), (21, 10), (22, 10), (23, 10)], "14:03:11");
        satirlar.reverse();
        assert_eq!(zamani(&satirlar, None).0, "j/n/Y G:i:s");
    }

    #[test]
    fn log_olmayana_onerilmez() {
        let sayilar = gunluk("2026/10/{d} 14:03:11;21.5;48");
        let surumler = gunluk("## [1.{d}.0] - 2026-10-{d}");
        let gecikme = gunluk("{d}:03:11 {s} {m}");
        let yilsiz = gunluk("{d}/10 14:03:11 {s} {m}");
        let yilsiz_adli = gunluk("{d} Oct 14:03:11 - [{s}] {m}");
        // Başka bir sayının ya da adın parçası
        let sayinin_sonu = gunluk("x99{d}.10.2026 14:03:11 {s} {m}");
        let sayinin_basi = gunluk("202610{d}-140311123 {s} {m}");
        let adin_sonu = gunluk("webOct {d}, 2026 14:03:11 {s} {m}");
        // Zaman satırdan satıra ileri geri gidiyor: sıralanmamış bir tablo
        let sirasiz: Vec<String> = [3, 1, 9, 2, 8, 4, 7, 5, 6]
            .map(|gun| format!("{gun}.10.2026 14:03:11 INFO Sipariş kaydedildi"))
            .into();
        let az = gunluk("{d}.10.2026 14:03:11 {s} {m}")[..2].to_vec();
        for satirlar in [
            sayilar,
            surumler,
            gecikme,
            yilsiz,
            yilsiz_adli,
            sayinin_sonu,
            sayinin_basi,
            adin_sonu,
            sirasiz,
            az,
            Vec::new(),
        ] {
            let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
            assert_eq!(oner(&satirlar, None), None, "{satirlar:?}");
        }
    }

    #[test]
    fn okumadigi_satirlari_soyler_ya_da_susar() {
        // İki program: dört satırda bir başkasının kaydı
        let mut satirlar = Vec::new();
        for _ in 0..3 {
            satirlar.extend(gunluk("[main] {d}.10.2026 14:03:11 {s} {m}"));
            satirlar.push("2026/10/28 14:03:12 cron started".to_owned());
            satirlar.push("2026/10/28 14:03:12 cron stopped".to_owned());
        }
        satirlar.sort();
        let okunan: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let oneri = oner(&okunan, None).unwrap();
        assert_eq!(oneri.desen, "[%extra%] %datetime% %level_name% %message%");
        assert_eq!((oneri.okunan, oneri.baska_zamanli), (18, 6));
        // Ötekilerin kayıtları çoksa hiçbiri logun biçimi değildir
        for sira in 0..7 {
            satirlar.push(format!("web-1 at=2026-10-29 14:03:1{sira} served"));
            satirlar.push(format!("web-1 pid 7 <2026-10-29 14:03:1{sira}> served"));
        }
        let okunan: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        assert_eq!(oner(&okunan, None), None);

        // Desen devam satırlarını da kayıt sayıyorsa önerilmez
        let mut satirlar: Vec<String> = gunluk("web-1 {d}.10.2026 14:03:11 {m}");
        satirlar.insert(
            1,
            "  card expired on 01.10.2026 00:00:00 already".to_owned(),
        );
        let okunan: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        assert_eq!(oner(&okunan, None), None);

        // Biçim aynı yerde değişiyorsa hiçbiri logun biçimi değildir
        let mut satirlar = gunluk("{d}.10.2026 14:03:11 {s} {m}");
        satirlar.extend(gunluk("2026/10/{d} 14:03:11 {s} {m}"));
        satirlar.truncate(9);
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        assert_eq!(oner(&satirlar, None), None);
    }

    #[test]
    fn logun_zamani_hep_ayni_yerdedir() {
        // Satırların kimi `-`, kimi bir adla başlıyor; devam satırında zamandan önce bir değil üç sözcük var
        let mut satirlar: Vec<String> = (gunluk("{d}.10.2026 14:03:11 {s} {m}").iter())
            .zip(["-", "KERN", "-", "APP", "APP", "-"])
            .map(|(satir, bas)| format!("{bas} {satir}"))
            .collect();
        satirlar.insert(
            2,
            "  card expired on 01.10.2026 00:00:00 already".to_owned(),
        );
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let oneri = oner(&satirlar, None).unwrap();
        assert_eq!(oneri.desen, "%extra% %datetime% %level_name% %message%");
        assert_eq!((oneri.okunan, oneri.baska_zamanli), (6, 1));

        // Sözcük sayısı aynı, önceki harf başka; saniyenin kesri yalnızca bazılarında
        let mut satirlar = gunluk("[{d}.10.2026 14:03:11.25] {s} {m}");
        satirlar.extend(gunluk("[28.10.2026 14:03:12] {s} {m}"));
        satirlar.insert(2, "  since 01.10.2026 00:00:00 expired".to_owned());
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let oneri = oner(&satirlar, None).unwrap();
        assert_eq!(oneri.desen, "[%datetime%%extra%] %level_name% %message%");
        assert_eq!((oneri.okunan, oneri.baska_zamanli), (12, 1));
    }

    /// Yirmi beş kaydın birinin seviyesi tanınmıyor: önerilir ama söylenir.
    #[test]
    fn seviyesi_taninmayan_kayit_gizlenmez() {
        let mut satirlar = vec!["27.10.2026 14:03:11 <Error> disk 4 is almost full"; 24];
        satirlar.push("27.10.2026 14:03:11 <Fault> disk 4 is lost");
        let oneri = oner(&satirlar, None).unwrap();
        assert_eq!(oneri.desen, "%datetime% <%level_name%> %message%");
        assert_eq!((oneri.okunan, oneri.baska_zamanli), (24, 1));
    }

    /// Açılıştan beri geçen saniyeler: birkaçı `ymd.His` diye okunur, çoğu okunmaz.
    #[test]
    fn zamana_benzeyen_sayilar_zaman_sayilmaz() {
        let satirlar: Vec<String> = (0..40)
            .map(|sira| {
                format!(
                    "[261027.{:06}] usb {sira}: new device found",
                    1_311 + sira * 24_910
                )
            })
            .collect();
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let okunan = zaman_adaylari(&satirlar);
        let okunan = okunan.iter().find(|aday| aday.bicim == "ymd.His").unwrap();
        assert!((EN_AZ..satirlar.len() / 2).contains(&okunan.yerler.len()));
        assert_eq!(oner(&satirlar, None), None);
    }

    /// Bir kaydın devamındaki zamanlar logun biçimini değiştirmez.
    #[test]
    fn devam_satirlarindaki_zamanlar_bozmaz() {
        let mut satirlar = Vec::new();
        for satir in gunluk("2026-10-{d}T14:03:11+0300 {s}  [db] {m}") {
            satirlar.extend([satir, "{".into(), r#"  "id": 4"#.into(), "}".into()]);
        }
        satirlar.insert(3, r#"  "at": "2026-10-20T10:00:00+0300","#.into());
        // Unix zamanı gibi görünen numaralar zaman sayılmaz
        satirlar.extend((0..5).map(|sira| format!("  order 160457430{sira} is queued")));
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let oneri = oner(&satirlar, None).unwrap();
        assert_eq!(oneri.desen, "%datetime% %level_name%  %message%");
        assert_eq!((oneri.okunan, oneri.baska_zamanli), (6, 1));
    }

    #[test]
    fn logdan_yalnizca_isaretler_gecer() {
        let satirlar = gunluk(
            "gizli$parola 'q'\"x\" §ü% key={d}!a `b` 2026/10/{d} 14:03:11 [tok_9\\f] {s} (şifre-7) {m}",
        );
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let oneri = oner(&satirlar, None).unwrap();
        let kalan = ["%datetime%", "%level_name%", "%extra%", "%message%"]
            .iter()
            .fold(oneri.desen.clone(), |desen, ad| desen.replace(ad, ""));
        let gecebilir =
            |harf: char| harf == ' ' || (harf.is_ascii_punctuation() && !"$\"\\`!%".contains(harf));
        assert!(kalan.chars().all(gecebilir), "{}", oneri.desen);
        assert_eq!(oneri.zaman.as_deref(), Some("Y/n/j G:i:s"));
        assert_eq!(oneri.okunan, 6);
    }

    /// Yılı yazmayan bir logun mesajlarında geçen zamanlar logun zamanı değildir.
    #[test]
    fn mesajlardaki_zamanlardan_desen_cikarilmaz() {
        let satirlar: Vec<String> = (0..40)
            .map(|sira| match sira % 10 {
                7 => format!(
                    "27 Oct 14:03:11 - [INFO] next run at 2026-10-{:02} 03:00:00",
                    1 + sira / 2
                ),
                _ => format!("27 Oct 14:03:11 - [INFO] order {sira} was saved"),
            })
            .collect();
        let satirlar: Vec<&str> = satirlar.iter().map(String::as_str).collect();
        let adaylar = zaman_adaylari(&satirlar);
        assert!(adaylar.iter().any(|aday| aday.yerler.len() == 4));
        assert_eq!(oner(&satirlar, None), None);
    }

    /// Büyük bir logun başı ve sonu okunur: gün ile ayı ayıran satırlar sonda olabilir.
    #[test]
    fn buyuk_logun_sonuna_da_bakilir() {
        let satir = |gun: i64| {
            let gun =
                DateTime::from_epoch_seconds(an("2026-10-01 14:03:11").epoch_seconds() + gun * GUN);
            let gun = gun.to_string();
            format!(
                "{}/{}/2026 {} INFO Sipariş kaydedildi {}\n",
                &gun[8..10],
                &gun[5..7],
                &gun[11..],
                "x".repeat(90)
            )
        };
        // Başta hep 1 Ekim, sonda 20 Ekim'e kadar
        let mut log = satir(0).repeat(5_000);
        (1..20).for_each(|gun| log.push_str(&satir(gun)));
        assert!(log.len() as u64 > BASTAN + SONDAN);
        let oneri = girdiden(&mut Cursor::new(log.as_bytes()), None)
            .unwrap()
            .unwrap();
        assert_eq!(oneri.zaman.as_deref(), Some("d/m/Y G:i:s"));
        assert_eq!(oneri.oteki_zaman, None);
        assert_eq!((oneri.denenen, oneri.okunan), (600, 600));
        // Satırlar uzunsa sondakiler 200'den azdır; ilki yarımdır, sayılmaz
        let uzun = format!(
            "27.10.2026 14:03:11 INFO Sipariş kaydedildi {}",
            "x".repeat(955)
        );
        let log = format!("{uzun}\n").repeat(400);
        assert_eq!(log.len(), 400 * 1_000 + 400);
        let oneri = girdiden(&mut Cursor::new(log.as_bytes()), None)
            .unwrap()
            .unwrap();
        assert_eq!((oneri.denenen, oneri.okunan), (262 + 65, 262 + 65));
        // Küçük log bir kez okunur
        let kucuk = satir(0).repeat(5);
        let oneri = girdiden(&mut Cursor::new(kucuk.as_bytes()), None)
            .unwrap()
            .unwrap();
        assert_eq!((oneri.denenen, oneri.okunan), (5, 5));
    }

    #[test]
    fn bozuk_girdide_de_calisir() {
        let uzun = "1.1.2026 ".repeat(60_000);
        let baytlar: Vec<u8> = (0..400_000_u32)
            .map(|sayi| (sayi.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        let kesik = "ğ27.10.2026 14:03".repeat(40);
        for girdi in [
            uzun.as_bytes(),
            &baytlar,
            kesik.as_bytes(),
            b"\n\n\r\n",
            b"",
        ] {
            assert_eq!(girdiden(&mut Cursor::new(girdi), None).unwrap(), None);
        }
    }
}
