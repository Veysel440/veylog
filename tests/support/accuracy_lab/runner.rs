//! One experiment: one split clustered in one order by a fresh engine, joined back to the gold
//! labels by record ID and scored. Also the per-split summary over several orders.
//!
//! Joining is strict: the engine's output must assign exactly one cluster to every input
//! position; each position maps back to exactly one record through the order's permutation;
//! a record assigned twice or never is an error, not a skipped row.
//!
//! Diagnostics record observations with evidence; a category is given only when the evidence
//! supports it, otherwise `unknown`:
//!
//! - `mask_collision`: records of different gold groups in one cluster have the same masked
//!   text: masking had already made them indistinguishable before Drain;
//! - `semantic_merge`: the merged groups' expected templates differ only in literal tokens, and
//!   the final pattern has `<*>` exactly there (see `semantic_positions`);
//! - `order_sensitive`: the same masked text ended in different clusters within one run, or a
//!   finding is present in some orders of a split and not in others (summary);
//! - for strict template misses: `variable_under_generalization` and `mask_collision` (see
//!   `template_miss_category`);
//! - `unknown`: anything else. The observation says what is known (for example "masked texts
//!   differ: the records were merged by clustering"); it is not a diagnosis.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::adapter::{self, EngineRun};
use super::dataset::{Case, CaseKind, Split};
use super::metrics::{self, Ratio, ScoreInput, Scores};
use super::ordering::{Order, is_permutation};
use super::sha256::sha256_hex;
use crate::drain::Settings;

#[derive(Debug, Clone)]
pub struct CaseResult {
    pub case_id: String,
    pub kind: CaseKind,
    pub passed: bool,
    pub reason: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct MergeDetail {
    pub cluster: usize,
    pub pattern: String,
    /// (group ID, records in the cluster, first record ID, its message), by group ID.
    pub groups: Vec<(String, usize, String, String)>,
    pub category: &'static str,
    pub observation: String,
}

#[derive(Debug, Clone)]
pub struct SplitDetail {
    pub group: String,
    /// (cluster, pattern, records of the group), by cluster.
    pub clusters: Vec<(usize, String, usize)>,
    pub category: &'static str,
    pub observation: String,
}

#[derive(Debug, Clone)]
pub struct RunResult {
    pub split: String,
    pub order: Order,
    /// SHA-256 of the record IDs in clustering order, one per line.
    pub order_sha256: String,
    pub second_pass: bool,
    pub first_pass_clusters: usize,
    /// Gold group IDs, sorted: index = gold group index of `scores`.
    pub group_ids: Vec<String>,
    /// Tags and family of each gold group (union over its records).
    pub group_tags: Vec<BTreeSet<String>>,
    pub group_family: Vec<String>,
    pub expected_templates: Vec<String>,
    pub patterns: Vec<String>,
    pub scores: Scores,
    pub cases: Vec<CaseResult>,
    pub merges: Vec<MergeDetail>,
    pub splits: Vec<SplitDetail>,
}

impl RunResult {
    /// Unordered pairs of gold groups that share a cluster, by group ID.
    pub fn merged_pairs(&self) -> BTreeSet<(String, String)> {
        let mut pairs = BTreeSet::new();
        for merge in &self.merges {
            for (i, a) in merge.groups.iter().enumerate() {
                for b in &merge.groups[i + 1..] {
                    pairs.insert((a.0.clone(), b.0.clone()));
                }
            }
        }
        pairs
    }

    pub fn split_groups(&self) -> BTreeSet<String> {
        self.splits.iter().map(|s| s.group.clone()).collect()
    }

    pub fn case_rate(&self, kind: CaseKind) -> Ratio {
        let of_kind: Vec<&CaseResult> = self.cases.iter().filter(|c| c.kind == kind).collect();
        let passed = of_kind.iter().filter(|c| c.passed).count();
        Ratio::new(passed as u128, of_kind.len() as u128)
    }
}

/// Clusters `split` in `order` with a fresh engine and scores it.
pub fn run(
    split: &Split,
    cases: &[Case],
    order: Order,
    settings: &Settings,
) -> Result<RunResult, String> {
    let records = &split.records;
    let n = records.len();
    if n == 0 {
        return Err(format!("{}: no records", split.name));
    }
    let mut group_ids: Vec<String> = records.iter().map(|r| r.group_id.clone()).collect();
    group_ids.sort_unstable();
    group_ids.dedup();
    let group_index: HashMap<&str, usize> = group_ids
        .iter()
        .enumerate()
        .map(|(i, g)| (g.as_str(), i))
        .collect();
    let gold: Vec<usize> = records
        .iter()
        .map(|r| group_index[r.group_id.as_str()])
        .collect();

    let file_groups: Vec<&str> = records.iter().map(|r| r.group_id.as_str()).collect();
    let permutation = order.permutation(&file_groups);
    if !is_permutation(&permutation, n) {
        return Err(format!(
            "{} {}: the order is not a permutation",
            split.name,
            order.id()
        ));
    }
    let order_ids: String = permutation
        .iter()
        .map(|&i| format!("{}\n", records[i].record_id))
        .collect();
    // The engine sees the messages in order, nothing else
    let messages: Vec<&str> = permutation
        .iter()
        .map(|&i| records[i].message.as_str())
        .collect();
    let engine: EngineRun = adapter::run(&messages, settings);

    // Strict join: one assignment per position, one position per record
    if engine.assignment.len() != n || engine.masked_ids.len() != n {
        return Err(format!(
            "{} {}: the engine returned {} assignments for {n} records",
            split.name,
            order.id(),
            engine.assignment.len()
        ));
    }
    let mut predicted: Vec<Option<usize>> = vec![None; n];
    let mut masked: Vec<usize> = vec![usize::MAX; n];
    for (position, &record) in permutation.iter().enumerate() {
        let cluster = engine.assignment[position];
        if cluster >= engine.patterns.len() {
            return Err(format!(
                "{}: cluster {cluster} does not exist",
                records[record].record_id
            ));
        }
        if predicted[record].replace(cluster).is_some() {
            return Err(format!("{}: assigned twice", records[record].record_id));
        }
        masked[record] = engine.masked_ids[position];
    }
    let predicted: Vec<usize> = predicted
        .into_iter()
        .enumerate()
        .map(|(i, c)| c.ok_or_else(|| format!("{}: not assigned", records[i].record_id)))
        .collect::<Result<_, _>>()?;

    let mut expected_templates = vec![String::new(); group_ids.len()];
    let mut group_tags = vec![BTreeSet::new(); group_ids.len()];
    let mut group_family = vec![String::new(); group_ids.len()];
    for (record, &g) in records.iter().zip(&gold) {
        expected_templates[g] = record.expected_template.clone();
        group_tags[g].extend(record.tags.iter().cloned());
        group_family[g] = record.family.clone();
    }
    let scores = metrics::score(&ScoreInput {
        gold: &gold,
        expected_templates: &expected_templates,
        predicted: &predicted,
        patterns: &engine.patterns,
    })
    .map_err(|e| format!("{} {}: {e:?}", split.name, order.id()))?;

    // Cases of this split
    let index_of: HashMap<&str, usize> = records
        .iter()
        .enumerate()
        .map(|(i, r)| (r.record_id.as_str(), i))
        .collect();
    let mut case_results = Vec::new();
    for case in cases.iter().filter(|c| c.split == split.name) {
        let [a, b] =
            [&case.records[0], &case.records[1]].map(|id| index_of.get(id.as_str()).copied());
        let (Some(a), Some(b)) = (a, b) else {
            return Err(format!(
                "case {}: record not in split {}",
                case.case_id, split.name
            ));
        };
        let together = predicted[a] == predicted[b];
        case_results.push(CaseResult {
            case_id: case.case_id.clone(),
            kind: case.kind,
            passed: match case.kind {
                CaseKind::MustLink => together,
                CaseKind::CannotLink => !together,
            },
            reason: case.reason.clone(),
            tags: case.tags.clone(),
        });
    }
    case_results.sort_by(|x, y| x.case_id.cmp(&y.case_id));

    // Diagnostics
    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (record, &cluster) in predicted.iter().enumerate() {
        members.entry(cluster).or_default().push(record);
    }
    let merges = scores
        .false_merges
        .iter()
        .map(|merge| {
            let in_cluster = &members[&merge.cluster];
            let groups = merge
                .groups
                .iter()
                .map(|&(g, count)| {
                    let first = in_cluster.iter().find(|&&r| gold[r] == g).copied().expect("member");
                    (
                        group_ids[g].clone(),
                        count,
                        records[first].record_id.clone(),
                        records[first].message.clone(),
                    )
                })
                .collect();
            // Same masked text across different gold groups: proven before Drain
            let mut groups_of_masked: HashMap<usize, BTreeSet<usize>> = HashMap::new();
            for &r in in_cluster {
                groups_of_masked.entry(masked[r]).or_default().insert(gold[r]);
            }
            let collided = groups_of_masked.values().any(|gs| gs.len() > 1);
            let (category, observation) = if collided {
                (
                    "mask_collision",
                    "records of different gold groups have the same masked text".to_owned(),
                )
            } else if let Some(positions) = semantic_positions(
                &engine.patterns[merge.cluster],
                merge.groups.iter().map(|&(g, _)| expected_templates[g].as_str()),
            ) {
                (
                    "semantic_merge",
                    format!(
                        "the expected templates differ only in literal tokens at positions {positions:?}, \
                         which the final pattern turned into <*>"
                    ),
                )
            } else {
                (
                    "unknown",
                    "masked texts differ: the records were merged during clustering".to_owned(),
                )
            };
            MergeDetail {
                cluster: merge.cluster,
                pattern: engine.patterns[merge.cluster].clone(),
                groups,
                category,
                observation,
            }
        })
        .collect();
    let splits = scores
        .false_splits
        .iter()
        .map(|&g| {
            let clusters: Vec<(usize, String, usize)> = scores.per_group[g]
                .clusters
                .iter()
                .map(|&(c, count)| (c, engine.patterns[c].clone(), count))
                .collect();
            // The same masked text in two clusters: the assignment depended on its position
            let mut clusters_of_masked: HashMap<usize, BTreeSet<usize>> = HashMap::new();
            for (r, &record_group) in gold.iter().enumerate() {
                if record_group == g {
                    clusters_of_masked
                        .entry(masked[r])
                        .or_default()
                        .insert(predicted[r]);
                }
            }
            let (category, observation) = if clusters_of_masked.values().any(|cs| cs.len() > 1) {
                (
                    "order_sensitive",
                    "the same masked text was assigned to different clusters in this run"
                        .to_owned(),
                )
            } else {
                (
                    "unknown",
                    format!(
                        "{} distinct masked texts in {} clusters",
                        clusters_of_masked.len(),
                        clusters.len()
                    ),
                )
            };
            SplitDetail {
                group: group_ids[g].clone(),
                clusters,
                category,
                observation,
            }
        })
        .collect();

    Ok(RunResult {
        split: split.name.clone(),
        order,
        order_sha256: sha256_hex(order_ids.as_bytes()),
        second_pass: engine.second_pass,
        first_pass_clusters: engine.first_pass_clusters,
        group_ids,
        group_tags,
        group_family,
        expected_templates,
        patterns: engine.patterns,
        scores,
        cases: case_results,
        merges,
        splits,
    })
}

/// Evidence of a semantic merge: every expected template has the pattern's token count, they
/// differ from each other only at positions where the pattern is `<*>`, and at each such position
/// all of them hold a literal token (no placeholder): the labels say the word carries meaning,
/// and Drain generalized it. Returns those positions, or `None` without such evidence.
fn semantic_positions<'a>(
    pattern: &str,
    templates: impl Iterator<Item = &'a str>,
) -> Option<Vec<usize>> {
    let pattern: Vec<&str> = pattern.split(' ').collect();
    let templates: Vec<Vec<&str>> = templates.map(|t| t.split(' ').collect()).collect();
    if templates.len() < 2 || templates.iter().any(|t| t.len() != pattern.len()) {
        return None;
    }
    let mut positions = Vec::new();
    for (i, token) in pattern.iter().enumerate() {
        let first = templates[0][i];
        if templates.iter().all(|t| t[i] == first) {
            continue;
        }
        let literal = |t: &str| !t.contains('<') && !t.contains('>');
        if *token != "<*>" || !templates.iter().all(|t| literal(t[i])) {
            return None;
        }
        positions.push(i);
    }
    (!positions.is_empty()).then_some(positions)
}

/// The category of a strict template miss, from the expected and the actual final pattern:
/// `variable_under_generalization` when the pattern keeps a literal where the label has `<*>`,
/// `mask_collision` when masking replaced a literal of the label with a placeholder,
/// `semantic_merge` when the pattern has `<*>` where the label has a literal word, `unknown`
/// otherwise (also for a different token count, or a miss caused only by an inexact group).
pub fn template_miss_category(expected: &str, actual: &str) -> &'static str {
    let (e, a): (Vec<&str>, Vec<&str>) =
        (expected.split(' ').collect(), actual.split(' ').collect());
    if expected == actual || e.len() != a.len() {
        return "unknown";
    }
    let placeholder = |t: &str| t.starts_with('<') && t.ends_with('>');
    let masked = |t: &str| {
        [
            "<NUM>", "<IP>", "<URL>", "<PATH>", "<EMAIL>", "<UUID>", "<TIME>",
        ]
        .iter()
        .any(|p| t.contains(p))
    };
    let differing: Vec<(&str, &str)> = e
        .iter()
        .zip(&a)
        .filter(|(x, y)| x != y)
        .map(|(x, y)| (*x, *y))
        .collect();
    if differing
        .iter()
        .all(|(x, y)| *x == "<*>" && !placeholder(y))
    {
        "variable_under_generalization"
    } else if differing
        .iter()
        .all(|(x, y)| !x.contains('<') && *y != "<*>" && masked(y))
    {
        "mask_collision"
    } else if differing
        .iter()
        .all(|(x, y)| !x.contains('<') && *y == "<*>")
    {
        "semantic_merge"
    } else {
        "unknown"
    }
}

/// min, median (the mean of the two middle values for an even count) and max of the defined
/// values, and how many were undefined.
#[derive(Debug, Clone, PartialEq)]
pub struct Spread {
    pub min: Option<f64>,
    pub median: Option<f64>,
    pub max: Option<f64>,
    pub undefined: usize,
}

pub fn spread(values: &[Option<f64>]) -> Spread {
    let mut defined: Vec<f64> = values.iter().flatten().copied().collect();
    defined.sort_by(f64::total_cmp);
    let median = match defined.len() {
        0 => None,
        len if len % 2 == 1 => Some(defined[len / 2]),
        len => Some((defined[len / 2 - 1] + defined[len / 2]) / 2.0),
    };
    Spread {
        min: defined.first().copied(),
        median,
        max: defined.last().copied(),
        undefined: values.len() - defined.len(),
    }
}

/// Findings that differ between the orders of one split.
#[derive(Debug, Clone, Default)]
pub struct OrderSensitivity {
    /// Merged group pairs present in some orders only: pair → orders where present.
    pub merges: BTreeMap<(String, String), Vec<String>>,
    /// Split groups present in some orders only.
    pub splits: BTreeMap<String, Vec<String>>,
    /// Cases whose outcome differs: case → orders where it passed.
    pub cases: BTreeMap<String, Vec<String>>,
}

pub fn order_sensitivity(runs: &[&RunResult]) -> OrderSensitivity {
    let mut result = OrderSensitivity::default();
    let total = runs.len();
    let mut merges: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut splits: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut cases: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut case_ids = BTreeSet::new();
    for run in runs {
        for pair in run.merged_pairs() {
            merges.entry(pair).or_default().push(run.order.id());
        }
        for group in run.split_groups() {
            splits.entry(group).or_default().push(run.order.id());
        }
        for case in &run.cases {
            case_ids.insert(case.case_id.clone());
            if case.passed {
                cases
                    .entry(case.case_id.clone())
                    .or_default()
                    .push(run.order.id());
            }
        }
    }
    result.merges = merges
        .into_iter()
        .filter(|(_, o)| o.len() < total)
        .collect();
    result.splits = splits
        .into_iter()
        .filter(|(_, o)| o.len() < total)
        .collect();
    result.cases = case_ids
        .into_iter()
        .filter_map(|id| {
            let passed = cases.remove(&id).unwrap_or_default();
            (!passed.is_empty() && passed.len() < total).then_some((id, passed))
        })
        .collect();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accuracy_lab::dataset::Record;

    fn split(rows: &[(&str, &str, &str)]) -> Split {
        Split {
            name: "development".to_owned(),
            sha256: String::new(),
            records: rows
                .iter()
                .map(|&(id, group, message)| Record {
                    record_id: id.to_owned(),
                    group_id: group.to_owned(),
                    message: message.to_owned(),
                    expected_template: format!("t-{group}"),
                    family: "f".to_owned(),
                    tags: Vec::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn categories_need_evidence() {
        let templates = ["Payment <NUM> succeeded", "Payment <NUM> failed"];
        assert_eq!(
            semantic_positions("Payment <NUM> <*>", templates.into_iter()),
            Some(vec![2])
        );
        // A placeholder in a label at the differing position: no evidence
        assert_eq!(
            semantic_positions(
                "Payment <*> <*>",
                ["Payment <NUM> ok", "Payment <*> ok2"].into_iter()
            ),
            None
        );
        // Different token counts: no evidence
        assert_eq!(
            semantic_positions("Job <*>", ["Job a", "Job a b"].into_iter()),
            None
        );
        assert_eq!(
            template_miss_category("User <*> deleted", "User alice deleted"),
            "variable_under_generalization"
        );
        assert_eq!(
            template_miss_category("status 404", "status <NUM>"),
            "mask_collision"
        );
        assert_eq!(
            template_miss_category("Disk is full", "Disk is <*>"),
            "semantic_merge"
        );
        assert_eq!(template_miss_category("a b", "a b c"), "unknown");
    }

    #[test]
    fn spread_of_values() {
        assert_eq!(
            spread(&[Some(0.5), None, Some(0.1), Some(0.9), Some(0.3)]),
            Spread {
                min: Some(0.1),
                median: Some(0.4),
                max: Some(0.9),
                undefined: 1
            }
        );
        assert_eq!(spread(&[None]).median, None);
    }

    #[test]
    fn every_order_assigns_every_record_once() {
        let s = split(&[
            ("a", "g1", "User 1 logged in"),
            ("b", "g1", "User 2 logged in"),
            ("c", "g2", "Cache cleared"),
            ("d", "g1", "User 3 logged in"),
        ]);
        for order in Order::full() {
            let result = run(&s, &[], order, &Settings::default()).unwrap();
            assert_eq!(result.scores.records, 4, "{order:?}");
            assert_eq!(result.scores.pairs.tp, 3);
            assert!(result.merges.is_empty() && result.splits.is_empty());
        }
    }

    #[test]
    fn mask_collisions_are_proven_by_identical_masked_text() {
        // 404 and 500 are both masked to <NUM>: the merge is a mask collision
        let s = split(&[
            ("a", "http-404", "Request failed with status code 404"),
            ("b", "http-404", "Request failed with status code 404"),
            ("c", "http-500", "Request failed with status code 500"),
        ]);
        let result = run(&s, &[], Order::Canonical, &Settings::default()).unwrap();
        assert_eq!(result.merges.len(), 1);
        assert_eq!(result.merges[0].category, "mask_collision");
        assert_eq!(
            result.merged_pairs().into_iter().collect::<Vec<_>>(),
            [("http-404".to_owned(), "http-500".to_owned())]
        );
    }

    #[test]
    fn cases_pass_and_fail() {
        let s = split(&[
            ("a", "in", "Kullanıcı 1 giriş yaptı"),
            ("b", "in", "Kullanıcı 2 giriş yaptı"),
            ("c", "out", "Kullanıcı 3 çıkış yaptı"),
        ]);
        let case = |id: &str, kind, a: &str, b: &str| Case {
            case_id: id.to_owned(),
            kind,
            split: "development".to_owned(),
            records: [a.to_owned(), b.to_owned()],
            reason: "r".to_owned(),
            tags: Vec::new(),
        };
        let cases = [
            case("ml", CaseKind::MustLink, "a", "b"),
            case("cl", CaseKind::CannotLink, "a", "c"),
        ];
        let result = run(&s, &cases, Order::Canonical, &Settings::default()).unwrap();
        let outcome: Vec<(&str, bool)> = result
            .cases
            .iter()
            .map(|c| (c.case_id.as_str(), c.passed))
            .collect();
        // The must-link holds; whether login and logout stay apart is what the case measures
        assert_eq!(outcome[1], ("ml", true));
        assert_eq!(result.case_rate(CaseKind::MustLink), Ratio::new(1, 1));
    }
}
