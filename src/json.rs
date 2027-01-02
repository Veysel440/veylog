//! JSON çıktısı: özeti başka programların (jq, CI adımları, betikler) okuyabileceği biçimde yazar.
//!
//! Alan adları, sabit değerler (`method`, `severity`) ve yer tutucular (`<NUM>`) İngilizcedir
//! ve arayüzün dilinden bağımsızdır: betikler dil değişince bozulmaz.
//!
//! JSON yazmak için bir kütüphane kullanılmadı: yalnızca yazıyoruz ve yapı küçük. JSON'un
//! kendisi bir Rust `enum`'ıyla modellenir (serde_json'daki `Value` türü de böyle bir enum'dır)
//! ve özyinelemeli olarak yazılır. Doğruluğu testlerde serde_json ile ayrıştırılarak denetlenir;
//! serde_json yalnızca geliştirme bağımlılığıdır, programın içine girmez.

use std::io::{self, Write};

use crate::ani_artis::{AniArtis, AniArtislar, EN_AZ_DILIM, EN_AZ_MAD, EN_DUSUK_SEVIYE, ESIK};
use crate::datetime::DateTime;
use crate::duzenli::{Duzen, DuzenliHata, Duzenliler};
use crate::gorunmeyen::{Cagri, Gorunmeyenler, Sayim, Yol};
use crate::guven::Guven;
use crate::hafiza::HafizaOzeti;
use crate::hafiza::isaret::Durum;
use crate::kalite::{Kalite, Kapsam, en_cok};
use crate::karsilastirma::{
    ANLAMLILIK, ARTIS_KATI, Degisim, EN_AZ_KAYIT, Kanit, Karsilastirma, Pencere, YANLIS_PAYI,
};
use crate::lang::Lang;
use crate::parmak_izi::ParmakIzi;
use crate::rapor::{
    FiltreOzeti, IstisnaMetinleri, KalipSatiri, Ozet, SaatDilimiOzeti, gorunmezler,
};
use crate::surum::Gecis;
use crate::zincir::{Halka, OncekiIstisnalar, Zincir};

/// Bir JSON değeri. Nesnelerde alanlar eklendikleri sırayla yazılır.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    /// `null`
    Yok,
    /// `true` ya da `false`
    Mantiksal(bool),
    Sayi(usize),
    Ondalik(f64),
    Metin(String),
    Dizi(Vec<Json>),
    Nesne(Vec<(&'static str, Json)>),
}

impl Json {
    /// Okunaklı (girintili) JSON olarak yazar. `derinlik`: değerin iç içe kaçıncı düzeyde
    /// olduğu; her düzey iki boşluk girintidir.
    pub fn yaz(&self, cikti: &mut impl Write, derinlik: usize) -> io::Result<()> {
        match self {
            Json::Yok => write!(cikti, "null"),
            Json::Mantiksal(deger) => write!(cikti, "{deger}"),
            Json::Sayi(sayi) => write!(cikti, "{sayi}"),
            // Rust ondalık sayıları hiçbir zaman "1e-7" gibi üslü yazmaz ("0.0000001");
            // her iki yazım da geçerli JSON'dur. NaN ve sonsuz ise JSON'da yoktur.
            Json::Ondalik(sayi) if sayi.is_finite() => write!(cikti, "{sayi}"),
            Json::Ondalik(_) => write!(cikti, "null"),
            Json::Metin(metin) => metin_yaz(cikti, metin),
            Json::Dizi(ogeler) if ogeler.is_empty() => write!(cikti, "[]"),
            Json::Dizi(ogeler) => {
                writeln!(cikti, "[")?;
                for (sira, oge) in ogeler.iter().enumerate() {
                    girinti_yaz(cikti, derinlik + 1)?;
                    oge.yaz(cikti, derinlik + 1)?;
                    // Son ögeden sonra virgül olmaz; JSON fazladan virgülü kabul etmez
                    if sira + 1 < ogeler.len() {
                        write!(cikti, ",")?;
                    }
                    writeln!(cikti)?;
                }
                girinti_yaz(cikti, derinlik)?;
                write!(cikti, "]")
            }
            Json::Nesne(alanlar) if alanlar.is_empty() => write!(cikti, "{{}}"),
            Json::Nesne(alanlar) => {
                writeln!(cikti, "{{")?;
                for (sira, (anahtar, deger)) in alanlar.iter().enumerate() {
                    girinti_yaz(cikti, derinlik + 1)?;
                    metin_yaz(cikti, anahtar)?;
                    write!(cikti, ": ")?;
                    deger.yaz(cikti, derinlik + 1)?;
                    if sira + 1 < alanlar.len() {
                        write!(cikti, ",")?;
                    }
                    writeln!(cikti)?;
                }
                girinti_yaz(cikti, derinlik)?;
                write!(cikti, "}}")
            }
        }
    }
}

fn girinti_yaz(cikti: &mut impl Write, derinlik: usize) -> io::Result<()> {
    write!(cikti, "{:1$}", "", derinlik * 2)
}

/// JSON metni: çift tırnak içinde, RFC 8259'a göre kaçışlı.
///
/// Kaçış zorunlu olanlar: `"`, `\` ve U+0000–U+001F arasındaki kontrol karakterleri. Log
/// mesajlarında sekme ve terminal renk kodları (ESC, U+001B) gerçekten görülür.
///
/// DEL (U+007F) ve C1 kontrol karakterleri (U+0080–U+009F) de kaçılır. Zorunlu değildir, RFC
/// her karakterin kaçılmasına izin verir; böylece JSON doğrudan terminale yazıldığında da
/// (`veylog --bicim json dosya.log`) içinde terminalin komut sayacağı tek karakter kalmaz.
/// Yazının yönünü değiştiren ve görünmeyen karakterler de öteki biçimlerdeki kararla kaçılır
/// ([`gorunmezler`]); kaçılan karakter JSON okunduğunda aynen geri gelir. `\u` UTF-16 birimi
/// yazar: U+FFFF'in üstündekiler (etiket karakterleri) bir vekil (surrogate) çiftidir,
/// U+E0041 → `\udb40\udc41`. Türkçe harfler ve diğer bütün karakterler UTF-8 olarak olduğu
/// gibi yazılır.
fn metin_yaz(cikti: &mut impl Write, metin: &str) -> io::Result<()> {
    write!(cikti, "\"")?;
    for (harf, gorunmez) in gorunmezler(metin) {
        match harf {
            '"' => write!(cikti, "\\\"")?,
            '\\' => write!(cikti, "\\\\")?,
            '\n' => write!(cikti, "\\n")?,
            '\r' => write!(cikti, "\\r")?,
            '\t' => write!(cikti, "\\t")?,
            '\u{08}' => write!(cikti, "\\b")?,
            '\u{0C}' => write!(cikti, "\\f")?,
            // `is_control` (U+0000–U+001F, U+007F, U+0080–U+009F) ve görünmez karakterler
            gizli if gorunmez || gizli.is_control() => {
                for birim in gizli.encode_utf16(&mut [0; 2]) {
                    write!(cikti, "\\u{birim:04x}")?;
                }
            }
            diger => write!(cikti, "{diger}")?,
        }
    }
    write!(cikti, "\"")
}

/// Özeti JSON olarak yazar.
///
/// `--ilk` ve `--siralama` burada da geçerlidir: "rows" dizisi tablodaki satırlardır, "omitted"
/// sınır yüzünden dışarıda kalanların sayısıdır. Bütün satırlar için `--hepsi`.
pub fn yaz(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    ozet_json(ozet).yaz(cikti, 0)?;
    writeln!(cikti)
}

/// Özetin JSON ağacı. Kalıplar ve örnekler kısaltılmadan tam halleriyle yazılır. Bütün
/// zamanlar raporun saat diliminde, `2026-10-24 16:10:00` biçimindedir; dilim `time_zone`
/// alanındadır.
fn ozet_json(ozet: &Ozet) -> Json {
    let zaman_araligi = match ozet.zaman_araligi {
        Some((en_eski, en_yeni)) => {
            Json::Nesne(vec![("oldest", zaman(en_eski)), ("newest", zaman(en_yeni))])
        }
        None => Json::Yok,
    };
    let seviyeler = ozet
        .seviyeler
        .iter()
        .map(|&(seviye, adet)| (seviye.ad(), Json::Sayi(adet)))
        .collect();
    let satirlar = ozet
        .gosterilecek_satirlar()
        .iter()
        .map(satir_json)
        .collect();
    let analiz = &ozet.analiz;

    let mut alanlar = vec![
        ("version", metin(env!("CARGO_PKG_VERSION"))),
        ("file", metin(&ozet.dosya)),
        ("lines", Json::Sayi(ozet.satir_sayisi)),
        ("records", Json::Sayi(ozet.kayit_sayisi)),
        ("continuation_lines", Json::Sayi(ozet.devam_satiri_sayisi)),
        ("orphan_lines", Json::Sayi(ozet.yetim_satir_sayisi)),
    ];
    // Yalnızca birden çok dosya okunduysa. Hepsi yazılır: `--ilk` kalıpları sınırlar
    if !ozet.dosyalar.is_empty() {
        let dosyalar = ozet.dosyalar.iter().map(|dosya| {
            Json::Nesne(vec![
                ("file", metin(&dosya.ad)),
                ("lines", Json::Sayi(dosya.sayilar.satir)),
                ("records", Json::Sayi(dosya.sayilar.kayit)),
                ("continuation_lines", Json::Sayi(dosya.sayilar.devam)),
                ("orphan_lines", Json::Sayi(dosya.sayilar.yetim)),
            ])
        });
        alanlar.push(("files", Json::Dizi(dosyalar.collect())));
    }
    if ozet.ayarlar.guvenli {
        alanlar.push(("safe", Json::Mantiksal(true)));
    }
    // Filtre yalnızca verildiyse yazılır; normal raporun biçimi değişmez
    if let Some(filtre) = &ozet.filtre {
        alanlar.push(("filter", filtre_json(filtre)));
    }
    let mut kaliplar = vec![
        ("distinct_messages", Json::Sayi(analiz.ham_mesaj_sayisi)),
        (
            "distinct_messages_estimated",
            Json::Mantiksal(analiz.ham_mesaj_yaklasik),
        ),
        ("masked_messages", Json::Sayi(analiz.maskeli_mesaj_sayisi)),
        ("drain_patterns", Json::Sayi(analiz.kalip_sayisi)),
        ("groups", Json::Sayi(analiz.satirlar.len())),
        (
            "threshold",
            Json::Ondalik(ozet.ayarlar.drain.similarity_threshold),
        ),
        ("location", metin(ozet.ayarlar.konum_turu.ingilizce_ad())),
        ("sort", metin(ozet.ayarlar.siralama.ingilizce_ad())),
        ("omitted", Json::Sayi(ozet.gosterilmeyen())),
        ("rows", Json::Dizi(satirlar)),
    ];
    // Yalnızca bellek sınırına ulaşıldıysa
    if let Some(eksikler) = &analiz.eksikler {
        kaliplar.push((
            "memory_limit",
            Json::Nesne(vec![
                ("values_not_listed", Json::Sayi(eksikler.degersiz)),
                ("other", Json::Sayi(eksikler.diger)),
                (
                    "masked_messages_estimated",
                    Json::Mantiksal(analiz.maskeli_mesaj_yaklasik),
                ),
            ]),
        ));
    }
    // Yalnızca karışık bir satır varsa
    if let Some(karisiklar) = analiz.karisiklar() {
        kaliplar.push((
            "mixed",
            Json::Nesne(vec![
                ("rows", Json::Sayi(karisiklar.satir)),
                ("records", Json::Sayi(karisiklar.kayit)),
            ]),
        ));
    }
    // Yalnızca ERROR ve üstünde kendi satırı olmayan bir kayıt varsa
    if let Some(gorunmeyenler) = &analiz.gorunmeyenler {
        let cagri = ozet.ayarlar.cagri.as_deref();
        kaliplar.push(("without_own_row", gorunmeyenler_json(gorunmeyenler, cagri)));
    }
    // Yalnızca kural verildiyse; normal raporun biçimi değişmez
    if !ozet.ayarlar.maskeler.is_empty() {
        let kurallar = ozet.ayarlar.maskeler.iter();
        // Yalnızca adları: desen bir müşterinin adı olabilir, rapor ise paylaşılır
        let kurallar = kurallar.map(|kural| metin(kural.name())).collect();
        kaliplar.push(("masks", Json::Dizi(kurallar)));
    }
    alanlar.extend([
        ("time_range", zaman_araligi),
        (
            "time_zone",
            ozet.saat_dilimi
                .as_ref()
                .map_or(Json::Yok, saat_dilimi_json),
        ),
        ("levels", Json::Nesne(seviyeler)),
        ("patterns", Json::Nesne(kaliplar)),
    ]);
    // Bu bölümler yalnızca istendiyse yazılır; normal raporun biçimi değişmez
    if ozet.ayarlar.karsilastir.is_some() {
        // Sürüm değişikliği bulunamadıysa null
        let karsilastirma = (ozet.karsilastirma.as_ref()).map_or(Json::Yok, |karsilastirma| {
            karsilastirma_json(ozet, karsilastirma)
        });
        alanlar.push(("comparison", karsilastirma));
    }
    if let Some(ani_artislar) = &ozet.ani_artislar {
        alanlar.push(("spikes", ani_artis_json(ozet, ani_artislar)));
    }
    if let Some(duzenliler) = &ozet.duzenliler {
        alanlar.push(("periodic", duzenli_json(ozet, duzenliler)));
    }
    if let Some(kalite) = &ozet.kalite {
        alanlar.push(("quality", kalite_json(kalite)));
    }
    if let Some(hafiza) = &ozet.hafiza {
        alanlar.push(("memory", hafiza_json(ozet, hafiza)));
    }
    Json::Nesne(alanlar)
}

/// Kendi satırı olmayan kayıtların JSON'u. "critical" CRITICAL, ALERT ve EMERGENCY'dir; böyle bir
/// kayıt yoksa null'dur. "separate" onları ayıracak seviye filtreleridir: "separates" filtrenin ne
/// kadarını ayıracağı ("all", "some", "none"), "command" hazır komut. Filtre bir şey ayırmıyorsa ya
/// da çağrı aynen yinelenemiyorsa null'dur.
fn gorunmeyenler_json(gorunmeyenler: &Gorunmeyenler, cagri: Option<&Cagri>) -> Json {
    let sayim_json = |sayim: &Option<Sayim>| match sayim {
        Some(sayim) => Json::Nesne(vec![
            ("records", Json::Sayi(sayim.adet())),
            ("mixed", Json::Sayi(sayim.karisik)),
            ("other", Json::Sayi(sayim.diger)),
            ("first", zaman(sayim.ilk)),
            ("last", zaman(sayim.son)),
        ]),
        None => Json::Yok,
    };
    let yollar = gorunmeyenler.yollar.iter().map(|yol| {
        let (seviye, ayirir, komut) = match *yol {
            Yol::Filtrele { seviye, yeter } => (
                seviye,
                if yeter { "all" } else { "some" },
                cagri.and_then(|cagri| cagri.komut(seviye, Lang::En)),
            ),
            Yol::Daralt { seviye } => (seviye, "none", None),
        };
        Json::Nesne(vec![
            ("level", metin(seviye.ad())),
            ("separates", metin(ayirir)),
            ("command", komut.as_deref().map_or(Json::Yok, metin)),
        ])
    });
    Json::Nesne(vec![
        ("critical", sayim_json(&gorunmeyenler.kritik)),
        ("error", sayim_json(&gorunmeyenler.hata)),
        ("separate", Json::Dizi(yollar.collect())),
    ])
}

/// Hafızanın JSON'u: "seen_groups" ve "unseen_groups" hafızadaki grupların bu raporda
/// görülenleri ve görülmeyenleridir. Dosya bu çalıştırmada oluşturulduysa "new_file" true'dur
/// ve "first_seen" boştur: karşılaştırılacak bir şey yoktur. "marks" ve "came_back" yalnızca
/// dosyada işaret varsa yazılır.
fn hafiza_json(ozet: &Ozet, hafiza: &HafizaOzeti) -> Json {
    let liste = |siralar: &[usize]| {
        let satirlar = ozet.sinirla(siralar).iter();
        let satirlar = satirlar.map(|&sira| satir_json(&ozet.analiz.satirlar[sira]));
        Json::Nesne(vec![
            ("count", Json::Sayi(siralar.len())),
            ("omitted", Json::Sayi(ozet.disarida_kalan(siralar))),
            ("rows", Json::Dizi(satirlar.collect())),
        ])
    };
    let mut alanlar = vec![
        ("file", metin(&hafiza.dosya)),
        ("new_file", Json::Mantiksal(hafiza.yeni_dosya)),
        ("seen_groups", Json::Sayi(hafiza.gorulen)),
        ("unseen_groups", Json::Sayi(hafiza.gorulmeyen)),
        ("first_seen", liste(&hafiza.ilk_kez)),
    ];
    if let Some([bilinen, duzeltilen]) = hafiza.isaretler {
        let sayilar = vec![
            ("known", Json::Sayi(bilinen)),
            ("fixed", Json::Sayi(duzeltilen)),
        ];
        alanlar.push(("marks", Json::Nesne(sayilar)));
        alanlar.push(("came_back", liste(&hafiza.geri_gelen)));
    }
    Json::Nesne(alanlar)
}

/// Filtrenin JSON'u: verilmeyen sınırlar null'dır. `records` filtreye uyan kayıtlardır;
/// dosyanın bütün kayıtları en üstteki `records`tır.
fn filtre_json(filtre: &FiltreOzeti) -> Json {
    let zaman_ya_da_yok = |zaman: Option<DateTime>| zaman.map_or(Json::Yok, self::zaman);
    Json::Nesne(vec![
        (
            "min_level",
            filtre.seviye.map_or(Json::Yok, |seviye| metin(seviye.ad())),
        ),
        ("since", zaman_ya_da_yok(filtre.baslangic)),
        ("until", zaman_ya_da_yok(filtre.bitis)),
        (
            "last_seconds",
            filtre
                .son
                .map_or(Json::Yok, |saniye| Json::Sayi(saniye as usize)),
        ),
        ("records", Json::Sayi(filtre.kayit_sayisi)),
    ])
}

/// Saat diliminin JSON'u: raporun dilimi, nereden geldiği (`--saat-dilimi` ya da logda yazılı
/// ilk dilim) ve kayıtların ona nasıl alındığı.
fn saat_dilimi_json(dilim: &SaatDilimiOzeti) -> Json {
    let cevrilen_dilimler = dilim
        .sayilar
        .cevrilen_dilimler
        .iter()
        .map(|kaynak| Json::Metin(kaynak.to_string()))
        .collect();
    Json::Nesne(vec![
        ("zone", Json::Metin(dilim.dilim.to_string())),
        (
            "source",
            metin(if dilim.verildi { "option" } else { "log" }),
        ),
        ("converted_records", Json::Sayi(dilim.sayilar.cevrilen)),
        ("converted_from", Json::Dizi(cevrilen_dilimler)),
        ("records_without_zone", Json::Sayi(dilim.sayilar.yazilmamis)),
    ])
}

/// Karşılaştırmanın JSON'u: nokta, iki yarı, "artan" ve "azalan" eşikleri ve dört liste. Listeler en
/// fazla `--ilk` kadar satır içerir; "omitted" dışarıda kalanları, "strong" kanıtı güçlü olanların
/// hepsini sayar.
fn karsilastirma_json(ozet: &Ozet, karsilastirma: &Karsilastirma) -> Json {
    // `yari`: yalnızca bir yarıda görülen kalıpların yarısı; kanıtları onun dilimleriyle ölçülür
    let guclu = |degisimler: &[Degisim]| degisimler.iter().filter(|d| d.guclu()).count();
    let liste = |degisimler: &[Degisim], yari: Option<&Pencere>| {
        let satirlar = ozet
            .sinirla(degisimler)
            .iter()
            .map(|degisim| degisim_json(ozet, degisim, karsilastirma.gecis.is_some()))
            .collect();
        let mut alanlar = vec![
            ("count", Json::Sayi(degisimler.len())),
            ("omitted", Json::Sayi(ozet.disarida_kalan(degisimler))),
            ("strong", Json::Sayi(guclu(degisimler))),
        ];
        if let Some(yari) = yari {
            alanlar.extend([
                ("slices", Json::Sayi(yari.dilim_sayisi)),
                ("slice_seconds", Json::Sayi(yari.dilim_saniye)),
            ]);
        }
        alanlar.push(("rows", Json::Dizi(satirlar)));
        Json::Nesne(alanlar)
    };
    let mut alanlar = vec![("point", zaman(karsilastirma.nokta))];
    if let Some(gecis) = &karsilastirma.gecis {
        alanlar.push(("release", gecis_json(gecis, karsilastirma.arada)));
    }
    alanlar.extend([
        ("before", pencere_json(&karsilastirma.once)),
        ("after", pencere_json(&karsilastirma.sonra)),
        ("min_factor", Json::Ondalik(ARTIS_KATI)),
        ("significance", Json::Ondalik(ANLAMLILIK)),
        ("min_records", Json::Sayi(EN_AZ_KAYIT)),
        ("false_discovery_rate", Json::Ondalik(YANLIS_PAYI)),
        ("overall_factor", Json::Ondalik(karsilastirma.genel.kat)),
        (
            "overall_is_traffic",
            Json::Mantiksal(karsilastirma.genel.trafik),
        ),
        (
            "required_factor",
            Json::Ondalik(karsilastirma.genel.gereken_kat()),
        ),
        (
            "overall_decrease_factor",
            Json::Ondalik(karsilastirma.genel.azalis),
        ),
        (
            "required_decrease_factor",
            Json::Ondalik(karsilastirma.genel.gereken_azalis()),
        ),
        (
            "new",
            liste(&karsilastirma.yeni, Some(&karsilastirma.sonra)),
        ),
        (
            "gone",
            liste(&karsilastirma.kaybolan, Some(&karsilastirma.once)),
        ),
        ("increased", liste(&karsilastirma.artan, None)),
        ("decreased", liste(&karsilastirma.azalan, None)),
    ]);
    Json::Nesne(alanlar)
}

/// `--karsilastir surum`un bulduğu geçiş. "directory" güvenli raporda null'dır. "uncounted": eski
/// sürümün son kaydı ("before"un "end"i) ile yenisinin ilk kaydı ("point") arasındaki kayıtlar.
fn gecis_json(gecis: &Gecis, arada: usize) -> Json {
    let surenler = (gecis.surenler.iter())
        .map(|suren| {
            Json::Nesne(vec![
                ("release", metin(&suren.ad)),
                ("records", Json::Sayi(suren.adet)),
                ("last", zaman(suren.son)),
            ])
        })
        .collect();
    Json::Nesne(vec![
        (
            "directory",
            gecis.klasor.as_deref().map_or(Json::Yok, metin),
        ),
        ("from", metin(&gecis.eski)),
        ("to", metin(&gecis.yeni)),
        ("uncounted", Json::Sayi(arada)),
        ("still_writing", Json::Dizi(surenler)),
    ])
}

fn pencere_json(pencere: &Pencere) -> Json {
    Json::Nesne(vec![
        ("start", zaman(pencere.baslangic)),
        ("end", zaman(pencere.bitis)),
        ("seconds", Json::Sayi(pencere.saniye)),
        ("records", Json::Sayi(pencere.kayit_sayisi)),
    ])
}

/// Karşılaştırmadaki bir satır: kalıp satırının alanları ve iki yarıdaki sayıları.
///
/// "weak_reason" kanıtı güçlü bir değişimde null'dır.
/// "uncounted" yalnızca bir geçişte yazılır.
fn degisim_json(ozet: &Ozet, degisim: &Degisim, gecis: bool) -> Json {
    let (guven, neden) = match degisim.kanit {
        Kanit::Guclu => ("strong", Json::Yok),
        Kanit::Tesaduf => ("weak", metin("chance")),
        Kanit::Genel => ("weak", metin("overall_change")),
        Kanit::Olaylar => ("weak", metin("few_events")),
    };
    let mut alanlar = satir_alanlari(&ozet.analiz.satirlar[degisim.satir]);
    alanlar.push(("before", Json::Sayi(degisim.once)));
    if gecis {
        alanlar.push(("uncounted", Json::Sayi(degisim.arada)));
    }
    alanlar.extend([
        ("after", Json::Sayi(degisim.sonra)),
        // Yenilerde kat sonsuzdur; JSON'da sonsuz olmadığı için null yazılır
        ("factor", Json::Ondalik(degisim.kat)),
        ("p_value", Json::Ondalik(degisim.p_degeri)),
        ("confidence", metin(guven)),
        ("weak_reason", neden),
    ]);
    if let Some(dolu) = degisim.dolu {
        alanlar.push(("slices_seen", Json::Sayi(dolu)));
    }
    Json::Nesne(alanlar)
}

/// Ani artışların JSON'u: dilimler, eşikler ve en fazla `--ilk` kadar artış. Logda kayıt yoksa
/// "start" ve "end" null'dır; log `min_slices`'tan kısaysa artış aranmaz.
fn ani_artis_json(ozet: &Ozet, ani_artislar: &AniArtislar) -> Json {
    let (baslangic, bitis) = match ani_artislar.aralik {
        Some((baslangic, bitis)) => (zaman(baslangic), zaman(bitis)),
        None => (Json::Yok, Json::Yok),
    };
    let artislar = &ani_artislar.artislar;
    let satirlar = ozet
        .sinirla(artislar)
        .iter()
        .map(|artis| artis_json(ozet, artis))
        .collect();
    Json::Nesne(vec![
        (
            "slice_minutes",
            Json::Sayi(usize::from(ani_artislar.dilim_dakika)),
        ),
        ("min_level", metin(EN_DUSUK_SEVIYE.ad())),
        ("start", baslangic),
        ("end", bitis),
        ("slices", Json::Sayi(ani_artislar.dilim_sayisi)),
        ("min_slices", Json::Sayi(EN_AZ_DILIM)),
        ("threshold", Json::Ondalik(ESIK)),
        ("min_mad", Json::Ondalik(EN_AZ_MAD)),
        ("count", Json::Sayi(artislar.len())),
        ("strong", Json::Sayi(ani_artislar.guclu_sayisi())),
        ("omitted", Json::Sayi(ozet.disarida_kalan(artislar))),
        ("rows", Json::Dizi(satirlar)),
    ])
}

/// Bir ani artış: kalıp satırının alanları, kalıbın olağan seviyesi ve artışın kendisi.
/// Satırın alanları (seviye, ilk, son, örnek) bütün kalıbındır; artışınkiler "spike"ta.
///
/// "weak_reason" güçlü bir artışta null'dır. "ongoing": logun sonunda da sürüyor.
fn artis_json(ozet: &Ozet, artis: &AniArtis) -> Json {
    let (guven, neden) = match artis.guven {
        Guven::Guclu => ("strong", Json::Yok),
        Guven::YakinDuzey => ("weak", metin("recent_level")),
        Guven::Trafik => ("weak", metin("traffic")),
        Guven::Yinelenen => ("weak", metin("repeats")),
    };
    let mut alanlar = satir_alanlari(&ozet.analiz.satirlar[artis.satir]);
    alanlar.extend([
        ("usual", Json::Ondalik(artis.olagan)),
        ("mad", Json::Ondalik(artis.mad)),
        (
            "spike",
            Json::Nesne(vec![
                ("start", zaman(artis.baslangic)),
                ("end", zaman(artis.bitis)),
                ("slices", Json::Sayi(artis.dilim_sayisi)),
                ("records", Json::Sayi(artis.kayit_sayisi)),
                ("level", metin(artis.seviye.ad())),
                ("first", zaman(artis.ilk)),
                ("last", zaman(artis.son)),
                ("sample", metin(&artis.ornek)),
                (
                    "kind",
                    metin(if artis.suren { "sustained" } else { "jump" }),
                ),
                ("ongoing", Json::Mantiksal(artis.bitmedi)),
                ("confidence", metin(guven)),
                ("weak_reason", neden),
                (
                    "peak",
                    Json::Nesne(vec![
                        ("start", zaman(artis.zirve_baslangic)),
                        ("end", zaman(artis.zirve_bitis)),
                        ("count", Json::Sayi(artis.zirve_adet)),
                        ("score", Json::Ondalik(artis.puan)),
                    ]),
                ),
            ]),
        ),
    ]);
    Json::Nesne(alanlar)
}

/// Düzenli tekrarlayan hataların JSON'u: aranan en uzun dönem ve en fazla `--ilk` kadar satır. Log hiçbir
/// döneme yetmiyorsa "longest_period_seconds" null'dır ve düzen aranmaz.
fn duzenli_json(ozet: &Ozet, duzenliler: &Duzenliler) -> Json {
    let hatalar = &duzenliler.hatalar;
    let satirlar = (ozet.sinirla(hatalar).iter())
        .map(|hata| duzenli_satir_json(ozet, hata))
        .collect();
    Json::Nesne(vec![
        ("min_level", metin(EN_DUSUK_SEVIYE.ad())),
        (
            "longest_period_seconds",
            (duzenliler.en_uzun).map_or(Json::Yok, |donem| Json::Sayi(donem as usize)),
        ),
        ("count", Json::Sayi(hatalar.len())),
        ("omitted", Json::Sayi(ozet.disarida_kalan(hatalar))),
        ("rows", Json::Dizi(satirlar)),
    ])
}

/// Düzenli tekrarlayan bir satır: kalıp satırının alanları ve düzeni. "kind" saate bağlı bir düzende
/// "calendar", sabit aralıkta "interval"dır; ikincisinde "offset_seconds" ve "spread_seconds" null'dır.
/// "offset_seconds" dönemin başındandır: gün 00:00'da, hafta pazartesi başlar.
fn duzenli_satir_json(ozet: &Ozet, hata: &DuzenliHata) -> Json {
    let saniye = |saniye: u32| Json::Sayi(saniye as usize);
    let (tur, donem, evre, yayilma) = match hata.duzen {
        Duzen::Takvim { donem, yayilma, .. } => (
            "calendar",
            donem,
            hata.duzen.evresi().map_or(Json::Yok, saniye),
            saniye(yayilma),
        ),
        Duzen::Aralik { saniye } => ("interval", saniye, Json::Yok, Json::Yok),
    };
    let mut alanlar = satir_alanlari(&ozet.analiz.satirlar[hata.satir]);
    alanlar.push((
        "schedule",
        Json::Nesne(vec![
            ("kind", metin(tur)),
            ("period_seconds", saniye(donem)),
            ("offset_seconds", evre),
            ("spread_seconds", yayilma),
            ("seen", Json::Sayi(hata.gorulen)),
            ("cycles", Json::Sayi(hata.tur)),
            ("records", Json::Sayi(hata.kayit)),
            ("scheduled_records", Json::Sayi(hata.duzenli_kayit)),
        ]),
    ));
    Json::Nesne(alanlar)
}

/// Log kalitesi. "errors_without_user" rapor kullanıcı saymıyorsa, "records_below_warning" seviye filtresi
/// onları ayırdıysa null'dır; "coverage" da hesaplanamadıysa.
fn kalite_json(kalite: &Kalite) -> Json {
    let biliniyorsa = |sayi: Option<usize>| sayi.map_or(Json::Yok, Json::Sayi);
    let kapsam = match kalite.kapsam {
        Kapsam::HataYok { .. } | Kapsam::Kisa => Json::Yok,
        Kapsam::Hesaplandi {
            uzunluk,
            tur,
            tek,
            belirsiz,
        } => Json::Nesne(vec![
            ("log_seconds", Json::Sayi(uzunluk as usize)),
            ("error_kinds", Json::Sayi(tur)),
            ("seen_once", Json::Sayi(tek)),
            ("expected_new_events", Json::Sayi(tek)),
            ("expected_new_events_max", Json::Sayi(en_cok(tek))),
            ("records_of_unknown_kind", Json::Sayi(belirsiz)),
        ]),
    };
    Json::Nesne(vec![
        ("error_records", Json::Sayi(kalite.hata)),
        ("errors_without_exception", Json::Sayi(kalite.istisnasiz)),
        ("errors_without_location", Json::Sayi(kalite.yersiz)),
        ("errors_without_user", biliniyorsa(kalite.kullanicisiz)),
        ("records_below_warning", biliniyorsa(kalite.trafik)),
        ("records_without_zone", Json::Sayi(kalite.dilimsiz)),
        ("unrecognized_levels", Json::Sayi(kalite.taninmayan_seviye)),
        ("other_program_lines", Json::Sayi(kalite.baska_bicim)),
        ("orphan_lines", Json::Sayi(kalite.yetim)),
        ("coverage", kapsam),
    ])
}

/// Tablodaki bir satırın JSON'u.
fn satir_json(satir: &KalipSatiri) -> Json {
    Json::Nesne(satir_alanlari(satir))
}

/// Bir kalıp satırının alanları. Erişim logundaki bir hatada "response" sunucunun yanıtıdır
/// (`HTTP 500`); öteki satırlarda bu alan yazılmaz.
///
/// İstisnası olmayan satırlarda "exception" null'dır; istisnanın
/// uygulama kodunda yeri bulunamadıysa "file", "line" ve "method" null'dır. View hatalarında
/// konum bir şablondur; şablonun satırı bilinmediği için "line" null'dır. "method" konumun
/// içinde bulunduğu fonksiyondur; konum satırla belirlendiyse null'dır. Kalıptaki yer
/// tutucular İngilizce adlarıyladır (`<NUM>`).
fn satir_alanlari(satir: &KalipSatiri) -> Vec<(&'static str, Json)> {
    let istisna = match &satir.parmak_izi {
        Some(parmak_izi) if parmak_izi.yanit().is_none() => {
            let (dosya, satir_no) = match parmak_izi.konum() {
                // u32 her zaman usize'a sığar (Rust'ın desteklediği bütün sistemler 32 ya da
                // 64 bit); `as` burada bilgi kaybettirmez
                Some((dosya, satir_no)) => (
                    metin(&dosya),
                    satir_no.map_or(Json::Yok, |satir_no| Json::Sayi(satir_no as usize)),
                ),
                None => (Json::Yok, Json::Yok),
            };
            let mut alanlar = vec![
                ("class", Json::Metin(parmak_izi.sinif())),
                ("file", dosya),
                ("line", satir_no),
                ("method", parmak_izi.metot().map_or(Json::Yok, metin)),
            ];
            if let Some(durum) = parmak_izi.http_durumu() {
                alanlar.push(("http_status", Json::Sayi(usize::from(durum))));
            }
            // Yalnızca kayıtların mesajlarının söylemediği bir metin varsa
            if !satir.istisna_metinleri.bos() {
                alanlar.push(("messages", istisna_metinleri_json(&satir.istisna_metinleri)));
            }
            if !satir.onceki_istisnalar.bos() {
                alanlar.push(("previous", onceki_json(&satir.onceki_istisnalar)));
            }
            Json::Nesne(alanlar)
        }
        _ => Json::Yok,
    };

    let mut alanlar = vec![
        ("count", Json::Sayi(satir.adet)),
        ("level", metin(satir.seviye.ad())),
        ("first", zaman(satir.ilk)),
        ("last", zaman(satir.son)),
        ("pattern", metin(&satir.kalip)),
        ("sample", metin(&satir.ornek)),
        ("variables", degiskenler_json(satir)),
        ("exception", istisna),
    ];
    let yanit = satir.parmak_izi.as_ref().and_then(ParmakIzi::yanit);
    if let Some(yanit) = yanit {
        alanlar.push(("response", metin(yanit)));
    }
    if satir.karisik {
        alanlar.push(("mixed", Json::Mantiksal(true)));
    }
    // Yalnızca kayıtlarında kullanıcı yazıyorsa
    if let Some(isaret) = satir.isaret {
        let guc = isaret
            .guclu
            .map(|guclu| if guclu { "strong" } else { "weak" });
        let mut alanlari = vec![
            ("state", metin(isaret.json_adi())),
            ("as_of", zaman(isaret.zaman)),
        ];
        if isaret.durum == Durum::Duzeltildi {
            alanlari.push(("confidence", guc.map_or(Json::Yok, metin)));
        }
        alanlar.push(("mark", Json::Nesne(alanlari)));
    }
    if let Some(sayi) = satir.kullanicilar {
        let sayi = vec![
            ("count", Json::Sayi(sayi.adet)),
            ("estimated", Json::Mantiksal(sayi.yaklasik)),
            ("records", Json::Sayi(sayi.kayit)),
        ];
        alanlar.push(("users", Json::Nesne(sayi)));
    }
    // Yalnızca birden çok dosya okunduysa; adlar raporun başındaki "files"dakilerdir
    let dosyalar = satir.dosyalar.tam();
    if dosyalar.len() > 0 {
        let pay = |(ad, adet)| Json::Nesne(vec![("file", metin(ad)), ("count", Json::Sayi(adet))]);
        alanlar.push(("files", Json::Dizi(dosyalar.map(pay).collect())));
    }
    // Yalnızca `<OTHER>` satırında
    if !satir.taniklar.is_empty() {
        let turler = satir.taniklar.iter().map(|tanik| {
            Json::Nesne(vec![
                ("level", metin(tanik.seviye.ad())),
                ("pattern", metin(&tanik.kalip)),
                (
                    "exception_class",
                    tanik.sinif.as_deref().map_or(Json::Yok, metin),
                ),
                ("count", Json::Sayi(tanik.adet)),
                ("count_exact", Json::Mantiksal(tanik.tam)),
            ])
        });
        alanlar.push(("includes", Json::Dizi(turler.collect())));
    }
    alanlar
}

/// İstisnaların mesajlarda yazmayan metinleri: en sık görülenler adetleriyle, listelenmeyen farklı
/// metin sayısı ve metni saklanmamış kayıtların sayısı.
fn istisna_metinleri_json(metinler: &IstisnaMetinleri) -> Json {
    Json::Nesne(vec![
        ("values", degerler_json(&metinler.metinler)),
        ("others", Json::Sayi(metinler.baska)),
        ("unlisted_records", Json::Sayi(metinler.saklanmayan)),
    ])
}

/// İstisnaların sardığı önceki istisnalar. Bir zincirin halkaları dıştan içe sıralıdır; `skipped`,
/// sonuncusundan hemen önce yazılmayanların sayısıdır.
fn onceki_json(oncekiler: &OncekiIstisnalar) -> Json {
    let halka = |halka: &Halka<'_>| {
        Json::Nesne(vec![
            ("class", metin(&halka.sinif)),
            ("file", halka.dosya.as_deref().map_or(Json::Yok, metin)),
            (
                "line",
                (halka.satir).map_or(Json::Yok, |satir| Json::Sayi(satir as usize)),
            ),
        ])
    };
    let zincir = |(zincir, adet): &(Zincir<'_>, usize)| {
        Json::Nesne(vec![
            (
                "exceptions",
                Json::Dizi(zincir.halkalar().iter().map(halka).collect()),
            ),
            ("skipped", Json::Sayi(zincir.atlanan())),
            ("count", Json::Sayi(*adet)),
        ])
    };
    Json::Nesne(vec![
        (
            "values",
            Json::Dizi(oncekiler.zincirler.iter().map(zincir).collect()),
        ),
        ("others", Json::Sayi(oncekiler.baska)),
        ("unlisted_records", Json::Sayi(oncekiler.saklanmayan)),
    ])
}

fn degerler_json(degerler: &[(String, usize)]) -> Json {
    let deger = |(deger, adet): &(String, usize)| {
        Json::Nesne(vec![("value", metin(deger)), ("count", Json::Sayi(*adet))])
    };
    Json::Dizi(degerler.iter().map(deger).collect())
}

/// Kalıptaki `<*>` konumlarının değerleri: her konum için sırası (1'den), en sık değerler
/// adetleriyle ve listelenmeyen farklı değer sayısı. Kalıpta `<*>` yoksa boş dizi.
fn degiskenler_json(satir: &KalipSatiri) -> Json {
    Json::Dizi(
        satir
            .degiskenler
            .iter()
            .map(|degisken| {
                Json::Nesne(vec![
                    ("position", Json::Sayi(degisken.konum)),
                    ("values", degerler_json(&degisken.degerler)),
                    ("others", Json::Sayi(degisken.baska)),
                ])
            })
            .collect(),
    )
}

fn metin(metin: &str) -> Json {
    Json::Metin(metin.to_owned())
}

/// Bir an, raporun saat diliminde: "2026-10-24 16:10:00"
fn zaman(zaman: DateTime) -> Json {
    Json::Metin(zaman.to_string())
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::ani_artis::{CARPAN, deneme_logu};
    use crate::datetime::TimePoint;
    use crate::karsilastirma::Nokta;
    use crate::parmak_izi::KonumTuru;
    use crate::rapor::RaporAyarlari;

    const ORNEK_LOG: &str = include_str!("../ornekler/laravel.log");

    fn yazi(deger: &Json) -> String {
        let mut cikti = Vec::new();
        deger.yaz(&mut cikti, 0).unwrap();
        String::from_utf8(cikti).unwrap()
    }

    /// Örnek logun JSON raporu, serde_json ile ayrıştırılmış olarak.
    fn ornek_rapor(ayarlar: &RaporAyarlari) -> serde_json::Value {
        let ozet = Ozet::metinden("ornekler/laravel.log", ORNEK_LOG, ayarlar).unwrap();
        let mut cikti = Vec::new();
        yaz(&mut cikti, &ozet).unwrap();
        // Geçerli bir JSON değilse burada hata verir
        serde_json::from_slice(&cikti).expect("geçerli JSON değil")
    }

    #[test]
    fn ozel_karakterler_kacilir() {
        assert_eq!(yazi(&metin("a\"b\\c\nd\te")), r#""a\"b\\c\nd\te""#);
        // RFC'deki kısa kaçışlar; \u000d de geçerli olurdu ama okunması zordur
        assert_eq!(yazi(&metin("\r\u{8}\u{c}")), r#""\r\b\f""#);
        // Kontrol karakterleri \u ile, Türkçe harfler olduğu gibi
        assert_eq!(
            yazi(&metin("\u{1b}[31mKırmızı\u{0}")),
            r#""\u001b[31mKırmızı\u0000""#
        );
        // Sınırlar: U+001F son zorunlu kaçış; boşluk ve ~ kaçılmaz; DEL ve C1 kaçılır;
        // U+00A0 (bölünmez boşluk) kontrol değildir
        assert_eq!(
            yazi(&metin("\u{1f} ~\u{7f}\u{80}\u{9b}\u{9f}\u{a0}")),
            "\"\\u001f ~\\u007f\\u0080\\u009b\\u009f\u{a0}\""
        );
        // Yön ve sıfır genişlik karakterleri \u ile; ZWJ (emoji birleştirici) olduğu gibi
        assert_eq!(
            yazi(&metin("a\u{202e}b\u{200b}c\u{feff}👩\u{200d}💻")),
            "\"a\\u202eb\\u200bc\\ufeff👩\u{200d}💻\""
        );
        // Görünmez karakterler de; U+FFFF'in üstündekiler vekil çiftiyle. U+FE0F emojinin
        // ardında olduğu gibi kalır
        assert_eq!(
            yazi(&metin("a\u{ad}\u{2028}\u{e0041}\u{1d173}\u{fe0f}⚠\u{fe0f}")),
            "\"a\\u00ad\\u2028\\udb40\\udc41\\ud834\\udd73\\ufe0f⚠\u{fe0f}\""
        );
    }

    #[test]
    fn zor_metinler_bozulmadan_geri_okunur() {
        // Yazıp serde_json ile geri okuyunca aynı metin çıkmalı
        for zor in [
            "",
            "düz metin",
            "\"tırnak\" ve \\ters bölü\\",
            "sekme\tsatır\nbaşı\rgeri",
            "\u{0}\u{1}\u{8}\u{c}\u{1b}\u{1f}\u{7f}\u{80}\u{9b}\u{9f}",
            "Ünlü harfler: ğüşıöçĞÜŞİÖÇ",
            "emoji 🚀 ve U+2028 \u{2028} ayıracı",
            "yön \u{202e}ters\u{202c} ve \u{2066}yalıtım\u{2069}\u{200b}",
            "gizli \u{e0001}\u{e0041}\u{e007f}\u{e0100}\u{1d17a}\u{ad}\u{3164}\u{fe0f} ⚠\u{fe0f}",
            r"App\Jobs\FaturaGonder",
        ] {
            let okunan: String = serde_json::from_str(&yazi(&metin(zor))).unwrap();
            assert_eq!(okunan, zor);
        }
    }

    #[test]
    fn sayilar_ve_bos_degerler() {
        assert_eq!(yazi(&Json::Ondalik(0.7)), "0.7");
        assert_eq!(yazi(&Json::Ondalik(1.0)), "1");
        assert_eq!(yazi(&Json::Ondalik(f64::NAN)), "null");
        assert_eq!(yazi(&Json::Sayi(42)), "42");
        assert_eq!(yazi(&Json::Dizi(vec![])), "[]");
        assert_eq!(yazi(&Json::Nesne(vec![])), "{}");
    }

    #[test]
    fn ic_ice_yapi_girintili_yazilir() {
        let deger = Json::Nesne(vec![
            ("a", Json::Sayi(1)),
            ("b", Json::Dizi(vec![Json::Yok, metin("x")])),
            ("c", Json::Nesne(vec![])),
        ]);
        assert_eq!(
            yazi(&deger),
            "{\n  \"a\": 1,\n  \"b\": [\n    null,\n    \"x\"\n  ],\n  \"c\": {}\n}"
        );
    }

    #[test]
    fn ornek_log_raporu_gecerli_ve_dogru() {
        let rapor = ornek_rapor(&RaporAyarlari::default());

        assert_eq!(rapor["file"], "ornekler/laravel.log");
        assert_eq!(rapor["lines"], 205);
        assert_eq!(rapor["time_range"]["oldest"], "2026-10-24 08:59:58");
        assert_eq!(rapor["levels"]["CRITICAL"], 2);
        assert_eq!(rapor["levels"]["ERROR"], 16);

        let kaliplar = &rapor["patterns"];
        assert_eq!(kaliplar["drain_patterns"], 23);
        assert_eq!(kaliplar["groups"], 24);
        assert_eq!(kaliplar["threshold"], 0.7);
        assert_eq!(kaliplar["location"], "method");
        assert_eq!(kaliplar["sort"], "severity");
        // Varsayılan --ilk 10: on satır yazılır, kalanlar sayılır
        assert_eq!(kaliplar["rows"].as_array().unwrap().len(), 10);
        assert_eq!(kaliplar["omitted"], 14);

        // Zamanlar ve metinler kısaltılmadan, sınıf adı tam haliyle
        let redis = &kaliplar["rows"][0];
        assert_eq!(redis["level"], "CRITICAL");
        assert_eq!(redis["first"], "2026-10-24 17:05:13");
        assert_eq!(
            redis["exception"]["file"],
            "app/Http/Middleware/HizSiniri.php"
        );
        assert_eq!(redis["exception"]["line"], 22);
        // Konumun içinde bulunduğu fonksiyon, tam adıyla
        assert_eq!(
            redis["exception"]["method"],
            r"App\Http\Middleware\HizSiniri->handle"
        );

        let kayit = &kaliplar["rows"][3];
        assert_eq!(
            kayit["exception"]["class"],
            r"Illuminate\Database\UniqueConstraintViolationException"
        );
        // Terminal 80 karakterde keser; JSON'daki kalıp tam haliyle 253 karakter
        let kalip = kayit["pattern"].as_str().unwrap();
        assert_eq!(kalip.chars().count(), 253);
        assert!(kalip.ends_with("values (<*>, <EMAIL>, <TIME>, <TIME>))"));
    }

    #[test]
    fn joker_konumlarinin_degerleri_yazilir() {
        let rapor = ornek_rapor(&RaporAyarlari {
            ilk: None,
            ..RaporAyarlari::default()
        });
        let satirlar = rapor["patterns"]["rows"].as_array().unwrap();
        let girisler = satirlar
            .iter()
            .find(|satir| satir["pattern"] == "Kullanıcı <NUM> <*> yaptı")
            .unwrap();
        assert_eq!(
            girisler["variables"],
            serde_json::json!([{
                "position": 3,
                "values": [{"value": "giriş", "count": 8}, {"value": "çıkış", "count": 1}],
                "others": 0
            }])
        );
        // Jokersiz kalıpta boş dizi
        let sepet = satirlar
            .iter()
            .find(|satir| satir["pattern"] == "Sepet önbellekten okundu")
            .unwrap();
        assert_eq!(sepet["variables"], serde_json::json!([]));
        // Birden çok joker ve listelenmeyen değerler
        let log: String = (0..7)
            .map(|sira| {
                format!(
                    "[2026-10-24 10:00:{sira:02}] local.INFO: Durum: ORDER_{sira} için OLAY_{} işlendi\n",
                    sira % 2
                )
            })
            .collect();
        let ozet = Ozet::metinden("a.log", &log, &RaporAyarlari::default()).unwrap();
        let mut cikti = Vec::new();
        yaz(&mut cikti, &ozet).unwrap();
        let rapor: serde_json::Value = serde_json::from_slice(&cikti).unwrap();
        let satir = &rapor["patterns"]["rows"][0];
        assert_eq!(satir["pattern"], "Durum: <*> için <*> işlendi");
        let degiskenler = satir["variables"].as_array().unwrap();
        assert_eq!(degiskenler.len(), 2);
        assert_eq!(degiskenler[0]["position"], 2);
        assert_eq!(degiskenler[0]["values"].as_array().unwrap().len(), 5);
        assert_eq!(degiskenler[0]["others"], 2);
        assert_eq!(degiskenler[1]["position"], 4);
        assert_eq!(
            degiskenler[1]["values"],
            serde_json::json!([{"value": "OLAY_0", "count": 4}, {"value": "OLAY_1", "count": 3}])
        );
        assert_eq!(degiskenler[1]["others"], 0);
    }

    #[test]
    fn satirla_belirlenen_konumda_metot_yok() {
        let ayarlar = RaporAyarlari {
            konum_turu: KonumTuru::Satir,
            ..RaporAyarlari::default()
        };
        let rapor = ornek_rapor(&ayarlar);
        assert_eq!(rapor["patterns"]["location"], "line");
        let redis = &rapor["patterns"]["rows"][0];
        assert_eq!(redis["exception"]["line"], 22);
        assert!(redis["exception"]["method"].is_null());
    }

    #[test]
    fn saat_dilimi_yazilir() {
        // Laravel'in biçiminde saat dilimi yazılmaz: alan null
        assert!(ornek_rapor(&RaporAyarlari::default())["time_zone"].is_null());
        // Yaz saatinden kış saatine geçen bir log: zamanlar ilk dilimde (+03:00)
        let metin = "[2026-10-25T02:30:00+03:00] local.ERROR: Kuyruk 1 dolu\n\
                     [2026-10-25T02:10:00+02:00] local.ERROR: Kuyruk 2 dolu";
        let ozet = Ozet::metinden("a.log", metin, &RaporAyarlari::default()).unwrap();
        let mut cikti = Vec::new();
        yaz(&mut cikti, &ozet).unwrap();
        let rapor: serde_json::Value = serde_json::from_slice(&cikti).unwrap();
        assert_eq!(
            rapor["time_zone"],
            serde_json::json!({
                "zone": "+03:00",
                "source": "log",
                "converted_records": 1,
                "converted_from": ["+02:00"],
                "records_without_zone": 0
            })
        );
        assert_eq!(
            rapor["time_range"],
            serde_json::json!({"oldest": "2026-10-25 02:30:00", "newest": "2026-10-25 03:10:00"})
        );
        let satir = &rapor["patterns"]["rows"][0];
        assert_eq!(
            (&satir["first"], &satir["last"]),
            (&"2026-10-25 02:30:00".into(), &"2026-10-25 03:10:00".into())
        );
    }

    #[test]
    fn filtre_yalnizca_verildiyse_yazilir() {
        use crate::filtre::Filtre;
        use crate::kayit::Seviye;
        assert!(
            ornek_rapor(&RaporAyarlari::default())
                .get("filter")
                .is_none()
        );
        let ayarlar = RaporAyarlari {
            filtre: Filtre {
                seviye: Some(Seviye::Warning),
                baslangic: TimePoint::parse("16:00"),
                ..Filtre::default()
            },
            ..RaporAyarlari::default()
        };
        let rapor = ornek_rapor(&ayarlar);
        assert_eq!(
            rapor["filter"],
            serde_json::json!({
                "min_level": "WARNING",
                "since": "2026-10-24 16:00:00",
                "until": null,
                "last_seconds": null,
                "records": 13
            })
        );
        // Dosyanın kayıt sayısı değişmez; seviyeler filtreye uyanlardır
        assert_eq!(rapor["records"], 59);
        assert!(rapor["levels"].get("INFO").is_none());
        // Alan yetim satırlardan sonra, zaman aralığından önce yazılır
        let ozet = Ozet::metinden("ornekler/laravel.log", ORNEK_LOG, &ayarlar).unwrap();
        let mut cikti = Vec::new();
        yaz(&mut cikti, &ozet).unwrap();
        let metin = String::from_utf8(cikti).unwrap();
        let yer = |alan: &str| metin.find(&format!("\n  \"{alan}\": ")).unwrap();
        assert!(yer("orphan_lines") < yer("filter"));
        assert!(yer("filter") < yer("time_range"));
    }

    #[test]
    fn karsilastirma_istenirse_yazilir() {
        // İstenmediyse alan hiç yok: normal raporun biçimi değişmez
        let normal = ornek_rapor(&RaporAyarlari::default());
        assert!(normal.get("comparison").is_none());

        let rapor = ornek_rapor(&RaporAyarlari {
            karsilastir: TimePoint::parse("16:11").map(Nokta::An),
            ..RaporAyarlari::default()
        });
        let karsilastirma = &rapor["comparison"];
        assert_eq!(karsilastirma["point"], "2026-10-24 16:11:00");
        // `json!`: serde_json'un JSON yazımına benzeyen makrosu; karşılaştırmak için bir değer üretir
        assert_eq!(
            karsilastirma["before"],
            serde_json::json!({
                "start": "2026-10-24 08:59:58",
                "end": "2026-10-24 16:11:00",
                "seconds": 25_862,
                "records": 39
            })
        );
        assert_eq!(
            karsilastirma["after"],
            serde_json::json!({
                "start": "2026-10-24 16:11:00",
                "end": "2026-10-24 18:31:07",
                "seconds": 8_408,
                "records": 20
            })
        );
        assert_eq!(karsilastirma["min_factor"], 2.0);
        assert_eq!(karsilastirma["significance"], 0.01);
        assert_eq!(karsilastirma["min_records"], 2);
        assert_eq!(karsilastirma["new"]["count"], 3);
        // Varsayılan --ilk 10: on bir kaybolanın onu yazılır, biri sayılır
        let kaybolan = &karsilastirma["gone"];
        assert_eq!(kaybolan["count"], 11);
        assert_eq!(kaybolan["rows"].as_array().unwrap().len(), 10);
        assert_eq!(kaybolan["omitted"], 1);
        assert_eq!(kaybolan["rows"][0]["factor"], 0.0);
        // Yenide kat sonsuz; JSON'da sonsuz olmadığı için null
        assert!(karsilastirma["new"]["rows"][0]["factor"].is_null());
        // Kanıt yalnızca bir yarıda görülenlerde: yarılar 2.156 ve 900 saniyelik dilimlere bölünür
        for (liste, dilim, saniye) in [("gone", 12, 2_156), ("new", 10, 900)] {
            let liste = &karsilastirma[liste];
            assert_eq!(liste["strong"], 0);
            assert_eq!(
                (&liste["slices"], &liste["slice_seconds"]),
                (&dilim.into(), &saniye.into())
            );
            let satir = &liste["rows"][0];
            assert_eq!(
                (&satir["confidence"], &satir["slices_seen"]),
                (&"weak".into(), &1.into())
            );
            assert_eq!(satir["weak_reason"], "chance");
        }
        for liste in ["increased", "decreased"] {
            let liste = &karsilastirma[liste];
            assert_eq!(liste["strong"], 0);
            assert!(liste.get("slices").is_none() && liste.get("slice_seconds").is_none());
        }
        assert_eq!(karsilastirma["decreased"]["count"], 0);
        for (alan, kat) in [("overall_factor", 1.0), ("required_factor", 2.0)] {
            assert_eq!(karsilastirma[alan], kat);
        }
        for (alan, kat) in [
            ("overall_decrease_factor", 1.0),
            ("required_decrease_factor", 2.0),
        ] {
            assert_eq!(karsilastirma[alan], kat);
        }

        let artan = &karsilastirma["increased"]["rows"][0];
        assert_eq!(
            (&artan["count"], &artan["before"], &artan["after"]),
            (&6.into(), &1.into(), &5.into())
        );
        // Beş kayıt altı dakikada: tek bir olaydır
        assert_eq!(artan["confidence"], "weak");
        assert_eq!(artan["weak_reason"], "few_events");
        assert!(artan.get("slices_seen").is_none());
        // scipy.stats.binom.sf(4, 6, 8408 / 34270)
        let p_degeri = artan["p_value"].as_f64().unwrap();
        assert!((p_degeri - 0.00424335232204597).abs() < 1e-15);
    }

    #[test]
    fn ani_artislar_istenirse_yazilir() {
        let normal = ornek_rapor(&RaporAyarlari::default());
        assert!(normal.get("spikes").is_none());

        let rapor = ornek_rapor(&RaporAyarlari {
            ani_artis: Some(10),
            ..RaporAyarlari::default()
        });
        let ani_artislar = &rapor["spikes"];
        // Satırlar dışındaki alanlar: dilimler ve eşikler
        let mut ust_bilgi = ani_artislar.clone();
        ust_bilgi.as_object_mut().unwrap().remove("rows");
        assert_eq!(
            ust_bilgi,
            serde_json::json!({
                "slice_minutes": 10,
                "min_level": "WARNING",
                "start": "2026-10-24 08:50:00",
                "end": "2026-10-24 18:40:00",
                "slices": 59,
                "min_slices": 10,
                "threshold": 3.5,
                // Rust 1.0'ı "1" diye yazar; serde_json onu tamsayı olarak okur
                "min_mad": 1,
                "count": 1,
                "strong": 1,
                "omitted": 0
            })
        );

        // Satır: kalıp satırının alanları, olağan seviye ve artışın kendisi
        let satir = &ani_artislar["rows"][0];
        assert_eq!(satir["count"], 6);
        assert!(satir["pattern"].as_str().unwrap().starts_with("cURL error"));
        assert_eq!(satir["exception"]["file"], "app/Services/OdemeServisi.php");
        assert_eq!(satir["usual"].as_f64(), Some(0.0));
        assert_eq!(satir["mad"].as_f64(), Some(0.0));
        assert_eq!(
            satir["spike"],
            serde_json::json!({
                "start": "2026-10-24 16:10:00",
                "end": "2026-10-24 16:20:00",
                "slices": 1,
                "records": 6,
                "level": "ERROR",
                "first": "2026-10-24 16:10:02",
                "last": "2026-10-24 16:16:02",
                "sample": "cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes received (see https://curl.haxx.se/libcurl/c/libcurl-errors.html) for https://api.odeme.test/v1/tahsilat",
                "kind": "jump",
                "ongoing": false,
                "confidence": "strong",
                "weak_reason": null,
                "peak": {
                    "start": "2026-10-24 16:10:00",
                    "end": "2026-10-24 16:20:00",
                    "count": 6,
                    "score": CARPAN * 6.0
                }
            })
        );
    }

    #[test]
    fn ani_artislar_ilk_kadar_ve_alanlari_tam() {
        let metin = deneme_logu();
        let ayarlar = RaporAyarlari {
            ani_artis: Some(1),
            ilk: Some(2),
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("a.log", &metin, &ayarlar).unwrap();
        let mut cikti = Vec::new();
        yaz(&mut cikti, &ozet).unwrap();
        let rapor: serde_json::Value = serde_json::from_slice(&cikti).unwrap();
        let ani_artislar = &rapor["spikes"];

        // Üç artışın ikisi yazılır, biri sayılır
        assert_eq!(ani_artislar["count"], 3);
        assert_eq!(ani_artislar["omitted"], 1);
        let satirlar = ani_artislar["rows"].as_array().unwrap();
        assert_eq!(satirlar.len(), 2);

        // Üç dilimlik artış: zirve ortadaki dilim
        assert_eq!(satirlar[0]["pattern"], "Kuyruk dolu");
        assert_eq!(
            satirlar[0]["spike"],
            serde_json::json!({
                "start": "2026-10-24 10:30:00",
                "end": "2026-10-24 10:33:00",
                "slices": 3,
                "records": 22,
                "level": "ERROR",
                "first": "2026-10-24 10:30:30",
                "last": "2026-10-24 10:32:36",
                "sample": "Kuyruk dolu",
                "kind": "jump",
                "ongoing": false,
                "confidence": "strong",
                "weak_reason": null,
                "peak": {
                    "start": "2026-10-24 10:31:00",
                    "end": "2026-10-24 10:32:00",
                    "count": 9,
                    "score": CARPAN * 9.0
                }
            })
        );
        // Olağan seviyesi 2 olan kalıp
        assert_eq!(satirlar[1]["pattern"], "Yavaş istek");
        assert_eq!(satirlar[1]["usual"].as_f64(), Some(2.0));
        assert_eq!(satirlar[1]["mad"].as_f64(), Some(0.0));
    }

    #[test]
    fn bos_logda_ani_artis_araligi_null() {
        let ayarlar = RaporAyarlari {
            ani_artis: Some(1),
            ..RaporAyarlari::default()
        };
        let ozet = Ozet::metinden("bos.log", "", &ayarlar).unwrap();
        let mut cikti = Vec::new();
        yaz(&mut cikti, &ozet).unwrap();
        let rapor: serde_json::Value = serde_json::from_slice(&cikti).unwrap();
        let ani_artislar = &rapor["spikes"];
        assert!(ani_artislar["start"].is_null());
        assert!(ani_artislar["end"].is_null());
        assert_eq!(ani_artislar["slices"], 0);
        assert_eq!(ani_artislar["rows"], serde_json::json!([]));
    }

    #[test]
    fn duzenli_hatalar_istenirse_yazilir() {
        let ayarlar = RaporAyarlari {
            duzenli: true,
            ..RaporAyarlari::default()
        };
        let raporu = |log: &str, ayarlar: &RaporAyarlari| -> serde_json::Value {
            let ozet = Ozet::metinden("a.log", log, ayarlar).unwrap();
            let mut cikti = Vec::new();
            yaz(&mut cikti, &ozet).unwrap();
            serde_json::from_slice(&cikti).unwrap()
        };
        let log = crate::duzenli::deneme_logu();
        assert!(
            raporu(&log, &RaporAyarlari::default())
                .get("periodic")
                .is_none()
        );

        // Kalıp satırının alanları ve düzeni
        let duzenli = &raporu(&log, &ayarlar)["periodic"];
        assert_eq!(
            *duzenli,
            serde_json::json!({
                "min_level": "WARNING",
                "longest_period_seconds": 86_400,
                "count": 2,
                "omitted": 0,
                "rows": [
                    {
                        "count": 10,
                        "level": "ERROR",
                        "first": "2026-10-19 03:02:03",
                        "last": "2026-10-23 03:02:06",
                        "pattern": "Gece raporu yazılamadı",
                        "sample": "Gece raporu yazılamadı",
                        "variables": [],
                        "exception": null,
                        "schedule": {
                            "kind": "calendar",
                            "period_seconds": 86_400,
                            "offset_seconds": 10_923,
                            "spread_seconds": 2,
                            "seen": 5,
                            "cycles": 5,
                            "records": 10,
                            "scheduled_records": 10
                        }
                    },
                    {
                        "count": 90,
                        "level": "WARNING",
                        "first": "2026-10-19 00:07:01",
                        "last": "2026-10-23 22:07:04",
                        "pattern": "Stok eşitlenemedi",
                        "sample": "Stok eşitlenemedi",
                        "variables": [],
                        "exception": null,
                        "schedule": {
                            "kind": "calendar",
                            "period_seconds": 3_600,
                            "offset_seconds": 421,
                            "spread_seconds": 4,
                            "seen": 90,
                            "cycles": 119,
                            "records": 90,
                            "scheduled_records": 90
                        }
                    }
                ]
            })
        );
        let bir = RaporAyarlari {
            ilk: Some(1),
            ..ayarlar.clone()
        };
        let bir = &raporu(&log, &bir)["periodic"];
        assert_eq!((&bir["count"], &bir["omitted"]), (&2.into(), &1.into()));
        assert_eq!(bir["rows"].as_array().unwrap().len(), 1);

        // Saate bağlı olmayan bir döngü: bitince 91 saniye bekler
        let dongu: String = (0..60)
            .map(|sira| {
                let an = 37 + 91 * sira;
                let (saat, dakika, saniye) = (10 + an / 3_600, an / 60 % 60, an % 60);
                format!("[2026-10-24 {saat}:{dakika:02}:{saniye:02}] local.ERROR: Kuyruğa bağlanılamadı\n")
            })
            .collect();
        let duzenli = &raporu(&dongu, &ayarlar)["periodic"];
        assert_eq!(duzenli["longest_period_seconds"], 1_800);
        assert_eq!(
            duzenli["rows"][0]["schedule"],
            serde_json::json!({
                "kind": "interval",
                "period_seconds": 91,
                "offset_seconds": null,
                "spread_seconds": null,
                "seen": 59,
                "cycles": 59,
                "records": 60,
                "scheduled_records": 60
            })
        );

        // Düzen aranamayacak kadar kısa log ve boş log
        for log in ["[2026-10-24 10:00:00] local.ERROR: Kuyruk doldu\n", ""] {
            assert_eq!(
                raporu(log, &ayarlar)["periodic"],
                serde_json::json!({
                    "min_level": "WARNING",
                    "longest_period_seconds": null,
                    "count": 0,
                    "omitted": 0,
                    "rows": []
                })
            );
        }
    }

    #[test]
    fn hepsi_bilgisiz_satirlar_ve_bos_alanlar() {
        let rapor = ornek_rapor(&RaporAyarlari {
            ilk: None,
            ..RaporAyarlari::default()
        });
        let satirlar = rapor["patterns"]["rows"].as_array().unwrap();
        assert_eq!(satirlar.len(), 24);
        assert_eq!(rapor["patterns"]["omitted"], 0);

        // Kuyruk hatası tamamen vendor içinde: istisna var, konumu yok
        let kuyruk = satirlar
            .iter()
            .find(|satir| satir["pattern"].as_str().unwrap().contains("FaturaGonder"))
            .unwrap();
        assert_eq!(
            kuyruk["exception"]["class"],
            r"Illuminate\Queue\MaxAttemptsExceededException"
        );
        assert!(kuyruk["exception"]["file"].is_null());
        assert!(kuyruk["exception"]["line"].is_null());

        // İstisnasız bir kayıt
        let giris = satirlar
            .iter()
            .find(|satir| satir["pattern"].as_str().unwrap().starts_with("Kullanıcı"))
            .unwrap();
        assert!(giris["exception"].is_null());
    }
}
