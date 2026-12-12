//! Experiment orders. Drain depends on the order of the messages, so every split is clustered
//! in several orders, each a permutation of the records:
//!
//! - `canonical`: the file order;
//! - `reverse`: the file order reversed;
//! - `interleave`: round-robin over the gold groups, groups by ascending group ID and records
//!   in file order within a group. The labels are used here only to build the order; the
//!   engine never sees them;
//! - `shuffle-<seed>`: Fisher–Yates driven by splitmix64 seeded with `seed`, with Lemire's
//!   unbiased bounded integers. Integer-only, so the permutation is the same on every
//!   platform; pinned by test vectors below.
//!
//! Orders never come from hash map iteration.

/// The shuffle seeds of the full profile.
pub const SHUFFLE_SEEDS: [u64; 5] = [42, 1337, 2026, 314_159, 8_675_309];

/// Version of the order generation; part of the experiment protocol.
pub const ORDERING_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Order {
    Canonical,
    Reverse,
    Interleave,
    Shuffle(u64),
}

impl Order {
    /// The orders of the full profile, in report order.
    pub fn full() -> Vec<Order> {
        let mut orders = vec![Order::Canonical, Order::Reverse, Order::Interleave];
        orders.extend(SHUFFLE_SEEDS.iter().map(|&seed| Order::Shuffle(seed)));
        orders
    }

    /// The orders of the smoke profile.
    pub fn smoke() -> Vec<Order> {
        vec![Order::Canonical, Order::Shuffle(42)]
    }

    pub fn id(self) -> String {
        match self {
            Order::Canonical => "canonical".to_owned(),
            Order::Reverse => "reverse".to_owned(),
            Order::Interleave => "interleave".to_owned(),
            Order::Shuffle(seed) => format!("shuffle-{seed}"),
        }
    }

    pub fn seed(self) -> Option<u64> {
        match self {
            Order::Shuffle(seed) => Some(seed),
            _ => None,
        }
    }

    /// The permutation of `0..groups.len()`: position `k` of the result is the index of the
    /// record clustered `k`-th. `groups`: the gold group ID of each record in file order (only
    /// `Interleave` looks at it).
    pub fn permutation(self, groups: &[&str]) -> Vec<usize> {
        let n = groups.len();
        let order: Vec<usize> = match self {
            Order::Canonical => (0..n).collect(),
            Order::Reverse => (0..n).rev().collect(),
            Order::Interleave => interleave(groups),
            Order::Shuffle(seed) => {
                let mut order: Vec<usize> = (0..n).collect();
                let mut rng = SplitMix64(seed);
                // Fisher–Yates: position i swaps with a uniform position in 0..=i
                for i in (1..n).rev() {
                    let j = rng.below(i as u64 + 1) as usize;
                    order.swap(i, j);
                }
                order
            }
        };
        debug_assert!(is_permutation(&order, n));
        order
    }
}

fn interleave(groups: &[&str]) -> Vec<usize> {
    let mut ids: Vec<&str> = groups.to_vec();
    ids.sort_unstable();
    ids.dedup();
    let mut queues: Vec<Vec<usize>> = vec![Vec::new(); ids.len()];
    for (record, group) in groups.iter().enumerate() {
        let at = ids
            .binary_search(group)
            .expect("every group is in the list");
        queues[at].push(record);
    }
    let longest = queues.iter().map(Vec::len).max().unwrap_or(0);
    (0..longest)
        .flat_map(|round| {
            queues
                .iter()
                .filter_map(move |queue| queue.get(round).copied())
        })
        .collect()
}

/// Every index in `0..n` exactly once.
pub fn is_permutation(order: &[usize], n: usize) -> bool {
    if order.len() != n {
        return false;
    }
    let mut seen = vec![false; n];
    order
        .iter()
        .all(|&i| i < n && !std::mem::replace(&mut seen[i], true))
}

/// splitmix64 (Steele, Lea, Flood 2014): 64-bit state, platform-independent.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A uniform integer in `0..bound` (Lemire 2019, with rejection: no modulo bias).
    fn below(&mut self, bound: u64) -> u64 {
        assert!(bound > 0);
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let product = u128::from(self.next()) * u128::from(bound);
            if (product as u64) >= threshold {
                return (product >> 64) as u64;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix64_reference_values() {
        // Reference outputs of splitmix64 seeded with 0 (Vigna's C implementation)
        let mut rng = SplitMix64(0);
        assert_eq!(rng.next(), 0xe220_a839_7b1d_cdaf);
        assert_eq!(rng.next(), 0x6e78_9e6a_a1b9_65f4);
        assert_eq!(rng.next(), 0x06c4_5d18_8009_454f);
    }

    #[test]
    fn every_order_is_a_permutation() {
        let groups = ["b", "a", "b", "c", "a", "a", "d"];
        for order in Order::full() {
            let permutation = order.permutation(&groups);
            assert!(is_permutation(&permutation, groups.len()), "{order:?}");
        }
        for n in [0, 1, 2, 3, 100, 1000] {
            let groups = vec!["g"; n];
            for order in Order::full() {
                assert!(is_permutation(&order.permutation(&groups), n));
            }
        }
        assert!(!is_permutation(&[0, 0, 2], 3));
        assert!(!is_permutation(&[0, 1], 3));
        assert!(!is_permutation(&[0, 1, 3], 3));
    }

    #[test]
    fn fixed_orders() {
        let groups = ["b", "a", "b", "c", "a", "a", "d"];
        assert_eq!(Order::Canonical.permutation(&groups), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(Order::Reverse.permutation(&groups), [6, 5, 4, 3, 2, 1, 0]);
        // Rounds over groups a, b, c, d: a1 b1 c1 d1, a2 b2, a3
        assert_eq!(
            Order::Interleave.permutation(&groups),
            [1, 0, 3, 6, 4, 2, 5]
        );
    }

    #[test]
    fn shuffle_is_pinned_and_seed_dependent() {
        let groups = vec!["g"; 10];
        let first = Order::Shuffle(42).permutation(&groups);
        assert_eq!(first, Order::Shuffle(42).permutation(&groups));
        assert_eq!(first, SHUFFLE_42_OF_10);
        assert_ne!(first, Order::Shuffle(1337).permutation(&groups));
    }

    /// The permutation of 10 records with seed 42, computed by an independent Python
    /// implementation of the same algorithm: a change in the generator, the bounded-integer
    /// method or Fisher–Yates changes it, and with it every shuffled experiment, so it has to
    /// be a new `ORDERING_VERSION`.
    const SHUFFLE_42_OF_10: [usize; 10] = [8, 3, 6, 5, 4, 0, 9, 2, 1, 7];

    #[test]
    fn bounded_integers_cover_the_range() {
        let mut rng = SplitMix64(7);
        let mut counts = [0_u32; 6];
        for _ in 0..60_000 {
            counts[rng.below(6) as usize] += 1;
        }
        assert!(
            counts.iter().all(|&c| (9_000..11_000).contains(&c)),
            "{counts:?}"
        );
    }
}
