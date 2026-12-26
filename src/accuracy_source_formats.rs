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
//! (a missing, extra or duplicated scenario fails). The baseline is a document like those of the
//! lab's datasets and follows the same rules (`provenance`): the commit and the tree it was
//! measured on, the digest of its payload, and a review record once a person accepts it. It is
//! never written by the test: a candidate goes to `<target>/tmp/accuracy-lab/source-formats/` and
//! a person copies it.
//! Nothing here changes production code.

#[path = "../tests/support/accuracy_lab/json_keys.rs"]
#[allow(dead_code)]
mod json_keys;
#[path = "../tests/support/accuracy_lab/provenance.rs"]
mod provenance;
#[path = "../tests/support/accuracy_lab/sha256.rs"]
#[allow(dead_code)]
mod sha256;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use self::sha256::sha256_hex;
use crate::accuracy_parity::adapter;
use crate::depo;
use crate::drain::Settings;
use crate::mask::mask;

const FIXTURE: &str = "tests/data/accuracy_lab/source-formats-v1";
const VERSION: &str = "source-formats-v1";
/// Version of the payload's shape.
const PAYLOAD_SCHEMA_VERSION: u64 = 1;
/// Version of what `measure` counts and how.
const MEASUREMENT_VERSION: u64 = 1;

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FIXTURE)
        .join(name)
}

/// Reads a JSON file of the fixture, refusing a key written twice in one object. Returns its
/// SHA-256 too.
fn read_json(name: &str) -> (Value, String) {
    let text = std::fs::read_to_string(fixture_path(name))
        .unwrap_or_else(|e| panic!("{FIXTURE}/{name}: {e}"));
    if let Err(e) = json_keys::check(&text) {
        panic!("{FIXTURE}/{name}: {e}");
    }
    let value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{FIXTURE}/{name}: {e}"));
    (value, sha256_hex(text.as_bytes()))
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

/// Everything measured on the fixture, and nothing else: it depends only on the binary, the
/// fixture and the settings. The digest of `expected.json` covers the logs too (it holds theirs).
fn payload() -> Value {
    let (expected, expected_sha256) = read_json("expected.json");
    assert_eq!(expected["fixture_version"], json!(VERSION));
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
    json!({
        "schema_version": PAYLOAD_SCHEMA_VERSION,
        "protocol": {
            "profile": "source-formats",
            "measurement_version": MEASUREMENT_VERSION,
            "message_comparison": "masked",
        },
        "engine": {"settings": provenance::settings_json(&Settings::default())},
        "dataset": {
            "version": VERSION,
            "labeling_policy_version": expected["labeling_policy_version"],
            "review_status": expected["review_status"],
            "expected_sha256": expected_sha256,
            "scenarios": scenarios.len(),
            "records": scenarios
                .iter()
                .map(|s| s["records"].as_array().expect("records").len())
                .sum::<usize>(),
        },
        "scenarios": scenarios.iter().map(measure).collect::<Vec<_>>(),
    })
}

/// The scenarios of a payload by name. A missing list, a scenario without a name and a name used
/// twice are errors.
fn by_name(payload: &Value) -> Result<BTreeMap<&str, &Value>, String> {
    let list = payload["scenarios"]
        .as_array()
        .ok_or("the payload has no scenario list")?;
    let mut map = BTreeMap::new();
    for scenario in list {
        let name = scenario["name"].as_str().ok_or("a scenario has no name")?;
        if map.insert(name, scenario).is_some() {
            return Err(format!("scenario {name} appears twice"));
        }
    }
    Ok(map)
}

/// The differences of two JSON values, one line per innermost value that is not equal.
fn differences(path: &str, tracked: &Value, current: &Value, out: &mut Vec<String>) {
    match (tracked, current) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|key| !a.contains_key(*key))) {
                differences(&format!("{path}.{key}"), &tracked[key], &current[key], out);
            }
        }
        _ if tracked != current => out.push(format!("{path}: baseline {tracked}, now {current}")),
        _ => {}
    }
}

/// Checks the tracked baseline document against the current payload, fail-closed: a valid
/// document (`provenance::validate`), measured with this protocol on this fixture, with the same
/// scenarios and the same numbers. Returns every error, none when they agree.
///
/// Stricter than the lab's datasets on purpose: here any change fails, reviewed or not.
fn check_baseline(document: &Value, current: &Value) -> Vec<String> {
    let mut errors = provenance::validate(document);
    let tracked = &document["payload"];
    for part in ["schema_version", "protocol", "engine", "dataset"] {
        differences(part, &tracked[part], &current[part], &mut errors);
    }
    match (by_name(tracked), by_name(current)) {
        (Ok(before), Ok(now)) => {
            for name in now.keys().filter(|name| !before.contains_key(*name)) {
                errors.push(format!("scenario {name} is not in the baseline"));
            }
            for (name, scenario) in before {
                match now.get(name) {
                    Some(result) => differences(name, scenario, result, &mut errors),
                    None => errors.push(format!("scenario {name} is only in the baseline")),
                }
            }
        }
        (before, now) => errors.extend([before.err(), now.err()].into_iter().flatten()),
    }
    // Whatever the checks above do not name: another key, another order
    if errors.is_empty() && tracked != current {
        errors.push("the baseline payload is not the current one".to_owned());
    }
    errors
}

/// Where the candidate goes: `<target>/tmp/accuracy-lab/source-formats`. A unit test does not
/// get `CARGO_TARGET_TMPDIR`, and how deep the test binary lies depends on the Cargo version;
/// Cargo marks the target directory itself with `CACHEDIR.TAG`.
fn output_dir() -> PathBuf {
    let exe = std::env::current_exe().expect("test binary path");
    let target = exe
        .ancestors()
        .find(|dir| dir.join("CACHEDIR.TAG").is_file())
        .unwrap_or_else(|| exe.parent().expect("directory of the test binary"));
    target.join("tmp/accuracy-lab/source-formats")
}

#[test]
fn source_format_profile() {
    let current = payload();
    assert_eq!(
        provenance::canonical(&current),
        provenance::canonical(&payload()),
        "the profile is not deterministic"
    );
    for result in current["scenarios"].as_array().unwrap() {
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

    let candidate = provenance::candidate(&current, "source-formats");
    assert_eq!(check_baseline(&candidate, &current), Vec::<String>::new());
    let path = output_dir().join("baseline-candidate.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = serde_json::to_string_pretty(&candidate).unwrap() + "\n";
    std::fs::write(&path, text).unwrap();
    println!("  candidate: {}", path.display());

    let (baseline, _) = read_json("baseline.json");
    println!(
        "  labels {}, baseline {}",
        current["dataset"]["review_status"], baseline["review"]
    );
    let errors = check_baseline(&baseline, &current);
    assert!(
        errors.is_empty(),
        "the source-format result differs from the baseline; review the candidate:\n{}",
        errors.join("\n")
    );
    // A pending baseline may come from a dirty tree; the tracked one does not
    let environment = &baseline["environment"];
    assert!(provenance::full_commit(environment), "{environment}");
    assert_eq!(environment["dirty"], json!(false), "{environment}");
}

/// Every way a baseline can be wrong stops the profile, and only a baseline with a clean
/// measurement commit and a review record can be accepted.
#[test]
fn a_wrong_baseline_is_refused() {
    let current = payload();
    let mut valid = provenance::candidate(&current, "source-formats");
    valid["environment"]["commit"] = json!("0123456789abcdef0123456789abcdef01234567");
    valid["environment"]["dirty"] = json!(true);
    // The errors after an edit; `sign` computes the digest again, as a careful editor would
    let check = |sign: bool, edit: &dyn Fn(&mut Value)| {
        let mut document = valid.clone();
        edit(&mut document);
        if sign {
            let digest = sha256_hex(provenance::canonical(&document["payload"]).as_bytes());
            document["payload_sha256"] = json!(digest);
        }
        check_baseline(&document, &current).join("\n")
    };
    assert_eq!(check(false, &|_| {}), "", "pending, on a dirty tree");

    type Edit = fn(&mut Value);
    let broken: [(&str, bool, Edit); 13] = [
        ("payload_sha256 does not match", false, |d| {
            d["payload"]["scenarios"][0]["parser"]["records_parsed"] = json!(3);
        }),
        (
            "trailing-context.parser.records_parsed: baseline 3, now 4",
            true,
            |d| {
                d["payload"]["scenarios"][0]["parser"]["records_parsed"] = json!(3);
            },
        ),
        (
            "trailing-context.parser.extra: baseline 1, now null",
            true,
            |d| {
                d["payload"]["scenarios"][0]["parser"]["extra"] = json!(1);
            },
        ),
        (
            "scenario trailing-context is not in the baseline",
            true,
            |d| {
                d["payload"]["scenarios"].as_array_mut().unwrap().remove(0);
            },
        ),
        ("scenario other is only in the baseline", true, |d| {
            d["payload"]["scenarios"][0]["name"] = json!("other");
        }),
        ("scenario trailing-context appears twice", true, |d| {
            let first = d["payload"]["scenarios"][0].clone();
            d["payload"]["scenarios"]
                .as_array_mut()
                .unwrap()
                .push(first);
        }),
        ("the payload has no scenario list", true, |d| {
            d["payload"]["scenarios"] = Value::Null;
        }),
        ("dataset.expected_sha256", true, |d| {
            d["payload"]["dataset"]["expected_sha256"] = json!("0");
        }),
        ("engine.settings.max_children", true, |d| {
            d["payload"]["engine"]["settings"]["max_children"] = json!(50);
        }),
        ("not the current one", true, |d| {
            d["payload"]["extra"] = json!(1)
        }),
        ("missing environment", false, |d| {
            d.as_object_mut().unwrap().remove("environment");
        }),
        ("unknown key scenarios", false, |d| {
            d["scenarios"] = json!([])
        }),
        ("unknown review", false, |d| d["review"] = json!("APPROVED")),
    ];
    for (expected, sign, edit) in broken {
        let errors = check(sign, &edit);
        assert!(errors.contains(expected), "{expected}: {errors:?}");
    }

    // Accepting it: the lab's rules
    let accept = |d: &mut Value| {
        d["review"] = json!("REVIEWED");
        d["environment"]["dirty"] = json!(false);
        d["review_record"] = json!({"reviewed_by": "maintainer", "reviewed_on": "2026-12-26",
                                    "decision_record": "docs/review/accuracy-policy-decisions.md"});
    };
    assert_eq!(check(false, &accept), "");
    let refused: [(&str, Edit); 4] = [
        ("clean working tree", |d| {
            d["environment"]["dirty"] = json!(true);
        }),
        ("full commit hash", |d| {
            d["environment"]["commit"] = json!("0123456");
        }),
        ("review_record.reviewed_by", |d| {
            d["review_record"]["reviewed_by"] = json!(" ");
        }),
        ("not REVIEWED", |d| d["review"] = json!("REVIEW_PENDING")),
    ];
    for (expected, edit) in refused {
        let errors = check(false, &|d| {
            accept(d);
            edit(d);
        });
        assert!(errors.contains(expected), "{expected}: {errors:?}");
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
    let (expected, _) = read_json("expected.json");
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
        assert_eq!(raw.0, messages, "{name}");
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
/// Faz 02B as (30, 29, 29). The miss was O2: the broken JSON line of `broken-json` joined the
/// previous record. It is a record of its own now (policy P12, option a).
const RAW_PARSED_TOTALS: (usize, usize, usize) = (31, 31, 31);
