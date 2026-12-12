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

use std::path::{Path, PathBuf};
use std::time::Instant;

use accuracy_lab::comparison;
use accuracy_lab::dataset::{self, Dataset};
use accuracy_lab::metrics::Ratio;
use accuracy_lab::ordering::Order;
use accuracy_lab::report;
use accuracy_lab::runner::{self, RunResult};
use drain::Settings;
use serde_json::Value;

/// The v1 dataset, relative to the package root.
const V1: &str = "tests/data/accuracy_lab/v1";

/// Known limits, written into every report.
const LIMITATIONS: [&str; 8] = [
    "Synthetic, fictional messages; not a guarantee of accuracy on real logs.",
    "Measures masking + Drain on messages; report rows are further split by level and exception fingerprint (see the production parity tests).",
    "Labels are REVIEW_PENDING until a person reviews them; the dataset was authored with AI help.",
    "Default engine settings only; no parameter tuning in Faz 01.",
    "Diagnostic categories are assigned only with evidence; the rest is `unknown`.",
    "B-cubed metrics are not computed (optional in the specification).",
    "Messages are clustered as given. 48 v1 messages end in ` {...}`; in a Laravel text log the parser would take that as context and cluster only the text before it (Monolog JSON logs keep it).",
    "On v1 no leaf position exceeds max_children, so the second pass never runs and every order gives the same result; order sensitivity is covered by the parity tests, not by v1.",
];

fn package_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// Reports go to the target directory, never to the source tree.
fn output_dir(profile: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("accuracy-lab")
        .join(profile)
}

fn load_v1() -> Dataset {
    dataset::load_dir(&package_path(V1)).unwrap_or_else(|errors| {
        panic!("dataset {V1} is invalid:\n{}", errors.join("\n"));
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

/// The baseline payload and its review status; `None` only if there is no baseline file. A file
/// that cannot be read is an error, and so is an edited payload: its digest is checked.
fn baseline() -> Option<(Value, String)> {
    let path = package_path(&format!("{V1}/baseline.json"));
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => panic!("{}: {e}", path.display()),
    };
    let document: Value = serde_json::from_str(&text).expect("baseline.json is valid JSON");
    let payload = document["payload"].clone();
    let digest = accuracy_lab::sha256::sha256_hex(report::canonical(&payload).as_bytes());
    assert_eq!(
        document["payload_sha256"].as_str(),
        Some(digest.as_str()),
        "baseline.json: payload_sha256 does not match the payload"
    );
    let review = document["review"].as_str().unwrap_or("").to_owned();
    assert!(
        ["REVIEW_PENDING", "REVIEWED"].contains(&review.as_str()),
        "baseline.json: unknown review {review:?}"
    );
    Some((payload, review))
}

/// Whether a profile needs the baseline. The gated profiles fail without one: a missing
/// baseline must not turn the regression gate off. Only a baseline candidate may be written
/// without one, so that a first baseline can be made.
#[derive(Clone, Copy, PartialEq)]
enum Baseline {
    Required,
    Optional,
}

/// Runs one profile on v1, checks determinism, writes the report into its own directory
/// `output` and compares it with the baseline. Returns the payload and the comparison.
fn v1_profile(
    profile: &str,
    output: &str,
    orders: &[Order],
    needs: Baseline,
) -> (Value, Option<Value>) {
    let dataset = load_v1();
    let settings = Settings::default();
    let started = Instant::now();
    let runs = run_all(&dataset, orders, &settings);
    let elapsed = started.elapsed();
    let status = if dataset.review_status == "REVIEWED" {
        "PASS"
    } else {
        "REVIEW_PENDING"
    };
    let dataset_json = report::dataset_json(&dataset);
    let mut payload = report::payload(
        profile,
        status,
        &dataset_json,
        &settings,
        &runs,
        &LIMITATIONS,
    );

    // Determinism: a second run from scratch gives the same bytes
    let again = run_all(&dataset, orders, &settings);
    let second = report::payload(
        profile,
        status,
        &dataset_json,
        &settings,
        &again,
        &LIMITATIONS,
    );
    assert_eq!(
        report::canonical(&payload),
        report::canonical(&second),
        "the payload is not deterministic"
    );

    let baseline = baseline();
    assert!(
        baseline.is_some() || needs == Baseline::Optional,
        "{V1}/baseline.json is missing: the {profile} profile is gated on it; write a candidate \
         with `baseline_candidate` and have a person review it"
    );
    let comparison = baseline.map(|(base, review)| {
        let mut result = comparison::compare(&base, &payload);
        result["baseline_review"] = Value::from(review);
        result
    });
    // A regression against the baseline fails the measurement, whatever the labels' status
    if comparison
        .as_ref()
        .is_some_and(|c| c["status"] == "REGRESSION")
    {
        payload["status"] = Value::from("FAIL");
    }
    let dir = output_dir(output);
    report::write(&dir, &payload, comparison.as_ref(), profile).expect("report written");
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
    if let Some(c) = &comparison {
        println!("  baseline comparison: {}", c["status"]);
    }
    (payload, comparison)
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
    report::write(&output_dir("legacy"), &payload, None, "legacy").expect("report written");
}

/// Smoke profile: both v1 splits in canonical order and with seed 42. Runs on every
/// `cargo test`.
#[test]
fn smoke_profile() {
    let (payload, comparison) = v1_profile("smoke", "smoke", &Order::smoke(), Baseline::Required);
    assert_eq!(payload["runs"].as_array().unwrap().len(), 4);
    let c = comparison.expect("compared with the baseline");
    assert_ne!(
        c["status"], "INCOMPARABLE",
        "baseline is not comparable: {}",
        c["reasons"]
    );
    assert_eq!(
        c["regressions"],
        serde_json::json!([]),
        "regressions against the baseline"
    );
}

/// Full profile: every order of `Order::full`. Manual:
/// `cargo test --test accuracy_lab full_profile -- --ignored --exact --nocapture`
#[test]
#[ignore = "full order matrix; run with --ignored"]
fn full_profile() {
    let (payload, comparison) = v1_profile("full", "full", &Order::full(), Baseline::Required);
    assert_eq!(payload["runs"].as_array().unwrap().len(), 16);
    let c = comparison.expect("compared with the baseline");
    assert_ne!(
        c["status"], "INCOMPARABLE",
        "baseline is not comparable: {}",
        c["reasons"]
    );
    assert_eq!(
        c["regressions"],
        serde_json::json!([]),
        "regressions against the baseline"
    );
}

/// Writes a baseline candidate (full profile) into the target directory. It never writes the
/// tracked baseline: a person reviews the candidate and copies it to
/// `tests/data/accuracy_lab/v1/baseline.json`.
/// `cargo test --test accuracy_lab baseline_candidate -- --ignored --exact --nocapture`
#[test]
#[ignore = "writes a baseline candidate for review; run with --ignored"]
fn baseline_candidate() {
    let (payload, _) = v1_profile("full", "baseline", &Order::full(), Baseline::Optional);
    // Only what the comparison reads: small enough to review
    let payload = comparison::view(&payload);
    let text = report::canonical(&payload);
    let document = serde_json::json!({
        "review": "REVIEW_PENDING",
        "note": "Measured on the commit in `environment`; not approved until a person reviews it.",
        "payload_sha256": accuracy_lab::sha256::sha256_hex(text.as_bytes()),
        "environment": report::environment("full"),
        "payload": payload,
    });
    let path = output_dir("baseline").join("baseline-candidate.json");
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
    std::fs::write(&path, json + "\n").unwrap();
    println!("baseline candidate: {}", path.display());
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
