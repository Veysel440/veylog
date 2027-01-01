//! Ruby'nin yığın izi: içten dışa `dosya:satır:in metot`.
//!
//! ```text
//! baglanti koptu (Magaza::OdemeHatasi)                      Logger
//! /srv/magaza/app/odeme.rb:42:in 'Odeme#al'                 Ruby 3.4; öncesinde `al'
//! /usr/lib/ruby/gems/3.3.0/gems/rack-3.0.0/lib/x.rb:9:in `call'
//!
//! ActiveRecord::RecordNotFound (Couldn't find Siparis):     Rails
//!
//! app/controllers/siparis_controller.rb:12:in `show'
//! ```
//!
//! Sınıf çerçevelerden önceki satırlardadır. Yazmıyorsa (`log.error(e.backtrace.join("\n"))`) iz
//! okunmaz.

use std::borrow::Cow;

use super::{Baslik, YabanciIstisna, YabanciYer};

#[derive(Default)]
pub struct Ruby<'a> {
    /// `Sınıf (mesaj):` ya da `...: mesaj (Sınıf)`; çerçevelerden önce, en son bulunan.
    sinif: Option<Baslik<'a>>,
    /// `Sınıf: mesaj`
    zayif: Option<Baslik<'a>>,
    cerceve_var: bool,
    yer: Option<YabanciYer<'a>>,
    /// Paketleri kendi içinde (`vendor/bundle`) olan projenin klasörü.
    kok: Option<&'a str>,
}

impl<'a> Ruby<'a> {
    pub fn satir(&mut self, satir: &'a str) {
        let satir = etiketsiz(satir);
        let Some((dosya, no, metot, kalan)) = cerceve(satir) else {
            if !self.cerceve_var {
                self.baslik(satir);
            }
            return;
        };
        // `Exception#full_message`: `/srv/a.rb:3:in 'al': mesaj (Sınıf)`
        if !self.cerceve_var
            && let Some(mesaj) = kalan.strip_prefix(": ")
        {
            self.baslik(mesaj);
        }
        self.cerceve_var = true;
        self.kok = (self.kok).or_else(|| dosya.split_once("/vendor/bundle/").map(|(kok, _)| kok));
        let kutuphane = ["/gems/", "/lib/ruby/", "/rubygems/", "/bundler/"]
            .iter()
            .any(|klasor| dosya.contains(klasor))
            || dosya.starts_with(['<', '('])
            || kisaltilmis_paket_mi(dosya);
        if self.yer.is_none() && !kutuphane {
            self.yer = Some(YabanciYer {
                dosya: Cow::Borrowed(dosya),
                satir: Some(no),
                metot: metot.map(Cow::Borrowed),
            });
        }
    }

    fn baslik(&mut self, satir: &'a str) {
        if let Some((sinif, mesaj)) = rails_basligi(satir) {
            self.sinif = self.sinif.or(Some((sinif, Some(mesaj))));
        } else if let Some((mesaj, sinif)) = sondaki_sinif(satir) {
            self.sinif = Some((sinif, Some(mesaj)));
        } else {
            let baslik = (satir.split_once(": "))
                .map(|(sinif, mesaj)| (sinif, Some(mesaj)))
                .or(satir.strip_suffix(':').map(|sinif| (sinif, None)));
            self.zayif = (self.zayif).or(baslik.filter(|(sinif, _)| sinif_adi_mi(sinif)));
        }
    }

    pub fn bitir(mut self, mesaj: &'a str) -> Option<YabanciIstisna<'a>> {
        if !self.cerceve_var {
            return None;
        }
        if self.sinif.is_none() {
            // Mesajın son satırı çerçevelerin hemen önündedir
            for satir in mesaj.lines() {
                self.baslik(etiketsiz(satir));
            }
        }
        let (sinif, mesaj) = self.sinif.or(self.zayif)?;
        if let (Some(kok), Some(yer)) = (self.kok, &mut self.yer)
            && let Cow::Borrowed(dosya) = yer.dosya
            && let Some(kisa) = dosya.strip_prefix(kok).and_then(|d| d.strip_prefix('/'))
        {
            yer.dosya = Cow::Borrowed(kisa);
        }
        Some(YabanciIstisna {
            sinif,
            mesaj,
            yer: self.yer,
            dagitim: None,
        })
    }
}

/// Rails'in istek etiketleri atılmış satır: `[istek-no] [kullanici] metin`.
pub fn etiketsiz(satir: &str) -> &str {
    let mut kalan = satir.trim();
    while let Some((_, geri)) = kalan.strip_prefix('[').and_then(|g| g.split_once(']')) {
        kalan = geri.trim_start();
    }
    kalan
}

/// `ActiveRecord::RecordNotFound (Couldn't find Siparis):` → sınıf ve mesaj.
pub fn rails_basligi(satir: &str) -> Option<(&str, &str)> {
    let (sinif, kalan) = satir.split_once(" (")?;
    let mesaj = kalan.strip_suffix("):").or(kalan.strip_suffix(')'))?;
    // `Odeme (Detay)`: tek kelimelik bir ad cümlenin parçası da olabilir
    let kesin = kalan.ends_with(':') || sinif.contains("::");
    (kesin && sinif_adi_mi(sinif)).then_some((sinif, mesaj))
}

/// `baglanti koptu (Magaza::OdemeHatasi)` → mesaj ve sınıf.
fn sondaki_sinif(satir: &str) -> Option<(&str, &str)> {
    let (mesaj, sinif) = satir.strip_suffix(')')?.rsplit_once('(')?;
    sinif_adi_mi(sinif).then_some((mesaj, sinif))
}

fn sinif_adi_mi(ad: &str) -> bool {
    ad.len() <= 256
        && ad.split("::").all(|parca| {
            parca.starts_with(|harf: char| harf.is_ascii_uppercase())
                && parca
                    .bytes()
                    .all(|bayt| bayt.is_ascii_alphanumeric() || bayt == b'_')
        })
}

/// `from /srv/a.rb:42:in 'Odeme#al'` → dosya, satır, metot ve ondan sonrası.
fn cerceve(satir: &str) -> Option<(&str, u32, Option<&str>, &str)> {
    let satir = satir.strip_prefix("from ").unwrap_or(satir);
    let (konum, ad) = satir.split_once(":in ")?;
    let (dosya, no) = konum.rsplit_once(':')?;
    let no = no.parse().ok()?;
    let (ad, kalan) = ad.strip_prefix(['`', '\''])?.split_once('\'')?;
    (!dosya.is_empty()).then(|| (dosya, no, metot(ad), kalan))
}

/// Rails paketlerin yolunu kısaltır: `activerecord (7.1.0) lib/active_record/core.rb`.
fn kisaltilmis_paket_mi(dosya: &str) -> bool {
    dosya.split_once(" (").is_some_and(|(paket, surum)| {
        !paket.contains('/') && surum.starts_with(|harf: char| harf.is_ascii_digit())
    })
}

/// `block (2 levels) in Odeme#al` → `Odeme#al`. Dosyanın kendisi (`<main>`) ve derlenmiş bir
/// şablon metot değildir.
fn metot(ad: &str) -> Option<&str> {
    let ad = ad.rsplit_once(" in ").map_or(ad, |(_, ad)| ad);
    let uretilen = ad.starts_with('<') || ad.contains("_app_views_");
    (!ad.is_empty() && !uretilen).then_some(ad)
}
