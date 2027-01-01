//! Production parity of the Accuracy Lab's engine adapter (test-only).
//!
//! The lab (`tests/accuracy_lab.rs`) clusters bare messages through
//! `tests/support/accuracy_lab/adapter.rs`. These tests compile the same adapter file inside the
//! binary and check, on controlled logs, that it gives what the real reading path gives:
//!
//! 1. store level: the log is read by the real parser into the real store (`depo::metinden`),
//!    and every record's final Drain cluster (`AltGrup::kume` of its subgroup) and every
//!    cluster's final pattern must equal the adapter's, run on the same messages in the same
//!    order;
//! 2. report level: with one level and no exception, every report row is one Drain cluster, so
//!    the rows' (pattern, count) pairs must equal the adapter's clusters. With several levels a
//!    cluster may become several rows; that case checks only that the counts add up.
//!
//! Nothing here changes production code; this module is compiled only for tests.

#[path = "../tests/support/accuracy_lab/adapter.rs"]
#[allow(dead_code)]
pub(crate) mod adapter;

#[path = "../tests/support/accuracy_lab/loghub.rs"]
#[allow(dead_code)]
pub(crate) mod loghub;

use std::collections::BTreeMap;

use crate::depo;
use crate::drain::Settings;
use crate::rapor::{Ozet, RaporAyarlari};

/// A Laravel log of `messages`, one record per message, with `level` per record.
fn log_of(messages: &[(&str, &str)]) -> String {
    messages
        .iter()
        .enumerate()
        .map(|(i, (level, message))| {
            format!(
                "[2026-10-24 10:{:02}:{:02}] production.{level}: {message}\n",
                i / 60 % 60,
                i % 60
            )
        })
        .collect()
}

/// Store-level parity; returns the adapter's run for further checks.
fn assert_store_parity(name: &str, records: &[(&str, &str)]) -> adapter::EngineRun {
    let messages: Vec<&str> = records.iter().map(|(_, m)| *m).collect();
    assert_text_parity(name, &log_of(records), &messages)
}

/// Store-level parity of a raw log `text` whose records carry, in order, the messages
/// `messages` (what the parser keeps: no context, no continuation lines).
fn assert_text_parity(name: &str, text: &str, messages: &[&str]) -> adapter::EngineRun {
    assert_text_parity_with(name, text, messages, &Settings::default())
}

/// `assert_text_parity` with other engine settings: the store reads the log with them, the
/// adapter clusters with them.
fn assert_text_parity_with(
    name: &str,
    text: &str,
    messages: &[&str],
    settings: &Settings,
) -> adapter::EngineRun {
    let store = depo::metinden_ayarlarla(text, settings);
    let lab = adapter::run(messages, settings);

    assert_eq!(store.kayit_sayisi(), messages.len(), "{name}: record count");
    let subgroups = store.alt_gruplar();
    let store_assignment: Vec<usize> = store
        .kayitlar()
        .map(|(_, subgroup)| subgroups[subgroup as usize].kume())
        .collect();
    assert_eq!(
        store_assignment, lab.assignment,
        "{name}: final cluster per record"
    );
    let store_patterns: Vec<String> = store.kumeler().iter().map(|c| c.text()).collect();
    assert_eq!(store_patterns, lab.patterns, "{name}: final patterns");
    let store_masked: Vec<&str> = store.maskeli_mesajlar();
    assert_eq!(
        store_masked, lab.masked_texts,
        "{name}: masked message numbering"
    );
    lab
}

/// Report-level parity for logs with one level and no exception.
fn assert_report_parity(name: &str, records: &[(&str, &str)], lab: &adapter::EngineRun) {
    let ozet = Ozet::metinden("parity.log", &log_of(records), &RaporAyarlari::default()).unwrap();
    let mut rows: Vec<(String, usize)> = ozet
        .analiz
        .satirlar
        .iter()
        .map(|row| (row.kalip.clone(), row.adet))
        .collect();
    rows.sort();
    let mut sizes: BTreeMap<usize, usize> = BTreeMap::new();
    for &cluster in &lab.assignment {
        *sizes.entry(cluster).or_default() += 1;
    }
    let mut clusters: Vec<(String, usize)> = sizes
        .into_iter()
        .map(|(cluster, n)| (lab.patterns[cluster].clone(), n))
        .collect();
    clusters.sort();
    assert_eq!(rows, clusters, "{name}: report rows are the clusters");
    assert_eq!(
        ozet.analiz.kalip_sayisi,
        lab.patterns.len(),
        "{name}: pattern count"
    );
}

fn error(messages: &[&'static str]) -> Vec<(&'static str, &'static str)> {
    messages.iter().map(|m| ("ERROR", *m)).collect()
}

fn owned_error(messages: &[String]) -> Vec<(&str, &str)> {
    messages.iter().map(|m| ("ERROR", m.as_str())).collect()
}

/// A word of letters only, different for every `i`.
fn word(mut i: usize) -> String {
    let mut text = String::new();
    loop {
        text.push(char::from(b'a' + (i % 26) as u8));
        i /= 26;
        if i == 0 {
            break;
        }
    }
    text + "word"
}

/// The assignment with clusters renumbered by first appearance: equal partitions give equal
/// vectors whatever the cluster numbers.
fn partition(assignment: &[usize]) -> Vec<usize> {
    let mut numbers = BTreeMap::new();
    assignment
        .iter()
        .map(|&cluster| {
            let next = numbers.len();
            *numbers.entry(cluster).or_insert(next)
        })
        .collect()
}

/// The single-level scenarios: (name, messages).
fn scenarios() -> Vec<(&'static str, Vec<String>)> {
    let s = |items: &[&str]| items.iter().map(|m| (*m).to_owned()).collect::<Vec<_>>();
    let users: Vec<String> = ["alice", "bob", "carol", "dave", "erin", "frank"]
        .iter()
        .map(|u| format!("Unknown user: {u}"))
        .collect();
    let mut many_users: Vec<String> = (0..130)
        .map(|i| format!("Unknown user: user_{i}x"))
        .collect();
    many_users.extend(s(&["Cache cleared", "Unknown user: zed"]));
    // Letter-only words are not taken for variables at once: each opens its own cluster until a
    // position of the leaf has more than `max_children` values; then the second pass merges them
    let mut letter_words: Vec<String> = (0..130)
        .map(|i| format!("Unknown user: {}", word(i)))
        .collect();
    letter_words.insert(40, "Cache cleared".to_owned());
    letter_words.push(format!("Unknown user: {}", word(3)));
    let proxies: Vec<String> = (0..120)
        .map(|i| format!("Cannot reach {} via {} proxy", word(i), word(i * 3 + 900)))
        .collect();
    let mut reversed = users.clone();
    reversed.extend(s(&[
        "Session expired for admin",
        "Session expired for guest",
    ]));
    reversed.reverse();
    vec![
        ("single message", s(&["Cache cleared"])),
        ("identical messages", s(&["Cache cleared"; 4])),
        (
            "numbers masked",
            s(&[
                "User 1 logged in",
                "User 22 logged in",
                "User 333 logged in",
            ]),
        ),
        (
            "two templates interleaved",
            s(&[
                "User 1 logged in",
                "Order 9 shipped",
                "User 2 logged in",
                "Order 10 shipped",
                "User 3 logged in",
            ]),
        ),
        ("words vary: second pass", users),
        ("same words reversed", reversed),
        (
            "mask collision",
            s(&[
                "Request failed with status code 404",
                "Request failed with status code 500",
                "Request failed with status code 404",
            ]),
        ),
        (
            "turkish login and logout",
            s(&[
                "Kullanıcı 7 giriş yaptı",
                "Kullanıcı 8 çıkış yaptı",
                "Kullanıcı 9 giriş yaptı",
                "Kullanıcı 10 çıkış yaptı",
            ]),
        ),
        (
            "different token counts",
            s(&[
                "Job failed",
                "Job failed after retry",
                "Job failed after 3 retries",
                "Job failed",
            ]),
        ),
        (
            "addresses and ids",
            s(&[
                "Call https://api.example.test/v1/a failed for ali@example.test",
                "Call https://api.example.test/v2/b failed for veli@example.test",
                "Token 3f2b8c1e-9d4a-4e7b-8a6f-1c2d3e4f5a6b expired at 2026-10-24 10:00:00",
                "Token 0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d expired at 2026-10-25 11:30:00",
                "Connection to 10.0.0.12 refused",
                "Connection to 10.0.0.13 refused",
                "View /var/www/app/resources/views/home.blade.php missing",
            ]),
        ),
        ("more variants than max_children", many_users),
        ("second pass merges letter words", letter_words),
        ("second pass with two variable positions", proxies),
        (
            "glued digits stay literal",
            s(&[
                "Worker w1 stopped",
                "Worker w2 stopped",
                "Worker w3 stopped",
                "Disk sda1 full",
            ]),
        ),
    ]
}

#[test]
fn adapter_matches_the_store_and_the_report() {
    let all = scenarios();
    assert!(all.len() >= 12);
    let mut regrouped = Vec::new();
    for (name, messages) in &all {
        let records = owned_error(messages);
        let lab = assert_store_parity(name, &records);
        assert_report_parity(name, &records, &lab);
        if partition(&lab.first_pass_assignment) != partition(&lab.assignment) {
            assert!(lab.second_pass, "{name}: only a second pass regroups");
            regrouped.push(*name);
        }
    }
    // The second-pass rule of the adapter is checked against the store only if some scenario
    // regroups records in the second pass
    assert_eq!(
        regrouped,
        [
            "second pass merges letter words",
            "second pass with two variable positions"
        ]
    );
}

#[test]
fn levels_split_rows_but_not_clusters() {
    let records = [
        ("ERROR", "User 1 logged in"),
        ("INFO", "User 2 logged in"),
        ("ERROR", "User 3 logged in"),
        ("WARNING", "Cache cleared"),
        ("INFO", "Cache cleared"),
    ];
    let lab = assert_store_parity("mixed levels", &records);
    let ozet = Ozet::metinden("parity.log", &log_of(&records), &RaporAyarlari::default()).unwrap();
    let rows = &ozet.analiz.satirlar;
    assert_eq!(lab.patterns.len(), 2);
    assert!(rows.len() >= lab.patterns.len());
    assert_eq!(rows.iter().map(|r| r.adet).sum::<usize>(), records.len());
}

#[test]
fn legacy_messages_match_the_store() {
    // The legacy set's messages that the Laravel header parser keeps unchanged: no control
    // characters, no surrounding spaces, no context JSON, not empty.
    let text = include_str!("../tests/data/accuracy.txt");
    let messages: Vec<&str> = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("== "))
        .filter(|l| !l.contains("\\x") && !l.contains("\\e") && !l.contains(" {\""))
        .filter(|l| l.trim() == *l && !l.chars().any(char::is_control))
        .collect();
    assert!(
        messages.len() > 150,
        "{} legacy messages usable",
        messages.len()
    );
    assert_store_parity("legacy messages", &error(&messages));
}

/// Faz 02A, semantic codes: the store masks and clusters with the setting as the adapter does,
/// on the legacy messages and on messages with every family of codes.
#[test]
fn semantic_codes_match_the_store() {
    let settings = Settings {
        semantic_codes: true,
        ..Settings::default()
    };
    let text = include_str!("../tests/data/accuracy.txt");
    let mut messages: Vec<&str> = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("== "))
        .filter(|l| !l.contains("\\x") && !l.contains("\\e") && !l.contains(" {\""))
        .filter(|l| l.trim() == *l && !l.chars().any(char::is_control))
        .collect();
    let coded = [
        "HTTP request to https://api.catalog.test/v1/products/15 returned status 404",
        "HTTP request to https://api.payments.test/v1/charges returned status 500",
        "HTTP request to https://api.payments.test/v1/charges returned status 503",
        "HTTP request to https://api.catalog.test/v1/products/99 returned status 404",
        "Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3",
        "Retrying transaction after SQLSTATE[HY000] (1205) attempt 2 of 3",
        "Import row 15 rejected: SQLSTATE[23000] code 1062",
        "Import row 17 rejected: SQLSTATE[23000] code 1452",
        "cURL error 28: Operation timed out after 5001 milliseconds",
        "cURL error 7: Operation timed out after 5001 milliseconds",
        "SMTP error 550 for ayse@example.test: mailbox unavailable",
        "SMTP error 421 for ayse@example.test: mailbox unavailable",
        "User 404 not found",
        "User 500 not found",
    ];
    // Twice, so that the cache of the clusterer is used too
    messages.extend(coded);
    messages.extend(coded);
    let records = error(&messages);
    let lab = assert_text_parity_with("semantic codes", &log_of(&records), &messages, &settings);
    let n = messages.len();
    let cluster = |offset: usize| lab.assignment[n - coded.len() + offset];
    assert_eq!(cluster(0), cluster(3), "same HTTP 404");
    assert_ne!(cluster(0), cluster(1), "404 and 500");
    assert_ne!(cluster(1), cluster(2), "500 and 503");
    assert_ne!(cluster(4), cluster(5), "SQLSTATE 40001 and HY000");
    assert_ne!(cluster(6), cluster(7), "driver code 1062 and 1452");
    assert_ne!(cluster(8), cluster(9), "cURL 28 and 7");
    assert_ne!(cluster(10), cluster(11), "SMTP 550 and 421");
    assert_eq!(cluster(12), cluster(13), "user IDs are not codes");
}

/// Faz 02B, structured context (alone and with semantic codes): the store masks and clusters
/// with the settings as the adapter does.
#[test]
fn structured_context_matches_the_store() {
    let messages = [
        r#"203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 200 1532 18ms"#,
        r#"198.51.100.7 "GET /api/v1/orders/16 HTTP/1.1" 200 1498 22ms"#,
        r#"203.0.113.5 "GET /api/v1/orders/999999 HTTP/1.1" 404 112 4ms"#,
        r#"Validation failed: {"field": "email", "rule": "required"}"#,
        r#"Validation failed: {"field": "slug", "rule": "unique"}"#,
        r#"Order created {"order_id":15,"user_id":381}"#,
        r#"Order created {"order_id":17,"user_id":12,"coupon":"YAZ10"}"#,
        r#"Order deleted {"order_id":18,"user_id":381}"#,
        "HTTP request to https://api.test/v1/x returned status 404",
        "HTTP request to https://api.test/v1/x returned status 500",
    ];
    for semantic_codes in [false, true] {
        let settings = Settings {
            semantic_codes,
            structured_context: true,
            ..Settings::default()
        };
        let mut all: Vec<&str> = messages.to_vec();
        all.extend(messages);
        // Monolog JSON lines: in Laravel's text format a trailing ` {...}` is the context, which
        // the parser splits off (policy P10); here the whole text is the message
        let log: String = all
            .iter()
            .enumerate()
            .map(|(i, message)| {
                format!(
                    "{{\"message\":{},\"context\":{{}},\"level\":400,\"level_name\":\"ERROR\",\
                     \"channel\":\"local\",\"datetime\":\"2026-10-24T09:02:{i:02}.000000+00:00\",\
                     \"extra\":{{}}}}\n",
                    serde_json::to_string(message).unwrap()
                )
            })
            .collect();
        let lab = assert_text_parity_with("structured context", &log, &all, &settings);
        let a = &lab.assignment;
        assert_eq!(a[0], a[1], "same access status");
        assert_ne!(a[0], a[2], "200 and 404");
        assert_ne!(a[3], a[4], "required and unique");
        assert_eq!(a[5], a[6], "an extra JSON key");
        assert_ne!(a[5], a[7], "created and deleted");
        assert_eq!(
            a[8] == a[9],
            !semantic_codes,
            "semantic codes only with their setting"
        );
    }
}

#[test]
fn context_multiline_exception_and_json_logs() {
    // Laravel text with context JSON: the parser keeps the message before ` {"`
    let context: String = [
        r#"[2026-10-24 10:00:00] production.INFO: User 381 logged in {"ip":"203.0.113.24"}"#,
        r#"[2026-10-24 10:00:01] production.INFO: User 7 logged in {"ip":"198.51.100.7","agent":"x"}"#,
        r#"[2026-10-24 10:00:02] production.INFO: Cache cleared"#,
        r#"[2026-10-24 10:00:03] production.INFO: User 15 logged out {"ip":"203.0.113.24"}"#,
    ]
    .iter()
    .map(|line| format!("{line}\n"))
    .collect();
    let lab = assert_text_parity(
        "context",
        &context,
        &[
            "User 381 logged in",
            "User 7 logged in",
            "Cache cleared",
            "User 15 logged out",
        ],
    );
    assert!(lab.masked_texts.iter().all(|t| !t.contains("{\"")));

    // Multiline records and exceptions: continuation lines and the stack trace are not part of
    // the message; the exception fingerprint may split report rows, not clusters
    let exception = |class: &str, file: &str| {
        format!(
            "{{\"exception\":\"[object] ({class}(code: 0): Payment failed at {file}:12)\n\
             [stacktrace]\n#0 {file}(12): charge()\n#1 {{main}}\n\"}} \n"
        )
    };
    let multiline = format!(
        "[2026-10-24 10:00:00] production.ERROR: Payment 1 failed {}\
         [2026-10-24 10:00:01] production.ERROR: Payment 2 failed {}\
         [2026-10-24 10:00:02] production.WARNING: Slow query took 120ms\n\
         select * from orders\n\
         where id = 5\n\
         [2026-10-24 10:00:03] production.ERROR: Payment 3 failed {}",
        exception("RuntimeException", "/var/www/app/Pay.php"),
        exception("LogicException", "/var/www/app/Gate.php"),
        exception("RuntimeException", "/var/www/app/Pay.php"),
    );
    let lab = assert_text_parity(
        "multiline and exception",
        &multiline,
        &[
            "Payment 1 failed",
            "Payment 2 failed",
            "Slow query took 120ms",
            "Payment 3 failed",
        ],
    );
    let ozet = Ozet::metinden("parity.log", &multiline, &RaporAyarlari::default()).unwrap();
    assert_eq!(lab.patterns.len(), 2);
    assert_eq!(ozet.analiz.kalip_sayisi, lab.patterns.len());
    let rows = &ozet.analiz.satirlar;
    assert_eq!(rows.iter().map(|r| r.adet).sum::<usize>(), 4);
    // Two exception classes in one cluster: more rows than clusters
    assert!(rows.len() > lab.patterns.len(), "{} rows", rows.len());

    // Monolog JSON lines: the message is the "message" field, without the context
    let json_log: String = [
        ("Kullanıcı 381 giriş yaptı", "INFO"),
        ("Kullanıcı 7 giriş yaptı", "INFO"),
        ("Queue default has 12 pending jobs", "WARNING"),
        ("Kullanıcı 9 çıkış yaptı", "INFO"),
    ]
    .iter()
    .enumerate()
    .map(|(i, (message, level))| {
        format!(
            "{{\"message\":\"{message}\",\"context\":{{\"ip\":\"203.0.113.{i}\"}},\
             \"level\":200,\"level_name\":\"{level}\",\"channel\":\"local\",\
             \"datetime\":\"2026-10-24T09:02:1{i}.123456+00:00\",\"extra\":{{}}}}\n"
        )
    })
    .collect();
    assert_text_parity(
        "monolog json",
        &json_log,
        &[
            "Kullanıcı 381 giriş yaptı",
            "Kullanıcı 7 giriş yaptı",
            "Queue default has 12 pending jobs",
            "Kullanıcı 9 çıkış yaptı",
        ],
    );
}
