//! syslog satırları: sunucunun kendi logları (`/var/log/syslog`, `messages`, `auth.log`,
//! `mail.log`).
//!
//! ```text
//! Dec 29 10:00:01 web1 sshd[812]: Failed password for root          geleneksel (RFC 3164)
//! 2026-12-29T10:00:01.123456+03:00 web1 sshd[812]: Failed password  rsyslog'un yeni varsayılanı
//! <34>1 2026-12-29T10:00:01Z web1 su 812 ID47 - Failed password     RFC 5424
//! Dec 29 10:00:01.123456 web1 sshd[812]: Failed password            journalctl -o short-precise
//! Tue 2026-12-29 10:00:01 +03 web1 sshd[812]: Failed password       journalctl -o short-full
//! 2026-12-29T10:00:01.123456+00:00 app[web.1]: Failed password      Heroku: makinenin adı yoktur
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
//! **Seviye.** Mesaj bir seviye adıyla başlıyorsa (`error: ...`, `<warn> ...`, `ERROR ...`) odur. RFC
//! 5424'te ve `<34>` gibi bir önekle gönderilenlerde öncelikten gelir; dosyalarda öncelik yazmaz,
//! INFO sayılır. "failed" gibi kelimelerden seviye çıkarılmaz.
//!
//! **Servislerin kendi kayıtları.** systemd'nin başlattığı bir servis ekrana ne yazıyorsa günlüğe o
//! girer, INFO önceliğiyle: `mariadbd[812]: 2026-12-29 10:00:01 0 [ERROR] disk dolu`. Metnin tamamı,
//! kendi dosyasında bir kayıt olacak ve seviyesi yazan bir satırsa (`genel_log::servis_satiri`) seviyesi
//! ve mesajı ondan okunur, zamanı syslog'unkidir: `mariadbd: disk dolu`, ERROR. Kendi seviyesi
//! önceliğinden kesindir: Docker ekrana yazılanların hepsini aynı öncelikle gönderir. Çekirdek
//! ayrıdır: takılan bir işi hata önceliğiyle, ama `INFO: task ...` diye yazar.
//!
//! **Laravel ve PHP.** Laravel'in `syslog` sürücüsü kendi satırını syslog'a verir: `laravel[3]:
//! [2026-12-29 10:00:01] production.ERROR: ...`; Monolog'un ve Symfony'nin varsayılanında zaman
//! yoktur. PHP hatalarını `php-fpm[12]: PHP Fatal error:  ...` diye yazar. Böyle bir metin kendi
//! dosyasındaki gibi okunur: seviyesi, bağlamı ve istisnasıyla, programın adı olmadan. PHP yığın
//! izinin her satırını ayrı gönderir, rsyslog satır sonunu `#012` diye yazar; ikisi de kaydın
//! devamıdır (`Ek`). Ayrı gelen bir satır ancak yığın izinin satırıysa kayıt sayılmaz
//! (`yigin_satiri_mi`): karar önceki satırlara bağlı değildir, logun ortasından okumak da aynı
//! kayıtları verir.
//!
//! nginx (`FastCGI sent in stderr: "PHP message: ..."`) ve PHP-FPM (`child 12 said into stderr:
//! "..."`) aynı kayıtları kendi satırlarına sarar; onlar da böyle okunur (`fastcgi`, `fpm`).
//!
//! **JSON.** Mesajın tamamı seviyesi yazan bir JSON nesnesiyse o okunur, Laravel'inki istisnasıyla.
//! Laravel'in syslog'un kestiği JSON'u, kendi dosyasındaki bozuk bir satır gibi, JSON'un başıdır.

use std::borrow::Cow;
use std::iter;

use crate::artisan;
use crate::datetime::{self, DateTime};
use crate::genel_log::{self, GenelKayit, istek_kaydi};
use crate::istek_logu;
use crate::kayit::{self, Seviye};
use crate::metin_logu;
use crate::satir_bicimi::laravel_mesaji;

/// Laravel'in ya da PHP'nin bir kaydının mesajından sonrası.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ek<'a> {
    /// Programın adı ve sürecin numarası, satırdaki haliyle: `laravel[3]: `. Ardından gelen
    /// satırlardan yalnızca etiketi aynı olanlar bu kaydındır (`devami`).
    pub etiket: &'a str,
    /// Bağlam ve aynı metindeki devam satırları (`satirlari`).
    pub kalan: Cow<'a, str>,
}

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
        _ => match gunun_ardi(satir) {
            Some(kalan) => {
                let (zaman, kalan) = metin_logu::zaman_oku(kalan)?;
                (zaman, kalan.strip_prefix(' ')?)
            }
            None => {
                let zaman = yili_bul(satir.get(..15)?, tarih?)?;
                (
                    Cow::Owned(zamani_yaz(zaman.year(), satir)),
                    kesirsiz(satir.get(15..)?)?,
                )
            }
        },
    };
    let (makine, metin) = kalan.split_once(' ')?;
    // Heroku makinenin adı yerine kaynağı ve süreci yazar: `app[web.1]: `, `heroku[router]: `
    if makine.ends_with("]:")
        && let Some((ad, _)) = program(makine)
    {
        let etiket = &kalan[..=makine.len()];
        // Veritabanı da bir süreçtir: `app[postgres.812]: `
        let veritabani = etiket.starts_with("app[postgres");
        let ad = if veritabani { "postgres" } else { ad };
        let oncelik = oncelik.or_else(|| yonlendirici(metin));
        return kayit(zaman, oncelik, ad, etiket, metin);
    }
    let programli = program(metin);
    // `2026-12-29T10:00:01Z INFO modul: ...` syslog değil, bir uygulamanın kendi biçimidir
    if makine.is_empty()
        || makine.len() > 255
        || (matches!(zaman, Cow::Borrowed(_))
            && (seviye_adi(makine).is_some() || programli.is_none()))
    {
        return None;
    }
    let (ad, kalan) = programli.unwrap_or(("", metin));
    let etiket = &metin[..metin.len() - kalan.len()];
    kayit(zaman, oncelik, ad, etiket, kalan)
}

/// `Tue 2026-12-29 10:00:01 +03 ...`: günün adından sonrası.
fn gunun_ardi(satir: &str) -> Option<&str> {
    const GUNLER: [&str; 7] = ["Mon ", "Tue ", "Wed ", "Thu ", "Fri ", "Sat ", "Sun "];
    let kalan = satir.get(4..)?;
    (kalan.as_bytes().get(4) == Some(&b'-') && GUNLER.contains(&&satir[..4])).then_some(kalan)
}

/// Saniyenin varsa kesrinden ve ardındaki boşluktan sonrası.
fn kesirsiz(kalan: &str) -> Option<&str> {
    let kalan = match kalan.strip_prefix('.') {
        Some(kesir) => kesir.trim_start_matches(|harf: char| harf.is_ascii_digit()),
        None => kalan,
    };
    kalan.strip_prefix(' ')
}

/// Heroku'nun yönlendiricisi seviyesini `at=error code=H12 ...` diye yazar.
fn yonlendirici(metin: &str) -> Option<Seviye> {
    seviye_adi(metin.strip_prefix("at=")?.split(' ').next()?)
}

fn kayit<'a>(
    zaman: Cow<'a, str>,
    oncelik: Option<Seviye>,
    program: &'a str,
    satirin_etiketi: &'a str,
    metin: &'a str,
) -> Option<GenelKayit<'a>> {
    let metin = metin.trim();
    if program == "haproxy"
        && let Some((istek, durum)) = istek_logu::haproxy(metin)
    {
        return Some(istek_kaydi(zaman, istek, durum));
    }
    if metin.starts_with('{')
        && let Some(kayit) = json_kaydi(metin, &zaman)
    {
        return Some(kayit);
    }
    let zamansiz = metin_logu::php_zamansiz(metin);
    if yigin_satiri_mi(zamansiz)
        || istisna_sonu_mu(metin)
        || metin_logu::fpm_devami(metin)
        || postgresql_devami(program, metin)
    {
        return None;
    }
    // systemd'nin çalıştırdığı bir `queue:work`
    if let Some(kayit) = artisan::iki_uclu(metin) {
        return Some(GenelKayit { zaman, ..kayit });
    }
    if let Some((seviye, mesaj, kalan)) = php_metni(zamansiz) {
        // Kaydın kendi seviyesi syslog'un önceliğinden kesindir
        return Some(GenelKayit {
            seviye,
            mesaj,
            devamli: true,
            syslog: Some(Ek {
                etiket: satirin_etiketi,
                kalan: Cow::Borrowed(kalan),
            }),
            ..GenelKayit::yeni(zaman)
        });
    }
    if let Some(kayit) = servis_kaydi(program, metin) {
        let Some(ek) = kayit.syslog else {
            return Some(GenelKayit {
                zaman,
                mesaj: programli(program, kayit.mesaj),
                devamli: false,
                syslog: None,
                ..kayit
            });
        };
        // nginx ya da PHP-FPM, PHP'nin bir kaydını kendi satırlarına sarmış
        let etiket = match ek.etiket {
            "" => satirin_etiketi,
            etiket => etiket,
        };
        return Some(GenelKayit {
            zaman,
            syslog: Some(Ek { etiket, ..ek }),
            ..kayit
        });
    }
    if program.is_empty() && metin.is_empty() {
        return None;
    }
    Some(GenelKayit {
        seviye: (oncelik.filter(|_| program == "kernel"))
            .or_else(|| bastaki_seviye(metin))
            .or(oncelik)
            .or_else(|| seviye_adi(program))
            .unwrap_or(Seviye::Info),
        mesaj: programli(program, Cow::Borrowed(metin)),
        ..GenelKayit::yeni(zaman)
    })
}

/// Programın adı ve metni; biri boş olabilir.
fn programli<'a>(program: &'a str, metin: Cow<'a, str>) -> Cow<'a, str> {
    match (program, &*metin) {
        ("", _) => metin,
        (program, "") => Cow::Borrowed(program),
        // `format!` her satırda ölçülebilir bir süredir
        (program, metin) => Cow::Owned([program, ": ", metin].concat()),
    }
}

/// Bir servisin kendi biçimiyle yazdığı kayıt. Zamanı kendisininkidir.
fn servis_kaydi<'a>(program: &str, metin: &'a str) -> Option<GenelKayit<'a>> {
    match postgresql_parcasi(program, metin) {
        Some((_, kalan)) => {
            let (_, seviye, mesaj) = metin_logu::postgresql_seviyesi(kalan)?;
            Some(GenelKayit {
                seviye,
                mesaj: Cow::Borrowed(mesaj),
                ..GenelKayit::yeni(Cow::Borrowed(""))
            })
        }
        None => genel_log::servis_satiri(metin).or_else(|| {
            // rsyslog sekmeyi böyle yazar; zap'ın kayıtları sekmeyle ayrılır
            let sekmeli = metin.as_bytes().first()?.is_ascii_digit() && metin.contains("#011");
            let kayit = sekmeli.then(|| metin.replace("#011", "\t"))?;
            genel_log::servis_satiri(&kayit).map(GenelKayit::sahiplen)
        }),
    }
}

/// systemd'nin günlüğündeki bir kayıt (`journalctl -o json`): syslog'daki bir satır gibi okunur.
pub fn gunluk_kaydi<'a>(
    zaman: Cow<'a, str>,
    oncelik: Option<Seviye>,
    program: &str,
    metin: &str,
) -> Option<GenelKayit<'a>> {
    let kayit = kayit(Cow::Borrowed(""), oncelik, program, "", metin)?;
    let syslog = kayit.syslog.as_ref().map(|ek| Ek {
        etiket: "",
        kalan: Cow::Owned(ek.kalan.to_string()),
    });
    Some(GenelKayit {
        zaman,
        syslog,
        ..kayit.sahiplen()
    })
}

/// PostgreSQL bir kaydı syslog'a parça parça gönderir, her birinin başına kaydın ve parçanın sırasını
/// yazar: `[3-1] ERROR:  ...`, `[3-2] STATEMENT:  ...`. Heroku'da önünde veritabanının adı da olabilir:
/// `[DATABASE] [3-1]  ...`. Parçanın sırası ve metni.
fn postgresql_parcasi<'a>(program: &str, metin: &'a str) -> Option<(&'a str, &'a str)> {
    fn sirali(metin: &str) -> Option<(&str, &str)> {
        let sayi = |metin: &str| !metin.is_empty() && metin.bytes().all(|b| b.is_ascii_digit());
        let (sira, kalan) = metin.strip_prefix('[')?.split_once("] ")?;
        let (kayit, parca) = sira.split_once('-')?;
        (sayi(kayit) && sayi(parca)).then_some((parca, kalan))
    }
    if !program.starts_with("postgres") {
        return None;
    }
    sirali(metin).or_else(|| sirali(metin.split_once("] ")?.1))
}

/// PostgreSQL'in bir kaydının sonraki parçalarından biri mi?
fn postgresql_devami(program: &str, metin: &str) -> bool {
    postgresql_parcasi(program, metin).is_some_and(|(parca, _)| parca != "1")
}

/// Mesajın tamamı bir JSON kaydıysa: Laravel'in `JsonFormatter`ı ya da seviyesini yazan başka bir
/// program. Kendi dosyasındaki gibi, programın adı olmadan okunur.
fn json_kaydi<'a>(metin: &'a str, zaman: &Cow<'a, str>) -> Option<GenelKayit<'a>> {
    // Biçimlendiricinin eklediği satır sonu
    let metin = metin.strip_suffix(SATIR_SONU).unwrap_or(metin);
    let monolog = kayit::monolog_jsonu(metin).or_else(|| {
        let (seviye, bas) = kayit::yarim_monolog_jsonu(metin)?;
        Some((seviye, Cow::Borrowed(bas), None, None, ""))
    });
    match monolog {
        Some((seviye, mesaj, json_istisna, json_kullanici, gizli_metin)) => Some(GenelKayit {
            seviye,
            mesaj,
            json_istisna,
            json_kullanici,
            gizli_metin: Cow::Borrowed(gizli_metin),
            ..GenelKayit::yeni(zaman.clone())
        }),
        None => genel_log::syslogdaki_json(metin, zaman),
    }
}

/// nginx'in `FastCGI sent in stderr: "`den sonra yazdığı metin: PHP'nin bir isteğin sonunda
/// biriken mesajları, `PHP message: ...; PHP message: ..." while reading ...`. En ağır olanı okunur,
/// eşitlerde ilki. Devam satırları olduğu gibi gelir.
pub fn fastcgi(metin: &str) -> Option<(Seviye, Cow<'_, str>, Ek<'_>)> {
    let metin = metin.rsplit_once("\" while ").map_or(metin, |(ic, _)| ic);
    metin
        .split("PHP message: ")
        .filter_map(|parca| php_metni(parca.trim_end().trim_end_matches(';')))
        .reduce(|agir, parca| if parca.0 > agir.0 { parca } else { agir })
        .map(|(seviye, mesaj, kalan)| {
            let kalan = Cow::Borrowed(kalan);
            (seviye, mesaj, Ek { etiket: "", kalan })
        })
}

/// PHP-FPM'in `catch_workers_output` ile kendi loguna yazdığı bir satır, zamanından ve
/// seviyesinden sonrası: `[pool www] child 12 said into stderr: "..."`.
pub enum FpmSatiri<'a> {
    Kayit(Seviye, Cow<'a, str>, Ek<'a>),
    /// Bir yığın izinin satırı.
    Devam,
}

pub fn fpm(metin: &str) -> Option<FpmSatiri<'_>> {
    let bas = metin.strip_prefix("[pool ")?.find(FPM_SONU)?;
    let (etiket, ic) = metin.split_at("[pool ".len() + bas + FPM_SONU.len());
    let ic = ic.strip_suffix('"').unwrap_or(ic).trim();
    if yigin_satiri_mi(ic) || istisna_sonu_mu(ic) {
        return Some(FpmSatiri::Devam);
    }
    let ic = ic.strip_prefix("NOTICE: ").unwrap_or(ic);
    let (seviye, mesaj, kalan) = php_metni(ic.strip_prefix("PHP message: ").unwrap_or(ic))?;
    let kalan = Cow::Borrowed(kalan);
    Some(FpmSatiri::Kayit(seviye, mesaj, Ek { etiket, kalan }))
}

const FPM_SONU: &str = " said into stderr: \"";

/// Laravel'in ya da PHP'nin bir kaydıysa seviyesi, mesajı ve ondan sonrası.
fn php_metni(metin: &str) -> Option<(Seviye, Cow<'_, str>, &str)> {
    laravel_kaydi(metin).or_else(|| php_kaydi(metin))
}

/// Monolog'un satırı, `[2026-12-29 10:00:01] production.ERROR: ...` ya da `app.ERROR: ...`:
/// seviyesi, mesajı ve ondan sonrası. Bağlam ilk satırın sonundadır.
fn laravel_kaydi(metin: &str) -> Option<(Seviye, Cow<'_, str>, &str)> {
    let zamansiz = metin
        .strip_prefix('[')
        .and_then(|geri| geri.split_once("] "))
        .filter(|(zaman, _)| datetime::is_record_time(zaman))
        .map_or(metin, |(_, kalan)| kalan);
    let (kanal, govde) = zamansiz.split_once(':')?;
    let (kanal, seviye) = kanal.rsplit_once('.')?;
    let seviye = Seviye::ayristir(seviye)?;
    if kanal.is_empty() || kanal.len() > 64 || kanal.contains(char::is_whitespace) {
        return None;
    }
    let ilk = satirlari(govde).next()?;
    let (mesaj, baglam) = laravel_mesaji(ilk);
    // Bağlam, varsa, ilk satırın sonuna kadar sürer
    let bas = ilk.trim_end().len() - baglam.len();
    Some((seviye, Cow::Borrowed(mesaj), &govde[bas..]))
}

/// `PHP Fatal error:  Uncaught Exception: ... in /app/Odeme.php:12`
fn php_kaydi(metin: &str) -> Option<(Seviye, Cow<'_, str>, &str)> {
    if !metin.starts_with("PHP ") {
        return None;
    }
    let ilk = satirlari(metin).next()?;
    let (seviye, mesaj) = metin_logu::php_mesaji(ilk)?;
    Some((seviye, mesaj, &metin[ilk.len()..]))
}

/// rsyslog satır sonunu böyle yazar.
const SATIR_SONU: &str = "#012";

/// syslog'a tek seferde verilmiş bir metnin satırları: rsyslog hepsini bir satıra yazar, systemd'nin
/// JSON'unda satır sonları durur.
pub fn satirlari(metin: &str) -> impl Iterator<Item = &str> {
    metin.split('\n').flat_map(rsyslog_satirlari)
}

/// Ardında rakam gelen (`#0123`) bir numaradır.
fn rsyslog_satirlari(metin: &str) -> impl Iterator<Item = &str> {
    let mut kalan = Some(metin);
    iter::from_fn(move || {
        let metin = kalan?;
        let sonrasi = |yer: usize| &metin[yer + SATIR_SONU.len()..];
        let son = metin
            .match_indices(SATIR_SONU)
            .map(|(yer, _)| yer)
            .find(|&yer| !sonrasi(yer).starts_with(|harf: char| harf.is_ascii_digit()));
        kalan = son.map(sonrasi);
        Some(&metin[..son.unwrap_or(metin.len())])
    })
}

/// Laravel'in ya da PHP'nin yazdığı bir yığın izinin satırı mı? Başlığı önceki satırlardadır.
fn yigin_satiri_mi(metin: &str) -> bool {
    const TAMAMI: [&str; 4] = ["[stacktrace]", "\"}", "Stack trace:", "PHP Stack trace:"];
    match metin.as_bytes().first() {
        // `#0 /app/Odeme.php(12): ...`, `#1 [internal function]: ...`, `#2 {main}`
        Some(b'#') => {
            let cagri = metin[1..].trim_start_matches(|harf: char| harf.is_ascii_digit());
            cagri.len() < metin.len() - 1
                && [" /", " {main}", " [internal function]"]
                    .iter()
                    .any(|bas| cagri.starts_with(bas))
        }
        Some(b'[' | b'"' | b'S' | b'P' | b't') => {
            // Sonuncusu: nginx'in sardığı bir Laravel kaydının sonu
            TAMAMI.contains(&metin)
                || [
                    "[previous exception] ",
                    "PHP   ",
                    "thrown in /",
                    "\"} \" while ",
                ]
                .iter()
                .any(|bas| metin.starts_with(bas))
        }
        _ => false,
    }
}

/// İki satırlık bir istisna mesajının Laravel'in yazdığı sonu mu: `... at /app/Odeme.php:12)`?
/// Parantezi önceki satırda açılmıştır.
fn istisna_sonu_mu(metin: &str) -> bool {
    let Some(metin_ici) = metin.strip_suffix(')') else {
        return false;
    };
    // Sondan okunur: parantezle biten her mesajda `.php:` aranmaz
    let numarasiz = metin_ici.trim_end_matches(|harf: char| harf.is_ascii_digit());
    let say = |parantez: u8| metin.bytes().filter(|bayt| *bayt == parantez).count();
    numarasiz.len() < metin_ici.len()
        && numarasiz
            .strip_suffix(".php:")
            .is_some_and(|mesaj| mesaj.contains(" at /"))
        && say(b')') > say(b'(')
}

/// Etiketi `etiket` olan bir kaydın ardından gelen satırın, varsa syslog başlığı atılmış hali;
/// satır başka bir sürecinse None. Satır sonunu olduğu gibi yazan syslog-ng'de başlık yoktur.
pub fn devami<'a>(satir: &'a str, etiket: &str) -> Option<&'a str> {
    if !baslikli(satir) {
        return Some(satir);
    }
    let (_, kalan) = satir.split_once(etiket).filter(|_| !etiket.is_empty())?;
    if etiket.ends_with(": ") {
        return Some(kalan);
    }
    if etiket.ends_with(FPM_SONU) {
        return Some(kalan.strip_suffix('"').unwrap_or(kalan));
    }
    // RFC 5424: `KİMLİK [veri...] metin`
    let (_, kalan) = kalan.split_once(' ')?;
    Some(isaretsiz(veriyi_atla(kalan)?))
}

/// Satır syslog'un önceliğiyle ya da zamanıyla mı başlıyor?
fn baslikli(satir: &str) -> bool {
    match satir.as_bytes() {
        [b'<', b'0'..=b'9', ..] => true,
        // PHP-FPM: `[29-Dec-2026 10:00:01] `
        [b'[', b'0'..=b'9', b'0'..=b'9', b'-', ..] => true,
        // systemd'nin JSON'u: `{"_PID":"812","MESSAGE":...`
        [b'{', b'"', b'_' | b'A'..=b'Z', ..] => true,
        [b'0'..=b'9', ..] => satir
            .split_once(' ')
            .is_some_and(|(zaman, _)| datetime::is_record_time(zaman)),
        _ if gunun_ardi(satir).is_some() => true,
        bas => {
            bas.len() > 15
                && ay_no(&bas[..3]).is_some()
                && [3, 6].iter().all(|&yer| bas[yer] == b' ')
                && matches!(bas[15], b' ' | b'.')
                && [9, 12].iter().all(|&yer| bas[yer] == b':')
        }
    }
}

/// RFC 5424'te metnin önündeki boşluk ve UTF-8 işareti atılmış hali.
fn isaretsiz(metin: &str) -> &str {
    let metin = metin.strip_prefix(' ').unwrap_or(metin);
    metin.strip_prefix('\u{feff}').unwrap_or(metin)
}

/// RFC 5424, sürümden sonrası: `ZAMAN MAKİNE UYGULAMA SÜREÇ KİMLİK [veri...] mesaj`
fn yeni_bicim(satir: &str, seviye: Seviye) -> Option<GenelKayit<'_>> {
    let mut alanlar = satir.splitn(6, ' ');
    let zaman = alanlar.next()?;
    if !datetime::is_record_time(zaman) {
        return None;
    }
    let (makine, uygulama) = (alanlar.next()?, alanlar.next()?);
    let (surec, kimlik) = (alanlar.next()?, alanlar.next()?);
    let mesaj = veriyi_atla(alanlar.next()?)?;
    let mesaj = isaretsiz(mesaj);
    let yazili = |alan: &'_ str| alan != "-";
    let program = Some(uygulama).filter(|ad| yazili(ad)).unwrap_or("");
    let mesaj = match mesaj.trim() {
        "" if yazili(kimlik) => kimlik,
        mesaj => mesaj,
    };
    let bas = zaman.len() + 1 + makine.len() + 1;
    let etiket = &satir[bas..bas + uygulama.len() + 1 + surec.len() + 1];
    kayit(Cow::Borrowed(zaman), Some(seviye), program, etiket, mesaj)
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
    // Ayraç ilk baytlardadır: bu döngü orada `split_once(": ")`ten çabuktur
    let ayrac = metin.as_bytes().windows(2).position(|ikili| ikili == b": ");
    let (ad, kalan) = match ayrac {
        Some(yer) => (&metin[..yer], &metin[yer + 2..]),
        None => (metin.strip_suffix(':')?, ""),
    };
    let ad = match ad.split_once('[') {
        Some((ad, surec)) if surec.ends_with(']') => ad,
        Some(_) => return None,
        None => ad,
    };
    (!ad.is_empty() && ad.len() <= 64 && !ad.contains(char::is_whitespace)).then_some((ad, kalan))
}

/// Mesajın başındaki seviye: `error: ...`, `[ERROR] ...`, `<warn> ...`. Büyük harfle yazılmış bir ad
/// ayraç istemez: `ERROR magaza: ...`; Python'un varsayılanı `ERROR:magaza.odeme:...` yazar.
pub fn bastaki_seviye(metin: &str) -> Option<Seviye> {
    let baytlar = metin.as_bytes();
    let buyuk = (baytlar.iter().take_while(|bayt| bayt.is_ascii_uppercase())).count();
    if let None | Some(b' ' | b'\t' | b':') = baytlar.get(buyuk)
        && let Some(seviye) = seviye_adi(&metin[..buyuk])
    {
        return Some(seviye);
    }
    let bosluk = baytlar.iter().position(|&bayt| bayt == b' ');
    let ilk = &metin[..bosluk.unwrap_or(metin.len())];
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
    // Her satırda programın adına da bakılır: yalnızca aynı uzunluktakilerle karşılaştırılır
    let adlar: &[(&str, Seviye)] = match ad.len() {
        3 => &[("err", Seviye::Error)],
        4 => &[
            ("info", Seviye::Info),
            ("warn", Seviye::Warning),
            // .NET'in terminale yazdığı
            ("fail", Seviye::Error),
            ("crit", Seviye::Critical),
        ],
        5 => &[
            ("error", Seviye::Error),
            ("debug", Seviye::Debug),
            ("fatal", Seviye::Critical),
            ("panic", Seviye::Critical),
            ("alert", Seviye::Alert),
            ("emerg", Seviye::Emergency),
        ],
        // İkincisi Java'nın
        6 => &[("notice", Seviye::Notice), ("severe", Seviye::Error)],
        7 => &[("warning", Seviye::Warning)],
        8 => &[("critical", Seviye::Critical)],
        9 => &[("emergency", Seviye::Emergency)],
        _ => return None,
    };
    adlar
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
    let sinir = tarih.next_day();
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
            (
                "Dec 29 10:00:01 web1 warning: a",
                "2026-12-29 10:00:01",
                Seviye::Warning,
                "warning: a",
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
    fn laravelin_ve_phpnin_kayitlari_kendi_dosyalarindaki_gibi_okunur() {
        for (metin, seviye, mesaj, kalan) in [
            (
                r#"[2026-12-29 10:00:01] production.ERROR: Odeme alinamadi {"id":3} "#,
                Seviye::Error,
                "Odeme alinamadi",
                r#"{"id":3}"#,
            ),
            (
                r#"app.CRITICAL: Uncaught X: {"a" {"exception":"[object] (X(code: 0): a at /a.php:3)#012[stacktrace]#012#0 {main}#012"} []"#,
                Seviye::Critical,
                r#"Uncaught X: {"a""#,
                r##"{"exception":"[object] (X(code: 0): a at /a.php:3)#012[stacktrace]#012#0 {main}#012"} []"##,
            ),
            ("local.INFO: ", Seviye::Info, "", ""),
            (
                "local.WARNING: a#012b {\"id\":3}",
                Seviye::Warning,
                "a",
                "#012b {\"id\":3}",
            ),
            (
                "PHP Warning:  Undefined variable $a in /a.php on line 3",
                Seviye::Warning,
                "Warning: Undefined variable $a in /a.php on line 3",
                "",
            ),
            (
                "PHP Fatal error:  Uncaught X: a in /a.php:3#012Stack trace:#012#0 {main}",
                Seviye::Critical,
                "Fatal error: Uncaught X: a in /a.php:3",
                "#012Stack trace:#012#0 {main}",
            ),
        ] {
            for (bas, etiket) in [
                ("Dec 29 10:00:01 web1 laravel[3]: ", "laravel[3]: "),
                ("<14>Dec 29 10:00:01 web1 laravel: ", "laravel: "),
                (
                    "2026-12-29T10:00:01+03:00 web1 laravel[3]: ",
                    "laravel[3]: ",
                ),
                (
                    "<14>1 2026-12-29T10:00:01Z web1 laravel 3 - - ",
                    "laravel 3 ",
                ),
            ] {
                let satir = [bas, metin].concat();
                let kayit = ayristir(&satir, Some(an("2026-12-29 12:00:00"))).expect(&satir);
                assert_eq!((kayit.seviye, &*kayit.mesaj), (seviye, mesaj), "{satir}");
                let kalan = Cow::Borrowed(kalan);
                assert_eq!(kayit.syslog, Some(Ek { etiket, kalan }), "{satir}");
                assert!(kayit.devamli);
            }
        }
        // Programın kendi metni
        for metin in [
            "a.ERROR",
            "bir a.ERROR: b",
            "a.TRACE: b",
            ".ERROR: b",
            "[dun] a.ERROR: b",
            "PHP 8.4 hazir: a",
            "PHP: a",
        ] {
            let satir = ["Dec 29 10:00:01 web1 app[3]: ", metin].concat();
            let (_, seviye, mesaj) = oku(&satir).expect(&satir);
            assert_eq!((seviye, mesaj), (Seviye::Info, format!("app: {metin}")));
        }
    }

    /// Metnin `program`dan gelen bir satırdaki ve systemd'nin JSON'undaki kaydı. INFO ve ERROR
    /// önceliğiyle de, önceliksiz de.
    fn her_yerde(program: &str, metin: &str) -> Vec<Option<(Seviye, String)>> {
        let satirlar = [
            format!("Dec 29 10:00:01 web1 {program}[8]: {metin}"),
            format!("<14>Dec 29 10:00:01 web1 {program}: {metin}"),
            format!("2026-12-29T10:00:01+03:00 web1 {program}[8]: {metin}"),
            format!("<11>1 2026-12-29T10:00:01Z web1 {program} 8 - - {metin}"),
        ];
        let satirdan = satirlar.iter().map(|satir| {
            let (zaman, seviye, mesaj) = oku(satir)?;
            assert!(zaman.contains("10:00:01"), "{satir}: {zaman}");
            Some((seviye, mesaj))
        });
        let oncelikler = [None, Some(Seviye::Info), Some(Seviye::Error)];
        let gunlukten = oncelikler.into_iter().map(|oncelik| {
            let kayit = gunluk_kaydi(Cow::Borrowed("an"), oncelik, program, metin)?;
            assert_eq!(kayit.zaman, "an", "{metin}");
            Some((kayit.seviye, kayit.mesaj.into_owned()))
        });
        satirdan.chain(gunlukten).collect()
    }

    #[test]
    fn servislerin_kayitlari_kendi_seviyeleriyle_okunur() {
        for (program, metin, seviye, mesaj) in [
            (
                "mariadbd",
                "2026-12-29  3:15:44 0 [ERROR] disk dolu",
                Seviye::Error,
                "mariadbd: disk dolu",
            ),
            (
                "dockerd",
                r#"time="2026-12-29T09:15:46.123456789+03:00" level=error msg="kapsayici yok""#,
                Seviye::Error,
                "dockerd: kapsayici yok",
            ),
            (
                "promtail",
                "level=warn ts=2026-12-29T06:15:46.123Z caller=a.go:4 msg=yavas",
                Seviye::Warning,
                "promtail: yavas",
            ),
            (
                "kubelet",
                r#"E1229 09:15:48.123456     812 pod.go:965] "Pod baslamadi""#,
                Seviye::Error,
                r#"kubelet: pod.go: "Pod baslamadi""#,
            ),
            (
                "java",
                "2026-12-29T09:16:01.123+03:00  WARN 812 --- [main] c.m.Odeme : yavas",
                Seviye::Warning,
                "java: c.m.Odeme: yavas",
            ),
            (
                "gunicorn",
                "[2026-12-29 09:16:02 +0300] [812] [CRITICAL] kopuk",
                Seviye::Critical,
                "gunicorn: kopuk",
            ),
            (
                "odeme",
                "2026-12-29 09:16:01,123 - magaza.odeme - DEBUG - kopuk",
                Seviye::Debug,
                "odeme: magaza.odeme: kopuk",
            ),
            (
                "sidekiq",
                "E, [2026-12-29T09:16:10.123456 #88] ERROR -- : kopuk",
                Seviye::Error,
                "sidekiq: kopuk",
            ),
            (
                "redis-server",
                "123:M 29 Dec 2026 09:16:08.123 # disk dolu",
                Seviye::Warning,
                "redis-server: disk dolu",
            ),
            (
                "nginx",
                r#"2026/12/29 09:16:03 [crit] 12#12: *5 open() "/a" failed, client: 203.0.113.7"#,
                Seviye::Critical,
                r#"nginx: open() "/a" failed"#,
            ),
            (
                "nginx",
                r#"203.0.113.7 - - [29/Dec/2026:09:16:03 +0300] "GET /a HTTP/1.1" 502 157 "-" "b""#,
                Seviye::Error,
                "nginx: GET /a",
            ),
            (
                "apache2",
                r#"magaza.test:80 203.0.113.7 - - [29/Dec/2026:09:16:03 +0300] "GET /a HTTP/1.1" 502 157 "-" "b""#,
                Seviye::Error,
                "apache2: GET /a",
            ),
            // Bir erişim satırını alıntılayan mesaj
            (
                "filebeat",
                r#"error: okunamadi: 203.0.113.5 - - [29/Dec/2026:10:00:01 +0300] "GET /a HTTP/1.1" 404 12"#,
                Seviye::Error,
                r#"filebeat: error: okunamadi: 203.0.113.5 - - [29/Dec/2026:10:00:01 +0300] "GET /a HTTP/1.1" 404 12"#,
            ),
            (
                "puma",
                "F, [2026-12-29T10:00:01.123456 #12] FATAL -- : ",
                Seviye::Critical,
                "puma",
            ),
            (
                "mongod",
                r#"{"t":{"$date":"2026-12-29T07:00:01.123+00:00"},"s":"E","c":"NETWORK","id":5,"ctx":"c1","msg":"kopuk"}"#,
                Seviye::Error,
                "NETWORK: kopuk",
            ),
            // Docker'daki PHP kendi zamanını da yazar
            (
                "php",
                "[29-Dec-2026 10:00:01 UTC] PHP Fatal error:  Uncaught A: kopuk in /app/Odeme.php:12",
                Seviye::Critical,
                "Fatal error: Uncaught A: kopuk in /app/Odeme.php:12",
            ),
            (
                "php",
                "[Tue Dec 29 10:00:01 2026] PHP Warning:  kopuk in /app/Odeme.php on line 12",
                Seviye::Warning,
                "Warning: kopuk in /app/Odeme.php on line 12",
            ),
            (
                "etcd",
                "2026-12-29T09:16:02.123+0300#011error#011odeme/al.go:42#011kopuk",
                Seviye::Error,
                "etcd: odeme/al.go: kopuk",
            ),
            (
                "postgres",
                "[3-1] 2026-12-29 09:05:11.500 UTC [812] a@b ERROR:  tablo yok",
                Seviye::Error,
                "postgres: tablo yok",
            ),
            (
                "postgres",
                "[3-1] FATAL:  parola yanlis",
                Seviye::Critical,
                "postgres: parola yanlis",
            ),
            (
                "postgres",
                "2026-12-29 09:05:11.500 UTC [812] a@b WARNING:  tablo yok",
                Seviye::Warning,
                "postgres: tablo yok",
            ),
            // Zamanı yazmayan
            (
                "odeme",
                "ERROR:magaza.odeme:kopuk",
                Seviye::Error,
                "odeme: ERROR:magaza.odeme:kopuk",
            ),
            (
                "odeme",
                "WARNING [odeme] yavas",
                Seviye::Warning,
                "odeme: WARNING [odeme] yavas",
            ),
            ("odeme", "FATAL", Seviye::Critical, "odeme: FATAL"),
            (
                "odeme",
                "ERROR\todeme/al.go:42\tkopuk",
                Seviye::Error,
                "odeme: ERROR\todeme/al.go:42\tkopuk",
            ),
            // Kaydı iki satıra yazanların seviyeyi yazan satırı
            (
                "magaza",
                "fail: Magaza.Odeme[0]",
                Seviye::Error,
                "magaza: fail: Magaza.Odeme[0]",
            ),
            (
                "magaza",
                "2026-12-29 09:16:02 fail: Magaza.Odeme[0]",
                Seviye::Error,
                "magaza: Magaza.Odeme",
            ),
            (
                "java",
                "SEVERE: kopuk",
                Seviye::Error,
                "java: SEVERE: kopuk",
            ),
            (
                "uvicorn",
                "INFO:     hazir",
                Seviye::Info,
                "uvicorn: INFO:     hazir",
            ),
        ] {
            for okunan in her_yerde(program, metin) {
                assert_eq!(okunan, Some((seviye, mesaj.to_owned())), "{metin}");
            }
        }
        let oku = |satir| ayristir(satir, Some(an("2026-12-29 12:00:00"))).unwrap();
        let istek = "Dec 29 10:00:01 web1 nginx: fe80::1 - - [29/Dec/2026:09:16:03 +0300] \"GET /a HTTP/1.1\" 502 0";
        assert_eq!(oku(istek).hata_durumu, Some(502));
        // Ardından gelen satırların kendi başlıkları vardır
        assert!(!oku("Dec 29 10:00:01 web1 a[8]: 2026-12-29 10:00:01 ERROR a").devamli);
        // Seviyesi yazmayan satırın önceliği kalır, metni kısaltılmaz
        for metin in [
            r#"okunamadi: 203.0.113.5 - - [29/Dec/2026:10:00:01 +0300] "GET /a HTTP/1.1" 404 12"#,
            r#"su okunamadi: 203.0.113.5 - - [29/Dec/2026:10:00:01 +0300] "GET /a HTTP/1.1" 404 12"#,
            "[29-Dec-2026 10:00:01 UTC] Odeme alinamadi: banka kapali",
            "[isci 3] PHP Warning:  kopuk",
            "2026/12/29 09:16:11 kopuk",
            "2026-12-29 09:16:11 kopuk",
            "time=2026-12-29T09:15:46Z msg=kopuk",
            "time=2026-12-29T09:15:46Z level=garip msg=kopuk",
            "A start job is running",
            "Error 500",
            "ERRORS 3",
            "ERROR-3 a",
            "odeme ERROR: a",
        ] {
            let beklenen: Vec<_> = [
                Seviye::Info,
                Seviye::Info,
                Seviye::Info,
                Seviye::Error,
                Seviye::Info,
                Seviye::Info,
                Seviye::Error,
            ]
            .map(|seviye| Some((seviye, format!("app: {metin}"))))
            .into();
            assert_eq!(her_yerde("app", metin), beklenen, "{metin}");
        }
        // Çekirdeğin önceliği kendi yazdığından kesindir; yazmıyorsa metne bakılır
        let takilan = "INFO: task jbd2/sda1-8:312 blocked for more than 120 seconds.";
        let seviyeler = |metin| her_yerde("kernel", metin).into_iter().map(|k| k.unwrap().0);
        assert_eq!(seviyeler(takilan).nth(3), Some(Seviye::Error));
        assert_eq!(seviyeler(takilan).next_back(), Some(Seviye::Error));
        assert_eq!(
            seviyeler("WARNING: CPU: 0 PID: 1").next(),
            Some(Seviye::Warning)
        );
    }

    /// PHP'nin kendi zamanını da yazdığı bir hata, yazmadığı gibi okunur: istisnası da bulunur.
    #[test]
    fn phpnin_kendi_zamani_atilir() {
        let satir = |zaman: &str| {
            format!(
                "Dec 29 10:00:01 web1 php[8]: {zaman}PHP Fatal error:  Uncaught A: b in /a.php:3#012Stack trace:#012#0 {{main}}"
            )
        };
        let ek = |zaman| {
            let satir = satir(zaman);
            let kayit = ayristir(&satir, Some(an("2026-12-29 12:00:00"))).unwrap();
            let ek = kayit.syslog.unwrap();
            (kayit.devamli, ek.etiket.to_owned(), ek.kalan.to_string())
        };
        let zamansiz = ek("");
        assert_eq!(zamansiz.1, "php[8]: ");
        for zaman in ["[29-Dec-2026 10:00:01 UTC] ", "[Tue Dec 29 10:00:01 2026] "] {
            assert_eq!(ek(zaman), zamansiz, "{zaman}");
        }
    }

    #[test]
    fn postgresqlin_sonraki_parcalari_ve_fpmin_yigin_izi_kayit_degildir() {
        for (program, metin) in [
            (
                "postgres",
                "[3-2] 2026-12-29 09:05:11.500 UTC [812] a@b STATEMENT:  select 1",
            ),
            ("postgres-17", "[12-10] #011from stoklar"),
            (
                "php-fpm8.4",
                r##"[29-Dec-2026 09:16:04] WARNING: [pool www] child 12 said into stderr: "#1 {main}""##,
            ),
            (
                "php",
                "[29-Dec-2026 09:16:04 UTC] PHP   1. {main}() /app/a.php:0",
            ),
        ] {
            assert!(
                her_yerde(program, metin).iter().all(Option::is_none),
                "{metin}"
            );
        }
        for (program, metin) in [
            ("app", "[3-2] a"),
            ("postgres", "[a-2] b"),
            ("postgres", "[3-] b"),
        ] {
            let beklenen = format!("{program}: {metin}");
            assert_eq!(her_yerde(program, metin)[0], Some((Seviye::Info, beklenen)));
        }
        // Heroku: `[3-1]`in önünde veritabanının adı
        let heroku =
            |metin: &str| oku(&["2026-12-29T10:00:01+00:00 app[postgres.812]: ", metin].concat());
        let (_, seviye, mesaj) =
            heroku("[DATABASE] [5-1]  sql_error_code = 42P01 ERROR:  tablo yok").unwrap();
        assert_eq!(
            (seviye, mesaj.as_str()),
            (Seviye::Error, "postgres: tablo yok")
        );
        assert_eq!(heroku("[DATABASE] [5-2]  STATEMENT:  select 1"), None);
        assert_eq!(
            heroku("source=DATABASE a=1").unwrap().2,
            "postgres: source=DATABASE a=1"
        );
    }

    /// nginx ya da PHP-FPM'in kendi satırına sardığı bir PHP kaydının yığın izi, etiketi aynı olan
    /// satırlardadır.
    #[test]
    fn sarilmis_php_kayitlarinin_etiketi() {
        for (program, metin, seviye, mesaj, etiket) in [
            (
                "nginx",
                r#"2026/12/29 09:16:03 [error] 12#12: *5 FastCGI sent in stderr: "PHP message: [2026-12-29 09:16:03] production.ALERT: kopuk" while reading upstream, client: 203.0.113.7"#,
                Seviye::Alert,
                "kopuk",
                "nginx[8]: ",
            ),
            (
                "php-fpm8.4",
                r#"[29-Dec-2026 09:16:04] WARNING: [pool www] child 12 said into stderr: "PHP message: PHP Fatal error:  kopuk""#,
                Seviye::Critical,
                "Fatal error: kopuk",
                "[pool www] child 12 said into stderr: \"",
            ),
        ] {
            let satir = format!("Dec 29 10:00:01 web1 {program}[8]: {metin}");
            let kayit = ayristir(&satir, Some(an("2026-12-29 12:00:00"))).unwrap();
            assert_eq!((kayit.seviye, &*kayit.mesaj), (seviye, mesaj));
            assert_eq!(kayit.zaman, "2026-12-29 10:00:01");
            assert_eq!(kayit.syslog.unwrap().etiket, etiket);
            assert!(kayit.devamli);
        }
    }

    #[test]
    fn json_kaydi_kendi_dosyasindaki_gibi_okunur() {
        let monolog = r#"{"message":"Odeme \"3\" yok","context":{"exception":{"class":"X","file":"/a.php:3"}},"level":400,"level_name":"ERROR","channel":"production","datetime":"2026-12-29T10:00:01+03:00","extra":{}}"#;
        // Bağlamın ortasında kesilmiş
        let yarim = &monolog[..75];
        for (metin, seviye, mesaj, istisnali) in [
            (monolog, Seviye::Error, "Odeme \"3\" yok", true),
            (yarim, Seviye::Error, yarim, false),
            (
                r#"{"level":50,"time":1798538401000,"msg":"kopuk"}"#,
                Seviye::Error,
                "kopuk",
                false,
            ),
            // Zamanı syslog yazar
            (
                r#"{"level":"warn","msg":"a b"}"#,
                Seviye::Warning,
                "a b",
                false,
            ),
        ] {
            assert!(!metin.is_empty());
            for (bas, son) in [
                ("Dec 29 10:00:01 web1 app[3]: ", ""),
                ("2026-12-29T10:00:01+03:00 web1 app[3]: ", "#012"),
                ("<14>1 2026-12-29T10:00:01Z web1 app 3 - - ", ""),
            ] {
                let satir = [bas, metin, son].concat();
                let kayit = ayristir(&satir, Some(an("2026-12-29 12:00:00"))).expect(&satir);
                assert_eq!((kayit.seviye, &*kayit.mesaj), (seviye, mesaj), "{satir}");
                assert_eq!(kayit.json_istisna.is_some(), istisnali, "{satir}");
                assert!(kayit.zaman.starts_with("2026-12-29"), "{}", kayit.zaman);
                assert!(kayit.zaman.contains("10:00:01"), "{}", kayit.zaman);
            }
        }
        // Seviyesi yazmayan, başka bir programın kesilmiş ya da ardında metin olan JSON'u
        for metin in [
            r#"{"msg":"a"}"#,
            r#"{"level":"tuhaf","msg":"a"}"#,
            r#"{"level":"error","msg":"a"#,
            r#"{"message":"a","level":"err"#,
            r#"{"level":"error","msg":"a"} b"#,
            "{a}",
        ] {
            let satir = ["Dec 29 10:00:01 web1 app[3]: ", metin].concat();
            let (_, seviye, mesaj) = oku(&satir).expect(&satir);
            assert_eq!((seviye, mesaj), (Seviye::Info, format!("app: {metin}")));
        }
    }

    #[test]
    fn yigin_izinin_satirlari_kaydin_devamidir() {
        for metin in [
            "[stacktrace]",
            "#0 /app/Odeme.php(12): ode()",
            "#11 [internal function]: a()",
            "#2 {main}",
            "\"} ",
            "\"} \" while reading response header from upstream, client: 203.0.113.7",
            "[previous exception] [object] (X(code: 0): a at /a.php:3)",
            "Stack trace:",
            "  thrown in /app/Odeme.php on line 12",
            "PHP Stack trace:",
            "PHP   1. {main}() /app/a.php:0",
            "from b) at /app/Odeme.php:12)",
        ] {
            for (bas, etiket) in [
                ("Dec 29 10:00:01 web1 php[3]: ", "php[3]: "),
                ("2026-12-29T10:00:01+03:00 web1 php[3]: ", "php[3]: "),
                (
                    "<14>1 2026-12-29T10:00:01Z web1 php 3 - [a b=\"c]\"] \u{feff}",
                    "php 3 ",
                ),
            ] {
                let satir = [bas, metin].concat();
                assert_eq!(oku(&satir), None, "{satir}");
                assert_eq!(devami(&satir, etiket), Some(metin), "{satir}");
                assert_eq!(devami(&satir, "php[4]: "), None, "{satir}");
                assert_eq!(devami(&satir, ""), None, "{satir}");
            }
            // Satır sonunu olduğu gibi yazan syslog-ng
            assert_eq!(devami(metin, "php[3]: "), Some(metin));
        }
        // systemd'nin JSON'unda sonraki satır başka bir kayıttır
        assert_eq!(devami(r##"{"_PID":"3","MESSAGE":"#0 {main}"}"##, ""), None);
        assert_eq!(devami(r#"{"PRIORITY":"6"}"#, "php[3]: "), None);
        assert_eq!(devami(r#"{"a":1}"#, ""), Some(r#"{"a":1}"#));
        for metin in [
            "#12 kapandi",
            "# a",
            "#0  0x00007f a",
            "[a] b",
            "Stack",
            "durdu (at /a.php:3)",
            "b at /a.php:)",
            "b /a.php:3)",
        ] {
            let satir = ["Dec 29 10:00:01 web1 app[3]: ", metin].concat();
            assert_eq!(oku(&satir).expect(&satir).2, format!("app: {metin}"));
        }
    }

    #[test]
    fn tek_satirdaki_satirlar_ayrilir() {
        for (metin, beklenen) in [
            ("", &[""][..]),
            ("a", &["a"]),
            ("a#012b#012", &["a", "b", ""]),
            ("a#012#0 {main}", &["a", "#0 {main}"]),
            // Numara
            ("siparis #0123 #0124#012b", &["siparis #0123 #0124", "b"]),
            ("a\nb#012c\n", &["a", "b", "c", ""]),
        ] {
            assert_eq!(satirlari(metin).collect::<Vec<_>>(), beklenen, "{metin}");
        }
    }

    #[test]
    fn bastaki_seviyenin_adlari() {
        for (ad, seviye) in [
            ("debug", Seviye::Debug),
            ("info", Seviye::Info),
            ("notice", Seviye::Notice),
            ("warn", Seviye::Warning),
            ("warning", Seviye::Warning),
            ("err", Seviye::Error),
            ("error", Seviye::Error),
            ("fail", Seviye::Error),
            ("severe", Seviye::Error),
            ("crit", Seviye::Critical),
            ("critical", Seviye::Critical),
            ("fatal", Seviye::Critical),
            ("panic", Seviye::Critical),
            ("alert", Seviye::Alert),
            ("emerg", Seviye::Emergency),
            ("emergency", Seviye::Emergency),
        ] {
            let buyuk = ad.to_uppercase();
            for metin in [
                format!("{ad}: a"),
                format!("<{ad}> a"),
                format!("{buyuk} a"),
            ] {
                assert_eq!(bastaki_seviye(&metin), Some(seviye), "{metin}");
            }
        }
        for ad in [
            "",
            "not",
            "note",
            "debut",
            "severa",
            "warnign",
            "critique",
            "emergence",
            "emergencies",
        ] {
            assert_eq!(bastaki_seviye(&format!("{ad}: a")), None, "{ad}");
        }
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
                "Dec 29 10:00:01.123456 web1 sshd[812]: Failed password",
                Seviye::Info,
                "sshd: Failed password",
            ),
            (
                "Tue 2026-12-29 10:00:01 +03 web1 php[8]: [2026-12-29 10:00:01] local.ERROR: a",
                Seviye::Error,
                "a",
            ),
            (
                "Tue 2026-12-29 10:00:01 UTC web1 sshd[812]: error: a",
                Seviye::Error,
                "sshd: error: a",
            ),
            (
                "2026-12-29T10:00:01.123456+00:00 app[web.1]: [2026-12-29 10:00:01] local.ERROR: a",
                Seviye::Error,
                "a",
            ),
            (
                r#"2026-12-29T10:00:01.123456+00:00 heroku[router]: at=error code=H12 path="/""#,
                Seviye::Error,
                r#"heroku: at=error code=H12 path="/""#,
            ),
            (
                "2026-12-29T10:00:01+00:00 heroku[web.1]: State changed from up to down",
                Seviye::Info,
                "heroku: State changed from up to down",
            ),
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
            "2026-12-29T10:00:01Z [magaza]: a",
            "Tue 2026-12-29 10:00:01",
            "Tue 2026-12-29 10:00:01 +03",
            "Dec 29 10:00:01.123456",
            "Dec 29 10:00:01.a web1 a: b",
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
            "Dec 29 10:00:01.12 ş ş[8]: ş",
            "Tue 2026-12-29 10:00:01 +03 ş ş[8]: ş",
            "2026-12-29T10:00:01.1+00:00 ş[ş.1]: at=ş ş",
            r#"<34>1 2026-12-29T10:00:01Z ş su 812 ID47 [ş a="\ş"] ş"#,
            "Dec 29 10:00:01 ş postgres[8]: [3-1] ş ERROR:  ş",
            "2026-12-29T10:00:01+00:00 app[postgres.1]: [ş] [5-1]  ş ERROR:  ş",
            "Dec 29 10:00:01 ş ş[8]: E1229 10:00:01.123456     812 ş.go:965] ş",
            "Dec 29 10:00:01 ş ş[8]: 2026-12-29T10:00:01.1Z#011error#011ş#011ş",
            "Dec 29 10:00:01 ş ş[8]: 2026/12/29 10:00:01 [error] 1#1: *1 ş, client: ş",
        ] {
            for (yer, _) in satir.char_indices() {
                oku(&satir[..yer]);
                oku(&satir[yer..]);
                oku(&format!("{}ş{}", &satir[..yer], &satir[yer..]));
            }
        }
    }
}
