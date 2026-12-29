//! xz, bzip2 ve zstd: gerçek araçların yazdığı dosyalar, kesilmiş ve bozulmuş halleri.

use std::io::Cursor;

use super::*;

fn coz_hex(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2)
        .map(|no| u8::from_str_radix(&hex[2 * no..2 * no + 2], 16).unwrap())
        .collect()
}

fn borudan_ac(veri: &[u8]) -> io::Result<Vec<u8>> {
    let mut acik = Vec::new();
    borudan(Box::new(Cursor::new(veri.to_vec())))?.read_to_end(&mut acik)?;
    Ok(acik)
}

fn hatasi(sonuc: io::Result<Vec<u8>>) -> AciciHatasi {
    hata_nedeni(&sonuc.unwrap_err()).unwrap()
}

/// Bir dosya gibi açılır ve gezilebilir.
fn gezilebilir(veri: Vec<u8>) -> Box<dyn Okunan> {
    let tur = Tur::bul(&veri).unwrap();
    icini_ac(turu_ac(Cursor::new(veri), tur).unwrap())
        .unwrap()
        .0
}

/// Araçların sıkıştırdığı metin.
fn metin() -> Vec<u8> {
    (0..60)
        .flat_map(|no| {
            let sayi = no * 7919 % 1000;
            format!("[2026-12-29 10:{no:02}:00] production.ERROR: odeme {sayi} reddedildi\n")
                .into_bytes()
        })
        .collect()
}

mod ornekler;
use ornekler::*;

const ORNEKLER: [(&str, &str); 7] = [
    ("xz", XZ),
    ("xz --check=sha256 --lzma2=lc=1,lp=2,pb=0", XZ_SHA256),
    ("xz --check=crc32 --block-size=2000", XZ_BLOKLU),
    ("bzip2", BZIP2),
    ("zstd -19 --check", ZSTD),
    ("zstd -1", ZSTD_HIZLI),
    ("pzstd: atlanan çerçeve ve iki çerçeve", ZSTD_IKI),
];

#[test]
fn araclarin_yazdigi_acilir() {
    let beklenen = metin();
    for (arac, hex) in ORNEKLER {
        let sikisik = coz_hex(hex);
        assert!(borudan_ac(&sikisik).unwrap() == beklenen, "{arac}");
        let mut acik = gezilebilir(sikisik);
        for yer in [beklenen.len(), 0, 1000, 999, beklenen.len(), 3000] {
            acik.seek(SeekFrom::Start(yer as u64)).unwrap();
            let mut kalan = Vec::new();
            acik.read_to_end(&mut kalan).unwrap();
            assert!(kalan == beklenen[yer..], "{arac}: {yer}");
        }
    }
}

/// Nereden kesilirse kesilsin hatadır; iki çerçevenin arası dışında.
#[test]
fn yarim_dosya_hatadir() {
    let beklenen = metin();
    for (arac, hex) in ORNEKLER {
        let sikisik = coz_hex(hex);
        let mut tam = 0;
        for son in 6..sikisik.len() {
            match borudan_ac(&sikisik[..son]) {
                Ok(acik) => {
                    assert!(
                        beklenen.starts_with(&acik) && hex == ZSTD_IKI,
                        "{arac}: {son}"
                    );
                    tam += 1;
                }
                Err(hata) => {
                    let nedeni = hata_nedeni(&hata);
                    assert_eq!(nedeni, Some(AciciHatasi::Yarim), "{arac}: {son}");
                }
            }
        }
        assert!(tam <= 2, "{arac}");
    }
}

/// Hangi baytı bozulursa bozulsun yanlış metin çıkmaz. zstd'nin sağlaması yoksa bozulma
/// anlaşılmayabilir: o dosyada yalnızca program çökmemelidir.
#[test]
fn bozuk_dosya_yanlis_metin_vermez() {
    let beklenen = metin();
    let dene = &|(arac, hex): (&str, &str)| {
        let sikisik = coz_hex(hex);
        let saglamali = ![ZSTD_HIZLI, ZSTD_IKI].contains(&hex);
        // Baştaki imza bozulursa dosya düz sayılır
        for yer in 6..sikisik.len() {
            for bozan in [1, 0x10, 0x80, 0xff] {
                let mut bozuk = sikisik.clone();
                bozuk[yer] ^= bozan;
                if let Ok(acik) = borudan_ac(&bozuk) {
                    assert!(!saglamali || acik == beklenen, "{arac}: {yer}");
                }
            }
        }
    };
    std::thread::scope(|kapsam| {
        for ornek in ORNEKLER {
            kapsam.spawn(move || dene(ornek));
        }
    });
}

#[test]
fn art_arda_ve_ic_ice() {
    let beklenen = metin();
    let iki_kez = beklenen.repeat(2);
    for (arac, hex) in ORNEKLER {
        let sikisik = coz_hex(hex);
        assert!(borudan_ac(&sikisik.repeat(2)).unwrap() == iki_kez, "{arac}");
        let mut acik = gezilebilir(sikisik.repeat(2));
        for yer in [beklenen.len() + 5, 5] {
            acik.seek(SeekFrom::Start(yer as u64)).unwrap();
            let mut kalan = Vec::new();
            acik.read_to_end(&mut kalan).unwrap();
            assert!(kalan == iki_kez[yer..], "{arac}: {yer}");
        }
        // Ardında başka bir şey varsa
        let ekli = [&sikisik[..], b"abcdefgh"].concat();
        assert_eq!(hatasi(borudan_ac(&ekli)), AciciHatasi::Bozuk, "{arac}");
    }
    let ic_ice = coz_hex(ZSTD_ICINDE_XZ);
    assert!(borudan_ac(&ic_ice).unwrap() == beklenen);
    let mut acik = Vec::new();
    gezilebilir(ic_ice).read_to_end(&mut acik).unwrap();
    assert!(acik == beklenen);
}

#[test]
fn desteklenmeyen_ozellikler_soylenir() {
    assert_eq!(
        hatasi(borudan_ac(&coz_hex(XZ_SUZGECLI))),
        AciciHatasi::Desteklenmez
    );
    // Sözlük numarası 5 olan bir çerçeve
    let sozluklu = [&zstd::BASI[..], &[1, 0, 5, 1, 0, 0]].concat();
    assert_eq!(hatasi(borudan_ac(&sozluklu)), AciciHatasi::Desteklenmez);
    // Karıştırılmış bir bzip2 bloğu: CRC'den sonraki bit
    let mut karisik = coz_hex(BZIP2);
    karisik[14] |= 0x80;
    assert_eq!(hatasi(borudan_ac(&karisik)), AciciHatasi::Desteklenmez);
    assert_eq!(
        hatasi(borudan_ac(b"PK\x03\x04abcdef")),
        AciciHatasi::ZipAkisi
    );
}

#[test]
fn bos_dosyalar() {
    for hex in [
        "fd377a585a000004e6d6b446000000001cdf44211fb6f37d010000000004595a",
        "425a683917724538509000000000",
        "28b52ffd2400010000 99e9d851",
    ] {
        let sikisik = coz_hex(&hex.replace(' ', ""));
        assert!(borudan_ac(&sikisik).unwrap().is_empty(), "{hex}");
    }
}

#[test]
fn duz_satirlar_sikisik_sayilmaz() {
    for duz in [
        &b"BZh9 ile baslayan"[..],
        b"BZh",
        b"\xfd7zX",
        b"(\xb5/",
        b"Pazar",
    ] {
        assert_eq!(borudan_ac(duz).unwrap(), duz);
    }
}

/// Gerçek araçların yazdığı büyük dosyalar: `VEYLOG_ACICI_KLASORU`ndaki her `ad.xz`, `ad.bz2`,
/// `ad.zst` ve `ad.gz` yanındaki `ad` ile aynı olmalıdır.
#[test]
#[ignore = "VEYLOG_ACICI_KLASORU ister"]
fn klasordeki_dosyalar_acilir() {
    let klasor = std::env::var_os("VEYLOG_ACICI_KLASORU").unwrap();
    let mut sayi = 0;
    for girdi in std::fs::read_dir(klasor).unwrap() {
        let yol = girdi.unwrap().path();
        let uzanti = yol
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if !["xz", "bz2", "zst", "gz"].contains(&&*uzanti) {
            continue;
        }
        // `ad.secenekler.xz`
        let duz = std::fs::read(yol.with_extension("").with_extension("")).unwrap();
        let mut akis = Akis::ac(File::open(&yol).unwrap(), false).unwrap();
        assert!(matches!(akis, Akis::Sikisik(..)), "{}", yol.display());
        let mut acik = Vec::with_capacity(duz.len());
        if let Err(hata) = akis.read_to_end(&mut acik) {
            panic!("{}: {hata}", yol.display());
        }
        assert!(acik == duz, "{}", yol.display());
        for yer in [
            duz.len() / 2,
            duz.len() / 3,
            (duz.len() / 3 + 7).min(duz.len()),
        ] {
            akis.seek(SeekFrom::Start(yer as u64)).unwrap();
            let mut parca = vec![0; 1000.min(duz.len() - yer)];
            akis.read_exact(&mut parca).unwrap();
            assert!(
                parca == duz[yer..yer + parca.len()],
                "{}: {yer}",
                yol.display()
            );
        }
        sayi += 1;
    }
    assert!(sayi > 0);
    eprintln!("{sayi} dosya");
}

/// `klasordeki_dosyalar_acilir`ın dosyaları rastgele yerlerinden bozulunca: program çökmez,
/// sağlamalı dosyalar yanlış metin vermez. Sağlamasız dosyaların adında `none` ya da çift bir
/// zstd düzeyi (`z2`) vardır.
#[test]
#[ignore = "VEYLOG_ACICI_KLASORU ister"]
fn klasordeki_dosyalar_bozulunca() {
    let klasor = std::env::var_os("VEYLOG_ACICI_KLASORU").unwrap();
    let mut durum = 0x9e37_79b9_7f4a_7c15_u64;
    let mut rastgele = move |sinir: usize| {
        durum ^= durum << 13;
        durum ^= durum >> 7;
        durum ^= durum << 17;
        (durum >> 11) as usize % sinir
    };
    let (mut hatali, mut ayni, mut anlasilmayan) = (0, 0, 0);
    for girdi in std::fs::read_dir(klasor).unwrap() {
        let yol = girdi.unwrap().path();
        let ad = yol.file_name().unwrap().to_string_lossy().into_owned();
        let sikisik = std::fs::read(&yol).unwrap();
        if ![".xz", ".bz2", ".zst"].iter().any(|son| ad.ends_with(son)) || sikisik.len() < 20 {
            continue;
        }
        let duz = std::fs::read(yol.with_extension("").with_extension("")).unwrap();
        for _ in 0..12 {
            let mut bozuk = sikisik.clone();
            for _ in 0..1 + rastgele(3) {
                let yer = 6 + rastgele(bozuk.len() - 6);
                bozuk[yer] ^= 1 + rastgele(255) as u8;
            }
            match borudan_ac(&bozuk) {
                Err(hata) => {
                    assert!(hata_nedeni(&hata).is_some(), "{ad}: {hata}");
                    hatali += 1;
                }
                Ok(acik) if acik == duz => ayni += 1,
                Ok(_) => {
                    let saglamasiz = [
                        ".none.", ".z-", ".z2.", ".z4.", ".z6.", ".z22.", ".akis.", ".iki.",
                    ];
                    assert!(saglamasiz.iter().any(|ek| ad.contains(ek)), "{ad}");
                    anlasilmayan += 1;
                }
            }
        }
    }
    eprintln!("{hatali} hata, {ayni} aynı, {anlasilmayan} sağlamasız dosyada anlaşılmayan");
}
