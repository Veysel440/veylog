//! Yalnızca saat yazan loglar: `10:00:01.123 [main] ERROR ...` (Logback'in varsayılanı),
//! `[10:00:01 ERR] ...` (Serilog'un terminal biçimi).
//!
//! Satırda gün yazmaz, ama logun en geç ne zaman yazıldığı bilinir: dosyanın son değiştiği an
//! (`SatirBicimi::tarihli`). Log önce bir kez taranır, saatin gece yarısını geçtiği yerler bulunur
//! (`Gunler`); son kaydın günü dosyanın tarihinden, ötekilerinki geriye sayarak çıkar. Her kaydın
//! günü böylece yalnızca satırının dosyadaki yerine bağlıdır: logun ortasından okumak da aynı günü
//! verir.
//!
//! **Gece yarısı.** Saat bir öncekinden `GERI_PAYI`ndan (bir saat) çok geriye gittiyse gün
//! değişmiştir. Daha küçük bir geri gidiş, birkaç iş parçacığının karışan satırları ya da yaz
//! saatinin bitişidir. Gece yarısından hemen sonra gelen `23:59:59` da önceki günün geç kalan bir
//! satırıdır.
//!
//! *Doğruluk:* t₁ ≤ t₂ ardışık iki kaydın zamanı olsun, d = t₂ − t₁. 0 ≤ d < 23 saat ise bulunan
//! gün farkı doğrudur: gece yarısı geçilmediyse saat geriye gitmez; geçildiyse saat 24 − d > 1 saat
//! geriye gider. Son kayıt, dosyanın tarihinden yerel saatin UTC'den farkı kadar ayrıdır; fark 12
//! saatten azsa en yakın gün doğru gündür.
//!
//! **Bulunamayan.** 23 saatten uzun bir sessizlik satırlardan anlaşılamaz: önceki kayıtlar gerçek
//! günlerinden sonra görünür. Rapor bu yüzden günlerin nasıl bulunduğunu standart hataya yazar.

use std::io::{self, BufRead};

use crate::datetime::DateTime;
use crate::genel_log::GenelKayit;
use crate::kayit::BaslangicTarayici;
use crate::metin_logu;
use crate::okuyucu::SatirOkuyucu;
use crate::satir_bicimi::SatirBicimi;

const GUN: i64 = 86_400;
/// Saat en fazla bu kadar saniye geriye giderse gün değişmemiştir.
const GERI_PAYI: i64 = 3_600;
/// Logun ilk kaydı bu kadar baytta aranır: önünde bir uygulamanın açılış yazısı olabilir. Bir
/// borunun da ancak bu kadarına okunmadan önce bakılır (`saatli_olabilir`).
pub const ARAMA_SINIRI: usize = 1 << 16;
/// Saklanan en fazla gün değişimi. Her günü dolu bir logda on yıldan fazladır; bozuk bir log
/// belleği doldurmasın.
const DEGISIM_SINIRI: usize = 8_192;

/// Yalnızca saat yazan bir logda hangi satırın hangi günden olduğu.
///
/// Canlı izlenen bir logda (`canli`) yeni satırların günü yazıldıkları andan bulunur ve buraya
/// eklenir: örnekler sonradan yeniden okunurken aynı gün çıksın.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gunler {
    /// `(konum, gün)`: bu konumdan sonraki satırlar o gündendir. Gün 1970'ten beri sayılır.
    degisimler: Vec<(u64, i64)>,
    /// Taranan kısmın sonu.
    son: u64,
}

impl Gunler {
    /// Canlı izlenen bir logun yeni satırı, okunduğu anda. Yalnızca saat yazan bir kayıt değilse
    /// false.
    pub fn canli_satir(&mut self, satir: &str, konum: u64, simdi: DateTime) -> bool {
        let Some(saat) = saat(satir) else {
            return false;
        };
        if konum >= self.son {
            let gun = en_yakin_gun(saat, simdi);
            if self.degisimler.last().is_none_or(|&(_, son)| son != gun) {
                if self.degisimler.len() >= 2 * DEGISIM_SINIRI {
                    self.degisimler.drain(..DEGISIM_SINIRI);
                }
                self.degisimler.push((konum, gun));
            }
            self.son = konum + 1;
        }
        true
    }

    /// Logun ilk ve son günü; hiçbir satırına bakılmadıysa None.
    pub fn aralik(&self) -> Option<(DateTime, DateTime)> {
        let gunler = || self.degisimler.iter().map(|&(_, gun)| gun);
        let an = |gun: i64| DateTime::from_epoch_seconds(gun * GUN);
        Some((an(gunler().min()?), an(gunler().max()?)))
    }

    fn gun(&self, konum: u64) -> Option<i64> {
        if konum >= self.son {
            return None;
        }
        let sonraki = self.degisimler.partition_point(|&(yer, _)| yer <= konum);
        Some(self.degisimler[sonraki.checked_sub(1)?].1)
    }

    /// `konum`daki satır yalnızca saat yazan bir kayıtsa kayıt. `tarih`: log en geç ne zaman
    /// yazıldı.
    pub fn ayristir<'a>(
        &self,
        satir: &'a str,
        konum: u64,
        tarih: DateTime,
    ) -> Option<GenelKayit<'a>> {
        let gun = match self.gun(konum) {
            Some(gun) => gun,
            None => en_yakin_gun(saat(satir)?, tarih),
        };
        let gun = DateTime::from_epoch_seconds(gun * GUN).to_string();
        metin_logu::saatli_ayristir(satir, &gun[..10])
    }
}

/// Satır yalnızca saat yazan bir kayıtsa saati, saniye olarak.
fn saat(satir: &str) -> Option<i64> {
    let kayit = metin_logu::saatli_ayristir(satir, "1970-01-01")?;
    Some(DateTime::from_record(&kayit.zaman).epoch_seconds())
}

/// Bir kapsayıcının satırı yalnızca saat yazan bir kayıtsa saatinin satırdaki yeri ve günü,
/// `2026-12-29`: kapsayıcının yazdığı zamana (`zaman`) en yakın gün.
pub fn gunu_eksik_mi(satir: &[u8], zaman: &str) -> Option<(usize, String)> {
    // Saat satırın başındadır, önünde en fazla bir seviye vardır. Çoğu satır burada elenir
    let yer = satir.windows(8).take(24).position(|parca| {
        parca[2] == b':'
            && parca[5] == b':'
            && [0, 1, 3, 4, 6, 7]
                .iter()
                .all(|&no| parca[no].is_ascii_digit())
    })?;
    let saat = saat(str::from_utf8(satir).ok()?)?;
    let gun = en_yakin_gun(saat, DateTime::from_record(zaman));
    let mut gun = DateTime::from_epoch_seconds(gun * GUN).to_string();
    gun.truncate(10);
    let tarihli = [&satir[..yer], gun.as_bytes(), b" ", &satir[yer..]].concat();
    metin_logu::ayristir(str::from_utf8(&tarihli).ok()?)?;
    Some((yer, gun))
}

/// Saati bu olan ve `tarih`e en yakın düşen gün.
fn en_yakin_gun(saat: i64, tarih: DateTime) -> i64 {
    (tarih.epoch_seconds() - saat + GUN / 2).div_euclid(GUN)
}

/// Satırlar sırayla gelirken gün değişimlerini bulur. Günler ilk kayıttan sayılır.
#[derive(Default)]
struct GunSayaci {
    degisimler: Vec<(u64, i64)>,
    gun: i64,
    /// Bu günün şimdiye kadarki en geç saati.
    saat: i64,
}

impl GunSayaci {
    fn ekle(&mut self, konum: u64, saat: i64) {
        let Some(&(_, yazilan)) = self.degisimler.last() else {
            self.degisimler.push((0, 0));
            self.saat = saat;
            return;
        };
        let gun = if saat < self.saat - GERI_PAYI && self.degisimler.len() < DEGISIM_SINIRI {
            self.gun += 1;
            self.saat = saat;
            self.gun
        } else if self.gun > 0 && saat >= self.saat + GUN - GERI_PAYI {
            // Önceki günün geç kalan satırı: yeni günün saati değişmez
            self.gun - 1
        } else {
            self.saat = self.saat.max(saat);
            self.gun
        };
        if gun != yazilan && self.degisimler.len() < 2 * DEGISIM_SINIRI {
            self.degisimler.push((konum, gun));
        }
    }

    fn bitir(mut self, son: u64, tarih: DateTime) -> Gunler {
        let fark = en_yakin_gun(self.saat, tarih) - self.gun;
        for (_, gun) in &mut self.degisimler {
            *gun += fark;
        }
        Gunler {
            degisimler: self.degisimler,
            son,
        }
    }
}

/// Log yalnızca saat yazıyorsa satırlarının günleri. İlk kaydı tarihli olan ya da içinde Laravel'in
/// bir kaydı bulunan bir log öyle değildir: oradaki saatli bir satır bir kaydın metnidir.
///
/// Tarihli bir logda okuma ilk kayıtta biter.
pub fn gunleri_bul(girdi: impl BufRead, bicim: &SatirBicimi) -> io::Result<Option<Gunler>> {
    let Some(tarih) = bicim.tarih().filter(|_| !bicim.desenli()) else {
        return Ok(None);
    };
    let mut okuyucu = SatirOkuyucu::new(girdi);
    let mut tarayici = BaslangicTarayici::new(bicim);
    let mut sayac = GunSayaci::default();
    let mut son = 0;
    while let Some((satir, konum)) = okuyucu.sonraki()? {
        let mut kayitli = false;
        tarayici.satir(&satir, konum, |_| kayitli = true);
        let saatli = !sayac.degisimler.is_empty();
        if tarayici.laravel_mi()
            || (kayitli && !saatli)
            || (!saatli && konum >= ARAMA_SINIRI as u64)
        {
            return Ok(None);
        }
        if !kayitli && let Some(saat) = saat(satir.trim_start_matches(['\u{feff}', '\0'])) {
            sayac.ekle(konum, saat);
        }
        son = konum + 1;
    }
    Ok((!sayac.degisimler.is_empty()).then(|| sayac.bitir(son, tarih)))
}

/// Log, başına bakılırsa yalnızca saat yazıyor mu? Öyleyse iki kez okunması gerekir.
pub fn saatli_olabilir(bas: &[u8], bicim: &SatirBicimi) -> bool {
    matches!(gunleri_bul(bas, bicim), Ok(Some(_)))
}

#[cfg(test)]
mod testler {
    use super::*;

    fn bicim(tarih: &str) -> SatirBicimi {
        SatirBicimi::default().tarihli(DateTime::from_record(tarih))
    }

    /// Satırların `gun saat`leri.
    fn oku(log: &str, tarih: &str) -> Option<Vec<String>> {
        let bicim = bicim(tarih);
        let gunler = gunleri_bul(log.as_bytes(), &bicim).unwrap()?;
        let mut konum = 0;
        let mut okunan = Vec::new();
        for satir in log.split_inclusive('\n') {
            let kayit = gunler.ayristir(satir.trim_end(), konum, bicim.tarih().unwrap());
            okunan.extend(kayit.map(|kayit| kayit.zaman[5..].to_owned()));
            konum += satir.len() as u64;
        }
        Some(okunan)
    }

    fn log(saatler: &[&str]) -> String {
        let satir = |saat: &&str| format!("{saat}.123 [main] ERROR c.m.Odeme - a\n\tat devam\n");
        saatler.iter().map(satir).collect()
    }

    #[test]
    fn gunler_dosyanin_tarihinden_geriye_sayilir() {
        for (saatler, tarih, beklenen) in [
            (&["10:00:01"][..], "2026-12-29 07:00:02", &["12-29"][..]),
            (
                &["22:00:00", "23:59:59", "00:00:01", "09:00:00", "07:59:59"],
                "2027-01-02 05:00:00",
                &["12-31", "12-31", "01-01", "01-01", "01-02"],
            ),
            // Karışan satırlar ve yaz saatinin bitişi yeni bir gün değildir
            (
                &["10:00:02", "10:00:01", "02:59:59", "02:00:00", "02:30:00"],
                "2026-10-25 00:30:00",
                &["10-24", "10-24", "10-25", "10-25", "10-25"],
            ),
            // Gece yarısının iki yanından karışan satırlar
            (
                &["23:59:58", "00:00:00", "23:59:59", "00:00:01", "23:59:59"],
                "2026-12-28 21:00:02",
                &["12-28", "12-29", "12-28", "12-29", "12-28"],
            ),
            // Yerel saat UTC'den geride: dosyanın tarihi ertesi gündür
            (&["23:00:00"], "2026-12-29 04:00:00", &["12-28"]),
        ] {
            let okunan = oku(&log(saatler), tarih).unwrap();
            let beklenen: Vec<String> = (beklenen.iter().zip(saatler))
                .map(|(gun, saat)| format!("{gun} {saat}"))
                .collect();
            assert_eq!(okunan, beklenen, "{tarih}");
        }
    }

    /// Modülün başındaki kanıt: ardışık kayıtların arası 23 saatten kısaysa her gün bulunur.
    #[test]
    fn yirmi_uc_saatten_kisa_her_sessizlik_dogru_bulunur() {
        let mut durum = 7_u64;
        for _ in 0..200 {
            let mut an = 1_798_000_000_i64;
            let (mut metin, mut beklenen) = (String::new(), Vec::new());
            for _ in 0..40 {
                durum = durum
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                an += (durum >> 33) as i64 % (23 * 3_600);
                let zaman = DateTime::from_epoch_seconds(an).to_string();
                metin += &format!("{} ERROR a\n", &zaman[11..]);
                beklenen.push(zaman[5..].to_owned());
            }
            // Yerel saat UTC'den 11 saate kadar ileride ya da geride
            let fark = (durum >> 40) as i64 % (22 * 3_600) - 11 * 3_600;
            let tarih = DateTime::from_epoch_seconds(an - fark).to_string();
            assert_eq!(oku(&metin, &tarih).unwrap(), beklenen);
        }
    }

    #[test]
    fn tarihli_loglar_degismez() {
        let saatli = "10:00:01 ERROR a\n";
        for log in [
            "",
            "duz metin\n",
            "2026-12-29 10:00:01 ERROR a\n10:00:01 ERROR b\n",
            "10:00:01 ERROR a\n[2026-12-29 10:00:01] local.ERROR: b\n",
            "10:00:01 baglanti error verdi\n",
            "25:00:01 ERROR a\n",
            "10:00 ERROR a\n",
        ] {
            assert_eq!(oku(log, "2026-12-29 10:00:00"), None, "{log}");
        }
        assert!(oku(saatli, "2026-12-29 10:00:00").is_some());
        let uzun = "acilis\n".repeat(200_000) + saatli;
        assert_eq!(oku(&uzun, "2026-12-29 10:00:00"), None);
    }

    #[test]
    fn yazilis_bicimleri() {
        for satir in [
            "10:00:01.123 [main] ERROR c.m.Odeme - a",
            "10:00:01,123 ERROR c.m.Odeme: a",
            "[10:00:01 ERR] a",
            "[10:00:01] ERROR a",
            "10:00:01 | ERROR | a",
            "ERROR 10:00:01 a",
            "[ERROR] 10:00:01 - a",
            "\u{feff}10:00:01 ERROR a",
        ] {
            assert!(oku(satir, "2026-12-29 10:00:00").is_some(), "{satir}");
        }
    }

    /// Sınırsız sayıda gün değişimi belleği doldurmaz.
    #[test]
    fn degisimler_sinirlidir() {
        let metin = "10:00:01 ERROR a\n05:00:01 ERROR a\n".repeat(20_000);
        let gunler = gunleri_bul(metin.as_bytes(), &bicim("2026-12-29 10:00:00"));
        assert!(gunler.unwrap().unwrap().degisimler.len() <= 2 * DEGISIM_SINIRI);
    }

    #[test]
    fn canli_satirin_gunu_yazildigi_andan_bulunur() {
        let mut gunler = Gunler::default();
        assert_eq!(gunler.aralik(), None);
        let satirlar = [
            ("23:59:58 ERROR a", 0, "2026-12-28 23:59:58", "2026-12-28"),
            ("23:59:59 ERROR a", 20, "2026-12-29 00:00:03", "2026-12-28"),
            ("00:00:02 ERROR a", 40, "2026-12-29 00:00:03", "2026-12-29"),
            ("20:00:00 ERROR a", 60, "2026-12-29 20:00:00", "2026-12-29"),
        ];
        for (satir, konum, simdi, _) in satirlar {
            assert!(gunler.canli_satir(satir, konum, DateTime::from_record(simdi)));
        }
        assert!(!gunler.canli_satir("\tat a", 50, DateTime::from_record("2026-12-29 09:00:00")));
        // Günler sonradan da aynıdır
        let sonra = DateTime::from_record("2027-01-05 10:00:00");
        for (satir, konum, _, gun) in satirlar {
            let kayit = gunler.ayristir(satir, konum, sonra).unwrap();
            assert_eq!(kayit.zaman, [gun, " ", &satir[..8]].concat());
        }
    }
}
