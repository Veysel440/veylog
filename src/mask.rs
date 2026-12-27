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
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::semantic;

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

/// Applied after `RULES` and the IPv6 addresses.
static IPV4: Rule = Rule {
    sign: IP,
    pattern: LazyLock::new(|| compile(r"(?-u:\b)(?:[0-9]{1,3}\.){3}[0-9]{1,3}(?-u:\b)")),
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
    for (i, &byte) in bytes.iter().enumerate() {
        // The byte before, if there is one
        let before = i.checked_sub(1).map(|i| bytes[i]);
        match byte {
            b'0'..=b'9' => found |= NUMBER,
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
            if (start > 0 && self.is_word(start - 1)) || self.is_word(end) {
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

/// Does the path go on after the extension: a folder separator or a letter that could be part of
/// the extension. The ASCII letters and digits of the extension were already consumed by the
/// pattern.
fn path_continues(letter: char) -> bool {
    matches!(letter, '/' | '\\' | '_') || letter.is_alphanumeric()
}

/// Replaces the variable parts of the message with placeholders.
///
/// If no rule matches, the message is not copied; it is returned as it is, borrowed
/// (`Cow::Borrowed`).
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
pub fn mask_semantic(message: &str, detect: semantic::Detect) -> Cow<'_, str> {
    let signs = signs(message);
    let result = apply(Cow::Borrowed(message), signs);
    // Without a digit there is neither a number nor a semantic code to keep
    if signs & NUMBER == 0 {
        return result;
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
        return result;
    }
    let mut replaced = String::with_capacity(text.len() + 2 * NUMBER_PLACEHOLDER.len());
    let mut codes = codes.iter().peekable();
    let mut last = 0;
    for number in numbers {
        replaced.push_str(&text[last..number.start]);
        while codes
            .next_if(|code| code.span.end <= number.start)
            .is_some()
        {}
        if codes.peek().is_some_and(|code| code.span == number) {
            replaced.push_str(&text[number.clone()]);
        } else {
            replaced.push_str(NUMBER_PLACEHOLDER);
        }
        last = number.end;
    }
    replaced.push_str(&text[last..]);
    Cow::Owned(replaced)
}

/// Applies the rules in order; the ones whose sign is not among `signs` are skipped.
fn apply(mut result: Cow<'_, str>, signs: u16) -> Cow<'_, str> {
    for rule in RULES.iter().filter(|rule| signs & rule.sign != 0) {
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
    result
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

    /// Masking without its two shortcuts: every rule runs on every message, and the numbers are
    /// found with the regular expression `Numbers` stands for.
    fn mask_slowly(message: &str) -> String {
        static NUMBERS: LazyLock<Regex> =
            LazyLock::new(|| compile(r"(?-u:\b)[0-9]+(?:\.[0-9]+)*(?-u:\b)"));
        let result = apply(Cow::Borrowed(message), u16::MAX);
        NUMBERS
            .replace_all(&result, NUMBER_PLACEHOLDER)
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
}
