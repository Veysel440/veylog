//! The versioned report: `accuracy-report.json` for machines, `accuracy-report.md` for people.
//!
//! The JSON file has three parts:
//!
//! - `payload`: everything measured, and nothing else. It depends only on the binary, the
//!   dataset, the settings and the orders, so two runs give byte-identical payloads; objects are
//!   written with sorted keys (serde_json's default map) and every array in a stable order;
//! - `payload_sha256`: the digest of the payload as written (compact JSON);
//! - `environment`: commit, dirty flag, rustc, OS and architecture. Kept out of the payload on
//!   purpose; a value that cannot be found is `null` with no guess.
//!
//! Ratios are written as `{"numerator", "denominator", "value"}`; `value` is `null` when the
//! denominator is zero (undefined), never 0. Counts that do not fit in a u64 are strings.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use super::dataset::{CaseKind, Dataset};
use super::metrics::{self, Ratio};
use super::ordering::ORDERING_VERSION;
use super::runner::{self, RunResult};
use super::sha256::sha256_hex;
use crate::drain::Settings;

pub const REPORT_SCHEMA_VERSION: u64 = 1;
/// Version of the metric definitions in `metrics.rs`.
pub const METRICS_VERSION: u64 = 1;
/// Version of the adapter's pass rules in `adapter.rs`.
pub const ADAPTER_VERSION: u64 = 1;

/// The metrics summarized over orders, with how each is read from a run.
const SUMMARY_METRICS: [&str; 10] = [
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
];

fn count(n: u128) -> Value {
    u64::try_from(n).map_or_else(|_| Value::String(n.to_string()), Value::from)
}

pub fn ratio(r: Ratio) -> Value {
    json!({
        "numerator": count(r.numerator),
        "denominator": count(r.denominator),
        "value": r.value(),
    })
}

fn metric(run: &RunResult, name: &str) -> Ratio {
    let s = &run.scores;
    match name {
        "precision" => s.pairs.precision(),
        "recall" => s.pairs.recall(),
        "f1" => s.pairs.f1().expect("F1 of a scored run"),
        "exact_groups" => s.exact_groups,
        "record_grouping" => s.record_grouping,
        "legacy_template" => s.legacy_template,
        "strict_template" => s.strict_template,
        "rare_groups" => s.rare_groups,
        "singletons" => s.singletons,
        "must_link" => run.case_rate(CaseKind::MustLink),
        "cannot_link" => run.case_rate(CaseKind::CannotLink),
        _ => unreachable!("unknown metric {name}"),
    }
}

/// The engine settings in a payload. `semantic_codes` and `structured_context` are written only
/// when they are on, so the payload of the default engine is the same as before the settings
/// existed.
pub fn settings_json(settings: &Settings) -> Value {
    let mut value = json!({
        "prefix_depth": settings.prefix_depth,
        "similarity_threshold": settings.similarity_threshold,
        "max_children": settings.max_children,
        "flexible_threshold": settings.flexible_threshold,
    });
    if settings.semantic_codes {
        value["semantic_codes"] = json!(true);
    }
    if settings.structured_context {
        value["structured_context"] = json!(true);
    }
    value
}

/// Exactness and template hits per family and per tag (a group counts under every tag any of
/// its records carries).
fn slices(run: &RunResult) -> Value {
    #[derive(Default)]
    struct Slice {
        groups: usize,
        records: usize,
        exact: usize,
        strict: usize,
    }
    let mut families: BTreeMap<&str, Slice> = BTreeMap::new();
    let mut tags: BTreeMap<&str, Slice> = BTreeMap::new();
    for (g, result) in run.scores.per_group.iter().enumerate() {
        let add = |slice: &mut Slice| {
            slice.groups += 1;
            slice.records += result.size;
            slice.exact += usize::from(result.exact);
            slice.strict += usize::from(result.strict_template_hit);
        };
        add(families.entry(&run.group_family[g]).or_default());
        for tag in &run.group_tags[g] {
            add(tags.entry(tag).or_default());
        }
    }
    let to_json = |map: BTreeMap<&str, Slice>| -> Value {
        map.into_iter()
            .map(|(name, s)| {
                (
                    name.to_owned(),
                    json!({
                        "groups": s.groups,
                        "records": s.records,
                        "exact_groups": ratio(Ratio::new(s.exact as u128, s.groups as u128)),
                        "strict_template": ratio(Ratio::new(s.strict as u128, s.groups as u128)),
                    }),
                )
            })
            .collect::<serde_json::Map<_, _>>()
            .into()
    };
    json!({"family": to_json(families), "tag": to_json(tags)})
}

/// The tags of a gold group (union over its records), by group ID.
fn group_tags(run: &RunResult, group: &str) -> Vec<String> {
    run.group_ids
        .binary_search_by(|g| g.as_str().cmp(group))
        .map(|g| run.group_tags[g].iter().cloned().collect())
        .unwrap_or_default()
}

pub fn run_json(run: &RunResult) -> Value {
    let s = &run.scores;
    let metrics: serde_json::Map<String, Value> = SUMMARY_METRICS
        .iter()
        .chain(&["singletons"])
        .map(|&name| (name.to_owned(), ratio(metric(run, name))))
        .collect();
    let merges: Vec<Value> = run
        .merges
        .iter()
        .map(|m| {
            json!({
                "cluster": m.cluster,
                "pattern": m.pattern,
                "groups": m.groups.iter().map(|(g, n, id, message)| json!({
                    "group_id": g, "records": n, "example_record_id": id, "example_message": message,
                    "tags": group_tags(run, g),
                })).collect::<Vec<_>>(),
                "category": m.category,
                "observation": m.observation,
            })
        })
        .collect();
    let splits: Vec<Value> = run
        .splits
        .iter()
        .map(|sp| {
            json!({
                "group_id": sp.group,
                "clusters": sp.clusters.iter().map(|(c, p, n)| json!({
                    "cluster": c, "pattern": p, "records": n,
                })).collect::<Vec<_>>(),
                "category": sp.category,
                "observation": sp.observation,
            })
        })
        .collect();
    let template_misses: Vec<Value> = s
        .per_group
        .iter()
        .enumerate()
        .filter(|(_, g)| !g.strict_template_hit)
        .map(|(g, result)| {
            json!({
                "group_id": run.group_ids[g],
                "expected": run.expected_templates[g],
                "actual": run.patterns[result.legacy_cluster],
                "exact_group": result.exact,
                "legacy_hit": result.legacy_template_hit,
                "category": runner::template_miss_category(
                    &run.expected_templates[g],
                    &run.patterns[result.legacy_cluster],
                ),
            })
        })
        .collect();
    let (passed, failed): (Vec<_>, Vec<_>) = run.cases.iter().partition(|c| c.passed);
    let ids = |cases: Vec<&runner::CaseResult>| -> Vec<String> {
        cases.into_iter().map(|c| c.case_id.clone()).collect()
    };
    json!({
        "split": run.split,
        "order_id": run.order.id(),
        "seed": run.order.seed(),
        "order_sha256": run.order_sha256,
        "status": "COMPLETED",
        "records": s.records,
        "groups": s.groups,
        "clusters": s.clusters,
        "first_pass_clusters": run.first_pass_clusters,
        "second_pass": run.second_pass,
        "pairs": {
            "tp": count(s.pairs.tp),
            "fp": count(s.pairs.fp),
            "fn": count(s.pairs.fn_),
            "predicted_positive": count(s.pairs.predicted_positive),
            "gold_positive": count(s.pairs.gold_positive),
        },
        "metrics": metrics,
        "false_merge_count": s.false_merges.len(),
        "false_split_count": s.false_splits.len(),
        "false_merges": merges,
        "false_splits": splits,
        "template_misses": template_misses,
        "cases": {
            "passed": ids(passed),
            "failed": ids(failed.clone()),
            "failed_details": failed.iter().map(|c| json!({
                "case_id": c.case_id, "kind": c.kind.name(), "reason": c.reason, "tags": c.tags,
            })).collect::<Vec<_>>(),
        },
        "slices": slices(run),
        "per_group": s.per_group.iter().enumerate().map(|(g, r)| json!({
            "group_id": run.group_ids[g],
            "records": r.size,
            "clusters": r.clusters.iter().map(|&(c, n)| json!([c, n])).collect::<Vec<_>>(),
            "exact": r.exact,
            "legacy_template": r.legacy_template_hit,
            "strict_template": r.strict_template_hit,
        })).collect::<Vec<_>>(),
    })
}

fn spread_json(values: &[Option<f64>]) -> Value {
    let sp = runner::spread(values);
    json!({
        "min": sp.min,
        "median": sp.median,
        "max": sp.max,
        "spread": sp.min.zip(sp.max).map(|(lo, hi)| hi - lo),
        "undefined": sp.undefined,
    })
}

fn summary_json(runs: &[RunResult]) -> Value {
    let mut by_split: BTreeMap<&str, Vec<&RunResult>> = BTreeMap::new();
    for run in runs {
        by_split.entry(&run.split).or_default().push(run);
    }
    by_split
        .into_iter()
        .map(|(split, runs)| {
            let metrics: serde_json::Map<String, Value> = SUMMARY_METRICS
                .iter()
                .map(|&name| {
                    let values: Vec<Option<f64>> =
                        runs.iter().map(|r| metric(r, name).value()).collect();
                    (name.to_owned(), spread_json(&values))
                })
                .collect();
            let counts = |f: fn(&RunResult) -> usize| -> Value {
                spread_json(&runs.iter().map(|r| Some(f(r) as f64)).collect::<Vec<_>>())
            };
            let sensitivity = runner::order_sensitivity(&runs);
            json!({
                "split": split,
                "orders": runs.iter().map(|r| r.order.id()).collect::<Vec<_>>(),
                "metrics": metrics,
                "false_merge_count": counts(|r| r.scores.false_merges.len()),
                "false_split_count": counts(|r| r.scores.false_splits.len()),
                "clusters": counts(|r| r.scores.clusters),
                "order_sensitive": {
                    "merged_pairs": sensitivity.merges.iter().map(|((a, b), orders)| json!({
                        "groups": [a, b], "present_in": orders,
                    })).collect::<Vec<_>>(),
                    "split_groups": sensitivity.splits.iter().map(|(g, orders)| json!({
                        "group_id": g, "present_in": orders,
                    })).collect::<Vec<_>>(),
                    "cases": sensitivity.cases.iter().map(|(c, orders)| json!({
                        "case_id": c, "passed_in": orders,
                    })).collect::<Vec<_>>(),
                },
            })
        })
        .collect()
}

/// Identity of an experiment: what must match for two reports to be comparable.
pub fn protocol_json(profile: &str) -> Value {
    json!({
        "metrics_version": METRICS_VERSION,
        "ordering_version": ORDERING_VERSION,
        "adapter_version": ADAPTER_VERSION,
        "template_comparison": "byte-exact",
        "profile": profile,
    })
}

/// The deterministic payload of one profile run.
pub fn payload(
    profile: &str,
    status: &str,
    dataset: &Value,
    settings: &Settings,
    runs: &[RunResult],
    limitations: &[&str],
) -> Value {
    let mut sorted: Vec<&RunResult> = runs.iter().collect();
    sorted.sort_by(|a, b| (&a.split, a.order).cmp(&(&b.split, b.order)));
    json!({
        "schema_version": REPORT_SCHEMA_VERSION,
        "status": status,
        "protocol": protocol_json(profile),
        "engine": {"settings": settings_json(settings)},
        "dataset": dataset,
        "runs": sorted.iter().map(|r| run_json(r)).collect::<Vec<_>>(),
        "summary": summary_json(runs),
        "limitations": limitations,
    })
}

pub fn dataset_json(dataset: &Dataset) -> Value {
    json!({
        "version": dataset.version,
        "labeling_policy_version": dataset.labeling_policy_version,
        "review_status": dataset.review_status,
        "manifest_sha256": dataset.manifest_sha256,
        "cases": dataset.cases.len(),
        "splits": dataset.splits.iter().map(|s| json!({
            "name": s.name, "sha256": s.sha256, "records": s.records.len(), "groups": s.group_count(),
        })).collect::<Vec<_>>(),
    })
}

/// Compact JSON of the payload: the bytes the digest and the determinism check use.
pub fn canonical(payload: &Value) -> String {
    serde_json::to_string(payload).expect("JSON values serialize")
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Where and with what the report was made. Not deterministic, not in the payload.
pub fn environment(profile: &str) -> Value {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    json!({
        "commit": command_output("git", &["rev-parse", "HEAD"]),
        "dirty": command_output("git", &["status", "--porcelain"]).map(|s| !s.is_empty()),
        "rustc": command_output(&rustc, &["-V"]),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "debug_assertions": cfg!(debug_assertions),
        "profile": profile,
    })
}

/// Writes `accuracy-report.json` and `accuracy-report.md` into `dir`. `gate`: the statuses of a
/// gated profile (`gate::Gate::json`), next to the payload, not inside it.
pub fn write(
    dir: &Path,
    payload: &Value,
    comparison: Option<&Value>,
    gate: Option<&Value>,
    profile: &str,
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = canonical(payload);
    let document = json!({
        "payload": payload,
        "payload_sha256": sha256_hex(text.as_bytes()),
        "comparison": comparison,
        "gate": gate,
        "environment": environment(profile),
    });
    let mut json = serde_json::to_string_pretty(&document).expect("JSON values serialize");
    json.push('\n');
    std::fs::write(dir.join("accuracy-report.json"), json)?;
    std::fs::write(
        dir.join("accuracy-report.md"),
        markdown(payload, comparison, gate),
    )
}

fn value_text(v: &Value) -> String {
    match v.as_f64() {
        Some(x) => format!("{x:.4}"),
        None => "N/A".to_owned(),
    }
}

fn ratio_text(r: &Value) -> String {
    match r["value"].as_f64() {
        Some(x) => format!("{x:.4} ({}/{})", r["numerator"], r["denominator"]),
        None => format!("N/A (0/{})", r["denominator"]),
    }
}

/// One line of a Markdown table cell: no line breaks, `|` escaped, code spans kept intact.
fn cell(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect();
    format!("`{}`", flat.replace('`', "'").replace('|', "\\|"))
}

/// The human report. Generated from the payload only, so it is deterministic too.
pub fn markdown(payload: &Value, comparison: Option<&Value>, gate: Option<&Value>) -> String {
    let mut md = String::new();
    let p = &payload["protocol"];
    let d = &payload["dataset"];
    let _ = writeln!(
        md,
        "# Accuracy Lab report — profile `{}`\n",
        p["profile"].as_str().unwrap_or("?")
    );
    let _ = writeln!(
        md,
        "- Status: **{}**",
        payload["status"].as_str().unwrap_or("?")
    );
    let _ = writeln!(
        md,
        "- Dataset: `{}` (manifest SHA-256 `{}`), labels: **{}**",
        d["version"].as_str().unwrap_or("?"),
        d["manifest_sha256"].as_str().unwrap_or("?"),
        d["review_status"].as_str().unwrap_or("?")
    );
    let _ = writeln!(md, "- Engine settings: `{}`", payload["engine"]["settings"]);
    let _ = writeln!(md, "- Protocol: `{p}`\n");

    let _ = writeln!(md, "## Runs\n");
    let _ = writeln!(
        md,
        "| split | order | records | groups | clusters | P | R | F1 | exact groups | strict template | legacy template | rare | must-link | cannot-link | merges | splits |"
    );
    let _ = writeln!(md, "|{}", "---|".repeat(16));
    let empty = Vec::new();
    let runs = payload["runs"].as_array().unwrap_or(&empty);
    for run in runs {
        let m = &run["metrics"];
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            run["split"].as_str().unwrap_or(""),
            run["order_id"].as_str().unwrap_or(""),
            run["records"],
            run["groups"],
            run["clusters"],
            value_text(&m["precision"]["value"]),
            value_text(&m["recall"]["value"]),
            value_text(&m["f1"]["value"]),
            ratio_text(&m["exact_groups"]),
            ratio_text(&m["strict_template"]),
            ratio_text(&m["legacy_template"]),
            ratio_text(&m["rare_groups"]),
            ratio_text(&m["must_link"]),
            ratio_text(&m["cannot_link"]),
            run["false_merge_count"],
            run["false_split_count"],
        );
    }

    let _ = writeln!(md, "\n## Spread over orders\n");
    for summary in payload["summary"].as_array().unwrap_or(&empty) {
        let _ = writeln!(md, "### {}\n", summary["split"].as_str().unwrap_or(""));
        let _ = writeln!(md, "| metric | min | median | max | spread | undefined |");
        let _ = writeln!(md, "|---|---|---|---|---|---|");
        let mut rows: Vec<(&String, &Value)> = summary["metrics"]
            .as_object()
            .map(|o| o.iter().collect())
            .unwrap_or_default();
        for key in ["false_merge_count", "false_split_count", "clusters"] {
            if let Some((k, v)) = summary.as_object().and_then(|o| o.get_key_value(key)) {
                rows.push((k, v));
            }
        }
        for (name, s) in rows {
            let _ = writeln!(
                md,
                "| {name} | {} | {} | {} | {} | {} |",
                value_text(&s["min"]),
                value_text(&s["median"]),
                value_text(&s["max"]),
                value_text(&s["spread"]),
                s["undefined"]
            );
        }
        let sensitive = &summary["order_sensitive"];
        let _ = writeln!(
            md,
            "\nOrder-sensitive findings (present in some orders only):\n"
        );
        let mut any = false;
        for item in sensitive["merged_pairs"].as_array().unwrap_or(&empty) {
            any = true;
            let _ = writeln!(md, "- merge {} in {}", item["groups"], item["present_in"]);
        }
        for item in sensitive["split_groups"].as_array().unwrap_or(&empty) {
            any = true;
            let _ = writeln!(md, "- split {} in {}", item["group_id"], item["present_in"]);
        }
        for item in sensitive["cases"].as_array().unwrap_or(&empty) {
            any = true;
            let _ = writeln!(
                md,
                "- case {} passed only in {}",
                item["case_id"], item["passed_in"]
            );
        }
        if !any {
            let _ = writeln!(md, "- none");
        }
        let _ = writeln!(md);
    }

    let _ = writeln!(md, "## Findings per run\n");
    for run in runs {
        let _ = writeln!(
            md,
            "### {} / {} (order SHA-256 `{}`)\n",
            run["split"].as_str().unwrap_or(""),
            run["order_id"].as_str().unwrap_or(""),
            run["order_sha256"].as_str().unwrap_or("")
        );
        let _ = writeln!(md, "False merges:\n");
        let merges = run["false_merges"].as_array().unwrap_or(&empty);
        for m in merges {
            let groups: Vec<String> = m["groups"]
                .as_array()
                .unwrap_or(&empty)
                .iter()
                .map(|g| {
                    format!(
                        "{} ({})",
                        cell(g["group_id"].as_str().unwrap_or("")),
                        g["records"]
                    )
                })
                .collect();
            let _ = writeln!(
                md,
                "- cluster {} {}: {} — `{}`: {}",
                m["cluster"],
                cell(m["pattern"].as_str().unwrap_or("")),
                groups.join(", "),
                m["category"].as_str().unwrap_or(""),
                m["observation"].as_str().unwrap_or("")
            );
        }
        if merges.is_empty() {
            let _ = writeln!(md, "- none");
        }
        let _ = writeln!(md, "\nFalse splits:\n");
        let splits = run["false_splits"].as_array().unwrap_or(&empty);
        for s in splits {
            let clusters: Vec<String> = s["clusters"]
                .as_array()
                .unwrap_or(&empty)
                .iter()
                .map(|c| {
                    format!(
                        "{}×{}",
                        c["records"],
                        cell(c["pattern"].as_str().unwrap_or(""))
                    )
                })
                .collect();
            let _ = writeln!(
                md,
                "- {}: {} — `{}`: {}",
                cell(s["group_id"].as_str().unwrap_or("")),
                clusters.join(", "),
                s["category"].as_str().unwrap_or(""),
                s["observation"].as_str().unwrap_or("")
            );
        }
        if splits.is_empty() {
            let _ = writeln!(md, "- none");
        }
        let misses = run["template_misses"].as_array().unwrap_or(&empty);
        let _ = writeln!(md, "\nStrict template misses ({}):\n", misses.len());
        if !misses.is_empty() {
            let _ = writeln!(
                md,
                "| group | expected | actual (final pattern) | exact group | category |"
            );
            let _ = writeln!(md, "|---|---|---|---|---|");
            for t in misses {
                let _ = writeln!(
                    md,
                    "| {} | {} | {} | {} | {} |",
                    cell(t["group_id"].as_str().unwrap_or("")),
                    cell(t["expected"].as_str().unwrap_or("")),
                    cell(t["actual"].as_str().unwrap_or("")),
                    t["exact_group"],
                    t["category"].as_str().unwrap_or("")
                );
            }
        }
        let failed = run["cases"]["failed_details"].as_array().unwrap_or(&empty);
        let _ = writeln!(md, "\nFailed critical cases ({}):\n", failed.len());
        for c in failed {
            let _ = writeln!(
                md,
                "- {} ({}): {}",
                c["case_id"].as_str().unwrap_or(""),
                c["kind"].as_str().unwrap_or(""),
                c["reason"].as_str().unwrap_or("")
            );
        }
        if failed.is_empty() {
            let _ = writeln!(md, "- none");
        }
        let _ = writeln!(md);
    }

    if let Some(g) = gate {
        let _ = writeln!(md, "## Statuses\n");
        for key in [
            "overall_status",
            "execution_status",
            "dataset_review_status",
            "baseline_review_status",
            "comparison_status",
        ] {
            let _ = writeln!(md, "- {key}: **{}**", g[key].as_str().unwrap_or("?"));
        }
        let errors = g["errors"].as_array().unwrap_or(&empty);
        let _ = writeln!(md, "\nGate errors ({}):\n", errors.len());
        for e in errors {
            let _ = writeln!(md, "- {}", e.as_str().unwrap_or(""));
        }
        let _ = writeln!(md);
    }

    if let Some(c) = comparison {
        let _ = writeln!(md, "## Comparison with the baseline\n");
        let _ = writeln!(md, "- Status: **{}**", c["status"].as_str().unwrap_or("?"));
        for reason in c["reasons"].as_array().unwrap_or(&empty) {
            let _ = writeln!(md, "- {}", reason.as_str().unwrap_or(""));
        }
        let regressions = c["regressions"].as_array().unwrap_or(&empty);
        let _ = writeln!(md, "\nRegressions ({}):\n", regressions.len());
        for r in regressions {
            let _ = writeln!(md, "- {r}");
        }
        let deltas = c["metric_deltas"].as_array().unwrap_or(&empty);
        let _ = writeln!(md, "\nMetric changes ({}):\n", deltas.len());
        for d in deltas {
            let _ = writeln!(md, "- {d}");
        }
    }

    let _ = writeln!(md, "\n## Limitations\n");
    for item in payload["limitations"].as_array().unwrap_or(&empty) {
        let _ = writeln!(md, "- {}", item.as_str().unwrap_or(""));
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undefined_ratios_are_null_not_zero() {
        assert_eq!(ratio(Ratio::new(0, 0))["value"], Value::Null);
        assert_eq!(ratio(Ratio::new(0, 4))["value"], json!(0.0));
        assert_eq!(
            count(u128::from(u64::MAX) + 1),
            json!("18446744073709551616")
        );
        assert_eq!(metrics::choose2(3), Ok(3));
    }

    #[test]
    fn table_cells_stay_on_one_line() {
        assert_eq!(cell("a|b\nc`d"), "`a\\|b\u{fffd}c'd`");
    }
}
