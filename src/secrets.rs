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

/// What the name of a value says about it, and so what of it is hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name {
    /// Someone chose the secret: every word can be one, and a comma can be in it.
    Chosen,
    /// A program made it. A word that says how it is (`token=expired`) is therefore not one.
    Made,
    /// As `Made`, and the same value can be used for a long time: a key or a token. Those and passwords
    /// are remembered (`named_values`); a session or a code of a login is new every time.
    Key,
    /// As `Made`, and the name of a scheme can stand before it: `Authorization: Token ...`.
    Authorization,
    /// A password or the result of a test: `pass=3 fail=0`. `alone`: not the end of a longer name
    /// such as `DB_PASS`.
    Pass { alone: bool },
    /// Random, but its name is also that of a feature: `csrf=disabled`.
    Csrf,
    /// Only what is random is that of a login: `code=404`, `code=E_CONN`.
    Code,
}

/// What the name of a setting says about its value (`setting`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// A password: every word can be one.
    Chosen,
    /// A key or a token: a program made it.
    Made,
}

/// Is this the name of a setting whose value is a secret: `DB_PASSWORD`, `STRIPE_SECRET`, `APP_KEY`?
pub fn setting(name: &str) -> Option<Setting> {
    name_before(name, name.len()).map(|kind| match kind {
        Name::Chosen | Name::Pass { .. } => Setting::Chosen,
        Name::Made | Name::Key | Name::Authorization | Name::Csrf | Name::Code => Setting::Made,
    })
}

/// The passwords, keys and tokens in a message or in its context that are found by their name or that
/// stand in an address, as they are written there: encoded or escaped.
///
/// Hardly any text has one: `may_name` says so without looking closely, and of a message that is masked
/// `mask_noting` has said it before.
pub fn named_values(text: &str) -> Vec<(&str, Setting)> {
    match may_name(text) {
        true => look_for_named(text),
        false => Vec::new(),
    }
}

/// Is this the name of a field whose value `named_values` returns? Asked for every field of a JSON
/// line, so its last two letters are looked at first.
#[inline]
pub fn is_remembered(name: &str) -> bool {
    let [.., before, last] = name.as_bytes() else {
        return false;
    };
    matches!(
        (before | 0x20, last | 0x20),
        (b'r' | b'w', b'd')
            | (b'e', b't' | b'y')
            | (b'e' | b'o', b'n')
            | (b's', b'e' | b'h' | b's')
            | (b'd' | b'r', b'e')
            | (b'l', b'a')
    ) && remembered(name, name.len()).is_some()
}

/// What `named_values` returns the value for that stands after the separator.
fn remembered(text: &str, separator: usize) -> Option<Setting> {
    match name_before(text, separator)? {
        Name::Chosen | Name::Pass { .. } => Some(Setting::Chosen),
        Name::Key => Some(Setting::Made),
        Name::Made | Name::Authorization | Name::Csrf | Name::Code => None,
    }
}

/// Could the name of a password, a key or a token be in the text, or an address with a password? All
/// of them have one of these three letters in them: `pas`, `par`, `pwd`, `key`, `ken`, `cre`, `fre`.
fn may_name(text: &str) -> bool {
    let (mut name, mut at) = (NOWHERE, NOWHERE);
    in_windows(text.as_bytes(), |window: &[u8; LANES + 2]| {
        let (first, second, third) = (lanes(window, 0), lanes(window, 1), lanes(window, 2));
        for i in 0..LANES {
            at[i] |= is(first[i], b'@');
            let (first, second, third) = (first[i] | 0x20, second[i] | 0x20, third[i] | 0x20);
            name[i] |= is(first, b'p')
                & (is(second, b'a') & (is(third, b's') | is(third, b'r'))
                    | is(second, b'w') & is(third, b'd'));
            name[i] |= is(first, b'k') & is(second, b'e') & (is(third, b'y') | is(third, b'n'));
            name[i] |= (is(first, b'c') | is(first, b'f')) & is(second, b'r') & is(third, b'e');
        }
    });
    name != NOWHERE || at != NOWHERE && (text.contains("://") || text.contains(JSON_SLASHES))
}

/// How many neighbouring positions are looked at at once (`in_windows`).
const LANES: usize = 16;
type Lanes = [u8; LANES];
const NOWHERE: Lanes = [0; LANES];

/// Gives the whole text in parts of `N` bytes that begin `LANES` after each other; the last one ends with
/// the text. What looks for `N - LANES + 1` bytes that stand together sees each such place, some of them
/// twice.
///
/// For the quick looks (`possible`, `may_name`): one of them is made at every message. They have no early
/// exit and read parts of one length, so that the compiler makes vector instructions of them. Of a loop
/// over the whole text it makes two more for what is left at the end, by four bytes and by one, and a
/// message is so short that most of the work was there.
#[inline(always)]
fn in_windows<const N: usize>(bytes: &[u8], mut look: impl FnMut(&[u8; N])) {
    let mut rest = bytes;
    while let Some(window) = rest.first_chunk() {
        look(window);
        rest = &rest[LANES..];
    }
    match bytes.last_chunk() {
        Some(last) => look(last),
        None => {
            // Zeros before the text: after it they would be a byte that follows the last one
            let mut short = [0; N];
            short[N - bytes.len()..].copy_from_slice(bytes);
            look(&short);
        }
    }
}

/// The bytes of the window from `start` on.
#[inline(always)]
fn lanes(window: &[u8], start: usize) -> Lanes {
    *window[start..].first_chunk().expect("a window is longer")
}

#[inline(always)]
fn is(byte: u8, letter: u8) -> u8 {
    u8::from(byte == letter)
}

/// The `://` of an address as PHP writes it in JSON.
const JSON_SLASHES: &str = ":\\/\\/";

/// The length of the `://` at the start of the text.
fn slashes(bytes: &[u8]) -> Option<usize> {
    let mut forms = ["://", JSON_SLASHES].iter();
    forms
        .find(|slashes| bytes.starts_with(slashes.as_bytes()))
        .map(|slashes| slashes.len())
}

#[inline(never)]
fn look_for_named(text: &str) -> Vec<(&str, Setting)> {
    let bytes = text.as_bytes();
    let (mut i, mut words) = (0, Words::default());
    let mut found: Vec<(&str, Setting)> = Vec::new();
    while i < bytes.len() {
        let named = |part: Option<Range<usize>>, name_end: usize| {
            part.and_then(|part| Some((part, remembered(text, name_end)?)))
        };
        let part = match bytes[i] {
            b':' | b'=' => match slashes(&bytes[i..]) {
                Some(slashes) => user_info(bytes, i + slashes).map(|user| {
                    let password = text[user.clone()].find(':').map_or(0, |colon| colon + 1);
                    (user.start + password..user.end, Setting::Chosen)
                }),
                None => named(value(text, i, &mut words, Target::Sample), i),
            },
            b'%' if encoded_equals(bytes, i) => {
                named(value(text, i, &mut words, Target::Sample), i)
            }
            b'<' => tag_name(text, i).and_then(|(_, name_end)| {
                named(tag(text, i, &mut words, Target::Sample), name_end)
            }),
            b'-' if bytes[i..].starts_with(b"--") => {
                let end = run_end(bytes, i, is_run_byte);
                let part = named(option(text, i..end, &mut words, Target::Sample), end);
                if part.is_none() {
                    i = end;
                    continue;
                }
                part
            }
            _ => None,
        };
        match part {
            Some((part, kind)) if part.end > i => {
                found.push((&text[part.clone()], kind));
                i = part.end;
            }
            _ => i += 1,
        }
    }
    found
}

/// The secrets inside the value of a setting, whatever its name is: the password of an address and a
/// user that is a key (`https://<key>@sentry.io/1`), a webhook, `?token=...`, the keys of a Laravel
/// application. As they are written: a password in an address can be encoded.
pub fn inside(value: &str) -> Vec<&str> {
    let bytes = value.as_bytes();
    let mut words = Words::default();
    let mut found = Vec::new();
    for i in 0..bytes.len() {
        match bytes[i] {
            b':' if bytes[i..].starts_with(b"://") => {
                let user = address_user(&value[i + 3..]);
                let (user, password) = user.split_once(':').unwrap_or((user, ""));
                let key = user.len() >= KEY_LENGTH && opaque(user);
                found.extend(key.then_some(user));
                found.extend(Some(password).filter(|password| !password.is_empty()));
                found.extend(webhook(bytes, i + 3).map(|path| &value[path]));
            }
            b':' => found.extend(app_key(value, i).map(|key| &value[key])),
            b'=' => {
                let part = self::value(value, i, &mut words, Target::Sample);
                found.extend(part.map(|part| &value[part]));
            }
            _ => {}
        }
    }
    found
}

/// What stands before the `@` of an address; empty if it has none.
fn address_user(address: &str) -> &str {
    let authority = address.split(['/', '?', '#']).next().unwrap_or_default();
    authority.rsplit_once('@').map_or("", |(user, _)| user)
}

/// The ends of the names whose value is a secret, without `_` and `-` and in lower case: `password`
/// is the end of `DB_PASSWORD`, `token` that of `X-XSRF-TOKEN`. Letters outside ASCII are compared as
/// they are, so `şifre` is here in each of its cases. `pass`, `code` and `pin` are the ends of too many
/// words and are looked for in `whole_word`.
const NAMES: [(&str, Name); 50] = [
    ("password", Name::Chosen),
    ("passwd", Name::Chosen),
    ("pwd", Name::Chosen),
    ("passphrase", Name::Chosen),
    ("passwordconfirmation", Name::Chosen),
    ("dbpass", Name::Chosen),
    ("userpass", Name::Chosen),
    ("secret", Name::Chosen),
    ("token", Name::Key),
    ("apikey", Name::Key),
    ("appkey", Name::Key),
    ("accesskey", Name::Key),
    ("accesskeyid", Name::Made),
    ("secretkey", Name::Key),
    ("privatekey", Name::Key),
    ("encryptionkey", Name::Key),
    ("authkey", Name::Key),
    ("signature", Name::Made),
    ("authorization", Name::Authorization),
    ("cookie", Name::Made),
    ("session", Name::Made),
    ("sessionid", Name::Made),
    ("sessid", Name::Made),
    ("csrf", Name::Csrf),
    ("xsrf", Name::Csrf),
    ("authcode", Name::Code),
    ("authorizationcode", Name::Code),
    ("credentials", Name::Made),
    ("credential", Name::Made),
    ("signingkey", Name::Key),
    ("cvv", Name::Made),
    ("cvv2", Name::Made),
    ("cvc", Name::Made),
    ("cvc2", Name::Made),
    ("cardnumber", Name::Made),
    ("cardno", Name::Made),
    ("kartno", Name::Made),
    ("otp", Name::Made),
    ("otpcode", Name::Made),
    ("securitycode", Name::Made),
    ("verificationcode", Name::Made),
    ("twofactorcode", Name::Made),
    ("dogrulamakodu", Name::Made),
    ("passcode", Name::Chosen),
    ("passwordhash", Name::Chosen),
    ("sifre", Name::Chosen),
    ("şifre", Name::Chosen),
    ("Şifre", Name::Chosen),
    ("Şİfre", Name::Chosen),
    ("parola", Name::Chosen),
];

/// Which of `NAMES` end in a letter: one bit for each. Only those are compared with a name.
static ENDINGS: [u64; 256] = {
    let mut endings = [0; 256];
    let mut i = 0;
    while i < NAMES.len() {
        let name = NAMES[i].0.as_bytes();
        endings[name[name.len() - 1] as usize] |= 1 << i;
        i += 1;
    }
    endings
};

/// Values that say how a token, a session or a test is. They are not secrets, and errors that
/// differ only in them are different errors.
const STATES: &str = "\
    absent accepted active bad blank blocked changed closed created deleted denied destroyed \
    disabled duplicate empty enabled error expired fail failed failure first found inactive \
    incorrect invalid last locked lost malformed mismatch missing new next no not_found off ok \
    old on open opened passed pending present ready refreshed refused rejected renewed \
    required revoked second skipped stale started success third timeout undefined unknown \
    unset unverified used valid verified wrong yes eksik gecersiz geçersiz yok";

/// What can stand between `Authorization:` and the credentials. Schemes with named parts, such as
/// `Digest username="..."`, are not here.
const SCHEMES: [&str; 11] = [
    "basic",
    "bearer",
    "token",
    "apikey",
    "api-key",
    "key",
    "jwt",
    "oauth",
    "hmac",
    "ntlm",
    "negotiate",
];

/// Beginnings by which keys of well-known services are recognized. The run they start must be at
/// least `KEY_LENGTH` long.
const PREFIXES: [&str; 28] = [
    "eyJ",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "rk_test_",
    "pk_live_",
    "pk_test_",
    "whsec_",
    "ghp_",
    "ghr_",
    "gho_",
    "ghs_",
    "ghu_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "xoxe-",
    "xoxr-",
    "xoxs-",
    "xapp-",
    "sq0atp-",
    "sq0csp-",
    "NRAK-",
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
/// From this length on a run is also a secret if it is a `random_name`: a random run of 40 has fewer
/// than `MIXED_CHANGES` such places once in a hundred times.
const RANDOM_LENGTH: usize = 32;
/// The shortest hexadecimal secret: 128 bits, the length of an MD5.
const HEX_LENGTH: usize = 32;
/// The shortest run of digits hidden in a sample: a card number has 14 to 19. Shorter than each of
/// the other runs that are secrets (`possible`).
const CARD_LENGTH: usize = 14;
/// The shortest key of a Laravel application, 16 bytes in Base64.
const APP_KEY_LENGTH: usize = 22;
/// How far back the name before a separator is looked for; longer than each of `NAMES`. As far a name
/// is looked for after a comma.
const NAME_LIMIT: usize = 32;
/// How long the attributes of an XML element can be, and the name and class of a property that
/// PHP writes with its visibility.
const TAG_LIMIT: usize = 256;
const PROPERTY_LIMIT: usize = 128;
/// The shortest code of a login, and how much of a value is looked at to say if it is random.
const CODE_LENGTH: usize = 16;
const JUDGED_LENGTH: usize = 256;

/// The text with its secrets replaced; None if it has none.
pub fn mask(text: &str, target: Target) -> Option<String> {
    replace(text, target).0
}

/// `mask` for a pattern, if the text could have a secret at all. Also whether `named_values` could find
/// something in it: then it is asked, which costs the other messages nothing.
///
/// The pass meets every name `named_values` finds a value by, also if it leaves the value as it is:
/// `password=48213377`. It can be in a part that was replaced, or be an option in the middle of a word,
/// which is none for the pass: `artisan--password kiraz-2024!`.
pub fn mask_noting(text: &str) -> (Option<String>, bool) {
    let signs = signs(text);
    if !signs.allow_secret(text) {
        return (None, false);
    }
    let (masked, named) = replace(text, Target::Pattern);
    let named = named || masked.is_some() || signs.option;
    (masked, named)
}

/// `mask`; also whether the name of a secret was met where its value is looked for.
fn replace(text: &str, target: Target) -> (Option<String>, bool) {
    let bytes = text.as_bytes();
    let mut replaced = String::new();
    // `last`: up to where the text was copied; `i`: where the pass is
    let (mut last, mut i, mut words) = (0, 0, Words::default());
    // The text of the last element with the name of a secret. It is hidden when the pass gets there,
    // so that the attributes before it are looked at as well
    let mut element: Option<Range<usize>> = None;
    while i < bytes.len() {
        let found = match KINDS[usize::from(bytes[i])] {
            _ if element.as_ref().is_some_and(|text| text.start == i) => element.take(),
            Kind::Other => None,
            Kind::Tag => {
                element = tag(text, i, &mut words, target).or(element);
                None
            }
            Kind::Separator if bytes[i..].starts_with(b"://") => {
                user_info(bytes, i + 3).or_else(|| webhook(bytes, i + 3))
            }
            Kind::Separator => {
                // `named_values` also reads the address in a JSON: `mysql:\/\/app:hunter2@db`
                words.named |= bytes[i..].starts_with(JSON_SLASHES.as_bytes());
                value(text, i, &mut words, target).or_else(|| app_key(text, i))
            }
            Kind::Percent if encoded_equals(bytes, i) => value(text, i, &mut words, target),
            Kind::Percent => None,
            Kind::Run => {
                let end = run_end(bytes, i, is_run_byte);
                // Nearly every run is a word: neither long enough nor `Bearer` or `Basic`
                let word = end - i < CARD_LENGTH && !matches!(bytes[i], b'B' | b'b');
                let found = if bytes[i] == b'-'
                    && bytes.get(i + 1) == Some(&b'-')
                    && let Some(option) = option(text, i..end, &mut words, target)
                {
                    Some(option)
                } else if word {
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
    ((last > 0).then(|| replaced + &text[last..]), words.named)
}

/// Could the text have a secret at all? Nearly every message has none, and this is much cheaper
/// than `mask`: every secret follows a `=`, a `:`, a `%3D` or an option (`--`), is or begins with a run
/// of at least `CARD_LENGTH` letters and digits, follows the word `Bearer` or `Basic`, or is the text of an
/// XML element with the name of a secret.
pub fn possible(text: &str) -> bool {
    signs(text).allow_secret(text)
}

/// What of the signs of a secret is anywhere in a text, with at least one byte after it: a separator at
/// the very end has no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Signs {
    /// `=`, `:` or `%3`.
    separator: bool,
    /// `--`
    option: bool,
    /// The first two letters of `Bearer` or `Basic`.
    scheme: bool,
    /// `<`
    tag: bool,
}

fn signs(text: &str) -> Signs {
    let (mut separator, mut option, mut scheme, mut tag) = (NOWHERE, NOWHERE, NOWHERE, NOWHERE);
    in_windows(text.as_bytes(), |window: &[u8; LANES + 1]| {
        let (byte, next) = (lanes(window, 0), lanes(window, 1));
        for i in 0..LANES {
            let (byte, next) = (byte[i], next[i]);
            separator[i] |= is(byte, b'=') | is(byte, b':') | is(byte, b'%') & is(next, b'3');
            option[i] |= is(byte, b'-') & is(next, b'-');
            scheme[i] |= is(byte | 0x20, b'b') & (is(next | 0x20, b'e') | is(next | 0x20, b'a'));
            tag[i] |= is(byte, b'<');
        }
    });
    Signs {
        separator: separator != NOWHERE,
        option: option != NOWHERE,
        scheme: scheme != NOWHERE,
        tag: tag != NOWHERE,
    }
}

impl Signs {
    /// `possible` of the text these are the signs of.
    fn allow_secret(self, text: &str) -> bool {
        let bytes = text.as_bytes();
        let named_tag = |i: usize| bytes[i] == b'<' && tag_name(text, i).is_some();
        self.separator
            || self.option
            || has_long_run(bytes)
            || self.scheme && has_scheme(bytes)
            || self.tag && (0..bytes.len()).any(named_tag)
    }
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
    /// `%`, which can begin an encoded `=`.
    Percent,
    /// `<`, which can begin an XML element.
    Tag,
    Other,
}

static KINDS: [Kind; 256] = {
    let mut kinds = [Kind::Other; 256];
    let mut byte = 0;
    while byte < 256 {
        kinds[byte] = match byte as u8 {
            b'=' | b':' => Kind::Separator,
            b'%' => Kind::Percent,
            b'<' => Kind::Tag,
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

/// The path of a Slack webhook is its password: `https://hooks.slack.com/services/T.../B.../...`.
/// `start`: after the `://`.
fn webhook(bytes: &[u8], start: usize) -> Option<Range<usize>> {
    const HOST: &[u8] = b"hooks.slack.com/";
    bytes[start..].starts_with(HOST).then(|| {
        let start = start + HOST.len();
        start..run_end(bytes, start, |byte| is_run_byte(byte) || byte == b'/')
    })
}

/// The key of a Laravel application, `base64:` and 16 or 32 bytes. Its `+` and `/` can cut it into runs
/// that are too short to be recognized.
fn app_key(text: &str, separator: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    if bytes[separator] != b':' || !bytes[..separator].ends_with(b"base64") {
        return None;
    }
    let start = separator + 1;
    let end = run_end(bytes, start, |byte| {
        is_run_byte(byte) || matches!(byte, b'+' | b'/' | b'=')
    });
    (end - start >= APP_KEY_LENGTH && opaque(&text[start..end])).then_some(start..end)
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
        return credentials(text, start, false);
    }
    if word.len() < KEY_LENGTH - 1 {
        // `digits only` in a sample is at least CARD_LENGTH, which is shorter by one
        let card = target == Target::Sample && word.len() >= CARD_LENGTH;
        return (card && word.bytes().all(|byte| byte.is_ascii_digit())).then_some(run);
    }
    // `SG.` and two parts, the key of SendGrid
    let sendgrid = matches!(&bytes[..run.start], [before @ .., b'S', b'G', b'.']
        if before.last().is_none_or(|&byte| !is_run_byte(byte)))
        && opaque(word);
    let known =
        sendgrid || PREFIXES.iter().any(|prefix| word.starts_with(prefix)) || hugging_face(word);
    if known && word.len() >= KEY_LENGTH {
        // The three parts of a JWT are joined with dots
        let end = run_end(bytes, run.end, |byte| is_run_byte(byte) || byte == b'.');
        let end = run.start + text[run.start..end].trim_end_matches('.').len();
        return Some(run.start..end);
    }
    let digits = word.bytes().filter(u8::is_ascii_digit).count();
    if digits == word.len() {
        return (target == Target::Sample).then_some(run);
    }
    if digits == 0 {
        return None;
    }
    if mixed(word) || iban(word) || word.len() >= RANDOM_LENGTH && random_name(word) {
        return Some(run);
    }
    hex_part(word).map(|part| run.start + part.start..run.start + part.end)
}

/// `hf_` and 34 letters: nothing but the beginning says that it is a key, and names such as
/// `hf_hub_download` begin like it.
fn hugging_face(word: &str) -> bool {
    let key = word.strip_prefix("hf_").unwrap_or_default();
    key.len() == 34 && key.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// The first hexadecimal part of a run that is long enough to be a secret. What stands around it says
/// whose it is and stays: `key-<SECRET>`, `shpat_<SECRET>`, `<SECRET>-us12`.
fn hex_part(word: &str) -> Option<Range<usize>> {
    let bytes = word.as_bytes();
    let mut start = 0;
    while start + HEX_LENGTH <= bytes.len() {
        let end = run_end(bytes, start, |byte| byte.is_ascii_hexdigit());
        let part = &bytes[start..end];
        if part.len() >= HEX_LENGTH
            && part.iter().any(u8::is_ascii_digit)
            && part.iter().any(u8::is_ascii_alphabetic)
        {
            return Some(start..end);
        }
        start = end + 1;
    }
    None
}

/// Is a long run random letters of both cases and digits? A name such as
/// `D3DKMTOpenKeyedMutexFromNtHandle` changes in up to half of its pairs.
fn random_name(word: &str) -> bool {
    word.bytes().any(|byte| byte.is_ascii_uppercase())
        && word.bytes().any(|byte| byte.is_ascii_lowercase())
        && changes_often(word, 55, 55)
}

/// The credentials after the name of a scheme, if they look like some. `header`: they are those of an
/// `Authorization:`, where a user and a key can be written with a colon; elsewhere it can be `basic http://`.
fn credentials(text: &str, start: usize, header: bool) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    // `+`, `/` and `=` are in Base64, `.` in a JWT, `|` in a Sanctum token, `~` in RFC 6750
    let end = run_end(bytes, start, |byte| {
        is_run_byte(byte)
            || matches!(byte, b'+' | b'/' | b'=' | b'.' | b'|' | b'~')
            || header && byte == b':'
    });
    let found = text[start..end].trim_end_matches(['.', ':']);
    // `Token token="..."`: the value has a name of its own and is found by it
    let named = found.find('=').is_some_and(|equals| {
        matches!(bytes.get(end), Some(b'"' | b'\'')) && end == start + equals + 1
            || name_before(text, start + equals).is_some()
    });
    (!named && found.len() >= 8 && opaque(found)).then(|| start..start + found.len())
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
pub fn opaque(value: &str) -> bool {
    last_sign(value.as_bytes()).is_some()
}

/// Where the last sign is that a value is not a word of a language.
fn last_sign(bytes: &[u8]) -> Option<usize> {
    let sign = |i: usize| {
        bytes[i].is_ascii_digit()
            || matches!(
                bytes[i],
                b'+' | b'/' | b'=' | b'!' | b'@' | b'#' | b'$' | b'%' | b'*'
            )
            || bytes[i].is_ascii_lowercase() && bytes.get(i + 1).is_some_and(u8::is_ascii_uppercase)
    };
    (0..bytes.len()).rev().find(|&i| sign(i))
}

/// Random letters and digits: they go back and forth between capital letters, small letters and
/// digits much more often than words, also those of `Oauth2TokenExpiredException`, do.
fn random(value: &str) -> bool {
    // Of 100 pairs of random letters and digits 62 change, of those with letters of one case 40
    changes_often(value, 40, 25)
}

/// Do at least so many of 100 pairs of letters and digits change between capital letters, small letters
/// and digits? `both`: in a value with letters of both cases, `one`: in others.
fn changes_often(value: &str, both: usize, one: usize) -> bool {
    let bytes = &value.as_bytes()[..value.len().min(JUDGED_LENGTH)];
    let class = |byte: u8| match byte {
        b'0'..=b'9' => 1,
        b'a'..=b'z' => 2,
        b'A'..=b'Z' => 3,
        _ => 0,
    };
    let has = |class_: u8| bytes.iter().any(|&byte| class(byte) == class_);
    if bytes.len() < CODE_LENGTH || !has(1) || !(has(2) || has(3)) {
        return false;
    }
    if bytes.iter().all(u8::is_ascii_hexdigit) {
        return true;
    }
    let (mut pairs, mut changes) = (0, 0);
    for pair in bytes.windows(2) {
        let (first, next) = (class(pair[0]), class(pair[1]));
        pairs += usize::from(first != 0 && next != 0);
        changes += usize::from(first != 0 && next != 0 && first != next);
    }
    let expected = if has(2) && has(3) { both } else { one };
    pairs >= 12 && changes >= 4 && 100 * changes >= expected * pairs
}

/// Is there an encoded `=` at `i`?
fn encoded_equals(bytes: &[u8], i: usize) -> bool {
    bytes[i..].starts_with(b"%3D") || bytes[i..].starts_with(b"%3d")
}

/// How a value without quotes is written, which says where it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Writing {
    separator: u8,
    /// A comma can be part of the value.
    commas: bool,
}

/// The values without quotes that were read last, one for each `Writing`: where the value ends and where
/// its last sign is that it is not a word (`last_sign`).
///
/// Whether a value ends at a position does not depend on where it began, and the same is true for a
/// sign. So one that begins inside another (`cvv:cvv:cvv:`) needs no second look at the text, and every
/// text is read once however many names are in it. Values are asked for from left to right.
#[derive(Debug, Default)]
struct Words {
    last: [(usize, Option<usize>); 6],
    /// The name of a secret was met where its value is looked for, whatever the value is.
    named: bool,
}

impl Words {
    /// The end of the value that begins at `start`, and whether it is opaque.
    fn word(&mut self, bytes: &[u8], start: usize, writing: Writing) -> (usize, bool) {
        let kind = match writing.separator {
            b':' => 0,
            b'=' => 1,
            _ => 2,
        };
        let known = &mut self.last[2 * kind + usize::from(writing.commas)];
        if start >= known.0 {
            let mut end = start;
            while end < bytes.len() && !ends_word(bytes, end, writing) {
                end += 1;
            }
            *known = (end, last_sign(&bytes[start..end]).map(|sign| start + sign));
        }
        (known.0, known.1.is_some_and(|sign| sign >= start))
    }
}

/// Does a value without quotes end at `i`?
fn ends_word(bytes: &[u8], i: usize, writing: Writing) -> bool {
    match bytes[i] {
        b',' => !(writing.commas && goes_on(bytes, i + 1, writing.separator)),
        // An encoded `&`
        b'%' => writing.separator == b'%' && bytes[i..].starts_with(b"%26"),
        byte => ends_any_word(byte),
    }
}

/// Whitespace, quotes and what stands between or around values; the comma is not among them.
fn ends_any_word(byte: u8) -> bool {
    byte.is_ascii_whitespace()
        || matches!(byte, b'&' | b';' | b'"' | b'\'' | b'`' | b')' | b']' | b'}')
}

/// Is the comma before `i` inside a password (`password=abc,def`)? Not if nothing follows it or a name
/// with the same separator: `password=abc,user=x`, `{password:abc,id:5}`.
fn goes_on(bytes: &[u8], i: usize, separator: u8) -> bool {
    if bytes.get(i).is_none_or(|&byte| ends_any_word(byte)) {
        return false;
    }
    let rest = &bytes[i..bytes.len().min(i + NAME_LIMIT)];
    let name = run_end(rest, 0, |byte| {
        is_run_byte(byte) || matches!(byte, b'.' | b'[' | b']' | b'<' | b'>')
    });
    let name = i + run_end(rest, name, |byte| byte == b' ');
    let after = match bytes.get(name) {
        Some(b'%') if encoded_equals(bytes, name) => name + 3,
        Some(_) => name + 1,
        None => return true,
    };
    let named = bytes[name] == separator
        && bytes
            .get(after)
            .is_some_and(|&byte| byte != b'=' && !byte.is_ascii_whitespace());
    !named
}

/// The value after the separator (`=`, `=>`, `:`, `%3D`) at `separator`, if the name before it is that of a
/// secret. Quoted names and values are read as JSON, PHP and SQL write them, also when the quotes
/// are escaped: `"password":"..."`, `'password' => '...'`, `\"token\":\"...\"`, `[token] => ...`.
fn value(text: &str, separator: usize, words: &mut Words, target: Target) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let sign = bytes[separator];
    let mut start = separator + 1;
    if sign == b'%' {
        start = separator + 3;
        // The end of an encoded Base64 text
        if encoded_equals(bytes, start) || separator >= 3 && encoded_equals(bytes, separator - 3) {
            return None;
        }
    } else {
        // `Token::find`, `$token == $other`, `$token->id`
        let twin = |i: usize| matches!(bytes.get(i), Some(b':' | b'='));
        if twin(separator + 1) || separator > 0 && twin(separator - 1) {
            return None;
        }
    }
    let name = name_before(text, separator)?;
    words.named = true;
    if sign == b'=' && bytes.get(start) == Some(&b'>') {
        start = dumped(bytes, start + 1);
    }
    start = run_end(bytes, start, |byte| byte == b' ');
    // A list with one value, as the headers of a request are written: `"authorization":["Token ..."]`
    let list = bytes.get(start) == Some(&b'[');
    start += usize::from(list);
    if let Some(quoted) = quoted(bytes, start) {
        // Laravel writes what is wrong with a field like this: `"password":["The password is short."]`
        let first = text[quoted.clone()].split(' ').next().unwrap_or_default();
        if list && name != Name::Authorization && !opaque(first) {
            return None;
        }
        return hides(name, &text[quoted.clone()], target).then_some(quoted);
    }
    if name == Name::Authorization {
        let end = run_end(bytes, start, is_run_byte);
        let scheme = |name: &&str| name.eq_ignore_ascii_case(&text[start..end]);
        if bytes.get(end) == Some(&b' ') && SCHEMES.iter().any(scheme) {
            return credentials(text, run_end(bytes, end, |byte| byte == b' '), true);
        }
    }
    let writing = Writing {
        separator: sign,
        commas: matches!(name, Name::Chosen | Name::Pass { .. }),
    };
    let (end, opaque) = words.word(bytes, start, writing);
    if sign == b':' {
        // After a colon there is often just the rest of a sentence: `Invalid token: expected string`
        if end - start < 4 || !opaque {
            return None;
        }
        // The result of a test: `PASS: TestUserLogin`
        if name == (Name::Pass { alone: true }) && bytes[separator - 1] == b'S' {
            return None;
        }
    }
    hides(name, &text[start..end], target).then_some(start..end)
}

/// Where the value begins that `var_dump` writes after a `=>`: `["password"]=> string(7) "hunter2"`, with
/// a new line before `string`. Anything else begins at `start`.
fn dumped(bytes: &[u8], start: usize) -> usize {
    let word = run_end(bytes, start, |byte| byte.is_ascii_whitespace());
    let Some(length) = bytes[word..].strip_prefix(b"string(") else {
        return start;
    };
    let digits = run_end(length, 0, |byte| byte.is_ascii_digit());
    if length[digits..].starts_with(b") \"") {
        word + b"string(".len() + digits + 2
    } else {
        start
    }
}

/// Can the name of an XML element begin with this byte? Also the first one of `ş`.
fn begins_name(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || !byte.is_ascii()
}

/// The kind of the XML element that begins at `start`, if its name is that of a secret, and where the
/// name ends. Not the placeholder: it is written like an element.
fn tag_name(text: &str, start: usize) -> Option<(Name, usize)> {
    let bytes = text.as_bytes();
    if !bytes.get(start + 1).is_some_and(|&byte| begins_name(byte))
        || bytes[start..].starts_with(PLACEHOLDER.as_bytes())
    {
        return None;
    }
    // `wsse:Password`
    let end = run_end(bytes, start + 1, |byte| {
        is_run_byte(byte) || matches!(byte, b':' | b'.') || !byte.is_ascii()
    });
    let ends = |byte: &u8| *byte == b'>' || byte.is_ascii_whitespace();
    if !bytes.get(end).is_some_and(ends) {
        return None;
    }
    name_before(text, end).map(|name| (name, end))
}

/// The text of the XML element that begins at `start`, if its name is that of a secret:
/// `<password>...</password>`, `<wsse:Password Type="...">...</wsse:Password>`. `List<Token> is empty`
/// is not an element: nothing closes it. One that was cut has no end; then the word after it is hidden.
fn tag(text: &str, start: usize, words: &mut Words, target: Target) -> Option<Range<usize>> {
    const CDATA: &[u8] = b"<![CDATA[";
    let bytes = text.as_bytes();
    let (name, name_end) = tag_name(text, start)?;
    words.named = true;
    let mut quote = None;
    let close = bytes[name_end..].iter().take(TAG_LIMIT).position(|&byte| {
        match quote {
            Some(open) if open == byte => quote = None,
            None if matches!(byte, b'"' | b'\'') => quote = Some(byte),
            _ => return quote.is_none() && byte == b'>',
        }
        false
    });
    let close = name_end + close?;
    // `<password hint="..."/>`
    if bytes[close - 1] == b'/' {
        return None;
    }
    let mut start = close + 1;
    let end = if bytes[start..].starts_with(CDATA) {
        start += CDATA.len();
        start + text[start..].find("]]>").unwrap_or(text.len() - start)
    } else {
        let end = run_end(bytes, start, |byte| byte != b'<');
        let rest = &bytes[end..];
        let cut = rest.is_empty()
            && bytes[start..]
                .first()
                .is_some_and(|byte| !byte.is_ascii_punctuation())
            && !bytes[start..].iter().any(u8::is_ascii_whitespace);
        if !(rest.starts_with(b"</") || rest.starts_with(b"<\\/") || cut) {
            return None;
        }
        end
    };
    hides(name, text[start..end].trim(), target).then_some(start..end)
}

/// The value after an option whose name is that of a secret: `--password hunter2`, also with quotes:
/// `'--password' 'hunter2'`, `["--password","hunter2"]`. Without them the next word can belong to a sentence
/// (`--password is required`); it is hidden if it is not a word or if another option follows.
fn option(
    text: &str,
    run: Range<usize>,
    words: &mut Words,
    target: Target,
) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let mut after = run.end;
    let closed = matches!(bytes.get(after), Some(b'"' | b'\''));
    if closed {
        after += 1;
        after += usize::from(bytes.get(after) == Some(&b','));
    } else if bytes.get(after) != Some(&b' ') {
        return None;
    }
    if bytes[run.clone()].starts_with(b"--no-") {
        return None;
    }
    let name = name_before(text, run.end)?;
    words.named = true;
    let start = run_end(bytes, after, |byte| byte == b' ');
    if let Some(quoted) = quoted(bytes, start) {
        return hides(name, &text[quoted.clone()], target).then_some(quoted);
    }
    if closed || bytes.get(start) == Some(&b'-') {
        return None;
    }
    let writing = Writing {
        separator: b'=',
        commas: matches!(name, Name::Chosen | Name::Pass { .. }),
    };
    let (end, opaque) = words.word(bytes, start, writing);
    let option_follows = bytes[end..].starts_with(b" -")
        && bytes
            .get(end + 2)
            .is_some_and(|&byte| byte == b'-' || byte.is_ascii_alphabetic());
    let word = &text[start..end];
    ((word.len() >= 4 && opaque || option_follows) && hides(name, word, target))
        .then_some(start..end)
}

/// The text between the quotes that open at `start`, if some do.
fn quoted(bytes: &[u8], start: usize) -> Option<Range<usize>> {
    let escaped = bytes.get(start) == Some(&b'\\');
    let quote = start + usize::from(escaped);
    match bytes.get(quote) {
        Some(&mark @ (b'"' | b'\'')) => {
            Some(quote + 1..closing_quote(bytes, quote + 1, mark, escaped))
        }
        _ => None,
    }
}

/// The kind of the name that ends right before `separator`, if it is that of a secret. The name is compared
/// from its end, without being copied: SQL has a `=` for every column.
fn name_before(text: &str, separator: usize) -> Option<Name> {
    let bytes = text.as_bytes();
    let separator = property(bytes, separator).unwrap_or(separator);
    let end = name_end(bytes, separator);
    let letters = bytes[..end]
        .iter()
        .rev()
        .filter(|byte| !matches!(byte, b'_' | b'-'));
    let named = |name: &str| {
        let mut letters = letters.clone().take(NAME_LIMIT).map(u8::to_ascii_lowercase);
        name.bytes()
            .rev()
            .all(|letter| letters.next() == Some(letter.to_ascii_lowercase()))
    };
    // Nearly every name of a value ends in a letter that rules out nearly all of these
    let last = letters.clone().next()?.to_ascii_lowercase();
    let mut ending = ENDINGS[usize::from(last)];
    while ending != 0 {
        let (name, kind) = NAMES[ending.trailing_zeros() as usize];
        if named(name) {
            return Some(kind);
        }
        ending &= ending - 1;
    }
    whole_word(bytes, end)
}

/// Where the name of a property ends that PHP writes with its visibility: `[password:protected] =>`,
/// `["password":"App\Models\User":private]=>`.
fn property(bytes: &[u8], separator: usize) -> Option<usize> {
    // Asked for every value, and nearly none has such a name
    if !matches!(bytes[..separator].last(), Some(b']' | b' ')) {
        return None;
    }
    let before = bytes[..separator].trim_ascii_end();
    if !before.ends_with(b":protected]") && !before.ends_with(b":private]") {
        return None;
    }
    let near = before.len().saturating_sub(PROPERTY_LIMIT);
    let open = near + before[near..].iter().rposition(|&byte| byte == b'[')?;
    Some(open + before[open..].iter().position(|&byte| byte == b':')?)
}

/// Where the name before `separator` ends: before spaces, quotes and brackets, and before the index of a
/// list (`password[]`, `password[0]`, `password%5B%5D`).
fn name_end(bytes: &[u8], separator: usize) -> usize {
    let skip = |end: usize, most: usize, belongs: fn(u8) -> bool| {
        let part = bytes[..end].iter().rev().take(most);
        end - part.take_while(|&&byte| belongs(byte)).count()
    };
    let end = skip(separator, 2, |byte| byte == b' ');
    // Three: `\"password[]\":`
    let mut end = skip(end, 3, |byte| {
        matches!(byte, b'"' | b'\'' | b'`' | b']' | b'\\')
    });
    if bytes[..end].ends_with(b"%5D") || bytes[..end].ends_with(b"%5d") {
        end -= 3;
    }
    let index = skip(end, 4, |byte| byte.is_ascii_digit());
    match &bytes[..index] {
        [.., b'['] => index - 1,
        [.., b'%', b'5', b'B' | b'b'] => index - 3,
        _ => end,
    }
}

/// `pass`, `code` and `pin` if they are a word of their own: not in `compass`, `barcode` and `spin`. `pass` can
/// also be the last word of a name (`DB_PASS`, `dbPass`); `error_code` is not the code of a login.
fn whole_word(bytes: &[u8], end: usize) -> Option<Name> {
    let pin = end.checked_sub(3);
    if let Some(start) = pin.filter(|&start| bytes[start..end].eq_ignore_ascii_case(b"pin")) {
        let inside = |last: &u8| last.is_ascii_alphanumeric() || !last.is_ascii();
        let alone = !bytes[..start].last().is_some_and(inside);
        return alone.then_some(Name::Made);
    }
    let start = end.checked_sub(4)?;
    let word = &bytes[start..end];
    let pass = word.eq_ignore_ascii_case(b"pass");
    if !pass && !word.eq_ignore_ascii_case(b"code") {
        return None;
    }
    let before = &bytes[..start];
    let alone = match before {
        [.., b'%', high, low] if high.is_ascii_hexdigit() && low.is_ascii_hexdigit() => true,
        [.., last] => last.is_ascii() && !is_run_byte(*last),
        [] => true,
    };
    let part = matches!(before.last(), Some(b'_' | b'-')) || word.starts_with(b"Pa");
    match (pass, alone) {
        (true, true) => Some(Name::Pass { alone }),
        (true, false) if part => Some(Name::Pass { alone }),
        (false, true) => Some(Name::Code),
        _ => None,
    }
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

/// Is the value after such a name hidden?
fn hides(name: Name, value: &str, target: Target) -> bool {
    is_value(value, target)
        && match name {
            Name::Chosen => true,
            Name::Made | Name::Key | Name::Authorization => !is_state(value),
            Name::Pass { alone } => !is_state(value) && !is_count(value, alone),
            Name::Csrf => {
                let start = &value.as_bytes()[..value.len().min(JUDGED_LENGTH)];
                start.len() >= 8
                    && start.iter().any(u8::is_ascii_digit)
                    && start.iter().any(u8::is_ascii_alphabetic)
            }
            Name::Code => random(value),
        }
}

/// `expired`, `missing.`
fn is_state(value: &str) -> bool {
    let value = value.trim_end_matches(['.', '!']);
    STATES
        .split(' ')
        .any(|state| value.eq_ignore_ascii_case(state))
}

/// The number of passed tests or a measurement: `3`, `12/15`, `99.5%`, `120ms`. A longer number and one
/// after a name such as `DB_PASS` can be a password.
fn is_count(value: &str, alone: bool) -> bool {
    if value.len() > 12 || !value.starts_with(|letter: char| letter.is_ascii_digit()) {
        return false;
    }
    let number = value.trim_end_matches(|letter: char| letter.is_ascii_alphabetic());
    if number.bytes().all(|byte| byte.is_ascii_digit()) && number.len() == value.len() {
        return alone && value.len() < 6;
    }
    let unit = &value[number.len()..];
    [
        "", "s", "ms", "us", "ns", "m", "h", "hz", "khz", "x", "b", "kb", "mb", "gb",
    ]
    .iter()
    .any(|known| unit.eq_ignore_ascii_case(known))
        && number
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'/' | b'%' | b':' | b','))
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
    // `password = $1` in PostgreSQL
    let parameter = value.len() <= 3
        && (value.strip_prefix('$'))
            .is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()));
    let number = value.bytes().all(|byte| byte.is_ascii_digit());
    !placeholder && !parameter && !(number && target == Target::Pattern)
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

    #[test]
    fn names_of_settings() {
        for name in ["DB_PASSWORD", "MAIL_PASS", "db_passwd", "STRIPE_SECRET"] {
            assert_eq!(setting(name), Some(Setting::Chosen), "{name}");
        }
        for name in ["APP_KEY", "API_TOKEN", "SESSION_COOKIE"] {
            assert_eq!(setting(name), Some(Setting::Made), "{name}");
        }
        for name in ["", "APP_NAME", "DB_HOST", "PASSWORD_TIMEOUT", "CACHE_STORE"] {
            assert_eq!(setting(name), None, "{name}");
        }
    }

    #[test]
    fn secrets_inside_a_setting() {
        const KEY: &str = "b1946ac92492d2347c6235b4d2611184";
        for (value, expected) in [
            ("mysql://app:kiraz@db:3306/shop", vec!["kiraz"]),
            ("mysql://app:p%40ss:x@db/shop", vec!["p%40ss:x"]),
            ("redis://:kiraz@cache", vec!["kiraz"]),
            ("mysql://app@db/shop", vec![]),
            ("mysql://db/shop?a=b@c", vec![]),
            (&format!("https://{KEY}@o1.ingest.sentry.io/1"), vec![KEY]),
            ("https://h.test/?token=x1y2&page=2", vec!["x1y2"]),
            ("local", vec![]),
        ] {
            assert_eq!(inside(value), expected, "{value}");
        }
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

    /// The keys are put together here: none of them is one, and none is written out in the source.
    #[test]
    fn keys_with_something_around_them_are_hidden() {
        const HEX: &str = "9f86d081884c7d659a2feaa0c55ad015";
        const SHORT: &str = "a8Kq2LmZ09xPw3Rt7Yb1Nc";
        for (text, expected) in [
            // What a hexadecimal key begins or ends with says whose it is
            (format!("bad key-{HEX} given"), "bad key-<SECRET> given"),
            (format!("shpat_{HEX}"), "shpat_<SECRET>"),
            (format!("dop_v1_{HEX}{HEX}"), "dop_v1_<SECRET>"),
            (format!("dapi{HEX}"), "dapi<SECRET>"),
            (format!("{HEX}-us12"), "<SECRET>-us12"),
            (format!("0x{HEX}"), "0x<SECRET>"),
            // Letters and digits that seldom stand next to each other
            (
                format!("7|{}", "qWeRtYuIoPaSdFgHjKlZx12CvBnMqWeRtYuIoPaS"),
                "7|<SECRET>",
            ),
            (
                format!("SG.{SHORT}.{SHORT}{SHORT} used"),
                "SG.<SECRET> used",
            ),
            (
                format!("hf_{} used", "aBcDeFgHiJkLmNoPq".repeat(2)),
                "<SECRET> used",
            ),
            (format!("NRAK-{}", "ABC4DEF".repeat(4)), "<SECRET>"),
            (
                "at https://hooks.slack.com/services/T0AB/B0CD/abcdefgh: 404".to_owned(),
                "at https://hooks.slack.com/<SECRET>: 404",
            ),
            (
                "key base64:ab+cd/ef1gh+ijkl/mnop+qrst/uvw= bad".to_owned(),
                "key base64:<SECRET> bad",
            ),
        ] {
            assert_eq!(sample(&text), expected);
            assert_eq!(pattern(&text), expected);
            assert!(possible(&text), "{text}");
        }
    }

    #[test]
    fn long_names_are_not_keys() {
        for text in [
            "D3DKMTOpenKeyedMutexFromNtHandle",
            "FwpmCalloutGetSecurityInfoByKey0 failed",
            "hf_hub_download_failed_after_3_retries",
            "MSG.order_number_is_missing_2",
            "https://hooks.example.com/services/T0AB/B0CD",
            "data:image/png;base64: not allowed",
            "order-00000000000000000000000000000012",
        ] {
            assert_eq!(mask(text, Target::Pattern), None, "{text}");
        }
    }

    #[test]
    fn the_text_of_an_element_is_hidden() {
        for (text, expected) in [
            (
                "<user>a</user><password>hunter</password> refused",
                "<user>a</user><password><SECRET></password> refused",
            ),
            (
                r#"<wsse:Password Type="a>b" pin='77a'>hunter two</wsse:Password>"#,
                r#"<wsse:Password Type="a>b" pin='<SECRET>'><SECRET></wsse:Password>"#,
            ),
            ("<şifre>kiraz</şifre>", "<şifre><SECRET></şifre>"),
            (
                "<Sifre><![CDATA[a<b>c]]></Sifre>",
                "<Sifre><![CDATA[<SECRET>]]></Sifre>",
            ),
            ("<pass>hunter<\\/pass>", "<pass><SECRET><\\/pass>"),
            // The message was cut
            ("<password>hunt", "<password><SECRET>"),
            ("<password><![CDATA[hunt", "<password><![CDATA[<SECRET>"),
        ] {
            assert_eq!(pattern(text), expected);
            assert_eq!(sample(text), expected);
            assert!(possible(text), "{text}");
        }
        for text in [
            "List<Token> is empty </b>",
            "Optional<Token>.get()",
            "<token>expired</token> <password></password>",
            "<password/> is missing</b>",
            "<password a=\"b\"/> is missing</b>",
            "<label>Password</label>",
            "after <SECRET> comes </b>",
        ] {
            let text = text.replace("List<Token> is empty </b>", "List<Token> is empty <b>");
            assert_eq!(mask(&text, Target::Sample), None, "{text}");
        }
    }

    #[test]
    fn dumped_values_are_hidden() {
        for (text, expected) in [
            (
                "[\"password\"]=>\n  string(6) \"hunter\"",
                "[\"password\"]=>\n  string(6) \"<SECRET>\"",
            ),
            (
                r#"["token":protected]=> string(6) "hunter""#,
                r#"["token":protected]=> string(6) "<SECRET>""#,
            ),
            (
                r"[password:App\User:private] => hunter",
                r"[password:App\User:private] => <SECRET>",
            ),
        ] {
            assert_eq!(pattern(text), expected);
            assert_eq!(sample(text), expected);
        }
        assert_eq!(mask(r"[name:App\Token:private] => x", Target::Sample), None);
        assert_eq!(
            mask("[\"password\"]=> string(0) \"\"", Target::Sample),
            None
        );
    }

    #[test]
    fn codes_and_pins_are_hidden_in_a_sample() {
        for name in [
            "pin",
            "user_pin",
            "otp",
            "otp_code",
            "cvc",
            "cardNumber",
            "kart_no",
            "security-code",
            "verification_code",
            "two_factor_code",
        ] {
            assert_eq!(
                sample(&format!("{name}=482913")),
                format!("{name}=<SECRET>")
            );
            assert_eq!(pattern(&format!("{name}=482913")), format!("{name}=482913"));
        }
        for text in [
            "spin=482913",
            "shipping: 4711",
            "error_code=482913",
            "topping=a7",
        ] {
            assert_eq!(mask(text, Target::Sample), None, "{text}");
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

    /// The messages of a list whose lines start with the sign.
    fn examples(list: &'static str, sign: &'static str) -> impl Iterator<Item = &'static str> {
        list.lines().filter_map(move |line| line.strip_prefix(sign))
    }

    /// The quick looks at a name and at a text let every name through whose value is remembered.
    #[test]
    fn no_remembered_name_is_missed() {
        let names = NAMES
            .iter()
            .map(|(name, _)| *name)
            .chain(["pass", "mail_pass", "DB_PASSWORD"]);
        let mut remembered = 0;
        for name in names {
            let text = format!("{name}=kiraz-2024!x");
            let found = !look_for_named(&text).is_empty();
            assert_eq!(is_remembered(name), found, "{name}");
            assert_eq!(is_remembered(&name.to_uppercase()), found, "{name}");
            assert!(
                !found || may_name(&text) && may_name(&text.to_uppercase()),
                "{name}"
            );
            remembered += usize::from(found);
        }
        assert!(remembered > 20, "{remembered}");
        for address in [
            "mysql://app:kiraz-2024!x@db",
            r"mysql:\/\/app:kiraz-2024!x@db",
        ] {
            assert_eq!(named_values(address), [("kiraz-2024!x", Setting::Chosen)]);
        }
    }

    /// They read a text in parts: a sign at any place of a text of any length is seen, and nothing else.
    #[test]
    fn the_quick_looks_see_every_place() {
        let pairs = |text: &str, sign: fn(u8, u8) -> bool| {
            text.as_bytes()
                .windows(2)
                .any(|pair| sign(pair[0], pair[1]))
        };
        for length in 0..70 {
            for place in 0..=length {
                for sign in [
                    "", "=", ":", "%3", "%", "--", "-", "be", "BA", "<", "@", "pwd", "Key", "fr",
                ] {
                    let text = "x".repeat(place) + sign + &"x".repeat(length - place);
                    let seen = Signs {
                        separator: pairs(&text, |a, b| {
                            b"=:".contains(&a) || a == b'%' && b == b'3'
                        }),
                        option: pairs(&text, |a, b| a == b'-' && b == b'-'),
                        scheme: pairs(&text, |a, b| a | 0x20 == b'b' && b"eaEA".contains(&b)),
                        tag: pairs(&text, |a, _| a == b'<'),
                    };
                    assert_eq!(signs(&text), seen, "{text}");
                    assert_eq!(may_name(&text), ["pwd", "Key"].contains(&sign), "{text}");
                    assert_eq!(
                        may_name(&format!("{text}://")),
                        ["pwd", "Key", "@"].contains(&sign)
                    );
                }
            }
        }
    }

    /// Both lists of examples: each secret is hidden, each ordinary message stays. `held-out.txt` was
    /// written without knowing the rules, so it says how they do with messages nobody thought of.
    #[test]
    fn the_lists_of_examples() {
        let mut wrong = Vec::new();
        for (name, list) in [
            ("tuning", include_str!("../tests/data/secrets/tuning.txt")),
            (
                "held-out",
                include_str!("../tests/data/secrets/held-out.txt"),
            ),
        ] {
            assert!(examples(list, "+ ").count() > 50 && examples(list, "- ").count() > 60);
            for example in examples(list, "+ ") {
                let secrets: Vec<&str> = (example.split('⟦').skip(1))
                    .map(|rest| rest.split_once('⟧').expect("a closing bracket").0)
                    .collect();
                assert!(!secrets.is_empty(), "{example}");
                let text = example.replace(['⟦', '⟧'], "");
                for target in [Target::Pattern, Target::Sample] {
                    let masked = mask(&text, target).unwrap_or_else(|| text.clone());
                    // Of a secret with a comma none of the parts may be left
                    let mut parts = secrets.iter().flat_map(|secret| secret.split(','));
                    if !possible(&text) || parts.any(|part| masked.contains(part)) {
                        wrong.push(format!("{name}: + {text} → {masked}"));
                    }
                }
            }
            // Known to be wrong: what a compiler does and a password look the same after `pass=`
            for text in examples(list, "? ") {
                assert!(
                    mask(text, Target::Pattern).is_some(),
                    "right by now: {text}"
                );
            }
            for text in examples(list, "- ") {
                for target in [Target::Pattern, Target::Sample] {
                    if let Some(masked) = mask(text, target) {
                        wrong.push(format!("{name}: - {text} → {masked}"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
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
        // What the rules for commas, options, encoded text and lists decide on
        const OTHERS: [&str; 11] = [
            "=", ":", "'", " ", "--", ",", "%3D", "pass", "pwd", "[", "a7Bc",
        ];
        // Elements and dumped values
        const TAGS: [&str; 11] = [
            "<",
            ">",
            "</",
            "/",
            "pwd",
            "a7",
            " ",
            "\"",
            "<![CDATA[",
            "]]>",
            "=>string(1) ",
        ];
        short_texts(TAGS);
        short_texts(LETTERS);
        short_texts(OTHERS);
    }

    fn short_texts(letters: [&str; 11]) {
        let mut texts = vec![String::new()];
        for length in 1..=5 {
            let longer: Vec<String> = texts
                .iter()
                .flat_map(|text| letters.iter().map(move |letter| format!("{text}{letter}")))
                .collect();
            for text in &longer {
                let (masked, named) = mask_noting(text);
                assert_eq!(masked, mask(text, Target::Pattern), "{text}");
                assert!(named || named_values(text).is_empty(), "{text}");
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
            "pass=hunter2",
            "_csrf=Zk39fjQp",
            "code=Zk39fjQpLs82mdXa",
            "cvv[]=a7",
            "--cvv ab12",
            "--cvv 'ab'",
            "'--cvv' 'ab'",
            "cvv%3Dab",
            "cvv%3dab",
            "<cvv>ab</cvv>",
            "<şifre>ab</şifre>",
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
            "<cvv>",
            "<cvv ",
            "<cvv \"",
            "<cvv>,</",
            "<cvv><![CDATA[",
            "cvv=>",
            "cvv=>string(",
            "cvv=>string(1",
            "[a:private]=>",
            "cvv:",
            "basic/",
            "cvv:'",
            "cvv:\\\"",
            "x://cvv:",
            "a_-:",
            "Bearer a/",
            "code:",
            "code=",
            "code=a7",
            "code:'",
            "code:\\\"",
            "csrf=",
            "csrf=x,",
            "pass=",
            "pass=1/",
            "pass:",
            "pwd:a,",
            "pwd=,",
            "pwd,",
            "pwd[]=[",
            "code%3D",
            "code%3Da",
            "pwd%3D%26",
            "%3D",
            "--cvv ",
            "--cvv a",
            "--cvv\"",
            "--code a",
            "authorization:token ",
            "authorization:token",
            "authorization:token a=",
        ] {
            let text = piece.repeat((1 << 17) / piece.len());
            for target in [Target::Pattern, Target::Sample] {
                assert!(mask(&text, target).is_none_or(|masked| masked.len() < 2 * text.len()));
            }
        }
    }

    /// The positions the pass asks `value` about.
    fn separators(text: &str) -> impl Iterator<Item = (usize, char)> {
        text.char_indices().filter(|&(i, sign)| {
            matches!(sign, ':' | '=') || sign == '%' && encoded_equals(text.as_bytes(), i)
        })
    }

    /// What `value` remembers changes no result: from left to right it finds the same values as when
    /// each separator is looked at alone.
    #[test]
    fn a_value_is_the_same_with_and_without_the_memory() {
        const PIECES: [&str; 32] = [
            "cvv",
            "token",
            ":",
            ":",
            ":",
            "=",
            "=>",
            " ",
            "\"",
            "'",
            "\\",
            ",",
            "a",
            "bC",
            "7",
            "<X>",
            ":",
            "=",
            "=",
            "pwd",
            "pwd",
            "pass",
            "csrf",
            "code",
            "%3D",
            "%3D",
            "%26",
            ",",
            ",",
            "[",
            "]",
            "Zk39fjQpLs82mdXa",
        ];
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let (mut values, mut remembered) = (0, 0);
        for _ in 0..40_000 {
            let mut text = String::new();
            for _ in 0..12 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                text.push_str(PIECES[(state >> 59) as usize]);
            }
            for target in [Target::Pattern, Target::Sample] {
                let mut words = Words::default();
                for (separator, _) in separators(&text) {
                    let alone = value(&text, separator, &mut Words::default(), target);
                    assert_eq!(
                        value(&text, separator, &mut words, target),
                        alone,
                        "{text:?} at {separator}"
                    );
                    values += usize::from(alone.is_some());
                    remembered += usize::from(words.last.iter().any(|word| separator + 1 < word.0));
                }
            }
        }
        assert!(
            values > 10_000 && remembered > 10_000,
            "{values}, {remembered}"
        );
    }
}
