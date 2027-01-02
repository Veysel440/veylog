//! Hafızadaki işaretler (`--biliniyor`, `--duzeltildi`, `--isareti-kaldir`): kullanıcının bir hata
//! grubu için verdiği karar.
//!
//! ```text
//! veylog --hafiza h.json --biliniyor "Kart reddedildi" laravel.log
//! veylog --hafiza h.json --duzeltildi "SepetController.php" laravel.log
//! veylog --hafiza h.json --hata-ver geri-geldi laravel.log    # CI: düzeltilen dönerse 3
//! ```
//!
//! **Hiçbir satır gizlenmez.** Bilinen ve düzeltilen gruplar sayılır, durumlarıyla yazılır, ama
//! tablonun sonuna alınır. Düzeltilmiş bir grubun işaretten sonraki bir kaydı görülürse grup
//! yerinde kalır ve "geri gelenler" listesine girer.
//!
//! **Zaman.** İşaret, bilgisayarın saatini değil o çalıştırmada okunan son kaydın zamanını taşır:
//! loga o ana kadar yazılmış her şey eskidir, sonrası yenidir. Sonuç böylece yalnızca loga ve
//! dosyaya bağlıdır. Dağıtımdan önce konan bir işaret, eski kodun yazdığı kayıtlarla döner.
//!
//! **Emin olunmayan durumda hata öne çıkar.** İşaretin kalıbı ile satırınki aynı hatanın iki hali
//! olabilir (`ayni_hata`): dün `Kuyruk durdu: emails`, bugün `Kuyruk durdu: <*>`. İşaret satırı
//! ancak onu bütünüyle anlatıyorsa sona alır; `emails` bilinirken gelen `<*>` satırında başka
//! kuyruklar da vardır. "Geri geldi" demek için ise eşleşmeleri yeter. Bilinen bir grup daha önemli
//! bir seviyede gelirse (`yeterince_onemli`) artık bilinen değildir.
//!
//! İşaretler dosyada gruplardan ayrı durur (`"marks"`): gruplar raporla birleşip genelleşir, sınır
//! aşılınca atılır; işaret, konduğu kalıpta kalır.

use super::{Dizin, Grup, belirteci_kapsar, sigmayan, yeterince_onemli};
use crate::datetime::DateTime;
use crate::lang::{self, Lang};
use crate::rapor::{KalipAnalizi, KalipSatiri, gorunur, kisalt};

/// Hata mesajında sayılan en fazla aday.
const EN_COK_ADAY: usize = 5;

/// Komut satırındaki bir işaretleme; metin, grubun kalıbında ya da yerinde aranır.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Islem {
    Isaretle(Karar, String),
    Kaldir(String),
}

/// Kullanıcının kararı.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Karar {
    Biliniyor,
    Duzeltildi,
}

impl Karar {
    pub const HEPSI: [Karar; 2] = [Karar::Biliniyor, Karar::Duzeltildi];

    /// Dosyadaki adı.
    pub fn dosyadaki_ad(self) -> &'static str {
        match self {
            Karar::Biliniyor => "known",
            Karar::Duzeltildi => "fixed",
        }
    }

    fn ad(self) -> &'static str {
        match self {
            Karar::Biliniyor => lang::pick("biliniyor", "known"),
            Karar::Duzeltildi => lang::pick("düzeltildi", "fixed"),
        }
    }
}

/// Dosyadaki bir işaret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Isaret {
    pub karar: Karar,
    /// Konduğunda okunan son kaydın zamanı.
    pub zaman: DateTime,
    /// İşaretlenen grup, o günkü haliyle.
    pub(super) grup: Grup,
}

/// Rapordaki bir satırın işareti.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SatirIsareti {
    pub durum: Durum,
    /// `Isaret::zaman`.
    pub zaman: DateTime,
    /// Düzeltildiyse: o zamandan beri görülmemesi şansla açıklanamaz mı (`susma`)? Log sonrasını içermiyorsa None.
    pub guclu: Option<bool>,
}

/// Sıra önemlidir: bir satıra birkaç işaret uyarsa en büyüğü geçerlidir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Durum {
    Biliniyor,
    /// Düzeltildi ve bu raporda yeni kaydı yok.
    Duzeltildi,
    /// Düzeltilmişti, yine görüldü.
    GeriGeldi,
}

impl SatirIsareti {
    /// Satır tablonun sonuna alınır mı?
    pub fn sona(self) -> bool {
        self.durum != Durum::GeriGeldi
    }

    /// Çıktılarda satırın altında yazan metin.
    pub fn metni(self) -> String {
        let zaman = self.zaman;
        match (self.durum, lang::current()) {
            (Durum::Biliniyor, _) => Karar::Biliniyor.ad().to_owned(),
            (Durum::Duzeltildi, Lang::Tr) => match self.guclu {
                None => format!("düzeltildi; raporda {zaman} sonrasına ait kayıt yok"),
                Some(true) => format!(
                    "düzeltildi, {zaman} sonrasında görülmedi; kanıtı güçlü (sürseydi büyük olasılıkla görülürdü)"
                ),
                Some(false) => format!(
                    "düzeltildi, {zaman} sonrasında görülmedi; kanıtı zayıf (sürüyor da olabilir)"
                ),
            },
            (Durum::Duzeltildi, Lang::En) => match self.guclu {
                None => format!("fixed; the report has no records after {zaman}"),
                Some(true) => format!(
                    "fixed, not seen after {zaman}; strong evidence (it would very likely have been seen)"
                ),
                Some(false) => {
                    format!("fixed, not seen after {zaman}; weak evidence (it may still be there)")
                }
            },
            (Durum::GeriGeldi, Lang::Tr) => {
                format!("geri geldi, {zaman} itibarıyla düzeltilmişti")
            }
            (Durum::GeriGeldi, Lang::En) => format!("came back, was fixed as of {zaman}"),
        }
    }

    /// `metni`nin etiketi.
    pub fn etiketi() -> &'static str {
        lang::pick("durum", "status")
    }

    /// JSON'daki adı.
    pub fn json_adi(self) -> &'static str {
        match self.durum {
            Durum::Biliniyor => Karar::Biliniyor.dosyadaki_ad(),
            Durum::Duzeltildi => Karar::Duzeltildi.dosyadaki_ad(),
            Durum::GeriGeldi => "came_back",
        }
    }
}

/// İşaretleme yapılamadı; dosyaya dokunulmaz.
#[derive(Debug, PartialEq, Eq)]
pub enum IsaretHatasi {
    /// Metni taşıyan grup (`Kaldir`da işaretli grup) yok.
    Yok { metin: String, kaldir: bool },
    /// Metni birden çok grup taşıyor: hepsinin sayısı ve ilk birkaçı.
    Cok {
        metin: String,
        adet: usize,
        ilkleri: Vec<String>,
    },
}

impl std::fmt::Display for IsaretHatasi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IsaretHatasi::Yok { metin, kaldir } => {
                let metin = gorunur(metin);
                match (lang::current(), kaldir) {
                    (Lang::Tr, false) => write!(
                        f,
                        "raporda ve hafızada kalıbında ya da yerinde \"{metin}\" geçen bir grup yok"
                    ),
                    (Lang::Tr, true) => write!(
                        f,
                        "kalıbında ya da yerinde \"{metin}\" geçen işaretli bir grup yok"
                    ),
                    (Lang::En, false) => write!(
                        f,
                        "no group in the report or in the memory has \"{metin}\" in its pattern or location"
                    ),
                    (Lang::En, true) => write!(
                        f,
                        "no marked group has \"{metin}\" in its pattern or location"
                    ),
                }
            }
            IsaretHatasi::Cok {
                metin,
                adet,
                ilkleri,
            } => {
                let metin = gorunur(metin);
                match lang::current() {
                    Lang::Tr => write!(
                        f,
                        "\"{metin}\" {adet} grupta geçiyor; tek bir grubu anlatan bir metin verin (mesaj, yer ya da aşağıdaki satırlardan biri):"
                    )?,
                    Lang::En => write!(
                        f,
                        "\"{metin}\" is in {adet} groups; give a text that only one has (its message, its location or one of these lines):"
                    )?,
                }
                for aday in ilkleri {
                    write!(f, "\n  {aday}")?;
                }
                match adet - ilkleri.len() {
                    0 => Ok(()),
                    kalan => write!(f, "\n  … +{kalan}"),
                }
            }
        }
    }
}

/// Aranabilecek bir grup ve ekranda görünen yazılışları.
struct Aday {
    grup: Grup,
    kalip: String,
    yer: Option<String>,
}

impl Aday {
    fn satirdan(grup: Grup, satir: &KalipSatiri) -> Aday {
        let yer = satir.parmak_izi.as_ref();
        Aday {
            yer: yer.map(|yer| gorunur(&yer.to_string()).into_owned()),
            ..Aday::gruptan(grup)
        }
    }

    fn gruptan(grup: Grup) -> Aday {
        let yer = grup.istisna.as_ref().map(|istisna| {
            let mut yer = istisna.dosya.clone().unwrap_or_default();
            if let Some(satir) = istisna.satir {
                yer += &format!(":{satir}");
            }
            if let Some(uye) = &istisna.uye {
                yer += &format!(", {uye}()");
            }
            let sinif = &istisna.sinif;
            gorunur(format!("{yer} ({sinif})").trim_start()).into_owned()
        });
        Aday {
            kalip: gorunur(&grup.kalip).into_owned(),
            yer,
            grup,
        }
    }

    /// Kalıbı ve yeri tek satırda; bu satır da aranabilir.
    fn satiri(&self) -> String {
        let kalip = lang::placeholders(&self.kalip);
        match &self.yer {
            Some(yer) => format!("{kalip} — {yer}"),
            None => kalip.into_owned(),
        }
    }

    /// Metin adayın yazılışlarından birinde geçiyor mu, ya da biri midir (`tam`)?
    fn uyar(&self, metin: &str, tam: bool) -> bool {
        let bak = |yazi: &str| {
            if tam {
                yazi == metin
            } else {
                yazi.contains(metin)
            }
        };
        // Yer tutucular raporda seçili dilde, JSON'da İngilizcedir
        bak(&self.kalip)
            || bak(&lang::placeholders(&self.kalip))
            || self.yer.as_deref().is_some_and(bak)
            || bak(&self.satiri())
    }
}

/// Metnin anlattığı adayın sırası; hiçbirinde geçmiyorsa None. Bir adayın kendisi olan metin
/// başka adaylarda da geçebilir: `Ödeme alınamadı`, `Ödeme alınamadı: zaman aşımı`nın parçasıdır.
fn sec(adaylar: &[Aday], metin: &str) -> Result<Option<usize>, IsaretHatasi> {
    // Rapordan kopyalanan uzun bir kalıbın sonu kesiktir
    let aranan = metin.trim().trim_end_matches('…');
    for tam in [true, false] {
        let mut uyanlar: Vec<usize> = Vec::new();
        for (sira, aday) in adaylar.iter().enumerate() {
            let onceki = |&uyan: &usize| adaylar[uyan].grup.anahtar() == aday.grup.anahtar();
            if aday.uyar(aranan, tam) && !uyanlar.iter().any(onceki) {
                uyanlar.push(sira);
            }
        }
        match uyanlar[..] {
            [] => {}
            [tek] => return Ok(Some(tek)),
            _ => {
                let ilkleri = uyanlar.iter().take(EN_COK_ADAY);
                return Err(IsaretHatasi::Cok {
                    metin: metin.to_owned(),
                    adet: uyanlar.len(),
                    ilkleri: ilkleri.map(|&sira| adaylar[sira].satiri()).collect(),
                });
            }
        }
    }
    Ok(None)
}

/// Bir işaretlemeyi uygular; dönen metin, işaretlenen grubu anlatır. `son`: okunan son kaydın
/// zamanı.
pub(super) fn uygula(
    isaretler: &mut Vec<Isaret>,
    islem: &Islem,
    analiz: &KalipAnalizi,
    hafizadaki: &[Grup],
    son: Option<DateTime>,
) -> Result<String, IsaretHatasi> {
    let satirlar = || {
        (super::satirlar(analiz).zip(&analiz.satirlar))
            .filter(|(grup, _)| !sigmayan(analiz, grup))
            .map(|(grup, satir)| Aday::satirdan(grup, satir))
    };
    let (karar, metin) = match islem {
        Islem::Isaretle(karar, metin) => (*karar, metin),
        Islem::Kaldir(metin) => return kaldir(isaretler, metin, satirlar()),
    };
    let yok = || IsaretHatasi::Yok {
        metin: metin.clone(),
        kaldir: false,
    };
    // Önce rapordakiler: hafızada aynı hatanın eski halleri de durabilir
    let mut adaylar: Vec<Aday> = satirlar().collect();
    let secilen = match sec(&adaylar, metin)? {
        Some(sira) => sira,
        None => {
            adaylar = hafizadaki.iter().cloned().map(Aday::gruptan).collect();
            sec(&adaylar, metin)?.ok_or_else(yok)?
        }
    };
    let aday = adaylar.swap_remove(secilen);
    // Yenisinin bütünüyle anlattığı eski işaretlerin yerine geçer
    let eskileri: Vec<usize> = eslesen(isaretler, &aday.grup)
        .into_iter()
        .filter(|&sira| kalibi_kapsar(&aday.grup, &isaretler[sira].grup))
        .collect();
    cikar(isaretler, &eskileri);
    let satiri = aday.satiri();
    isaretler.push(Isaret {
        karar,
        zaman: son.map_or(aday.grup.son, |son| son.max(aday.grup.son)),
        grup: aday.grup,
    });
    isaretler.sort_by(|a, b| a.grup.anahtar().cmp(&b.grup.anahtar()));
    Ok(bildirim(karar.ad(), &satiri))
}

/// Metnin anlattığı işareti siler. İşaret kendi yazılışıyla da, bugün uyduğu satırınkiyle de
/// bulunur.
fn kaldir(
    isaretler: &mut Vec<Isaret>,
    metin: &str,
    satirlar: impl Iterator<Item = Aday>,
) -> Result<String, IsaretHatasi> {
    let kendileri = isaretler.iter().map(|isaret| isaret.grup.clone());
    let mut adaylar: Vec<Aday> = kendileri.map(Aday::gruptan).collect();
    if let Some(sira) = sec(&adaylar, metin)? {
        cikar(isaretler, &[sira]);
        return Ok(bildirim(
            lang::pick("işareti kaldırıldı", "unmarked"),
            &adaylar[sira].satiri(),
        ));
    }
    adaylar = satirlar
        .filter(|aday| !eslesen(isaretler, &aday.grup).is_empty())
        .collect();
    let secilen = sec(&adaylar, metin)?.ok_or_else(|| IsaretHatasi::Yok {
        metin: metin.to_owned(),
        kaldir: true,
    })?;
    let eskileri = eslesen(isaretler, &adaylar[secilen].grup);
    cikar(isaretler, &eskileri);
    Ok(bildirim(
        lang::pick("işareti kaldırıldı", "unmarked"),
        &adaylar[secilen].satiri(),
    ))
}

fn bildirim(ne: &str, satiri: &str) -> String {
    format!("{ne}: {}", kisalt(satiri, 300))
}

fn cikar(isaretler: &mut Vec<Isaret>, siralar: &[usize]) {
    let mut sira = 0..;
    isaretler.retain(|_| !siralar.contains(&sira.next().expect("sonsuz")));
}

/// Grubun hatasını anlatan işaretler: birebir aynısı varsa yalnızca o, çünkü kullanıcı kararını
/// tam bu grup için vermiştir.
fn eslesen(isaretler: &[Isaret], grup: &Grup) -> Vec<usize> {
    let gruplar: Vec<Grup> = isaretler.iter().map(|isaret| isaret.grup.clone()).collect();
    bul(&mut Dizin::new(&gruplar), grup)
}

fn bul(dizin: &mut Dizin<'_>, grup: &Grup) -> Vec<usize> {
    match dizin.ayni(grup) {
        Some(ayni) => vec![ayni],
        None => dizin.bul(grup),
    }
}

/// Raporun her satırının işareti, satırların sırasıyla. Kanıtlarının gücünü `Ozet::isaretle` koyar.
pub(super) fn satir_isaretleri(
    isaretler: &[Isaret],
    analiz: &KalipAnalizi,
) -> Vec<Option<SatirIsareti>> {
    let gruplar: Vec<Grup> = isaretler.iter().map(|isaret| isaret.grup.clone()).collect();
    let mut dizin = Dizin::new(&gruplar);
    super::satirlar(analiz)
        .map(|satir| {
            if sigmayan(analiz, &satir) {
                return None;
            }
            let uyanlar = bul(&mut dizin, &satir).into_iter();
            uyanlar
                .filter_map(|sira| isaretler[sira].satirda(&satir))
                .max_by_key(|isaret| (isaret.durum, isaret.zaman))
        })
        .collect()
}

impl Isaret {
    /// İşaretin, aynı hata olabilen (`ayni_hata`) bir satır için söylediği.
    fn satirda(&self, satir: &Grup) -> Option<SatirIsareti> {
        let durum = match self.karar {
            Karar::Duzeltildi if satir.son > self.zaman => Durum::GeriGeldi,
            _ if !kalibi_kapsar(&self.grup, satir) => return None,
            Karar::Duzeltildi => Durum::Duzeltildi,
            Karar::Biliniyor if yeterince_onemli(&self.grup, satir) => Durum::Biliniyor,
            Karar::Biliniyor => return None,
        };
        Some(SatirIsareti {
            durum,
            zaman: self.zaman,
            guclu: None,
        })
    }
}

/// `genis`in kalıbı `dar`ınkinin anlattığı her mesajı anlatıyor mu? Belirteç sayıları aynıdır.
fn kalibi_kapsar(genis: &Grup, dar: &Grup) -> bool {
    (genis.belirtecler().zip(dar.belirtecler())).all(|(genis, dar)| belirteci_kapsar(&genis, &dar))
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::hafiza::{Hafiza, HafizaSecenegi};
    use crate::rapor::{Ozet, RaporAyarlari};

    fn ozet(log: &str) -> Ozet {
        Ozet::metinden("a.log", log, &RaporAyarlari::default()).unwrap()
    }

    fn bos() -> Hafiza {
        Hafiza {
            secenek: HafizaSecenegi {
                dosya: "h.json".into(),
                salt_okunur: false,
                islemler: Vec::new(),
            },
            yazilan_yol: "h.json".to_owned(),
            metin: None,
            ayarlar: None,
            gruplar: Vec::new(),
            isaretler: Vec::new(),
        }
    }

    fn satir(saat: &str, seviye: &str, mesaj: &str) -> String {
        format!("[2026-12-30 {saat}] a.{seviye}: {mesaj}\n")
    }

    fn istisna(saat: &str, mesaj: &str, fonksiyon: &str) -> String {
        let hata = r"[object] (App\\Hata(code: 0): ";
        format!(
            "[2026-12-30 {saat}] a.ERROR: {mesaj} {{\"exception\":\"{hata}{mesaj} at /srv/app/Sepet.php:7)\n[stacktrace]\n#0 /srv/app/Http/Kasa.php(3): App\\\\Sepet->{fonksiyon}()\n#1 {{main}}\n\"}} \n"
        )
    }

    fn isle(hafiza: &mut Hafiza, ozet: &Ozet, islem: Islem) -> Result<String, IsaretHatasi> {
        let son = ozet.zaman_araligi.map(|(_, son)| son);
        uygula(
            &mut hafiza.isaretler,
            &islem,
            &ozet.analiz,
            &hafiza.gruplar,
            son,
        )
    }

    fn durumlar(hafiza: &Hafiza, log: &str) -> Vec<(String, Option<Durum>)> {
        let ozet = ozet(log);
        let isaretler = satir_isaretleri(&hafiza.isaretler, &ozet.analiz);
        let kaliplar = ozet.analiz.satirlar.iter().map(|satir| satir.kalip.clone());
        let mut hepsi: Vec<_> = kaliplar
            .zip(isaretler.into_iter().map(|isaret| Some(isaret?.durum)))
            .collect();
        hepsi.sort();
        hepsi
    }

    fn biliniyor(metin: &str) -> Islem {
        Islem::Isaretle(Karar::Biliniyor, metin.to_owned())
    }

    fn duzeltildi(metin: &str) -> Islem {
        Islem::Isaretle(Karar::Duzeltildi, metin.to_owned())
    }

    #[test]
    fn duzeltilen_ancak_isaretten_sonra_gorulurse_geri_gelir() {
        let eski = satir("10:00:00", "ERROR", "Disk dolu") + &satir("11:00:00", "INFO", "Bitti");
        let mut hafiza = bos();
        isle(&mut hafiza, &ozet(&eski), duzeltildi("Disk dolu")).unwrap();
        // İşaret hatanın son görüldüğü değil, logun okunduğu son andadır
        let durum = |log: &str| durumlar(&hafiza, log)[1].1;
        assert_eq!(durum(&eski), Some(Durum::Duzeltildi));
        let ek = |saat| format!("{eski}{}", satir(saat, "ERROR", "Disk dolu"));
        assert_eq!(durum(&ek("11:00:00")), Some(Durum::Duzeltildi));
        assert_eq!(durum(&ek("11:00:01")), Some(Durum::GeriGeldi));
    }

    #[test]
    fn yeniden_duzeltilen_susar() {
        let mut hafiza = bos();
        let log = satir("10:00:00", "ERROR", "Disk dolu");
        isle(&mut hafiza, &ozet(&log), duzeltildi("Disk")).unwrap();
        let yeni = log + &satir("12:00:00", "ERROR", "Disk dolu");
        assert_eq!(durumlar(&hafiza, &yeni)[0].1, Some(Durum::GeriGeldi));
        isle(&mut hafiza, &ozet(&yeni), duzeltildi("Disk")).unwrap();
        assert_eq!(hafiza.isaretler.len(), 1);
        assert_eq!(durumlar(&hafiza, &yeni)[0].1, Some(Durum::Duzeltildi));
    }

    /// Bilinen `emails` kuyruğu, başka kuyrukların da olduğu satırı sona aldırmaz; düzeltilmiş
    /// olsaydı satır onun dönüşü olabilirdi.
    #[test]
    fn dar_bir_isaret_genis_satiri_susturmaz() {
        let dar = satir("10:00:00", "ERROR", "Kuyruk durdu simdi emails");
        let genis: String = (0..30)
            .map(|no| {
                let ad: String = [b'a' + no / 26, b'a' + no % 26, b'x']
                    .map(char::from)
                    .into_iter()
                    .collect();
                satir("11:00:00", "ERROR", &format!("Kuyruk durdu simdi {ad}"))
            })
            .collect();
        let kalip = "Kuyruk durdu simdi <*>".to_owned();
        for (karar, beklenen) in [
            (Karar::Biliniyor, None),
            (Karar::Duzeltildi, Some(Durum::GeriGeldi)),
        ] {
            let mut hafiza = bos();
            let islem = Islem::Isaretle(karar, "emails".to_owned());
            isle(&mut hafiza, &ozet(&dar), islem).unwrap();
            assert_eq!(durumlar(&hafiza, &genis), [(kalip.clone(), beklenen)]);
            // Geniş kalıp işaretlenince dar olanın yerine geçer ve onu da anlatır
            let islem = Islem::Isaretle(karar, "Kuyruk durdu".to_owned());
            isle(&mut hafiza, &ozet(&genis), islem).unwrap();
            assert_eq!(hafiza.isaretler.len(), 1);
            assert!(durumlar(&hafiza, &dar)[0].1.is_some());
        }
    }

    #[test]
    fn bilinen_hata_agirlasirsa_one_cikar() {
        let mut hafiza = bos();
        let log = satir("10:00:00", "ERROR", "Disk dolu");
        isle(&mut hafiza, &ozet(&log), biliniyor("Disk dolu")).unwrap();
        assert_eq!(durumlar(&hafiza, &log)[0].1, Some(Durum::Biliniyor));
        let sonra = satir("23:00:00", "WARNING", "Disk dolu");
        assert_eq!(durumlar(&hafiza, &sonra)[0].1, Some(Durum::Biliniyor));
        let agir = satir("23:00:00", "CRITICAL", "Disk dolu");
        assert_eq!(durumlar(&hafiza, &agir)[0].1, None);
    }

    #[test]
    fn metin_tek_bir_grubu_anlatmali() {
        let log = istisna("10:00:00", "Kart yok", "ode")
            + &istisna("10:00:01", "Kart yok", "iade")
            + &satir("10:00:02", "ERROR", "Odeme alinamadi")
            + &satir("10:00:03", "ERROR", "Odeme alinamadi: zaman asimi");
        let ozet = ozet(&log);
        let mut hafiza = bos();
        let hata = isle(&mut hafiza, &ozet, biliniyor("Kart yok")).unwrap_err();
        let IsaretHatasi::Cok { adet, ilkleri, .. } = &hata else {
            panic!("{hata:?}");
        };
        assert_eq!((*adet, ilkleri.len()), (2, 2));
        assert!(hata.to_string().contains("app/Sepet.php:7, "), "{hata}");
        // Hatada yazan satırların her biri tek grubu anlatır
        for aday in ilkleri {
            isle(&mut hafiza, &ozet, biliniyor(aday)).unwrap();
        }
        assert_eq!(hafiza.isaretler.len(), 2);
        // Fonksiyon adı, kesik kalıp ve bütünüyle aynı kalıp
        for metin in ["iade()", "Odeme alinamadi: za…", "Odeme alinamadi"] {
            let bildirim = isle(&mut hafiza, &ozet, duzeltildi(metin)).unwrap();
            assert!(bildirim.contains(metin.trim_end_matches('…')), "{bildirim}");
        }
        assert_eq!(hafiza.isaretler.len(), 4);
        assert_eq!(
            isle(&mut hafiza, &ozet, biliniyor("odeme")),
            Err(IsaretHatasi::Yok {
                metin: "odeme".to_owned(),
                kaldir: false
            })
        );
    }

    #[test]
    fn isaret_kaldirilir() {
        let log = satir("10:00:00", "ERROR", "Disk dolu") + &satir("10:00:01", "ERROR", "Ag yok");
        let ozet = ozet(&log);
        let mut hafiza = bos();
        isle(&mut hafiza, &ozet, biliniyor("Disk")).unwrap();
        let kaldir = |metin: &str| Islem::Kaldir(metin.to_owned());
        assert!(isle(&mut hafiza, &ozet, kaldir("Ag")).is_err());
        isle(&mut hafiza, &ozet, kaldir("Disk")).unwrap();
        assert!(hafiza.isaretler.is_empty());
    }

    /// Dizinle bulunan işaretler, bütün işaretlere tek tek bakınca bulunanlardır.
    #[test]
    fn eslesen_isaretler_tek_tek_bakinca_bulunanlardir() {
        let grup = |mut sayi: usize| {
            let kelimeler: Vec<&str> = (0..4)
                .map(|_| {
                    let kelime = ["Kart", "Kuyruk", "durdu", "<*>"][sayi % 4];
                    sayi /= 4;
                    kelime
                })
                .collect();
            let kalip = kelimeler.join(" ");
            let zaman = DateTime::from_record("2026-12-30 10:00:00");
            Grup {
                jokerler: kalip.match_indices("<*>").map(|(yer, _)| yer).collect(),
                kalip,
                istisna: None,
                seviye: crate::kayit::Seviye::Error,
                ilk: zaman,
                son: zaman,
            }
        };
        let hepsi: Vec<Grup> = (0..256).map(grup).collect();
        let isaretler: Vec<Isaret> = (hepsi.iter().step_by(3))
            .map(|grup| Isaret {
                karar: Karar::Biliniyor,
                zaman: grup.son,
                grup: grup.clone(),
            })
            .collect();
        let mut genisi = 0;
        for aranan in &hepsi {
            let kelimeler: Vec<_> = aranan.belirtecler().collect();
            let mut beklenen: Vec<usize> = (0..isaretler.len())
                .filter(|&sira| {
                    let isaretli = &isaretler[sira].grup;
                    let isaretlinin: Vec<_> = isaretli.belirtecler().collect();
                    crate::hafiza::ayni_hata((isaretli, &isaretlinin), (aranan, &kelimeler))
                })
                .collect();
            let ayni = |&sira: &usize| isaretler[sira].grup.anahtar() == aranan.anahtar();
            if let Some(ayni) = beklenen.iter().copied().find(ayni) {
                beklenen = vec![ayni];
            }
            genisi += usize::from(beklenen.len() > 1);
            assert_eq!(eslesen(&isaretler, aranan), beklenen, "{}", aranan.kalip);
        }
        assert!(genisi > 20, "{genisi}");
    }

    /// Raporda olmayan bir hata hafızadan işaretlenir.
    #[test]
    fn hafizadaki_grup_isaretlenir() {
        let mut hafiza = bos();
        let eski = ozet(&satir("10:00:00", "ERROR", "Disk dolu"));
        hafiza.gruplar = crate::hafiza::satirlar(&eski.analiz).collect();
        let bugun = ozet(&satir("12:00:00", "INFO", "Basladi"));
        isle(&mut hafiza, &bugun, duzeltildi("Disk")).unwrap();
        let isaret = &hafiza.isaretler[0];
        assert_eq!(isaret.zaman.to_string(), "2026-12-30 12:00:00");
    }
}
