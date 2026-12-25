//! Comparing a report payload with a reviewed baseline payload.
//!
//! Two payloads are comparable only when the report schema, the protocol (metric, ordering and
//! adapter versions, template rule), the engine settings and the dataset manifest digest are the
//! same; otherwise the result is `INCOMPARABLE` with the reasons, and nothing is compared. The
//! profile may differ: runs are matched by (split, order ID), and a matched pair must also have
//! the same order digest.
//!
//! Regressions, per matched run:
//!
//! - a critical case that passed in the baseline fails now;
//! - a pair of gold groups merged now that was not merged in the baseline;
//! - a gold group split now that was not split in the baseline.
//!
//! Metric changes are listed separately and are not judged here: an F1 gain does not excuse a
//! regression, and tolerances belong to a later phase.
//!
//! Status: `INCOMPARABLE`, `REGRESSION` (at least one regression), `CHANGED` (no regression, some
//! metric or finding changed) or `IDENTICAL`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

fn merged_pairs(run: &Value) -> BTreeSet<(String, String)> {
    let mut pairs = BTreeSet::new();
    for merge in run["false_merges"].as_array().into_iter().flatten() {
        let groups: Vec<String> = merge["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|g| g["group_id"].as_str().map(str::to_owned))
            .collect();
        for (i, a) in groups.iter().enumerate() {
            for b in &groups[i + 1..] {
                let (a, b) = if a <= b { (a, b) } else { (b, a) };
                pairs.insert((a.clone(), b.clone()));
            }
        }
    }
    pairs
}

fn split_groups(run: &Value) -> BTreeSet<String> {
    run["false_splits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s["group_id"].as_str().map(str::to_owned))
        .collect()
}

fn case_ids(run: &Value, outcome: &str) -> BTreeSet<String> {
    run["cases"][outcome]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().map(str::to_owned))
        .collect()
}

/// The runs of a payload by (split, order ID). A run without a usable key, or a key that occurs
/// twice, is a reason against comparing: a map would keep one of the duplicates silently.
fn runs_by_key<'a>(
    side: &str,
    payload: &'a Value,
    reasons: &mut Vec<String>,
) -> BTreeMap<(String, String), &'a Value> {
    let mut runs = BTreeMap::new();
    for (i, run) in payload["runs"].as_array().into_iter().flatten().enumerate() {
        match (run["split"].as_str(), run["order_id"].as_str()) {
            (Some(split), Some(order)) if !split.is_empty() && !order.is_empty() => {
                if runs
                    .insert((split.to_owned(), order.to_owned()), run)
                    .is_some()
                {
                    reasons.push(format!("{side}: duplicate run {split} {order}"));
                }
            }
            _ => reasons.push(format!("{side}: runs[{i}] has no split or order_id")),
        }
    }
    runs
}

/// The value of a `{numerator, denominator}` ratio; `None` when undefined or missing.
fn ratio_value(ratio: &Value) -> Option<f64> {
    let (n, d) = (ratio["numerator"].as_f64()?, ratio["denominator"].as_f64()?);
    (d > 0.0).then_some(n / d)
}

/// The part of a payload a baseline keeps and the comparison reads: identity, and per run the
/// order, counts, metrics, merged groups, split groups, case outcomes and template misses.
/// Examples, slices, per-group details and the summary are left out to keep the tracked
/// baseline small; `view(view(p)) == view(p)`.
pub fn view(payload: &Value) -> Value {
    let pick = |value: &Value, keys: &[&str]| -> Value {
        keys.iter()
            .filter_map(|&k| value.get(k).map(|v| (k.to_owned(), v.clone())))
            .collect::<serde_json::Map<_, _>>()
            .into()
    };
    let runs: Vec<Value> = payload["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|run| {
            let mut kept = pick(
                run,
                &[
                    "split",
                    "order_id",
                    "seed",
                    "order_sha256",
                    "status",
                    "records",
                    "groups",
                    "clusters",
                    "first_pass_clusters",
                    "second_pass",
                    "pairs",
                    "false_merge_count",
                    "false_split_count",
                ],
            );
            // Ratios as their exact integer parts only: a float read back from JSON may differ
            // in the last bit, an integer does not
            kept["metrics"] = run["metrics"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(name, r)| (name.clone(), pick(r, &["numerator", "denominator"])))
                .collect::<serde_json::Map<_, _>>()
                .into();
            kept["false_merges"] = run["false_merges"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|m| {
                    let groups: Vec<Value> = m["groups"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|g| pick(g, &["group_id", "records"]))
                        .collect();
                    json!({"pattern": m["pattern"], "groups": groups, "category": m["category"]})
                })
                .collect();
            kept["false_splits"] = run["false_splits"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|sp| pick(sp, &["group_id", "category"]))
                .collect();
            kept["template_misses"] = run["template_misses"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| pick(t, &["group_id", "actual", "category"]))
                .collect();
            kept["cases"] = pick(&run["cases"], &["passed", "failed"]);
            kept
        })
        .collect();
    let mut kept = pick(
        payload,
        &["schema_version", "status", "protocol", "engine", "dataset"],
    );
    kept["runs"] = runs.into();
    kept
}

/// Compares `current` with `baseline`; both are report payloads or their `view`s.
pub fn compare(baseline: &Value, current: &Value) -> Value {
    let (baseline, current) = (&view(baseline), &view(current));
    let mut reasons = Vec::new();
    let same = |path: &[&str]| {
        let get = |v: &Value| path.iter().fold(v.clone(), |v, key| v[*key].clone());
        get(baseline) == get(current)
    };
    if !same(&["schema_version"]) {
        reasons.push("report schema_version differs".to_owned());
    }
    for key in [
        "metrics_version",
        "ordering_version",
        "adapter_version",
        "template_comparison",
    ] {
        if !same(&["protocol", key]) {
            reasons.push(format!("protocol {key} differs"));
        }
    }
    if !same(&["engine", "settings"]) {
        reasons.push("engine settings differ".to_owned());
    }
    if !same(&["dataset", "manifest_sha256"]) || baseline["dataset"]["manifest_sha256"].is_null() {
        // Still incomparable, but say whether only the manifest changed (H09): the same split
        // files under another manifest is a metadata change such as review_status, not new data
        let files = |p: &Value| -> Vec<Value> {
            p["dataset"]["splits"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| json!([s["name"], s["sha256"]]))
                .collect()
        };
        if !files(baseline).is_empty() && files(baseline) == files(current) {
            reasons.push(
                "dataset manifest SHA-256 differs; the split files are identical, so the change \
                 is in the manifest only (metadata such as review_status, or the cases file): \
                 write and review a new baseline candidate"
                    .to_owned(),
            );
        } else {
            reasons.push("dataset manifest SHA-256 differs".to_owned());
        }
    }
    let base_runs = runs_by_key("baseline", baseline, &mut reasons);
    let current_runs = runs_by_key("current", current, &mut reasons);
    // A metric missing on either side is not a change to report but a payload to reject
    for (side, payload) in [("baseline", baseline), ("current", current)] {
        for run in payload["runs"].as_array().into_iter().flatten() {
            for name in crate::accuracy_lab::gate::REQUIRED_METRICS {
                if run["metrics"].get(name).is_none() {
                    reasons.push(format!(
                        "{side}: {} {}: metric {name} missing",
                        run["split"], run["order_id"]
                    ));
                }
            }
        }
    }
    let mut matched = Vec::new();
    let mut not_in_baseline = Vec::new();
    for (key, run) in &current_runs {
        match base_runs.get(key) {
            Some(base) if base["order_sha256"] == run["order_sha256"] => {
                matched.push((key, *base, *run))
            }
            Some(_) => reasons.push(format!("{} {}: order SHA-256 differs", key.0, key.1)),
            None => not_in_baseline.push(format!("{} {}", key.0, key.1)),
        }
    }
    // Baseline runs the current report does not have (a smaller profile is not an error)
    let missing_in_current: Vec<String> = base_runs
        .keys()
        .filter(|key| !current_runs.contains_key(*key))
        .map(|(split, order)| format!("{split} {order}"))
        .collect();
    if matched.is_empty() && reasons.is_empty() {
        reasons.push("no run in common with the baseline".to_owned());
    }
    if !reasons.is_empty() {
        return json!({
            "status": "INCOMPARABLE",
            "reasons": reasons,
            "regressions": [],
            "metric_deltas": [],
            "not_in_baseline": not_in_baseline,
            "missing_in_current": missing_in_current,
        });
    }

    let mut regressions = Vec::new();
    let mut deltas = Vec::new();
    let mut changed = false;
    for ((split, order), base, run) in matched {
        let at = |kind: &str, detail: Value| json!({"split": split, "order_id": order, "kind": kind, "detail": detail});
        for case in case_ids(base, "passed").intersection(&case_ids(run, "failed")) {
            regressions.push(at("case_now_fails", json!(case)));
        }
        let (base_pairs, pairs) = (merged_pairs(base), merged_pairs(run));
        for (a, b) in pairs.difference(&base_pairs) {
            regressions.push(at("new_false_merge", json!([a, b])));
        }
        for group in split_groups(run).difference(&split_groups(base)) {
            regressions.push(at("new_false_split", json!(group)));
        }
        changed |= pairs != base_pairs
            || split_groups(run) != split_groups(base)
            || case_ids(run, "failed") != case_ids(base, "failed")
            || base["template_misses"] != run["template_misses"];
        // Metrics of either side, so that a metric missing on one side is a change too
        let names: std::collections::BTreeSet<&String> = [&base["metrics"], &run["metrics"]]
            .into_iter()
            .filter_map(Value::as_object)
            .flat_map(|m| m.keys())
            .collect();
        for name in names {
            let (before, value) = (&base["metrics"][name], &run["metrics"][name]);
            if before != value {
                deltas.push(json!({
                    "split": split, "order_id": order, "metric": name,
                    "baseline": ratio_value(before), "current": ratio_value(value),
                    "delta": ratio_value(value).zip(ratio_value(before)).map(|(c, b)| c - b),
                }));
            }
        }
        for key in ["clusters", "false_merge_count", "false_split_count"] {
            if base[key] != run[key] {
                deltas.push(json!({
                    "split": split, "order_id": order, "metric": key,
                    "baseline": base[key], "current": run[key],
                }));
            }
        }
    }
    let status = if !regressions.is_empty() {
        "REGRESSION"
    } else if changed || !deltas.is_empty() {
        "CHANGED"
    } else {
        "IDENTICAL"
    };
    json!({
        "status": status,
        "reasons": [],
        "regressions": regressions,
        "metric_deltas": deltas,
        "not_in_baseline": not_in_baseline,
        "missing_in_current": missing_in_current,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(merges: Value, splits: Value, passed: Value, failed: Value, f1: f64) -> Value {
        // Every required metric; only F1 varies between the fixtures
        let mut metrics = serde_json::Map::new();
        for name in crate::accuracy_lab::gate::REQUIRED_METRICS {
            metrics.insert(name.to_owned(), json!({"numerator": 1, "denominator": 2}));
        }
        metrics.insert(
            "f1".to_owned(),
            json!({"numerator": (f1 * 100.0) as u64, "denominator": 100, "value": f1}),
        );
        json!({
            "schema_version": 1,
            "protocol": {"metrics_version": 1, "ordering_version": 1, "adapter_version": 1,
                         "template_comparison": "byte-exact", "profile": "smoke"},
            "engine": {"settings": {"similarity_threshold": 0.7}},
            "dataset": {"manifest_sha256": "abc"},
            "runs": [{
                "split": "development", "order_id": "canonical", "order_sha256": "o",
                "false_merges": merges, "false_splits": splits,
                "cases": {"passed": passed, "failed": failed},
                "metrics": metrics,
                "template_misses": [],
                "clusters": 3, "false_merge_count": 0, "false_split_count": 0,
            }],
        })
    }

    fn base() -> Value {
        payload(json!([]), json!([]), json!(["c1", "c2"]), json!([]), 0.9)
    }

    #[test]
    fn view_is_stable_and_comparable() {
        let full = base();
        assert_eq!(view(&view(&full)), view(&full));
        assert_eq!(compare(&view(&full), &full)["status"], "IDENTICAL");
    }

    #[test]
    fn identical_payloads() {
        assert_eq!(compare(&base(), &base())["status"], "IDENTICAL");
    }

    #[test]
    fn both_directions_are_reported() {
        let mut larger = base();
        let mut extra = larger["runs"][0].clone();
        extra["order_id"] = json!("reverse");
        larger["runs"].as_array_mut().unwrap().push(extra);
        assert_eq!(
            compare(&larger, &base())["missing_in_current"],
            json!(["development reverse"])
        );
        assert_eq!(
            compare(&base(), &larger)["not_in_baseline"],
            json!(["development reverse"])
        );
        // A metric that disappears is not a change but a payload that cannot be compared
        // (Faz 01.1; it was `CHANGED` before)
        let mut fewer = base();
        fewer["runs"][0]["metrics"] = json!({});
        let result = compare(&base(), &fewer);
        assert_eq!(result["status"], "INCOMPARABLE");
        assert!(result["reasons"].to_string().contains("metric f1 missing"));
    }

    #[test]
    fn duplicate_and_keyless_runs_are_incomparable() {
        let mut duplicated = base();
        let copy = duplicated["runs"][0].clone();
        duplicated["runs"].as_array_mut().unwrap().push(copy);
        for (baseline, current) in [(&duplicated, &base()), (&base(), &duplicated)] {
            let result = compare(baseline, current);
            assert_eq!(result["status"], "INCOMPARABLE");
            assert!(
                result["reasons"]
                    .to_string()
                    .contains("duplicate run development canonical")
            );
        }
        let mut keyless = base();
        keyless["runs"][0]["split"] = Value::Null;
        assert_eq!(compare(&keyless, &base())["status"], "INCOMPARABLE");
    }

    #[test]
    fn regressions_are_found() {
        let current = payload(
            json!([{"groups": [{"group_id": "b"}, {"group_id": "a"}]}]),
            json!([{"group_id": "g"}]),
            json!(["c1"]),
            json!(["c2"]),
            0.95,
        );
        let result = compare(&base(), &current);
        assert_eq!(result["status"], "REGRESSION");
        let kinds: Vec<&str> = result["regressions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["kind"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            ["case_now_fails", "new_false_merge", "new_false_split"]
        );
        // A higher F1 is reported but does not cancel the regressions
        assert_eq!(result["metric_deltas"][0]["metric"], "f1");
    }

    #[test]
    fn improvements_are_changes_not_regressions() {
        let before = payload(
            json!([{"groups": [{"group_id": "a"}, {"group_id": "b"}]}]),
            json!([]),
            json!([]),
            json!(["c1"]),
            0.5,
        );
        let after = payload(json!([]), json!([]), json!(["c1"]), json!([]), 0.6);
        assert_eq!(compare(&before, &after)["status"], "CHANGED");
    }

    #[test]
    fn mismatched_identity_is_incomparable() {
        for (path, value) in [
            (vec!["dataset", "manifest_sha256"], json!("other")),
            (
                vec!["engine", "settings"],
                json!({"similarity_threshold": 0.8}),
            ),
            (vec!["protocol", "ordering_version"], json!(2)),
            (vec!["schema_version"], json!(2)),
        ] {
            let mut current = base();
            let mut slot = &mut current;
            for key in &path {
                slot = &mut slot[*key];
            }
            *slot = value;
            let result = compare(&base(), &current);
            assert_eq!(result["status"], "INCOMPARABLE", "{path:?}");
            assert_eq!(result["regressions"], json!([]));
        }
        let mut other_order = base();
        other_order["runs"][0]["order_sha256"] = json!("x");
        assert_eq!(compare(&base(), &other_order)["status"], "INCOMPARABLE");
        let mut no_common = base();
        no_common["runs"][0]["order_id"] = json!("reverse");
        assert_eq!(compare(&base(), &no_common)["status"], "INCOMPARABLE");
    }
}
