//! The semantic guard (experimental, Faz 02A): masking with semantic codes and Drain with
//! `Settings::semantic_codes`, together, as the store runs them.

use std::rc::Rc;

use super::*;
use crate::mask::{mask_semantic, mask_with};

fn semantic() -> Settings {
    Settings {
        semantic_codes: true,
        ..Settings::default()
    }
}

/// Masks (with or without semantic codes, as `settings` says) and clusters the messages the way
/// the store does, second pass included; returns the final cluster of each message and the
/// final patterns.
fn run(settings: &Settings, messages: &[&str]) -> (Vec<usize>, Vec<String>) {
    let masked: Vec<Rc<str>> = messages
        .iter()
        .map(|m| Rc::from(mask_semantic(m, settings.detect()).as_ref()))
        .collect();
    let pass = |clusterer: &mut Clusterer| -> Vec<usize> {
        masked
            .iter()
            .enumerate()
            .map(|(i, m)| clusterer.add(i, m))
            .collect()
    };
    let mut clusterer = Clusterer::new(settings.clone());
    let mut assignment = pass(&mut clusterer);
    if clusterer.needs_second_pass() {
        clusterer = clusterer.second_pass();
        assignment = pass(&mut clusterer);
    }
    let patterns = clusterer.clusters().iter().map(Cluster::text).collect();
    (assignment, patterns)
}

/// Number of different clusters the messages end in.
fn clusters_of(settings: &Settings, messages: &[&str]) -> usize {
    let (assignment, _) = run(settings, messages);
    let mut ids = assignment.clone();
    ids.sort_unstable();
    ids.dedup();
    ids.len()
}

#[test]
fn same_code_merges() {
    let cases: [&[&str]; 4] = [
        &[
            "HTTP request to https://api.catalog.test/v1/products/15 returned status 404",
            "HTTP request to https://api.shipping.test/v2/labels/381 returned status 404",
        ],
        &[
            "SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry for user 381",
            "SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry for user 15",
        ],
        &[
            "cURL error 28: Operation timed out after 5001 milliseconds",
            "cURL error 28: Operation timed out after 30000 milliseconds",
        ],
        &[
            "SMTP error 550 for ayse@example.test: mailbox unavailable",
            "SMTP error 550 for can@example.test: mailbox unavailable",
        ],
    ];
    for messages in cases {
        assert_eq!(clusters_of(&semantic(), messages), 1, "{messages:?}");
    }
    let (_, patterns) = run(&semantic(), cases[0]);
    assert_eq!(patterns, ["HTTP request to <URL> returned status 404"]);
}

#[test]
fn different_codes_do_not_merge() {
    let cases: [&[&str]; 7] = [
        &[
            "HTTP request returned status code 404: {\"error\":\"not_found\",\"id\":15}",
            "HTTP request returned status code 500: {\"error\":\"internal\",\"trace\":\"a1\"}",
        ],
        &[
            "HTTP request to https://api.payments.test/v1/charges returned status 500",
            "HTTP request to https://api.payments.test/v1/charges returned status 503",
        ],
        &[
            "Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3",
            "Retrying transaction after SQLSTATE[HY000] (1205) attempt 1 of 3",
        ],
        &[
            "Import row 15 rejected: SQLSTATE[23000] code 1062",
            "Import row 17 rejected: SQLSTATE[23000] code 1452",
        ],
        &[
            "Quote failed: cURL error 6: request to carrier aborted",
            "Quote failed: cURL error 7: request to carrier aborted",
            "Quote failed: cURL error 28: request to carrier aborted",
        ],
        &[
            "SMTP error 421 for ayse@example.test: try again later",
            "SMTP error 550 for ayse@example.test: try again later",
        ],
        &[
            "Gateway HTTP status 500 for message 15 after retry",
            "Gateway SMTP status 500 for message 15 after retry",
        ],
    ];
    for messages in cases {
        assert_eq!(
            clusters_of(&semantic(), messages),
            messages.len(),
            "{messages:?}"
        );
        // The default engine merges every one of these pairs: what the guard changes
        assert_eq!(
            clusters_of(&Settings::default(), messages),
            1,
            "{messages:?}"
        );
    }
}

#[test]
fn ordinary_numbers_still_merge() {
    // Not codes: user IDs, ports, latencies, attempts merge as before
    let cases: [&[&str]; 4] = [
        &["User 404 not found", "User 500 not found"],
        &[
            "Connection refused on port 500",
            "Connection refused on port 404",
        ],
        &["Payment API latency 404ms", "Payment API latency 512ms"],
        &[
            "Order status 404 changed by admin",
            "Order status 500 changed by admin",
        ],
    ];
    for messages in cases {
        assert_eq!(clusters_of(&semantic(), messages), 1, "{messages:?}");
    }
}

/// More than `max_children` different values at one position make it variable and start a
/// second pass; the codes survive it and never become wildcards.
#[test]
fn codes_survive_the_second_pass() {
    // Three tokens: one differing name is 2/3 < 0.7, so the names merge only once their position
    // is variable
    let mut owned: Vec<String> = (0..150)
        .map(|i| format!("HTTP 404 {}", super_name(i)))
        .collect();
    owned.extend((0..150).map(|i| format!("HTTP 500 {}", super_name(i))));
    let messages: Vec<&str> = owned.iter().map(String::as_str).collect();

    let masked: Vec<Rc<str>> = messages
        .iter()
        .map(|m| Rc::from(mask_with(m, true).as_ref()))
        .collect();
    let mut first = Clusterer::new(semantic());
    for (i, m) in masked.iter().enumerate() {
        first.add(i, m);
    }
    assert!(
        first.needs_second_pass(),
        "the job name position is variable"
    );

    let (assignment, patterns) = run(&semantic(), &messages);
    assert_eq!(patterns, ["HTTP 404 <*>", "HTTP 500 <*>"]);
    assert!(assignment[..150].iter().all(|&c| c == assignment[0]));
    assert!(assignment[150..].iter().all(|&c| c == assignment[150]));
    assert_ne!(assignment[0], assignment[150]);
}

/// Where more than `max_children` values stand in the place of a code, they are values, not codes:
/// one pattern, as without the setting, and not one for every value. Real codes at another
/// position of the same messages stay apart.
#[test]
fn a_position_with_countless_codes_is_not_guarded() {
    let settings = Settings {
        structured_context: true,
        ..semantic()
    };
    let owned: Vec<String> = (0..400)
        .map(|i| {
            let status = if i % 2 == 0 { 404 } else { 500 };
            format!(
                r#"HTTP {status} from hook {{"event": "{}", "n": 7}}"#,
                super_name(i)
            )
        })
        .collect();
    let messages: Vec<&str> = owned.iter().map(String::as_str).collect();
    let (assignment, patterns) = run(&settings, &messages);
    assert_eq!(
        patterns,
        [
            r#"HTTP 404 from hook {"event": <*> "n": <NUM>}"#,
            r#"HTTP 500 from hook {"event": <*> "n": <NUM>}"#,
        ]
    );
    assert!(assignment.iter().enumerate().all(|(i, &c)| c == i % 2));
    // Up to `max_children` of them are events
    let (_, patterns) = run(&settings, &messages[..60]);
    assert_eq!(patterns.len(), 60);
}

/// In a full leaf the messages that resemble no cluster go to an overflow cluster; with semantic
/// codes, to the overflow cluster of their own codes.
#[test]
fn overflow_clusters_keep_codes_apart() {
    // Classic threshold: with the flexible one, positions with more than two values would turn
    // variable and the leaf would never fill
    let settings = Settings {
        max_children: 2,
        flexible_threshold: false,
        ..semantic()
    };
    // Fill the leaf: `LEAF_FACTOR × max_children` clusters with nothing in common but the head
    let mut owned: Vec<String> = (0..LEAF_FACTOR * settings.max_children)
        .map(|i| {
            let n = super_name(i);
            format!("Probe {n} {n}{n} {n}{n}{n} {n}{n}{n}{n} status")
        })
        .collect();
    owned.push("Probe failed: request returned status code 404".to_owned());
    owned.push("Probe failed: request returned status code 500".to_owned());
    owned.push("Probe failed: request returned status code 404".to_owned());
    let messages: Vec<&str> = owned.iter().map(String::as_str).collect();
    let (assignment, patterns) = run(&settings, &messages);
    let n = messages.len();
    assert_eq!(assignment[n - 3], assignment[n - 1]);
    assert_ne!(assignment[n - 3], assignment[n - 2]);
    assert!(patterns[assignment[n - 3]].ends_with("status code 404"));
    assert!(patterns[assignment[n - 2]].ends_with("status code 500"));
}

#[test]
fn a_code_on_one_side_only_keeps_messages_apart() {
    // `status 999` is not a valid HTTP status: it is masked, so it is not a code
    assert_eq!(
        clusters_of(
            &semantic(),
            &[
                "HTTP request to https://a.test/x returned status 404",
                "HTTP request to https://a.test/x returned status 999",
            ]
        ),
        2
    );
}

#[test]
fn written_placeholders_are_words() {
    // A `<NUM>` or `<*>` written in a message is an ordinary word, never a code or a wildcard
    let (assignment, patterns) = run(
        &semantic(),
        &[
            "HTTP request returned status code <NUM> today",
            "HTTP request returned status code 404 today",
            "HTTP request returned status code <*> today",
        ],
    );
    assert_eq!(
        assignment.iter().filter(|&&c| c == assignment[1]).count(),
        1
    );
    assert!(
        patterns
            .iter()
            .any(|p| p.ends_with("status code 404 today"))
    );
}

#[test]
fn turkish_text_and_long_messages() {
    let long_tail = "ğ ".repeat(3_000);
    let a = format!("Ödeme isteği başarısız oldu: status code 404 {long_tail}");
    let b = format!("Ödeme isteği başarısız oldu: status code 500 {long_tail}");
    let c = format!("Ödeme isteği başarısız oldu: status code 404 {long_tail}");
    let (assignment, _) = run(&semantic(), &[&a, &b, &c]);
    assert_eq!(assignment[0], assignment[2]);
    assert_ne!(assignment[0], assignment[1]);
}

/// The default engine does not look for codes at all: its masked texts and clusters are those
/// of `mask`.
#[test]
fn default_engine_is_unchanged() {
    let messages = [
        "HTTP request returned status code 404: {\"id\":15}",
        "Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3",
        "cURL error 28: Operation timed out after 5001 milliseconds",
    ];
    for m in messages {
        assert_eq!(mask_with(m, false), crate::mask::mask(m));
    }
    let defaults = Settings::default();
    assert!(!defaults.semantic_codes);
}

/// A three-letter, digit-free name (as `tests::name`).
fn super_name(i: usize) -> String {
    [i / 676, i / 26, i]
        .iter()
        .map(|digit| char::from(b'a' + (digit % 26) as u8))
        .collect()
}

/// Faz 02B: structured context alone.
fn context() -> Settings {
    Settings {
        structured_context: true,
        ..Settings::default()
    }
}

#[test]
fn same_event_with_another_json_key_joins() {
    let messages = [
        r#"Order created {"order_id":15,"user_id":381}"#,
        r#"Order created {"order_id":16,"user_id":7}"#,
        r#"Order created {"order_id":17,"user_id":12,"coupon":"YAZ10"}"#,
        r#"Order deleted {"order_id":18,"user_id":381}"#,
        r#"Order deleted {"user_id":9,"order_id":19}"#,
    ];
    let (assignment, patterns) = run(&context(), &messages);
    assert_eq!(assignment[0], assignment[1]);
    assert_eq!(
        assignment[0], assignment[2],
        "an extra key is the same event"
    );
    assert_eq!(assignment[3], assignment[4], "key order does not split");
    assert_ne!(assignment[0], assignment[3], "created and deleted");
    assert_eq!(patterns[assignment[0]], "Order created <*>");
    // Without the setting the extra key splits the event (the Faz 02B target, ml-032)
    let (default, _) = run(&Settings::default(), &messages);
    assert_ne!(default[0], default[2]);
}

#[test]
fn json_rule_is_an_identity_but_the_field_is_not() {
    let messages = [
        r#"Validation failed: {"field": "email", "rule": "required"}"#,
        r#"Validation failed: {"field": "name", "rule": "required"}"#,
        r#"Validation failed: {"field": "email", "rule": "unique"}"#,
        r#"Validation failed: {"field": "slug", "rule": "unique"}"#,
    ];
    let (assignment, patterns) = run(&context(), &messages);
    assert_eq!(assignment[0], assignment[1]);
    assert_eq!(assignment[2], assignment[3]);
    assert_ne!(assignment[0], assignment[2], "required and unique");
    assert_eq!(
        patterns[assignment[0]],
        r#"Validation failed: {"field": <*> "rule": "required"}"#
    );
    let (default, _) = run(&Settings::default(), &messages);
    assert_eq!(
        default[0], default[2],
        "the default engine merges them (cl-021)"
    );
}

#[test]
fn access_log_status_is_kept_and_the_rest_varies() {
    let messages = [
        r#"203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 200 1532 18ms"#,
        r#"198.51.100.7 "GET /api/v1/orders/16 HTTP/1.1" 200 1498 22ms"#,
        r#"203.0.113.5 "GET /api/v1/orders/999999 HTTP/1.1" 404 112 4ms"#,
        r#"10.0.3.12 "GET /api/v1/orders/123456 HTTP/1.1" 404 112 6ms"#,
        r#"203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 500 312 3020ms"#,
    ];
    let (assignment, patterns) = run(&context(), &messages);
    assert_eq!(assignment[0], assignment[1]);
    assert_eq!(assignment[2], assignment[3]);
    assert_ne!(assignment[0], assignment[2]);
    assert_ne!(assignment[0], assignment[4]);
    assert_ne!(assignment[2], assignment[4]);
    assert_eq!(
        patterns[assignment[0]],
        r#"<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" 200 <NUM> <*>"#
    );
}

#[test]
fn event_values_inside_a_json_without_spaces_do_not_split() {
    // D044 stays in v1: the event inside a payload written without spaces is not an identity
    let messages = [
        r#"Webhook payload received {"event":"order.paid","id":15}"#,
        r#"Webhook payload received {"event":"order.refunded","id":16}"#,
        r#"Webhook payload received {"event":"order.paid","id":17,"retry":1}"#,
    ];
    let (assignment, _) = run(&context(), &messages);
    assert_eq!(assignment[0], assignment[1]);
    assert_eq!(assignment[0], assignment[2]);
}

#[test]
fn context_and_codes_are_independent() {
    let defaults = Settings::default();
    assert!(!defaults.structured_context);
    assert!(!defaults.detect().any());
    assert_eq!(
        context().detect(),
        crate::semantic::Detect {
            codes: false,
            context: true
        }
    );
    // Structured context alone does not keep the semantic codes of Faz 02A
    let messages = [
        "HTTP request to https://api.test/v1/x returned status 404",
        "HTTP request to https://api.test/v1/x returned status 500",
    ];
    let (assignment, _) = run(&context(), &messages);
    assert_eq!(assignment[0], assignment[1]);
    let (assignment, _) = run(&semantic(), &messages);
    assert_ne!(assignment[0], assignment[1]);
}

/// Faz 02B: a JSON event field and an access log status survive the second pass and never
/// become wildcards (as `codes_survive_the_second_pass`).
#[test]
fn context_survives_the_second_pass() {
    // Two or four differing words (ordinary words do not count as variable) keep the messages
    // below the threshold, until more than `max_children` values make their positions variable
    let mut owned: Vec<String> = Vec::new();
    for rule in ["required", "unique"] {
        owned.extend((0..150).map(|i| {
            let n = super_name(i);
            format!(r#"Rule {{"rule": "{rule}"}} {n} {n}"#)
        }));
    }
    for status in [200, 404] {
        owned.extend((0..150).map(|i| {
            let n = super_name(i);
            format!(r#"10.0.0.1 "GET /orders HTTP/1.1" {status} 12 3ms {n} {n} {n} {n}"#)
        }));
    }
    let messages: Vec<&str> = owned.iter().map(String::as_str).collect();
    let masked: Vec<Rc<str>> = messages
        .iter()
        .map(|m| Rc::from(mask_semantic(m, context().detect()).as_ref()))
        .collect();
    let mut first = Clusterer::new(context());
    for (i, m) in masked.iter().enumerate() {
        first.add(i, m);
    }
    assert!(first.needs_second_pass(), "the word positions are variable");

    let (assignment, patterns) = run(&context(), &messages);
    let clusters: Vec<usize> = assignment
        .chunks(150)
        .map(|block| {
            assert!(block.iter().all(|&c| c == block[0]), "{patterns:?}");
            block[0]
        })
        .collect();
    assert_eq!(
        patterns[clusters[0]],
        r#"Rule {"rule": "required"} <*> <*>"#
    );
    assert_eq!(patterns[clusters[1]], r#"Rule {"rule": "unique"} <*> <*>"#);
    assert_eq!(
        patterns[clusters[2]],
        r#"<IP> "GET /orders HTTP/<NUM>" 200 <NUM> 3ms <*> <*> <*> <*>"#
    );
    assert_eq!(
        patterns[clusters[3]],
        r#"<IP> "GET /orders HTTP/<NUM>" 404 <NUM> 3ms <*> <*> <*> <*>"#
    );
}
