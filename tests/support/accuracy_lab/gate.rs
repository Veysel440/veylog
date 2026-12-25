//! The quality gate of the gated profiles (Faz 01.1): validation of the baseline document and of
//! the current payload, coverage of the experiment matrix, and the separate statuses of a report.
//!
//! Everything is checked on the raw JSON, before `comparison::view` normalizes it: a missing,
//! duplicated or malformed field is an error, never an empty list or an empty string. The gate is
//! one function, [`evaluate`]; the smoke and full tests and the failure-scenario tests all go
//! through it, so a scenario shown to stop the gate stops the real profiles too.
//!
//! Statuses, kept apart (see `docs/accuracy-lab.md`, "Statuses"):
//!
//! - `execution_status`: `COMPLETED`, `FAILED` (a run did not complete or the payload is
//!   invalid) or `NOT_RUN` (no run was executed);
//! - `dataset_review_status` and `baseline_review_status`: `REVIEW_PENDING` or `REVIEWED`
//!   (`MISSING` when there is no baseline file);
//! - `comparison_status`: `IDENTICAL`, `CHANGED`, `REGRESSION`, `INCOMPARABLE`,
//!   `INVALID_BASELINE`, `MISSING_BASELINE` or `NOT_RUN` (no baseline and none required);
//! - `overall_status`: `PASS`, `REVIEW_PENDING`, `FAIL`, `INCOMPARABLE` or `NOT_RUN`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::comparison;
use super::dataset::{CaseKind, Dataset};
use super::ordering::Order;
use super::report::{self, REPORT_SCHEMA_VERSION};
use super::sha256::sha256_hex;

/// The metrics every run carries, in the report's order.
pub const REQUIRED_METRICS: [&str; 11] = [
    "precision",
    "recall",
    "f1",
    "exact_groups",
    "record_grouping",
    "legacy_template",
    "strict_template",
    "rare_groups",
    "must_link",
    "cannot_link",
    "singletons",
];

/// The fields of a run that the comparison reads; all are required.
const RUN_FIELDS: [&str; 17] = [
    "split",
    "order_id",
    "seed",
    "order_sha256",
    "records",
    "groups",
    "clusters",
    "first_pass_clusters",
    "second_pass",
    "pairs",
    "metrics",
    "false_merge_count",
    "false_split_count",
    "false_merges",
    "false_splits",
    "template_misses",
    "cases",
];

/// The keys every baseline document has.
const BASELINE_KEYS: [&str; 5] = ["environment", "note", "payload", "payload_sha256", "review"];
/// The key a person adds when accepting a baseline (H09); required for `REVIEWED`.
const REVIEW_RECORD: &str = "review_record";
/// The fields of a review record, all non-empty strings.
const REVIEW_RECORD_FIELDS: [&str; 3] = ["reviewed_by", "reviewed_on", "decision_record"];

/// The review values a person may set; nothing else is accepted.
pub const REVIEW_VALUES: [&str; 2] = ["REVIEW_PENDING", "REVIEWED"];

/// What a valid payload of a dataset must contain.
#[derive(Debug, Clone)]
pub struct Expectation {
    pub manifest_sha256: String,
    pub splits: BTreeMap<String, SplitExpectation>,
    /// The order IDs of the full profile with their seeds: the whole matrix a baseline covers.
    pub full_orders: Vec<(String, Option<u64>)>,
}

#[derive(Debug, Clone)]
pub struct SplitExpectation {
    pub records: u64,
    pub groups: u64,
    /// Every gold group by ID: what the findings of a run are checked against.
    pub gold: BTreeMap<String, GoldGroup>,
    pub cases: BTreeMap<String, CaseKind>,
}

#[derive(Debug, Clone)]
pub struct GoldGroup {
    pub records: u64,
    pub expected_template: String,
}

impl Expectation {
    pub fn from_dataset(dataset: &Dataset) -> Expectation {
        let splits = dataset
            .splits
            .iter()
            .map(|s| {
                let cases = dataset
                    .cases
                    .iter()
                    .filter(|c| c.split == s.name)
                    .map(|c| (c.case_id.clone(), c.kind))
                    .collect();
                let mut gold: BTreeMap<String, GoldGroup> = BTreeMap::new();
                for record in &s.records {
                    gold.entry(record.group_id.clone())
                        .or_insert_with(|| GoldGroup {
                            records: 0,
                            expected_template: record.expected_template.clone(),
                        })
                        .records += 1;
                }
                let expectation = SplitExpectation {
                    records: s.records.len() as u64,
                    groups: s.group_count() as u64,
                    gold,
                    cases,
                };
                (s.name.clone(), expectation)
            })
            .collect();
        Expectation {
            manifest_sha256: dataset.manifest_sha256.clone(),
            splits,
            full_orders: Order::full()
                .into_iter()
                .map(|o| (o.id(), o.seed()))
                .collect(),
        }
    }

    /// The (split, order ID) keys of a profile with these orders.
    pub fn matrix(&self, orders: &[Order]) -> BTreeSet<(String, String)> {
        self.splits
            .keys()
            .flat_map(|split| orders.iter().map(move |o| (split.clone(), o.id())))
            .collect()
    }

    fn full_matrix(&self) -> BTreeSet<(String, String)> {
        self.splits
            .keys()
            .flat_map(|split| {
                self.full_orders
                    .iter()
                    .map(move |(order, _)| (split.clone(), order.clone()))
            })
            .collect()
    }
}

fn is_sha256(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// A count: a non-negative integer, or a decimal string for values beyond `u64`.
fn count(value: &Value) -> Option<u128> {
    match value {
        Value::Number(n) => n.as_u64().map(u128::from),
        Value::String(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => None,
    }
}

/// The run keys of a payload, with the errors of keys that are missing, malformed or repeated.
pub fn run_keys(payload: &Value) -> (Vec<(String, String)>, Vec<String>) {
    let mut keys = Vec::new();
    let mut errors = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, run) in payload["runs"].as_array().into_iter().flatten().enumerate() {
        match (
            run.get("split").and_then(Value::as_str),
            run.get("order_id").and_then(Value::as_str),
        ) {
            (Some(split), Some(order)) if !split.is_empty() && !order.is_empty() => {
                let key = (split.to_owned(), order.to_owned());
                if !seen.insert(key.clone()) {
                    errors.push(format!("runs[{i}]: duplicate run {split} {order}"));
                }
                keys.push(key);
            }
            _ => errors.push(format!(
                "runs[{i}]: split or order_id missing or not a string"
            )),
        }
    }
    (keys, errors)
}

/// Validates a report payload or its view against the dataset. Returns every error found.
pub fn validate_payload(payload: &Value, expected: &Expectation) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(object) = payload.as_object() else {
        return vec!["payload: not a JSON object".to_owned()];
    };
    for key in [
        "schema_version",
        "status",
        "protocol",
        "engine",
        "dataset",
        "runs",
    ] {
        if !object.contains_key(key) {
            errors.push(format!("payload: missing {key}"));
        }
    }
    if payload["schema_version"].as_u64() != Some(REPORT_SCHEMA_VERSION) {
        errors.push(format!(
            "payload: schema_version must be {REPORT_SCHEMA_VERSION}, found {}",
            payload["schema_version"]
        ));
    }
    for key in [
        "metrics_version",
        "ordering_version",
        "adapter_version",
        "template_comparison",
    ] {
        if payload["protocol"].get(key).is_none_or(Value::is_null) {
            errors.push(format!("payload: protocol.{key} missing"));
        }
    }
    if !payload["engine"]["settings"].is_object() {
        errors.push("payload: engine.settings missing".to_owned());
    }
    if !is_sha256(&payload["dataset"]["manifest_sha256"]) {
        errors.push("payload: dataset.manifest_sha256 missing or not a SHA-256".to_owned());
    }
    let Some(runs) = payload["runs"].as_array() else {
        errors.push("payload: runs is not an array".to_owned());
        return errors;
    };
    if runs.is_empty() {
        errors.push("payload: no runs".to_owned());
    }
    errors.extend(run_keys(payload).1);
    for (i, run) in runs.iter().enumerate() {
        validate_run(&format!("runs[{i}]"), run, expected, &mut errors);
    }
    errors
}

fn validate_run(at: &str, run: &Value, expected: &Expectation, errors: &mut Vec<String>) {
    let Some(object) = run.as_object() else {
        errors.push(format!("{at}: not an object"));
        return;
    };
    for key in RUN_FIELDS {
        if !object.contains_key(key) {
            errors.push(format!("{at}: missing {key}"));
        }
    }
    let split = run["split"].as_str().unwrap_or("");
    let order = run["order_id"].as_str().unwrap_or("");
    let at = format!("{at} ({split} {order})");
    // A baseline run that failed is no reference; a current one fails the execution
    if run["status"] != "COMPLETED" {
        errors.push(format!("{at}: status is not COMPLETED"));
    }
    let Some(split_expected) = expected.splits.get(split) else {
        errors.push(format!("{at}: unknown split {split:?}"));
        return;
    };
    match expected.full_orders.iter().find(|(id, _)| id == order) {
        None => errors.push(format!("{at}: unknown order {order:?}")),
        Some((_, seed)) if run["seed"] != json!(seed) => {
            errors.push(format!(
                "{at}: seed {} does not match the order",
                run["seed"]
            ));
        }
        Some(_) => {}
    }
    if !is_sha256(&run["order_sha256"]) {
        errors.push(format!("{at}: order_sha256 missing or not a SHA-256"));
    }
    let records = run["records"].as_u64();
    let groups = run["groups"].as_u64();
    if records != Some(split_expected.records) {
        errors.push(format!(
            "{at}: records {} != {}",
            run["records"], split_expected.records
        ));
    }
    if groups != Some(split_expected.groups) {
        errors.push(format!(
            "{at}: groups {} != {}",
            run["groups"], split_expected.groups
        ));
    }
    let clusters = run["clusters"].as_u64();
    match (
        clusters,
        run["first_pass_clusters"].as_u64(),
        run["second_pass"].as_bool(),
    ) {
        (Some(c), Some(first), Some(second)) => {
            if c == 0 || c > split_expected.records {
                errors.push(format!("{at}: clusters {c} out of range"));
            }
            if !second && c != first {
                errors.push(format!(
                    "{at}: without a second pass clusters must equal first_pass_clusters"
                ));
            }
        }
        _ => errors.push(format!(
            "{at}: clusters, first_pass_clusters or second_pass malformed"
        )),
    }

    // Pair counts and the ratios built from them
    let pair = |key: &str| count(&run["pairs"][key]);
    let pairs = (
        pair("tp"),
        pair("fp"),
        pair("fn"),
        pair("predicted_positive"),
        pair("gold_positive"),
    );
    let (Some(tp), Some(fp), Some(fn_), Some(pp), Some(gp)) = pairs else {
        errors.push(format!("{at}: pairs malformed"));
        return;
    };
    if tp.checked_add(fp) != Some(pp) || tp.checked_add(fn_) != Some(gp) {
        errors.push(format!(
            "{at}: pairs inconsistent (TP+FP != predicted or TP+FN != gold)"
        ));
    }
    let Some(metrics) = run["metrics"].as_object() else {
        errors.push(format!("{at}: metrics is not an object"));
        return;
    };
    let mut ratios = BTreeMap::new();
    for name in REQUIRED_METRICS {
        let Some(ratio) = metrics.get(name) else {
            errors.push(format!("{at}: metric {name} missing"));
            continue;
        };
        match (count(&ratio["numerator"]), count(&ratio["denominator"])) {
            (Some(n), Some(d)) if n <= d => {
                // `value` is optional: the baseline (`comparison::view`) keeps the exact ratio only,
                // and the comparison never reads `value`; where present it must match
                if let Some(value) = ratio.get("value") {
                    let expected_value = (d > 0).then_some(n as f64 / d as f64);
                    let ok = match (value.as_f64(), expected_value) {
                        (None, None) => value.is_null(),
                        (Some(v), Some(e)) => (v - e).abs() <= 1e-12 * e.abs().max(1.0),
                        _ => false,
                    };
                    if !ok {
                        errors.push(format!("{at}: metric {name} value {value} != {n}/{d}"));
                    }
                }
                ratios.insert(name, (n, d));
            }
            _ => errors.push(format!(
                "{at}: metric {name} numerator/denominator malformed"
            )),
        }
    }
    for name in metrics.keys() {
        if !REQUIRED_METRICS.contains(&name.as_str()) {
            errors.push(format!("{at}: unknown metric {name}"));
        }
    }
    // Ratio mismatches go to their own list: the closure holds it while the checks below run
    let mut ratio_errors = Vec::new();
    let mut expect_ratio = |name: &str, n: Option<u128>, d: Option<u128>| {
        if let Some(&(rn, rd)) = ratios.get(name)
            && (n.is_some_and(|n| n != rn) || d.is_some_and(|d| d != rd))
        {
            ratio_errors.push(format!(
                "{at}: metric {name} {rn}/{rd} does not match the run ({}/{})",
                n.map_or("?".to_owned(), |n| n.to_string()),
                d.map_or("?".to_owned(), |d| d.to_string())
            ));
        }
    };
    let twice = tp.saturating_mul(2);
    expect_ratio("precision", Some(tp), Some(pp));
    expect_ratio("recall", Some(tp), Some(gp));
    expect_ratio(
        "f1",
        Some(twice),
        Some(twice.saturating_add(fp).saturating_add(fn_)),
    );
    let groups = groups.map(u128::from);
    let misses = run["template_misses"].as_array().map(|m| m.len() as u128);
    expect_ratio(
        "strict_template",
        groups.zip(misses).map(|(g, m)| g.saturating_sub(m)),
        groups,
    );
    match recomputed(run, split_expected) {
        Ok(counts) => {
            for (name, (n, d)) in counts {
                expect_ratio(name, Some(n), Some(d));
            }
        }
        Err(found) => errors.extend(found.into_iter().map(|e| format!("{at}: {e}"))),
    }
    let gold_pairs: u128 = split_expected
        .gold
        .values()
        .map(|g| u128::from(g.records) * u128::from(g.records - 1) / 2)
        .sum();
    if gp != gold_pairs {
        errors.push(format!(
            "{at}: gold_positive {gp} does not match the dataset ({gold_pairs})"
        ));
    }

    // Findings
    for (list, count_key) in [
        ("false_merges", "false_merge_count"),
        ("false_splits", "false_split_count"),
    ] {
        match run[list].as_array() {
            Some(items) => {
                if run[count_key].as_u64() != Some(items.len() as u64) {
                    errors.push(format!("{at}: {count_key} does not match {list}"));
                }
                for (k, item) in items.iter().enumerate() {
                    let ok = if list == "false_merges" {
                        item["groups"].as_array().is_some_and(|g| {
                            g.len() >= 2 && g.iter().all(|g| g["group_id"].as_str().is_some())
                        })
                    } else {
                        item["group_id"].as_str().is_some()
                    };
                    if !ok {
                        errors.push(format!("{at}: {list}[{k}] malformed"));
                    }
                }
            }
            None => errors.push(format!("{at}: {list} is not an array")),
        }
    }
    if let Some(misses) = run["template_misses"].as_array()
        && misses.iter().any(|m| m["group_id"].as_str().is_none())
    {
        errors.push(format!("{at}: template_misses malformed"));
    }

    // Critical cases: each case of the split exactly once, in exactly one list
    let mut outcome: BTreeMap<String, bool> = BTreeMap::new();
    for (list, passed) in [("passed", true), ("failed", false)] {
        let Some(ids) = run["cases"][list].as_array() else {
            errors.push(format!("{at}: cases.{list} is not an array"));
            continue;
        };
        for id in ids {
            let Some(id) = id.as_str() else {
                errors.push(format!("{at}: cases.{list} has a non-string entry"));
                continue;
            };
            match outcome.insert(id.to_owned(), passed) {
                Some(before) if before == passed => {
                    errors.push(format!("{at}: case {id} listed twice in cases.{list}"));
                }
                Some(_) => errors.push(format!("{at}: case {id} is both passed and failed")),
                None => {}
            }
            if !split_expected.cases.contains_key(id) {
                errors.push(format!("{at}: unknown case {id}"));
            }
        }
    }
    for id in split_expected.cases.keys() {
        if !outcome.contains_key(id) {
            errors.push(format!("{at}: case {id} missing"));
        }
    }
    for (name, kind) in [
        ("must_link", CaseKind::MustLink),
        ("cannot_link", CaseKind::CannotLink),
    ] {
        let of_kind = split_expected.cases.iter().filter(|(_, k)| **k == kind);
        let total = of_kind.clone().count() as u128;
        let passed = of_kind
            .filter(|(id, _)| outcome.get(*id) == Some(&true))
            .count() as u128;
        expect_ratio(name, Some(passed), Some(total));
    }
    errors.extend(ratio_errors);
}

/// Metric → its numerator and denominator.
type Counts = Vec<(&'static str, (u128, u128))>;

/// The ratios of whole groups, computed again from the findings of the run and the dataset's group
/// sizes and templates: a numerator edited on its own does not match them.
///
/// A group is exact if it is in no false merge and in no false split. A group that is not exact can
/// still have the expected template in its largest cluster: it is a strict template miss whose
/// actual pattern is the expected one, and it counts for `legacy_template` only.
fn recomputed(run: &Value, expected: &SplitExpectation) -> Result<Counts, Vec<String>> {
    let mut errors = Vec::new();
    let mut inexact: BTreeSet<&str> = BTreeSet::new();
    let list = |key: &str| run[key].as_array().into_iter().flatten();
    let merged = list("false_merges")
        .flat_map(|merge| merge["groups"].as_array().into_iter().flatten())
        .map(|group| ("false_merges", group));
    let split = list("false_splits").map(|group| ("false_splits", group));
    for (key, group) in merged.chain(split) {
        // An ID that is missing or not a string is reported with the lists themselves
        let Some(id) = group["group_id"].as_str() else {
            continue;
        };
        if expected.gold.contains_key(id) {
            inexact.insert(id);
        } else {
            errors.push(format!("{key}: unknown group {id}"));
        }
    }
    let mut missed: BTreeSet<&str> = BTreeSet::new();
    let mut legacy_misses = 0;
    for miss in list("template_misses") {
        let Some(id) = miss["group_id"].as_str() else {
            continue;
        };
        let Some(gold) = expected.gold.get(id) else {
            errors.push(format!("template_misses: unknown group {id}"));
            continue;
        };
        if !missed.insert(id) {
            errors.push(format!("template_misses: group {id} listed twice"));
        }
        match miss["actual"].as_str() {
            Some(actual) if actual == gold.expected_template => {
                if !inexact.contains(id) {
                    errors.push(format!(
                        "template_misses: group {id} is exact and has the expected template"
                    ));
                }
            }
            Some(_) => legacy_misses += 1,
            None => errors.push(format!("template_misses: group {id} has no actual pattern")),
        }
    }
    // A strict hit needs an exact group
    for id in inexact.difference(&missed) {
        errors.push(format!(
            "template_misses: group {id} is merged or split but not listed"
        ));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let of = |sizes: std::ops::RangeInclusive<u64>| -> (u128, u128) {
        let groups = expected
            .gold
            .iter()
            .filter(|(_, g)| sizes.contains(&g.records));
        let exact = groups
            .clone()
            .filter(|(id, _)| !inexact.contains(id.as_str()));
        (exact.count() as u128, groups.count() as u128)
    };
    let total = expected.gold.len() as u128;
    let exact_records: u64 = expected
        .gold
        .iter()
        .filter(|(id, _)| !inexact.contains(id.as_str()))
        .map(|(_, g)| g.records)
        .sum();
    Ok(vec![
        ("exact_groups", of(1..=u64::MAX)),
        (
            "record_grouping",
            (u128::from(exact_records), u128::from(expected.records)),
        ),
        ("legacy_template", (total - legacy_misses, total)),
        ("rare_groups", of(2..=3)),
        ("singletons", of(1..=1)),
    ])
}

/// Validates a baseline document: exact keys, review value, digest, payload, and the complete
/// full matrix. Returns the payload and the review value.
pub fn validate_baseline(
    document: &Value,
    expected: &Expectation,
) -> Result<(Value, String), Vec<String>> {
    let mut errors = Vec::new();
    let Some(object) = document.as_object() else {
        return Err(vec!["baseline: not a JSON object".to_owned()]);
    };
    for key in BASELINE_KEYS {
        if !object.contains_key(key) {
            errors.push(format!("baseline: missing {key}"));
        }
    }
    for key in object.keys() {
        if !BASELINE_KEYS.contains(&key.as_str()) && key != REVIEW_RECORD {
            errors.push(format!("baseline: unknown key {key}"));
        }
    }
    let review = document["review"].as_str().unwrap_or("").to_owned();
    if !REVIEW_VALUES.contains(&review.as_str()) {
        errors.push(format!("baseline: unknown review {:?}", document["review"]));
    }
    // Provenance (H09): an accepted baseline was measured on a clean, known commit and says who
    // accepted it, when, and where the decision is written. A pending one may carry the history
    // of how it was made (the v1 baseline was measured on a dirty tree) and is kept as evidence.
    let environment = &document["environment"];
    if review == "REVIEWED" {
        let commit = environment["commit"].as_str().unwrap_or("");
        if !(commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit())) {
            errors.push("baseline: a REVIEWED baseline needs the full commit hash".to_owned());
        }
        if environment["dirty"] != Value::Bool(false) {
            errors.push(
                "baseline: a REVIEWED baseline must be measured on a clean working tree".to_owned(),
            );
        }
        for field in REVIEW_RECORD_FIELDS {
            if document[REVIEW_RECORD][field]
                .as_str()
                .is_none_or(|s| s.trim().is_empty())
            {
                errors.push(format!(
                    "baseline: a REVIEWED baseline needs {REVIEW_RECORD}.{field}"
                ));
            }
        }
    } else if object.contains_key(REVIEW_RECORD) {
        errors.push(format!(
            "baseline: {REVIEW_RECORD} on a baseline that is not REVIEWED"
        ));
    }
    let payload = document["payload"].clone();
    let digest = sha256_hex(report::canonical(&payload).as_bytes());
    if document["payload_sha256"].as_str() != Some(digest.as_str()) {
        errors.push("baseline: payload_sha256 does not match the payload".to_owned());
    }
    errors.extend(
        validate_payload(&payload, expected)
            .into_iter()
            .map(|e| format!("baseline {e}")),
    );
    // A baseline covers the whole full matrix, exactly once
    let (keys, _) = run_keys(&payload);
    let present: BTreeSet<_> = keys.into_iter().collect();
    for (split, order) in expected.full_matrix().difference(&present) {
        errors.push(format!("baseline: run {split} {order} missing"));
    }
    if errors.is_empty() {
        Ok((payload, review))
    } else {
        Err(errors)
    }
}

/// The baseline file as read: missing, unusable, or a JSON document (not yet validated).
#[derive(Debug, Clone)]
pub enum BaselineFile {
    Missing,
    Invalid(String),
    Document(Value),
}

impl BaselineFile {
    /// From the file's text (`None`: no file). Duplicate keys and invalid JSON make it invalid.
    pub fn from_text(text: Option<&str>) -> BaselineFile {
        let Some(text) = text else {
            return BaselineFile::Missing;
        };
        if let Err(error) = super::json_keys::check(text) {
            return BaselineFile::Invalid(format!("baseline: {error}"));
        }
        match serde_json::from_str(text) {
            Ok(value) => BaselineFile::Document(value),
            Err(error) => BaselineFile::Invalid(format!("baseline: invalid JSON: {error}")),
        }
    }
}

/// What a gated profile requires of the baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// The smoke and full profiles: no baseline is a failure.
    Required,
    /// Only the baseline candidate: it may make the first baseline.
    Optional,
}

/// The result of the gate for one profile.
#[derive(Debug, Clone)]
pub struct Gate {
    pub execution_status: &'static str,
    pub dataset_review_status: String,
    pub baseline_review_status: String,
    pub comparison_status: String,
    pub overall_status: &'static str,
    /// Why the gate failed; empty when it passed.
    pub errors: Vec<String>,
    pub comparison: Option<Value>,
}

impl Gate {
    /// Whether a gated test may pass: the technical gates hold. `REVIEW_PENDING` passes; the
    /// human review is a separate gate (phase closing), not a test.
    pub fn passes(&self) -> bool {
        self.errors.is_empty() && matches!(self.overall_status, "PASS" | "REVIEW_PENDING")
    }

    pub fn json(&self) -> Value {
        json!({
            "gate_version": 1,
            "execution_status": self.execution_status,
            "dataset_review_status": self.dataset_review_status,
            "baseline_review_status": self.baseline_review_status,
            "comparison_status": self.comparison_status,
            "overall_status": self.overall_status,
            "errors": self.errors,
        })
    }
}

/// The overall status from the separate ones. A technical failure wins over a pending review;
/// `PASS` needs both reviews and an identical comparison. A change without a regression is not
/// `PASS`: the accepted baseline no longer describes the engine until a person accepts a new one.
pub fn overall_status(
    execution: &str,
    dataset_review: &str,
    baseline_review: &str,
    comparison: &str,
) -> &'static str {
    match execution {
        "NOT_RUN" => return "NOT_RUN",
        "COMPLETED" => {}
        _ => return "FAIL",
    }
    match comparison {
        "REGRESSION" | "INVALID_BASELINE" | "MISSING_BASELINE" => "FAIL",
        "INCOMPARABLE" => "INCOMPARABLE",
        "IDENTICAL" if dataset_review == "REVIEWED" && baseline_review == "REVIEWED" => "PASS",
        // Against an accepted baseline any change fails until a new one is reviewed: a lower
        // metric must not pass just because it is not a regression by the comparison's rules
        "CHANGED" if dataset_review == "REVIEWED" && baseline_review == "REVIEWED" => "FAIL",
        "IDENTICAL" | "CHANGED" | "NOT_RUN" => "REVIEW_PENDING",
        _ => "FAIL",
    }
}

/// The gate of one profile run: validates the current payload and its matrix, validates the
/// baseline, compares, checks the coverage of the comparison, and sets every status.
pub fn evaluate(
    baseline: &BaselineFile,
    current: &Value,
    orders: &[Order],
    expected: &Expectation,
    need: Need,
) -> Gate {
    let mut errors = Vec::new();
    let dataset_review_status = current["dataset"]["review_status"]
        .as_str()
        .filter(|s| REVIEW_VALUES.contains(s))
        .unwrap_or("INVALID")
        .to_owned();
    if dataset_review_status == "INVALID" {
        errors.push("current: dataset.review_status missing or unknown".to_owned());
    }

    // The current payload: valid, and exactly the profile's matrix
    // Not run: an empty run list. A payload without a run list is not "not run" but invalid.
    let runs = current["runs"].as_array().map(Vec::len);
    let mut execution_status = match runs {
        Some(0) => "NOT_RUN",
        Some(_) => "COMPLETED",
        None => "FAILED",
    };
    let runs = runs.unwrap_or(0);
    let mut current_errors = validate_payload(current, expected);
    // The current payload measures this dataset (the baseline's digest is the comparison's
    // business: a different one there is INCOMPARABLE, not invalid)
    if current["dataset"]["manifest_sha256"].as_str() != Some(expected.manifest_sha256.as_str()) {
        current_errors
            .push("payload: dataset.manifest_sha256 is not the loaded dataset's".to_owned());
    }
    let (keys, _) = run_keys(current);
    let present: BTreeSet<_> = keys.into_iter().collect();
    let wanted = expected.matrix(orders);
    let mut matrix_errors: Vec<String> = wanted
        .difference(&present)
        .map(|(s, o)| format!("current: run {s} {o} missing"))
        .collect();
    matrix_errors.extend(
        present
            .difference(&wanted)
            .map(|(s, o)| format!("current: run {s} {o} not in the profile")),
    );
    let incomplete = current["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|r| r["status"] != "COMPLETED");
    if runs > 0 && (!current_errors.is_empty() || !matrix_errors.is_empty() || incomplete) {
        execution_status = "FAILED";
    }
    errors.extend(current_errors.into_iter().map(|e| format!("current {e}")));
    errors.extend(matrix_errors);
    if incomplete {
        errors.push("current: a run did not complete".to_owned());
    }

    // The baseline
    let (baseline_review_status, comparison_status, comparison) = match baseline {
        BaselineFile::Missing if need == Need::Optional => {
            ("MISSING".to_owned(), "NOT_RUN".to_owned(), None)
        }
        BaselineFile::Missing => {
            errors.push("baseline: missing; the profile is gated on it".to_owned());
            ("MISSING".to_owned(), "MISSING_BASELINE".to_owned(), None)
        }
        BaselineFile::Invalid(error) => {
            errors.push(error.clone());
            ("INVALID".to_owned(), "INVALID_BASELINE".to_owned(), None)
        }
        BaselineFile::Document(document) => match validate_baseline(document, expected) {
            Err(baseline_errors) => {
                errors.extend(baseline_errors);
                let review = document["review"]
                    .as_str()
                    .filter(|s| REVIEW_VALUES.contains(s))
                    .unwrap_or("INVALID")
                    .to_owned();
                (review, "INVALID_BASELINE".to_owned(), None)
            }
            Ok((payload, review)) => {
                let mut result = comparison::compare(&payload, current);
                result["baseline_review"] = Value::from(review.clone());
                // Coverage: every current run compared; a full profile compares the whole
                // baseline, a smaller one leaves out exactly the baseline runs it does not have
                let listed = |key: &str| -> BTreeSet<String> {
                    result[key]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                };
                let not_in_baseline = listed("not_in_baseline");
                if !not_in_baseline.is_empty() {
                    errors.push(format!(
                        "comparison: runs not in the baseline: {not_in_baseline:?}"
                    ));
                }
                let allowed_missing: BTreeSet<String> = expected
                    .full_matrix()
                    .difference(&wanted)
                    .map(|(s, o)| format!("{s} {o}"))
                    .collect();
                let missing = listed("missing_in_current");
                if missing != allowed_missing {
                    errors.push(format!(
                        "comparison: baseline runs left out {missing:?}, expected {allowed_missing:?}"
                    ));
                }
                let status = result["status"]
                    .as_str()
                    .unwrap_or("INCOMPARABLE")
                    .to_owned();
                match status.as_str() {
                    "INCOMPARABLE" => {
                        errors.push(format!("comparison: INCOMPARABLE: {}", result["reasons"]))
                    }
                    "REGRESSION" => errors.push(format!(
                        "comparison: regressions against the baseline: {}",
                        result["regressions"]
                    )),
                    _ => {}
                }
                (review, status, Some(result))
            }
        },
    };
    let mut overall = overall_status(
        execution_status,
        &dataset_review_status,
        &baseline_review_status,
        &comparison_status,
    );
    // Any error left (coverage, invalid review values, a bad baseline next to a run that did not
    // happen) fails the gate whatever the statuses say
    if !errors.is_empty() && matches!(overall, "PASS" | "REVIEW_PENDING" | "NOT_RUN") {
        overall = "FAIL";
    }
    Gate {
        execution_status,
        dataset_review_status,
        baseline_review_status,
        comparison_status,
        overall_status: overall,
        errors,
        comparison,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_matrix() {
        let cases = [
            // execution, dataset, baseline, comparison → overall
            (
                "COMPLETED",
                "REVIEW_PENDING",
                "REVIEW_PENDING",
                "IDENTICAL",
                "REVIEW_PENDING",
            ),
            (
                "COMPLETED",
                "REVIEWED",
                "REVIEW_PENDING",
                "IDENTICAL",
                "REVIEW_PENDING",
            ),
            (
                "COMPLETED",
                "REVIEW_PENDING",
                "REVIEWED",
                "IDENTICAL",
                "REVIEW_PENDING",
            ),
            ("COMPLETED", "REVIEWED", "REVIEWED", "IDENTICAL", "PASS"),
            // A change against an accepted baseline fails until a new one is reviewed
            ("COMPLETED", "REVIEWED", "REVIEWED", "CHANGED", "FAIL"),
            (
                "COMPLETED",
                "REVIEW_PENDING",
                "REVIEW_PENDING",
                "CHANGED",
                "REVIEW_PENDING",
            ),
            ("COMPLETED", "REVIEWED", "REVIEWED", "REGRESSION", "FAIL"),
            (
                "COMPLETED",
                "REVIEWED",
                "REVIEWED",
                "INVALID_BASELINE",
                "FAIL",
            ),
            (
                "COMPLETED",
                "REVIEWED",
                "MISSING",
                "MISSING_BASELINE",
                "FAIL",
            ),
            (
                "COMPLETED",
                "REVIEWED",
                "REVIEWED",
                "INCOMPARABLE",
                "INCOMPARABLE",
            ),
            (
                "COMPLETED",
                "REVIEW_PENDING",
                "MISSING",
                "NOT_RUN",
                "REVIEW_PENDING",
            ),
            ("NOT_RUN", "REVIEWED", "REVIEWED", "NOT_RUN", "NOT_RUN"),
            ("FAILED", "REVIEWED", "REVIEWED", "IDENTICAL", "FAIL"),
            (
                "COMPLETED",
                "REVIEWED",
                "REVIEWED",
                "SOMETHING_ELSE",
                "FAIL",
            ),
        ];
        for (execution, dataset, baseline, comparison, overall) in cases {
            assert_eq!(
                overall_status(execution, dataset, baseline, comparison),
                overall,
                "{execution} {dataset} {baseline} {comparison}"
            );
        }
    }

    #[test]
    fn only_review_values_count_as_reviewed() {
        // A misspelled or lower-case review is never PASS
        for review in ["reviewed", "REVIEWED ", "APPROVED", ""] {
            assert_ne!(
                overall_status("COMPLETED", review, "REVIEWED", "IDENTICAL"),
                "PASS"
            );
            assert_ne!(
                overall_status("COMPLETED", "REVIEWED", review, "IDENTICAL"),
                "PASS"
            );
        }
    }

    #[test]
    fn counts_accept_integers_and_digit_strings_only() {
        assert_eq!(count(&json!(3)), Some(3));
        assert_eq!(
            count(&json!("18446744073709551616")),
            Some(18_446_744_073_709_551_616)
        );
        for bad in [
            json!(-1),
            json!(1.5),
            json!(""),
            json!("1e3"),
            json!(null),
            json!([]),
        ] {
            assert_eq!(count(&bad), None, "{bad}");
        }
    }
}
