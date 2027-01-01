//! Accuracy on the Loghub data, with the four measures other log parsers are compared by
//! (Loghub-2.0: "A Large-Scale Evaluation for Log Parsing Techniques", ISSTA 2024):
//!
//! - **GA**, grouping accuracy: the share of records in a correct group. A labeled group is
//!   correct when all its records got one template and no other record got it.
//! - **FGA**, the F1 score of grouping: the same, but every template counts once however many
//!   records it has. Precision is over the templates found, recall over the labeled ones.
//! - **PA**, parsing accuracy: the share of records whose template is the labeled text.
//! - **FTA**, the F1 score of the templates: a template found counts when it is the labeled text
//!   and every record that got it has that label.
//!
//! The data is not in this repository. Its licence allows research and academic use and asks
//! for its notice in every copy, so a person downloads it. The harness reads the `*_structured`
//! CSV files under a directory:
//!
//! ```sh
//! VEYLOG_LOGHUB_DIR=/path/to/loghub cargo test --release --test accuracy_lab \
//!     loghub_scores -- --ignored --exact --nocapture
//! ```
//!
//! Two things differ between the benchmark's templates and a veylog pattern, and are not
//! errors: veylog names what it masked (`<NUM>`, `<IP>`), the labels write every variable as
//! `<*>`; and the labels went through the benchmark's correction rules (`status=<*>` →
//! `<*>`…). So the names become `<*>` and both sides go through the same rules. The rules are
//! written here from their description, not copied.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use super::adapter;
use crate::drain::Settings;

/// One data set: the message and the labeled template of every record.
pub struct Labeled {
    pub messages: Vec<String>,
    pub templates: Vec<String>,
}

/// Reads a structured CSV: a header line, then one record per row. Only the columns `Content`
/// and `EventTemplate` are used. A record without a label is left out, as in the benchmark.
pub fn read_csv(text: &str) -> Result<Labeled, String> {
    let mut rows = csv_rows(text.strip_prefix('\u{feff}').unwrap_or(text));
    let header = rows.next().ok_or("empty file")??;
    let column = |name: &str| {
        let at = header.iter().position(|one| one == name);
        at.ok_or_else(|| format!("no column {name}"))
    };
    let (content, template) = (column("Content")?, column("EventTemplate")?);
    let mut labeled = Labeled {
        messages: Vec::new(),
        templates: Vec::new(),
    };
    for (no, row) in rows.enumerate() {
        let mut row = row?;
        if row.len() != header.len() {
            return Err(format!(
                "record {}: {} fields, not {}",
                no + 1,
                row.len(),
                header.len()
            ));
        }
        if !row[template].is_empty() {
            labeled.messages.push(std::mem::take(&mut row[content]));
            labeled.templates.push(std::mem::take(&mut row[template]));
        }
    }
    Ok(labeled)
}

/// The rows of a CSV text (RFC 4180): fields in quotes can hold commas, line ends and quotes
/// written twice.
fn csv_rows(text: &str) -> impl Iterator<Item = Result<Vec<String>, String>> + '_ {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut row = Vec::new();
        loop {
            let mut field = String::new();
            if let Some(mut quoted) = rest.strip_prefix('"') {
                loop {
                    let Some(end) = quoted.find('"') else {
                        rest = "";
                        return Some(Err("a quote is not closed".to_owned()));
                    };
                    field.push_str(&quoted[..end]);
                    quoted = &quoted[end + 1..];
                    match quoted.strip_prefix('"') {
                        Some(after) => {
                            field.push('"');
                            quoted = after;
                        }
                        None => break,
                    }
                }
                rest = quoted;
            }
            let end = rest.find([',', '\n']).unwrap_or(rest.len());
            field.push_str(&rest[..end]);
            let separator = rest[end..].chars().next();
            rest = rest.get(end + 1..).unwrap_or("");
            if separator != Some(',') && field.ends_with('\r') {
                field.pop();
            }
            row.push(field);
            if separator != Some(',') {
                return Some(Ok(row));
            }
        }
    })
}

/// The four measures of one data set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scores {
    pub ga: f64,
    pub fga: f64,
    pub pa: f64,
    pub fta: f64,
    /// Different templates in the labels and in the result.
    pub labeled: usize,
    pub found: usize,
}

/// Compares the template of every record with its label.
pub fn score(labels: &[&str], found: &[&str]) -> Scores {
    assert_eq!(labels.len(), found.len());
    let mut size_of_label: HashMap<&str, usize> = HashMap::new();
    let mut size_of_found: HashMap<&str, usize> = HashMap::new();
    let mut together: HashMap<(&str, &str), usize> = HashMap::new();
    for (&label, &one) in labels.iter().zip(found) {
        *size_of_label.entry(label).or_default() += 1;
        *size_of_found.entry(one).or_default() += 1;
        *together.entry((label, one)).or_default() += 1;
    }
    let (mut groups, mut records_in_groups) = (0, 0);
    let (mut templates, mut equal_records) = (0, 0);
    for (&(label, one), &count) in &together {
        if count == size_of_label[label] && count == size_of_found[one] {
            groups += 1;
            records_in_groups += count;
        }
        if label == one {
            equal_records += count;
            if count == size_of_found[one] {
                templates += 1;
            }
        }
    }
    let share = |part: usize, whole: usize| part as f64 / whole.max(1) as f64;
    // F1 = 2PR / (P + R) = 2 × correct / (found + labeled)
    let f1 = |correct: usize| share(2 * correct, size_of_label.len() + size_of_found.len());
    Scores {
        ga: share(records_in_groups, labels.len()),
        fga: f1(groups),
        pa: share(equal_records, labels.len()),
        fta: f1(templates),
        labeled: size_of_label.len(),
        found: size_of_found.len(),
    }
}

/// Clusters the messages as veylog does and scores the result.
pub fn measure(data: &Labeled, settings: &Settings) -> Scores {
    let messages: Vec<&str> = data.messages.iter().map(String::as_str).collect();
    let run = adapter::run(&messages, settings);
    let patterns: Vec<String> = run
        .shown
        .iter()
        .map(|pattern| comparable(pattern))
        .collect();
    let found: Vec<&str> = run
        .assignment
        .iter()
        .map(|&cluster| patterns[cluster].as_str())
        .collect();
    // The same template is corrected once
    let mut seen: HashMap<&str, String> = HashMap::new();
    for template in &data.templates {
        seen.entry(template).or_insert_with(|| corrected(template));
    }
    let labels: Vec<&str> = data
        .templates
        .iter()
        .map(|template| seen[template.as_str()].as_str())
        .collect();
    score(&labels, &found)
}

/// A veylog pattern or a labeled template, ready to be compared with the other.
pub fn comparable(pattern: &str) -> String {
    corrected(&NAMES.replace_all(pattern, "<*>"))
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

/// The names veylog writes for what it masked: `<NUM>`, `<IP>`, `<EMAIL>`…
static NAMES: LazyLock<Regex> = LazyLock::new(|| regex(r"<[A-Z][A-Z0-9_-]*>"));

/// The benchmark's correction of a template: extra spaces go, and paths, numbers, `true`,
/// `null`, `root`…, words with a variable in them and neighboring variables become one `<*>`.
fn corrected(template: &str) -> String {
    static SPACES: LazyLock<Regex> = LazyLock::new(|| regex(r"\s+"));
    static PATH: LazyLock<Regex> = LazyLock::new(|| regex(r"^(/[^/]+)+$"));
    static WORD: LazyLock<Regex> = LazyLock::new(|| regex(r"^[^\s/]*<\*>[^\s/]*$"));
    const BETWEEN_PATHS: &str = " \t,!;:=|\"'[](){}";
    const BETWEEN_WORDS: &str = " \t,!;:=|\"'[](){}.-+@#$%&";
    let rewrite = |text: &str, separators: &str, is_variable: &dyn Fn(&str) -> bool| {
        text.split_inclusive(|c| separators.contains(c))
            .flat_map(|piece| {
                // The separator is one ASCII character at the end, except after the last piece
                let end = piece.strip_suffix(|c| separators.contains(c));
                let word = end.unwrap_or(piece);
                [
                    if is_variable(word) { "<*>" } else { word },
                    &piece[word.len()..],
                ]
            })
            .collect::<String>()
    };
    let text = SPACES.replace_all(template.trim(), " ");
    let text = rewrite(&text, BETWEEN_PATHS, &|word| PATH.is_match(word));
    let mut text = rewrite(&text, BETWEEN_WORDS, &|word| {
        let known = ["true", "false", "null", "root", "admin"];
        known.iter().any(|one| word.eq_ignore_ascii_case(one))
            || (!word.is_empty() && word.chars().all(|c| c.is_numeric()))
            || WORD.is_match(word)
    });
    for joined in ["<*>.<*>", "<*><*>"] {
        while text.contains(joined) {
            text = text.replace(joined, "<*>");
        }
    }
    text
}

/// The data sets under a directory, by name: `Apache_2k.log_structured_corrected.csv` and
/// `Apache_full.log_structured.csv` are both `Apache`. The corrected file is taken if there
/// are both; a set cannot be there in two sizes.
pub fn find(directory: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let mut found: Vec<(String, bool, PathBuf)> = Vec::new();
    let mut directories = vec![directory.to_owned()];
    while let Some(directory) = directories.pop() {
        let entries =
            std::fs::read_dir(&directory).map_err(|e| format!("{}: {e}", directory.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let Some((name, corrected)) = name
                .strip_suffix(".log_structured_corrected.csv")
                .map(|name| (name, true))
                .or_else(|| Some((name.strip_suffix(".log_structured.csv")?, false)))
            else {
                continue;
            };
            found.push((name.to_owned(), corrected, path));
        }
    }
    found.sort_by(|a, b| (&a.0, !a.1, &a.2).cmp(&(&b.0, !b.1, &b.2)));
    found.dedup_by(|b, a| a.0 == b.0 && a.1 && !b.1);
    for pair in found.windows(2) {
        let set = |name: &str| name.split('_').next().unwrap_or(name).to_owned();
        if set(&pair[0].0) == set(&pair[1].0) {
            return Err(format!(
                "two files for {}: {} and {}",
                set(&pair[0].0),
                pair[0].2.display(),
                pair[1].2.display()
            ));
        }
    }
    Ok(found
        .into_iter()
        .map(|(name, _, path)| (name, path))
        .collect())
}

#[test]
fn csv_fields_can_be_quoted() {
    let text =
        "LineId,Content,EventTemplate\r\n1,\"a, \"\"b\"\"\nc\",<*>\r\n2,no label,\n3,last,last";
    let data = read_csv(text).unwrap();
    assert_eq!(data.messages, ["a, \"b\"\nc", "last"]);
    assert_eq!(data.templates, ["<*>", "last"]);
    assert!(read_csv("Content\nx").is_err());
    assert!(read_csv("Content,EventTemplate\nx").is_err());
    assert!(read_csv("Content,EventTemplate\n\"x,y").is_err());
}

#[test]
fn templates_are_corrected() {
    for (template, expected) in [
        ("  a   b ", "a b"),
        ("open /etc/httpd/conf, code 13", "open <*>, code <*>"),
        ("user=root uid=<*> ok=TRUE", "user=<*> uid=<*> ok=<*>"),
        ("blk_<*> from 10.0.<*>.<*>:80", "<*> from <*>:<*>"),
        ("<*>/<*> done", "<*>/<*> done"),
        ("rooted trueish /", "rooted trueish /"),
        ("<*><*><*> x", "<*> x"),
        ("", ""),
    ] {
        assert_eq!(corrected(template), expected, "{template}");
    }
}

#[test]
fn scores_follow_their_definitions() {
    // A is right; B is split in two; C and D are merged under C's text
    let labels = ["A", "A", "B", "B", "C", "D"];
    let found = ["A", "A", "B", "b", "C", "C"];
    let scores = score(&labels, &found);
    assert_eq!((scores.labeled, scores.found), (4, 4));
    assert_eq!(scores.ga, 2.0 / 6.0);
    assert_eq!(scores.fga, 1.0 / 4.0);
    // A, A, one B and C have the labeled text
    assert_eq!(scores.pa, 4.0 / 6.0);
    // A and B: every record that got them has that label
    assert_eq!(scores.fta, 2.0 / 4.0);
    // Other names for the same groups: the grouping is right, the templates are not
    let scores = score(&["A", "B"], &["x", "y"]);
    assert_eq!(
        (scores.ga, scores.fga, scores.pa, scores.fta),
        (1.0, 1.0, 0.0, 0.0)
    );
    assert_eq!(score(&[], &[]).ga, 0.0);
}

#[test]
fn a_small_set_is_measured_end_to_end() {
    let text = "Content,EventTemplate\n\
                session opened for user 17,session opened for user <*>\n\
                session opened for user 42,session opened for user <*>\n\
                disk full,disk full\n";
    let scores = measure(&read_csv(text).unwrap(), &Settings::default());
    assert_eq!(
        (scores.ga, scores.fga, scores.pa, scores.fta),
        (1.0, 1.0, 1.0, 1.0)
    );
}
