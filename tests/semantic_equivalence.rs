//! Differential equivalence of semantic code detection (Faz 02A).
//!
//! Writes, for a fixed corpus of 267,210 texts, what the public API of semantic codes produces:
//! the codes `semantic::find` finds in the text, the text `mask::mask_with(text, true)` makes of
//! it (and whether it is a copy), and the codes found again in that masked text (what Drain
//! sees). Two versions of the code are equivalent on the corpus when their outputs are
//! byte-identical. `scripts/semantic-equivalence/compare.py` runs this test on the working tree
//! and on a reference commit and compares the two outputs; it is how the detection optimization
//! was shown to change no result.
//!
//! The corpus is deterministic: the benchmark workloads (fixed seeds), the lines of the labeled
//! data files, and 200,000 texts joined from pieces chosen to be hard (context words, codes,
//! near codes, Unicode whitespace, `ſ` that matches `s` case-insensitively, written
//! placeholders) by a fixed xorshift sequence.
//!
//! ```text
//! cargo test --release --test semantic_equivalence -- --ignored --nocapture
//! ```
//!
//! The output goes to `SEMANTIC_EQUIVALENCE_OUT`, or to `semantic-equivalence.txt` in Cargo's
//! temporary directory for integration tests.

#[path = "../src/mask.rs"]
#[allow(dead_code, unused_imports)]
mod mask;
#[path = "../src/semantic.rs"]
#[allow(dead_code, unused_imports)]
mod semantic;
#[path = "../benches/support/workloads.rs"]
mod workloads;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The labeled data files whose lines are part of the corpus.
const DATA_FILES: &[&str] = &[
    "tests/data/accuracy.txt",
    "tests/data/accuracy_lab/v1/development.jsonl",
    "tests/data/accuracy_lab/v1/evaluation.jsonl",
    "tests/data/accuracy_lab/second-pass-v1/development.jsonl",
    "tests/data/accuracy_lab/second-pass-v1/evaluation.jsonl",
];

/// The pieces of the generated texts.
const PIECES: &[&str] = &[
    "status",
    "status code",
    "Status-Code:",
    "HTTP",
    "HTTP/1.1",
    "SQLSTATE",
    "SQLSTATE[",
    "]",
    "[",
    "(",
    ")",
    ":",
    "ERROR",
    "error",
    "code",
    "code=",
    "\"",
    "cURL error",
    "[curl",
    "curl_errno",
    "smtp",
    "SMTP error",
    "mailer",
    "mail server",
    "request",
    "api",
    "404",
    "500",
    "250",
    "5.1.1",
    "4.7.0",
    "1062",
    "23000",
    "HY000",
    "42S02",
    "28",
    "1213",
    "99",
    "100",
    "Not Found",
    "OK",
    "Gateway Time-out",
    "-",
    " ",
    "  ",
    "\u{a0}",
    "ü",
    "404.5",
    "7",
    "12345",
    "123456",
    "<NUM>",
    "x",
    "statusmtp",
    "ſtatus",
    "ſmtp",
    "SQLſTATE",
    "Internal Server Error",
    "Error",
    "Not",
    "Bad Request",
    "Request Timeout",
    "Mailer",
    "httpstatus",
    "errorstatus",
    "Status",
    "STATUS",
    "SeeOther",
    "See Other",
];

/// The number of generated texts.
const GENERATED: usize = 200_000;

fn corpus() -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    for workload in [
        workloads::realistic(20_000),
        workloads::repeated(5_000),
        workloads::high_cardinality(5_000),
        workloads::long_messages(500),
        workloads::semantic_codes(30_000),
        workloads::json_heavy(5_000),
    ] {
        texts.extend(workload.into_iter().map(|(message, _)| message));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in DATA_FILES {
        let text = std::fs::read_to_string(root.join(file))
            .unwrap_or_else(|error| panic!("{file}: {error}"));
        texts.extend(text.lines().map(str::to_owned));
    }
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..GENERATED {
        let mut text = String::new();
        let pieces = 1 + (next() % 9) as usize;
        for _ in 0..pieces {
            let random = next();
            text.push_str(PIECES[(random % PIECES.len() as u64) as usize]);
            if random & 64 != 0 {
                text.push(' ');
            }
        }
        texts.push(text);
    }
    texts
}

fn codes(text: &str) -> String {
    let mut out = String::new();
    for code in semantic::find(text) {
        write!(
            out,
            "{:?}@{}..{};",
            code.kind, code.span.start, code.span.end
        )
        .unwrap();
    }
    out
}

#[test]
#[ignore]
fn semantic_equivalence_output() {
    let texts = corpus();
    let mut out = String::new();
    let mut with_codes = 0;
    for (index, text) in texts.iter().enumerate() {
        let masked = mask::mask_with(text, true);
        let owned = matches!(masked, std::borrow::Cow::Owned(_));
        let found = codes(text);
        if !found.is_empty() {
            with_codes += 1;
        }
        // Debug formatting: one line per text whatever it contains
        writeln!(
            out,
            "{index}\t{text:?}\t{found}\t{masked:?}\t{owned}\t{}",
            codes(&masked)
        )
        .unwrap();
    }
    let path = std::env::var_os("SEMANTIC_EQUIVALENCE_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_TARGET_TMPDIR")).join("semantic-equivalence.txt"));
    std::fs::write(&path, &out).expect("output written");
    println!(
        "semantic equivalence: {} texts, {with_codes} with codes, output in {}",
        texts.len(),
        path.display()
    );
}
