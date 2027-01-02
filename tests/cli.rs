//! Programı gerçekten çalıştıran testler: argümanlar, hata mesajları ve çıkış kodları.
//!
//! Cargo, derlenmiş programın yolunu `CARGO_BIN_EXE_veylog` ortam değişkeniyle verir.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{self, Command, Output, Stdio};

/// Derlenmiş program, Türkçe arayüzle: testlerin çoğu Türkçe çıktıyı denetler, varsayılan dil
/// ise İngilizcedir. Dil Türkçe adlı ortam değişkeniyle seçilir; önce okunan `VEYLOG_LANG`
/// silinir: testleri çalıştıranın ortamındaki dil seçimi testleri bozmasın. Varsayılan dili
/// `varsayilan_komut` denetler.
fn komut() -> Command {
    let mut komut = varsayilan_komut();
    komut.env("VEYLOG_DIL", "tr");
    komut
}

/// Derlenmiş program, dil seçilmeden: dili seçen ortam değişkenleri silinir.
fn varsayilan_komut() -> Command {
    let mut komut = Command::new(env!("CARGO_BIN_EXE_veylog"));
    komut.env_remove("VEYLOG_LANG").env_remove("VEYLOG_DIL");
    komut
}

fn veylog(argumanlar: &[&str]) -> Output {
    komut()
        .args(argumanlar)
        .output()
        .expect("veylog çalıştırılamadı")
}

/// Geçici bir dosya yazar. Testler aynı anda çalıştığı için her testin dosya adı farklıdır.
fn gecici_dosya(ad: &str, icerik: &[u8]) -> PathBuf {
    let yol = std::env::temp_dir().join(format!("veylog-{}-{ad}", process::id()));
    fs::write(&yol, icerik).expect("geçici dosya yazılamadı");
    yol
}

fn metin(baytlar: &[u8]) -> String {
    String::from_utf8_lossy(baytlar).into_owned()
}

#[test]
fn arguman_yoksa_kullanim_gosterilir() {
    let cikti = veylog(&[]);
    // Kullanım hataları 2 koduyla biter; dosya hataları 1 ile
    assert_eq!(cikti.status.code(), Some(2));
    let stderr = metin(&cikti.stderr);
    assert!(stderr.contains("log dosyası verilmedi"), "{stderr}");
    assert!(stderr.contains("Kullanım: veylog"), "{stderr}");
}

#[test]
fn yardim_ve_surum_basariyla_gosterilir() {
    for secenek in ["--yardim", "-h", "--help", "--yardım"] {
        let cikti = veylog(&[secenek]);
        assert!(cikti.status.success(), "{secenek}");
        assert!(cikti.stderr.is_empty(), "{secenek}");
        let stdout = metin(&cikti.stdout);
        assert!(stdout.contains("Kullanım: veylog"), "{secenek}");
        assert!(stdout.contains("--siralama"), "{secenek}");
    }

    let cikti = veylog(&["--surum"]);
    assert!(cikti.status.success());
    assert_eq!(
        metin(&cikti.stdout),
        format!("veylog {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn gecersiz_secenek_kullanim_hatasi_verir() {
    let cikti = veylog(&["--esik", "1,5", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    assert!(cikti.stdout.is_empty());
    let stderr = metin(&cikti.stderr);
    assert!(
        stderr.contains("veylog: --esik için geçersiz değer \"1,5\""),
        "{stderr}"
    );
    assert!(
        stderr.contains("Ayrıntılar için: veylog --dil tr --yardim"),
        "{stderr}"
    );
}

#[test]
fn secenekler_raporu_degistirir() {
    // Testler paket kökünde çalıştığı için örnek loga göreli yolla ulaşılır
    let cikti = veylog(&[
        "--esik",
        "0,8",
        "-n",
        "3",
        "--siralama",
        "adet",
        "ornekler/laravel.log",
    ]);
    let stdout = metin(&cikti.stdout);
    assert!(cikti.status.success(), "{stdout}");
    assert!(
        stdout.contains("Drain ile 24 kalıp (eşik 0,8) → parmak iziyle 25 grup"),
        "{stdout}"
    );
    // En sık tekrar eden kalıp en üstte; üç satırdan sonrası söylenir
    assert!(
        stdout.contains(
            "kalıp\n     8  INFO       09:02:13  17:22:08  Kullanıcı <SAYI> giriş yaptı\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout.ends_with("  … 22 satır daha; tümünü görmek için --hepsi\n"),
        "{stdout}"
    );
}

#[cfg(unix)]
#[test]
fn utf8_olmayan_dosya_adi_programi_cokertmez() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    // Linux'ta dosya adı herhangi bir bayt dizisi olabilir. `env::args` böyle bir argümanda
    // çöküyordu (çıkış kodu 101); şimdi "okunamadı" hatası verilir.
    let ad = OsStr::from_bytes(b"olmayan-\xff.log");
    let cikti = komut().arg(ad).output().expect("veylog çalıştırılamadı");
    assert_eq!(cikti.status.code(), Some(1));
    let stderr = metin(&cikti.stderr);
    assert!(
        stderr.contains("olmayan-\u{FFFD}.log okunamadı"),
        "{stderr}"
    );
}

#[test]
fn olmayan_dosya_hata_verir() {
    let cikti = veylog(&["boyle-bir-dosya-yok.log"]);
    assert_eq!(cikti.status.code(), Some(1));
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: boyle-bir-dosya-yok.log okunamadı: dosya bulunamadı\n"
    );
}

#[test]
fn klasor_verilirse_ne_yapilacagi_soylenir() {
    let cikti = veylog(&["ornekler"]);
    assert_eq!(cikti.status.code(), Some(1));
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: ornekler okunamadı: bu bir klasör; log dosyasını verin (ör. storage/logs/laravel.log)\n"
    );
}

#[test]
fn bos_dosya_adi_kullanim_hatasidir() {
    // `veylog "$LOG"` ve LOG tanımsız: adsız bir "okunamadı" hatası yerine
    let cikti = veylog(&[""]);
    assert_eq!(cikti.status.code(), Some(2));
    assert!(metin(&cikti.stderr).starts_with("veylog: dosya adı boş olamaz\n"));
}

#[test]
fn standart_girdiden_okunur() {
    // `zcat laravel-2026-10-24.log.gz | veylog -`
    let mut surec = komut()
        .args(["-b", "json", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("veylog çalıştırılamadı");
    surec
        .stdin
        .take()
        .unwrap()
        .write_all(&fs::read("ornekler/laravel.log").unwrap())
        .unwrap();
    let cikti = surec.wait_with_output().unwrap();
    assert!(cikti.status.success());
    let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    assert_eq!(rapor["file"], "<standard input>");
    assert_eq!(rapor["records"], 59);
}

#[test]
fn bom_ilk_kaydi_yutmaz() {
    // Bazı Windows araçları dosyanın başına UTF-8 BOM'u yazar
    let yol = gecici_dosya(
        "bom.log",
        "\u{feff}[2026-10-24 10:00:00] local.CRITICAL: Veritabanı çöktü\n\
         [2026-10-24 10:00:05] local.INFO: Tamam\n"
            .as_bytes(),
    );
    let cikti = veylog(&[yol.to_str().unwrap()]);
    fs::remove_file(&yol).ok();

    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(stdout.contains("  Kayıt         : 2\n"), "{stdout}");
    assert!(stdout.contains("  Yetim satır   : 0\n"), "{stdout}");
    assert!(stdout.contains("\n  CRITICAL     1\n"), "{stdout}");

    // `cat gun1.log gun2.log | veylog -`: ikinci dosyanın BOM'u akışın ortasında
    let mut surec = komut()
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("veylog çalıştırılamadı");
    surec
        .stdin
        .take()
        .unwrap()
        .write_all(
            "\u{feff}[2026-10-24 10:00:00] local.INFO: Birinci gün\n\
             \u{feff}[2026-10-25 10:00:00] local.CRITICAL: Veritabanı çöktü\n"
                .as_bytes(),
        )
        .unwrap();
    let cikti = surec.wait_with_output().unwrap();
    let stdout = metin(&cikti.stdout);
    assert!(stdout.contains("  Kayıt         : 2\n"), "{stdout}");
    assert!(stdout.contains("\n  CRITICAL     1\n"), "{stdout}");
}

#[test]
fn eksi_sifir_esik_sifir_yazilir() {
    let cikti = veylog(&["--esik", "-0", "-b", "json", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(stdout.contains("\"threshold\": 0,\n"), "{stdout}");
}

#[test]
fn rakamsiz_degisken_tek_kalipta_birlesir() {
    // Kaba kuvvet denemesi: her satırda başka bir kullanıcı adı. Kısa mesajda rakamsız bir
    // değer Drain'de birleşmez; 100'ü aşınca konum değişken sayılır ve hepsi tek kalıp olur.
    let mut satirlar = String::new();
    for sira in 0..150 {
        let ad: String = [sira / 26, sira]
            .iter()
            .map(|basamak| char::from(b'a' + (basamak % 26) as u8))
            .collect();
        satirlar.push_str(&format!(
            "[2026-10-24 10:{:02}:{:02}] local.WARNING: Bilinmeyen kullanıcı: {ad}\n",
            sira / 60,
            sira % 60
        ));
    }
    let yol = gecici_dosya("kaba-kuvvet.log", satirlar.as_bytes());
    let cikti = veylog(&[yol.to_str().unwrap()]);
    fs::remove_file(&yol).ok();

    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains("150 farklı mesaj → maskeleyince 150 → Drain ile 1 kalıp"),
        "{stdout}"
    );
    assert!(
        stdout.contains(" 150  WARNING    10:00:00  10:02:29  Bilinmeyen kullanıcı: <*>\n"),
        "{stdout}"
    );
}

#[test]
fn gecersiz_utf8_dosyayi_durdurmaz() {
    let yol = gecici_dosya(
        "bozuk.log",
        b"[2026-10-24 10:00:00] production.INFO: Tamam\n\
          [2026-10-24 10:00:01] production.ERROR: Bozuk \xff bayt\n",
    );
    let cikti = veylog(&[yol.to_str().unwrap()]);
    fs::remove_file(&yol).ok();

    assert!(cikti.status.success());
    assert!(metin(&cikti.stderr).contains("geçersiz UTF-8"));
    assert!(metin(&cikti.stdout).contains("Kayıt         : 2"));
}

#[cfg(unix)]
#[test]
fn kontrol_karakterli_dosya_adi_temizlenir() {
    // Linux'ta dosya adı ESC de içerebilir: hem uyarıda hem raporun ilk satırında sembol olmalı
    let yol = gecici_dosya(
        "kötü\u{1b}[2J.log",
        b"[2026-10-24 10:00:00] local.INFO: Bozuk \xff bayt\n",
    );
    let cikti = veylog(&[yol.to_str().unwrap()]);
    fs::remove_file(&yol).ok();

    assert!(cikti.status.success());
    let stderr = metin(&cikti.stderr);
    assert!(stderr.contains("kötü␛[2J.log geçersiz UTF-8"), "{stderr}");
    assert!(!stderr.contains('\u{1b}'), "{stderr:?}");
    let stdout = metin(&cikti.stdout);
    assert!(stdout.contains("kötü␛[2J.log: 1 satır\n"), "{stdout}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
}

#[test]
fn json_bicimi_gecerli_ve_tam() {
    let cikti = veylog(&["--bicim", "json", "--hepsi", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    assert!(cikti.stderr.is_empty(), "{}", metin(&cikti.stderr));

    // Başka bir programın yapacağı gibi: çıktıyı bir JSON ayrıştırıcısına ver
    let rapor: serde_json::Value =
        serde_json::from_slice(&cikti.stdout).expect("geçerli JSON değil");
    assert_eq!(rapor["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(rapor["records"], 59);
    assert_eq!(rapor["patterns"]["groups"], 24);
    // --hepsi: bütün satırlar, gösterilmeyen yok
    assert_eq!(rapor["patterns"]["rows"].as_array().unwrap().len(), 24);
    assert_eq!(rapor["patterns"]["omitted"], 0);
}

#[test]
fn markdown_bicimi_tablo_yazar() {
    let cikti = veylog(&["-b", "markdown", "-n", "2", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.starts_with("## veylog: `ornekler/laravel.log`\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("| Adet | Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum |\n"),
        "{stdout}"
    );
    // Başlık, ayraç ve --ilk kadar satır
    let tablo_satirlari = stdout
        .lines()
        .filter(|satir| satir.starts_with('|'))
        .count();
    assert_eq!(tablo_satirlari, 4, "{stdout}");
    assert!(
        stdout.ends_with("… 22 satır daha; tümünü görmek için `--hepsi`\n"),
        "{stdout}"
    );
}

#[test]
fn bilinmeyen_bicim_kullanim_hatasi_verir() {
    let cikti = veylog(&["--bicim", "xml", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    assert!(cikti.stdout.is_empty());
    let stderr = metin(&cikti.stderr);
    assert!(
        stderr.contains("şunlardan biri olmalı: metin, json, markdown"),
        "{stderr}"
    );
}

#[test]
fn logdaki_kontrol_karakterleri_terminale_ulasmaz() {
    // İkinci mesajdaki ESC dizileri imleci iki satır yukarı alıp o satırları siler: eski
    // sürümde CRITICAL satırı ekrandan kayboluyordu. Üçüncüsü pencere başlığını değiştirir
    // ve CR ile satır başına dönüp yazdığının üstüne yazar.
    let yol = gecici_dosya(
        "kontrol.log",
        "[2026-10-24 10:00:00] local.CRITICAL: Veritabanı çöktü\n\
         [2026-10-24 10:00:01] local.INFO: Giriş \u{1b}[1A\u{1b}[2K\u{1b}[1A\u{1b}[2Kyapıldı\n\
         [2026-10-24 10:00:02] local.INFO: \u{1b}]0;başlık\u{7}Ödeme tamam\rHATA\n"
            .as_bytes(),
    );
    let yol_metni = yol.to_str().unwrap();
    let ciktilar: Vec<(&str, Output)> = ["metin", "json", "markdown"]
        .into_iter()
        .map(|bicim| (bicim, veylog(&["--bicim", bicim, yol_metni])))
        .collect();
    fs::remove_file(&yol).ok();

    for (bicim, cikti) in &ciktilar {
        assert!(cikti.status.success(), "{bicim}");
        let stdout = metin(&cikti.stdout);
        let kalanlar: Vec<char> = stdout
            .chars()
            .filter(|&harf| harf.is_control() && harf != '\n')
            .collect();
        assert!(kalanlar.is_empty(), "{bicim}: {kalanlar:?}");
        assert!(stdout.contains("Veritabanı çöktü"), "{bicim}: {stdout}");
    }

    // JSON ham mesajı kaybetmez: kaçışları çözülünce logdaki metnin aynısı çıkar
    let rapor: serde_json::Value = serde_json::from_slice(&ciktilar[1].1.stdout).unwrap();
    let ornekler: Vec<&str> = rapor["patterns"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|satir| satir["sample"].as_str().unwrap())
        .collect();
    assert!(
        ornekler.contains(&"\u{1b}]0;başlık\u{7}Ödeme tamam\rHATA"),
        "{ornekler:?}"
    );
}

#[test]
fn hata_mesajlarindaki_argumanlar_temizlenir() {
    // Dosya adı da fazladan argüman da kullanıcıdan gelir ve hata mesajında geri yazılır
    for (argumanlar, beklenen, cikis_kodu) in [
        (&["yok\u{1b}[2J.log"][..], "yok␛[2J.log okunamadı", 1),
        (
            &["ornekler/laravel.log", "b\u{1b}[31m.log"],
            "b␛[31m.log okunamadı",
            1,
        ),
        (
            &["b\u{1b}[31m*.log"],
            "b␛[31m*.log desenine uyan dosya yok",
            1,
        ),
    ] {
        let cikti = veylog(argumanlar);
        assert_eq!(cikti.status.code(), Some(cikis_kodu), "{argumanlar:?}");
        let stderr = metin(&cikti.stderr);
        assert!(stderr.contains(beklenen), "{stderr}");
        assert!(!stderr.contains('\u{1b}'), "{stderr:?}");
    }
}

#[test]
fn karsilastirma_raporu() {
    // Örnek logda 15:00'te yeni sürüm yayına alındı: öncesi ve sonrası
    let cikti = veylog(&["--karsilastir", "15:00", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains("\nKarşılaştırma: 2026-10-24 15:00:00 öncesi ve sonrası\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("\nYeni çıkanlar (yalnızca sonra): 7 (0 güçlü)\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("\nKaybolanlar (yalnızca önce): 10 (0 güçlü)\n"),
        "{stdout}"
    );
    // Yayından iki dakika sonra başlayan hata yeni çıkanlar arasında; dört kayıt tesadüf de olabilir
    assert!(
        stdout.contains(
            "\n     0      4  ERROR      15:02:11  16:58:12  Undefined array key \"kargo_ucreti\"\n                                              kanıt: zayıf, tesadüf olabilir (12 zaman diliminin 3 tanesinde görüldü)\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout.ends_with(
            "\nArtanlar (sonra ≥ 2 kat sık, tesadüf ihtimali < %1): yok\n\nAzalanlar (önce ≥ 2 kat sık, tesadüf ihtimali < %1): yok\n"
        ),
        "{stdout}"
    );

    // JSON: 16:11'de bölünce ödeme zaman aşımı 1'den 5'e çıkıyor
    let cikti = veylog(&["-b", "json", "-k", "16:11", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    let artan = &rapor["comparison"]["increased"];
    assert_eq!(artan["count"], 1);
    assert_eq!(
        (&artan["rows"][0]["before"], &artan["rows"][0]["after"]),
        (&1.into(), &5.into())
    );
}

/// Trafiği öğleden sonra üçte birine inen bir gün: sekiz INFO kalıbı, on iki kat seyrekleşen bir hata,
/// yalnızca sonra görülen iki, yalnızca önce görülen iki hata.
fn azalan_trafik_logu() -> String {
    let bilgiler = [
        "Stok eşitlendi",
        "Sepet kaydedildi",
        "Oturum açıldı",
        "Fatura gönderildi",
        "Kargo etiketi basıldı",
        "Rapor hazırlandı",
        "Önbellek yenilendi",
        "Görsel küçültüldü",
    ];
    let mut kayitlar = Vec::new();
    for dakika in 0..480 {
        let sonra = dakika >= 240;
        let mut yaz = |seviye: &str, mesaj: &str| {
            let (saat, dakika) = (8 + dakika / 60, dakika % 60);
            kayitlar.push(format!(
                "[2026-10-24 {saat:02}:{dakika:02}:00] local.{seviye}: {mesaj}\n"
            ));
        };
        if dakika % if sonra { 15 } else { 5 } == 0 {
            bilgiler.iter().for_each(|mesaj| yaz("INFO", mesaj));
        }
        if dakika % if sonra { 60 } else { 5 } == 2 {
            yaz("ERROR", "Ödeme zaman aşımına uğradı");
        }
        match (sonra, dakika % 30) {
            (true, 7 | 21) => yaz("ERROR", "Kargo ücreti bulunamadı"),
            (true, 9) if dakika == 309 => yaz("WARNING", "Disk neredeyse dolu"),
            (false, 7 | 21) => yaz("ERROR", "Eski şablon eksik"),
            (false, 9) => yaz("ERROR", "Kupon kodu çözülemedi"),
            _ => {}
        }
    }
    kayitlar.concat()
}

#[test]
fn trafik_azalinca_yalnizca_ondan_cok_azalanlar_listelenir() {
    let yol = gecici_dosya("azalan.log", azalan_trafik_logu().as_bytes());
    let dosya = yol.to_str().unwrap();
    let turkce = veylog(&["--karsilastir", "12:00", dosya]);
    let ingilizce = veylog(&["--lang", "en", "--karsilastir", "12:00", dosya]);
    let markdown = veylog(&["-b", "markdown", "--karsilastir", "12:00", dosya]);
    let json = veylog(&["-b", "json", "--karsilastir", "12:00", dosya]);
    fs::remove_file(&yol).ok();

    let stdout = metin(&turkce.stdout);
    for beklenen in [
        "  Kalıpların geneli önce 2,9 kat sık: trafik azalmış. Azalanlar bunun da en az 2 katı azalanlardır.\n",
        "Yeni çıkanlar (yalnızca sonra): 2 (1 güçlü)\n",
        "Kargo ücreti bulunamadı\n                                              kanıt: güçlü (12 zaman diliminin 12 tanesinde görüldü)\n",
        "Disk neredeyse dolu\n                                              kanıt: zayıf, tesadüf olabilir (12 zaman diliminin 1 tanesinde görüldü)\n",
        "Kaybolanlar (yalnızca önce): 2 (1 güçlü)\n",
        "Eski şablon eksik\n                                              kanıt: güçlü (12 zaman diliminin 12 tanesinde görüldü)\n",
        // Kayıtların dörtte üçü zaten önce yazılmış: 12 dilimin 8'i tesadüf de olabilir
        "Kupon kodu çözülemedi\n                                              kanıt: zayıf, tesadüf olabilir (12 zaman diliminin 8 tanesinde görüldü)\n",
        "Artanlar (sonra ≥ 2 kat sık, tesadüf ihtimali < %1): yok\n",
        "Azalanlar (önce ≥ 5,8 kat sık, tesadüf ihtimali < %1): 1 (1 güçlü)\n",
        "    48      4  ERROR      08:02:00  15:02:00  Ödeme zaman aşımına uğradı\n                                              azalış: saatte 12,0 → 1,0 (11,6 kat); kanıtı güçlü\n",
    ] {
        assert!(stdout.contains(beklenen), "{beklenen}\n{stdout}");
    }

    let stdout = metin(&ingilizce.stdout);
    for beklenen in [
        "  Patterns in general were 2.9× as frequent before: there is less traffic now. The decreased ones fell at least 2× beyond that.\n",
        "New (only after): 2 (1 strong)\n",
        " evidence: strong (seen in 12 of 12 time slices)\n",
        " evidence: weak, may be chance (seen in 1 of 12 time slices)\n",
        "Decreased (before ≥ 5.8× as frequent, chance < 1%): 1 (1 strong)\n",
        " decrease: 12.0 → 1.0 per hour (11.6×); strong evidence\n",
    ] {
        assert!(stdout.contains(beklenen), "{beklenen}\n{stdout}");
    }

    let stdout = metin(&markdown.stdout);
    for beklenen in [
        "#### Yeni çıkanlar (yalnızca sonra): 2 (1 güçlü)\n",
        "| 0 | 16 (güçlü) | ERROR |",
        "| 0 | 1 (zayıf) | WARNING |",
        "| 16 (güçlü) | 0 | ERROR |",
        "| 48 (11,6 kat, güçlü) | 4 | ERROR |",
    ] {
        assert!(stdout.contains(beklenen), "{beklenen}\n{stdout}");
    }

    let rapor: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let karsilastirma = &rapor["comparison"];
    assert_eq!(karsilastirma["overall_factor"], 1.0);
    assert_eq!(karsilastirma["overall_is_traffic"], true);
    let azalis = karsilastirma["overall_decrease_factor"].as_f64().unwrap();
    assert!((2.8..2.9).contains(&azalis), "{azalis}");
    assert_eq!(karsilastirma["required_decrease_factor"], 2.0 * azalis);
    let yeni = &karsilastirma["new"];
    assert_eq!((&yeni["count"], &yeni["strong"]), (&2.into(), &1.into()));
    assert_eq!(yeni["slices"], 12);
    let satirlar: Vec<_> = (yeni["rows"].as_array().unwrap().iter())
        .map(|satir| (&satir["confidence"], &satir["slices_seen"]))
        .collect();
    assert_eq!(
        satirlar,
        [(&"strong".into(), &12.into()), (&"weak".into(), &1.into())]
    );
    let azalan = &karsilastirma["decreased"];
    assert_eq!(
        (&azalan["count"], &azalan["strong"]),
        (&1.into(), &1.into())
    );
    let satir = &azalan["rows"][0];
    assert_eq!((&satir["before"], &satir["after"]), (&48.into(), &4.into()));
    assert!(satir["factor"].as_f64().unwrap() < 0.1);
    assert_eq!(satir["confidence"], "strong");
    assert!(satir.get("slices_seen").is_none());
}

/// Sıfır kesintili bir dağıtım: `current` bağlantısı 11:00'de 42'ye çevrildi. Yığın izleri sürümün klasörünü
/// yazar; 42'nin ilk izi 11:20'dedir. Yeniden başlatılmayan kuyruk işçisi 41'den yazmayı sürdürür.
fn surum_logu() -> String {
    let mut log = String::new();
    let mut yaz = |dakika: u32, seviye: &str, mesaj: &str, yer: Option<(u32, &str)>| {
        let (saat, dakika) = (8 + dakika / 60, dakika % 60);
        let bas = format!("[2026-10-24 {saat:02}:{dakika:02}:00] production.{seviye}: {mesaj}");
        let Some((surum, dosya)) = yer else {
            log.push_str(&format!("{bas}\n"));
            return;
        };
        let kok = format!("/srv/magaza/releases/{surum}");
        log.push_str(&format!(
            "{bas} {{\"exception\":\"[object] (RuntimeException(code: 0): {mesaj} at {kok}/app/{dosya}.php:12)\n[stacktrace]\n#0 {kok}/vendor/laravel/framework/x.php(5): App\\\\{dosya}->handle()\n#1 {{main}}\n\"}}\n"
        ));
    };
    for dakika in 0..360 {
        let surum = if dakika < 200 { 41 } else { 42 };
        if dakika % 3 == 0 {
            yaz(dakika, "INFO", "Sepet kaydedildi", None);
        }
        if dakika % 40 == 10 && dakika != 170 {
            yaz(dakika, "ERROR", "Ödeme reddedildi", Some((surum, "Odeme")));
        }
        // Yeni sürümün getirdikleri: biri iz yazmaz ve ilk izden önce başlar
        if dakika >= 185 && dakika % 20 == 5 {
            yaz(dakika, "ERROR", "Kargo ücreti bulunamadı", None);
        }
        if dakika == 200 || dakika == 290 {
            yaz(
                dakika,
                "ERROR",
                "Kupon kodu çözülemedi",
                Some((42, "Kupon")),
            );
        }
        // Yeni sürümle giden
        if dakika < 180 && dakika % 15 == 7 {
            yaz(dakika, "WARNING", "Eski şablon eksik", None);
        }
        // Yalnızca geçişte
        if (181..184).contains(&dakika) {
            yaz(dakika, "WARNING", "Önbellek boşaltılıyor", None);
        }
        if dakika % 150 == 20 {
            yaz(
                dakika,
                "ERROR",
                "Fatura gönderilemedi",
                Some((41, "Fatura")),
            );
        }
    }
    log
}

/// `--karsilastir surum`: log, yığın izlerinde yazan sürüm klasörlerinin değiştiği yerden bölünür.
#[test]
fn surum_degisiminden_bolunur() {
    let yol = gecici_dosya("surum.log", surum_logu().as_bytes());
    let dosya = yol.to_str().unwrap();
    let turkce = veylog(&["--karsilastir", "surum", dosya]);
    let ingilizce = veylog(&["--lang", "en", "--compare", "release", dosya]);
    let markdown = veylog(&["-b", "markdown", "-k", "sürüm", dosya]);
    let html = veylog(&["-b", "html", "--karsilastir", "surum", dosya]);
    let json = veylog(&["-b", "json", "--karsilastir", "surum", dosya]);
    let aniyla = veylog(&["-b", "json", "--karsilastir", "11:20", dosya]);

    let stdout = metin(&turkce.stdout);
    for beklenen in [
        "\nKarşılaştırma: sürüm 41 → 42\n  klasör: /srv/magaza/releases\n  önce  : 08:00:00 → 10:50:00   2 sa 50 dk ",
        // 42'nin ilk izinden önceki yarım saat: 41'in son izi 10:50'dedir
        "\n  arada : 15 kayıt sayılmadı; hangi sürümün yazdığı bilinmiyor\n  sonra : 11:20:00 → ",
        "\n  Eski sürüm yenisinden sonra da yazmış: 41 (1 kayıt, sonuncusu 2026-10-24 13:20:00). Yeniden başlatılmamış bir kuyruk işçisi ya da eski sürümde kalmış bir sunucu olabilir.\n",
        "\nYeni çıkanlar (yalnızca sonra): 3 (1 güçlü)\n",
        "Kargo ücreti bulunamadı\n                                              kanıt: güçlü (11 zaman diliminin 8 tanesinde görüldü; arada 1 kez)\n",
        "     0      0  WARNING    11:01:00  11:03:00  Önbellek boşaltılıyor\n                                              kanıt: zayıf, tesadüf olabilir (yalnızca arada 3 kez)\n",
        "\nKaybolanlar (yalnızca önce): 1 (1 güçlü)\n",
    ] {
        assert!(stdout.contains(beklenen), "{beklenen}\n{stdout}");
    }

    let stdout = metin(&ingilizce.stdout);
    for beklenen in [
        "\nComparison: release 41 → 42\n  folder: /srv/magaza/releases\n  before: 08:00:00 → 10:50:00 ",
        "\n  gap   : 15 records not counted; which release wrote them is not known\n  after : 11:20:00 → ",
        "\n  The old release still wrote after the new one: 41 (1 record, the last at 2026-10-24 13:20:00). A queue worker may not have been restarted, or a server may still run it.\n",
        " evidence: strong (seen in 8 of 11 time slices; 1 time in the gap)\n",
        " evidence: weak, may be chance (only 3 times in the gap)\n",
    ] {
        assert!(stdout.contains(beklenen), "{beklenen}\n{stdout}");
    }

    let stdout = metin(&markdown.stdout);
    for beklenen in [
        "\n### Karşılaştırma: sürüm 41 → 42\n\n- **Klasör:** `/srv/magaza/releases`\n- **Önce:** ",
        "\n- **Arada:** 15 kayıt sayılmadı; hangi sürümün yazdığı bilinmiyor\n- **Sonra:** ",
        "\n\nEski sürüm yenisinden sonra da yazmış: 41 (1 kayıt, ",
        "\n| 0 | 8 (güçlü; arada 1 kez) | ERROR |",
        "\n| 0 | 0 (zayıf; arada 3 kez) | WARNING |",
    ] {
        assert!(stdout.contains(beklenen), "{beklenen}\n{stdout}");
    }

    let stdout = metin(&html.stdout);
    for beklenen in [
        "<h2>Karşılaştırma · 41 → 42</h2>",
        ">Karşılaştırma: sürüm 41 → 42</h2>",
        "<div><dt>Klasör</dt><dd>/srv/magaza/releases</dd></div>",
        "<div><dt>Arada</dt><dd>15 kayıt sayılmadı; hangi sürümün yazdığı bilinmiyor</dd></div>",
        "<p>Eski sürüm yenisinden sonra da yazmış: 41 (1 kayıt, ",
    ] {
        assert!(stdout.contains(beklenen), "{beklenen}\n{stdout}");
    }

    let karsilastirma = |cikti: &Output| -> serde_json::Value {
        let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        rapor["comparison"].clone()
    };
    let surumlu = karsilastirma(&json);
    assert_eq!(
        surumlu["release"],
        serde_json::json!({
            "directory": "/srv/magaza/releases",
            "from": "41",
            "to": "42",
            "uncounted": 15,
            "still_writing": [{"release": "41", "records": 1, "last": "2026-10-24 13:20:00"}],
        })
    );
    assert_eq!(surumlu["point"], "2026-10-24 11:20:00");
    assert_eq!(surumlu["before"]["end"], "2026-10-24 10:50:00");
    let sayilar: Vec<_> = (surumlu["new"]["rows"].as_array().unwrap().iter())
        .map(|satir| (&satir["before"], &satir["uncounted"], &satir["after"]))
        .collect();
    assert_eq!(sayilar.len(), 3);
    assert!(
        sayilar.contains(&(&0.into(), &1.into(), &8.into())),
        "{sayilar:?}"
    );
    assert!(
        sayilar.contains(&(&0.into(), &3.into(), &0.into())),
        "{sayilar:?}"
    );

    // Verilen bir anla karşılaştırmanın alanları değişmedi; iz yazmayan yeni hata ona göre yeni değildir
    let aniyla = karsilastirma(&aniyla);
    assert!(aniyla.get("release").is_none());
    assert!(aniyla["new"]["rows"][0].get("uncounted").is_none());
    assert_eq!(aniyla["new"]["count"], 1);

    // Dosya, boru, parçaları ve arşivi aynı karşılaştırmayı verir; filtreyle ve `--hata-ver` ile de çalışır
    let log = surum_logu();
    let borudan = girdiyle(&["-b", "json", "--karsilastir", "surum", "-"], &log, &[]);
    assert_eq!(karsilastirma(&borudan), surumlu);
    let (bas, son) = log.split_at(log.find("[2026-10-24 11:09:00]").unwrap());
    let parcalar = [
        gecici_dosya("surum-2.log", son.as_bytes()),
        gecici_dosya("surum-1.log", bas.as_bytes()),
    ];
    let yollar: Vec<&str> = parcalar.iter().map(|yol| yol.to_str().unwrap()).collect();
    let parcali = veylog(&[&["-b", "json", "--karsilastir", "surum"], &yollar[..]].concat());
    let (mut parcali, mut tek) = (karsilastirma(&parcali), surumlu.clone());
    for rapor in [&mut parcali, &mut tek] {
        for liste in ["new", "gone", "increased", "decreased"] {
            for satir in rapor[liste]["rows"].as_array_mut().unwrap() {
                satir.as_object_mut().unwrap().remove("files");
            }
        }
    }
    assert_eq!(parcali, tek);
    for (argumanlar, kod) in [
        (&["--hata-ver", "yeni"][..], Some(3)),
        (&["--hata-ver", "artan"], Some(0)),
        (&["--hata-ver", "yeni", "--son", "4sa"], Some(3)),
        // 41'in 42'den önceki kayıtları elendi; işçinin 13:20'deki kaydı yeni bir sürüm değildir
        (&["--hata-ver", "yeni", "--son", "3sa"], Some(0)),
        (&["--hata-ver", "yeni", "--baslangic", "11:10"], Some(0)),
    ] {
        let cikti = veylog(&[argumanlar, &["--karsilastir", "surum", dosya]].concat());
        assert_eq!(cikti.status.code(), kod, "{argumanlar:?}");
    }
    for yol in parcalar.iter().chain([&yol]) {
        fs::remove_file(yol).unwrap();
    }
}

/// Sürüm bulunamazsa rapor yine yazılır, neden yapılmadığı standart hatada söylenir.
#[test]
fn surum_degisimi_yoksa_karsilastirma_yapilmaz() {
    let dosya = "ornekler/laravel.log";
    let cikti = veylog(&["--karsilastir", "surum", "--hata-ver", "yeni", dosya]);
    assert_eq!(cikti.status.code(), Some(0));
    assert_eq!(
        metin(&cikti.stderr),
        "Uyarı: ornekler/laravel.log içinde bir sürüm değişikliği bulunamadı, karşılaştırma yapılmadı: yığın izlerinde bir sürüm klasörü (releases/42/) yazmıyor. Dağıtımın zamanını verebilirsiniz: --karsilastir 15:00.\n"
    );
    assert_eq!(cikti.stdout, veylog(&[dosya]).stdout);

    let cikti = veylog(&["--lang", "en", "-b", "json", "--compare", "release", dosya]);
    assert!(cikti.status.success());
    assert_eq!(
        metin(&cikti.stderr),
        "Warning: no change of release found in ornekler/laravel.log, so nothing was compared: no stack trace names a release folder (releases/42/). You can give the time of the deployment: --compare 15:00.\n"
    );
    let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    assert_eq!(rapor.get("comparison"), Some(&serde_json::Value::Null));

    let log = surum_logu().replace("/releases/41/", "/releases/42/");
    for bicim in ["metin", "markdown", "html", "json"] {
        let cikti = girdiyle(&["-b", bicim, "-k", "surum", "-"], &log, &[]);
        assert!(cikti.status.success());
        let stderr = metin(&cikti.stderr);
        assert!(
            stderr.contains("yığın izlerinde 42 sürümünden önce yazan bir sürüm yok"),
            "{stderr}"
        );
        assert!(!metin(&cikti.stdout).contains("arşılaştırma"), "{bicim}");
    }
    let bos = girdiyle(&["-k", "surum", "-"], "", &[]);
    assert!(bos.status.success());
    assert!(metin(&bos.stderr).contains("bir sürüm klasörü (releases/42/) yazmıyor"));
}

#[test]
fn karsilastirma_noktasi_logun_disindaysa_kullanim_hatasi_verir() {
    let cikti = veylog(&["--karsilastir", "07:00", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    assert!(cikti.stdout.is_empty());
    let stderr = metin(&cikti.stderr);
    assert!(
        stderr.contains(
            "veylog: karşılaştırma noktası 2026-10-24 07:00:00 logun içinde değil: kayıtlar 2026-10-24 08:59:58 ile 2026-10-24 18:31:07 arasında"
        ),
        "{stderr}"
    );

    // Zaman geçersizse dosya okunmadan reddedilir
    let cikti = veylog(&["-k", "25:00", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    let stderr = metin(&cikti.stderr);
    assert!(
        stderr.contains("veylog: -k için geçersiz değer \"25:00\""),
        "{stderr}"
    );
}

#[test]
fn iso_8601_zamanli_log_okunur() {
    let yol = gecici_dosya(
        "iso.log",
        "[2026-10-24T14:03:11.123456+03:00] production.ERROR: Bir hata\n\
         [2026-10-24T14:03:12+03:00] production.INFO: Tamam\n"
            .as_bytes(),
    );
    let cikti = veylog(&[yol.to_str().unwrap()]);
    fs::remove_file(&yol).ok();

    let stdout = metin(&cikti.stdout);
    assert!(cikti.status.success());
    assert!(stdout.contains("Kayıt         : 2"), "{stdout}");
    // Zamanlar tek biçimde; saat dilimi ayrı bir satırda
    assert!(
        stdout.contains(
            "  Zaman aralığı : 2026-10-24 14:03:11 → 2026-10-24 14:03:12\n  Saat dilimi   : +03:00\n"
        ),
        "{stdout}"
    );
}

/// UTC'de yazılmış bir log: üç kayıt, biri yaz saatinden önce (+03:00) yazılmış.
const UTC_LOG: &str = "\
[2026-10-24T09:00:00.000000+00:00] production.ERROR: Kuyruk 1 dolu
[2026-10-24T11:30:00.000000+00:00] production.ERROR: Kuyruk 2 dolu
[2026-10-24T14:45:00+03:00] production.WARNING: Disk doluyor
";

#[test]
fn saat_dilimi_verilirse_zamanlar_ona_cevrilir() {
    let yol = gecici_dosya("utc.log", UTC_LOG.as_bytes());
    let yol = yol.to_str().unwrap();

    // Raporun dilimi logdaki ilk dilim (+00:00); +03:00'daki kayıt ona çevrilir
    let cikti = veylog(&[yol]);
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains(
            "  Zaman aralığı : 2026-10-24 09:00:00 → 2026-10-24 11:45:00\n  Saat dilimi   : +00:00; 1 kayıt +03:00 diliminden çevrildi\n"
        ),
        "{stdout}"
    );

    // --saat-dilimi +03:00: bütün zamanlar bu dilimde; filtre de
    let cikti = veylog(&["--saat-dilimi", "+03:00", "--baslangic", "14:00", yol]);
    let stdout = metin(&cikti.stdout);
    assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
    assert!(
        stdout.contains(
            "  Zaman aralığı : 2026-10-24 14:30:00 → 2026-10-24 14:45:00\n  Saat dilimi   : +03:00 (--saat-dilimi); 1 kayıt +00:00 diliminden çevrildi\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout.contains("Filtre        : 2026-10-24 14:00:00 ve sonrası: 2 kayıt"),
        "{stdout}"
    );
    assert!(
        stdout.contains("14:30:00  14:30:00  Kuyruk <SAYI> dolu"),
        "{stdout}"
    );

    // JSON'da zamanlar raporun diliminde, dilim ayrı bir nesnede
    let cikti = veylog(&["--bicim", "json", "--saat-dilimi", "+03:00", yol]);
    let json = metin(&cikti.stdout);
    assert!(
        json.contains(
            "\"time_range\": {\n    \"oldest\": \"2026-10-24 12:00:00\",\n    \"newest\": \"2026-10-24 14:45:00\"\n  },\n  \"time_zone\": {\n    \"zone\": \"+03:00\",\n    \"source\": \"option\",\n    \"converted_records\": 2,\n    \"converted_from\": [\n      \"+00:00\"\n    ],\n    \"records_without_zone\": 0\n  },"
        ),
        "{json}"
    );

    // Geçersiz dilim bir kullanım hatasıdır
    let cikti = veylog(&["--saat-dilimi", "+3:0", yol]);
    fs::remove_file(yol).ok();
    assert_eq!(cikti.status.code(), Some(2));
    assert!(
        metin(&cikti.stderr).contains("veylog: --saat-dilimi için geçersiz değer \"+3:0\""),
        "{}",
        metin(&cikti.stderr)
    );
}

#[test]
fn son_ve_ani_artis_raporun_saat_diliminde() {
    // UTC'de yazılmış bir log, Türkiye saatiyle (+03:00): en yeni kayıt 22:30Z = 01:30
    let mut satirlar = vec![
        "[2026-10-24T07:00:00+00:00] local.ERROR: Kuyruk 999 dolu".to_string(),
        "[2026-10-24T08:30:00+00:00] local.INFO: Başladı".to_string(),
        "[2026-10-24T08:35:00+00:00] local.ERROR: Kuyruk 1 dolu".to_string(),
    ];
    for numara in 50..56 {
        satirlar.push(format!(
            "[2026-10-24T09:00:{:02}+00:00] local.ERROR: Kuyruk {numara} dolu",
            numara - 50
        ));
    }
    satirlar.push("[2026-10-24T22:30:00+00:00] local.INFO: Bitti".to_string());
    let yol = gecici_dosya("utc-son.log", satirlar.join("\n").as_bytes());
    let yol = yol.to_str().unwrap();

    // Son bir saat: 00:30'dan (+03:00) bu yana; 22:30Z'den değil
    let cikti = veylog(&["--saat-dilimi", "+03:00", "--son", "1sa", yol]);
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains("Filtre        : 2026-10-25 00:30:00 ve sonrası (son 1 sa): 1 kayıt"),
        "{stdout}"
    );

    // Ani artışın ilk kaydı (Kuyruk 50) alt grubunun ilk kaydı değil: yeniden okunur. Yeniden
    // okuma da 11:00'dan (+03:00) sonrasını, yani 08:00Z'den sonrasını sayar.
    let cikti = veylog(&[
        "--saat-dilimi",
        "+03:00",
        "--baslangic",
        "2026-10-24 11:00",
        "--bitis",
        "2026-10-24 13:00",
        "-a",
        "1",
        yol,
    ]);
    fs::remove_file(yol).ok();
    let (stdout, stderr) = (metin(&cikti.stdout), metin(&cikti.stderr));
    assert!(stderr.is_empty(), "{stderr}");
    let (_, artislar) = stdout.split_once("\nAni artışlar").unwrap();
    assert!(artislar.contains("örnek: Kuyruk 50 dolu\n"), "{stdout}");
}

#[test]
fn saat_dilimi_yazilmamis_logda_dilim_satiri_yok() {
    // Laravel'in varsayılan biçimi: saat dilimi yazılmaz, satır da çıkmaz
    let cikti = veylog(&["ornekler/laravel.log"]);
    assert!(!metin(&cikti.stdout).contains("Saat dilimi"));
    let cikti = veylog(&["--bicim", "json", "ornekler/laravel.log"]);
    assert!(metin(&cikti.stdout).contains("\n  \"time_zone\": null,\n"));
    // Verilirse zamanlar olduğu gibi kalır; rapor bunu söyler
    let cikti = veylog(&["--saat-dilimi", "+03:00", "ornekler/laravel.log"]);
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains(
            "  Zaman aralığı : 2026-10-24 08:59:58 → 2026-10-24 18:31:07\n  Saat dilimi   : +03:00 (--saat-dilimi); kayıtlarda saat dilimi yazılı değil, zamanlar logdaki gibi\n"
        ),
        "{stdout}"
    );
}

#[test]
fn ani_artis_raporu() {
    // Örnek logda 10 dakikalık dilimlerle 16:10'daki ödeme zaman aşımları görünür
    let cikti = veylog(&["--ani-artis", "10", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains(
            "\nAni artışlar (WARNING ve üstü, 10 dakikalık 59 dilim, puan > 3,5): 1 (1 güçlü)\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout.contains("artış: 16:10–16:20 arası 6 kayıt; güçlü\n"),
        "{stdout}"
    );

    // Dakika dakika bakınca hiçbir kalıp bir dakikada 6 kayda ulaşmıyor
    let cikti = veylog(&["-a", "1", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.ends_with(
            "\nAni artışlar (WARNING ve üstü, 1 dakikalık 573 dilim, puan > 3,5): yok\n"
        ),
        "{stdout}"
    );

    let cikti = veylog(&["-b", "json", "-a", "10", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    let ani_artislar = &rapor["spikes"];
    assert_eq!(ani_artislar["count"], 1);
    assert_eq!(ani_artislar["rows"][0]["spike"]["peak"]["count"], 6);
}

/// Saatte bir 7 uyarı yazan bir iş ve bir kez patlayan bir hata: artışların hepsi raporda kalır,
/// işinkiler zayıf, hatanınki güçlü yazılır. `--hata-ver` hepsini sayar.
#[test]
fn ani_artislarin_guveni() {
    let mut satirlar = Vec::new();
    for saat in 0..24 {
        for saniye in 0..7 {
            satirlar.push(format!(
                "[2026-10-24 {saat:02}:05:{saniye:02}] local.WARNING: Stok eşitlemesi gecikti"
            ));
        }
    }
    for saniye in 0..9 {
        satirlar.push(format!(
            "[2026-10-24 13:30:{saniye:02}] local.ERROR: Ödeme reddedildi"
        ));
    }
    satirlar.sort();
    let log = satirlar.join("\n");
    let calistir = |secenekler: &[&str]| {
        let secenekler = [&["--ani-artis", "1", "--hepsi"], secenekler, &["-"]].concat();
        girdiyle(&[&["--dil", "tr"], &secenekler[..]].concat(), &log, &[])
    };

    let stdout = metin(&calistir(&[]).stdout);
    for (parca, kac) in [
        ("puan > 3,5): 25 (1 güçlü)\n", 1),
        ("artış: 13:30–13:31 arası 9 kayıt; güçlü\n", 1),
        ("arası 7 kayıt; zayıf (sık yineleniyor)\n", 24),
    ] {
        assert_eq!(stdout.matches(parca).count(), kac, "{parca}\n{stdout}");
    }

    let stdout = metin(&calistir(&["--bicim", "json"]).stdout);
    let rapor: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let artislar = &rapor["spikes"];
    assert_eq!(
        (&artislar["count"], &artislar["strong"]),
        (&25.into(), &1.into())
    );
    let satirlar = artislar["rows"].as_array().unwrap();
    assert_eq!(satirlar[0]["pattern"], "Ödeme reddedildi");
    assert_eq!(satirlar[0]["spike"]["confidence"], "strong");
    assert!(satirlar[0]["spike"]["weak_reason"].is_null());
    for satir in &satirlar[1..] {
        assert_eq!(satir["spike"]["confidence"], "weak");
        assert_eq!(satir["spike"]["weak_reason"], "repeats");
    }

    let stdout = metin(&calistir(&["--bicim", "markdown"]).stdout);
    assert_eq!(stdout.matches(" (güçlü) | ERROR |").count(), 1, "{stdout}");
    assert_eq!(
        stdout.matches(" (zayıf) | WARNING |").count(),
        24,
        "{stdout}"
    );
    let stdout = metin(&calistir(&["--bicim", "html"]).stdout);
    assert_eq!(stdout.matches("; zayıf (sık yineleniyor)</td>").count(), 24);

    let cikti = calistir(&["--hata-ver", "ani-artis"]);
    assert_eq!(cikti.status.code(), Some(3));
    assert!(metin(&cikti.stderr).contains("25 ani artış"));
}

/// Hiçbir dakikası sıçramayan iki sorun: üç saat boyunca üç dakikada bir hata, logun son iki saatinde de iki
/// dakikada bir uyarı. İkisi de süren artış olarak yazılır, ikincisinin bitmediği söylenir. Bir dakikada
/// patlayan üçüncüsü yalnızca sıçramadır.
#[test]
fn suren_artislar() {
    let mut satirlar = Vec::new();
    for dakika in 0..720 {
        let an = format!("2026-10-24 {:02}:{:02}", 8 + dakika / 60, dakika % 60);
        satirlar.push(format!("[{an}:10] local.INFO: Sipariş oluşturuldu"));
        if (360..540).contains(&dakika) && dakika % 3 == 0 {
            satirlar.push(format!(
                "[{an}:20] local.ERROR: Kargo servisi yanıt vermedi"
            ));
        }
        if dakika >= 600 && dakika % 2 == 0 {
            satirlar.push(format!("[{an}:30] local.WARNING: Stok servisi yavaş"));
        }
        if dakika == 200 {
            satirlar.extend(
                (40..52).map(|saniye| format!("[{an}:{saniye}] local.ERROR: Ödeme reddedildi")),
            );
        }
    }
    let log = satirlar.join("\n");
    let calistir = |secenekler: &[&str]| {
        let secenekler = [&["--ani-artis", "1"], secenekler, &["-"]].concat();
        girdiyle(&secenekler, &log, &[])
    };

    let stdout = metin(&calistir(&["--dil", "tr"]).stdout);
    for parca in [
        "puan > 3,5): 3 (3 güçlü)\n",
        "artış: 11:20–11:21 arası 12 kayıt; güçlü\n",
        "artış: 14:00–16:58 arası 178 dilimde 60 kayıt, zirve 14:00–14:01; güçlü (süren artış)\n",
        "artış: 18:00–19:59 arası 119 dilimde 60 kayıt, zirve 18:00–18:01; \
         güçlü (süren artış, logun sonunda hâlâ var)\n",
    ] {
        assert!(stdout.contains(parca), "{parca}\n{stdout}");
    }
    let stdout = metin(&calistir(&["--dil", "en"]).stdout);
    for parca in [
        "peak 14:00–14:01; strong (sustained)\n",
        "peak 18:00–18:01; strong (sustained, still going at the end of the log)\n",
    ] {
        assert!(stdout.contains(parca), "{parca}\n{stdout}");
    }

    let stdout = metin(&calistir(&["--bicim", "json"]).stdout);
    let rapor: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let artislar: Vec<_> = rapor["spikes"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|satir| {
            let artis = &satir["spike"];
            let alan = |ad: &str| artis[ad].as_str().unwrap();
            (
                satir["pattern"].as_str().unwrap(),
                (alan("kind"), artis["ongoing"].as_bool().unwrap()),
                (alan("start"), alan("end")),
                (artis["slices"].as_u64(), artis["records"].as_u64()),
            )
        })
        .collect();
    assert_eq!(
        artislar,
        [
            (
                "Ödeme reddedildi",
                ("jump", false),
                ("2026-10-24 11:20:00", "2026-10-24 11:21:00"),
                (Some(1), Some(12)),
            ),
            (
                "Stok servisi yavaş",
                ("sustained", true),
                ("2026-10-24 18:00:00", "2026-10-24 19:59:00"),
                (Some(119), Some(60)),
            ),
            (
                "Kargo servisi yanıt vermedi",
                ("sustained", false),
                ("2026-10-24 14:00:00", "2026-10-24 16:58:00"),
                (Some(178), Some(60)),
            ),
        ]
    );

    let stdout = metin(&calistir(&["--dil", "tr", "--bicim", "markdown"]).stdout);
    assert_eq!(stdout.matches(" (güçlü, süren) | ").count(), 2, "{stdout}");
    assert_eq!(stdout.matches(" (güçlü) | ").count(), 1, "{stdout}");
    let stdout = metin(&calistir(&["--dil", "tr", "--bicim", "html"]).stdout);
    assert_eq!(stdout.matches("; güçlü (süren artış)</td>").count(), 1);
    assert_eq!(
        stdout
            .matches("; güçlü (süren artış, logun sonunda hâlâ var)</td>")
            .count(),
        1
    );

    let cikti = calistir(&["--dil", "tr", "--hata-ver", "ani-artis"]);
    assert_eq!(cikti.status.code(), Some(3));
    assert!(metin(&cikti.stderr).contains("3 ani artış"));
}

/// İki saatlik bir log: "Kuyruk <SAYI> dolu" on dakikada bir WARNING, 11:00'de 8 WARNING'lik bir
/// artış. Artışın ilk kaydı ("Kuyruk 50 dolu") kalıbın ilk kaydı değil: örneği bulmak için log
/// yeniden okunmalı.
fn kuyruk_artisi() -> String {
    let mut satirlar = Vec::new();
    for dakika in (0..120).step_by(10) {
        let (saat, dakika) = (10 + dakika / 60, dakika % 60);
        satirlar.push(format!(
            "[2026-10-24 {saat}:{dakika:02}:30] local.WARNING: Kuyruk {} dolu",
            saat * 100 + dakika
        ));
    }
    for saniye in 0..8 {
        satirlar.push(format!(
            "[2026-10-24 11:00:{:02}] local.WARNING: Kuyruk {} dolu",
            saniye * 5 + 1,
            50 + saniye
        ));
    }
    satirlar.sort();
    satirlar.join("\n")
}

#[test]
fn ani_artis_ornegi_yeniden_okunarak_bulunur() {
    let log = kuyruk_artisi();
    let beklenen = "örnek: Kuyruk 50 dolu\n";

    // Dosyadan: aynı dosya yeniden okunur
    let yol = gecici_dosya("ani-ornek.log", log.as_bytes());
    let cikti = veylog(&["-a", "1", yol.to_str().unwrap()]);
    fs::remove_file(&yol).ok();
    let stdout = metin(&cikti.stdout);
    assert!(cikti.status.success());
    let (kaliplar, artislar) = stdout.split_once("\nAni artışlar").unwrap();
    assert!(kaliplar.contains("örnek: Kuyruk 1000 dolu\n"), "{stdout}");
    assert!(artislar.contains(beklenen), "{stdout}");

    // Standart girdiden: geçici bir dosyaya kopyalanır, iş bitince geçici dosya kalmaz.
    // Geçici klasör yalnızca bu test için: başka testlerin dosyaları karışmasın.
    let gecici_klasor = std::env::temp_dir().join(format!("veylog-{}-gecici", process::id()));
    fs::create_dir_all(&gecici_klasor).unwrap();
    for (secenekler, ornekli) in [(&["-a", "1", "-"][..], true), (&["-"][..], false)] {
        let mut surec = komut()
            .args(secenekler)
            .env("TMPDIR", &gecici_klasor)
            .env("TMP", &gecici_klasor)
            .env("TEMP", &gecici_klasor)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("veylog çalıştırılamadı");
        surec
            .stdin
            .take()
            .unwrap()
            .write_all(log.as_bytes())
            .unwrap();
        let cikti = surec.wait_with_output().unwrap();
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        assert_eq!(metin(&cikti.stdout).contains(beklenen), ornekli);
        let kalanlar: Vec<_> = fs::read_dir(&gecici_klasor).unwrap().collect();
        assert!(kalanlar.is_empty(), "{kalanlar:?}");
    }
    fs::remove_dir(&gecici_klasor).ok();
}

/// Geçici dosya oluşturulamazsa (geçici klasör yok, disk dolu) standart girdi kopyalanmadan
/// okunur: rapor yine çıkar, yeniden okunamayan örneğin yerine alt grubun örneği yazılır.
#[cfg(unix)]
#[test]
fn gecici_dosya_olusturulamazsa_rapor_yine_cikar() {
    // Geçici klasör bir dosyanın altında: orada hiçbir kullanıcı (root da) dosya oluşturamaz.
    // Var olmadığı varsayılan sabit bir yol (`/olmayan/bir/klasor`) her makinede yok değildir.
    let dosya = gecici_dosya("klasor-degil", b"");
    let gecici_klasor = dosya.join("alt");
    let mut surec = komut()
        .args(["-a", "1", "-"])
        .env("TMPDIR", &gecici_klasor)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("veylog çalıştırılamadı");
    surec
        .stdin
        .take()
        .unwrap()
        .write_all(kuyruk_artisi().as_bytes())
        .unwrap();
    let cikti = surec.wait_with_output().unwrap();
    fs::remove_file(&dosya).ok();
    let (stdout, stderr) = (metin(&cikti.stdout), metin(&cikti.stderr));
    assert!(cikti.status.success(), "{stderr}");
    assert!(
        stderr.starts_with("Uyarı: girdinin geçici kopyası tutulamadı ("),
        "geçici klasör: {}\nstderr: {stderr}\nstdout: {stdout}",
        gecici_klasor.display()
    );
    let (_, artislar) = stdout.split_once("\nAni artışlar").unwrap();
    assert!(artislar.contains("örnek: Kuyruk 1000 dolu\n"), "{stdout}");
}

/// Geçici kopya oluşturulup da yazılamazsa (disk dolu) da rapor çıkar. Disk doluluğu dosya
/// boyu sınırıyla taklit edilir: `ulimit -f 0` ile dosya oluşturulur ama ona yazılamaz;
/// sinyali yok sayılınca sınırı aşan yazma hata verir (`EFBIG`). Standart çıktı bir borudur,
/// sınırdan etkilenmez.
#[cfg(target_os = "linux")]
#[test]
fn gecici_kopya_yazilamazsa_rapor_yine_cikar() {
    let mut surec = Command::new("sh")
        .args([
            "-c",
            "ulimit -f 0 && trap '' XFSZ && exec \"$0\" -a 1 -",
            env!("CARGO_BIN_EXE_veylog"),
        ])
        .env_remove("VEYLOG_LANG")
        .env("VEYLOG_DIL", "tr")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("sh çalıştırılamadı");
    surec
        .stdin
        .take()
        .unwrap()
        .write_all(kuyruk_artisi().as_bytes())
        .unwrap();
    let cikti = surec.wait_with_output().unwrap();
    let (stdout, stderr) = (metin(&cikti.stdout), metin(&cikti.stderr));
    assert!(cikti.status.success(), "{stderr}");
    assert!(
        stderr.starts_with("Uyarı: girdinin geçici kopyası tutulamadı ("),
        "stderr: {stderr}\nstdout: {stdout}"
    );
    let (_, artislar) = stdout.split_once("\nAni artışlar").unwrap();
    assert!(artislar.contains("örnek: Kuyruk 1000 dolu\n"), "{stdout}");
}

#[test]
fn filtreler_raporu_daraltir() {
    let cikti = veylog(&["--seviye", "error", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    // Dosyanın sayıları değişmez; seviyeler ve kalıplar yalnızca filtreye uyanlardan
    assert!(
        stdout.starts_with(
            "ornekler/laravel.log: 205 satır\n  Kayıt         : 59\n  Devam satırı  : 143\n  Yetim satır   : 3\n  Filtre        : ERROR ve üstü: 18 kayıt\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout.contains("\nSeviyeler:\n  CRITICAL     2\n  ERROR       16\n\n"),
        "{stdout}"
    );

    // Zaman aralığı: başlangıç dahil, bitiş hariç; JSON'da çözülmüş sınırlar
    let cikti = veylog(&[
        "-b",
        "json",
        "--baslangic",
        "16:00",
        "--bitis",
        "17:00",
        "ornekler/laravel.log",
    ]);
    assert!(cikti.status.success());
    let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    assert_eq!(rapor["filter"]["since"], "2026-10-24 16:00:00");
    assert_eq!(rapor["filter"]["until"], "2026-10-24 17:00:00");
    assert_eq!(rapor["records"], 59);
    assert_eq!(rapor["time_range"]["oldest"], "2026-10-24 16:02:44");
    assert_eq!(rapor["time_range"]["newest"], "2026-10-24 16:58:12");
}

/// Saati bozuk bir sunucunun tek kaydı `--son`un penceresini kendine çekmez.
#[test]
fn ileri_tarihli_kayit_son_penceresini_cekmez() {
    let kayitlar = "[2026-10-20 10:00:00] a.ERROR: Eski\n\
                    [2031-01-01 00:00:00] a.INFO: Saat bozuk\n\
                    [2026-10-20 11:30:00] a.ERROR: Yeni\n\
                    [2026-10-20 12:00:00] a.ERROR: Yeni\n";
    let yol = gecici_dosya("ileri-tarih.log", kayitlar.as_bytes());
    // Dosyanın tarihi belli olsun: testin çalıştığı günün önemi yok
    let tarih = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_792_497_600);
    (fs::File::options().write(true).open(&yol).unwrap())
        .set_modified(tarih)
        .unwrap();
    let yol = yol.to_str().unwrap();
    for secenek in [["--son", "1sa"], ["--baslangic", "11:00"]] {
        let cikti = veylog(&[secenek[0], secenek[1], yol]);
        let (stdout, stderr) = (metin(&cikti.stdout), metin(&cikti.stderr));
        assert!(
            stdout.contains("2026-10-20 11:00:00 ve sonrası"),
            "{stdout}"
        );
        assert!(stdout.contains("3 kayıt\n"), "{stdout}");
        assert!(
            stderr.contains("ileri tarihli kayıt var (2031-01-01 00:00:00); logun sonu 2026-10-20 12:00:00 sayıldı"),
            "{stderr}"
        );
    }
    // Yalnızca saati yazılmış başlangıç son kayıttan sonraysa önceki günün nasıl isteneceği yazılır
    let cikti = veylog(&["--baslangic", "13:00", yol]);
    let stderr = metin(&cikti.stderr);
    assert!(metin(&cikti.stdout).contains("2026-10-20 13:00:00 ve sonrası: 1 kayıt\n"));
    assert!(
        stderr.contains("--baslangic \"2026-10-19 13:00:00\""),
        "{stderr}"
    );
    // Logun sonu sorulmuyorsa not da yok
    let cikti = veylog(&[yol]);
    assert_eq!(metin(&cikti.stderr), "");
}

#[test]
fn son_standart_girdiden_de_okunur() {
    // `--son` için en yeni kayıt önce bulunur: standart girdi geçici bir dosyaya kopyalanır,
    // iki kez okunur, iş bitince kopya kalmaz
    let gecici_klasor = std::env::temp_dir().join(format!("veylog-{}-son", process::id()));
    fs::create_dir_all(&gecici_klasor).unwrap();
    let mut surec = komut()
        .args(["--son", "30dk", "-a", "1", "-"])
        .env("TMPDIR", &gecici_klasor)
        .env("TMP", &gecici_klasor)
        .env("TEMP", &gecici_klasor)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("veylog çalıştırılamadı");
    surec
        .stdin
        .take()
        .unwrap()
        .write_all(&fs::read("ornekler/laravel.log").unwrap())
        .unwrap();
    let cikti = surec.wait_with_output().unwrap();
    assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains(
            "  Filtre        : 2026-10-24 18:01:07 ve sonrası (son 30 dk): 3 kayıt\n  Zaman aralığı : 2026-10-24 18:12:19 → 2026-10-24 18:31:07\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout
            .contains("\nAni artışlar (WARNING ve üstü, 1 dakikalık 20 dilim, puan > 3,5): yok\n"),
        "{stdout}"
    );
    let kalanlar: Vec<_> = fs::read_dir(&gecici_klasor).unwrap().collect();
    assert!(kalanlar.is_empty(), "{kalanlar:?}");
    fs::remove_dir(&gecici_klasor).ok();
}

#[test]
fn filtre_hatalari_kullanim_hatasidir() {
    for (argumanlar, beklenen) in [
        (
            &[
                "--baslangic",
                "17:00",
                "--bitis",
                "16:00",
                "ornekler/laravel.log",
            ][..],
            "veylog: filtre aralığı boş: başlangıç (2026-10-24 17:00:00) bitişten (2026-10-24 16:00:00) önce olmalı\n",
        ),
        (
            &["--son", "1sa", "--bitis", "16:00", "ornekler/laravel.log"],
            "veylog: --son ile --bitis birlikte kullanılamaz\n",
        ),
        (
            &[
                "--seviye",
                "emergency",
                "-k",
                "15:00",
                "ornekler/laravel.log",
            ],
            "veylog: karşılaştırma için filtreye uyan kayıt yok\n",
        ),
    ] {
        let cikti = veylog(argumanlar);
        assert_eq!(cikti.status.code(), Some(2), "{argumanlar:?}");
        assert!(cikti.stdout.is_empty());
        assert!(
            metin(&cikti.stderr).starts_with(beklenen),
            "{}",
            metin(&cikti.stderr)
        );
    }
    // Filtreye uyan kayıt yoksa rapor yine yazılır
    let cikti = veylog(&["--seviye", "emergency", "-a", "1", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains("  Filtre        : EMERGENCY ve üstü: 0 kayıt\n"),
        "{stdout}"
    );
    assert!(
        stdout.ends_with(
            "\nAni artışlar (WARNING ve üstü, 1 dakikalık dilimler): filtreye uyan kayıt yok\n"
        ),
        "{stdout}"
    );
}

#[test]
fn ani_artis_dilimi_denetlenir() {
    let cikti = veylog(&["--ani-artis", "0", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    assert!(cikti.stdout.is_empty());
    let stderr = metin(&cikti.stderr);
    assert!(
        stderr.contains(
            "veylog: --ani-artis için geçersiz değer \"0\": 1 ile 1440 arasında bir dakika sayısı olmalı"
        ),
        "{stderr}"
    );

    // Log dilim sayısına göre kısaysa hata değil: bölüm bunu söyler, çıkış kodu 0
    let cikti = veylog(&["-a", "120", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.ends_with("olağan seviyeyi ölçmek için en az 10 dilim gerekir\n"),
        "{stdout}"
    );
}

/// Yarım kalmış bir yazmanın bozuk baytlarının ardındaki kayıt önceki kaydın devamı sayılmaz.
#[test]
fn bozuk_baytlarla_baslayan_satirdaki_kayit_okunur() {
    for (ad, bir, iki) in [
        (
            "laravel",
            "[2026-10-20 10:00:00] a.ERROR: Bir",
            "[2026-10-20 10:00:01] a.CRITICAL: İki",
        ),
        (
            "json",
            r#"{"message":"Bir","level_name":"ERROR","datetime":"2026-10-20T10:00:00+00:00"}"#,
            r#"{"message":"İki","level_name":"CRITICAL","datetime":"2026-10-20T10:00:01+00:00"}"#,
        ),
        (
            "java",
            "2026-10-20 10:00:00 ERROR a.B - Bir",
            "2026-10-20 10:00:01 FATAL a.B - İki",
        ),
    ] {
        let log = [bir.as_bytes(), b"\n\xff\xc3\0", iki.as_bytes(), b"\n"].concat();
        let yol = gecici_dosya(&format!("bozuk-bas-{ad}.log"), &log);
        let cikti = veylog(&[yol.to_str().unwrap()]);
        let (stdout, stderr) = (metin(&cikti.stdout), metin(&cikti.stderr));
        assert!(
            stdout.contains("CRITICAL     1\n") && stdout.contains("ERROR        1\n"),
            "{stdout}"
        );
        assert!(stderr.contains("UTF-8"), "{stderr}");
    }
}

#[test]
fn json_satirlari_ve_windows_yollari() {
    // ornekler/karisik.log: Windows'ta (Herd) çalışan bir uygulamanın logu. 10:00'a kadar
    // Laravel'in metin biçiminde, sonra Monolog'un JSON biçiminde yazılmış.
    let cikti = veylog(&["--hepsi", "ornekler/karisik.log"]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    assert!(stdout.contains("  Kayıt         : 21\n"), "{stdout}");
    // Windows yolu: köke göre ve ayracı / olarak
    assert!(
        stdout.contains(
            "konum: database/migrations/2026_10_25_090000_create_kuponlar_table.php:11, up() (QueryException)\n"
        ),
        "{stdout}"
    );
    // Aynı hata biri metin, biri JSON biçiminde iki kez yazıldı: tek satırda birleşir. JSON'un
    // yığın izinde çağrılar yok; satırın fonksiyonu metin kaydının yığın izinden öğrenilir.
    assert!(
        stdout.contains(
            "     2  ERROR      09:20:11  10:15:30  Undefined array key \"kargo_ucreti\"\n                                       kullanıcı: 2\n                                       konum: app/Services/SepetHesaplayici.php:10, kargoUcreti() (ErrorException)\n"
        ),
        "{stdout}"
    );
    // JSON kaydının çok satırlı mesajının ilk satırı
    assert!(
        stdout.contains("     1  NOTICE     11:30:00  11:30:00  Kupon \"YAZ25\" süresi doldu:\n"),
        "{stdout}"
    );

    let cikti = veylog(&["-b", "json", "--hepsi", "ornekler/karisik.log"]);
    let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    let curl = rapor["patterns"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|satir| satir["pattern"].as_str().unwrap().starts_with("cURL"))
        .unwrap();
    assert_eq!(curl["count"], 3);
    assert_eq!(
        curl["exception"],
        serde_json::json!({
            "class": r"Illuminate\Http\Client\ConnectionException",
            "file": "app/Services/OdemeServisi.php",
            "line": 22,
            "method": null,
            "previous": {
                "values": [{
                    "exceptions": [{
                        "class": r"GuzzleHttp\Exception\ConnectException",
                        "file": "vendor/laravel/framework/src/Illuminate/Http/Client/Factory.php",
                        "line": 307
                    }],
                    "skipped": 0,
                    "count": 3
                }],
                "others": 0,
                "unlisted_records": 0
            }
        })
    );
}

#[test]
fn view_hatalari_middleware_ve_kok() {
    // ornekler/karisik.log'un 09:48–09:58 arası: bir yönetim paneline gelen istekler. Hepsi
    // `YoneticiMi` middleware'inden geçiyor.
    let cikti = veylog(&["--hepsi", "ornekler/karisik.log"]);
    let stdout = metin(&cikti.stdout);
    // View hatasının konumu şablon; şablonun yolu kalıpta maskelenir
    assert!(
        stdout.contains(
            "     2  ERROR      09:48:21  09:49:05  Route [panel.kampanya.olustur] not defined. (View: <YOL>)\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout.contains("konum: resources/views/panel/kampanyalar.blade.php (ViewException)\n"),
        "{stdout}"
    );
    // İç içe şablonda hatanın oluştuğu şablon
    assert!(
        stdout.contains("konum: resources/views/partials/urun-karti.blade.php (ViewException)\n"),
        "{stdout}"
    );
    // Tanımsız denetleyici metodu: yığın izindeki tek uygulama satırı middleware'in
    // `return $next($request);` satırı, o hatanın yeri değil
    assert!(
        stdout.contains(
            "  Call to undefined method App\\Http\\Controllers\\KampanyaController::duzenle()\n                                       konum: uygulama kodunda bulunamadı (Error)\n"
        ),
        "{stdout}"
    );
    // Yığın izi olmayan ölümcül hata: kök logun başka kayıtlarından bulunur
    assert!(
        stdout.contains("konum: app/Http/Controllers/RaporController.php:5 (FatalError)\n"),
        "{stdout}"
    );

    // JSON'da şablonun satırı yok: null
    let cikti = veylog(&["-b", "json", "--hepsi", "ornekler/karisik.log"]);
    let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    let route = rapor["patterns"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|satir| satir["pattern"].as_str().unwrap().starts_with("Route"))
        .unwrap();
    assert_eq!(
        route["exception"],
        serde_json::json!({
            "class": r"Illuminate\View\ViewException",
            "file": "resources/views/panel/kampanyalar.blade.php",
            "line": null,
            "method": null,
            "previous": {
                "values": [{
                    "exceptions": [{
                        "class": r"Symfony\Component\Routing\Exception\RouteNotFoundException",
                        "file": "vendor/laravel/framework/src/Illuminate/Routing/UrlGenerator.php",
                        "line": 542
                    }],
                    "skipped": 0,
                    "count": 2
                }],
                "others": 0,
                "unlisted_records": 0
            }
        })
    );

    // Markdown'da da satırsız
    let cikti = veylog(&["-b", "markdown", "--hepsi", "ornekler/karisik.log"]);
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains(
            "| `resources/views/panel/kampanyalar.blade.php` `ViewException` — *önceki istisna:* `RouteNotFoundException (UrlGenerator.php:542)` |\n"
        ),
        "{stdout}"
    );
}

/// Aynı hata iki yolla loglanmış: `Log::error($e)` (PHP'nin istisna metni) ve `report($e)`
/// (bağlamdaki istisna). İkisi tek satırda birleşmeli. İkincinin yollarında vendor yok: proje
/// kökü birincinin yığın izinden bulunur.
const IKI_YOLLA_LOGLANAN: &str = r#"[2026-10-27 14:03:11] production.ERROR: RuntimeException: Ödeme alınamadı: sipariş 1047 in /var/www/magaza/app/Services/OdemeServisi.php:64
Stack trace:
#0 /var/www/magaza/app/Http/Controllers/OdemeController.php(31): App\Services\OdemeServisi->tahsilEt()
#1 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/Controller.php(54): App\Http\Controllers\OdemeController->odeme()
#2 /var/www/magaza/public/index.php(17): Illuminate\Foundation\Application->handleRequest()
#3 {main}  
[2026-10-27 14:05:40] production.ERROR: Ödeme alınamadı: sipariş 1052 {"exception":"[object] (RuntimeException(code: 0): Ödeme alınamadı: sipariş 1052 at /var/www/magaza/app/Services/OdemeServisi.php:64)
[stacktrace]
#0 /var/www/magaza/app/Http/Controllers/OdemeController.php(31): App\\Services\\OdemeServisi->tahsilEt()
#1 {main}
"} 
"#;

#[test]
fn istisna_metni_baglamdaki_istisnayla_birlesir() {
    let yol = gecici_dosya("istisna-metni.log", IKI_YOLLA_LOGLANAN.as_bytes());
    let cikti = veylog(&["--hepsi", yol.to_str().unwrap()]);
    let json = veylog(&["-b", "json", yol.to_str().unwrap()]);
    fs::remove_file(&yol).ok();
    let stdout = metin(&cikti.stdout);
    assert!(cikti.status.success());
    assert!(cikti.stderr.is_empty(), "{}", metin(&cikti.stderr));
    assert!(
        stdout.ends_with(
            "  adet  seviye     ilk       son       kalıp\n     2  ERROR      14:03:11  14:05:40  Ödeme alınamadı: sipariş <SAYI>\n                                       örnek: Ödeme alınamadı: sipariş 1047\n                                       konum: app/Services/OdemeServisi.php:64, tahsilEt() (RuntimeException)\n"
        ),
        "{stdout}"
    );
    let rapor: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let satir = &rapor["patterns"]["rows"][0];
    assert_eq!(satir["count"], 2);
    assert_eq!(satir["exception"]["class"], "RuntimeException");
    assert_eq!(satir["exception"]["file"], "app/Services/OdemeServisi.php");
    assert_eq!(satir["exception"]["line"], 64);
}

/// Bir dağıtımı aşan log. Dağıtımdan sonra `SiparisServisi.php`'nin başına dört satır
/// eklenmiş: aynı iki hata başka satırlarda. Biri `DB::transaction()`'a verilen bir closure'da.
/// Bir JSON kanalı da hatalardan birini yığın izi olmadan yazıyor.
fn dagitim_logu() -> String {
    let kayitlar = |saat: &str, kayma: u32| {
        format!(
            r#"[2026-10-27 {saat}:00] production.ERROR: Sipariş işlenemedi {{"exception":"[object] (RuntimeException(code: 0): Sipariş işlenemedi at /var/www/magaza/app/Services/SiparisServisi.php:{closure_ici})
[stacktrace]
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Concerns/ManagesTransactions.php(35): App\\Services\\SiparisServisi->App\\Services\\{{closure}}()
#1 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Support/Facades/Facade.php(364): Illuminate\\Database\\DatabaseManager->__call()
#2 /var/www/magaza/app/Services/SiparisServisi.php({closure_tanimi}): Illuminate\\Support\\Facades\\Facade::__callStatic()
#3 /var/www/magaza/app/Http/Controllers/SiparisController.php(11): App\\Services\\SiparisServisi->olustur()
#4 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/ControllerDispatcher.php(46): App\\Http\\Controllers\\SiparisController->olustur()
#5 {{main}}
"}}
[2026-10-27 {saat}:05] production.ERROR: Undefined array key "kargo_ucreti" {{"exception":"[object] (ErrorException(code: 0): Undefined array key \"kargo_ucreti\" at /var/www/magaza/app/Services/SiparisServisi.php:{kargo})
[stacktrace]
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Foundation/Bootstrap/HandleExceptions.php(265): Illuminate\\Foundation\\Bootstrap\\HandleExceptions->handleError()
#1 /var/www/magaza/app/Services/SiparisServisi.php({kargo}): Illuminate\\Foundation\\Bootstrap\\HandleExceptions->Illuminate\\Foundation\\Bootstrap\\{{closure}}()
#2 /var/www/magaza/app/Http/Controllers/SiparisController.php(23): App\\Services\\SiparisServisi->kargoUcreti()
#3 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/ControllerDispatcher.php(46): App\\Http\\Controllers\\SiparisController->kargo()
#4 {{main}}
"}}
"#,
            closure_ici = 15 + kayma,
            closure_tanimi = 12 + kayma,
            kargo = 34 + kayma,
        )
    };
    let json = r#"{"message":"Undefined array key \"kargo_ucreti\"","context":{"exception":{"class":"ErrorException","message":"Undefined array key \"kargo_ucreti\"","code":0,"file":"/var/www/magaza/app/Services/SiparisServisi.php:38"}},"level":400,"level_name":"ERROR","channel":"production","datetime":"2026-10-27T11:00:10.000000+00:00","extra":{}}"#;
    format!("{}{}{json}\n", kayitlar("10:00", 0), kayitlar("11:00", 4))
}

#[test]
fn satirlar_kaysa_da_hata_ayni_kalir() {
    let yol = gecici_dosya("dagitim.log", dagitim_logu().as_bytes());
    let dosya = yol.to_str().unwrap();
    let metot = veylog(&["--hepsi", "--karsilastir", "10:30", dosya]);
    let satir = veylog(&[
        "--hepsi",
        "--karsilastir",
        "10:30",
        "--konum",
        "satir",
        dosya,
    ]);
    let json = veylog(&["-b", "json", dosya]);
    let gecersiz = veylog(&["--konum", "dosya", dosya]);
    fs::remove_file(&yol).ok();

    // Varsayılan: konum fonksiyonla belirlenir. Dağıtımdan önceki ve sonraki kayıtlar aynı
    // hatadır; gösterilen satır en yeni kaydınki. JSON kaydının fonksiyonu metin kayıtlarının
    // yığın izinden bulunur.
    assert!(metot.status.success());
    let stdout = metin(&metot.stdout);
    assert!(stdout.contains("→ parmak iziyle 2 grup\n"), "{stdout}");
    assert!(
        stdout.contains(
            "     3  ERROR      10:00:05  11:00:10  Undefined array key \"kargo_ucreti\"\n                                       konum: app/Services/SiparisServisi.php:38, kargoUcreti() (ErrorException)\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout.contains(
            "     2  ERROR      10:00:00  11:00:00  Sipariş işlenemedi\n                                       konum: app/Services/SiparisServisi.php:19, {closure:olustur()} (RuntimeException)\n"
        ),
        "{stdout}"
    );
    assert!(
        stdout
            .contains("Yeni çıkanlar (yalnızca sonra): yok\n\nKaybolanlar (yalnızca önce): yok\n"),
        "{stdout}"
    );

    // `--konum satir`: dosya ve satır. Her hata dağıtımdan sonra yeniymiş gibi görünür.
    assert!(satir.status.success());
    let stdout = metin(&satir.stdout);
    assert!(stdout.contains("→ parmak iziyle 4 grup\n"), "{stdout}");
    assert!(
        stdout.contains("Yeni çıkanlar (yalnızca sonra): 2 (0 güçlü)\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Kaybolanlar (yalnızca önce): 2 (0 güçlü)\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("konum: app/Services/SiparisServisi.php:15 (RuntimeException)\n"),
        "{stdout}"
    );

    let rapor: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(rapor["patterns"]["location"], "method");
    let kargo = &rapor["patterns"]["rows"][0];
    assert_eq!(kargo["count"], 3);
    assert_eq!(
        kargo["exception"],
        serde_json::json!({
            "class": "ErrorException",
            "file": "app/Services/SiparisServisi.php",
            "line": 38,
            "method": r"App\Services\SiparisServisi->kargoUcreti"
        })
    );
    assert_eq!(
        rapor["patterns"]["rows"][1]["exception"]["method"],
        r"App\Services\SiparisServisi->{closure:olustur()}"
    );

    assert_eq!(gecersiz.status.code(), Some(2));
    assert!(gecersiz.stdout.is_empty());
    assert!(
        metin(&gecersiz.stderr).contains(
            "veylog: --konum için geçersiz değer \"dosya\": şunlardan biri olmalı: metot, satir"
        ),
        "{}",
        metin(&gecersiz.stderr)
    );
}

/// `kuyruk_artisi`nin başka bir satır ve zaman biçiminde yazılmış hali:
/// `24.10.2026 10:00:30 [WARNING] Kuyruk 1000 dolu`
fn ozel_bicimde(log: &str) -> String {
    log.lines()
        .map(|satir| {
            let (zaman, kalan) = satir[1..].split_once("] local.").unwrap();
            let (seviye, mesaj) = kalan.split_once(": ").unwrap();
            let (tarih, saat) = zaman.split_once(' ').unwrap();
            let parcalar: Vec<&str> = tarih.split('-').collect();
            format!(
                "{}.{}.{} {saat} [{seviye}] {mesaj}",
                parcalar[2], parcalar[1], parcalar[0]
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Uyarıdaki seçenek satırı, programın argümanlarına bölünmüş.
fn onerilen_secenekler(uyari: &str) -> Vec<String> {
    let satir = (uyari.lines())
        .find_map(|satir| satir.strip_prefix("  --"))
        .unwrap_or_else(|| panic!("öneri yok: {uyari}"));
    let mut secenekler = Vec::new();
    for (sira, parca) in format!("--{satir}").split('"').enumerate() {
        match sira % 2 {
            1 => secenekler.push(parca.to_string()),
            _ => secenekler.extend(parca.split_whitespace().map(str::to_string)),
        }
    }
    secenekler
}

/// Bilinmeyen bir biçimde yazılmış logun satırlarından seçenekler çıkarılır. Onlarla log, Laravel'in
/// biçiminde yazılmış gibi okunur.
#[test]
fn taninmayan_bicime_secenek_onerilir() {
    let log = kuyruk_artisi();
    let laravel = gecici_dosya("onerisiz.log", log.as_bytes());
    let yol = gecici_dosya("onerili.log", ozel_bicimde(&log).as_bytes());
    let yol_metni = yol.to_str().unwrap();
    let adet = log.lines().count();

    let cikti = veylog(&[yol_metni]);
    assert!(cikti.status.success());
    let uyari = metin(&cikti.stderr);
    assert_eq!(
        uyari,
        format!(
            "Uyarı: {yol_metni} içinde tanınan bir biçimde kayıt yok. Şu seçenekler okuyor (denenen {adet} satırda {adet} kayıt):\n  --desen \"%datetime% [%level_name%] %message%\" --zaman-bicimi \"j.n.Y G:i:s\"\n"
        )
    );
    // Öneri yalnızca uyarıdadır: rapor değişmez
    assert!(metin(&cikti.stdout).contains("  Kayıt         : 0\n"));

    let secenekler = onerilen_secenekler(&uyari);
    let mut argumanlar: Vec<&str> = secenekler.iter().map(String::as_str).collect();
    argumanlar.push(yol_metni);
    let cikti = veylog(&argumanlar);
    assert!(cikti.stderr.is_empty(), "{}", metin(&cikti.stderr));
    assert_eq!(adsiz(&cikti), adsiz(&veylog(&[laravel.to_str().unwrap()])));

    // İngilizce öneri İngilizce seçeneklerle
    let cikti = veylog(&["--lang", "en", yol_metni]);
    let uyari = metin(&cikti.stderr);
    assert!(
        uyari.contains(&format!(
            "has no records in a known format. These options read it ({adet} records in the {adet} lines tried):\n  --pattern \"%datetime% [%level_name%] %message%\" --time-format \"j.n.Y G:i:s\"\n"
        )),
        "{uyari}"
    );

    // Borudan gelen log ikinci kez okunamaz
    let cikti = girdiyle(&["-"], &ozel_bicimde(&log), &[]);
    assert!(metin(&cikti.stderr).contains("--desen ile tanıtılabilir"));

    // Aynı biçimdeki ikinci dosyada öneri yinelenmez; tanınan dosyada hiç yoktur
    let ikinci = gecici_dosya("onerili-2.log", ozel_bicimde(&log).as_bytes());
    let ikinci_metni = ikinci.to_str().unwrap();
    let cikti = veylog(&[yol_metni, laravel.to_str().unwrap(), ikinci_metni]);
    let uyari = metin(&cikti.stderr);
    assert_eq!(uyari.matches("--desen").count(), 1, "{uyari}");
    assert!(
        uyari.contains(&format!(
            "{ikinci_metni} içinde tanınan bir biçimde kayıt yok; onu da yukarıdaki seçenekler okuyor ({adet} satırda {adet} kayıt).\n"
        )),
        "{uyari}"
    );
    for yol in [&yol, &ikinci, &laravel] {
        fs::remove_file(yol).ok();
    }
}

/// Önerinin emin olmadığı her şey altında yazar.
#[test]
fn onerinin_belirsizlikleri_soylenir() {
    let mut log = String::new();
    for saat in 10..22 {
        log += &format!("05/06/2026 {saat}:03:11 Worker {saat} started\n");
        if saat % 3 == 0 {
            log += &format!("<7> 2026-06-05T{saat}:03:12Z other program\n");
        }
    }
    let yol = gecici_dosya("belirsiz.log", log.as_bytes());
    // Dosyanın tarihi ikisinden de uzak: gün ile ayı o da ayırmaz
    let sonra = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_830_000_000);
    let dosya = fs::File::options().write(true).open(&yol).unwrap();
    dosya.set_modified(sonra).unwrap();
    drop(dosya);
    let yol_metni = yol.to_str().unwrap();
    for (dil, beklenen) in [
        (
            "tr",
            [
                "Şu seçenekler okuyor (denenen 16 satırda 12 kayıt):\n  --desen \"%datetime% %message%\" --zaman-bicimi \"d/m/Y G:i:s\"\n",
                "  Günün mü ayın mı önce yazıldığı satırlardan anlaşılmıyor. Tarihler yanlış çıkarsa: --zaman-bicimi \"m/d/Y G:i:s\"\n",
                "  Zaman yazan 4 satır daha var; onlar bir önceki kaydın devamı sayılır.\n",
                "  Her satırda bulunan, okunabilir bir seviye yok: kayıtların hepsi INFO sayılır.\n",
            ],
        ),
        (
            "en",
            [
                "These options read it (12 records in the 16 lines tried):\n  --pattern \"%datetime% %message%\" --time-format \"d/m/Y G:i:s\"\n",
                "  The lines do not tell whether the day or the month comes first. If the dates turn out wrong: --time-format \"m/d/Y G:i:s\"\n",
                "  4 more lines contain a time; they count as continuation lines.\n",
                "  There is no readable level that every line has: all records count as INFO.\n",
            ],
        ),
    ] {
        let uyari = metin(&veylog(&["--lang", dil, yol_metni]).stderr);
        assert!(uyari.ends_with(&beklenen.concat()), "{uyari}");
        if dil == "en" {
            let adsiz = uyari.replace(yol_metni, "");
            assert_eq!(turkce_kalintilar(&adsiz), Vec::<String>::new(), "{uyari}");
        }
    }
    fs::remove_file(&yol).ok();
}

/// Raporun dosya adı dışındaki kısmı.
fn adsiz(cikti: &Output) -> String {
    let stdout = metin(&cikti.stdout);
    stdout.split_once(": ").unwrap().1.to_string()
}

#[test]
fn desen_ve_zaman_bicimiyle_okunur() {
    let laravel = gecici_dosya("laravel-bicimi.log", kuyruk_artisi().as_bytes());
    let ozel_log = ozel_bicimde(&kuyruk_artisi());
    assert!(ozel_log.starts_with("24.10.2026 10:00:30 [WARNING] Kuyruk 1000 dolu\n"));
    let ozel = gecici_dosya("ozel-bicim.log", ozel_log.as_bytes());
    // Ön tarama (`--son`) ve yeniden okuma (ani artışın örneği) da aynı biçimle okumalı
    let ortak = ["-a", "1", "--son", "1sa"];
    let beklenen = veylog(&[&ortak[..], &[laravel.to_str().unwrap()]].concat());
    assert!(adsiz(&beklenen).contains("örnek: Kuyruk 50 dolu\n"));
    for desen in [
        "%datetime% [%level_name%] %message%",
        r"(?P<zaman>\S+ \S+) \[(?P<seviye>\w+)\] (?P<mesaj>.*)",
    ] {
        let cikti = veylog(
            &[
                &["--desen", desen, "--zaman-bicimi", "d.m.Y H:i:s"][..],
                &ortak,
                &[ozel.to_str().unwrap()],
            ]
            .concat(),
        );
        assert!(cikti.status.success(), "{desen}");
        assert!(cikti.stderr.is_empty(), "{desen}: {}", metin(&cikti.stderr));
        assert_eq!(adsiz(&cikti), adsiz(&beklenen), "{desen}");
    }

    // Standart girdiden: girdi geçici bir kopyadan iki kez okunur, ikisi de desenle
    let gecici_klasor = std::env::temp_dir().join(format!("veylog-{}-desen", process::id()));
    fs::create_dir_all(&gecici_klasor).unwrap();
    let mut surec = komut()
        .args(["--desen", "%datetime% [%level_name%] %message%"])
        .args(["--zaman-biçimi", "d.m.Y H:i:s"])
        .args(ortak)
        .arg("-")
        .env("TMPDIR", &gecici_klasor)
        .env("TMP", &gecici_klasor)
        .env("TEMP", &gecici_klasor)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("veylog çalıştırılamadı");
    surec
        .stdin
        .take()
        .unwrap()
        .write_all(ozel_log.as_bytes())
        .unwrap();
    let cikti = surec.wait_with_output().unwrap();
    assert!(cikti.stderr.is_empty(), "{}", metin(&cikti.stderr));
    assert_eq!(adsiz(&cikti), adsiz(&beklenen));
    fs::remove_dir_all(&gecici_klasor).ok();
    fs::remove_file(&laravel).ok();
    fs::remove_file(&ozel).ok();
}

#[test]
fn desen_ve_zaman_bicimi_hatalari_kullanim_hatasidir() {
    for (secenekler, beklenen) in [
        (
            &["--desen", "(?P<zaman>x"][..],
            "veylog: --desen için geçersiz değer \"(?P<zaman>x\": düzenli ifade derlenemedi: unclosed group\n",
        ),
        (
            &["--desen", r"(?P<zaman>\S+) (?P<msj>.*)"][..],
            "veylog: --desen için geçersiz değer \"(?P<zaman>\\S+) (?P<msj>.*)\": \"msj\" grubu bilinmiyor; kullanılabilenler: zaman, seviye, mesaj, baglam, kanal\n",
        ),
        (
            &["--desen", r"(?P<zaman>\S+ \S+)"][..],
            "veylog: --desen için geçersiz değer \"(?P<zaman>\\S+ \\S+)\": (?P<mesaj>...) grubu yok; zaman ve mesaj grupları gerekli\n",
        ),
        (
            &["--desen", "[%level_name%] %message%"][..],
            "veylog: --desen için geçersiz değer \"[%level_name%] %message%\": %datetime% yok; zaman gerekli\n",
        ),
        (
            &["--zaman-bicimi", "H:i"][..],
            "veylog: --zaman-bicimi için geçersiz değer \"H:i\": zaman biçiminde yıl, ay ve gün yok; yıl (Y), ay (m), gün (d), saat (H) ve dakika (i) gerekir, ya da Unix zamanı (U)\n",
        ),
        (
            &["--zaman-biçimi", "Y-m-d h:i"][..],
            "veylog: --zaman-biçimi için geçersiz değer \"Y-m-d h:i\": 12 saatlik saat (h, g) öğleden önce/sonra işareti (A ya da a) olmadan okunamaz\n",
        ),
        (
            &["--desn", "x"][..],
            "veylog: bilinmeyen seçenek: --desn (bunu mu demek istediniz: --desen)\n",
        ),
    ] {
        let cikti = veylog(&[secenekler, &["ornekler/laravel.log"]].concat());
        assert_eq!(cikti.status.code(), Some(2), "{secenekler:?}");
        assert!(cikti.stdout.is_empty());
        let stderr = metin(&cikti.stderr);
        assert!(stderr.starts_with(beklenen), "{secenekler:?}: {stderr}");
    }
}

#[test]
fn kayitsiz_logda_filtre_sinirlari_1970_olmaz() {
    // Boş bir logda (döndürmeden hemen sonra) sona göre verilen sınırlar çözülemez: 1970'e
    // göre bir tarih yazılmaz, aralık boş sayılmaz
    let bos = gecici_dosya("bos-filtreli.log", b"");
    let yol = bos.to_str().unwrap();
    for (secenekler, filtre) in [
        (
            &["--son", "1sa"][..],
            "  Filtre        : son 1 sa: 0 kayıt\n",
        ),
        (
            &["--baslangic", "2026-10-24", "--bitis", "18:00"],
            "  Filtre        : 2026-10-24 00:00:00 ve sonrası: 0 kayıt\n",
        ),
        (
            &["--seviye", "error", "--baslangic", "15:00"],
            "  Filtre        : ERROR ve üstü: 0 kayıt\n",
        ),
        // Çözülen hiçbir sınır yok: yalnızca kayıt sayısı
        (&["--baslangic", "15:00"], "  Filtre        : 0 kayıt\n"),
    ] {
        let cikti = veylog(&[secenekler, &[yol]].concat());
        // Dosya adındaki süreç numarası da 1970 olabilir
        let stdout = metin(&cikti.stdout).replace(yol, "bos.log");
        assert!(
            cikti.status.success(),
            "{secenekler:?}: {}",
            metin(&cikti.stderr)
        );
        assert!(stdout.contains(filtre), "{secenekler:?}: {stdout}");
        assert!(
            !stdout.contains("1969") && !stdout.contains("1970"),
            "{stdout}"
        );
    }
    let cikti = veylog(&["-b", "json", "--son", "1sa", yol]);
    let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    assert_eq!(json["filter"]["since"], serde_json::Value::Null);
    assert_eq!(json["filter"]["last_seconds"], 3600);
    fs::remove_file(&bos).ok();
}

#[test]
fn kayit_bulunamazsa_uyarilir() {
    let yol = gecici_dosya("bicimsiz.log", ozel_bicimde(&kuyruk_artisi()).as_bytes());
    let duz = gecici_dosya("duz-metin.log", "düz metin\n".repeat(20).as_bytes());
    for (yol, secenekler, uyari) in [
        (
            &duz,
            &[][..],
            "içinde tanınan bir biçimde kayıt yok; log başka bir biçimdeyse --desen ile tanıtılabilir.\n",
        ),
        (
            &yol,
            &["--desen", "%datetime% <%level_name%> %message%"][..],
            "içinde --desen'e uyan satır yok; hiçbir kayıt okunmadı.\n",
        ),
        (
            &yol,
            &["--zaman-bicimi", "Y.m.d H:i:s"][..],
            "içinde zamanı --zaman-bicimi'ne uyan kayıt yok; hiçbir kayıt okunmadı.\n",
        ),
    ] {
        let yol_metni = yol.to_str().unwrap();
        let cikti = veylog(&[secenekler, &[yol_metni]].concat());
        assert!(cikti.status.success(), "{secenekler:?}");
        assert_eq!(
            metin(&cikti.stderr),
            format!("Uyarı: {yol_metni} {uyari}"),
            "{secenekler:?}"
        );
        assert!(metin(&cikti.stdout).contains("  Kayıt         : 0\n"));
    }
    fs::remove_file(&yol).ok();
    fs::remove_file(&duz).ok();
    // Boş dosyada uyarı yok
    let bos = gecici_dosya("bos-uyarisiz.log", b"");
    let cikti = veylog(&[bos.to_str().unwrap()]);
    fs::remove_file(&bos).ok();
    assert!(cikti.stderr.is_empty(), "{}", metin(&cikti.stderr));
}

/// Açılamayan bir yolla sıkıştırılmış dosyada sorun logun biçimi değildir: ne yapılacağı söylenir,
/// `--desen` önerilmez. Çıkış kodu ve rapor değişmez.
#[test]
fn duz_metin_olmayan_dosyada_ne_yapilacagi_soylenir() {
    let dosya = gecici_dosya("tur.log.7z", b"7z\xbc\xaf\x27\x1c\n\xfe");
    let cikti = veylog(&[dosya.to_str().unwrap()]);
    assert!(cikti.status.success());
    let hata = metin(&cikti.stderr);
    assert!(hata.contains("7z x -so"), "{hata}");
    assert_eq!(hata.lines().count(), 1, "{hata}");
    fs::remove_file(dosya).unwrap();
    // Aynı baytlarla başlamayan bir dosyada uyarı eskisi gibi
    let dosya = gecici_dosya("tur-bozuk.log", b"\x1f\xff\n");
    let hata = metin(&veylog(&[dosya.to_str().unwrap()]).stderr);
    assert_eq!(hata.lines().count(), 2, "{hata}");
    fs::remove_file(dosya).unwrap();
}

/// Docker'ın, Kubernetes'in ve `docker compose`un sardığı bir Laravel logunun raporu, sarılmamış
/// logunkiyle aynıdır: dosyadan, borudan, arşivden, ön taramayla ve örnekler yeniden okunarak.
#[test]
fn kapsayici_logu_icindeki_log_gibi_okunur() {
    let mut log = String::new();
    for no in 0..3_000 {
        let (saat, dakika, saniye) = (8 + no / 3600, no / 60 % 60, no % 60);
        let (seviye, mesaj) = if no % 50 == 0 || (2_000..2_200).contains(&no) {
            ("ERROR", format!("Ödeme {no} \"reddedildi\""))
        } else {
            ("INFO", format!("istek {no} işlendi"))
        };
        log += &format!(
            "[2026-10-24 {saat:02}:{dakika:02}:{saniye:02}] production.{seviye}: {mesaj} {{\"id\":{no}}}\n"
        );
        if seviye == "ERROR" {
            log += "[stacktrace]\n#0 /srv/app/Odeme.php(42): al()\n\n";
        }
    }
    let sar = |satir: &dyn Fn(&str) -> String| log.lines().map(satir).collect::<String>();
    let zaman = "2026-10-24T09:00:00.123456789Z";
    let docker = sar(&|satir| {
        // Docker uzun satırları böler
        let kacisli = |metin: &str| metin.replace('\\', "\\\\").replace('"', "\\\"");
        let yarisi = satir.char_indices().nth(40).map_or(0, |(yer, _)| yer);
        let (bas, son) = satir.split_at(yarisi);
        let ek = format!("\",\"stream\":\"stderr\",\"time\":\"{zaman}\"}}\n");
        let ilk = match bas {
            "" => String::new(),
            bas => format!("{{\"log\":\"{}{ek}", kacisli(bas)),
        };
        format!("{ilk}{{\"log\":\"{}\\n{ek}", kacisli(son))
    });
    let compose = sar(&|satir| format!("laravel.test-1  | {satir}\n"));
    let utf16 = |metin: &str| -> Vec<u8> {
        let birimler = "\u{feff}".encode_utf16().chain(metin.encode_utf16());
        birimler.flat_map(u16::to_le_bytes).collect()
    };
    let secenekler = ["--format", "json", "-a", "5", "--son", "30dk"];
    let rapor = |argumanlar: &[&str], girdi: Option<&[u8]>| {
        let argumanlar = [&secenekler, argumanlar].concat();
        let cikti = match girdi {
            Some(girdi) => veylog_girdiyle(&argumanlar, girdi),
            None => veylog(&argumanlar),
        };
        assert!(cikti.stderr.is_empty(), "{}", metin(&cikti.stderr));
        let rapor = metin(&cikti.stdout);
        // İlk alan dosyanın adıdır
        rapor
            .split_once("\"records\"")
            .expect("kayıt sayısı")
            .1
            .to_owned()
    };
    let beklenen = rapor(&["-"], Some(log.as_bytes()));
    assert!(
        beklenen.contains("Ödeme") && beklenen.contains("reddedildi"),
        "{beklenen}"
    );
    for (ad, icerik) in [
        ("docker.log", docker.clone().into_bytes()),
        (
            "cri.log",
            sar(&|satir| format!("{zaman} stdout F {satir}\n")).into_bytes(),
        ),
        ("compose.log", compose.clone().into_bytes()),
        (
            "zamanli.log",
            sar(&|satir| format!("{zaman} {satir}\n")).into_bytes(),
        ),
        ("utf16.log", utf16(&log)),
        ("compose-utf16.log", utf16(&compose)),
        ("docker.log.gz", gzip(docker.as_bytes())),
        (
            "docker.log.tar",
            tar(&[("a/docker.log", docker.as_bytes())]),
        ),
        (
            "docker.log.zip",
            zip(&[("a/docker.log", 0, docker.as_bytes())]),
        ),
    ] {
        if !ad.ends_with(".zip") {
            assert_eq!(rapor(&["-"], Some(&icerik)), beklenen, "{ad}, borudan");
        }
        let dosya = gecici_dosya(ad, &icerik);
        assert_eq!(rapor(&[dosya.to_str().unwrap()], None), beklenen, "{ad}");
        fs::remove_file(dosya).unwrap();
    }
    // Birden çok dosya: iki yarı, biri sarılı
    let orta = log.find("[2026-10-24 08:25:00]").unwrap();
    let ilk = gecici_dosya("yari-1.log", utf16(&log[..orta]).as_slice());
    let son = gecici_dosya("yari-2.log", &log.as_bytes()[orta..]);
    let yollar = [son.to_str().unwrap(), ilk.to_str().unwrap()];
    let cikti = metin(&veylog(&[&secenekler[..], &yollar].concat()).stdout);
    let sayi = |metin: &str| metin.split_once(',').unwrap().0.to_owned();
    assert_eq!(
        sayi(cikti.split_once("\"records\"").unwrap().1),
        sayi(&beklenen)
    );
    fs::remove_file(ilk).unwrap();
    fs::remove_file(son).unwrap();
}

/// Kayıt sayısı ve stderr: dosyadan ve borudan aynı olmalı.
fn kayit_sayisi(ad: &str, log: &str) -> (u64, String) {
    let dosya = gecici_dosya(ad, log.as_bytes());
    let dosyadan = veylog(&["--bicim", "json", dosya.to_str().unwrap()]);
    let borudan = veylog_girdiyle(&["--bicim", "json", "-"], log.as_bytes());
    fs::remove_file(dosya).unwrap();
    let sayi = |cikti: &Output| {
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        json["records"].as_u64().unwrap()
    };
    assert_eq!(sayi(&dosyadan), sayi(&borudan), "{ad}");
    (sayi(&dosyadan), metin(&dosyadan.stderr))
}

fn java_kayitlari(aralik: std::ops::RangeInclusive<u32>) -> String {
    aralik
        .map(|no| {
            format!(
                "2026-12-30 10:00:0{no},123 ERROR [main] com.magaza.Odeme - Odeme reddedildi {no}\n"
            )
        })
        .collect()
}

const SEVIYESIZ: &str = "[2026-12-30 10:00:00] uygulama basladi\n";

#[test]
fn bastaki_seviyesiz_satir_logu_susturmaz() {
    let log = format!("{SEVIYESIZ}{}", java_kayitlari(1..=6));
    assert_eq!(kayit_sayisi("basta.log", &log), (6, String::new()));
}

#[test]
fn ortadaki_seviyesiz_satir_sonrakileri_yutmaz() {
    let log = [&java_kayitlari(1..=3), SEVIYESIZ, &java_kayitlari(4..=7)].concat();
    assert_eq!(kayit_sayisi("ortada.log", &log), (7, String::new()));
}

/// Kimin olduğu kesin olmayan satırlar devam sayılır ama bildirilir; Laravel'in logunda
/// alıntılanan satırlar için uyarı yazılmaz.
#[test]
fn karisik_logda_devam_sayilan_kayitlar_bildirilir() {
    let laravel = "[2026-12-30 10:00:04] production.ERROR: Odeme reddedildi\n";
    let log = [&java_kayitlari(1..=3), laravel, &java_kayitlari(5..=6)].concat();
    let (sayi, uyari) = kayit_sayisi("karisik-programlar.log", &log);
    assert_eq!(sayi, 4);
    assert!(
        uyari.contains("içinde 2 satır başka bir programın kaydına benziyor"),
        "{uyari}"
    );
    let log = [laravel, SEVIYESIZ, &java_kayitlari(5..=6)].concat();
    assert_eq!(kayit_sayisi("laravel-alinti.log", &log), (1, String::new()));
}

#[test]
fn docker_logs_t_baslangic_metniyle_de_okunur() {
    let mut log = "2026-12-30T10:00:00.000000000Z   ____  uygulama 1.2\n\
                   2026-12-30T10:00:00.000000000Z  sunucu dinliyor\n"
        .to_owned();
    for no in 1..=4 {
        log += &format!(
            "2026-12-30T10:00:0{no}.000000000Z [2026-12-30 10:00:0{no}] production.ERROR: Odeme reddedildi {no}\n"
        );
    }
    assert_eq!(kayit_sayisi("docker-t.log", &log), (4, String::new()));
}

/// Sıkıştırılmadan paketlenmiş (stored) bir gzip dosyası.
fn gzip(veri: &[u8]) -> Vec<u8> {
    let mut gz = b"\x1f\x8b\x08\0\0\0\0\0\0\x03".to_vec();
    let mut parcalar = veri.chunks(0xffff).peekable();
    while let Some(parca) = parcalar.next() {
        gz.push(u8::from(parcalar.peek().is_none()));
        let boy = parca.len() as u16;
        gz.extend(boy.to_le_bytes());
        gz.extend((!boy).to_le_bytes());
        gz.extend(parca);
    }
    let crc = !veri.iter().fold(!0_u32, |crc, &bayt| {
        (0..8).fold(crc ^ u32::from(bayt), |crc, _| {
            crc >> 1 ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
        })
    });
    gz.extend(crc.to_le_bytes());
    gz.extend((veri.len() as u32).to_le_bytes());
    gz
}

/// Sıkıştırılmış dosyanın raporu düz dosyanınkiyle aynıdır: tek başına, ön taramayla, yeniden
/// okunarak, borudan ve düz bir dosyayla birlikte.
#[test]
fn gzip_dosyasi_duz_dosya_gibi_okunur() {
    let mut log = String::new();
    for no in 0..6_000 {
        let (saat, dakika, saniye) = (8 + no / 3600, no / 60 % 60, no % 60);
        let mesaj = if no % 50 == 0 || (4_000..4_300).contains(&no) {
            format!("ERROR: odeme {no} reddedildi")
        } else {
            format!("INFO: istek {no} bitti")
        };
        log.push_str(&format!(
            "[2026-10-24 {saat:02}:{dakika:02}:{saniye:02}] production.{mesaj}\n"
        ));
    }
    let duz = gecici_dosya("duz.log", log.as_bytes());
    let sikisik = gecici_dosya("sikisik.log.gz", &gzip(log.as_bytes()));
    let (duz_ad, sikisik_ad) = (duz.to_str().unwrap(), sikisik.to_str().unwrap());
    for argumanlar in [
        &["--bicim", "json"][..],
        &["--bicim", "json", "--ani-artis", "5"],
        &["--son", "20dk", "--ani-artis", "1"],
        &["--hepsi", "--karsilastir", "09:00"],
    ] {
        let rapor = |ad| {
            let cikti = veylog(&[argumanlar, &[ad]].concat());
            assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
            assert_eq!(metin(&cikti.stderr), "");
            metin(&cikti.stdout).replace("sikisik.log.gz", "duz.log")
        };
        assert_eq!(rapor(sikisik_ad), rapor(duz_ad), "{argumanlar:?}");
    }
    let mut cocuk = komut()
        .args(["--bicim", "json", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut girdi = cocuk.stdin.take().unwrap();
    girdi.write_all(&gzip(log.as_bytes())).unwrap();
    drop(girdi);
    for cikti in [
        cocuk.wait_with_output().unwrap(),
        veylog(&["--bicim", "json", sikisik_ad]),
    ] {
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        assert_eq!(json["records"], 6_000);
    }
    let cikti = veylog(&["--bicim", "json", duz_ad, sikisik_ad]);
    let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    assert_eq!(json["records"], 12_000);
    fs::remove_file(&duz).ok();
    fs::remove_file(&sikisik).ok();
}

/// Sıkıştırmadan paketlenmiş bir zip; `yontem` başlığa olduğu gibi yazılır.
fn zip(dosyalar: &[(&str, u16, &[u8])]) -> Vec<u8> {
    let (mut zip, mut dizin) = (Vec::new(), Vec::new());
    for (ad, yontem, veri) in dosyalar {
        // CRC, gzip'in sonundakiyle aynıdır
        let gz = gzip(veri);
        let crc = &gz[gz.len() - 8..gz.len() - 4];
        let boy = (veri.len() as u32).to_le_bytes();
        let ortak = [
            &[20, 0, 0, 0][..],
            &yontem.to_le_bytes(),
            &[0, 0, 0x98, 0x5b],
            crc,
            &boy,
            &boy,
            &(ad.len() as u16).to_le_bytes(),
            &[0, 0],
        ]
        .concat();
        let yer = (zip.len() as u32).to_le_bytes();
        dizin.extend(
            [
                b"PK\x01\x02\x14\0",
                &ortak[..],
                &[0; 10],
                &yer,
                ad.as_bytes(),
            ]
            .concat(),
        );
        zip.extend([b"PK\x03\x04", &ortak[..], ad.as_bytes(), veri].concat());
    }
    let yer = (zip.len() as u32).to_le_bytes();
    zip.extend(&dizin);
    let boy = (dizin.len() as u32).to_le_bytes();
    zip.extend([&b"PK\x05\x06"[..], &[0; 8], &boy, &yer, &[0; 2]].concat());
    zip
}

/// `veylog` gibi, standart girdiden bu veriyle.
fn veylog_girdiyle(argumanlar: &[&str], girdi: &[u8]) -> Output {
    let mut surec = Command::new(env!("CARGO_BIN_EXE_veylog"))
        .args(argumanlar)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Sonuna kadar okumadan çıkarsa boru kapanır; çıktısı denetlenir
    surec.stdin.take().unwrap().write_all(girdi).ok();
    surec.wait_with_output().unwrap()
}

/// Bir tar arşivi; adı `/` ile biten bir klasördür.
fn tar(dosyalar: &[(&str, &[u8])]) -> Vec<u8> {
    let mut arsiv = Vec::new();
    for (ad, metin) in dosyalar {
        let mut baslik = [0; 512];
        baslik[..ad.len()].copy_from_slice(ad.as_bytes());
        baslik[124..135].copy_from_slice(format!("{:011o}", metin.len()).as_bytes());
        baslik[136..147].copy_from_slice(b"15314471640");
        baslik[148..156].fill(b' ');
        baslik[156] = if ad.ends_with('/') { b'5' } else { b'0' };
        baslik[257..265].copy_from_slice(b"ustar\x0000");
        let toplam: u32 = baslik.iter().map(|&bayt| u32::from(bayt)).sum();
        baslik[148..155].copy_from_slice(format!("{toplam:06o}\0").as_bytes());
        arsiv.extend(baslik);
        arsiv.extend(*metin);
        arsiv.resize(arsiv.len().next_multiple_of(512), 0);
    }
    arsiv.resize(arsiv.len() + 1024, 0);
    arsiv
}

/// İçinde birden çok dosya olan bir zip ya da tar, içindekiler tek tek verilmiş gibi okunur.
#[test]
fn arsivin_icindeki_dosyalar_tek_tek_okunur() {
    let gunler = [22, 23, 24].map(|gun| {
        (0..200)
            .map(|no| {
                let seviye = if no % 9 == 0 { "ERROR" } else { "INFO" };
                format!("[2026-10-{gun} 10:{:02}:00] a.{seviye}: is {no}\n", no / 4)
            })
            .collect::<String>()
    });
    let klasor = std::env::temp_dir().join(format!("veylog-{}-zip", process::id()));
    fs::create_dir_all(&klasor).unwrap();
    let yol = |ad: &str| klasor.join(ad).to_str().unwrap().to_owned();
    for (no, metin) in [22, 23, 24].iter().zip(&gunler) {
        fs::write(yol(&format!("{no}.log")), metin).unwrap();
    }
    // Sırası karışık, biri kendi içinde de sıkıştırılmış; klasör ve macOS'un dosyası sayılmaz
    let icindeki = gzip(gunler[1].as_bytes());
    let uyeler: [(&str, u16, &[u8]); 5] = [
        ("log/", 0, b""),
        ("log/24.log", 0, gunler[2].as_bytes()),
        ("log/23.log", 0, &icindeki),
        ("__MACOSX/log/._24.log", 0, b"\0\x05\x16\x07"),
        ("log/22.log", 0, gunler[0].as_bytes()),
    ];
    fs::write(yol("log.zip"), zip(&uyeler)).unwrap();
    let uyeler = uyeler.map(|(ad, _, veri)| (ad, veri));
    fs::write(yol("log.tar"), tar(&uyeler)).unwrap();
    fs::write(yol("log.tgz"), gzip(&tar(&uyeler))).unwrap();
    let argumanlar = [
        &["--bicim", "json"][..],
        &["--bicim", "json", "--son", "25sa", "--ani-artis", "5"],
        &["--hepsi", "--bicim", "json", "--guvenli"],
    ];
    let denemeler = ["log.zip", "log.tar", "log.tgz"].map(|arsiv| argumanlar.map(|a| (arsiv, a)));
    for (arsiv, argumanlar) in denemeler.into_iter().flatten() {
        let rapor = |adlar: &[&str]| {
            let cikti = veylog(&[argumanlar, adlar].concat());
            assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
            assert_eq!(metin(&cikti.stderr), "");
            serde_json::from_slice::<serde_json::Value>(&cikti.stdout).unwrap()
        };
        let mut zipten = rapor(&[&yol(arsiv)]);
        let mut tek_tek = rapor(&[&yol("22.log"), &yol("23.log"), &yol("24.log")]);
        let adlar: Vec<String> = zipten["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|dosya| dosya["file"].as_str().unwrap().to_owned())
            .collect();
        if argumanlar.contains(&"--guvenli") {
            assert_eq!(adlar, ["22.log", "23.log", "24.log"]);
        } else {
            assert_eq!(zipten["file"], format!("{} (3 files)", yol(arsiv)));
            let beklenen = [22, 23, 24].map(|no| format!("{}/log/{no}.log", yol(arsiv)));
            assert_eq!(adlar, beklenen);
        }
        // Adlar dışında aynı rapor
        for json in [&mut zipten, &mut tek_tek] {
            json.as_object_mut().unwrap().remove("file");
            for dosya in json["files"].as_array_mut().unwrap() {
                dosya.as_object_mut().unwrap().remove("file");
            }
            paylari_cikar(json);
        }
        assert_eq!(zipten, tek_tek, "{arsiv} {argumanlar:?}");
    }

    // Tek dosyalı tar dosyanın kendisi gibidir; borudan gelen tar'ın metinleri art arda okunur
    let ozet = |cikti: &Output| {
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        let mut json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        json.as_object_mut().unwrap().remove("file");
        json
    };
    let duzler = [22, 23, 24].map(|no| fs::read(yol(&format!("{no}.log"))).unwrap());
    fs::write(
        yol("tek.tar"),
        tar(&[("a/", b""), ("a/22.log", &duzler[0])]),
    )
    .unwrap();
    assert_eq!(
        ozet(&veylog(&["--bicim", "json", &yol("tek.tar")])),
        ozet(&veylog(&["--bicim", "json", &yol("22.log")]))
    );
    let sirali = [
        ("22", &duzler[0][..]),
        ("23", &duzler[1]),
        ("24", &duzler[2]),
    ];
    assert_eq!(
        ozet(&veylog_girdiyle(
            &["--bicim", "json", "-"],
            &gzip(&tar(&sirali))
        )),
        ozet(&veylog_girdiyle(
            &["--bicim", "json", "-"],
            &duzler.concat()
        ))
    );
    let cikti = veylog(&["--izle", &yol("log.tar")]);
    assert!(metin(&cikti.stderr).contains("canlı izlenemez"));

    // Okunamayan bir üye adıyla bildirilir
    let bilinmeyen: [(&str, u16, &[u8]); 2] = [("a.log", 0, b"x"), ("b.log", 14, b"y")];
    fs::write(yol("b.zip"), zip(&bilinmeyen)).unwrap();
    let cikti = veylog(&[&yol("b.zip")]);
    assert_eq!(cikti.status.code(), Some(1));
    assert!(
        metin(&cikti.stderr).contains("b.zip/b.log okunamadı"),
        "{}",
        metin(&cikti.stderr)
    );
    // Canlı izlenemez; standart girdiden hangi dosyanın okunacağı söylenemez
    let cikti = veylog(&["--izle", &yol("log.zip")]);
    assert!(
        metin(&cikti.stderr).contains("canlı izlenemez"),
        "{}",
        metin(&cikti.stderr)
    );
    let cikti = komut()
        .arg("-")
        .stdin(fs::File::open(yol("log.zip")).unwrap())
        .output()
        .unwrap();
    assert_eq!(cikti.status.code(), Some(1));
    assert!(
        metin(&cikti.stderr).contains("3 dosya var"),
        "{}",
        metin(&cikti.stderr)
    );
    fs::remove_dir_all(klasor).ok();
}

/// Bozuk ya da yarım bir dosyanın okunabilen kısmı tam bir log gibi raporlanmaz.
#[test]
fn okunamayan_sikistirilmis_dosya_hatadir() {
    let tam = gzip(b"[2026-10-24 10:00:00] local.ERROR: a\n");
    let mut bozuk = tam.clone();
    bozuk[30] ^= 1;
    for (ad, icerik, secenek, beklenen) in [
        ("yarim.gz", &tam[..tam.len() - 1], "--hepsi", "yarım"),
        ("bozuk.gz", &bozuk, "--hepsi", "bozuk"),
        ("izle.gz", &tam, "--izle", "canlı izlenemez"),
        ("bos.zip", &b"PK\x03\x04"[..], "--hepsi", "yarım"),
    ] {
        let yol = gecici_dosya(ad, icerik);
        let cikti = veylog(&[secenek, yol.to_str().unwrap()]);
        assert_eq!(cikti.status.code(), Some(1), "{ad}");
        assert!(cikti.stdout.is_empty(), "{ad}");
        let hata = metin(&cikti.stderr);
        assert!(hata.contains(beklenen), "{hata}");
        assert_eq!(hata.lines().count(), 1, "{hata}");
        fs::remove_file(yol).ok();
    }
}

/// Binlerce iç içe closure yazılmış bir yığın izi satırı programın yığınını taşırmamalı. Küçük
/// bir yığınla denetim `parmak_izi`'ndedir; burada programın kendisi, gerçek boyda.
#[test]
fn cok_derin_closure_programi_cokertmez() {
    const DERINLIK: usize = 300_000;
    let ad = format!(
        "{}App\\\\X::o(){}:1}}",
        "{closure:".repeat(DERINLIK),
        ":1}()".repeat(DERINLIK - 1)
    );
    let dosya = gecici_dosya(
        "derin-closure.log",
        format!(
            "[2026-10-24 14:03:11] production.ERROR: x {{\"exception\":\"[object] (RuntimeException(code: 0): x at /srv/a/app/X.php:8)\n[stacktrace]\n#0 /srv/a/app/X.php(8): App\\\\X->{ad}(1)\n#1 /srv/a/vendor/v/y.php(3): App\\\\X->{ad}(1)\n#2 {{main}}\n\"}}\n"
        )
        .as_bytes(),
    );
    let cikti = veylog(&["--bicim", "json", dosya.to_str().unwrap()]);
    assert!(cikti.status.success(), "{:?}", cikti.status);
    let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    // İç içe closure'ların sahibi en dıştaki fonksiyondur
    assert!(
        json.to_string().contains("{closure:o()}"),
        "{}",
        metin(&cikti.stdout)
    );
    fs::remove_file(dosya).unwrap();
}

#[test]
fn seviyesi_taninmayan_satirlar_uyarilir() {
    let log = "\
2026-10-24 10:00:00 [INF] Başladı
2026-10-24 10:00:01 [ONEMLI] Kuyruk dolu
2026-10-24 10:00:02 [ONEMLI] Kuyruk dolu
2026-10-24 10:00:03 [WRN] Disk dolmak üzere
";
    let yol = gecici_dosya("seviyesi-taninmayan.log", log.as_bytes());
    let yol_metni = yol.to_str().unwrap();
    let cikti = veylog(&["--desen", "%datetime% [%level_name%] %message%", yol_metni]);
    assert!(cikti.status.success());
    assert_eq!(
        metin(&cikti.stderr),
        format!(
            "Uyarı: {yol_metni} içinde --desen'e uyan 2 satırın seviyesi tanınmadı; bu satırlar kayıt sayılmadı. Seviye grubu DEBUG, INFO, NOTICE, WARNING, ERROR, CRITICAL, ALERT, EMERGENCY ya da bunların bilinen kısaltmalarından birini (WARN, ERR, FATAL...) yakalamalı.\n"
        )
    );
    let stdout = metin(&cikti.stdout);
    assert!(stdout.contains("  Kayıt         : 2\n"), "{stdout}");
    assert!(stdout.contains("  Devam satırı  : 2\n"), "{stdout}");
    let cikti = veylog(&[
        "--lang",
        "en",
        "--pattern",
        "%datetime% [%level_name%] %message%",
        yol_metni,
    ]);
    assert!(
        metin(&cikti.stderr).starts_with(&format!(
            "Warning: the level of 2 lines in {yol_metni} matching --pattern was not recognized; they were not counted as records."
        )),
        "{}",
        metin(&cikti.stderr)
    );
    fs::remove_file(&yol).ok();
}

#[test]
fn kategorik_konumlar_raporda_degerleriyle_gorunur() {
    // Aynı biçimdeki kodsal değerler (sınıf adları, sabitler, olay adları, tırnaklı anahtarlar)
    // 100 farklı değer beklenmeden birleşir; raporda değerleri adetleriyle yazılır
    let cikti = veylog(&["ornekler/kuyruk.log"]);
    let stdout = metin(&cikti.stdout);
    assert!(cikti.status.success(), "{stdout}");
    assert!(
        stdout.contains("Drain ile 6 kalıp (eşik 0,7) → parmak iziyle 6 grup\n"),
        "{stdout}"
    );
    let beklenen = "\
     4  INFO       09:00:03  09:01:12  İş tamamlandı: <*>
                                       örnek: İş tamamlandı: App\\Jobs\\FaturaGonder
                                       değerler: App\\Jobs\\FaturaGonder ×2, App\\Jobs\\EpostaGonder ×1,
                                                 App\\Jobs\\StokGuncelle ×1
     3  INFO       09:01:30  09:02:02  Olay işlendi: <*>
                                       örnek: Olay işlendi: siparis.olusturuldu
                                       değerler: siparis.olusturuldu ×2, odeme.alindi ×1
";
    assert!(stdout.contains(beklenen), "{stdout}");
    assert!(
        stdout.contains("Sipariş <SAYI> durumu <*> olarak kaldı\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("değerler: ORDER_PENDING ×1, ORDER_FAILED ×1\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("  Undefined array key \"<*>\"\n")
            && stdout.contains("değerler: kargo_ucreti ×1, indirim ×1\n"),
        "{stdout}"
    );
    // Sıradan kelimeler (kuyruk adları) birleşmez
    assert!(stdout.contains("  Kuyruk durdu: emails\n"), "{stdout}");
    assert!(stdout.contains("  Kuyruk durdu: default\n"), "{stdout}");

    // JSON: her <*> konumu için değerler; joker olmayan kalıpta boş dizi
    let cikti = veylog(&["-b", "json", "ornekler/kuyruk.log"]);
    assert!(cikti.status.success());
    let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    let satirlar = rapor["patterns"]["rows"].as_array().unwrap();
    let isler = satirlar
        .iter()
        .find(|satir| satir["pattern"] == "İş tamamlandı: <*>")
        .unwrap();
    assert_eq!(
        isler["variables"],
        serde_json::json!([{
            "position": 3,
            "values": [
                {"value": "App\\Jobs\\FaturaGonder", "count": 2},
                {"value": "App\\Jobs\\EpostaGonder", "count": 1},
                {"value": "App\\Jobs\\StokGuncelle", "count": 1}
            ],
            "others": 0
        }])
    );
    let kuyruk = satirlar
        .iter()
        .find(|satir| satir["pattern"] == "Kuyruk durdu: emails")
        .unwrap();
    assert_eq!(kuyruk["variables"], serde_json::json!([]));

    // Markdown: değerler sütunu, her değer kod olarak
    let cikti = veylog(&["-b", "markdown", "ornekler/kuyruk.log"]);
    let stdout = metin(&cikti.stdout);
    assert!(
        stdout.contains(
            "| `Olay işlendi: <*>` | `Olay işlendi: siparis.olusturuldu` | `siparis.olusturuldu` ×2, `odeme.alindi` ×1 |  |\n"
        ),
        "{stdout}"
    );
}

/// Canlı izlemede (`--izle`) çizimlerin arasındaki ayırıcı: `izle` modülündeki `AYIRICI`.
const AYIRICI: &str = "────────────────────────────────────────";

/// İzleme modunda çalışan veylog: çıktısı ayrı bir iş parçacığında sürekli okunur, testler
/// beklenen çizimi bekleyerek yoklar (yavaş makinede sabit bir bekleme yetmeyebilir).
struct Izlenen {
    surec: process::Child,
    stdout: Arc<Mutex<Vec<u8>>>,
    stderr: Arc<Mutex<Vec<u8>>>,
}

use std::io::Read;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Çıktıyı bitene kadar okuyup biriktiren iş parçacığı.
fn biriktir(mut okunan: impl Read + Send + 'static) -> Arc<Mutex<Vec<u8>>> {
    let biriken = Arc::new(Mutex::new(Vec::new()));
    let yazilan = Arc::clone(&biriken);
    thread::spawn(move || {
        let mut parca = [0u8; 4096];
        while let Ok(okunan) = okunan.read(&mut parca) {
            if okunan == 0 {
                break;
            }
            yazilan.lock().unwrap().extend_from_slice(&parca[..okunan]);
        }
    });
    biriken
}

impl Izlenen {
    fn baslat(argumanlar: &[&str]) -> Izlenen {
        let mut surec = komut()
            .args(argumanlar)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("veylog çalıştırılamadı");
        let stdout = biriktir(surec.stdout.take().unwrap());
        let stderr = biriktir(surec.stderr.take().unwrap());
        Izlenen {
            surec,
            stdout,
            stderr,
        }
    }

    fn stdout(&self) -> String {
        metin(&self.stdout.lock().unwrap())
    }

    fn stderr(&self) -> String {
        metin(&self.stderr.lock().unwrap())
    }

    /// Çıktı koşulu sağlayana kadar bekler; 30 saniyede sağlamazsa çıktıyla birlikte durur.
    fn bekle(&self, aciklama: &str, kosul: impl Fn(&str) -> bool) {
        let baslangic = Instant::now();
        while !kosul(&self.stdout()) {
            assert!(
                baslangic.elapsed() < Duration::from_secs(30),
                "{aciklama} beklenirken zaman aşımı\nstdout:\n{}\nstderr:\n{}",
                self.stdout(),
                self.stderr()
            );
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Standart girdiye yazar.
    fn yaz(&mut self, baytlar: &[u8]) {
        self.surec
            .stdin
            .as_mut()
            .unwrap()
            .write_all(baytlar)
            .unwrap();
    }

    /// Standart girdiyi kapatır ve sürecin bitmesini bekler; çıkış kodunu ve çıktıları verir.
    fn girdiyi_kapat(mut self) -> (Option<i32>, String, String) {
        drop(self.surec.stdin.take());
        let durum = self.surec.wait().unwrap();
        // Çıktı okuyucuları boru kapanınca biter; birikeni almadan önce kısa bir an verilir
        thread::sleep(Duration::from_millis(100));
        (durum.code(), self.stdout(), self.stderr())
    }

    /// Süreci sonlandırır; çıktıları verir.
    fn bitir(mut self) -> (String, String) {
        self.surec.kill().ok();
        self.surec.wait().ok();
        thread::sleep(Duration::from_millis(100));
        (self.stdout(), self.stderr())
    }
}

/// Test bir beklentide durursa (panik) izleyen süreç açık kalmasın.
impl Drop for Izlenen {
    fn drop(&mut self) {
        self.surec.kill().ok();
        self.surec.wait().ok();
    }
}

/// Son çizim: ayırıcıdan sonraki kısım.
fn son_cizim(cikti: &str) -> &str {
    cikti
        .rsplit_once(&format!("{AYIRICI}\n"))
        .map_or(cikti, |(_, son)| son)
}

/// Çizimin durum satırından sonrası: olağan rapor.
fn rapor_kismi(cizim: &str) -> &str {
    cizim.split_once('\n').map_or("", |(_, rapor)| rapor)
}

/// Örnek logu üç parçaya böler: sınırlar satır ortasına düşer.
fn ornek_parcalari() -> (Vec<u8>, [std::ops::Range<usize>; 3]) {
    let log = fs::read("ornekler/laravel.log").unwrap();
    let (bir, iki) = (log.len() / 3 + 7, 2 * log.len() / 3 + 11);
    assert_ne!(log[bir - 1], b'\n');
    assert_ne!(log[iki - 1], b'\n');
    let uzunluk = log.len();
    (log, [0..bir, bir..iki, iki..uzunluk])
}

#[test]
fn izleme_dosyaya_eklenenleri_okur_ve_normal_raporla_ayni_sonucu_verir() {
    let (log, parcalar) = ornek_parcalari();
    let yol = gecici_dosya("izlenen.log", &log[parcalar[0].clone()]);
    let yol_metni = yol.to_str().unwrap();
    // Ağır yükte ilk çizimden önce yarım satır sessizlik nedeniyle kapanmasın.
    let izlenen = Izlenen::baslat(&["--izle", "--aralik", "5sn", yol_metni]);
    izlenen.bekle("ilk çizim", |cikti| cikti.starts_with("İzleniyor: "));
    let mut dosya = fs::OpenOptions::new().append(true).open(&yol).unwrap();
    for parca in &parcalar[1..] {
        dosya.write_all(&log[parca.clone()]).unwrap();
        dosya.flush().unwrap();
        thread::sleep(Duration::from_millis(50));
    }
    drop(dosya);
    let normal = metin(&veylog(&[yol_metni]).stdout);
    assert!(normal.contains("  Kayıt         : 59\n"), "{normal}");
    izlenen.bekle("tam rapor", |cikti| rapor_kismi(son_cizim(cikti)) == normal);
    let (stdout, stderr) = izlenen.bitir();
    fs::remove_file(&yol).ok();
    assert!(stderr.is_empty(), "{stderr}");
    // Terminal değil: çizimler ayırıcıyla art arda, ilk çizimden önce ayırıcı yok
    assert!(stdout.starts_with("İzleniyor: "), "{stdout}");
    assert!(
        stdout.contains(&format!("\n{AYIRICI}\nİzleniyor: ")),
        "{stdout}"
    );
    let son = son_cizim(&stdout);
    assert!(
        son.starts_with(&format!(
            "İzleniyor: {yol_metni} · her 5 sn · 59 kayıt · son kayıt 2026-10-24 18:31:07\n"
        )),
        "{son}"
    );
    assert_eq!(rapor_kismi(son), normal);
}

#[test]
fn izleme_standart_girdide_girdi_bitince_son_raporu_yazip_cikar() {
    let (log, parcalar) = ornek_parcalari();
    // Son satırın sonu yazılmaz: girdi bitince bekleyen satır da okunmalı
    assert_eq!(log.last(), Some(&b'\n'));
    let log = &log[..log.len() - 1];
    // Parçaların arası bir aralıktan kısa olmalı: yoksa satır ortasında kalan parça sessizlikte
    // bitmiş sayılır. Ağır yükte de: aralık uzun, son çizimi zaten girdinin sonu tetikler.
    let mut izlenen = Izlenen::baslat(&["--izle", "--aralik", "5sn", "-"]);
    for parca in &parcalar {
        izlenen.yaz(&log[parca.start..parca.end.min(log.len())]);
        thread::sleep(Duration::from_millis(50));
    }
    let (kod, stdout, stderr) = izlenen.girdiyi_kapat();
    assert_eq!(kod, Some(0), "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    let normal = komut()
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .and_then(|mut surec| {
            surec.stdin.take().unwrap().write_all(log)?;
            surec.wait_with_output()
        })
        .unwrap();
    let normal = metin(&normal.stdout);
    assert!(
        normal.starts_with("<standart girdi>: 205 satır\n"),
        "{normal}"
    );
    let son = son_cizim(&stdout);
    assert!(
        son.starts_with("İzleniyor: <standart girdi> · her 5 sn · "),
        "{son}"
    );
    assert_eq!(rapor_kismi(son), normal);
}

#[test]
fn izleme_standart_girdide_ani_artisin_ornegi_kopyadan_okunur() {
    // Ani artışların örnekleri girdinin geçici kopyasından okunur. İlk parçadaki artışın
    // örneği parçaların arasındaki çizimde okunur; okuma kopyanın konumunu değiştirir (aynı
    // dosya tutamacı) ama ikinci parça yine kopyanın sonuna yazılmalı ki oradaki artışın
    // örneği doğru okunsun. Kopya okuma tamponundan (64 KB) büyük olsun: okuma dosyanın
    // ortasında kalsın.
    let zaman = |dakika: u32| {
        let (gun, kalan) = (dakika / 1_440, dakika % 1_440);
        format!("2026-10-{:02} {:02}:{:02}", 1 + gun, kalan / 60, kalan % 60)
    };
    let mut satirlar = Vec::new();
    for dakika in (0..20 * 1_440).step_by(10) {
        satirlar.push(format!(
            "[{}:30] local.WARNING: Kuyruk {} dolu",
            zaman(dakika),
            1_000 + dakika
        ));
    }
    for (dakika, ilk) in [(6 * 60, 50), (19 * 1_440 + 6 * 60, 70)] {
        for saniye in 0..8 {
            satirlar.push(format!(
                "[{}:{:02}] local.WARNING: Kuyruk {} dolu",
                zaman(dakika),
                saniye * 5 + 1,
                ilk + saniye
            ));
        }
    }
    satirlar.sort();
    let log = satirlar.join("\n");
    assert!(log.len() > 128 * 1024, "{}", log.len());
    let bolme = log.find("[2026-10-13 00:00:30]").unwrap() + 7;
    assert!(bolme > 64 * 1024, "{bolme}");
    let mut izlenen = Izlenen::baslat(&["--izle", "--aralik", "1sn", "-a", "1", "-"]);
    izlenen.yaz(&log.as_bytes()[..bolme]);
    // İlk parçanın tamamı okunup çizilsin: çizim ilk artışın örneğini kopyadan okur
    let ilk_parca = log[..bolme].matches('\n').count();
    izlenen.bekle("ilk parçanın raporu", |cikti| {
        let son = son_cizim(cikti);
        son.contains(&format!(" · {ilk_parca} kayıt · ")) && son.contains("örnek: Kuyruk 50 dolu\n")
    });
    izlenen.yaz(&log.as_bytes()[bolme..]);
    let (kod, stdout, stderr) = izlenen.girdiyi_kapat();
    assert_eq!(kod, Some(0), "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    let son = son_cizim(&stdout);
    let (kaliplar, artislar) = son.split_once("\nAni artışlar").unwrap();
    assert!(kaliplar.contains("örnek: Kuyruk 1000 dolu\n"), "{son}");
    assert!(artislar.contains("örnek: Kuyruk 50 dolu\n"), "{son}");
    assert!(artislar.contains("örnek: Kuyruk 70 dolu\n"), "{son}");
}

#[test]
fn izleme_kisalan_dosyayi_bastan_okur_depoyu_korur() {
    let (log, parcalar) = ornek_parcalari();
    // İlk parça bir kayıt başlığıyla bitsin: kayıt sayısı kesin olsun
    let ilk = &log[..log[parcalar[0].clone()]
        .iter()
        .rposition(|&bayt| bayt == b'\n')
        .unwrap()
        + 1];
    let yol = gecici_dosya("kisalan-izlenen.log", ilk);
    let yol_metni = yol.to_str().unwrap();
    let ilk_kayit = metin(&veylog(&[yol_metni]).stdout);
    let ilk_kayit = ilk_kayit
        .split_once("  Kayıt         : ")
        .unwrap()
        .1
        .split_once('\n')
        .unwrap()
        .0
        .parse::<usize>()
        .unwrap();
    let izlenen = Izlenen::baslat(&["--izle", "--aralik", "200ms", yol_metni]);
    izlenen.bekle("ilk dosyanın raporu", |cikti| {
        son_cizim(cikti).contains(&format!(" · {ilk_kayit} kayıt · "))
    });
    // copytruncate: dosya sıfırlanıp yeni kayıtlar yazılır
    let yeni = "[2026-10-24 19:00:00] production.ERROR: Döndürmeden sonraki ilk hata\n";
    fs::write(&yol, yeni).unwrap();
    izlenen.bekle("döndürme", |cikti| {
        son_cizim(cikti).contains(&format!(
            " · {} kayıt · son kayıt 2026-10-24 19:00:00 · döndürüldü\n",
            ilk_kayit + 1
        ))
    });
    let (stdout, stderr) = izlenen.bitir();
    fs::remove_file(&yol).ok();
    assert!(stderr.is_empty(), "{stderr}");
    let son = son_cizim(&stdout);
    assert!(son.contains("Döndürmeden sonraki ilk hata"), "{son}");
    // Eski dosyanın kayıtları duruyor
    assert!(
        son.contains("Zaman aralığı : 2026-10-24 08:59:58 → 2026-10-24 19:00:00"),
        "{son}"
    );
}

/// Sonradan eklenen satırlar ve döndürülen dosya da gizlenerek okunur; not bir kez yazılır.
#[test]
fn izleme_gizli_dosyadaki_degerleri_gizler() {
    let env = gecici_dosya("izlenen.env", b"DB_PASSWORD=kiraz-bahcesi\n");
    let ilk = "[2026-10-24 10:00:00] production.ERROR: Parola kiraz-bahcesi reddedildi\n";
    let yol = gecici_dosya("gizli-izlenen.log", ilk.repeat(2).as_bytes());
    let (env_metni, yol_metni) = (env.to_str().unwrap(), yol.to_str().unwrap());
    let izlenen = Izlenen::baslat(&[
        "--izle",
        "--aralik",
        "200ms",
        "--gizli-dosya",
        env_metni,
        yol_metni,
    ]);
    izlenen.bekle("ilk dosyanın raporu", |cikti| {
        son_cizim(cikti).contains(" · 2 kayıt · ")
    });
    let eklenen = "[2026-10-24 10:01:00] production.ERROR: Anahtar kiraz%2Dbahcesi süresi doldu\n";
    (fs::OpenOptions::new().append(true).open(&yol).unwrap())
        .write_all(eklenen.as_bytes())
        .unwrap();
    izlenen.bekle("eklenen kayıt", |cikti| {
        son_cizim(cikti).contains(" · 3 kayıt · ")
    });
    fs::write(
        &yol,
        "[2026-10-24 10:02:00] production.ERROR: Yeni kiraz-bahcesi\n",
    )
    .unwrap();
    izlenen.bekle("döndürme", |cikti| {
        son_cizim(cikti).contains(" · 4 kayıt · ")
    });
    let (stdout, stderr) = izlenen.bitir();
    fs::remove_file(&yol).ok();
    fs::remove_file(&env).ok();
    for kalip in [
        "Parola <GIZLI> reddedildi",
        "Anahtar <GIZLI> süresi doldu",
        "Yeni <GIZLI>",
    ] {
        assert!(son_cizim(&stdout).contains(kalip), "{stdout}");
    }
    assert!(!(stdout + &stderr).contains("kiraz"));
    assert_eq!(
        stderr.matches("1 ayarın gizli değeri").count(),
        1,
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn izleme_yeniden_adlandirilan_dosyanin_yerine_aciliani_okur() {
    let yol = gecici_dosya(
        "donen-izlenen.log",
        b"[2026-10-24 10:00:00] production.ERROR: Eski dosyadaki hata\n",
    );
    let yol_metni = yol.to_str().unwrap();
    let izlenen = Izlenen::baslat(&["--izle", "--aralik", "200ms", yol_metni]);
    izlenen.bekle("ilk dosyanın raporu", |cikti| {
        son_cizim(cikti).contains(" · 1 kayıt · ")
    });
    let yedek = yol.with_extension("log.1");
    fs::rename(&yol, &yedek).unwrap();
    // Döndürmenin ortası: yol yok, izleme sürer
    thread::sleep(Duration::from_millis(400));
    fs::write(
        &yol,
        b"[2026-10-24 10:05:00] production.ERROR: Yeni dosyadaki hata\n",
    )
    .unwrap();
    izlenen.bekle("yeni dosya", |cikti| {
        son_cizim(cikti).contains(" · 2 kayıt · son kayıt 2026-10-24 10:05:00 · döndürüldü\n")
    });
    let (stdout, stderr) = izlenen.bitir();
    fs::remove_file(&yol).ok();
    fs::remove_file(&yedek).ok();
    assert!(stderr.is_empty(), "{stderr}");
    let son = son_cizim(&stdout);
    assert!(
        son.contains("Eski dosyadaki hata") && son.contains("Yeni dosyadaki hata"),
        "{son}"
    );
}

#[test]
fn izleme_secenekleri_denetlenir() {
    for (argumanlar, hata) in [
        (
            &["--izle", "--bicim", "json", "ornekler/laravel.log"][..],
            "--bicim json ile --izle birlikte kullanılamaz: izleme yalnızca metin biçimindedir",
        ),
        (
            &["--izle", "--karsilastir", "15:00", "ornekler/laravel.log"][..],
            "--karsilastir ile --izle birlikte kullanılamaz: izlenen log sürekli uzar",
        ),
        (
            &["--aralik", "1sn", "ornekler/laravel.log"][..],
            "--aralik yalnızca --izle ile kullanılabilir",
        ),
        (
            &["--izle", "--aralik", "50ms", "ornekler/laravel.log"][..],
            "--aralik için geçersiz değer \"50ms\": 100 ms ile 1 sa arasında bir süre olmalı",
        ),
        (
            &["--izle=evet", "ornekler/laravel.log"][..],
            "--izle değer almaz",
        ),
    ] {
        let cikti = veylog(argumanlar);
        assert_eq!(cikti.status.code(), Some(2), "{argumanlar:?}");
        assert!(cikti.stdout.is_empty(), "{argumanlar:?}");
        let stderr = metin(&cikti.stderr);
        assert!(stderr.contains(hata), "{argumanlar:?}\n{stderr}");
    }
    // Olmayan dosya izlenemez: okuma hatası
    let cikti = veylog(&["--izle", "olmayan-izlenecek.log"]);
    assert_eq!(cikti.status.code(), Some(1));
    assert!(metin(&cikti.stderr).contains("olmayan-izlenecek.log okunamadı: dosya bulunamadı"));
    // Yardımda var
    let yardim = metin(&veylog(&["--yardim"]).stdout);
    assert!(yardim.contains("      --izle "), "{yardim}");
    assert!(yardim.contains("      --aralik <süre>"), "{yardim}");
}

/// `--tui` çalıştırılamadığında terminale hiçbir kaçış dizisi yazılmaz, rapor da yazılmaz.
/// Testlerde standart girdi ve çıktı terminal değildir: arayüzün açıldığı akış burada
/// denenemez, `tui` modülünün testleri ve elle yapılan terminal denemesi onu kapsar.
#[test]
fn arayuz_acilamiyorsa_terminale_dokunmaz() {
    let terminal_ister = "--tui needs a terminal on standard input and output";
    for (argumanlar, hata) in [
        (&["--tui", "ornekler/laravel.log"][..], terminal_ister),
        (&["ornekler/laravel.log", "--tui"], terminal_ister),
        (
            &["--tui", "--format", "text", "ornekler/laravel.log"],
            terminal_ister,
        ),
        // Terminal dosyadan önce denetlenir: log boşuna okunmaz
        (&["--tui", "olmayan-dosya.log"], terminal_ister),
        // Çakışmalar terminalden de önce
        (
            &["--tui", "--format", "json", "ornekler/laravel.log"],
            "--format json cannot be used with --tui",
        ),
        (
            &["ornekler/laravel.log", "--format", "markdown", "--tui"],
            "--format markdown cannot be used with --tui",
        ),
        (
            &["--fail-on", "error", "--tui", "ornekler/laravel.log"],
            "--fail-on cannot be used with --tui",
        ),
        (
            &["--tui", "ornekler/laravel.log", "--compare", "15:00"],
            "--compare cannot be used with --tui",
        ),
        (
            &["--spikes", "5", "--tui", "ornekler/laravel.log"],
            "--spikes cannot be used with --tui",
        ),
        (
            &["--periodic", "--tui", "ornekler/laravel.log"],
            "--periodic cannot be used with --tui",
        ),
        (
            &["ornekler/laravel.log", "--tui", "--quality"],
            "--quality cannot be used with --tui",
        ),
        (
            &["--tui", "--watch", "ornekler/laravel.log"],
            terminal_ister,
        ),
        (
            &["--watch", "--tui", "--spikes", "5", "ornekler/laravel.log"],
            "--spikes cannot be used with --tui",
        ),
        (
            &["-", "--watch", "--tui"],
            "--tui cannot read the log from standard input",
        ),
        (
            &["--interval", "2s", "--tui", "ornekler/laravel.log"],
            "--interval can only be used with --watch",
        ),
        (
            &["--tui", "-"],
            "--tui cannot read the log from standard input",
        ),
        (
            &["-", "--tui"],
            "--tui cannot read the log from standard input",
        ),
    ] {
        let mut komut = varsayilan_komut();
        let cikti = komut.args(argumanlar).output().unwrap();
        assert_eq!(cikti.status.code(), Some(2), "{argumanlar:?}");
        assert!(cikti.stdout.is_empty(), "{argumanlar:?}");
        let stderr = metin(&cikti.stderr);
        assert!(stderr.contains(hata), "{argumanlar:?}\n{stderr}");
        assert!(!stderr.contains('\u{1b}'), "{argumanlar:?}\n{stderr:?}");
        assert_eq!(turkce_kalintilar(&stderr), Vec::<String>::new());
    }
    // Türkçe arayüzde Türkçe adı ve aynı işi yapan komut
    let cikti = veylog(&["--arayüz", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    let stderr = metin(&cikti.stderr);
    assert!(
        stderr.contains("--arayuz için standart girdi ve çıktı bir terminal olmalı"),
        "{stderr}"
    );
    assert!(stderr.contains("veylog <log-dosyası>"), "{stderr}");
    // Yardım ve sürüm terminal istemez
    for (secenek, beklenen) in [("--help", "      --tui "), ("--version", "veylog ")] {
        let cikti = varsayilan_komut()
            .args(["--tui", secenek])
            .output()
            .unwrap();
        assert!(cikti.status.success(), "{secenek}");
        assert!(metin(&cikti.stdout).contains(beklenen), "{secenek}");
    }
}

/// İngilizce içerikli kurgusal bir log: dil testlerinde raporda Türkçe bir şey kalmadığı
/// görülebilsin diye mesajlarında Türkçe harf ve kelime yok. Yetim satır, istisna, JSON
/// satırı (başka bir saat diliminde), kategorik değerler ve bir ani artış içerir.
fn ingilizce_log() -> String {
    let mut satirlar = vec!["stray line before the first record".to_owned()];
    for saat in 8..20 {
        satirlar.push(format!(
            "[2026-10-24T{saat:02}:00:00+03:00] production.INFO: User {} logged in {{\"ip\":\"198.51.100.7\"}}",
            100 + saat
        ));
        satirlar.push(format!(
            "[2026-10-24T{saat:02}:30:00+03:00] production.WARNING: Slow query ({} ms): select * from orders where user_id = {saat}",
            1_000 + saat
        ));
    }
    for (dakika, is) in [
        (5, "SendInvoice"),
        (6, "SendEmail"),
        (7, "SendInvoice"),
        (8, "SyncStock"),
    ] {
        satirlar.push(format!(
            "[2026-10-24T09:{dakika:02}:00+03:00] production.INFO: Job processed: App\\Jobs\\{is}"
        ));
    }
    satirlar.push(
        "[2026-10-24T11:15:00+03:00] production.ERROR: Undefined array key \"shipping\" {\"exception\":\"[object] (ErrorException(code: 0): Undefined array key \\\"shipping\\\" at /var/www/shop/app/Services/Cart.php:88)\n[stacktrace]\n#0 /var/www/shop/vendor/laravel/framework/src/Illuminate/Foundation/Bootstrap/HandleExceptions.php(256): Illuminate\\\\Foundation\\\\Bootstrap\\\\HandleExceptions->handleError(2, 'Undefined array...', '/var/www/shop/a...', 88)\n#1 /var/www/shop/app/Services/Cart.php(88): Illuminate\\\\Foundation\\\\Bootstrap\\\\HandleExceptions->Illuminate\\\\Foundation\\\\Bootstrap\\\\{closure}(2, 'Undefined array...', '/var/www/shop/a...', 88)\n#2 /var/www/shop/app/Http/Controllers/CartController.php(21): App\\\\Services\\\\Cart->total()\n#3 {main}\n\"}".to_owned(),
    );
    satirlar.push(
        r#"{"message":"Payment provider timed out","context":{},"level":400,"level_name":"ERROR","channel":"production","datetime":"2026-10-24T13:20:00+00:00","extra":{}}"#.to_owned(),
    );
    for saniye in 0..8 {
        satirlar.push(format!(
            "[2026-10-24T16:10:{:02}+03:00] production.ERROR: Queue full: {} jobs waiting",
            saniye * 5,
            50 + saniye
        ));
    }
    satirlar.join("\n") + "\n"
}

/// Logu standart girdiden okuyan veylog: dosya adı (geçici klasörün yolu Türkçe harf
/// içerebilir) rapora girmesin.
fn girdiyle(argumanlar: &[&str], girdi: &str, ortam: &[(&str, &str)]) -> Output {
    let mut surec = komut()
        .args(argumanlar)
        .envs(ortam.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("veylog çalıştırılamadı");
    // veylog girdiyi okumadan çıkabilir (kullanım hatası, --yardim): yazmak o zaman
    // BrokenPipe verir (Windows'ta da)
    if let Err(hata) = surec.stdin.take().unwrap().write_all(girdi.as_bytes()) {
        assert_eq!(hata.kind(), std::io::ErrorKind::BrokenPipe, "{hata}");
    }
    surec.wait_with_output().unwrap()
}

/// Türkçe arayüzün kelimeleri ve harfleri: İngilizce çıktıda hiçbiri olmamalı.
fn turkce_kalintilar(metin: &str) -> Vec<String> {
    const KELIMELER: [&str; 34] = [
        "kayit",
        "satir",
        "kalip",
        "kaliplar",
        "ornek",
        "konum",
        "seviye",
        "seviyeler",
        "filtre",
        "zaman",
        "araligi",
        "dilim",
        "dilimi",
        "grup",
        "esik",
        "sonra",
        "artis",
        "zirve",
        "olagan",
        "puan",
        "yok",
        "baska",
        "daha",
        "icin",
        "ve",
        "ile",
        "sa",
        "dk",
        "sn",
        "kat",
        "saatte",
        "uyari",
        "izleniyor",
        "hepsi",
    ];
    let mut bulunan: Vec<String> = metin
        .chars()
        .filter(|harf| "çğıöşüÇĞİÖŞÜ".contains(*harf))
        .map(|harf| format!("harf {harf}"))
        .collect();
    for kelime in metin.split(|harf: char| !harf.is_alphanumeric()) {
        if KELIMELER.contains(&kelime.to_lowercase().as_str()) {
            bulunan.push(format!("kelime {kelime}"));
        }
    }
    bulunan
}

#[test]
fn ingilizce_arayuzde_turkce_kalmaz() {
    let log = ingilizce_log();
    for argumanlar in [
        &["--lang", "en", "-"][..],
        &[
            "--lang",
            "en",
            "--spikes",
            "1",
            "--compare",
            "12:00",
            "--top",
            "2",
            "-",
        ],
        &["--lang", "en", "--level", "warning", "--last", "3h", "-"],
        &[
            "--lang",
            "en",
            "--since",
            "09:00",
            "--until",
            "18:00",
            "--timezone",
            "+00:00",
            "-",
        ],
        &[
            "--lang",
            "en",
            "--location",
            "line",
            "--sort",
            "newest",
            "--all",
            "-",
        ],
        &[
            "--lang",
            "en",
            "--format",
            "markdown",
            "--spikes",
            "1",
            "--compare",
            "12:00",
            "--top",
            "1",
            "-",
        ],
        &["--lang", "en", "--spikes", "120", "-"],
        &["--lang", "en", "--periodic", "-"],
        &["--lang", "en", "--periodic", "--format", "markdown", "-"],
        &["--lang", "en", "--periodic", "--last", "1m", "-"],
        &["--lang", "en", "--quality", "-"],
        &["--lang", "en", "--quality", "--format", "markdown", "-"],
        &["--lang", "en", "--quality", "--level", "emergency", "-"],
        &[
            "--lang",
            "en",
            "--level",
            "emergency",
            "--spikes",
            "1",
            "--compare",
            "12:00",
            "-",
        ],
        &["--lang", "en", "--threshold", "2", "-"],
        &["--lang", "en", "--watch", "--format", "json", "-"],
        &["--lang", "en", "--watch", "--interval", "100ms", "-"],
        &["--lang", "en", "--compare", "2027-01-01", "-"],
        &["--lang", "en", "--compare", "release", "-"],
        &["--lang", "en", "--help"],
    ] {
        let cikti = girdiyle(argumanlar, &log, &[]);
        let butun = metin(&cikti.stdout) + &metin(&cikti.stderr);
        assert!(!butun.is_empty(), "{argumanlar:?}");
        let mut kalintilar = turkce_kalintilar(&butun);
        // Yardım seçeneklerin Türkçe adlarını ve JSON'un alan adlarını da anar
        if argumanlar.contains(&"--help") {
            kalintilar.retain(|kalinti| kalinti.starts_with("harf"));
        }
        assert_eq!(kalintilar, Vec::<String>::new(), "{argumanlar:?}\n{butun}");
    }
    // Ortam değişkeniyle de; yazılmamış saat dilimi ve kayıt bulunamayan log uyarısı da
    let cikti = girdiyle(&["-"], "no record here\n", &[("VEYLOG_DIL", "en")]);
    let stderr = metin(&cikti.stderr);
    assert_eq!(
        stderr,
        "Warning: <standard input> has no records in a known format; if the log has another format, describe it with --pattern.\n"
    );
    assert!(turkce_kalintilar(&metin(&cikti.stdout)).is_empty());
}

/// Varsayılan dil İngilizcedir. `VEYLOG_LANG` ve Türkçe adıyla `VEYLOG_DIL` dili seçer; ikisi
/// birden verilirse `VEYLOG_LANG` geçerlidir, `--lang` ikisinden de önce gelir.
#[test]
fn varsayilan_dil_ingilizcedir() {
    let ingilizce = "ornekler/laravel.log: 205 lines\n";
    let turkce = "ornekler/laravel.log: 205 satır\n";
    let calistir = |argumanlar: &[&str], ortam: &[(&str, &str)]| {
        let cikti = varsayilan_komut()
            .args(argumanlar)
            .envs(ortam.iter().copied())
            .output()
            .expect("veylog çalıştırılamadı");
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        (metin(&cikti.stdout), metin(&cikti.stderr))
    };
    let (stdout, stderr) = calistir(&["ornekler/laravel.log"], &[]);
    assert!(stdout.starts_with(ingilizce), "{stdout}");
    assert!(stderr.is_empty(), "{stderr}");
    let (yardim, _) = calistir(&["--help"], &[]);
    assert!(
        yardim.contains("\nTurkish: veylog --lang tr --help (or VEYLOG_LANG=tr)\n"),
        "{yardim}"
    );
    for (ortam, beklenen) in [
        (&[("VEYLOG_LANG", "tr")][..], turkce),
        (&[("VEYLOG_DIL", "tr")][..], turkce),
        (
            &[("VEYLOG_LANG", "en"), ("VEYLOG_DIL", "tr")][..],
            ingilizce,
        ),
        (&[("VEYLOG_LANG", "TR"), ("VEYLOG_DIL", "en")][..], turkce),
        // Boş değişken verilmemiş sayılır
        (&[("VEYLOG_LANG", " "), ("VEYLOG_DIL", "tr")][..], turkce),
    ] {
        let (stdout, stderr) = calistir(&["ornekler/laravel.log"], ortam);
        assert!(stdout.starts_with(beklenen), "{ortam:?}\n{stdout}");
        assert!(stderr.is_empty(), "{ortam:?}\n{stderr}");
    }
    let (stdout, _) = calistir(
        &["--lang", "en", "ornekler/laravel.log"],
        &[("VEYLOG_LANG", "tr")],
    );
    assert!(stdout.starts_with(ingilizce), "{stdout}");
    // Tanınmayan VEYLOG_LANG uyarılır; VEYLOG_DIL'e bakılmaz, varsayılan dil sürer
    let (stdout, stderr) = calistir(
        &["ornekler/laravel.log"],
        &[("VEYLOG_LANG", "turkish"), ("VEYLOG_DIL", "tr")],
    );
    assert_eq!(
        stderr,
        "Warning / Uyarı: VEYLOG_LANG=\"turkish\" not recognized / tanınmadı; en, tr\n"
    );
    assert!(stdout.starts_with(ingilizce), "{stdout}");
}

#[test]
fn ingilizce_arayuz() {
    let log = ingilizce_log();
    let cikti = girdiyle(&["--lang", "en", "--spikes", "1", "-"], &log, &[]);
    assert!(cikti.status.success());
    let stdout = metin(&cikti.stdout);
    let beklenen = "\
<standard input>: 45 lines
  Records       : 38
  Continuations : 6
  Orphan lines  : 1
  Time range    : 2026-10-24 08:00:00 → 2026-10-24 19:30:00
  Time zone     : +03:00; 1 record converted from +00:00
";
    assert!(stdout.starts_with(beklenen), "{stdout}");
    for parca in [
        "\nPatterns: 37 distinct messages → 8 after masking → 6 Drain patterns (threshold 0.7) → 6 groups by fingerprint\n",
        "  count  level      first     last      pattern\n",
        "  Queue full: <NUM> jobs waiting\n",
        "values: App\\Jobs\\SendInvoice ×2, App\\Jobs\\SendEmail ×1, App\\Jobs\\SyncStock ×1\n",
        "location: app/Services/Cart.php:88, total() (ErrorException)\n",
        "\nSpikes (WARNING and above, 691 slices of 1 min, score > 3.5): 1 (1 strong)\n",
        // JSON satırının +00:00'lık zamanı raporun dilimine çevrildi
        "  1  ERROR      16:20:00  16:20:00  Payment provider timed out\n",
        "spike: 8 records in 16:10–16:11; strong\n",
    ] {
        assert!(stdout.contains(parca), "{parca}\n{stdout}");
    }
    // Ortam değişkeni aynı sonucu verir; --dil ondan önce gelir
    let ortamla = girdiyle(&["--spikes", "1", "-"], &log, &[("VEYLOG_DIL", "en")]);
    assert_eq!(metin(&ortamla.stdout), stdout);
    let turkce = girdiyle(&["--dil", "tr", "-"], &log, &[("VEYLOG_DIL", "en")]);
    assert!(metin(&turkce.stdout).starts_with("<standart girdi>: 45 satır\n"));
    // Tanınmayan değer iki dilde uyarılır, varsayılan dil (İngilizce) sürer
    let tanimsiz = girdiyle(&["-"], &log, &[("VEYLOG_DIL", "english")]);
    assert_eq!(
        metin(&tanimsiz.stderr),
        "Warning / Uyarı: VEYLOG_DIL=\"english\" not recognized / tanınmadı; en, tr\n"
    );
    assert!(metin(&tanimsiz.stdout).starts_with("<standard input>: 45 lines\n"));
    // --dil verildiyse ortam değişkenine bakılmaz; boş değişken verilmemiş sayılır
    for (argumanlar, deger) in [(&["--dil", "en", "-"][..], "english"), (&["-"][..], " ")] {
        let cikti = girdiyle(argumanlar, &log, &[("VEYLOG_DIL", deger)]);
        assert!(cikti.stderr.is_empty(), "{}", metin(&cikti.stderr));
    }
    // Hatalar ve çıkış kodları
    let cikti = veylog(&["--lang", "en", "--esik", "2", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: invalid value \"2\" for --esik: must be a number between 0 and 1 (e.g. 0.7)\nUsage: veylog [OPTIONS] <log-file>...\nFor details: veylog --help\n"
    );
    let cikti = veylog(&["--lang", "en", "missing.log"]);
    assert_eq!(cikti.status.code(), Some(1));
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: cannot read missing.log: file not found\n"
    );
    let cikti = veylog(&["--lang", "en", "-k", "2027-01-01", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: the comparison point 2027-01-01 00:00:00 is not inside the log: records are between 2026-10-24 08:59:58 and 2026-10-24 18:31:07\n"
    );
    // Yardım
    let cikti = veylog(&["--lang", "en", "--help"]);
    assert!(cikti.status.success());
    assert!(metin(&cikti.stdout).contains("\nUsage: veylog [OPTIONS] <log-file>...\n"));
}

#[test]
fn json_her_dilde_ayni() {
    // JSON betikler içindir: alan adları, değerler ve yer tutucular dil değişince değişmez
    for argumanlar in [
        &["-b", "json", "ornekler/laravel.log"][..],
        &[
            "-b",
            "json",
            "-a",
            "10",
            "-k",
            "16:11",
            "--seviye",
            "warning",
            "ornekler/laravel.log",
        ],
        &[
            "-b",
            "json",
            "--son",
            "2sa",
            "--konum",
            "satir",
            "--siralama",
            "yeni",
            "ornekler/laravel.log",
        ],
        &["-b", "json", "--hepsi", "ornekler/kuyruk.log"],
    ] {
        let turkce = veylog(argumanlar);
        assert!(turkce.status.success(), "{argumanlar:?}");
        let mut ingilizce_argumanlar = vec!["--lang", "en"];
        ingilizce_argumanlar.extend_from_slice(argumanlar);
        let ingilizce = veylog(&ingilizce_argumanlar);
        assert_eq!(
            metin(&ingilizce.stdout),
            metin(&turkce.stdout),
            "{argumanlar:?}"
        );
    }
    // Standart girdinin adı da: metinde dile göre, JSON'da hep aynı
    let log = fs::read_to_string("ornekler/laravel.log").unwrap();
    let turkce = girdiyle(&["-b", "json", "-"], &log, &[]);
    let ingilizce = girdiyle(&["--lang", "en", "-b", "json", "-"], &log, &[]);
    assert_eq!(metin(&ingilizce.stdout), metin(&turkce.stdout));
    assert!(metin(&turkce.stdout).contains("\"file\": \"<standard input>\""));
    let metin_raporu = girdiyle(&["--lang", "en", "-"], &log, &[]);
    assert!(metin(&metin_raporu.stdout).starts_with("<standard input>: 205 lines\n"));
}

#[test]
fn dosya_olan_standart_girdi_kopyalanmaz() {
    // `veylog - < laravel.log`: standart girdi düz bir dosya. Ön tarama ve örnekler için
    // geçici bir kopya gerekmez: geçici klasör kullanılamasa da rapor çıkar
    let dosya = gecici_dosya("klasor-degil-girdi", b"");
    let gecici_klasor = dosya.join("alt");
    let cikti = komut()
        .args(["--son", "2sa", "-a", "10", "-"])
        .env("TMPDIR", &gecici_klasor)
        .env("TMP", &gecici_klasor)
        .env("TEMP", &gecici_klasor)
        .stdin(fs::File::open("ornekler/laravel.log").unwrap())
        .output()
        .unwrap();
    fs::remove_file(&dosya).ok();
    let (stdout, stderr) = (metin(&cikti.stdout), metin(&cikti.stderr));
    assert!(cikti.status.success(), "{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    let beklenen = veylog(&["--son", "2sa", "-a", "10", "ornekler/laravel.log"]);
    assert_eq!(
        stdout.split_once(": ").unwrap().1,
        metin(&beklenen.stdout).split_once(": ").unwrap().1
    );
}

#[test]
fn hata_ver_kosul_tutunca_3_koduyla_cikar() {
    // Rapor her zamanki gibi yazılır; tutan koşullar standart hataya
    let cikti = veylog(&["--hata-ver", "critical", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(3));
    let duz = veylog(&["ornekler/laravel.log"]);
    assert_eq!(cikti.stdout, duz.stdout);
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: --hata-ver: en az CRITICAL seviyesinde 2 kayıt\n"
    );

    // Tutmayan koşul: başarı, standart hata boş
    let cikti = veylog(&["--hata-ver", "emergency", "ornekler/laravel.log"]);
    assert!(cikti.status.success());
    assert!(cikti.stderr.is_empty());

    // Karşılaştırma ve ani artış koşulları; İngilizce adlar ve büyük harf de geçerli
    let cikti = varsayilan_komut()
        .args(["--compare", "16:11", "--fail-on", "NEW, increased,spike"])
        .args(["--spikes", "10", "ornekler/laravel.log"])
        .output()
        .unwrap();
    assert_eq!(cikti.status.code(), Some(3));
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: --fail-on: 3 new patterns, 1 increased pattern and 1 spike\n"
    );

    // Koşullar raporun kapsadığı kayıtlara bakar: iki CRITICAL kayıt 17:05'tedir
    let cikti = veylog(&[
        "--hata-ver",
        "critical",
        "--bitis",
        "17:00",
        "ornekler/laravel.log",
    ]);
    assert!(cikti.status.success(), "{}", metin(&cikti.stderr));

    // JSON çıktısı da değişmez, çıkış kodu aynı
    let cikti = veylog(&["-b", "json", "--hata-ver", "error", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(3));
    serde_json::from_slice::<serde_json::Value>(&cikti.stdout).expect("geçerli JSON");
}

/// `--maskele`: projeye özgü kodlarda ayrılan mesajlar tek kalıp olur; yeniden okunan örnekler
/// de aynı maskelemeyle tanınır.
#[test]
fn kendi_maskeleme_kurali() {
    let kodlar = ["AXQ", "KLM", "ZZT", "BBC"];
    let log: String = (0..40)
        .map(|no| {
            let kod = kodlar[no % 4];
            // Son dakikada bir sıçrama: ani artışın örneği dosyadan yeniden okunur
            let zaman = if no < 4 { no } else { 30 };
            format!("[2026-10-24 10:{zaman:02}:00] local.ERROR: {kod}-iade reddedildi: {no}\n")
        })
        .collect();
    let yol = gecici_dosya("maskele.log", log.as_bytes());
    let yol = yol.to_str().unwrap();
    let kaliplar = |secenekler: &[&str]| -> serde_json::Value {
        let cikti = veylog(&[&["-b", "json", "--ani-artis", "1"], secenekler, &[yol]].concat());
        assert!(cikti.status.success() && cikti.stderr.is_empty());
        serde_json::from_slice(&cikti.stdout).unwrap()
    };
    let rapor = kaliplar(&[]);
    assert_eq!(rapor["patterns"]["rows"].as_array().unwrap().len(), 4);
    assert_eq!(rapor["patterns"].get("masks"), None);
    let rapor = kaliplar(&["--maskele", "kod=([A-Z]{3})-"]);
    let satirlar = rapor["patterns"]["rows"].as_array().unwrap();
    assert_eq!(satirlar.len(), 1);
    assert_eq!(satirlar[0]["pattern"], "<KOD>-iade reddedildi: <NUM>");
    assert_eq!(rapor["patterns"]["masks"][0], "KOD");
    // Kullanıcının maskelediği, örnekte de maskelidir; sayı ise örneğin gösterdiği değişkendir
    assert_eq!(
        rapor["spikes"]["rows"][0]["spike"]["sample"],
        "<KOD>-iade reddedildi: 4"
    );
    fs::remove_file(yol).unwrap();
}

/// Düzeltilen bir hatanın o zamandan beri görülmemesinin ne söylediği de yazılır: saatte bir görülen için bir gün
/// çok uzundur, haftada iki kez görülen için değil.
#[test]
fn duzeltilenlerin_kaniti() {
    let hafiza = std::env::temp_dir().join(format!("veylog-{}-susma.json", process::id()));
    let _ = fs::remove_file(&hafiza);
    let yol = hafiza.to_str().unwrap();
    // Ekimin 5'inden başlayarak, ilki gecenin ilk dakikasında, `saat`te bir
    let kayitlar = |seviye: &str, mesaj: &str, saat: usize, gun: usize| -> String {
        (0..gun * 24)
            .step_by(saat)
            .map(|an| {
                let (gun, saat) = (5 + an / 24, an % 24);
                format!("[2026-10-{gun:02} {saat:02}:00:00] local.{seviye}: {mesaj}\n")
            })
            .collect()
    };
    let hatalar = kayitlar("ERROR", "Disk dolu", 1, 9) + &kayitlar("ERROR", "Kargo kapali", 90, 9);
    let log = |gun| hatalar.clone() + &kayitlar("INFO", "Sepet acildi", 1, gun);
    let dosya = gecici_dosya("susma.log", log(9).as_bytes());
    let dosya = dosya.to_str().unwrap();
    let calistir = |secenekler: &[&str]| {
        let cikti = veylog(&[&["--hafiza", yol], secenekler, &[dosya]].concat());
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        metin(&cikti.stdout)
    };
    let yazi = calistir(&["--duzeltildi", "Disk", "--duzeltildi", "Kargo"]);
    let yok = "durum: düzeltildi; raporda 2026-10-13 23:00:00 sonrasına ait kayıt yok\n";
    assert_eq!(yazi.matches(yok).count(), 2, "{yazi}");

    // Log bir gün daha sürer
    fs::write(dosya, log(10)).unwrap();
    let yazi = calistir(&[]);
    // Her satırın durumu, kalıbından sonradır
    let durumu = |yazi: &str, kalip: &str| {
        let yazi = &yazi[yazi.find(kalip).expect("kalıp")..];
        let durum = yazi
            .lines()
            .find_map(|satir| satir.trim().strip_prefix("durum: "));
        durum.expect("durum").to_owned()
    };
    let gorulmedi = "düzeltildi, 2026-10-13 23:00:00 sonrasında görülmedi; kanıtı";
    assert_eq!(
        durumu(&yazi, "Disk dolu"),
        format!("{gorulmedi} güçlü (sürseydi büyük olasılıkla görülürdü)")
    );
    assert_eq!(
        durumu(&yazi, "Kargo kapali"),
        format!("{gorulmedi} zayıf (sürüyor da olabilir)")
    );
    let yazi = calistir(&["--lang", "en"]);
    for beklenen in [
        "status: fixed, not seen after 2026-10-13 23:00:00; strong evidence (it would very likely have been seen)\n",
        "status: fixed, not seen after 2026-10-13 23:00:00; weak evidence (it may still be there)\n",
    ] {
        assert!(yazi.contains(beklenen), "{yazi}");
    }
    let json: serde_json::Value = serde_json::from_str(&calistir(&["--bicim", "json"])).unwrap();
    let isaretler: Vec<_> = (json["patterns"]["rows"].as_array().unwrap().iter())
        .map(|satir| (satir["pattern"].as_str().unwrap(), &satir["mark"]))
        .collect();
    let isaret = |guc: &str| serde_json::json!({"state": "fixed", "as_of": "2026-10-13 23:00:00", "confidence": guc});
    assert_eq!(isaretler[0], ("Sepet acildi", &serde_json::Value::Null));
    assert_eq!(isaretler[1], ("Disk dolu", &isaret("strong")));
    assert_eq!(isaretler[2], ("Kargo kapali", &isaret("weak")));
    for bicim in ["markdown", "html"] {
        let yazi = calistir(&["--bicim", bicim]);
        assert_eq!(yazi.matches("kanıtı güçlü (sürseydi").count(), 1, "{yazi}");
    }
    fs::remove_file(hafiza).unwrap();
    fs::remove_file(dosya).unwrap();
}

/// Bilinen ve düzeltilen hatalar tablonun sonundadır; düzeltilen dönerse CI durur.
#[test]
fn hafizadaki_isaretler() {
    let hafiza = std::env::temp_dir().join(format!("veylog-{}-isaret.json", process::id()));
    let _ = fs::remove_file(&hafiza);
    let yol = hafiza.to_str().unwrap();
    let kayit = |saat: &str, seviye: &str, mesaj: &str| {
        format!("[2026-10-25 {saat}] local.{seviye}: {mesaj}\n")
    };
    let ilk = kayit("09:00:00", "CRITICAL", "Disk dolu")
        + &kayit("09:00:01", "ERROR", "Kargo servisi kapali")
        + &kayit("09:00:02", "WARNING", "Yavas sorgu");
    let log = gecici_dosya("isaret.log", ilk.as_bytes());
    let log = log.to_str().unwrap();
    let calistir = |secenekler: &[&str]| {
        veylog(
            &[
                &["--hafiza", yol, "--hata-ver", "geri-geldi"],
                secenekler,
                &[log],
            ]
            .concat(),
        )
    };
    // Kalıpların tablodaki sırası
    let sirasi = |cikti: &str| {
        let mut kaliplar = ["Disk dolu", "Kargo servisi", "Yavas sorgu"];
        kaliplar.sort_by_key(|kalip| cikti.find(kalip));
        kaliplar.map(|kalip| kalip.split(' ').next().unwrap())
    };

    let cikti = calistir(&[]);
    assert!(metin(&cikti.stderr).contains("geri-geldi koşulu tutmaz"));
    let isaretsiz = fs::read(&hafiza).unwrap();
    // Bulunamayan ya da belirsiz bir metin: rapor yazılmaz, dosya değişmez
    for (aranan, neden) in [("yok", "geçen bir grup yok"), ("s", "3 grupta geçiyor")] {
        let cikti = calistir(&["--duzeltildi", "Disk", "--biliniyor", aranan]);
        assert_eq!(cikti.status.code(), Some(1));
        assert!(cikti.stdout.is_empty());
        let hata = metin(&cikti.stderr);
        assert!(
            hata.contains(neden) && !hata.contains("düzeltildi:"),
            "{hata}"
        );
        assert_eq!(fs::read(&hafiza).unwrap(), isaretsiz);
    }

    let cikti = calistir(&["--duzeltildi", "Disk", "--biliniyor", "Kargo servisi"]);
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: düzeltildi: Disk dolu\nveylog: biliniyor: Kargo servisi kapali\n"
    );
    let yazi = metin(&cikti.stdout);
    assert_eq!(sirasi(&yazi), ["Yavas", "Disk", "Kargo"], "{yazi}");
    for beklenen in [
        "durum: düzeltildi; raporda 2026-10-25 09:00:02 sonrasına ait kayıt yok\n",
        "durum: biliniyor\n",
        "İşaretler: 1 bilinen, 1 düzeltilen grup;",
        "Geri gelenler: yok\n",
    ] {
        assert!(yazi.contains(beklenen), "{yazi}");
    }
    // Yeniden çalıştırmak işaretleri korur
    let isaretli = fs::read(&hafiza).unwrap();
    assert!(calistir(&[]).status.success());
    assert_eq!(fs::read(&hafiza).unwrap(), isaretli);

    // İkisi de yeniden görülür: bilinen susar, düzeltilen döner
    let yeni = ilk
        + &kayit("10:00:00", "CRITICAL", "Disk dolu")
        + &kayit("10:00:01", "ERROR", "Kargo servisi kapali");
    fs::write(log, yeni).unwrap();
    let cikti = calistir(&["--karsilastir", "09:30"]);
    assert_eq!(cikti.status.code(), Some(3));
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: --hata-ver: 1 geri gelen grup\n"
    );
    let yazi = metin(&cikti.stdout);
    assert_eq!(sirasi(&yazi), ["Disk", "Yavas", "Kargo"], "{yazi}");
    assert!(yazi.contains("durum: geri geldi, 2026-10-25 09:00:02 itibarıyla düzeltilmişti\n"));
    assert!(yazi.contains("Geri gelenler: 1\n"), "{yazi}");
    // Satırların yeri değişince karşılaştırma da doğru satırı göstermeli
    let kaybolan = &yazi[yazi.find("Kaybolan").expect("kaybolan")..];
    let kaybolan = &kaybolan[..kaybolan.find("Hafıza").unwrap()];
    assert!(
        kaybolan.contains("Yavas") && !kaybolan.contains("Disk"),
        "{yazi}"
    );

    let json = metin(&calistir(&["--bicim", "json"]).stdout);
    for beklenen in [
        "\"state\": \"came_back\"",
        "\"state\": \"known\"",
        "\"came_back\": {",
    ] {
        assert!(json.contains(beklenen), "{json}");
    }
    let markdown = metin(&calistir(&["--bicim", "markdown"]).stdout);
    assert!(markdown.contains(" *durum:* biliniyor") && markdown.contains("#### Geri gelenler: 1"));

    // İşaretler kaldırılınca dosya, hiç konmamış gibidir
    let cikti = calistir(&["--isareti-kaldir", "Disk", "--isareti-kaldir", "Kargo"]);
    assert!(cikti.status.success());
    let yazi = metin(&cikti.stdout);
    assert_eq!(sirasi(&yazi), ["Disk", "Kargo", "Yavas"]);
    assert!(!yazi.contains("durum:") && !yazi.contains("İşaretler"));
    assert!(!fs::read_to_string(&hafiza).unwrap().contains("marks"));
    fs::remove_file(hafiza).unwrap();
    fs::remove_file(log).unwrap();
}

/// Beş günlük bir log: her gece 03:02'de ve her saatin yedinci dakikasında çalışan iki iş (ikincisi dört
/// saatte bir başarır), gelişigüzel gelen bir hata ve bilgi kayıtları.
fn zamanlanmis_isler() -> String {
    let mut kayitlar: Vec<(u32, &str)> = Vec::new();
    for gun in 0..5 {
        kayitlar.push((
            gun * 86_400 + 10_920 + gun % 3,
            "ERROR: Gece raporu yazilamadi",
        ));
    }
    for saat in (0..120).filter(|saat| saat % 4 != 3) {
        kayitlar.push((saat * 3_600 + 420 + saat % 5, "WARNING: Stok esitlenemedi"));
    }
    for sira in 0..200u32 {
        let an = (sira * sira * 1_733 + sira * 90_007) % 432_000;
        kayitlar.push((
            an,
            if sira % 5 == 0 {
                "CRITICAL: Odeme alinamadi"
            } else {
                "INFO: Sepet acildi"
            },
        ));
    }
    kayitlar.sort_unstable();
    kayitlar
        .iter()
        .map(|(an, mesaj)| {
            let (gun, saat, dakika) = (19 + an / 86_400, an / 3_600 % 24, an / 60 % 60);
            format!(
                "[2026-10-{gun} {saat:02}:{dakika:02}:{:02}] local.{mesaj}\n",
                an % 60
            )
        })
        .collect()
}

/// Laravel'in zamanlayıcısının yazdığı hata: istisnanın yeri her komutta aynı `vendor` dosyasıdır.
fn komut_hatasi(gun: u32, saat: u32, dakika: u32, komut: &str) -> String {
    let mesaj = format!(
        "Scheduled command ['/usr/bin/php8.3' 'artisan' {komut}] failed with exit code [1]."
    );
    let dosya = "/srv/app/vendor/laravel/framework/src/Illuminate/Console/Scheduling/ScheduleRunCommand.php:211";
    format!(
        "[2026-10-{gun} {saat:02}:{dakika:02}:01] production.ERROR: {mesaj} {{\"exception\":\"[object] (Exception(code: 0): {mesaj} at {dosya})\n[stacktrace]\n#0 {{main}}\n\"}}\n"
    )
}

/// Aynı cümleyi yazan iki zamanlanmış komut iki ayrı hatadır: satırları, düzenleri ve hafızadaki
/// yerleri ayrıdır.
#[test]
fn zamanlanmis_komutlar_ayri_hatalardir() {
    let mut log = String::new();
    for saat in 0..96 {
        let (gun, saat) = (19 + saat / 24, saat % 24);
        log += &komut_hatasi(gun, saat, 17, "stok:esitle");
        if saat % 4 == 0 {
            log += &komut_hatasi(gun, saat, 40, "sepet:temizle --gun=30");
        }
    }
    let yol = gecici_dosya("komutlar.log", log.as_bytes());
    let hafiza = gecici_dosya("komutlar-hafiza.json", b"");
    fs::remove_file(&hafiza).unwrap();
    let rapor = |yol: &PathBuf| {
        let cikti = veylog(&[
            "--bicim",
            "json",
            "--duzenli",
            "--hafiza",
            hafiza.to_str().unwrap(),
            yol.to_str().unwrap(),
        ]);
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        serde_json::from_slice::<serde_json::Value>(&cikti.stdout).unwrap()
    };
    let kaliplar = |satirlar: &serde_json::Value| {
        let satirlar = satirlar.as_array().unwrap().iter();
        satirlar
            .map(|satir| {
                format!(
                    "{} × {}",
                    satir["count"],
                    satir["pattern"].as_str().unwrap()
                )
            })
            .collect::<Vec<_>>()
    };
    let beklenen = [
        "96 × Scheduled command ['<PATH>' 'artisan' stok:esitle] failed with exit code [<NUM>].",
        "24 × Scheduled command ['<PATH>' 'artisan' sepet:temizle --gun=<NUM>] failed with exit code [<NUM>].",
    ];
    let ilk = rapor(&yol);
    assert_eq!(kaliplar(&ilk["patterns"]["rows"]), beklenen);
    assert_eq!(ilk["periodic"]["count"], 2, "{}", ilk["periodic"]);

    // Ertesi gün üçüncü bir komut da bozulur
    let yarin =
        ["stok:esitle", "yedek:al", "sepet:temizle --gun=7"].map(|ad| komut_hatasi(23, 5, 0, ad));
    fs::write(&yol, yarin.concat()).unwrap();
    assert_eq!(
        kaliplar(&rapor(&yol)["memory"]["first_seen"]["rows"]),
        ["1 × Scheduled command ['<PATH>' 'artisan' yedek:al] failed with exit code [<NUM>]."]
    );
    fs::remove_file(&hafiza).unwrap();
    fs::remove_file(&yol).unwrap();
}

/// Bir raporun düzenli hatalar bölümü; ondan sonra yalnızca hafıza bölümü gelebilir.
fn duzenli_bolum(cikti: &Output) -> String {
    assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
    let yazi = metin(&cikti.stdout);
    let bolum = &yazi[yazi.rfind("\nDüzenli tekrarlayan hatalar").unwrap()..];
    bolum[..bolum.find("\nHafıza").unwrap_or(bolum.len())].to_owned()
}

#[test]
fn duzenli_hatalar_raporu() {
    let log = zamanlanmis_isler();
    let beklenen = "
Düzenli tekrarlayan hatalar (WARNING ve üstü, en uzun dönem 1 gün): 2
  adet  seviye     ilk             son             kalıp
     5  ERROR      10-19 03:02:00  10-23 03:02:01  Gece raporu yazilamadi
                                                   düzen: her gün, 03:02; 5 turda 5 kez
    90  WARNING    10-19 00:07:00  10-23 22:07:03  Stok esitlenemedi
                                                   düzen: her saat, :07; 119 turda 90 kez
";
    let yol = gecici_dosya("duzenli.log", log.as_bytes());
    let yol_metni = yol.to_str().unwrap();
    for secenek in ["--duzenli", "--periodic"] {
        let cikti = veylog(&[secenek, yol_metni]);
        assert_eq!(duzenli_bolum(&cikti), beklenen);
        assert_eq!(metin(&cikti.stderr), "");
    }
    // Standart girdiden ve canlı izlerken de aynı
    assert_eq!(
        duzenli_bolum(&girdiyle(&["--duzenli", "-"], &log, &[])),
        beklenen
    );
    let izlenen = girdiyle(&["--izle", "--duzenli", "-"], &log, &[]);
    assert_eq!(duzenli_bolum(&izlenen), beklenen);
    // Sırası ters verilmiş iki dosyada da; yalnızca her satırın hangi dosyalardan geldiği eklenir
    let orta = log[..log.len() / 2].rfind('\n').unwrap() + 1;
    let parcalar = [
        ("duzenli-2.log", &log[orta..]),
        ("duzenli-1.log", &log[..orta]),
    ]
    .map(|(ad, parca)| gecici_dosya(ad, parca.as_bytes()));
    let [iki, bir] = parcalar.each_ref().map(|yol| yol.to_str().unwrap());
    let bolum = duzenli_bolum(&veylog(&["--duzenli", iki, bir]));
    let (dosyalar, otekiler): (Vec<&str>, Vec<&str>) =
        (bolum.split_inclusive('\n')).partition(|satir| satir.trim_start().starts_with("log: "));
    assert_eq!(dosyalar.len(), 2, "{bolum}");
    assert_eq!(otekiler.concat(), beklenen);

    // Öteki bölümlerle birlikte istenince hiçbiri değişmez: düzenler dakika dakika, ani artışlar yedi
    // dakikalık dilimlerle, karşılaştırma tek bir anla bakar
    let json = |secenekler: &[&str]| -> serde_json::Value {
        let cikti = veylog(&[secenekler, &["--bicim", "json", yol_metni]].concat());
        serde_json::from_slice(&cikti.stdout).unwrap()
    };
    let hepsi = json(&[
        "--duzenli",
        "--ani-artis",
        "7",
        "--karsilastir",
        "2026-10-21",
    ]);
    assert_eq!(hepsi["periodic"], json(&["--duzenli"])["periodic"]);
    assert_eq!(hepsi["spikes"], json(&["--ani-artis", "7"])["spikes"]);
    assert_eq!(
        hepsi["comparison"],
        json(&["--karsilastir", "2026-10-21"])["comparison"]
    );
    assert_eq!(hepsi["periodic"]["count"], 2);
    for yol in parcalar.iter().chain([&yol]) {
        fs::remove_file(yol).unwrap();
    }

    let cikti = veylog(&["--duzenli=1", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    let stderr = metin(&cikti.stderr);
    assert!(
        stderr.starts_with("veylog: --duzenli değer almaz\n"),
        "{stderr}"
    );
}

/// Bir raporun log kalitesi bölümü; her zaman sondadır.
fn kalite_bolumu(cikti: &Output) -> String {
    assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
    let yazi = metin(&cikti.stdout);
    yazi[yazi.rfind("\nLog kalitesi").unwrap()..].to_owned()
}

#[test]
fn log_kalitesi_raporu() {
    let ornek = "ornekler/laravel.log";
    let beklenen = "
Log kalitesi: 4 eksik bilgi
  İstisnasında uygulama kodundan satır olmayan hata: 1 / 18 (%5)
      Uygulamanın neresinden geldikleri bilinmez.
  Kullanıcısı yazılmamış hata: 6 / 18 (%33)
      Satırların kullanıcı sayılarında yoklar.
  Hiçbir kayda ait olmayan satır: 3
      Raporda yoklar.
  WARNING'in altındaki kayıt: 35
      Trafiği ölçmeye yetmez: --karsilastir ile bulunan artışlar yalnızca trafiğin artışı olabilir.
  Kapsam: 5 / 7 hata türü yalnızca tek seferde görüldü
      Koşullar değişmezse sonraki 9 sa 31 dk içinde bu raporda olmayan hatalardan yaklaşık 5 olay beklenir (büyük olasılıkla en çok 14).
";
    for secenekler in [
        &["--kalite"][..],
        &["--quality", "--duzenli", "--ani-artis", "5", "--ilk", "1"],
    ] {
        let cikti = veylog(&[secenekler, &[ornek]].concat());
        assert_eq!(kalite_bolumu(&cikti), beklenen);
    }
    assert!(!metin(&veylog(&[ornek]).stdout).contains("Log kalitesi"));
    // Standart girdiden, canlı izlerken ve iki dosyaya bölünmüşken de aynı
    let log = fs::read_to_string(ornek).unwrap();
    for secenekler in [&["--kalite", "-"][..], &["--izle", "--kalite", "-"]] {
        assert_eq!(kalite_bolumu(&girdiyle(secenekler, &log, &[])), beklenen);
    }
    let orta = log.find("[2026-10-24 14:55:00]").unwrap();
    let parcalar = [
        ("kalite-1.log", &log[..orta]),
        ("kalite-2.log", &log[orta..]),
    ]
    .map(|(ad, parca)| gecici_dosya(ad, parca.as_bytes()));
    let [bir, iki] = parcalar.each_ref().map(|yol| yol.to_str().unwrap());
    assert_eq!(kalite_bolumu(&veylog(&["--kalite", bir, iki])), beklenen);
    for yol in &parcalar {
        fs::remove_file(yol).unwrap();
    }

    let json = |secenekler: &[&str]| -> serde_json::Value {
        let cikti = veylog(&[&["--bicim", "json", ornek], secenekler].concat());
        serde_json::from_slice(&cikti.stdout).unwrap()
    };
    assert!(json(&[]).get("quality").is_none());
    let mut kalite = serde_json::json!({
        "error_records": 18,
        "errors_without_exception": 0,
        "errors_without_location": 1,
        "errors_without_user": 6,
        "records_below_warning": 35,
        "records_without_zone": 0,
        "unrecognized_levels": 0,
        "other_program_lines": 0,
        "orphan_lines": 3,
        "coverage": {
            "log_seconds": 34_269,
            "error_kinds": 7,
            "seen_once": 5,
            "expected_new_events": 5,
            "expected_new_events_max": 14,
            "records_of_unknown_kind": 0
        }
    });
    assert_eq!(json(&["--kalite"])["quality"], kalite);
    // Seviye filtresi trafiği ayırır; güvenli rapor kullanıcı saymaz
    kalite["records_below_warning"] = serde_json::Value::Null;
    kalite["errors_without_user"] = serde_json::Value::Null;
    let suzulmus = json(&["--kalite", "--seviye", "error", "--guvenli"]);
    assert_eq!(suzulmus["quality"], kalite);
    let hatasiz = json(&["--kalite", "--seviye", "emergency"]);
    assert_eq!(hatasiz["quality"]["error_records"], 0);
    assert!(hatasiz["quality"]["coverage"].is_null());

    let cikti = veylog(&["--kalite=1", ornek]);
    assert_eq!(cikti.status.code(), Some(2));
    let stderr = metin(&cikti.stderr);
    assert!(
        stderr.starts_with("veylog: --kalite değer almaz\n"),
        "{stderr}"
    );
}

/// İşaretli satırlar sona geçince düzenli hatalar kendi satırlarını, tablodaki sırayla gösterir.
#[test]
fn isaretler_duzenli_hatalarin_satirini_kaydirmaz() {
    let hafiza = std::env::temp_dir().join(format!("veylog-{}-duzenli.json", process::id()));
    let _ = fs::remove_file(&hafiza);
    let log = gecici_dosya("duzenli-isaret.log", zamanlanmis_isler().as_bytes());
    let bolumu = |secenekler: &[&str]| {
        let dosyalar = ["--hafiza", hafiza.to_str().unwrap(), log.to_str().unwrap()];
        duzenli_bolum(&veylog(&[&["--duzenli"], secenekler, &dosyalar].concat()))
    };
    let isaretsiz = bolumu(&[]);
    assert_eq!(isaretsiz.matches("düzen: ").count(), 2, "{isaretsiz}");
    // İlk satır (CRITICAL) düzenli değil: sona geçince düzenliler onun yerine kayar
    assert_eq!(bolumu(&["--biliniyor", "Odeme"]), isaretsiz);
    // Gece raporu sona geçince bu bölümde de stoktan sonra gelir
    let isaretli = bolumu(&["--biliniyor", "Gece raporu"]);
    let yeri = |bolum: &str, aranan: &str| bolum.find(aranan).unwrap();
    assert!(yeri(&isaretsiz, "Gece raporu") < yeri(&isaretsiz, "Stok"));
    assert!(
        yeri(&isaretli, "Stok") < yeri(&isaretli, "Gece raporu"),
        "{isaretli}"
    );
    let (_, sonra) = isaretli.split_once("Gece raporu yazilamadi\n").unwrap();
    assert!(
        sonra.contains("düzen: her gün, 03:02; 5 turda 5 kez\n"),
        "{isaretli}"
    );
    fs::remove_file(hafiza).unwrap();
    fs::remove_file(log).unwrap();
}

/// İşaretli satır sona geçince ani artış, sıçrayan kalıbı göstermeyi sürdürür.
#[test]
fn isaretler_ani_artisin_satirini_kaydirmaz() {
    let hafiza = std::env::temp_dir().join(format!("veylog-{}-sicrama.json", process::id()));
    let _ = fs::remove_file(&hafiza);
    let kayit = |dakika: u32, seviye: &str, mesaj: &str| {
        let (saat, dakika) = (9 + dakika / 60, dakika % 60);
        format!("[2026-10-25 {saat:02}:{dakika:02}:00] local.{seviye}: {mesaj}\n")
    };
    let mut log = kayit(0, "CRITICAL", "Disk dolu");
    for dakika in 0..120 {
        log += &kayit(dakika, "INFO", "Nabiz");
        if dakika == 60 {
            log += &kayit(dakika, "ERROR", "Kargo servisi kapali").repeat(40);
        }
    }
    let log = gecici_dosya("sicrama.log", log.as_bytes());
    let artislar = |secenekler: &[&str]| {
        let dosyalar = ["--hafiza", hafiza.to_str().unwrap(), log.to_str().unwrap()];
        let cikti = veylog(&[&["--ani-artis", "5"], secenekler, &dosyalar].concat());
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        let yazi = metin(&cikti.stdout);
        let bolum = &yazi[yazi.find("\nAni artışlar").unwrap()..yazi.find("\nHafıza").unwrap()];
        bolum.to_owned()
    };
    let isaretsiz = artislar(&[]);
    assert!(isaretsiz.contains("Kargo servisi kapali"), "{isaretsiz}");
    // "Disk dolu" ilk satırdı; sona geçince sıçrayan satır onun yerine kayar
    assert_eq!(artislar(&["--biliniyor", "Disk"]), isaretsiz);
    fs::remove_file(hafiza).unwrap();
    fs::remove_file(log).unwrap();
}

/// İşaretli satır sona geçince karşılaştırmanın dört listesi de kendi satırlarını göstermeyi sürdürür.
#[test]
fn isaretler_karsilastirmanin_satirlarini_kaydirmaz() {
    let hafiza = std::env::temp_dir().join(format!("veylog-{}-degisim.json", process::id()));
    let _ = fs::remove_file(&hafiza);
    let mut log = String::new();
    for dakika in 0..360 {
        let (saat, dk) = (9 + dakika / 60, dakika % 60);
        let mut kayit = |varsa: bool, seviye: &str, mesaj: &str| {
            if varsa {
                log += &format!("[2026-10-25 {saat:02}:{dk:02}:00] local.{seviye}: {mesaj}\n");
            }
        };
        let sonra = dakika >= 180;
        kayit(true, "INFO", "Nabiz");
        kayit(dakika % 180 == 60, "CRITICAL", "Disk dolu");
        kayit(!sonra && dk == 10, "ERROR", "Eski hata");
        kayit(sonra && dk == 30, "ERROR", "Yeni hata");
        kayit(
            dakika == 5 || sonra && dk % 15 == 5,
            "ERROR",
            "Kargo servisi",
        );
        kayit(
            dakika == 200 || !sonra && dk % 15 == 5,
            "ERROR",
            "Stok servisi",
        );
    }
    let log = gecici_dosya("degisim.log", log.as_bytes());
    let degisimler = |secenekler: &[&str]| {
        let dosyalar = ["--hafiza", hafiza.to_str().unwrap(), log.to_str().unwrap()];
        let cikti = veylog(&[&["--karsilastir", "12:00"], secenekler, &dosyalar].concat());
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        let yazi = metin(&cikti.stdout);
        let bolum = &yazi[yazi.find("\nKarşılaştırma").unwrap()..yazi.find("\nHafıza").unwrap()];
        bolum.to_owned()
    };
    let isaretsiz = degisimler(&[]);
    let sirayla = ["Yeni hata", "Eski hata", "Kargo servisi", "Stok servisi"];
    let satirlar = isaretsiz.lines().filter_map(|satir| {
        let kalip = |kalip: &&&str| satir.ends_with(**kalip);
        sirayla.iter().find(kalip).copied()
    });
    assert!(satirlar.eq(sirayla), "{isaretsiz}");
    // "Disk dolu" ilk satırdı; sona geçince ötekiler onun yerine kayar
    assert_eq!(degisimler(&["--biliniyor", "Disk"]), isaretsiz);
    fs::remove_file(hafiza).unwrap();
    fs::remove_file(log).unwrap();
}

/// Hafıza ilk çalıştırmada oluşur; sonrakiler yalnızca daha önce görülmeyenleri bildirir.
#[test]
fn hafiza_ilk_kez_gorulenleri_bildirir() {
    let ornek = "ornekler/laravel.log";
    let hafiza = std::env::temp_dir().join(format!("veylog-{}-hafiza.json", process::id()));
    let _ = fs::remove_file(&hafiza);
    let yol = hafiza.to_str().unwrap();
    let calistir = |secenekler: &[&str], log: &str| {
        veylog(
            &[
                &["--hafiza", yol, "--hata-ver", "ilk-kez"],
                secenekler,
                &[log],
            ]
            .concat(),
        )
    };

    // Salt okunurda dosya var olmalı: olmayan bir hafızayla "yeni hata yok" denmez
    let cikti = calistir(&["--hafiza-salt-okunur"], ornek);
    assert_eq!(cikti.status.code(), Some(1));
    assert!(cikti.stdout.is_empty());
    assert!(metin(&cikti.stderr).contains("veylog-") && !hafiza.exists());

    // İlk çalıştırma: karşılaştırılacak bir şey yok, koşul tutmaz
    let cikti = calistir(&[], ornek);
    assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
    assert!(
        metin(&cikti.stdout)
            .contains("): dosya yeni, karşılaştırılacak eski rapor yok; 24 grup kaydediliyor\n"),
        "{}",
        metin(&cikti.stdout)
    );
    // Koşul denetlenemediği için sessiz kalınmaz: CI'da dosya kaybolmuş olabilir
    assert!(
        metin(&cikti.stderr)
            .contains("dosyası yoktu, yeni oluşturuluyor; bu çalıştırmada ilk-kez koşulu tutmaz"),
        "{}",
        metin(&cikti.stderr)
    );
    let ilk = fs::read(&hafiza).unwrap();

    // Aynı log yeniden: hepsi biliniyor, dosya değişmez
    let cikti = calistir(&["--ilk", "1"], ornek);
    assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
    assert!(
        metin(&cikti.stdout).ends_with(
            "): önceden bilinen 24 grup; bu raporda görülen 24, görülmeyen 0\n\nİlk kez görülenler: yok\n"
        ),
        "{}",
        metin(&cikti.stdout)
    );
    assert_eq!(fs::read(&hafiza).unwrap(), ilk);

    // Yeni bir hata. Rapor yazılır, sonra 3 koduyla çıkılır
    let yeni = gecici_dosya(
        "hafiza-yeni.log",
        "[2026-10-25 09:00:00] local.ERROR: Kargo servisi kapalı\n[2026-10-25 09:00:01] local.INFO: Kullanıcı 9 giriş yaptı\n".as_bytes(),
    );
    let yeni = yeni.to_str().unwrap();
    let cikti = calistir(&["--hafiza-salt-okunur"], yeni);
    assert_eq!(cikti.status.code(), Some(3));
    assert_eq!(
        metin(&cikti.stderr),
        "veylog: --hata-ver: 1 ilk kez görülen grup\n"
    );
    assert!(
        metin(&cikti.stdout).ends_with(
            "bu raporda görülen 1, görülmeyen 23\n\nİlk kez görülenler: 1\n  adet  seviye     ilk       son       kalıp\n     1  ERROR      09:00:00  09:00:00  Kargo servisi kapalı\n"
        ),
        "{}",
        metin(&cikti.stdout)
    );
    assert_eq!(fs::read(&hafiza).unwrap(), ilk);

    // JSON'da da; dosya bu kez güncellenir, 3 koduyla çıkılsa da
    let cikti = calistir(&["-b", "json"], yeni);
    assert_eq!(cikti.status.code(), Some(3));
    let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    let bolum = &json["memory"];
    assert_eq!(bolum["file"], yol);
    assert_eq!(bolum["new_file"], false);
    assert_eq!(
        (&bolum["seen_groups"], &bolum["unseen_groups"]),
        (&1.into(), &23.into())
    );
    assert_eq!(bolum["first_seen"]["count"], 1);
    assert_eq!(
        bolum["first_seen"]["rows"][0]["pattern"],
        "Kargo servisi kapalı"
    );
    // Artık biliniyor
    assert!(calistir(&["-b", "markdown"], yeni).status.success());

    // Bozuk bir dosyanın üzerine yazılmaz
    fs::write(&hafiza, "{\"format\": \"baska\"}").unwrap();
    let cikti = calistir(&[], ornek);
    assert_eq!(cikti.status.code(), Some(1));
    assert!(cikti.stdout.is_empty());
    assert!(
        metin(&cikti.stderr).contains("geçerli bir veylog hafızası değil"),
        "{}",
        metin(&cikti.stderr)
    );
    assert_eq!(fs::read(&hafiza).unwrap(), b"{\"format\": \"baska\"}");
    fs::remove_file(&hafiza).unwrap();
    fs::remove_file(yeni).unwrap();
}

/// Loga `<*>` yazan biri sonraki hataları bilinen saydıramaz: `--hata-ver ilk-kez` yine 3 verir.
#[test]
fn hafiza_mesajda_yazili_jokere_kanmaz() {
    let hafiza = std::env::temp_dir().join(format!("veylog-{}-sahte.json", process::id()));
    let _ = fs::remove_file(&hafiza);
    let log = |ad: &str, icerik: &str| gecici_dosya(ad, icerik.as_bytes());
    let sahte = log(
        "sahte-joker.log",
        "[2026-10-24 09:00:00] local.INFO: Payment <*> <*> <*>\n",
    );
    let gercek = log(
        "sahte-joker-2.log",
        "[2026-10-25 09:00:00] local.CRITICAL: Payment gateway signature forged\n",
    );
    let calistir = |log: &std::path::Path| {
        let hafiza = hafiza.to_str().unwrap();
        let log = log.to_str().unwrap();
        veylog(&["--hafiza", hafiza, "--hata-ver", "ilk-kez", log])
    };
    for (log, kod) in [(&sahte, 0), (&sahte, 0), (&gercek, 3), (&gercek, 0)] {
        let cikti = calistir(log);
        assert_eq!(cikti.status.code(), Some(kod), "{}", metin(&cikti.stderr));
    }
    for dosya in [hafiza, sahte, gercek] {
        fs::remove_file(dosya).unwrap();
    }
}

/// Kalıp satırlarından "files" alanını çıkarır; payların toplamı satırın kayıt sayısıdır.
fn paylari_cikar(deger: &mut serde_json::Value) {
    match deger {
        serde_json::Value::Array(ogeler) => ogeler.iter_mut().for_each(paylari_cikar),
        serde_json::Value::Object(alanlar) => {
            if alanlar.contains_key("pattern")
                && let Some(dosyalar) = alanlar.remove("files")
            {
                let paylar = dosyalar.as_array().unwrap().iter();
                let toplam: u64 = paylar.map(|pay| pay["count"].as_u64().unwrap()).sum();
                // Ani artışta "count" yalnızca artışınkidir
                assert!(toplam >= alanlar["count"].as_u64().unwrap_or(0));
            }
            alanlar.values_mut().for_each(paylari_cikar);
        }
        _ => {}
    }
}

/// Aynı adette iki hatadan biri tek kullanıcınındır, öteki herkesin.
#[test]
fn etkilenen_kullanicilar_sayilir_ve_siralanir() {
    let mut log = String::new();
    let mut hata = |sn: u32, mesaj: &str, baglam: &str, ek: &str| {
        log += &format!(
            "[2026-12-29 10:{:02}:{:02}] production.ERROR: {mesaj} {{{baglam}\"exception\":\"[object] \
             (App\\\\{mesaj}(code: 0): {mesaj} at /srv/app/{mesaj}.php:7)\n[stacktrace]\n#0 {{main}}\n\"}}{ek}\n",
            sn / 60,
            sn % 60
        );
    };
    for sn in 0..60 {
        hata(sn, "Dongu", "\"userId\":77,", " ");
        // Son yirmisinde oturum yok
        let kullanici = format!("\"userId\":{},", sn + 1);
        hata(sn, "Kart", if sn < 40 { &kullanici } else { "" }, " ");
    }
    for sn in 0..3 {
        // Laravel'in `Context`iyle yazılan kullanıcı
        hata(sn, "Kargo", "", &format!(" {{\"user_id\":\"k-{sn}\"}}"));
        hata(sn, "Kimsesiz", "", " ");
    }
    let yol = gecici_dosya("kullanicilar.log", log.as_bytes());
    let rapor = |secenekler: &[&str]| {
        let cikti = veylog(&[secenekler, &[yol.to_str().unwrap()]].concat());
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        metin(&cikti.stdout)
    };
    let duz = rapor(&[]);
    for beklenen in [
        "kullanıcı: 1\n",
        "kullanıcı: 40 (yazan kayıt: 40/60)\n",
        "kullanıcı: 3\n",
    ] {
        assert!(duz.contains(beklenen), "{duz}");
    }
    assert_eq!(duz.matches("kullanıcı:").count(), 3, "{duz}");

    let json: serde_json::Value =
        serde_json::from_str(&rapor(&["-b", "json", "--siralama", "kullanici"])).unwrap();
    assert_eq!(json["patterns"]["sort"], "users");
    let satirlar = json["patterns"]["rows"].as_array().unwrap();
    let kalipler: Vec<_> = satirlar.iter().map(|satir| &satir["pattern"]).collect();
    assert_eq!(kalipler, ["Kart", "Kargo", "Dongu", "Kimsesiz"]);
    assert_eq!(
        satirlar[0]["users"],
        serde_json::json!({"count": 40, "estimated": false, "records": 40})
    );
    assert!(satirlar[3].get("users").is_none());

    assert!(rapor(&["-b", "markdown"]).contains("*kullanıcı:* 40 (yazan kayıt: 40/60)"));
    assert!(rapor(&["-b", "html"]).contains("<p class=\"inside\">kullanıcı: 1</p>"));
    // Numaralar hiçbir biçimde yazılmaz; güvenli raporda sayıları da
    assert!(!rapor(&["-b", "json"]).contains("k-0"));
    assert!(!rapor(&["--guvenli"]).contains("kullanıcı:"));
    fs::remove_file(yol).unwrap();
}

/// Bir hata sunucuların hangilerinde? Aynı adlı dosyalar klasörlerinden ayırt edilir; klasör
/// yazmayan çıktılarda numaralanır.
#[test]
fn hatanin_geldigi_dosyalar_gosterilir() {
    let klasor = std::env::temp_dir().join(format!("veylog-{}-sunucular", process::id()));
    let _ = fs::remove_dir_all(&klasor);
    let mut yollar = Vec::new();
    for (sunucu, redis) in [("web1", 2), ("web2", 5), ("web3", 0)] {
        fs::create_dir_all(klasor.join(sunucu)).unwrap();
        let bas = "production.ERROR: Redis koptu";
        let mut log = format!("[2026-12-29 10:0{redis}:00] production.INFO: Hazır\n");
        log.extend((0..redis).map(|sn| format!("[2026-12-29 10:10:0{sn}] {bas}\n")));
        if sunucu == "web2" {
            log += "[2026-12-29 10:11:00] production.CRITICAL: Disk dolu\n";
        }
        let yol = klasor.join(sunucu).join("laravel.log");
        fs::write(&yol, log).unwrap();
        yollar.push(yol.to_str().unwrap().to_owned());
    }
    let rapor = |secenekler: &[&str], dosya_sayisi: usize| {
        let mut argumanlar = secenekler.to_vec();
        argumanlar.extend(yollar[..dosya_sayisi].iter().map(String::as_str));
        let cikti = veylog(&argumanlar);
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        metin(&cikti.stdout)
    };
    let ayrac = std::path::MAIN_SEPARATOR;
    let duz = rapor(&[], 3);
    for beklenen in [
        format!("Disk dolu\n{:39}log: web2{ayrac}laravel.log ×1\n", ""),
        format!(
            "Redis koptu\n{:39}log: web2{ayrac}laravel.log ×5, web1{ayrac}laravel.log ×2\n",
            ""
        ),
    ] {
        assert!(duz.contains(&beklenen), "{duz}");
    }
    assert!(!rapor(&[], 1).contains("  log: "));

    let json: serde_json::Value = serde_json::from_str(&rapor(&["-b", "json"], 3)).unwrap();
    let disk = &json["patterns"]["rows"][0];
    assert_eq!(
        disk["files"],
        serde_json::json!([{"file": yollar[1], "count": 1}])
    );
    let tek: serde_json::Value = serde_json::from_str(&rapor(&["-b", "json"], 1)).unwrap();
    assert!(tek["patterns"]["rows"][0].get("files").is_none());

    let markdown = rapor(&["-b", "markdown"], 3);
    let hucre = format!("*log:* `web2{ayrac}laravel.log` ×1");
    assert!(markdown.contains(&hucre), "{markdown}");
    // Klasörler sunucunun ya da kullanıcının adını taşıyabilir
    for secenekler in [
        &["-b", "html"][..],
        &["--guvenli"],
        &["--guvenli", "-b", "json"],
    ] {
        let cikti = rapor(secenekler, 3);
        assert!(!cikti.contains("web2"), "{cikti}");
        assert!(
            cikti.contains("laravel.log (2)") || cikti.contains("laravel.log (3)"),
            "{cikti}"
        );
    }
    fs::remove_dir_all(&klasor).unwrap();
}

/// Günlük loglar: birkaç dosya tek bir log gibi özetlenir. Sonuç, kayıtların hepsi tek dosyada
/// olduğunda çıkanla aynıdır.
#[test]
fn birden_cok_dosya_tek_log_gibi_ozetlenir() {
    let klasor = std::env::temp_dir().join(format!("veylog-{}-gunluk", process::id()));
    let _ = fs::remove_dir_all(&klasor);
    fs::create_dir_all(&klasor).unwrap();
    // 1440'ar kayıt: seyrek dizinin bir bloğundan fazla. Kayıtların bir kısmı yalnızca bir günde
    let gun = |gun: u32| -> String {
        (0..1440)
            .map(|no| {
                let zaman = format!("2026-10-{gun} {:02}:{:02}:00", no / 60, no % 60);
                match no % 5 {
                    0 => format!("[{zaman}] local.ERROR: Sipariş {no} kaydedilemedi\n#0 yığın\n"),
                    1 => format!("[{zaman}] local.WARNING: Yavaş sorgu: {no}.{gun} ms\n"),
                    2 if gun == 23 && no > 1400 => {
                        format!("[{zaman}] local.CRITICAL: Disk dolu, bölüm {no}\n")
                    }
                    _ => format!("[{zaman}] local.INFO: Kullanıcı {no} giriş yaptı\n"),
                }
            })
            .collect()
    };
    let gunler = [22, 23, 24].map(gun);
    for (no, metin) in [22, 23, 24].iter().zip(&gunler) {
        fs::write(klasor.join(format!("laravel-2026-10-{no}.log")), metin).unwrap();
    }
    fs::write(klasor.join("laravel-hepsi.txt"), gunler.concat()).unwrap();
    let yol = |ad: &str| klasor.join(ad).to_str().unwrap().to_owned();
    let desen = yol("laravel-*.log");
    let ozet = |argumanlar: &[&str]| -> serde_json::Value {
        let cikti = veylog(&[&["-b", "json", "--hepsi"], argumanlar].concat());
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        assert!(cikti.stderr.is_empty(), "{}", metin(&cikti.stderr));
        serde_json::from_slice(&cikti.stdout).unwrap()
    };

    // Desen, tek tek adlar (ters sırada) ve tek dosya aynı raporu verir; filtreyle ve yeniden
    // okunan örneklerle de
    let uc_dosya = [24, 22, 23].map(|gun| yol(&format!("laravel-2026-10-{gun}.log")));
    for secenekler in [
        &[][..],
        &["--ani-artis", "30", "--son", "30sa"],
        &["--karsilastir", "2026-10-23", "--seviye", "warning"],
    ] {
        let mut tek = ozet(&[secenekler, &[&yol("laravel-hepsi.txt")]].concat());
        let mut desenle = ozet(&[secenekler, &[&desen]].concat());
        let adlarla: Vec<&str> = uc_dosya.iter().map(String::as_str).collect();
        let mut adlarla = ozet(&[secenekler, &adlarla].concat());
        assert_eq!(desenle["file"], format!("{desen} (3 files)"));
        assert_eq!(adlarla["file"], "3 files");
        let dosyalar = desenle["files"].clone();
        assert_eq!(adlarla["files"], dosyalar);
        assert_eq!(dosyalar[1]["file"], yol("laravel-2026-10-23.log"));
        assert_eq!(dosyalar[1]["records"], 1440);
        assert_eq!(dosyalar[1]["continuation_lines"], 288);
        for rapor in [&mut tek, &mut desenle, &mut adlarla] {
            let rapor = rapor.as_object_mut().unwrap();
            rapor.remove("file");
            rapor.remove("files");
        }
        for rapor in [&mut tek, &mut desenle, &mut adlarla] {
            paylari_cikar(rapor);
        }
        assert_eq!(desenle, tek, "{secenekler:?}");
        assert_eq!(adlarla, tek, "{secenekler:?}");
    }

    // Metin raporunda dosyaların payları; `--ilk` listeyi de sınırlar
    let cikti = veylog(&["--ilk", "2", &desen]);
    let rapor = metin(&cikti.stdout);
    assert!(rapor.contains(" (3 dosya): 5184 satır\n"), "{rapor}");
    assert!(
        rapor.contains("\nDosyalar:\n  satır  kayıt  dosya\n   1728   1440  "),
        "{rapor}"
    );
    assert!(
        rapor.contains("  … 1 satır daha; tümünü görmek için --hepsi\n\nSeviyeler"),
        "{rapor}"
    );
    // Desen tek bir dosyaya uyuyorsa tek ad yazılmış gibidir
    let tek = veylog(&[&yol("laravel-*-22.log")]);
    assert_eq!(tek.stdout, veylog(&[&yol("laravel-2026-10-22.log")]).stdout);

    // Standart girdi de dosyalardan biri olabilir
    let mut komut = komut()
        .args(["-b", "json", "-", &uc_dosya[0], &uc_dosya[1]])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    komut
        .stdin
        .take()
        .unwrap()
        .write_all(gunler[1].as_bytes())
        .unwrap();
    let cikti = komut.wait_with_output().unwrap();
    let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    assert_eq!(rapor["files"][1]["file"], "<standard input>");
    assert_eq!(rapor["records"], 4320);

    // Uyarılar ve hatalar dosyanın kendi adıyla
    fs::write(klasor.join("laravel-bos.log"), "düz metin\n").unwrap();
    let cikti = veylog(&[&desen]);
    assert!(cikti.status.success());
    let hatalar = metin(&cikti.stderr);
    assert!(
        hatalar.contains("laravel-bos.log içinde tanınan bir biçimde kayıt yok")
            && hatalar.lines().count() == 1,
        "{hatalar}"
    );
    let cikti = veylog(&[&uc_dosya[0], &yol("yok.log")]);
    assert_eq!(cikti.status.code(), Some(1));
    assert!(cikti.stdout.is_empty());
    assert!(metin(&cikti.stderr).contains("yok.log okunamadı"));
    // İzleme tek dosya ister
    let cikti = veylog(&["--izle", &desen]);
    assert_eq!(cikti.status.code(), Some(2));
    assert!(metin(&cikti.stderr).contains("--izle yalnızca bir dosyayı izler"));
    fs::remove_dir_all(&klasor).unwrap();
}

#[test]
fn hata_ver_kullanim_hatalari() {
    // Karşılaştırma olmadan "yeni" hiç tutmazdı: kullanım hatası
    let cikti = veylog(&["--hata-ver", "yeni", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    assert!(
        metin(&cikti.stderr).contains(
            "veylog: --hata-ver için geçersiz değer \"yeni\": --karsilastir ile birlikte verilmeli"
        ),
        "{}",
        metin(&cikti.stderr)
    );
    // Gereken seçenek sonra da yazılabilir
    let cikti = veylog(&[
        "--hata-ver",
        "ani-artış",
        "-a",
        "10",
        "ornekler/laravel.log",
    ]);
    assert_eq!(cikti.status.code(), Some(3), "{}", metin(&cikti.stderr));

    // Bilinmeyen koşul: geçerli adlar listelenir
    let cikti = varsayilan_komut()
        .args(["--fail-on", "error,gone", "ornekler/laravel.log"])
        .output()
        .unwrap();
    assert_eq!(cikti.status.code(), Some(2));
    assert!(
        metin(&cikti.stderr).contains(
            "invalid value \"error,gone\" for --fail-on: must be one of: debug, info, notice, warning, error, critical, alert, emergency, new, increased, spike, first-seen"
        ),
        "{}",
        metin(&cikti.stderr)
    );

    // İzleme bitmez: çıkış koduna hiç ulaşılmaz
    let cikti = veylog(&["--izle", "--hata-ver", "error", "ornekler/laravel.log"]);
    assert_eq!(cikti.status.code(), Some(2));
    assert!(
        metin(&cikti.stderr).contains("--hata-ver ile --izle birlikte kullanılamaz"),
        "{}",
        metin(&cikti.stderr)
    );
}

/// Erişim logu seçeneksiz okunur: seviye durumdan gelir, aynı yolun farklı yanıtları ayrı
/// satırlardır; adres, sorgu ve kullanıcı hiçbir rapora girmez.
#[test]
fn erisim_logu_kendiliginden_okunur() {
    let mut log = String::new();
    for (no, durum) in [200, 200, 404, 500, 500, 500].into_iter().enumerate() {
        log.push_str(&format!(
            "203.0.113.{no} - ali [29/Dec/2026:10:00:0{no} +0300] \"GET /siparis/{no}?anahtar=deger{no} HTTP/1.1\" {durum} 12 \"https://x.test/geldi\" \"Mozilla/5.0\"\n"
        ));
    }
    let yol = gecici_dosya("erisim.log", log.as_bytes());
    let yol_metni = yol.to_str().unwrap();
    for bicim in ["metin", "markdown", "html", "json"] {
        for guvenli in [&[][..], &["--guvenli"][..]] {
            let cikti =
                veylog(&[&["--hepsi", "--bicim", bicim][..], guvenli, &[yol_metni]].concat());
            assert!(cikti.status.success(), "{bicim}: {}", metin(&cikti.stderr));
            // Uyarı yoktur; başkasına verilen biçimlerde yalnızca `--guvenli`yi hatırlatan satır
            let hatirlatma = guvenli.is_empty() && ["markdown", "html"].contains(&bicim);
            let notlar = metin(&cikti.stderr);
            assert_eq!(notlar.lines().count(), usize::from(hatirlatma), "{notlar}");
            assert_eq!(notlar.contains("--guvenli"), hatirlatma, "{notlar}");
            let rapor = metin(&cikti.stdout);
            for gizli in ["203.0.113", "anahtar", "deger", "geldi", "Mozilla", " ali "] {
                assert!(!rapor.contains(gizli), "{bicim} {guvenli:?}: {gizli}");
            }
            let yanit = if guvenli.is_empty() {
                "HTTP 500"
            } else {
                "HTTP 5xx"
            };
            assert!(rapor.contains(yanit), "{bicim} {guvenli:?}\n{rapor}");
            assert!(!rapor.contains("uygulama kodunda bulunamadı"), "{bicim}");
        }
    }

    let cikti = veylog(&["--bicim", "json", yol_metni]);
    let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    let satirlar: Vec<_> = json["patterns"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|satir| {
            assert_eq!(satir["exception"], serde_json::Value::Null);
            assert_eq!(satir["pattern"], "GET /siparis/<NUM>");
            (
                satir["count"].as_u64().unwrap(),
                satir["level"].as_str().unwrap().to_owned(),
                satir["response"].as_str().map(str::to_owned),
            )
        })
        .collect();
    let satir = |adet, seviye: &str, yanit: Option<&str>| {
        (adet, seviye.to_owned(), yanit.map(str::to_owned))
    };
    assert_eq!(
        satirlar,
        [
            satir(3, "ERROR", Some("HTTP 500")),
            satir(1, "WARNING", Some("HTTP 404")),
            satir(2, "INFO", None),
        ]
    );
    fs::remove_file(&yol).ok();
}

/// Yüzden fazla ürünü olan bir sitenin erişim logu. Ürün adları harflidir: maske onları birleştirmez.
fn magaza_logu(gun: usize, urun: usize, ek: &[(&str, u16)]) -> String {
    let harf = |no: usize| char::from(b'a' + (no % 26) as u8);
    let mut istekler = Vec::new();
    for no in 0..urun {
        let (a, b, c) = (harf(no / 26), harf(no), harf(no * 7 + gun));
        istekler.push((format!("/{a}{b}{c}-kazak"), 200));
        istekler.push((format!("/uye/x{no}y/siparis/z{}w", no * 3), 200));
        if no % 10 == 0 {
            istekler.push(("/sepet".to_owned(), 200));
            istekler.push(("/css/site.css".to_owned(), 200));
        }
    }
    istekler.extend(ek.iter().map(|&(adres, durum)| (adres.to_owned(), durum)));
    (istekler.iter().enumerate())
        .map(|(no, (adres, durum))| {
            let (dakika, saniye) = (no / 60, no % 60);
            format!(
                "203.0.113.7 - - [{gun:02}/Dec/2026:10:{dakika:02}:{saniye:02} +0300] \"GET {adres} HTTP/1.1\" {durum} 12 \"-\" \"-\"\n"
            )
        })
        .collect()
}

/// Çok farklı adresi olan bir logda istekler tek satırda toplanmaz: satırlar adresin bölümlerine
/// göredir, hataların adresi kendi satırındadır ve hiçbir kayıt kaybolmaz.
#[test]
fn cok_adresli_erisim_logu_adreslere_gore_ayrilir() {
    let log = magaza_logu(8, 300, &[("/odeme", 500), ("/odeme", 500)]);
    let yol = gecici_dosya("magaza.log", log.as_bytes());
    let yol_metni = yol.to_str().unwrap();
    let cikti = veylog(&["--bicim", "json", "--hepsi", yol_metni]);
    let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    let satirlar = json["patterns"]["rows"].as_array().unwrap();
    let mut kaliplar: Vec<(&str, u64)> = (satirlar.iter())
        .map(|satir| {
            (
                satir["pattern"].as_str().unwrap(),
                satir["count"].as_u64().unwrap(),
            )
        })
        .collect();
    kaliplar.sort_unstable();
    assert_eq!(
        kaliplar,
        [
            ("GET /<*>", 300),
            ("GET /css/site.css", 30),
            ("GET /odeme", 2),
            ("GET /sepet", 30),
            ("GET /uye/<*>/siparis/<*>", 300),
        ]
    );
    // Değer adresin o bölümüdür, `/`siz
    let uye = (satirlar.iter())
        .find(|satir| satir["pattern"] == "GET /uye/<*>/siparis/<*>")
        .unwrap();
    assert_eq!(uye["variables"][0]["position"], 3);
    assert_eq!(uye["variables"][0]["values"][0]["value"], "x0y");
    assert_eq!(uye["variables"][0]["others"], 295);
    assert_eq!(uye["variables"][1]["position"], 5);
    assert_eq!(uye["variables"][1]["values"][1]["value"], "z3w");
    for bicim in ["metin", "markdown", "html"] {
        for guvenli in [&[][..], &["--guvenli"][..]] {
            let cikti =
                veylog(&[&["--hepsi", "--bicim", bicim][..], guvenli, &[yol_metni]].concat());
            assert!(cikti.status.success(), "{bicim}: {}", metin(&cikti.stderr));
            let rapor = metin(&cikti.stdout);
            // Güvenli rapor yalnızca bildiği kelimeleri yazar
            let acik = guvenli.is_empty();
            assert_eq!(rapor.contains("odeme"), acik, "{bicim}\n{rapor}");
            // HTML değerleri yazmaz
            let degerli = acik && bicim != "html";
            assert_eq!(rapor.contains("-kazak"), degerli, "{bicim}\n{rapor}");
            let yanit = if acik { "HTTP 500" } else { "HTTP 5xx" };
            assert!(rapor.contains(yanit), "{bicim} {guvenli:?}\n{rapor}");
        }
    }
    fs::remove_file(&yol).ok();
}

/// Ürünler her gün başkadır; hafıza yine de yalnızca gerçekten yeni olan adresi bildirir. Dün
/// `/uye/<*>/siparis/<*>` olan satır, bugün tek bir istekse de bilinir.
#[test]
fn hafiza_cok_adresli_logda_yeni_adresi_bulur() {
    let hafiza = gecici_dosya("magaza-hafiza.json", b"");
    fs::remove_file(&hafiza).unwrap();
    let gunler = [
        magaza_logu(8, 300, &[("/odeme", 500)]),
        magaza_logu(9, 250, &[("/odeme", 500), ("/uye/iade/form", 500)]),
        magaza_logu(
            10,
            0,
            &[("/uye/a1b/siparis/c2d", 200), ("/uye/a1b/adres/c2d", 200)],
        ),
    ];
    let yeniler = gunler.map(|log| {
        let yol = gecici_dosya("magaza-gun.log", log.as_bytes());
        let cikti = veylog(&[
            "--bicim",
            "json",
            "--hafiza",
            hafiza.to_str().unwrap(),
            yol.to_str().unwrap(),
        ]);
        fs::remove_file(&yol).ok();
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        let satirlar = json["memory"]["first_seen"]["rows"].as_array().unwrap();
        let kaliplar = satirlar
            .iter()
            .map(|satir| satir["pattern"].as_str().unwrap());
        kaliplar.collect::<Vec<_>>().join(", ")
    });
    // İlk günün karşılaştırılacağı bir şey yoktur
    assert_eq!(
        yeniler,
        ["", "GET /uye/iade/form", "GET /uye/a1b/adres/c2d"]
    );
    fs::remove_file(&hafiza).ok();
}

/// Java, Python ve PHP'nin logları: yığın izleri kendi kaydınındır, süzme ve yeniden okuma da
/// aynı kayıtları bulur.
#[test]
fn metin_loglari_kendiliginden_okunur() {
    let java = |dakika| {
        format!(
            "2026-10-24 10:{dakika:02}:01,123 ERROR [exec-{dakika}] com.magaza.Odeme - siparis {dakika} reddedildi\njava.sql.SQLException: a\n\tat com.magaza.Odeme.al(Odeme.java:42)\n"
        )
    };
    let python = |dakika| {
        format!(
            "[2026-10-24 10:{dakika:02}:01 +0300] [{dakika}] [ERROR] siparis {dakika} reddedildi\nTraceback (most recent call last):\nValueError: a\n"
        )
    };
    let php = |dakika| {
        format!(
            "[24-Oct-2026 10:{dakika:02}:01 UTC] PHP Fatal error:  Uncaught PDOException: siparis {dakika} in /srv/a.php:3\nStack trace:\n#0 {{main}}\n"
        )
    };
    let bicimler: [(String, _, _); 3] = [
        (
            (0..60).map(java).collect(),
            "ERROR",
            "com.magaza.Odeme: siparis <NUM> reddedildi",
        ),
        (
            (0..60).map(python).collect(),
            "ERROR",
            "siparis <NUM> reddedildi",
        ),
        (
            (0..60).map(php).collect(),
            "CRITICAL",
            "Fatal error: Uncaught siparis <NUM>",
        ),
    ];
    for (log, seviye, kalip) in bicimler {
        let yol = gecici_dosya("metin.log", log.as_bytes());
        let yol_metni = yol.to_str().unwrap();
        for (argumanlar, kayit) in [
            (&[][..], 60),
            (&["--ani-artis", "30"], 60),
            (&["--son", "9dk"], 10),
        ] {
            let cikti = veylog(&[&["--bicim", "json", yol_metni][..], argumanlar].concat());
            assert_eq!(metin(&cikti.stderr), "", "{argumanlar:?}");
            let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
            assert_eq!(json["continuation_lines"], 120, "{kalip}");
            let satir = &json["patterns"]["rows"][0];
            assert_eq!(satir["pattern"], kalip);
            assert_eq!(satir["level"], seviye, "{kalip}");
            assert_eq!(satir["count"], kayit, "{kalip} {argumanlar:?}");
        }
        fs::remove_file(&yol).ok();
    }
}

/// PostgreSQL Debian ve Ubuntu'da seviyeden önce oturumu yazar, MariaDB tek haneli saatin önüne boşluk
/// koyar: hataları bir önceki kaydın devamı sayılmaz.
#[test]
fn veritabanlarinin_hatalari_kaybolmaz() {
    let postgresql = "\
2026-11-07 09:00:01.300 UTC [812] LOG:  database system is ready to accept connections
2026-11-07 09:05:11.500 UTC [1201] magaza@magaza ERROR:  relation \"stoklar\" does not exist at character 15
2026-11-07 09:05:11.500 UTC [1201] magaza@magaza STATEMENT:  select *
\tfrom \"stoklar\" where \"id\" = $1
2026-11-07 09:07:00.000 UTC [1203] yedek@magaza FATAL:  password authentication failed for user \"yedek\"
2026-11-07 09:07:00.000 UTC [1203] yedek@magaza DETAIL:  Connection matched file \"pg_hba.conf\" line 118
";
    let jsonlog = r#"{"timestamp":"2026-11-07 09:00:01.300 UTC","pid":812,"error_severity":"LOG","message":"database system is ready to accept connections"}
{"timestamp":"2026-11-07 09:05:11.500 UTC","user":"magaza","pid":1201,"error_severity":"ERROR","state_code":"42P01","message":"relation \"stoklar\" does not exist","statement":"select 1"}
{"timestamp":"2026-11-07 09:07:00.000 UTC","user":"yedek","pid":1203,"error_severity":"FATAL","state_code":"28P01","message":"password authentication failed for user \"yedek\""}
"#;
    let mariadb = "\
2026-11-07 23:59:58 31 [Note] mariadbd: ready for connections.
2026-11-08  0:10:02 0 [ERROR] InnoDB: The innodb_system data file 'ibdata1' must be writable
2026-11-08  9:05:11 40 [Warning] Access denied for user 'yedek'@'localhost'
";
    for (log, seviyeler, devam, aralik) in [
        (
            postgresql,
            serde_json::json!({"INFO": 1, "ERROR": 1, "CRITICAL": 1}),
            3,
            ["2026-11-07 09:00:01", "2026-11-07 09:07:00"],
        ),
        (
            jsonlog,
            serde_json::json!({"INFO": 1, "ERROR": 1, "CRITICAL": 1}),
            0,
            ["2026-11-07 09:00:01", "2026-11-07 09:07:00"],
        ),
        (
            mariadb,
            serde_json::json!({"INFO": 1, "ERROR": 1, "WARNING": 1}),
            0,
            ["2026-11-07 23:59:58", "2026-11-08 09:05:11"],
        ),
    ] {
        let yol = gecici_dosya("veritabani.log", log.as_bytes());
        for cikti in [
            veylog(&["--bicim", "json", yol.to_str().unwrap()]),
            veylog_girdiyle(&["--bicim", "json", "-"], log.as_bytes()),
        ] {
            assert_eq!(metin(&cikti.stderr), "", "{log}");
            let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
            assert_eq!(json["levels"], seviyeler, "{log}");
            assert_eq!(json["continuation_lines"], devam, "{log}");
            assert_eq!(json["orphan_lines"], 0, "{log}");
            let sinirlar = ["oldest", "newest"].map(|ad| &json["time_range"][ad]);
            assert_eq!(sinirlar, aralik, "{log}");
        }
        fs::remove_file(&yol).ok();
    }
}

/// Yalnızca saat yazan bir log: günleri dosyanın tarihinden bulunur; ön tarama, yeniden okuma,
/// boru ve birden çok dosya aynı günleri bulur. İstisnanın sınıfı ve yeri de okunur.
/// .NET'in terminal biçimi metni alttaki satıra yazar; JSON'unun alanları büyük harfle başlar.
#[test]
fn dotnetin_gunlukleri_okunur() {
    let konsol = "\
2026-12-29 10:00:00 info: Magaza.Uygulama[14]
      Basladi
2026-12-29 10:00:02 fail: Magaza.Odeme[0]
      Odeme 12 alinamadi
      System.InvalidOperationException: baglanti koptu
         at Magaza.Odeme.Al(Int32 no) in /src/Odeme.cs:line 12
2026-12-29 10:00:03 fail: Magaza.Odeme[0]
      Odeme 13 alinamadi
      System.InvalidOperationException: baglanti koptu
         at Magaza.Odeme.Al(Int32 no) in /src/Odeme.cs:line 12
";
    let json = r#"{"Timestamp":"2026-12-29T10:00:00Z","EventId":14,"LogLevel":"Information","Category":"Magaza.Uygulama","Message":"Basladi"}
{"Timestamp":"2026-12-29T10:00:02Z","EventId":0,"LogLevel":"Error","Category":"Magaza.Odeme","Message":"Odeme 12 alinamadi","Exception":"System.InvalidOperationException: baglanti koptu\n   at Magaza.Odeme.Al(Int32 no) in /src/Odeme.cs:line 12"}
{"Timestamp":"2026-12-29T10:00:03Z","EventId":0,"LogLevel":"Error","Category":"Magaza.Odeme","Message":"Odeme 13 alinamadi","Exception":"System.InvalidOperationException: baglanti koptu\n   at Magaza.Odeme.Al(Int32 no) in /src/Odeme.cs:line 12"}
"#;
    for (ad, log, onek) in [("konsol", konsol, "Magaza.Odeme: "), ("json", json, "")] {
        let yol = gecici_dosya(&format!("dotnet-{ad}.log"), log.as_bytes());
        let cikti = veylog(&["--bicim", "json", "--hepsi", yol.to_str().unwrap()]);
        assert_eq!(metin(&cikti.stderr), "", "{ad}");
        let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        let satirlar = rapor["patterns"]["rows"].as_array().unwrap();
        assert_eq!((satirlar.len(), &rapor["records"]), (2, &3.into()), "{ad}");
        let hata = &satirlar[0];
        assert_eq!(hata["pattern"], format!("{onek}Odeme <NUM> alinamadi"));
        assert_eq!(hata["count"], 2);
        assert_eq!(
            hata["exception"]["class"],
            "System.InvalidOperationException"
        );
        assert_eq!(hata["exception"]["file"], "/src/Odeme.cs");
        fs::remove_file(yol).ok();
    }
}

/// Ruby, Go ve Node'un hataları: sınıf, yer ve mesaj; aynı hata tek satırda sayılır.
#[test]
fn ruby_go_ve_node_hatalari_okunur() {
    let rails = |no: u32| {
        format!(
            "\
E, [2026-12-29T10:00:0{no}.123456 #12] ERROR -- : [a{no}-b2]
[a{no}-b2] ActiveRecord::RecordNotFound (Couldn't find Siparis with 'id'=1{no}):
[a{no}-b2]
[a{no}-b2] activerecord (7.1.0) lib/active_record/core.rb:253:in `find'
[a{no}-b2] app/controllers/siparis_controller.rb:12:in `show'
"
        )
    };
    let go = |no: u32| {
        format!(
            "2026/12/29 10:00:0{no} http: panic serving 127.0.0.1:500{no}: baglanti koptu
goroutine 1{no} [running]:
net/http.(*conn).serve.func1()
\t/usr/local/go/src/net/http/server.go:1947 +0xbe
panic({{0x6b1f40?, 0xc000012345?}})
\t/usr/local/go/src/runtime/panic.go:785 +0x132
main.(*Odeme).Al(0xc00001234{no}, 0x{no})
\t/srv/magaza/odeme.go:42 +0x1d
"
        )
    };
    let node = r"TypeError: x\n    at Odeme.al (/srv/m/src/odeme.js:42:11)\n    at a (/srv/m/node_modules/express/b.js:1:2)";
    let pino = |no: u32| {
        format!(
            r#"{{"level":50,"time":179853840{no}000,"pid":1,"err":{{"type":"TypeError","message":"x","stack":"{node}"}},"msg":"odeme {no} alinamadi"}}
"#
        )
    };
    let winston = |no: u32| {
        format!(
            r#"{{"level":"error","message":"odeme {no} alinamadi","stack":"{node}","timestamp":"2026-12-29T10:00:0{no}.000Z"}}
"#
        )
    };
    let zap = |no: u32| {
        format!(
            r#"{{"level":"error","ts":179853840{no}.5,"msg":"odeme {no} alinamadi","stacktrace":"main.al\n\t/srv/magaza/odeme.go:42\nmain.main\n\t/srv/magaza/ana.go:9"}}
"#
        )
    };
    type Deneme<'a> = (&'a str, &'a dyn Fn(u32) -> String, [&'a str; 4]);
    let denemeler: [Deneme; 5] = [
        (
            "rails",
            &rails,
            [
                "Couldn't find Siparis with 'id'=<NUM>",
                "ActiveRecord::RecordNotFound",
                "app/controllers/siparis_controller.rb",
                "ERROR",
            ],
        ),
        (
            "go",
            &go,
            [
                "http: panic serving <IP>:<NUM>: baglanti koptu",
                "panic",
                "/srv/magaza/odeme.go",
                "CRITICAL",
            ],
        ),
        (
            "pino",
            &pino,
            [
                "odeme <NUM> alinamadi",
                "TypeError",
                "src/odeme.js",
                "ERROR",
            ],
        ),
        (
            "winston",
            &winston,
            [
                "odeme <NUM> alinamadi",
                "TypeError",
                "src/odeme.js",
                "ERROR",
            ],
        ),
        (
            "zap",
            &zap,
            [
                "odeme <NUM> alinamadi",
                "error",
                "/srv/magaza/odeme.go",
                "ERROR",
            ],
        ),
    ];
    for (ad, log, [kalip, sinif, dosya, seviye]) in denemeler {
        let log: String = (1..=3).map(log).collect();
        let yol = gecici_dosya(&format!("iz-{ad}.log"), log.as_bytes());
        let cikti = veylog(&["--bicim", "json", "--hepsi", yol.to_str().unwrap()]);
        fs::remove_file(yol).ok();
        assert_eq!(metin(&cikti.stderr), "", "{ad}");
        let rapor: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        let satirlar = rapor["patterns"]["rows"].as_array().unwrap();
        assert_eq!(
            (satirlar.len(), &rapor["records"]),
            (1, &3.into()),
            "{ad}: {rapor:#}"
        );
        let hata = &satirlar[0];
        assert_eq!(hata["pattern"], kalip, "{ad}");
        assert_eq!(hata["level"], seviye, "{ad}");
        assert_eq!(hata["exception"]["class"], sinif, "{ad}");
        assert_eq!(hata["exception"]["file"], dosya, "{ad}");
    }
}

#[test]
fn yalnizca_saat_yazan_log_okunur() {
    let mut log = String::from("acilis yazisi\n");
    for saat in [22, 23, 0, 1] {
        for dakika in 0..60 {
            log.push_str(&format!(
                "{saat:02}:{dakika:02}:01.123 [exec-{dakika}] ERROR com.magaza.Odeme - siparis {dakika} reddedildi\njava.sql.SQLException: a\n\tat com.magaza.Odeme.al(Odeme.java:42)\n"
            ));
        }
    }
    let yol = gecici_dosya("saatli.log", log.as_bytes());
    // 2027-01-01 23:30:00 UTC: yerel saat +03:00
    let tarih = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_846_200);
    let dosya = fs::File::options().write(true).open(&yol).unwrap();
    dosya.set_modified(tarih).unwrap();
    drop(dosya);
    let yol_metni = yol.to_str().unwrap();
    let denetle = |cikti: Output, kayit: usize, ilk: &str, notlar: usize, ad: &str| {
        let stderr = metin(&cikti.stderr);
        assert!(cikti.status.success(), "{stderr}");
        let bulunan = stderr.matches("yalnızca saat yazıyor").count();
        assert_eq!(
            (bulunan, stderr.lines().count()),
            (notlar, notlar),
            "{ad}: {stderr}"
        );
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        let satir = &json["patterns"]["rows"][0];
        assert_eq!(
            satir["pattern"],
            "com.magaza.Odeme: siparis <NUM> reddedildi"
        );
        assert_eq!(satir["count"], kayit, "{ad}");
        assert_eq!(
            satir["exception"]["class"], "java.sql.SQLException",
            "{satir}"
        );
        assert_eq!(
            satir["exception"]["file"], "com/magaza/Odeme.java",
            "{satir}"
        );
        assert!(
            json["time_range"]["oldest"]
                .as_str()
                .unwrap()
                .ends_with(ilk),
            "{ad}: {json}"
        );
    };
    for (argumanlar, kayit, ilk, notlar) in [
        (&[yol_metni][..], 240, "2027-01-01 22:00:01", 1),
        (
            &["--ani-artis", "30", yol_metni],
            240,
            "2027-01-01 22:00:01",
            1,
        ),
        (
            &["--son", "119dk", yol_metni],
            120,
            "2027-01-02 00:00:01",
            1,
        ),
        (
            &["--son", "119dk", yol_metni, "ornekler/laravel.log"],
            120,
            "2027-01-02 00:00:01",
            1,
        ),
    ] {
        let argumanlar = [&["--bicim", "json"][..], argumanlar].concat();
        denetle(
            veylog(&argumanlar),
            kayit,
            ilk,
            notlar,
            &argumanlar.join(" "),
        );
    }
    // Borunun tarihi yoktur: son kayıt şu ana en yakın günden
    for (argumanlar, kayit, ilk) in [
        (&["-"][..], 240, "22:00:01"),
        (&["--son", "119dk", "-"], 120, "00:00:01"),
    ] {
        let mut surec = komut()
            .args(["--bicim", "json"])
            .args(argumanlar)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        surec
            .stdin
            .take()
            .unwrap()
            .write_all(log.as_bytes())
            .unwrap();
        denetle(surec.wait_with_output().unwrap(), kayit, ilk, 1, "boru");
    }
    fs::remove_file(&yol).ok();
}

/// Yılı dosyanın tarihinden bulunur; ön tarama (`--son`) ve dosyanın yeniden okunması
/// (`--ani-artis`) da aynı yılı bulur.
#[test]
fn syslog_kendiliginden_okunur() {
    let mut log = String::new();
    for (gun, saat) in [("Dec 30", 10), ("Jan  2", 11), ("Jan  2", 12)] {
        for dakika in 0..60 {
            log.push_str(&format!(
                "{gun} {saat}:{dakika:02}:01 web1 sshd[{dakika}]: error: kex {dakika} failed\n"
            ));
        }
    }
    let yol = gecici_dosya("syslog", log.as_bytes());
    // 2027-01-03 00:00:00 UTC
    let tarih = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_934_400);
    fs::File::options()
        .write(true)
        .open(&yol)
        .unwrap()
        .set_modified(tarih)
        .unwrap();
    let yol_metni = yol.to_str().unwrap();
    // İki dosya olarak verilince de: her dosyanın kendi tarihi vardır
    for (argumanlar, kayit, ilk) in [
        (&[yol_metni][..], 180, "2026-12-30 10:00:01"),
        (
            &["--ani-artis", "30", yol_metni],
            180,
            "2026-12-30 10:00:01",
        ),
        (&["--son", "3sa", yol_metni], 120, "2027-01-02 11:00:01"),
        (
            &["--son", "3sa", yol_metni, yol_metni],
            120,
            "2027-01-02 11:00:01",
        ),
    ] {
        let cikti = veylog(&[&["--bicim", "json"][..], argumanlar].concat());
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        assert_eq!(metin(&cikti.stderr), "", "{argumanlar:?}");
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        let satir = &json["patterns"]["rows"][0];
        assert_eq!(satir["pattern"], "sshd: error: kex <NUM> failed");
        assert_eq!(satir["count"], kayit, "{argumanlar:?}");
        assert_eq!(satir["level"], "ERROR");
        assert_eq!(json["time_range"]["oldest"], ilk, "{argumanlar:?}");
        assert_eq!(json["time_range"]["newest"], "2027-01-02 12:59:01");
    }
    fs::remove_file(&yol).ok();
}

/// Laravel'in `syslog` sürücüsünün yazdığı kayıtlar `laravel.log`dakiyle aynı satırları verir:
/// aynı kalıp, seviye, istisna ve yer. Yığın izinin satırlarını PHP ayrı ayrı gönderir, rsyslog tek
/// satıra `#012` ile yazar, syslog-ng olduğu gibi.
#[test]
fn laravelin_syslog_kayitlari_laravel_log_gibi_okunur() {
    let kayitlar: Vec<String> = (0..30)
        .map(|no| match no % 3 {
            0 => format!(
                "[2026-12-29 10:00:{no:02}] production.ERROR: Odeme {no} alinamadi {{\"userId\":{no},\"exception\":\"[object] (App\\\\OdemeHatasi(code: 0): kart at /var/www/vendor/a/b/Z.php:88)\n[stacktrace]\n#0 /var/www/vendor/a/b/A.php(12): foo()\n#1 /var/www/app/Odeme.php(37): ode()\n#2 {{main}}\n\"}} "
            ),
            1 => format!("[2026-12-29 10:00:{no:02}] production.WARNING: Stok az {{\"urun\":{no}}} "),
            _ => format!("[2026-12-29 10:00:{no:02}] production.INFO: Giris yapildi"),
        })
        .collect();
    let satirlar = |log: &str| -> serde_json::Value {
        let yol = gecici_dosya("laravel-syslog", log.as_bytes());
        let cikti = veylog(&["--bicim", "json", yol.to_str().unwrap()]);
        fs::remove_file(&yol).ok();
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        assert_eq!(metin(&cikti.stderr), "", "{log}");
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        let mut satirlar = json["patterns"]["rows"].clone();
        for satir in satirlar.as_array_mut().unwrap() {
            // Zamanı syslog'un başlığındandır
            for alan in ["first", "last"] {
                satir.as_object_mut().unwrap().remove(alan);
            }
        }
        satirlar
    };
    let beklenen = satirlar(&(kayitlar.join("\n") + "\n"));
    assert_eq!(beklenen[0]["exception"]["file"], "app/Odeme.php");
    assert_eq!(beklenen[0]["count"], 10);
    for bas in [
        "2026-12-29T10:00:00.123456+03:00 web1 laravel[3]: ",
        "<11>1 2026-12-29T10:00:00Z web1 laravel 3 - - ",
    ] {
        let mut satir_satir = String::new();
        let mut tek_satirda = String::new();
        let mut oldugu_gibi = String::new();
        for kayit in &kayitlar {
            for satir in kayit.lines() {
                satir_satir += &format!("{bas}{satir}\n");
            }
            tek_satirda += &format!("{bas}{}\n", kayit.replace('\n', "#012"));
            oldugu_gibi += &format!("{bas}{kayit}\n");
        }
        for log in [satir_satir, tek_satirda, oldugu_gibi] {
            assert_eq!(satirlar(&log), beklenen, "{log}");
        }
    }
}

/// systemd'nin başlattığı servislerin hataları günlükte INFO önceliğiyle durur. rsyslog'un dosyası,
/// `journalctl` ve `journalctl -o json` aynı kalıpları, seviyeleri ve istisnaları verir.
#[test]
fn servislerin_gunlugu_her_yazilista_ayni_okunur() {
    let kayitlar = [
        ("mariadbd", "2026-12-29 10:00:01 0 [ERROR] disk dolu"),
        ("mariadbd", "2026-12-29 10:00:02 5 [Note] hazir"),
        (
            "dockerd",
            "time=\"2026-12-29T10:00:03+03:00\" level=warning msg=\"kapsayici yavas\"",
        ),
        ("odeme", "{\"level\":\"error\",\"msg\":\"ag kopuk\"}"),
        ("sunucu", "ERROR:magaza.odeme:banka kapali"),
        ("sunucu", "Error 500"),
        (
            "postgres",
            "[3-1] 2026-12-29 10:00:04.500 UTC [815] a@b FATAL:  parola yanlis",
        ),
        (
            "postgres",
            "[3-2] 2026-12-29 10:00:04.500 UTC [815] a@b DETAIL:  satir 118",
        ),
        (
            "nginx",
            "2026/12/29 10:00:05 [error] 12#12: *3 FastCGI sent in stderr: \"PHP message: PHP Fatal error:  Uncaught RuntimeException: Bağlantı yok in /var/www/app/Db.php:12\nStack trace:\n#0 /var/www/app/A.php(9): App\\Db->ac()\n#1 {main}\n  thrown in /var/www/app/Db.php on line 12\" while reading response header from upstream, client: 203.0.113.7",
        ),
        (
            "laravel",
            "[2026-12-29 10:00:06] production.ERROR: Odeme alinamadi {\"exception\":\"[object] (App\\\\OdemeHatasi(code: 0): kart at /var/www/vendor/a/b/Z.php:88)\n[stacktrace]\n#0 /var/www/vendor/a/b/A.php(12): foo()\n#1 /var/www/app/Odeme.php(37): ode()\n#2 {main}\n\"} ",
        ),
    ];
    let baslik = |program: &str| format!("2026-12-29T10:00:01+03:00 web1 {program}[8]: ");
    let json = |program: &str, metin: &str| {
        serde_json::json!({
            "__REALTIME_TIMESTAMP": "1798527601123456",
            "_PID": "8",
            "PRIORITY": "6",
            "SYSLOG_IDENTIFIER": program,
            "MESSAGE": metin,
        })
        .to_string()
            + "\n"
    };
    let (mut rsyslog, mut satir_satir) = (String::new(), String::new());
    let (mut gunluk, mut bolunmus) = (String::new(), String::new());
    for (program, metin) in kayitlar {
        rsyslog += &(baslik(program) + &metin.replace('\n', "#012") + "\n");
        gunluk += &json(program, metin);
        for satir in metin.lines() {
            satir_satir += &(baslik(program) + satir + "\n");
            bolunmus += &json(program, satir);
        }
    }
    let oku = |log: &str| {
        let yol = gecici_dosya("servisler", log.as_bytes());
        let cikti = veylog(&["--bicim", "json", "--hepsi", yol.to_str().unwrap()]);
        fs::remove_file(&yol).ok();
        assert_eq!(metin(&cikti.stderr), "", "{log}");
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        assert_eq!(json["orphan_lines"], 0, "{log}");
        let satirlar = json["patterns"]["rows"].as_array().unwrap();
        let mut satirlar: Vec<_> = satirlar
            .iter()
            .map(|satir| {
                let istisna = ["class", "file", "line"].map(|ad| &satir["exception"][ad]);
                let ozet = serde_json::json!([satir["level"], satir["pattern"], istisna]);
                ozet.to_string()
            })
            .collect();
        satirlar.sort();
        (json["levels"].clone(), satirlar)
    };
    let beklenen: Vec<String> = [
        r#"["CRITICAL","Fatal error: Uncaught Bağlantı yok",["RuntimeException","app/Db.php",12]]"#,
        r#"["CRITICAL","postgres: parola yanlis",[null,null,null]]"#,
        r#"["ERROR","Odeme alinamadi",["App\\OdemeHatasi","app/Odeme.php",37]]"#,
        r#"["ERROR","ag kopuk",[null,null,null]]"#,
        r#"["ERROR","mariadbd: disk dolu",[null,null,null]]"#,
        r#"["ERROR","sunucu: ERROR:magaza.odeme:banka kapali",[null,null,null]]"#,
        r#"["INFO","mariadbd: hazir",[null,null,null]]"#,
        r#"["INFO","sunucu: Error <NUM>",[null,null,null]]"#,
        r#"["WARNING","dockerd: kapsayici yavas",[null,null,null]]"#,
    ]
    .map(str::to_owned)
    .into();
    let seviyeler = serde_json::json!({"CRITICAL": 2, "ERROR": 4, "WARNING": 1, "INFO": 2});
    for log in [&rsyslog, &satir_satir, &gunluk] {
        assert_eq!(oku(log), (seviyeler.clone(), beklenen.clone()), "{log}");
    }
    // Yığın izi başka kayıtlarda kaldığı için yeri bulunmaz
    assert_eq!(oku(&bolunmus).0, seviyeler, "{bolunmus}");
}

/// nginx ve PHP-FPM, PHP'nin yazdığını kendi satırlarının içine sarar: kayıt içindekidir.
#[test]
fn nginx_ve_fpm_logundaki_php_kayitlari_kendi_loglarindaki_gibi_okunur() {
    let satirlar = |log: &str| -> Vec<(String, String, String)> {
        let yol = gecici_dosya("php-sarmali", log.as_bytes());
        let cikti = veylog(&["--bicim", "json", yol.to_str().unwrap()]);
        fs::remove_file(&yol).ok();
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        let satirlar = json["patterns"]["rows"].as_array().unwrap();
        satirlar
            .iter()
            .map(|satir| {
                let istisna = &satir["exception"];
                let yer = match istisna["class"].as_str() {
                    Some(ad) => format!("{ad} {}:{}", istisna["file"], istisna["line"]),
                    None => String::new(),
                };
                let alan = |ad: &str| satir[ad].as_str().unwrap().to_owned();
                (alan("level"), alan("pattern"), yer.replace('"', ""))
            })
            .collect()
    };
    let hata = "PHP Fatal error:  Uncaught RuntimeException: Bağlantı yok in /var/www/app/Db.php:12\nStack trace:\n#0 /var/www/app/A.php(9): App\\Db->ac()\n#1 {main}\n  thrown in /var/www/app/Db.php on line 12";
    let laravel = "[2026-12-29 10:00:02] production.ERROR: Odeme alinamadi {\"exception\":\"[object] (App\\\\OdemeHatasi(code: 0): kart at /var/www/vendor/a/b/Z.php:88)\n[stacktrace]\n#0 /var/www/vendor/a/b/A.php(12): foo()\n#1 /var/www/app/Odeme.php(37): ode()\n#2 {main}\n\"} ";
    let nginx = |metin: &str| {
        format!(
            "2026/12/29 10:00:01 [error] 12#12: *3 FastCGI sent in stderr: \"PHP message: {metin}\" while reading response header from upstream, client: 203.0.113.7, server: a, request: \"GET / HTTP/1.1\"\n"
        )
    };
    let fpm = |isci: u32, metin: &str| {
        format!(
            "[29-Dec-2026 10:00:01] WARNING: [pool www] child {isci} said into stderr: \"{metin}\"\n"
        )
    };
    let fpm_kaydi = |metin: &str| -> String { metin.lines().map(|satir| fpm(12, satir)).collect() };
    // PHP'nin ve Laravel'in kendi logları
    let beklenen = satirlar(&format!("[29-Dec-2026 10:00:01 UTC] {hata}\n{laravel}\n"));
    let yerler: Vec<&str> = beklenen.iter().map(|satir| satir.2.as_str()).collect();
    assert_eq!(
        yerler,
        [
            "RuntimeException app/Db.php:12",
            "App\\OdemeHatasi app/Odeme.php:37"
        ]
    );
    for log in [
        nginx(hata) + &nginx(laravel),
        fpm_kaydi(&format!("NOTICE: PHP message: {hata}")) + &fpm_kaydi(laravel),
    ] {
        assert_eq!(satirlar(&log), beklenen, "{log}");
        // systemd'nin günlüğünde her satır bir programdan gelir
        let gunluk: String = log
            .lines()
            .map(|satir| format!("2026-12-29T10:00:01+03:00 web1 sunucu[8]: {satir}\n"))
            .collect();
        assert_eq!(satirlar(&gunluk), beklenen, "{gunluk}");
    }

    // Bir isteğin birden çok mesajından en ağırı
    let log = nginx(
        "PHP Warning:  a in /a.php on line 3; PHP message: PHP Fatal error:  b in /b.php on line 4; PHP message: PHP Notice:  c in /c.php on line 1",
    );
    let okunan = satirlar(&log);
    assert_eq!(okunan.len(), 1);
    assert_eq!(okunan[0].0, "CRITICAL");
    assert_eq!(okunan[0].1, "Fatal error: b in /b.php on line <NUM>");

    // Başka bir işçinin satırı yığın izine karışmaz
    let kendi = fpm_kaydi(laravel);
    let yer = kendi
        .find("[29-Dec-2026 10:00:01] WARNING: [pool www] child 12 said into stderr: \"#1")
        .unwrap();
    let log = [
        &kendi[..yer],
        &fpm(13, "#1 /var/www/app/Baska.php(5): a()"),
        &kendi[yer..],
    ]
    .concat();
    assert_eq!(satirlar(&log), beklenen[1..], "{log}");

    // PHP'nin olmayan metinler ve uygulamanın düz notları sunucunun kaydı olarak kalır
    let log = nginx("elle yazılan not")
        + "2026/12/29 10:00:02 [error] 12#12: *3 FastCGI sent in stderr: \"Primary script unknown\" while reading response header from upstream, client: 203.0.113.7\n"
        + &fpm(12, "not");
    let okunan = satirlar(&log);
    assert_eq!(okunan.len(), 3, "{okunan:?}");
    assert!(
        okunan
            .iter()
            .all(|(_, kalip, _)| kalip.contains("stderr: \""))
    );
}

/// `Log::error($yanit->body())`: mesajın kendisi JSON'dur, bağlam sanılıp atılmaz. İçindeki gizli
/// değerler başka mesajlardaki gibi maskelenir. syslog'da da öyledir.
#[test]
fn mesajin_kendisi_json_olabilir() {
    for onek in ["", "2026-12-29T10:00:01+03:00 web1 laravel[812]: "] {
        let zaman = if onek.is_empty() {
            "[2026-12-29 10:00:01] "
        } else {
            ""
        };
        let log: String = (0..4)
            .map(|i| {
                format!(
                    "{onek}{zaman}production.ERROR: {{\"error\":\"card declined\",\"code\":{i},\"password\":\"gizli-{i}\"}}  \n"
                )
            })
            .collect();
        let yol = gecici_dosya("json-mesaj", log.as_bytes());
        let sonuc = veylog(&["--bicim", "json", yol.to_str().unwrap()]);
        fs::remove_file(&yol).ok();
        assert!(sonuc.status.success(), "{}", metin(&sonuc.stderr));
        let cikti = metin(&sonuc.stdout);
        assert!(!cikti.contains("gizli-"), "{cikti}");
        let json: serde_json::Value = serde_json::from_str(&cikti).unwrap();
        let satirlar = json["patterns"]["rows"].as_array().unwrap();
        assert_eq!(satirlar.len(), 1, "{cikti}");
        let kalip = satirlar[0]["pattern"].as_str().unwrap();
        assert!(
            kalip.ends_with(r#"{"error":"card declined","code":<NUM>,"password":"<SECRET>"}"#),
            "{kalip}"
        );
    }
}

/// supervisor'ın, systemd'nin ya da Docker'ın topladığı `queue:work` çıktısı: başarısız her iş kendi
/// satırındadır.
#[test]
fn kuyruk_iscisinin_ciktisi_okunur() {
    let isler = [
        "App\\Jobs\\OdemeAl",
        "App\\Jobs\\StokDus",
        "App\\Mail\\Fatura",
    ];
    let mut cikti = String::new();
    let mut saniye = 0;
    let mut satir = |son: String| {
        cikti += &format!("  2026-12-29 10:00:{saniye:02} {son}\n");
        saniye += 1;
    };
    for is in isler.iter().cycle().take(12) {
        satir(format!("{is} ................ RUNNING"));
        satir(format!("{is} ......... 12.10ms FAIL"));
    }
    for onek in [
        "",
        "isci-1  | ",
        "2026-12-29T10:00:00+03:00 web1 php[812]: ",
    ] {
        let log: String = cikti.lines().map(|s| format!("{onek}{s}\n")).collect();
        let yol = gecici_dosya("kuyruk", log.as_bytes());
        let sonuc = veylog(&["--bicim", "json", yol.to_str().unwrap()]);
        fs::remove_file(&yol).ok();
        assert!(sonuc.status.success(), "{}", metin(&sonuc.stderr));
        let json: serde_json::Value = serde_json::from_slice(&sonuc.stdout).unwrap();
        assert_eq!(json["records"], 24, "{onek}");
        let mut hatalar: Vec<_> = json["patterns"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|satir| satir["level"] == "ERROR")
            .map(|satir| (satir["pattern"].as_str().unwrap(), satir["count"].as_u64()))
            .collect();
        hatalar.sort_unstable();
        let beklenen = isler.map(|is| format!("FAIL:{is}"));
        assert_eq!(
            hatalar,
            beklenen.each_ref().map(|is| (is.as_str(), Some(4))),
            "{onek}"
        );
    }
}

/// Laravel'in `JsonFormatter`la syslog'a yazdıkları da JSON logundakiyle aynı satırları verir.
#[test]
fn laravelin_syslogdaki_jsonu_json_logu_gibi_okunur() {
    let kayitlar: Vec<String> = (0..30)
        .map(|no| {
            let (seviye, baglam) = match no % 3 {
                0 => ("ERROR", format!("{{\"userId\":{no},\"exception\":{{\"class\":\"App\\\\OdemeHatasi\",\"message\":\"kart\",\"code\":0,\"file\":\"/var/www/vendor/a/b/Z.php:88\",\"trace\":[\"/var/www/app/Odeme.php:37\"]}}}}")),
                1 => ("WARNING", format!("{{\"urun\":{no}}}")),
                _ => ("INFO", "{}".to_owned()),
            };
            format!("{{\"message\":\"{seviye} geldi {no}\",\"context\":{baglam},\"level\":100,\"level_name\":\"{seviye}\",\"channel\":\"production\",\"datetime\":\"2026-12-29T10:00:{no:02}+00:00\",\"extra\":{{}}}}")
        })
        .collect();
    let satirlar = |bas: &str, son: &str| -> serde_json::Value {
        let log: String = (kayitlar.iter())
            .map(|kayit| format!("{bas}{kayit}{son}\n"))
            .collect();
        let yol = gecici_dosya("syslog-json", log.as_bytes());
        let cikti = veylog(&["--bicim", "json", yol.to_str().unwrap()]);
        fs::remove_file(&yol).ok();
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        assert_eq!(metin(&cikti.stderr), "", "{log}");
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        let mut satirlar = json["patterns"]["rows"].clone();
        for satir in satirlar.as_array_mut().unwrap() {
            // Zamanı syslog'un başlığındandır
            for alan in ["first", "last"] {
                satir.as_object_mut().unwrap().remove(alan);
            }
        }
        satirlar
    };
    let beklenen = satirlar("", "");
    assert_eq!(beklenen[0]["exception"]["file"], "app/Odeme.php");
    assert_eq!(beklenen[0]["level"], "ERROR");
    for (bas, son) in [
        ("2026-12-29T10:00:00.123456+03:00 web1 laravel[3]: ", ""),
        ("2026-12-29T10:00:00.123456+03:00 web1 laravel[3]: ", "#012"),
        ("<11>1 2026-12-29T10:00:00Z web1 laravel 3 - - ", ""),
    ] {
        assert_eq!(satirlar(bas, son), beklenen, "{bas}");
    }
}

/// Girintili JSON ve JSON dizisi, satır başına bir nesneyle aynı raporu verir.
#[test]
fn satirlara_yayilmis_json_okunur() {
    let nesne = |no: usize, ara: &str| {
        format!(
            "{{{ara}\"time\": \"2026-12-29T10:00:{no:02}Z\",{ara}\"level\": \"error\",{ara}\"msg\": \"odeme {no} reddedildi\"{ara}}}"
        )
    };
    let tek: Vec<_> = (0..40).map(|no| nesne(no, "")).collect();
    let yayik: Vec<_> = (0..40).map(|no| nesne(no, "\n  ")).collect();
    let mut kaliplar = Vec::new();
    for log in [
        tek.join("\n"),
        yayik.join("\n"),
        format!("[\n{}\n]\n", yayik.join(",\n")),
        format!("[{}]", tek.join(",")),
    ] {
        let yol = gecici_dosya("yayik.json", log.as_bytes());
        let cikti = veylog(&["--bicim", "json", yol.to_str().unwrap()]);
        assert!(cikti.status.success(), "{}", metin(&cikti.stderr));
        assert_eq!(metin(&cikti.stderr), "", "{log}");
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        assert_eq!(json["records"], 40);
        kaliplar.push(json["patterns"].clone());
        fs::remove_file(&yol).ok();
    }
    assert!(kaliplar.iter().all(|kalip| *kalip == kaliplar[0]));
}

/// Seviyesi yazılı ama tanınmayan bir JSON kaydı atılmaz, INFO sayılır ve bildirilir.
#[test]
fn genel_json_logunda_taninmayan_seviye_bildirilir() {
    let log = "{\"time\":\"2026-12-29T10:00:01Z\",\"level\":\"SUCCESS\",\"msg\":\"a\"}\n\
               {\"time\":\"2026-12-29T10:00:02Z\",\"level\":\"fatal\",\"msg\":\"b\"}\n";
    let yol = gecici_dosya("genel.jsonl", log.as_bytes());
    let cikti = veylog(&["--bicim", "json", yol.to_str().unwrap()]);
    assert!(cikti.status.success());
    assert!(
        metin(&cikti.stderr)
            .ends_with("içinde 1 kaydın seviyesi tanınmadı; bu kayıtlar INFO sayıldı.\n"),
        "{}",
        metin(&cikti.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
    assert_eq!(json["levels"]["INFO"], 1);
    assert_eq!(json["records"], 2);
    fs::remove_file(&yol).ok();
}

/// Yaprağı dolduran bir INFO seli ve aynı istisnayla biten 900 farklı ERROR: bir kısmı karışık bir
/// satırda sayılır. Kelimeler güvenli raporda da görünenlerdendir; öteki kelimeler orada `<*>` olur
/// ve bütün mesajlar tek kalıba girerdi.
fn karisan_hatalar() -> String {
    const KELIMELER: [&str; 32] = [
        "account",
        "backup",
        "cache",
        "database",
        "email",
        "factory",
        "gateway",
        "handler",
        "image",
        "job",
        "key",
        "library",
        "machine",
        "network",
        "object",
        "package",
        "queue",
        "record",
        "schema",
        "table",
        "user",
        "value",
        "warehouse",
        "year",
        "invoice",
        "payment",
        "order",
        "printer",
        "driver",
        "folder",
        "index",
        "token",
    ];
    let mut durum = 7_u64;
    let mut kelime = || {
        durum ^= durum >> 12;
        durum ^= durum << 25;
        durum ^= durum >> 27;
        KELIMELER[(durum.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 59) as usize]
    };
    let mut log = String::new();
    for no in 0..2_100 {
        let kelimeler: Vec<&str> = (0..6).map(|_| kelime()).collect();
        let mesaj = kelimeler.join(" ");
        let (seviye, sonu) = match no < 1_200 {
            true => ("INFO", ""),
            false => (
                "ERROR",
                r#" {"exception":"[object] (App\\Hata(code: 0): x at /srv/app/A.php:9)"}"#,
            ),
        };
        log += &format!(
            "[2026-10-24 10:{:02}:{:02}] local.{seviye}: request failed {mesaj}{sonu}\n",
            no / 60,
            no % 60
        );
    }
    log
}

/// Uyarının altındaki komut, kabuğun böleceği gibi argümanlarına bölünmüş.
fn onerilen_komut(rapor: &str) -> Option<Vec<String>> {
    let bas = rapor.find("Ayrı görmek için: ")? + "Ayrı görmek için: ".len();
    let komut = rapor[bas..].lines().next()?;
    let mut argumanlar = Vec::new();
    for (sira, parca) in komut.split('"').enumerate() {
        match sira % 2 {
            1 => argumanlar.push(parca.to_string()),
            _ => argumanlar.extend(parca.split_whitespace().map(str::to_string)),
        }
    }
    Some(argumanlar)
}

#[test]
fn onerilen_komut_hatalari_kendi_satirinda_gosterir() {
    let log = karisan_hatalar();
    let dosya = gecici_dosya("karisan hatalar.log", log.as_bytes());
    let ek = gecici_dosya(
        "ek.log",
        b"[2026-10-24 09:00:00] local.ERROR: Disk dolu kiraz-bahcesi\n",
    );
    let env = gecici_dosya("onerilen.env", b"DB_PASSWORD=kiraz-bahcesi\n");
    let [dosya, ek, env] = [&dosya, &ek, &env].map(|yol| yol.to_str().unwrap());

    for (argumanlar, hatalar) in [
        (&["--ilk", "5", dosya][..], 900),
        (&[dosya, "-b", "markdown", ek], 901),
        // Aralık da yinelenir: ikinci dosyadaki hata dışarıda kalır
        (&["--baslangic", "2026-10-24 10:15", ek, dosya], 900),
        (&["--gizli-dosya", env, dosya, ek], 901),
    ] {
        let rapor = metin(&veylog(argumanlar).stdout);
        assert!(rapor.contains("Uyarı"), "{argumanlar:?}: {rapor}");
        let onerilen =
            onerilen_komut(&rapor.replace('`', "")).unwrap_or_else(|| panic!("komut yok: {rapor}"));
        assert_eq!(onerilen[0], "veylog");
        let onerilen: Vec<&str> = onerilen[1..].iter().map(String::as_str).collect();
        let cikti = veylog(&onerilen);
        assert!(cikti.status.success(), "{onerilen:?}");
        let yeni = metin(&cikti.stdout);
        assert!(
            !yeni.contains("Uyarı") && !yeni.contains("Karışık"),
            "{yeni}"
        );
        // İlk raporun gizlediğini önerilen komut da gizler
        let gizli = argumanlar.contains(&"--gizli-dosya");
        let gorunen = hatalar == 901 && !gizli;
        assert_eq!(yeni.contains("kiraz-bahcesi"), gorunen, "{yeni}");
        let json = veylog(&[&onerilen[..], &["-b", "json"]].concat());
        let json: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
        let seviyeler = serde_json::json!({ "ERROR": hatalar });
        assert_eq!(json["levels"], seviyeler, "{argumanlar:?}");
        // Birkaçı kelimeleri rastlantıyla benzediği için aynı kalıptadır
        let satirlar = json["patterns"]["groups"].as_u64().unwrap();
        assert!(satirlar > 880, "{argumanlar:?}: {satirlar}");
    }
    for yol in [dosya, ek, env] {
        fs::remove_file(yol).ok();
    }
}

/// Aynı ad verilerek yeniden okunamayan ya da yolu gizlenen bir log: komut yerine eklenecek
/// seçenekler yazılır.
#[test]
fn yinelenemeyen_cagrida_eklenecek_secenekler_yazilir() {
    let log = karisan_hatalar();
    let mut surec = komut()
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("veylog çalıştırılamadı");
    let mut girdi = surec.stdin.take().unwrap();
    girdi.write_all(log.as_bytes()).unwrap();
    drop(girdi);
    let standart = metin(&surec.wait_with_output().unwrap().stdout);

    let dosya = gecici_dosya("gizli musteri.log", log.as_bytes());
    let dosya = dosya.to_str().unwrap();
    let guvenli = metin(&veylog(&["--guvenli", dosya]).stdout);
    let maskeli = metin(&veylog(&["--maskele", "MUSTERI=Zeynep", dosya]).stdout);
    for rapor in [&standart, &guvenli, &maskeli] {
        assert!(
            rapor.contains("sonuna şunu ekleyerek yeniden çalıştırın: --seviye error --hepsi\n"),
            "{rapor}"
        );
        assert!(!rapor.contains(": veylog "), "{rapor}");
    }
    let klasor = std::env::temp_dir();
    assert!(!guvenli.contains(klasor.to_str().unwrap()), "{guvenli}");
    assert!(!maskeli.contains("Zeynep"), "{maskeli}");

    // Söylenen yapılınca hatalar ayrılır
    let sonra = metin(&veylog(&["--guvenli", dosya, "--seviye", "error", "--hepsi"]).stdout);
    assert!(!sonra.contains("Uyarı"), "{sonra}");
    fs::remove_file(dosya).ok();
}

/// `--ayri-yaz` ile yazılacak, daha olmayan bir dosya.
fn liste_yolu(ad: &str) -> PathBuf {
    let yol = std::env::temp_dir().join(format!("veylog-{}-{ad}", process::id()));
    assert!(!yol.exists());
    yol
}

/// Listenin satırları: başlıktan sonrakiler, sütunlarına ayrılmış.
fn liste_satirlari(liste: &str) -> Vec<Vec<&str>> {
    let satirlar = liste.lines().filter(|satir| !satir.starts_with('#'));
    satirlar.map(|satir| satir.split('\t').collect()).collect()
}

/// Listedeki kayıtların sayısı.
fn listedekiler(liste: &str) -> u64 {
    let satirlar = liste_satirlari(liste);
    satirlar.iter().map(|s| s[1].parse::<u64>().unwrap()).sum()
}

fn standart_girdiden(argumanlar: &[&str], girdi: &[u8]) -> Output {
    let mut surec = komut()
        .args(argumanlar)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("veylog çalıştırılamadı");
    let mut yazilan = surec.stdin.take().unwrap();
    yazilan.write_all(girdi).unwrap();
    drop(yazilan);
    surec.wait_with_output().unwrap()
}

#[test]
fn kendi_satiri_olmayan_hatalar_dosyaya_yazilir() {
    let log = karisan_hatalar();
    let dosya = gecici_dosya("ayri.log", log.as_bytes());
    let dosya = dosya.to_str().unwrap();
    let json = veylog(&["-b", "json", dosya]);
    let json: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let beklenen = json["patterns"]["without_own_row"]["error"]["records"]
        .as_u64()
        .unwrap();
    assert!(beklenen > 300, "{beklenen}");

    let liste = liste_yolu("ayri-liste.txt");
    let liste = liste.to_str().unwrap();
    // Liste raporu değiştirmez; tablonun sınırı, sırası ve karşılaştırma da listeyi
    for argumanlar in [
        &["--ayri-yaz", liste, dosya][..],
        &["--write-unshown", liste, "--top", "1", "-s", "count", dosya],
        &["-k", "2026-10-24 10:25", dosya, "--ayri-yaz", liste],
        &["-", "--ayri-yaz", liste],
    ] {
        let listesiz: Vec<&str> = (argumanlar.iter().copied())
            .filter(|arguman| !["--ayri-yaz", "--write-unshown", liste].contains(arguman))
            .collect();
        let girdi = match argumanlar[0] {
            "-" => log.as_bytes(),
            _ => b"",
        };
        let cikti = standart_girdiden(argumanlar, girdi);
        assert!(cikti.status.success(), "{argumanlar:?}");
        assert_eq!(
            metin(&cikti.stdout),
            metin(&standart_girdiden(&listesiz, girdi).stdout),
            "{argumanlar:?}"
        );
        let hatalar = metin(&cikti.stderr);
        let not =
            format!("Not: kendi satırı olmayan {beklenen} önemli kaydın maskeli listesi: {liste}");
        assert!(hatalar.contains(&not), "{hatalar}");

        let yazilan = fs::read_to_string(liste).unwrap();
        assert!(
            yazilan.starts_with(&format!(
                "# TAMAM: raporda kendi satırı olmayan, ERROR ve üstündeki {beklenen} kayıt; "
            )),
            "{yazilan}"
        );
        assert_eq!(listedekiler(&yazilan), beklenen, "{argumanlar:?}");
        for satir in liste_satirlari(&yazilan) {
            // Mesaj logda o saniyede gerçekten vardır
            let [seviye, _, ilk, _, mesaj] = satir[..] else {
                panic!("beş sütun: {satir:?}");
            };
            assert!(log.contains(&format!("[{ilk}] local.{seviye}: {mesaj} {{")));
        }
        fs::remove_file(liste).unwrap();
    }

    // Seviye filtresi seli eler: her hatanın satırı vardır, liste boştur ama yazılır
    let cikti = veylog(&["--seviye", "error", "--ayri-yaz", liste, dosya]);
    let hatalar = metin(&cikti.stderr);
    assert!(hatalar.contains("liste boş: "), "{hatalar}");
    let yazilan = fs::read_to_string(liste).unwrap();
    assert!(yazilan.starts_with("# TAMAM: ERROR ve üstündeki her kaydın"));
    assert_eq!(listedekiler(&yazilan), 0);
    fs::remove_file(liste).unwrap();
    fs::remove_file(dosya).unwrap();
}

#[test]
fn liste_var_olan_bir_dosyaya_yazilmaz() {
    let log = gecici_dosya("ayri-var.log", karisan_hatalar().as_bytes());
    let var = gecici_dosya("ayri-var.txt", b"eski liste");
    let klasor = std::env::temp_dir();
    for hedef in [&var, &log, &klasor] {
        let cikti = veylog(&["--ayri-yaz", hedef.to_str().unwrap(), log.to_str().unwrap()]);
        assert_eq!(cikti.status.code(), Some(1), "{hedef:?}");
        assert!(cikti.stdout.is_empty());
        let hatalar = metin(&cikti.stderr);
        assert!(hatalar.contains("zaten var; --ayri-yaz"), "{hatalar}");
    }
    assert_eq!(fs::read(&var).unwrap(), b"eski liste");
    assert_eq!(fs::read(&log).unwrap(), karisan_hatalar().as_bytes());

    let olmayan = klasor.join("olmayan-klasor").join("liste.txt");
    let cikti = veylog(&[
        "--ayri-yaz",
        olmayan.to_str().unwrap(),
        log.to_str().unwrap(),
    ]);
    assert_eq!(cikti.status.code(), Some(1));
    assert!(metin(&cikti.stderr).contains("yazılamadı, kendi satırı olmayan"));

    // Gösterdiği dosya olmayan bir bağlantı: dosya orada da oluşmaz
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let baglanti = liste_yolu("ayri-baglanti.txt");
        let hedef = liste_yolu("ayri-baglanti-hedefi.txt");
        symlink(&hedef, &baglanti).unwrap();
        let cikti = veylog(&[
            "--ayri-yaz",
            baglanti.to_str().unwrap(),
            log.to_str().unwrap(),
        ]);
        assert_eq!(cikti.status.code(), Some(1));
        assert!(!hedef.exists());
        fs::remove_file(&baglanti).unwrap();

        veylog(&[
            "--ayri-yaz",
            baglanti.to_str().unwrap(),
            log.to_str().unwrap(),
        ]);
        let izin = fs::metadata(&baglanti).unwrap().permissions().mode();
        assert_eq!(izin & 0o777, 0o600);
        fs::remove_file(&baglanti).unwrap();
    }
    fs::remove_file(&log).unwrap();
    fs::remove_file(&var).unwrap();
}

/// Rapor hesaplanamadıysa liste de kalmaz: aynı komut yeniden çalıştırılabilir.
#[test]
fn raporsuz_biten_calistirmadan_liste_kalmaz() {
    let log = gecici_dosya("ayri-raporsuz.log", karisan_hatalar().as_bytes());
    let bozuk = gecici_dosya(
        "ayri-bozuk.log.gz",
        b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\x03abc",
    );
    let hafiza = liste_yolu("ayri-hafiza.json");
    let liste = liste_yolu("ayri-raporsuz.txt");
    let [log, bozuk, hafiza, liste_adi] =
        [&log, &bozuk, &hafiza, &liste].map(|yol| yol.to_str().unwrap());
    for (argumanlar, kod) in [
        (&["olmayan.log"][..], 1),
        (&[log, "olmayan.log"], 1),
        (&[bozuk], 1),
        (&[log, bozuk], 1),
        (&["--son", "1g", log, bozuk], 1),
        (&["-k", "2030-01-01", log], 2),
        (&["-k", "2030-01-01", log, log], 2),
        (
            &["--hafiza", hafiza, "--biliniyor", "olmayan kalıp", log],
            1,
        ),
    ] {
        let cikti = veylog(&[&["--ayri-yaz", liste_adi][..], argumanlar].concat());
        assert_eq!(cikti.status.code(), Some(kod), "{argumanlar:?}");
        assert!(cikti.stdout.is_empty(), "{argumanlar:?}");
        assert!(!liste.exists(), "{argumanlar:?}");
    }
    fs::remove_file(log).unwrap();
    fs::remove_file(bozuk).unwrap();
}

#[test]
fn liste_ile_kullanilamayan_secenekler() {
    let liste = liste_yolu("ayri-kullanim.txt");
    let adi = liste.to_str().unwrap();
    // Aynı dosya, başka yazılışla
    let baska_adi = (liste.parent().unwrap().join("."))
        .join(liste.file_name().unwrap())
        .into_os_string();
    for (argumanlar, beklenen) in [
        (
            &["--arayuz"][..],
            "--ayri-yaz ile --arayuz birlikte kullanılamaz: ",
        ),
        (
            &["--hafiza", baska_adi.to_str().unwrap()],
            "--ayri-yaz ve --hafiza için ayrı dosyalar verin",
        ),
    ] {
        let cikti =
            veylog(&[&["--ayri-yaz", adi, "ornekler/laravel.log"][..], argumanlar].concat());
        assert!(!liste.exists(), "{argumanlar:?}");
        assert_eq!(cikti.status.code(), Some(2), "{argumanlar:?}");
        let hatalar = metin(&cikti.stderr);
        assert!(hatalar.contains(beklenen), "{hatalar}");
    }
    for deger in ["", "-"] {
        let cikti = veylog(&["--ayri-yaz", deger, "ornekler/laravel.log"]);
        assert_eq!(cikti.status.code(), Some(2));
        assert!(metin(&cikti.stderr).contains("bir dosya yolu olmalı"));
    }
}

/// Raporu okuyan program erken kapanınca da (`| head`) liste tamdır ve söylenir.
#[test]
fn rapor_yarida_kesilse_de_liste_tamdir() {
    let log = gecici_dosya("ayri-kesik.log", karisan_hatalar().as_bytes());
    let liste = liste_yolu("ayri-kesik.txt");
    let mut surec = komut()
        .args(["--hepsi", "--ayri-yaz"])
        .args([&liste, &log])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("veylog çalıştırılamadı");
    drop(surec.stdout.take());
    let cikti = surec.wait_with_output().unwrap();
    assert_eq!(cikti.status.code(), Some(0));
    let hatalar = metin(&cikti.stderr);
    assert!(
        hatalar.starts_with("Not: kendi satırı olmayan "),
        "{hatalar}"
    );
    let yazilan = fs::read_to_string(&liste).unwrap();
    assert!(yazilan.starts_with("# TAMAM: "));
    fs::remove_file(liste).unwrap();
    fs::remove_file(log).unwrap();
}

/// Liste raporun gizlediğini gösteremez.
#[test]
fn listede_gizli_deger_yoktur() {
    // Kelimelerin sayısı ve yeri değişmez: aynı hatalar karışık satırda kalır
    let log = karisan_hatalar()
        .replace(" account", " kiraz-bahcesi")
        .replace(" backup", " MUSTERI-Zeynep")
        .replace(" driver", " ali@ornek.com");
    let dosya = gecici_dosya("ayri-gizli.log", log.as_bytes());
    let env = gecici_dosya("ayri-gizli.env", b"DB_PASSWORD=kiraz-bahcesi\n");
    let liste = liste_yolu("ayri-gizli.txt");
    let [dosya, env, liste_adi] = [&dosya, &env, &liste].map(|yol| yol.to_str().unwrap());
    for (argumanlar, yok, var) in [
        (
            &[][..],
            &["ali@"][..],
            &["kiraz-bahcesi", "MUSTERI-Zeynep", "<EPOSTA>"][..],
        ),
        (
            &["--gizli-dosya", env],
            &["ali@", "kiraz"],
            &["<GIZLI>", "MUSTERI-Zeynep"],
        ),
        (
            &["--maskele", "MUSTERI=MUSTERI-\\w+"],
            &["ali@", "Zeynep"],
            &["kiraz-bahcesi", "<MUSTERI>"],
        ),
        (
            &["--guvenli"],
            &["ali@", "kiraz", "Zeynep", "ayri-gizli"],
            &["request failed ", "<*>"],
        ),
    ] {
        let cikti = veylog(&[&["--ayri-yaz", liste_adi, dosya][..], argumanlar].concat());
        assert!(cikti.status.success(), "{argumanlar:?}");
        let yazilan = fs::read_to_string(&liste).unwrap();
        fs::remove_file(&liste).unwrap();
        assert!(listedekiler(&yazilan) > 0, "{argumanlar:?}: {yazilan}");
        for metin in yok {
            assert!(!yazilan.contains(metin), "{argumanlar:?}: {metin}");
        }
        for metin in var {
            assert!(yazilan.contains(metin), "{argumanlar:?}: {metin}");
        }
    }
    fs::remove_file(dosya).unwrap();
    fs::remove_file(env).unwrap();
}

/// Önceki istisnaları olan hatalar da birer satırdır; istisnalarından hiçbir şey listeye girmez.
#[test]
fn onceki_istisnali_hatalar_listelenir() {
    let mut no = 0;
    let log: String = karisan_hatalar()
        .replace(" account", " kiraz-bahcesi")
        .replace(" backup", " MUSTERI-Zeynep")
        .split_inclusive('\n')
        .map(|satir| match satir.strip_suffix(")\"}\n") {
            None => satir.to_owned(),
            Some(bas) => {
                no += 1;
                format!(
                    "{bas})\n[stacktrace]\n#0 {{main}}\n\n[previous exception] [object] (App\\\\Onceki{}(code: 0): sifre kiraz-bahcesi at /srv/app/B.php:7)\n[stacktrace]\n#0 {{main}}\n\"}} \n",
                    no % 3
                )
            }
        })
        .collect();
    let dosya = gecici_dosya("ayri-onceki.log", log.as_bytes());
    let env = gecici_dosya("ayri-onceki.env", b"DB_PASSWORD=kiraz-bahcesi\n");
    let liste = liste_yolu("ayri-onceki.txt");
    let [dosya, env, liste_adi] = [&dosya, &env, &liste].map(|yol| yol.to_str().unwrap());
    for (secenekler, yok) in [
        (&[][..], &[][..]),
        (&["--gizli-dosya", env], &["kiraz"]),
        (&["--maskele", "MUSTERI=MUSTERI-\\w+"], &["Zeynep"]),
        (&["--guvenli"], &["kiraz", "Zeynep"]),
        (
            &[
                "--guvenli",
                "--gizli-dosya",
                env,
                "--maskele",
                "M=MUSTERI-\\w+",
            ],
            &["kiraz", "Zeynep"],
        ),
    ] {
        let argumanlar = [
            &["--ayri-yaz", liste_adi, "-b", "json", dosya][..],
            secenekler,
        ]
        .concat();
        let cikti = veylog(&argumanlar);
        assert!(cikti.status.success(), "{secenekler:?}");
        let json: serde_json::Value = serde_json::from_slice(&cikti.stdout).unwrap();
        // Zincirler gerçekten okundu
        assert!(metin(&cikti.stdout).contains("Onceki") || secenekler[0] == "--guvenli");
        let beklenen = json["patterns"]["without_own_row"]["error"]["records"].as_u64();
        let yazilan = fs::read_to_string(&liste).unwrap();
        fs::remove_file(&liste).unwrap();
        assert_eq!(Some(listedekiler(&yazilan)), beklenen, "{secenekler:?}");
        assert!(beklenen > Some(200), "{secenekler:?}");
        for metin in [&["Onceki", "sifre", "exception", "/srv"], yok].concat() {
            assert!(!yazilan.contains(metin), "{secenekler:?}: {metin}");
        }
    }
    fs::remove_file(dosya).unwrap();
    fs::remove_file(env).unwrap();
}

/// Birkaç dosya ve sıkıştırılmış bir dosya tek bir log gibidir.
#[test]
fn liste_birkac_dosyadan() {
    let log = karisan_hatalar();
    let (sel, hatalar) = log.split_at(log.find("local.ERROR").unwrap() - 22);
    let sel = gecici_dosya("ayri-sel.log", sel.as_bytes());
    let hatalar = gecici_dosya("ayri-hatalar.log.gz", &gzip(hatalar.as_bytes()));
    let bir = gecici_dosya("ayri-bir.log", log.as_bytes());
    let liste = liste_yolu("ayri-birkac.txt");
    let [sel, hatalar, bir, liste_adi] =
        [&sel, &hatalar, &bir, &liste].map(|yol| yol.to_str().unwrap());
    let mut yazilanlar = Vec::new();
    for dosyalar in [&[bir][..], &[hatalar, sel]] {
        let cikti = veylog(&[&["--ayri-yaz", liste_adi][..], dosyalar].concat());
        assert!(cikti.status.success(), "{dosyalar:?}");
        yazilanlar.push(fs::read_to_string(&liste).unwrap());
        fs::remove_file(&liste).unwrap();
    }
    assert!(listedekiler(&yazilanlar[0]) > 300);
    assert_eq!(yazilanlar[0], yazilanlar[1]);
    for yol in [sel, hatalar, bir] {
        fs::remove_file(yol).unwrap();
    }
}
