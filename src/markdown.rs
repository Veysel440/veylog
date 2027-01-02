//! Markdown çıktısı: özeti GitHub issue'larına ve PR açıklamalarına yapıştırılabilecek bir
//! tablo olarak yazar.
//!
//! Logdan ve komut satırından gelen her metin (kalıp, örnek, değer, yol, metot, istisna sınıfı,
//! dosya adları) satır içi kod (`...`) olarak yazılır. Böylece `<SAYI>` gibi yer tutucular HTML
//! etiketi sanılıp silinmez, `*` ve `_` vurguya, `@ad` GitHub'da bir kişiye giden bildirime,
//! `#12` başka bir issue'nun bağlantısına dönüşmez. Kod dışında yalnızca programın kendi
//! yazdıkları kalır: etiketler, sayılar, seviye adları ve biçimi denetlenmiş zamanlar.
//! Metinlerdeki kontrol karakterleri önce görünür sembollere çevrilir: Markdown'da CR de satır
//! sonu sayılır ve tablonun satırını ikiye böler.

use std::io::{self, Write};

use crate::ani_artis::AniArtislar;
use crate::datetime::format_duration;
use crate::duzenli::Duzenliler;
use crate::gorunmeyen::Oneri;
use crate::hafiza::HafizaOzeti;
use crate::hafiza::isaret::SatirIsareti;
use crate::karsilastirma::Karsilastirma;
use crate::lang::{self, Lang};
use crate::rapor::{
    Hucreler, KALIP_GENISLIGI, KalipSatiri, Ozet, ZamanGosterimi, ani_artis_basligi, arada_kez,
    arada_metni, bellek_aciklamasi, degerler_metni, degisim_sayisi, dilim_araligi,
    genel_degisim_cumlesi, gorunur, guvenli_aciklamasi, istisna_etiketi, karisik_aciklamasi,
    karisik_etiketi, karisik_notu, karsilastirma_basligi, karsilastirma_bolumleri, kat_yaz, kisalt,
    kullanici_etiketi, ondalik, ondalik_kisa, suren_cumlesi, tanik_etiketi, tanik_notu,
    zaman_goster,
};
use crate::zincir::onceki_etiketi;

/// Özeti Markdown olarak yazar. `--ilk` ve `--siralama` burada da geçerlidir.
pub fn yaz(cikti: &mut impl Write, ozet: &Ozet) -> io::Result<()> {
    writeln!(cikti, "## veylog: {}", kod(&gorunur(&ozet.dosya)))?;
    writeln!(cikti)?;
    let [satir, kayit, devam, yetim] = lang::pick(
        ["Satır", "Kayıt", "Devam satırı", "Yetim satır"],
        ["Lines", "Records", "Continuations", "Orphan lines"],
    );
    writeln!(
        cikti,
        "- **{satir}:** {} · **{kayit}:** {} · **{devam}:** {} · **{yetim}:** {}",
        ozet.satir_sayisi, ozet.kayit_sayisi, ozet.devam_satiri_sayisi, ozet.yetim_satir_sayisi
    )?;
    if ozet.ayarlar.guvenli {
        writeln!(
            cikti,
            "- **{}:** {}",
            lang::pick("Güvenli", "Safe"),
            guvenli_aciklamasi().replace("<*>", "`<*>`")
        )?;
    }
    if let Some(eksikler) = &ozet.analiz.eksikler {
        writeln!(
            cikti,
            "- **{}:** {}",
            lang::pick("Bellek sınırı", "Memory limit"),
            diger_kodla(&bellek_aciklamasi(eksikler))
        )?;
    }
    if let Some(karisiklar) = ozet.analiz.karisiklar() {
        writeln!(
            cikti,
            "- **{}:** {}",
            lang::pick("Karışık", "Mixed"),
            karisik_aciklamasi(karisiklar)
        )?;
    }
    if let Some(gorunmeyenler) = &ozet.analiz.gorunmeyenler {
        writeln!(
            cikti,
            "- **{}:** {}",
            lang::pick("Uyarı", "Warning"),
            diger_kodla(&gorunmeyenler.cumlesi())
        )?;
        for Oneri {
            once,
            kod: komut,
            sonra,
        } in gorunmeyenler.oneriler(
            ozet.ayarlar.cagri.as_deref(),
            ozet.ayarlar.ayri_yaz.is_some(),
        ) {
            let komut = komut.map(|komut| kod(&komut)).unwrap_or_default();
            writeln!(cikti, "  - {once}{komut}{sonra}")?;
        }
    }
    if let Some(filtre) = &ozet.filtre {
        writeln!(
            cikti,
            "- **{}:** {}",
            lang::pick("Filtre", "Filter"),
            filtre.aciklama()
        )?;
    }
    if let Some((en_eski, en_yeni)) = &ozet.zaman_araligi {
        writeln!(
            cikti,
            "- **{}:** {en_eski} → {en_yeni}",
            lang::pick("Zaman aralığı", "Time range")
        )?;
    }
    if let Some(dilim) = &ozet.saat_dilimi {
        writeln!(
            cikti,
            "- **{}:** {}",
            lang::pick("Saat dilimi", "Time zone"),
            dilim.aciklama()
        )?;
    }
    if !ozet.dosyalar.is_empty() {
        // Alt liste: her dosyanın satır ve kayıt sayısı
        writeln!(cikti, "- **{}:**", lang::pick("Dosyalar", "Files"))?;
        for dosya in ozet.sinirla(&ozet.dosyalar) {
            writeln!(
                cikti,
                "  - {} · {} · {}",
                kod(&gorunur(&dosya.ad)),
                lang::counted(dosya.sayilar.satir, "satır", "line", "lines"),
                lang::counted(dosya.sayilar.kayit, "kayıt", "record", "records")
            )?;
        }
        let kalan = ozet.disarida_kalan(&ozet.dosyalar);
        if kalan > 0 {
            writeln!(
                cikti,
                "  - {}",
                match lang::current() {
                    Lang::Tr => format!("… {kalan} dosya daha; tümünü görmek için `--hepsi`"),
                    Lang::En => format!(
                        "… {}; use `--all` to see them all",
                        lang::counted(kalan, "", "more file", "more files")
                    ),
                }
            )?;
        }
    }
    let seviyeler: Vec<String> = ozet
        .seviyeler
        .iter()
        .map(|(seviye, adet)| format!("{} {adet}", seviye.ad()))
        .collect();
    writeln!(
        cikti,
        "- **{}:** {}",
        lang::pick("Seviyeler", "Levels"),
        seviyeler.join(" · ")
    )?;
    writeln!(
        cikti,
        "- **{}:** {}",
        lang::pick("Kalıplar", "Patterns"),
        ozet.kalip_cumlesi()
    )?;

    let satirlar = ozet.gosterilecek_satirlar();
    let gosterim = ozet.zaman_gosterimi();
    if !satirlar.is_empty() {
        writeln!(cikti)?;
        writeln!(
            cikti,
            "| {} | {} |",
            lang::pick("Adet", "Count"),
            kalip_basliklari()
        )?;
        // ---: sütunu sağa yaslar
        writeln!(cikti, "|---:|---|---|---|---|---|---|---|")?;
        for satir in satirlar {
            satir_yaz(
                cikti,
                &[satir.adet.to_string()],
                satir,
                &Hucreler::satirdan(satir),
                gosterim,
            )?;
        }
        gizlenen_yaz(cikti, ozet.gosterilmeyen())?;
    }

    if let Some(karsilastirma) = &ozet.karsilastirma {
        karsilastirma_yaz(cikti, ozet, karsilastirma, gosterim)?;
    }
    if let Some(ani_artislar) = &ozet.ani_artislar {
        ani_artis_yaz(cikti, ozet, ani_artislar, gosterim)?;
    }
    if let Some(duzenliler) = &ozet.duzenliler {
        duzenli_yaz(cikti, ozet, duzenliler, gosterim)?;
    }
    if let Some(hafiza) = &ozet.hafiza {
        hafiza_yaz(cikti, ozet, hafiza, gosterim)?;
    }
    if let Some(kalite) = &ozet.kalite {
        let (baslik, satirlar) = kalite.bolum();
        writeln!(cikti, "\n### {baslik}\n")?;
        for satir in satirlar {
            writeln!(cikti, "- **{}.** {}", satir.baslik, satir.aciklama)?;
        }
    }
    Ok(())
}

/// Hafıza bölümü: başlık ve ilk kez görülen grupların tablosu.
fn hafiza_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    hafiza: &HafizaOzeti,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    let dosya = kod(&gorunur(&hafiza.dosya));
    writeln!(cikti)?;
    writeln!(cikti, "### {}", hafiza.basligi(&dosya))?;
    if let Some(cumle) = hafiza.isaret_cumlesi() {
        writeln!(cikti, "\n{cumle}")?;
    }
    for (baslik, liste) in hafiza.listeler() {
        writeln!(cikti)?;
        hafiza_listesi_yaz(cikti, ozet, baslik, liste, gosterim)?;
    }
    Ok(())
}

/// Hafıza bölümünün bir listesi: başlığı ve tablosu.
fn hafiza_listesi_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    baslik: &str,
    liste: &[usize],
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    if liste.is_empty() {
        return writeln!(cikti, "#### {baslik}: {}", lang::pick("yok", "none"));
    }
    writeln!(cikti, "#### {baslik}: {}", liste.len())?;
    writeln!(cikti)?;
    let adet = lang::pick("Adet", "Count");
    writeln!(cikti, "| {adet} | {} |", kalip_basliklari())?;
    writeln!(cikti, "|---:|---|---|---|---|---|---|---|")?;
    for &sira in ozet.sinirla(liste) {
        let satir = &ozet.analiz.satirlar[sira];
        let sayilar = [satir.adet.to_string()];
        satir_yaz(cikti, &sayilar, satir, &Hucreler::satirdan(satir), gosterim)?;
    }
    gizlenen_yaz(cikti, ozet.disarida_kalan(liste))
}

/// Kalıp tablolarının sayılardan sonraki sütun başlıkları: Seviye, İlk, Son, Kalıp, Örnek,
/// Değerler, Konum.
fn kalip_basliklari() -> &'static str {
    lang::pick(
        "Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum",
        "Level | First | Last | Pattern | Sample | Values | Location",
    )
}

/// Karşılaştırma bölümü: iki yarının özeti ve yeni çıkan, kaybolan, artan, azalan kalıpların tabloları.
fn karsilastirma_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    karsilastirma: &Karsilastirma,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    writeln!(cikti)?;
    // Güvenli raporda sürümlerin adı `<RELEASE-1>`dir; HTML sanılmasın
    let duz = |metin: String| metin.replace('<', "\\<");
    writeln!(cikti, "### {}", duz(karsilastirma_basligi(karsilastirma)))?;
    writeln!(cikti)?;
    let klasor = (karsilastirma.gecis.as_ref()).and_then(|gecis| gecis.klasor.as_deref());
    if let Some(klasor) = klasor {
        let ad = lang::pick("Klasör", "Folder");
        writeln!(cikti, "- **{ad}:** {}", kod(&gorunur(klasor)))?;
    }
    let [once, sonra] = lang::pick(["Önce", "Sonra"], ["Before", "After"]);
    for (ad, pencere) in [(once, &karsilastirma.once), (sonra, &karsilastirma.sonra)] {
        if ad == sonra
            && let Some(arada) = arada_metni(karsilastirma)
        {
            writeln!(cikti, "- **{}:** {arada}", lang::pick("Arada", "Gap"))?;
        }
        let (bas, bit, sure) = (
            pencere.baslangic,
            pencere.bitis,
            format_duration(pencere.saniye),
        );
        let saatlik = ondalik_kisa(pencere.saatlik(pencere.kayit_sayisi));
        let kayit = lang::counted(pencere.kayit_sayisi, "kayıt", "record", "records");
        match lang::current() {
            Lang::Tr => writeln!(
                cikti,
                "- **{ad}:** {bas} → {bit} · {sure} · {kayit}, saatte {saatlik}"
            )?,
            Lang::En => writeln!(
                cikti,
                "- **{ad}:** {bas} → {bit} · {sure} · {kayit}, {saatlik} per hour"
            )?,
        }
    }
    let cumleler = [
        suren_cumlesi(karsilastirma).map(duz),
        genel_degisim_cumlesi(karsilastirma),
    ];
    for cumle in cumleler.into_iter().flatten() {
        writeln!(cikti)?;
        writeln!(cikti, "{cumle}")?;
    }

    for (baslik, degisimler) in karsilastirma_bolumleri(karsilastirma) {
        writeln!(cikti)?;
        writeln!(cikti, "#### {baslik}: {}", degisim_sayisi(degisimler))?;
        if degisimler.is_empty() {
            continue;
        }
        writeln!(cikti)?;
        writeln!(cikti, "| {once} | {sonra} | {} |", kalip_basliklari())?;
        writeln!(cikti, "|---:|---:|---|---|---|---|---|---|---|")?;
        for degisim in ozet.sinirla(degisimler) {
            // Sık yarının sayısının yanına kanıtın gücü, artan ve azalanlarda kaç kat sık görüldüğü de
            // yazılır
            let guc = if degisim.guclu() {
                lang::pick("güçlü", "strong")
            } else {
                lang::pick("zayıf", "weak")
            };
            let not = match (degisim.dolu, degisim.arada) {
                (Some(_), 0) => guc.to_owned(),
                (Some(_), _) => format!("{guc}; {}", arada_kez(degisim)),
                (None, _) => format!("{}, {guc}", kat_yaz(degisim.sik_kat())),
            };
            let [once, sonra] = if degisim.kat > 1.0 {
                [
                    degisim.once.to_string(),
                    format!("{} ({not})", degisim.sonra),
                ]
            } else {
                [
                    format!("{} ({not})", degisim.once),
                    degisim.sonra.to_string(),
                ]
            };
            let satir = &ozet.analiz.satirlar[degisim.satir];
            satir_yaz(
                cikti,
                &[once, sonra],
                satir,
                &Hucreler::satirdan(satir),
                gosterim,
            )?;
        }
        gizlenen_yaz(cikti, ozet.disarida_kalan(degisimler))?;
    }
    Ok(())
}

/// Ani artış bölümü: başlık ve puanı en yüksek olan artışların tablosu. Zirve hücresinde zirve
/// dilimin aralığı da yazar: `6 (16:10–16:20)`; puan hücresinde güven: `4,0 (güçlü)`,
/// `9,1 (güçlü, süren)`. Seviye, ilk, son ve örnek artışın
/// kayıtlarındandır.
fn ani_artis_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    ani_artislar: &AniArtislar,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    writeln!(cikti)?;
    writeln!(cikti, "### {}", ani_artis_basligi(ani_artislar))?;
    if ani_artislar.artislar.is_empty() {
        return Ok(());
    }
    writeln!(cikti)?;
    writeln!(
        cikti,
        "| {} | {} |",
        lang::pick("Zirve | Olağan | Puan", "Peak | Usual | Score"),
        kalip_basliklari()
    )?;
    writeln!(cikti, "|---:|---:|---:|---|---|---|---|---|---|---|")?;
    for artis in ozet.sinirla(&ani_artislar.artislar) {
        let zirve = format!(
            "{} ({})",
            artis.zirve_adet,
            dilim_araligi(artis.zirve_baslangic, artis.zirve_bitis, gosterim)
        );
        let puan = format!(
            "{} ({})",
            ondalik_kisa(artis.puan),
            if artis.suren {
                lang::pick("güçlü, süren", "strong, sustained")
            } else if artis.guven.guclu() {
                lang::pick("güçlü", "strong")
            } else {
                lang::pick("zayıf", "weak")
            }
        );
        satir_yaz(
            cikti,
            &[zirve, ondalik(artis.olagan), puan],
            &ozet.analiz.satirlar[artis.satir],
            &Hucreler::artistan(artis),
            gosterim,
        )?;
    }
    gizlenen_yaz(cikti, ozet.disarida_kalan(&ani_artislar.artislar))
}

/// Düzenli tekrarlayan hatalar bölümü: başlık ve satırların düzenleriyle tablosu.
fn duzenli_yaz(
    cikti: &mut impl Write,
    ozet: &Ozet,
    duzenliler: &Duzenliler,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    writeln!(cikti)?;
    writeln!(cikti, "### {}", duzenliler.basligi())?;
    if duzenliler.hatalar.is_empty() {
        return Ok(());
    }
    writeln!(cikti)?;
    writeln!(
        cikti,
        "| {} | {} |",
        lang::pick("Adet | Düzen", "Count | Schedule"),
        kalip_basliklari()
    )?;
    writeln!(cikti, "|---:|---|---|---|---|---|---|---|---|")?;
    for hata in ozet.sinirla(&duzenliler.hatalar) {
        let satir = &ozet.analiz.satirlar[hata.satir];
        satir_yaz(
            cikti,
            &[hata.kayit.to_string(), hata.aciklamasi()],
            satir,
            &Hucreler::satirdan(satir),
            gosterim,
        )?;
    }
    gizlenen_yaz(cikti, ozet.disarida_kalan(&duzenliler.hatalar))
}

/// Tablonun bir satırı. `sayilar`: satır başındaki sayı hücreleri (adet ya da önce ve sonra).
/// Kalıp ve konum `satir`dan, seviye, zamanlar ve örnek `hucreler`den gelir.
fn satir_yaz(
    cikti: &mut impl Write,
    sayilar: &[String],
    satir: &KalipSatiri,
    hucreler: &Hucreler<'_>,
    gosterim: ZamanGosterimi,
) -> io::Result<()> {
    let kalip_hucreleri = [
        hucreler.seviye.ad().to_owned(),
        zaman_goster(hucreler.ilk, gosterim),
        zaman_goster(hucreler.son, gosterim),
        kod(&kisalt(
            &lang::placeholders(&gorunur(&satir.kalip)),
            KALIP_GENISLIGI,
        )),
        ornek(hucreler.ornek, &satir.kalip),
        degerler(satir),
        format!(
            "{}{}{}{}{}{}",
            konum(satir),
            istisna_metinleri(satir),
            onceki_istisnalar(satir),
            isaret(satir),
            kullanicilar(hucreler),
            dosyalar(hucreler)
        ),
    ];
    // Her hücre aynı kuraldan geçer; sonradan eklenen bir sütun da unutulmaz
    let tum_hucreler: Vec<String> = sayilar
        .iter()
        .chain(&kalip_hucreleri)
        .map(|metin| hucre(metin))
        .collect();
    writeln!(cikti, "| {} |", tum_hucreler.join(" | "))
}

/// Gösterilmeyen satırlar varsa tablonun altına yazar.
fn gizlenen_yaz(cikti: &mut impl Write, gizlenen: usize) -> io::Result<()> {
    if gizlenen > 0 {
        writeln!(cikti)?;
        match lang::current() {
            Lang::Tr => writeln!(
                cikti,
                "… {gizlenen} satır daha; tümünü görmek için `--hepsi`"
            )?,
            Lang::En => writeln!(
                cikti,
                "… {gizlenen} more {}; use `--all` to see them all",
                if gizlenen == 1 { "row" } else { "rows" }
            )?,
        }
    }
    Ok(())
}

/// Örnek hücresi: kalıp ham mesajla aynıysa boş kalır.
fn ornek(ornek: &str, kalip: &str) -> String {
    if ornek == kalip {
        String::new()
    } else {
        kod(&kisalt(&gorunur(ornek), KALIP_GENISLIGI))
    }
}

/// Değerler hücresi: `<*>` konumlarının en sık değerleri, her değer kod olarak:
/// `` `giriş` ×6, `çıkış` ×3, +2 başka ``. Birden çok `<*>` varsa konum sırasıyla:
/// `` 2: `ahmet` ×4; 4: `giriş` ×5 ``. Kalıpta `<*>` yoksa boş.
///
/// Karışık bir satırda değerlerden önce bunun açıklaması, `<OTHER>` satırında içindeki mesaj türleri
/// yazar.
fn degerler(satir: &KalipSatiri) -> String {
    let degerler = degerler_metni(&satir.degiskenler, |deger| {
        kod(&kisalt(
            &lang::placeholders(&gorunur(deger)),
            KALIP_GENISLIGI,
        ))
    });
    if satir.karisik {
        format!("*{}:* {}. {degerler}", karisik_etiketi(), karisik_notu())
    } else if !satir.taniklar.is_empty() {
        let turler = satir.taniklar.iter().map(|tanik| {
            let kalip = lang::placeholders(&gorunur(&tanik.kalip)).into_owned();
            format!(
                "{} ({})",
                kod(&kisalt(&kalip, KALIP_GENISLIGI)),
                tanik_notu(tanik)
            )
        });
        let turler: Vec<String> = turler.collect();
        format!("*{}:* {}", tanik_etiketi(), turler.join("; "))
    } else {
        degerler
    }
}

/// Satırın hafızadaki işareti, konum hücresinde.
fn isaret(satir: &KalipSatiri) -> String {
    satir.isaret.map_or(String::new(), |isaret| {
        format!(" *{}:* {}", SatirIsareti::etiketi(), isaret.metni())
    })
}

/// Kayıtların farklı kullanıcıları, konum hücresinde.
fn kullanicilar(hucreler: &Hucreler<'_>) -> String {
    let metin = hucreler.kullanicilar.as_ref();
    metin.map_or(String::new(), |metin| {
        format!(" *{}:* {metin}", kullanici_etiketi())
    })
}

/// Birden çok dosya okunduysa kayıtların geldikleri, konum hücresinin sonunda.
fn dosyalar(hucreler: &Hucreler<'_>) -> String {
    if hucreler.dosyalar.is_empty() {
        return String::new();
    }
    let adlar = degerler_metni(&hucreler.dosyalar, |ad| kod(&gorunur(ad)));
    format!(" *log:* {adlar}")
}

/// Konum hücresi, yer ve kısa sınıf adı ayrı birer kod olarak:
/// `` `app/Services/X.php:88, toplam()` `ErrorException` ``. View hatalarında satırsız bir
/// şablon: `` `resources/views/vitrin.blade.php` `ViewException` ``
///
/// Sınıf adı da logdan gelir ve uydurulabilir. Harf, rakam, `_`, `\` ve `@`'ten oluşur, ama
/// bunlar yeter: kod dışında `@octocat` GitHub'da o kişiye bildirim gönderir, `__Foo__` kalın
/// yazılır. JSON'un kaçışlarıyla yazılmış bir ad (`\u003cb\u003e`) ise çözülünce her karakteri
/// içerebilir.
fn konum(satir: &KalipSatiri) -> String {
    let Some(parmak_izi) = &satir.parmak_izi else {
        return String::new();
    };
    let sinif = kod(&gorunur(&parmak_izi.sinif_metni()));
    if parmak_izi.yanit().is_some() {
        return sinif;
    }
    match parmak_izi.konum_metni() {
        Some(yer) => format!("{} {sinif}", kod(&gorunur(&yer))),
        None => format!(
            "{} ({sinif})",
            lang::pick(
                "uygulama kodunda bulunamadı",
                "not found in application code"
            )
        ),
    }
}

/// Konum hücresinin sonu: istisnaların mesajlarda yazmayan metinleri, her biri kod olarak:
/// `` — *istisna:* `Kart limiti yetersiz` ×3, +2 başka ``. Yoksa boş.
fn istisna_metinleri(satir: &KalipSatiri) -> String {
    let parcalar = satir.istisna_metinleri.parcalar(satir.adet, |metin| {
        let metin = lang::placeholders(&gorunur(metin)).into_owned();
        kod(&kisalt(&metin, KALIP_GENISLIGI))
    });
    if parcalar.is_empty() {
        return String::new();
    }
    format!(" — *{}:* {}", istisna_etiketi(), parcalar.join(", "))
}

/// Açıklamadaki `<OTHER>` satırının adı kod olarak: Markdown onu bir HTML etiketi sanmasın.
fn diger_kodla(aciklama: &str) -> String {
    (aciklama.replace("<OTHER>", "`<OTHER>`")).replace("<DIGER>", "`<DIGER>`")
}

/// Sonra önceki istisnalar: `` — *önceki istisna:* `PDOException (Connector.php:66)` ×3 ``. Yoksa boş.
fn onceki_istisnalar(satir: &KalipSatiri) -> String {
    let parcalar = satir.onceki_istisnalar.parcalar(satir.adet, kod);
    if parcalar.is_empty() {
        return String::new();
    }
    format!(" — *{}:* {}", onceki_etiketi(), parcalar.join(", "))
}

/// Metni Markdown satır içi kodu olarak yazar: `metin`
///
/// Metnin içinde ters tırnak varsa (SQL'deki `siparisler` gibi) tek tırnaklı çerçeve kodu
/// ortadan böler. Çerçeve, metindeki en uzun ters tırnak dizisinden bir uzun olur ve iki yana
/// birer boşluk konur; Markdown bu boşlukları göstermez.
fn kod(metin: &str) -> String {
    if metin.is_empty() {
        return String::new();
    }
    // Ters tırnak olmayan her karakterden böl: geriye yalnızca ters tırnak dizileri kalır
    let en_uzun_dizi = metin
        .split(|harf| harf != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    if en_uzun_dizi == 0 {
        format!("`{metin}`")
    } else {
        let cerceve = "`".repeat(en_uzun_dizi + 1);
        format!("{cerceve} {metin} {cerceve}")
    }
}

/// Tablo hücresinin içeriği: `|` sütunları ayırdığı için `\|` yazılır, kodun içinde bile.
/// GitHub bunu `|` olarak gösterir.
///
/// Bu kaçış yalnızca tabloda geçerlidir. Tablo dışındaki kodda (başlıktaki dosya adı) `\|`
/// ters bölüyle birlikte görünürdü; bu yüzden `kod`un değil, hücrenin işidir.
fn hucre(metin: &str) -> String {
    metin.replace('|', "\\|")
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::ani_artis::{deneme_logu, karisik_seviyeli_log};
    use crate::datetime::TimePoint;
    use crate::karsilastirma::Nokta;
    use crate::rapor::RaporAyarlari;

    const ORNEK_LOG: &str = include_str!("../ornekler/laravel.log");

    /// Logun varsayılan ayarlarla Markdown raporu.
    fn markdown(log_metni: &str, yol: &str) -> String {
        markdown_ayarlarla(log_metni, yol, &RaporAyarlari::default())
    }

    fn markdown_ayarlarla(log_metni: &str, yol: &str, ayarlar: &RaporAyarlari) -> String {
        let ozet = Ozet::metinden(yol, log_metni, ayarlar).unwrap();
        let mut cikti = Vec::new();
        yaz(&mut cikti, &ozet).unwrap();
        String::from_utf8(cikti).unwrap()
    }

    /// Örnek logun, verilen anda bölünmüş karşılaştırmalı raporu. Kısa kalsın diye `--ilk 2`.
    fn karsilastirmali(nokta: &str) -> String {
        let ayarlar = RaporAyarlari {
            karsilastir: TimePoint::parse(nokta).map(Nokta::An),
            ilk: Some(2),
            ..RaporAyarlari::default()
        };
        markdown_ayarlarla(ORNEK_LOG, "ornekler/laravel.log", &ayarlar)
    }

    #[test]
    fn karsilastirma_tablolari() {
        // Her bölüm ayrı bir tablo. Sık yarının sayısının yanında artanda kat, ötekilerde kanıt yazılır
        let beklenen = r#"
### Karşılaştırma: 2026-10-24 16:11:00 öncesi ve sonrası

- **Önce:** 2026-10-24 08:59:58 → 2026-10-24 16:11:00 · 7 sa 11 dk · 39 kayıt, saatte 5,4
- **Sonra:** 2026-10-24 16:11:00 → 2026-10-24 18:31:07 · 2 sa 20 dk · 20 kayıt, saatte 8,6

#### Yeni çıkanlar (yalnızca sonra): 3 (0 güçlü)

| Önce | Sonra | Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum |
|---:|---:|---|---|---|---|---|---|---|
| 0 | 2 (zayıf) | CRITICAL | 17:05:13 | 17:06:45 | `Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<SAYI>]` | `Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]` |  | `app/Http/Middleware/HizSiniri.php:22, handle()` `RedisException` |
| 0 | 1 (zayıf) | INFO | 16:24:10 | 16:24:10 | `Ödeme sağlayıcısı yeniden yanıt veriyor` |  |  |  |

… 1 satır daha; tümünü görmek için `--hepsi`

#### Kaybolanlar (yalnızca önce): 11 (0 güçlü)

| Önce | Sonra | Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum |
|---:|---:|---|---|---|---|---|---|---|
| 1 (zayıf) | 0 | ERROR | 09:47:12 | 09:47:12 | `Attempt to read property "ad" on null` |  |  | `app/Http/Controllers/KategoriController.php:54, goster()` `ErrorException` |
| 1 (zayıf) | 0 | ERROR | 11:30:44 | 11:30:44 | `App\Jobs\FaturaGonder has been attempted too many times.` |  |  | uygulama kodunda bulunamadı (`MaxAttemptsExceededException`) |

… 9 satır daha; tümünü görmek için `--hepsi`

#### Artanlar (sonra ≥ 2 kat sık, tesadüf ihtimali < %1): 1 (0 güçlü)

| Önce | Sonra | Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum |
|---:|---:|---|---|---|---|---|---|---|
| 1 | 5 (15,4 kat, zayıf) | ERROR | 16:10:02 | 16:16:02 | `cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…` | `cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes receiv…` |  | `app/Services/OdemeServisi.php:64, tahsilEt()` `ConnectionException` — *önceki istisna:* `ConnectException (CurlFactory.php:275)` *kullanıcı:* 5 |

#### Azalanlar (önce ≥ 2 kat sık, tesadüf ihtimali < %1): yok
"#;
        let metin = karsilastirmali("16:11");
        assert!(metin.ends_with(beklenen), "{metin}");

        // Boş bölüm tablo yerine "yok" yazar
        assert!(
            karsilastirmali("15:00")
                .ends_with("\n#### Artanlar (sonra ≥ 2 kat sık, tesadüf ihtimali < %1): yok\n\n#### Azalanlar (önce ≥ 2 kat sık, tesadüf ihtimali < %1): yok\n")
        );
    }

    #[test]
    fn ani_artis_tablosu() {
        // Zirve hücresinde zirve dilim de yazar; İlk ve Son artışın kayıtlarıdır
        let beklenen = r#"
### Ani artışlar (WARNING ve üstü, 10 dakikalık 59 dilim, puan > 3,5): 1 (1 güçlü)

| Zirve | Olağan | Puan | Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum |
|---:|---:|---:|---|---|---|---|---|---|---|
| 6 (16:10–16:20) | 0 | 4,0 (güçlü) | ERROR | 16:10:02 | 16:16:02 | `cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…` | `cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes receiv…` |  | `app/Services/OdemeServisi.php:64, tahsilEt()` `ConnectionException` — *önceki istisna:* `ConnectException (CurlFactory.php:275)` |
"#;
        let ani_artisli = |dakika| {
            let ayarlar = RaporAyarlari {
                ani_artis: Some(dakika),
                ilk: Some(2),
                ..RaporAyarlari::default()
            };
            markdown_ayarlarla(ORNEK_LOG, "ornekler/laravel.log", &ayarlar)
        };
        let metin = ani_artisli(10);
        assert!(metin.ends_with(beklenen), "{metin}");

        // Artış yoksa tablo yerine "yok"
        assert!(ani_artisli(1).ends_with(
            "\n### Ani artışlar (WARNING ve üstü, 1 dakikalık 573 dilim, puan > 3,5): yok\n"
        ));

        // Üç artış, ikisi gösterilir. Zirve hücresinde zirve dilim, İlk ve Son'da artışın
        // kayıtları; olağan seviyesi 2 olan kalıp
        let ayarlar = RaporAyarlari {
            ani_artis: Some(1),
            ilk: Some(2),
            ..RaporAyarlari::default()
        };
        let metin = markdown_ayarlarla(&deneme_logu(), "a.log", &ayarlar);
        let beklenen = r#"
| Zirve | Olağan | Puan | Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum |
|---:|---:|---:|---|---|---|---|---|---|---|
| 9 (10:31–10:32) | 0 | 6,1 (güçlü) | ERROR | 10:30:30 | 10:32:36 | `Kuyruk dolu` |  |  |  |
| 9 (10:45–10:46) | 2 | 4,7 (zayıf) | WARNING | 10:45:10 | 10:45:18 | `Yavaş istek` |  |  |  |

… 1 satır daha; tümünü görmek için `--hepsi`
"#;
        assert!(metin.ends_with(beklenen), "{metin}");

        // Seviye ve örnek de artışın kayıtlarından: satırın seviyesi CRITICAL, örneği
        // "Kuyruk 2 dolu"
        let ayarlar = RaporAyarlari {
            ani_artis: Some(1),
            ..RaporAyarlari::default()
        };
        let metin = markdown_ayarlarla(&karisik_seviyeli_log(), "a.log", &ayarlar);
        assert!(
            metin.contains(
                "| CRITICAL | 10:00:30 | 11:50:30 | `Kuyruk <SAYI> dolu` | `Kuyruk 2 dolu` |  |  |\n"
            ),
            "{metin}"
        );
        assert!(
            metin.ends_with(
                "| ERROR | 11:00:00 | 11:01:15 | `Kuyruk <SAYI> dolu` | `Kuyruk 3 dolu` |  |  |\n"
            ),
            "{metin}"
        );
    }

    #[test]
    fn duzenli_hatalar_tablosu() {
        let ayarlar = RaporAyarlari {
            duzenli: true,
            ilk: Some(1),
            ..RaporAyarlari::default()
        };
        let log = crate::duzenli::deneme_logu();
        let beklenen = r#"
### Düzenli tekrarlayan hatalar (WARNING ve üstü, en uzun dönem 1 gün): 2

| Adet | Düzen | Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum |
|---:|---|---|---|---|---|---|---|---|
| 10 | her gün, 03:02; 5 turda 5 kez | ERROR | 10-19 03:02:03 | 10-23 03:02:06 | `Gece raporu yazılamadı` |  |  |  |

… 1 satır daha; tümünü görmek için `--hepsi`
"#;
        let metin = markdown_ayarlarla(&log, "a.log", &ayarlar);
        assert!(metin.ends_with(beklenen), "{metin}");

        // Düzenli hata yoksa tablo yerine "yok"
        let metin = markdown_ayarlarla(ORNEK_LOG, "a.log", &ayarlar);
        assert!(
            metin.ends_with(
                "\n### Düzenli tekrarlayan hatalar (WARNING ve üstü, en uzun dönem 3 sa): yok\n"
            ),
            "{metin}"
        );

        let _dil = lang::scoped(Lang::En);
        let metin = markdown_ayarlarla(&log, "a.log", &ayarlar);
        assert!(
            metin.contains("\n| Count | Schedule | Level | First | Last | Pattern |")
                && metin.contains("\n| 10 | every day, 03:02; 5 of 5 times | ERROR |"),
            "{metin}"
        );
    }

    #[test]
    fn ingilizce_markdown() {
        let _dil = crate::lang::scoped(Lang::En);
        let metin = markdown(ORNEK_LOG, "ornekler/laravel.log");
        assert!(metin.starts_with(
            "## veylog: `ornekler/laravel.log`\n\n- **Lines:** 205 · **Records:** 59 · **Continuations:** 143 · **Orphan lines:** 3\n- **Time range:** 2026-10-24 08:59:58 → 2026-10-24 18:31:07\n- **Levels:** CRITICAL 2 · ERROR 16 · WARNING 6 · NOTICE 1 · INFO 31 · DEBUG 3\n- **Patterns:** 45 distinct messages → 27 after masking → 23 Drain patterns (threshold 0.7) → 24 groups by fingerprint\n"
        ), "{metin}");
        assert!(metin.contains(
            "\n| Count | Level | First | Last | Pattern | Sample | Values | Location |\n|---:|---|---|---|---|---|---|---|\n"
        ));
        assert!(
            metin.contains("`Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<NUM>]`")
        );
        assert!(metin.contains(
            "|  |  | not found in application code (`MaxAttemptsExceededException`) |\n"
        ));
        assert!(metin.ends_with("\n… 14 more rows; use `--all` to see them all\n"));

        let beklenen = r#"
### Comparison: before and after 2026-10-24 16:11:00

- **Before:** 2026-10-24 08:59:58 → 2026-10-24 16:11:00 · 7 h 11 min · 39 records, 5.4 per hour
- **After:** 2026-10-24 16:11:00 → 2026-10-24 18:31:07 · 2 h 20 min · 20 records, 8.6 per hour

#### New (only after): 3 (0 strong)

| Before | After | Level | First | Last | Pattern | Sample | Values | Location |
|---:|---:|---|---|---|---|---|---|---|
"#;
        let metin = karsilastirmali("16:11");
        assert!(metin.contains(beklenen), "{metin}");
        assert!(metin.contains("\n… 1 more row; use `--all` to see them all\n"));
        assert!(metin.contains(
            "| 1 | 5 (15.4×, weak) | ERROR | 16:10:02 | 16:16:02 | `cURL error <NUM>: Operation timed out"
        ));
        assert!(
            karsilastirmali("15:00")
                .ends_with("\n#### Increased (after ≥ 2× as frequent, chance < 1%): none\n\n#### Decreased (before ≥ 2× as frequent, chance < 1%): none\n")
        );
        let ayarlar = RaporAyarlari {
            ani_artis: Some(10),
            ilk: Some(2),
            ..RaporAyarlari::default()
        };
        let metin = markdown_ayarlarla(ORNEK_LOG, "ornekler/laravel.log", &ayarlar);
        assert!(metin.contains(
            "\n### Spikes (WARNING and above, 59 slices of 10 min, score > 3.5): 1 (1 strong)\n\n| Peak | Usual | Score | Level | First | Last | Pattern | Sample | Values | Location |\n"
        ), "{metin}");
        assert!(metin.contains("| 6 (16:10–16:20) | 0 | 4.0 (strong) | ERROR |"));
    }

    #[test]
    fn kod_cercevesi_ters_tirnaklara_gore_secilir() {
        assert_eq!(
            kod("Kullanıcı <SAYI> giriş yaptı"),
            "`Kullanıcı <SAYI> giriş yaptı`"
        );
        assert_eq!(
            kod("select * from `siparisler`"),
            "`` select * from `siparisler` ``"
        );
        assert_eq!(kod("a``b"), "``` a``b ```");
        assert_eq!(kod(""), "");
    }

    #[test]
    fn dikey_cizgi_yalnizca_hucrede_kacilir() {
        // Tablo dışında (başlıkta) kaçış gerekmez; kaçılsaydı ters bölü görünürdü
        assert_eq!(kod("a|b"), "`a|b`");
        assert_eq!(hucre(&kod("a|b")), r"`a\|b`");
        // Metindeki ters bölü olduğu gibi kalır; GitHub `a\\|b` hücresini a\|b gösterir
        assert_eq!(hucre(&kod(r"a\|b")), r"`a\\|b`");
    }

    #[test]
    fn ornek_log_tablosu() {
        let metin = markdown(ORNEK_LOG, "ornekler/laravel.log");
        assert!(metin.starts_with("## veylog: `ornekler/laravel.log`\n\n"));
        assert!(metin.contains(
            "- **Seviyeler:** CRITICAL 2 · ERROR 16 · WARNING 6 · NOTICE 1 · INFO 31 · DEBUG 3\n"
        ));
        assert!(metin.contains(
            "\n| Adet | Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum |\n|---:|---|---|---|---|---|---|---|\n"
        ));
        // Yer tutucular kod içinde; konum dosya:satır ve kısa sınıf adıyla
        assert!(metin.contains(
            "| 2 | CRITICAL | 17:05:13 | 17:06:45 | `Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<SAYI>]` | `Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]` |  | `app/Http/Middleware/HizSiniri.php:22, handle()` `RedisException` |\n"
        ));
        // Kalıp ham mesajla aynıysa örnek hücresi boş
        assert!(metin.contains(
            "| 4 | ERROR | 15:02:11 | 16:58:12 | `Undefined array key \"kargo_ucreti\"` |  |  | `app/Services/SepetHesaplayici.php:88, toplam()` `ErrorException` *kullanıcı:* 4 |\n"
        ));
        // SQL'deki ters tırnaklar yüzünden çift çerçeve
        assert!(metin.contains("| `` Yavaş sorgu (<SAYI> ms): select * from `siparisler`"));
        assert!(metin.ends_with("\n… 14 satır daha; tümünü görmek için `--hepsi`\n"));
    }

    #[test]
    fn degerler_hucresi_kod_olarak_yazilir() {
        let log = "\
[2026-10-24 10:00:00] local.INFO: Durum: ORDER_A için a|b işlendi
[2026-10-24 10:00:01] local.INFO: Durum: ORDER_B için a|b işlendi
[2026-10-24 10:00:02] local.INFO: Durum: ORDER_A için c`d işlendi
";
        let metin = markdown(log, "a.log");
        // İki joker: konum sırasıyla, her değer kod içinde, | kaçılmış, ters tırnak çift çerçeveli
        assert!(
            metin.contains(
                "| `Durum: <*> için <*> işlendi` | `Durum: ORDER_A için a\\|b işlendi` | 2: `ORDER_A` ×2, `ORDER_B` ×1; 4: `a\\|b` ×2, `` c`d `` ×1 |  |\n"
            ),
            "{metin}"
        );
    }

    /// Markdown'dan satır içi kodları çıkarır: geriye GitHub'ın Markdown olarak yorumlayacağı
    /// metin kalır. Kod, açan ters tırnak dizisiyle aynı uzunluktaki ilk dizide kapanır.
    fn kod_disi(metin: &str) -> String {
        let dizi = |metin: &str| metin.len() - metin.trim_start_matches('`').len();
        let mut sonuc = String::new();
        let mut kalan = metin;
        while let Some(bas) = kalan.find('`') {
            sonuc.push_str(&kalan[..bas]);
            let acan = dizi(&kalan[bas..]);
            let mut yer = bas + acan;
            loop {
                yer += kalan[yer..].find('`').expect("kod kapanmadı");
                let kapanan = dizi(&kalan[yer..]);
                yer += kapanan;
                if kapanan == acan {
                    break;
                }
            }
            kalan = &kalan[yer..];
        }
        sonuc + kalan
    }

    #[test]
    fn uydurma_sinif_adi_markdown_olmaz() {
        let log = r#"[2026-10-24 10:00:00] local.ERROR: Bir {"exception":"[object] (@octocat(code: 0): Bir at /var/www/magaza/app/A.php:5)"}
[2026-10-24 10:00:01] local.ERROR: Baska hata {"exception":"[object] (App\\__Foo__(code: 0): Baska hata at /var/www/magaza/vendor/x/B.php:6)"}
"#;
        for (dil, yok) in [
            (Lang::Tr, "uygulama kodunda bulunamadı"),
            (Lang::En, "not found in application code"),
        ] {
            let _dil = crate::lang::scoped(dil);
            let metin = markdown(log, "a.log");
            assert!(metin.contains("app/A.php:5` `@octocat` |\n"), "{metin}");
            assert!(
                metin.contains(&format!("| {yok} (`__Foo__`) |\n")),
                "{metin}"
            );
        }
    }

    #[test]
    fn logdan_ve_komut_satirindan_gelen_metin_hep_kod_icindedir() {
        // Her alanda aynı iz: bildirim, vurgu, bağlantı, HTML etiketi, ters tırnak ve `|`.
        // Sınıf adında bunlar JSON'un kaçışlarıyla yazılmıştır: ad ancak çözülünce onları içerir
        const IZ: &str = "@octocat __k__ [a](#x) <img> `t` c|d";
        let kacisli: String = IZ
            .chars()
            .map(|harf| match harf {
                'a'..='z' | '_' => harf.to_string(),
                _ => format!("\\u{:04x}", u32::from(harf)),
            })
            .collect();
        let kayit = |saniye: u32, mesaj: &str, sinif: &str| {
            format!(
                r#"{{"message":"{mesaj}","context":{{"exception":{{"class":"{sinif}","message":"Neden {IZ}","code":0,"file":"/var/www/magaza/app/{IZ}.php:7"}}}},"level":400,"level_name":"ERROR","channel":"local","datetime":"2026-10-24T10:00:{saniye:02}+00:00","extra":{{}}}}"#
            )
        };
        let log = [
            kayit(0, &format!("Durum: {IZ}"), &kacisli),
            kayit(1, "Kuyruk ORDER_A icin doldu", "RuntimeException"),
            kayit(2, "Kuyruk @octocat icin doldu", "RuntimeException"),
        ]
        .join("\n");
        let ayarlar = RaporAyarlari {
            karsilastir: TimePoint::parse("10:00:01").map(Nokta::An),
            ani_artis: Some(1),
            ..RaporAyarlari::default()
        };
        let metin = markdown_ayarlarla(&log, &format!("{IZ}.log"), &ayarlar);
        // İz gerçekten her alanda: başlık, kalıp, değer, yol, sınıf ve istisnanın metni
        assert!(
            metin.starts_with("## veylog: `` @octocat __k__ "),
            "{metin}"
        );
        assert!(
            metin.contains(r"| `` Durum: @octocat __k__ [a](#x) <img> `t` c\|d `` |"),
            "{metin}"
        );
        assert!(metin.contains("`@octocat` ×1"), "{metin}");
        assert!(
            metin.contains(
                r".php:7 `` `` @octocat __k__ [a](#x) <img> `t` c\|d `` — *istisna:* `` Neden @octocat __k__ [a](#x) <img> `t` c\|d `` |"
            ),
            "{metin}"
        );
        let kalan = kod_disi(&metin);
        for iz in ["octocat", "__", "](", "<img", "c|d", r"c\|d"] {
            assert!(!kalan.contains(iz), "{iz}: {kalan}");
        }
    }

    #[test]
    fn kontrol_karakterleri_tabloyu_bozmaz() {
        let log_metni = "\
[2026-10-24 10:00:00] local.ERROR: Odeme tamam\rHATA: kart|reddedildi
[2026-10-24 10:00:01] local.INFO: \u{1b}[31mKırmızı\u{1b}[0m yazı
[2026-10-24 10:00:02] local.WARNING: Bozuk yol bulundu {\"exception\":\"[object] (RuntimeException(code: 0): Bozuk yol bulundu at /var/www/app/K\u{1b}]0;x\u{7}otu.php:5)\"}
";
        let metin = markdown(log_metni, "a|b\u{1b}[2J.log");

        let kalanlar: Vec<char> = metin
            .chars()
            .filter(|&harf| harf.is_control() && harf != '\n')
            .collect();
        assert!(kalanlar.is_empty(), "{kalanlar:?}");

        // Başlıkta | kaçılmaz, ESC sembol olur
        assert!(metin.starts_with("## veylog: `a|b␛[2J.log`\n"), "{metin}");
        // CR satırı bölmez: kayıt tek tablo satırında, | kaçılmış
        assert!(
            metin.contains(
                "| 1 | ERROR | 10:00:00 | 10:00:00 | `Odeme tamam HATA: kart\\|reddedildi` | `Odeme tamam␍HATA: kart\\|reddedildi` |  |  |\n"
            ),
            "{metin}"
        );
        assert!(
            metin.contains("| `␛[31mKırmızı␛[0m yazı` |  |  |  |\n"),
            "{metin}"
        );
        // Yığın izinden gelen yol da temizlenir
        assert!(
            metin.contains("| `/var/www/app/K␛]0;x␇otu.php:5` `RuntimeException` |\n"),
            "{metin}"
        );
        // Başlık, ayraç ve üç kayıt: tablo tam beş satır
        let tablo_satirlari = metin.lines().filter(|satir| satir.starts_with('|')).count();
        assert_eq!(tablo_satirlari, 5, "{metin}");
    }
}
