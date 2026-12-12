//! Loading and validating the labeled datasets.
//!
//! A versioned dataset is a directory with `manifest.json`, one JSONL file per split and
//! `cases.json` (format: `tests/data/accuracy_lab/v1/README.md`). Validation is fail-closed:
//! every problem found is collected, and any problem means no dataset. Nothing is skipped or
//! repaired.
//!
//! Besides the format, every message is checked against its group's expected template with a
//! matcher that knows only the template contract (literal tokens, `<*>` for a whole token,
//! placeholders for values of their kind): a typo in a label is found before anything is
//! measured, without running the engine.
//!
//! The legacy set (`tests/data/accuracy.txt`) is read by `legacy`, read-only and unchanged.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use regex::Regex;
use serde_json::Value;

use super::sha256::sha256_hex;

pub const SCHEMA_VERSION: u64 = 1;
const SPLIT_NAMES: [&str; 2] = ["development", "evaluation"];
const RECORD_KEYS: [&str; 6] = [
    "record_id",
    "group_id",
    "message",
    "expected_template",
    "family",
    "tags",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub record_id: String,
    pub group_id: String,
    pub message: String,
    pub expected_template: String,
    pub family: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Split {
    pub name: String,
    pub sha256: String,
    /// In file order: the canonical order.
    pub records: Vec<Record>,
}

impl Split {
    pub fn group_count(&self) -> usize {
        self.records
            .iter()
            .map(|r| r.group_id.as_str())
            .collect::<HashSet<_>>()
            .len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CaseKind {
    MustLink,
    CannotLink,
}

impl CaseKind {
    pub fn name(self) -> &'static str {
        match self {
            CaseKind::MustLink => "must_link",
            CaseKind::CannotLink => "cannot_link",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Case {
    pub case_id: String,
    pub kind: CaseKind,
    pub split: String,
    pub records: [String; 2],
    pub reason: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Dataset {
    pub version: String,
    pub labeling_policy_version: String,
    pub review_status: String,
    pub manifest_sha256: String,
    pub splits: Vec<Split>,
    pub cases: Vec<Case>,
}

/// Reads and validates the dataset in `dir`.
pub fn load_dir(dir: &Path) -> Result<Dataset, Vec<String>> {
    let read = |name: &str| std::fs::read(dir.join(name)).ok();
    let manifest =
        read("manifest.json").ok_or_else(|| vec!["manifest.json: cannot read".to_owned()])?;
    let mut files = BTreeMap::new();
    if let Ok(Value::Object(object)) = serde_json::from_slice::<Value>(&manifest) {
        let mut names: Vec<String> = Vec::new();
        if let Some(Value::Array(splits)) = object.get("splits") {
            names.extend(
                splits
                    .iter()
                    .filter_map(|s| s.get("file")?.as_str().map(str::to_owned)),
            );
        }
        if let Some(file) = object
            .get("cases")
            .and_then(|c| c.get("file"))
            .and_then(Value::as_str)
        {
            names.push(file.to_owned());
        }
        for name in names {
            // Only plain file names inside the dataset directory
            if !name.contains(['/', '\\', ':'])
                && name != ".."
                && let Some(bytes) = read(&name)
            {
                files.insert(name, bytes);
            }
        }
    }
    parse(&manifest, &files)
}

/// A JSON file whose objects have no key twice (see `json_keys`).
fn unique_keys(bytes: &[u8]) -> Result<(), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "not UTF-8".to_owned())?;
    super::json_keys::check(text)
}

/// Validates a dataset given as bytes: the manifest and the files it names.
pub fn parse(manifest: &[u8], files: &BTreeMap<String, Vec<u8>>) -> Result<Dataset, Vec<String>> {
    let mut errors = Vec::new();
    let manifest_sha256 = sha256_hex(manifest);
    if let Err(error) = unique_keys(manifest) {
        return Err(vec![format!("manifest.json: {error}")]);
    }
    let manifest: Value = match serde_json::from_slice(manifest) {
        Ok(value @ Value::Object(_)) => value,
        Ok(_) => return Err(vec!["manifest.json: not a JSON object".to_owned()]),
        Err(error) => return Err(vec![format!("manifest.json: invalid JSON: {error}")]),
    };
    if manifest.get("schema_version").and_then(Value::as_u64) != Some(SCHEMA_VERSION) {
        errors.push(format!(
            "manifest.json: schema_version must be {SCHEMA_VERSION}"
        ));
    }
    let text = |key: &str, errors: &mut Vec<String>| -> String {
        match manifest.get(key).and_then(Value::as_str) {
            Some(value) if !value.trim().is_empty() => value.to_owned(),
            _ => {
                errors.push(format!("manifest.json: missing or empty \"{key}\""));
                String::new()
            }
        }
    };
    let version = text("dataset_version", &mut errors);
    let labeling_policy_version = text("labeling_policy_version", &mut errors);
    let review_status = text("review_status", &mut errors);
    if !review_status.is_empty()
        && !["REVIEW_PENDING", "REVIEWED"].contains(&review_status.as_str())
    {
        errors.push(format!(
            "manifest.json: unknown review_status {review_status:?}"
        ));
    }
    for key in ["provenance", "license", "created"] {
        text(key, &mut errors);
    }

    let mut splits = Vec::new();
    match manifest.get("splits").and_then(Value::as_array) {
        Some(entries) if !entries.is_empty() => {
            let mut names = HashSet::new();
            for entry in entries {
                if let Some(split) = split_from_manifest(entry, files, &mut names, &mut errors) {
                    splits.push(split);
                }
            }
        }
        _ => errors.push("manifest.json: no splits".to_owned()),
    }
    check_records(&splits, &mut errors);

    let cases = match manifest.get("cases") {
        Some(entry) => cases_from_manifest(entry, files, &splits, &mut errors),
        None => {
            errors.push("manifest.json: missing \"cases\"".to_owned());
            Vec::new()
        }
    };

    if errors.is_empty() {
        Ok(Dataset {
            version,
            labeling_policy_version,
            review_status,
            manifest_sha256,
            splits,
            cases,
        })
    } else {
        Err(errors)
    }
}

/// The bytes of a file named in the manifest, checked against its hash.
fn checked_file<'a>(
    entry: &Value,
    files: &'a BTreeMap<String, Vec<u8>>,
    what: &str,
    errors: &mut Vec<String>,
) -> Option<(&'a [u8], String)> {
    let Some(file) = entry.get("file").and_then(Value::as_str) else {
        errors.push(format!("manifest.json: {what} has no file"));
        return None;
    };
    let Some(bytes) = files.get(file) else {
        errors.push(format!("{file}: cannot read"));
        return None;
    };
    let digest = sha256_hex(bytes);
    if entry.get("sha256").and_then(Value::as_str) != Some(digest.as_str()) {
        errors.push(format!(
            "{file}: SHA-256 does not match the manifest (file is {digest})"
        ));
    }
    if bytes.contains(&b'\r') {
        errors.push(format!("{file}: CR found; dataset files are LF only"));
    }
    if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        errors.push(format!("{file}: UTF-8 BOM found"));
    }
    Some((bytes, file.to_owned()))
}

fn split_from_manifest(
    entry: &Value,
    files: &BTreeMap<String, Vec<u8>>,
    names: &mut HashSet<String>,
    errors: &mut Vec<String>,
) -> Option<Split> {
    let name = entry.get("name").and_then(Value::as_str).unwrap_or("");
    if !SPLIT_NAMES.contains(&name) {
        errors.push(format!("manifest.json: unknown split name {name:?}"));
        return None;
    }
    if !names.insert(name.to_owned()) {
        errors.push(format!("manifest.json: split {name} listed twice"));
        return None;
    }
    let (bytes, file) = checked_file(entry, files, &format!("split {name}"), errors)?;
    let Ok(text) = std::str::from_utf8(bytes) else {
        errors.push(format!("{file}: not UTF-8"));
        return None;
    };
    let mut records = Vec::new();
    let body = text.strip_suffix('\n').unwrap_or(text);
    if body.is_empty() {
        errors.push(format!("{file}: empty"));
        return None;
    }
    for (number, line) in body.split('\n').enumerate() {
        match record_from_line(line) {
            Ok(record) => records.push(record),
            Err(error) => errors.push(format!("{file}:{}: {error}", number + 1)),
        }
    }
    let split = Split {
        name: name.to_owned(),
        sha256: sha256_hex(bytes),
        records,
    };
    let count = |key: &str| entry.get(key).and_then(Value::as_u64);
    if count("records") != Some(split.records.len() as u64) {
        errors.push(format!(
            "manifest.json: split {name} records {:?} but the file has {}",
            count("records"),
            split.records.len()
        ));
    }
    if count("groups") != Some(split.group_count() as u64) {
        errors.push(format!(
            "manifest.json: split {name} groups {:?} but the file has {}",
            count("groups"),
            split.group_count()
        ));
    }
    Some(split)
}

fn record_from_line(line: &str) -> Result<Record, String> {
    // serde_json keeps the last of two equal keys: reject them before it sees the line
    super::json_keys::check(line)?;
    let value: Value = serde_json::from_str(line).map_err(|e| format!("invalid JSON: {e}"))?;
    let Value::Object(object) = value else {
        return Err("not a JSON object".to_owned());
    };
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let mut expected = RECORD_KEYS.to_vec();
    expected.sort_unstable();
    if keys != expected {
        return Err(format!(
            "fields must be exactly {RECORD_KEYS:?}, found {keys:?}"
        ));
    }
    let string = |key: &str, may_be_empty: bool| -> Result<String, String> {
        match object.get(key) {
            Some(Value::String(s)) if may_be_empty || !s.trim().is_empty() => Ok(s.clone()),
            Some(Value::String(_)) => Err(format!("empty \"{key}\"")),
            _ => Err(format!("\"{key}\" must be a string")),
        }
    };
    let record_id = string("record_id", false)?;
    if !record_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(format!(
            "record_id {record_id:?} must be ASCII letters, digits, '.', '_' or '-'"
        ));
    }
    let tags = match object.get("tags") {
        Some(Value::Array(items)) => items
            .iter()
            .map(|tag| match tag.as_str() {
                Some(t) if is_kebab(t) => Ok(t.to_owned()),
                _ => Err(format!(
                    "{record_id}: tag {tag} is not lowercase kebab-case"
                )),
            })
            .collect::<Result<Vec<_>, _>>()?,
        _ => return Err(format!("{record_id}: \"tags\" must be an array")),
    };
    let message = string("message", true)?;
    if message.contains(['\n', '\r']) {
        return Err(format!("{record_id}: message must be a single line"));
    }
    if message.trim() != message || message.chars().any(char::is_control) {
        return Err(format!(
            "{record_id}: message has surrounding white space or a control character"
        ));
    }
    if message.len() > 64 * 1024 {
        return Err(format!("{record_id}: message is longer than 64 KiB"));
    }
    Ok(Record {
        group_id: string("group_id", false)?,
        message,
        expected_template: string("expected_template", true)?,
        family: string("family", false)?,
        tags,
        record_id,
    })
}

fn is_kebab(tag: &str) -> bool {
    !tag.is_empty()
        && !tag.starts_with('-')
        && !tag.ends_with('-')
        && tag
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Cross-record rules: unique IDs, groups within one split, one template per group, messages
/// consistent with their template, size tags consistent with the group size.
fn check_records(splits: &[Split], errors: &mut Vec<String>) {
    let mut ids = HashSet::new();
    let mut split_of_group: HashMap<&str, &str> = HashMap::new();
    for split in splits {
        let mut templates: BTreeMap<&str, &str> = BTreeMap::new();
        let mut families: BTreeMap<&str, &str> = BTreeMap::new();
        let mut sizes: BTreeMap<&str, usize> = BTreeMap::new();
        for record in &split.records {
            if !ids.insert(record.record_id.as_str()) {
                errors.push(format!("duplicate record_id {}", record.record_id));
            }
            match split_of_group.insert(record.group_id.as_str(), split.name.as_str()) {
                Some(other) if other != split.name => errors.push(format!(
                    "group {} appears in splits {other} and {}",
                    record.group_id, split.name
                )),
                _ => {}
            }
            match families.insert(&record.group_id, &record.family) {
                Some(other) if other != record.family => errors.push(format!(
                    "group {}: inconsistent family ({other:?} vs {:?})",
                    record.group_id, record.family
                )),
                _ => {}
            }
            match templates.insert(&record.group_id, &record.expected_template) {
                Some(other) if other != record.expected_template => errors.push(format!(
                    "group {}: inconsistent expected_template ({other:?} vs {:?})",
                    record.group_id, record.expected_template
                )),
                _ => {}
            }
            *sizes.entry(&record.group_id).or_default() += 1;
            if !template_matches(&record.expected_template, &record.message) {
                errors.push(format!(
                    "{}: message {:?} does not fit the expected template {:?}",
                    record.record_id, record.message, record.expected_template
                ));
            }
        }
        for record in &split.records {
            let size = sizes[record.group_id.as_str()];
            let has = |tag: &str| record.tags.iter().any(|t| t == tag);
            let size_tag = match size {
                1 => Some("singleton"),
                2 | 3 => Some("rare"),
                _ => None,
            };
            // `short`: 1–3 template tokens (the empty message too); `long`: at least 40
            let tokens = record.expected_template.split(' ').count();
            if has("short") != (tokens <= 3) {
                errors.push(format!(
                    "{}: tag \"short\" does not match the template's {tokens} tokens",
                    record.record_id
                ));
            }
            if has("long") && tokens < 40 {
                errors.push(format!(
                    "{}: tag \"long\" on a template of {tokens} tokens",
                    record.record_id
                ));
            }
            for tag in ["singleton", "rare"] {
                if has(tag) != (size_tag == Some(tag)) {
                    errors.push(format!(
                        "{}: tag \"{tag}\" does not match the group size {size}",
                        record.record_id
                    ));
                }
            }
        }
    }
}

/// Does `message` fit `template` under the template contract? Template tokens are separated by
/// single spaces; `<*>` stands for one whole token; a placeholder stands for a value of its kind
/// (or for the placeholder text itself, written literally in a message); everything else is
/// literal. Message tokens are separated by single spaces too, except inside a `<TIME>` value.
pub fn template_matches(template: &str, message: &str) -> bool {
    template_regex(template).is_match(message)
}

fn template_regex(template: &str) -> Regex {
    const PLACEHOLDERS: [(&str, &str); 7] = [
        ("<URL>", r#"https?://[^\s)"'<>`]+"#),
        ("<PATH>", r"(?:[A-Za-z]:[\\/]|/)[^\s]*"),
        ("<EMAIL>", r"[^\s@]+@[^\s@]+"),
        (
            "<UUID>",
            r"[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}",
        ),
        (
            "<TIME>",
            r"[0-9]{4}-[0-9]{2}-[0-9]{2}[ T][0-9]{2}:[0-9]{2}:[0-9]{2}",
        ),
        ("<IP>", r"(?:[0-9]{1,3}\.){3}[0-9]{1,3}"),
        ("<NUM>", r"[0-9]+(?:\.[0-9]+)*"),
    ];
    let mut pattern = String::from("^");
    for (i, token) in template.split(' ').enumerate() {
        if i > 0 {
            pattern.push(' ');
        }
        if token == "<*>" {
            pattern.push_str(r"\S+");
            continue;
        }
        let mut rest = token;
        'scan: while !rest.is_empty() {
            for (name, value) in PLACEHOLDERS {
                if let Some(after) = rest.strip_prefix(name) {
                    pattern.push_str(&format!("(?:{value}|{})", regex::escape(name)));
                    rest = after;
                    continue 'scan;
                }
            }
            let next = rest.char_indices().nth(1).map_or(rest.len(), |(at, _)| at);
            pattern.push_str(&regex::escape(&rest[..next]));
            rest = &rest[next..];
        }
    }
    pattern.push('$');
    Regex::new(&pattern).expect("escaped template pattern")
}

fn cases_from_manifest(
    entry: &Value,
    files: &BTreeMap<String, Vec<u8>>,
    splits: &[Split],
    errors: &mut Vec<String>,
) -> Vec<Case> {
    let Some((bytes, file)) = checked_file(entry, files, "cases", errors) else {
        return Vec::new();
    };
    if let Err(error) = unique_keys(bytes) {
        errors.push(format!("{file}: {error}"));
        return Vec::new();
    }
    let value: Value = match serde_json::from_slice(bytes) {
        Ok(value) => value,
        Err(error) => {
            errors.push(format!("{file}: invalid JSON: {error}"));
            return Vec::new();
        }
    };
    if value.get("schema_version").and_then(Value::as_u64) != Some(SCHEMA_VERSION) {
        errors.push(format!("{file}: schema_version must be {SCHEMA_VERSION}"));
    }
    let Some(items) = value.get("cases").and_then(Value::as_array) else {
        errors.push(format!("{file}: no \"cases\" array"));
        return Vec::new();
    };
    let mut where_is: HashMap<&str, (&str, &str)> = HashMap::new();
    for split in splits {
        for record in &split.records {
            where_is.insert(&record.record_id, (&split.name, &record.group_id));
        }
    }
    let mut ids = BTreeSet::new();
    let mut cases = Vec::new();
    for item in items {
        let text = |key: &str| {
            item.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let case_id = text("case_id");
        if let Some(object) = item.as_object() {
            let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
            keys.sort_unstable();
            if keys != ["case_id", "kind", "reason", "records", "split", "tags"] {
                errors.push(format!(
                    "{file}: case {case_id:?}: fields must be exactly case_id, kind, split, \
                     records, reason, tags; found {keys:?}"
                ));
                continue;
            }
        } else {
            errors.push(format!("{file}: a case is not a JSON object"));
            continue;
        }
        let label = if case_id.is_empty() {
            "<no case_id>".to_owned()
        } else {
            case_id.clone()
        };
        if case_id.is_empty() || !ids.insert(case_id.clone()) {
            errors.push(format!(
                "{file}: case {label}: missing or duplicate case_id"
            ));
            continue;
        }
        let kind = match text("kind").as_str() {
            "must_link" => CaseKind::MustLink,
            "cannot_link" => CaseKind::CannotLink,
            other => {
                errors.push(format!("{file}: case {label}: unknown kind {other:?}"));
                continue;
            }
        };
        let split = text("split");
        // Every element must be a string: nothing is dropped
        let records: Vec<String> = item
            .get("records")
            .and_then(Value::as_array)
            .and_then(|r| {
                r.iter()
                    .map(|v| v.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
            })
            .unwrap_or_default();
        let [a, b] = <[String; 2]>::try_from(records).unwrap_or_default();
        if a.is_empty() || b.is_empty() || a == b {
            errors.push(format!("{file}: case {label}: needs two different records"));
            continue;
        }
        let reason = text("reason");
        if reason.trim().is_empty() {
            errors.push(format!("{file}: case {label}: empty reason"));
        }
        let mut found = Vec::new();
        for id in [&a, &b] {
            match where_is.get(id.as_str()) {
                None => errors.push(format!("{file}: case {label}: unknown record {id}")),
                Some((record_split, _)) if *record_split != split => errors.push(format!(
                    "{file}: case {label}: record {id} is in {record_split}, not {split:?}"
                )),
                Some((_, group)) => found.push(*group),
            }
        }
        if let [ga, gb] = found[..] {
            match (kind, ga == gb) {
                (CaseKind::MustLink, false) => errors.push(format!(
                    "{file}: case {label}: must_link records are in different gold groups"
                )),
                (CaseKind::CannotLink, true) => errors.push(format!(
                    "{file}: case {label}: cannot_link records are in the same gold group"
                )),
                _ => {}
            }
        }
        let tags: Vec<String> = match item.get("tags").and_then(Value::as_array).and_then(|t| {
            t.iter()
                .map(|v| v.as_str().filter(|tag| is_kebab(tag)).map(str::to_owned))
                .collect::<Option<Vec<_>>>()
        }) {
            Some(tags) => tags,
            None => {
                errors.push(format!(
                    "{file}: case {label}: tags must be an array of kebab-case strings"
                ));
                continue;
            }
        };
        cases.push(Case {
            case_id,
            kind,
            split,
            records: [a, b],
            reason,
            tags,
        });
    }
    if entry.get("count").and_then(Value::as_u64) != Some(items.len() as u64) {
        errors.push(format!(
            "manifest.json: cases count {:?} but the file has {}",
            entry.get("count"),
            items.len()
        ));
    }
    if cases.is_empty() && items.is_empty() {
        errors.push(format!("{file}: no cases"));
    }
    cases
}

/// The legacy set as a split, read-only: group headers `== id | pattern`, messages below,
/// `\e` for the empty message and `\xNN` for a byte, as `tests/accuracy.rs` reads it.
/// Record IDs are `legacy-NNNN` in file order.
pub fn legacy(text: &str) -> Split {
    let mut records = Vec::new();
    let mut group: Option<(String, String)> = None;
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix("== ") {
            let (id, expected) = header.split_once('|').expect("group header: id | pattern");
            group = Some((id.trim().to_owned(), expected.trim().to_owned()));
            continue;
        }
        let (group_id, expected_template) =
            group.clone().expect("a message before the first group");
        records.push(Record {
            record_id: format!("legacy-{:04}", records.len() + 1),
            group_id,
            message: legacy_unescape(line),
            expected_template,
            family: "legacy".to_owned(),
            tags: Vec::new(),
        });
    }
    Split {
        name: "legacy".to_owned(),
        sha256: sha256_hex(text.as_bytes()),
        records,
    }
}

/// The same unescaping as `tests/accuracy.rs` (kept identical on purpose, including that
/// `\xNN` becomes the character U+00NN).
fn legacy_unescape(line: &str) -> String {
    if line == "\\e" {
        return String::new();
    }
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("\\x") {
        out.push_str(&rest[..at]);
        match u8::from_str_radix(rest.get(at + 2..at + 4).unwrap_or(""), 16) {
            Ok(byte) => {
                out.push(char::from(byte));
                rest = &rest[at + 4..];
            }
            Err(_) => {
                out.push_str("\\x");
                rest = &rest[at + 2..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEV: &str = concat!(
        r#"{"record_id":"d-1","group_id":"g.a","message":"User 1 logged in","expected_template":"User <NUM> logged in","family":"auth","tags":["auth","rare"]}"#,
        "\n",
        r#"{"record_id":"d-2","group_id":"g.a","message":"User 22 logged in","expected_template":"User <NUM> logged in","family":"auth","tags":["auth","rare"]}"#,
        "\n",
        r#"{"record_id":"d-3","group_id":"g.b","message":"User 1 logged out","expected_template":"User <NUM> logged out","family":"auth","tags":["auth","singleton"]}"#,
        "\n"
    );

    fn cases_json(body: &str) -> String {
        format!(r#"{{"schema_version":1,"cases":[{body}]}}"#)
    }

    const ML: &str = r#"{"case_id":"ml-1","kind":"must_link","split":"development","records":["d-1","d-2"],"reason":"same event","tags":[]}"#;
    const CL: &str = r#"{"case_id":"cl-1","kind":"cannot_link","split":"development","records":["d-1","d-3"],"reason":"login vs logout","tags":[]}"#;

    /// A valid dataset, then `edit` applied to its files before the manifest is written.
    fn build(
        edit: impl FnOnce(&mut String, &mut String),
        manifest_edit: impl FnOnce(&mut Value),
    ) -> Result<Dataset, Vec<String>> {
        let mut dev = DEV.to_owned();
        let mut cases = cases_json(&format!("{ML},{CL}"));
        edit(&mut dev, &mut cases);
        let groups = dev
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter_map(|v| v.get("group_id").and_then(Value::as_str).map(str::to_owned))
            .collect::<HashSet<_>>()
            .len();
        let case_count = serde_json::from_str::<Value>(&cases)
            .ok()
            .and_then(|v| v.get("cases").and_then(Value::as_array).map(Vec::len))
            .unwrap_or(0);
        let mut manifest = serde_json::json!({
            "schema_version": 1,
            "dataset_version": "test",
            "labeling_policy_version": "1",
            "created": "2026-12-12",
            "review_status": "REVIEW_PENDING",
            "provenance": "unit test",
            "license": "MIT",
            "splits": [{"name": "development", "file": "development.jsonl",
                        "records": dev.lines().count(), "groups": groups,
                        "sha256": sha256_hex(dev.as_bytes())}],
            "cases": {"file": "cases.json", "count": case_count,
                      "sha256": sha256_hex(cases.as_bytes())}
        });
        manifest_edit(&mut manifest);
        let mut files = BTreeMap::new();
        files.insert("development.jsonl".to_owned(), dev.into_bytes());
        files.insert("cases.json".to_owned(), cases.into_bytes());
        parse(manifest.to_string().as_bytes(), &files)
    }

    fn errors(result: Result<Dataset, Vec<String>>) -> String {
        result.expect_err("must be rejected").join("\n")
    }

    /// Faz 01.1 (H06): serde_json would keep the last of two equal keys; the loader rejects them.
    #[test]
    fn duplicate_json_keys_are_rejected() {
        // A record with `group_id` twice: the second would silently move it to another group
        let twice = |dev: &mut String, _: &mut String| {
            *dev = dev.replacen(
                "\"group_id\":\"g.a\"",
                "\"group_id\":\"g.a\",\"group_id\":\"g.b\"",
                1,
            );
        };
        let e = errors(build(twice, |_| {}));
        assert!(e.contains(r#"duplicate key "group_id""#), "{e}");
        // The same key written with an escape
        let escaped = |dev: &mut String, _: &mut String| {
            *dev = dev.replacen(
                "\"family\":\"auth\"",
                "\"family\":\"auth\",\"fam\\u0069ly\":\"auth\"",
                1,
            );
        };
        assert!(errors(build(escaped, |_| {})).contains(r#"duplicate key "family""#));
        // A duplicate field in a case
        let case = |_: &mut String, cases: &mut String| {
            *cases = cases.replacen(
                "\"kind\":\"must_link\"",
                "\"kind\":\"must_link\",\"kind\":\"cannot_link\"",
                1,
            );
        };
        let e = errors(build(case, |_| {}));
        assert!(
            e.contains(r#"cases.json: duplicate key "kind" in object $.cases[0]"#),
            "{e}"
        );
        // A duplicate manifest field: rejected before anything else is read
        let e = parse(
            br#"{"schema_version":1,"review_status":"REVIEWED","review_status":"REVIEW_PENDING"}"#,
            &BTreeMap::new(),
        )
        .expect_err("rejected")
        .join("\n");
        assert!(
            e.contains(r#"manifest.json: duplicate key "review_status""#),
            "{e}"
        );
        // A message whose text looks like JSON with repeated keys is fine
        let text = |dev: &mut String, _: &mut String| {
            *dev = dev.replacen(
                "User 1 logged out",
                "User 1 logged out {\\\"a\\\":1,\\\"a\\\":2}",
                1,
            );
        };
        let e = build(text, |_| {}).err().unwrap_or_default().join("\n");
        assert!(!e.contains("duplicate key"), "{e}");
    }

    #[test]
    fn a_valid_dataset_loads() {
        let dataset = build(|_, _| {}, |_| {}).unwrap();
        assert_eq!(dataset.splits[0].records.len(), 3);
        assert_eq!(dataset.splits[0].group_count(), 2);
        assert_eq!(dataset.cases.len(), 2);
        assert_eq!(dataset.review_status, "REVIEW_PENDING");
    }

    #[test]
    fn broken_datasets_are_rejected() {
        let replace = |from: &'static str, to: &'static str| {
            move |dev: &mut String, _: &mut String| *dev = dev.replacen(from, to, 1)
        };
        // Duplicate record ID
        assert!(
            errors(build(replace("\"d-2\"", "\"d-1\""), |_| {}))
                .contains("duplicate record_id d-1")
        );
        // Missing field
        assert!(
            errors(build(replace(",\"family\":\"auth\"", ""), |_| {}))
                .contains("fields must be exactly")
        );
        // Unknown field (invalid metadata)
        assert!(
            errors(build(replace("\"tags\":", "\"extra\":1,\"tags\":"), |_| {}))
                .contains("fields must be exactly")
        );
        // Invalid JSON
        assert!(
            errors(build(
                replace("{\"record_id\":\"d-3\"", "{record_id:\"d-3\""),
                |_| {}
            ))
            .contains("invalid JSON")
        );
        // Empty group ID
        assert!(
            errors(build(
                replace("\"group_id\":\"g.b\"", "\"group_id\":\" \""),
                |_| {}
            ))
            .contains("empty \"group_id\"")
        );
        // Inconsistent template within a group
        assert!(
            errors(build(
                replace(
                    "\"User 22 logged in\",\"expected_template\":\"User <NUM> logged in\"",
                    "\"User 22 logged in\",\"expected_template\":\"User <*> logged in\""
                ),
                |_| {}
            ))
            .contains("inconsistent expected_template")
        );
        // A message that does not fit its template (a label typo)
        assert!(
            errors(build(
                replace("\"User 22 logged in\"", "\"User 22 logged on\""),
                |_| {}
            ))
            .contains("does not fit")
        );
        // Size tag that does not match the size
        assert!(
            errors(build(replace("\"singleton\"", "\"rare\""), |_| {}))
                .contains("does not match the group size")
        );
        // Length tags that do not match the template
        assert!(
            errors(build(
                replace("\"auth\",\"singleton\"", "\"auth\",\"singleton\",\"short\""),
                |_| {}
            ))
            .contains("tag \"short\"")
        );
        assert!(
            errors(build(
                replace("\"auth\",\"singleton\"", "\"auth\",\"singleton\",\"long\""),
                |_| {}
            ))
            .contains("tag \"long\"")
        );
        // Inconsistent family within a group
        assert!(
            errors(build(
                replace("\"User 22 logged in\",\"expected_template\":\"User <NUM> logged in\",\"family\":\"auth\"", "\"User 22 logged in\",\"expected_template\":\"User <NUM> logged in\",\"family\":\"queue\""),
                |_| {}
            ))
            .contains("inconsistent family")
        );
        // Surrounding white space and control characters in a message
        assert!(
            errors(build(
                replace("\"User 22 logged in\"", "\"User 22 logged in \""),
                |_| {}
            ))
            .contains("surrounding white space")
        );
        assert!(
            errors(build(
                replace("\"User 22 logged in\"", "\"User 22\\u0007 logged in\""),
                |_| {}
            ))
            .contains("control character")
        );
        // Bad tag
        assert!(
            errors(build(
                replace("\"auth\",\"rare\"]", "\"Auth\",\"rare\"]"),
                |_| {}
            ))
            .contains("kebab-case")
        );
    }

    #[test]
    fn broken_cases_are_rejected() {
        let cases =
            |body: &'static str| move |_: &mut String, c: &mut String| *c = cases_json(body);
        assert!(errors(build(cases(r#"{"case_id":"x","kind":"must_link","split":"development","records":["d-1","d-9"],"reason":"r","tags":[]}"#), |_| {})).contains("unknown record d-9"));
        assert!(errors(build(cases(r#"{"case_id":"x","kind":"must_link","split":"development","records":["d-1","d-3"],"reason":"r","tags":[]}"#), |_| {})).contains("different gold groups"));
        assert!(errors(build(cases(r#"{"case_id":"x","kind":"cannot_link","split":"development","records":["d-1","d-2"],"reason":"r","tags":[]}"#), |_| {})).contains("same gold group"));
        assert!(errors(build(cases(r#"{"case_id":"x","kind":"must_link","split":"evaluation","records":["d-1","d-2"],"reason":"r","tags":[]}"#), |_| {})).contains("is in development"));
        assert!(errors(build(cases(r#"{"case_id":"x","kind":"maybe","split":"development","records":["d-1","d-2"],"reason":"r","tags":[]}"#), |_| {})).contains("unknown kind"));
        assert!(
            errors(build(|_, c| *c = cases_json(&format!("{ML},{ML}")), |_| {}))
                .contains("duplicate case_id")
        );
        // A non-string record is not dropped
        assert!(errors(build(cases(r#"{"case_id":"x","kind":"must_link","split":"development","records":["d-1",null,"d-2"],"reason":"r","tags":[]}"#), |_| {})).contains("needs two different records"));
        // Bad or missing case tags, an unknown field
        assert!(errors(build(cases(r#"{"case_id":"x","kind":"must_link","split":"development","records":["d-1","d-2"],"reason":"r","tags":["Bad"]}"#), |_| {})).contains("kebab-case"));
        assert!(errors(build(cases(r#"{"case_id":"x","kind":"must_link","split":"development","records":["d-1","d-2"],"reason":"r"}"#), |_| {})).contains("fields must be exactly"));
        assert!(errors(build(cases(r#"{"case_id":"x","kind":"must_link","split":"development","records":["d-1","d-2"],"reason":"r","tags":[],"x":1}"#), |_| {})).contains("fields must be exactly"));
    }

    #[test]
    fn manifest_mismatches_are_rejected() {
        assert!(
            errors(build(|_, _| {}, |m| m["splits"][0]["records"] = 4.into()))
                .contains("records Some(4)")
        );
        assert!(
            errors(build(|_, _| {}, |m| m["splits"][0]["groups"] = 9.into()))
                .contains("groups Some(9)")
        );
        assert!(
            errors(build(|_, _| {}, |m| m["splits"][0]["sha256"] = "00".into()))
                .contains("SHA-256 does not match")
        );
        assert!(
            errors(build(|_, _| {}, |m| m["cases"]["count"] = 7.into())).contains("cases count")
        );
        assert!(
            errors(build(|_, _| {}, |m| m["splits"] = serde_json::json!([]))).contains("no splits")
        );
        assert!(
            errors(build(
                |_, _| {},
                |m| m["splits"][0]["name"] = "training".into()
            ))
            .contains("unknown split name")
        );
        assert!(
            errors(build(
                |_, _| {},
                |m| m["review_status"] = "APPROVED_BY_AI".into()
            ))
            .contains("unknown review_status")
        );
        assert!(
            errors(build(|_, _| {}, |m| m["schema_version"] = 2.into())).contains("schema_version")
        );
        // An empty split
        assert!(
            errors(build(
                |d, c| {
                    d.clear();
                    *c = cases_json("");
                },
                |_| {}
            ))
            .contains("empty")
        );
        assert!(errors(parse(b"{", &BTreeMap::new())).contains("invalid JSON"));
    }

    #[test]
    fn template_contract_matcher() {
        assert!(template_matches(
            "User <NUM> logged in",
            "User 381 logged in"
        ));
        assert!(!template_matches(
            "User <NUM> logged in",
            "User abc logged in"
        ));
        assert!(template_matches(
            "Backup at <TIME> done",
            "Backup at 2026-10-24 02:00:03 done"
        ));
        assert!(template_matches("Response time <*>", "Response time 120ms"));
        assert!(!template_matches(
            "Response time <*>",
            "Response time 120 ms"
        ));
        assert!(template_matches(
            "Call <URL> failed",
            "Call https://api.example.test/v1?x=1 failed"
        ));
        assert!(template_matches(
            "[tcp://<IP>:<NUM>]",
            "[tcp://192.0.2.1:6379]"
        ));
        assert!(template_matches(
            "Mail to <EMAIL>",
            "Mail to ali@example.test"
        ));
        assert!(template_matches(
            "Id <UUID>",
            "Id 3f2b8c1e-9d4a-4e7b-8a6f-1c2d3e4f5a6b"
        ));
        assert!(template_matches(
            "x (View: <PATH>)",
            "x (View: /var/www/a.blade.php)"
        ));
        // A placeholder written literally in a message, and literal regex characters
        assert!(template_matches(
            "Literal <NUM> and * and (a|b)",
            "Literal <NUM> and * and (a|b)"
        ));
        assert!(template_matches("", ""));
        assert!(!template_matches("Status 404", "Status 500"));
        assert!(template_matches(
            "Kullanıcı <NUM> giriş yaptı",
            "Kullanıcı 7 giriş yaptı"
        ));
    }

    #[test]
    fn legacy_set_reads_as_the_legacy_test_does() {
        let split = legacy(include_str!("../../data/accuracy.txt"));
        assert_eq!(split.records.len(), 182);
        assert_eq!(split.group_count(), 65);
        assert_eq!(split.records[0].record_id, "legacy-0001");
        assert!(split.records.iter().any(|r| r.message.is_empty()));
        assert!(split.records.iter().any(|r| r.message.contains('\u{1b}')));
    }
}
