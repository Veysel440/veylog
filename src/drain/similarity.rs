//! Comparing a message with a cluster's pattern position by position.

use std::collections::BinaryHeap;

use super::Settings;
use super::cluster::{Cluster, WILDCARD_SPAN};
use super::shape::{Shape, command_name, has_digit, has_word, http_method, name_in, shape_of};
use super::tree::{Marks, Position, token_mark};

/// The result of comparing a pattern and a message position by position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Comparison {
    /// The positions that are the same in the pattern and in the message. Wildcard positions do
    /// not count as equal; this is how the similarity in the paper (simSeq) is defined.
    pub(super) equal: usize,
    /// The wildcard positions in the pattern.
    pub(super) wildcards: usize,
    /// The positions that differ (or are a wildcard in the pattern) and are most likely variable:
    /// both sides have a digit (for a wildcard, the message's side), both sides have the same
    /// code-like shape (for a wildcard, the message's side is code-like), or the position is
    /// variable in the leaf.
    pub(super) variable_diffs: usize,
    /// The variable differences that are variable because of digits.
    pub(super) digit_diffs: usize,
    /// The other differences at a position that is variable in the leaf.
    pub(super) learned_diffs: usize,
    /// Is one of the equal positions a word, not only a masked value or punctuation
    /// (`shape::has_word`)?
    pub(super) word: bool,
}

/// Compares the cluster's pattern with the message position by position. `positions`: the
/// positions of the leaf; empty when the flexible threshold is off.
///
/// A wildcard says that the pattern has seen different values at that position; whether those
/// values had digits or were code-like is not known. If the token facing the wildcard has a
/// digit, the difference counts as a digit difference; if the token has a code-like shape, as a
/// code-like one. `shapes`: the shapes of the message's tokens, found as needed; `message_digits`:
/// which of the message's tokens have a digit (`digit_bits`).
///
/// The text of a pattern token is read only when it is needed. Tokens of different lengths are
/// not equal, and the length is known from the token's place (`Cluster::spans`); so the text is
/// read to see whether the two tokens are equal only when their lengths are. A differing token's
/// text is read only when the message's token has a digit or a code-like shape, to see whether
/// the pattern's has one too.
///
/// `None` when the comparison was given up early: the cluster can no longer pass the threshold,
/// can no longer reach `best_equal`, the number of equal positions of the best cluster found so
/// far (`may_pass`), or has another HTTP method or another command at the same position. Such a
/// cluster would not be chosen anyway; the result of a comparison that is carried to the end is the
/// same as without early rejection.
pub(super) fn compare(
    settings: &Settings,
    cluster: &Cluster,
    tokens: &[&str],
    positions: &[Position],
    shapes: &mut Shapes<'_>,
    message_digits: u64,
    best_equal: Option<usize>,
) -> Option<Comparison> {
    let mut result = Comparison {
        equal: 0,
        wildcards: 0,
        variable_diffs: 0,
        digit_diffs: 0,
        learned_diffs: 0,
        word: false,
    };
    let len = tokens.len();
    for (i, (&span, &t)) in cluster.spans().iter().zip(tokens).enumerate() {
        let (digits, code) = if span == WILDCARD_SPAN {
            result.wildcards += 1;
            // Only options become a wildcard there
            if settings.flexible_threshold && other_command(tokens, i, "") {
                return None;
            }
            (
                has_digit_at(message_digits, i, t),
                shapes.shape(i).is_code(),
            )
        } else {
            let p = ((span.1 - span.0) as usize == t.len()).then(|| cluster.token_text(span));
            if p == Some(t) {
                result.equal += 1;
                result.word = result.word || has_word(t);
                continue;
            }
            // `GET` and `POST` are different events, not two values of a variable
            if settings.flexible_threshold
                && let Some(method) = http_method(t)
                && http_method(cluster.token_text(span)).is_some_and(|other| other != method)
            {
                return None;
            }
            if settings.flexible_threshold
                && other_command(tokens, i, name_in(cluster.token_text(span)))
            {
                return None;
            }
            // Do the two different tokens have the same code-like shape? `ORDER_CREATED` and
            // `ORDER_FAILED` yes; `received` and `rejected` (ordinary words) and `ORDER_FAILED`
            // and `ready` no. Do both have a digit? The message's side is looked at first: if
            // its token has no digit and is not code-like (most of the time), the pattern's is
            // not looked at.
            let shape_t = shapes.shape(i);
            let digit_t = has_digit_at(message_digits, i, t);
            if digit_t || shape_t.is_code() {
                let p = p.unwrap_or_else(|| cluster.token_text(span));
                (
                    digit_t && has_digit(p),
                    shape_t.is_code() && shape_of(p, shapes.json_objects) == shape_t,
                )
            } else {
                (false, false)
            }
        };
        let learned = positions.get(i).is_some_and(Position::is_variable);
        if digits {
            result.digit_diffs += 1;
        } else if learned {
            result.learned_diffs += 1;
        }
        if digits || code || learned {
            result.variable_diffs += 1;
        }
        // This position was not equal: the best the comparison can still end with got worse
        let remaining = len - (i + 1);
        if best_equal.is_some_and(|best| result.equal + remaining < best)
            || !may_pass(
                settings,
                result.equal,
                result.variable_diffs,
                remaining,
                len,
            )
        {
            return None;
        }
    }
    Some(result)
}

/// Is token `i` of the message another command (`shape::command_name`) than the pattern's, `name`?
fn other_command(tokens: &[&str], i: usize, name: &str) -> bool {
    command_name(tokens, i).is_some_and(|command| command != name)
}

/// Does the compared cluster pass the threshold? `len`: the number of tokens of the message
/// (n).
pub(super) fn passes_threshold(settings: &Settings, result: &Comparison, len: usize) -> bool {
    let threshold = settings.similarity_threshold;
    let n = len as f64;
    let similarity = result.equal as f64 / n;
    if !settings.flexible_threshold {
        return similarity >= threshold;
    }
    // Variable differences are most likely variables; the threshold relaxes by their share:
    // threshold × (n − variable differences) / n
    let relaxed = threshold * (n - result.variable_diffs as f64) / n;
    // What the messages have in common must be a word: `onExtend <NUM>` and `onStandUp <NUM>`
    // share a masked value, and that says nothing about the event. Without a common word a merge
    // only happens if every difference has a digit on both sides, or if the position is known to
    // be variable in the leaf and at least the masked values are the same. With a threshold of 0
    // everything merges, as in classic Drain.
    let explained = result.equal + result.digit_diffs + result.learned_diffs == len;
    let foothold = result.word
        || (result.equal > 0 && explained)
        || result.digit_diffs == len
        || threshold <= 0.0;
    similarity >= relaxed && foothold
}

/// Can a comparison that has `equal` equal positions and `variable_diffs` variable differences
/// so far, with `remaining` positions still to look at, still pass the threshold
/// (`passes_threshold`)? `false` only when it certainly cannot.
///
/// Let e and v be the equal positions and the variable differences among the remaining r
/// positions; a position is one or the other or neither, so e + v ≤ r. The comparison passes
/// only if equal + e ≥ t·(n − variable_diffs − v), that is equal + e + t·v ≥ t·(n − variable_diffs).
/// With 0 ≤ t ≤ 1, e + t·v ≤ e + v ≤ r, so passing needs equal + r ≥ t·(n − variable_diffs): the
/// bound checked here. (Without the flexible threshold, v plays no part: equal + r ≥ t·n.) The
/// foothold condition of `passes_threshold` only rejects more, never less, so it does not matter
/// here. The bound is not valid for t > 1 (every remaining position counting as variable would
/// then be the best case), so above 1, which the command line does not allow, and for NaN there
/// is no early rejection.
///
/// Floating point: `passes_threshold` and this function round differently, but the quantities
/// are ratios of small integers and every rounding error is below 1e-12, while `MARGIN` is 1e-9.
/// If the exact comparison passes, the exact bound holds, and the rounded bound is off by far
/// less than the margin; so a comparison that passes is never rejected early. The margin can only
/// let a comparison through that would fail at the end, where `passes_threshold` rejects it.
pub(super) fn may_pass(
    settings: &Settings,
    equal: usize,
    variable_diffs: usize,
    remaining: usize,
    len: usize,
) -> bool {
    const MARGIN: f64 = 1e-9;
    let t = settings.similarity_threshold;
    // Above 1 or NaN: no early rejection
    if t > 1.0 || t.is_nan() {
        return true;
    }
    let n = len as f64;
    let best_similarity = (equal + remaining) as f64 / n;
    let relaxed = if settings.flexible_threshold {
        t * (n - variable_diffs as f64) / n
    } else {
        t
    };
    best_similarity + MARGIN >= relaxed
}

/// A cluster of a leaf worth comparing with the message (`Probe::candidates`). The greatest is the
/// most promising: the one with the most equal positions, then with the most wildcards, then the
/// one opened first.
///
/// One number, so that putting many in order is cheap; from the top: `most_equal` (16 bits),
/// `most_wildcards` (16 bits) and the row counted backwards (32 bits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Candidate(u64);

impl Candidate {
    pub(super) fn new(row: usize, most_equal: u16, most_wildcards: u16) -> Candidate {
        // A leaf has far fewer clusters than 2³² (`LEAF_FACTOR`)
        let row = u32::MAX - row as u32;
        Candidate(u64::from(most_equal) << 48 | u64::from(most_wildcards) << 32 | u64::from(row))
    }

    /// Its place in `Node::cluster_ids`.
    pub(super) fn row(self) -> usize {
        (u32::MAX - self.0 as u32) as usize
    }

    /// At most this many positions are equal.
    pub(super) fn most_equal(self) -> usize {
        (self.0 >> 48) as usize
    }

    /// The number of wildcards in the pattern.
    pub(super) fn most_wildcards(self) -> usize {
        (self.0 >> 32) as u16 as usize
    }
}

/// A message prepared to be told apart from many clusters quickly: for each token its mark
/// (`token_mark`), and whether a difference at that position would count as variable.
pub(super) struct Probe {
    marks: Vec<u16>,
    /// Has the token a digit or a code-like shape, or is the position variable in the leaf?
    /// Whatever the pattern has there, no other difference is a variable one (`compare`).
    variable: Vec<bool>,
    /// Has every token a digit?
    all_digits: bool,
}

impl Probe {
    pub(super) fn new(
        tokens: &[&str],
        positions: &[Position],
        shapes: &mut Shapes<'_>,
        message_digits: u64,
    ) -> Self {
        Probe {
            marks: tokens.iter().map(|token| token_mark(token)).collect(),
            variable: tokens
                .iter()
                .enumerate()
                .map(|(i, token)| {
                    has_digit_at(message_digits, i, token)
                        || positions.get(i).is_some_and(Position::is_variable)
                        || shapes.shape(i).is_code()
                })
                .collect(),
            all_digits: (tokens.iter().enumerate())
                .all(|(i, token)| has_digit_at(message_digits, i, token)),
        }
    }

    /// The clusters of the leaf the message could join; the most promising (`Candidate`) is taken
    /// out first. That is how the best one is chosen (`Drain::most_similar`), so usually the
    /// first one is it, and the text of the others is never read: in a big log every such look
    /// is a wait for the memory. In a full leaf there are dozens of candidates, so they are not
    /// sorted: a heap gives the first one without putting the rest in order.
    ///
    /// A cluster is left out only when the message certainly cannot join it: `compare` and
    /// `passes_threshold` would reject it. Looks only at the marks.
    ///
    /// Let E be the positions with equal marks and W the variable positions among the others; e
    /// and v are what `compare` would count. Equal tokens have equal marks, so e ≤ E; and each of
    /// the E − e positions whose marks are equal by chance adds at most one to v, so
    /// v ≤ W + (E − e). Passing needs e ≥ t·(n − v), hence E ≥ t·(n − W) + (1 − t)·(E − e), and
    /// with t ≤ 1 at least t·(n − W): what `may_pass` checks with nothing left to look at.
    ///
    /// That bound is 0 when every position is variable, and then it leaves out nothing: with
    /// messages of ever new words every cluster of the leaf would be compared, only to be refused
    /// for want of a common word. So the foothold of `passes_threshold` is a second bound: with
    /// t > 0, E ≥ 1 unless every token of the message has a digit. Proof: a comparison passes in
    /// one of four ways. With a common word e ≥ 1; the second way asks for e > 0; the third needs
    /// n digit differences, each with a digit on the message's side; the fourth is t ≤ 0. Without
    /// the flexible threshold passing needs e ≥ t·n > 0. And E ≥ e.
    pub(super) fn candidates(&self, settings: &Settings, marks: &Marks) -> BinaryHeap<Candidate> {
        // For each row, the positions with equal marks, and the variable ones among them
        let mut equal = vec![0_u16; marks.rows()];
        let mut equal_variable = vec![0_u16; marks.rows()];
        for ((column, &own), &variable) in
            marks.columns().iter().zip(&self.marks).zip(&self.variable)
        {
            // Simple loops over whole columns: the compiler turns them into vector instructions
            for (count, &mark) in equal.iter_mut().zip(column) {
                *count += u16::from(mark == own);
            }
            if variable {
                for (count, &mark) in equal_variable.iter_mut().zip(column) {
                    *count += u16::from(mark == own);
                }
            }
        }
        let needed = self.needed(settings);
        let variable = needed.len() - 1;
        // With every variable position different, the fewest are needed
        let foothold = settings.similarity_threshold > 0.0 && !self.all_digits;
        let fewest = needed[variable].max(u32::from(foothold));
        let found: Vec<Candidate> = equal
            .iter()
            .zip(&equal_variable)
            .enumerate()
            .filter(|&(_, (&equal, &equal_variable))| {
                u32::from(equal) >= fewest
                    && u32::from(equal) >= needed[variable - usize::from(equal_variable)]
            })
            .map(|(row, (&equal, _))| Candidate::new(row, equal, marks.wildcards(row)))
            .collect();
        found.into()
    }

    /// For each number of variable differences, from none to all the variable positions, the
    /// fewest equal marks with which `may_pass` holds; one more than the positions if none do.
    fn needed(&self, settings: &Settings) -> Vec<u32> {
        let len = self.marks.len();
        let variable = self.variable.iter().filter(|&&variable| variable).count();
        let mut fewest = len + 1;
        (0..=variable)
            .map(|variable_diffs| {
                // More variable differences never need more equal marks
                while fewest > 0 && may_pass(settings, fewest - 1, variable_diffs, 0, len) {
                    fewest -= 1;
                }
                fewest as u32
            })
            .collect()
    }
}

/// The shapes of a message's tokens, found as needed. While the message is compared with every
/// cluster in the leaf, the shape of a token is computed once; that of a token that never differs
/// is never computed.
pub(super) struct Shapes<'a> {
    tokens: &'a [&'a str],
    shapes: Vec<Option<Shape>>,
    /// Are JSON objects written without spaces a shape of their own (`Settings::structured_context`)?
    json_objects: bool,
}

impl<'a> Shapes<'a> {
    pub(super) fn new(tokens: &'a [&'a str], json_objects: bool) -> Self {
        Shapes {
            tokens,
            shapes: vec![None; tokens.len()],
            json_objects,
        }
    }

    /// The shape of token `i`.
    pub(super) fn shape(&mut self, i: usize) -> Shape {
        let json_objects = self.json_objects;
        *self.shapes[i].get_or_insert_with(|| shape_of(self.tokens[i], json_objects))
    }
}

/// How many of a message's tokens `digit_bits` covers: one bit each in a `u64`.
const DIGIT_BITS: usize = u64::BITS as usize;

/// Which of the message's tokens have a digit: bit i for token i. Found once per message, before
/// it is compared with the clusters of the leaf, instead of once per cluster. Only the first 64
/// tokens fit; a token after them is looked at each time it is needed (`has_digit_at`).
pub(super) fn digit_bits(tokens: &[&str]) -> u64 {
    tokens
        .iter()
        .take(DIGIT_BITS)
        .enumerate()
        .filter(|(_, token)| has_digit(token))
        .fold(0, |bits, (i, _)| bits | (1 << i))
}

/// Does the message's token `i` have a digit? `bits`: `digit_bits` of the message.
fn has_digit_at(bits: u64, i: usize, token: &str) -> bool {
    if i < DIGIT_BITS {
        bits & (1 << i) != 0
    } else {
        has_digit(token)
    }
}
