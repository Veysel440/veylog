//! Satırlara yayılmış JSON kayıtları: girintili yazılmış nesneler ve JSON dizileri.
//!
//! ```text
//! {                                        [
//!   "time": "2026-12-29T10:00:01Z",          {"time": "...", "msg": "a"},
//!   "msg": "a"                               {"time": "...", "msg": "b"}
//! }                                        ]
//! ```
//!
//! Satırlar, `{` ile başlayan nesne kapanana kadar biriktirilir (`JsonBlok`); nesne o zaman tek
//! satırda yazılmış gibi okunur (`genel_log::json_satiri`). Nesnenin nerede bittiğini bulmak için
//! JSON'un tamamı okunmaz: metinler atlanır, parantezler sayılır. Böylece her satıra bir kez
//! bakılır, uzun bir nesne baştan baştan okunmaz.
//!
//! **Yarım kalan nesneler.** Hiç kapanmayan bir nesne ardındaki kayıtları da yutmamalıdır. JSON'da
//! bir metin satır sonunu aşamaz, metinlerin dışında az sayıda karakter geçebilir ve bir nesnenin
//! içinde `{` yalnızca `:`'dan sonra gelir. Bunlara uymayan ilk satırda blok bırakılır, satır
//! kendi başına okunur. Blok en fazla `SINIR` bayttır.

/// Bir kaydın satırlarının toplam boyu en fazla bu kadar bayttır.
const SINIR: usize = crate::kayit::BASLIK_SINIRI;

/// Açılmış, henüz kapanmamış bir nesne.
#[derive(Debug, Default)]
pub struct JsonBlok {
    /// Nesnenin şimdiye kadarki metni; satırların arasında `\n`.
    metin: String,
    /// Açık parantezler: nesne mi (`{`), dizi mi (`[`)?
    acik: Vec<bool>,
    /// Son anlamlı karakter; metinler `"`, sayılar ve sabitler `0` sayılır.
    onceki: u8,
    /// Başladığı satırdan sonra okunan satırlar.
    pub devam: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Durum {
    /// Nesne kapandı; satırın ondan sonrası bu bayttan başlar.
    Bitti(usize),
    Suruyor,
    /// Bu bir JSON nesnesi değil, ya da satır onun devamı olamaz.
    Gecersiz,
}

impl JsonBlok {
    /// Nesnenin `{`'den `}`'ye metni; `Durum::Bitti`den sonra tamamı.
    pub fn metin(&self) -> &str {
        &self.metin
    }

    /// Nesnenin sıradaki satırı; ilkinde `{` ile başlamalıdır.
    pub fn besle(&mut self, satir: &str) -> Durum {
        let baytlar = satir.as_bytes();
        let mut yer = 0;
        while let Some(&bayt) = baytlar.get(yer) {
            match bayt {
                b' ' | b'\t' | b'\r' => {
                    yer += 1;
                    continue;
                }
                b'"' => match metin_sonu(&baytlar[yer + 1..]) {
                    Some(boy) => yer += boy + 1,
                    None => return Durum::Gecersiz,
                },
                b'{' | b'[' => {
                    let olur = match self.acik.last() {
                        None => self.metin.is_empty() && bayt == b'{' && yer == 0,
                        Some(true) => self.onceki == b':',
                        Some(false) => matches!(self.onceki, b'[' | b','),
                    };
                    // JSON okuyucunun derinlik sınırından (127) derini zaten okunamaz
                    if !olur || self.acik.len() > 127 {
                        return Durum::Gecersiz;
                    }
                    self.acik.push(bayt == b'{');
                }
                b'}' | b']' => {
                    if self.acik.pop() != Some(bayt == b'}') {
                        return Durum::Gecersiz;
                    }
                    if self.acik.is_empty() {
                        return match self.ekle(&satir[..=yer]) {
                            true => Durum::Bitti(yer + 1),
                            false => Durum::Gecersiz,
                        };
                    }
                }
                b':' | b',' => {}
                // Sayılar, `true`, `false`, `null`
                b'0'..=b'9' | b'a'..=b'z' | b'E' | b'+' | b'-' | b'.' => {
                    self.onceki = b'0';
                    yer += 1;
                    continue;
                }
                _ => return Durum::Gecersiz,
            }
            self.onceki = bayt;
            yer += 1;
        }
        match self.ekle(satir) {
            true => Durum::Suruyor,
            false => Durum::Gecersiz,
        }
    }

    fn ekle(&mut self, satir: &str) -> bool {
        if self.metin.len() + satir.len() >= SINIR {
            return false;
        }
        if !self.metin.is_empty() {
            self.metin.push('\n');
        }
        self.metin.push_str(satir);
        true
    }
}

/// Açılış tırnağından sonrasında kapanış tırnağının yeri.
fn metin_sonu(baytlar: &[u8]) -> Option<usize> {
    let mut kacis = false;
    baytlar.iter().position(|&bayt| {
        let son = bayt == b'"' && !kacis;
        kacis = bayt == b'\\' && !kacis;
        son
    })
}

/// Bir nesnenin başlayabileceği yer: satırın başındaki `[`, `,` ve önceki nesneden ya da diziden
/// kalan `}` ve `]` atlanır. Satırın kalanı `{` ile başlamıyorsa None.
pub fn nesne_basi(satir: &str) -> Option<usize> {
    let kalan = satir.trim_start_matches(['[', ']', '}', ',', ' ', '\t']);
    kalan.starts_with('{').then(|| satir.len() - kalan.len())
}

#[cfg(test)]
mod testler {
    use super::*;

    fn besle(satirlar: &[&str]) -> (Durum, String) {
        let mut blok = JsonBlok::default();
        let mut durum = Durum::Suruyor;
        for satir in satirlar {
            assert_eq!(durum, Durum::Suruyor, "{satirlar:?}");
            durum = blok.besle(satir);
        }
        (durum, blok.metin().to_owned())
    }

    #[test]
    fn nesnenin_sonu_bulunur() {
        for (satirlar, durum, metin) in [
            (&["{}"][..], Durum::Bitti(2), "{}"),
            (&["{", "}, {"], Durum::Bitti(1), "{\n}"),
            (
                &[
                    r#"{"a": "}\"{", "#,
                    r#"  "b": [1, {"c": null}], "#,
                    r#""d": {}} x"#,
                ],
                Durum::Bitti(8),
                "{\"a\": \"}\\\"{\", \n  \"b\": [1, {\"c\": null}], \n\"d\": {}}",
            ),
        ] {
            assert_eq!(besle(satirlar), (durum, metin.to_owned()), "{satirlar:?}");
        }
        assert_eq!(besle(&["{", "", "  \"a\": [", "{"]).0, Durum::Suruyor);
    }

    #[test]
    fn nesne_olmayan_birakilir() {
        for satirlar in [
            // Metin satır sonunu aşamaz
            &[r#"{"a": "yarım"#][..],
            // Yarım kalan nesnenin ardından yenisi
            &["{", r#""a": 1,"#, "{"],
            &["{", "{"],
            &["{", r#""a": {"b": 1}"#, "{"],
            // Başka bir logun satırı
            &[
                "{",
                r#"203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] "GET / HTTP/1.1" 200 5"#,
            ],
            &["{", "Dec 29 10:00:01 web1 a: b"],
            &["{", "]"],
            &["{ş}"],
            &["[1]"],
        ] {
            assert_eq!(besle(satirlar).0, Durum::Gecersiz, "{satirlar:?}");
        }
        let derin = format!("{{\"a\":{}", "[".repeat(200));
        assert_eq!(besle(&[&derin]).0, Durum::Gecersiz);
    }

    #[test]
    fn blok_sinirsiz_buyumez() {
        let mut blok = JsonBlok::default();
        assert_eq!(blok.besle("{\"a\": ["), Durum::Suruyor);
        let satir = format!("\"{}\",", "x".repeat(1000));
        let mut adet = 0;
        while blok.besle(&satir) == Durum::Suruyor {
            adet += 1;
        }
        assert!(blok.metin().len() < SINIR);
        assert_eq!(adet, SINIR / (satir.len() + 1));
    }

    #[test]
    fn nesnenin_basi() {
        for (satir, bas) in [
            ("{", Some(0)),
            ("  {\"a\"", Some(2)),
            ("[{", Some(1)),
            ("}, {", Some(3)),
            ("]", None),
            ("\"a\": {", None),
            ("", None),
        ] {
            assert_eq!(nesne_basi(satir), bas, "{satir}");
        }
    }
}
