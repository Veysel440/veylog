//! Rejecting duplicate keys in JSON objects (Faz 01.1, H06).
//!
//! `serde_json::Value` keeps the last of two equal keys and says nothing: a record with
//! `group_id` twice is read as if it had one. This module walks the JSON text once, following the
//! grammar of RFC 8259, and reports the first object that has a key twice. Keys are compared
//! after unescaping, so `"group_id"` and `"group\u005fid"` are the same key; equal keys in
//! different objects are fine. Strings are read as strings, so JSON-like text inside a string
//! value is never taken for a key.
//!
//! It only checks keys: the value is still parsed by serde_json, which also rejects what this
//! scanner would let through. No dependency: std only.

use std::collections::BTreeSet;

/// Nesting deeper than this is rejected instead of overflowing the stack.
const MAX_DEPTH: usize = 128;

/// Checks that no object in `text` has a key twice. `Err` names the key and its path.
pub fn check(text: &str) -> Result<(), String> {
    let mut scanner = Scanner {
        bytes: text.as_bytes(),
        at: 0,
    };
    scanner.whitespace();
    scanner.value("$", 0)?;
    scanner.whitespace();
    if scanner.at != scanner.bytes.len() {
        return Err(scanner.error("trailing characters"));
    }
    Ok(())
}

struct Scanner<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Scanner<'_> {
    /// A syntax error. Worded like serde_json's ("invalid JSON: …"), so that callers and their
    /// tests read the same message whichever of the two finds the problem first.
    fn error(&self, what: &str) -> String {
        format!("invalid JSON: {what} at byte {}", self.at)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        if self.peek() == Some(byte) {
            self.at += 1;
            Ok(())
        } else {
            Err(self.error(&format!("expected '{}'", byte as char)))
        }
    }

    fn value(&mut self, path: &str, depth: usize) -> Result<(), String> {
        if depth >= MAX_DEPTH {
            return Err(self.error("nesting too deep"));
        }
        match self.peek() {
            Some(b'{') => self.object(path, depth),
            Some(b'[') => self.array(path, depth),
            Some(b'"') => self.string().map(drop),
            Some(b't') => self.literal(b"true"),
            Some(b'f') => self.literal(b"false"),
            Some(b'n') => self.literal(b"null"),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(self.error("expected a value")),
        }
    }

    fn object(&mut self, path: &str, depth: usize) -> Result<(), String> {
        self.expect(b'{')?;
        self.whitespace();
        let mut keys = BTreeSet::new();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(());
        }
        loop {
            self.whitespace();
            let key = self.string()?;
            if !keys.insert(key.clone()) {
                return Err(format!("duplicate key {key:?} in object {path}"));
            }
            self.whitespace();
            self.expect(b':')?;
            self.whitespace();
            self.value(&format!("{path}.{key}"), depth + 1)?;
            self.whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(());
                }
                _ => return Err(self.error("expected ',' or '}'")),
            }
        }
    }

    fn array(&mut self, path: &str, depth: usize) -> Result<(), String> {
        self.expect(b'[')?;
        self.whitespace();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(());
        }
        let mut index = 0;
        loop {
            self.whitespace();
            self.value(&format!("{path}[{index}]"), depth + 1)?;
            self.whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    return Ok(());
                }
                _ => return Err(self.error("expected ',' or ']'")),
            }
            index += 1;
        }
    }

    fn literal(&mut self, word: &[u8]) -> Result<(), String> {
        if self.bytes[self.at..].starts_with(word) {
            self.at += word.len();
            Ok(())
        } else {
            Err(self.error("invalid literal"))
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        self.at - start
    }

    fn number(&mut self) -> Result<(), String> {
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        match self.peek() {
            Some(b'0') => self.at += 1,
            Some(b'1'..=b'9') => {
                self.digits();
            }
            _ => return Err(self.error("invalid number")),
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            if self.digits() == 0 {
                return Err(self.error("invalid number"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if self.digits() == 0 {
                return Err(self.error("invalid number"));
            }
        }
        Ok(())
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let digits = self
            .bytes
            .get(self.at..self.at + 4)
            .and_then(|d| std::str::from_utf8(d).ok())
            .filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| self.error("invalid \\u escape"))?;
        self.at += 4;
        Ok(u32::from_str_radix(digits, 16).expect("four hex digits"))
    }

    /// Reads a string and returns it unescaped.
    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let start = self.at;
            while let Some(b) = self.peek() {
                if b == b'"' || b == b'\\' || b < 0x20 {
                    break;
                }
                self.at += 1;
            }
            // The text is a &str, so whole runs of bytes between escapes are valid UTF-8
            out.push_str(std::str::from_utf8(&self.bytes[start..self.at]).expect("UTF-8 input"));
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.at += 1;
                    let escaped = self
                        .peek()
                        .ok_or_else(|| self.error("unterminated escape"))?;
                    self.at += 1;
                    match escaped {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let high = self.hex4()?;
                            let code = if (0xD800..0xDC00).contains(&high) {
                                // A high surrogate must be followed by a low one
                                if !self.bytes[self.at..].starts_with(b"\\u") {
                                    return Err(self.error("lone surrogate"));
                                }
                                self.at += 2;
                                let low = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&low) {
                                    return Err(self.error("lone surrogate"));
                                }
                                0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)
                            } else {
                                high
                            };
                            out.push(
                                char::from_u32(code).ok_or_else(|| self.error("lone surrogate"))?,
                            );
                        }
                        _ => return Err(self.error("invalid escape")),
                    }
                }
                Some(_) => return Err(self.error("control character in a string")),
                None => return Err(self.error("unterminated string")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::check;

    fn duplicate(text: &str) -> String {
        check(text).expect_err(text)
    }

    #[test]
    fn duplicate_top_level_key() {
        let e = duplicate(r#"{"group_id":"a","message":"m","group_id":"b"}"#);
        assert!(e.contains(r#"duplicate key "group_id" in object $"#), "{e}");
    }

    #[test]
    fn duplicate_nested_key() {
        let e = duplicate(r#"{"payload":{"runs":[{"split":"a","split":"b"}]}}"#);
        assert!(
            e.contains(r#"duplicate key "split" in object $.payload.runs[0]"#),
            "{e}"
        );
    }

    #[test]
    fn escaped_equivalent_keys_are_the_same_key() {
        for text in [
            r#"{"group_id":1,"group\u005fid":2}"#,
            r#"{"\u0061":1,"a":2}"#,
            r#"{"\/x":1,"/x":2}"#,
            // A surrogate pair is the character it encodes, in both cases of hex digits
            r#"{"\ud83d\ude00":1,"😀":2}"#,
            r#"{"\uD83D\uDE00":1,"\ud83d\ude00":2}"#,
        ] {
            assert!(duplicate(text).contains("duplicate key"), "{text}");
        }
        // Different characters are different keys; a lone surrogate is invalid
        check(r#"{"\ud83d\ude00":1,"\ud83d\ude01":2}"#).unwrap();
        assert!(check(r#"{"\ud83d":1}"#).is_err());
        assert!(check(r#"{"\ude00":1}"#).is_err());
    }

    #[test]
    fn equal_keys_in_different_objects_are_fine() {
        check(r#"[{"id":1},{"id":2},{"a":{"id":3},"b":{"id":4}}]"#).unwrap();
        check(r#"{"a":{"a":{"a":1}}}"#).unwrap();
    }

    #[test]
    fn valid_nested_objects_pass() {
        check(r#" {"x": [1, -2.5e+3, 0, true, false, null, "s", {}, []], "y": {"z": "\"\\\/\b\f\n\r\té"}} "#)
            .unwrap();
    }

    #[test]
    fn json_like_text_inside_strings_is_not_a_key() {
        // The message contains `"group_id":` twice, as text
        check(r#"{"message":"{\"group_id\":1,\"group_id\":2}","group_id":"g"}"#).unwrap();
        check(r#"{"message":"a\"b","b":"\"group_id\""}"#).unwrap();
    }

    #[test]
    fn invalid_json_is_an_error_not_a_pass() {
        assert!(check("{").unwrap_err().starts_with("invalid JSON: "));
        for text in [
            "",
            "{",
            r#"{"a":1,}"#,
            r#"{"a" 1}"#,
            r#"{'a':1}"#,
            "[1,]",
            "01",
            "1.",
            "-",
            "1e",
            r#""\x""#,
            r#""\ud800""#,
            r#""\udc00""#,
            "\"a\nb\"",
            "tru",
            "{} {}",
            "nul",
        ] {
            assert!(check(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn deep_nesting_is_rejected_not_overflowed() {
        let deep = "[".repeat(100_000) + &"]".repeat(100_000);
        assert!(check(&deep).unwrap_err().contains("too deep"));
        // Not looser than serde_json: what serde_json reads (127 levels) passes, and a depth
        // serde_json refuses is refused here too
        let fine = "[".repeat(127) + &"]".repeat(127);
        check(&fine).unwrap();
        serde_json::from_str::<serde_json::Value>(&fine).unwrap();
        let over = "[".repeat(129) + &"]".repeat(129);
        assert!(check(&over).unwrap_err().contains("too deep"));
        assert!(serde_json::from_str::<serde_json::Value>(&over).is_err());
    }

    #[test]
    fn agrees_with_serde_json_on_valid_documents() {
        let docs = [
            r#"{"a":[{"b":"c"},{"b":"d"}],"e":1.5e-3,"f":null}"#,
            r#"["üış", {"k\"q":"v"}]"#,
        ];
        for doc in docs {
            check(doc).unwrap();
            serde_json::from_str::<serde_json::Value>(doc).unwrap();
        }
    }
}
