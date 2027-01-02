//! A cluster: the messages that match one pattern, and how the pattern is stored.

use std::rc::Rc;

use super::routes;
use super::shape::{Brackets, http_method, token_core};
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
    /// Is it a route: are its tokens the method and the segments of the path
    /// (`routes::request_tokens`)?
    route: bool,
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
    /// Of the token at `span`, all of it: nothing else has been seen at this position.
    fn whole(index: usize, (start, end): (u32, u32)) -> Edges {
        Edges {
            index: index as u32,
            start,
            end,
            prefix: end - start,
            suffix: end - start,
        }
    }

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
            route: false,
        }
    }

    /// The cluster of a route: of the tokens of the request `origin`, those at `values` (in order)
    /// are wildcards. The `/` in front of a value is not part of it: `GET /product/<*>`.
    pub fn of_route(origin: &Rc<str>, values: &[usize], count: usize) -> Cluster {
        let bounds: Vec<(usize, usize)> = routes::request_tokens(origin)
            .map(|token| {
                let start = token.as_ptr().addr() - origin.as_ptr().addr();
                (start, start + token.len())
            })
            .collect();
        let mut cluster = Cluster::new(origin, &bounds);
        cluster.edges = (values.iter())
            .map(|&index| {
                let (start, end) = std::mem::replace(&mut cluster.spans[index], WILDCARD_SPAN);
                Edges {
                    index: index as u32,
                    start,
                    end,
                    prefix: 1,
                    suffix: 0,
                }
            })
            .collect();
        cluster.count = count;
        cluster.route = true;
        cluster
    }

    /// Did requests with different paths become one pattern here? `GET <*>`
    pub fn merges_requests(&self) -> bool {
        self.spans.len() == 2
            && self.spans[0] != WILDCARD_SPAN
            && self.spans[1] == WILDCARD_SPAN
            && http_method(self.token_text(self.spans[0])).is_some()
    }

    /// The tokens of a message of this cluster, as many as the pattern has.
    pub fn tokens_of<'t>(&self, message: &'t str) -> impl Iterator<Item = &'t str> + use<'t> {
        let (route, words) = if self.route {
            (Some(routes::request_tokens(message)), None)
        } else {
            (None, Some(message.split_whitespace()))
        };
        (route.into_iter().flatten()).chain(words.into_iter().flatten())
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
            let own = &self.origin[span.0 as usize..span.1 as usize];
            if own != *t {
                changed = true;
                let mut edges = Edges::whole(i, std::mem::replace(span, WILDCARD_SPAN));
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
    ///
    /// The edges of both are in the order of their positions, so one pass over the pattern finds them:
    /// its time grows with the number of tokens, not with its product with the number of wildcards.
    pub(super) fn widen(&mut self, other: &Cluster) -> bool {
        let mut changed = false;
        let mut kept: Vec<Edges> = Vec::with_capacity(self.edges.len());
        let mut own_edges = self.edges.iter().peekable();
        let mut other_edges = other.edges.iter().peekable();
        for (i, (span, &other_span)) in self.spans.iter_mut().zip(&other.spans).enumerate() {
            let here = |edges: &&Edges| edges.index as usize == i;
            let own = own_edges.next_if(here).copied();
            let around = other_edges.next_if(here);
            if other_span != WILDCARD_SPAN {
                // A wildcard only this pattern has keeps its edges
                kept.extend(own);
                continue;
            }
            let own = if *span == WILDCARD_SPAN {
                own
            } else {
                changed = true;
                Some(Edges::whole(i, std::mem::replace(span, WILDCARD_SPAN)))
            };
            // What both show
            if let (Some(mut edges), Some(around)) = (own, around) {
                edges.prefix = edges.prefix.min(around.prefix);
                edges.suffix = edges.suffix.min(around.suffix);
                let own = &self.origin[edges.start as usize..edges.end as usize];
                edges.narrow(own, other.token_text((around.start, around.end)));
                if edges.prefix + edges.suffix > 0 {
                    kept.push(edges);
                }
            }
        }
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
            // The segments of a path are written together
            if i == 1 || i > 1 && !self.route {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The same numbers in every run (xorshift).
    struct Random(u64);

    impl Random {
        fn below(&mut self, end: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 20) as usize % end
        }

        fn token(&mut self) -> &'static str {
            const TOKENS: [&str; 16] = [
                "user=anna,",
                "user=anton,",
                "user=bob;",
                "user=",
                "user=(anna),",
                "paid",
                "failed",
                "(12)",
                "(7)",
                "(7),",
                "\"stock\"",
                "\"şube\"",
                "[a",
                "a]",
                ",",
                "items[4].price",
            ];
            TOKENS[self.below(TOKENS.len())]
        }

        /// The message with about one token in `one_in` replaced.
        fn like(&mut self, message: &str, one_in: usize) -> String {
            let tokens: Vec<&str> = (message.split(' '))
                .map(|token| {
                    if self.below(one_in) == 0 {
                        self.token()
                    } else {
                        token
                    }
                })
                .collect();
            tokens.join(" ")
        }
    }

    fn cluster_of(messages: &[String]) -> Cluster {
        let origin: Rc<str> = Rc::from(&*messages[0]);
        let mut cluster = Cluster::new(&origin, &token_bounds(&origin));
        for message in &messages[1..] {
            cluster.update(&message.split(' ').collect::<Vec<_>>());
        }
        cluster
    }

    /// Has the message what the pattern shows, also around its wildcards?
    fn covers(cluster: &Cluster, message: &str) -> bool {
        let mut edges = cluster.edges.iter().peekable();
        let spans = cluster.spans.iter().enumerate();
        spans.zip(message.split(' ')).all(|((i, &span), token)| {
            if span != WILDCARD_SPAN {
                return cluster.token_text(span) == token;
            }
            edges
                .next_if(|edges| edges.index as usize == i)
                .is_none_or(|edges| {
                    let own = cluster.token_text((edges.start, edges.end));
                    let (prefix, suffix) = (edges.prefix as usize, edges.suffix as usize);
                    token.len() >= prefix + suffix
                        && token.starts_with(&own[..prefix])
                        && token.ends_with(&own[own.len() - suffix..])
                })
        })
    }

    /// `Cluster::widen` as it was first written: it searches the edges of both for every wildcard.
    fn widen_by_searching(own: &mut Cluster, other: &Cluster) -> bool {
        let find = |edges: &[Edges], index: usize| -> Option<Edges> {
            edges.iter().find(|e| e.index as usize == index).copied()
        };
        let mut changed = false;
        let mut kept: Vec<Edges> = Vec::new();
        for wildcard in other.wildcards() {
            let around = find(&other.edges, wildcard.index);
            let token = around.map_or("", |e| other.token_text((e.start, e.end)));
            let span = &mut own.spans[wildcard.index];
            let old = if *span == WILDCARD_SPAN {
                find(&own.edges, wildcard.index)
            } else {
                changed = true;
                let span = std::mem::replace(span, WILDCARD_SPAN);
                Some(Edges::whole(wildcard.index, span))
            };
            let Some(mut edges) = old else { continue };
            edges.prefix = edges.prefix.min(wildcard.prefix as u32);
            edges.suffix = edges.suffix.min(wildcard.suffix as u32);
            let text = &own.origin[edges.start as usize..edges.end as usize];
            edges.narrow(text, token);
            if edges.prefix + edges.suffix > 0 {
                kept.push(edges);
            }
        }
        let constant = |edges: &&Edges| other.spans[edges.index as usize] != WILDCARD_SPAN;
        kept.extend(own.edges.iter().filter(constant));
        kept.sort_unstable_by_key(|edges| edges.index);
        own.edges = kept.into();
        changed
    }

    /// Of random patterns, `widen` makes what the search makes; the result covers every message of
    /// both, and has no wildcard that neither has.
    #[test]
    fn widening_covers_both_patterns_and_nothing_else() {
        let mut random = Random(17);
        let (mut widened, mut with_edges) = (0, 0);
        for _ in 0..20_000 {
            let length = 1 + random.below(12);
            let first: Vec<&str> = (0..length).map(|_| random.token()).collect();
            let one_in = 1 + random.below(12);
            // The first message of `other` is one of `own`: that is how they are brought together
            let shared = first.join(" ");
            let mut messages = [
                vec![random.like(&shared, one_in), shared.clone()],
                vec![shared],
            ];
            for messages in &mut messages {
                for _ in 0..random.below(4) {
                    let message = random.like(&messages[messages.len() - 1], one_in);
                    messages.push(message);
                }
            }
            let [mut own, other] = messages.each_ref().map(|messages| cluster_of(messages));
            let before: Vec<bool> = own
                .spans
                .iter()
                .map(|&span| span == WILDCARD_SPAN)
                .collect();
            let mut expected = own.clone();
            let changed = widen_by_searching(&mut expected, &other);
            assert_eq!(own.widen(&other), changed);
            let parts = |cluster: &Cluster| (cluster.spans.clone(), format!("{:?}", cluster.edges));
            assert_eq!(parts(&own), parts(&expected), "{messages:?}");
            for message in messages.iter().flatten() {
                assert!(covers(&own, message), "{} {message}", own.shown());
            }
            for (i, &span) in own.spans.iter().enumerate() {
                let either = before[i] || other.spans[i] == WILDCARD_SPAN;
                assert_eq!(span == WILDCARD_SPAN, either, "{messages:?}");
            }
            assert!(!own.widen(&other), "a second time changes nothing");
            assert_eq!(parts(&own), parts(&expected));
            widened += usize::from(changed);
            with_edges += usize::from(!own.edges.is_empty());
        }
        assert!(
            widened > 5_000 && with_edges > 5_000,
            "{widened} {with_edges}"
        );
    }
}
