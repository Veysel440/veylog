//! Replaces the variable parts of messages (numbers, IP addresses, email addresses...) with
//! placeholders.
//!
//! The goal is to turn messages of the same kind into the same text:
//!
//! ```text
//! User 381 logged in   →  User <NUM> logged in
//! User 1024 logged in  →  User <NUM> logged in
//! ```
//!
//! This is the first stage of the Drain algorithm: when the variables are cleaned up first, the
//! patterns are found much more accurately.

use std::borrow::Cow;
use std::net::Ipv6Addr;
use std::ops::Range;
use std::sync::{Arc, LazyLock};

use regex::{Captures, Regex, RegexBuilder};

use crate::semantic;

// With its path, so that the test programs that include this file by its path find it too
#[path = "safe.rs"]
pub mod safe;
#[path = "secrets.rs"]
pub mod secrets;

/// A masking rule: every part that matches the pattern is replaced with the placeholder.
struct Rule {
    /// Without this sign in the message the pattern cannot match, and the rule is skipped
    /// (`signs`).
    sign: u16,
    /// Compiled on first use, so a log without email addresses never pays for that pattern.
    pattern: LazyLock<Regex>,
    /// Can refer to the pattern's groups as `${1}`: the text the group captured stays in place.
    placeholder: &'static str,
    /// If the character right after the match meets this condition, the match is not masked. The
    /// regex crate has no lookahead; if the next character were part of the pattern, it would be
    /// consumed and could not be the separator at the start of a second path right after the
    /// first.
    not_followed_by: Option<fn(char) -> bool>,
}

/// The rules are applied in order, from top to bottom, and the order matters: all the structures
/// (URL, email, IP...) must be caught first, and single numbers must come last. Otherwise
/// "10.0.3.12" would be masked as numbers split apart, not as an IP address.
///
/// The last rule, single numbers, is written by hand (`Numbers`): almost every message has a
/// number, and the search is simple. IPv6 addresses are found by hand too (`mask_ipv6`), right
/// before `IPV4`, because one can end with an IPv4 address (`::ffff:192.0.2.1`).
///
/// Word boundaries (`(?-u:\b)`) and digits (`[0-9]`) are ASCII: a Unicode word boundary makes the
/// regex crate switch from its fast engine to a much slower one at every non-ASCII byte; masking
/// messages with non-ASCII text (Turkish messages, for example) would be four times slower. The
/// difference is only in digits stuck to a non-ASCII letter: the digit in `Café5` and `4ème` is
/// masked (the one in `oauth2` is not).
///
/// A URL ends at whitespace, at a closing parenthesis (`(see https://...)`), at a quote, at a
/// backtick and at an angle bracket: according to RFC 3986, `"`, `<`, `>` and `` ` `` cannot be
/// written unescaped in a URL, and `'` surrounds URLs in messages (`'https://...'`). Guzzle puts
/// the URL in backticks too: `` `POST https://...` resulted in ``.
///
/// File paths are found with three rules. Laravel adds the template's path to the end of view
/// errors: `... (View: C:\Users\İrem\Herd\shop\resources\views\storefront.blade.php)`. If the
/// path were not masked, the same error would be a separate pattern for every template and every
/// computer. The path of this suffix ends with `.php)`; even if it contains spaces
/// (`C:\Users\Ali Veli\...`), it is masked whole. Other paths: on Windows they start with a drive
/// letter (`C:\Users\...`, `C:/Users/...`). On Linux and macOS they start with `/` and end with a
/// file extension (`/var/www/shop/app/X.php`); the extension requirement leaves out URL paths
/// such as `/api/products/15`. The path must not go on after the extension: `/api/v1.2/products`
/// is not a path. A path starts after whitespace, a parenthesis, a quote, `=` or `,`; that
/// character (`${1}`) stays in place.
///
/// The domain of an email address ends with a part that starts with a letter (`.test`,
/// `.com.tr`): `laravel/framework@11.9.2` is a package version.
static RULES: [Rule; 7] = [
    Rule {
        sign: URL,
        pattern: LazyLock::new(|| compile(r#"https?://[^\s)"'<>`]+"#)),
        placeholder: "<URL>",
        not_followed_by: None,
    },
    // `.*?`: lazy; it stops at the first `.php)`, so the suffixes of nested templates are
    // masked separately
    Rule {
        sign: VIEW,
        pattern: LazyLock::new(|| compile(r"\(View: .*?\.php\)")),
        placeholder: "(View: <PATH>)",
        not_followed_by: None,
    },
    Rule {
        sign: DRIVE,
        pattern: LazyLock::new(|| compile(r#"(^|[\s(\['"=,])[A-Za-z]:[\\/][^\s()'"<>|?*,;:]*"#)),
        placeholder: "${1}<PATH>",
        not_followed_by: None,
    },
    Rule {
        sign: PATH,
        pattern: LazyLock::new(|| {
            compile(r#"(^|[\s(\['"=,])/(?:[^\s/()'"<>|?*,;:]+/)+[^\s/()'"<>|?*,;:]*\.[A-Za-z0-9]+"#)
        }),
        placeholder: "${1}<PATH>",
        not_followed_by: Some(path_continues),
    },
    Rule {
        sign: EMAIL,
        pattern: LazyLock::new(|| compile(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)*\.\p{L}[\w-]*")),
        placeholder: "<EMAIL>",
        not_followed_by: None,
    },
    Rule {
        sign: UUID,
        pattern: LazyLock::new(|| {
            compile(r"(?-u:\b)[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}(?-u:\b)")
        }),
        placeholder: "<UUID>",
        not_followed_by: None,
    },
    Rule {
        sign: TIME,
        pattern: LazyLock::new(|| {
            compile(r"(?-u:\b)[0-9]{4}-[0-9]{2}-[0-9]{2}[ T][0-9]{2}:[0-9]{2}:[0-9]{2}(?-u:\b)")
        }),
        placeholder: "<TIME>",
        not_followed_by: None,
    },
];

/// How many of `RULES` are for URLs and paths: secrets are looked for right after them (`apply`).
const PATH_RULES: usize = 4;

/// Applied after `RULES` and the IPv6 addresses.
static IPV4: Rule = Rule {
    sign: IP,
    pattern: LazyLock::new(|| compile(r"(?-u:\b)(?:[0-9]{1,3}\.){3}[0-9]{1,3}(?-u:\b)")),
    placeholder: IP_PLACEHOLDER,
    not_followed_by: None,
};

/// Addresses written as a list (`X-Forwarded-For: 10.0.0.1, 2001:db8::1`) become one `<IP>`: how
/// many proxies a request went through is part of the variable, not of the event. Applied last, to
/// what is left of the addresses of both versions.
static IP_LIST: Rule = Rule {
    sign: IP | IPV6,
    pattern: LazyLock::new(|| compile(r"<IP>(?:, ?<IP>)+")),
    placeholder: IP_PLACEHOLDER,
    not_followed_by: None,
};

/// The placeholder of an IP address of either version.
const IP_PLACEHOLDER: &str = "<IP>";

/// The placeholder of a single number.
const NUMBER_PLACEHOLDER: &str = "<NUM>";

fn compile(pattern: &str) -> Regex {
    // The patterns are constant; if one does not compile, that is a programming error and the
    // tests catch it right away.
    Regex::new(pattern).expect("invalid regular expression")
}

/// The signs of the rules (`signs`).
const URL: u16 = 1;
const VIEW: u16 = 1 << 1;
const DRIVE: u16 = 1 << 2;
const PATH: u16 = 1 << 3;
const EMAIL: u16 = 1 << 4;
const UUID: u16 = 1 << 5;
const TIME: u16 = 1 << 6;
const IP: u16 = 1 << 7;
const NUMBER: u16 = 1 << 8;
const IPV6: u16 = 1 << 9;
const IN_LIST: u16 = 1 << 10;

/// The kinds of bytes `signs` stops at.
const SIGN_START: u8 = 1;
const DIGIT: u8 = 1 << 1;

static BYTE_KINDS: [u8; 256] = {
    let mut kinds = [0; 256];
    let starts = b":(/@-.";
    let mut i = 0;
    while i < starts.len() {
        kinds[starts[i] as usize] = SIGN_START;
        i += 1;
    }
    let mut digit = b'0';
    while digit <= b'9' {
        kinds[digit as usize] = DIGIT;
        digit += 1;
    }
    kinds
};

/// Which rules could match the message, found in one pass over its bytes. A sign is a short run
/// of characters every match of the rule contains: `://` for a URL, `@` for an email address.
/// Most messages have only numbers; running each pattern just to find nothing took about a third
/// of the time of a whole summary.
///
/// The signs are looked for in the message as it was written, although the rules change it one
/// after the other. That is enough: a placeholder contains no sign, and it stays between the
/// characters on its two sides, so a rule can remove a sign but never create one.
fn signs(message: &str) -> u16 {
    let bytes = message.as_bytes();
    let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
    let mut found = 0;
    let mut colons = 0;
    // Only the bytes a sign begins with are looked at closely: hardly any byte of a message is
    // one. Digits are frequent and all say the same: only the first is looked at
    let mut wanted = SIGN_START | DIGIT;
    let mut from = 0;
    while let Some(skipped) = bytes[from..]
        .iter()
        .position(|&byte| BYTE_KINDS[usize::from(byte)] & wanted != 0)
    {
        let i = from + skipped;
        from = i + 1;
        // The byte before, if there is one
        let before = i.checked_sub(1).map(|i| bytes[i]);
        match bytes[i] {
            b'0'..=b'9' => {
                found |= NUMBER;
                wanted = SIGN_START;
            }
            b':' => {
                // An IPv6 address has `::`, or at least six colons (`1:2:3:4:5:6:192.0.2.1`)
                colons += 1;
                if colons == 6 || bytes.get(i + 1) == Some(&b':') {
                    found |= IPV6;
                }
                if bytes[i..].starts_with(b"://") {
                    found |= URL;
                }
                if matches!(bytes.get(i + 1), Some(b'/' | b'\\'))
                    && before.is_some_and(|before| before.is_ascii_alphabetic())
                {
                    found |= DRIVE;
                }
                if digit(i + 1) && digit(i + 2) && bytes.get(i + 3) == Some(&b':') {
                    found |= TIME;
                }
            }
            b'(' if bytes[i..].starts_with(b"(View: ") => found |= VIEW,
            b'(' if after_in(bytes, i) => found |= IN_LIST,
            // A path starts at the beginning or after one of these; a byte that is not ASCII
            // can be the end of a Unicode space
            b'/' if before.is_none_or(|before| {
                matches!(
                    before,
                    b'\t'..=b'\r' | b' ' | b'(' | b'[' | b'\'' | b'"' | b'=' | b',' | 0x80..
                )
            }) =>
            {
                found |= PATH
            }
            b'@' => found |= EMAIL,
            b'-' if bytes.get(i + 5) == Some(&b'-') => found |= UUID,
            b'.' if i > 0 && digit(i - 1) && digit(i + 1) => found |= IP,
            _ => {}
        }
    }
    found
}

/// Is the parenthesis at `open` the start of a query's list: `in (`, `IN(`?
fn after_in(bytes: &[u8], open: usize) -> bool {
    let before = &bytes[..open];
    let before = before.strip_suffix(b" ").unwrap_or(before);
    before.len() > 2
        && before[before.len() - 2..].eq_ignore_ascii_case(b"in")
        && !is_word_byte(&before[before.len() - 3])
}

/// The text with the lists of its queries shortened to one value; None if there is nothing to
/// shorten. How many values a query was run with is part of the variable, not of the event:
///
/// ```text
/// where "id" in (<NUM>, <NUM>, <NUM>)  →  where "id" in (<NUM>)
/// where "id" in (?, ?)                 →  where "id" in (?)
/// ```
///
/// Only a list whose values are all the same placeholder. Anything else can be part of the query
/// itself (`in ('new', 'paid')`) and stays as it is.
#[inline(never)]
fn shorten_lists(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut shorter = String::new();
    let (mut last, mut from) = (0, 0);
    while let Some(open) = bytes[from..].iter().position(|&byte| byte == b'(') {
        let start = from + open + 1;
        from = start;
        if !after_in(bytes, start - 1) {
            continue;
        }
        let rest = &text[start..];
        let Some(value) = rest.find([',', ')']).map(|end| &rest[..end]) else {
            break;
        };
        if !is_list_value(value) {
            continue;
        }
        let first_end = start + value.len();
        let mut end = first_end;
        while let Some(next) = text[end..].strip_prefix(',') {
            let next = next.strip_prefix(' ').unwrap_or(next);
            if !next.starts_with(value) {
                break;
            }
            end = text.len() - next.len() + value.len();
        }
        if end > first_end && bytes.get(end) == Some(&b')') {
            shorter.push_str(&text[last..first_end]);
            last = end;
        }
        from = end;
    }
    (last > 0).then(|| shorter + &text[last..])
}

/// Is this value of a list only a placeholder: `?`, `$<NUM>`, `<UUID>`, `'<EMAIL>'`?
fn is_list_value(value: &str) -> bool {
    let quoted = |quote: char| value.strip_prefix(quote)?.strip_suffix(quote);
    let value = quoted('\'').or_else(|| quoted('"')).unwrap_or(value);
    let name = value.strip_prefix('$').unwrap_or(value).strip_prefix('<');
    value == "?"
        || name
            .and_then(|name| name.strip_suffix('>'))
            .is_some_and(|name| {
                let in_name =
                    |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_';
                !name.is_empty() && name.bytes().all(in_name)
            })
}

fn is_word_byte(byte: &u8) -> bool {
    byte.is_ascii_alphanumeric() || *byte == b'_'
}

/// The text with its IPv6 addresses replaced; None if it has none. The zone goes with the address
/// (`fe80::1%eth0`); brackets, a port (`[::1]:6379`) and a prefix length (`2001:db8::/32`) stay,
/// as they do with IPv4.
fn mask_ipv6(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let in_address = |byte: &u8| byte.is_ascii_hexdigit() || matches!(byte, b':' | b'.');
    let mut replaced = String::new();
    // `last`: up to where the text was copied; `from`: where to go on looking
    let (mut last, mut from) = (0, 0);
    while let Some(colon) = bytes[from..].iter().position(|&byte| byte == b':') {
        let colon = from + colon;
        let before = bytes[from..colon].iter().rev();
        let start = colon - before.take_while(|&byte| in_address(byte)).count();
        let after = bytes[colon..].iter();
        from = colon + after.take_while(|&byte| in_address(byte)).count();
        if let Some(address) = ipv6_in(text, start..from) {
            replaced.push_str(&text[last..address.start]);
            replaced.push_str(IP_PLACEHOLDER);
            last = zone_end(bytes, address.end);
            from = from.max(last);
        }
    }
    (last > 0).then(|| replaced + &text[last..])
}

/// The IPv6 address in a longest possible run of hexadecimal digits, `:` and `.`, without the
/// punctuation around it (`Host fe80::1: timeout`).
///
/// The standard library decides what an address is. The rest keeps PHP names out, because `::`
/// between hexadecimal letters is one to it (`Cafe::add()`): an address has a decimal digit, is
/// not part of a longer word or name (`User::fade`, `5::float`) and is not called. So `dead::beef`
/// is left as it is, and `A1::b2` without parentheses is taken for an address.
fn ipv6_in(text: &str, run: Range<usize>) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let Range { mut start, mut end } = run;
    let double = |i: usize| bytes.get(i..i + 2) == Some(b"::");
    if start > 0 && (is_word_byte(&bytes[start - 1]) || matches!(bytes[start - 1], b'\\' | b'$')) {
        // The run starts inside a word: `node:fe80::1`, but not `Node::fade1`
        start += bytes[start..end].iter().position(|&byte| byte == b':')?;
        if double(start) {
            return None;
        }
    }
    while start < end && (bytes[start] == b'.' || bytes[start] == b':' && !double(start)) {
        start += 1;
    }
    while start < end
        && (bytes[end - 1] == b'.' || bytes[end - 1] == b':' && !(end > 1 && double(end - 2)))
    {
        end -= 1;
    }
    let address = &text[start..end];
    let next = bytes.get(end);
    if next.is_some_and(|byte| is_word_byte(byte) || matches!(byte, b'(' | b'$'))
        || !address.bytes().any(|byte| byte.is_ascii_digit())
        // `Step 5:: done`; as a network it is written with its prefix length (`fe80::/10`)
        || address.find(':') == Some(address.len().wrapping_sub(2)) && next != Some(&b'/')
    {
        return None;
    }
    address.parse::<Ipv6Addr>().ok().map(|_| start..end)
}

/// Where the zone of an address that ends at `end` ends (`%eth0`); `end` if it has none.
fn zone_end(bytes: &[u8], end: usize) -> usize {
    let Some(zone) = bytes[end..].strip_prefix(b"%") else {
        return end;
    };
    match zone.iter().take_while(|&byte| is_word_byte(byte)).count() {
        0 => end,
        length => end + 1 + length,
    }
}

/// The single numbers in a text, from left to right: `(?-u:\b)[0-9]+(?:\.[0-9]+)*(?-u:\b)`.
/// `381`, `2.4.0`; not the digits in `oauth2` and `3d`, and of `1.2.3a` only `1.2`.
///
/// Two kinds of digits next to a letter or an underscore are numbers as well:
///
/// - A hexadecimal number, `0x7ffd4a`: `(?-u:\b)0[xX][0-9a-fA-F]+(?-u:\b)`.
/// - The long number an identifier ends with, `blk_4029139044660806713`: after an underscore,
///   `ID_DIGITS` digits or more. A shorter one can be part of a name (`utf8mb4_0900`,
///   `2026_10_24_create_orders`).
struct Numbers<'a> {
    bytes: &'a [u8],
    /// Where to go on looking.
    from: usize,
}

impl<'a> Numbers<'a> {
    fn new(text: &'a str) -> Self {
        Numbers {
            bytes: text.as_bytes(),
            from: 0,
        }
    }

    /// The end of the digits that start at `i`; `i` itself if there is none.
    fn digits_end(&self, i: usize) -> usize {
        i + self.bytes[i..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
    }

    /// Is the byte at `i` part of an ASCII word?
    fn is_word(&self, i: usize) -> bool {
        self.bytes.get(i).is_some_and(is_word_byte)
    }
}

impl Iterator for Numbers<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Range<usize>> {
        loop {
            let start = self.from
                + self.bytes[self.from..]
                    .iter()
                    .position(|byte| byte.is_ascii_digit())?;
            let mut end = self.digits_end(start);
            self.from = end;
            let before = start.checked_sub(1);
            if self.bytes[start..end] == *b"0"
                && matches!(self.bytes.get(end), Some(b'x' | b'X'))
                && before.is_none_or(|before| !self.is_word(before))
            {
                let digits = self.bytes[end + 1..]
                    .iter()
                    .take_while(|byte| byte.is_ascii_hexdigit())
                    .count();
                if digits > 0 && !self.is_word(end + 1 + digits) {
                    self.from = end + 1 + digits;
                    return Some(start..self.from);
                }
            }
            let inside_a_word = before.is_some_and(|before| {
                self.is_word(before) && !(self.bytes[before] == b'_' && end - start >= ID_DIGITS)
            });
            if inside_a_word || self.is_word(end) {
                continue;
            }
            // `.4` and `.0` of `2.4.0`, as long as a word does not start right after
            while self.bytes.get(end) == Some(&b'.') {
                let next = self.digits_end(end + 1);
                if next == end + 1 || self.is_word(next) {
                    break;
                }
                end = next;
            }
            self.from = end;
            return Some(start..end);
        }
    }
}

/// An identifier's number has at least this many digits (`Numbers`).
const ID_DIGITS: usize = 6;

/// Where the number that starts at `start` begins with its minus sign. A `-` is a sign at the
/// start of the text and after a character that a value can follow: `-5`, `delta=-5`,
/// `blk_-5`. After anything else it joins two things: `2026-10-24`, `node-7`, `3-5`.
fn with_sign(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let Some(sign) = start.checked_sub(1).filter(|&sign| bytes[sign] == b'-') else {
        return start;
    };
    let value_follows = |byte: u8| {
        matches!(
            byte,
            b'\t'
                ..=b'\r'
                    | b' '
                    | b'='
                    | b'('
                    | b'['
                    | b'{'
                    | b':'
                    | b','
                    | b';'
                    | b'"'
                    | b'\''
                    | b'|'
                    | b'_'
        )
    };
    if sign == 0 || value_follows(bytes[sign - 1]) {
        sign
    } else {
        start
    }
}

/// Does the path go on after the extension: a folder separator or a letter that could be part of
/// the extension. The ASCII letters and digits of the extension were already consumed by the
/// pattern.
fn path_continues(letter: char) -> bool {
    matches!(letter, '/' | '\\' | '_') || letter.is_alphanumeric()
}

/// Replaces the variable parts of the message with placeholders.
///
/// If no rule matches, the message is not copied; it is returned as it is, borrowed
/// (`Cow::Borrowed`). The program masks through a `Masker`; this and the two functions below
/// are for the tests and the benchmarks.
#[allow(dead_code)]
pub fn mask(message: &str) -> Cow<'_, str> {
    mask_with(message, false)
}

/// `mask`; with `semantic_codes`, the numbers that are semantic codes (`semantic::find`: HTTP
/// status, SQLSTATE, database driver code, cURL error, SMTP status) are left as they are
/// (experimental, `drain::Settings::semantic_codes`).
///
/// The codes are looked for right before the last rule, the one for single numbers: the rules
/// above it have already replaced URLs, paths, emails, UUIDs, times and IP addresses, so the
/// numbers inside them can no longer look like codes, and the places found are places in the
/// text the number rule works on. A number is left only if its match is exactly a code; nothing
/// is inserted into the text. Without `semantic_codes`, the result is the same as before.
#[allow(dead_code)]
pub fn mask_with(message: &str, semantic_codes: bool) -> Cow<'_, str> {
    mask_semantic(
        message,
        semantic::Detect {
            codes: semantic_codes,
            context: false,
        },
    )
}

/// `mask_with` for what `detect` asks for (`semantic::find_with`): the semantic codes of Faz 02A,
/// the structured context of Faz 02B (an access log's status, a numeric `status` or `error_code`
/// in a JSON written with spaces), or both. A number is left only if its match is exactly one of
/// them. With nothing asked for, the result is `mask`'s.
#[allow(dead_code)]
pub fn mask_semantic(message: &str, detect: semantic::Detect) -> Cow<'_, str> {
    mask_all(message, detect, &[]).0
}

/// `mask_semantic` with the user's rules. They run between the built-in structures and the
/// single numbers: after the structures, so that a URL or a path with an order code in it is
/// still one `<URL>` or `<PATH>`; before the numbers, so that they see the digits.
///
/// Also whether `secrets::named_values` could find something in the message (`apply`).
fn mask_all<'t>(
    message: &'t str,
    detect: semantic::Detect,
    custom: &[CustomMask],
) -> (Cow<'t, str>, bool) {
    let mut signs = signs(message);
    // The path of a request is not that of a file: `GET /css/app.css` would be `GET <PATH>`, and so
    // would every other request with an extension
    if signs & PATH != 0 && is_request(message) {
        signs &= !PATH;
    }
    let (masked, named) = mask_values(message, signs, detect, custom);
    if signs & IN_LIST != 0
        && let Some(shorter) = shorten_lists(&masked)
    {
        return (Cow::Owned(shorter), named);
    }
    (masked, named)
}

/// Is the message a request, the method and the path and nothing else? So are those of an access
/// log: `GET /cart`
pub fn is_request(message: &str) -> bool {
    // Most messages stop at their first byte
    message
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_uppercase)
        && message.split_once(' ').is_some_and(|(method, path)| {
            path.starts_with('/') && is_method(method) && !path.contains(char::is_whitespace)
        })
}

/// Is it the name of an HTTP method?
pub fn is_method(name: &str) -> bool {
    matches!(
        name,
        "GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE" | "OPTIONS"
    )
}

/// `mask_all` without the lists of a query (`shorten_lists`).
fn mask_values<'t>(
    message: &'t str,
    signs: u16,
    detect: semantic::Detect,
    custom: &[CustomMask],
) -> (Cow<'t, str>, bool) {
    let (mut result, named) = apply(message, signs);
    for rule in custom {
        if let Cow::Owned(replaced) = rule.apply(&result) {
            result = Cow::Owned(replaced);
        }
    }
    // Without a digit there is neither a number nor a semantic code to keep
    if signs & NUMBER == 0 {
        return (result, named);
    }
    let codes = if detect.any() {
        semantic::find_with(&result, detect)
    } else {
        Vec::new()
    };
    // A number that is a code stays: the codes are ordered and do not overlap, so one pass over
    // both is enough. The result is owned whenever there is a number, as with `replace_all`.
    let text: &str = &result;
    let mut numbers = Numbers::new(text).peekable();
    if numbers.peek().is_none() {
        return (result, named);
    }
    let mut replaced = String::with_capacity(text.len() + 2 * NUMBER_PLACEHOLDER.len());
    let mut codes = codes.iter().peekable();
    let mut last = 0;
    for number in numbers {
        while codes
            .next_if(|code| code.span.end <= number.start)
            .is_some()
        {}
        if codes.peek().is_some_and(|code| code.span == number) {
            replaced.push_str(&text[last..number.end]);
        } else {
            replaced.push_str(&text[last..with_sign(text, number.start)]);
            replaced.push_str(NUMBER_PLACEHOLDER);
        }
        last = number.end;
    }
    replaced.push_str(&text[last..]);
    (Cow::Owned(replaced), named)
}

/// A rule of the user (`--mask ORDER=SP-[0-9]+`): what the pattern matches becomes `<ORDER>`.
/// If the pattern has groups, only the text of the first group that matched is replaced:
/// `ref=(\w+)` keeps `ref=`. The regex crate has no lookaround; the group does its work.
#[derive(Debug, Clone)]
pub struct CustomMask {
    /// The rule as it is written, with the name in capitals: `ORDER=SP-[0-9]+`.
    text: String,
    placeholder: String,
    pattern: Regex,
}

/// Two rules are equal if they are written the same.
impl PartialEq for CustomMask {
    fn eq(&self, other: &CustomMask) -> bool {
        self.text == other.text
    }
}

/// What is wrong with a rule of the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaskError {
    /// No `=` between a name and a pattern.
    Form,
    /// The name is not an ASCII letter followed by letters, digits and `_`, or is too long.
    Name,
    /// The pattern is not a regular expression; the reason is the regex crate's (English).
    Pattern(String),
    /// The pattern matches the empty text: it would match everywhere.
    Empty,
}

impl CustomMask {
    /// The longest name.
    pub const NAME_LIMIT: usize = 32;

    /// Reads `NAME=PATTERN`.
    pub fn parse(text: &str) -> Result<CustomMask, MaskError> {
        let (name, pattern) = text.split_once('=').ok_or(MaskError::Form)?;
        let name = name.trim();
        if name.len() > CustomMask::NAME_LIMIT
            || !name.starts_with(|c: char| c.is_ascii_alphabetic())
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(MaskError::Name);
        }
        if pattern.is_empty() {
            return Err(MaskError::Empty);
        }
        let compiled = RegexBuilder::new(pattern).build().map_err(|error| {
            // The last line has the reason; the ones above draw the pattern
            let error = error.to_string();
            let reason = error.lines().last().unwrap_or_default().trim();
            MaskError::Pattern(reason.strip_prefix("error: ").unwrap_or(reason).to_owned())
        })?;
        if compiled.is_match("") {
            return Err(MaskError::Empty);
        }
        let name = name.to_ascii_uppercase();
        Ok(CustomMask {
            text: format!("{name}={pattern}"),
            placeholder: format!("<{name}>"),
            pattern: compiled,
        })
    }

    /// The rule as text: `ORDER=SP-[0-9]+`. No report has it (`identity`).
    #[cfg(test)]
    #[allow(dead_code)]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The name of the rule: `ORDER`.
    pub fn name(&self) -> &str {
        self.placeholder.trim_matches(['<', '>'])
    }

    /// The name and a digest of the whole rule, `ORDER#0f5c…`: tells two rules apart without
    /// saying what the pattern is, which can be a customer's name. Where it is written it stays the
    /// same from one version to the next, so the digest is FNV-1a and not the standard library's.
    /// It keeps the pattern out of sight, not out of reach: whoever guesses it can check the guess.
    pub fn identity(&self) -> String {
        let digest = self
            .text
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325_u64, |digest, byte| {
                (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
        format!("{}#{digest:016x}", self.name())
    }

    /// Replaces the matches. A match inside a placeholder of an earlier rule is left:
    /// `[A-Z]{5}` must not make `<<CODE>>` out of `<EMAIL>`.
    fn apply<'t>(&self, text: &'t str) -> Cow<'t, str> {
        let mut replaced = String::new();
        let mut last = 0;
        for captures in self.pattern.captures_iter(text) {
            let mut groups = captures.iter();
            let whole = groups.next().flatten().expect("group 0 is the whole match");
            let found = groups.flatten().next().unwrap_or(whole);
            // A group can be before a part that was replaced already only if it is empty
            if found.is_empty() || in_placeholder(text, found.range()) {
                continue;
            }
            replaced.push_str(&text[last..found.start()]);
            replaced.push_str(&self.placeholder);
            last = found.end();
        }
        if last == 0 {
            return Cow::Borrowed(text);
        }
        replaced.push_str(&text[last..]);
        Cow::Owned(replaced)
    }
}

/// Is the range inside a placeholder (`<EMAIL>`), without at least one of its brackets?
fn in_placeholder(text: &str, range: Range<usize>) -> bool {
    let name = |byte: &&u8| byte.is_ascii_uppercase() || byte.is_ascii_digit() || **byte == b'_';
    // A placeholder's name is not longer: with thousands of matches in one long run of digits,
    // looking further would read the run again for each of them
    const LIMIT: usize = CustomMask::NAME_LIMIT + 1;
    let bytes = text.as_bytes();
    let start = if bytes[range.start] == b'<' {
        range.start
    } else {
        let before = bytes[..range.start].iter().rev().take(LIMIT);
        match (range.start - before.take_while(name).count()).checked_sub(1) {
            Some(start) if bytes[start] == b'<' => start,
            _ => return false,
        }
    };
    let inside = bytes[start + 1..].iter().take(LIMIT);
    let end = start + 1 + inside.take_while(name).count();
    let is_placeholder = end > start + 1 && bytes.get(end) == Some(&b'>');
    is_placeholder && range != (start..end + 1) && range.end <= end + 1
}

/// A message is read up to this many bytes (`kayit`)...
pub const MESSAGE_LIMIT: usize = 64 << 10;

/// ...and a damaged JSON line, which is its own message, up to this many.
pub const DAMAGED_LIMIT: usize = 1 << 10;

/// How the messages of a report are masked: the built-in rules, what the settings detect and
/// the user's own rules.
#[derive(Debug, Clone, Default)]
pub struct Masker {
    pub detect: semantic::Detect,
    pub custom: Arc<[CustomMask]>,
    /// Only the closed vocabulary (`--safe`): what is not on the list is `<*>`, in the patterns
    /// and in the samples (`safe`).
    pub safe: bool,
    /// The values of a settings file are `<SECRET>` in the messages already (`gizli`).
    pub hidden_values: bool,
}

/// Stands for `<SECRET>` while the rules run: one character that is in no text and that, unlike the
/// angle brackets, can be part of a URL and of a path. So `https://shop.test/?key=<SECRET>&page=2` is one
/// `<URL>`, as it is without `--secrets-file`.
const STAND_IN: &str = "\u{fdd0}";

impl Masker {
    pub fn mask<'t>(&self, message: &'t str) -> Cow<'t, str> {
        self.mask_noting(message).0
    }

    /// `mask`; also whether `secrets::named_values` could find something in the message. Masking
    /// reads every message anyway, so nearly all of them need no second look for that.
    pub fn mask_noting<'t>(&self, message: &'t str) -> (Cow<'t, str>, bool) {
        if self.safe {
            let words = whole_words(message);
            let (masked, named) = self.mask_around_hidden(words);
            let safe = safe::redact(&masked, |name| self.has_custom(name));
            // The last word of a message that was cut was not read
            return (Cow::Owned(safe), named || words.len() < message.len());
        }
        if self.hidden_values {
            return self.mask_around_hidden(message);
        }
        mask_all(message, self.detect, &self.custom)
    }

    /// `mask_noting` without the safe report, with `STAND_IN` in place of the values that are hidden
    /// already.
    fn mask_around_hidden<'t>(&self, message: &'t str) -> (Cow<'t, str>, bool) {
        if self.hidden_values && message.contains(secrets::PLACEHOLDER) {
            let message = message.replace(secrets::PLACEHOLDER, STAND_IN);
            let (masked, _) = mask_all(&message, self.detect, &self.custom);
            // What stands next to the stand-in is not always read as next to the placeholder:
            // `<SECRET>pass=...`
            let masked = masked.replace(STAND_IN, secrets::PLACEHOLDER);
            return (Cow::Owned(masked), true);
        }
        mask_all(message, self.detect, &self.custom)
    }

    /// Has the user a rule with this name?
    fn has_custom(&self, name: &str) -> bool {
        self.custom.iter().any(|rule| rule.name() == name)
    }

    /// The message as it is shown next to its pattern, as a sample. A sample keeps the variables,
    /// because they are what it is for; the secrets and whatever the user masks are replaced.
    /// In a safe report nothing outside the vocabulary may appear, so there it is the masked message.
    pub fn sample<'t>(&self, message: &'t str) -> Cow<'t, str> {
        if self.safe {
            return self.mask(message);
        }
        let mut result = Cow::Borrowed(message);
        if secrets::possible(message)
            && let Some(replaced) = secrets::mask(message, secrets::Target::Sample)
        {
            result = Cow::Owned(replaced);
        }
        for rule in self.custom.iter() {
            if let Cow::Owned(replaced) = rule.apply(&result) {
                result = Cow::Owned(replaced);
            }
        }
        result
    }
}

/// The message without its last word if that may be only the beginning of one: a message that was
/// cut has as many bytes as the limit, or up to three fewer, so that no character is cut in two.
fn whole_words(message: &str) -> &str {
    let cut_at = |limit: usize| (limit - 3..=limit).contains(&message.len());
    if !cut_at(MESSAGE_LIMIT) && !cut_at(DAMAGED_LIMIT) {
        return message;
    }
    match message.rfind(char::is_whitespace) {
        Some(end) => &message[..end],
        None => safe::HIDDEN,
    }
}

/// Applies the rules in order; the ones whose sign is not among `signs` are skipped.
///
/// Secrets are looked for between the paths and the email addresses: a URL with a token in it is
/// still one `<URL>`, but the `hunter2@db.example.com` of a connection address must not become an
/// `<EMAIL>` first, which would leave the start of a password with an `@` in it.
///
/// Also whether `secrets::named_values` could find something in the message: the search for secrets
/// has met the name of one, or there was a URL or a path, with which a `?token=...` is gone before it.
fn apply(message: &str, signs: u16) -> (Cow<'_, str>, bool) {
    let mut result = Cow::Borrowed(message);
    let (paths, rest) = RULES.split_at(PATH_RULES);
    for rule in paths.iter().filter(|rule| signs & rule.sign != 0) {
        result = apply_rule(result, rule);
    }
    let replaced = matches!(result, Cow::Owned(_));
    let (hidden, named) = secrets::mask_noting(&result);
    if let Some(hidden) = hidden {
        result = Cow::Owned(hidden);
    }
    for rule in rest.iter().filter(|rule| signs & rule.sign != 0) {
        result = apply_rule(result, rule);
    }
    if signs & IPV6 != 0
        && let Some(replaced) = mask_ipv6(&result)
    {
        result = Cow::Owned(replaced);
    }
    if signs & IPV4.sign != 0 {
        result = apply_rule(result, &IPV4);
    }
    if signs & IP_LIST.sign != 0 {
        result = apply_rule(result, &IP_LIST);
    }
    (result, replaced || named)
}

fn apply_rule<'a>(mut result: Cow<'a, str>, rule: &Rule) -> Cow<'a, str> {
    let replaced = match rule.not_followed_by {
        None => rule.pattern.replace_all(&result, rule.placeholder),
        Some(forbidden) => {
            let text: &str = &result;
            rule.pattern.replace_all(text, |captures: &Captures<'_>| {
                let matched = captures.get(0).expect("group 0 is the whole match");
                let mut replacement = String::new();
                if text[matched.end()..].chars().next().is_some_and(forbidden) {
                    replacement.push_str(matched.as_str());
                } else {
                    captures.expand(rule.placeholder, &mut replacement);
                }
                replacement
            })
        }
    };
    if let Cow::Owned(replaced) = replaced {
        result = Cow::Owned(replaced);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(rules: &[&str], message: &str) -> String {
        let masker = Masker {
            custom: rules
                .iter()
                .map(|rule| CustomMask::parse(rule).unwrap())
                .collect(),
            ..Masker::default()
        };
        masker.mask(message).into_owned()
    }

    #[test]
    fn lists_of_a_query_are_one_value() {
        for (message, expected) in [
            (
                "select * from \"t\" where \"id\" in (5, 17, 230) and \"open\" = 1",
                "select * from \"t\" where \"id\" in (<NUM>) and \"open\" = <NUM>",
            ),
            ("id in (5)", "id in (<NUM>)"),
            ("id IN(1,2,3)", "id IN(<NUM>)"),
            (
                "a in (?, ?) or b not in (?, ?, ?)",
                "a in (?) or b not in (?)",
            ),
            ("id in ($1, $2, $3)", "id in ($<NUM>)"),
            ("mail in ('a@b.test', 'c@d.test')", "mail in ('<EMAIL>')"),
            (
                "k in (0192f0c1-2b3a-4c5d-8e6f-0123456789ab, 0192f0c1-2b3a-4c5d-8e6f-0123456789ac)",
                "k in (<UUID>)",
            ),
            // The values can be part of the query
            ("state in ('new', 'paid')", "state in ('new', 'paid')"),
            ("state in (new, new)", "state in (new, new)"),
            ("id in (1, 2, null)", "id in (<NUM>, <NUM>, null)"),
            ("id in (1, 2", "id in (<NUM>, <NUM>"),
            // Not a list of a query
            ("values (1, 2)", "values (<NUM>, <NUM>)"),
            ("min (1, 2)", "min (<NUM>, <NUM>)"),
            ("add(1, 2)", "add(<NUM>, <NUM>)"),
            ("ş in (", "ş in ("),
            ("x in (ş, ş)", "x in (ş, ş)"),
        ] {
            assert_eq!(mask(message), expected);
            // Masking what is masked changes nothing
            assert_eq!(mask(expected), expected);
        }
    }

    #[test]
    fn custom_rules_replace_their_matches() {
        for (rules, message, expected) in [
            (
                &["ORDER=SP-[0-9A-F]+"][..],
                "Order SP-10AF failed after 3 tries, see SP-2",
                "Order <ORDER> failed after <NUM> tries, see <ORDER>",
            ),
            // The name is written in capitals; the pattern can have = in it
            (&["ref=ref=(\\w+)"], "ref=ab12 ref=c", "ref=<REF> ref=<REF>"),
            // The first group that matched
            (
                &["U=user (\\w+)|by (\\w+)"],
                "user ali, by ayşe",
                "user <U>, by <U>",
            ),
            // In the order they are given
            (&["A=x[0-9]", "B=x[0-9]+"], "x12 y", "<A><NUM> y"),
            // The structures come first, and stay whole
            (
                &["ORDER=SP-[0-9]+"],
                "GET https://shop.test/orders/SP-12/items for SP-12",
                "GET <URL> for <ORDER>",
            ),
            // A placeholder is not taken apart, but can be part of a match
            (
                &["CODE=[A-Z]{2,}"],
                "ABC a@b.test 7",
                "<CODE> <EMAIL> <NUM>",
            ),
            (&["A=x1", "B=[A-Z]"], "x1 Q", "<A> <B>"),
            (&["WHO=by <EMAIL>"], "sent by a@b.test", "sent <WHO>"),
            (&["Q='[^']*'"], "in 'a@b.test'", "in <Q>"),
            (&["X=<EMAIL>"], "a@b.test", "<X>"),
            // An empty match replaces nothing
            (&["X=(z*)a"], "a za", "a <X>a"),
            (&["X=yok"], "nothing here", "nothing here"),
        ] {
            assert_eq!(custom(rules, message), expected, "{rules:?}");
        }
        // Nothing replaced: the message is not copied
        let masker = Masker {
            custom: [CustomMask::parse("X=yok").unwrap()].into(),
            ..Masker::default()
        };
        assert!(matches!(masker.mask("no match"), Cow::Borrowed(_)));
    }

    #[test]
    fn custom_rules_are_checked() {
        let rule = CustomMask::parse("order_1=a=b").unwrap();
        assert_eq!(rule.text(), "ORDER_1=a=b");
        for text in ["", "ORDER", "SP-[0-9]+"] {
            assert_eq!(CustomMask::parse(text), Err(MaskError::Form), "{text}");
        }
        for name in ["", "1A", "_A", "A-B", "SİPARİŞ", "A B", &"A".repeat(33)] {
            let text = format!("{name}=x");
            assert_eq!(CustomMask::parse(&text), Err(MaskError::Name), "{name}");
        }
        for pattern in ["", "x*", "^", "$", "a|"] {
            let text = format!("A={pattern}");
            assert_eq!(CustomMask::parse(&text), Err(MaskError::Empty), "{pattern}");
        }
        assert_eq!(
            CustomMask::parse("A=(x"),
            Err(MaskError::Pattern("unclosed group".to_owned()))
        );
        // A pattern that would compile to gigabytes is refused, not compiled
        assert!(matches!(
            CustomMask::parse("A=(\\w{1000}){1000}"),
            Err(MaskError::Pattern(_))
        ));
    }

    /// Masking without its two shortcuts: every rule runs on every message, and the numbers are
    /// found with the regular expression `Numbers` stands for.
    fn mask_slowly(message: &str) -> String {
        static NUMBERS: LazyLock<Regex> = LazyLock::new(|| {
            compile(
                r#"(?x-u)
                    (?P<before> ^|[\t-\r\ =(\[{:,;"'|_]) - [0-9]+ (?:\.[0-9]+)* \b
                    | (?P<id> _) [0-9]{6,} (?:\.[0-9]+)* \b
                    | \b (?: 0[xX][0-9a-fA-F]+ | [0-9]+ (?:\.[0-9]+)* ) \b"#,
            )
        });
        let (result, _) = apply(message, u16::MAX);
        NUMBERS
            .replace_all(&result, "${before}${id}<NUM>")
            .into_owned()
    }

    /// Messages put together from pieces that structures are made of, so that matches, near
    /// misses and neighbouring matches are all common.
    #[test]
    fn skipping_rules_does_not_change_the_result() {
        const PIECES: [&str; 72] = [
            "http://",
            "https://",
            "://",
            ":",
            "//",
            "/",
            "\\",
            "(View: ",
            ".php)",
            "C:\\",
            "d:/",
            "a/b",
            "/var/www/",
            ".php",
            ".",
            "..",
            "@",
            "a@b",
            ".test",
            "x",
            "ş",
            "É",
            "_",
            "-",
            "+",
            "12345678",
            "-1234",
            "-abcd",
            "-123456789abc",
            "deadBEEF",
            "2026-10-24",
            " ",
            "T",
            "09:14:20",
            ":59",
            "10.0.3.12",
            "255",
            "1.2",
            ".3",
            "3d",
            "7",
            "0",
            "'",
            "\"",
            "`",
            "<",
            ">",
            "(",
            ")",
            "[",
            "]",
            "=",
            ",",
            ";",
            "\t",
            "\u{a0}",
            "\u{2003}",
            "\u{b}",
            "٣",
            "<NUM>",
            "SQLSTATE[HY000]",
            "error 28",
            "\n",
            "🚀",
            "::",
            "::1",
            "fe80:",
            ":db8",
            "1:2:3:4:5:6:",
            "%eth0",
            "Cafe::add",
            "$",
        ];
        // xorshift: the same messages on every run
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |limit: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 33) as usize % limit
        };
        for _ in 0..40_000 {
            let message: String = (0..1 + next(14)).map(|_| PIECES[next(72)]).collect();
            assert_eq!(mask(&message), mask_slowly(&message), "{message:?}");
            let (_, named) = Masker::default().mask_noting(&message);
            assert!(
                named || secrets::named_values(&message).is_empty(),
                "{message:?}"
            );
        }
    }

    #[test]
    fn numbers_are_masked() {
        assert_eq!(mask("User 381 logged in"), "User <NUM> logged in");
        assert_eq!(mask("Job finished (2.41 s)"), "Job finished (<NUM> s)");
        assert_eq!(
            mask("Application version 2.4.0 deployed"),
            "Application version <NUM> deployed"
        );
    }

    #[test]
    fn the_sign_is_part_of_the_number() {
        assert_eq!(
            mask("-5 delta=-5 (-5, -7)"),
            "<NUM> delta=<NUM> (<NUM>, <NUM>)"
        );
        assert_eq!(mask("balance: -12.50 TL"), "balance: <NUM> TL");
        // Two values of one variable: they must not become two texts
        assert_eq!(mask("Received blk_-1608"), mask("Received blk_1608999136"));
        // Here the character joins two things
        assert_eq!(mask("node-7"), "node-<NUM>");
        assert_eq!(mask("2026-10-24"), "<NUM>-<NUM>-<NUM>");
        assert_eq!(mask("page 3-5"), "page <NUM>-<NUM>");
        assert_eq!(mask("a--5"), "a--<NUM>");
    }

    #[test]
    fn hexadecimal_numbers_and_long_ids_are_masked() {
        assert_eq!(
            mask("Segfault at 0x7ffd4a, code 0X1F"),
            "Segfault at <NUM>, code <NUM>"
        );
        // Not a number: no digit after the x, a letter that is not hexadecimal, inside a word
        assert_eq!(mask("0x 0xyz a0x12"), "0x 0xyz a0x12");
        assert_eq!(mask("Import job_1537864556 done"), "Import job_<NUM> done");
        // Short numbers can be part of a name
        assert_eq!(mask("user_42 utf8mb4_0900"), "user_42 utf8mb4_0900");
        assert_eq!(
            mask("2026_10_24_000000_create_orders_table"),
            "2026_10_24_000000_create_orders_table"
        );
    }

    #[test]
    fn a_list_of_addresses_is_one_variable() {
        assert_eq!(mask("For: 10.0.0.1, 10.0.0.2,10.0.0.3 ok"), "For: <IP> ok");
        assert_eq!(mask("10.0.0.1 10.0.0.2"), "<IP> <IP>");
        assert_eq!(mask("10.0.0.1:80,10.0.0.2:80"), "<IP>:<NUM>,<IP>:<NUM>");
        // Of either version, also mixed
        assert_eq!(mask("For: 2001:db8::1, fe80::2 ok"), "For: <IP> ok");
        assert_eq!(mask("For: 10.0.0.1, 2001:db8::1,::1 ok"), "For: <IP> ok");
    }

    #[test]
    fn digits_inside_a_word_are_not_masked() {
        assert_eq!(mask("oauth2 token refreshed"), "oauth2 token refreshed");
        // The word boundary is ASCII: a digit stuck to a non-ASCII letter is masked
        assert_eq!(mask("Café5 ready"), "Café<NUM> ready");
        assert_eq!(mask("4ème attempt"), "<NUM>ème attempt");
        assert_eq!(mask("Payment3 and 3d"), "Payment3 and 3d");
        // Only ASCII digits are numbers
        assert_eq!(mask("Number ٣٤ arrived"), "Number ٣٤ arrived");
    }

    #[test]
    fn ip_is_not_split_into_numbers() {
        assert_eq!(
            mask("Connection refused [tcp://10.0.3.12:6379]"),
            "Connection refused [tcp://<IP>:<NUM>]"
        );
    }

    #[test]
    fn ipv6_addresses_are_masked() {
        for (message, expected) in [
            ("Login from ::1", "Login from <IP>"),
            ("Login from fe80::1", "Login from <IP>"),
            ("Login from 2001:db8:85a3::8a2e:370:7334", "Login from <IP>"),
            (
                "Login from 2001:0DB8:85a3:0000:0000:8a2e:0370:7334",
                "Login from <IP>",
            ),
            ("Peer ::ffff:192.0.2.128 lost", "Peer <IP> lost"),
            ("Peer 1:2:3:4:5:6:192.0.2.1 lost", "Peer <IP> lost"),
            // The port, the brackets and the prefix length stay, as with IPv4
            (
                "Connection refused [tcp://[2001:db8::a1]:6379]",
                "Connection refused [tcp://[<IP>]:<NUM>]",
            ),
            ("Blocked 2001:db8::/32", "Blocked <IP>/<NUM>"),
            ("Blocked fe80::/10", "Blocked <IP>/<NUM>"),
            // The zone does not
            ("Peer fe80::a1:b%eth0 lost", "Peer <IP> lost"),
            // Punctuation around it
            ("Host fe80::1: timeout", "Host <IP>: timeout"),
            ("Host 2001:db8::1.", "Host <IP>."),
            ("Host 2001:db8::1... fe80::2", "Host <IP>... <IP>"),
            ("(::1, '::2') \"::3\"", "(<IP>, '<IP>') \"<IP>\""),
            ("client_ip:2001:db8::1 blocked", "client_ip:<IP> blocked"),
            ("node:fe80::1 down", "node:<IP> down"),
            ("ip=::1;port=5", "ip=<IP>;port=<NUM>"),
            ("Bağlantı “fe80::1” koptu", "Bağlantı “<IP>” koptu"),
            ("See https://[2001:db8::1]:8443/x", "See <URL>"),
        ] {
            assert_eq!(mask(message), expected, "{message}");
        }
    }

    /// `::` is PHP's too, and hexadecimal digits make words.
    #[test]
    fn what_only_looks_like_an_ipv6_address_is_not_masked_as_one() {
        for (message, expected) in [
            ("App\\Models\\User::fade()", "App\\Models\\User::fade()"),
            ("Cafe::add() failed", "Cafe::add() failed"),
            ("Cache::add failed", "Cache::add failed"),
            ("Node::fade1 failed", "Node::fade1 failed"),
            ("A1::b2() failed", "A1::b2() failed"),
            ("\\A1::b2 failed", "\\A1::b2 failed"),
            ("A1::$b2 failed", "A1::$b2 failed"),
            ("$a1::b2 failed", "$a1::b2 failed"),
            ("dead::beef", "dead::beef"),
            ("a :: b ::", "a :: b ::"),
            (
                "select 5::int, 5::float, '1'::date",
                "select <NUM>::int, <NUM>::float, '<NUM>'::date",
            ),
            ("Step 5:: done", "Step <NUM>:: done"),
            ("Took 10:00:02", "Took <NUM>:<NUM>:<NUM>"),
            ("MAC 00:1A:2B:3C:4D:5E", "MAC <NUM>:1A:2B:3C:4D:5E"),
            // Too many groups, and `::` twice
            (
                "1:2:3:4:5:6:7:8:9",
                "<NUM>:<NUM>:<NUM>:<NUM>:<NUM>:<NUM>:<NUM>:<NUM>:<NUM>",
            ),
            ("1::2::3", "<NUM>::<NUM>::<NUM>"),
        ] {
            assert_eq!(mask(message), expected, "{message}");
        }
    }

    /// Every address the standard library writes is found, whatever its groups are.
    #[test]
    fn any_ipv6_address_is_masked() {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..20_000 {
            let (mut groups, zeros) = ([0_u16; 8], next());
            for (i, group) in groups.iter_mut().enumerate() {
                if zeros >> i & 1 == 0 {
                    *group = (next() >> 16) as u16 >> (next() % 16);
                }
            }
            let address = Ipv6Addr::from(groups).to_string();
            // Without a digit it could be a PHP name, and `5::` a number
            if !address.bytes().any(|byte| byte.is_ascii_digit()) || groups[1..] == [0; 7] {
                continue;
            }
            assert_eq!(
                mask(&format!("from {address}, to [{address}]:80")),
                "from <IP>, to [<IP>]:<NUM>",
                "{address}"
            );
        }
    }

    #[test]
    fn email_url_uuid_and_time_are_masked() {
        assert_eq!(
            mask("Duplicate entry 'ayse@example.test'"),
            "Duplicate entry '<EMAIL>'"
        );
        assert_eq!(
            mask(
                "(see https://curl.haxx.se/libcurl/c/libcurl-errors.html) for https://api.payments.test/v1/charge"
            ),
            "(see <URL>) for <URL>"
        );
        // A URL in quotes: the closing quote is not part of the URL
        assert_eq!(
            mask(r#"The option "dsn" with value "https://key@o1.ingest.test/2" is invalid."#),
            r#"The option "dsn" with value "<URL>" is invalid."#
        );
        assert_eq!(
            mask("Webhook 'https://example.test/hook?x=1' did not respond"),
            "Webhook '<URL>' did not respond"
        );
        assert_eq!(mask("<https://example.test/a>"), "<<URL>>");
        // Guzzle puts the URL in backticks
        assert_eq!(
            mask(
                "Client error: `POST https://api.payments.test/v1/charge` resulted in a `404 Not Found` response"
            ),
            "Client error: `POST <URL>` resulted in a `<NUM> Not Found` response"
        );
        // The domain ends with a part that starts with a letter: a package version is not an
        // email address
        assert_eq!(
            mask("laravel/framework@11.9.2 installed"),
            "laravel/framework@<NUM> installed"
        );
        assert_eq!(mask("php@8.3"), "php@<NUM>");
        assert_eq!(
            mask("ayşe@örnek.com.tr and ali.veli+test@mail2.example.test"),
            "<EMAIL> and <EMAIL>"
        );
        assert_eq!(
            mask("Order 3f2b8c1e-9d4a-4e7b-8a6f-1c2d3e4f5a6b created"),
            "Order <UUID> created"
        );
        assert_eq!(
            mask("values (Ayşe, 2026-10-24 09:14:20)"),
            "values (Ayşe, <TIME>)"
        );
    }

    /// The path of a request is that of a page, whatever it ends with; other values in it are masked.
    #[test]
    fn the_path_of_a_request_is_not_a_file() {
        for (message, masked) in [
            ("GET /css/app.css", "GET /css/app.css"),
            ("POST /a/b/12/form.php", "POST /a/b/<NUM>/form.php"),
            ("GET /u/a@b.test/x.png", "GET /u/<EMAIL>/x.png"),
            // Not a request and nothing else
            ("GET /css/app.css failed", "GET <PATH> failed"),
            ("GOT /css/app.css", "GOT <PATH>"),
            ("get /css/app.css", "get <PATH>"),
            (" GET /css/app.css", " GET <PATH>"),
        ] {
            assert_eq!(mask(message), masked, "{message}");
        }
    }

    #[test]
    fn file_paths_are_masked() {
        // Windows: the template of a view error, include and "passed in ... on line"
        assert_eq!(
            mask(
                r"Route [campaign.list] not defined. (View: C:\Users\İrem\Herd\shop\resources\views\campaigns.blade.php)"
            ),
            "Route [campaign.list] not defined. (View: <PATH>)"
        );
        assert_eq!(
            mask(r"include(C:\Users\İrem\Herd\shop\public\header.php): Failed to open stream"),
            "include(<PATH>): Failed to open stream"
        );
        assert_eq!(
            mask(
                r"Too few arguments to function abort_if(), 1 passed in C:\Users\İrem\Herd\shop\app\Http\Middleware\IsAdmin.php on line 18 and at least 2 expected"
            ),
            "Too few arguments to function abort_if(), <NUM> passed in <PATH> on line <NUM> and at least <NUM> expected"
        );
        assert_eq!(
            mask("File 'C:/Users/İrem/Herd/shop/.env' could not be read"),
            "File '<PATH>' could not be read"
        );
        // A space in the user name: the path of the view suffix is still masked whole
        assert_eq!(
            mask(
                r"Undefined variable $product (View: C:\Users\Ali Veli\Herd\shop\resources\views\product.blade.php)"
            ),
            "Undefined variable $product (View: <PATH>)"
        );
        assert_eq!(
            mask("x (View: /home/ali veli/shop/a.blade.php) (View: /srv/b.blade.php)"),
            "x (View: <PATH>) (View: <PATH>)"
        );
        // A path can also be at the start of the message; with nested templates two paths come
        // one after the other
        assert_eq!(
            mask(r"C:\a\b.php (View: C:\a\c.blade.php) (View: C:\a\d.blade.php)"),
            "<PATH> (View: <PATH>) (View: <PATH>)"
        );
        // The line number is not part of the path
        assert_eq!(
            mask(r"Error at C:\shop\app\X.php:12 in handle"),
            "Error at <PATH>:<NUM> in handle"
        );
        // Linux and macOS: paths that end with an extension
        assert_eq!(
            mask(
                "Undefined variable $product (View: /var/www/shop/resources/views/storefront.blade.php)"
            ),
            "Undefined variable $product (View: <PATH>)"
        );
        assert_eq!(
            mask(
                r#"The stream or file "/var/www/shop/storage/logs/laravel.log" could not be opened"#
            ),
            r#"The stream or file "<PATH>" could not be opened"#
        );
        assert_eq!(
            mask("File /var/www/shop/app/X.php:12 failed"),
            "File <PATH>:<NUM> failed"
        );
        // Paths without an extension (URL paths, folders), relative paths and fractions are not
        // masked
        assert_eq!(
            mask("GET /api/products/15 slow"),
            "GET /api/products/<NUM> slow"
        );
        assert_eq!(
            mask("Folder /var/www/shop/storage is not writable"),
            "Folder /var/www/shop/storage is not writable"
        );
        assert_eq!(
            mask("include(header.php): Failed"),
            "include(header.php): Failed"
        );
        assert_eq!(mask("Step 1/2 done"), "Step <NUM>/<NUM> done");
        // If the path goes on after the extension, it is not a path
        assert_eq!(
            mask("GET /api/v1.2/products/15 slow"),
            "GET /api/v1.<NUM>/products/<NUM> slow"
        );
        assert_eq!(
            mask("Folder /srv/a.b/c is empty"),
            "Folder /srv/a.b/c is empty"
        );
        assert_eq!(mask("/srv/a.php_old"), "/srv/a.php_old");
        assert_eq!(mask("/srv/a.phpé"), "/srv/a.phpé");
        // Paths one after another; a full stop or a hyphen at the end of a sentence is not part
        // of the path
        assert_eq!(
            mask("/var/www/a.php /var/www/b.php,/srv/c.log"),
            "<PATH> <PATH>,<PATH>"
        );
        assert_eq!(
            mask("File /var/www/shop/app/X.php. Then /srv/a.log-old"),
            "File <PATH>. Then <PATH>-old"
        );
        // A letter at the end of a word is not mistaken for a drive; URLs are masked by their own
        // rule
        assert_eq!(mask(r"regex:\d+ is invalid"), r"regex:\d+ is invalid");
        assert_eq!(mask("See https://example.test/docs/guide.pdf"), "See <URL>");
    }

    #[test]
    fn nothing_is_copied_without_variables() {
        assert!(matches!(mask("Cache cleared"), Cow::Borrowed(_)));
        assert!(matches!(mask("User 381 logged in"), Cow::Owned(_)));
    }

    /// With semantic codes: the codes stay, every other number is masked as before.
    #[test]
    fn semantic_codes_are_kept() {
        let semantic = |m| mask_with(m, true).into_owned();
        assert_eq!(
            semantic("HTTP request to https://api.catalog.test/v1/products/15 returned status 404"),
            "HTTP request to <URL> returned status 404"
        );
        assert_eq!(
            semantic("Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3"),
            "Retrying transaction after SQLSTATE[40001] (1213) attempt <NUM> of <NUM>"
        );
        assert_eq!(
            semantic(
                "SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry '15' for key 'x' (SQL: insert into `t` values (15, 381))"
            ),
            "SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry '<NUM>' for key 'x' (SQL: insert into `t` values (<NUM>, <NUM>))"
        );
        assert_eq!(
            semantic(
                "SQLSTATE[42P01]: Undefined table: 7 ERROR: relation \"x\" does not exist LINE 1: select"
            ),
            "SQLSTATE[42P01]: Undefined table: 7 ERROR: relation \"x\" does not exist LINE <NUM>: select"
        );
        assert_eq!(
            semantic("cURL error 28: Operation timed out after 5001 milliseconds"),
            "cURL error 28: Operation timed out after <NUM> milliseconds"
        );
        assert_eq!(
            semantic("SMTP reply 550 5.1.1 for ayse@example.test"),
            "SMTP reply 550 5.1.1 for <EMAIL>"
        );
        assert_eq!(
            semantic(
                "Client error: `POST https://api.test/v1/charge` resulted in a `404 Not Found` response"
            ),
            "Client error: `POST <URL>` resulted in a `404 Not Found` response"
        );
    }

    /// Numbers that are not codes are masked with semantic codes on too.
    #[test]
    fn semantic_false_positives_are_masked() {
        let semantic = |m| mask_with(m, true).into_owned();
        for (message, expected) in [
            ("User 404 not found", "User <NUM> not found"),
            ("user_id=404 logged in", "user_id=<NUM> logged in"),
            ("order_id=500 shipped", "order_id=<NUM> shipped"),
            (
                "Connection refused on port 500",
                "Connection refused on port <NUM>",
            ),
            ("Payment API latency 404ms", "Payment API latency 404ms"),
            ("attempt 3 of 5", "attempt <NUM> of <NUM>"),
            ("Order status 404 changed", "Order status <NUM> changed"),
            (
                "HTTP request returned status code 999",
                "HTTP request returned status code <NUM>",
            ),
            ("HTTP status 404.5 seen", "HTTP status <NUM> seen"),
            (
                "Request 550e8400-e29b-41d4-a716-446655440000 from 10.0.0.5 at 2026-01-01 10:00:00 returned status code 503",
                "Request <UUID> from <IP> at <TIME> returned status code 503",
            ),
            (
                "GET https://api.test/orders/404 returned status 200",
                "GET <URL> returned status 200",
            ),
            (
                "status code <NUM> and <*> stay words",
                "status code <NUM> and <*> stay words",
            ),
            (
                "İstek 15 başarısız: status code 503",
                "İstek <NUM> başarısız: status code 503",
            ),
        ] {
            assert_eq!(semantic(message), expected, "{message}");
        }
    }

    /// Without semantic codes `mask_with` is `mask`.
    #[test]
    fn semantic_codes_off_is_the_old_masking() {
        for message in [
            "HTTP request to https://api.catalog.test/v1/products/15 returned status 404",
            "Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3",
            "SMTP reply 550 5.1.1 for ayse@example.test",
        ] {
            assert_eq!(mask_with(message, false), mask(message));
        }
        assert_eq!(
            mask("Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3"),
            "Retrying transaction after SQLSTATE[<NUM>] (<NUM>) attempt <NUM> of <NUM>"
        );
    }

    /// A match is left alone only when it is in a placeholder; a long run of the characters
    /// placeholders are named with is not one, however far away its brackets are.
    #[test]
    fn placeholders_are_recognized_up_to_the_longest_name() {
        let rule = CustomMask::parse("X=[0-9A-Z]{4}").unwrap();
        assert_eq!(rule.apply("<EMAIL> ABCD <SECRET>"), "<EMAIL> <X> <SECRET>");
        let longest = format!("<{}>", "N".repeat(CustomMask::NAME_LIMIT));
        assert_eq!(rule.apply(&longest), longest);
        let run = format!("<{}>", "7".repeat(400));
        assert_eq!(rule.apply(&run), format!("<{}>", "<X>".repeat(100)));
    }

    /// Secrets and the user's rules are replaced in the sample; what the sample is for stays.
    #[test]
    fn the_sample_keeps_values_but_no_secrets() {
        let masker = Masker {
            custom: Arc::from([CustomMask::parse("CUSTOMER=Acme\\w*").unwrap()]),
            ..Masker::default()
        };
        assert_eq!(
            masker.sample("AcmeShop order 381 from 10.0.0.7: https://h.test/?token=x1 failed"),
            "<CUSTOMER> order 381 from 10.0.0.7: https://h.test/?token=<SECRET> failed"
        );
        assert!(matches!(masker.sample("order 381"), Cow::Borrowed(_)));
        // The address is one placeholder in the pattern, with its secret
        assert_eq!(
            masker.mask("GET https://h.test/?token=x1&password=y failed"),
            "GET <URL> failed"
        );
        assert_eq!(
            masker.mask("connect mysql://app:hunter2@db.example.com/x"),
            "connect mysql://<SECRET>@db.example.com/x"
        );
    }

    /// `signs` as it is described: every byte is looked at.
    fn signs_of_every_byte(message: &str) -> u16 {
        let bytes = message.as_bytes();
        let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
        let after = |i: usize, what: &str| bytes[i..].starts_with(what.as_bytes());
        let mut found = 0;
        for i in 0..bytes.len() {
            let before = i.checked_sub(1).map(|i| bytes[i]);
            let colons = bytes[..=i].iter().filter(|&&byte| byte == b':').count();
            let colon = bytes[i] == b':';
            let start = before.is_none_or(|b| b"\t\n\x0b\x0c\r ([\'\"=,".contains(&b) || b >= 0x80);
            for (sign, there) in [
                (NUMBER, digit(i)),
                (IPV6, colon && colons >= 6 || after(i, "::")),
                (URL, after(i, "://")),
                (
                    DRIVE,
                    (after(i, ":/") || after(i, ":\\"))
                        && before.is_some_and(|b| b.is_ascii_alphabetic()),
                ),
                (
                    TIME,
                    colon && digit(i + 1) && digit(i + 2) && bytes.get(i + 3) == Some(&b':'),
                ),
                (VIEW, after(i, "(View: ")),
                (PATH, bytes[i] == b'/' && start),
                (EMAIL, bytes[i] == b'@'),
                (UUID, bytes[i] == b'-' && bytes.get(i + 5) == Some(&b'-')),
                (
                    IP,
                    bytes[i] == b'.' && before.is_some_and(|b| b.is_ascii_digit()) && digit(i + 1),
                ),
            ] {
                if there {
                    found |= sign;
                }
            }
        }
        found
    }

    /// A value that is hidden already is a word like any other: also in an address and a path the pattern
    /// is the one of the message with the value.
    #[test]
    fn a_hidden_value_does_not_change_the_pattern() {
        let plain = Masker::default();
        let hiding = Masker {
            hidden_values: true,
            ..Masker::default()
        };
        for (message, expected) in [
            (
                "GET https://h.test/a/kiraz?k=kiraz&p=2 failed",
                "GET <URL> failed",
            ),
            (
                "cannot open /srv/kiraz/app/x.pdf now",
                "cannot open <PATH> now",
            ),
            ("C:\\kiraz\\x is locked", "<PATH> is locked"),
            (
                "kiraz and [kiraz] 12 times",
                "<SECRET> and [<SECRET>] <NUM> times",
            ),
        ] {
            let pattern = plain.mask(message).replace("kiraz", secrets::PLACEHOLDER);
            assert_eq!(pattern, expected);
            let hidden = message.replace("kiraz", secrets::PLACEHOLDER);
            assert_eq!(hiding.mask(&hidden), expected);
        }
        assert!(matches!(hiding.mask("no value"), Cow::Borrowed(_)));
    }

    #[test]
    fn a_word_cut_in_two_is_not_in_a_safe_report() {
        let masker = Masker {
            safe: true,
            ..Masker::default()
        };
        // `userhunter2`, of which the limit has left `user`
        let cut = |length: usize| {
            let text = "order ".repeat(length / 6) + &" ".repeat(length % 6);
            format!("{} user", &text[..length - 5])
        };
        for limit in [DAMAGED_LIMIT, MESSAGE_LIMIT] {
            for length in limit - 3..=limit {
                let message = cut(length);
                assert_eq!(message.len(), length);
                let masked = masker.mask(&message);
                assert!(masked.starts_with("order order "));
                assert!(!masked.contains("user"), "{length}");
            }
            assert!(masker.mask(&cut(limit - 4)).ends_with(" user"));
            assert_eq!(masker.mask(&"user.".repeat(limit)[..limit]), "<*>");
        }
    }

    #[test]
    fn no_sign_is_skipped() {
        const PIECES: [&str; 16] = [
            ":", "/", "\\", "(View: ", "(", "@", "-", ".", "1", "23", "a", " ", "ş", "=", "::",
            "abcd",
        ];
        // All texts of up to four pieces, then longer ones
        let mut texts = vec![String::new()];
        let mut start = 0;
        for _ in 0..4 {
            let end = texts.len();
            for i in start..end {
                for piece in PIECES {
                    texts.push(format!("{}{piece}", texts[i]));
                }
            }
            start = end;
        }
        let mut seed = 20_261_228_u64;
        for _ in 0..50_000 {
            let mut text = String::new();
            for _ in 0..12 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                text.push_str(PIECES[(seed >> 60) as usize]);
            }
            texts.push(text);
        }
        for text in &texts {
            assert_eq!(signs(text), signs_of_every_byte(text), "{text:?}");
        }
    }
}
