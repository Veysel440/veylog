//! The scorer: compares a predicted partition of records (clusters) with the gold partition
//! (labeled groups). Pure computation; it knows nothing about Drain or the dataset files.
//!
//! Pairwise counts come from the contingency table of (gold group, predicted cluster)
//! intersections, not from visiting every pair of records:
//!
//! ```text
//! choose2(n) = n (n - 1) / 2
//! TP        = Σ_gc choose2(n_gc)
//! PRED_POS  = Σ_c  choose2(n_c)        FP = PRED_POS - TP
//! GOLD_POS  = Σ_g  choose2(n_g)        FN = GOLD_POS - TP
//! precision = TP / PRED_POS   recall = TP / GOLD_POS   F1 = 2TP / (2TP + FP + FN)
//! ```
//!
//! Time O(N) expected (hash map), memory O(non-empty intersections + groups + clusters). Counts
//! are `u128` with checked arithmetic: an overflow or an underflow is an error, never a wrong
//! number. A ratio whose denominator is zero is undefined (`None`), never a success.
//!
//! The other metrics, all over gold groups unless said otherwise:
//!
//! - false merge: a predicted cluster holding records of more than one gold group;
//! - false split: a gold group spread over more than one predicted cluster;
//! - exact group: the group's records are exactly the records of one cluster;
//! - record grouping accuracy: records in exact groups / all records;
//! - legacy template accuracy: the final pattern of the cluster holding most of the group's
//!   records (ties: the smallest cluster index, as in `tests/accuracy.rs`) equals the expected
//!   template;
//! - strict template accuracy: the group is exact and its cluster's final pattern equals the
//!   expected template;
//! - rare-group and singleton accuracy: exact group accuracy restricted to groups of 2–3
//!   records and of 1 record.
//!
//! Templates are compared byte for byte: no case folding, no whitespace or placeholder
//! normalization.

use std::collections::HashMap;

/// The input could not be scored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetricError {
    Empty,
    LengthMismatch { gold: usize, predicted: usize },
    UnknownGroup { record: usize, group: usize },
    UnknownCluster { record: usize, cluster: usize },
    EmptyGroup(usize),
    Overflow,
    Inconsistent(&'static str),
}

/// A ratio kept as its integer parts, so that "0 of 0" (undefined) and "0 of 5" stay apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    pub numerator: u128,
    pub denominator: u128,
}

impl Ratio {
    pub fn new(numerator: u128, denominator: u128) -> Ratio {
        Ratio {
            numerator,
            denominator,
        }
    }

    /// The value; `None` when the denominator is zero (undefined, not a success).
    pub fn value(self) -> Option<f64> {
        (self.denominator > 0).then_some(self.numerator as f64 / self.denominator as f64)
    }
}

/// `n (n - 1) / 2`, the number of unordered pairs among `n` items.
pub fn choose2(n: u128) -> Result<u128, MetricError> {
    if n < 2 {
        return Ok(0);
    }
    // n (n - 1) is even, so halving one factor first keeps the product exact and smaller
    let (a, b) = if n.is_multiple_of(2) {
        (n / 2, n - 1)
    } else {
        (n, (n - 1) / 2)
    };
    a.checked_mul(b).ok_or(MetricError::Overflow)
}

/// Pairwise confusion counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairCounts {
    pub tp: u128,
    pub fp: u128,
    pub fn_: u128,
    pub predicted_positive: u128,
    pub gold_positive: u128,
}

impl PairCounts {
    pub fn precision(&self) -> Ratio {
        Ratio::new(self.tp, self.predicted_positive)
    }

    pub fn recall(&self) -> Ratio {
        Ratio::new(self.tp, self.gold_positive)
    }

    /// `2TP / (2TP + FP + FN)`: defined whenever there is at least one positive pair on either
    /// side (0 when there is no TP), undefined when both sides have no pairs.
    pub fn f1(&self) -> Result<Ratio, MetricError> {
        let twice = self.tp.checked_mul(2).ok_or(MetricError::Overflow)?;
        let denominator = twice
            .checked_add(self.fp)
            .and_then(|sum| sum.checked_add(self.fn_))
            .ok_or(MetricError::Overflow)?;
        Ok(Ratio::new(twice, denominator))
    }
}

/// What the scorer needs. Index `i` of `gold` and `predicted` is the same record occurrence.
pub struct ScoreInput<'a> {
    /// Gold group index of each record.
    pub gold: &'a [usize],
    /// Expected template of each gold group.
    pub expected_templates: &'a [String],
    /// Predicted cluster index of each record.
    pub predicted: &'a [usize],
    /// Final pattern of each predicted cluster.
    pub patterns: &'a [String],
}

/// One gold group's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupResult {
    pub size: usize,
    /// (cluster, records of the group in it), by cluster index.
    pub clusters: Vec<(usize, usize)>,
    pub exact: bool,
    /// The cluster used for the legacy template rule and whether its pattern matched.
    pub legacy_cluster: usize,
    pub legacy_template_hit: bool,
    pub strict_template_hit: bool,
}

/// One predicted cluster that holds more than one gold group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FalseMerge {
    pub cluster: usize,
    /// (group, records of the group in the cluster), by group index.
    pub groups: Vec<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scores {
    pub records: usize,
    pub groups: usize,
    /// Clusters that hold at least one of the scored records.
    pub clusters: usize,
    pub pairs: PairCounts,
    pub false_merges: Vec<FalseMerge>,
    /// Groups spread over several clusters, by group index.
    pub false_splits: Vec<usize>,
    pub per_group: Vec<GroupResult>,
    pub exact_groups: Ratio,
    pub record_grouping: Ratio,
    pub legacy_template: Ratio,
    pub strict_template: Ratio,
    pub rare_groups: Ratio,
    pub singletons: Ratio,
}

/// Scores the predicted partition against the gold one.
pub fn score(input: &ScoreInput<'_>) -> Result<Scores, MetricError> {
    let n = input.gold.len();
    if n == 0 {
        return Err(MetricError::Empty);
    }
    if input.predicted.len() != n {
        return Err(MetricError::LengthMismatch {
            gold: n,
            predicted: input.predicted.len(),
        });
    }
    let group_count = input.expected_templates.len();
    let mut group_sizes = vec![0_usize; group_count];
    let mut cluster_sizes: HashMap<usize, usize> = HashMap::new();
    let mut table: HashMap<(usize, usize), usize> = HashMap::new();
    for (record, (&g, &c)) in input.gold.iter().zip(input.predicted).enumerate() {
        if g >= group_count {
            return Err(MetricError::UnknownGroup { record, group: g });
        }
        if c >= input.patterns.len() {
            return Err(MetricError::UnknownCluster { record, cluster: c });
        }
        group_sizes[g] += 1;
        *cluster_sizes.entry(c).or_default() += 1;
        *table.entry((g, c)).or_default() += 1;
    }
    if let Some(empty) = group_sizes.iter().position(|&size| size == 0) {
        return Err(MetricError::EmptyGroup(empty));
    }

    let tp = sum_pairs(table.values().copied())?;
    let predicted_positive = sum_pairs(cluster_sizes.values().copied())?;
    let gold_positive = sum_pairs(group_sizes.iter().copied())?;
    let fp = predicted_positive
        .checked_sub(tp)
        .ok_or(MetricError::Inconsistent("TP > predicted positives"))?;
    let fn_ = gold_positive
        .checked_sub(tp)
        .ok_or(MetricError::Inconsistent("TP > gold positives"))?;
    let pairs = PairCounts {
        tp,
        fp,
        fn_,
        predicted_positive,
        gold_positive,
    };

    // Intersections by group and by cluster, sorted so that every output is deterministic
    let mut cells: Vec<((usize, usize), usize)> = table.into_iter().collect();
    cells.sort_unstable();
    let mut clusters_of_group: Vec<Vec<(usize, usize)>> = vec![Vec::new(); group_count];
    let mut groups_of_cluster: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
    for &((g, c), count) in &cells {
        clusters_of_group[g].push((c, count));
        groups_of_cluster.entry(c).or_default().push((g, count));
    }
    let mut false_merges: Vec<FalseMerge> = groups_of_cluster
        .into_iter()
        .filter(|(_, groups)| groups.len() > 1)
        .map(|(cluster, groups)| FalseMerge { cluster, groups })
        .collect();
    false_merges.sort_unstable_by_key(|merge| merge.cluster);

    let mut per_group = Vec::with_capacity(group_count);
    let mut false_splits = Vec::new();
    let (mut exact, mut exact_records, mut legacy_hits, mut strict_hits) = (0, 0, 0, 0);
    let (mut rare, mut rare_exact, mut singles, mut singles_exact) = (0, 0, 0, 0);
    for (g, clusters) in clusters_of_group.into_iter().enumerate() {
        let size = group_sizes[g];
        if clusters.len() > 1 {
            false_splits.push(g);
        }
        let is_exact = matches!(clusters.as_slice(), [(c, count)] if cluster_sizes[c] == *count);
        // Largest share of the group; ties go to the smallest cluster index
        let &(legacy_cluster, _) = clusters
            .iter()
            .max_by_key(|&&(c, count)| (count, std::cmp::Reverse(c)))
            .ok_or(MetricError::EmptyGroup(g))?;
        let expected = &input.expected_templates[g];
        let legacy_template_hit = &input.patterns[legacy_cluster] == expected;
        let strict_template_hit = is_exact && legacy_template_hit;
        exact += usize::from(is_exact);
        exact_records += if is_exact { size } else { 0 };
        legacy_hits += usize::from(legacy_template_hit);
        strict_hits += usize::from(strict_template_hit);
        match size {
            1 => {
                singles += 1;
                singles_exact += usize::from(is_exact);
            }
            2 | 3 => {
                rare += 1;
                rare_exact += usize::from(is_exact);
            }
            _ => {}
        }
        per_group.push(GroupResult {
            size,
            clusters,
            exact: is_exact,
            legacy_cluster,
            legacy_template_hit,
            strict_template_hit,
        });
    }
    let ratio = |a: usize, b: usize| Ratio::new(a as u128, b as u128);
    Ok(Scores {
        records: n,
        groups: group_count,
        clusters: cluster_sizes.len(),
        pairs,
        false_merges,
        false_splits,
        per_group,
        exact_groups: ratio(exact, group_count),
        record_grouping: ratio(exact_records, n),
        legacy_template: ratio(legacy_hits, group_count),
        strict_template: ratio(strict_hits, group_count),
        rare_groups: ratio(rare_exact, rare),
        singletons: ratio(singles_exact, singles),
    })
}

/// `Σ choose2(size)` with checked arithmetic.
fn sum_pairs(sizes: impl Iterator<Item = usize>) -> Result<u128, MetricError> {
    sizes.into_iter().try_fold(0_u128, |sum, size| {
        sum.checked_add(choose2(size as u128)?)
            .ok_or(MetricError::Overflow)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The O(N²) reference: visits every pair. Test-only oracle.
    fn oracle(gold: &[usize], predicted: &[usize]) -> (u128, u128, u128) {
        let (mut tp, mut fp, mut fn_) = (0, 0, 0);
        for i in 0..gold.len() {
            for j in i + 1..gold.len() {
                match (gold[i] == gold[j], predicted[i] == predicted[j]) {
                    (true, true) => tp += 1,
                    (false, true) => fp += 1,
                    (true, false) => fn_ += 1,
                    (false, false) => {}
                }
            }
        }
        (tp, fp, fn_)
    }

    fn templates(n: usize, text: &str) -> Vec<String> {
        vec![text.to_owned(); n]
    }

    fn run(gold: &[usize], predicted: &[usize]) -> Scores {
        let groups = gold.iter().max().map_or(0, |&g| g + 1);
        let clusters = predicted.iter().max().map_or(0, |&c| c + 1);
        score(&ScoreInput {
            gold,
            expected_templates: &templates(groups, "t"),
            predicted,
            patterns: &templates(clusters, "t"),
        })
        .unwrap()
    }

    #[test]
    fn specification_example() {
        // Gold [A, A, B, B], predicted [X, X, X, Y]
        let s = run(&[0, 0, 1, 1], &[0, 0, 0, 1]);
        assert_eq!((s.pairs.tp, s.pairs.fp, s.pairs.fn_), (1, 2, 1));
        assert_eq!(s.pairs.precision(), Ratio::new(1, 3));
        assert_eq!(s.pairs.recall(), Ratio::new(1, 2));
        assert_eq!(s.pairs.f1().unwrap().value(), Some(0.4));
        assert_eq!(s.false_merges.len(), 1);
        assert_eq!(s.false_splits, [1]);
        assert_eq!(s.exact_groups, Ratio::new(0, 2));
    }

    #[test]
    fn perfect_merged_and_split_partitions() {
        let perfect = run(&[0, 0, 1, 1, 2], &[5, 5, 3, 3, 0]);
        assert_eq!(
            (perfect.pairs.tp, perfect.pairs.fp, perfect.pairs.fn_),
            (2, 0, 0)
        );
        assert_eq!(perfect.exact_groups, Ratio::new(3, 3));
        assert_eq!(perfect.record_grouping, Ratio::new(5, 5));
        assert!(perfect.false_merges.is_empty() && perfect.false_splits.is_empty());

        let merged = run(&[0, 0, 1, 1, 2], &[0; 5]);
        assert_eq!(
            (merged.pairs.tp, merged.pairs.fp, merged.pairs.fn_),
            (2, 8, 0)
        );
        assert_eq!(merged.pairs.recall(), Ratio::new(2, 2));
        assert_eq!(merged.false_merges.len(), 1);
        assert_eq!(merged.exact_groups, Ratio::new(0, 3));

        let split = run(&[0, 0, 1, 1, 2], &[0, 1, 2, 3, 4]);
        assert_eq!((split.pairs.tp, split.pairs.fp, split.pairs.fn_), (0, 0, 2));
        assert_eq!(split.pairs.precision().value(), None, "no predicted pair");
        assert_eq!(split.pairs.f1().unwrap(), Ratio::new(0, 2));
        assert_eq!(split.false_splits, [0, 1]);
        // The singleton is exact even when everything is split
        assert_eq!(split.singletons, Ratio::new(1, 1));
        assert_eq!(split.rare_groups, Ratio::new(0, 2));
    }

    #[test]
    fn single_record_and_all_singletons_have_undefined_pair_metrics() {
        let one = run(&[0], &[0]);
        assert_eq!(one.pairs.precision().value(), None);
        assert_eq!(one.pairs.recall().value(), None);
        assert_eq!(one.pairs.f1().unwrap().value(), None);
        assert_eq!(one.exact_groups, Ratio::new(1, 1));
        let singles = run(&[0, 1, 2, 3], &[3, 2, 1, 0]);
        assert_eq!(singles.pairs.f1().unwrap().value(), None);
        assert_eq!(singles.singletons, Ratio::new(4, 4));
        assert_eq!(singles.rare_groups.value(), None, "no rare group");
    }

    #[test]
    fn duplicate_messages_are_separate_occurrences() {
        // Three occurrences of one message in one group, all in one cluster: three pairs
        let s = run(&[0, 0, 0], &[0, 0, 0]);
        assert_eq!(s.pairs.tp, 3);
    }

    #[test]
    fn label_renaming_does_not_change_counts() {
        let gold = [0, 0, 1, 2, 2, 2, 1];
        let predicted = [4, 4, 4, 1, 1, 0, 0];
        let base = run(&gold, &predicted);
        let renamed_gold: Vec<usize> = gold.iter().map(|g| 2 - g).collect();
        let renamed_predicted: Vec<usize> = predicted.iter().map(|c| [7, 3, 9, 9, 0][*c]).collect();
        let renamed = run(&renamed_gold, &renamed_predicted);
        assert_eq!(base.pairs, renamed.pairs);
        assert_eq!(base.exact_groups, renamed.exact_groups);
        assert_eq!(base.false_merges.len(), renamed.false_merges.len());
        assert_eq!(base.false_splits.len(), renamed.false_splits.len());
    }

    #[test]
    fn invalid_inputs_are_errors() {
        let t = templates(2, "t");
        let input = |gold: &'static [usize], predicted: &'static [usize]| ScoreInput {
            gold,
            expected_templates: &t[..],
            predicted,
            patterns: &t[..],
        };
        assert_eq!(score(&input(&[], &[])), Err(MetricError::Empty));
        // A missing or an extra assignment
        assert_eq!(
            score(&input(&[0, 1], &[0])),
            Err(MetricError::LengthMismatch {
                gold: 2,
                predicted: 1
            })
        );
        assert_eq!(
            score(&input(&[0, 1], &[0, 1, 1])),
            Err(MetricError::LengthMismatch {
                gold: 2,
                predicted: 3
            })
        );
        assert_eq!(
            score(&input(&[0, 1], &[0, 2])),
            Err(MetricError::UnknownCluster {
                record: 1,
                cluster: 2
            })
        );
        assert_eq!(
            score(&input(&[0, 5], &[0, 1])),
            Err(MetricError::UnknownGroup {
                record: 1,
                group: 5
            })
        );
        assert_eq!(
            score(&input(&[0, 0], &[0, 1])),
            Err(MetricError::EmptyGroup(1))
        );
    }

    #[test]
    fn integer_bounds() {
        assert_eq!(choose2(0), Ok(0));
        assert_eq!(choose2(1), Ok(0));
        assert_eq!(choose2(2), Ok(1));
        assert_eq!(
            choose2(u64::MAX as u128),
            Ok((u64::MAX as u128) * ((u64::MAX as u128 - 1) / 2))
        );
        assert_eq!(choose2(u128::MAX), Err(MetricError::Overflow));
        assert_eq!(choose2(1 << 64), Ok((1_u128 << 63) * ((1 << 64) - 1)));
        let huge = PairCounts {
            tp: u128::MAX / 2 + 1,
            fp: 0,
            fn_: 0,
            predicted_positive: 0,
            gold_positive: 0,
        };
        assert_eq!(huge.f1(), Err(MetricError::Overflow));
    }

    #[test]
    fn templates_legacy_and_strict_with_ties() {
        // Group 0 is split 2–2 over clusters 1 and 0: the legacy rule takes cluster 0 (the
        // smaller index), whose pattern is right; strict needs an exact group, so it misses.
        // Group 1 is exact but its pattern differs by case only: both rules miss.
        let gold = [0, 0, 0, 0, 1, 1];
        let predicted = [1, 1, 0, 0, 2, 2];
        let expected = vec!["right".to_owned(), "Pattern".to_owned()];
        let patterns = vec!["right".to_owned(), "wrong".to_owned(), "pattern".to_owned()];
        let s = score(&ScoreInput {
            gold: &gold,
            expected_templates: &expected,
            predicted: &predicted,
            patterns: &patterns,
        })
        .unwrap();
        assert_eq!(s.per_group[0].legacy_cluster, 0);
        assert!(s.per_group[0].legacy_template_hit);
        assert!(!s.per_group[0].strict_template_hit);
        assert!(s.per_group[1].exact);
        assert!(!s.per_group[1].legacy_template_hit && !s.per_group[1].strict_template_hit);
        assert_eq!(s.legacy_template, Ratio::new(1, 2));
        assert_eq!(s.strict_template, Ratio::new(0, 2));
    }

    /// splitmix64: a small deterministic generator for the random partitions.
    fn next(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    #[test]
    fn contingency_counts_equal_the_pairwise_oracle() {
        let mut state = 2026;
        for case in 0..200 {
            let n = 1 + (next(&mut state) % 80) as usize;
            let groups = 1 + (next(&mut state) % n as u64) as usize;
            let clusters = 1 + (next(&mut state) % n as u64) as usize;
            // Every group index below `groups` gets at least one record
            let gold: Vec<usize> = (0..n)
                .map(|i| {
                    if i < groups {
                        i
                    } else {
                        (next(&mut state) % groups as u64) as usize
                    }
                })
                .collect();
            let predicted: Vec<usize> = (0..n)
                .map(|_| (next(&mut state) % clusters as u64) as usize)
                .collect();
            let s = run(&gold, &predicted);
            assert_eq!(
                (s.pairs.tp, s.pairs.fp, s.pairs.fn_),
                oracle(&gold, &predicted),
                "case {case}: n {n}"
            );
            assert_eq!(s.pairs.tp + s.pairs.fp, s.pairs.predicted_positive);
            assert_eq!(s.pairs.tp + s.pairs.fn_, s.pairs.gold_positive);
        }
    }

    fn stress(n: usize) {
        // Groups of 10, clusters of 7 overlapping them: the counts have a closed form
        let gold: Vec<usize> = (0..n).map(|i| i / 10).collect();
        let predicted: Vec<usize> = (0..n).map(|i| i / 7).collect();
        let s = run(&gold, &predicted);
        let gold_positive = (n / 10) as u128 * 45;
        let predicted_positive = (n / 7) as u128 * 21 + choose2((n % 7) as u128).unwrap();
        assert_eq!(s.pairs.gold_positive, gold_positive);
        assert_eq!(s.pairs.predicted_positive, predicted_positive);
        // Intersections of [10k, 10k+10) with [7j, 7j+7): computed independently, per group
        let mut tp = 0;
        for g in 0..n / 10 {
            let (start, end) = (g * 10, g * 10 + 10);
            let mut c = start / 7;
            while c * 7 < end {
                let overlap = end.min(c * 7 + 7) - start.max(c * 7);
                tp += choose2(overlap as u128).unwrap();
                c += 1;
            }
        }
        assert_eq!(s.pairs.tp, tp);
        assert_eq!(s.records, n);
    }

    #[test]
    fn stress_100k_assignments() {
        stress(100_000);
    }

    #[test]
    #[ignore = "1M assignments; run with --ignored"]
    fn stress_1m_assignments() {
        stress(1_000_000);
    }
}
