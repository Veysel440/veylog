//! The Accuracy Lab (Faz 01): runs the lab's own unit tests and the smoke profile on every
//! `cargo test`; the full and stress profiles are `#[ignore]`d. See `docs/accuracy-lab.md`.
//!
//! `tests/accuracy.rs`, its data and its asserted baseline are kept unchanged; this file adds a
//! separate harness next to it.

#[path = "../src/drain/mod.rs"]
#[allow(dead_code, unused_imports)]
mod drain;
#[path = "../src/mask.rs"]
#[allow(dead_code, unused_imports)]
mod mask;
#[path = "../src/semantic.rs"]
#[allow(dead_code, unused_imports)]
mod semantic;

/// The unit tests of `drain` are compiled and run with this file too. One of them reads the
/// sample log through the record collector of the crate; this is a minimal stand-in for it that
/// reads only Laravel header lines (time, level, message without the context), which is all that
/// test needs.
mod kayit {
    pub mod deneme {
        pub struct Record {
            pub mesaj: String,
        }
        pub fn topla(text: &str) -> (Vec<Record>, ()) {
            let records = text
                .lines()
                .filter(|line| line.starts_with("[20"))
                .filter_map(|line| {
                    let (_, rest) = line.split_once("] ")?;
                    let (channel_level, body) = rest.split_once(": ")?;
                    channel_level.split_once('.')?;
                    let message = body.split_once(" {\"").map_or(body, |(m, _)| m);
                    Some(Record {
                        mesaj: message.trim().to_owned(),
                    })
                })
                .collect();
            (records, ())
        }
    }
}

#[path = "support/accuracy_lab/mod.rs"]
mod accuracy_lab;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use accuracy_lab::comparison;
use accuracy_lab::dataset::{self, Dataset};
use accuracy_lab::gate::{self, BaselineFile, Expectation, Gate, Need};
use accuracy_lab::loghub;
use accuracy_lab::metrics::Ratio;
use accuracy_lab::ordering::Order;
use accuracy_lab::report;
use accuracy_lab::runner::{self, RunResult};
use drain::Settings;
use serde_json::Value;

/// The v1 dataset, relative to the package root.
const V1: &str = "tests/data/accuracy_lab/v1";
/// The second-pass experiment set (Faz 01.1, H05), relative to the package root.
const SECOND_PASS: &str = "tests/data/accuracy_lab/second-pass-v1";

/// Known limits, written into every report.
const LIMITATIONS: [&str; 8] = [
    "Synthetic, fictional messages; not a guarantee of accuracy on real logs.",
    "Measures masking + Drain on messages; report rows are further split by level and exception fingerprint (see the production parity tests).",
    "Labels were authored with AI help and accepted by a person on 2026-12-12; the review status is the manifest's.",
    "Default engine settings only; no parameter tuning in Faz 01.",
    "Diagnostic categories are assigned only with evidence; the rest is `unknown`.",
    "B-cubed metrics are not computed (optional in the specification).",
    "Messages are clustered as given. 48 v1 messages end in ` {...}`; in a Laravel text log the parser would take that as context and cluster only the text before it (Monolog JSON logs keep it).",
    "On v1 no leaf position exceeds max_children, so the second pass never runs. The eight orders of the full profile give the same result, but not every order does: shuffle-1 groups two events of the development split differently (`v1_depends_on_the_order`).",
];

/// Known limits of the second-pass set, written into its reports.
const SECOND_PASS_LIMITATIONS: [&str; 5] = [
    "Synthetic, fictional messages; the names are made-up two-syllable words.",
    "Built to make Drain's second pass run: each family sits in its own leaf with 99, 100, 101, 105, 110 or 150 different values at one position.",
    "Labels are REVIEW_PENDING until a person reviews them; the dataset was authored with AI help.",
    "Default engine settings only; the limit (max_children = 100) is measured, not tuned.",
    "Messages are clustered as given; no source-format parsing (see the source-format fixture).",
];

/// A labeled dataset of the lab and the limits written into its reports.
#[derive(Clone, Copy)]
struct Lab {
    dir: &'static str,
    limitations: &'static [&'static str],
}

const V1_LAB: Lab = Lab {
    dir: V1,
    limitations: &LIMITATIONS,
};
const SECOND_PASS_LAB: Lab = Lab {
    dir: SECOND_PASS,
    limitations: &SECOND_PASS_LIMITATIONS,
};

fn package_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// Reports go to the target directory, never to the source tree.
fn output_dir(profile: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("accuracy-lab")
        .join(profile)
}

fn load(dir: &str) -> Dataset {
    dataset::load_dir(&package_path(dir)).unwrap_or_else(|errors| {
        panic!("dataset {dir} is invalid:\n{}", errors.join("\n"));
    })
}

fn run_all(dataset: &Dataset, orders: &[Order], settings: &Settings) -> Vec<RunResult> {
    let mut runs = Vec::new();
    for split in &dataset.splits {
        for &order in orders {
            runs.push(
                runner::run(split, &dataset.cases, order, settings)
                    .unwrap_or_else(|e| panic!("{} {}: {e}", split.name, order.id())),
            );
        }
    }
    runs
}

/// The tracked baseline file of a dataset. A file that cannot be read, has a key twice or is not
/// JSON is invalid, which fails the gated profiles; only a missing file can be `Missing`.
fn baseline_file(dir: &str) -> BaselineFile {
    let path = package_path(&format!("{dir}/baseline.json"));
    match std::fs::read_to_string(&path) {
        Ok(text) => BaselineFile::from_text(Some(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => BaselineFile::Missing,
        Err(e) => BaselineFile::Invalid(format!("{}: {e}", path.display())),
    }
}

/// The payload of one profile on a dataset, made twice from scratch to check determinism.
fn lab_payload(
    lab: Lab,
    profile: &str,
    orders: &[Order],
) -> (Dataset, Value, Vec<RunResult>, Duration) {
    lab_payload_with(lab, profile, orders, &Settings::default())
}

/// `lab_payload` with other engine settings (the experiments).
fn lab_payload_with(
    lab: Lab,
    profile: &str,
    orders: &[Order],
    settings: &Settings,
) -> (Dataset, Value, Vec<RunResult>, Duration) {
    let dataset = load(lab.dir);
    let settings = settings.clone();
    let started = Instant::now();
    let runs = run_all(&dataset, orders, &settings);
    let elapsed = started.elapsed();
    // The measurement status before the gate; `lab_profile` replaces it with the overall status
    let status = "REVIEW_PENDING";
    let dataset_json = report::dataset_json(&dataset);
    let payload = report::payload(
        profile,
        status,
        &dataset_json,
        &settings,
        &runs,
        lab.limitations,
    );
    let again = run_all(&dataset, orders, &settings);
    let second = report::payload(
        profile,
        status,
        &dataset_json,
        &settings,
        &again,
        lab.limitations,
    );
    assert_eq!(
        report::canonical(&payload),
        report::canonical(&second),
        "the payload is not deterministic"
    );
    (dataset, payload, runs, elapsed)
}

/// Runs one profile on a dataset, puts it through the gate, writes the report (payload,
/// comparison and statuses) into its own directory `output`, and returns the payload and the
/// gate. The payload's `status` is the gate's overall status.
fn lab_profile(
    lab: Lab,
    profile: &str,
    output: &str,
    orders: &[Order],
    need: Need,
) -> (Value, Gate) {
    let (dataset, mut payload, runs, elapsed) = lab_payload(lab, profile, orders);
    let gate = gate::evaluate(
        &baseline_file(lab.dir),
        &payload,
        orders,
        &Expectation::from_dataset(&dataset),
        need,
    );
    payload["status"] = Value::from(gate.overall_status);
    let dir = output_dir(output);
    report::write(
        &dir,
        &payload,
        gate.comparison.as_ref(),
        Some(&gate.json()),
        profile,
    )
    .expect("report written");
    println!(
        "accuracy lab {profile}: {} runs in {elapsed:.2?}, report in {}",
        runs.len(),
        dir.display()
    );
    for run in &runs {
        let s = &run.scores;
        let show = |r: Ratio| r.value().map_or("N/A".to_owned(), |v| format!("{v:.4}"));
        println!(
            "  {:<12} {:<16} records {:>4} groups {:>3} clusters {:>3} P {} R {} F1 {} exact {} strict {} merges {} splits {} cases failed {}",
            run.split,
            run.order.id(),
            s.records,
            s.groups,
            s.clusters,
            show(s.pairs.precision()),
            show(s.pairs.recall()),
            show(s.pairs.f1().unwrap()),
            show(s.exact_groups),
            show(s.strict_template),
            s.false_merges.len(),
            s.false_splits.len(),
            run.cases.iter().filter(|c| !c.passed).count(),
        );
    }
    println!(
        "  gate: overall {} (execution {}, dataset {}, baseline {}, comparison {})",
        gate.overall_status,
        gate.execution_status,
        gate.dataset_review_status,
        gate.baseline_review_status,
        gate.comparison_status
    );
    (payload, gate)
}

/// The legacy set through the lab: the same numbers as `tests/accuracy.rs` asserts.
#[test]
fn legacy_profile_matches_the_historical_test() {
    let split = dataset::legacy(include_str!("data/accuracy.txt"));
    assert_eq!(
        split.sha256,
        "6f2b47c12b1062ba958f699ec855c48bb1a750bf9654d6e9619175a577d47767"
    );
    let settings = Settings::default();
    let run = runner::run(&split, &[], Order::Canonical, &settings).unwrap();
    let s = &run.scores;
    assert_eq!((s.records, s.groups, s.clusters), (182, 65, 70));
    let four = |r: Ratio| format!("{:.4}", r.value().unwrap());
    assert_eq!(four(s.pairs.precision()), "0.8994");
    assert_eq!(four(s.pairs.recall()), "0.8429");
    assert_eq!(four(s.pairs.f1().unwrap()), "0.8703");
    assert_eq!(s.legacy_template, Ratio::new(48, 65));
    let merged: Vec<(String, String)> = run.merged_pairs().into_iter().collect();
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        merged,
        [
            pair("queue-default-", "queue-pending"),
            pair("status-code-404", "status-code-500-"),
            pair("unicode-turkish", "unicode-turkish-logout-"),
        ]
    );
    assert_eq!(
        run.split_groups().into_iter().collect::<Vec<_>>(),
        ["embedded-json", "unknown-user"]
    );
    let payload = report::payload(
        "legacy",
        "PASS",
        &serde_json::json!({"version": "legacy", "manifest_sha256": null,
                            "review_status": "LEGACY", "splits": [{"name": "legacy",
                            "sha256": split.sha256, "records": 182, "groups": 65}]}),
        &settings,
        std::slice::from_ref(&run),
        &LIMITATIONS,
    );
    report::write(&output_dir("legacy"), &payload, None, None, "legacy").expect("report written");
}

/// Smoke profile: both v1 splits in canonical order and with seed 42. Runs on every
/// `cargo test`. Gated: the baseline must be valid and complete, and every smoke run must be
/// compared with it (`gate::evaluate`).
#[test]
fn smoke_profile() {
    let (payload, gate) = lab_profile(V1_LAB, "smoke", "smoke", &Order::smoke(), Need::Required);
    assert_eq!(payload["runs"].as_array().unwrap().len(), 4);
    assert!(
        gate.passes(),
        "smoke gate failed:\n{}",
        gate.errors.join("\n")
    );
}

/// Full profile: every order of `Order::full`. Gated like the smoke profile, and every one of
/// the baseline's 16 runs is compared. Manual:
/// `cargo test --test accuracy_lab full_profile -- --ignored --exact --nocapture`
#[test]
#[ignore = "full order matrix; run with --ignored"]
fn full_profile() {
    let (payload, gate) = lab_profile(V1_LAB, "full", "full", &Order::full(), Need::Required);
    assert_eq!(payload["runs"].as_array().unwrap().len(), 16);
    assert!(
        gate.passes(),
        "full gate failed:\n{}",
        gate.errors.join("\n")
    );
}

/// Drain depends on the order on v1 too, although the eight orders of the full profile agree. The
/// message `class=App\Jobs\SendOrderConfirmation queue=default` is equally close to the messages
/// of its queue and to the same job on the queue `emails`: whichever of them comes first decides
/// whether the class or the queue becomes the wildcard. With seed 1 the queue does for that job,
/// and the events of the two queues share a cluster. If the engine stops depending on the order
/// here, this test fails: then it and the note in `LIMITATIONS` have to change.
#[test]
fn v1_depends_on_the_order() {
    let dataset = load(V1);
    let split = &dataset.splits[0];
    assert_eq!(split.name, "development");
    let settings = Settings::default();
    let run = |order| runner::run(split, &dataset.cases, order, &settings).unwrap();
    let dispatched = |run: &RunResult| -> BTreeSet<String> {
        run.patterns
            .iter()
            .filter(|pattern| pattern.starts_with("Job dispatched:"))
            .cloned()
            .collect()
    };
    let set =
        |items: &[&str]| -> BTreeSet<String> { items.iter().map(|s| s.to_string()).collect() };
    let by_queue = [
        "Job dispatched: id=<UUID> <*> queue=default",
        "Job dispatched: id=<UUID> <*> queue=emails",
    ];

    let canonical = run(Order::Canonical);
    assert_eq!(canonical.scores.clusters, 66);
    assert_eq!(dispatched(&canonical), set(&by_queue));
    assert!(canonical.split_groups().is_empty());

    let shuffled = run(Order::Shuffle(1));
    assert!(!shuffled.second_pass);
    assert_eq!(shuffled.scores.clusters, 67);
    let mut mixed = set(&by_queue);
    mixed.insert(r"Job dispatched: id=<UUID> class=App\Jobs\SendOrderConfirmation <*>".to_owned());
    assert_eq!(dispatched(&shuffled), mixed);
    let (default, emails) = (
        "dev.queue.dispatched-default",
        "dev.queue.dispatched-emails",
    );
    assert_eq!(shuffled.split_groups(), set(&[default, emails]));
    let merged = (default.to_owned(), emails.to_owned());
    assert!(shuffled.merged_pairs().contains(&merged));
    assert!(!canonical.merged_pairs().contains(&merged));
}

/// Second-pass set, smoke profile: canonical and seed 42, gated on the set's own baseline. Runs
/// on every `cargo test`.
#[test]
fn second_pass_smoke_profile() {
    let (payload, gate) = lab_profile(
        SECOND_PASS_LAB,
        "smoke",
        "second-pass-smoke",
        &Order::smoke(),
        Need::Required,
    );
    assert_eq!(payload["runs"].as_array().unwrap().len(), 4);
    assert!(
        gate.passes(),
        "second-pass smoke gate failed:\n{}",
        gate.errors.join("\n")
    );
}

/// Second-pass set, all eight orders, gated. Manual:
/// `cargo test --test accuracy_lab second_pass_full_profile -- --ignored --exact --nocapture`
#[test]
#[ignore = "full order matrix; run with --ignored"]
fn second_pass_full_profile() {
    let (payload, gate) = lab_profile(
        SECOND_PASS_LAB,
        "full",
        "second-pass-full",
        &Order::full(),
        Need::Required,
    );
    assert_eq!(payload["runs"].as_array().unwrap().len(), 16);
    assert!(
        gate.passes(),
        "second-pass full gate failed:\n{}",
        gate.errors.join("\n")
    );
}

/// Faz 02A experiment: v1 with semantic codes (`Settings::semantic_codes`), all eight orders,
/// next to the accepted baseline (`settings_experiment`). Manual:
/// `cargo test --test accuracy_lab semantic_codes_experiment -- --ignored --exact --nocapture`
#[test]
#[ignore = "experiment; run with --ignored"]
fn semantic_codes_experiment() {
    settings_experiment(
        "semantic-02a",
        &Settings {
            semantic_codes: true,
            ..Settings::default()
        },
    );
}

/// Faz 02B experiment: v1 with the structured context alone (`Settings::structured_context`),
/// all eight orders, next to the accepted baseline (`settings_experiment`). Manual:
/// `cargo test --test accuracy_lab structured_context_experiment -- --ignored --exact --nocapture`
#[test]
#[ignore = "experiment; run with --ignored"]
fn structured_context_experiment() {
    settings_experiment(
        "context-02b",
        &Settings {
            structured_context: true,
            ..Settings::default()
        },
    );
}

/// Faz 02A and 02B together: semantic codes and structured context, all eight orders, next to the
/// accepted baseline (`settings_experiment`). Manual:
/// `cargo test --test accuracy_lab semantic_and_context_experiment -- --ignored --exact --nocapture`
#[test]
#[ignore = "experiment; run with --ignored"]
fn semantic_and_context_experiment() {
    settings_experiment(
        "semantic-context-02ab",
        &Settings {
            semantic_codes: true,
            structured_context: true,
            ..Settings::default()
        },
    );
}

/// An experiment: v1 with `settings`, all eight orders, next to the accepted baseline. The engine
/// settings differ, so the gate would call it INCOMPARABLE; this compares run by run itself and
/// never touches the gate or the tracked baseline. It writes `<target>/tmp/accuracy-lab/<name>/`
/// (the candidate payload and `<name>-diff.json`) and fails if a case that passes in the baseline
/// run fails in the candidate run, or if a run has more false splits than in the baseline.
fn settings_experiment(name: &str, settings: &Settings) {
    use serde_json::json;
    use std::collections::BTreeSet;
    let profile = format!("experiment-{name}");
    let (_, payload, runs, elapsed) = lab_payload_with(V1_LAB, &profile, &Order::full(), settings);
    let BaselineFile::Document(baseline) = baseline_file(V1) else {
        panic!("the v1 baseline must be readable");
    };
    let before_runs = baseline["payload"]["runs"].as_array().unwrap();
    let key = |run: &Value| {
        (
            run["split"].as_str().unwrap().to_owned(),
            run["order_id"].as_str().unwrap().to_owned(),
        )
    };
    let cases = |run: &Value, list: &str| -> BTreeSet<String> {
        run["cases"][list]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap().to_owned())
            .collect()
    };
    // The baseline view keeps ratios as integers only (numerator and denominator)
    let metric = |run: &Value, name: &str| {
        let ratio = &run["metrics"][name];
        let number = |field: &str| match &ratio[field] {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => s.parse::<f64>().ok(),
            _ => None,
        };
        match (number("numerator"), number("denominator")) {
            (Some(n), Some(d)) if d > 0.0 => Some(n / d),
            _ => None,
        }
    };
    let mut rows = Vec::new();
    let mut problems = Vec::new();
    for after in payload["runs"].as_array().unwrap() {
        let before = before_runs
            .iter()
            .find(|b| key(b) == key(after))
            .expect("the baseline has every run");
        let (split, order) = key(after);
        let broken: Vec<_> = cases(before, "passed")
            .intersection(&cases(after, "failed"))
            .cloned()
            .collect();
        let fixed: Vec<_> = cases(before, "failed")
            .intersection(&cases(after, "passed"))
            .cloned()
            .collect();
        let count = |run: &Value, field: &str| run[field].as_u64().unwrap();
        if !broken.is_empty() {
            problems.push(format!(
                "{split} {order}: cases that passed now fail: {broken:?}"
            ));
        }
        if count(after, "false_split_count") > count(before, "false_split_count") {
            problems.push(format!("{split} {order}: more false splits"));
        }
        let mut row = serde_json::Map::new();
        row.insert("split".into(), json!(split));
        row.insert("order_id".into(), json!(order));
        for name in [
            "precision",
            "recall",
            "f1",
            "cannot_link",
            "must_link",
            "exact_groups",
            "strict_template",
            "rare_groups",
            "singletons",
        ] {
            row.insert(
                name.into(),
                json!({"before": metric(before, name), "after": metric(after, name)}),
            );
        }
        for field in ["clusters", "false_merge_count", "false_split_count"] {
            row.insert(
                field.into(),
                json!({"before": count(before, field), "after": count(after, field)}),
            );
        }
        row.insert("cases_fixed".into(), json!(fixed));
        row.insert("cases_broken".into(), json!(broken));
        row.insert(
            "cases_failed_after".into(),
            json!(cases(after, "failed").into_iter().collect::<Vec<_>>()),
        );
        rows.push(Value::Object(row));
        println!(
            "  {split:<12} {order:<16} F1 {:.4} -> {:.4}  P {:.4} -> {:.4}  R {:.4} -> {:.4}  failed {} -> {}  fixed {fixed:?}",
            metric(before, "f1").unwrap(),
            metric(after, "f1").unwrap(),
            metric(before, "precision").unwrap(),
            metric(after, "precision").unwrap(),
            metric(before, "recall").unwrap(),
            metric(after, "recall").unwrap(),
            cases(before, "failed").len(),
            cases(after, "failed").len(),
        );
    }
    // The legacy set with both engines: reported, not asserted (its historical numbers stay the
    // contract of the default engine, `legacy_profile_matches_the_historical_test`)
    let legacy = dataset::legacy(include_str!("data/accuracy.txt"));
    let legacy_scores = |settings: &Settings| {
        let s = runner::run(&legacy, &[], Order::Canonical, settings)
            .unwrap()
            .scores;
        let four = |r: Ratio| r.value().map(|v| (v * 10_000.0).round() / 10_000.0);
        json!({
            "clusters": s.clusters,
            "precision": four(s.pairs.precision()),
            "recall": four(s.pairs.recall()),
            "f1": four(s.pairs.f1().unwrap()),
            "legacy_template": four(s.legacy_template),
            "false_merges": s.false_merges.len(),
            "false_splits": s.false_splits.len(),
        })
    };
    let legacy_diff = json!({
        "before": legacy_scores(&Settings::default()),
        "after": legacy_scores(settings),
    });
    println!("  legacy set: {legacy_diff}");
    let dir = output_dir(name);
    report::write(&dir, &payload, None, None, &profile).expect("report written");
    let diff = json!({
        "legacy": legacy_diff,
        "experiment": name,
        "settings": report::settings_json(settings),
        "baseline_payload_sha256": baseline["payload_sha256"],
        "candidate_payload_sha256": accuracy_lab::sha256::sha256_hex(report::canonical(&payload).as_bytes()),
        "runs": rows,
        "problems": problems,
    });
    std::fs::write(
        dir.join(format!("{name}-diff.json")),
        serde_json::to_string_pretty(&diff).unwrap() + "\n",
    )
    .expect("diff written");
    println!(
        "{name}: {} runs in {elapsed:.2?}, report in {}",
        runs.len(),
        dir.display()
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Writes a baseline candidate (full profile) of a dataset into `<target>/tmp/accuracy-lab/
/// <output>/baseline-candidate.json`. It never writes a tracked baseline: a person reviews the
/// candidate and copies it into the dataset directory (see the baseline protocol in
/// `docs/accuracy-lab.md`). The only profile that may run without a baseline, so that a first one
/// can be made; its gate is reported, not asserted, because a candidate after a deliberate engine
/// change differs from the accepted baseline by design.
fn write_candidate(lab: Lab, output: &str) {
    let (dataset, payload, _, _) = lab_payload(lab, "full", &Order::full());
    let expected = Expectation::from_dataset(&dataset);
    let gate = gate::evaluate(
        &baseline_file(lab.dir),
        &payload,
        &Order::full(),
        &expected,
        Need::Optional,
    );
    println!(
        "against the tracked baseline: comparison {}, overall {}",
        gate.comparison_status, gate.overall_status
    );
    // Only what the comparison reads: small enough to review
    let payload = comparison::view(&payload);
    let document = accuracy_lab::provenance::candidate(&payload, "full");
    let path = output_dir(output).join("baseline-candidate.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Pretty, except one run per line: a change to a run is one changed line in a diff
    let mut skeleton = document.clone();
    skeleton["payload"]["runs"] = Value::from("RUNS");
    let runs: Vec<String> = payload["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|run| format!("      {}", report::canonical(run)))
        .collect();
    let json = serde_json::to_string_pretty(&skeleton).unwrap().replacen(
        "\"RUNS\"",
        &format!("[\n{}\n    ]", runs.join(",\n")),
        1,
    );
    let reparsed: Value = serde_json::from_str(&json).expect("the written baseline parses");
    assert_eq!(reparsed, document, "the written baseline is the document");
    // The candidate is itself a valid, complete baseline
    if let Err(errors) = gate::validate_baseline(&reparsed, &expected) {
        panic!(
            "the candidate is not a valid baseline:\n{}",
            errors.join("\n")
        );
    }
    std::fs::write(&path, json + "\n").unwrap();
    println!("baseline candidate: {}", path.display());
}

/// `cargo test --test accuracy_lab baseline_candidate -- --ignored --exact --nocapture`
#[test]
#[ignore = "writes a baseline candidate for review; run with --ignored"]
fn baseline_candidate() {
    write_candidate(V1_LAB, "baseline");
}

/// `cargo test --test accuracy_lab second_pass_baseline_candidate -- --ignored --exact --nocapture`
#[test]
#[ignore = "writes a baseline candidate for review; run with --ignored"]
fn second_pass_baseline_candidate() {
    write_candidate(SECOND_PASS_LAB, "second-pass-baseline");
}

/// Faz 01.1 (H05): the second pass and the orders on the second-pass set. For every split, order
/// and family: clusters after the first and after the final pass, and the records whose cluster
/// changed (the set of records sharing their cluster is not the same after the two passes).
/// Writes `second-pass-experiments.json` and `.md`; asserts only that the second pass really runs
/// and moves records, and that the experiment is deterministic. The numbers are measured and
/// guarded by the set's baseline, not asserted here.
#[test]
fn second_pass_experiments() {
    use std::collections::{BTreeMap, BTreeSet, HashMap};
    let dataset = load(SECOND_PASS);
    let settings = Settings::default();
    let mut rows = Vec::new();
    /// The final clusters of one family in record IDs, by order ID.
    type PartitionsByOrder = BTreeMap<String, Vec<Vec<String>>>;
    // (split, family group) → final partition per order, to find order-dependent differences
    let mut partitions: BTreeMap<(String, String), PartitionsByOrder> = BTreeMap::new();
    let mut triggered = BTreeMap::new();
    for split in &dataset.splits {
        let file_groups: Vec<&str> = split.records.iter().map(|r| r.group_id.as_str()).collect();
        for order in Order::full() {
            let permutation = order.permutation(&file_groups);
            let messages: Vec<&str> = permutation
                .iter()
                .map(|&i| split.records[i].message.as_str())
                .collect();
            let run = accuracy_lab::adapter::run(&messages, &settings);
            triggered.insert((split.name.clone(), order.id()), run.second_pass);
            // Members of each cluster, by record position in this order
            let members = |assignment: &[usize]| -> HashMap<usize, BTreeSet<usize>> {
                let mut m: HashMap<usize, BTreeSet<usize>> = HashMap::new();
                for (k, &c) in assignment.iter().enumerate() {
                    m.entry(c).or_default().insert(k);
                }
                m
            };
            let (first, last) = (
                members(&run.first_pass_assignment),
                members(&run.assignment),
            );
            let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
            for (k, &i) in permutation.iter().enumerate() {
                groups
                    .entry(split.records[i].group_id.as_str())
                    .or_default()
                    .push(k);
            }
            for (group, positions) in groups {
                let count = |a: &[usize]| {
                    positions
                        .iter()
                        .map(|&k| a[k])
                        .collect::<BTreeSet<_>>()
                        .len()
                };
                let reassigned = positions
                    .iter()
                    .filter(|&&k| first[&run.first_pass_assignment[k]] != last[&run.assignment[k]])
                    .count();
                let values = positions
                    .iter()
                    .map(|&k| messages[k])
                    .collect::<BTreeSet<_>>()
                    .len();
                rows.push(serde_json::json!({
                    "split": split.name, "order_id": order.id(), "group_id": group,
                    "records": positions.len(), "different_messages": values,
                    "second_pass_triggered": run.second_pass,
                    "first_pass_clusters": count(&run.first_pass_assignment),
                    "final_clusters": count(&run.assignment),
                    "reassigned_records": reassigned,
                }));
                // The final partition of the family in record IDs, order-independent
                let mut by_cluster: BTreeMap<usize, Vec<String>> = BTreeMap::new();
                for &k in &positions {
                    by_cluster
                        .entry(run.assignment[k])
                        .or_default()
                        .push(split.records[permutation[k]].record_id.clone());
                }
                let mut partition: Vec<Vec<String>> = by_cluster
                    .into_values()
                    .map(|mut v| {
                        v.sort();
                        v
                    })
                    .collect();
                partition.sort();
                partitions
                    .entry((split.name.clone(), group.to_owned()))
                    .or_default()
                    .insert(order.id(), partition);
            }
        }
    }
    // Scores, critical cases and order sensitivity through the lab's own runner
    let runs = run_all(&dataset, &Order::full(), &settings);
    let summary: Vec<Value> = runs
        .iter()
        .map(|r| {
            let s = &r.scores;
            let ratio = |x: Ratio| report::ratio(x);
            serde_json::json!({
                "split": r.split, "order_id": r.order.id(), "second_pass": r.second_pass,
                "first_pass_clusters": r.first_pass_clusters, "clusters": s.clusters,
                "precision": ratio(s.pairs.precision()), "recall": ratio(s.pairs.recall()),
                "f1": ratio(s.pairs.f1().unwrap()), "exact_groups": ratio(s.exact_groups),
                "cases_failed": r.cases.iter().filter(|c| !c.passed).map(|c| c.case_id.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    let order_dependent: Vec<Value> = partitions
        .iter()
        .filter(|(_, by_order)| by_order.values().collect::<BTreeSet<_>>().len() > 1)
        .map(|((split, group), by_order)| {
            serde_json::json!({
                "split": split, "group_id": group,
                "final_clusters_by_order": by_order.iter().map(|(o, p)| (o.clone(), Value::from(p.len()))).collect::<serde_json::Map<_, _>>(),
            })
        })
        .collect();
    let document = serde_json::json!({
        "dataset": report::dataset_json(&dataset),
        "engine": {"settings": report::settings_json(&settings)},
        "families": rows,
        "runs": summary,
        "order_dependent_families": order_dependent,
    });
    // Deterministic: the same experiment from scratch gives the same bytes
    let again = run_all(&dataset, &Order::full(), &settings);
    let first_bytes: Vec<String> = runs
        .iter()
        .map(|r| report::canonical(&report::run_json(r)))
        .collect();
    let second_bytes: Vec<String> = again
        .iter()
        .map(|r| report::canonical(&report::run_json(r)))
        .collect();
    assert_eq!(
        first_bytes, second_bytes,
        "the second-pass runs are not deterministic"
    );

    let dir = output_dir("second-pass");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("second-pass-experiments.json"),
        serde_json::to_string_pretty(&document).unwrap() + "\n",
    )
    .unwrap();
    let mut md = String::from(
        "# Second-pass experiments\n\n| split | order | group | records | values | 2nd pass | 1st-pass clusters | final clusters | reassigned |\n|---|---|---|---|---|---|---|---|---|\n",
    );
    for row in document["families"].as_array().unwrap() {
        md += &format!(
            "| {} | {} | `{}` | {} | {} | {} | {} | {} | {} |\n",
            row["split"].as_str().unwrap(),
            row["order_id"].as_str().unwrap(),
            row["group_id"].as_str().unwrap(),
            row["records"],
            row["different_messages"],
            row["second_pass_triggered"],
            row["first_pass_clusters"],
            row["final_clusters"],
            row["reassigned_records"],
        );
    }
    md += &format!("\nOrder-dependent families: {}\n", order_dependent.len());
    std::fs::write(dir.join("second-pass-experiments.md"), md).unwrap();
    for row in document["families"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["order_id"] == "canonical")
    {
        println!(
            "  {:<12} {:<30} records {:>3} values {:>3} 2nd pass {:<5} clusters {:>3} -> {:>3} reassigned {:>3}",
            row["split"].as_str().unwrap(),
            row["group_id"].as_str().unwrap(),
            row["records"],
            row["different_messages"],
            row["second_pass_triggered"],
            row["first_pass_clusters"],
            row["final_clusters"],
            row["reassigned_records"],
        );
    }
    for run in &summary {
        println!(
            "  {:<12} {:<16} 2nd pass {:<5} clusters {:>3} -> {:>3} F1 {} cases failed {}",
            run["split"].as_str().unwrap(),
            run["order_id"].as_str().unwrap(),
            run["second_pass"],
            run["first_pass_clusters"],
            run["clusters"],
            run["f1"]["value"],
            run["cases_failed"],
        );
    }
    println!("  order-dependent families: {}", order_dependent.len());
    println!("  report in {}", dir.display());

    // The point of the set: the second pass really runs, in every order of both splits, and
    // really moves records
    assert_eq!(triggered.len(), 16);
    assert!(
        triggered.values().all(|&t| t),
        "the second pass did not run everywhere: {triggered:?}"
    );
    let moved: usize = document["families"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["reassigned_records"].as_u64().unwrap() as usize)
        .sum();
    assert!(moved > 0, "the second pass moved no record");
}

/// Cost of the scorer alone at 10k, 100k and 1M assignments, and the 100k/10k ratio (near 10
/// for linear work). Timings are printed, not asserted.
/// `cargo test --release --test accuracy_lab stress_profile -- --ignored --exact --nocapture`
#[test]
#[ignore = "timing; run with --ignored, preferably with --release"]
fn stress_profile() {
    use accuracy_lab::metrics::{ScoreInput, score};
    let mut timings = Vec::new();
    for n in [10_000_usize, 100_000, 1_000_000] {
        let gold: Vec<usize> = (0..n).map(|i| i / 10).collect();
        let predicted: Vec<usize> = (0..n).map(|i| i / 7).collect();
        let templates = vec![String::new(); n / 10 + 1];
        let patterns = vec![String::new(); n / 7 + 1];
        let mut best = f64::INFINITY;
        for _ in 0..3 {
            let started = Instant::now();
            let s = score(&ScoreInput {
                gold: &gold,
                expected_templates: &templates[..n.div_ceil(10)],
                predicted: &predicted,
                patterns: &patterns,
            })
            .unwrap();
            best = best.min(started.elapsed().as_secs_f64());
            assert_eq!(s.records, n);
        }
        println!(
            "scorer {n:>9} assignments: {:.3} ms (best of 3)",
            best * 1e3
        );
        timings.push(best);
    }
    println!("100k / 10k ratio: {:.1}", timings[1] / timings[0]);
}

/// Faz 01.1 (H01, H02): every failure scenario of the gate, on the real tracked baseline and the
/// real current payloads. A baseline edit recomputes `payload_sha256`, so that a scenario is
/// stopped by the gate's own rules, not only by the digest.
mod gate_scenarios {
    use std::sync::OnceLock;

    use serde_json::json;

    use super::*;

    struct Fixture {
        /// The tracked baseline as it is in the repository.
        tracked: Value,
        /// The same measurement as a pending baseline (no review record): the starting point
        /// the scenarios edit, independent of whether the tracked one has been accepted.
        document: Value,
        full: Value,
        smoke: Value,
        expected: Expectation,
    }

    fn fixture() -> &'static Fixture {
        static FIXTURE: OnceLock<Fixture> = OnceLock::new();
        FIXTURE.get_or_init(|| {
            let BaselineFile::Document(tracked) = baseline_file(V1) else {
                panic!("the tracked baseline must be a readable document");
            };
            let mut document = tracked.clone();
            document["review"] = json!("REVIEW_PENDING");
            document.as_object_mut().unwrap().remove("review_record");
            let (dataset, full, _, _) = lab_payload(V1_LAB, "full", &Order::full());
            let (_, smoke, _, _) = lab_payload(V1_LAB, "smoke", &Order::smoke());
            Fixture {
                tracked,
                document,
                full,
                smoke,
                expected: Expectation::from_dataset(&dataset),
            }
        })
    }

    #[derive(Clone, Copy)]
    enum Profile {
        Smoke,
        Full,
    }

    /// The gate after `edit_baseline` (on the baseline payload; digest recomputed) and
    /// `edit_current` (on the current payload).
    fn gate_with(
        profile: Profile,
        edit_baseline: impl FnOnce(&mut Value),
        edit_current: impl FnOnce(&mut Value),
    ) -> Gate {
        let f = fixture();
        let mut document = f.document.clone();
        edit_baseline(&mut document["payload"]);
        let digest =
            accuracy_lab::sha256::sha256_hex(report::canonical(&document["payload"]).as_bytes());
        document["payload_sha256"] = Value::from(digest);
        let (mut current, orders) = match profile {
            Profile::Smoke => (f.smoke.clone(), Order::smoke()),
            Profile::Full => (f.full.clone(), Order::full()),
        };
        edit_current(&mut current);
        gate::evaluate(
            &BaselineFile::Document(document),
            &current,
            &orders,
            &f.expected,
            Need::Required,
        )
    }

    /// Asserts that the gate stops and that one error contains `needle`.
    fn stops(gate: &Gate, needle: &str) {
        assert!(
            !gate.passes(),
            "the gate passed; expected an error with {needle:?}"
        );
        assert!(
            gate.errors.iter().any(|e| e.contains(needle)),
            "no error with {needle:?}:\n{}",
            gate.errors.join("\n")
        );
        assert!(
            matches!(gate.overall_status, "FAIL" | "INCOMPARABLE"),
            "overall {}",
            gate.overall_status
        );
    }

    fn run_mut<'a>(payload: &'a mut Value, split: &str, order: &str) -> &'a mut Value {
        payload["runs"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["split"] == split && r["order_id"] == order)
            .expect("run present")
    }

    fn keep_only(payload: &mut Value, split: &str, order: &str) {
        payload["runs"]
            .as_array_mut()
            .unwrap()
            .retain(|r| r["split"] == split && r["order_id"] == order);
    }

    fn both(check: impl Fn(Profile)) {
        check(Profile::Smoke);
        check(Profile::Full);
    }

    // 1
    #[test]
    fn missing_baseline() {
        let f = fixture();
        for (profile, orders) in [(&f.smoke, Order::smoke()), (&f.full, Order::full())] {
            let gate = gate::evaluate(
                &BaselineFile::Missing,
                profile,
                &orders,
                &f.expected,
                Need::Required,
            );
            stops(&gate, "baseline: missing");
            assert_eq!(gate.comparison_status, "MISSING_BASELINE");
        }
        // Unreadable or not JSON is not "missing": it is invalid
        for text in ["", "{", "[]"] {
            let gate = gate::evaluate(
                &BaselineFile::from_text(Some(text)),
                &f.smoke,
                &Order::smoke(),
                &f.expected,
                Need::Required,
            );
            assert!(!gate.passes(), "{text:?}");
            assert_eq!(gate.comparison_status, "INVALID_BASELINE");
        }
        // Only the candidate may run without a baseline, and it is never PASS then
        let gate = gate::evaluate(
            &BaselineFile::Missing,
            &f.full,
            &Order::full(),
            &f.expected,
            Need::Optional,
        );
        assert_eq!(gate.comparison_status, "NOT_RUN");
        assert_eq!(gate.overall_status, "REVIEW_PENDING");
    }

    // 2 — the Faz 01.1 reproduction: 15 of 16 runs removed, digest recomputed, the remaining
    // run matches the current profile. Before Faz 01.1 this passed both profiles as IDENTICAL.
    #[test]
    fn missing_baseline_run() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| keep_only(b, "development", "canonical"),
                |_| {},
            );
            stops(&gate, "baseline: run development reverse missing");
        });
        // One run less, and one the smoke profile does not even use
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| {
                    b["runs"].as_array_mut().unwrap().retain(|r| {
                        !(r["split"] == "evaluation" && r["order_id"] == "shuffle-8675309")
                    })
                },
                |_| {},
            );
            stops(&gate, "baseline: run evaluation shuffle-8675309 missing");
        });
    }

    // 3 — before Faz 01.1 the comparison kept one of the two copies without a word
    #[test]
    fn duplicate_baseline_run() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| {
                    let copy = b["runs"][0].clone();
                    b["runs"].as_array_mut().unwrap().push(copy);
                },
                |_| {},
            );
            stops(&gate, "duplicate run development canonical");
        });
    }

    // 4
    #[test]
    fn duplicate_current_run() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |_| {},
                |c| {
                    let copy = c["runs"][0].clone();
                    c["runs"].as_array_mut().unwrap().push(copy);
                },
            );
            stops(&gate, "duplicate run development canonical");
            assert_eq!(gate.execution_status, "FAILED");
        });
    }

    // 5
    #[test]
    fn unknown_split() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| b["runs"][0]["split"] = json!("staging"),
                |_| {},
            );
            stops(&gate, "unknown split \"staging\"");
            let gate = gate_with(
                profile,
                |_| {},
                |c| c["runs"][0]["split"] = json!("staging"),
            );
            stops(&gate, "unknown split \"staging\"");
        });
    }

    // 6
    #[test]
    fn unknown_order() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| b["runs"][0]["order_id"] = json!("shuffle-99"),
                |_| {},
            );
            stops(&gate, "unknown order \"shuffle-99\"");
            // A known order with the seed of another
            let gate = gate_with(
                profile,
                |b| run_mut(b, "development", "shuffle-42")["seed"] = json!(1337),
                |_| {},
            );
            stops(&gate, "seed 1337 does not match the order");
        });
    }

    // 7 — before Faz 01.1 a missing metric was reported as CHANGED and passed
    #[test]
    fn missing_mandatory_metric() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| {
                    run_mut(b, "development", "canonical")["metrics"]
                        .as_object_mut()
                        .unwrap()
                        .remove("f1");
                },
                |_| {},
            );
            stops(&gate, "metric f1 missing");
            let gate = gate_with(
                profile,
                |_| {},
                |c| {
                    run_mut(c, "evaluation", "canonical")["metrics"]
                        .as_object_mut()
                        .unwrap()
                        .remove("cannot_link");
                },
            );
            stops(&gate, "metric cannot_link missing");
        });
    }

    // 8
    #[test]
    fn missing_critical_case() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| {
                    run_mut(b, "development", "canonical")["cases"]["failed"]
                        .as_array_mut()
                        .unwrap()
                        .retain(|c| c != "cl-001");
                },
                |_| {},
            );
            stops(&gate, "case cl-001 missing");
        });
    }

    // 9
    #[test]
    fn duplicate_critical_case() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| {
                    run_mut(b, "development", "canonical")["cases"]["failed"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!("cl-001"));
                },
                |_| {},
            );
            stops(&gate, "case cl-001 listed twice in cases.failed");
        });
    }

    // 10 — a case both passed and failed would hide a regression (passed ∩ now failed)
    #[test]
    fn case_passed_failed_conflict() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| {
                    run_mut(b, "development", "canonical")["cases"]["passed"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!("cl-001"));
                },
                |_| {},
            );
            stops(&gate, "case cl-001 is both passed and failed");
        });
    }

    // 11
    #[test]
    fn invalid_order_digest() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| run_mut(b, "development", "canonical")["order_sha256"] = json!("xyz"),
                |_| {},
            );
            stops(&gate, "order_sha256 missing or not a SHA-256");
            // Well-formed but not this order
            let gate = gate_with(
                profile,
                |b| run_mut(b, "development", "canonical")["order_sha256"] = json!("0".repeat(64)),
                |_| {},
            );
            stops(&gate, "order SHA-256 differs");
            assert_eq!(gate.comparison_status, "INCOMPARABLE");
            assert_eq!(gate.overall_status, "INCOMPARABLE");
        });
    }

    // 12
    #[test]
    fn incompatible_manifest_digest() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| b["dataset"]["manifest_sha256"] = json!("a".repeat(64)),
                |_| {},
            );
            stops(&gate, "dataset manifest SHA-256 differs");
            assert_eq!(gate.overall_status, "INCOMPARABLE");
        });
    }

    // 13
    #[test]
    fn valid_smoke_subset() {
        let gate = gate_with(Profile::Smoke, |_| {}, |_| {});
        assert!(gate.passes(), "{}", gate.errors.join("\n"));
        assert_eq!(gate.comparison_status, "IDENTICAL");
        let comparison = gate.comparison.unwrap();
        assert_eq!(comparison["not_in_baseline"], json!([]));
        assert_eq!(
            comparison["missing_in_current"].as_array().unwrap().len(),
            12
        );
        // A smoke report with a run the smoke profile does not have is not a smoke report
        let f = fixture();
        let gate = gate::evaluate(
            &BaselineFile::Document(f.document.clone()),
            &f.full,
            &Order::smoke(),
            &f.expected,
            Need::Required,
        );
        stops(&gate, "current: run development reverse not in the profile");
    }

    // 14
    #[test]
    fn complete_valid_full_profile() {
        let gate = gate_with(Profile::Full, |_| {}, |_| {});
        assert!(gate.passes(), "{}", gate.errors.join("\n"));
        assert_eq!(gate.comparison_status, "IDENTICAL");
        let comparison = gate.comparison.unwrap();
        assert_eq!(comparison["not_in_baseline"], json!([]));
        assert_eq!(comparison["missing_in_current"], json!([]));
        // A full report missing a run fails, even if the rest is identical
        let gate = gate_with(
            Profile::Full,
            |_| {},
            |c| {
                c["runs"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|r| r["order_id"] != "interleave");
            },
        );
        stops(&gate, "current: run development interleave missing");
    }

    // 15
    #[test]
    fn incorrect_ratio() {
        both(|profile| {
            let gate = gate_with(
                profile,
                |b| {
                    let precision =
                        &mut run_mut(b, "development", "canonical")["metrics"]["precision"];
                    precision["numerator"] = json!(precision["numerator"].as_u64().unwrap() - 1);
                },
                |_| {},
            );
            stops(&gate, "metric precision");
            // A numerator above its denominator
            let gate = gate_with(
                profile,
                |b| {
                    run_mut(b, "development", "canonical")["metrics"]["rare_groups"]["numerator"] =
                        json!(999)
                },
                |_| {},
            );
            stops(&gate, "metric rare_groups numerator/denominator malformed");
            // The float of the current report disagrees with its own numerator/denominator
            let gate = gate_with(
                profile,
                |_| {},
                |c| {
                    run_mut(c, "development", "canonical")["metrics"]["recall"]["value"] =
                        json!(0.5)
                },
            );
            stops(&gate, "metric recall value 0.5");
            // Pair counts that do not add up
            let gate = gate_with(
                profile,
                |b| run_mut(b, "development", "canonical")["pairs"]["fp"] = json!(0),
                |_| {},
            );
            stops(&gate, "pairs inconsistent");
        });
    }

    // 15b (O5) — numerators that stay below their denominators, each edited on its own: they are
    // computed again from the merges, splits and template misses
    #[test]
    fn numerators_are_recomputed() {
        both(|profile| {
            for metric in [
                "exact_groups",
                "record_grouping",
                "legacy_template",
                "rare_groups",
                "singletons",
            ] {
                let gate = gate_with(
                    profile,
                    |b| {
                        let ratio = &mut run_mut(b, "evaluation", "canonical")["metrics"][metric];
                        let numerator = ratio["numerator"].as_u64().unwrap();
                        assert!(numerator < ratio["denominator"].as_u64().unwrap());
                        ratio["numerator"] = json!(numerator + 1);
                    },
                    |_| {},
                );
                stops(&gate, &format!("metric {metric} "));
            }
        });
    }

    // 15c (O5) — findings that do not fit the dataset or each other
    #[test]
    fn findings_that_do_not_fit() {
        type Edit = fn(&mut Value);
        let edits: [(&str, Edit); 5] = [
            ("false_splits: unknown group nobody", |run| {
                run["false_splits"][0]["group_id"] = json!("nobody")
            }),
            ("template_misses: unknown group nobody", |run| {
                run["template_misses"][0]["group_id"] = json!("nobody")
            }),
            ("listed twice", |run| {
                run["template_misses"][1] = run["template_misses"][0].clone()
            }),
            ("is merged or split but not listed", |run| {
                let merged = run["false_merges"][0]["groups"][0]["group_id"].clone();
                run["template_misses"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|miss| miss["group_id"] != merged)
            }),
            ("does not match the dataset", |run| {
                for (key, by) in [("fn", 1), ("gold_positive", 1)] {
                    let value = run["pairs"][key].as_u64().unwrap();
                    run["pairs"][key] = json!(value + by);
                }
            }),
        ];
        both(|profile| {
            for (error, edit) in edits {
                let gate = gate_with(
                    profile,
                    |b| edit(run_mut(b, "evaluation", "canonical")),
                    |_| {},
                );
                stops(&gate, error);
            }
        });
    }

    // 16
    #[test]
    fn empty_and_incomplete_baseline_payload() {
        let f = fixture();
        for (what, payload) in [
            ("empty object", json!({})),
            ("no runs", {
                let mut p = f.document["payload"].clone();
                p["runs"] = json!([]);
                p
            }),
            ("null", Value::Null),
            ("runs not an array", {
                let mut p = f.document["payload"].clone();
                p["runs"] = json!({});
                p
            }),
            ("no protocol", {
                let mut p = f.document["payload"].clone();
                p.as_object_mut().unwrap().remove("protocol");
                p
            }),
        ] {
            let gate = gate_with(Profile::Smoke, |b| *b = payload, |_| {});
            assert!(!gate.passes(), "{what}");
            assert_eq!(gate.comparison_status, "INVALID_BASELINE", "{what}");
        }
        // The document around the payload: exact keys, a known review value, a matching digest
        for (what, edit) in [
            (
                "no review",
                Box::new(|d: &mut Value| {
                    d.as_object_mut().unwrap().remove("review");
                }) as Box<dyn Fn(&mut Value)>,
            ),
            (
                "lower-case review",
                Box::new(|d: &mut Value| d["review"] = json!("reviewed")),
            ),
            (
                "extra key",
                Box::new(|d: &mut Value| d["approved_by"] = json!("someone")),
            ),
            (
                "edited payload, old digest",
                Box::new(|d: &mut Value| d["payload"]["runs"][0]["clusters"] = json!(1)),
            ),
        ] {
            let mut document = f.document.clone();
            edit(&mut document);
            let gate = gate::evaluate(
                &BaselineFile::Document(document),
                &f.smoke,
                &Order::smoke(),
                &f.expected,
                Need::Required,
            );
            assert!(!gate.passes(), "{what}");
            assert_eq!(gate.comparison_status, "INVALID_BASELINE", "{what}");
        }
        // A key twice in the baseline file
        let text = std::fs::read_to_string(package_path(&format!("{V1}/baseline.json"))).unwrap();
        // `"review": ` matches neither `"review_record"` nor `"review_status"`
        let twice = text.replacen(
            "\"review\": ",
            "\"review\": \"REVIEW_PENDING\", \"review\": ",
            1,
        );
        assert_ne!(twice, text, "the edit applies");
        let BaselineFile::Invalid(error) = BaselineFile::from_text(Some(&twice)) else {
            panic!("a duplicate key must make the baseline invalid");
        };
        assert!(error.contains("duplicate key \"review\""), "{error}");
    }

    /// H09: a baseline can only be REVIEWED with a clean measurement commit and a review record;
    /// a baseline measured on a dirty tree (as the Faz 01 one was) stays valid only as pending.
    #[test]
    fn reviewed_baseline_needs_clean_provenance_and_a_review_record() {
        let f = fixture();
        // The tracked v1 baseline is accepted: clean commit, review record, valid
        assert_eq!(f.tracked["review"], json!("REVIEWED"));
        assert_eq!(f.tracked["environment"]["dirty"], json!(false));
        assert!(gate::validate_baseline(&f.tracked, &f.expected).is_ok());
        let check = |edit: &dyn Fn(&mut Value)| {
            let mut document = f.document.clone();
            document["environment"]["dirty"] = json!(true);
            edit(&mut document);
            gate::validate_baseline(&document, &f.expected)
        };
        // Measured on a dirty tree and pending: valid evidence
        assert!(check(&|_| {}).is_ok());
        // Marked REVIEWED as it is: refused for the dirty tree and the missing record
        let e = check(&|d| d["review"] = json!("REVIEWED"))
            .unwrap_err()
            .join("\n");
        assert!(
            e.contains("clean working tree") && e.contains("review_record.reviewed_by"),
            "{e}"
        );
        // Clean commit and a full record: accepted
        let accepted = |d: &mut Value| {
            d["review"] = json!("REVIEWED");
            d["environment"]["dirty"] = json!(false);
            d["review_record"] = json!({"reviewed_by": "maintainer", "reviewed_on": "2026-12-12",
                                        "decision_record": "docs/review/accuracy-policy-decisions.md"});
        };
        assert!(check(&accepted).is_ok());
        // An abbreviated commit or an empty field is refused
        let e = check(&|d| {
            accepted(d);
            d["environment"]["commit"] = json!("971cae0");
        })
        .unwrap_err()
        .join("\n");
        assert!(e.contains("full commit hash"), "{e}");
        let e = check(&|d| {
            accepted(d);
            d["review_record"]["reviewed_by"] = json!(" ");
        })
        .unwrap_err()
        .join("\n");
        assert!(e.contains("review_record.reviewed_by"), "{e}");
        // A review record on a pending baseline is a contradiction
        let e = check(&|d| d["review_record"] = json!({}))
            .unwrap_err()
            .join("\n");
        assert!(e.contains("not REVIEWED"), "{e}");
        // The tracked second-pass baseline was made on a clean commit
        let BaselineFile::Document(second) = baseline_file(SECOND_PASS) else {
            panic!("the second-pass baseline must be a readable document");
        };
        assert_eq!(second["environment"]["dirty"], json!(false));
        assert_eq!(second["review"], json!("REVIEW_PENDING"));
    }

    /// Independent review findings: a failed run in the baseline and a current payload without a
    /// run list are errors, not a reference or "not run".
    #[test]
    fn run_status_and_run_list_are_required() {
        let gate = gate_with(
            Profile::Smoke,
            |b| b["runs"][3]["status"] = json!("FAILED"),
            |_| {},
        );
        stops(&gate, "status is not COMPLETED");
        let gate = gate_with(
            Profile::Smoke,
            |_| {},
            |c| {
                c.as_object_mut().unwrap().remove("runs");
            },
        );
        assert_eq!(gate.execution_status, "FAILED");
        assert_eq!(gate.overall_status, "FAIL");
        assert!(!gate.passes());
    }

    /// H09: a manifest-only change (such as review_status) is still incomparable, but the reason
    /// says that the split files are the same.
    #[test]
    fn manifest_only_change_is_named() {
        let gate = gate_with(
            Profile::Smoke,
            |b| b["dataset"]["manifest_sha256"] = json!("b".repeat(64)),
            |_| {},
        );
        stops(&gate, "the split files are identical");
        let gate = gate_with(
            Profile::Smoke,
            |b| {
                b["dataset"]["manifest_sha256"] = json!("b".repeat(64));
                b["dataset"]["splits"][0]["sha256"] = json!("c".repeat(64));
            },
            |_| {},
        );
        assert!(!gate.passes());
        assert!(
            !gate
                .errors
                .join("\n")
                .contains("the split files are identical")
        );
    }

    /// H02: the statuses on the real payloads. The baseline's review is outside its digest, so a
    /// person can set it without remeasuring; the dataset's is in the manifest (see the
    /// provenance protocol in `docs/accuracy-lab.md`).
    #[test]
    fn review_statuses_on_real_payloads() {
        let f = fixture();
        let run = |dataset_review: &str, baseline_review: &str| {
            let mut document = f.document.clone();
            document["review"] = json!(baseline_review);
            if baseline_review == "REVIEWED" {
                // What a real acceptance carries (H09): a clean measurement and a review record
                document["environment"]["dirty"] = json!(false);
                document["review_record"] = json!({"reviewed_by": "maintainer",
                    "reviewed_on": "2026-12-12", "decision_record": "docs/review/accuracy-policy-decisions.md"});
            }
            let mut current = f.smoke.clone();
            current["dataset"]["review_status"] = json!(dataset_review);
            gate::evaluate(
                &BaselineFile::Document(document),
                &current,
                &Order::smoke(),
                &f.expected,
                Need::Required,
            )
        };
        let pending = run("REVIEW_PENDING", "REVIEW_PENDING");
        assert_eq!(pending.overall_status, "REVIEW_PENDING");
        assert!(pending.passes(), "REVIEW_PENDING passes the technical gate");
        let half = run("REVIEWED", "REVIEW_PENDING");
        assert_eq!(
            half.overall_status, "REVIEW_PENDING",
            "dataset reviewed, baseline not"
        );
        assert_eq!(
            run("REVIEW_PENDING", "REVIEWED").overall_status,
            "REVIEW_PENDING"
        );
        let reviewed = run("REVIEWED", "REVIEWED");
        assert_eq!(reviewed.overall_status, "PASS");
        // REVIEWED without the provenance of an acceptance is an invalid baseline, not a PASS
        let mut bare = f.document.clone();
        bare["review"] = json!("REVIEWED");
        let mut current = f.smoke.clone();
        current["dataset"]["review_status"] = json!("REVIEWED");
        let gate = gate::evaluate(
            &BaselineFile::Document(bare),
            &current,
            &Order::smoke(),
            &f.expected,
            Need::Required,
        );
        assert_eq!(gate.comparison_status, "INVALID_BASELINE");
        assert_eq!(gate.overall_status, "FAIL");
        // A regression is FAIL whatever the reviews say
        let mut document = f.document.clone();
        document["review"] = json!("REVIEWED");
        document["environment"]["dirty"] = json!(false);
        document["review_record"] = json!({"reviewed_by": "maintainer",
            "reviewed_on": "2026-12-12", "decision_record": "docs/review/accuracy-policy-decisions.md"});
        let mut current = f.smoke.clone();
        current["dataset"]["review_status"] = json!("REVIEWED");
        let failed = run_mut(&mut current, "development", "canonical");
        let case = failed["cases"]["passed"].as_array_mut().unwrap().remove(0);
        failed["cases"]["failed"].as_array_mut().unwrap().push(case);
        let gate = gate::evaluate(
            &BaselineFile::Document(document),
            &current,
            &Order::smoke(),
            &f.expected,
            Need::Required,
        );
        // The current payload's own case counts no longer match its must/cannot-link ratios,
        // and the comparison sees a regression: both stop it
        assert_eq!(gate.overall_status, "FAIL");
        assert!(!gate.passes());
    }
}

/// GA, FGA, PA and FTA on the Loghub data under `VEYLOG_LOGHUB_DIR`; see
/// `support/accuracy_lab/loghub.rs`.
#[test]
#[ignore = "needs the Loghub data in VEYLOG_LOGHUB_DIR"]
fn loghub_scores() {
    let directory = std::env::var_os("VEYLOG_LOGHUB_DIR").expect("VEYLOG_LOGHUB_DIR is not set");
    let sets = loghub::find(Path::new(&directory)).unwrap_or_else(|e| panic!("{e}"));
    assert!(!sets.is_empty(), "no *.log_structured*.csv file");
    println!("| Data set | Records | Labeled | Found | GA | FGA | PA | FTA |");
    println!("|---|---:|---:|---:|---:|---:|---:|---:|");
    let mut sums = [0.0; 4];
    for (name, path) in &sets {
        let text = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let data = loghub::read_csv(&String::from_utf8_lossy(&text))
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let s = loghub::measure(&data, &Settings::default());
        let (records, labeled, found) = (data.messages.len(), s.labeled, s.found);
        let scores = [s.ga, s.fga, s.pa, s.fta];
        let cells = scores.map(|score| format!("{score:.3}")).join(" | ");
        println!("| {name} | {records} | {labeled} | {found} | {cells} |");
        for (sum, score) in sums.iter_mut().zip(scores) {
            *sum += score;
        }
    }
    let means = sums.map(|sum| format!("{:.3}", sum / sets.len() as f64));
    println!("| **Average** | | | | {} |", means.join(" | "));
}
