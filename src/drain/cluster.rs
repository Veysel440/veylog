//! A cluster: the messages that match one pattern, and how the pattern is stored.

use std::rc::Rc;

use super::shape::{Brackets, token_core};
use super::{WILDCARD, WILDCARD_DISPLAY};
use crate::semantic::CodeKind;

/// The semantic codes of a message or a pattern: the index of the token each code is in, and its
/// kind, in token order (`Settings::semantic_codes`). Empty when semantic codes are off.
pub(super) type TokenCodes = Box<[(u32, CodeKind)]>;

/// Messages that match the same pattern.
///
/// A pattern only turns into wildcards (`update`): its tokens that are not wildcards are always
/// those of the message that opened the cluster. So the tokens are not stored separately; the
/// pattern is the text of the opening message (shared with the masked message in the store) and
/// the places of the tokens in that text. Eight bytes per token: in a log full of long SQL
/// messages, the patterns take a seventh of the memory they would take if every token were a
/// separate string.
#[derive(Debug, Clone)]
pub struct Cluster {
    /// The message that opened the cluster.
    pub(super) origin: Rc<str>,
    /// The places of the pattern's tokens in `origin` (start and end, in bytes); `WILDCARD_SPAN`
    /// for a wildcard. How it is shown: `text`.
    spans: Box<[(u32, u32)]>,
    /// What stays constant around the wildcards (`Edges`), in the order of their positions; only
    /// of the wildcards that have something constant around them.
    edges: Box<[Edges]>,
    /// The number of messages that joined the cluster.
    pub count: usize,
}

/// The constant text around a wildcard: every message of the cluster has it at this position.
/// `user=root,` and `user=guest,` differ only between `user=` and `,`.
///
/// It is for the reader (`Cluster::shown`): clustering compares whole tokens and never looks
/// at it.
#[derive(Debug, Clone, Copy)]
struct Edges {
    /// The position in the pattern.
    index: u32,
    /// The token of the opening message at this position, in `origin`.
    start: u32,
    end: u32,
    /// How many bytes of it are constant at its start and at its end.
    prefix: u32,
    suffix: u32,
}

impl Edges {
    /// Leaves only what `token` has too. `own`: the token of the opening message.
    fn narrow(&mut self, own: &str, token: &str) {
        let (prefix, suffix) = common_edges(own, token, self.prefix as usize, self.suffix as usize);
        (self.prefix, self.suffix) = (prefix as u32, suffix as u32);
    }
}

/// What two different tokens share at their start, up to a character that opens a value, and at
/// their end, of the characters that close one; at most `prefix` and `suffix` bytes.
///
/// Letters are never split off: `SendInvoice` and `SendEmail` have nothing in common, `user=a`
/// and `user=b` have the key. A closing bracket or quote stays with the value when it was opened
/// there: `handle()` and `run()` do not become `<*>)`.
pub(super) fn common_edges(a: &str, b: &str, prefix: usize, suffix: usize) -> (usize, usize) {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let same = x
        .iter()
        .zip(y)
        .take(prefix)
        .take_while(|(x, y)| x == y)
        .count();
    // These characters are ASCII: the cut is always between two characters
    let prefix = x[..same]
        .iter()
        .rposition(|&byte| opens(byte))
        .map_or(0, |at| at + 1);
    let rest = x.len().min(y.len()) - prefix;
    let mut suffix = (x.iter().rev().zip(y.iter().rev()))
        .take(suffix.min(rest))
        .take_while(|&(x, y)| x == y && closes(*x))
        .count();
    if suffix > 0 {
        // Between the edges; both get the same byte whenever the edge at the end gets shorter
        let mut inside = [x, y].map(|token| Brackets::of(&token[prefix..token.len() - suffix]));
        while suffix > 0 {
            let closer = x[x.len() - suffix];
            if !inside.iter().any(|token| token.opened(closer)) {
                break;
            }
            for token in &mut inside {
                token.add(closer);
            }
            suffix -= 1;
        }
    }
    (prefix, suffix)
}

/// Can a value start right after this character?
fn opens(byte: u8) -> bool {
    matches!(byte, b'=' | b'(' | b'[' | b'{' | b'"' | b'\'' | b'`')
}

/// Can a value end right before this character?
fn closes(byte: u8) -> bool {
    matches!(
        byte,
        b')' | b']' | b'}' | b',' | b';' | b':' | b'.' | b'"' | b'\'' | b'`'
    )
}

/// A wildcard of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wildcard {
    /// Its position in the pattern, from 0.
    pub index: usize,
    /// How many bytes every token at this position shares at its start and at its end.
    prefix: usize,
    suffix: usize,
}

impl Wildcard {
    /// The variable part of `token`, the token a message of the cluster has at this position:
    /// `root` of `user=root,` where the pattern shows `user=<*>,`. Brackets and punctuation
    /// that come from the sentence are not part of it either (`token_core`). A token without
    /// anything between the constant parts is its own value.
    pub fn value<'t>(&self, token: &'t str) -> &'t str {
        let end = token.len().saturating_sub(self.suffix);
        match token.get(self.prefix..end) {
            Some(value) if !value.is_empty() => token_core(value),
            _ => token,
        }
    }
}

/// The place of a wildcard in a pattern: a range that is in no text.
pub(super) const WILDCARD_SPAN: (u32, u32) = (u32::MAX, u32::MAX);

impl Cluster {
    /// The cluster opened by the message `origin`; `bounds`: the places of its tokens
    /// (`token_bounds`).
    pub(super) fn new(origin: &Rc<str>, bounds: &[(usize, usize)]) -> Cluster {
        let offset = |pos: usize| u32::try_from(pos).expect("a message is shorter than 4 GB");
        Cluster {
            origin: Rc::clone(origin),
            spans: bounds
                .iter()
                .map(|&(start, end)| (offset(start), offset(end)))
                .collect(),
            edges: Box::default(),
            count: 1,
        }
    }

    /// Are the pattern's tokens at the code positions `codes` the message's tokens, not
    /// wildcards (the token part of the semantic guard, `Drain::compatible`)?
    pub(super) fn keeps_tokens(&self, tokens: &[&str], codes: &[(u32, CodeKind)]) -> bool {
        codes.iter().all(|&(i, _)| {
            let span = self.spans[i as usize];
            span != WILDCARD_SPAN && self.token_text(span) == tokens[i as usize]
        })
    }

    /// Do most positions of the pattern differ from message to message? Its messages then have less
    /// in common than not: `Job <*> <*> <*>` can be many events.
    pub fn is_loose(&self) -> bool {
        let wildcards = self.spans.iter().filter(|&&span| span == WILDCARD_SPAN);
        2 * wildcards.count() > self.spans.len()
    }

    /// The tokens of the pattern in order; the internal wildcard marker (`WILDCARD`) for the
    /// wildcards.
    pub(super) fn tokens(&self) -> impl Iterator<Item = &str> + '_ {
        self.spans.iter().map(|&(start, end)| {
            if (start, end) == WILDCARD_SPAN {
                WILDCARD
            } else {
                &self.origin[start as usize..end as usize]
            }
        })
    }

    /// The places of the pattern's tokens in order, without reading the text: for a token, its
    /// start and end in `origin`, so `end - start` is its length in bytes; `WILDCARD_SPAN` for a
    /// wildcard. The text of a token: `token_text`.
    pub(super) fn spans(&self) -> &[(u32, u32)] {
        &self.spans
    }

    /// The text of the pattern's token at `span`, one of `spans` that is not a wildcard.
    pub(super) fn token_text(&self, (start, end): (u32, u32)) -> &str {
        &self.origin[start as usize..end as usize]
    }

    /// Turns the positions where the pattern differs from the message into wildcards. True if the
    /// pattern changed.
    pub(super) fn update(&mut self, tokens: &[&str]) -> bool {
        for edges in &mut self.edges {
            let own = &self.origin[edges.start as usize..edges.end as usize];
            edges.narrow(own, tokens[edges.index as usize]);
        }
        let mut opened: Vec<Edges> = Vec::new();
        let mut changed = false;
        for (i, (span, t)) in self.spans.iter_mut().zip(tokens).enumerate() {
            if *span == WILDCARD_SPAN {
                continue;
            }
            let (start, end) = *span;
            let own = &self.origin[start as usize..end as usize];
            if own != *t {
                *span = WILDCARD_SPAN;
                changed = true;
                let mut edges = Edges {
                    index: i as u32,
                    start,
                    end,
                    prefix: end - start,
                    suffix: end - start,
                };
                edges.narrow(own, t);
                opened.push(edges);
            }
        }
        opened.retain(|edges| edges.prefix + edges.suffix > 0);
        if !opened.is_empty() {
            opened.extend(
                self.edges
                    .iter()
                    .filter(|edges| edges.prefix + edges.suffix > 0),
            );
            opened.sort_unstable_by_key(|edges| edges.index);
            self.edges = opened.into();
        }
        changed
    }

    /// Makes the pattern cover everything the pattern of `other` covers; they have the same number of
    /// tokens. True if it changed.
    ///
    /// `origin`: a message both cover. *Proof* that the result covers `other`, position by position:
    /// where `other` has a wildcard, this pattern gets one, with only the edges both have. Where
    /// `other` has a token, it is the one of `origin`; this pattern covers `origin`, so here it has the
    /// same token or a wildcard whose edges that token has. ∎
    pub(super) fn widen(&mut self, other: &Cluster) -> bool {
        // The edges of `other`: what it shows around each of its wildcards
        let around: Vec<(Wildcard, &str)> = other
            .wildcards()
            .map(|wildcard| {
                let own = other
                    .edges
                    .iter()
                    .find(|e| e.index as usize == wildcard.index);
                (
                    wildcard,
                    own.map_or("", |e| other.token_text((e.start, e.end))),
                )
            })
            .collect();
        let mut changed = false;
        let mut kept: Vec<Edges> = Vec::with_capacity(self.edges.len());
        for (wildcard, token) in around {
            let index = wildcard.index as u32;
            let span = &mut self.spans[wildcard.index];
            let old = if *span == WILDCARD_SPAN {
                self.edges
                    .iter()
                    .find(|edges| edges.index == index)
                    .copied()
            } else {
                changed = true;
                let (start, end) = std::mem::replace(span, WILDCARD_SPAN);
                let (prefix, suffix) = (end - start, end - start);
                Some(Edges {
                    index,
                    start,
                    end,
                    prefix,
                    suffix,
                })
            };
            let Some(mut edges) = old else { continue };
            // Nothing of `token` between its edges is constant
            edges.prefix = edges.prefix.min(wildcard.prefix as u32);
            edges.suffix = edges.suffix.min(wildcard.suffix as u32);
            let own = &self.origin[edges.start as usize..edges.end as usize];
            edges.narrow(own, token);
            if edges.prefix + edges.suffix > 0 {
                kept.push(edges);
            }
        }
        // The wildcards only this pattern has keep their edges
        kept.extend(
            self.edges
                .iter()
                .filter(|edges| other.spans[edges.index as usize] != WILDCARD_SPAN),
        );
        kept.sort_unstable_by_key(|edges| edges.index);
        self.edges = kept.into();
        changed
    }

    /// The pattern as a reader sees it: `text` with the constant text around the wildcards.
    /// `user=<*>`, `'<*>',`
    #[cfg(test)]
    pub fn shown(&self) -> String {
        self.shown_with_wildcards().0
    }

    /// The pattern as a reader sees it (`user=<*>`, `'<*>',`), and where in that text each
    /// wildcard starts, in bytes: a `<*>` written in the message looks the same but is not one.
    pub fn shown_with_wildcards(&self) -> (String, Vec<usize>) {
        let mut edges = self.edges.iter().peekable();
        let mut shown = String::new();
        let mut wildcards = Vec::new();
        for (i, token) in self.tokens().enumerate() {
            if i > 0 {
                shown.push(' ');
            }
            if token != WILDCARD {
                shown.push_str(token);
                continue;
            }
            let own = edges.next_if(|edges| edges.index as usize == i);
            let (prefix, suffix) = own.map_or(("", ""), |edges| {
                let token = self.token_text((edges.start, edges.end));
                (
                    &token[..edges.prefix as usize],
                    &token[token.len() - edges.suffix as usize..],
                )
            });
            shown.push_str(prefix);
            wildcards.push(shown.len());
            shown.push_str(WILDCARD_DISPLAY);
            shown.push_str(suffix);
        }
        (shown, wildcards)
    }

    /// The wildcards of the pattern in order. A `<*>` written in the message is not one.
    pub fn wildcards(&self) -> impl Iterator<Item = Wildcard> + '_ {
        let mut edges = self.edges.iter().peekable();
        self.spans
            .iter()
            .enumerate()
            .filter(|&(_, &span)| span == WILDCARD_SPAN)
            .map(move |(index, _)| {
                let own = edges.next_if(|edges| edges.index as usize == index);
                Wildcard {
                    index,
                    prefix: own.map_or(0, |edges| edges.prefix as usize),
                    suffix: own.map_or(0, |edges| edges.suffix as usize),
                }
            })
    }

    /// The pattern token by token: "Scheduled task started: <*>". A wildcard is the whole token.
    /// This is what clustering compares and what the labels of the accuracy tests are written
    /// in; the report shows `shown`.
    #[allow(dead_code)]
    pub fn text(&self) -> String {
        let tokens: Vec<&str> = self
            .tokens()
            .map(|token| {
                if token == WILDCARD {
                    WILDCARD_DISPLAY
                } else {
                    token
                }
            })
            .collect();
        tokens.join(" ")
    }
}

/// The places of a message's tokens (start and end, in bytes): split at Unicode whitespace, like
/// `split_whitespace`.
pub(super) fn token_bounds(message: &str) -> Vec<(usize, usize)> {
    let mut bounds = Vec::new();
    let mut start = None;
    let mut pos = 0;
    while let Some(&byte) = message.as_bytes().get(pos) {
        // Characters are decoded only outside of ASCII
        let (space, len) = if byte.is_ascii() {
            (matches!(byte, b'\t'..=b'\r' | b' '), 1)
        } else {
            let c = message[pos..].chars().next().expect("not at the end");
            (c.is_whitespace(), c.len_utf8())
        };
        if space {
            if let Some(start) = start.take() {
                bounds.push((start, pos));
            }
        } else if start.is_none() {
            start = Some(pos);
        }
        pos += len;
    }
    if let Some(start) = start {
        bounds.push((start, message.len()));
    }
    bounds
}
