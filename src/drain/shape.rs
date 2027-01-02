//! The shape of a token: does it come from code (a class name, a constant, an identifier, an
//! event name, a quoted key) or is it an ordinary word?

use crate::mask::is_method;

/// Is there at least one digit in it? "120ms", "a1b2", "S3" → yes; "<NUM>", "login" → no.
pub(super) fn has_digit(token: &str) -> bool {
    token.bytes().any(|byte| byte.is_ascii_digit())
}

/// The length of the placeholder `text` starts with (`<NUM>`, `<ORDER_ID>`), if it does: what
/// masking, or a rule of the user, put in place of a value.
fn placeholder_len(text: &str) -> Option<usize> {
    let name = text.strip_prefix('<')?;
    let len = name
        .bytes()
        .take_while(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || *byte == b'_')
        .count();
    (len > 0 && name.as_bytes().get(len) == Some(&b'>')).then_some(len + 2)
}

/// Is there a letter outside of the placeholders? `user=<NUM>` yes; `<NUM>`, `<IP>:<NUM>`, `=`
/// no. A token without one says nothing about which event the message is.
pub fn has_word(token: &str) -> bool {
    let mut rest = token;
    while let Some(c) = rest.chars().next() {
        if let Some(len) = placeholder_len(rest) {
            rest = &rest[len..];
            continue;
        }
        if c.is_alphabetic() {
            return true;
        }
        rest = &rest[c.len_utf8()..];
    }
    false
}

/// Is a part of the token a placeholder? `user=<NUM>`, `<IP>:<NUM>`
pub(super) fn has_placeholder(token: &str) -> bool {
    token
        .match_indices('<')
        .any(|(at, _)| placeholder_len(&token[at..]).is_some())
}

/// The HTTP method the token is, without the quotes and brackets around it: `"GET` → `GET`.
///
/// The methods are a closed set, and what a request does depends on them: two messages with
/// different methods are different events, however alike the rest is (`similarity::compare`).
pub(super) fn http_method(token: &str) -> Option<&str> {
    // The longest with a few characters around it; most tokens stop here
    if token.len() > 12 || !token.bytes().any(|byte| byte == b'T' || byte == b'D') {
        return None;
    }
    let name = token
        .trim_start_matches(['"', '\'', '`', '[', '('])
        .trim_end_matches(['"', '\'', '`', ']', ')', ':', ',']);
    is_method(name).then_some(name)
}

/// The quotes a command line, or a part of it, is written in.
const QUOTES: [char; 3] = ['"', '\'', '`'];

/// The name of the command, if token `i` of the message is where one stands: after Laravel's console
/// program, or as the program that the scheduler ran.
///
/// ```text
/// Scheduled command ['<PATH>' 'artisan' stock:sync] failed with exit code [<NUM>].  →  stock:sync
/// Scheduled command [backup.sh] failed with exit code [<NUM>].                      →  backup.sh
/// php artisan queue:work --once                                                     →  queue:work
/// ```
///
/// The commands of an application are a closed set, and which one failed is the event: two messages
/// with different commands never merge, as with the HTTP methods (`similarity::compare`).
pub(super) fn command_name<'a>(tokens: &[&'a str], i: usize) -> Option<&'a str> {
    // PHP that runs `artisan` is not the command: its path differs from server to server
    let scheduled = i == 2
        && tokens[..2] == ["Scheduled", "command"]
        && tokens[2].starts_with('[')
        && !(tokens.len() > 3 && is_artisan(tokens, 3));
    (scheduled || i > 0 && is_artisan(tokens, i - 1)).then(|| name_in(tokens[i]))
}

/// The name of a command without the quotes and brackets around it: `stock:sync]` → `stock:sync`.
/// Empty for an option (`--once`): it names nothing.
pub(super) fn name_in(token: &str) -> &str {
    match token_core(token).trim_matches(QUOTES) {
        option if option.starts_with('-') => "",
        name => name,
    }
}

/// Is token `i` Laravel's console program, and not the English word? It is in quotes, as Laravel
/// writes it (`'artisan'`), in a folder (`/srv/shop/artisan`), or after PHP (`php artisan`).
fn is_artisan(tokens: &[&str], i: usize) -> bool {
    let token = tokens[i].trim_start_matches(['(', '[']);
    let program = token.trim_matches(QUOTES);
    match program.strip_suffix("artisan") {
        Some("") if token.starts_with(QUOTES) && token.ends_with(QUOTES) => true,
        Some("") => i > 0 && is_php(tokens[i - 1]),
        Some(folder) => folder.ends_with(['/', '\\']),
        None => false,
    }
}

/// `php`, `"/usr/bin/php`, `php8.<NUM>`; a masked path may be PHP.
fn is_php(token: &str) -> bool {
    let program = token.trim_start_matches(['(', '[']).trim_matches(QUOTES);
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    name.starts_with("php") || program == "<PATH>"
}

/// The shape of a token: is it a value that comes from code, or an ordinary word?
///
/// Ordinary words (`Payment`, `received`) consist only of letters. The values that come from code
/// (a class name, a constant, an identifier, an event name, a quoted key) have a recognizable
/// shape, and the fixed part of a message has no such token: if two messages differ only in two
/// code-like values of the same shape, that position is categorical. Short uppercase words (`GET`,
/// `OK`, `WARNING`) are cautiously counted as ordinary words: `GET /api` and `POST /api` are
/// different events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    /// A namespaced PHP class name: `App\Jobs\SendInvoice`, `\App\Models\Product`, JSON-escaped
    /// `App\\Jobs\\X`
    Class,
    /// An uppercase constant with at least one underscore: `ORDER_CREATED`
    Constant,
    /// camelCase or PascalCase (`SendInvoice`), snake_case (`send_invoice`), a PHP variable
    /// (`$product`)
    Identifier,
    /// A name split by dots or colons: `payment.failed`, `rates:update`, `example.test`
    Dotted,
    /// A single word wrapped in single or double quotes: `'price'`, `"dsn"`. SQL's backtick-quoted
    /// table and column names (`` `products` ``) do not count: if two queries differ by their
    /// table, they are different queries.
    Quoted,
    /// A JSON object written without spaces, a single token: `{"order_id":<NUM>,"user_id":<NUM>}`.
    /// Only with `Settings::structured_context` (Faz 02B, policy P04): such a token is a payload,
    /// a variable as a whole, whatever its keys; two of them differ like two values.
    JsonObject,
    /// An ordinary word made only of letters: `Payment`, `received`, `GET`
    Word,
    /// Everything else: placeholders (`<NUM>`), punctuation, tokens that mix letters and digits
    /// (`oauth2`), member calls (`X::handle()`)
    Other,
}

impl Shape {
    /// Is it a value that comes from code? Ordinary words and unclear tokens are not.
    pub(super) fn is_code(self) -> bool {
        !matches!(self, Shape::Word | Shape::Other)
    }
}

/// The token with the parts that come from the sentence stripped: the opening brackets at the
/// start (`([{`) and the closing brackets and punctuation at the end (`)]},;:.`) are not part of
/// the token. `[App\Jobs\X]` → `App\Jobs\X`, `(Ayşe,` → `Ayşe`. If nothing is left after
/// stripping (`,`), the token itself. A bracket that was opened in the token is part of it:
/// `handle(),` → `handle()`.
pub(super) fn token_core(token: &str) -> &str {
    let mut stripped = token.trim_start_matches(['(', '[', '{']);
    // Counted once, at the first closing bracket, and kept up to date from then on
    let mut brackets: Option<Brackets> = None;
    while let Some(&last) = stripped.as_bytes().last()
        && matches!(last, b')' | b']' | b'}' | b',' | b';' | b':' | b'.')
    {
        let value = &stripped[..stripped.len() - 1];
        if matches!(last, b')' | b']' | b'}') {
            let brackets = match &mut brackets {
                Some(brackets) => {
                    brackets.remove(last);
                    brackets
                }
                None => brackets.insert(Brackets::of(value.as_bytes())),
            };
            if brackets.opened(last) {
                break;
            }
        }
        stripped = value;
    }
    if stripped.is_empty() { token } else { stripped }
}

/// How many of each bracket and quote a text has. The text can grow or shrink by a byte without
/// being read again: whoever strips a token from its end would otherwise count the whole token
/// for every bracket, and a token of 64 KB of brackets would take a second.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Brackets([u32; 9]);

impl Brackets {
    pub(super) fn of(text: &[u8]) -> Brackets {
        let mut brackets = Brackets::default();
        for &byte in text {
            brackets.add(byte);
        }
        brackets
    }

    fn place(byte: u8) -> Option<usize> {
        // `opened` relies on a closing bracket being right after its opening one
        b"()[]{}\"'`".iter().position(|&one| one == byte)
    }

    /// The text got this byte.
    pub(super) fn add(&mut self, byte: u8) {
        if let Some(place) = Self::place(byte) {
            self.0[place] += 1;
        }
    }

    /// The text lost this byte, which was in it.
    fn remove(&mut self, byte: u8) {
        if let Some(place) = Self::place(byte) {
            self.0[place] -= 1;
        }
    }

    /// Was the bracket or the quote that `closer` closes opened in the text and not closed there?
    pub(super) fn opened(&self, closer: u8) -> bool {
        match (closer, Self::place(closer)) {
            (b')' | b']' | b'}', Some(place)) => self.0[place - 1] > self.0[place],
            (b'"' | b'\'' | b'`', Some(place)) => self.0[place] % 2 == 1,
            _ => false,
        }
    }
}

/// The shape of the token (`token_shape`); with `json_objects`, a JSON object written without
/// spaces is `Shape::JsonObject` (`is_json_object`).
pub(super) fn shape_of(token: &str, json_objects: bool) -> Shape {
    if json_objects && is_json_object(token) {
        Shape::JsonObject
    } else {
        token_shape(token)
    }
}

/// The longest token looked at as a JSON object, in bytes: a longer one is not one
/// (`is_json_object` reads every byte, once).
const JSON_OBJECT_MAX_LEN: usize = 8 * 1024;

/// The deepest nesting of objects and arrays in a token looked at as a JSON object.
const JSON_OBJECT_MAX_DEPTH: usize = 32;

/// Is the token a JSON object written without spaces, as masking leaves it? It starts with `{`,
/// ends with the `}` that closes it, has at least one key (`"key":`), closes every object and
/// array in order outside of strings, and its strings end and have only valid escapes. The values
/// are not checked any further: masking has put placeholders (`<NUM>`) where numbers were, so the
/// token is no longer strict JSON. Duplicate keys do not matter here. Longer than
/// `JSON_OBJECT_MAX_LEN` or deeper than `JSON_OBJECT_MAX_DEPTH`: not a JSON object, the token
/// keeps its ordinary shape.
pub(super) fn is_json_object(token: &str) -> bool {
    let bytes = token.as_bytes();
    if bytes.len() < 2
        || bytes.len() > JSON_OBJECT_MAX_LEN
        || bytes[0] != b'{'
        || bytes[bytes.len() - 1] != b'}'
    {
        return false;
    }
    let mut closers: Vec<u8> = Vec::new();
    let mut has_key = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => {
                if closers.len() == JSON_OBJECT_MAX_DEPTH {
                    return false;
                }
                closers.push(if bytes[i] == b'{' { b'}' } else { b']' });
            }
            b'}' | b']' => {
                if closers.pop() != Some(bytes[i]) {
                    return false;
                }
                // The first object closes only at the end
                if closers.is_empty() && i != bytes.len() - 1 {
                    return false;
                }
            }
            b'"' => {
                // A string: up to its closing quote
                i += 1;
                loop {
                    match bytes.get(i) {
                        None => return false,
                        Some(b'"') => break,
                        Some(b'\\') => match bytes.get(i + 1) {
                            Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => i += 2,
                            Some(b'u')
                                if bytes
                                    .get(i + 2..i + 6)
                                    .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit)) =>
                            {
                                i += 6
                            }
                            _ => return false,
                        },
                        Some(_) => i += 1,
                    }
                }
                if bytes.get(i + 1) == Some(&b':') {
                    has_key = true;
                }
            }
            _ => {}
        }
        i += 1;
    }
    closers.is_empty() && has_key
}

/// The shape of the token, looked at with the brackets and punctuation that come from the
/// sentence stripped (`token_core`): `[App\Jobs\X]` is a class name, `ORDER_CREATED:` a constant.
pub(super) fn token_shape(token: &str) -> Shape {
    let stripped = token_core(token);
    if let Some(inner) = quoted_inner(stripped) {
        // If there is no quote inside the quotes, it is a single quoted word
        return if !inner.is_empty() && !inner.contains(['\'', '"']) {
            Shape::Quoted
        } else {
            Shape::Other
        };
    }
    // A quote stuck to the token can come from the sentence: `'Ali` and `Veli'` are a quoted value
    // of two words
    let stripped = stripped
        .trim_start_matches(['\'', '"'])
        .trim_end_matches(['\'', '"']);
    if stripped.is_empty() {
        return Shape::Other;
    }
    if stripped.contains('\\') {
        return if is_class_name(stripped) {
            Shape::Class
        } else {
            Shape::Other
        };
    }
    if let Some(name) = stripped.strip_prefix('$') {
        return if is_identifier(name) {
            Shape::Identifier
        } else {
            Shape::Other
        };
    }
    if stripped.chars().all(char::is_alphabetic) {
        return if is_camel_case(stripped) {
            Shape::Identifier
        } else {
            Shape::Word
        };
    }
    if is_identifier(stripped) {
        // Letters and digits with at least one underscore (without an underscore it would have
        // counted as an ordinary word above, or would have a digit)
        return if stripped.contains('_') {
            if stripped
                .chars()
                .filter(|c| c.is_alphabetic())
                .all(char::is_uppercase)
            {
                Shape::Constant
            } else {
                Shape::Identifier
            }
        } else if is_camel_case(stripped) {
            Shape::Identifier
        } else {
            Shape::Other
        };
    }
    if stripped.contains(['.', ':']) {
        let mut parts = stripped.split(['.', ':']);
        if parts.all(is_identifier) {
            return Shape::Dotted;
        }
    }
    Shape::Other
}

/// If the token starts and ends with the same quote (`'` or `"`), what is inside the quotes.
fn quoted_inner(token: &str) -> Option<&str> {
    let first = token.chars().next()?;
    if !matches!(first, '\'' | '"') || token.len() < 2 || !token.ends_with(first) {
        return None;
    }
    Some(&token[1..token.len() - 1])
}

/// Is it a name made of letters, digits and underscores, with at least one letter?
fn is_identifier(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        && name.chars().any(char::is_alphabetic)
}

/// Does an uppercase letter come right after a lowercase letter? `SendInvoice`, `rateLimit` yes;
/// `Payment`, `SQLSTATE` no.
fn is_camel_case(name: &str) -> bool {
    name.chars()
        .zip(name.chars().skip(1))
        .any(|(previous, next)| previous.is_lowercase() && next.is_uppercase())
}

/// At least two ASCII identifiers separated by backslashes (by two backslashes in JSON)? There can
/// be a backslash at the start. `App\Jobs\X` yes; `resources\views\x.blade.php` (with an
/// extension, a path) and `App\Jobs\X::handle()` no.
fn is_class_name(name: &str) -> bool {
    let parts: Vec<&str> = name
        .strip_prefix('\\')
        .unwrap_or(name)
        .split('\\')
        .filter(|part| !part.is_empty())
        .collect();
    parts.len() >= 2
        && parts.iter().all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

#[cfg(test)]
mod json_object_tests {
    use super::*;

    #[test]
    fn json_objects_written_without_spaces() {
        assert!(is_json_object(r#"{"order_id":<NUM>,"user_id":<NUM>}"#));
        assert!(is_json_object(
            r#"{"order_id":<NUM>,"user_id":<NUM>,"coupon":"YAZ10"}"#
        ));
        // Nested objects and arrays, escaped quotes, a \u escape, duplicate keys
        assert!(is_json_object(r#"{"a":{"b":[1,{"c":null}]},"d":[]}"#));
        assert!(is_json_object(r#"{"msg":"say \"hi\" \\ \/ \n","u":"ç"}"#));
        assert!(is_json_object(r#"{"a":1,"a":2}"#));
        assert!(is_json_object(r#"{"brace":"} inside {"}"#));
    }

    #[test]
    fn what_is_not_a_json_object() {
        for token in [
            "{}",
            "{,}",
            r#"{"a"}"#,
            "[1,2]",
            r#"["a":1]"#,
            r#"{"a":1}}"#,
            r#"{"a":1}{"b":2}"#,
            r#"{"a":1"#,
            r#"{"a":[1}"#,
            r#"{"a":"unterminated}"#,
            r#"{"a":"bad \x escape"}"#,
            r#"{"a":"short \u12"}"#,
            r#"{"a":"end \"#,
            "{name}",
            "{",
            "}",
            "",
            "Order",
        ] {
            assert!(!is_json_object(token), "{token}");
        }
    }

    #[test]
    fn json_object_limits() {
        let deep = |n: usize| format!(r#"{{"a":{}1{}}}"#, "[".repeat(n), "]".repeat(n));
        assert!(is_json_object(&deep(JSON_OBJECT_MAX_DEPTH - 1)));
        assert!(!is_json_object(&deep(JSON_OBJECT_MAX_DEPTH)));
        let long = |n: usize| format!(r#"{{"a":"{}"}}"#, "x".repeat(n - 8));
        assert_eq!(long(JSON_OBJECT_MAX_LEN).len(), JSON_OBJECT_MAX_LEN);
        assert!(is_json_object(&long(JSON_OBJECT_MAX_LEN)));
        assert!(!is_json_object(&long(JSON_OBJECT_MAX_LEN + 1)));
        // Ten thousand levels are rejected without recursion
        assert!(!is_json_object(&deep(10_000)));
    }

    #[test]
    fn json_objects_have_their_shape_only_with_the_setting() {
        let token = r#"{"order_id":<NUM>}"#;
        assert_eq!(shape_of(token, true), Shape::JsonObject);
        assert_eq!(shape_of(token, false), token_shape(token));
        assert!(Shape::JsonObject.is_code());
        assert_eq!(shape_of("received", true), Shape::Word);
    }
}
