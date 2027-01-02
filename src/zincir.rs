//! Önceki istisnalar: bir istisnanın sardığı istisnalar, kaydın kendi yazdığı gibi.
//!
//! PHP'de bir istisna yakalanıp başka bir istisnayla sarılabilir (`getPrevious()`). Laravel'in bir
//! sorgu hatası (`QueryException`) böyledir: içinde PDO'nun istisnası vardır. Monolog hepsini aynı kayda
//! yazar; bağı veylog kurmaz, logdan okur:
//!
//! ```text
//! {"exception":"[object] (Illuminate\\Database\\QueryException(code: 2002): ... at /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connection.php:825)
//! [stacktrace]
//! #0 ...
//!
//! [previous exception] [object] (PDOException(code: 2002): ... at /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connectors/Connector.php:66)
//! [stacktrace]
//! #0 ...
//! "}
//! ```
//!
//! Okumayı `parmak_izi` yapar, dıştaki istisnayla birlikte. Burada saklanan hali ve yazılışı vardır.
//! Zincir hatanın kimliğine katılmaz: aynı hatanın kayıtlarında farklı olabilir, o zaman raporda en çok
//! görülenler adetleriyle yazılır. Mesajları saklanmaz; sorulan hangi istisna olduğu ve yeridir.
//!
//! Burada "neden" ya da "kök neden" denmez: log yalnızca hangi istisnanın hangisini sardığını söyler
//! (`docs/arastirma-zincir-yasam.md`).

use std::borrow::Cow;

use crate::lang::{self, Lang};
use crate::rapor::{dosya_adi, gorunur, kisalt};

/// Zincirden saklanan halka sayısı: dıştakine en yakın ikisi ve en içteki. Laravel'de zincirler çoğunlukla
/// bir ya da iki halkalıdır; Monolog dokuzuncudan sonrasını yazmaz.
const EN_COK_HALKA: usize = 3;

/// Raporda kısa yazılan bir sınıf ya da dosya adı en çok bu kadar karakterdir.
const AD_SINIRI: usize = 60;

/// Bir önceki istisna.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Halka<'k> {
    /// Tam adı: `PDOException`, `Illuminate\Database\QueryException`.
    pub sinif: Cow<'k, str>,
    /// Fırlatıldığı dosya; kayıt ondan önce kesildiyse bilinmez.
    pub dosya: Option<Cow<'k, str>>,
    pub satir: Option<u32>,
}

/// Bir kaydın önceki istisnaları, dıştakine en yakın olandan en içtekine. Hiç yoksa zincir de yoktur
/// (`Option<Zincir>`): boş bir zincir saklanmaz.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Zincir<'k> {
    halkalar: Vec<Halka<'k>>,
    /// Sondan bir öncekiyle sonuncu arasında yazılmayanlar.
    atlanan: usize,
}

impl<'k> Zincir<'k> {
    /// Zincirin sonuna, yani içine bir halka daha ekler.
    pub fn ekle(&mut self, halka: Halka<'k>) {
        if self.halkalar.len() < EN_COK_HALKA {
            self.halkalar.push(halka);
        } else {
            self.halkalar[EN_COK_HALKA - 1] = halka;
            self.atlanan += 1;
        }
    }

    /// Halkası varsa kendisi, kutuda: istisnaların çoğunda yoktur, onlarda yer tutmasın.
    pub fn dolu(self) -> Option<Box<Zincir<'k>>> {
        (!self.halkalar.is_empty()).then(|| Box::new(self))
    }

    /// Satırlardan bağımsız bir kopyası.
    pub fn sahiplen(&self) -> Zincir<'static> {
        self.cevir(|halka| Halka {
            sinif: Cow::Owned(halka.sinif.to_string()),
            dosya: (halka.dosya.as_deref()).map(|dosya| Cow::Owned(dosya.to_owned())),
            satir: halka.satir,
        })
    }

    /// Halkaları teker teker çevrilmiş hali.
    pub fn cevir(&self, halka: impl FnMut(&Halka<'k>) -> Halka<'static>) -> Zincir<'static> {
        Zincir {
            halkalar: self.halkalar.iter().map(halka).collect(),
            atlanan: self.atlanan,
        }
    }

    /// Sınıf ve dosya adlarının her birini `gizle`nin verdiğiyle değiştirir.
    pub fn gizle(&mut self, gizle: impl Fn(&str) -> String) {
        for halka in &mut self.halkalar {
            halka.sinif = Cow::Owned(gizle(&halka.sinif));
            halka.dosya = (halka.dosya.as_deref()).map(|dosya| Cow::Owned(gizle(dosya)));
        }
    }

    pub fn halkalar(&self) -> &[Halka<'k>] {
        &self.halkalar
    }

    pub fn atlanan(&self) -> usize {
        self.atlanan
    }

    /// Belleğinin yaklaşık boyu, bayt olarak (`butce`).
    pub fn boy(&self) -> usize {
        let halka = |halka: &Halka<'_>| {
            size_of::<Halka<'_>>()
                + halka.sinif.len()
                + halka.dosya.as_ref().map_or(0, |dosya| dosya.len())
        };
        self.halkalar.iter().map(halka).sum()
    }

    /// Raporda kısa yazılan hali, dıştan içe:
    /// `QueryException (Connection.php:825) ← PDOException (Connector.php:66)`. Klasörler yazılmaz; derlenmiş
    /// bir şablonun adı bir özettir, onun yerine ne olduğu yazılır.
    pub fn kisa_metin(&self) -> String {
        let mut parcalar: Vec<String> = self.halkalar.iter().map(Halka::kisa_metin).collect();
        if self.atlanan > 0 {
            let baska = match lang::current() {
                Lang::Tr => format!("+{} başka", self.atlanan),
                Lang::En => format!("+{} more", self.atlanan),
            };
            parcalar.insert(EN_COK_HALKA - 1, baska);
        }
        parcalar.join(" ← ")
    }
}

impl Halka<'_> {
    fn kisa_metin(&self) -> String {
        let ad = |ad: &str| kisalt(&gorunur(ad), AD_SINIRI);
        let sinif = self.sinif.rsplit('\\').next().unwrap_or(&self.sinif);
        let Some(dosya) = &self.dosya else {
            return ad(sinif);
        };
        if derlenmis_sablon_mu(dosya) {
            let sablon = lang::pick("derlenmiş şablon", "compiled view");
            return format!("{} ({sablon})", ad(sinif));
        }
        let satir = (self.satir).map_or(String::new(), |satir| format!(":{satir}"));
        format!("{} ({}{satir})", ad(sinif), ad(dosya_adi(dosya)))
    }
}

/// Blade'in derlediği bir dosya mı: `storage/framework/views/8301f5….php`? Ayracı `/` olan bir yol için.
fn derlenmis_sablon_mu(dosya: &str) -> bool {
    const KLASOR: &str = "storage/framework/views/";
    dosya.starts_with(KLASOR) || dosya.contains(&format!("/{KLASOR}"))
}

/// Bir satırdaki istisnaların önceki istisnaları.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OncekiIstisnalar {
    /// En çok görülen zincirler ve kayıt adetleri, adede göre azalan.
    pub zincirler: Vec<(Zincir<'static>, usize)>,
    /// Listelenmeyen, saklanmış farklı zincir sayısı.
    pub baska: usize,
    /// Zinciri saklanmamış kayıtlar: bir istisnanın zincirleri çok fazlaydı ya da bellek sınırına
    /// gelindi.
    pub saklanmayan: usize,
}

impl OncekiIstisnalar {
    pub fn bos(&self) -> bool {
        self.zincirler.is_empty() && self.saklanmayan == 0
    }

    /// Zincirler, her biri adediyle yazılmış, sonra listelenmeyenler. Satırın bütün kayıtlarınınki aynıysa
    /// (`adet`: satırınki) adet yazılmaz. `bicimle`: bir zincirin kısa metninin yazılışı.
    pub fn parcalar(&self, adet: usize, bicimle: impl Fn(&str) -> String) -> Vec<String> {
        let mut parcalar: Vec<String> = (self.zincirler.iter())
            .map(|(zincir, kac)| {
                let metin = bicimle(&zincir.kisa_metin());
                match *kac == adet {
                    true => metin,
                    false => format!("{metin} ×{kac}"),
                }
            })
            .collect();
        if self.baska > 0 {
            parcalar.push(format!("+{} {}", self.baska, lang::pick("başka", "more")));
        }
        if self.saklanmayan > 0 {
            let kayit = self.saklanmayan;
            parcalar.push(match lang::current() {
                Lang::Tr => format!("{kayit} kayıtta listelenmeyenler"),
                Lang::En => format!(
                    "not listed in {}",
                    lang::counted(kayit, "", "record", "records")
                ),
            });
        }
        parcalar
    }
}

/// Önceki istisnaların etiketi.
pub fn onceki_etiketi() -> &'static str {
    lang::pick("önceki istisna", "previous exception")
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::kayit::{Kayit, KayitAlici, KayitBilgisi};
    use crate::okuyucu;
    use crate::parmak_izi::{Istisna, KonumTuru};
    use crate::satir_bicimi::SatirBicimi;

    /// Bir halkanın sınıfı ve yeri.
    type Yazili = (String, String);

    /// Metindeki ilk istisnalı kaydın zinciri (yoksa None) ve parmak izi.
    fn oku(metin: &str) -> (Option<Zincir<'static>>, String) {
        #[derive(Default)]
        struct Alan(Option<(Option<Zincir<'static>>, String)>);
        impl KayitAlici for Alan {
            fn kayit(&mut self, kayit: &Kayit<'_>, _: KayitBilgisi) {
                let Some(istisna) = Istisna::kayittan(kayit) else {
                    return;
                };
                let iz = istisna.parmak_izi(&Default::default(), KonumTuru::Metot);
                let zincir = istisna.onceki().map(Zincir::sahiplen);
                self.0
                    .get_or_insert((zincir, format!("{} {iz}", iz.sinif())));
            }
        }
        let mut alan = Alan::default();
        okuyucu::oku(metin.as_bytes(), &SatirBicimi::default(), &mut alan).unwrap();
        alan.0.expect("istisnalı bir kayıt")
    }

    /// Yolları logdaki gibi.
    fn yazili(zincir: Option<Zincir<'_>>) -> Vec<Yazili> {
        let yeri = |halka: &Halka<'_>| match (&halka.dosya, halka.satir) {
            (Some(dosya), Some(satir)) => format!("{dosya}:{satir}"),
            (None, None) => "?".to_owned(),
            baska => panic!("{baska:?}"),
        };
        let zincir = zincir.unwrap_or_default();
        let halkalar = zincir.halkalar().iter();
        halkalar
            .map(|halka| (halka.sinif.to_string(), yeri(halka)))
            .collect()
    }

    fn halkalar(metin: &str) -> Vec<Yazili> {
        yazili(oku(metin).0)
    }

    fn beklenen(halkalar: &[(&str, &str)]) -> Vec<Yazili> {
        let sahip = |&(sinif, yer): &(&str, &str)| (sinif.to_owned(), yer.to_owned());
        halkalar.iter().map(sahip).collect()
    }

    const DIS: &str = r#"[2026-10-24 16:10:02] production.ERROR: Ödeme alınamadı {"exception":"[object] (App\\Exceptions\\OdemeHatasi(code: 0): Ödeme alınamadı at /var/www/magaza/app/Services/OdemeServisi.php:64)"#;
    const YIGIN: &str = r#"
[stacktrace]
#0 /var/www/magaza/app/Http/Controllers/OdemeController.php(31): App\\Services\\OdemeServisi->tahsilEt()
#1 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/Controller.php(54): App\\Http\\Controllers\\OdemeController->odeme()
#2 {main}
"#;
    const SORGU: &str = r#"
[previous exception] [object] (Illuminate\\Database\\QueryException(code: 2002): SQLSTATE[HY000] [2002] at /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connection.php:825)"#;
    const PDO: &str = r#"
[previous exception] [object] (PDOException(code: 2002): SQLSTATE[HY000] [2002] Connection refused at /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connectors/Connector.php:66)"#;

    fn iki_halka() -> Vec<Yazili> {
        beklenen(&[
            (
                r"Illuminate\Database\QueryException",
                "/var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connection.php:825",
            ),
            (
                "PDOException",
                "/var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connectors/Connector.php:66",
            ),
        ])
    }

    #[test]
    fn satir_biciminde_yigin_izli_ve_izsiz() {
        let izli = format!("{DIS}{YIGIN}{SORGU}{YIGIN}{PDO}{YIGIN}\"}} ");
        let izsiz = format!("{DIS}{SORGU}{PDO}\"}} ");
        assert_eq!(halkalar(&izli), iki_halka());
        assert_eq!(halkalar(&izsiz), iki_halka());
        assert_eq!(halkalar(&izli.replace('\n', "\r\n")), iki_halka());
        // Zincir kimliği değiştirmez
        let tek = format!("{DIS}{YIGIN}\"}} ");
        assert_eq!(oku(&tek).0, None);
        assert_eq!(oku(&tek).1, oku(&izli).1);
        // Köke göre yazılmış yollar (Monolog'un setBasePath'i)
        let goreli = izli.replace("/var/www/magaza/", "");
        assert_eq!(
            halkalar(&goreli)[1].1,
            iki_halka()[1].1["/var/www/magaza/".len()..]
        );
    }

    /// `allowInlineLineBreaks` kapalıysa satır sonları `\n` diye yazılır ve kayıt tek satırdır.
    #[test]
    fn tek_satira_yazilmis_kayit() {
        let izli = format!("{DIS}{YIGIN}{SORGU}{YIGIN}{PDO}{YIGIN}\"}} ").replace('\n', "\\n");
        assert_eq!(izli.lines().count(), 1);
        assert_eq!(halkalar(&izli), iki_halka());
        let izsiz = format!("{DIS}{SORGU}{PDO}\"}} ").replace('\n', "\\n");
        assert_eq!(halkalar(&izsiz), iki_halka());
        assert_eq!(oku(&format!("{DIS}\"}} ")).0, None);
    }

    /// Syslog'da satır sonları `#012`dir; her satırı ayrı bir kayıt olarak da gelebilir.
    #[test]
    fn syslogun_icinde() {
        let kayit = format!("{DIS}{YIGIN}{SORGU}{YIGIN}{PDO}{YIGIN}\"}}");
        let kayit = &kayit[kayit.find("production").unwrap()..];
        let bas = "2026-10-24T16:10:02Z web1 laravel[812]: ";
        let tek = format!("{bas}{}", kayit.replace('\n', "#012"));
        assert_eq!(halkalar(&tek), iki_halka());
        // Boş satırı bir syslog kaydı olarak gelirse kayıt orada biter (docs/sinirlamalar.md)
        let satirlar: Vec<String> = (kayit.lines())
            .filter(|satir| !satir.is_empty())
            .map(|satir| format!("{bas}{satir}"))
            .collect();
        assert_eq!(halkalar(&satirlar.join("\n")), iki_halka());
    }

    #[test]
    fn windows_yollari() {
        let satir = r#"[2026-10-24 16:10:02] local.ERROR: x {"exception":"[object] (A(code: 0): x at C:\\Users\\İrem\\is at ev\\app\\A.php:3)
[previous exception] [object] (App\\B(code: 0): y at C:\\Users\\İrem\\is at ev\\app\\B.php:7)"} "#;
        let yer = r"C:\Users\İrem\is at ev\app\B.php:7";
        assert_eq!(halkalar(satir), beklenen(&[(r"App\B", yer)]));
        let json = r#"{"message":"x","context":{"exception":{"class":"A","message":"x","code":0,"file":"C:\\Users\\İrem\\is at ev\\app\\A.php:3","previous":{"class":"App\\B","message":"y","code":0,"file":"C:\\Users\\İrem\\is at ev\\app\\B.php:7"}}},"level":400,"level_name":"ERROR","channel":"local","datetime":"2026-10-24T16:10:02+00:00","extra":{}}"#;
        assert_eq!(halkalar(json), beklenen(&[(r"App\B", yer)]));
    }

    #[test]
    fn json_biciminde_ic_ice() {
        let json = |onceki: &str| {
            format!(
                r#"{{"message":"x","context":{{"exception":{{"class":"A","message":"x","code":0,"file":"/srv/app/A.php:3","previous":{onceki}}}}},"level":400,"level_name":"ERROR","channel":"local","datetime":"2026-10-24T16:10:02+00:00","extra":{{}}}}"#
            )
        };
        let halka = |sinif: &str, sonra: &str| {
            format!(
                r#"{{"class":"{sinif}","message":"gizli","code":0,"file":"/srv/app/{sinif}.php:9","trace":["/srv/app/T.php:1"]{sonra}}}"#
            )
        };
        let uc = halka(
            "B",
            &format!(
                ",\"previous\":{}",
                halka("C", ",\"previous\":{\"class\":\"D\"}")
            ),
        );
        assert_eq!(
            halkalar(&json(&uc)),
            beklenen(&[
                ("B", "/srv/app/B.php:9"),
                ("C", "/srv/app/C.php:9"),
                ("D", "?")
            ])
        );
        // Derinlik sınırında Monolog nesne yerine metin yazar; sınıf adı olmayan bir ad da bağ sayılmaz
        for son in [
            "\"Over 9 levels deep, aborting normalization\"",
            "null",
            "[]",
            r#"{"class":"bir şey","file":"/srv/app/X.php:1"}"#,
            r#"{"file":"/srv/app/X.php:1"}"#,
        ] {
            assert_eq!(oku(&json(son)).0, None, "{son}");
            let zincir = halka("B", &format!(",\"previous\":{son}"));
            assert_eq!(
                halkalar(&json(&zincir)),
                beklenen(&[("B", "/srv/app/B.php:9")]),
                "{son}"
            );
        }
    }

    /// PHP'nin kendi metni en içteki istisnadan başlar; zincir yine dıştan içedir.
    #[test]
    fn phpnin_istisna_metninde_sira_cevrilir() {
        let metin = r"[2026-10-24 16:10:02] production.ERROR: PDOException: bir in /srv/app/P.php:1
Stack trace:
#0 {main}

Next Illuminate\Database\QueryException: iki in /srv/app/Q.php:2
Stack trace:
#0 {main}

Next App\Hata: üç in /srv/app/H.php:3
Stack trace:
#0 {main}";
        let (zincir, iz) = oku(metin);
        assert!(iz.starts_with(r"App\Hata /srv/app/H.php:3"), "{iz}");
        assert_eq!(
            yazili(zincir),
            beklenen(&[
                (r"Illuminate\Database\QueryException", "/srv/app/Q.php:2"),
                ("PDOException", "/srv/app/P.php:1")
            ])
        );
        // Son başlık kesildiyse bir önceki istisna hatanın kendisidir; kendisini sarmaz
        let kesik = &metin[..metin.find("üç in").unwrap()];
        let (zincir, iz) = oku(kesik);
        assert!(iz.contains("QueryException /srv/app/Q.php:2"), "{iz}");
        assert_eq!(
            yazili(zincir),
            beklenen(&[("PDOException", "/srv/app/P.php:1")])
        );
    }

    #[test]
    fn derin_zincir_ve_monologun_siniri() {
        let mut metin = DIS.to_owned();
        for no in 1..=9 {
            metin += &format!(
                "\n[previous exception] [object] (S{no}(code: 0): x at /srv/app/S.php:{no})"
            );
        }
        metin += "\n[previous exception] Over 9 levels deep, aborting normalization\"} ";
        let (zincir, _) = oku(&metin);
        assert_eq!(zincir.as_ref().map(Zincir::atlanan), Some(6));
        assert_eq!(
            yazili(zincir),
            beklenen(&[
                ("S1", "/srv/app/S.php:1"),
                ("S2", "/srv/app/S.php:2"),
                ("S9", "/srv/app/S.php:9")
            ])
        );
    }

    /// Mesaj birkaç satır sürebilir ve kayıt her yerinden kesilmiş olabilir: bir yer ya doğrudur ya da
    /// yoktur.
    #[test]
    fn cok_satirli_mesaj_ve_kesik_kayit() {
        let cok = format!(
            "{DIS}{YIGIN}\n[previous exception] [object] (B(code: 0): olmadı at 5:12)\n\n  ikinci satır (bkz. 7)\n at /srv/app/B.php:9){YIGIN}{PDO}\"}} "
        );
        assert_eq!(
            halkalar(&cok),
            beklenen(&[
                ("B", "/srv/app/B.php:9"),
                ("PDOException", &iki_halka()[1].1)
            ])
        );
        // Yalnızca sayısı ve uydurma bir yeri olan bir mesajdan yer çıkmaz
        let yersiz = format!(
            "{DIS}{YIGIN}\n[previous exception] [object] (B(code: 0): meet at gate:5)\n[previous exception] [object] (C(code: 0): x"
        );
        assert_eq!(halkalar(&yersiz), beklenen(&[("B", "?"), ("C", "?")]));

        let tam = format!("{DIS}{YIGIN}{SORGU}{YIGIN}{PDO}{YIGIN}\"}} ");
        let (_, iz) = oku(&format!("{DIS}{YIGIN}\"}} "));
        let (ilk, son) = (DIS.len() + YIGIN.len(), tam.len());
        for kesim in (ilk..son).filter(|&kesim| tam.is_char_boundary(kesim)) {
            let (zincir, kesigin_izi) = oku(&tam[..kesim]);
            assert_eq!(kesigin_izi, iz);
            for (no, (sinif, yer)) in yazili(zincir).iter().enumerate() {
                let (tam_sinif, tam_yer) = &iki_halka()[no];
                assert_eq!(sinif, tam_sinif, "{kesim}");
                assert!(yer == "?" || yer == tam_yer, "{kesim}: {yer}");
            }
        }
    }

    fn halka(sinif: &str, dosya: &str, satir: u32) -> Halka<'static> {
        Halka {
            sinif: Cow::Owned(sinif.to_owned()),
            dosya: (!dosya.is_empty()).then(|| Cow::Owned(dosya.to_owned())),
            satir: (satir > 0).then_some(satir),
        }
    }

    fn zincir(halkalar: impl IntoIterator<Item = Halka<'static>>) -> Zincir<'static> {
        let mut zincir = Zincir::default();
        for halka in halkalar {
            zincir.ekle(halka);
        }
        zincir
    }

    #[test]
    fn uzun_zincirin_en_yakin_ikisi_ve_en_icteki_kalir() {
        let bes = zincir((1..=5).map(|no| halka(&format!("S{no}"), "app/a.php", no)));
        assert_eq!(bes.halkalar().len(), 3);
        assert_eq!(bes.atlanan(), 2);
        assert_eq!(
            bes.kisa_metin(),
            "S1 (a.php:1) ← S2 (a.php:2) ← +2 başka ← S5 (a.php:5)"
        );
        {
            let _dil = lang::scoped(Lang::En);
            assert!(bes.kisa_metin().contains("← +2 more ←"));
        }
        let uc = zincir((1..=3).map(|no| halka(&format!("S{no}"), "", 0)));
        assert_eq!(uc.kisa_metin(), "S1 ← S2 ← S3");
        assert_eq!(Zincir::default().dolu(), None);
    }

    #[test]
    fn kisa_metinde_klasor_ve_derlenmis_sablonun_ozeti_yok() {
        let metin = |sinif: &str, dosya: &str, satir| halka(sinif, dosya, satir).kisa_metin();
        assert_eq!(
            metin(
                r"Illuminate\Database\QueryException",
                "vendor/laravel/framework/src/Illuminate/Database/Connection.php",
                825
            ),
            "QueryException (Connection.php:825)"
        );
        // Kökü bulunamayan yol da klasörsüzdür
        assert_eq!(metin("X", "/home/ayse/magaza/A.php", 3), "X (A.php:3)");
        for yol in [
            "storage/framework/views/8301f5.php",
            "/srv/a/storage/framework/views/8301f5.php",
        ] {
            assert_eq!(
                metin("ErrorException", yol, 2),
                "ErrorException (derlenmiş şablon)"
            );
        }
        // Güvenli rapordaki numaralar
        assert_eq!(metin("<CLASS-2>", "<FILE-5>", 0), "<CLASS-2> (<FILE-5>)");
        // Terminale komut gönderen bir ad ve çok uzun bir ad
        let uzun = metin(&"Çok".repeat(40), "app/\u{1b}[2J.php", 1);
        assert!(uzun.contains("(␛[2J.php:1)"), "{uzun}");
        assert!(uzun.contains("…") && uzun.chars().count() < 80, "{uzun}");
    }

    #[test]
    fn adet_yalnizca_hepsinde_ayni_degilse() {
        let bir = zincir([halka("PDOException", "app/a.php", 1)]);
        let iki = zincir([halka("RedisException", "", 0)]);
        let oncekiler = |zincirler, baska, saklanmayan| OncekiIstisnalar {
            zincirler,
            baska,
            saklanmayan,
        };
        let hepsi = oncekiler(vec![(bir.clone(), 4)], 0, 0);
        assert_eq!(hepsi.parcalar(4, str::to_owned), ["PDOException (a.php:1)"]);
        let karisik = oncekiler(vec![(bir, 3), (iki, 2)], 1, 7);
        assert_eq!(
            karisik.parcalar(20, |metin| format!("`{metin}`")),
            [
                "`PDOException (a.php:1)` ×3",
                "`RedisException` ×2",
                "+1 başka",
                "7 kayıtta listelenmeyenler"
            ]
        );
        assert!(!karisik.bos());
        assert!(OncekiIstisnalar::default().bos());
        assert!(!oncekiler(Vec::new(), 0, 1).bos());
    }
}
