//! Which messages of an overflow cluster stand out from the flood that filled the leaf?
//!
//! A full leaf puts the messages that resemble none of its clusters into one overflow cluster
//! (`LEAF_FACTOR`). A rare error that comes in the middle of a flood of its own level ends up there
//! too, counted but not seen. Once every record has been read, the flood itself can be described,
//! and what is unlike it can be told apart. Three kinds of rows stand out:
//!
//! - a **family**: messages that share more than half of their tokens and differ in the others, as
//!   the records of one line of code do that writes a name or two into its message;
//! - a **repeated** message: seen at least `REPEATED` times as often as the median message;
//! - a **foreign** message: more than half of its tokens are found, at their position, in at most
//!   `RARE` messages.
//!
//! # Chance
//!
//! The flood is described by one number for each token: in how many messages it is found at its
//! position. If the tokens of a message had nothing to do with each other, these numbers would
//! explain everything: a set of tokens with the shares p₁, p₂, … would be found together in
//! n·p₁·p₂·… messages, more or less (a Poisson distribution). What is found together far more often
//! did not come together by chance. A row is opened only where chance alone would open at most
//! `FEW` of its kind in the whole flood; that is how a flood that shuffles a few words, and repeats
//! itself by doing so, is told from an error that comes twice.
//!
//! # How many
//!
//! A rule that picks one message in `SHARE` or fewer picks what is rare; one that picks more begins
//! to describe the flood. There is no edge between the two: from there on the rows get fewer in
//! proportion (`shown`), down to `FEW`, the ones that stand out most, at twice that share.
//!
//! What cannot be found: a message seen once whose words are as rare, or as common, as the flood's.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

/// How many times as often as the median message a repeated one is seen.
const REPEATED: usize = 2;

/// In how many messages a rare token is found at most, its own included.
const RARE: usize = 5;

/// What stands out is one in this many messages, or rarer.
const SHARE: usize = 20;

/// At most this many rows of each kind for one overflow cluster: as many as a leaf holds.
const MOST: usize = 1_000;

/// This many rows are shown of any flood. A full leaf has opened `MOST` rows of its own; these are
/// one more for every `SHARE` of them.
const FEW: usize = MOST / SHARE;

/// The slots of a table of counts, at most.
const MOST_SLOTS: usize = 1 << 22;

/// The slots for the tokens that are found more often than a byte can count, at most.
const MOST_LARGE_SLOTS: usize = 1 << 16;

/// At most this many sets of common tokens are looked at together.
const MOST_SETS: usize = 1 << 19;

/// A message is compared with this many families at most, on average.
const MOST_COMPARED: f64 = 50.0;

/// A distinct message of an overflow cluster.
#[derive(Debug, Clone, Copy)]
pub struct Member<'a> {
    pub message: &'a str,
    /// How many records have it.
    pub count: usize,
    /// The number of its first record.
    pub first: usize,
}

/// The rows that stand out: each is the index of one message, or the indexes of a family. A message
/// is in one row at most. In each kind, the rows that stand out most come first. The rows do not
/// depend on the order of `members`.
pub fn outliers(members: &[Member<'_>]) -> Vec<Vec<usize>> {
    // Too few to be a flood
    if members.len() <= FEW {
        return (0..members.len()).map(|index| vec![index]).collect();
    }
    let flood = Flood::of(members);
    // One event is one row, however often some of its messages are repeated: families come first
    let mut rows = flood.families();
    let mut taken = vec![false; members.len()];
    (rows.iter().flatten()).for_each(|&index| taken[index] = true);
    let repeated = flood.repeated(&taken);
    (repeated.iter()).for_each(|&index| taken[index] = true);
    let foreign = flood.foreign(&taken);
    rows.extend(repeated.into_iter().chain(foreign).map(|index| vec![index]));
    rows
}

/// How many rows are shown of the `found` ones a rule picks among this many messages: `MOST` at
/// most, as long as they are one in `SHARE`; from there on fewer in proportion, down to `FEW` at
/// twice as many. One more message in the log never hides more than one row.
fn shown(found: usize, members: usize) -> usize {
    let rare = most_rare(members);
    let left = (2 * rare).saturating_sub(found).min(rare);
    found.min((rare.min(MOST) * left / rare).max(FEW))
}

/// How many of the messages can be what is rare among them.
fn most_rare(members: usize) -> usize {
    (members / SHARE).max(FEW)
}

/// A token of a message at its position.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Token {
    /// How surprising it is to find it there: −ln of the share of the messages that have it.
    surprise: f64,
    /// The hash of the token and its position.
    hash: u64,
}

/// What the flood is made of.
struct Flood<'a> {
    members: &'a [Member<'a>],
    surprises: Surprises,
    /// The number of tokens: all the messages of a cluster have the same.
    length: usize,
    /// How many rare tokens each message has.
    rare: Vec<u16>,
    /// In how many messages the token at each position is rare.
    rare_at: Vec<u32>,
    /// The messages that have sets of common tokens (`common_sets`).
    alike: Vec<u32>,
    /// In how many messages each of these sets is found, by the slot of its hash. Sets that share a
    /// slot look more common than they are, never less.
    sets: Vec<u8>,
}

/// A set of common tokens, and what is known of the messages that have it.
struct Family {
    messages: usize,
    records: usize,
    /// How surprising it is to find the tokens together: the sum of their surprises.
    surprise: f64,
    /// The member with the first record, and its common token that is not in the set.
    example: usize,
    left_out: Option<u64>,
}

impl<'a> Flood<'a> {
    fn of(members: &'a [Member<'a>]) -> Flood<'a> {
        let first = members.iter().min_by_key(|member| member.first);
        let length = first.map_or(0, |member| token_hashes(member.message).count());
        let slots = slots_for(2 * members.len(), MOST_SLOTS);
        let mut flood = Flood {
            members,
            surprises: Surprises::of(members, length),
            length,
            rare: Vec::with_capacity(members.len()),
            rare_at: vec![0; length],
            alike: Vec::new(),
            sets: vec![0; slots],
        };
        let mut tokens = Vec::with_capacity(length);
        for (index, member) in members.iter().enumerate() {
            flood.read(member.message, &mut tokens);
            let mut rare = 0_u16;
            for (token, at) in tokens.iter().zip(&mut flood.rare_at) {
                let is_rare = token.surprise >= flood.surprises.rare;
                *at += u32::from(is_rare);
                rare = rare.saturating_add(is_rare.into());
            }
            flood.rare.push(rare);
            let mut sets = flood.common_sets(&tokens).peekable();
            if sets.peek().is_some() {
                flood.alike.push(index as u32);
            }
            for (set, _) in sets {
                let count = &mut flood.sets[slot(set, slots)];
                *count = count.saturating_add(1);
            }
        }
        flood
    }

    /// The tokens of a message, in order.
    fn read(&self, message: &str, tokens: &mut Vec<Token>) {
        tokens.clear();
        tokens.extend(token_hashes(message).map(|hash| Token {
            surprise: self.surprises.get(hash),
            hash,
        }));
    }

    /// The common tokens of a message but one, each with its place.
    fn common_tokens<'t>(
        &self,
        tokens: &'t [Token],
        left_out: Option<u64>,
    ) -> impl Iterator<Item = (usize, Token)> + use<'t> {
        let most = self.surprises.common;
        (tokens.iter().copied().enumerate())
            .filter(move |(_, token)| token.surprise <= most && Some(token.hash) != left_out)
    }

    /// The sets of tokens by which the family of a message is found, as a hash of the set and the
    /// token left out: its common tokens, and all of them but one. What takes the place of a name
    /// may be common too: a word of the flood is then the most common token, one of a few names the
    /// least common. Messages with the same set share more than half of their tokens. A set of all
    /// the tokens is the message itself.
    fn common_sets(&self, tokens: &[Token]) -> impl Iterator<Item = (u64, Option<u64>)> + use<'a> {
        let (mut number, mut all) = (0, 0_u64);
        let ends = [f64::INFINITY, f64::NEG_INFINITY];
        let [mut most, mut least] = ends.map(|surprise| Token { surprise, hash: 0 });
        for (_, token) in self.common_tokens(tokens, None) {
            number += 1;
            all = all.wrapping_add(token.hash);
            if token < most {
                most = token;
            }
            if token > least {
                least = token;
            }
        }
        let set = (2 * number > self.length && number < self.length).then_some((all, None));
        let without = (2 * number > self.length + 2)
            .then(|| [most, least].map(|token| (all.wrapping_sub(token.hash), Some(token.hash))));
        set.into_iter().chain(without.into_iter().flatten())
    }

    /// The families, those that explain most of the log first. A message belongs to the first one
    /// whose tokens it has, all of them.
    fn families(&self) -> Vec<Vec<usize>> {
        let found = self.sets_not_by_chance();
        let most = shown(found.len(), self.members.len());
        // The tokens of each, with their places; it is looked up by the least common one
        let mut patterns: Vec<Vec<(usize, u64)>> = Vec::new();
        let mut by_token: Vec<(u64, usize)> = Vec::new();
        let mut tokens = Vec::with_capacity(self.length);
        let mut compared = 0.0;
        for family in found.iter().take(2 * MOST) {
            self.read(self.members[family.example].message, &mut tokens);
            let set = || self.common_tokens(&tokens, family.left_out);
            let least = (set().map(|(_, token)| token))
                .reduce(|least, token| if token > least { token } else { least })
                .expect("more than half of the tokens");
            compared += (-least.surprise).exp();
            if compared > MOST_COMPARED {
                break;
            }
            by_token.push((least.hash, patterns.len()));
            patterns.push(set().map(|(at, token)| (at, token.hash)).collect());
        }
        if by_token.is_empty() {
            return Vec::new();
        }
        by_token.sort_unstable();
        const MARKS: usize = 1 << 16;
        let mut marked = vec![false; MARKS];
        (by_token.iter()).for_each(|&(hash, _)| marked[slot(hash, MARKS)] = true);

        let mut rows = vec![Vec::new(); patterns.len()];
        let mut hashes = Vec::with_capacity(self.length);
        for (index, member) in self.members.iter().enumerate() {
            hashes.clear();
            hashes.extend(token_hashes(member.message));
            let has = |&(at, hash): &(usize, u64)| hashes.get(at) == Some(&hash);
            let family = (hashes.iter())
                .filter(|&&hash| marked[slot(hash, MARKS)])
                .flat_map(|&hash| {
                    let start = by_token.partition_point(|&(token, _)| token < hash);
                    let families = by_token[start..].iter();
                    families.take_while(move |&&(token, _)| token == hash)
                })
                .map(|&(_, no)| no)
                .filter(|&no| patterns[no].iter().all(has))
                .min();
            if let Some(no) = family {
                rows[no].push(index);
            }
        }
        rows.retain(|row| row.len() > 1);
        rows.truncate(most);
        for row in &mut rows {
            row.sort_unstable_by_key(|&index| self.members[index].first);
        }
        rows
    }

    /// The sets of common tokens found together more often than chance explains, those that explain
    /// most of the log first.
    fn sets_not_by_chance(&self) -> Vec<Family> {
        let messages = self.members.len();
        // What a set must be, by the number of its messages
        let needed: Vec<f64> = (0..=u8::MAX.into())
            .map(|count| least_surprise(messages, count))
            .collect();
        let mut families: HashMap<u64, Family> = HashMap::new();
        // If there are too many, only the sets whose hash begins with this many zeros are looked at:
        // of those, every message
        let mut zeros = 0;
        let mut tokens = Vec::with_capacity(self.length);
        for index in self.alike.iter().map(|&index| index as usize) {
            let Member {
                message,
                count,
                first,
            } = self.members[index];
            self.read(message, &mut tokens);
            for (set, left_out) in self.common_sets(&tokens) {
                let at_most = self.sets[slot(set, self.sets.len())];
                if at_most < 2 || set.leading_zeros() < zeros {
                    continue;
                }
                let common = self.common_tokens(&tokens, left_out);
                let surprise = common.map(|(_, token)| token.surprise).sum();
                if at_most < u8::MAX && surprise < needed[usize::from(at_most)] {
                    continue;
                }
                let family = families.entry(set).or_insert(Family {
                    messages: 0,
                    records: 0,
                    surprise,
                    example: index,
                    left_out,
                });
                family.messages += 1;
                family.records += count;
                if first < self.members[family.example].first {
                    (family.example, family.left_out) = (index, left_out);
                }
            }
            while families.len() > MOST_SETS {
                zeros += 1;
                families.retain(|set, _| set.leading_zeros() >= zeros);
            }
        }
        let mut found: Vec<(u64, Family)> = (families.into_iter())
            .filter(|(_, family)| family.surprise >= least_surprise(messages, family.messages))
            .collect();
        let explained = |family: &Family| (family.records - 1) as f64 * family.surprise;
        found.sort_unstable_by(|(set, a), (other, b)| {
            let first = |family: &Family| self.members[family.example].first;
            (explained(b).total_cmp(&explained(a)))
                .then(first(a).cmp(&first(b)))
                .then(a.left_out.is_some().cmp(&b.left_out.is_some()))
                .then(set.cmp(other))
        });
        // With and without one of its tokens, it is the same family
        let mut examples = HashSet::new();
        found.retain(|(_, family)| examples.insert(family.example));
        found.into_iter().map(|(_, family)| family).collect()
    }

    /// The messages seen more often than the others.
    fn repeated(&self, taken: &[bool]) -> Vec<usize> {
        let mut counts: Vec<usize> = self.members.iter().map(|member| member.count).collect();
        let records = counts.iter().sum();
        let middle = counts.len() / 2;
        let median = *counts.select_nth_unstable(middle).1;
        let surprise = |message| -> f64 {
            let hashes = token_hashes(message);
            hashes.map(|hash| self.surprises.get(hash)).sum()
        };
        let picked = (0..self.members.len()).filter(|&index| {
            let Member { message, count, .. } = self.members[index];
            !taken[index]
                && count >= REPEATED * median
                && surprise(message) >= least_surprise(records, count)
        });
        self.best(picked.collect(), |_| 0)
    }

    /// The messages in words of their own.
    fn foreign(&self, taken: &[bool]) -> Vec<usize> {
        let messages = self.members.len();
        let rare = |index: usize| usize::from(self.rare[index]);
        let left = || (0..messages).filter(|&index| !taken[index]);
        // How many messages have at least this many rare tokens
        let mut found = vec![0; self.length + 1];
        left().for_each(|index| found[rare(index)] += 1);
        for number in (1..found.len()).rev() {
            found[number - 1] += found[number];
        }
        let half = self.length / 2 + 1;
        // Where many tokens of the flood itself are rare, many messages have more than half of them
        // by chance: then only those that have more rare tokens than chance gives are foreign
        let shares = (self.rare_at.iter()).map(|&rare| f64::from(rare) / messages as f64);
        let by_chance = at_least(shares);
        let least = (half..=self.length)
            .find(|&least| {
                messages as f64 * by_chance[least] <= (found[least] / SHARE).max(FEW) as f64
            })
            // All that chance gives, as long as they are few
            .or((found.get(half)).and_then(|&all| (all <= most_rare(messages)).then_some(half)));
        let Some(least) = least else {
            return Vec::new();
        };
        let picked = left().filter(|&index| rare(index) >= least);
        self.best(picked.collect(), rare)
    }

    /// As many of the messages a rule picks as are shown: by `rank`, then those with the most
    /// records, then the first ones.
    fn best(&self, mut picked: Vec<usize>, rank: impl Fn(usize) -> usize) -> Vec<usize> {
        let key = |&index: &usize| {
            let Member { count, first, .. } = self.members[index];
            (Reverse(rank(index)), Reverse(count), first)
        };
        let most = shown(picked.len(), self.members.len());
        if most < picked.len() {
            picked.select_nth_unstable_by_key(most, key);
            picked.truncate(most);
        }
        picked.sort_unstable_by_key(key);
        picked
    }
}

/// How surprising must it be to find some tokens together, so that chance does not explain finding
/// them `count` times in `draws`?
///
/// With the mean μ = draws · e^−surprise, chance finds them k more times, once one is given, with a
/// probability of at most (e·μ/k)^k: the Chernoff bound of the Poisson distribution, without its
/// factor e^−μ. The answer makes that `FEW / draws`: chance alone then opens `FEW` rows in the whole
/// flood, at most. However large the flood, they must be found e times as often as by chance.
fn least_surprise(draws: usize, count: usize) -> f64 {
    let (draws, others) = (draws as f64, count as f64 - 1.0);
    if others < 1.0 {
        return f64::INFINITY;
    }
    draws.ln() + 1.0 - others.ln() + (draws / FEW as f64).ln() / others
}

/// For each number k: how likely are at least k of these independent events? The distribution of
/// their number is built event by event.
fn at_least(shares: impl ExactSizeIterator<Item = f64>) -> Vec<f64> {
    let mut exactly = vec![0.0; shares.len() + 1];
    exactly[0] = 1.0;
    for (before, share) in shares.enumerate() {
        let mut one_less = 0.0;
        for exactly in &mut exactly[..=before + 1] {
            let same = *exactly;
            *exactly = same * (1.0 - share) + one_less * share;
            one_less = same;
        }
    }
    for number in (1..exactly.len()).rev() {
        exactly[number - 1] += exactly[number];
    }
    exactly
}

/// How surprising each token is at each position (`Token::surprise`).
///
/// The tokens are counted by hash in tables of a fixed size, not by text. Tokens that share a slot
/// look more common than they are, never less: a message may then not stand out, but one that is
/// not foreign never does. The few tokens a byte cannot count go on in a second table.
struct Surprises {
    counts: Vec<u8>,
    /// By the count in the first table.
    small: Vec<f64>,
    /// By the slot in the second table, if the first is full.
    large: Vec<f64>,
    /// The least surprise of a rare token.
    rare: f64,
    /// The most surprise of a common one. It is found in two messages, as long as the tables have
    /// room: a token of a single message seldom shares its slot.
    common: f64,
}

impl Surprises {
    fn of(members: &[Member<'_>], length: usize) -> Surprises {
        const FULL: usize = u8::MAX as usize;
        let tokens = members.len().saturating_mul(length);
        let slots = slots_for(tokens, MOST_SLOTS);
        let large_slots = slots_for(tokens / FULL, MOST_LARGE_SLOTS);
        let mut counts = vec![0_u8; slots];
        let mut more = vec![0_usize; large_slots];
        for member in members {
            for hash in token_hashes(member.message) {
                let count = &mut counts[slot(hash, slots)];
                if usize::from(*count) < FULL {
                    *count += 1;
                } else {
                    more[large_slot(hash, large_slots)] += 1;
                }
            }
        }
        let surprise = |count: usize| (members.len() as f64 / count as f64).ln().max(0.0);
        let small: Vec<f64> = (0..=FULL).map(surprise).collect();
        // The slot of a token of one message is like any other slot: how many are in it already?
        // In seven of ten, no more than this
        let others = *counts.clone().select_nth_unstable(slots / 10 * 7).1;
        Surprises {
            large: more.into_iter().map(|more| surprise(FULL + more)).collect(),
            rare: small[RARE],
            common: small[(usize::from(others) + 2).min(FULL)],
            small,
            counts,
        }
    }

    fn get(&self, hash: u64) -> f64 {
        match self.counts[slot(hash, self.counts.len())] {
            u8::MAX => self.large[large_slot(hash, self.large.len())],
            count => self.small[usize::from(count)],
        }
    }
}

/// The slots of a table for this many different hashes: a power of two, so that few of them share
/// one, as long as `most` are enough.
fn slots_for(hashes: usize, most: usize) -> usize {
    hashes.saturating_mul(4).min(most).next_power_of_two()
}

/// The slot of a hash; the number of slots is a power of two.
fn slot(hash: u64, slots: usize) -> usize {
    (hash >> 40) as usize & (slots - 1)
}

/// The slot in the second table, by other bits.
fn large_slot(hash: u64, slots: usize) -> usize {
    (hash >> 20) as usize & (slots - 1)
}

/// A hash of each token and its position, read eight bytes at a time: a flood has millions of them.
/// Tokens are split at every byte up to the space. A message with other white space has fewer of
/// them here than in the tree, one with control characters more; that changes nothing but how it is
/// weighed.
fn token_hashes(message: &str) -> impl Iterator<Item = u64> {
    const FACTOR: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut rest = message.as_bytes();
    let mut position = 0_u64;
    std::iter::from_fn(move || {
        while *rest.first()? <= b' ' {
            rest = &rest[1..];
        }
        position = position.wrapping_add(FACTOR);
        let mut hash = position;
        loop {
            let (bytes, length) = token_start(rest);
            rest = &rest[length..];
            hash = (hash ^ bytes).wrapping_mul(FACTOR);
            hash ^= hash >> 32;
            if length < 8 {
                hash = hash.wrapping_mul(0xd6e8_feb8_6659_fd93);
                return Some(hash ^ (hash >> 32));
            }
        }
    })
}

/// The first bytes of a token, eight at most, as one number, and how many they are.
fn token_start(text: &[u8]) -> (u64, usize) {
    const EACH: u64 = 0x0101_0101_0101_0101;
    let word = match text.first_chunk() {
        Some(eight) => u64::from_le_bytes(*eight),
        // Zeros after the end
        None => (text.iter().rev()).fold(0, |word, &byte| (word << 8) | u64::from(byte)),
    };
    // The high bit of every byte up to the space. Above the first of them others may be marked too
    let ends = word.wrapping_sub(EACH * 0x21) & !word & (EACH * 0x80);
    let length = ends.trailing_zeros() / 8;
    let bytes = word
        & 1_u64
            .checked_shl(8 * length)
            .map_or(u64::MAX, |end| end - 1);
    (bytes, length as usize)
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

    fn rows(messages: &[(String, usize)]) -> Vec<Vec<usize>> {
        outliers(&members(messages))
    }

    /// Rows of one message each.
    fn alone(messages: impl IntoIterator<Item = usize>) -> Vec<Vec<usize>> {
        messages.into_iter().map(|index| vec![index]).collect()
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

    /// The same numbers in every run (xorshift).
    struct Random(u64);

    impl Random {
        fn below(&mut self, end: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 20) as usize % end
        }
    }

    /// Records of five words drawn from `words` words at each position, counted by message.
    fn drawn(records: usize, words: usize, random: &mut Random) -> Vec<(String, usize)> {
        let mut messages: Vec<(String, usize)> = Vec::new();
        let mut known = HashMap::new();
        for _ in 0..records {
            let message = ["a", "b", "c", "d", "e"]
                .map(|word| format!("{word}{}", random.below(words)))
                .join(" ");
            let index = *known.entry(message.clone()).or_insert(messages.len());
            match messages.get_mut(index) {
                Some((_, count)) => *count += 1,
                None => messages.push((message, 1)),
            }
        }
        messages
    }

    #[test]
    fn a_repeated_message_stands_out_from_messages_seen_once() {
        let mut messages = unique(1_000);
        messages[500].1 = 2;
        assert_eq!(rows(&messages), [[500]]);
        // Where everything is seen twice, twice is nothing special; four times is
        for (_, count) in &mut messages {
            *count = 2;
        }
        assert!(rows(&messages).is_empty());
        messages[7].1 = 4;
        assert_eq!(rows(&messages), [[7]]);
    }

    #[test]
    fn a_message_in_other_words_stands_out_even_if_seen_once() {
        let mut messages = shuffled();
        messages.push(("a1 queue stopped".to_owned(), 1));
        messages.push(("disk is full".to_owned(), 1));
        // Two of three tokens are its own, then all three; one is not enough
        messages.push(("a1 b1 stopped".to_owned(), 1));
        assert_eq!(rows(&messages), [[1_001], [1_000]]);
    }

    #[test]
    fn a_token_is_rare_only_at_its_own_position() {
        let mut messages = shuffled();
        messages.push(("c1 a1 b1".to_owned(), 1));
        assert_eq!(rows(&messages), [[1_000]]);
    }

    #[test]
    fn messages_that_share_most_of_their_words_are_one_row() {
        let unlike = (0..2_000).map(|i| (format!("a{i} b{i} c{i} d{i} e{i}"), 1));
        for mut messages in [unlike.collect(), drawn(2_000, 30, &mut Random(7))] {
            let start = messages.len();
            // One family has a word of the flood in place of a name
            messages.extend((0..3).map(|i| (format!("a{i} worker stopped by itself"), 1)));
            messages.extend((3..10).map(|i| (format!("payment of u{i} was declined"), 1)));
            let row = |from: usize, to: usize| Vec::from_iter(start + from..start + to);
            let events = |messages: &[(String, usize)]| -> Vec<Vec<usize>> {
                let (events, by_chance): (Vec<_>, Vec<_>) =
                    (rows(messages).into_iter()).partition(|row| row[0] >= start);
                assert!(by_chance.len() <= 5, "{by_chance:?}");
                events
            };
            assert_eq!(events(&messages), [row(3, 10), row(0, 3)]);
            // However often one of them is repeated, it is one event and one row; so are two
            messages[start].1 = 30;
            messages[start + 2].1 = 2;
            messages.truncate(start + 5);
            assert_eq!(events(&messages), [row(0, 3), row(3, 5)]);
        }
    }

    #[test]
    fn a_family_has_all_the_messages_with_its_words() {
        let words = ["a", "b", "c", "d", "e", "f", "g", "h"];
        let unlike = |i: usize| (words.map(|word| format!("{word}{i}")).join(" "), 1);
        let mut messages: Vec<(String, usize)> = (0..1_000).map(unlike).collect();
        // Half of them have one more word in common
        messages.extend((0..40).map(|i| {
            let node = if i % 2 == 0 { 7 } else { i };
            let message = format!("order o{i} on node{node} failed with e{i} again");
            (message, 1)
        }));
        assert_eq!(rows(&messages), [Vec::from_iter(1_000..1_040)]);
    }

    #[test]
    fn what_chance_explains_does_not_stand_out() {
        // A flood of a few words repeats itself, and shares most of its words with itself
        for seed in 1..=20 {
            let mut messages = drawn(20_000, 12, &mut Random(seed));
            let repeated = (messages.iter()).filter(|(_, count)| *count > 1).count();
            assert!(repeated > 500, "{repeated}");
            let by_chance = rows(&messages);
            assert!(by_chance.len() <= 5, "{by_chance:?}");
            // Its words, but far more often than chance has it
            let index = messages.iter().position(|(_, count)| *count == 1).unwrap();
            messages[index].1 = 12;
            assert_eq!(rows(&messages).first(), Some(&vec![index]));
        }
    }

    #[test]
    fn one_more_message_never_hides_the_others() {
        // The rule used to pick five repeated ones among a hundred messages, but none of six
        for repeated in 0..=100 {
            let mut messages = unique(100);
            for (_, count) in &mut messages[..repeated] {
                *count = 5;
            }
            // Where the median message is repeated too, that is the flood
            let expected = if repeated < 50 { repeated } else { 0 };
            assert_eq!(rows(&messages), alone(0..expected), "{repeated}");
        }
        for members in [
            51, 100, 999, 1_000, 1_020, 19_980, 20_000, 40_000, 1_000_000,
        ] {
            for found in 0..members.min(70_000) {
                let rows = shown(found, members);
                assert!(rows <= found.min(MOST) && rows >= found.min(FEW));
                assert!(found * SHARE > members || rows == found.min(MOST));
                assert!(shown(found + 1, members + 1) + 1 >= rows);
                assert!(shown(found, members + 1) >= rows);
                // Only the share counts, not the size of the flood
                assert!(members < 40_000 || shown(3 * members / 40, members) == MOST / 2);
            }
        }
    }

    #[test]
    fn a_rule_that_picks_the_flood_opens_a_few_rows_at_most() {
        // Every message is foreign: nothing stands out by that
        assert!(rows(&unique(1_000)).is_empty());
        // One in three is repeated: those that are repeated most are shown
        let mut messages = unique(3_000);
        for (index, (_, count)) in messages[..1_000].iter_mut().enumerate() {
            *count = 2 + index / 100;
        }
        assert_eq!(rows(&messages), alone(900..950));
        // The other rule still works
        let mut messages = drawn(3_000, 40, &mut Random(9));
        for (_, count) in &mut messages[..1_000] {
            *count = 30;
        }
        messages.push(("the disk is almost full".to_owned(), 1));
        let mut rows = rows(&messages);
        rows.retain(|row| row.len() == 1);
        assert_eq!(rows, alone((0..50).chain([messages.len() - 1])));
    }

    #[test]
    fn the_most_frequent_ones_are_kept_when_there_are_too_many() {
        let mut messages = unique(40_000);
        for (index, (_, count)) in messages[..1_500].iter_mut().enumerate() {
            *count = if index < 700 { 2 } else { 3 };
        }
        // The 800 seen three times, then the first 200 of those seen twice
        assert_eq!(rows(&messages), alone((700..1_500).chain(0..200)));
    }

    #[test]
    fn the_order_of_the_members_does_not_matter() {
        let mut random = Random(3);
        let mut messages = drawn(3_000, 25, &mut random);
        messages[3].1 = 9;
        messages.push(("the disk is almost full".to_owned(), 1));
        messages.extend((0..5).map(|i| (format!("payment of u{i} was declined"), 1)));
        let mut members = members(&messages);
        let firsts = |members: &[Member<'_>]| -> Vec<Vec<usize>> {
            let first = |index: usize| members[index].first;
            let rows = outliers(members).into_iter();
            rows.map(|row| row.into_iter().map(first).collect())
                .collect()
        };
        let expected = firsts(&members);
        let start = messages.len() - 5;
        assert_eq!(expected[0], Vec::from_iter(start..start + 5));
        assert!(expected.contains(&vec![3]) && expected.contains(&vec![start - 1]));
        for _ in 0..5 {
            for index in (1..members.len()).rev() {
                members.swap(index, random.below(index + 1));
            }
            assert_eq!(firsts(&members), expected);
        }
    }

    #[test]
    fn a_few_messages_have_no_flood_to_stand_out_from() {
        assert!(outliers(&[]).is_empty());
        assert_eq!(rows(&unique(FEW)), alone(0..FEW));
        assert!(rows(&unique(FEW + 1)).is_empty());
        // Messages without a token
        let empty: Vec<(String, usize)> = (1..=FEW + 1).map(|i| ("\u{1}".repeat(i), 1)).collect();
        assert!(rows(&empty).is_empty());
    }

    #[test]
    fn the_distribution_is_the_sum_over_all_outcomes() {
        let shares = [0.0, 1.0, 0.5, 0.01, 0.3, 0.999, 0.2, 0.65];
        let mut expected = vec![0.0; shares.len() + 1];
        for outcome in 0..1_u32 << shares.len() {
            let happened = |event: usize| outcome >> event & 1 == 1;
            let likely: f64 = (shares.iter().enumerate())
                .map(|(event, share)| if happened(event) { *share } else { 1.0 - share })
                .product();
            for at_least in &mut expected[..=outcome.count_ones() as usize] {
                *at_least += likely;
            }
        }
        let found = at_least(shares.into_iter());
        for (found, expected) in found.iter().zip(&expected) {
            assert!((found - expected).abs() < 1e-12, "{found} {expected}");
        }
        assert_eq!(at_least([].into_iter()), [1.0]);
    }

    #[test]
    fn chance_reaches_the_least_surprise_seldom_enough() {
        for draws in [60_usize, 1_000, 50_000, 1_000_000] {
            for count in [2, 3, 4, 6, 11, 31, 51] {
                // The others that have the tokens too: at least count − 1 of draws − 1
                let share = (-least_surprise(draws, count)).exp();
                let mut exactly = (1.0 - share).powi(draws as i32 - 1);
                let mut fewer = exactly;
                for others in 1..count - 1 {
                    let odds = share / (1.0 - share);
                    exactly *= (draws - others) as f64 / others as f64 * odds;
                    fewer += exactly;
                }
                let enough = 1.0 - fewer;
                assert!(
                    enough <= FEW as f64 / draws as f64,
                    "{draws} {count} {enough}"
                );
            }
        }
        assert_eq!(least_surprise(1_000, 1), f64::INFINITY);
    }

    #[test]
    fn a_token_never_looks_rarer_than_it_is() {
        let mut messages = drawn(30_000, 90, &mut Random(5));
        // One token in every message, one in more than a byte can count, many in one
        (messages.iter_mut().enumerate()).for_each(|(i, (message, _))| {
            message.push_str(&format!(
                " always {} {i}",
                if i % 9 == 0 { "often" } else { "x" }
            ));
        });
        let members = members(&messages);
        let surprises = Surprises::of(&members, 8);
        let mut counts: HashMap<u64, usize> = HashMap::new();
        let hashes = || (members.iter()).flat_map(|member| token_hashes(member.message));
        hashes().for_each(|hash| *counts.entry(hash).or_default() += 1);
        let mut exact = 0;
        for (&hash, &count) in &counts {
            let surprise = (members.len() as f64 / count as f64).ln();
            let found = surprises.get(hash);
            assert!(found <= surprise + 1e-9, "{count}: {found} {surprise}");
            exact += usize::from((found - surprise).abs() < 1e-9);
        }
        // Most tokens have a slot of their own
        assert!(exact * 5 > counts.len() * 4, "{exact} of {}", counts.len());
    }

    #[test]
    fn a_hash_stands_for_a_token_at_its_position() {
        let hashes = |message: &str| token_hashes(message).collect::<Vec<u64>>();
        assert_eq!(hashes("disk  is\tfull "), hashes("disk is full"));
        assert_eq!(hashes(" ödeme alındı").len(), 2);
        assert!(hashes("").is_empty() && hashes("  ").is_empty());
        // What comes after a token does not change its hash, however long it is
        let mut all = HashSet::new();
        for length in 1..=40 {
            for letter in ["a", "~", "ş", "\u{7f}", "😀"] {
                let token = letter.repeat(length);
                let [hash] = hashes(&token)[..] else {
                    panic!("{token} is one token");
                };
                assert!(all.insert(hash), "{token}");
                for rest in [
                    "",
                    " ",
                    "\n",
                    "\t\t",
                    " b",
                    "\u{1}bcdefghijk",
                    " ş",
                    "\u{0}a",
                ] {
                    let message = format!("{token}{rest}");
                    assert_eq!(hashes(&message)[0], hash, "{message:?}");
                    let second = hashes(&format!("x {message}"))[1];
                    assert_ne!(second, hash, "{message:?}");
                }
            }
        }
        // Nearly every token of a flood has its own slot
        let slots: HashSet<usize> = (0..1_000)
            .flat_map(|i| hashes(&format!("a{i} {i} a{i} {i}")))
            .map(|hash| slot(hash, 1 << 20))
            .collect();
        assert!(slots.len() > 3_950, "{}", slots.len());
    }

    /// Rows of random floods with random events in them: what holds for every one of them.
    #[test]
    fn a_row_is_one_event_whatever_the_flood() {
        let mut random = Random(11);
        let mut families = 0;
        for _ in 0..60 {
            let (records, words) = (60 + random.below(4_000), 2 + random.below(3_000));
            let mut messages = drawn(records, words, &mut random);
            for event in 0..random.below(12) {
                for name in 0..1 + random.below(9) {
                    let token = |at: usize| format!("event{event}-{at}");
                    let mut tokens: Vec<String> = (0..5).map(token).collect();
                    tokens[event % 5] = format!("name{name}");
                    messages.push((tokens.join(" "), 1 + random.below(3)));
                }
            }
            let found = rows(&messages);
            let mut taken = HashSet::new();
            for row in &found {
                assert!(row.iter().all(|&index| taken.insert(index)), "in one row");
                assert!(row.is_sorted(), "by first record");
                let tokens: Vec<Vec<&str>> = (row.iter())
                    .map(|&index| messages[index].0.split(' ').collect())
                    .collect();
                let shared = (0..5).filter(|&at| tokens.iter().all(|t| t[at] == tokens[0][at]));
                assert!(shared.count() >= 3, "more than half of the tokens");
                families += usize::from(row.len() > 1);
            }
            let alone = found.iter().filter(|row| row.len() == 1).count();
            assert!(found.len() - alone <= MOST && alone <= 2 * MOST);
        }
        assert!(families > 100, "{families}");
    }
}
