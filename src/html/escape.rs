//! Text for HTML. Everything the report writes between tags goes through [`Text`], the only
//! place where characters are escaped: text that is already escaped has another type, so it
//! cannot be escaped twice.
//!
//! The log is untrusted: a message can contain `<script>`. Its text is written only as the
//! content of an element, never into an attribute, a script, a style, a URL or a comment.
//! Quotes are escaped too: the program's own labels are also written into attributes.

use std::borrow::Cow;
use std::fmt;

use crate::lang;
use crate::rapor::gorunur;

/// Text that becomes HTML when it is written.
pub struct Text<'a>(Cow<'a, str>);

/// The program's own text: labels, numbers, option names.
pub fn text<'a>(text: impl Into<Cow<'a, str>>) -> Text<'a> {
    Text(text.into())
}

/// Text from the log or from the command line: control characters, invisible characters and the
/// characters that change the direction of text become visible first, as in the other formats.
pub fn untrusted(text: &str) -> Text<'_> {
    Text(gorunur(text))
}

/// A pattern: as `untrusted`, with its placeholders in the selected language.
pub fn pattern(text: &str) -> Text<'static> {
    Text(Cow::Owned(lang::placeholders(&gorunur(text)).into_owned()))
}

impl fmt::Display for Text<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut rest = &*self.0;
        while let Some(at) = rest.find(['&', '<', '>', '"', '\'']) {
            f.write_str(&rest[..at])?;
            f.write_str(match rest.as_bytes()[at] {
                b'&' => "&amp;",
                b'<' => "&lt;",
                b'>' => "&gt;",
                b'"' => "&quot;",
                _ => "&#39;",
            })?;
            // All five are one byte long
            rest = &rest[at + 1..];
        }
        f.write_str(rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    #[test]
    fn special_characters_are_escaped_once() {
        assert_eq!(
            text(r#"<a href="x" id='y'>&amp;</a>"#).to_string(),
            "&lt;a href=&quot;x&quot; id=&#39;y&#39;&gt;&amp;amp;&lt;/a&gt;"
        );
        assert_eq!(text("&&<").to_string(), "&amp;&amp;&lt;");
        assert_eq!(text("").to_string(), "");
        assert_eq!(text("Şüpheli 👩‍💻 giriş").to_string(), "Şüpheli 👩‍💻 giriş");
    }

    #[test]
    fn log_text_shows_its_control_characters() {
        assert_eq!(
            untrusted("a\u{1b}[2J\r\n<b>\u{202e}\u{0}").to_string(),
            "a␛[2J␍␊&lt;b&gt;\\u{202e}␀"
        );
    }

    #[test]
    fn placeholders_stay_readable() {
        assert_eq!(
            pattern("User <NUM> <*>").to_string(),
            "User &lt;SAYI&gt; &lt;*&gt;"
        );
        let _language = lang::scoped(Lang::En);
        assert_eq!(pattern("User <NUM>").to_string(), "User &lt;NUM&gt;");
    }
}
