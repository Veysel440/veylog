//! The fixed depth tree: its nodes, the positions counted in a leaf, and the choice of branch for
//! a new cluster.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use super::cluster::{Cluster, WILDCARD_SPAN};
use super::shape::{has_digit, has_placeholder, has_word, token_shape};
use super::{Share, WILDCARD};

/// A node of the tree.
#[derive(Debug, Default)]
pub(super) struct Node {
    /// Token → child node.
    pub(super) children: HashMap<String, Node>,
    /// Filled only in leaves: the indexes of the clusters that fall into this leaf.
    pub(super) cluster_ids: Vec<usize>,
    /// Filled only in leaves with more than `PROBE_FROM` clusters: the marks (`token_mark`) of the
    /// clusters' patterns, a row for each cluster, in the order of `cluster_ids`.
    pub(super) marks: Marks,
    /// Only in full leaves: the cluster of the messages that resemble no cluster (`LEAF_FACTOR`),
    /// one for each share (`Share`). They are not in `cluster_ids`.
    pub(super) overflow: [Option<usize>; Share::COUNT],
    /// How many of the clusters in `cluster_ids` each share opened.
    pub(super) opened: [usize; Share::COUNT],
    /// Filled only in leaves, with the flexible threshold: every position in the patterns of the
    /// clusters. It is filled once the leaf has more than `max_children` clusters (or if a
    /// variable position was learned in the previous pass); until then it is empty.
    pub(super) positions: Vec<Position>,
}

/// A position in the patterns of the clusters in a leaf.
#[derive(Debug)]
pub(super) enum Position {
    /// The hashes of the different tokens seen so far. The tokens themselves are not stored: only
    /// how many different values were seen is counted.
    Values(HashSet<u64>),
    /// More than `max_children` different tokens were seen: this position is variable.
    Variable,
}

impl Position {
    pub(super) fn is_variable(&self) -> bool {
        matches!(self, Position::Variable)
    }
}

/// With more clusters than this in a leaf, a message is first held against the marks of the
/// patterns, which rules most of them out without reading their text. With fewer, comparing
/// directly is cheaper.
pub(super) const PROBE_FROM: usize = 8;

/// The marks of the patterns in a leaf: a row for each pattern, a column for each position.
///
/// Stored by column. A message is held against a full leaf one position at a time: the same
/// comparison on numbers that lie next to each other, which the processor does several at a time
/// (`similarity::Probe::candidates`).
#[derive(Debug, Default, PartialEq)]
pub(super) struct Marks {
    columns: Vec<Vec<u16>>,
    /// The number of wildcards in each pattern.
    wildcards: Vec<u16>,
}

impl Marks {
    pub(super) fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }

    /// The number of patterns.
    pub(super) fn rows(&self) -> usize {
        self.columns.first().map_or(0, Vec::len)
    }

    pub(super) fn columns(&self) -> &[Vec<u16>] {
        &self.columns
    }

    /// The number of wildcards in the pattern of this row.
    pub(super) fn wildcards(&self, row: usize) -> u16 {
        self.wildcards[row]
    }

    fn count_wildcards(marks: &[u16]) -> u16 {
        // At most `PROBE_TOKENS` of them
        marks.iter().filter(|&&mark| mark == WILDCARD_MARK).count() as u16
    }

    /// Adds the marks of the next pattern.
    pub(super) fn push(&mut self, cluster: &Cluster) {
        let marks: Vec<u16> = pattern_marks(cluster).collect();
        self.columns.resize_with(marks.len(), Vec::new);
        self.wildcards.push(Marks::count_wildcards(&marks));
        for (column, mark) in self.columns.iter_mut().zip(marks) {
            column.push(mark);
        }
    }

    /// The pattern of this row changed: its marks are now these.
    pub(super) fn set(&mut self, row: usize, marks: &[u16]) {
        self.wildcards[row] = Marks::count_wildcards(marks);
        for (column, &mark) in self.columns.iter_mut().zip(marks) {
            column[row] = mark;
        }
    }
}

/// Messages with more tokens than this are compared without marks: the positions with equal marks
/// are counted in two bytes.
pub(super) const PROBE_TOKENS: usize = u16::MAX as usize;

/// The mark of a wildcard; no token has it.
const WILDCARD_MARK: u16 = 0;

/// A short hash of a token's text, two bytes: the marks of a full leaf then fit in the
/// processor's cache. Equal tokens have equal marks; different ones almost always have different
/// marks. It only decides which clusters are worth comparing
/// (`similarity::Probe::candidates`), never the result, so a message made up to collide costs time
/// and nothing else.
pub(super) fn token_mark(token: &str) -> u16 {
    const FACTOR: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut hash = token.len() as u64;
    for chunk in token.as_bytes().chunks(8) {
        let mut word = [0; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        hash = (hash.rotate_left(23) ^ u64::from_le_bytes(word)).wrapping_mul(FACTOR);
    }
    // Never the wildcard's
    (hash >> 48) as u16 | 1
}

/// The marks of a pattern.
pub(super) fn pattern_marks(cluster: &Cluster) -> impl Iterator<Item = u16> + '_ {
    cluster.spans().iter().map(|&span| {
        if span == WILDCARD_SPAN {
            WILDCARD_MARK
        } else {
            token_mark(cluster.token_text(span))
        }
    })
}

/// The place of a leaf in the tree: the number of tokens and the branches chosen on the way down
/// from the root.
pub(super) type LeafPath = (usize, Vec<String>);

/// The 64-bit hash of a token. To count different values there is no need to copy the token
/// itself; the chance of a collision (~10⁻¹⁵ for a hundred values) does not affect the count.
pub(super) fn hash_token(token: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    token.hash(&mut hasher);
    hasher.finish()
}

/// Which branch a token goes to when a new cluster is placed.
pub(super) fn branch_key(
    children: &HashMap<String, Node>,
    token: &str,
    max_children: usize,
) -> String {
    if children.contains_key(token) {
        return token.to_string();
    }
    // A token with a digit in it (e.g. "a1b2c3"), with a code-like shape (e.g. "ORDER_CREATED") or
    // with a masked value inside (e.g. "db-1.internal:3306", now "db-<NUM>.internal:<NUM>") is
    // most likely a variable: no separate branch for it. A token that is nothing but masked
    // values is the same in every message and keeps its branch.
    if has_digit(token)
        || token_shape(token).is_code()
        || (has_placeholder(token) && has_word(token))
    {
        return WILDCARD.to_string();
    }
    // If the node is full, the new token goes to the wildcard branch. Room is always kept for the
    // wildcard branch.
    let not_wildcard = children.len() - usize::from(children.contains_key(WILDCARD));
    if not_wildcard + 1 >= max_children {
        return WILDCARD.to_string();
    }
    token.to_string()
}
