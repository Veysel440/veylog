//! Başka bir programın her satırın çevresine yazdıkları: kapsayıcıların logları, renk kodları ve
//! UTF-16. Asıl satırlar buradan geçince okuyucular onları kendi dosyalarındaymış gibi görür.
//!
//! ```text
//! {"log":"[2026-12-29 10:00:01] production.ERROR: ...\n","stream":"stderr","time":"..."}   Docker
//! 2026-12-29T10:00:01.123456789Z stderr F [2026-12-29 10:00:01] production.ERROR: ...       Kubernetes
//! app-1  | [2026-12-29 10:00:01] production.ERROR: ...                                      docker compose logs
//! [pod/web-5d/app] [2026-12-29 10:00:01] production.ERROR: ...                              kubectl logs --prefix
//! 2026-12-29T10:00:01.123456789Z [2026-12-29 10:00:01] production.ERROR: ...                docker logs -t
//! app.1.x7k2j4h5g6@node1    | [2026-12-29 10:00:01] production.ERROR: ...                   docker service logs
//! 2026-12-29T10:00:01.123000+00:00 web/3f2a [2026-12-29 10:00:01] production.ERROR: ...     aws logs tail
//! storage/logs/laravel.log:12:[2026-12-29 10:00:01] production.ERROR: ...                   grep -Hn
//! ```
//!
//! **Ne zaman.** Bir kez, girdinin başına bakılarak karar verilir (`bul`); sonrasında zarfı olmayan
//! bir satır olduğu gibi geçer. Renkler başka: bir programın açılış metni renksiz olabilir, ilk `BAS`
//! baytın herhangi bir yerinde başlayabilirler. Zarfı olmayan bir girdi buradan hiç geçmez, hızı değişmez. Zarflar
//! iç içe olabilir: PowerShell'in `docker compose logs > a.log`'u UTF-16'dır.
//!
//! **Bölünen satırlar.** Docker 16 KB'tan uzun satırları böler: son parça dışında `log` `\n` ile
//! bitmez, Kubernetes'te parçanın işareti `P`'dir. Parçalar birleştirilir; iki akışın (`stdout`,
//! `stderr`) parçaları karışmaz.
//!
//! **Zamanı yazmayan satırlar.** Python'un, .NET'in ve Node'un varsayılan çıktısında zaman yoktur
//! (`ERROR:root:...`, `fail: Magaza[0]`, `Error: ...`), ama Docker ve Kubernetes onu her satıra
//! yazar. Satır yalnızca bu yüzden okunamıyorsa zarfın zamanı önüne eklenir. Program kendi zamanını
//! yazıyorsa eklenmez: orada `Error: ...` bir önceki kaydın devamıdır (`Soyucu::zamanli`).
//! Program yalnızca saati yazıyorsa (`10:00:01 ERROR ...`) saatinin önüne günü eklenir: zarfın
//! zamanına en yakın gün. Zarfın zamanı UTC, programın saati yereldir; fark 12 saatten azsa en yakın
//! gün doğru gündür.
//!
//! **Geriye gitmek.** Örnekler için log yeniden okunur; konumlar soyulmuş metindedir. Her
//! `DURAK_ARALIGI` baytta bir, soyulmuş ve ham konumun ikisi birden saklanır (`Durak`): geri gitmek
//! en fazla o kadar metni yeniden soymaktır. 100 GB'lık bir logda duraklar iki buçuk MB tutar.

use std::borrow::Cow;
use std::io::{self, BufRead, Read, Seek, SeekFrom};

use crate::acici::{Okunan, bas_oku};
use crate::datetime;
use crate::genel_log;
use crate::json_okuyucu::metni_coz;
use crate::metin_logu;
use crate::okuyucu::SATIR_SINIRI;
use crate::saatli;

/// Karar için girdinin en fazla bu kadar baytına bakılır.
pub const BAS: usize = 8 << 10;
/// İç içe en fazla bu kadar zarf açılır.
const EN_COK_KAT: usize = 3;
const DURAK_ARALIGI: u64 = if cfg!(test) { 1 << 14 } else { 1 << 20 };

const DOCKER: &[u8] = b"{\"log\":\"";
/// Windows programlarının UTF-8 dosyaların başına yazdığı işaret.
const ISARET: &[u8] = "\u{feff}".as_bytes();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zarf {
    /// `buyuk`: önce anlamlı bayt.
    Utf16 { buyuk: bool },
    /// Docker'ın `json-file` sürücüsü.
    Docker,
    /// Kubernetes'in düğümdeki logları (CRI) ve Podman.
    Cri,
    /// `docker compose logs`, `docker service logs`, `kubectl logs --prefix`: yazanın adı.
    Onek,
    /// `aws logs tail`: zaman ve akışın adı.
    Aws,
    /// `grep`: dosyanın adı (`ad`) ve satırın numarası (`no`), ya da ikisinden biri.
    Grep { ad: bool, no: bool },
    /// `docker logs -t`, `kubectl logs --timestamps`: kapsayıcınınki gibi yazılmış bir zaman ya da
    /// ardında kendi zamanı olan bir satır.
    Zaman,
    /// Terminal için renklendirilmiş bir log.
    Renk,
}

impl Zarf {
    /// Kapsayıcının zamanını taşıyor mu?
    fn zamani_var(self) -> bool {
        matches!(self, Zarf::Docker | Zarf::Cri | Zarf::Zaman | Zarf::Aws)
    }
}

/// `bul`un sonucu.
#[derive(Debug, PartialEq, Eq)]
enum Karar {
    /// Bu kadar bayttan belli değil.
    Bekle,
    Yok,
    Var(Zarf),
}

/// Girdinin başı bir zarfın başı mı? `desenli`: `--desen` verildi. Desen satırın diskteki haline
/// göre yazılmıştır, yalnızca UTF-16 çözülür. `zamani_soyuldu`: dıştaki bir zarfın zamanı vardı
/// (`Zarf::zamani_var`); satırlarda duran zamanı o eklemiş ya da bırakmış olabilir.
fn bul(bas: &[u8], desenli: bool, zamani_soyuldu: bool) -> Karar {
    let bas = match bas {
        [] | [0xff] | [0xfe] | [0xef] | [0xef, 0xbb] => return Karar::Bekle,
        [0xff, 0xfe, ..] => return Karar::Var(Zarf::Utf16 { buyuk: false }),
        [0xfe, 0xff, ..] => return Karar::Var(Zarf::Utf16 { buyuk: true }),
        _ if desenli => return Karar::Yok,
        // Baştaki boş satırlar
        _ => bas.strip_prefix(ISARET).unwrap_or(bas).trim_ascii_start(),
    };
    let karar = match bas {
        [] => Karar::Bekle,
        [b'{', ..] => match (bas.starts_with(DOCKER), DOCKER.starts_with(bas)) {
            (true, _) => Karar::Var(Zarf::Docker),
            (_, true) => Karar::Bekle,
            _ => Karar::Yok,
        },
        [b'[', ..] => match (bas.starts_with(b"[pod/"), b"[pod/".starts_with(bas)) {
            (true, _) => Karar::Var(Zarf::Onek),
            (_, true) => Karar::Bekle,
            // Laravel'in kaydı mı?
            _ if bas.len() < 6 && bas[1..].iter().all(u8::is_ascii_digit) => Karar::Bekle,
            _ => Karar::Yok,
        },
        _ => match grep(bas) {
            Karar::Yok if bas[0].is_ascii_digit() => zamanla_baslayan(bas, zamani_soyuldu),
            Karar::Yok => compose(bas),
            karar => karar,
        },
    };
    if karar == Karar::Yok && renkli_olabilir(bas) && renkli_mi(bas) {
        return Karar::Var(Zarf::Renk);
    }
    karar
}

/// Laravel'in bir mesajındaki renk kodu mesajındır.
fn renkli_olabilir(bas: &[u8]) -> bool {
    let bas = bas.strip_prefix(ISARET).unwrap_or(bas).trim_ascii_start();
    !matches!(bas, [b'[', kalan @ ..] if yil_mi(kalan))
}

/// `2026-12-29T10:00:01.123456789Z stderr F ...` ya da ardında ikinci bir zaman ya da JSON.
/// Zaman kapsayıcınınki gibi yazılmışsa ardında ne olduğuna bakılmaz: programın kendi logu bir
/// başlangıç metninden sonra başlayabilir.
fn zamanla_baslayan(bas: &[u8], zamani_soyuldu: bool) -> Karar {
    let son = |bayt: &u8| matches!(bayt, b' ' | b'\n' | b'\r');
    let Some(bosluk) = bas.iter().position(son).filter(|yer| *yer <= 40) else {
        let olabilir = bas.len() < 40
            && !bas.contains(&b'\n')
            && (bas.len() < 5 || yil_mi(bas))
            && bas.get(10).is_none_or(|bayt| *bayt == b'T');
        return if olabilir { Karar::Bekle } else { Karar::Yok };
    };
    if !zaman_mi(&bas[..bosluk]) {
        return Karar::Yok;
    }
    let diger = match !zamani_soyuldu && dokuz_haneli(&bas[..bosluk]) {
        true => Karar::Var(Zarf::Zaman),
        false => Karar::Yok,
    };
    // Boş bir satır; sonundaki boşluk atılmış
    if bas[bosluk] != b' ' {
        return diger;
    }
    let kalan = &bas[bosluk + 1..];
    for akis in [&b"stdout "[..], b"stderr "] {
        if akis.starts_with(kalan) {
            return Karar::Bekle;
        }
        if let Some(etiket) = kalan.strip_prefix(akis) {
            return match etiket {
                [] | [b'P' | b'F'] => Karar::Bekle,
                [b'P' | b'F', b' ' | b':' | b'\n' | b'\r', ..] => Karar::Var(Zarf::Cri),
                _ => diger,
            };
        }
    }
    if diger != Karar::Yok {
        return diger;
    }
    match kayit_basi(kalan) {
        Karar::Yok if aws_zamani(&bas[..bosluk]) => match kelime(kalan) {
            // Akışın adında `:` olamaz: `app[web.1]:` Heroku'dur (`syslog`)
            Some(akis) if !akis.contains(&b':') && !seviye_mi(&akis.to_ascii_lowercase()) => {
                match kayit_basi(kalan[akis.len()..].strip_prefix(b" ").unwrap_or(b"-")) {
                    Karar::Var(_) => Karar::Var(Zarf::Aws),
                    karar => karar,
                }
            }
            None if kalan.len() < EN_UZUN_AD => Karar::Bekle,
            _ => Karar::Yok,
        },
        karar => karar,
    }
}

/// Zamanın ardında zamanını kendi yazan bir kayıt ya da JSON mu var?
fn kayit_basi(metin: &[u8]) -> Karar {
    match metin.strip_prefix(b"[").unwrap_or(metin) {
        [b'{', ..] => Karar::Var(Zarf::Zaman),
        ic if yil_mi(ic) => Karar::Var(Zarf::Zaman),
        ic if ic.len() < 5 && ic.iter().all(u8::is_ascii_digit) => Karar::Bekle,
        _ => Karar::Yok,
    }
}

/// `aws logs tail` zamanı hep UTC'yle ve altı haneli kesirle yazar.
fn aws_zamani(zaman: &[u8]) -> bool {
    zaman.len() == 32 && zaman[19] == b'.' && zaman.ends_with(b"+00:00")
}

/// Bir akışın adı ya da bir dosyanın yolu en fazla bu kadar uzundur.
const EN_UZUN_AD: usize = 600;

/// Metnin ilk boşluğuna kadar olan başı; boşluk yoksa ya da çok uzaktaysa None.
fn kelime(metin: &[u8]) -> Option<&[u8]> {
    let son = metin
        .iter()
        .take(EN_UZUN_AD)
        .position(u8::is_ascii_whitespace)?;
    Some(&metin[..son])
}

/// `grep`in, `findstr`ün ve `Select-String`in yazdığı gibi: `laravel.log:[2026-...`,
/// `laravel.log:12:[2026-...`, `12:[2026-...`.
fn grep(bas: &[u8]) -> Karar {
    let Some(ilk) = kelime(bas) else {
        return match bas.len() < EN_UZUN_AD {
            true => Karar::Bekle,
            false => Karar::Yok,
        };
    };
    let ad = dosya_adi(ilk).filter(|&son| ilk[son - 1] == b':' && son < ilk.len());
    let kalan = &ilk[ad.unwrap_or(0)..];
    let no = satir_no(kalan).is_some_and(|son| {
        let ic = &kalan[son..];
        let kayit = yil_mi(ic.strip_prefix(b"[").unwrap_or(ic));
        // `access.log:2001:db8::1` bir IPv6 adresidir
        let adli = ad.is_some() && matches!(ic, [b'{' | b'A'..=b'Z', ..]);
        kalan[son - 1] == b':' && (kayit || adli)
    });
    match (ad.is_some(), no) {
        (false, false) => Karar::Yok,
        (ad, no) => Karar::Var(Zarf::Grep { ad, no }),
    }
}

/// `storage/logs/laravel-2026-12-29.log:` ya da döndürülmüş `laravel.log.1:`in boyu. Eşleşen
/// satırın çevresindekilerde (`grep -C`) iki noktanın yerinde `-` vardır.
fn dosya_adi(satir: &[u8]) -> Option<usize> {
    const UZANTI: &[u8] = b".log";
    let ilk = kelime(satir).unwrap_or(&satir[..satir.len().min(EN_UZUN_AD)]);
    let yer = ilk.windows(UZANTI.len()).position(|ic| ic == UZANTI)?;
    let baska = |bayt: &u8| matches!(bayt, b'"' | b'=' | b'(' | b'[' | b'{');
    if yer == 0 || ilk[..yer].iter().any(baska) {
        return None;
    }
    let mut son = yer + UZANTI.len();
    if let Some([ayrac @ (b'.' | b'-'), kalan @ ..]) = ilk.get(son..) {
        let rakam = kalan.iter().take_while(|b| b.is_ascii_digit()).count();
        // `.1`, `-20261229`
        if (*ayrac == b'.' && rakam > 0) || rakam == 8 {
            son += 1 + rakam;
        }
    }
    matches!(ilk.get(son), Some(b':' | b'-')).then_some(son + 1)
}

/// `12:` ya da `13-`nin boyu. `10:00:01` bir saattir.
fn satir_no(metin: &[u8]) -> Option<usize> {
    let rakam = metin.iter().take_while(|b| b.is_ascii_digit()).count();
    let saat = matches!(metin, [_, _, b':', b'0'..=b'9', b'0'..=b'9', b':', ..]);
    let ayrac = matches!(metin.get(rakam), Some(b':' | b'-'));
    (ayrac && !saat && (1..=12).contains(&rakam)).then_some(rakam + 1)
}

/// `2026-` ya da `2026/`
fn yil_mi(metin: &[u8]) -> bool {
    metin.len() >= 5
        && metin[..4].iter().all(u8::is_ascii_digit)
        && (metin[4] == b'-' || metin[4] == b'/')
}

/// Kapsayıcıların yazdığı gibi bir zaman: `T`li ve saat dilimli.
fn zaman_mi(metin: &[u8]) -> bool {
    metin.get(10) == Some(&b'T')
        && metin.len() > 19
        && (metin.ends_with(b"Z") || metin[19..].iter().any(|b| matches!(b, b'+' | b'-')))
        && str::from_utf8(metin).is_ok_and(datetime::is_record_time)
}

/// Docker, Kubernetes ve Podman saniyenin kesrini hep dokuz haneyle yazar, sondaki sıfırlarla
/// birlikte. `metin` bir zamandır (`zaman_mi`).
fn dokuz_haneli(metin: &[u8]) -> bool {
    metin[19] == b'.'
        && metin[20..]
            .iter()
            .take_while(|bayt| bayt.is_ascii_digit())
            .count()
            == 9
}

/// Metin bir tarih ve saatle mi başlıyor: `2026-12-29 10:`
fn anla_baslar(metin: &str) -> bool {
    let metin = metin.as_bytes();
    yil_mi(metin) && matches!(metin.get(10), Some(b' ' | b'T')) && metin.get(13) == Some(&b':')
}

/// `app-1  | ...`
fn compose(bas: &[u8]) -> Karar {
    match onek_sonu(bas) {
        Some(Ok(_)) => Karar::Var(Zarf::Onek),
        Some(Err(())) => Karar::Bekle,
        None => Karar::Yok,
    }
}

/// `app-1  | `in boyu; satır burada bitiyorsa Err. Servis adları küçük harfle yazılır, bir seviye
/// adı (`error | ...`) servis adı sayılmaz.
fn onek_sonu(satir: &[u8]) -> Option<Result<usize, ()>> {
    let ad_mi = |bayt: &u8| {
        // `docker service logs`: `app.1.x7k2j4h5g6@node1`
        bayt.is_ascii_lowercase()
            || bayt.is_ascii_digit()
            || matches!(bayt, b'-' | b'_' | b'.' | b'@')
    };
    let ad = satir
        .iter()
        .position(|bayt| !ad_mi(bayt))
        .unwrap_or(satir.len());
    if ad == 0 || ad > 100 || !satir[0].is_ascii_alphanumeric() {
        return None;
    }
    let bosluk = satir[ad..].iter().take_while(|bayt| **bayt == b' ').count();
    match &satir[ad + bosluk..] {
        [] | [b'|'] => Some(Err(())),
        [b'|', b' ', ..] if bosluk > 0 && !seviye_mi(&satir[..ad]) => Some(Ok(ad + bosluk + 2)),
        // Boş bir satır: `app-1  |`
        [b'|', b'\r' | b'\n', ..] if bosluk > 0 => Some(Ok(ad + bosluk + 1)),
        _ => None,
    }
}

fn seviye_mi(ad: &[u8]) -> bool {
    [
        "trace",
        "debug",
        "info",
        "notice",
        "warn",
        "warning",
        "error",
        "critical",
        "fatal",
        "alert",
        "emergency",
    ]
    .iter()
    .any(|seviye| seviye.as_bytes() == ad)
}

/// Girdinin ilk `BAS` baytında terminale yazılmış bir denetim dizisi var mı: `ESC [ 3 1 m`
fn renkli_mi(bas: &[u8]) -> bool {
    bas[..bas.len().min(BAS)].contains(&0x1b)
}

/// Terminalin denetim dizileri (`ESC [ ... harf`) atılmış satır.
fn renksiz(satir: &[u8]) -> Cow<'_, [u8]> {
    if !satir.contains(&0x1b) {
        return Cow::Borrowed(satir);
    }
    let mut kalan = satir;
    let mut sonuc = Vec::with_capacity(satir.len());
    while let Some(yer) = kalan.iter().position(|bayt| *bayt == 0x1b) {
        sonuc.extend_from_slice(&kalan[..yer]);
        kalan = &kalan[yer + 1..];
        if let Some(dizi) = kalan.strip_prefix(b"[") {
            // Parametreler 0x20–0x3f, son harf 0x40–0x7e
            let son = dizi.iter().position(|bayt| !(0x20..=0x3f).contains(bayt));
            kalan = son.map_or(&[], |son| &dizi[son + 1..]);
        }
    }
    sonuc.extend_from_slice(kalan);
    Cow::Owned(sonuc)
}

/// Bir kat zarfı, gelen parçalardan soyar.
#[derive(Debug)]
pub struct Soyucu {
    zarf: Zarf,
    /// Tamamlanmamış ham satır (UTF-16'da tamamlanmamış karakter).
    bekleyen: Vec<u8>,
    /// Bölünmüş bir satırın `stdout` ve `stderr`deki parçaları.
    parcalar: [Vec<u8>; 2],
    /// Program kendi zamanını yazıyor: zarfınki eklenmez.
    zamanli: bool,
}

/// Zarfın içindeki satır.
struct Ic<'a> {
    metin: Cow<'a, [u8]>,
    /// Bölünmüş bir satırın sonuncu olmayan parçası değil mi?
    tam: bool,
    hata_akisi: bool,
    zaman: Option<&'a str>,
}

impl<'a> Ic<'a> {
    fn tam(metin: &'a [u8]) -> Self {
        Ic {
            metin: Cow::Borrowed(metin),
            tam: true,
            hata_akisi: false,
            zaman: None,
        }
    }
}

impl Soyucu {
    fn new(zarf: Zarf, zamanli: bool) -> Self {
        Soyucu {
            zarf,
            bekleyen: Vec::new(),
            parcalar: [Vec::new(), Vec::new()],
            zamanli,
        }
    }

    /// Ham bir parçanın içindekileri `cikti`ya ekler.
    pub fn ekle(&mut self, mut ham: &[u8], cikti: &mut Vec<u8>) {
        if let Zarf::Utf16 { buyuk } = self.zarf {
            return self.utf16(ham, buyuk, cikti);
        }
        while let Some(son) = ham.iter().position(|bayt| *bayt == b'\n') {
            let (satir, kalan) = ham.split_at(son + 1);
            ham = kalan;
            if self.bekleyen.is_empty() {
                self.satir(satir, cikti);
            } else {
                let mut butun = std::mem::take(&mut self.bekleyen);
                butun.extend_from_slice(satir);
                self.satir(&butun, cikti);
                butun.clear();
                self.bekleyen = butun;
            }
        }
        self.bekleyen.extend_from_slice(ham);
        // Satır sonu olmayan dev bir girdi belleği doldurmasın
        if self.bekleyen.len() > SATIR_SINIRI {
            cikti.append(&mut self.bekleyen);
        }
    }

    /// Girdi bitti: tamamlanmamış ne varsa verilir.
    pub fn bitir(&mut self, cikti: &mut Vec<u8>) {
        if !self.bekleyen.is_empty() {
            let satir = std::mem::take(&mut self.bekleyen);
            match self.zarf {
                Zarf::Utf16 { .. } => cikti.extend_from_slice("\u{fffd}".as_bytes()),
                _ => self.satir(&satir, cikti),
            }
        }
        for parca in &mut self.parcalar {
            if !parca.is_empty() {
                cikti.append(parca);
                cikti.push(b'\n');
            }
        }
    }

    /// Verilen ham baytlardan henüz çıktıya geçmemiş olanların sayısı; bölünmüş bir satır
    /// bekliyorsa None.
    fn bekleyen(&self) -> Option<u64> {
        let bolunmus = self.parcalar.iter().any(|parca| !parca.is_empty());
        (!bolunmus).then_some(self.bekleyen.len() as u64)
    }

    /// `ham` satır sonuyla biter; girdinin son satırı bitmeyebilir.
    fn satir(&mut self, ham: &[u8], cikti: &mut Vec<u8>) {
        let satir = ham.strip_suffix(b"\n").unwrap_or(ham);
        let satir = satir.strip_prefix(ISARET).unwrap_or(satir);
        let ic = match self.zarf {
            Zarf::Docker => docker(satir),
            Zarf::Cri => cri(satir),
            Zarf::Onek => onekli(satir),
            Zarf::Zaman => zaman_onekli(satir),
            Zarf::Aws => aws(satir),
            Zarf::Grep { ad, no } => grepli(satir, ad, no),
            Zarf::Renk | Zarf::Utf16 { .. } => None,
        }
        .unwrap_or(Ic::tam(satir));
        let bekleyen = &mut self.parcalar[usize::from(ic.hata_akisi)];
        if !ic.tam && bekleyen.len() + ic.metin.len() <= SATIR_SINIRI {
            bekleyen.extend_from_slice(&ic.metin);
            return;
        }
        let butun = if bekleyen.is_empty() {
            ic.metin
        } else {
            let mut butun = std::mem::take(bekleyen);
            butun.extend_from_slice(&ic.metin);
            Cow::Owned(butun)
        };
        let mut metin = &renksiz(&butun)[..];
        if let Some(zaman) = ic.zaman
            && !self.zamanli
        {
            if let Some((yer, gun)) = saatli::gunu_eksik_mi(metin, zaman) {
                cikti.extend_from_slice(&metin[..yer]);
                cikti.extend_from_slice(gun.as_bytes());
                cikti.push(b' ');
                metin = &metin[yer..];
            } else if self.zamani_eksik_mi(metin, zaman) {
                cikti.extend_from_slice(zaman.as_bytes());
                cikti.push(b' ');
            }
        }
        cikti.extend_from_slice(metin);
        if ham.ends_with(b"\n") {
            cikti.push(b'\n');
        }
    }

    /// Satır, önüne zaman yazılsa okunacak bir kayıt mı?
    fn zamani_eksik_mi(&mut self, metin: &[u8], zaman: &str) -> bool {
        if self.zarf == Zarf::Zaman {
            return self.zamanla_mi_okunur(metin, zaman);
        }
        let harfle = match metin {
            [b'[', ilk, ..] | [ilk, ..] => ilk.is_ascii_alphabetic(),
            [] => return false,
        };
        let kendi_zamani = match metin {
            [b'{', ..] => true,
            [b'[', kalan @ ..] => yil_mi(kalan),
            _ => yil_mi(metin),
        };
        if !harfle {
            self.zamanli = kendi_zamani;
            return false;
        }
        let Ok(metin) = str::from_utf8(metin) else {
            return false;
        };
        if metin_logu::ayristir(metin).is_some() {
            self.zamanli = true;
            return false;
        }
        metin_logu::ayristir(&[zaman, " ", metin].concat()).is_some()
    }

    /// `Zarf::Zaman`da satır bir kapsayıcının değil programın kendisinin olabilir (`2026-...Z
    /// ERROR ...`): zamanıyla okunan her satır onu korur.
    fn zamanla_mi_okunur(&mut self, metin: &[u8], zaman: &str) -> bool {
        let Ok(metin) = str::from_utf8(metin) else {
            return false;
        };
        self.zamanli = anla_baslar(metin.strip_prefix('[').unwrap_or(metin))
            || metin.trim_end() == "{"
            || genel_log::ayristir(metin, None).is_some();
        !self.zamanli && genel_log::ayristir(&[zaman, " ", metin].concat(), None).is_some()
    }

    fn utf16(&mut self, ham: &[u8], buyuk: bool, cikti: &mut Vec<u8>) {
        let mut veri = std::mem::take(&mut self.bekleyen);
        veri.extend_from_slice(ham);
        let birim = |ikili: &[u8; 2]| match buyuk {
            true => u16::from_be_bytes(*ikili),
            false => u16::from_le_bytes(*ikili),
        };
        let (mut ikililer, _) = veri.as_chunks::<2>();
        // Bir çiftin ilk yarısı sıradaki parçayı bekler
        if let [bas @ .., son] = ikililer
            && (0xd800..0xdc00).contains(&birim(son))
        {
            ikililer = bas;
        }
        let son = 2 * ikililer.len();
        let birimler = ikililer.iter().map(birim);
        for harf in char::decode_utf16(birimler) {
            let harf = harf.unwrap_or(char::REPLACEMENT_CHARACTER);
            // Bayt sırası işareti
            if harf != '\u{feff}' {
                cikti.extend_from_slice(harf.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }
        veri.drain(..son);
        self.bekleyen = veri;
    }
}

/// `{"log":"...\n","stream":"stderr","time":"2026-12-29T10:00:01.123456789Z"}`
fn docker(satir: &[u8]) -> Option<Ic<'_>> {
    let satir = str::from_utf8(satir).ok()?;
    let ham = satir.strip_prefix(str::from_utf8(DOCKER).ok()?)?;
    let mut kacis = false;
    let son = ham.bytes().position(|bayt| {
        let son = bayt == b'"' && !kacis;
        kacis = bayt == b'\\' && !kacis;
        son
    })?;
    let (ham, alanlar) = ham.split_at(son);
    let (_, zaman) = alanlar.split_once("\"time\":\"")?;
    let zaman = zaman.split('"').next()?;
    let tam = ham.ends_with("\\n");
    let ham = ham.strip_suffix("\\n").unwrap_or(ham);
    Some(Ic {
        metin: match metni_coz(ham) {
            Cow::Borrowed(metin) => Cow::Borrowed(metin.as_bytes()),
            Cow::Owned(metin) => Cow::Owned(metin.into_bytes()),
        },
        tam,
        hata_akisi: alanlar.contains("\"stream\":\"stderr\""),
        zaman: zaman_mi(zaman.as_bytes()).then_some(zaman),
    })
}

/// `2026-12-29T10:00:01.123456789Z stderr F ...`. `F:etiket` de olabilir.
fn cri(satir: &[u8]) -> Option<Ic<'_>> {
    let mut alanlar = satir.splitn(4, |bayt| *bayt == b' ');
    let zaman = alanlar.next().filter(|zaman| zaman_mi(zaman))?;
    let hata_akisi = match alanlar.next()? {
        b"stdout" => false,
        b"stderr" => true,
        _ => return None,
    };
    let etiket = alanlar.next()?.trim_ascii_end();
    let tam = match etiket.first()? {
        b'F' => true,
        b'P' => false,
        _ => return None,
    };
    Some(Ic {
        metin: Cow::Borrowed(alanlar.next().unwrap_or(b"")),
        tam,
        hata_akisi,
        zaman: str::from_utf8(zaman).ok(),
    })
}

fn onekli(satir: &[u8]) -> Option<Ic<'_>> {
    if satir.starts_with(b"[pod/") {
        let son = satir.iter().position(|bayt| *bayt == b']')?;
        let metin = &satir[son + 1..];
        return Some(Ic::tam(metin.strip_prefix(b" ").unwrap_or(metin)));
    }
    let son = match onek_sonu(satir)? {
        Ok(son) => son,
        Err(()) if satir.ends_with(b"|") => satir.len(),
        Err(()) => return None,
    };
    Some(Ic::tam(&satir[son..]))
}

fn zaman_onekli(satir: &[u8]) -> Option<Ic<'_>> {
    let bosluk = satir.iter().take(41).position(|bayt| *bayt == b' ');
    let (zaman, metin) = satir.split_at(bosluk.unwrap_or(satir.len().min(41)));
    zaman_mi(zaman).then(|| Ic {
        zaman: str::from_utf8(zaman).ok(),
        ..Ic::tam(metin.strip_prefix(b" ").unwrap_or(metin))
    })
}

/// Çok satırlı bir mesajın sonraki satırlarında önek yoktur.
fn aws(satir: &[u8]) -> Option<Ic<'_>> {
    let ic = zaman_onekli(satir).filter(|ic| ic.zaman.is_some_and(|z| aws_zamani(z.as_bytes())))?;
    let Cow::Borrowed(metin) = ic.metin else {
        return None;
    };
    // Boş bir satırda akışın adından sonrası olmayabilir
    let akis = kelime(metin).unwrap_or(metin).len();
    let metin = &metin[akis..];
    Some(Ic {
        metin: Cow::Borrowed(metin.strip_prefix(b" ").unwrap_or(metin)),
        ..ic
    })
}

fn grepli(satir: &[u8], ad: bool, no: bool) -> Option<Ic<'_>> {
    let mut kalan = satir;
    if ad {
        kalan = &kalan[dosya_adi(kalan)?..];
    }
    if no {
        kalan = &kalan[satir_no(kalan)?..];
    }
    Some(Ic::tam(kalan))
}

/// Soyulmuş bir konumun ham karşılığı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Durak {
    acik: u64,
    ham: u64,
    zamanli: bool,
}

const BASTAN: Durak = Durak {
    acik: 0,
    ham: 0,
    zamanli: false,
};

/// Son duraktan bu yana yeterince yol alındıysa yenisi.
fn durak_ekle(duraklar: &mut Vec<Durak>, soyucu: &Soyucu, acik: u64, ham: u64) {
    let son = duraklar.last().map_or(0, |durak| durak.acik);
    if acik >= son + DURAK_ARALIGI
        && let Some(bekleyen) = soyucu.bekleyen()
    {
        duraklar.push(Durak {
            acik,
            ham: ham - bekleyen,
            zamanli: soyucu.zamanli,
        });
    }
}

/// Bir katı soyulmuş girdi.
pub struct Soyulan<R> {
    kaynak: R,
    soyucu: Soyucu,
    cikti: Vec<u8>,
    /// `cikti[bas..]` sıradaki.
    bas: usize,
    /// `cikti`nın sonunun soyulmuş metindeki yeri.
    acik: u64,
    /// Kaynaktan okunan bayt.
    ham: u64,
    duraklar: Vec<Durak>,
    bitti: bool,
}

impl<R: BufRead> Soyulan<R> {
    fn new(kaynak: R, zarf: Zarf) -> Self {
        Soyulan::durakli(kaynak, zarf, vec![BASTAN])
    }

    fn durakli(kaynak: R, zarf: Zarf, duraklar: Vec<Durak>) -> Self {
        Soyulan {
            kaynak,
            soyucu: Soyucu::new(zarf, false),
            cikti: Vec::new(),
            bas: 0,
            acik: 0,
            ham: 0,
            duraklar,
            bitti: false,
        }
    }

    fn konum(&self) -> u64 {
        self.acik - (self.cikti.len() - self.bas) as u64
    }
}

impl<R: BufRead> BufRead for Soyulan<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        while self.bas == self.cikti.len() && !self.bitti {
            let ham = self.kaynak.fill_buf()?;
            let okunan = ham.len();
            self.cikti.clear();
            self.bas = 0;
            if okunan == 0 {
                self.soyucu.bitir(&mut self.cikti);
                self.bitti = true;
            } else {
                self.soyucu.ekle(ham, &mut self.cikti);
                self.kaynak.consume(okunan);
                self.ham += okunan as u64;
            }
            self.acik += self.cikti.len() as u64;
            if !self.bitti {
                durak_ekle(&mut self.duraklar, &self.soyucu, self.acik, self.ham);
            }
        }
        Ok(&self.cikti[self.bas..])
    }

    fn consume(&mut self, adet: usize) {
        self.bas = (self.bas + adet).min(self.cikti.len());
    }
}

impl<R: BufRead> Read for Soyulan<R> {
    fn read(&mut self, hedef: &mut [u8]) -> io::Result<usize> {
        let hazir = self.fill_buf()?;
        let adet = hazir.len().min(hedef.len());
        hedef[..adet].copy_from_slice(&hazir[..adet]);
        self.consume(adet);
        Ok(adet)
    }
}

impl<R: BufRead + Seek> Seek for Soyulan<R> {
    fn seek(&mut self, yer: SeekFrom) -> io::Result<u64> {
        let hedef = match yer {
            SeekFrom::Start(hedef) => hedef,
            SeekFrom::Current(fark) => (self.konum())
                .checked_add_signed(fark)
                .ok_or(io::ErrorKind::InvalidInput)?,
            // Soyulmuş boy soyulmadan bilinmez
            SeekFrom::End(_) => return Err(io::ErrorKind::Unsupported.into()),
        };
        let tamponun_basi = self.acik - self.cikti.len() as u64;
        if (tamponun_basi..=self.acik).contains(&hedef) {
            self.bas = (hedef - tamponun_basi) as usize;
            return Ok(hedef);
        }
        let onceki = self.duraklar.partition_point(|durak| durak.acik <= hedef);
        let durak = onceki.checked_sub(1).map_or(BASTAN, |no| self.duraklar[no]);
        if hedef < self.acik || durak.acik > self.acik {
            self.kaynak.seek(SeekFrom::Start(durak.ham))?;
            self.soyucu = Soyucu::new(self.soyucu.zarf, durak.zamanli);
            self.cikti.clear();
            (self.bas, self.acik, self.ham) = (0, durak.acik, durak.ham);
            self.bitti = false;
        }
        while self.konum() < hedef {
            let hazir = self.fill_buf()?.len();
            if hazir == 0 {
                break;
            }
            let kalan = usize::try_from(hedef - self.konum()).unwrap_or(usize::MAX);
            self.consume(hazir.min(kalan));
        }
        Ok(self.konum())
    }
}

/// Girdinin en dıştaki zarfı. Girdi yine başındadır.
pub fn basina_bak(
    akis: &mut (impl Read + Seek + ?Sized),
    desenli: bool,
) -> io::Result<Option<Zarf>> {
    siradaki_zarf(akis, desenli, false)
}

fn siradaki_zarf(
    akis: &mut (impl Read + Seek + ?Sized),
    desenli: bool,
    zamani_soyuldu: bool,
) -> io::Result<Option<Zarf>> {
    let mut bas = vec![0; BAS];
    let okunan = bas_oku(akis, &mut bas)?;
    akis.seek(SeekFrom::Start(0))?;
    Ok(match bul(&bas[..okunan], desenli, zamani_soyuldu) {
        Karar::Var(zarf) => Some(zarf),
        Karar::Bekle | Karar::Yok => None,
    })
}

/// En dıştaki zarfı `zarf` olan girdinin bütün zarflarını soyar.
pub fn soy<'a>(
    akis: impl Okunan + 'a,
    zarf: Zarf,
    desenli: bool,
) -> io::Result<Box<dyn Okunan + 'a>> {
    let mut soyulan: Box<dyn Okunan + 'a> = Box::new(Soyulan::new(akis, zarf));
    let mut zamani_soyuldu = zarf.zamani_var();
    for _ in 1..EN_COK_KAT {
        match siradaki_zarf(&mut *soyulan, desenli, zamani_soyuldu)? {
            Some(zarf) => {
                zamani_soyuldu |= zarf.zamani_var();
                soyulan = Box::new(Soyulan::new(soyulan, zarf));
            }
            None => break,
        }
    }
    Ok(soyulan)
}

/// `soy` gibi, bir kez okunabilen bir akış için.
pub fn borudan<'a>(
    mut akis: Box<dyn BufRead + Send + 'a>,
    desenli: bool,
) -> io::Result<Box<dyn BufRead + Send + 'a>> {
    let mut zamani_soyuldu = false;
    for _ in 0..EN_COK_KAT {
        let mut bas = vec![0; BAS];
        let okunan = bas_oku(&mut akis, &mut bas)?;
        bas.truncate(okunan);
        let karar = bul(&bas, desenli, zamani_soyuldu);
        let tamami = io::Cursor::new(bas).chain(akis);
        akis = match karar {
            Karar::Var(zarf) => {
                zamani_soyuldu |= zarf.zamani_var();
                Box::new(Soyulan::new(tamami, zarf))
            }
            _ => return Ok(Box::new(tamami)),
        };
    }
    Ok(akis)
}

/// Canlı izlenen, parça parça gelen bir girdinin zarflarını soyar.
#[derive(Debug)]
pub struct CanliSoyucu {
    desenli: bool,
    /// Karar verilene kadar gelenler.
    bas: Vec<u8>,
    karar: bool,
    /// Zarf yok, ama ilk `BAS` bayt bitmedi: renkler başlayabilir.
    renk_bekleniyor: bool,
    katlar: Vec<Soyucu>,
    acik: u64,
    ham: u64,
    duraklar: Vec<Durak>,
}

impl CanliSoyucu {
    pub fn new(desenli: bool) -> Self {
        CanliSoyucu {
            desenli,
            bas: Vec::new(),
            karar: false,
            renk_bekleniyor: false,
            katlar: Vec::new(),
            acik: 0,
            ham: 0,
            duraklar: vec![BASTAN],
        }
    }

    /// Bir parçanın soyulmuş hali.
    pub fn ekle<'a>(&mut self, parca: &'a [u8]) -> Cow<'a, [u8]> {
        let onceki = self.ham;
        self.ham += parca.len() as u64;
        if !self.karar {
            if self.bas.is_empty() && bul(parca, self.desenli, false) == Karar::Yok {
                self.karar = true;
                self.renk_bekleniyor = !self.desenli && renkli_olabilir(parca);
                return Cow::Borrowed(parca);
            }
            self.bas.extend_from_slice(parca);
            return Cow::Owned(self.karar_ver(false));
        }
        if self.renk_bekleniyor {
            let kalan = (BAS as u64).saturating_sub(onceki) as usize;
            self.renk_bekleniyor = kalan > 0;
            if renkli_mi(&parca[..parca.len().min(kalan)]) {
                self.renk_bekleniyor = false;
                self.katlar.push(Soyucu::new(Zarf::Renk, false));
                // Buraya kadar hiçbir şey atılmadı
                self.acik = onceki;
            }
        }
        if self.katlar.is_empty() {
            return Cow::Borrowed(parca);
        }
        let mut veri = Cow::Borrowed(parca);
        for kat in &mut self.katlar {
            let mut cikti = Vec::with_capacity(veri.len());
            kat.ekle(&veri, &mut cikti);
            veri = Cow::Owned(cikti);
        }
        self.acik += veri.len() as u64;
        if let [kat] = &self.katlar[..] {
            durak_ekle(&mut self.duraklar, kat, self.acik, self.ham);
        }
        veri
    }

    /// Gelenlere bakıp karar verir. `son`: beklenmez, belli değilse zarf yoktur.
    fn karar_ver(&mut self, son: bool) -> Vec<u8> {
        let mut katlar: Vec<Soyucu> = Vec::new();
        let mut veri = self.bas.clone();
        while katlar.len() < EN_COK_KAT {
            let zamani_soyuldu = katlar.iter().any(|kat| kat.zarf.zamani_var());
            match bul(&veri, self.desenli, zamani_soyuldu) {
                Karar::Bekle if !son && self.bas.len() < SATIR_SINIRI => return Vec::new(),
                Karar::Bekle | Karar::Yok => break,
                Karar::Var(zarf) => {
                    let mut kat = Soyucu::new(zarf, false);
                    let mut cikti = Vec::new();
                    kat.ekle(&veri, &mut cikti);
                    katlar.push(kat);
                    veri = cikti;
                }
            }
        }
        self.karar = true;
        self.renk_bekleniyor = katlar.is_empty() && !self.desenli && renkli_olabilir(&self.bas);
        self.katlar = katlar;
        self.bas = Vec::new();
        self.acik = veri.len() as u64;
        veri
    }

    /// Kararı bekleyen baytlar var mı?
    pub fn kararsiz(&self) -> bool {
        !self.bas.is_empty()
    }

    /// Girdi sessiz: ilk satır yarım kaldıysa olduğu gibi verilir.
    pub fn sessiz(&mut self) -> Vec<u8> {
        if self.kararsiz() {
            self.karar_ver(true)
        } else {
            Vec::new()
        }
    }

    /// Girdi bitti: bekleyen ne varsa. Sonraki parça yeni bir girdinin başıdır.
    pub fn bitir(&mut self) -> Vec<u8> {
        let mut veri = self.sessiz();
        let mut kalan = Vec::new();
        for kat in &mut self.katlar {
            let mut cikti = Vec::new();
            kat.ekle(&kalan, &mut cikti);
            kat.bitir(&mut cikti);
            kalan = cikti;
        }
        veri.append(&mut kalan);
        *self = CanliSoyucu::new(self.desenli);
        veri
    }

    /// İzlenen dosyayı örnekler için baştan açar. Konumlar `ekle`nin verdiklerinindir; tek kat
    /// zarfta duraklar da kullanılır.
    pub fn ac<'a>(&self, kaynak: impl Okunan + 'a) -> Box<dyn Okunan + 'a> {
        if let [kat] = &self.katlar[..] {
            let duraklar = self.duraklar.clone();
            return Box::new(Soyulan::durakli(kaynak, kat.zarf, duraklar));
        }
        let mut akis: Box<dyn Okunan + 'a> = Box::new(kaynak);
        for kat in &self.katlar {
            akis = Box::new(Soyulan::new(akis, kat.zarf));
        }
        akis
    }
}

#[cfg(test)]
mod testler {
    use super::*;
    use std::io::Cursor;

    /// Girdinin soyulmuş hali: dosya, boru ve canlı izleme gibi okununca aynı olmalı.
    fn soyulmus(ham: &[u8]) -> String {
        let mut dosya = Cursor::new(ham.to_vec());
        let mut metin = Vec::new();
        match basina_bak(&mut dosya, false).unwrap() {
            Some(zarf) => {
                let mut acik = soy(dosya, zarf, false).unwrap();
                acik.read_to_end(&mut metin).unwrap();
            }
            None => metin = ham.to_vec(),
        }
        let mut boru = Vec::new();
        borudan(Box::new(Cursor::new(ham.to_vec())), false)
            .unwrap()
            .read_to_end(&mut boru)
            .unwrap();
        assert_eq!(boru, metin);
        for boy in [1, 2, 3, 7, 64, ham.len().max(1)] {
            let mut soyucu = CanliSoyucu::new(false);
            let mut canli = Vec::new();
            for parca in ham.chunks(boy) {
                canli.extend_from_slice(&soyucu.ekle(parca));
            }
            canli.extend_from_slice(&soyucu.bitir());
            let canli = String::from_utf8_lossy(&canli).into_owned();
            assert_eq!(canli, String::from_utf8_lossy(&metin), "parça {boy}");
        }
        String::from_utf8(metin).unwrap()
    }

    const LARAVEL: &str = "[2026-12-29 10:00:01] production.ERROR: Ödeme \"alınamadı\" {\"id\":1}";

    fn docker_satiri(metin: &str, akis: &str) -> String {
        let metin = metin.replace('\\', "\\\\").replace('"', "\\\"");
        let metin = metin.replace('\n', "\\n");
        format!(
            "{{\"log\":\"{metin}\",\"stream\":\"{akis}\",\"time\":\"2026-12-29T07:00:01.123456789Z\"}}\n"
        )
    }

    #[test]
    fn kapsayici_loglari_soyulur() {
        let beklenen = format!("{LARAVEL}\n#0 /srv/a.php(12): x()\n\nson\n");
        let satirlar = || beklenen.lines();
        let docker: String = satirlar()
            .map(|satir| docker_satiri(&format!("{satir}\n"), "stderr"))
            .collect();
        assert_eq!(soyulmus(docker.as_bytes()), beklenen);
        for onek in [
            "2026-12-29T07:00:01.123456789Z stderr F ",
            "2026-12-29T10:00:01.123456789+03:00 stdout F ",
            "app-1  | ",
            "app_web.1.x7k2j4h5g6@node1    | ",
            "[pod/web-5d9/app] ",
            "2026-12-29T07:00:01.123456789Z ",
            "2026-12-29T07:00:01.123000+00:00 web/3f2a ",
            "laravel.log:",
            "./storage/logs/laravel-2026-12-29.log:",
            "/var/log/app/laravel.log.1:",
            r"C:\\srv\\laravel.log-20261229:12:",
            "7:",
        ] {
            let ham: String = satirlar().map(|s| format!("{onek}{s}\n")).collect();
            assert_eq!(soyulmus(ham.as_bytes()), beklenen, "{onek}");
        }
        // Boş satırda boşluk da yazılmayabilir
        assert_eq!(soyulmus(b"app-1  | a\napp-1  |\nb\n"), "a\n\nb\n");
    }

    /// Eşleşen satırın çevresindekilerde ayraç `-`dir.
    #[test]
    fn grep_ciktisinin_onekleri_atilir() {
        let beklenen = format!("{LARAVEL}\n#0 /srv/a.php(12): x()\n--\n10:00:01 a\n");
        for (bir, iki, son) in [
            ("a/x.log:", "a/x.log-", "a/x.log-"),
            ("x.log:7:", "x.log-8-", "x.log-30-"),
            ("7:", "8-", "30-"),
        ] {
            let ham = format!("{bir}{LARAVEL}\n{iki}#0 /srv/a.php(12): x()\n--\n{son}10:00:01 a\n");
            assert_eq!(soyulmus(ham.as_bytes()), beklenen, "{bir}");
        }
        // Başka logların satırları da
        for metin in [
            "Dec 29 10:00:01 web1 a: b\n",
            "203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] \"GET / HTTP/1.1\" 500 12\n",
            "2001:db8::1 - - [29/Dec/2026:10:00:01 +0300] \"GET / HTTP/1.1\" 500 12\n",
            "10:00:01 ERROR a\n",
            "2026-12-29 10:00:01 ERROR a\n",
            "{\"level\":\"error\"}\n",
        ] {
            assert_eq!(soyulmus(format!("x.log:{metin}").as_bytes()), metin);
        }
    }

    #[test]
    fn bolunmus_satirlar_akis_akis_birlesir() {
        let docker = [
            docker_satiri("bir ", "stdout"),
            docker_satiri("[2026] iki ", "stderr"),
            docker_satiri("tamam\n", "stdout"),
            docker_satiri("tamam\n", "stderr"),
            docker_satiri("yarım", "stderr"),
        ]
        .concat();
        let beklenen = "bir tamam\n[2026] iki tamam\nyarım\n";
        assert_eq!(soyulmus(docker.as_bytes()), beklenen);
        let zaman = "2026-12-29T07:00:01.123456789Z";
        let cri = format!(
            "{zaman} stdout P bir \n{zaman} stderr P [2026] iki \n{zaman} stdout F tamam\n{zaman} stderr F:x tamam\n{zaman} stderr P yarım\n"
        );
        assert_eq!(soyulmus(cri.as_bytes()), beklenen);
    }

    #[test]
    fn zarfi_olmayan_metin_oldugu_gibi_kalir() {
        for metin in [
            "",
            "\n",
            "{",
            "[",
            "a",
            "app |",
            LARAVEL,
            "{\"level\":\"error\",\"msg\":\"a\"}\n",
            "{\"log\":{\"level\":\"error\"},\"message\":\"a\"}\n",
            "2026-12-29T10:00:01.123Z ERROR magaza: a\n",
            "2026-12-29T10:00:01.123Z [12] ERROR a\n",
            "2026-12-29T10:00:01Z stdout a\n",
            "2026-12-29 10:00:01 | ERROR | magaza:al:42 - a\n",
            "error | a\nerror | b\n",
            "/var/log/a.log: yazılamadı\n",
            "file=/srv/a.log:3 level=error\n",
            "12:00:01 ERROR a\n",
            "1:a\n",
            "2001:db8::1 - - a\n",
            "2026-12-29T10:00:01.123456+00:00 web1 sshd[812]: a\n",
            "2026-12-29T10:00:01.123456+00:00 app[web.1]: [2026-12-29 10:00:01] local.INFO: a\n",
            "2026-12-29T10:00:01.123456+00:00 ERROR {\"a\":1}\n",
            "Dec 29 10:00:01 web1 sshd[812]: a | b\n",
            "time=2026-12-29T10:00:01Z level=error msg=a\n",
            "203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] \"GET / HTTP/1.1\" 500 12\n",
            "[2026-12-29 10:00:01] production.ERROR: \x1b[31mkırmızı\x1b[0m\n",
        ] {
            assert_eq!(soyulmus(metin.as_bytes()), metin);
        }
        // Zarflı bir logda zarfı olmayan ya da yarım kalmış bir satır
        let ham = [&docker_satiri("a\n", "stdout"), "düz\n{\"log\":\"yar"].concat();
        assert_eq!(soyulmus(ham.as_bytes()), "a\ndüz\n{\"log\":\"yar");
    }

    #[test]
    fn utf16_ve_ic_ice_zarflar() {
        let metin = format!("app-1  | {LARAVEL}\r\napp-1  | 😀 \x1b[31mson\x1b[0m\r\n");
        let beklenen = format!("{LARAVEL}\r\n😀 son\r\n");
        for buyuk in [false, true] {
            let ham: Vec<u8> = ["\u{feff}", &metin]
                .concat()
                .encode_utf16()
                .flat_map(|birim| match buyuk {
                    true => birim.to_be_bytes(),
                    false => birim.to_le_bytes(),
                })
                .collect();
            assert_eq!(soyulmus(&ham), beklenen);
            // Yarım kalan son karakter
            assert_eq!(
                soyulmus(&ham[..ham.len() - 1]),
                beklenen.strip_suffix('\n').unwrap().to_owned() + "\u{fffd}"
            );
        }
    }

    /// PowerShell'in `Out-File -Encoding utf8`'i
    #[test]
    fn utf8_isaretinden_sonraki_zarf_soyulur() {
        for onek in [
            "2026-12-29T07:00:01.123456789Z stderr F ",
            "2026-12-29T07:00:01.123456789Z ",
            "app-1  | ",
            "[pod/web-5d9/app] ",
            "\x1b[36mapp-1  | \x1b[0m",
        ] {
            let ham = format!("\u{feff}{onek}{LARAVEL}\n{onek}son\n");
            let beklenen = format!("{LARAVEL}\nson\n");
            assert_eq!(soyulmus(ham.as_bytes()), beklenen, "{onek}");
        }
        let docker = docker_satiri(&format!("{LARAVEL}\n"), "stdout");
        let ham = format!("\u{feff}{docker}{docker}");
        assert_eq!(soyulmus(ham.as_bytes()), format!("{LARAVEL}\n{LARAVEL}\n"));
        // Zarf yoksa işaret okuyucuya kalır
        for metin in ["\u{feff}", "\u{feff}\n", &format!("\u{feff}{LARAVEL}\n")] {
            assert_eq!(soyulmus(metin.as_bytes()), metin);
        }
    }

    #[test]
    fn renkler_atilir() {
        let ham = "\x1b[2m2026-12-29T10:00:01Z\x1b[0m \x1b[31mERROR\x1b[0m \x1b[1;38;5;9mmagaza\x1b[0m: a\x1b[K\n";
        assert_eq!(
            soyulmus(ham.as_bytes()),
            "2026-12-29T10:00:01Z ERROR magaza: a\n"
        );
        // Açılış metni renksiz
        let acilis = "Magaza 3.5 ".repeat(200);
        assert_eq!(
            soyulmus(format!("{acilis}\n{ham}").as_bytes()),
            format!("{acilis}\n2026-12-29T10:00:01Z ERROR magaza: a\n")
        );
        // Laravel'in mesajındaki renk ne kadar sonra gelirse gelsin mesajındır
        let laravel = format!("{LARAVEL}\n{LARAVEL} \x1b[31ma\x1b[0m\n");
        assert_eq!(soyulmus(laravel.as_bytes()), laravel);
        // Satırın sonunda kesilmiş bir dizi
        assert_eq!(renksiz(b"a\x1b[3"), &b"a"[..]);
        assert_eq!(renksiz(b"a\x1b"), &b"a"[..]);
    }

    #[test]
    fn zamanini_yazmayan_satira_zarfin_zamani_eklenir() {
        let zaman = "2026-12-29T07:00:01.123456789Z";
        let soy = |satirlar: &[&str]| {
            let ham: String = satirlar
                .iter()
                .map(|satir| docker_satiri(&format!("{satir}\n"), "stderr"))
                .collect();
            soyulmus(ham.as_bytes())
        };
        assert_eq!(
            soy(&[
                "Sunucu açılıyor",
                "ERROR:root:bağlantı koptu",
                "fail: Magaza.Odeme[0]",
                "      bağlantı koptu",
                "Error: bağlantı koptu",
                "    at al (/srv/a.js:1:2)",
            ]),
            format!(
                "Sunucu açılıyor\n{zaman} ERROR:root:bağlantı koptu\n{zaman} fail: Magaza.Odeme[0]\n      bağlantı koptu\n{zaman} Error: bağlantı koptu\n    at al (/srv/a.js:1:2)\n"
            )
        );
        // Kendi zamanını yazan programda böyle bir satır kaydın devamıdır
        for ilk in [
            LARAVEL,
            "2026-12-29 10:00:01 ERROR a",
            "ERROR 2026-12-29 10:00:01 a",
        ] {
            assert_eq!(
                soy(&[ilk, "Error: bağlantı koptu"]),
                format!("{ilk}\nError: bağlantı koptu\n")
            );
        }
    }

    /// Yalnızca saati yazan bir programın günü kapsayıcının zamanındandır, dosyanınkinden değil.
    #[test]
    fn saatli_satira_zarfin_gunu_eklenir() {
        for (zaman, satir, beklenen) in [
            (
                "2024-03-05T10:00:01.5Z",
                "10:00:01.123 [main] ERROR c.m.Odeme - a",
                "2024-03-05 10:00:01.123 [main] ERROR c.m.Odeme - a",
            ),
            (
                "2024-03-05T10:00:01.5Z",
                "[10:00:01 ERR] a",
                "[2024-03-05 10:00:01 ERR] a",
            ),
            (
                "2024-03-05T10:00:01.5Z",
                "ERROR 10:00:01 a",
                "ERROR 2024-03-05 10:00:01 a",
            ),
            // Programın saati yerel: +3'te gün değişmiş, −5'te daha değişmemiş
            (
                "2024-02-29T22:30:00.5Z",
                "01:30:00 ERROR a",
                "2024-03-01 01:30:00 ERROR a",
            ),
            (
                "2024-03-01T03:30:00.5Z",
                "22:30:00 ERROR a",
                "2024-02-29 22:30:00 ERROR a",
            ),
            // Kayıt olmayan satırlar
            (
                "2024-03-05T10:00:01.5Z",
                "10:00:01 basladi",
                "10:00:01 basladi",
            ),
            ("2024-03-05T10:00:01.5Z", "sayac 10:00:01", "sayac 10:00:01"),
        ] {
            let docker =
                format!("{{\"log\":\"{satir}\\n\",\"stream\":\"stdout\",\"time\":\"{zaman}\"}}\n");
            let cri = format!("{zaman} stdout F {satir}\n");
            for ham in [docker, cri] {
                assert_eq!(soyulmus(ham.as_bytes()), format!("{beklenen}\n"), "{ham}");
            }
            let dokuz = zaman.replace(".5Z", ".500000000Z");
            let ham = format!("{dokuz} {satir}\n");
            assert_eq!(soyulmus(ham.as_bytes()), format!("{beklenen}\n"), "{ham}");
        }
        // Tarihini yazan programda saatli satır bir kaydın metnidir
        let ham = [LARAVEL, "10:00:01 ERROR a"]
            .map(|satir| docker_satiri(&format!("{satir}\n"), "stderr"));
        assert_eq!(
            soyulmus(ham.concat().as_bytes()),
            format!("{LARAVEL}\n10:00:01 ERROR a\n")
        );
    }

    /// `docker logs -t`: programın kendi başlangıç metni zarfı gizlemez.
    #[test]
    fn baslangic_metnine_ragmen_zaman_soyulur() {
        let zaman = "2026-12-29T07:00:01.000000000Z";
        let son = format!("{LARAVEL}\n#0 /srv/a.php(12): x()\nError: a\n");
        for bas in [
            "  ____  uygulama 1.2\n sunucu dinliyor\n",
            "\n\nuygulama\n",
            "stdout a\n",
            "[12] basladi\n",
            "1.2.3\n",
            &" /\\_/\\ uzun bir baslangic metni\n".repeat(40),
        ] {
            let beklenen = format!("{bas}{son}");
            let ham: String = beklenen.lines().map(|s| format!("{zaman} {s}\n")).collect();
            assert_eq!(soyulmus(ham.as_bytes()), beklenen, "{bas}");
            // Boş satırların sonundaki boşluk atılmış olabilir
            let ham = ham.replace("Z \n", "Z\n");
            assert_eq!(soyulmus(ham.as_bytes()), beklenen, "{bas}");
        }
    }

    /// Yalnızca zarfın zamanıyla okunan satırlar onu yitirmez; program kendi zamanını yazıyorsa
    /// ondan sonrakiler devam satırıdır.
    #[test]
    fn zarfin_zamaniyla_okunan_satir_zamanini_korur() {
        let zaman = "2026-12-29T07:00:01.123456789Z";
        let zamanla = |satir: &str| format!("{zaman} {satir}\n");
        let satirlar = [
            "INFO:     Started server process",
            "  INFO magaza: a",
            "[12] ERROR a",
            "ERROR [magaza] 2026 a",
            "web1 app[7]: error: a",
        ];
        let kendi: String = satirlar.iter().map(|s| zamanla(s)).collect();
        assert_eq!(soyulmus(kendi.as_bytes()), kendi);
        // Satırda kalan ya da eklenen zaman ikinci bir zarf değildir
        for ham in [&kendi, &docker_satiri("ERROR:root:a\n", "stderr")] {
            let mut canli = CanliSoyucu::new(false);
            canli.ekle(ham.as_bytes());
            assert_eq!(canli.katlar.len(), 1, "{ham}");
        }
        // Yalnızca bir tarihle başlayan mesaj programın zamanı değildir
        let ham = zamanla("2026-12-29 raporu") + &kendi;
        assert_eq!(
            soyulmus(ham.as_bytes()),
            format!("2026-12-29 raporu\n{kendi}")
        );
        let ham = kendi.clone() + &zamanla(LARAVEL) + &kendi;
        let devam: String = satirlar.iter().map(|s| format!("{s}\n")).collect();
        assert_eq!(
            soyulmus(ham.as_bytes()),
            format!("{kendi}{LARAVEL}\n{devam}")
        );
    }

    #[test]
    fn desenle_yalnizca_utf16_cozulur() {
        let docker = docker_satiri("a\n", "stdout");
        assert_eq!(bul(docker.as_bytes(), true, false), Karar::Yok);
        assert_eq!(
            bul(b"\xff\xfea\0", true, false),
            Karar::Var(Zarf::Utf16 { buyuk: false })
        );
    }

    #[test]
    fn geriye_ve_ileriye_gidilir() {
        // Birkaç durak: satırlar, arada bölünmüş olanlar ve zamanı eklenenler
        let mut ham = String::new();
        for no in 0..4_000 {
            let akis = ["stdout", "stderr"][no % 2];
            match no % 7 {
                0 => ham += &docker_satiri(&format!("yarım {no} "), akis),
                1 => ham += &docker_satiri(&format!("ERROR:root:{no} hatası\n"), akis),
                _ => ham += &docker_satiri(&format!("satır {no} {}\n", "x".repeat(no % 90)), akis),
            }
        }
        let butun = soyulmus(ham.as_bytes()).into_bytes();
        assert!(butun.len() as u64 > 2 * DURAK_ARALIGI);
        let mut canli = CanliSoyucu::new(false);
        for parca in ham.as_bytes().chunks(4_007) {
            canli.ekle(parca);
        }
        let tamponlu = |ham: &String| {
            io::BufReader::with_capacity(4_099, Cursor::new(ham.clone().into_bytes()))
        };
        let mut bastan = Soyulan::new(tamponlu(&ham), Zarf::Docker);
        io::copy(&mut bastan, &mut io::sink()).unwrap();
        assert!(bastan.duraklar.len() > 2 && canli.duraklar.len() > 2);
        let mut girdiler: [Box<dyn Okunan>; 3] = [
            Box::new(bastan),
            Box::new(Soyulan::new(
                Cursor::new(ham.clone().into_bytes()),
                Zarf::Docker,
            )),
            canli.ac(tamponlu(&ham)),
        ];
        let mut tohum = 7usize;
        for _ in 0..60 {
            tohum = tohum
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let yer = (tohum >> 20) % (butun.len() + 100);
            for girdi in &mut girdiler {
                let varilan = girdi.seek(SeekFrom::Start(yer as u64)).unwrap();
                assert_eq!(varilan, yer.min(butun.len()) as u64);
                let mut okunan = Vec::new();
                girdi.by_ref().take(300).read_to_end(&mut okunan).unwrap();
                let yer = yer.min(butun.len());
                assert_eq!(okunan, butun[yer..(yer + 300).min(butun.len())], "{yer}");
            }
        }
        assert!(girdiler[0].seek(SeekFrom::End(0)).is_err());
    }
}
