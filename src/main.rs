//! veylog: Laravel log dosyalarını özetleyen komut satırı aracı.

#[cfg(test)]
mod accuracy_parity;
#[cfg(test)]
mod accuracy_source_formats;
mod acici;
mod ani_artis;
mod artisan;
mod ayri_liste;
mod bicim_onerisi;
mod butce;
mod columns;
mod datetime;
mod depo;
mod distinct;
mod dosya_payi;
mod drain;
mod duzenli;
mod filtre;
mod gate;
mod genel_log;
mod girdiler;
mod gizli;
mod gorunmeyen;
mod guven;
mod hafiza;
mod html;
mod istek_logu;
mod istisna_metni;
mod izle;
mod json;
mod json_blok;
mod json_okuyucu;
mod kalite;
mod karsilastirma;
mod kayit;
mod komut_satiri;
mod kullanici;
mod lang;
#[cfg(test)]
mod laravel_gercek;
#[cfg(test)]
mod laravel_lab;
mod logfmt;
mod markdown;
mod mask;
mod metin;
mod metin_logu;
mod ogrenme;
mod okuyucu;
#[cfg(test)]
mod olay_lab;
mod paralel;
mod parmak_izi;
mod rapor;
mod saatli;
mod satir_bicimi;
mod semantic;
mod stats;
mod surum;
mod susma;
mod syslog;
mod tanik;
mod time_format;
mod tui;
mod yigin_izi;
mod yilsiz;
mod zarf;
mod zincir;

use std::borrow::Cow;
use std::collections::HashMap;
use std::env;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, IsTerminal, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use acici::Akis;
use ayri_liste::AyriListe;
use bicim_onerisi::Oneri;
use datetime::{DateTime, TimePoint};
use depo::{Depo, DepoAyarlari};
use filtre::FiltreHatasi;
use gorunmeyen::Cagri;
use hafiza::isaret::IsaretHatasi;
use hafiza::{Hafiza, HafizaHatasi};
use karsilastirma::Nokta;
use kayit::KayitAlici;
use komut_satiri::{Bicim, DIL_DEGISKENLERI, Komut, SecenekHatasi, Secenekler};
use lang::Lang;
use okuyucu::{Kopyalayan, OkumaSonucu, OrnekIstegi, OrnekKaynagi, YenidenOkuyucu};
use rapor::{DosyaOzeti, Ozet, OzetHatasi, RaporAyarlari, gorunur};
use satir_bicimi::SatirBicimi;

/// Dosya adı yerine `-` verilince raporda gösterilen ad.
fn standart_girdi_adi() -> &'static str {
    lang::pick("<standart girdi>", "<standard input>")
}

/// JSON çıktısında standart girdinin adı: JSON dilden bağımsızdır ve İngilizcedir, her dilde
/// bu yazılır.
const STANDART_GIRDI_JSON: &str = "<standard input>";

/// Okuma tamponunun boyu. Satırlar tampondan kopyalanmadan bulunur; büyük bir tampon daha az
/// sistem çağrısı demektir.
pub(crate) const TAMPON: usize = 1 << 16;

fn main() {
    // `args_os`: argümanları işletim sisteminin verdiği ham haliyle alır. `args` ise geçerli
    // UTF-8 olmayan bir argümanda (Linux'ta dosya adları herhangi bir bayt dizisi olabilir)
    // programı çökertir. `skip(1)`: ilk argüman programın kendi adıdır.
    let argumanlar: Vec<OsString> = env::args_os().skip(1).collect();
    dil_sec(&argumanlar);
    let mut cagri = Cagri::default();
    let mut secenekler = match komut_satiri::ayristir_kaydederek(argumanlar, &mut cagri) {
        Ok(Komut::Ozet(secenekler)) => *secenekler,
        Ok(Komut::Yardim) => {
            yazma_sonucunu_denetle(io::stdout().write_all(komut_satiri::yardim_metni().as_bytes()));
            return;
        }
        Ok(Komut::Surum) => {
            yazma_sonucunu_denetle(writeln!(
                io::stdout(),
                "veylog {}",
                env!("CARGO_PKG_VERSION")
            ));
            return;
        }
        Err(hata) => kullanim_hatasi(&hata),
    };
    // Dosya okunmadan önce: büyük bir log boşuna özetlenmesin
    if secenekler.arayuz && !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
        kullanim_hatasi(&SecenekHatasi::ArayuzTerminalIster);
    }
    gizli_dosyalari_oku(&mut secenekler);
    let bicim = secenekler.rapor.satir_bicimi.clone();
    // Dosya adları: desenler genişletilir. Sonunda tek dosya kaldıysa her şey tek bir ad
    // yazılmış gibidir
    let adlar: Vec<PathBuf> = std::iter::once(&secenekler.dosya)
        .chain(&secenekler.ek_dosyalar)
        .cloned()
        .collect();
    let dosyalar = girdiler::coz(&adlar).unwrap_or_else(|hata| {
        eprintln!("veylog: {}", bicim.gizle(&hata.to_string()));
        process::exit(1);
    });
    if dosyalar.len() > 1 && secenekler.izleme.is_some() {
        kullanim_hatasi(&SecenekHatasi::IzlemeTekDosyaIzler);
    }
    if dosyalar.iter().all(|yol| gorunmeyen::yeniden_okunur(yol)) {
        secenekler.rapor.cagri = cagri.yazilabilir(&secenekler.rapor);
    }
    secenekler.dosya.clone_from(&dosyalar[0]);
    let dosyalar = girdiler::arsivleri_ac(dosyalar);
    // Bir arşiv canlı izlenemez; içinde kaç dosya olduğu değil, bu söylenir
    let cok_dosya = dosyalar.len() > 1 && secenekler.izleme.is_none();
    // `-` standart girdidir: `zcat laravel-2026-10-24.log.gz | veylog -`
    let standart_girdi = !cok_dosya && secenekler.dosya.as_os_str() == "-";
    let yol = if standart_girdi {
        Path::new(standart_girdi_adi())
    } else {
        secenekler.dosya.as_path()
    };
    // Yolun mesajlarda gösterilecek hali: geçersiz UTF-8 baytları �, kontrol karakterleri
    // sembol olur (Linux'ta bir dosya adı ESC de içerebilir)
    let yol_metni = if cok_dosya {
        girdiler::basligi(&adlar, dosyalar.len(), lang::current())
    } else {
        yol.display().to_string()
    };
    let yol_metni = bicim.gizle(&yol_metni);
    let gosterilen_yol = gorunur(&yol_metni);

    if let Some(izleme) = secenekler.izleme {
        let sonuc = if secenekler.arayuz {
            tui::watch(&secenekler, izleme, &yol_metni, &gosterilen_yol)
        } else {
            izle::calistir(
                &secenekler,
                izleme,
                standart_girdi,
                &yol_metni,
                &gosterilen_yol,
            )
        };
        if let Err(hata) = sonuc {
            hata_bildir(hata, &gosterilen_yol);
        }
        return;
    }

    // Hafıza logdan önce okunur: bozuksa büyük bir log boşuna özetlenmesin
    let mut hafiza = secenekler.hafiza.as_ref().map(|secenek| {
        Hafiza::ac(secenek).unwrap_or_else(|hata| hafiza_hatasi(&secenek.dosya, &bicim, &hata))
    });
    if let (Some(hafiza), Some(degerler)) = (&mut hafiza, bicim.gizli()) {
        hafiza.gizle(|metin| degerler.gizle(metin).into_owned());
    }
    if let Some(uyari) = hafiza
        .as_ref()
        .and_then(|hafiza| hafiza.ayar_uyarisi(&secenekler.rapor))
    {
        eprintln!("{uyari}");
    }
    if let Some(hafiza) = &hafiza {
        secenekler.rapor.duzeltilmeler = hafiza.duzeltilmeler();
    }

    // Liste de: oluşturulamıyorsa log boşuna okunmasın. Dosya adları çözüldükten sonra: `*.log`
    // onu da okumasın
    let mut liste = secenekler.rapor.ayri_yaz.as_ref().map(|dosya| {
        AyriListe::ac(dosya).unwrap_or_else(|hata| {
            eprintln!("{}", liste_hatasi(dosya, &bicim, &hata));
            process::exit(1);
        })
    });
    let sonuc = if cok_dosya {
        coklu_ozet_cikar(
            &secenekler,
            &dosyalar,
            &yol_metni,
            &gosterilen_yol,
            &mut liste,
        )
    } else {
        ozet_cikar(
            &secenekler,
            standart_girdi,
            &yol_metni,
            &gosterilen_yol,
            &mut liste,
        )
    };
    let mut ozet = match sonuc {
        Ok(ozet) => ozet,
        Err(hata) => {
            // `exit` düşürmez: yarım liste burada silinir
            drop(liste);
            hata_bildir(hata, &gosterilen_yol)
        }
    };
    // Paylaşılacak raporda dosyanın klasörleri (kullanıcı adı, müşteri) yazılmaz
    let adlar = if secenekler.rapor.guvenli {
        let mut yalinlar: Vec<String> = (ozet.dosyalar.iter())
            .map(|dosya| yalin_ad(Path::new(&dosya.ad)))
            .collect();
        rapor::numarala(&mut yalinlar);
        for (dosya, ad) in ozet.dosyalar.iter_mut().zip(yalinlar) {
            dosya.ad = ad;
        }
        ozet.dosya_adlari_degisti();
        let adlar: Vec<PathBuf> = adlar.iter().map(|ad| yalin_ad(ad).into()).collect();
        ozet.dosya = if cok_dosya {
            girdiler::basligi(&adlar, dosyalar.len(), lang::current())
        } else {
            yalin_ad(yol)
        };
        ozet.dosyayi_koy(bicim.gizle(&ozet.dosya).into_owned());
        adlar
    } else {
        adlar
    };
    if let Some(gizleyici) = &ozet.gizleyici {
        if let Some(uyari) = gizleyici.uyari() {
            eprintln!("{uyari}");
        }
        if let Some(hafiza) = &mut hafiza {
            let satirlar = &ozet.analiz.satirlar;
            let satirda = |gizlenen: &str| satirlar.iter().any(|satir| satir.kalip == gizlenen);
            hafiza.gizle(|metin| gizleyici.hatirlanani_gizle(metin, satirda));
        }
    }
    let mut isaretlenenler = Vec::new();
    if let Some(hafiza) = &mut hafiza {
        let son = ozet.zaman_araligi.map(|(_, son)| son);
        isaretlenenler = hafiza.isaretle(&ozet.analiz, son).unwrap_or_else(|hata| {
            liste.take().into_iter().for_each(AyriListe::vazgec);
            isaret_hatasi(&hata)
        });
        if let Some(isaretler) = hafiza.satir_isaretleri(&ozet.analiz) {
            ozet.isaretle(isaretler);
        }
    }
    ozet.hafiza = hafiza
        .as_ref()
        .map(|hafiza| hafiza.karsilastir(&ozet.analiz));
    // Dosya hataları ve uyarılar buraya kadar yazıldı. Arayüz ayrı bir ekranda açılır;
    // kapanınca uyarılar yerinde durur.
    if secenekler.arayuz {
        if let Err(hata) = tui::run(ozet) {
            hata_bildir(Hata::Arayuz(hata), &gosterilen_yol);
        }
        return;
    }
    if standart_girdi && secenekler.bicim == Bicim::Json {
        ozet.dosya = STANDART_GIRDI_JSON.to_owned();
    }
    if cok_dosya && secenekler.bicim == Bicim::Json {
        let baslik = girdiler::basligi(&adlar, dosyalar.len(), Lang::En);
        ozet.dosyayi_koy(bicim.gizle(&baslik).into_owned());
        for dosya in &mut ozet.dosyalar {
            if dosya.ad == standart_girdi_adi() {
                dosya.ad = STANDART_GIRDI_JSON.to_owned();
            }
        }
        ozet.dosya_adlari_degisti();
    }

    let mut cikti = BufWriter::new(io::stdout().lock());
    let yazildi = match secenekler.bicim {
        Bicim::Metin => rapor::metin_yaz(&mut cikti, &ozet),
        Bicim::Json => json::yaz(&mut cikti, &ozet),
        Bicim::Markdown => markdown::yaz(&mut cikti, &ozet),
        Bicim::Html => html::yaz(&mut cikti, &ozet),
    };
    // Tamponda kalan son satırlar `flush` ile yazılır; varsa hatası da burada ortaya çıkar.
    // `and_then`: yazma başarılıysa flush'ı da dene, ilk hatayı döndür.
    let yazildi = yazildi.and_then(|()| cikti.flush());
    // Rapor yazılamadıysa da listenin sonucu söylenir
    let mut liste_yazildi = true;
    if let (Some(liste), Some(dosya)) = (liste, &secenekler.rapor.ayri_yaz) {
        let ad = gosterilen_dosya(dosya, &bicim);
        let ad = (ozet.gizleyici.as_ref()).map_or(ad.clone(), |gizleyici| gizleyici.gizle(&ad));
        let sonuc = liste.notu(&ad);
        liste_yazildi = sonuc.is_ok();
        let notu = sonuc.unwrap_or_else(|hata| liste_hatasi(dosya, &bicim, &hata));
        eprintln!("{notu}");
    }
    yazma_sonucunu_denetle(yazildi);
    if matches!(secenekler.bicim, Bicim::Markdown | Bicim::Html) && !secenekler.rapor.guvenli {
        eprintln!("{}", paylasma_notu());
    }

    let hafizali = (secenekler.hata_ver.iter()).find(|kosul| kosul.needs() == Some("--hafiza"));
    if ozet.hafiza.as_ref().is_some_and(|hafiza| hafiza.yeni_dosya)
        && let (Some(hafiza), Some(&kosul)) = (&hafiza, hafizali)
    {
        eprintln!("{}", hafiza_yoktu_uyarisi(&hafiza.yolu(), kosul));
    }
    // Hafıza rapordan sonra güncellenir: rapor yazılamadıysa kullanıcı yeni hataları görmemiştir,
    // sonraki çalıştırmada yine ilk kez sayılmalıdırlar
    if let (Some(hafiza), Some(secenek)) = (hafiza, &secenekler.hafiza) {
        let yolu = hafiza.yolu();
        match hafiza.guncelle(&ozet.analiz, &ozet.ayarlar) {
            Ok(0) => {}
            Ok(atilan) => eprintln!("{}", hafiza_siniri_uyarisi(&yolu, atilan)),
            Err(hata) => hafiza_hatasi(&secenek.dosya, &bicim, &hata),
        }
        // Dosya yazıldıktan sonra: yazılamadıysa hiçbiri işaretlenmemiştir
        for isaretlenen in isaretlenenler {
            eprintln!("veylog: {isaretlenen}");
        }
    }

    if !liste_yazildi {
        process::exit(1);
    }

    // `--fail-on`: rapor yazıldıktan sonra; tutan koşullar standart hataya
    let tutanlar = gate::evaluate(&secenekler.hata_ver, &ozet);
    if !tutanlar.is_empty() {
        eprintln!("veylog: {}", gate::message(&tutanlar));
        process::exit(gate::EXIT_CODE);
    }
}

/// Kullanım hatasını yazar ve 2 koduyla çıkar; dosya ve çıktı hataları 1 ile biter. Böylece
/// programı çağıran bir betik hatanın türünü ayırt edebilir. Mesaj kullanıcının yazdığı
/// argümanları içerebilir; içlerindeki kontrol karakterleri terminale ham gitmesin.
fn kullanim_hatasi(hata: &SecenekHatasi) -> ! {
    eprintln!("veylog: {}", gorunur(&hata.to_string()));
    eprintln!("{}", komut_satiri::kullanim());
    eprintln!(
        "{}",
        lang::pick(
            "Ayrıntılar için: veylog --dil tr --yardim",
            "For details: veylog --help"
        )
    );
    process::exit(2);
}

/// `--gizli-dosya`: değerleri okur, satırların biçimine ekler. Logdan önce: okunamayan bir dosyayla log
/// gizlenmeden özetlenmesin, hata 1 koduyla çıkar.
fn gizli_dosyalari_oku(secenekler: &mut Secenekler) {
    if secenekler.gizli_dosyalar.is_empty() {
        return;
    }
    let gosterilen = |yol: &Path| gorunur(&yol.display().to_string()).into_owned();
    let okunan = gizli::oku(&secenekler.gizli_dosyalar).unwrap_or_else(|(dosya, hata)| {
        eprintln!("veylog: {}: {hata}", gosterilen(dosya));
        process::exit(1);
    });
    let yollar: Vec<String> = (secenekler.gizli_dosyalar.iter())
        .map(|dosya| gosterilen(dosya))
        .collect();
    eprintln!("{}", okunan.notu(&lang::list(&yollar)));
    if let Some(degerler) = okunan.degerler {
        let bicim = &mut secenekler.rapor.satir_bicimi;
        *bicim = bicim.gizleyen(degerler);
    }
}

/// HTML ve Markdown raporlar çoğu kez başkasına verilir; `--guvenli` verilmediyse yazılır.
fn paylasma_notu() -> &'static str {
    lang::pick(
        "Not: bu rapor logdan alıntılar içerir; başkasına verilecek rapor için --guvenli kullanın.",
        "Note: this report quotes the log; for one to share, use --safe.",
    )
}

/// Yolun son parçası: `/home/ali/magaza/laravel.log` → `laravel.log`.
fn yalin_ad(yol: &Path) -> String {
    let ad = yol.file_name().unwrap_or(yol.as_os_str());
    ad.to_string_lossy().into_owned()
}

/// Dosyanın mesajlarda gösterilecek adı.
fn gosterilen_dosya(yol: &Path, bicim: &SatirBicimi) -> String {
    let yol = yol.display().to_string();
    gorunur(&bicim.gizle(&yol)).into_owned()
}

/// Hafıza dosyası kullanılamadı: hatayı yazar ve 1 koduyla çıkar.
fn hafiza_hatasi(yol: &Path, bicim: &SatirBicimi, hata: &HafizaHatasi) -> ! {
    eprintln!("veylog: {}: {hata}", gosterilen_dosya(yol, bicim));
    process::exit(1);
}

/// `--ayri-yaz`ın dosyası yazılamadı: hata mesajı.
fn liste_hatasi(yol: &Path, bicim: &SatirBicimi, hata: &io::Error) -> String {
    let (yol, secenek) = (
        gosterilen_dosya(yol, bicim),
        lang::option_name("--ayri-yaz"),
    );
    let var = hata.kind() == io::ErrorKind::AlreadyExists;
    match (lang::current(), var) {
        (Lang::Tr, true) => format!(
            "veylog: {yol} zaten var; {secenek} var olan bir dosyanın üzerine yazmaz, başka bir ad verin"
        ),
        (Lang::En, true) => format!(
            "veylog: {yol} already exists; {secenek} does not overwrite a file, give another name"
        ),
        (Lang::Tr, false) => {
            format!("veylog: {yol} yazılamadı, kendi satırı olmayan kayıtların listesi yok: {hata}")
        }
        (Lang::En, false) => format!(
            "veylog: cannot write {yol}, there is no list of the records without a separate row: {hata}"
        ),
    }
}

/// İşaretlenecek grup bulunamadı: hatayı yazar ve 1 koduyla çıkar. Rapor yazılmaz, dosya değişmez.
fn isaret_hatasi(hata: &IsaretHatasi) -> ! {
    eprintln!("veylog: {hata}");
    process::exit(1);
}

/// `--fail-on first-seen` ya da `came-back` istendi ama hafıza dosyası yoktu: koşul denetlenemedi. CI'da
/// önbellekten geri gelmeyen bir dosya sessizce "yeni hata yok" gibi görünmesin.
fn hafiza_yoktu_uyarisi(gosterilen_yol: &str, kosul: gate::Condition) -> String {
    let kosul = kosul.shown_name();
    match lang::current() {
        Lang::Tr => format!(
            "Uyarı: {gosterilen_yol} dosyası yoktu, yeni oluşturuluyor; bu çalıştırmada {kosul} koşulu tutmaz."
        ),
        Lang::En => format!(
            "Warning: {gosterilen_yol} did not exist and is being created; the {kosul} condition cannot hold in this run."
        ),
    }
}

/// Hafıza dolduğu için eski gruplar atıldı.
fn hafiza_siniri_uyarisi(gosterilen_yol: &str, atilan: usize) -> String {
    match lang::current() {
        Lang::Tr => format!(
            "Uyarı: {gosterilen_yol} doldu; en uzun süredir görülmeyen {atilan} grup atıldı, yeniden görülürlerse ilk kez görülmüş sayılırlar."
        ),
        Lang::En => format!(
            "Warning: {gosterilen_yol} is full; dropped the {} not seen for the longest time. If they come back they will count as first seen.",
            lang::counted(atilan, "", "group", "groups")
        ),
    }
}

/// Arayüzün dilini seçer: `--lang` (`--dil`), yoksa `VEYLOG_LANG`, yoksa `VEYLOG_DIL`, yoksa
/// İngilizce. Dolu olan ilk ortam değişkeni geçerlidir; değeri tanınmıyorsa ve `--lang`
/// verilmediyse iki dilde bir uyarı yazılır: değişkeni yazan büyük olasılıkla bir dil seçmek
/// istiyordu.
fn dil_sec(argumanlar: &[OsString]) {
    let arguman_dili = komut_satiri::dil_bul(argumanlar);
    let ortam = DIL_DEGISKENLERI.into_iter().find_map(|ad| {
        env::var(ad)
            .ok()
            .filter(|deger| !deger.trim().is_empty())
            .map(|deger| (ad, deger))
    });
    let ortam_dili = ortam.as_ref().and_then(|(_, deger)| Lang::parse(deger));
    lang::set(arguman_dili.or(ortam_dili).unwrap_or_default());
    if arguman_dili.is_none()
        && ortam_dili.is_none()
        && let Some((ad, deger)) = ortam
    {
        eprintln!(
            "Warning / Uyarı: {ad}=\"{}\" not recognized / tanınmadı; en, tr",
            gorunur(&deger)
        );
    }
}

/// Özet çıkarılırken olabilecek hatalar.
pub(crate) enum Hata {
    /// Girdi okunamadı.
    Okuma(io::Error),
    /// Birden çok dosyadan birindeki hata, dosyanın gösterilen adıyla.
    Dosyada(Box<Hata>, String),
    /// Standart girdinin geçici kopyası yazılamadı.
    Kopya(io::Error),
    /// Filtrenin aralığı boş.
    Filtre(FiltreHatasi),
    Ozet(OzetHatasi),
    /// Çıktı yazılamadı (canlı izlemede her çizim yazılır).
    Yazma(io::Error),
    /// Etkileşimli arayüz açılamadı ya da çalışırken terminalde bir hata oldu. Terminal,
    /// hata buraya gelmeden eski haline döner.
    Arayuz(io::Error),
    /// Arayüzde izlenmesi istenen dosya normal bir dosya değil.
    ArayuzDuzDosyaIzler,
}

/// Hatayı yazar ve uygun kodla çıkar: kullanım hataları 2, dosya ve çıktı hataları 1.
fn hata_bildir(hata: Hata, gosterilen_yol: &str) -> ! {
    match hata {
        Hata::Okuma(hata) => {
            let neden = okuma_hatasi(&hata);
            match lang::current() {
                Lang::Tr => eprintln!("veylog: {gosterilen_yol} okunamadı: {neden}"),
                Lang::En => eprintln!("veylog: cannot read {gosterilen_yol}: {neden}"),
            }
            process::exit(1);
        }
        Hata::Dosyada(hata, dosya) => hata_bildir(*hata, &dosya),
        Hata::Kopya(hata) => {
            match lang::current() {
                Lang::Tr => eprintln!("veylog: girdi geçici bir dosyaya kopyalanamadı: {hata}"),
                Lang::En => eprintln!("veylog: cannot copy the input to a temporary file: {hata}"),
            }
            process::exit(1);
        }
        Hata::Ozet(OzetHatasi::Okuma(hata)) => {
            let neden = okuma_hatasi(&hata);
            match lang::current() {
                Lang::Tr => eprintln!("veylog: {gosterilen_yol} yeniden okunamadı: {neden}"),
                Lang::En => eprintln!("veylog: cannot read {gosterilen_yol} again: {neden}"),
            }
            process::exit(1);
        }
        // Karşılaştırma noktası logun dışındaysa ya da filtrenin aralığı boşsa bu, seçeneğin
        // bu dosyaya uymadığı bir kullanım hatasıdır
        Hata::Ozet(hata @ OzetHatasi::Karsilastirma(_)) => {
            eprintln!("veylog: {hata}");
            process::exit(2);
        }
        Hata::Filtre(hata) => {
            eprintln!("veylog: {hata}");
            process::exit(2);
        }
        Hata::Arayuz(hata) => {
            match lang::current() {
                Lang::Tr => eprintln!("veylog: terminal arayüzü çalıştırılamadı: {hata}"),
                Lang::En => eprintln!("veylog: cannot run the terminal interface: {hata}"),
            }
            process::exit(1);
        }
        Hata::ArayuzDuzDosyaIzler => kullanim_hatasi(&SecenekHatasi::ArayuzDuzDosyaIzler),
        // Okuyan program kapandıysa (BrokenPipe) sessizce, başarıyla biter
        Hata::Yazma(hata) => {
            yazma_sonucunu_denetle(Err(hata));
            process::exit(0);
        }
    }
}

/// Girdiyi okur ve özetler. Okunan satırlar bırakılır; bellekte depo kalır.
///
/// Girdi en fazla iki kez okunur. Logun sonuna göre çözülen bir filtre (`--son 2sa`,
/// `--baslangic 15:00`) önce en yeni kaydı bilmeyi gerektirir: log bir kez taranır, sonra
/// filtreyle okunur. `--karsilastir surum` bölüneceği yeri önceden arar: log bir ya da iki kez daha
/// okunur. Ani artışların ve bazı kalıpların örnekleri için de girdinin bir kısmı
/// yeniden okunabilir. Dosya ise aynı dosya yeniden okunur; dosyaya yönlendirilmiş standart
/// girdi (`veylog - < laravel.log`) de. Bir boru (`zcat ... | veylog -`, `<(zcat ...)`)
/// yalnızca bir kez okunabildiği için o zaman ilk okunuşunda geçici bir dosyaya kopyalanır.
/// Ön tarama ve sürüm araması için kopya şarttır. Yalnızca ani artışlar için gerekiyorsa ve kopya
/// oluşturulamaz ya da yazılamazsa bir uyarı yazılır, girdi kopyasız okunur: yeniden
/// okunamayan kayıtların yerine aynı alt gruptaki ilk kaydın mesajı örnek olur.
fn ozet_cikar(
    secenekler: &Secenekler,
    standart_girdi: bool,
    yol_metni: &str,
    gosterilen_yol: &str,
    liste: &mut Option<AyriListe>,
) -> Result<Ozet, Hata> {
    let mut rapor = secenekler.rapor.clone();
    let on_tarama = rapor.filtre.sonu_gerekir();
    let dosya = if standart_girdi {
        standart_girdi_dosyasi()
    } else {
        Some(dosyayi_ac(&secenekler.dosya).map_err(Hata::Okuma)?)
    };
    let mut tarih = dosya.as_ref().map_or_else(simdi, son_yazma);
    let desenli = rapor.satir_bicimi.desenli();
    // Normal bir dosya değilse (boru, aygıt) standart girdi gibi bir kez okunur
    let (girdi, akis) = match dosya {
        Some(dosya) if duz_dosya_mi(&dosya) => {
            let girdi = Akis::ac(dosya, desenli).map_err(Hata::Okuma)?;
            tarih = girdi.tarih().unwrap_or(tarih);
            (Some(girdi), None)
        }
        akis => (None, akis),
    };
    let mut bicim = rapor.satir_bicimi.tarihli(tarih);
    let mut kopya = None;
    let mut depo;
    let mut girdi = match girdi {
        Some(mut girdi) => {
            bicim = gunlerini_bul(bicim, &mut girdi, gosterilen_yol)?;
            girdi.seek(SeekFrom::Start(0)).map_err(Hata::Okuma)?;
            let en_yeni = if on_tarama {
                let sonu = okuyucu::en_yeni_zaman(&mut girdi, &bicim, rapor.saat_dilimi)
                    .map_err(Hata::Okuma)?;
                girdi.seek(SeekFrom::Start(0)).map_err(Hata::Okuma)?;
                logun_sonu(sonu, gosterilen_yol)
            } else {
                None
            };
            gecisi_ara(&mut rapor, en_yeni, gosterilen_yol, |alici| {
                okuyucu::oku(&mut girdi, &bicim, alici).map_err(Hata::Okuma)?;
                girdi.seek(SeekFrom::Start(0)).map_err(Hata::Okuma)
            })?;
            depo = depoyu_doldur(&rapor, &bicim, en_yeni, &mut girdi, liste)?;
            Some(girdi)
        }
        None => {
            let ic: Box<dyn io::BufRead + Send + '_> = match &akis {
                Some(akis) => Box::new(BufReader::with_capacity(TAMPON, akis)),
                // Kilidi alınmış standart girdi başka bir iş parçacığında okunamaz
                None => Box::new(BufReader::with_capacity(TAMPON, io::stdin())),
            };
            let mut ic = acici::borudan(ic)
                .and_then(|ic| zarf::borudan(ic, desenli))
                .map_err(Hata::Okuma)?;
            // Yalnızca saat yazan bir logun günleri ancak sonuna bakınca bulunur
            let mut bas = vec![0; saatli::ARAMA_SINIRI];
            let okunan = acici::bas_oku(&mut ic, &mut bas).map_err(Hata::Okuma)?;
            bas.truncate(okunan);
            let saatli = saatli::saatli_olabilir(&bas, &bicim);
            let once_kopyala = saatli || rapor.karsilastir == Some(Nokta::Surum(None));
            let ic = io::Cursor::new(bas).chain(ic);
            let gecici = if on_tarama || once_kopyala {
                Some(GeciciDosya::olustur().map_err(Hata::Kopya)?)
            } else if rapor.ani_artis.is_some() {
                GeciciDosya::olustur()
                    .inspect_err(|hata| eprintln!("{}", kopya_uyarisi(hata)))
                    .ok()
            } else {
                None
            };
            match gecici {
                Some(gecici) => {
                    let mut kopyalayan =
                        Kopyalayan::new(ic, BufWriter::with_capacity(TAMPON, gecici.dosya()));
                    if on_tarama || once_kopyala {
                        let dilim = rapor.saat_dilimi;
                        let en_yeni_zaman = |girdi: &mut dyn io::BufRead, bicim: &_| {
                            okuyucu::en_yeni_zaman(girdi, bicim, dilim)
                                .map(|sonu| logun_sonu(sonu, gosterilen_yol))
                                .map_err(Hata::Okuma)
                        };
                        let mut kopyasi = gecici.dosya();
                        // Ön tarama girdiyi kopyalar; asıl okuma kopyadan yapılır
                        let en_yeni = if once_kopyala {
                            io::copy(&mut kopyalayan, &mut io::sink()).map_err(Hata::Okuma)?;
                            kopyayi_bitir(kopyalayan)?;
                            let mut bastan = || -> Result<_, Hata> {
                                kopyasi.seek(SeekFrom::Start(0)).map_err(Hata::Kopya)?;
                                Ok(BufReader::with_capacity(TAMPON, gecici.dosya()))
                            };
                            bicim = gunlerini_bul(bicim, &mut bastan()?, gosterilen_yol)?;
                            let en_yeni = if on_tarama {
                                en_yeni_zaman(&mut bastan()?, &bicim)?
                            } else {
                                None
                            };
                            gecisi_ara(&mut rapor, en_yeni, gosterilen_yol, |alici| {
                                okuyucu::oku(bastan()?, &bicim, alici).map_err(Hata::Okuma)
                            })?;
                            en_yeni
                        } else {
                            let en_yeni = en_yeni_zaman(&mut kopyalayan, &bicim)?;
                            kopyayi_bitir(kopyalayan)?;
                            en_yeni
                        };
                        kopyasi.seek(SeekFrom::Start(0)).map_err(Hata::Kopya)?;
                        depo = depoyu_doldur(
                            &rapor,
                            &bicim,
                            en_yeni,
                            BufReader::with_capacity(TAMPON, kopyasi),
                            liste,
                        )?;
                        kopya = Some(gecici);
                    } else {
                        depo = depoyu_doldur(&rapor, &bicim, None, &mut kopyalayan, liste)?;
                        // Kopya yalnızca ani artışların örnekleri için: yazılamadıysa (disk
                        // dolu) rapor yine çıkar, örnekler depodakilerden seçilir
                        match kopyayi_bitir(kopyalayan) {
                            Ok(()) => kopya = Some(gecici),
                            Err(Hata::Kopya(hata)) => eprintln!("{}", kopya_uyarisi(&hata)),
                            Err(hata) => return Err(hata),
                        }
                    }
                }
                None => depo = depoyu_doldur(&rapor, &bicim, None, ic, liste)?,
            }
            None
        }
    };
    okuma_uyarilari(
        OkumaSonucu {
            sayilar: depo.sayilar(),
            gecersiz_utf8: depo.gecersiz_utf8(),
        },
        girdi.as_mut(),
        gosterilen_yol,
        &bicim,
        &mut None,
    );

    let dizin = depo.dizin().clone();
    let (filtre, dilim) = (depo.filtre().copied(), depo.saat_dilimi());
    let bicim = depo.satir_bicimi().clone();
    let maskeleyici = depo.maskeleyici().clone();
    let mut kaynak: Box<dyn OrnekKaynagi + '_> = match (girdi, &kopya) {
        (Some(girdi), _) => Box::new(
            YenidenOkuyucu::new(girdi, dizin, filtre, dilim)
                .bicimle(bicim)
                .maskeyle(maskeleyici),
        ),
        (None, Some(gecici)) => {
            let mut dosya = gecici.dosya();
            dosya.seek(SeekFrom::Start(0)).map_err(Hata::Kopya)?;
            Box::new(
                YenidenOkuyucu::new(
                    BufReader::with_capacity(TAMPON, dosya),
                    dizin,
                    filtre,
                    dilim,
                )
                .bicimle(bicim)
                .maskeyle(maskeleyici),
            )
        }
        (None, None) => Box::new(OkunamazKaynak),
    };
    let ozet = Ozet::hesapla(yol_metni.to_owned(), &mut depo, &rapor, kaynak.as_mut())
        .map_err(Hata::Ozet)?;
    if kaynak.degisti() {
        degisti_uyarisi(gosterilen_yol);
    }
    *liste = listeyi_bitir(&mut depo, &ozet);
    Ok(ozet)
}

/// Okuma bitti: kendi satırı olmayan kayıtların listesini (`--ayri-yaz`) tamamlar.
fn listeyi_bitir(depo: &mut Depo, ozet: &Ozet) -> Option<AyriListe> {
    let mut liste = depo.listeyi_al()?;
    liste.bitir(depo, &ozet.analiz);
    Some(liste)
}

/// Birden çok dosyayı tek bir log gibi okur ve özetler (`girdiler`). Dosyaların her biri en
/// fazla iki kez, `--karsilastir surum` ile dört kez baştan sona okunur; örnekler için bir kısmı yeniden açılıp okunabilir.
///
/// Hangi dosyada olduğu bilinen bir hata dosyanın adıyla döner (`Hata::Dosyada`).
fn coklu_ozet_cikar(
    secenekler: &Secenekler,
    dosyalar: &[girdiler::Secilen],
    yol_metni: &str,
    gosterilen_yol: &str,
    liste: &mut Option<AyriListe>,
) -> Result<Ozet, Hata> {
    let mut rapor = secenekler.rapor.clone();
    let bicim = &secenekler.rapor.satir_bicimi;
    let dilim = rapor.saat_dilimi;
    let dosyada = |hata: Hata, ad: &str| Hata::Dosyada(Box::new(hata), gorunur(ad).into_owned());
    let girdiler =
        girdiler::hazirla(dosyalar, bicim, dilim).map_err(|(hata, ad)| dosyada(hata, &ad))?;
    let okunamadi = |hata, girdi: &girdiler::Girdi| dosyada(Hata::Okuma(hata), &girdi.ad);
    let ac = |girdi: &girdiler::Girdi| girdi.ac().map_err(|hata| okunamadi(hata, girdi));
    let mut sonu = filtre::LogunSonu::default();
    if rapor.filtre.sonu_gerekir() {
        let mut cevirici = datetime::ZoneConverter::new(dilim);
        for girdi in &girdiler {
            let bulunan = okuyucu::dosyadaki_en_yeni_zaman(ac(girdi)?, &girdi.bicim, &mut cevirici)
                .map_err(|hata| okunamadi(hata, girdi))?;
            sonu.birlestir(bulunan);
        }
    }
    let en_yeni = logun_sonu(sonu, gosterilen_yol);
    gecisi_ara(&mut rapor, en_yeni, gosterilen_yol, |alici| {
        for girdi in &girdiler {
            okuyucu::oku(ac(girdi)?, &girdi.bicim, alici).map_err(|hata| okunamadi(hata, girdi))?;
        }
        Ok(())
    })?;
    let mut depo = Depo::new(depo_ayarlari(&rapor, en_yeni)?);
    depo.listeye_yaz(liste.take());
    let mut toplam = OkumaSonucu::default();
    let mut onerilen = None;
    let mut paylar = Vec::with_capacity(girdiler.len());
    for (no, girdi) in girdiler.iter().enumerate() {
        if no > 0 {
            depo.yeni_dosya();
        }
        let gosterilen_ad = gorunur(&girdi.ad);
        let mut acik = ac(girdi)?;
        let sonuc = paralel::oku(&mut acik, &girdi.bicim, &mut depo)
            .map_err(|hata| okunamadi(hata, girdi))?;
        okuma_uyarilari(
            sonuc,
            Some(&mut acik),
            &gosterilen_ad,
            &girdi.bicim,
            &mut onerilen,
        );
        toplam.ekle(sonuc);
        paylar.push(DosyaOzeti {
            ad: girdi.ad.clone(),
            sayilar: sonuc.sayilar,
        });
    }
    depo.okuma_bitti(toplam);

    let mut kaynak = YenidenOkuyucu::cok_dosyali(
        |no| girdiler[no].ac(),
        depo.dizin().clone(),
        depo.filtre().copied(),
        depo.saat_dilimi(),
    )
    .bicimlerle(girdiler.iter().map(|girdi| girdi.bicim.clone()).collect())
    .maskeyle(depo.maskeleyici().clone());
    let mut ozet =
        Ozet::hesapla(yol_metni.to_owned(), &mut depo, &rapor, &mut kaynak).map_err(Hata::Ozet)?;
    if kaynak.degisti() {
        degisti_uyarisi(gosterilen_yol);
    }
    ozet.dosyalari_koy(paylar, depo.dosya_paylari());
    *liste = listeyi_bitir(&mut depo, &ozet);
    Ok(ozet)
}

/// Bir dosya okununca yazılan uyarılar: türü ya da biçimi uymuyor, geçersiz UTF-8 baytları ya
/// da tanınmayan seviyeler var. `girdi`: yeniden okunabiliyorsa dosyanın kendisi.
fn okuma_uyarilari(
    sonuc: OkumaSonucu,
    mut girdi: Option<&mut (impl Read + Seek)>,
    gosterilen_yol: &str,
    bicim: &SatirBicimi,
    onerilen: &mut Option<Secenekleri>,
) {
    // Satır var ama hiçbiri bir kayıt başlatmıyor: dosya düz metin değildir (sıkıştırılmış,
    // UTF-16) ya da, büyük olasılıkla, biçim uymuyor
    let sayilar = sonuc.sayilar;
    let mut kayit_yok = sayilar.kayit == 0 && sayilar.satir > 0;
    let baska_tur = match &mut girdi {
        Some(girdi) if kayit_yok => dosya_turu_uyarisi(*girdi, gosterilen_yol),
        _ => None,
    };
    if let Some(uyari) = baska_tur {
        eprintln!("{uyari}");
        kayit_yok = false;
    } else if sonuc.gecersiz_utf8 {
        eprintln!("{}", gecersiz_utf8_uyarisi(gosterilen_yol));
    }
    if kayit_yok {
        let kendisi = !bicim.desenli() && !bicim.zaman_bicimli();
        let oneri = (girdi.filter(|_| kendisi))
            .and_then(|girdi| bicim_onerisi::girdiden(girdi, bicim.tarih()).ok()?);
        let uyari = match oneri {
            Some(oneri) => {
                let secenekleri = (oneri.desen.clone(), oneri.zaman.clone());
                let ayni = onerilen.as_ref() == Some(&secenekleri);
                *onerilen = Some(secenekleri);
                oneri_uyarisi(gosterilen_yol, &oneri, ayni)
            }
            None => kayit_yok_uyarisi(gosterilen_yol, bicim),
        };
        eprintln!("{uyari}");
    }
    if sayilar.taninmayan_seviye > 0 {
        eprintln!(
            "{}",
            taninmayan_seviye_uyarisi(gosterilen_yol, sayilar.taninmayan_seviye, bicim.desenli())
        );
    }
    if sayilar.baska_bicim > 0 {
        eprintln!(
            "{}",
            baska_bicim_uyarisi(gosterilen_yol, sayilar.baska_bicim)
        );
    }
}

/// Örnekler yeniden okunurken girdinin değiştiği anlaşıldı.
fn degisti_uyarisi(gosterilen_yol: &str) {
    match lang::current() {
        Lang::Tr => eprintln!(
            "Uyarı: {gosterilen_yol} özetlenirken değişti (ör. log döndürüldü); yeniden okunamayan örneklerin yerine aynı kalıpta aynı seviyedeki ilk kaydın mesajı yazıldı."
        ),
        Lang::En => eprintln!(
            "Warning: {gosterilen_yol} changed while being summarized (e.g. the log was rotated); samples that could not be read again were replaced by the message of the first record with the same pattern and level."
        ),
    }
}

/// `--karsilastir surum` verildiyse logda sürüm geçişini arar, bulursa ayarlara koyar; bulamazsa nedenini
/// yazar. `oku`: logu baştan sona okuyup kayıtlarını alıcıya verir.
fn gecisi_ara<T>(
    rapor: &mut RaporAyarlari,
    en_yeni: Option<datetime::DateTime>,
    gosterilen_yol: &str,
    mut oku: impl FnMut(&mut dyn KayitAlici) -> Result<T, Hata>,
) -> Result<(), Hata> {
    if rapor.karsilastir != Some(Nokta::Surum(None)) {
        return Ok(());
    }
    let filtre = filtreyi_coz(rapor, en_yeni)?;
    let oku = |alici: &mut dyn KayitAlici| oku(alici).map(drop);
    match surum::gecisi_bul(rapor.saat_dilimi, filtre, oku)? {
        Ok(gecis) => {
            let gecis = if rapor.guvenli {
                gecis.adsizlastir()
            } else {
                gecis
            };
            rapor.karsilastir = Some(Nokta::Surum(Some(gecis)));
        }
        Err(neden) => {
            let neden = if rapor.guvenli {
                neden.adsizlastir()
            } else {
                neden
            };
            match lang::current() {
                Lang::Tr => eprintln!(
                    "Uyarı: {gosterilen_yol} içinde bir sürüm değişikliği bulunamadı, karşılaştırma yapılmadı: {neden}. Dağıtımın zamanını verebilirsiniz: --karsilastir 15:00."
                ),
                Lang::En => eprintln!(
                    "Warning: no change of release found in {gosterilen_yol}, so nothing was compared: {neden}. You can give the time of the deployment: --compare 15:00."
                ),
            }
        }
    }
    Ok(())
}

/// Filtreyi logun sonuna göre çözer; filtre verilmediyse None.
fn filtreyi_coz(
    rapor: &RaporAyarlari,
    en_yeni: Option<datetime::DateTime>,
) -> Result<Option<filtre::CozulmusFiltre>, Hata> {
    if rapor.filtre.bos_mu() {
        return Ok(None);
    }
    rapor.filtre.coz(en_yeni).map(Some).map_err(Hata::Filtre)
}

/// Filtreyi logun sonuna göre çözer, girdiyi okuyup depoyu doldurur. `liste`: okunurken deponundur,
/// `listeyi_bitir` geri alır.
fn depoyu_doldur(
    rapor: &RaporAyarlari,
    bicim: &SatirBicimi,
    en_yeni: Option<datetime::DateTime>,
    girdi: impl io::BufRead + Send,
    liste: &mut Option<AyriListe>,
) -> Result<Depo, Hata> {
    let ayarlar = DepoAyarlari {
        satir_bicimi: bicim.clone(),
        ..depo_ayarlari(rapor, en_yeni)?
    };
    let mut depo = Depo::new(ayarlar);
    depo.listeye_yaz(liste.take());
    depo.oku(girdi).map_err(Hata::Okuma)?;
    Ok(depo)
}

/// Deponun ayarları. `en_yeni`: ön taramada bulunan en yeni kaydın zamanı; filtre logun
/// sonunu gerektirmiyorsa None.
fn depo_ayarlari(
    rapor: &RaporAyarlari,
    en_yeni: Option<datetime::DateTime>,
) -> Result<DepoAyarlari, Hata> {
    let filtre = filtreyi_coz(rapor, en_yeni)?;
    let nokta = rapor.karsilastir.as_ref().and_then(Nokta::cozulmus);
    // Bir hatanın düzeltildiği söylenen an da logu ikiye böler (`susma`); saniyesi önceye sayılır
    let duzeltilme = (rapor.duzeltilmeler.last())
        .map(|an| TimePoint::Full(DateTime::from_epoch_seconds(an.epoch_seconds() + 1)));
    if let (Some(baslangic), Some(en_yeni)) = (rapor.filtre.logdan_sonra_baslar(en_yeni), en_yeni) {
        eprintln!("{}", erken_biten_log_notu(baslangic, en_yeni));
    }
    Ok(DepoAyarlari {
        drain: rapor.drain.clone(),
        filtre,
        saat_dilimi: rapor.saat_dilimi,
        satir_bicimi: rapor.satir_bicimi.clone(),
        konum_turu: rapor.konum_turu,
        maskeler: rapor.maskeler.clone(),
        guvenli: rapor.guvenli,
        bellek_siniri: rapor.bellek_siniri,
        // Zamanları karşılaştırma, ani artışlar ve düzenli hatalar belli sınırlarla sorar; log
        // kalitesine ilk ve son zamanlar yeter. Bir dakika, ani artışların bütün dilimlerini böler.
        sutunlar: columns::Detail::Summaries(
            columns::Slices {
                every: if rapor.duzenli {
                    Some(60)
                } else {
                    rapor.ani_artis.map(|dakika| i64::from(dakika) * 60)
                },
                at: nokta.map(|(an, _)| an).or(duzeltilme),
                // "Önce", eski sürümün son kaydıyla biter
                gap: nokta
                    .and_then(|(_, gecis)| gecis)
                    .map(|gecis| gecis.eskinin_sonu.epoch_seconds() + 1),
            },
            columns::Sizes::default(),
        ),
    })
}

/// Log yalnızca saat yazıyorsa biçimine satırlarının günlerini ekler (`saatli`) ve nasıl
/// bulunduklarını yazar.
fn gunlerini_bul(
    bicim: SatirBicimi,
    girdi: &mut dyn io::BufRead,
    gosterilen_yol: &str,
) -> Result<SatirBicimi, Hata> {
    let Some(gunler) = saatli::gunleri_bul(girdi, &bicim).map_err(Hata::Okuma)? else {
        return Ok(bicim);
    };
    eprintln!("{}", saatli_notu(gosterilen_yol, &gunler));
    Ok(bicim.gunlu(Arc::new(gunler)))
}

/// Zaman filtrelerinin göre çözüleceği en yeni kayıt; ileri tarihli bir kayıt sayılmadıysa yazar.
fn logun_sonu(sonu: filtre::LogunSonu, gosterilen_yol: &str) -> Option<datetime::DateTime> {
    if let (Some(en_yeni), Some(ileri)) = (sonu.zaman(), sonu.sayilmayan()) {
        eprintln!("{}", ileri_tarih_notu(gosterilen_yol, en_yeni, ileri));
    }
    sonu.zaman()
}

/// Kopyalanan girdinin kopyasını diske yazar; kopyalanırken bir hata olduysa onu döndürür.
fn kopyayi_bitir<R: io::BufRead, W: Write>(kopyalayan: Kopyalayan<R, W>) -> Result<(), Hata> {
    kopyalayan
        .bitir()
        .and_then(|mut yazici| yazici.flush())
        .map_err(Hata::Kopya)
}

/// Hiç kayıt bulunamayan dosya ilk baytlarına göre sıkıştırılmışsa ne yapılacağını söyleyen uyarı:
/// sorun logun biçimi değildir.
fn dosya_turu_uyarisi(dosya: &mut (impl Read + Seek), gosterilen_yol: &str) -> Option<String> {
    let mut bas = Vec::with_capacity(4);
    dosya.seek(SeekFrom::Start(0)).ok()?;
    dosya.take(4).read_to_end(&mut bas).ok()?;
    // gzip, xz, bzip2, zstd, lz4, zip ve tar açılmıştır (`acici`)
    let sikistirilmis = [
        &[b'7', b'z', 0xbc, 0xaf][..], // 7z
        b"Rar!",                       // rar
        &[0x02, 0x21, 0x4c, 0x18],     // lz4'ün eski biçimi
        &[0x1f, 0x9d],                 // compress (.Z)
        b"LZIP",                       // lzip
    ]
    .iter()
    .any(|imza| bas.starts_with(imza));
    sikistirilmis.then(|| {
        match lang::current() {
            Lang::Tr => format!(
                "Uyarı: {gosterilen_yol} veylog'un açamadığı bir yolla sıkıştırılmış (7z, rar...); açıp standart girdiden verin (ör. 7z x -so loglar.7z | veylog -)."
            ),
            Lang::En => format!(
                "Warning: {gosterilen_yol} is compressed in a way veylog cannot read (7z, rar...); decompress it into standard input (e.g. 7z x -so logs.7z | veylog -)."
            ),
        }
    })
}

/// Kayıtlarda yalnızca saat yazıyordu: günler bir tahmindir.
pub(crate) fn saatli_notu(gosterilen_yol: &str, gunler: &saatli::Gunler) -> String {
    let araligi = gunler.aralik().map_or_else(String::new, |(ilk, son)| {
        let gun = |an: datetime::DateTime| an.to_string()[..10].to_owned();
        match (gun(ilk), gun(son)) {
            (ilk, son) if ilk == son => format!(" ({ilk})"),
            (ilk, son) => format!(" ({ilk} – {son})"),
        }
    });
    match lang::current() {
        Lang::Tr => format!(
            "Not: {gosterilen_yol} içindeki kayıtlarda yalnızca saat yazıyor; günleri logun son yazıldığı andan geriye sayılarak bulundu{araligi}."
        ),
        Lang::En => format!(
            "Note: the records in {gosterilen_yol} only have a time of day; their dates were counted back from when the log was last written{araligi}."
        ),
    }
}

/// Log son yazıldığında daha gelmemiş bir zamanı olan kayıtlar logun sonunu belirlemedi.
fn ileri_tarih_notu(yol: &str, en_yeni: datetime::DateTime, ileri: datetime::DateTime) -> String {
    match lang::current() {
        Lang::Tr => format!(
            "Not: {yol} içinde logun son yazıldığı andan ileri tarihli kayıt var ({ileri}); logun sonu {en_yeni} sayıldı."
        ),
        Lang::En => format!(
            "Note: {yol} has a record dated after the log was last written ({ileri}); {en_yeni} is taken as the end of the log."
        ),
    }
}

/// `--baslangic 15:00`, log son gününde o saatten önce bitiyor.
fn erken_biten_log_notu(baslangic: datetime::DateTime, en_yeni: datetime::DateTime) -> String {
    let onceki = datetime::DateTime::from_epoch_seconds(baslangic.epoch_seconds() - 86_400);
    match lang::current() {
        Lang::Tr => format!(
            "Not: log {en_yeni} anında, --baslangic'ın saatinden önce bitiyor. Önceki gün için tarihini de yazın: --baslangic \"{onceki}\"."
        ),
        Lang::En => format!(
            "Note: the log ends at {en_yeni}, before the time of --since. For the day before, write its date too: --since \"{onceki}\"."
        ),
    }
}

/// Satır var ama hiçbiri bir kayıt başlatmıyor: büyük olasılıkla biçim uymuyor.
pub(crate) fn kayit_yok_uyarisi(gosterilen_yol: &str, bicim: &SatirBicimi) -> String {
    match (lang::current(), bicim.desenli(), bicim.zaman_bicimli()) {
        (Lang::Tr, true, _) => format!(
            "Uyarı: {gosterilen_yol} içinde --desen'e uyan satır yok; hiçbir kayıt okunmadı."
        ),
        (Lang::Tr, false, true) => format!(
            "Uyarı: {gosterilen_yol} içinde zamanı --zaman-bicimi'ne uyan kayıt yok; hiçbir kayıt okunmadı."
        ),
        (Lang::Tr, false, false) => format!(
            "Uyarı: {gosterilen_yol} içinde tanınan bir biçimde kayıt yok; log başka bir biçimdeyse --desen ile tanıtılabilir."
        ),
        (Lang::En, true, _) => {
            format!("Warning: no line in {gosterilen_yol} matches --pattern; no records were read.")
        }
        (Lang::En, false, true) => format!(
            "Warning: no record in {gosterilen_yol} has a time matching --time-format; no records were read."
        ),
        (Lang::En, false, false) => format!(
            "Warning: {gosterilen_yol} has no records in a known format; if the log has another format, describe it with --pattern."
        ),
    }
}

/// Önerilen `--desen` ve `--zaman-bicimi`.
type Secenekleri = (String, Option<String>);

/// Hiç kayıt yok, ama satırlardan denenmiş bir biçim çıktı (`bicim_onerisi`). `ayni`: önceki dosyaya da
/// bu önerildi.
fn oneri_uyarisi(gosterilen_yol: &str, oneri: &Oneri, ayni: bool) -> String {
    let (denenen, okunan) = (oneri.denenen, oneri.okunan);
    if ayni {
        return match lang::current() {
            Lang::Tr => format!(
                "Uyarı: {gosterilen_yol} içinde tanınan bir biçimde kayıt yok; onu da yukarıdaki seçenekler okuyor ({denenen} satırda {okunan} kayıt)."
            ),
            Lang::En => format!(
                "Warning: {gosterilen_yol} has no records in a known format; the options above read it too ({okunan} records in {denenen} lines)."
            ),
        };
    }
    let zaman_secenegi = |bicim: &str| {
        let ad = lang::pick("--zaman-bicimi", "--time-format");
        format!("{ad} \"{bicim}\"")
    };
    let mut secenekler = format!("{} \"{}\"", lang::pick("--desen", "--pattern"), oneri.desen);
    if let Some(zaman) = &oneri.zaman {
        secenekler.push(' ');
        secenekler.push_str(&zaman_secenegi(zaman));
    }
    let mut uyari = match lang::current() {
        Lang::Tr => format!(
            "Uyarı: {gosterilen_yol} içinde tanınan bir biçimde kayıt yok. Şu seçenekler okuyor (denenen {denenen} satırda {okunan} kayıt):\n  {secenekler}"
        ),
        Lang::En => format!(
            "Warning: {gosterilen_yol} has no records in a known format. These options read it ({okunan} records in the {denenen} lines tried):\n  {secenekler}"
        ),
    };
    if let Some(oteki) = &oneri.oteki_zaman {
        let oteki = zaman_secenegi(oteki);
        uyari += &match lang::current() {
            Lang::Tr => format!(
                "\n  Günün mü ayın mı önce yazıldığı satırlardan anlaşılmıyor. Tarihler yanlış çıkarsa: {oteki}"
            ),
            Lang::En => format!(
                "\n  The lines do not tell whether the day or the month comes first. If the dates turn out wrong: {oteki}"
            ),
        };
    }
    if oneri.baska_zamanli > 0 {
        let baska = oneri.baska_zamanli;
        uyari += &match lang::current() {
            Lang::Tr => format!(
                "\n  Zaman yazan {baska} satır daha var; onlar bir önceki kaydın devamı sayılır."
            ),
            Lang::En if baska == 1 => {
                "\n  1 more line contains a time; it counts as a continuation line.".to_owned()
            }
            Lang::En => {
                format!("\n  {baska} more lines contain a time; they count as continuation lines.")
            }
        };
    }
    if !oneri.seviyeli {
        uyari += lang::pick(
            "\n  Her satırda bulunan, okunabilir bir seviye yok: kayıtların hepsi INFO sayılır.",
            "\n  There is no readable level that every line has: all records count as INFO.",
        );
    }
    uyari
}

/// `--desen`'e uyan bazı satırların seviyesi tanınmadı: bu satırlar kayıt sayılmadı. Kendiliğinden
/// tanınan biçimlerde (`genel_log`) böyle bir satır kayıttır.
pub(crate) fn taninmayan_seviye_uyarisi(
    gosterilen_yol: &str,
    sayi: usize,
    desenli: bool,
) -> String {
    match lang::current() {
        Lang::Tr if !desenli => format!(
            "Uyarı: {gosterilen_yol} içinde {sayi} kaydın seviyesi tanınmadı; bu kayıtlar INFO sayıldı."
        ),
        Lang::En if !desenli => format!(
            "Warning: the level of {} in {gosterilen_yol} was not recognized; they were counted as INFO.",
            lang::counted(sayi, "kayıt", "record", "records")
        ),
        Lang::Tr => format!(
            "Uyarı: {gosterilen_yol} içinde --desen'e uyan {sayi} satırın seviyesi tanınmadı; bu satırlar kayıt sayılmadı. Seviye grubu DEBUG, INFO, NOTICE, WARNING, ERROR, CRITICAL, ALERT, EMERGENCY ya da bunların bilinen kısaltmalarından birini (WARN, ERR, FATAL...) yakalamalı."
        ),
        Lang::En => format!(
            "Warning: the level of {} in {gosterilen_yol} matching --pattern was not recognized; they were not counted as records. The level group should capture DEBUG, INFO, NOTICE, WARNING, ERROR, CRITICAL, ALERT, EMERGENCY or a known abbreviation of them (WARN, ERR, FATAL...).",
            lang::counted(sayi, "satır", "line", "lines")
        ),
    }
}

/// Karışık bir logda başka bir programın kaydına benzeyen satırlar bir Laravel satırının devamı
/// sayıldı.
pub(crate) fn baska_bicim_uyarisi(gosterilen_yol: &str, sayi: usize) -> String {
    match lang::current() {
        Lang::Tr => format!(
            "Uyarı: {gosterilen_yol} içinde {sayi} satır başka bir programın kaydına benziyor ama Laravel'in bir satırının ardından geldiği için onun devamı sayıldı; o programın logunu ayrı bir dosya olarak verin."
        ),
        Lang::En => format!(
            "Warning: {} in {gosterilen_yol} may be from another program but came after a Laravel line and counted as its continuation; pass that program's log as a separate file.",
            lang::counted(sayi, "satır", "line", "lines")
        ),
    }
}

/// Girdide geçersiz UTF-8 baytları vardı.
pub(crate) fn gecersiz_utf8_uyarisi(gosterilen_yol: &str) -> String {
    match lang::current() {
        Lang::Tr => format!(
            "Uyarı: {gosterilen_yol} geçersiz UTF-8 baytları içeriyor; bunlar � ile değiştirildi."
        ),
        Lang::En => format!(
            "Warning: {gosterilen_yol} contains invalid UTF-8 bytes; they were replaced by �."
        ),
    }
}

/// Standart girdinin geçici kopyası oluşturulamadı ya da yazılamadı: girdi yeniden
/// okunamayacak.
pub(crate) fn kopya_uyarisi(hata: &io::Error) -> String {
    match lang::current() {
        Lang::Tr => format!(
            "Uyarı: girdinin geçici kopyası tutulamadı ({hata}); girdi yeniden okunamayacak, bazı örnekler aynı kalıpta aynı seviyedeki ilk kaydın mesajı olacak."
        ),
        Lang::En => format!(
            "Warning: cannot keep a temporary copy of the input ({hata}); the input cannot be read again, some samples will be the message of the first record with the same pattern and level."
        ),
    }
}

/// Standart girdi düz bir dosyaysa (`veylog - < laravel.log`) ve başındaysa o dosya: akış gibi
/// geçici bir kopyaya yazılmadan, dosya gibi yeniden okunabilir. Değilse (boru, terminal) ya
/// da başında değilse (konumlar okunmaya başlanan yerden sayılır) None.
fn standart_girdi_dosyasi() -> Option<File> {
    #[cfg(unix)]
    let sahip = {
        use std::os::fd::AsFd;
        io::stdin().as_fd().try_clone_to_owned().ok()?
    };
    #[cfg(windows)]
    let sahip = {
        use std::os::windows::io::AsHandle;
        io::stdin().as_handle().try_clone_to_owned().ok()?
    };
    #[cfg(not(any(unix, windows)))]
    return None;
    #[cfg(any(unix, windows))]
    {
        let mut dosya = File::from(sahip);
        let duz = duz_dosya_mi(&dosya) && dosya.stream_position().ok()? == 0;
        duz.then_some(dosya)
    }
}

/// Dosya diskteki düz bir dosya mı (boru, aygıt ya da konsol değil): baştan yeniden okunabilir
/// mi? Windows'ta bir borunun tutamacı da `metadata()`'ya göre dosya olabilir (Windows'un dosya
/// türlerinde boru yoktur) ve konumu 0 görünür; ayırt eden `GetFileType`'tır. Öyle
/// sayılsaydı borudan gelen standart girdi kopyalanmaz, yeniden okunurken boş gelirdi.
pub(crate) fn duz_dosya_mi(dosya: &File) -> bool {
    #[cfg(windows)]
    if !disk_dosyasi_mi(dosya) {
        return false;
    }
    dosya.metadata().is_ok_and(|bilgi| bilgi.is_file())
}

/// Windows'ta tutamacın türü diskteki bir dosya mı (`FILE_TYPE_DISK`)? Boru `FILE_TYPE_PIPE`,
/// konsol ve `NUL` `FILE_TYPE_CHAR`'dır.
#[cfg(windows)]
fn disk_dosyasi_mi(dosya: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    const DISK_DOSYASI: u32 = 0x0001; // FILE_TYPE_DISK
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileType(dosya: *mut std::ffi::c_void) -> u32;
    }
    // SAFETY: tutamaç `dosya` yaşadıkça açıktır; GetFileType yalnızca tutamacın türünü okur,
    // belleğe bir şey yazmaz.
    unsafe { GetFileType(dosya.as_raw_handle()) == DISK_DOSYASI }
}

/// Log dosyasını açar. Bir klasör verildiyse açmaya çalışmaz: Linux'ta bunun hatası "Is a
/// directory", Windows'ta "Access is denied" olurdu; ikincisi yanıltıcıdır.
pub(crate) fn dosyayi_ac(yol: &Path) -> io::Result<File> {
    if yol.is_dir() {
        return Err(io::Error::from(io::ErrorKind::IsADirectory));
    }
    File::open(yol)
}

/// Dosyanın içindeki kayıtlar en geç bu anda yazıldı; bilinmiyorsa şimdi. UTC'dir.
pub(crate) fn son_yazma(dosya: &File) -> datetime::DateTime {
    dosya
        .metadata()
        .and_then(|bilgi| bilgi.modified())
        .map_or_else(|_| simdi(), utc)
}

pub(crate) fn simdi() -> datetime::DateTime {
    utc(SystemTime::now())
}

fn utc(an: SystemTime) -> datetime::DateTime {
    let saniye = an.duration_since(UNIX_EPOCH).map_or(0, |gecen| {
        i64::try_from(gecen.as_secs()).unwrap_or(i64::MAX)
    });
    datetime::DateTime::from_epoch_seconds(saniye)
}

/// Yeniden okunamayan bir girdinin örnek kaynağı: hiçbir kaydı bulamaz. Standart girdi ani
/// artış istenmediyse (ya da geçici dosya oluşturulamadıysa) böyle kalır; o zaman örnekler
/// depodakilerden seçilir.
pub(crate) struct OkunamazKaynak;

impl OrnekKaynagi for OkunamazKaynak {
    fn mesajlar(&mut self, _: &[OrnekIstegi<'_>]) -> io::Result<HashMap<usize, String>> {
        Ok(HashMap::new())
    }
}

/// Standart girdinin geçici kopyası. Dosya oluşturulur oluşturulmaz silinir: açık kaldıkça
/// okunup yazılabilir, program nasıl biterse bitsin (Ctrl+C dahil) diskte kalmaz. Silinemezse
/// (bazı Windows kurulumları açık dosyanın silinmesine izin vermez) program bitince silinir.
pub(crate) struct GeciciDosya {
    yol: PathBuf,
    dosya: Option<File>,
    silindi: bool,
}

impl GeciciDosya {
    pub(crate) fn olustur() -> io::Result<GeciciDosya> {
        let klasor = env::temp_dir();
        // Ad, başka bir veylog'unkiyle çakışmasın: süreç numarası ve an
        let an = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |sure| sure.as_nanos());
        for deneme in 0..100 {
            let yol = klasor.join(format!("veylog-{}-{an}-{deneme}.tmp", process::id()));
            let mut secenekler = OpenOptions::new();
            secenekler.read(true).write(true).create_new(true);
            // Unix'te yalnızca sahibi okuyup yazabilsin: dosya silinene kadar geçen kısa sürede
            // bile başka bir kullanıcı açıp girdiyi okuyamasın. Windows'ta geçici klasör zaten
            // kullanıcıya özeldir.
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut secenekler, 0o600);
            match secenekler.open(&yol) {
                Ok(dosya) => {
                    let silindi = fs::remove_file(&yol).is_ok();
                    return Ok(GeciciDosya {
                        yol,
                        dosya: Some(dosya),
                        silindi,
                    });
                }
                Err(hata) if hata.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(hata) => return Err(hata),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            lang::pick(
                "geçici dosya için boş bir ad bulunamadı",
                "no free name for a temporary file",
            ),
        ))
    }

    /// Dosyanın kendisi. `&File` de okunup yazılabilir ve konumlanabilir: hepsi aynı dosyadır.
    pub(crate) fn dosya(&self) -> &File {
        self.dosya
            .as_ref()
            .expect("dosya ancak düşürülürken kapanır")
    }
}

impl Drop for GeciciDosya {
    fn drop(&mut self) {
        // Önce kapat: Windows açık bir dosyayı silmeyebilir
        drop(self.dosya.take());
        if !self.silindi {
            let _ = fs::remove_file(&self.yol);
        }
    }
}

/// Okuma hatasının açıklaması: sık görülenler Türkçe, ötekiler işletim sisteminin mesajıyla.
fn okuma_hatasi(hata: &io::Error) -> Cow<'static, str> {
    match hata.kind() {
        io::ErrorKind::NotFound => lang::pick("dosya bulunamadı", "file not found").into(),
        io::ErrorKind::PermissionDenied => lang::pick("okuma izni yok", "permission denied").into(),
        io::ErrorKind::IsADirectory => lang::pick(
            "bu bir klasör; log dosyasını verin (ör. storage/logs/laravel.log)",
            "this is a directory; give the log file (e.g. storage/logs/laravel.log)",
        )
        .into(),
        _ => hata.to_string().into(),
    }
}

/// Çıktı yazılamadıysa nedenini söyler ve 1 koduyla çıkar.
///
/// Çıktıyı okuyan program erken kapanırsa (ör. `veylog laravel.log | head`) yazma BrokenPipe
/// hatası verir. Bu bir hata değil, okuyanın işi bitmiştir: sessizce çıkılır.
fn yazma_sonucunu_denetle(sonuc: io::Result<()>) {
    if let Err(hata) = sonuc
        && hata.kind() != io::ErrorKind::BrokenPipe
    {
        match lang::current() {
            Lang::Tr => eprintln!("veylog: çıktı yazılamadı: {hata}"),
            Lang::En => eprintln!("veylog: cannot write the output: {hata}"),
        }
        process::exit(1);
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Boru düz bir dosya sayılmaz, diskteki dosya sayılır. Windows'ta borunun tutamacı da
    /// `metadata()`'ya göre dosya olabilir; öyle sayılsaydı borudan gelen standart girdi
    /// kopyalanmaz, yeniden okunurken boş gelirdi.
    #[cfg(any(unix, windows))]
    #[test]
    fn boru_duz_dosya_sayilmaz() {
        let (okuyan, yazan) = io::pipe().unwrap();
        #[cfg(unix)]
        let boru = File::from(std::os::fd::OwnedFd::from(okuyan));
        #[cfg(windows)]
        let boru = File::from(std::os::windows::io::OwnedHandle::from(okuyan));
        assert!(!duz_dosya_mi(&boru));
        drop(yazan);
        let yol = env::temp_dir().join(format!("veylog-duz-{}", process::id()));
        fs::write(&yol, b"kayit\n").unwrap();
        assert!(duz_dosya_mi(&File::open(&yol).unwrap()));
        fs::remove_file(&yol).ok();
    }

    #[cfg(unix)]
    #[test]
    fn gecici_dosyayi_yalnizca_sahibi_okuyup_yazar() {
        use std::os::unix::fs::PermissionsExt;
        let gecici = GeciciDosya::olustur().unwrap();
        // Dosya silindi ama açık; izinleri açık dosyadan okunur
        let izin = gecici.dosya().metadata().unwrap().permissions().mode();
        assert_eq!(izin & 0o777, 0o600);
        assert!(gecici.silindi);
        assert!(!gecici.yol.exists());
    }
}
