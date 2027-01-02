//! Which requests are the same route?
//!
//! The message of an access log record is the method and the path (`GET /product/blue-sweater`): two
//! tokens, and every product is another one. Drain sees only that the second token takes more than
//! a hundred values, and puts every request of the log in one row, `GET <*>`; the page that answers
//! with 500 is then one of thousands of values.
//!
//! A path is not one value but a place in a tree. Here the requests are put in the tree of their
//! segments, one tree for each method:
//!
//! ```text
//! GET ─┬─ /cart                     → GET /cart
//!      ├─ /product ─┬─ /blue-sweater ┐
//!      │            ├─ /red-skirt    ├→ GET /product/<*>
//!      │            └─ …             ┘
//!      └─ /user ─ /<*> ─ /orders    → GET /user/<*>/orders
//! ```
//!
//! At each place, from the root down, the segments that follow are either constants, each with its
//! own subtree, or values, which share one:
//!
//! - **Few segments** (at most `Limits::children`) are constants.
//! - **Segments with a digit** are values as soon as there are two of them (`/u/ab12cd`): what
//!   masking leaves of an identifier. The version of an API (`/v2`) is a constant.
//! - Of **many segments**, those that stand out are constants: at a level of the log (`Share`) the
//!   segment has at least one in `children` of the records of the place, and more than chance gives
//!   the median segment there (`is_more_than`); or that level has at most `FEW` different segments at
//!   the place. All the others are values.
//!
//! The levels are looked at one by one so that `/checkout`, which is a thousandth of the traffic but
//! all of the errors, is a row of its own.
//!
//! # How many rows
//!
//! At a place, at most `children` segments of a level can have one in `children` of its records.
//! But places multiply: a hundred segments under each of a hundred are ten thousand rows. If there
//! would be more than `MOST_ROWS` of them, `children` is halved until there are not; with one child
//! for each place only the lengths, the lonely segments and the `SEGMENTS` are left.
//!
//! The rows do not depend on the order of the requests: every choice is made from sums over all of
//! them.

use std::collections::HashMap;

use crate::mask::is_request;

/// A path is split into at most this many segments; the last one takes the rest.
const SEGMENTS: usize = 16;

/// At most this many rows, unless there are more lengths and methods than that.
const MOST_ROWS: usize = 1_000;

/// This many different segments of a level at a place are all constants.
const FEW: usize = 10;

/// How many levels are looked at one by one (`Share`).
const LEVELS: usize = 4;

/// The tokens of a request: the method, then the segments of the path, each with the `/` it starts
/// with. `GET /user/5/` → `GET`, `/user`, `/5`, `/`
pub fn request_tokens(request: &str) -> impl Iterator<Item = &str> {
    let (method, mut path) = request.split_once(' ').unwrap_or((request, ""));
    let mut left = SEGMENTS;
    let segments = std::iter::from_fn(move || {
        if path.is_empty() {
            return None;
        }
        left -= 1;
        let end = match path[1..].find('/') {
            Some(at) if left > 0 => at + 1,
            _ => path.len(),
        };
        let (segment, rest) = path.split_at(end);
        path = rest;
        Some(segment)
    });
    std::iter::once(method).chain(segments)
}

/// The tokens of a message or of a pattern: of a request its segments, of any other text its words.
pub fn tokens(text: &str) -> impl Iterator<Item = &str> {
    let (request, words) = if is_request(text) {
        (Some(request_tokens(text)), None)
    } else {
        (None, Some(text.split_whitespace()))
    };
    (request.into_iter().flatten()).chain(words.into_iter().flatten())
}

/// A distinct request of the log.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// `is_request` is true of it.
    pub message: &'a str,
    /// How many records of each level have it, by `Share`.
    pub counts: [usize; LEVELS],
}

/// Requests that are one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// Their indexes, in order.
    pub members: Vec<usize>,
    /// The tokens (`request_tokens`) that are values, in order.
    pub values: Vec<usize>,
}

/// How many different segments a place can have before those that do not stand out are values.
#[derive(Debug, Clone, Copy)]
struct Limits {
    children: usize,
}

/// The routes of the requests, in the order of their first members. Every request is in one of them.
pub fn routes(requests: &[Request<'_>], max_children: usize) -> Vec<Route> {
    let paths = Paths::new(requests);
    let mut children = max_children.max(1);
    loop {
        let mut rows = split(requests, &paths, Limits { children });
        if rows.len() <= MOST_ROWS || children == 1 {
            rows.sort_unstable_by_key(|row| row.members[0]);
            return rows;
        }
        children /= 2;
    }
}

/// The tokens of all requests, in one list.
struct Paths<'a> {
    tokens: Vec<&'a str>,
    /// Where those of each request end.
    ends: Vec<usize>,
}

impl<'a> Paths<'a> {
    fn new(requests: &[Request<'a>]) -> Paths<'a> {
        let mut paths = Paths {
            tokens: Vec::new(),
            ends: Vec::with_capacity(requests.len()),
        };
        for request in requests {
            paths.tokens.extend(request_tokens(request.message));
            paths.ends.push(paths.tokens.len());
        }
        paths
    }

    /// The token of the request at a depth, if it has that many.
    fn at(&self, request: usize, depth: usize) -> Option<&'a str> {
        let start = request.checked_sub(1).map_or(0, |last| self.ends[last]);
        self.tokens[start..self.ends[request]].get(depth).copied()
    }
}

/// A place in the tree: the requests that lead there, in order.
struct Place {
    members: Vec<usize>,
    /// How many tokens lead there.
    depth: usize,
    values: Vec<usize>,
}

/// A segment that follows at a place.
struct Child<'a> {
    segment: &'a str,
    /// The records that have it, by `Share`.
    counts: [usize; LEVELS],
}

fn split(requests: &[Request<'_>], paths: &Paths<'_>, limits: Limits) -> Vec<Route> {
    let mut rows = Vec::new();
    // A list, not recursion: the depth comes from the log
    let mut places = vec![Place {
        members: (0..requests.len()).collect(),
        depth: 0,
        values: Vec::new(),
    }];
    while let Some(Place {
        members,
        depth,
        values,
    }) = places.pop()
    {
        let mut ended = Vec::new();
        let mut children: Vec<Child<'_>> = Vec::new();
        let mut known: HashMap<&str, usize> = HashMap::with_capacity(members.len());
        // (the request, its child)
        let mut rest: Vec<(usize, usize)> = Vec::with_capacity(members.len());
        for member in members {
            let Some(segment) = paths.at(member, depth) else {
                ended.push(member);
                continue;
            };
            let child = *known.entry(segment).or_insert(children.len());
            if child == children.len() {
                children.push(Child {
                    segment,
                    counts: [0; LEVELS],
                });
            }
            for (sum, count) in (children[child].counts.iter_mut()).zip(requests[member].counts) {
                *sum += count;
            }
            rest.push((member, child));
        }
        if !ended.is_empty() {
            rows.push(Route {
                members: ended,
                values: values.clone(),
            });
        }
        // The method is never a value
        let constant = match depth {
            0 => vec![true; children.len()],
            _ => constants(&children, limits),
        };
        // The constants, each with the place in `places` it leads to, and the values with theirs
        let first = places.len();
        let mut next = first;
        let leads_to: Vec<Option<usize>> = (constant.iter())
            .map(|&constant| {
                constant.then(|| {
                    next += 1;
                    next - 1
                })
            })
            .collect();
        places.extend((first..next).map(|_| Place {
            members: Vec::new(),
            depth: depth + 1,
            values: values.clone(),
        }));
        if next - first < children.len() {
            let mut values = values;
            values.push(depth);
            places.push(Place {
                members: Vec::new(),
                depth: depth + 1,
                values,
            });
        }
        for (member, child) in rest {
            places[leads_to[child].unwrap_or(next)].members.push(member);
        }
    }
    rows
}

/// Which of the segments at a place are constants?
fn constants(children: &[Child<'_>], limits: Limits) -> Vec<bool> {
    let mut constant = if children.len() <= limits.children {
        vec![true; children.len()]
    } else {
        stand_out(children, limits)
    };
    for (constant, child) in constant.iter_mut().zip(children) {
        *constant &= !is_identifier(child.segment);
    }
    // A value that is always the same is not one
    if let Some(only) = constant.iter().position(|constant| !constant)
        && constant[only + 1..].iter().all(|&constant| constant)
    {
        constant[only] = true;
    }
    constant
}

fn stand_out(children: &[Child<'_>], limits: Limits) -> Vec<bool> {
    let mut constant = vec![false; children.len()];
    for level in 0..LEVELS {
        let mut seen: Vec<usize> = (children.iter())
            .map(|child| child.counts[level])
            .filter(|&count| count > 0)
            .collect();
        if seen.is_empty() {
            continue;
        }
        let few = seen.len() <= FEW.min(limits.children);
        let all: usize = seen.iter().sum();
        let middle = seen.len() / 2;
        let median = *seen.select_nth_unstable(middle).1;
        for (constant, child) in constant.iter_mut().zip(children) {
            let count = child.counts[level];
            *constant |= count > 0
                && (few || (count * limits.children >= all && is_more_than(count, median)));
        }
    }
    constant
}

/// Is a segment seen `count` times not just a lucky one among those seen `median` times? Visits that
/// come by chance, m of them on average, vary by √m: it has at least three times that more (a lucky
/// one in a thousand), and twice as many.
fn is_more_than(count: usize, median: usize) -> bool {
    let more = count.saturating_sub(median);
    count >= 2 * median && more.saturating_mul(more) >= 9 * median
}

/// Does the segment have a digit in it, and is it not the version of an API (`/v2`)? The numbers of
/// a masked message are `<NUM>`: what is left are identifiers such as `ab12cd`.
fn is_identifier(segment: &str) -> bool {
    let version = segment.strip_prefix("/v").is_some_and(|number| {
        (1..=3).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit())
    });
    !version && segment.bytes().any(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOW: usize = 0;
    const WARNING: usize = 1;
    const ERROR: usize = 2;

    fn request(message: &str, level: usize, count: usize) -> Request<'_> {
        let mut counts = [0; LEVELS];
        counts[level] = count;
        Request { message, counts }
    }

    /// The rows as a reader sees them, with their records, sorted.
    fn shown(requests: &[Request<'_>]) -> Vec<(String, usize)> {
        let mut rows: Vec<(String, usize)> = (routes(requests, 100).iter())
            .map(|route| {
                let mut row = String::new();
                let first = requests[route.members[0]].message;
                for (at, token) in request_tokens(first).enumerate() {
                    if at == 1 {
                        row.push(' ');
                    }
                    row.push_str(if route.values.contains(&at) {
                        "/<*>"
                    } else {
                        token
                    });
                }
                let count = (route.members.iter())
                    .map(|&member| requests[member].counts.iter().sum::<usize>())
                    .sum();
                (row, count)
            })
            .collect();
        rows.sort();
        rows
    }

    /// `/product/aa`, `/product/ab`…: words without a digit.
    fn products(count: usize) -> Vec<String> {
        let letter = |n: usize| char::from(b'a' + (n % 26) as u8);
        (0..count)
            .map(|n| {
                format!(
                    "GET /product/{}{}{}",
                    letter(n / 676),
                    letter(n / 26),
                    letter(n)
                )
            })
            .collect()
    }

    #[test]
    fn the_tokens_of_a_request_are_the_method_and_the_segments() {
        let tokens = |text| request_tokens(text).collect::<Vec<_>>();
        assert_eq!(tokens("GET /"), ["GET", "/"]);
        assert_eq!(tokens("GET /user/5/"), ["GET", "/user", "/5", "/"]);
        assert_eq!(tokens("GET //a"), ["GET", "/", "/a"]);
        // The last one takes the rest
        let deep = format!("GET {}", "/a".repeat(40));
        let tokens = tokens(&deep);
        assert_eq!(tokens.len(), 1 + SEGMENTS);
        assert_eq!(tokens.concat(), deep.replace(' ', ""));
        assert_eq!(tokens[SEGMENTS], "/a".repeat(40 - SEGMENTS + 1));
    }

    #[test]
    fn other_texts_are_split_into_words() {
        let words = |text| tokens(text).collect::<Vec<_>>();
        assert_eq!(words("GET /a/b"), ["GET", "/a", "/b"]);
        assert_eq!(words("GET <*>"), ["GET", "<*>"]);
        assert_eq!(words("GET /a/b failed"), ["GET", "/a/b", "failed"]);
        assert_eq!(words("open /a/b"), ["open", "/a/b"]);
    }

    /// What the real log of a shop showed: a hundred products must not hide the other pages.
    #[test]
    fn many_products_are_one_row_and_the_pages_keep_theirs() {
        let products = products(500);
        let mut requests: Vec<Request<'_>> =
            products.iter().map(|one| request(one, LOW, 2)).collect();
        requests.push(request("GET /cart", LOW, 90));
        requests.push(request("GET /checkout", ERROR, 3));
        requests.push(request("GET /product", LOW, 7));
        requests.push(request("POST /cart", LOW, 4));
        let expected = [
            ("GET /cart", 90),
            ("GET /checkout", 3),
            ("GET /product", 7),
            ("GET /product/<*>", 1000),
            ("POST /cart", 4),
        ];
        assert_eq!(
            shown(&requests),
            expected.map(|(row, count)| (row.to_owned(), count))
        );
    }

    /// Products and pages in the same place: `/blue-sweater` next to `/cart`.
    #[test]
    fn a_page_among_the_products_stands_out() {
        let products: Vec<String> = (products(500).iter())
            .map(|one| one.replace("/product/", "/"))
            .collect();
        let mut requests: Vec<Request<'_>> =
            products.iter().map(|one| request(one, LOW, 2)).collect();
        // One in a hundred of the visits; a thousandth of them, but all of the errors
        requests.push(request("GET /cart", LOW, 20));
        requests.push(request("GET /checkout", ERROR, 1));
        // Not one in a hundred
        requests.push(request("GET /about", LOW, 9));
        let expected = [("GET /<*>", 1009), ("GET /cart", 20), ("GET /checkout", 1)];
        assert_eq!(
            shown(&requests),
            expected.map(|(row, count)| (row.to_owned(), count))
        );
    }

    /// None of the users is seen often, but all of them together are.
    #[test]
    fn a_folder_among_the_products_stands_out() {
        let products: Vec<String> = (products(500).iter())
            .map(|one| one.replace("/product/", "/"))
            .collect();
        let users: Vec<String> = (0..200).map(|n| format!("GET /user/ab{n}cd")).collect();
        let requests: Vec<Request<'_>> = (products.iter().map(|one| request(one, LOW, 2)))
            .chain(users.iter().map(|one| request(one, LOW, 1)))
            .collect();
        let expected = [("GET /<*>", 1000), ("GET /user/<*>", 200)];
        assert_eq!(
            shown(&requests),
            expected.map(|(row, count)| (row.to_owned(), count))
        );
    }

    /// A few lucky products are not pages.
    #[test]
    fn a_product_seen_three_times_does_not_stand_out() {
        let products = products(150);
        let requests: Vec<Request<'_>> = (products.iter().enumerate())
            .map(|(n, one)| request(one, WARNING, if n < 5 { 3 } else { 1 }))
            .collect();
        assert_eq!(shown(&requests), [("GET /product/<*>".to_owned(), 160)]);
    }

    #[test]
    fn identifiers_are_values_and_versions_are_not() {
        let requests = [
            request("GET /api/v1/user/ab12/orders", LOW, 1),
            request("GET /api/v1/user/cd34/orders", LOW, 1),
            request("GET /api/v1/user/cd34/invoices", LOW, 1),
            request("GET /api/v2/user/ef56/orders", LOW, 1),
            request("GET /api/v2/user/home", LOW, 1),
        ];
        let expected = [
            ("GET /api/v1/user/<*>/invoices", 1),
            ("GET /api/v1/user/<*>/orders", 2),
            // Only one identifier: nothing says that it is one
            ("GET /api/v2/user/ef56/orders", 1),
            ("GET /api/v2/user/home", 1),
        ];
        assert_eq!(
            shown(&requests),
            expected.map(|(row, count)| (row.to_owned(), count))
        );
    }

    /// Two errors among hundreds of identifiers are not two rows, and a busy one is not a page.
    #[test]
    fn identifiers_do_not_stand_out() {
        let orders: Vec<String> = (0..300)
            .map(|n| format!("GET /user/ab{n}cd/orders"))
            .collect();
        let mut requests: Vec<Request<'_>> =
            orders.iter().map(|one| request(one, LOW, 1)).collect();
        requests[7] = request(&orders[7], ERROR, 1);
        requests[8] = request(&orders[8], ERROR, 1);
        requests[9] = request(&orders[9], LOW, 90);
        assert_eq!(shown(&requests), [("GET /user/<*>/orders".to_owned(), 389)]);
    }

    /// Every request is in one row, whatever the order; there are never too many rows.
    #[test]
    fn the_rows_are_a_partition_that_does_not_depend_on_the_order() {
        // 60 × 60 × 2 paths: no place has more than a hundred segments, but there are 7 200 of them
        let letter = |n: usize| {
            format!(
                "{}{}",
                char::from(b'a' + (n / 26) as u8),
                char::from(b'a' + (n % 26) as u8)
            )
        };
        let messages: Vec<String> = (0..7_200)
            .map(|n| {
                let end = ["", "/edit"][n % 2];
                format!("GET /{}/{}{end}", letter(n / 2 % 60), letter(n / 120))
            })
            .collect();
        let requests: Vec<Request<'_>> = (messages.iter().enumerate())
            .map(|(n, one)| request(one, n % LEVELS, 1 + n % 7))
            .collect();
        let rows = routes(&requests, 100);
        assert!(rows.len() <= MOST_ROWS, "{}", rows.len());
        assert!(rows.iter().all(|row| row.members.is_sorted()));
        let mut all: Vec<usize> = rows.iter().flat_map(|row| row.members.clone()).collect();
        all.sort_unstable();
        assert_eq!(all, (0..requests.len()).collect::<Vec<_>>());
        let mut turned = requests.clone();
        turned.reverse();
        assert_eq!(shown(&requests), shown(&turned));
    }

    #[test]
    fn the_rows_are_in_the_order_of_the_requests() {
        let messages = ["GET /b", "POST /a", "GET /x1", "GET /a", "GET /w2", "GET /"];
        let requests = messages.map(|one| request(one, LOW, 1));
        let members: Vec<Vec<usize>> = (routes(&requests, 100).into_iter())
            .map(|row| row.members)
            .collect();
        assert_eq!(members, [vec![0], vec![1], vec![2, 4], vec![3], vec![5]]);
    }

    /// However few constants a place may have, `GET` and `POST` stay apart.
    #[test]
    fn the_method_is_never_a_value() {
        let messages = ["GET /a", "HEAD /b", "POST /a", "PUT /b", "GET /c"];
        let requests = messages.map(|one| request(one, LOW, 1));
        let rows = split(&requests, &Paths::new(&requests), Limits { children: 1 });
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|row| !row.values.contains(&0)));
    }

    #[test]
    fn a_very_long_path_is_read_in_time() {
        let long = format!("GET {}", "/a".repeat(30_000));
        let other = format!("GET {}", "/b".repeat(30_000));
        let requests = [request(&long, LOW, 1), request(&other, LOW, 1)];
        assert_eq!(routes(&requests, 100).len(), 2);
    }

    #[test]
    fn chance_is_three_standard_deviations() {
        for (median, least) in [(0, 0), (1, 4), (2, 7), (4, 10), (9, 18), (100, 200)] {
            assert!(is_more_than(least, median), "{least} {median}");
            assert!(
                least == 0 || !is_more_than(least - 1, median),
                "{least} {median}"
            );
        }
    }
}
