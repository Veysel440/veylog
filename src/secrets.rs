//! Finds the parts of a message that look like a secret and replaces them with `<SECRET>`:
//!
//! ```text
//! mysql://app:hunter2@db-primary/shop   →  mysql://<SECRET>@db-primary/shop
//! {"user":"x","password":"hunter 2"}    →  {"user":"x","password":"<SECRET>"}
//! Authorization: Bearer eyJhbGciOi...   →  Authorization: Bearer <SECRET>
//! ```
//!
//! This is a list of known shapes, so it is a safety net and not a guarantee: a password in free
//! text (`login failed with hunter2`) has no shape. Whoever needs a guarantee writes the report
//! with the closed vocabulary of `safe.rs`, which does not try to recognize secrets at all.
//!
//! It is one pass over the bytes, without a regular expression. Every search from a position is
//! either bounded (the name before a separator) or ends where the pass goes on, so the time grows
//! linearly with the message, whatever is in it.

use std::ops::Range;

/// What a secret becomes, in the pattern and in the sample.
pub const PLACEHOLDER: &str = "<SECRET>";

/// What the text is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The masked message, from which patterns are made. A value of digits only is left to the
    /// rule for numbers, which hides it too: `token=381` stays `token=<NUM>`.
    Pattern,
    /// The sample shown next to a pattern. Nothing else masks it, so digits are secrets as well:
    /// `pin=4711`, a card number.
    Sample,
}

/// The ends of the names whose value is a secret, without `_` and `-` and in lower case: `password`
/// is the end of `DB_PASSWORD`, `token` that of `X-XSRF-TOKEN`. Letters outside ASCII are compared as
/// they are, so `şifre` is here in each of its cases.
const NAMES: [&str; 27] = [
    "password",
    "passwd",
    "pwd",
    "passphrase",
    "passwordconfirmation",
    "secret",
    "token",
    "apikey",
    "appkey",
    "accesskey",
    "accesskeyid",
    "secretkey",
    "privatekey",
    "encryptionkey",
    "authkey",
    "signature",
    "authorization",
    "cookie",
    "session",
    "sessionid",
    "credentials",
    "cvv",
    "sifre",
    "şifre",
    "Şifre",
    "Şİfre",
    "parola",
];

/// Beginnings by which keys of well-known services are recognized. The run they start must be at
/// least `KEY_LENGTH` long.
const PREFIXES: [&str; 18] = [
    "eyJ",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "rk_test_",
    "pk_live_",
    "whsec_",
    "ghp_",
    "gho_",
    "ghs_",
    "ghu_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "ASIA",
    "AIza",
];

/// The shortest key of a known service.
const KEY_LENGTH: usize = 16;
/// The shortest run of letters and digits that is a secret because of how it is mixed.
const MIXED_LENGTH: usize = 20;
/// How often a letter and a digit must stand next to each other in it. A random run of 40 letters
/// and digits has about eleven such places; a name such as `Sha256PasswordHasherV2` has three or
/// fewer.
const MIXED_CHANGES: usize = 4;
/// The shortest hexadecimal secret: 128 bits, the length of an MD5.
const HEX_LENGTH: usize = 32;
/// The shortest run of digits hidden in a sample: a card number has 14 to 19. Shorter than each of
/// the other runs that are secrets (`possible`).
const CARD_LENGTH: usize = 14;
/// How far back the name before a separator is looked for; longer than each of `NAMES`.
const NAME_LIMIT: usize = 32;

/// The text with its secrets replaced; None if it has none.
pub fn mask(text: &str, target: Target) -> Option<String> {
    let bytes = text.as_bytes();
    let mut replaced = String::new();
    // `last`: up to where the text was copied; `i`: where the pass is; `sentence`: up to where a
    // value was read that is only the rest of a sentence (`value`)
    let (mut last, mut i, mut sentence) = (0, 0, 0);
    while i < bytes.len() {
        let found = match KINDS[usize::from(bytes[i])] {
            Kind::Other => None,
            Kind::Separator if bytes[i..].starts_with(b"://") => user_info(bytes, i + 3),
            Kind::Separator => value(text, i, &mut sentence, target),
            Kind::Run => {
                let end = run_end(bytes, i, is_run_byte);
                // Nearly every run is a word: neither long enough nor `Bearer` or `Basic`
                let word = end - i < CARD_LENGTH && !matches!(bytes[i], b'B' | b'b');
                let found = if word {
                    None
                } else {
                    run(text, i..end, target)
                };
                if found.is_none() {
                    i = end;
                    continue;
                }
                found
            }
        };
        match found {
            // A value can begin before a run that was already replaced only if they are the same
            Some(secret) if secret.start >= last && !secret.is_empty() => {
                replaced.push_str(&text[last..secret.start]);
                replaced.push_str(PLACEHOLDER);
                last = secret.end;
                i = secret.end;
            }
            _ => i += 1,
        }
    }
    (last > 0).then(|| replaced + &text[last..])
}

/// Could the text have a secret at all? Nearly every message has none, and this is much cheaper
/// than `mask`: every secret follows a `=` or a `:`, is or begins with a run of at least
/// `CARD_LENGTH` letters and digits, or follows the word `Bearer` or `Basic`.
pub fn possible(text: &str) -> bool {
    let bytes = text.as_bytes();
    let Some((_, before_last)) = bytes.split_last() else {
        return false;
    };
    // Without an early exit and over two slices of the same length, so that the compiler turns the
    // loop into vector instructions. A separator at the very end has no value after it.
    // `scheme`: the first two letters of `Bearer` or `Basic`
    let (mut separator, mut scheme) = (0, 0);
    for (&byte, &next) in before_last.iter().zip(&bytes[1..]) {
        separator |= u8::from(byte == b'=') | u8::from(byte == b':');
        scheme |= u8::from(byte | 0x20 == b'b')
            & (u8::from(next | 0x20 == b'e') | u8::from(next | 0x20 == b'a'));
    }
    separator != 0 || has_long_run(bytes) || scheme != 0 && has_scheme(bytes)
}

/// Is there a run of at least `CARD_LENGTH` of the characters keys are written with? A window of that
/// length is looked at from its end: whatever does not belong to a run ends every window it is in, so
/// the next one starts right after it. Words are skipped without looking at all of their letters.
fn has_long_run(bytes: &[u8]) -> bool {
    let mut start = 0;
    while let Some(window) = bytes.get(start..start + CARD_LENGTH) {
        match window.iter().rposition(|&byte| !is_run_byte(byte)) {
            Some(last) => start += last + 1,
            None => return true,
        }
    }
    false
}

/// Does `Bearer` or `Basic` stand anywhere, with a space after it?
fn has_scheme(bytes: &[u8]) -> bool {
    let starts = |i: usize, name: &[u8]| {
        (bytes.get(i..i + name.len())).is_some_and(|word| word.eq_ignore_ascii_case(name))
    };
    (0..bytes.len())
        .any(|i| bytes[i] | 0x20 == b'b' && (starts(i, b"bearer ") || starts(i, b"basic ")))
}

/// What the pass does at a byte. A table, because it is asked for every byte of every message.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// One of the characters keys are written with.
    Run,
    /// `=` or `:`
    Separator,
    Other,
}

static KINDS: [Kind; 256] = {
    let mut kinds = [Kind::Other; 256];
    let mut byte = 0;
    while byte < 256 {
        kinds[byte] = match byte as u8 {
            b'=' | b':' => Kind::Separator,
            b'_' | b'-' => Kind::Run,
            letter if letter.is_ascii_alphanumeric() => Kind::Run,
            _ => Kind::Other,
        };
        byte += 1;
    }
    kinds
};

/// Is it one of the characters keys are written with?
fn is_run_byte(byte: u8) -> bool {
    KINDS[usize::from(byte)] == Kind::Run
}

/// The first position from `start` on whose byte does not meet the condition.
fn run_end(bytes: &[u8], start: usize, belongs: impl Fn(u8) -> bool) -> usize {
    let rest = &bytes[start..];
    start
        + rest
            .iter()
            .position(|&byte| !belongs(byte))
            .unwrap_or(rest.len())
}

/// `app:hunter2` of `mysql://app:hunter2@db`. A name alone (`ssh://git@host`) is not a secret.
fn user_info(bytes: &[u8], start: usize) -> Option<Range<usize>> {
    let end = run_end(bytes, start, |byte| {
        !byte.is_ascii_whitespace() && !matches!(byte, b'/' | b'"' | b'\'' | b'`' | b'<')
    });
    let authority = &bytes[start..end];
    let at = authority.iter().rposition(|&byte| byte == b'@')?;
    authority[..at].contains(&b':').then(|| start..start + at)
}

/// A run of letters, digits, `_` and `-` that is a key by itself, or the credentials after
/// `Bearer` and `Basic`.
fn run(text: &str, run: Range<usize>, target: Target) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let word = &text[run.clone()];
    if word.eq_ignore_ascii_case("bearer") || word.eq_ignore_ascii_case("basic") {
        let start = run_end(bytes, run.end, |byte| byte == b' ');
        // Without a space `basic/basic/basic` would be read again from each of its words
        if start == run.end {
            return None;
        }
        // `+`, `/` and `=` are in Base64, `.` in a JWT, `|` in a Sanctum token, `~` in RFC 6750
        let end = run_end(bytes, start, |byte| {
            is_run_byte(byte) || matches!(byte, b'+' | b'/' | b'=' | b'.' | b'|' | b'~')
        });
        let credentials = text[start..end].trim_end_matches('.');
        let secret = credentials.len() >= 8 && opaque(credentials);
        return secret.then(|| start..start + credentials.len());
    }
    if word.len() < KEY_LENGTH - 1 {
        // `digits only` in a sample is at least CARD_LENGTH, which is shorter by one
        let card = target == Target::Sample && word.len() >= CARD_LENGTH;
        return (card && word.bytes().all(|byte| byte.is_ascii_digit())).then_some(run);
    }
    if PREFIXES.iter().any(|prefix| word.starts_with(prefix)) && word.len() >= KEY_LENGTH {
        // The three parts of a JWT are joined with dots
        let end = run_end(bytes, run.end, |byte| is_run_byte(byte) || byte == b'.');
        let end = run.start + text[run.start..end].trim_end_matches('.').len();
        return Some(run.start..end);
    }
    let digits = word.bytes().filter(u8::is_ascii_digit).count();
    if digits == word.len() {
        return (target == Target::Sample).then_some(run);
    }
    let hex = word.len() >= HEX_LENGTH && word.bytes().all(|byte| byte.is_ascii_hexdigit());
    (digits > 0 && (hex || mixed(word) || iban(word))).then_some(run)
}

/// Letters of both cases and digits, going back and forth between letters and digits.
fn mixed(word: &str) -> bool {
    let bytes = word.as_bytes();
    let change = |pair: &&[u8]| {
        pair[0].is_ascii_alphabetic() && pair[1].is_ascii_digit()
            || pair[0].is_ascii_digit() && pair[1].is_ascii_alphabetic()
    };
    bytes.len() >= MIXED_LENGTH
        && bytes.iter().any(u8::is_ascii_uppercase)
        && bytes.iter().any(u8::is_ascii_lowercase)
        && bytes.windows(2).filter(change).count() >= MIXED_CHANGES
}

/// An IBAN written without spaces: two letters, two digits and 11 to 30 letters and digits, most
/// of them digits.
fn iban(word: &str) -> bool {
    let bytes = word.as_bytes();
    (15..=34).contains(&bytes.len())
        && bytes[..2].iter().all(u8::is_ascii_uppercase)
        && bytes[2..4].iter().all(u8::is_ascii_digit)
        && bytes[4..]
            .iter()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        && 2 * bytes.iter().filter(|byte| byte.is_ascii_digit()).count() > bytes.len()
}

/// Not a word of a language: a digit, a sign of Base64 or a capital letter inside.
fn opaque(value: &str) -> bool {
    let bytes = value.as_bytes();
    let sign = |byte: &u8| {
        byte.is_ascii_digit()
            || matches!(
                byte,
                b'+' | b'/' | b'=' | b'!' | b'@' | b'#' | b'$' | b'%' | b'*'
            )
    };
    let capital_inside = |pair: &[u8]| pair[0].is_ascii_lowercase() && pair[1].is_ascii_uppercase();
    bytes.iter().any(sign) || bytes.windows(2).any(capital_inside)
}

/// The value after the separator (`=`, `=>`, `:`) at `separator`, if the name before it is one of
/// `NAMES`. Quoted names and values are read as JSON, PHP and SQL write them, also when the quotes
/// are escaped: `"password":"..."`, `'password' => '...'`, `\"token\":\"...\"`, `[token] => ...`.
///
/// `sentence` is the end of the last value after a colon that is not opaque, so only the rest of a
/// sentence. A value that begins inside it ends at the same place and is not opaque either: `opaque`
/// asks whether something is in the text, and it is not in a part if it is not in the whole. So it
/// is not read again, and every value is read once however many names are in it (`cvv:cvv:cvv:`).
fn value(
    text: &str,
    separator: usize,
    sentence: &mut usize,
    target: Target,
) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    // `Token::find`, `$token == $other`, `$token->id`
    let twin = |i: usize| matches!(bytes.get(i), Some(b':' | b'='));
    if twin(separator + 1) || separator > 0 && twin(separator - 1) {
        return None;
    }
    if !has_secret_name(text, separator) {
        return None;
    }
    let mut start = separator + 1;
    if bytes[separator] == b'=' && bytes.get(start) == Some(&b'>') {
        start += 1;
    }
    start = run_end(bytes, start, |byte| byte == b' ');
    let escaped = bytes.get(start) == Some(&b'\\');
    let quote = start + usize::from(escaped);
    if let Some(&mark @ (b'"' | b'\'')) = bytes.get(quote) {
        let start = quote + 1;
        let end = closing_quote(bytes, start, mark, escaped);
        return is_value(&text[start..end], target).then_some(start..end);
    }
    let colon = bytes[separator] == b':';
    if colon && start < *sentence {
        return None;
    }
    let end = run_end(bytes, start, |byte| {
        !byte.is_ascii_whitespace()
            && !matches!(
                byte,
                b'&' | b',' | b';' | b'"' | b'\'' | b'`' | b')' | b']' | b'}'
            )
    });
    let found = &text[start..end];
    // After a colon there is often just the rest of a sentence: `Invalid token: expected string`
    if colon && !(found.len() >= 4 && opaque(found)) {
        *sentence = end;
        return None;
    }
    is_value(found, target).then_some(start..end)
}

/// Is the name that ends right before `separator` the name of a secret? The name is compared from its
/// end, without being copied: SQL has a `=` for every column.
fn has_secret_name(text: &str, separator: usize) -> bool {
    let bytes = text.as_bytes();
    let skip = |end: usize, belongs: fn(u8) -> bool| {
        let part = bytes[..end].iter().rev().take(2);
        end - part.take_while(|&&byte| belongs(byte)).count()
    };
    let end = skip(separator, |byte| byte == b' ');
    let end = skip(end, |byte| {
        matches!(byte, b'"' | b'\'' | b'`' | b']' | b'\\')
    });
    let letters = bytes[..end]
        .iter()
        .rev()
        .filter(|byte| !matches!(byte, b'_' | b'-'));
    NAMES.iter().any(|name| {
        let mut letters = letters.clone().take(NAME_LIMIT).map(u8::to_ascii_lowercase);
        name.bytes()
            .rev()
            .all(|letter| letters.next() == Some(letter.to_ascii_lowercase()))
    })
}

/// Where a quoted value ends. One whose quote is never closed (the message was cut) goes on to
/// the end of the text.
fn closing_quote(bytes: &[u8], start: usize, mark: u8, escaped: bool) -> usize {
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            // In an escaped string the closing quote is `\"`; `\\\"` is a quote inside
            b'\\' if escaped && bytes.get(i + 1) == Some(&mark) => return i,
            b'\\' if escaped && bytes[i..].starts_with(b"\\\\\\") => i += 4,
            b'\\' => i += 2,
            byte if byte == mark && !escaped => return i,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// Is there something to hide? Not an empty value, a constant, a question mark of a prepared
/// statement or a value that is one placeholder already.
fn is_value(value: &str, target: Target) -> bool {
    let constant = ["null", "true", "false", "nil", "none"];
    if constant.iter().any(|word| value.eq_ignore_ascii_case(word))
        || !value.contains(|letter: char| letter.is_alphanumeric())
    {
        return false;
    }
    let placeholder = value
        .strip_prefix('<')
        .and_then(|value| value.strip_suffix('>'))
        .is_some_and(|name| {
            name.bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte == b'_')
        });
    let number = value.bytes().all(|byte| byte.is_ascii_digit());
    !placeholder && !(number && target == Target::Pattern)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(text: &str) -> String {
        mask(text, Target::Pattern).unwrap_or_else(|| text.to_owned())
    }

    fn sample(text: &str) -> String {
        mask(text, Target::Sample).unwrap_or_else(|| text.to_owned())
    }

    /// The marker is not a word of any rule: what is checked is that it is gone.
    #[test]
    fn known_shapes_are_hidden() {
        const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl";
        const MIXED: &str = "a8Kq2LmZ09xPw3Rt7Yb1Nc5Vd6Hs4Jf0Gk2Ql8Me";
        const HEX: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
        let cases = [
            (
                "mysql://app:hunter2@10.0.0.7/shop",
                "mysql://<SECRET>@10.0.0.7/shop",
            ),
            ("redis://:hunter2@cache:6379", "redis://<SECRET>@cache:6379"),
            (
                "pgsql://app:p@ss@db-primary/x",
                "pgsql://<SECRET>@db-primary/x",
            ),
            ("DB_PASSWORD=hunter!", "DB_PASSWORD=<SECRET>"),
            (
                "password = hunter, user = x",
                "password = <SECRET>, user = x",
            ),
            (
                r#"{"password":"hunter two","id":7}"#,
                r#"{"password":"<SECRET>","id":7}"#,
            ),
            (
                r#"{"password":"a\"b","id":7}"#,
                r#"{"password":"<SECRET>","id":7}"#,
            ),
            (
                r#"{\"api_key\":\"hunter\",\"id\":7}"#,
                r#"{\"api_key\":\"<SECRET>\",\"id\":7}"#,
            ),
            (
                "['client_secret' => 'hunter']",
                "['client_secret' => '<SECRET>']",
            ),
            ("[token] => hunter", "[token] => <SECRET>"),
            ("Şifre: hunter2 yanlış", "Şifre: <SECRET> yanlış"),
            (
                "GET /reset?token=hunter&page=2",
                "GET /reset?token=<SECRET>&page=2",
            ),
            ("\"password\":\"cut off", "\"password\":\"<SECRET>"),
            ("APP_KEY=base64:aGVsbG8gd29ybGQ=", "APP_KEY=<SECRET>"),
            (
                "Authorization: Basic YXBwOmh1bnRlcg==",
                "Authorization: Basic <SECRET>",
            ),
            ("sent TR330006100519786457841326 to", "sent <SECRET> to"),
            ("key AKIAIOSFODNN7EXAMPLE denied", "key <SECRET> denied"),
            ("sk_live_abcdefghijkl rejected", "<SECRET> rejected"),
        ];
        for (text, expected) in cases {
            assert_eq!(pattern(text), expected);
            assert_eq!(sample(text), expected);
            assert!(possible(text), "{text}");
        }
        for (text, expected) in [
            (format!("Bearer {JWT}."), "Bearer <SECRET>."),
            (format!("jwt {JWT} expired"), "jwt <SECRET> expired"),
            (format!("bad token 12|{MIXED}"), "bad token 12|<SECRET>"),
            (format!("/reset-password/{HEX}"), "/reset-password/<SECRET>"),
        ] {
            assert_eq!(pattern(&text), expected);
            assert!(possible(&text), "{text}");
        }
    }

    #[test]
    fn ordinary_messages_stay() {
        for text in [
            "Invalid token: expected string, got null",
            "Access denied for user 'root'@'localhost' (using password: YES)",
            "Basic authentication failed",
            "Bearer token missing",
            "select * from users where remember_token = ? limit 1",
            "password=null",
            "\"token\":\"\"",
            "App\\Models\\PersonalAccessToken::find() failed",
            "Class App\\Services\\Sha256PasswordHasherV2 not found",
            "2026_10_24_100000_create_personal_access_tokens_table",
            "Order-2026-10-24-Invoice-Report-55",
            "tcp://10.0.3.12:6379 refused",
            "ssh://git@example.test/repo.git",
            "token=<UUID>",
            "",
        ] {
            assert_eq!(mask(text, Target::Pattern), None, "{text}");
        }
    }

    #[test]
    fn digits_are_secrets_only_in_a_sample() {
        assert_eq!(pattern("pin token=4711"), "pin token=4711");
        assert_eq!(sample("pin token=4711"), "pin token=<SECRET>");
        assert_eq!(pattern("card 4111111111111111"), "card 4111111111111111");
        assert_eq!(sample("card 4111111111111111"), "card <SECRET>");
        assert_eq!(sample("card 41111111111111"), "card <SECRET>");
        assert_eq!(sample("order 1700000000"), "order 1700000000");
    }

    /// All texts of up to six characters over the characters the scanner decides on: it never
    /// panics (character boundaries), a second pass changes nothing, and `possible` never says no
    /// to a text `mask` would change.
    #[test]
    fn short_texts_exhaustively() {
        const LETTERS: [&str; 11] = ["=", ":", "\"", "\\", " ", "/", "@", "ş", "7", "token", ">"];
        let mut texts = vec![String::new()];
        for length in 1..=5 {
            let longer: Vec<String> = texts
                .iter()
                .flat_map(|text| LETTERS.iter().map(move |letter| format!("{text}{letter}")))
                .collect();
            for text in &longer {
                for target in [Target::Pattern, Target::Sample] {
                    if let Some(once) = mask(text, target) {
                        assert!(possible(text), "{text}");
                        assert_eq!(mask(&once, target), None, "{text} → {once}");
                    }
                }
            }
            if length < 5 {
                texts = longer;
            }
        }
    }

    #[test]
    fn a_text_with_a_secret_is_always_possible() {
        // Every kind of secret at every offset, so that no position of a run is missed
        let secrets = [
            "30569309025904",
            "4111111111111111",
            "TR330006100519786457841326",
            "eyJhbGciOiJIUzI1",
            "Bearer abc12345",
            "BASIC dXNlcjpw",
            "password=hunter2",
            "\"token\":\"ab\"",
            "mysql://app:pw@db",
            "0123456789abcdef0123456789abcdef",
        ];
        for secret in secrets {
            for before in 0..40 {
                for after in ["", " ", " son"] {
                    let text = format!(
                        "{} {secret}{after}",
                        "x ".repeat(before / 2) + &"y"[before % 2..]
                    );
                    assert!(mask(&text, Target::Sample).is_some(), "{text}");
                    assert!(possible(&text), "{text}");
                }
            }
        }
    }

    #[test]
    fn an_ordinary_sentence_is_not_possible() {
        // Otherwise every message would go through `mask`
        for text in [
            "Zamanlanmis gorev basladi ve on iki saniyede tamamlandi",
            "The payment provider answered 503 after 3674 ms for order 519797",
            "Siparis olusturuldu urun stokta bulunamadi 42 sure 160 ms",
            "The database was rebuilt because the backup is basically broken",
        ] {
            assert_eq!(mask(text, Target::Sample), None);
            assert!(!possible(text), "{text}");
        }
    }

    /// If the rest of the text were read again from every word, a text of this length would take many
    /// minutes.
    #[test]
    fn long_texts_without_a_space_are_read_once() {
        for piece in [
            "cvv:",
            "basic/",
            "cvv:'",
            "cvv:\\\"",
            "x://cvv:",
            "a_-:",
            "Bearer a/",
        ] {
            let text = piece.repeat((1 << 18) / piece.len());
            for target in [Target::Pattern, Target::Sample] {
                assert!(mask(&text, target).is_none_or(|masked| masked.len() < 2 * text.len()));
            }
        }
    }

    /// What `value` remembers changes no result: from left to right it finds the same values as when
    /// each separator is looked at alone.
    #[test]
    fn a_value_is_the_same_with_and_without_the_memory() {
        const PIECES: [&str; 16] = [
            "cvv", "token", ":", ":", ":", "=", "=>", " ", "\"", "'", "\\", ",", "a", "bC", "7",
            "<X>",
        ];
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let (mut values, mut remembered) = (0, 0);
        for _ in 0..60_000 {
            let mut text = String::new();
            for _ in 0..12 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                text.push_str(PIECES[(state >> 60) as usize]);
            }
            for target in [Target::Pattern, Target::Sample] {
                let mut sentence = 0;
                for (separator, _) in text.match_indices([':', '=']) {
                    let alone = value(&text, separator, &mut 0, target);
                    assert_eq!(
                        value(&text, separator, &mut sentence, target),
                        alone,
                        "{text:?} at {separator}"
                    );
                    values += usize::from(alone.is_some());
                    remembered += usize::from(separator + 1 < sentence);
                }
            }
        }
        assert!(
            values > 10_000 && remembered > 10_000,
            "{values}, {remembered}"
        );
    }
}
