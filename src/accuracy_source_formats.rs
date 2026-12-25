//! Accuracy Lab source-format profile (Faz 01.1, H04; test-only).
//!
//! The v1 dataset holds bare messages: it measures clustering, not reading. This profile runs the
//! real reading path (`depo::metinden`: format detection, the Laravel and Monolog parsers, context
//! splitting, continuation lines) on the raw logs of `tests/data/accuracy_lab/source-formats-v1`
//! and measures two things apart:
//!
//! - parser metrics: did the parser find the expected records, and is each record's message the
//!   expected one? The store keeps the masked message only, so a message counts as right when
//!   its mask equals the mask of the expected message (`mask` is deterministic; a difference
//!   only in a masked number is not seen);
//! - clustering metrics: pairwise precision and recall of the store's final clusters against the
//!   gold groups, next to the same metrics of the adapter run on the expected messages. The
//!   difference between the two is what the reading path costs or gains.
//!
//! The numbers are compared with the tracked `baseline.json` of the fixture, exactly, fail-closed
//! (a missing, extra or duplicated scenario fails). The baseline is never written by the test: a
//! candidate goes to `<target>/tmp/accuracy-lab/source-formats/` and a person copies it.
//! Nothing here changes production code.

#[path = "../tests/support/accuracy_lab/json_keys.rs"]
#[allow(dead_code)]
mod json_keys;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::accuracy_parity::adapter;
use crate::depo;
use crate::drain::Settings;
use crate::mask::mask;

const FIXTURE: &str = "tests/data/accuracy_lab/source-formats-v1";

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FIXTURE)
        .join(name)
}

/// Reads a JSON file of the fixture, refusing a key written twice in one object.
fn read_json(name: &str) -> Value {
    let text = std::fs::read_to_string(fixture_path(name))
        .unwrap_or_else(|e| panic!("{FIXTURE}/{name}: {e}"));
    if let Err(e) = json_keys::check(&text) {
        panic!("{FIXTURE}/{name}: {e}");
    }
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{FIXTURE}/{name}: {e}"))
}

fn sha256_hex(bytes: &[u8]) -> String {
    // The lab's SHA-256, compiled here too
    #[path = "../tests/support/accuracy_lab/sha256.rs"]
    #[allow(dead_code)]
    mod sha256;
    sha256::sha256_hex(bytes)
}

/// Pairwise counts of an assignment against gold labels: (true positives, predicted pairs,
/// gold pairs).
fn pairs(assignment: &[usize], gold: &[usize]) -> (u64, u64, u64) {
    let choose2 = |n: u64| n * n.saturating_sub(1) / 2;
    let mut both: BTreeMap<(usize, usize), u64> = BTreeMap::new();
    let mut predicted: BTreeMap<usize, u64> = BTreeMap::new();
    let mut expected: BTreeMap<usize, u64> = BTreeMap::new();
    for (&a, &g) in assignment.iter().zip(gold) {
        *both.entry((a, g)).or_default() += 1;
        *predicted.entry(a).or_default() += 1;
        *expected.entry(g).or_default() += 1;
    }
    (
        both.values().map(|&n| choose2(n)).sum(),
        predicted.values().map(|&n| choose2(n)).sum(),
        expected.values().map(|&n| choose2(n)).sum(),
    )
}

fn pairs_json((tp, predicted, gold): (u64, u64, u64)) -> Value {
    json!({"true_positive": tp, "predicted_pairs": predicted, "gold_pairs": gold})
}

/// The measurement of one scenario.
fn measure(scenario: &Value) -> Value {
    let name = scenario["name"].as_str().expect("scenario name");
    let log_name = scenario["log"].as_str().expect("scenario log");
    let bytes = std::fs::read(fixture_path(log_name)).expect("scenario log file");
    assert_eq!(
        sha256_hex(&bytes),
        scenario["log_sha256"].as_str().unwrap(),
        "{name}: the log file does not match expected.json"
    );
    let text = String::from_utf8(bytes).expect("UTF-8 log");
    let records = scenario["records"].as_array().expect("records");
    let expected: Vec<&str> = records
        .iter()
        .map(|r| r["message"].as_str().unwrap())
        .collect();
    let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
    let gold: Vec<usize> = records
        .iter()
        .map(|r| {
            let next = groups.len();
            *groups.entry(r["group"].as_str().unwrap()).or_insert(next)
        })
        .collect();

    // The real reading path
    let store = depo::metinden(&text);
    let subgroups = store.alt_gruplar();
    let parsed: Vec<(String, usize)> = store
        .kayitlar()
        .map(|(_, subgroup)| {
            let sub = &subgroups[subgroup as usize];
            (store.maskeli_mesaj(sub.maskeli()).to_owned(), sub.kume())
        })
        .collect();
    let aligned = parsed.len().min(expected.len());
    let wrong: Vec<Value> = (0..aligned)
        .filter(|&i| parsed[i].0 != mask(expected[i]).as_ref())
        .map(|i| {
            json!({"record": i, "expected_masked": mask(expected[i]).as_ref(),
                   "parsed_masked": parsed[i].0})
        })
        .collect();
    let parser = json!({
        "records_expected": expected.len(),
        "records_parsed": parsed.len(),
        "record_count_matches": parsed.len() == expected.len(),
        "messages_compared": aligned,
        "messages_exact": aligned - wrong.len(),
        "message_mismatches": wrong,
    });

    // Clustering: the store's clusters (only when the records line up) and the adapter on the
    // expected messages
    let store_pairs = (parsed.len() == expected.len()).then(|| {
        let assignment: Vec<usize> = parsed.iter().map(|(_, c)| *c).collect();
        pairs_json(pairs(&assignment, &gold))
    });
    let lab = adapter::run(&expected, &Settings::default());
    let clustering = json!({
        "gold_groups": groups.len(),
        "from_parsed_records": store_pairs.unwrap_or(Value::Null),
        "from_expected_messages": pairs_json(pairs(&lab.assignment, &gold)),
        "clusters_from_parsed": parsed.iter().map(|(_, c)| *c).collect::<BTreeSet<_>>().len(),
        "clusters_from_expected": lab.assignment.iter().collect::<BTreeSet<_>>().len(),
    });
    json!({"name": name, "format": scenario["format"], "parser": parser, "clustering": clustering})
}

/// Where the candidate goes: `<target>/tmp/accuracy-lab/source-formats`, the test binary being
/// `<target>/<profile>/deps/<name>`.
fn output_dir() -> PathBuf {
    let exe = std::env::current_exe().expect("test binary path");
    let target = exe.ancestors().nth(3).expect("target directory");
    target.join("tmp/accuracy-lab/source-formats")
}

#[test]
fn source_format_profile() {
    let expected = read_json("expected.json");
    assert_eq!(expected["fixture_version"], json!("source-formats-v1"));
    let scenarios = expected["scenarios"].as_array().expect("scenarios");
    let names: BTreeSet<&str> = scenarios
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names.len(),
        scenarios.len(),
        "a scenario name is used twice"
    );

    let results: Vec<Value> = scenarios.iter().map(measure).collect();
    let again: Vec<Value> = scenarios.iter().map(measure).collect();
    assert_eq!(results, again, "the profile is not deterministic");
    let candidate = json!({
        "fixture_version": "source-formats-v1",
        "review": "REVIEW_PENDING",
        "scenarios": results,
    });
    let dir = output_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let text = serde_json::to_string_pretty(&candidate).unwrap() + "\n";
    std::fs::write(dir.join("baseline-candidate.json"), &text).unwrap();
    for result in &results {
        let p = &result["parser"];
        let c = &result["clustering"];
        println!(
            "  {:<18} records {}/{} messages {}/{} clusters parsed {} expected {} gold {}",
            result["name"].as_str().unwrap(),
            p["records_parsed"],
            p["records_expected"],
            p["messages_exact"],
            p["messages_compared"],
            c["clusters_from_parsed"],
            c["clusters_from_expected"],
            c["gold_groups"],
        );
    }
    println!(
        "  candidate: {}",
        dir.join("baseline-candidate.json").display()
    );

    // Fail-closed against the tracked baseline: same scenarios, same numbers
    let baseline = read_json("baseline.json");
    assert_eq!(
        baseline["fixture_version"], candidate["fixture_version"],
        "baseline of another fixture"
    );
    // This baseline has no provenance record yet (H09 applies to the lab baselines): until it
    // has one, it can only be pending
    assert_eq!(
        baseline["review"], "REVIEW_PENDING",
        "the source-format baseline can only be REVIEW_PENDING: it has no provenance record"
    );
    let by_name = |doc: &Value| -> BTreeMap<String, Value> {
        let list = doc["scenarios"].as_array().expect("baseline scenarios");
        let map: BTreeMap<String, Value> = list
            .iter()
            .map(|s| (s["name"].as_str().unwrap_or("").to_owned(), s.clone()))
            .collect();
        assert_eq!(map.len(), list.len(), "a scenario appears twice");
        map
    };
    let (tracked, current) = (by_name(&baseline), by_name(&candidate));
    assert_eq!(
        tracked.keys().collect::<Vec<_>>(),
        current.keys().collect::<Vec<_>>(),
        "the baseline does not cover exactly the fixture's scenarios"
    );
    for (name, result) in &current {
        assert_eq!(
            &tracked[name], result,
            "{name}: the source-format result differs from the baseline; review the candidate"
        );
    }
}

/// The comparison is fail-closed: the pairwise counter on a known case.
#[test]
fn pair_counts() {
    // Gold {0,1,2} {3}; clusters {0,1} {2,3}: 1 true pair, 2 predicted, 3 gold
    assert_eq!(pairs(&[7, 7, 9, 9], &[0, 0, 0, 1]), (1, 2, 3));
    assert_eq!(pairs(&[], &[]), (0, 0, 0));
}

/// The messages the parser gives the store, before masking (`Kayit::mesaj`), in record order.
struct RawMessages(Vec<String>);

impl crate::kayit::KayitAlici for RawMessages {
    fn kayit(&mut self, kayit: &crate::kayit::Kayit<'_>, _: crate::kayit::KayitBilgisi) {
        self.0.push(kayit.mesaj().to_owned());
    }
}

/// Faz 02B: the parser check on the raw messages, next to the masked check of
/// `source_format_profile`. The store keeps only masked messages, so the profile compares masks
/// and cannot see a difference in a masked number. Here the real reading path (the format the
/// store detected, `okuyucu::oku`) gives each record's message before masking, and it is compared
/// with the expected message byte for byte. Reported apart; the tracked baseline is not touched.
/// The numbers are asserted: a change in the reading path that only masking hid shows here.
#[test]
fn raw_parsed_messages() {
    let expected = read_json("expected.json");
    let mut totals = (0usize, 0usize, 0usize);
    let mut lines = Vec::new();
    for scenario in expected["scenarios"].as_array().expect("scenarios") {
        let name = scenario["name"].as_str().unwrap();
        let text = std::fs::read_to_string(fixture_path(scenario["log"].as_str().unwrap()))
            .expect("scenario log file");
        let messages: Vec<&str> = scenario["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["message"].as_str().unwrap())
            .collect();
        let store = depo::metinden(&text);
        let mut raw = RawMessages(Vec::new());
        crate::okuyucu::oku(text.as_bytes(), store.satir_bicimi(), &mut raw).expect("in memory");
        // P12 excludes this fixture from v1 approval. Check both surviving records by position so that
        // another dropped line cannot produce the same aggregate score.
        if name == "broken-json" {
            assert_eq!(messages.len(), 3);
            assert_eq!(raw.0, [messages[0], messages[2]], "{name}");
        } else {
            assert_eq!(raw.0, messages, "{name}");
        }
        // The raw messages are those the store masked
        let masked: Vec<String> = store
            .kayitlar()
            .map(|(_, sub)| {
                let sub = &store.alt_gruplar()[sub as usize];
                store.maskeli_mesaj(sub.maskeli()).to_owned()
            })
            .collect();
        assert_eq!(
            raw.0
                .iter()
                .map(|m| mask(m).into_owned())
                .collect::<Vec<_>>(),
            masked,
            "{name}: the raw messages are not the ones the store masked"
        );
        let aligned = raw.0.len().min(messages.len());
        let raw_exact = (0..aligned).filter(|&i| raw.0[i] == messages[i]).count();
        let masked_exact = (0..aligned)
            .filter(|&i| masked[i] == mask(messages[i]).as_ref())
            .count();
        lines.push(format!(
            "  {name:<18} records {}/{} raw exact {raw_exact}/{aligned} masked exact {masked_exact}/{aligned}",
            raw.0.len(),
            messages.len(),
        ));
        totals.0 += aligned;
        totals.1 += raw_exact;
        totals.2 += masked_exact;
    }
    for line in &lines {
        println!("{line}");
    }
    println!(
        "  total: raw exact {}/{} masked exact {}/{}",
        totals.1, totals.0, totals.2, totals.0
    );
    // A raw match is always a masked match; the difference is what masking hides
    assert!(totals.1 <= totals.2);
    assert_eq!(totals, RAW_PARSED_TOTALS, "the raw parser check changed");
}

/// (messages compared, raw exact, masked exact) over all scenarios of the fixture, measured in
/// Faz 02B (the reading path is that of the start commit, `8417664`). The one miss is O2: the
/// broken JSON line of `broken-json` joins the previous record (policy P12, not changed).
const RAW_PARSED_TOTALS: (usize, usize, usize) = (30, 29, 29);
