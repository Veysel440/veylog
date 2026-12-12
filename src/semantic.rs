//! Semantic codes: the numbers and short codes in a message that name *which* event happened, not
//! a value of it (experimental, Faz 02A).
//!
//! ```text
//! HTTP request returned status code 404    ┐  the same text around a different code: two
//! HTTP request returned status code 500    ┘  different events, not one event with a variable
//! ```
//!
//! Number masking (`mask`) turns every number into `<NUM>`, so the two messages above become one
//! text and one pattern. With semantic codes on (`drain::Settings::semantic_codes`), the codes
//! found here are left as they are by masking, and Drain does not let a message join a cluster
//! whose codes differ (`drain` guard).
//!
//! A code is recognized only by its context, never by its value alone: a number between 100 and
//! 599 is not an HTTP status by itself (`User 404 not found`, `port 500`, `latency 404ms`). The
//! families and their contexts:
//!
//! | Kind | Context | Valid values |
//! |---|---|---|
//! | `HttpStatus` | `status code N`, `HTTP N`, `HTTP/1.1 N`, `HTTP status N`; `status N` in a message about HTTP (`http`, `request`, `response`, `api`, `endpoint`, `webhook`, `url`); `N Not Found` and the other reason phrases | 100–599 |
//! | `SqlState` | `SQLSTATE[X]`, `SQLSTATE X`, MySQL's `ERROR 1045 (X)` | five characters `0-9A-Z`: `23000`, `HY000`, `42P01` |
//! | `DriverCode` | right after a SQLSTATE: `SQLSTATE[X]: Text: N`, `SQLSTATE[X] [N]`, `SQLSTATE[X] (N)`, `SQLSTATE[X] code N`; MySQL's `ERROR N (X)` | 1–5 digits |
//! | `CurlError` | `cURL error N`, `[curl N]`, `curl_errno N` | 1–99 |
//! | `SmtpStatus` | in a message about mail (`smtp`, `mailer`, `mail server`): `code N`, `code "N"`, `SMTP N`, `SMTP error N`, `N X.Y.Z` (with the enhanced status code, which is a `SmtpStatus` too) | 200–599 |
//!
//! A code must end at a word boundary and must not go on as a decimal (`status 404.5` is not a
//! code). When two rules find overlapping text, the rule higher in the table above the HTTP rules
//! (SMTP) wins; so `SMTP status 500` is an SMTP code and `HTTP status 500` an HTTP code.
//!
//! **No markers.** A code is kept in the masked text as it was written, and the kind is found
//! again from that text whenever it is needed. Nothing is inserted into the text, so there is no
//! marker a log line could imitate: a `<NUM>` or `<*>` written in a message is an ordinary word.
//!
//! The patterns are ASCII, like the masking rules; a context word with non-ASCII letters around
//! it still matches at the ASCII word boundary.

use std::ops::Range;
use std::sync::LazyLock;

use regex::{Regex, RegexSet};

/// The kind of a semantic code. Two codes of different kinds are never the same code, even with
/// the same value (an HTTP 500 and an SMTP 500).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CodeKind {
    HttpStatus,
    SqlState,
    DriverCode,
    CurlError,
    SmtpStatus,
    /// Structured context (Faz 02B): the value of a JSON field that names the event, in a JSON
    /// written with spaces (`{"field": "email", "rule": "required"}`): `event`, `action`, `rule`,
    /// `type`, `status`, `error_code`.
    ContextField,
}

/// What `find_with` looks for: the semantic codes of Faz 02A (`drain::Settings::semantic_codes`)
/// and the structured context of Faz 02B (`drain::Settings::structured_context`). Each is an
/// experiment of its own and can be measured alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Detect {
    /// HTTP statuses, SQLSTATEs, driver codes, cURL errors and SMTP replies.
    pub codes: bool,
    /// The status of an access log line and the event fields of a JSON written with spaces.
    pub context: bool,
}

impl Detect {
    /// Semantic codes only: what `find` looks for.
    #[cfg(test)]
    pub const CODES: Detect = Detect {
        codes: true,
        context: false,
    };

    /// Is anything looked for?
    pub fn any(self) -> bool {
        self.codes || self.context
    }
}

/// A semantic code found in a text: its kind and its place (in bytes; on character boundaries).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    pub kind: CodeKind,
    pub span: Range<usize>,
}

impl Code {
    /// The code as written in `text`, the text it was found in.
    #[cfg(test)]
    pub fn value<'a>(&self, text: &'a str) -> &'a str {
        &text[self.span.clone()]
    }
}

/// A detection rule: the code is the part `take` of a match of `pattern`; `context`, if set, must
/// match somewhere in the text; `valid` checks the value.
struct Rule {
    kind: CodeKind,
    pattern: &'static str,
    take: Take,
    context: Option<Context>,
    valid: fn(&str) -> bool,
}

/// Where the code is in a match of its rule's pattern. Every pattern has the code in a fixed
/// place, so it is cut out of the match instead of being captured: finding the capture groups
/// took about as long again as finding the matches (profiled). The patterns still show the code
/// as a group, and a test checks that the two agree.
#[derive(Clone, Copy)]
enum Take {
    /// The last `n` bytes: `status code 404`.
    Last(usize),
    /// The `n` bytes before the last byte: `SQLSTATE[HY000]`, `ERROR 1045 (28000)`.
    BeforeLast(usize),
    /// The digits before the last byte: `SQLSTATE[HY000] [2002]`, `[curl 28]`.
    DigitsBeforeLast,
    /// The digits at the end: `cURL error 28`.
    LastDigits,
    /// The digits and dots at the end: the enhanced SMTP code in `550 5.1.1`.
    LastDigitsAndDots,
    /// `n` bytes from the first digit: `404 Not Found`, `ERROR 1213 (40001)`, `550 5.1.1`.
    FirstDigits(usize),
    /// The quoted string at the end, with its quotes: `"required"` in `"rule": "required"`.
    LastQuoted,
}

impl Take {
    /// The place of the code in `matched`, a match of the rule's pattern.
    fn span(self, matched: &str) -> Range<usize> {
        let bytes = matched.as_bytes();
        let end = bytes.len();
        let digits_before = |end: usize, also: u8| {
            end - bytes[..end]
                .iter()
                .rev()
                .take_while(|&&b| b.is_ascii_digit() || b == also)
                .count()
        };
        match self {
            Take::Last(n) => end - n..end,
            Take::BeforeLast(n) => end - 1 - n..end - 1,
            Take::DigitsBeforeLast => digits_before(end - 1, b'0')..end - 1,
            Take::LastDigits => digits_before(end, b'0')..end,
            Take::LastDigitsAndDots => digits_before(end, b'.')..end,
            Take::LastQuoted => {
                let start = bytes[..end - 1]
                    .iter()
                    .rposition(|&b| b == b'"')
                    .expect("the pattern ends with a quoted string");
                start..end
            }
            Take::FirstDigits(n) => {
                let start = bytes
                    .iter()
                    .position(u8::is_ascii_digit)
                    .expect("the pattern has digits");
                start..start + n
            }
        }
    }
}

/// A context a rule needs somewhere in the message.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    Http,
    Mail,
}

static HTTP_CONTEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:https?|request|response|api|endpoint|webhook|url)(?-u:\b)")
        .expect("valid pattern")
});

static MAIL_CONTEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)(?:smtp|mailer|mail\s+server)(?-u:\b)").expect("valid pattern")
});

fn http_status(value: &str) -> bool {
    value.parse::<u16>().is_ok_and(|v| (100..=599).contains(&v))
}

fn smtp_status(value: &str) -> bool {
    value.parse::<u16>().is_ok_and(|v| (200..=599).contains(&v))
}

fn smtp_enhanced(value: &str) -> bool {
    matches!(value.as_bytes().first(), Some(b'2' | b'4' | b'5'))
}

fn sql_state(value: &str) -> bool {
    value.len() == 5
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
}

fn driver_code(value: &str) -> bool {
    (1..=5).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
}

fn curl_error(value: &str) -> bool {
    value.parse::<u8>().is_ok_and(|v| (1..=99).contains(&v))
}

/// In order of precedence: when two rules find overlapping text, the earlier one wins.
static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        // Mail first: `SMTP status 500` and `Expected response code "250"` are SMTP codes
        Rule {
            kind: CodeKind::SmtpStatus,
            pattern: r#"(?:^|[\s"'(:\[])([2-5][0-9]{2})[\s-]([245]\.[0-9]{1,3}\.[0-9]{1,3})(?-u:\b)"#,
            take: Take::FirstDigits(3),
            context: Some(Context::Mail),
            valid: smtp_status,
        },
        Rule {
            kind: CodeKind::SmtpStatus,
            pattern: r#"(?:^|[\s"'(:\[])[2-5][0-9]{2}[\s-]([245]\.[0-9]{1,3}\.[0-9]{1,3})(?-u:\b)"#,
            take: Take::LastDigitsAndDots,
            context: Some(Context::Mail),
            valid: smtp_enhanced,
        },
        Rule {
            kind: CodeKind::SmtpStatus,
            pattern: r#"(?i)(?-u:\b)code[:=]?\s+"?([0-9]{3})(?-u:\b)"#,
            take: Take::Last(3),
            context: Some(Context::Mail),
            valid: smtp_status,
        },
        Rule {
            kind: CodeKind::SmtpStatus,
            pattern: r"(?i)(?-u:\b)smtp(?:\s+(?:error|status|code|reply|response))?[:=]?\s+([0-9]{3})(?-u:\b)",
            take: Take::Last(3),
            context: None,
            valid: smtp_status,
        },
        Rule {
            kind: CodeKind::SqlState,
            pattern: r"SQLSTATE\[([0-9A-Z]{5})\]",
            take: Take::BeforeLast(5),
            context: None,
            valid: sql_state,
        },
        Rule {
            kind: CodeKind::SqlState,
            pattern: r"(?-u:\b)SQLSTATE[:=]?\s+([0-9A-Z]{5})(?-u:\b)",
            take: Take::Last(5),
            context: None,
            valid: sql_state,
        },
        Rule {
            kind: CodeKind::SqlState,
            pattern: r"(?-u:\b)ERROR\s+[0-9]{4}\s+\(([0-9A-Z]{5})\)",
            take: Take::BeforeLast(5),
            context: None,
            valid: sql_state,
        },
        Rule {
            kind: CodeKind::DriverCode,
            // `SQLSTATE[23000]: Integrity constraint violation: 1062`, `SQLSTATE[HY000]: General error: 1205`
            pattern: r"SQLSTATE\[[0-9A-Z]{5}\]:\s[^:\[\]]{1,80}?:\s([0-9]{1,5})(?-u:\b)",
            take: Take::LastDigits,
            context: None,
            valid: driver_code,
        },
        Rule {
            kind: CodeKind::DriverCode,
            // `SQLSTATE[HY000] [2002]`, `SQLSTATE[40001] (1213)`: two alternative groups
            pattern: r"SQLSTATE\[[0-9A-Z]{5}\]\s+(?:\[([0-9]{1,5})\]|\(([0-9]{1,5})\))",
            take: Take::DigitsBeforeLast,
            context: None,
            valid: driver_code,
        },
        Rule {
            kind: CodeKind::DriverCode,
            // `SQLSTATE[23000] code 1062`
            pattern: r"(?i)SQLSTATE\[[0-9A-Z]{5}\]\s+(?:error\s+)?code[:=]?\s+([0-9]{1,5})(?-u:\b)",
            take: Take::LastDigits,
            context: None,
            valid: driver_code,
        },
        Rule {
            kind: CodeKind::DriverCode,
            pattern: r"(?-u:\b)ERROR\s+([0-9]{4})\s+\([0-9A-Z]{5}\)",
            take: Take::FirstDigits(4),
            context: None,
            valid: driver_code,
        },
        Rule {
            kind: CodeKind::CurlError,
            pattern: r"(?i)(?-u:\b)curl\s+error\s+([0-9]{1,3})(?-u:\b)",
            take: Take::LastDigits,
            context: None,
            valid: curl_error,
        },
        Rule {
            kind: CodeKind::CurlError,
            pattern: r"(?i)\[curl\s+([0-9]{1,3})\]",
            take: Take::DigitsBeforeLast,
            context: None,
            valid: curl_error,
        },
        Rule {
            kind: CodeKind::CurlError,
            pattern: r"(?i)(?-u:\b)curl_?errno[:=]?\s*([0-9]{1,3})(?-u:\b)",
            take: Take::LastDigits,
            context: None,
            valid: curl_error,
        },
        Rule {
            kind: CodeKind::HttpStatus,
            pattern: r#"(?i)(?-u:\b)status[ _-]?code[:=]?\s*"?([0-9]{3})(?-u:\b)"#,
            take: Take::Last(3),
            context: None,
            valid: http_status,
        },
        Rule {
            kind: CodeKind::HttpStatus,
            pattern: r"(?-u:\b)HTTP(?:/[0-9](?:\.[0-9])?)?\s+(?:status\s+)?([0-9]{3})(?-u:\b)",
            take: Take::Last(3),
            context: None,
            valid: http_status,
        },
        Rule {
            kind: CodeKind::HttpStatus,
            pattern: r"(?i)(?-u:\b)status[:=]?\s+([0-9]{3})(?-u:\b)",
            take: Take::Last(3),
            context: Some(Context::Http),
            valid: http_status,
        },
        Rule {
            kind: CodeKind::HttpStatus,
            // `404 Not Found` (case-sensitive: `User 404 not found` is not a status)
            pattern: r"(?-u:\b)([1-5][0-9]{2})\s+(?:Continue|OK|Created|Accepted|No Content|Moved Permanently|Found|See Other|Not Modified|Bad Request|Unauthorized|Payment Required|Forbidden|Not Found|Method Not Allowed|Not Acceptable|Request Timeout|Conflict|Gone|Payload Too Large|Unprocessable (?:Entity|Content)|Too Many Requests|Internal Server Error|Not Implemented|Bad Gateway|Service Unavailable|Gateway Time-?out)(?-u:\b)",
            take: Take::FirstDigits(3),
            context: None,
            valid: http_status,
        },
    ]
});

/// Any value: the pattern says all there is to check.
fn any_value(_: &str) -> bool {
    true
}

/// The rules of the structured context (Faz 02B), in order of precedence. They come after the
/// semantic codes: when both are looked for, a code found by `RULES` wins an overlap.
///
/// A JSON field is an event field only in a JSON written with spaces, where each field is a token
/// of its own (policy P05: `required` ≠ `unique`). A JSON without spaces is one token and a
/// variable as a whole (policy P04, `drain::shape`); the patterns need a space after the colon,
/// so they never look inside it. The name of a key alone does not make a value an identity: the
/// value must also look like a name (letters first, at most 64 characters) or, for `status` and
/// `error_code`, like a code (1–5 digits).
static CONTEXT_RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        Rule {
            kind: CodeKind::HttpStatus,
            // An access log line: `"GET /api/v1/orders/15 HTTP/1.1" 200 1532`. The status comes
            // right after the request in quotes; the protocol version is not a code. The version
            // is looked for both as written and masked (`HTTP/<NUM>`): the Drain guard looks for
            // the codes in the masked message (`drain::Clusterer::token_codes`)
            pattern: r#""(?:GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS|CONNECT|TRACE) [^"\s]+ HTTP/(?:[0-9](?:\.[0-9])?|<NUM>)" ([1-5][0-9]{2})(?-u:\b)"#,
            take: Take::Last(3),
            context: None,
            valid: http_status,
        },
        Rule {
            kind: CodeKind::ContextField,
            pattern: r#""(?:event|action|rule|type|status|error_code)"\s*:\s+("[A-Za-z][A-Za-z0-9_.:-]{0,63}")"#,
            take: Take::LastQuoted,
            context: None,
            valid: any_value,
        },
        Rule {
            kind: CodeKind::ContextField,
            pattern: r#""(?:status|error_code)"\s*:\s+([0-9]{1,5})(?-u:\b)"#,
            take: Take::LastDigits,
            context: None,
            valid: driver_code,
        },
    ]
});

struct Compiled {
    /// Every rule needs one of these words (or a reason phrase): most messages have none, and
    /// a search for literals is much faster than the set of all the patterns.
    prefilter: Regex,
    /// All the patterns at once: which rules can match at all (one pass over the text).
    set: RegexSet,
    patterns: Vec<Regex>,
}

/// Whether the message has each context: looked up once, the first time a rule needs it.
#[derive(Default)]
struct Contexts {
    http: Option<bool>,
    mail: Option<bool>,
}

impl Contexts {
    fn has(&mut self, context: Context, text: &str) -> bool {
        let (known, regex) = match context {
            Context::Http => (&mut self.http, &*HTTP_CONTEXT),
            Context::Mail => (&mut self.mail, &*MAIL_CONTEXT),
        };
        *known.get_or_insert_with(|| regex.is_match(text))
    }
}

static CONTEXT_COMPILED: LazyLock<Compiled> = LazyLock::new(|| {
    let sources: Vec<&str> = CONTEXT_RULES.iter().map(|r| r.pattern).collect();
    Compiled {
        prefilter: Regex::new(r#"HTTP/|"(?:event|action|rule|type|status|error_code)""#)
            .expect("valid pattern"),
        set: RegexSet::new(&sources).expect("valid patterns"),
        patterns: sources
            .iter()
            .map(|p| Regex::new(p).expect("valid pattern"))
            .collect(),
    }
});

static COMPILED: LazyLock<Compiled> = LazyLock::new(|| {
    let sources: Vec<&str> = RULES.iter().map(|r| r.pattern).collect();
    Compiled {
        prefilter: Regex::new(
            "(?i:sqlstate|curl|smtp|mail|status|http|error)|Continue|OK|Created|Accepted|\
             Content|Moved|Found|See Other|Modified|Request|Unauthorized|Required|Forbidden|\
             Allowed|Acceptable|Timeout|Conflict|Gone|Large|Unprocessable|Many|Server|\
             Implemented|Gateway|Unavailable",
        )
        .expect("valid pattern"),
        set: RegexSet::new(&sources).expect("valid patterns"),
        patterns: sources
            .iter()
            .map(|p| Regex::new(p).expect("valid pattern"))
            .collect(),
    }
});

/// Does the code at `span` end the number? A decimal part after it (`404.5`) means it is not a
/// code.
fn ends_cleanly(text: &str, span: &Range<usize>) -> bool {
    let rest = &text.as_bytes()[span.end..];
    !(rest.first() == Some(&b'.') && rest.get(1).is_some_and(u8::is_ascii_digit))
}

/// The semantic codes in `text`, ordered by place; they do not overlap (`find_with` for the
/// semantic codes only; the tests and the equivalence check use it).
#[cfg(test)]
pub fn find(text: &str) -> Vec<Code> {
    find_with(text, Detect::CODES)
}

/// What `detect` asks for in `text`, ordered by place; nothing overlaps. Semantic codes come
/// first: a context value that overlaps a code is not taken.
pub fn find_with(text: &str, detect: Detect) -> Vec<Code> {
    let mut codes: Vec<Code> = Vec::new();
    if detect.codes {
        search(text, &COMPILED, &RULES, &mut codes);
    }
    if detect.context {
        search(text, &CONTEXT_COMPILED, &CONTEXT_RULES, &mut codes);
    }
    codes.sort_by_key(|code| code.span.start);
    codes
}

/// Adds the codes the rules find in `text` to `codes`, skipping any that overlaps one already
/// there. `compiled`: the rules' patterns.
fn search(text: &str, compiled: &Compiled, rules: &[Rule], codes: &mut Vec<Code>) {
    if !compiled.prefilter.is_match(text) {
        return;
    }
    let matched = compiled.set.matches(text);
    if !matched.matched_any() {
        return;
    }
    let mut contexts = Contexts::default();
    for index in matched.iter() {
        let rule = &rules[index];
        if rule
            .context
            .is_some_and(|context| !contexts.has(context, text))
        {
            continue;
        }
        for found in compiled.patterns[index].find_iter(text) {
            let within = rule.take.span(found.as_str());
            let span = found.start() + within.start..found.start() + within.end;
            if !(rule.valid)(&text[span.clone()]) || !ends_cleanly(text, &span) {
                continue;
            }
            if codes
                .iter()
                .any(|code| code.span.start < span.end && span.start < code.span.end)
            {
                continue;
            }
            codes.push(Code {
                kind: rule.kind,
                span,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes as (kind, value) pairs.
    fn codes(text: &str) -> Vec<(CodeKind, &str)> {
        find(text)
            .iter()
            .map(|code| (code.kind, code.value(text)))
            .collect()
    }

    use CodeKind::*;

    #[test]
    fn http_status_needs_context() {
        assert_eq!(
            codes("Request failed with status code 404"),
            [(HttpStatus, "404")]
        );
        assert_eq!(
            codes("HTTP request to <URL> returned status 503"),
            [(HttpStatus, "503")]
        );
        assert_eq!(codes("HTTP 500 from upstream"), [(HttpStatus, "500")]);
        assert_eq!(
            codes("HTTP/1.1 404 Not Found"),
            [(HttpStatus, "404")],
            "the version is not a code"
        );
        assert_eq!(
            codes("resulted in a `404 Not Found` response"),
            [(HttpStatus, "404")]
        );
        assert_eq!(codes("statusCode=502 from api"), [(HttpStatus, "502")]);
        // Not HTTP statuses
        for text in [
            "User 404 not found",
            "User 500 not found",
            "user_id=404 logged in",
            "order_id=500 shipped",
            "Connection refused on port 500",
            "latency 404ms",
            "attempt 3 of 5",
            "Order status 404 changed",
            "Order 15 status 3",
            "status code 999",
            "status code 99",
            "HTTP status 404.5",
            "Shipment status: delayed",
        ] {
            assert_eq!(codes(text), [], "{text}");
        }
    }

    /// Known false positive, open technical debt (Faz 02A report, §16): a reason phrase is
    /// recognized by its capitals only, so a message that writes an ordinary number before
    /// capitalized words that happen to be a reason phrase is taken for an HTTP status. This test
    /// records today's behavior; when the debt is paid it must change to expect no code.
    #[test]
    fn known_false_positive_user_404_not_found() {
        assert_eq!(codes("User 404 Not Found"), [(HttpStatus, "404")]);
        assert_eq!(codes("Order 201 Created"), [(HttpStatus, "201")]);
        // The lower-case form is not a status
        assert_eq!(codes("User 404 not found"), []);
    }

    #[test]
    fn sqlstate_and_driver_codes() {
        assert_eq!(
            codes("SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry"),
            [(SqlState, "23000"), (DriverCode, "1062")]
        );
        assert_eq!(
            codes("Retrying transaction after SQLSTATE[HY000] (1205) attempt 1 of 3"),
            [(SqlState, "HY000"), (DriverCode, "1205")]
        );
        assert_eq!(
            codes("Import row 15 rejected: SQLSTATE[23000] code 1452"),
            [(SqlState, "23000"), (DriverCode, "1452")]
        );
        assert_eq!(
            codes("SQLSTATE[HY000] [2002] Connection refused"),
            [(SqlState, "HY000"), (DriverCode, "2002")]
        );
        assert_eq!(
            codes(
                "SQLSTATE[42P01]: Undefined table: 7 ERROR: relation \"x\" does not exist LINE 1: select"
            ),
            [(SqlState, "42P01"), (DriverCode, "7")],
            "the line number is not a code"
        );
        assert_eq!(
            codes("ERROR 1045 (28000): Access denied"),
            [(DriverCode, "1045"), (SqlState, "28000")]
        );
        // Malformed or out of range
        for text in [
            "SQLSTATE[4000] failed",
            "SQLSTATE[400011] failed",
            "SQLSTATE[hy000] failed",
            "Import row 15 rejected with code 1062",
            "Query took 1062 ms",
        ] {
            assert!(
                codes(text).iter().all(|(kind, _)| *kind != DriverCode)
                    && !codes(text).contains(&(SqlState, "4000")),
                "{text}: {:?}",
                codes(text)
            );
        }
        assert_eq!(codes("SQLSTATE[4000] failed"), []);
        assert_eq!(codes("Import row 15 rejected with code 1062"), []);
    }

    #[test]
    fn curl_errors() {
        assert_eq!(
            codes("cURL error 28: Operation timed out after 5001 milliseconds"),
            [(CurlError, "28")]
        );
        assert_eq!(
            codes("Shipping quote request failed: [curl 6] Could not resolve host"),
            [(CurlError, "6")]
        );
        assert_eq!(codes("curl_errno=7"), [(CurlError, "7")]);
        assert_eq!(codes("cURL error 280: unknown"), []);
        assert_eq!(codes("cURL error 0"), []);
    }

    #[test]
    fn smtp_codes_are_not_http_codes() {
        assert_eq!(codes("SMTP error 550 for <EMAIL>"), [(SmtpStatus, "550")]);
        assert_eq!(
            codes(
                r#"Expected response code "250" but got code "550", with message "550 5.1.1 User unknown". (smtp)"#
            ),
            [
                (SmtpStatus, "250"),
                (SmtpStatus, "550"),
                (SmtpStatus, "550"),
                (SmtpStatus, "5.1.1")
            ]
        );
        assert_eq!(codes("SMTP status 500"), [(SmtpStatus, "500")]);
        assert_eq!(codes("HTTP status 500"), [(HttpStatus, "500")]);
        assert_eq!(
            codes("Mail server replied 421 4.7.0 Try again"),
            [(SmtpStatus, "421"), (SmtpStatus, "4.7.0")]
        );
        // No mail context: a bare `code 550` is nothing
        assert_eq!(codes("Coupon code 550 applied"), []);
        assert_eq!(codes("SMTP 199 odd"), []);
    }

    /// `find` cuts the code out of each match (`Take`); the patterns keep the code in a capture
    /// group, and the two must agree. Unicode whitespace (`\u{a0}`) is wider than a byte.
    #[test]
    fn the_part_taken_is_the_capture_group() {
        let texts = [
            "SMTP error 550 for <EMAIL> (smtp)",
            "smtp: 550 5.1.1 User unknown",
            "Mail server replied 421\u{a0}4.7.0 Try again",
            r#"Expected response code "250" but got code "550" (smtp)"#,
            "SMTP status 500",
            "SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry",
            "SQLSTATE: HY000 and SQLSTATE[40001] (1213) and SQLSTATE[HY000] [2002]",
            "Import row 15 rejected: SQLSTATE[23000] error code 1452",
            "ERROR 1045\u{a0}(28000): Access denied",
            "cURL error 28, [curl 6], curl_errno=7, curlerrno 99",
            "status code 404, Status-Code: \"502\", HTTP/1.1 404, HTTP status 500",
            "HTTP request returned status 503 with `404 Not Found` and 504 Gateway Time-out",
        ];
        let mut checked = vec![false; RULES.len()];
        for text in texts {
            for (index, (rule, pattern)) in RULES.iter().zip(&COMPILED.patterns).enumerate() {
                for captures in pattern.captures_iter(text) {
                    let whole = captures.get(0).expect("group 0 is the whole match");
                    let group = captures
                        .get(1)
                        .or_else(|| captures.get(2))
                        .expect("the code is captured");
                    let taken = rule.take.span(whole.as_str());
                    assert_eq!(
                        whole.start() + taken.start..whole.start() + taken.end,
                        group.range(),
                        "{} in {text:?}",
                        rule.pattern
                    );
                    checked[index] = true;
                }
            }
        }
        assert!(
            checked.iter().all(|&c| c),
            "every rule is checked: {checked:?}"
        );
    }

    #[test]
    fn several_codes_utf8_and_injection() {
        assert_eq!(
            codes("İstek başarısız: status code 503, sonra SQLSTATE[40001] (1213) — cURL error 28"),
            [
                (HttpStatus, "503"),
                (SqlState, "40001"),
                (DriverCode, "1213"),
                (CurlError, "28")
            ]
        );
        // Placeholders and wildcards written in a message are words, never codes
        assert_eq!(codes("status code <NUM> and <*> and < * >"), []);
        assert_eq!(codes("HTTP request returned status <NUM>"), []);
        // A long message: still linear, still found
        let long = format!("{} status code 404", "x ".repeat(50_000));
        assert_eq!(codes(&long), [(HttpStatus, "404")]);
        // The spans are on character boundaries and point at the value
        let text = "Ğ status code 404 ü";
        for code in find(text) {
            assert!(text.is_char_boundary(code.span.start) && text.is_char_boundary(code.span.end));
        }
    }

    /// Structured context only (Faz 02B), as (kind, value) pairs.
    fn context(text: &str) -> Vec<(CodeKind, &str)> {
        find_with(
            text,
            Detect {
                codes: false,
                context: true,
            },
        )
        .iter()
        .map(|code| (code.kind, code.value(text)))
        .collect()
    }

    #[test]
    fn access_log_status_follows_the_request() {
        let line = r#"203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 200 1532 18ms"#;
        assert_eq!(context(line), [(HttpStatus, "200")]);
        // As masking leaves it before numbers (the guard sees this form)
        let masked = r#"<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" 404 <NUM> <*>"#;
        assert_eq!(context(masked), [(HttpStatus, "404")]);
        assert_eq!(
            context(r#"<IP> "POST /api/v1/orders HTTP/2" 201 412 88ms"#),
            [(HttpStatus, "201")]
        );
        // The protocol version is not a code; the size and the duration are not either
        assert_eq!(context(r#"x "GET /a HTTP/1.1" 1532 18ms"#), []);
        assert_eq!(context(r#"x "GET /a HTTP/1.1" 999 18"#), []);
        assert_eq!(context(r#"x "GET /a HTTP/1.1" 2000 18"#), []);
        // Not after a quoted request: no access log context
        assert_eq!(context("GET /a HTTP/1.1 200 1532"), []);
        assert_eq!(context(r#"x "FETCH /a HTTP/1.1" 200 1"#), []);
        // Semantic codes alone do not look for it
        assert_eq!(codes(line), []);
    }

    #[test]
    fn json_event_fields_in_spaced_json() {
        assert_eq!(
            context(r#"Validation failed: {"field": "email", "rule": "required"}"#),
            [(ContextField, "\"required\"")]
        );
        assert_eq!(
            context(r#"Notification payload: {"type": "push", "user_id": 7, "badge": 3}"#),
            [(ContextField, "\"push\"")]
        );
        assert_eq!(
            context(r#"{"event": "order.paid", "action": "notify", "status": 409}"#),
            [
                (ContextField, "\"order.paid\""),
                (ContextField, "\"notify\""),
                (ContextField, "409"),
            ]
        );
        assert_eq!(
            context(r#"{"error_code": "E_LOCKED"}"#),
            [(ContextField, "\"E_LOCKED\"")]
        );
    }

    #[test]
    fn json_fields_that_are_not_identity() {
        // Without spaces the JSON is one token, a variable as a whole (policy P04)
        assert_eq!(context(r#"Order created {"order_id":15,"rule":"x"}"#), []);
        // Other keys, values that do not look like a name or a code
        assert_eq!(context(r#"{"field": "email", "user_id": 381}"#), []);
        assert_eq!(context(r#"{"rule": "two words"}"#), []);
        assert_eq!(context(r#"{"rule": "7days"}"#), []);
        assert_eq!(context(r#"{"rule": ""}"#), []);
        assert_eq!(context(r#"{"status": 123456}"#), []);
        assert_eq!(context(r#"{"status": 1.5}"#), []);
        let long = format!(r#"{{"rule": "{}"}}"#, "a".repeat(65));
        assert_eq!(context(&long), []);
        let longest = format!(r#"{{"rule": "{}"}}"#, "a".repeat(64));
        assert_eq!(context(&longest).len(), 1);
        // A key with a prefix is another key
        assert_eq!(context(r#"{"sub_rule": "required"}"#), []);
    }

    #[test]
    fn semantic_codes_win_an_overlap() {
        let both = Detect {
            codes: true,
            context: true,
        };
        let text = r#"HTTP status 503 {"status": 503}"#;
        let found: Vec<_> = find_with(text, both)
            .iter()
            .map(|c| (c.kind, c.value(text)))
            .collect();
        assert_eq!(found, [(HttpStatus, "503"), (ContextField, "503")]);
        assert!(find_with(text, Detect::default()).is_empty());
        assert_eq!(find_with(text, Detect::CODES), find(text));
    }
}
