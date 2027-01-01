//! Log kalitesi (`--kalite`): logda ne yazmıyor, rapor bu yüzden neyi gösteremiyor?
//!
//! **Eksik bilgiler** tam sayımdır; her biri neyi etkilediğini söyler. Tek bir "kalite notu" verilmez:
//! oranları toplamak, hangisinin daha önemli olduğuna karar vermek demektir.
//!
//! **Kapsam.** Logda hiç görülmemiş hata türleri de vardır. Aynı uzunlukta bir sonraki logda onlardan gelecek
//! olayların beklenen sayısı, bu logda tek bir olayı olan türlerin beklenen sayısına eşittir (Good, 1953;
//! burada kayıtla değil olayla, çünkü bir olay art arda on iki kayıt yazabilir). Tür `i`nin olayları iki logda
//! da Poisson(λᵢ) sayıda gelsin. İlkinde hiç görülmeyip ikincisinde yazacağı olayların beklenen sayısı
//! `e^(−λᵢ)·λᵢ`'dir; ilkinde tam bir olayı olma olasılığı da budur. Kuralın ölçümü:
//! `scripts/arastirma/kapsam.mjs`.

use crate::datetime::format_duration;
use crate::depo::Depo;
use crate::karsilastirma::EN_AZ_TRAFIK;
use crate::kayit::Seviye;
use crate::lang::{self, Lang, percent, pick};
use crate::rapor::{KalipAnalizi, RaporAyarlari};

/// Bu seviye ve üstündeki kayıtlar hatadır.
const HATA: Seviye = Seviye::Error;
/// Bütün hata kayıtları logun bu kadarda birinden kısa bir sürede olan satır tek seferde görülmüştür. Daha
/// kısa bir süre uzun olayları görmez, daha uzunu ayrı olayları tek sayar.
const PAY: i64 = 8;
/// Bundan kısa bir logda kapsam hesaplanmaz, saniye: bir kesinti logun büyük kısmını tutabilir.
const EN_KISA: i64 = 3_600;
/// Logun uzunluğu ölçülürken en eski ve en yeni kayıtların bu kadarda biri sayılmaz: aylar öncesinden kalan
/// birkaç kayıt logu uzatmaz.
const KENAR: usize = 200;
/// Uzunluk, logun bu kadarda biri hassaslıkta ölçülür.
const DILIM: usize = 1 << 16;

/// Logda yazmayanlar ve logun gösteremediği.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kalite {
    /// ERROR ve üstündeki kayıtlar.
    pub hata: usize,
    /// İstisnası yazılmamış hatalar. Bir erişim logunun hataları da böyledir.
    pub istisnasiz: usize,
    /// İstisnasında uygulama kodundan bir satır olmayan hatalar.
    pub yersiz: usize,
    /// Kullanıcısı yazılmamış hatalar. Rapor kullanıcı saymıyorsa None: logda hiç yazmıyor ya da rapor
    /// güvenli.
    pub kullanicisiz: Option<usize>,
    /// WARNING'in altındaki kayıtlar. Hiç kayıt yoksa ya da seviye filtresi onları ayırdıysa None.
    pub trafik: Option<usize>,
    /// Öteki kayıtlarda yazarken saat dilimi yazılmamış kayıtlar.
    pub dilimsiz: usize,
    /// `SatirSayilari`ndan. Seviyesi tanınmayan satır `--desen` verildiyse kayıt sayılmaz, verilmediyse INFO
    /// sayılır.
    pub taninmayan_seviye: usize,
    desenli: bool,
    pub baska_bicim: usize,
    pub yetim: usize,
    pub kapsam: Kapsam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kapsam {
    /// Türü belli bir hata yok: bütün hatalar, varsa, `belirsiz`.
    HataYok { belirsiz: usize },
    /// Log `EN_KISA`dan kısa.
    Kisa,
    Hesaplandi {
        /// Logun uzunluğu, saniye.
        uzunluk: i64,
        /// Hata kaydı olan satırlar ve bunlardan tek seferde görülenler.
        tur: usize,
        tek: usize,
        /// Hangi türden oldukları bilinmeyen, sayılmayan hata kayıtları: birbirine benzemeyen mesajların
        /// satırlarındakiler ve bellek sınırından sonra istisnası saklanmayanlar.
        belirsiz: usize,
    },
}

/// Bölümün bir satırı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bulgu {
    /// "Kullanıcısı yazılmamış hata: 6 / 18 (%33)"
    pub baslik: String,
    /// Raporu nasıl etkilediği: "Satırların kullanıcı sayılarında yoklar."
    pub aciklama: String,
}

/// Bir sonraki logda beklenen `tek` olayın büyük olasılıkla aşılmayacak sınırı: iki standart sapma üstü.
///
/// Gelen olaylarla `tek`in farkının varyansı 2·(E[F₁] + E[F₂])'dir; `Fₖ`, `k` olayı olan türlerin sayısı.
/// Türlerin çoğu seyrekse E[F₂] ≤ E[F₁]'dir, varyans da en çok 4·E[F₁].
pub fn en_cok(tek: usize) -> usize {
    tek + (4.0 * (tek as f64 + 1.0).sqrt()) as usize
}

impl Kalite {
    pub fn hesapla(depo: &Depo, analiz: &KalipAnalizi, ayarlar: &RaporAyarlari) -> Kalite {
        let (mut hata, mut istisnasiz, mut yersiz, mut trafik, mut belirsiz) = (0, 0, 0, 0, 0);
        // Satırların ilk ve son hata kaydı; bir satırda daha önemsiz kayıtlar da olabilir
        let mut uclar: Vec<Option<(i64, i64)>> = vec![None; analiz.satirlar.len()];
        for (alt_grup, &sira) in depo.alt_gruplar().iter().zip(&analiz.alt_grup_satiri) {
            let (satir, adet) = (&analiz.satirlar[sira], alt_grup.adet());
            if alt_grup.seviye() < Seviye::Warning {
                trafik += adet;
            }
            if alt_grup.seviye() < HATA {
                continue;
            }
            hata += adet;
            if alt_grup.eksik() || satir.karisik {
                belirsiz += adet;
            } else {
                let [ilk, son] = [alt_grup.ilk(), alt_grup.son()].map(|an| an.epoch_seconds());
                let uc = uclar[sira].get_or_insert((ilk, son));
                *uc = (uc.0.min(ilk), uc.1.max(son));
            }
            match &satir.parmak_izi {
                // İstisnası vardıysa da bellek sınırından sonra saklanmadı
                _ if alt_grup.eksik() => {}
                Some(iz) if iz.yanit().is_none() => {
                    yersiz += if iz.konum().is_none() { adet } else { 0 }
                }
                _ => istisnasiz += adet,
            }
        }

        let suzulmus = ayarlar.filtre.seviye > Some(Seviye::Debug);
        let sureler: Vec<i64> = (uclar.iter().flatten())
            .map(|(ilk, son)| son - ilk)
            .collect();
        let kapsam = match uzunluk(depo, suzulmus) {
            _ if sureler.is_empty() => Kapsam::HataYok { belirsiz },
            ..EN_KISA => Kapsam::Kisa,
            uzunluk => Kapsam::Hesaplandi {
                uzunluk,
                tur: sureler.len(),
                tek: (sureler.iter())
                    .filter(|&&sure| sure <= uzunluk / PAY)
                    .count(),
                belirsiz,
            },
        };

        let kullanicilar = depo.kullanicilar();
        let kullanicisiz = (!ayarlar.guvenli && !kullanicilar.bos()).then(|| {
            // İkinci kümeleme turu bir alt grubu bölebilir ama kayıtlarının seviyesi aynı kalır: iki sınıfa
            // sayılınca hangisine düştükleri bellidir
            let siniflar: Vec<usize> = (depo.alt_gruplar().iter())
                .map(|alt_grup| usize::from(alt_grup.seviye() >= HATA))
                .collect();
            hata - kullanicilar.satirlara(&siniflar, 2)[1].map_or(0, |sayi| sayi.kayit)
        });

        let (sayilar, dilimsiz) = (depo.sayilar(), depo.dilim_sayilari().yazilmamis);
        Kalite {
            hata,
            istisnasiz,
            yersiz,
            kullanicisiz,
            trafik: (depo.kayit_sayisi() > 0 && !suzulmus).then_some(trafik),
            dilimsiz: match dilimsiz == depo.dilim_kapsami() {
                true => 0,
                false => dilimsiz,
            },
            taninmayan_seviye: sayilar.taninmayan_seviye,
            desenli: depo.satir_bicimi().desenli(),
            baska_bicim: sayilar.baska_bicim,
            yetim: sayilar.yetim,
            kapsam,
        }
    }

    /// Logda yazmayanlar, raporun dilinde.
    pub fn bulgular(&self) -> Vec<Bulgu> {
        let bulgu = |sayi: String, ad: &str, etkisi: &str| Bulgu {
            baslik: format!("{ad}: {sayi}"),
            aciklama: etkisi.to_owned(),
        };
        let sayi =
            |adet: usize, ad, etkisi| (adet > 0).then(|| bulgu(adet.to_string(), ad, etkisi));
        let hatadan = |adet: usize, ad, etkisi| {
            (adet > 0).then(|| {
                let pay = match 100 * adet / self.hata {
                    0 => pick("%1'den az", "less than 1%").to_owned(),
                    pay => percent(&pay.to_string()),
                };
                let arasi = pick("/", "of");
                bulgu(format!("{adet} {arasi} {} ({pay})", self.hata), ad, etkisi)
            })
        };
        let bulgular = [
            hatadan(
                self.istisnasiz,
                pick("İstisnası yazılmamış hata", "Errors without an exception"),
                pick(
                    "Kodun neresinde oldukları bilinmez; mesajı aynı olan farklı hatalar tek satırda toplanır.",
                    "Where in the code they happened is unknown; different errors with the same message share a row.",
                ),
            ),
            hatadan(
                self.yersiz,
                pick(
                    "İstisnasında uygulama kodundan satır olmayan hata",
                    "Errors whose exception has no line of the application's code",
                ),
                pick(
                    "Uygulamanın neresinden geldikleri bilinmez.",
                    "Where in the application they come from is unknown.",
                ),
            ),
            hatadan(
                self.kullanicisiz.unwrap_or(0),
                pick("Kullanıcısı yazılmamış hata", "Errors without a user"),
                pick(
                    "Satırların kullanıcı sayılarında yoklar.",
                    "The user counts of the rows leave them out.",
                ),
            ),
            sayi(
                self.dilimsiz,
                pick("Saat dilimi yazılmamış kayıt", "Records without a time zone"),
                pick(
                    "Başka bir dilimdeyseler zamanları kaymıştır.",
                    "If they are from another one, their times are off.",
                ),
            ),
            match self.desenli {
                true => sayi(
                    self.taninmayan_seviye,
                    pick("Seviyesi tanınmayan satır", "Lines whose level was not recognized"),
                    pick("Kayıt sayılmadılar.", "They were not counted as records."),
                ),
                false => sayi(
                    self.taninmayan_seviye,
                    pick("Seviyesi tanınmayan kayıt", "Records whose level was not recognized"),
                    pick(
                        "INFO sayıldılar; aralarında hata olabilir.",
                        "They were counted as INFO; some may be errors.",
                    ),
                ),
            },
            sayi(
                self.baska_bicim,
                pick(
                    "Başka bir programın kaydına benzeyen satır",
                    "Lines that look like records of another program",
                ),
                pick(
                    "Önlerindeki Laravel kaydının devamı sayıldılar.",
                    "They were counted as part of the Laravel record before them.",
                ),
            ),
            sayi(
                self.yetim,
                pick("Hiçbir kayda ait olmayan satır", "Lines that belong to no record"),
                pick("Raporda yoklar.", "They are missing from the report."),
            ),
            (self.trafik.filter(|&adet| adet < EN_AZ_TRAFIK)).map(|adet| {
                bulgu(
                    adet.to_string(),
                    pick("WARNING'in altındaki kayıt", "Records below WARNING"),
                    pick(
                        "Trafiği ölçmeye yetmez: --karsilastir ile bulunan artışlar yalnızca trafiğin artışı olabilir.",
                        "Too few to measure the traffic: the increases that --compare finds may only be more traffic.",
                    ),
                )
            }),
        ];
        bulgular.into_iter().flatten().collect()
    }

    /// Log hataların ne kadarını gösterdi? Raporun dilinde.
    pub fn kapsam_bulgusu(&self) -> Bulgu {
        let hesaplanamadi = |neden: &str| Bulgu {
            baslik: pick("Kapsam: hesaplanamadı", "Coverage: not calculated").to_owned(),
            aciklama: neden.to_owned(),
        };
        let (uzunluk, tur, tek, belirsiz) = match self.kapsam {
            Kapsam::HataYok { belirsiz: 0 } => {
                return hesaplanamadi(pick(
                    "ERROR ve üstünde kayıt yok.",
                    "There are no records at ERROR or above.",
                ));
            }
            Kapsam::HataYok { .. } => {
                return hesaplanamadi(pick(
                    "Hataların türü belli değil.",
                    "The kinds of the errors are not known.",
                ));
            }
            Kapsam::Kisa => {
                return hesaplanamadi(pick(
                    "Log bir saatten kısa.",
                    "The log is shorter than an hour.",
                ));
            }
            Kapsam::Hesaplandi {
                uzunluk,
                tur,
                tek,
                belirsiz,
            } => (format_duration(uzunluk as usize), tur, tek, belirsiz),
        };
        let en_cok = en_cok(tek);
        let (baslik, mut aciklama, sayilmayan) = match lang::current() {
            Lang::Tr => (
                format!("Kapsam: {tek} / {tur} hata türü yalnızca tek seferde görüldü"),
                match tek {
                    0 => format!(
                        "Koşullar değişmezse sonraki {uzunluk} içinde bu raporda olmayan hatalardan büyük olasılıkla en çok {en_cok} olay beklenir."
                    ),
                    _ => format!(
                        "Koşullar değişmezse sonraki {uzunluk} içinde bu raporda olmayan hatalardan yaklaşık {tek} olay beklenir (büyük olasılıkla en çok {en_cok})."
                    ),
                },
                format!(" Türü belli olmayan {belirsiz} hata kaydı sayılmadı."),
            ),
            Lang::En => (
                format!("Coverage: {tek} of {tur} kinds of errors were seen on one occasion only"),
                match tek {
                    0 => format!(
                        "If conditions stay the same, the next {uzunluk} very likely bring at most {en_cok} occurrences of errors not seen here."
                    ),
                    _ => format!(
                        "If conditions stay the same, expect about {tek} occurrences of errors not seen here in the next {uzunluk} (very likely at most {en_cok})."
                    ),
                },
                format!(" Error records of unknown kind, not counted: {belirsiz}."),
            ),
        };
        if belirsiz > 0 {
            aciklama += &sayilmayan;
        }
        Bulgu { baslik, aciklama }
    }

    /// Bölümün başlığı ve satırları; kapsam sondadır.
    pub fn bolum(&self) -> (String, Vec<Bulgu>) {
        let mut satirlar = self.bulgular();
        let baslik = match (satirlar.len(), lang::current()) {
            (0, Lang::Tr) => "Log kalitesi: eksik bilgi bulunmadı".to_owned(),
            (0, Lang::En) => "Log quality: nothing was found missing".to_owned(),
            (sayi, Lang::Tr) => format!("Log kalitesi: {sayi} eksik bilgi"),
            (sayi, Lang::En) => format!("Log quality: missing information: {sayi}"),
        };
        satirlar.push(self.kapsam_bulgusu());
        (baslik, satirlar)
    }
}

/// Logun uzunluğu, saniye: iki uçtaki kayıtların `KENAR`'da birer kısmı sayılmadan, ilk kayıttan sonuncuya.
/// Seviye filtresinin ayırdığı kayıtların zamanları saklanmaz; o zaman hiçbiri atılmaz.
fn uzunluk(depo: &Depo, suzulmus: bool) -> i64 {
    let Some(aralik) = depo.aralik() else {
        return 0;
    };
    let [ilk, son] = [aralik.ilk, aralik.son].map(|an| an.epoch_seconds());
    if suzulmus {
        return son - ilk;
    }
    let adim = (son - ilk) / DILIM as i64 + 1;
    let mut dilimler = vec![0; DILIM];
    for ozet in depo.kayit_ozetleri() {
        // Bir özetin aradaki kayıtlarının zamanı bilinmez: yarısı başında, yarısı sonunda sayılır
        let sonda = ozet.count / 2;
        dilimler[((ozet.min_time - ilk) / adim) as usize] += ozet.count - sonda;
        dilimler[((ozet.max_time - ilk) / adim) as usize] += sonda;
    }
    let kenar = depo.kayit_sayisi() / KENAR;
    let ucu = |gecilen: &mut usize, adet: usize| {
        *gecilen += adet;
        *gecilen > kenar
    };
    let (mut bastan, mut sondan) = (0, 0);
    let bas = dilimler.iter().position(|&adet| ucu(&mut bastan, adet));
    let bit = dilimler.iter().rposition(|&adet| ucu(&mut sondan, adet));
    bas.zip(bit)
        .map_or(0, |(bas, bit)| (bit - bas) as i64 * adim)
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::columns::{Detail, Sizes, Slices};
    use crate::datetime::DateTime;
    use crate::depo::DepoAyarlari;
    use crate::rapor::Ozet;
    use crate::satir_bicimi::SatirBicimi;

    fn kalitesi(log: &str) -> Kalite {
        ayarla(log, |_| {})
    }

    fn ayarla(log: &str, degistir: impl FnOnce(&mut RaporAyarlari)) -> Kalite {
        let mut ayarlar = RaporAyarlari {
            kalite: true,
            ..RaporAyarlari::default()
        };
        degistir(&mut ayarlar);
        let ozet = Ozet::metinden("a.log", log, &ayarlar).unwrap();
        ozet.kalite.unwrap()
    }

    /// Günün başından `saniye` sonraki bir kayıt: `ERROR: Ödeme reddedildi`.
    fn kayit(saniye: i64, gerisi: &str) -> String {
        let bas = DateTime::from_record("2026-10-24 00:00:00").epoch_seconds();
        let an = DateTime::from_epoch_seconds(bas + saniye);
        format!("[{an}] production.{gerisi}\n")
    }

    /// On dakikada bir INFO kaydı: ilki 00:00'da, sonuncusu ertesi gün 00:00'da.
    fn trafik() -> String {
        (0..=144)
            .map(|sira| kayit(600 * sira, "INFO: Sepet açıldı"))
            .collect()
    }

    #[test]
    fn hatalarda_yazmayanlar_sayilir() {
        let istisna = |kullanici: &str, yer: &str| {
            format!(
                "ERROR: kart {{{kullanici}\"exception\":\"[object] (App\\\\OdemeHatasi(code: 0): kart at {yer})\n[stacktrace]\n#0 {{main}}\n\"}}"
            )
        };
        let (uygulama, vendor) = (
            "/var/www/app/Odeme.php:37",
            "/var/www/vendor/a/b/Kart.php:12",
        );
        let log = [
            kayit(1, "INFO: Sepet açıldı {\"userId\":1}"),
            kayit(2, &istisna("\"userId\":7,", uygulama)),
            kayit(3, &istisna("", uygulama)),
            kayit(4, &istisna("", vendor)),
            kayit(5, "ERROR: Ödeme reddedildi {\"userId\":7}"),
            kayit(6, "CRITICAL: Stok servisi kapalı"),
            kayit(7, "WARNING: Yavaş sorgu"),
        ]
        .concat();
        let kalite = kalitesi(&log);
        assert_eq!((kalite.hata, kalite.istisnasiz, kalite.yersiz), (5, 2, 1));
        assert_eq!(kalite.kullanicisiz, Some(3));
        assert_eq!(kalite.trafik, Some(1));

        // Kullanıcı hiç yazmıyorsa ya da rapor güvenliyse rapor da kullanıcı saymaz
        let kullanicisiz = log.replace("userId", "uid");
        assert_eq!(kalitesi(&kullanicisiz).kullanicisiz, None);
        assert_eq!(ayarla(&log, |a| a.guvenli = true).kullanicisiz, None);

        // Erişim logunda hatanın istisnası yoktur
        let erisim: String = (0..3)
            .map(|sn| {
                format!(
                    "10.0.0.1 - - [24/Oct/2026:10:00:0{sn} +0300] \"GET /siparis HTTP/1.1\" 500 12 \"-\" \"-\"\n"
                )
            })
            .collect();
        let kalite = kalitesi(&erisim);
        assert_eq!((kalite.hata, kalite.istisnasiz, kalite.yersiz), (3, 3, 0));
    }

    #[test]
    fn satirlarda_ve_zamanlarda_yazmayanlar_sayilir() {
        let log = format!(
            "eski bir kaydın sonu\n{}[2026-10-24T05:00:00+03:00] production.INFO: Dilimli\n{}",
            kayit(1, "INFO: Dilimsiz"),
            kayit(2, "INFO: Dilimsiz"),
        );
        let kalite = kalitesi(&log);
        assert_eq!((kalite.yetim, kalite.dilimsiz), (1, 2));
        // Hiçbirinde yazmıyorsa bir fark da yoktur
        assert_eq!(kalitesi(&trafik()).dilimsiz, 0);

        // Seviyesi tanınmayan: desensiz INFO sayılan bir kayıt, desenle kayıt sayılmayan bir satır
        let json = r#"{"message":"a","level":"uyari","time":"2026-10-24T10:00:00Z"}"#;
        let kalite = kalitesi(json);
        assert_eq!((kalite.taninmayan_seviye, kalite.trafik), (1, Some(1)));
        assert!(kalite.bulgular()[0].aciklama.starts_with("INFO sayıldılar"));
        let desenle = ayarla(
            "2026-10-24 10:00:00 [info] a\n2026-10-24 10:00:01 [uyari] b\n",
            |ayarlar| {
                let desen = "%datetime% [%level_name%] %message%";
                ayarlar.satir_bicimi = SatirBicimi::new(Some(desen), None).unwrap();
            },
        );
        assert_eq!((desenle.taninmayan_seviye, desenle.trafik), (1, Some(1)));
        assert!(
            desenle.bulgular()[0]
                .aciklama
                .starts_with("Kayıt sayılmadılar")
        );
    }

    #[test]
    fn az_trafik_soylenir() {
        let kayitlar = |adet: i64| -> String {
            (0..adet)
                .map(|sira| kayit(sira, "INFO: Sepet açıldı"))
                .collect()
        };
        let [az, yeter] = [59, 60].map(|adet| kalitesi(&kayitlar(adet)).bulgular());
        assert_eq!(az.len(), 1);
        assert_eq!(az[0].baslik, "WARNING'in altındaki kayıt: 59");
        assert_eq!(yeter, []);
        // Seviye filtresinin ayırdığı kayıtlar logda vardır; kayıt yoksa ölçülecek trafik de yoktur
        let log = kayitlar(60) + &kayit(99, "ERROR: Ödeme reddedildi");
        let suzulmus = ayarla(&log, |a| a.filtre.seviye = Some(Seviye::Error));
        assert_eq!((suzulmus.hata, suzulmus.trafik), (1, None));
        let hepsi = ayarla(&log, |a| a.filtre.seviye = Some(Seviye::Debug));
        assert_eq!(hepsi.trafik, Some(60));
        assert_eq!(kalitesi("").bulgular(), []);
    }

    #[test]
    fn tek_seferde_gorulen_turler() {
        let saat = 3_600;
        let mut log = trafik();
        for (ad, anlar) in [
            // Logun sekizde biri üç saattir
            ("Ödeme reddedildi", &[saat][..]),
            (
                "Kargo servisi kapalı",
                &[2 * saat, 2 * saat + 300, 5 * saat],
            ),
            ("Fatura yazılamadı", &[2 * saat, 5 * saat + 1]),
            ("Yedek alınamadı", &[saat, 20 * saat]),
        ] {
            log.extend(anlar.iter().map(|&an| kayit(an, &format!("ERROR: {ad}"))));
        }
        // Satırın INFO kayıtları hatanın görüldüğü zamanlardan değildir
        log += &kayit(saat, "INFO: Kuyruk durdu");
        log += &kayit(22 * saat, "CRITICAL: Kuyruk durdu");
        let kapsam = Kapsam::Hesaplandi {
            uzunluk: 24 * saat,
            tur: 5,
            tek: 3,
            belirsiz: 0,
        };
        assert_eq!(kalitesi(&log).kapsam, kapsam);
        // Filtre INFO kayıtlarını ayırınca da logun süresi aynıdır
        let suzulmus = ayarla(&log, |a| a.filtre.seviye = Some(Seviye::Error));
        assert_eq!(suzulmus.kapsam, kapsam);
    }

    #[test]
    fn eski_birkac_kayit_logu_uzatmaz() {
        let bir_gun = (trafik().repeat(3), kayit(100, "ERROR: Ödeme reddedildi"));
        let log = |eskiler: usize| {
            let eski = "[2025-10-24 10:00:00] production.INFO: Kurulum\n".repeat(eskiler);
            let Kapsam::Hesaplandi { uzunluk, tek, .. } =
                kalitesi(&[eski, bir_gun.0.clone(), bir_gun.1.clone()].concat()).kapsam
            else {
                panic!("hesaplanmalı");
            };
            (uzunluk, tek)
        };
        // 436 kaydın iki uçtan ikişeri atılır; dilimler bir yılda sekiz dakikadır
        let (uzunluk, tek) = log(2);
        assert!((85_200..=86_400).contains(&uzunluk), "{uzunluk}");
        assert_eq!(tek, 1);
        assert!(log(3).0 > 300 * 86_400);
    }

    #[test]
    fn kapsam_hesaplanamayinca_nedeni_yazilir() {
        let log =
            |son: i64| kayit(0, "INFO: Sepet açıldı") + &kayit(son, "ERROR: Ödeme reddedildi");
        let kisa = kalitesi(&log(EN_KISA - 1));
        assert_eq!(kisa.kapsam, Kapsam::Kisa);
        let bulgu = kisa.kapsam_bulgusu();
        assert_eq!(bulgu.baslik, "Kapsam: hesaplanamadı");
        assert_eq!(bulgu.aciklama, "Log bir saatten kısa.");
        assert!(matches!(
            kalitesi(&log(EN_KISA)).kapsam,
            Kapsam::Hesaplandi { .. }
        ));
        for log in ["", &trafik()] {
            let hatasiz = kalitesi(log);
            assert_eq!(hatasiz.kapsam, Kapsam::HataYok { belirsiz: 0 });
            let aciklama = hatasiz.kapsam_bulgusu().aciklama;
            assert_eq!(aciklama, "ERROR ve üstünde kayıt yok.");
        }
    }

    /// Bellek sınırından sonra istisnası saklanmayan hatalarda istisna yoktu denmez; türleri de belli
    /// değildir.
    #[test]
    fn saklanmayan_hatalar_ayri_sayilir() {
        let kelime = |mut sayi: usize| -> String {
            let mut kelime = String::new();
            for _ in 0..4 {
                kelime.push(char::from(b'a' + (sayi % 26) as u8));
                sayi /= 26;
            }
            kelime
        };
        let log: String = (0..3_000)
            .map(|sira| {
                let mesaj = format!("{} ", kelime(sira * 7_919)).repeat(1 + sira % 40);
                let yer = format!("/var/www/app/{}.php:{}", kelime(sira), 1 + sira);
                let istisna = format!("[object] (RuntimeException(code: 0): a at {yer})\\n");
                let gerisi = format!("ERROR: {mesaj}{{\"exception\":\"{istisna}\"}}");
                kayit(20 * sira as i64, &gerisi)
            })
            .collect();
        let genis = kalitesi(&log);
        assert_eq!((genis.hata, genis.istisnasiz, genis.yersiz), (3_000, 0, 0));
        let dar = ayarla(&log, |ayarlar| ayarlar.bellek_siniri = Some(300_000));
        assert_eq!((dar.hata, dar.istisnasiz, dar.yersiz), (3_000, 0, 0));
        let Kapsam::Hesaplandi { tur, belirsiz, .. } = dar.kapsam else {
            panic!("{:?}", dar.kapsam);
        };
        assert!(tur > 100 && belirsiz > 1_000, "{tur} {belirsiz}");
        let son = format!(" Türü belli olmayan {belirsiz} hata kaydı sayılmadı.");
        assert!(dar.kapsam_bulgusu().aciklama.ends_with(&son));
    }

    /// Uzunluk, sıralanmış zamanlardan bulunanla bir dilimden çok ayrılmaz; özetlenmiş kayıtlarla da yakındır.
    #[test]
    fn uzunluk_siralanmis_zamanlardaki_gibidir() {
        let mut durum: u64 = 99;
        for yayilma in [1, 40, 4_000, 90_000, 9_000_000] {
            let mut zamanlar: Vec<i64> = (0..2_500)
                .map(|_| {
                    durum = durum
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1);
                    (durum >> 33) as i64 % yayilma
                })
                .collect();
            let log: String = zamanlar.iter().map(|&an| kayit(an, "INFO: a")).collect();
            zamanlar.sort_unstable();
            let adim = (zamanlar[2_499] - zamanlar[0]) / DILIM as i64 + 1;
            let beklenen = zamanlar[2_499 - 12] - zamanlar[12];
            let olculen = |sutunlar: Detail| {
                let ayarlar = DepoAyarlari {
                    sutunlar,
                    ..DepoAyarlari::default()
                };
                uzunluk(&Depo::doldur(ayarlar, log.as_bytes()).unwrap(), false)
            };
            let tam = olculen(Detail::EveryRecord);
            assert!(
                (tam - beklenen).abs() <= adim,
                "{yayilma}: {tam} {beklenen}"
            );
            let ozetli = olculen(Detail::Summaries(
                Slices {
                    every: None,
                    at: None,
                },
                Sizes {
                    chunk: 100,
                    exact: 2,
                    summaries: 1 << 20,
                },
            ));
            assert!(
                (ozetli - beklenen).abs() * 50 <= yayilma,
                "{yayilma}: {ozetli} {beklenen}"
            );
        }
    }

    #[test]
    fn ust_sinir() {
        for (tek, beklenen) in [(0, 4), (1, 6), (12, 26), (120, 164)] {
            assert_eq!(en_cok(tek), beklenen);
        }
    }

    #[test]
    fn cumleler_iki_dilde() {
        let mut kalite = Kalite {
            hata: 1_240,
            istisnasiz: 1_100,
            yersiz: 12,
            kullanicisiz: Some(1_240),
            trafik: Some(59),
            dilimsiz: 40,
            taninmayan_seviye: 5,
            desenli: false,
            baska_bicim: 7,
            yetim: 3,
            kapsam: Kapsam::Hesaplandi {
                uzunluk: 85_920,
                tur: 41,
                tek: 12,
                belirsiz: 30,
            },
        };
        let metni = |kalite: &Kalite| {
            let (baslik, satirlar) = kalite.bolum();
            satirlar.iter().fold(baslik, |metin, satir| {
                format!("{metin}\n{}\n  {}", satir.baslik, satir.aciklama)
            })
        };
        assert_eq!(
            metni(&kalite),
            "\
Log kalitesi: 8 eksik bilgi
İstisnası yazılmamış hata: 1100 / 1240 (%88)
  Kodun neresinde oldukları bilinmez; mesajı aynı olan farklı hatalar tek satırda toplanır.
İstisnasında uygulama kodundan satır olmayan hata: 12 / 1240 (%1'den az)
  Uygulamanın neresinden geldikleri bilinmez.
Kullanıcısı yazılmamış hata: 1240 / 1240 (%100)
  Satırların kullanıcı sayılarında yoklar.
Saat dilimi yazılmamış kayıt: 40
  Başka bir dilimdeyseler zamanları kaymıştır.
Seviyesi tanınmayan kayıt: 5
  INFO sayıldılar; aralarında hata olabilir.
Başka bir programın kaydına benzeyen satır: 7
  Önlerindeki Laravel kaydının devamı sayıldılar.
Hiçbir kayda ait olmayan satır: 3
  Raporda yoklar.
WARNING'in altındaki kayıt: 59
  Trafiği ölçmeye yetmez: --karsilastir ile bulunan artışlar yalnızca trafiğin artışı olabilir.
Kapsam: 12 / 41 hata türü yalnızca tek seferde görüldü
  Koşullar değişmezse sonraki 23 sa 52 dk içinde bu raporda olmayan hatalardan yaklaşık 12 olay beklenir (büyük olasılıkla en çok 26). Türü belli olmayan 30 hata kaydı sayılmadı."
        );
        let _dil = lang::scoped(Lang::En);
        assert_eq!(
            metni(&kalite),
            "\
Log quality: missing information: 8
Errors without an exception: 1100 of 1240 (88%)
  Where in the code they happened is unknown; different errors with the same message share a row.
Errors whose exception has no line of the application's code: 12 of 1240 (less than 1%)
  Where in the application they come from is unknown.
Errors without a user: 1240 of 1240 (100%)
  The user counts of the rows leave them out.
Records without a time zone: 40
  If they are from another one, their times are off.
Records whose level was not recognized: 5
  They were counted as INFO; some may be errors.
Lines that look like records of another program: 7
  They were counted as part of the Laravel record before them.
Lines that belong to no record: 3
  They are missing from the report.
Records below WARNING: 59
  Too few to measure the traffic: the increases that --compare finds may only be more traffic.
Coverage: 12 of 41 kinds of errors were seen on one occasion only
  If conditions stay the same, expect about 12 occurrences of errors not seen here in the next 23 h 52 min (very likely at most 26). Error records of unknown kind, not counted: 30."
        );
        kalite = Kalite {
            hata: 0,
            istisnasiz: 0,
            yersiz: 0,
            kullanicisiz: None,
            trafik: None,
            dilimsiz: 0,
            taninmayan_seviye: 0,
            baska_bicim: 0,
            yetim: 0,
            kapsam: Kapsam::HataYok { belirsiz: 0 },
            ..kalite
        };
        assert_eq!(
            metni(&kalite),
            "Log quality: nothing was found missing\nCoverage: not calculated\n  There are no records at ERROR or above."
        );
        kalite.kapsam = Kapsam::Hesaplandi {
            uzunluk: 7_200,
            tur: 3,
            tek: 0,
            belirsiz: 0,
        };
        let yaklasiksiz = "If conditions stay the same, the next 2 h 0 min very likely bring at most 4 occurrences of errors not seen here.";
        assert_eq!(kalite.kapsam_bulgusu().aciklama, yaklasiksiz);
        let _dil = lang::scoped(Lang::Tr);
        let yaklasiksiz = "Koşullar değişmezse sonraki 2 sa 0 dk içinde bu raporda olmayan hatalardan büyük olasılıkla en çok 4 olay beklenir.";
        assert_eq!(kalite.kapsam_bulgusu().aciklama, yaklasiksiz);
    }
}
