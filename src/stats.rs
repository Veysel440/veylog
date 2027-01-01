//! Statistics: tests whether a change between two time ranges could be chance, and measures the
//! middle and the spread of a series of numbers without being swayed by extreme values.

/// Upper tail of the binomial distribution: P(X ≥ k), X ~ Binom(n, p).
///
/// The probability of at least k successes in n independent trials that each succeed with
/// probability p. In a comparison, if a pattern's frequency did not change, each of its n
/// records falls into the "after" half with a probability equal to that half's share of the
/// time span (p); if the probability that at least k of them fall after is small, the increase
/// is not chance.
///
/// The terms are added one by one: P(X = i + 1) = P(X = i) · (n − i)/(i + 1) · p/(1 − p). Very
/// small probabilities (below 10⁻³⁰⁰) would round to zero in `f64`, so the logarithms of the
/// terms are kept and added relative to the largest term.
pub fn binomial_upper_tail(n: usize, k: usize, p: f64) -> f64 {
    if k == 0 {
        return 1.0;
    }
    if k > n || p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let (ln_p, ln_q) = (p.ln(), (1.0 - p).ln());
    // ln P(X = k) = ln C(n, k) + k·ln p + (n − k)·ln(1 − p)
    let mut ln_term = ln_choose(n, k) + k as f64 * ln_p + (n - k) as f64 * ln_q;
    // The sum is kept as a multiple of the largest term so far:
    // sum = (sum of the terms) / exp(ln_max)
    let mut ln_max = ln_term;
    let mut sum = 1.0;
    for i in k..n {
        ln_term += ((n - i) as f64 / (i + 1) as f64).ln() + ln_p - ln_q;
        if ln_term > ln_max {
            // A new largest term: convert the old sum to the new scale
            sum = sum * (ln_max - ln_term).exp() + 1.0;
            ln_max = ln_term;
        } else {
            let relative = (ln_term - ln_max).exp();
            sum += relative;
            // Past the peak the terms only get smaller; a term this small and the ones after
            // it no longer change the sum
            if relative < 1e-17 {
                break;
            }
        }
    }
    (ln_max + sum.ln()).exp().min(1.0)
}

/// Is P(X ≥ k), X ~ Binom(n, p), below `limit`? The same answer as comparing
/// `binomial_upper_tail`, without adding up the tail of a large n.
///
/// With D = k·ln(k/np) + (n − k)·ln((n − k)/n(1 − p)) and np < k < n:
///
/// ```text
/// exp(−D) / √(8k(1 − k/n)) ≤ P(X = k) ≤ P(X ≥ k) ≤ exp(−D)
/// ```
///
/// The right side is the Chernoff bound (Hoeffding, 1963, theorem 1), the left side a bound on
/// one term from Stirling's formula (Ash, Information Theory, section 4.7). The tail is only added
/// up when the limit falls between the two.
pub fn binomial_tail_is_below(n: usize, k: usize, p: f64, limit: f64) -> bool {
    /// More than the rounding error of D.
    const MARGIN: f64 = 1e-6;
    if 0 < k && k < n && 0.0 < p && p < 1.0 && limit > 0.0 {
        let (trials, successes) = (n as f64, k as f64);
        let failures = trials - successes;
        // At or below the mean the tail is above 1/4 (Greenberg and Mohri, 2014)
        if successes <= trials * p && limit <= 0.25 {
            return false;
        }
        let share = successes / trials;
        let distance = successes * (share / p).ln() + failures * ((1.0 - share) / (1.0 - p)).ln();
        if successes > trials * p && -distance + MARGIN < limit.ln() {
            return true;
        }
        let one_term = -distance - 0.5 * (8.0 * successes * (1.0 - share)).ln();
        if one_term - MARGIN >= limit.ln() {
            return false;
        }
    }
    binomial_upper_tail(n, k, p) < limit
}

/// ln C(n, k): the natural logarithm of the number of ways to choose k things out of n.
///
/// C(n, k) = C(n, n − k), so the shorter side is summed.
fn ln_choose(n: usize, k: usize) -> f64 {
    let k = k.min(n - k);
    (1..=k).map(|i| ((n - k + i) as f64 / i as f64).ln()).sum()
}

/// A lower confidence bound of the median of the distribution that independent values come from: it
/// is above that median with a probability of at most `risk`. None if the values are too few for
/// any bound.
///
/// It is the sign test turned around and assumes nothing about the distribution. The j-th smallest
/// of n values is above the median only if fewer than j of them are at or below it. Each of them is
/// with a probability of at least 1/2, so this happens with one of at most P(Binom(n, 1/2) ≤ j − 1).
pub fn median_lower_bound(values: &mut [f64], risk: f64) -> Option<f64> {
    let n = values.len();
    // The largest j for which P(Binom(n, 1/2) ≤ j − 1) = P(Binom(n, 1/2) ≥ n − j + 1) is not above it
    let (mut safe, mut risky) = (0, n + 1);
    while risky - safe > 1 {
        let j = safe.midpoint(risky);
        if binomial_upper_tail(n, n - j + 1, 0.5) <= risk {
            safe = j;
        } else {
            risky = j;
        }
    }
    let (_, bound, _) = values.select_nth_unstable_by(safe.checked_sub(1)?, f64::total_cmp);
    Some(*bound)
}

/// Which of many tests to believe: the largest p value that is still significant if at most `rate` of
/// the significant ones may be chance on average (the false discovery rate). 0 if none is.
///
/// Benjamini and Hochberg (1995): the k smallest p values are significant, for the largest k with
/// p₍ₖ₎ ≤ rate · k / tests. The guarantee holds for tests that are independent or, as Benjamini and
/// Yekutieli (2001) showed, depend on each other positively. `p_values` need not have those that are
/// too large to be believed anyway; `tests` counts them too.
pub fn discovery_threshold(p_values: &mut [f64], tests: usize, rate: f64) -> f64 {
    p_values.sort_unstable_by(f64::total_cmp);
    (p_values.iter().enumerate())
        .rfind(|&(i, &p)| p <= rate * (i + 1) as f64 / tests as f64)
        .map_or(0.0, |(_, &p)| p)
}

/// How surprising is it that a pattern was seen in one part of a log only? The p value for every
/// number of the part's `slices` that the pattern was seen in, from none to all.
///
/// `share`: the part's share of the log, in time or in traffic. If nothing changed, the pattern's
/// events come independently of one another, and as often in the rest as in the part. With
/// a = slices · (1 − share)/share, the length of the rest in slices, and x, the probability that a
/// slice stays empty:
///
/// ```text
/// p(m) = the largest of  xᵃ · P(Binom(slices, 1 − x) ≥ m) / (1 − xᵃ⁺ˢˡⁱᶜᵉˢ)  over 0 < x < 1
/// ```
///
/// This is the probability that the rest is empty and at least m slices are not, of a pattern that was
/// seen at all. Nobody knows x, so the worst one counts (Barnard, 1945): the probability that
/// p(m) ≤ t is at most t, however rare or frequent the pattern is.
///
/// The slices need not be equally busy. Let two of them have the exposures u and v. That at least one
/// is not empty has the probability 1 − xᵘ⁺ᵛ, whatever u and v are; that both are not, 1 − xᵘ − xᵛ +
/// xᵘ⁺ᵛ, which is largest at u = v, as xᵘ is convex. So evening the slices out never makes m of them
/// less probable, and the formula, with all slices alike, bounds every other case.
pub fn one_sided_p_values(slices: usize, share: f64) -> Vec<f64> {
    let share = share.clamp(0.0, 1.0);
    let rest = slices as f64 * (1.0 - share) / share;
    let p_value = |seen: usize| match seen {
        0 => 1.0,
        // The largest value is the limit at x = 1: a single event falls into the part
        1 => share,
        _ => {
            // By the logarithm of the mean number of events in a slice, −ln x
            let value = |ln_mean: f64| {
                let mean = ln_mean.exp();
                let seen_at_all = -(-mean * (rest + slices as f64)).exp_m1();
                let occupied = binomial_upper_tail(slices, seen, -(-mean).exp_m1());
                (-mean * rest).exp() * occupied / seen_at_all
            };
            largest(value, (1e-6_f64).ln(), (700.0_f64).ln()).min(1.0)
        }
    };
    (0..=slices).map(p_value).collect()
}

/// The largest value of a smooth function between `from` and `to`: the best of evenly spaced points,
/// then the golden section between its neighbours.
fn largest(value: impl Fn(f64) -> f64, from: f64, to: f64) -> f64 {
    const POINTS: usize = 160;
    const GOLDEN: f64 = 0.618_033_988_749_894_9;
    let step = (to - from) / POINTS as f64;
    let at = |point: usize| from + step * point as f64;
    let (at_best, best) = (0..=POINTS)
        .map(|point| (value(at(point)), at(point)))
        .fold((f64::MIN, from), |a, b| if b.0 > a.0 { b } else { a });
    let (mut low, mut high) = (best - step, best + step);
    for _ in 0..40 {
        let third = GOLDEN * (high - low);
        if value(high - third) < value(low + third) {
            low = high - third;
        } else {
            high = low + third;
        }
    }
    value(low.midpoint(high)).max(at_best)
}

/// Upper tail of the Poisson distribution: P(X ≥ k), X ~ Poisson(mean).
///
/// The probability of at least k events in a time slice whose usual number is `mean`, if events
/// come independently of one another. Meant for a k above the mean, where the terms only get
/// smaller: P(X = i + 1) = P(X = i) · mean/(i + 1). At or below the mean the tail is never
/// small, and 1 is returned instead of adding it up.
pub fn poisson_upper_tail(k: usize, mean: f64) -> f64 {
    if k as f64 <= mean {
        return 1.0;
    }
    if mean <= 0.0 {
        return 0.0;
    }
    // ln P(X = k) = −mean + k·ln mean − ln k!
    let ln_factorial: f64 = (2..=k).map(|i| (i as f64).ln()).sum();
    let ln_first = k as f64 * mean.ln() - mean - ln_factorial;
    // The sum is kept as a multiple of the first and largest term
    let (mut relative, mut sum) = (1.0, 1.0);
    for i in k + 1.. {
        relative *= mean / i as f64;
        sum += relative;
        if relative < 1e-17 * sum {
            break;
        }
    }
    (ln_first + sum.ln()).exp().min(1.0)
}

/// The middle and the spread of a series of numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MedianMad {
    /// The middle element of the sorted series; with an even number of elements, the mean of
    /// the middle two.
    pub median: f64,
    /// Median absolute deviation: the median of the elements' absolute deviations from the
    /// median.
    pub mad: f64,
}

/// The median and MAD of a sparse series: `zeros` zeros plus `counts`. None if the series is
/// empty: an empty series has no middle.
///
/// The mean and the standard deviation shift with a single extreme value; the median and MAD
/// stay put even if up to half of the elements are extreme. That is what spike detection
/// needs: the burst being looked for must not distort the measure of the usual level.
///
/// Most of a pattern's per-minute counts are 0; for an error seen a few times a month, nearly
/// all of 43 200 minutes. The zeros are not stored one by one, only counted; memory is
/// proportional to the number of nonzero elements. The middle elements of the sorted series
/// are found with `kth_with_copies`.
pub fn median_and_mad(zeros: usize, counts: &[usize]) -> Option<MedianMad> {
    if zeros + counts.len() == 0 {
        return None;
    }
    let values = sorted(counts);
    let median = median_with_copies(&values, 0.0, zeros);
    // The deviation of each zero from the median is the median itself: |0 − median|
    let mut deviations: Vec<f64> = values.iter().map(|value| (value - median).abs()).collect();
    deviations.sort_unstable_by(f64::total_cmp);
    let mad = median_with_copies(&deviations, median, zeros);
    Some(MedianMad { median, mad })
}

/// The median of a sparse series, as in `median_and_mad`. None if the series is empty.
pub fn median(zeros: usize, counts: &[usize]) -> Option<f64> {
    (zeros + counts.len() > 0).then(|| median_with_copies(&sorted(counts), 0.0, zeros))
}

fn sorted(counts: &[usize]) -> Vec<f64> {
    let mut values: Vec<f64> = counts.iter().map(|&count| count as f64).collect();
    // f64 is not `Ord` (NaN cannot be compared with any number), so `sort` does not work.
    // `total_cmp` defines a total order that includes NaN.
    values.sort_unstable_by(f64::total_cmp);
    values
}

/// The median of the series that inserting `copies` copies of `value` into the sorted series
/// `sorted` would give. That series must not be empty.
fn median_with_copies(sorted: &[f64], value: f64, copies: usize) -> f64 {
    let n = sorted.len() + copies;
    // With an odd number of elements both positions are the same: the exact middle element
    let lower = kth_with_copies(sorted, value, copies, (n - 1) / 2);
    let upper = kth_with_copies(sorted, value, copies, n / 2);
    // `midpoint`: exactly halfway between two numbers, (lower + upper) / 2. The sum does not
    // overflow even for very large numbers.
    lower.midpoint(upper)
}

/// Element `k` (counting from 0) of the sorted series that inserting `copies` copies of `value`
/// into the sorted series `sorted` would give.
///
/// The inserted values would line up right after the elements of `sorted` that are smaller than
/// them. `partition_point` finds how many elements are smaller with a binary search: since the
/// series is sorted, the elements that meet the condition all come first.
///
/// A generic function: `T` can be any type that can be copied and ordered. Used with f64 for
/// the median, and with integers in the tests because they are easier to read.
fn kth_with_copies<T: Copy + PartialOrd>(sorted: &[T], value: T, copies: usize, k: usize) -> T {
    let smaller = sorted.partition_point(|&element| element < value);
    if k < smaller {
        sorted[k]
    } else if k < smaller + copies {
        value
    } else {
        sorted[k - copies]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal if the relative error is at most 1e-9.
    fn approx_eq(actual: f64, expected: f64) -> bool {
        (actual - expected).abs() <= 1e-9 * expected.abs().max(f64::MIN_POSITIVE)
    }

    #[test]
    fn poisson_tail_matches_exact_values() {
        // 1 − P(X < k), summed by hand
        let cases = [
            (1, 0.1, 1.0 - (-0.1_f64).exp()),
            (2, 1.0, 1.0 - 2.0 * (-1.0_f64).exp()),
            (3, 0.5, 1.0 - 1.625 * (-0.5_f64).exp()),
        ];
        for (k, mean, expected) in cases {
            let actual = poisson_upper_tail(k, mean);
            assert!(approx_eq(actual, expected), "{k} {mean}: {actual}");
        }
        assert_eq!(poisson_upper_tail(4, 4.0), 1.0);
        assert_eq!(poisson_upper_tail(1, 0.0), 0.0);
        // Far too small for f64: zero, not NaN
        assert_eq!(poisson_upper_tail(1_000_000, 1.0), 0.0);
    }

    #[test]
    fn one_sided_p_values_match_a_fine_grid() {
        // Two million values of x with binomial coefficients, in JavaScript
        let cases = [
            (12, 0.5, 4, 0.014468254),
            (12, 0.5, 5, 0.0051982028),
            (12, 0.5, 12, 5.9604648e-8),
            (4, 1.0 / 24.0, 2, 0.00043363612),
            (12, 23.0 / 24.0, 12, 0.11431124),
            (8, 0.5, 3, 0.035074054),
            (2, 0.5, 2, 0.067442249),
            (10, 0.2453, 2, 0.020531656),
        ];
        for (slices, share, seen, expected) in cases {
            let p_values = one_sided_p_values(slices, share);
            assert_eq!(p_values.len(), slices + 1);
            let actual = p_values[seen];
            assert!(
                (actual / expected - 1.0).abs() < 1e-6,
                "{slices} {share} {seen}: {actual}"
            );
            // Not seen: nothing to be surprised at. Seen once: the part's share
            assert_eq!(p_values[..2], [1.0, share]);
            assert!(p_values.is_sorted_by(|a, b| a > b), "{p_values:?}");
        }
        // The rest is hardly anything, or nothing: never a surprise
        assert!(one_sided_p_values(12, 0.999).iter().all(|&p| p > 0.9));
        assert_eq!(one_sided_p_values(3, 1.0), [1.0; 4]);
        // The part is a moment of a year: a second event is enough, one isn't judged by its slices
        let p_values = one_sided_p_values(2, 2.0 / 35_040.0);
        assert!(p_values[2] < 1e-8 && p_values[2] > 0.0, "{p_values:?}");
    }

    /// The traffic of every slice, and how frequent the pattern is, are random: p(m) ≤ t has at most
    /// the probability t for a pattern that was seen.
    #[test]
    fn one_sided_p_values_hold_for_uneven_slices() {
        let mut state: u64 = 11;
        let mut random = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) as f64 / (1_u64 << 31) as f64
        };
        let mut closest: f64 = 0.0;
        for trial in 0..400 {
            let slices = 2 + trial % 11;
            let mut traffic: Vec<f64> = (0..slices).map(|_| random()).collect();
            if trial % 4 == 0 {
                traffic.fill(1.0);
            }
            let here: f64 = traffic.iter().sum();
            let rest = here * 10_f64.powf(2.0 * random() - 1.0);
            let p_values = one_sided_p_values(slices, here / (here + rest));
            for rarity in 0..30 {
                let rate = 10_f64.powf(f64::from(rarity) / 7.0 - 2.5) / here;
                // The probability of each number of occupied slices, one slice after the other
                let mut occupied = vec![1.0];
                for traffic in &traffic {
                    let empty = (-rate * traffic).exp();
                    occupied.push(0.0);
                    for seen in (0..occupied.len()).rev() {
                        let fewer = if seen > 0 { occupied[seen - 1] } else { 0.0 };
                        occupied[seen] = occupied[seen] * empty + fewer * (1.0 - empty);
                    }
                }
                let seen_at_all = 1.0 - (-rate * (here + rest)).exp();
                let mut tail = 0.0;
                for seen in (1..=slices).rev() {
                    tail += occupied[seen];
                    let probability = (-rate * rest).exp() * tail / seen_at_all;
                    let bound = p_values[seen];
                    assert!(
                        probability <= bound * (1.0 + 1e-9),
                        "{traffic:?} {rest} {rate} {seen}"
                    );
                    closest = closest.max(probability / bound);
                }
            }
        }
        assert!(closest > 0.99, "{closest}");
    }

    #[test]
    fn limit_check_agrees_with_the_whole_tail() {
        let mut compared = 0;
        for n in [1, 2, 7, 40, 300, 5_000] {
            for p in [1e-4, 0.05, 0.3, 0.5, 0.8, 0.97] {
                for step in 0..=60 {
                    let k = n * step / 60;
                    let tail = binomial_upper_tail(n, k, p);
                    // Limits far from the tail, and just above and below it
                    for limit in [
                        1e-9,
                        1e-3,
                        0.2,
                        0.9,
                        tail * 0.999,
                        tail * 1.001,
                        tail * 0.3,
                        tail * 3.0,
                    ] {
                        assert_eq!(
                            binomial_tail_is_below(n, k, p, limit),
                            tail < limit,
                            "{n} {k} {p} {limit}: {tail}"
                        );
                        compared += 1;
                    }
                }
            }
        }
        assert_eq!(compared, 6 * 6 * 61 * 8);
        // A billion records take no time
        assert!(binomial_tail_is_below(
            1_000_000_000,
            600_000_000,
            0.5,
            1e-9
        ));
        assert!(!binomial_tail_is_below(
            1_000_000_000,
            500_000_000,
            0.5,
            1e-9
        ));
        // Certain and impossible outcomes
        assert!(!binomial_tail_is_below(10, 0, 0.5, 0.5));
        assert!(binomial_tail_is_below(10, 11, 0.5, 0.5));
        assert!(binomial_tail_is_below(10, 3, 0.0, 0.5));
        assert!(!binomial_tail_is_below(10, 3, 1.0, 0.5));
    }

    /// Many trials with a small probability each are nearly Poisson.
    #[test]
    fn poisson_tail_is_the_limit_of_the_binomial() {
        for (k, mean) in [(9, 2.0), (30, 10.0), (150, 100.0), (1_100, 1_000.0)] {
            let trials = 1_000_000_000;
            let binomial = binomial_upper_tail(trials, k, mean / trials as f64);
            let poisson = poisson_upper_tail(k, mean);
            assert!(
                (poisson / binomial - 1.0).abs() < 1e-3,
                "{k} {mean}: {poisson} {binomial}"
            );
        }
    }

    /// The rank against its definition, with the binomial coefficients as whole numbers.
    #[test]
    fn median_bound_has_the_largest_safe_rank() {
        assert_eq!(median_lower_bound(&mut [], 0.5), None);
        for risk in [0.025, 0.1, 0.3] {
            for n in 1..=60_u128 {
                // At most i of n values are at or below the median: Σ C(n, 0..=i) / 2ⁿ
                let (mut choose, mut below, mut rank) = (1_u128, 0_u128, 0);
                for i in 0..n {
                    below += choose;
                    if below as f64 / (1_u128 << n) as f64 > risk {
                        break;
                    }
                    rank = i + 1;
                    choose = choose * (n - i) / (i + 1);
                }
                // 1..=n in another order: the value is its rank
                let mut values: Vec<f64> = (1..=n).map(|i| (i * 61 % (n + 1)) as f64).collect();
                if (n + 1) % 61 == 0 {
                    continue;
                }
                let expected = (rank > 0).then_some(rank as f64);
                assert_eq!(
                    median_lower_bound(&mut values, risk),
                    expected,
                    "{n} {risk}"
                );
            }
        }
    }

    /// The example of the paper: of these 15 tests the first four are significant at 5%, three with
    /// the correction of Bonferroni.
    #[test]
    fn discoveries_of_benjamini_and_hochberg() {
        let mut p_values = [
            0.0459, 0.0001, 0.3240, 0.0019, 0.0095, 0.0201, 0.0004, 0.0278, 0.0298, 0.0344, 0.4262,
            0.5719, 0.6528, 0.7590, 1.0,
        ];
        assert_eq!(discovery_threshold(&mut p_values, 15, 0.05), 0.0095);
        // The large ones can be left out, but still count
        assert_eq!(discovery_threshold(&mut p_values[..5], 15, 0.05), 0.0095);
        assert_eq!(discovery_threshold(&mut p_values[..5], 60, 0.05), 0.0019);
        // A smaller one that fails alone is significant together with a larger one
        assert_eq!(discovery_threshold(&mut [0.04, 0.03], 2, 0.05), 0.04);
        assert_eq!(discovery_threshold(&mut [0.06, 0.03], 2, 0.05), 0.0);
        assert_eq!(discovery_threshold(&mut [], 9, 0.05), 0.0);
    }

    #[test]
    fn median_alone_equals_the_median_with_mad() {
        for (zeros, counts) in [
            (0, vec![3]),
            (4, vec![7, 1]),
            (2, vec![5, 2, 9]),
            (9, vec![]),
        ] {
            let expected = median_and_mad(zeros, &counts).unwrap().median;
            assert_eq!(median(zeros, &counts), Some(expected));
        }
        assert_eq!(median(0, &[]), None);
    }

    #[test]
    fn ln_choose_is_correct() {
        assert!(approx_eq(ln_choose(6, 5).exp(), 6.0));
        assert!(approx_eq(ln_choose(10, 3).exp(), 120.0));
        assert!(approx_eq(ln_choose(52, 5).exp(), 2_598_960.0));
        assert_eq!(ln_choose(7, 0), 0.0);
        assert_eq!(ln_choose(7, 7), 0.0);
    }

    #[test]
    fn edge_cases() {
        assert_eq!(binomial_upper_tail(10, 0, 0.3), 1.0);
        assert_eq!(binomial_upper_tail(10, 11, 0.3), 0.0);
        assert_eq!(binomial_upper_tail(10, 1, 0.0), 0.0);
        assert_eq!(binomial_upper_tail(10, 10, 1.0), 1.0);
        // All of them: P(X = n) = pⁿ
        assert!(approx_eq(binomial_upper_tail(4, 4, 0.5), 0.0625));
    }

    #[test]
    fn matches_scipy() {
        // Expected values: scipy.stats.binom.sf(k - 1, n, p)
        for (n, k, p, expected) in [
            (6, 5, 0.2453, 0.00423959789579656),
            (10, 3, 0.3, 0.6172172136000003),
            (33, 3, 0.0217, 0.03435805459866819),
            (100, 60, 0.5, 0.028443966820490444),
            (1_000, 10, 0.001, 1.074283386846483e-7),
            // k slightly below the mean: the terms first grow, then shrink after the peak.
            // This tests rescaling the sum at each new largest term.
            (100, 45, 0.5, 0.8643734879630823),
            (10_000, 8_950, 0.9, 0.9530727017180728),
            // k far below the mean: the tail is almost 1. The first term is small enough to
            // round to zero in f64; adding logarithms matters here.
            (10_000, 10, 0.9, 1.0),
            // k far above the mean: very small but not zero
            (10_000, 9_500, 0.9, 9.661759316586807e-75),
        ] {
            let actual = binomial_upper_tail(n, k, p);
            assert!(
                approx_eq(actual, expected),
                "n={n} k={k} p={p}: {actual} ≠ {expected}"
            );
        }
    }

    #[test]
    fn copies_take_their_sorted_place() {
        // Inserting two 2s into [1, 3, 5]: [1, 2, 2, 3, 5]
        let actual: Vec<i32> = (0..5)
            .map(|k| kth_with_copies(&[1, 3, 5], 2, 2, k))
            .collect();
        assert_eq!(actual, [1, 2, 2, 3, 5]);
        // Values smaller than the smallest, larger than the largest and equal to an element
        let actual: Vec<i32> = (0..4).map(|k| kth_with_copies(&[1, 3], 0, 2, k)).collect();
        assert_eq!(actual, [0, 0, 1, 3]);
        let actual: Vec<i32> = (0..4).map(|k| kth_with_copies(&[1, 3], 9, 2, k)).collect();
        assert_eq!(actual, [1, 3, 9, 9]);
        let actual: Vec<i32> = (0..4)
            .map(|k| kth_with_copies(&[1, 3, 3], 3, 1, k))
            .collect();
        assert_eq!(actual, [1, 3, 3, 3]);
        // With no copies, the series itself
        let actual: Vec<i32> = (0..3)
            .map(|k| kth_with_copies(&[4, 5, 6], 1, 0, k))
            .collect();
        assert_eq!(actual, [4, 5, 6]);
    }

    #[test]
    fn median_and_mad_match_numpy() {
        // Expected values: numpy.median and scipy.stats.median_abs_deviation(scale=1), on the
        // series with its zeros written out
        for (zeros, counts, median, mad) in [
            // The example from Wikipedia: (1, 1, 2, 2, 4, 6, 9)
            (0, &[1, 1, 2, 2, 4, 6, 9][..], 2.0, 1.0),
            // The zeros reach up to the middle: the median and MAD depend on them
            (7, &[3, 1, 4, 1, 5, 9, 2, 6], 1.0, 1.0),
            // An even number of elements: the median is the mean of the middle two (1 and 5)
            (2, &[5, 5, 5, 1], 3.0, 2.0),
            (3, &[2, 8, 4], 1.0, 1.0),
            (0, &[10, 20, 30, 40], 25.0, 10.0),
            // 574 minutes of a sparse pattern: 570 of them empty
            (570, &[6, 1, 1, 2], 0.0, 0.0),
            (5, &[], 0.0, 0.0),
            (0, &[7], 7.0, 0.0),
            // Halfway: [0, 3]
            (1, &[3], 1.5, 1.5),
        ] {
            let actual = median_and_mad(zeros, counts).unwrap();
            assert_eq!(
                actual,
                MedianMad { median, mad },
                "{zeros} zeros and {counts:?}"
            );
        }
        assert_eq!(median_and_mad(0, &[]), None);
    }

    /// The direct, textbook calculation that writes out every zero and sorts.
    fn naive(zeros: usize, counts: &[usize]) -> MedianMad {
        fn median_of(array: &mut [f64]) -> f64 {
            array.sort_by(f64::total_cmp);
            let n = array.len();
            (array[(n - 1) / 2] + array[n / 2]) / 2.0
        }
        let mut array: Vec<f64> = vec![0.0; zeros];
        array.extend(counts.iter().map(|&count| count as f64));
        let median = median_of(&mut array);
        let mut deviations: Vec<f64> = array.iter().map(|value| (value - median).abs()).collect();
        MedianMad {
            median,
            mad: median_of(&mut deviations),
        }
    }

    #[test]
    fn sparse_matches_naive() {
        // 2 000 pseudo-random series (the same on every run): different lengths, shares of
        // zeros and repeated values. A simple linear congruential generator (LCG) is enough.
        let mut seed: u64 = 2026;
        let mut next = |bound: u64| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % bound
        };
        for _ in 0..2_000 {
            let zeros = next(12) as usize;
            let len = next(12) as usize;
            let max = 1 + next(20);
            let counts: Vec<usize> = (0..len).map(|_| 1 + next(max) as usize).collect();
            if zeros + len == 0 {
                continue;
            }
            assert_eq!(
                median_and_mad(zeros, &counts).unwrap(),
                naive(zeros, &counts),
                "{zeros} zeros and {counts:?}"
            );
        }
    }
}
