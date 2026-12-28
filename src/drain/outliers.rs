//! Which messages of an overflow cluster stand out from the flood that filled the leaf?
//!
//! A full leaf puts the messages that resemble none of its clusters into one overflow cluster
//! (`LEAF_FACTOR`). A rare error that comes in the middle of a flood of its own level ends up there
//! too, counted but not seen. Once every record has been read, the flood itself can be described,
//! and what is unlike it can be told apart. A message stands out if
//!
//! - it is **repeated**: seen at least `REPEATED` times as often as the median message, or
//! - it is **foreign**: more than half of its tokens are found, at their position, in at most
//!   `RARE` messages.
//!
//! The first tells an error seen twice from a flood of messages seen once each; the second an error
//! written in other words from a flood that shuffles the same words. Where a rule picks more than
//! one message in `SHARE`, it describes the flood and not what is unlike it: that rule is not used.
//!
//! What no rule can find: a message seen once, in words as rare or as common as the flood's.

/// How many times as often as the median message a repeated one is seen.
const REPEATED: usize = 2;

/// In how many messages a rare token is found at most, its own included.
const RARE: u8 = 5;

/// A rule may pick at most one in this many messages.
const SHARE: usize = 20;

/// At most this many messages stand out in one overflow cluster: as many as a leaf holds.
const MOST: usize = 1_000;

/// The slots of the token counts, at most.
const MOST_SLOTS: usize = 1 << 22;

/// A distinct message of an overflow cluster.
#[derive(Debug, Clone, Copy)]
pub struct Member<'a> {
    pub message: &'a str,
    /// How many records have it.
    pub count: usize,
    /// The number of its first record.
    pub first: usize,
}

/// The messages that stand out, as indexes into `members`, in the order of their first records. If
/// there are more than `MOST`, the ones seen most often, then the ones seen first. The result does
/// not depend on the order of `members`.
pub fn outliers(members: &[Member<'_>]) -> Vec<usize> {
    if members.len() < SHARE {
        return Vec::new();
    }
    let mut counts: Vec<usize> = members.iter().map(|member| member.count).collect();
    let middle = counts.len() / 2;
    let median = *counts.select_nth_unstable(middle).1;
    let repeated = pick(members, |member| member.count >= REPEATED * median);

    let tokens = TokenCounts::of(members);
    let foreign = pick(members, |member| tokens.is_foreign(member.message));

    let mut picked: Vec<usize> = repeated.into_iter().chain(foreign).collect();
    picked.sort_unstable();
    picked.dedup();
    picked.sort_by_key(|&index| {
        (
            std::cmp::Reverse(members[index].count),
            members[index].first,
        )
    });
    picked.truncate(MOST);
    picked.sort_by_key(|&index| members[index].first);
    picked
}

/// The messages a rule picks; none if it picks more than one in `SHARE`.
fn pick(members: &[Member<'_>], rule: impl Fn(&Member<'_>) -> bool) -> Vec<usize> {
    let most = members.len() / SHARE;
    let picked: Vec<usize> = (0..members.len())
        .filter(|&index| rule(&members[index]))
        // One more is enough to know there are too many
        .take(most + 1)
        .collect();
    if picked.len() > most {
        return Vec::new();
    }
    picked
}

/// In how many messages each token is found at each position.
///
/// Counted by hash in a table of a fixed size, not by text. Two tokens that share a slot look more
/// common than they are: a message may then not stand out, but one that is not foreign never does.
struct TokenCounts(Vec<u8>);

impl TokenCounts {
    fn of(members: &[Member<'_>]) -> TokenCounts {
        // All the messages of a cluster have the same number of tokens
        let tokens = members[0].message.split_whitespace().count();
        let slots = members
            .len()
            .saturating_mul(tokens)
            .saturating_mul(4)
            .min(MOST_SLOTS)
            .next_power_of_two();
        let mut counts = vec![0_u8; slots];
        for member in members {
            for hash in token_hashes(member.message) {
                let count = &mut counts[slot(hash, slots)];
                *count = count.saturating_add(1);
            }
        }
        TokenCounts(counts)
    }

    /// Are more than half of the message's tokens rare?
    fn is_foreign(&self, message: &str) -> bool {
        let (mut tokens, mut rare) = (0, 0);
        for hash in token_hashes(message) {
            tokens += 1;
            rare += usize::from(self.0[slot(hash, self.0.len())] <= RARE);
        }
        2 * rare > tokens
    }
}

/// The slot of a hash; the number of slots is a power of two.
fn slot(hash: u64, slots: usize) -> usize {
    // The high bits are the well mixed ones
    (hash >> 40) as usize & (slots - 1)
}

/// A hash of each token and its position. The message is read once, byte by byte: a flood has
/// hundreds of thousands of them. Tokens are split at ASCII whitespace; a message with other
/// whitespace has fewer of them here than in the tree, which changes nothing but how it is weighed.
fn token_hashes(message: &str) -> impl Iterator<Item = u64> {
    const FACTOR: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut bytes = message.bytes();
    let mut position = 0_u64;
    std::iter::from_fn(move || {
        let mut byte = bytes.find(|byte| !byte.is_ascii_whitespace())?;
        position += 1;
        let mut hash = position.wrapping_mul(FACTOR);
        loop {
            hash = (hash ^ u64::from(byte)).wrapping_mul(FACTOR);
            match bytes.next() {
                Some(next) if !next.is_ascii_whitespace() => byte = next,
                _ => return Some(hash),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The messages in order, each with its count; the first record is the index.
    fn members(messages: &[(String, usize)]) -> Vec<Member<'_>> {
        messages
            .iter()
            .enumerate()
            .map(|(first, (message, count))| Member {
                message,
                count: *count,
                first,
            })
            .collect()
    }

    /// Messages of words found nowhere else.
    fn unique(count: usize) -> Vec<(String, usize)> {
        (0..count).map(|i| (format!("a{i} b{i} c{i}"), 1)).collect()
    }

    /// Different messages made of the same ten words at each position.
    fn shuffled() -> Vec<(String, usize)> {
        (0..1_000)
            .map(|i| (format!("a{} b{} c{}", i / 100, i / 10 % 10, i % 10), 1))
            .collect()
    }

    #[test]
    fn a_repeated_message_stands_out_from_messages_seen_once() {
        let mut messages = unique(1_000);
        messages[500].1 = 2;
        assert_eq!(outliers(&members(&messages)), [500]);
        // Where everything is seen twice, twice is nothing special; four times is
        for (_, count) in &mut messages {
            *count = 2;
        }
        assert!(outliers(&members(&messages)).is_empty());
        messages[7].1 = 4;
        assert_eq!(outliers(&members(&messages)), [7]);
    }

    #[test]
    fn a_message_in_other_words_stands_out_even_if_seen_once() {
        let mut messages = shuffled();
        messages.push(("disk is full".to_owned(), 1));
        // Two of three tokens are its own; then one of three
        messages.push(("a1 queue stopped".to_owned(), 1));
        messages.push(("a1 b1 stopped".to_owned(), 1));
        assert_eq!(outliers(&members(&messages)), [1_000, 1_001]);
    }

    #[test]
    fn a_token_is_rare_only_at_its_own_position() {
        let mut messages = shuffled();
        messages.push(("c1 a1 b1".to_owned(), 1));
        assert_eq!(outliers(&members(&messages)), [1_000]);
    }

    #[test]
    fn a_rule_that_picks_the_flood_is_not_used() {
        // Every message is foreign: nothing stands out by that
        assert!(outliers(&members(&unique(1_000))).is_empty());
        // One in twenty is repeated; one more is too many
        let mut messages = unique(1_000);
        for (_, count) in &mut messages[..50] {
            *count = 3;
        }
        assert_eq!(outliers(&members(&messages)), Vec::from_iter(0..50));
        messages[50].1 = 3;
        assert!(outliers(&members(&messages)).is_empty());
        // The other rule still works
        let mut messages = shuffled();
        for (_, count) in &mut messages[..100] {
            *count = 3;
        }
        messages.push(("disk is full".to_owned(), 1));
        assert_eq!(outliers(&members(&messages)), [1_000]);
    }

    #[test]
    fn the_most_frequent_ones_are_kept_when_there_are_too_many() {
        let mut messages = unique(40_000);
        for (index, (_, count)) in messages[..1_500].iter_mut().enumerate() {
            *count = if index < 700 { 2 } else { 3 };
        }
        // The 800 seen three times, then the first 200 of those seen twice; in log order
        let expected: Vec<usize> = (0..200).chain(700..1_500).collect();
        assert_eq!(outliers(&members(&messages)), expected);
    }

    #[test]
    fn the_order_of_the_members_does_not_matter() {
        let mut messages = shuffled();
        messages[3].1 = 5;
        messages.push(("disk is full".to_owned(), 1));
        let mut members = members(&messages);
        let firsts = |members: &[Member<'_>]| -> Vec<usize> {
            (outliers(members).iter())
                .map(|&index| members[index].first)
                .collect()
        };
        let expected = firsts(&members);
        assert_eq!(expected, [3, 1_000]);
        members.reverse();
        assert_eq!(firsts(&members), expected);
    }

    #[test]
    fn a_hash_stands_for_a_token_at_its_position() {
        let hashes = |message: &str| token_hashes(message).collect::<Vec<u64>>();
        assert_eq!(hashes("disk  is\tfull "), hashes("disk is full"));
        assert_eq!(hashes(" ödeme alındı").len(), 2);
        assert!(hashes("").is_empty() && hashes("  ").is_empty());
        // Nearly every token of a flood has its own slot
        let slots: std::collections::HashSet<usize> = (0..1_000)
            .flat_map(|i| hashes(&format!("a{i} {i} a{i} {i}")))
            .map(|hash| slot(hash, 1 << 20))
            .collect();
        assert!(slots.len() > 3_950, "{}", slots.len());
    }

    #[test]
    fn a_few_messages_have_no_flood_to_stand_out_from() {
        assert!(outliers(&[]).is_empty());
        let mut messages = unique(SHARE - 1);
        messages[0].1 = 100;
        assert!(outliers(&members(&messages)).is_empty());
    }
}
