//! syslog satırları: sunucunun kendi logları (`/var/log/syslog`, `messages`, `auth.log`,
//! `mail.log`).
//!
//! ```text
//! Dec 29 10:00:01 web1 sshd[812]: Failed password for root          geleneksel (RFC 3164)
//! 2026-12-29T10:00:01.123456+03:00 web1 sshd[812]: Failed password  rsyslog'un yeni varsayılanı
//! <34>1 2026-12-29T10:00:01Z web1 su 812 ID47 - Failed password     RFC 5424
//! ```
//!
//! Mesaj programın adı ve metnidir: `sshd: Failed password for root`. Makinenin adı ve sürecin
//! numarası her satırda aynı ya da rastgeledir, okunmaz.
//!
//! **Yıl.** Geleneksel biçimde zamanın yılı yazmaz. Logun en geç ne zaman yazıldığı bilinir:
//! dosyanın son değiştiği an (`SatirBicimi::tarihli`). Kaydın yılı, onu bu andan en fazla bir gün
//! sonraya koyan en büyük yıldır (`yili_bul`); bir gün, logun yerel saatle, dosyanın tarihinin
//! UTC ile olmasının payıdır.
//!
//! *Doğruluk:* t kaydın gerçek zamanı, R dosyanın tarihi olsun. R + 1 gün − 1 yıl < t ≤ R + 1 gün
//! ise bulunan yıl t'ninkidir: aynı ay, gün ve saatin bir yıl sonrası sınırı aşar, kendisi aşmaz.
//! Her kaydın yılı yalnızca kendi satırına ve R'ye bağlıdır; önceki satırlara bakılmaz, logun
//! ortasından okumak da aynı yılı verir. Bir yıldan eski kayıtlar bir sonraki yıla kayar: satırda
//! bunu gösteren bir şey yoktur.
//!
//! **Seviye.** RFC 5424'te ve `<34>` gibi bir önekle gönderilenlerde yazar. Dosyalarda çoğu zaman
//! yazmaz: mesaj bir seviye adıyla başlıyorsa (`error: ...`, `<warn> ...`) o, yoksa INFO.
//! "failed" gibi kelimelerden seviye çıkarılmaz.

use std::borrow::Cow;

use crate::datetime::{self, DateTime};
use crate::genel_log::{GenelKayit, istek_kaydi};
use crate::istek_logu;
use crate::kayit::Seviye;

/// Satır bir syslog kaydıysa kayıt. `tarih`: log en geç ne zaman yazıldı; bilinmiyorsa yılı
/// yazmayan satırlar okunmaz.
pub fn ayristir(satir: &str, tarih: Option<DateTime>) -> Option<GenelKayit<'_>> {
    let (oncelik, satir) = match satir.strip_prefix('<') {
        Some(geri) => {
            let (sayi, kalan) = geri.split_once('>')?;
            (Some(oncelik_seviyesi(sayi)?), kalan)
        }
        None => (None, satir),
    };
    if oncelik.is_some()
        && let Some(kalan) = satir.strip_prefix("1 ")
    {
        return yeni_bicim(kalan, oncelik?);
    }
    let (zaman, kalan) = match satir.as_bytes().first()? {
        b'0'..=b'9' => {
            let (zaman, kalan) = satir.split_once(' ')?;
            // Saat dilimi rsyslog'da her zaman yazar; `T` ve dilim başka logları dışarıda bırakır
            let dilimli = zaman.ends_with('Z') || zaman.get(19..)?.contains(['+', '-']);
            if !dilimli || !zaman.contains('T') || !datetime::is_record_time(zaman) {
                return None;
            }
            (Cow::Borrowed(zaman), kalan)
        }
        _ => {
            let zaman = yili_bul(satir.get(..15)?, tarih?)?;
            (
                Cow::Owned(zamani_yaz(zaman.year(), satir)),
                satir.get(15..)?.strip_prefix(' ')?,
            )
        }
    };
    let (makine, metin) = kalan.split_once(' ')?;
    let programli = program(metin);
    // `2026-12-29T10:00:01Z INFO modul: ...` syslog değil, bir uygulamanın kendi biçimidir
    if makine.is_empty()
        || makine.len() > 255
        || (matches!(zaman, Cow::Borrowed(_))
            && (seviye_adi(makine).is_some() || programli.is_none()))
    {
        return None;
    }
    let (ad, metin) = programli.unwrap_or(("", metin));
    kayit(zaman, oncelik, ad, metin)
}

fn kayit<'a>(
    zaman: Cow<'a, str>,
    oncelik: Option<Seviye>,
    program: &'a str,
    metin: &'a str,
) -> Option<GenelKayit<'a>> {
    let metin = metin.trim();
    if program == "haproxy"
        && let Some((istek, durum)) = istek_logu::haproxy(metin)
    {
        return Some(istek_kaydi(zaman, istek, durum));
    }
    let mesaj = match (program, metin) {
        ("", "") => return None,
        ("", metin) => Cow::Borrowed(metin),
        (program, "") => Cow::Borrowed(program),
        // `format!` her satırda ölçülebilir bir süredir
        (program, metin) => Cow::Owned([program, ": ", metin].concat()),
    };
    Some(GenelKayit {
        seviye: oncelik
            .or_else(|| seviye_adi(program))
            .or_else(|| bastaki_seviye(metin))
            .unwrap_or(Seviye::Info),
        mesaj,
        ..GenelKayit::yeni(zaman)
    })
}

/// RFC 5424, sürümden sonrası: `ZAMAN MAKİNE UYGULAMA SÜREÇ KİMLİK [veri...] mesaj`
fn yeni_bicim(satir: &str, seviye: Seviye) -> Option<GenelKayit<'_>> {
    let mut alanlar = satir.splitn(6, ' ');
    let zaman = alanlar.next()?;
    if !datetime::is_record_time(zaman) {
        return None;
    }
    let (_makine, uygulama) = (alanlar.next()?, alanlar.next()?);
    let (_surec, kimlik) = (alanlar.next()?, alanlar.next()?);
    let mesaj = veriyi_atla(alanlar.next()?)?;
    let mesaj = mesaj.trim_start();
    let mesaj = mesaj.strip_prefix('\u{feff}').unwrap_or(mesaj);
    let yazili = |alan: &'_ str| alan != "-";
    let program = Some(uygulama).filter(|ad| yazili(ad)).unwrap_or("");
    let mesaj = match mesaj.trim() {
        "" if yazili(kimlik) => kimlik,
        mesaj => mesaj,
    };
    kayit(Cow::Borrowed(zaman), Some(seviye), program, mesaj)
}

/// Yapısal veriden (`-` ya da `[ad anahtar="değer"]...`) sonrası. Değerin içindeki `"` ve `]`
/// kaçışlıdır.
fn veriyi_atla(metin: &str) -> Option<&str> {
    if let Some(kalan) = metin.strip_prefix('-') {
        return Some(kalan);
    }
    let (mut iceride, mut tirnakta, mut kacis) = (false, false, false);
    for (yer, bayt) in metin.bytes().enumerate() {
        match bayt {
            _ if kacis => kacis = false,
            b'\\' if tirnakta => kacis = true,
            b'"' if iceride => tirnakta = !tirnakta,
            _ if tirnakta => {}
            b'[' if !iceride => iceride = true,
            b']' if iceride => iceride = false,
            _ if iceride => {}
            _ => return (yer > 0).then(|| &metin[yer..]),
        }
    }
    (!iceride && !metin.is_empty()).then_some("")
}

/// `<34>`: tesis × 8 + önem. Önem 0 (EMERGENCY) ile 7 (DEBUG) arasındadır.
fn oncelik_seviyesi(sayi: &str) -> Option<Seviye> {
    if sayi.is_empty() || sayi.len() > 3 || !sayi.bytes().all(|bayt| bayt.is_ascii_digit()) {
        return None;
    }
    let sayi: u16 = sayi.parse().ok().filter(|&sayi| sayi <= 191)?;
    onem_seviyesi(sayi % 8)
}

/// syslog'un önem dereceleri; systemd ve GELF de böyle yazar.
pub fn onem_seviyesi(onem: u16) -> Option<Seviye> {
    Some(match onem {
        0 => Seviye::Emergency,
        1 => Seviye::Alert,
        2 => Seviye::Critical,
        3 => Seviye::Error,
        4 => Seviye::Warning,
        5 => Seviye::Notice,
        6 => Seviye::Info,
        7 => Seviye::Debug,
        _ => return None,
    })
}

/// `sshd[812]: Failed` → (`sshd`, ` Failed`)
fn program(metin: &str) -> Option<(&str, &str)> {
    let (ad, kalan) = metin
        .split_once(": ")
        .or_else(|| Some((metin.strip_suffix(':')?, "")))?;
    let ad = match ad.split_once('[') {
        Some((ad, surec)) if surec.ends_with(']') => ad,
        Some(_) => return None,
        None => ad,
    };
    (!ad.is_empty() && ad.len() <= 64 && !ad.contains(char::is_whitespace)).then_some((ad, kalan))
}

/// Mesajın başındaki seviye: `error: ...`, `[ERROR] ...`, `<warn> ...`
pub fn bastaki_seviye(metin: &str) -> Option<Seviye> {
    let ilk = metin.split(' ').next()?;
    let ciplak = ilk.strip_suffix(':').unwrap_or(ilk);
    let sarili = [('[', ']'), ('<', '>'), ('(', ')')]
        .into_iter()
        .find_map(|(ac, kapa)| ciplak.strip_prefix(ac)?.strip_suffix(kapa));
    match sarili {
        Some(ad) => seviye_adi(ad),
        None if ciplak.len() < ilk.len() => seviye_adi(ciplak),
        None => None,
    }
}

/// Yalnızca tam adlar: `seviye_oku`nun kabul ettiği sayılar ve üç harflik başlar (`not`, `all`)
/// bir cümlenin başında seviye değildir.
fn seviye_adi(ad: &str) -> Option<Seviye> {
    const ADLAR: [(&str, Seviye); 14] = [
        ("debug", Seviye::Debug),
        ("info", Seviye::Info),
        ("notice", Seviye::Notice),
        ("warn", Seviye::Warning),
        ("warning", Seviye::Warning),
        ("err", Seviye::Error),
        ("error", Seviye::Error),
        ("crit", Seviye::Critical),
        ("critical", Seviye::Critical),
        ("fatal", Seviye::Critical),
        ("alert", Seviye::Alert),
        ("emerg", Seviye::Emergency),
        ("emergency", Seviye::Emergency),
        ("panic", Seviye::Critical),
    ];
    ADLAR
        .iter()
        .find(|(bilinen, _)| ad.eq_ignore_ascii_case(bilinen))
        .map(|&(_, seviye)| seviye)
}

/// `Dec 29 10:00:01` ya da `Dec  9 10:00:01`: yılıyla birlikte, modülün başındaki gibi. 29 Şubat
/// her yıl yoktur; artık yıllar en çok sekiz yılda bir gelir.
fn yili_bul(metin: &str, tarih: DateTime) -> Option<DateTime> {
    let baytlar = metin.as_bytes();
    if baytlar.len() != 15
        || [3, 6].iter().any(|&yer| baytlar[yer] != b' ')
        || [9, 12].iter().any(|&yer| baytlar[yer] != b':')
    {
        return None;
    }
    let ay = ay_no(&baytlar[..3])?;
    let rakam = |yer: usize| {
        baytlar[yer]
            .is_ascii_digit()
            .then(|| u16::from(baytlar[yer] - b'0'))
    };
    let iki = |yer: usize| Some(rakam(yer)? * 10 + rakam(yer + 1)?);
    let gun = match baytlar[4] {
        b' ' => rakam(5)?,
        _ => iki(4)?,
    };
    let (saat, dakika, saniye) = (iki(7)?, iki(10)?, iki(13)?);
    en_yeni_yil(ay, gun, [saat, dakika, saniye], tarih)
}

/// Yılı yazmayan bir an: `tarih`ten en fazla bir gün sonraya koyan en büyük yılla.
pub fn en_yeni_yil(
    ay: u16,
    gun: u16,
    [saat, dakika, saniye]: [u16; 3],
    tarih: DateTime,
) -> Option<DateTime> {
    let sinir = DateTime::from_epoch_seconds(tarih.epoch_seconds() + 86_400);
    (0..=8)
        .filter_map(|geri| sinir.year().checked_sub(geri))
        .filter_map(|yil| DateTime::from_parts(yil, ay, gun, saat, dakika, saniye))
        .find(|&zaman| zaman <= sinir)
}

/// `yili_bul`un okuduğu satır başının iç biçimi: `2026-12-29 10:00:01`. Rakamlar satırdan
/// kopyalanır; `DateTime`ı biçimlemek her satırda ölçülebilir bir süredir.
fn zamani_yaz(yil: u16, satir: &str) -> String {
    let baytlar = satir.as_bytes();
    let ay = ay_no(&baytlar[..3]).unwrap_or(1);
    let rakam = |sayi: u16| char::from(b'0' + (sayi % 10) as u8);
    let mut zaman = String::with_capacity(19);
    for sayi in [yil / 1000, yil / 100, yil / 10, yil] {
        zaman.push(rakam(sayi));
    }
    zaman.push('-');
    zaman.push(rakam(ay / 10));
    zaman.push(rakam(ay));
    zaman.push('-');
    zaman.push(if baytlar[4] == b' ' {
        '0'
    } else {
        char::from(baytlar[4])
    });
    zaman.push_str(&satir[5..15]);
    zaman
}

/// `Jan` → 1
pub fn ay_no(ad: &[u8]) -> Option<u16> {
    const AYLAR: [&[u8]; 12] = [
        b"Jan", b"Feb", b"Mar", b"Apr", b"May", b"Jun", b"Jul", b"Aug", b"Sep", b"Oct", b"Nov",
        b"Dec",
    ];
    let yer = AYLAR.iter().position(|ay| *ay == ad)?;
    u16::try_from(yer + 1).ok()
}

#[cfg(test)]
mod testler {
    use super::*;

    fn an(metin: &str) -> DateTime {
        DateTime::from_record(metin)
    }

    fn oku(satir: &str) -> Option<(String, Seviye, String)> {
        ayristir(satir, Some(an("2026-12-29 12:00:00"))).map(|kayit| {
            assert!(datetime::is_record_time(&kayit.zaman), "{}", kayit.zaman);
            (
                kayit.zaman.into_owned(),
                kayit.seviye,
                kayit.mesaj.into_owned(),
            )
        })
    }

    #[test]
    fn geleneksel_satirlar() {
        for (satir, zaman, seviye, mesaj) in [
            (
                "Dec 29 10:00:01 web1 sshd[812]: Failed password for root",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "sshd: Failed password for root",
            ),
            (
                "Dec  9 10:00:01 web1 kernel: [  12.5] a",
                "2026-12-09 10:00:01",
                Seviye::Info,
                "kernel: [  12.5] a",
            ),
            (
                "Dec 29 10:00:01 web1 sshd[812]: error: kex failed",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "sshd: error: kex failed",
            ),
            (
                "Dec 29 10:00:01 web1 NetworkManager[7]: <warn>  a",
                "2026-12-29 10:00:01",
                Seviye::Warning,
                "NetworkManager: <warn>  a",
            ),
            (
                "Dec 29 10:00:01 web1 last message repeated 3 times",
                "2026-12-29 10:00:01",
                Seviye::Info,
                "last message repeated 3 times",
            ),
            (
                "<11>Dec 29 10:00:01 web1 app: a",
                "2026-12-29 10:00:01",
                Seviye::Error,
                "app: a",
            ),
        ] {
            assert_eq!(
                oku(satir),
                Some((zaman.to_owned(), seviye, mesaj.to_owned())),
                "{satir}"
            );
        }
        // Seviye tahmin edilmez
        for satir in ["not: a", "error found", "[400] a", "inform: a"] {
            let satir = format!("Dec 29 10:00:01 web1 app: {satir}");
            assert_eq!(oku(&satir).unwrap().1, Seviye::Info, "{satir}");
        }
        for satir in [
            "Dec 29 10:00:01",
            "Dec 29 10:00:01 web1",
            "Dec 32 10:00:01 web1 a: b",
            "Dec 29 25:00:01 web1 a: b",
            "Dek 29 10:00:01 web1 a: b",
            "Dec 29 10:00:01web1 a: b",
            "<192>Dec 29 10:00:01 web1 a: b",
            "<>Dec 29 10:00:01 web1 a: b",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
        assert_eq!(ayristir("Dec 29 10:00:01 web1 a: b", None), None);
    }

    #[test]
    fn yil_dosyanin_tarihinden_bulunur() {
        for (tarih, metin, beklenen) in [
            (
                "2026-12-29 12:00:00",
                "Dec 29 10:00:01",
                "2026-12-29 10:00:01",
            ),
            // Yılbaşını aşan bir log
            (
                "2027-01-03 12:00:00",
                "Dec 31 23:59:59",
                "2026-12-31 23:59:59",
            ),
            (
                "2027-01-03 12:00:00",
                "Jan  1 00:00:00",
                "2027-01-01 00:00:00",
            ),
            // Yerel saat UTC'nin ilerisindedir: orada yılbaşı olmuştur
            (
                "2026-12-31 22:00:00",
                "Jan  1 01:00:00",
                "2027-01-01 01:00:00",
            ),
            // Neredeyse bir yıllık
            (
                "2026-12-29 12:00:00",
                "Dec 30 12:00:01",
                "2025-12-30 12:00:01",
            ),
            (
                "2026-12-29 12:00:00",
                "Feb 29 10:00:00",
                "2024-02-29 10:00:00",
            ),
            (
                "2028-03-01 12:00:00",
                "Feb 29 10:00:00",
                "2028-02-29 10:00:00",
            ),
        ] {
            let bulunan = yili_bul(metin, an(tarih)).map(|zaman| zaman.to_string());
            assert_eq!(bulunan.as_deref(), Some(beklenen), "{tarih}: {metin}");
            let satir = format!("{metin} m a: b");
            let yazilan = ayristir(&satir, Some(an(tarih))).unwrap();
            assert_eq!(yazilan.zaman, beklenen, "{tarih}: {metin}");
        }
        assert_eq!(yili_bul("Feb 30 10:00:00", an("2026-12-29 12:00:00")), None);
    }

    /// Modülün başındaki önerme: son bir yılın her anının yılı doğru bulunur.
    #[test]
    fn son_bir_yilin_her_ani_dogru_yilda() {
        const AYLAR: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        for tarih in [
            "2026-12-31 23:59:59",
            "2027-01-01 00:00:00",
            "2028-02-29 12:00:00",
            "2028-03-01 00:00:00",
            "2029-02-28 12:00:00",
        ] {
            let tarih = an(tarih);
            // 7 saat 13 dakikada bir; 365 gün, sınırdan bir saniye beride
            for geri in (0..365 * 86_400_i64).step_by(25_980) {
                let zaman = DateTime::from_epoch_seconds(tarih.epoch_seconds() + 86_400 - geri);
                let metin = zaman.to_string();
                let ay: usize = metin[5..7].parse().unwrap();
                let gun: u16 = metin[8..10].parse().unwrap();
                let satir = format!("{} {gun:>2} {}", AYLAR[ay - 1], &metin[11..]);
                assert_eq!(yili_bul(&satir, tarih), Some(zaman), "{satir}");
            }
        }
    }

    #[test]
    fn yili_yazan_satirlar() {
        for (satir, seviye, mesaj) in [
            (
                "2026-12-29T10:00:01.123456+03:00 web1 sshd[812]: Failed password",
                Seviye::Info,
                "sshd: Failed password",
            ),
            (
                "<34>1 2026-12-29T10:00:01.003Z web1 su 812 ID47 - \u{feff}Failed password",
                Seviye::Critical,
                "su: Failed password",
            ),
            (
                r#"<165>1 2026-12-29T10:00:01Z - app - - [a@1 b="c\"] d"][e] mesaj [x]"#,
                Seviye::Notice,
                "app: mesaj [x]",
            ),
            (
                "<14>1 2026-12-29T10:00:01Z web1 app 1 GIRIS -",
                Seviye::Info,
                "app: GIRIS",
            ),
        ] {
            let kayit = oku(satir).expect(satir);
            assert_eq!((kayit.1, kayit.2.as_str()), (seviye, mesaj), "{satir}");
        }
        for satir in [
            // Uygulamaların kendi biçimleri
            "2026-12-29T10:00:01Z INFO modul: a",
            "2026-12-29T10:00:01Z web1 iki kelime",
            "2026-12-29 10:00:01+03:00 web1 app: a",
            "2026-12-29T10:00:01 web1 app: a",
            "<34>1 - web1 su 812 ID47 - a",
            "<34>1 2026-12-29T10:00:01Z web1 su 812",
            "<34>1 2026-12-29T10:00:01Z web1 su 812 ID47 [a b",
        ] {
            assert_eq!(oku(satir), None, "{satir}");
        }
    }

    #[test]
    fn hicbir_onek_cokertmez() {
        for satir in [
            "Dec 29 10:00:01 şweb sshd[812]: ş",
            "2026-12-29T10:00:01.1+03:00 web1 ş[8]: <ş> a",
            r#"<34>1 2026-12-29T10:00:01Z ş su 812 ID47 [ş a="\ş"] ş"#,
        ] {
            for (yer, _) in satir.char_indices() {
                oku(&satir[..yer]);
                oku(&satir[yer..]);
                oku(&format!("{}ş{}", &satir[..yer], &satir[yer..]));
            }
        }
    }
}
