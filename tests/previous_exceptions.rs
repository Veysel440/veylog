//! The exceptions that an exception wraps, which Laravel writes into the same record
//! (`[previous exception]`), are in every report. The program is really run.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{self, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

fn veylog(options: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_veylog"));
    command
        .env_remove("VEYLOG_LANG")
        .env_remove("VEYLOG_DIL")
        .args(["--lang", "en"])
        .args(options);
    command
}

/// A file of the test's own, with a name that no other test uses.
fn path(name: &str) -> PathBuf {
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("veylog-chain-{}-{number}-{name}", process::id()))
}

fn written(output: Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// Runs the program on a log and returns its report.
fn report(log: impl AsRef<[u8]>, options: &[&str]) -> String {
    let path = path("laravel.log");
    fs::write(&path, log).unwrap();
    let output = veylog(options).arg(&path).output().unwrap();
    fs::remove_file(&path).unwrap();
    written(output)
}

/// The exception of the first row in the JSON report.
fn exception(log: impl AsRef<[u8]>, options: &[&str]) -> serde_json::Value {
    let report = report(log, &[&["--format", "json"], options].concat());
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let rows = report["patterns"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{report}");
    rows[0]["exception"].clone()
}

/// A record in Laravel's format with the headers of its previous exceptions.
fn record(second: usize, previous: &[&str]) -> String {
    let trace = "[stacktrace]\n#0 /var/www/shop/app/Http/Controllers/CartController.php(40): App\\\\Services\\\\Payment->charge(0)\n#1 /var/www/shop/vendor/laravel/framework/src/Illuminate/Routing/Controller.php(54): App\\\\Http\\\\Controllers\\\\CartController->pay()\n#2 {main}\n";
    let mut record = format!(
        "[2026-12-30 11:{:02}:{:02}] production.ERROR: Order failed {{\"exception\":\"[object] (App\\\\Exceptions\\\\OrderFailed(code: 0): Order failed at /var/www/shop/app/Services/Payment.php:12)\n{trace}",
        second / 60,
        second % 60
    );
    for header in previous {
        record += &format!("\n[previous exception] [object] ({header})\n{trace}");
    }
    record + "\"} \n"
}

const QUERY: &str = r"Illuminate\\Database\\QueryException(code: 2002): SQLSTATE[HY000] gizli at /var/www/shop/vendor/laravel/framework/src/Illuminate/Database/Connection.php:825";
const PDO: &str = "PDOException(code: 2002): SQLSTATE[HY000] gizli at /var/www/shop/vendor/laravel/framework/src/Illuminate/Database/Connectors/Connector.php:66";
const REDIS: &str = "RedisException(code: 0): gizli at /var/www/shop/vendor/laravel/framework/src/Illuminate/Redis/Connection.php:9";

/// Four records of one error: three wrap a query error and its PDO error, one a Redis error.
fn two_chains() -> String {
    (0..4)
        .map(|i| match i {
            1 => record(i, &[REDIS]),
            _ => record(i, &[QUERY, PDO]),
        })
        .collect()
}

#[test]
fn every_format_shows_the_chains_of_an_error() {
    let log = two_chains();
    let chain = "QueryException (Connection.php:825) ← PDOException (Connector.php:66)";
    let text = report(&log, &[]);
    let lines: Vec<&str> = text.lines().collect();
    let first = (lines.iter().position(|line| line.contains(chain))).expect(&text);
    let label = lines[first].find("previous exception: ").unwrap();
    // The row, then what it wraps; each chain under the other
    assert!(lines[first - 1].contains("location: "), "{text}");
    assert_eq!(
        &lines[first][label..],
        format!("previous exception: {chain} ×3")
    );
    assert_eq!(
        lines[first + 1],
        format!(
            "{}RedisException (Connection.php:9) ×1",
            " ".repeat(label + "previous exception: ".len())
        )
    );
    let turkish = report(&log, &["--lang", "tr"]);
    assert!(
        turkish.contains(&format!("önceki istisna: {chain} ×3\n")),
        "{turkish}"
    );

    let markdown = report(&log, &["--format", "markdown"]);
    let expected =
        format!("— *previous exception:* `{chain}` ×3, `RedisException (Connection.php:9)` ×1 |");
    assert!(markdown.contains(&expected), "{markdown}");

    let html = report(&log, &["--format", "html"]);
    let expected = format!(
        "<dt>Previous exception</dt><dd class=\"find\">{chain} ×3, RedisException (Connection.php:9) ×1</dd>"
    );
    assert!(html.contains(&expected), "{html}");
    let turkish = report(&log, &["--format", "html", "--lang", "tr"]);
    assert!(turkish.contains("<dt>Önceki istisna</dt>"), "{turkish}");

    let file = |path: &str| format!("vendor/laravel/framework/src/Illuminate/{path}");
    assert_eq!(
        exception(&log, &[])["previous"],
        serde_json::json!({
            "values": [
                {
                    "exceptions": [
                        {
                            "class": "Illuminate\\Database\\QueryException",
                            "file": file("Database/Connection.php"),
                            "line": 825,
                        },
                        {
                            "class": "PDOException",
                            "file": file("Database/Connectors/Connector.php"),
                            "line": 66,
                        },
                    ],
                    "skipped": 0,
                    "count": 3,
                },
                {
                    "exceptions": [{
                        "class": "RedisException",
                        "file": file("Redis/Connection.php"),
                        "line": 9,
                    }],
                    "skipped": 0,
                    "count": 1,
                },
            ],
            "others": 0,
            "unlisted_records": 0,
        })
    );
    // What they said is not repeated anywhere
    for format in ["text", "json", "markdown", "html"] {
        let report = report(&log, &["--all", "--format", format]);
        assert!(!report.contains("gizli"), "{format}: {report}");
    }
}

/// The error is the same one with and without what it wraps, and a log without previous exceptions
/// has no new field or line.
#[test]
fn the_identity_of_an_error_does_not_change() {
    let plain: String = (0..3).map(|i| record(i, &[])).collect();
    let mixed: String = (0..3)
        .map(|i| record(i, [&[][..], &[PDO], &[REDIS]][i]))
        .collect();
    let (plain_exception, mut mixed_exception) = (exception(&plain, &[]), exception(&mixed, &[]));
    assert!(plain_exception["previous"].is_null(), "{plain_exception}");
    let previous = (mixed_exception.as_object_mut().unwrap()).remove("previous");
    assert_eq!(plain_exception, mixed_exception);
    // One of the three records wraps nothing: the counts say of how many they are
    for value in previous.unwrap()["values"].as_array().unwrap() {
        assert_eq!(value["count"], 1);
    }
    let text = report(&mixed, &[]);
    assert!(
        text.contains("PDOException (Connector.php:66) ×1\n"),
        "{text}"
    );
    for format in ["text", "json", "markdown", "html"] {
        let report = report(&plain, &["--format", format]);
        for sign in ["revious exception", "\"previous\":"] {
            assert!(!report.contains(sign), "{format}: {report}");
        }
    }
}

/// Many chains: the most frequent three, the first seen first among equals, and how many more.
#[test]
fn many_chains_are_counted() {
    let name = |i: usize| {
        let letter = |n: usize| char::from(b'A' + (n % 26) as u8);
        format!("E{}{}", letter(i / 26), letter(i))
    };
    let log = |chains: usize| -> String {
        (0..chains)
            .chain([6, 4])
            .enumerate()
            .map(|(i, chain)| {
                let header = format!("{}(code: 0): x at /var/www/shop/app/E.php:1", name(chain));
                record(i, &[&header])
            })
            .collect()
    };
    let text = report(log(10), &[]);
    let start = text.find("previous exception: ").unwrap();
    let chains: Vec<&str> = text[start + "previous exception: ".len()..]
        .lines()
        .map(str::trim)
        .collect();
    assert_eq!(
        chains,
        [
            "EAE (E.php:1) ×2",
            "EAG (E.php:1) ×2",
            "EAA (E.php:1) ×1",
            "+7 more"
        ]
    );

    // Only so many are kept for one error; the other records are counted
    let previous = &exception(log(300), &[])["previous"];
    assert_eq!(previous["others"], 253);
    assert_eq!(previous["unlisted_records"], 44);
    let text = report(log(300), &[]);
    assert!(text.contains(" not listed in 44 records\n"), "{text}");
    let text = report(log(300), &["--lang", "tr"]);
    assert!(text.contains(" 44 kayıtta listelenmeyenler\n"), "{text}");
}

/// The nearest two and the deepest one are named, with the number of those between them.
#[test]
fn a_long_chain_is_shortened() {
    let headers: Vec<String> = (1..=9)
        .map(|i| format!("E{i}(code: 0): x at /var/www/shop/app/E.php:{i}"))
        .collect();
    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
    let log = record(0, &headers);
    let text = report(&log, &[]);
    assert!(
        text.contains("previous exception: E1 (E.php:1) ← E2 (E.php:2) ← +6 more ← E9 (E.php:9)\n"),
        "{text}"
    );
    let value = &exception(&log, &[])["previous"]["values"][0];
    assert_eq!(value["skipped"], 6);
    assert_eq!(value["exceptions"].as_array().unwrap().len(), 3);
}

/// Names come from the log: they are limited, escaped and without control characters.
#[test]
fn names_are_cleaned_and_limited() {
    let long = "Uzun".repeat(5_000);
    let log = [
        record(
            0,
            &[
                &format!("App\\\\{long}(code: 0): x at /var/www/shop/app/{long}.php:3"),
                "B(code: 0): x at /var/www/shop/app/<b>&\u{1b}[2J`|.php:7",
            ],
        ),
        record(1, &["<script>alert(1)</script>(code: 0): x at /a.php:1"]),
    ]
    .concat();
    for format in ["text", "markdown", "html"] {
        let report = report(&log, &["--all", "--format", format]);
        assert!(report.matches("Uzun").count() < 40, "{format}");
        assert!(!report.contains('\u{1b}'), "{format}");
        assert!(!report.contains("alert(1)"), "{format}: {report}");
        if format == "html" {
            assert!(report.contains("&lt;b&gt;&amp;"), "{report}");
            assert!(!report.contains("<b>&"), "{report}");
        }
    }
}

/// The same log in other wrappings gives the same chains.
#[test]
fn line_ends_bytes_pipes_files_and_memory() {
    let log = two_chains();
    let expected = exception(&log, &[])["previous"].clone();
    assert_eq!(expected["values"][0]["count"], 3);

    let crlf = log.replace('\n', "\r\n");
    assert_eq!(exception(crlf, &[])["previous"], expected, "CRLF");

    // A byte that is no UTF-8 in the message of a previous exception
    let mut bytes = Vec::new();
    for part in log.split_inclusive("gizli") {
        bytes.extend_from_slice(part.as_bytes());
        bytes.push(0xff);
    }
    assert_eq!(exception(bytes, &[])["previous"], expected, "bytes");

    let mut pipe = veylog(&["--format", "json", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    (pipe.stdin.take().unwrap())
        .write_all(log.as_bytes())
        .unwrap();
    let piped = written(pipe.wait_with_output().unwrap());
    let piped: serde_json::Value = serde_json::from_str(&piped).unwrap();
    assert_eq!(
        piped["patterns"]["rows"][0]["exception"]["previous"], expected,
        "pipe"
    );

    // Each file on its own release: the directory does not make another chain
    let files = [path("one.log"), path("two.log")];
    let (one, two) = log.split_at(log.find("[2026-12-30 11:00:02]").unwrap());
    fs::write(&files[0], one).unwrap();
    let two = two.replace("/var/www/shop/", "/var/www/shop/releases/42/");
    fs::write(&files[1], two).unwrap();
    let output = veylog(&["--format", "json"]).args(&files).output().unwrap();
    for file in &files {
        fs::remove_file(file).unwrap();
    }
    let both: serde_json::Value = serde_json::from_str(&written(output)).unwrap();
    assert_eq!(
        both["patterns"]["rows"][0]["exception"]["previous"], expected,
        "{both}"
    );

    // In the memory file the error is the same one: nothing is seen for the first time
    let memory = path("memory.json");
    let options = ["--memory", memory.to_str().unwrap()];
    report((0..3).map(|i| record(i, &[])).collect::<String>(), &options);
    let second = exception(&log, &options);
    fs::remove_file(&memory).unwrap();
    assert_eq!(second["previous"], expected, "memory");
}

/// In a safe report classes and places are numbers, the same ones as elsewhere in the report. Like
/// that of an error itself, a number is of a place in a file: another line is another one.
#[test]
fn a_safe_report_numbers_them() {
    let own = |line: usize| {
        format!(
            r"App\\Exceptions\\OrderFailed(code: 0): gizli at /var/www/shop/app/Services/Payment.php:{line}"
        )
    };
    let log: String = [77, 78, 77]
        .iter()
        .enumerate()
        .map(|(i, &line)| record(i, &[&own(line), PDO]))
        .collect();
    let text = report(&log, &["--safe"]);
    assert!(text.contains("location: <FILE-1> (<CLASS-1>)\n"), "{text}");
    for (chain, count) in [("<CLASS-1> (<FILE-2>)", 2), ("<CLASS-1> (<FILE-4>)", 1)] {
        let expected = format!(" {chain} ← PDOException (<FILE-3>) ×{count}\n");
        assert!(text.contains(&expected), "{text}");
    }
    let value = &exception(&log, &["--safe"])["previous"]["values"][0];
    assert_eq!(
        value["exceptions"],
        serde_json::json!([
            {"class": "<CLASS-1>", "file": "<FILE-2>", "line": null},
            {"class": "PDOException", "file": "<FILE-3>", "line": null},
        ])
    );
}
