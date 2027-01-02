//! What must not leave the log: secrets in any report, and in a safe report (`--safe`) everything
//! that is not on the program's list of words. The program is really run, and everything it
//! writes is looked at.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output};

/// Every form of output, in both languages, with the sections that are only written on request.
const FORMATS: [&[&str]; 8] = [
    &["--all"],
    &["--all", "--lang", "tr"],
    &["--all", "--format", "json"],
    &["--all", "--format", "markdown"],
    &["--all", "--format", "html"],
    &["--all", "--format", "html", "--lang", "tr"],
    &[
        "--all",
        "--format",
        "json",
        "--compare",
        "10:20",
        "--spikes",
        "1",
        "--periodic",
        "--quality",
    ],
    &[
        "--all",
        "--format",
        "markdown",
        "--compare",
        "10:20",
        "--spikes",
        "1",
        "--periodic",
        "--quality",
    ],
];

/// A folder of the test's own, deleted at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("veylog-safe-{}-{name}", process::id()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn veylog(options: &[&str], log: &Path) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_veylog"))
        .env_remove("VEYLOG_LANG")
        .env_remove("VEYLOG_DIL")
        .args(options)
        .arg(log)
        .output()
        .unwrap();
    assert!(output.status.success(), "{options:?}: {output:?}");
    output
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// A log in which everything that is not on the list comes from `slot`: the words of messages
/// (`free`, one for each place), and the names of folders, files, classes and functions, where
/// equal numbers must give equal names and different numbers different ones.
///
/// `code` is the exceptions' code: an HTTP status is a value of the log like any other.
fn log(
    free: impl Fn(usize) -> String,
    name: impl Fn(usize) -> String,
    code: impl Fn(usize) -> usize,
) -> String {
    let mut log = String::new();
    for i in 0..240 {
        let time = format!("2026-10-24 10:{:02}:{:02}", i / 6, i % 60);
        let (a, b) = (free(2 * i), free(2 * i + 1));
        let root = format!("/srv/{}/{}", name(900), name(901));
        let app = format!("{root}/app/{}", name(i % 7));
        match i % 6 {
            0 => log.push_str(&format!(
                "[{time}] local.INFO: User {a} logged in from 10.0.0.{} {{\"user\":\"{b}\"}} \n",
                i % 250
            )),
            1 => log.push_str(&format!(
                "[{time}] local.ERROR: Payment {i} failed: {a} {b} (code '{a}') {{\"exception\":\"[object] ({class}(code: {code}): Payment {reason} for {b} at {app}.php:{line})\n[stacktrace]\n#0 {root}/vendor/laravel/x.php(5): App\\\\{f}->{f}()\n#1 {app}.php({line}): App\\\\{f}->{f}('{a}')\n#2 {{main}}\n\"}} \n",
                class = name(100 + i % 5),
                code = code(i),
                reason = ["rejected", "failed", "cancelled"][i / 6 % 3],
                f = name(200 + i % 7),
                line = 10 + i % 7,
            )),
            // With the exceptions it had caught: one of a class of its own, one that every PHP has
            2 => log.push_str(&format!(
                "[{time}] local.CRITICAL: SQLSTATE[HY000] connection refused {{\"exception\":\"[object] (PDOException(code: 0): {a} at {app}.php:7)\n[previous exception] [object] ({}(code: 0): {b} at {root}/app/{}.php:{i})\n[previous exception] [object] (RuntimeException(code: 0): {a} at {root}/vendor/{}.php:3)\"}} \n",
                name(400 + i % 4),
                name(i % 5),
                name(500),
            )),
            3 => log.push_str(&format!(
                "{{\"message\":\"Kuyruk {a} dolu\",\"context\":{{\"x\":\"{b}\",\"exception\":{{\"class\":\"{}\",\"message\":\"Queue is full: {a}\",\"code\":{},\"file\":\"{app}.php:9\",\"previous\":{{\"class\":\"{}\",\"message\":\"{b}\",\"code\":0,\"file\":\"{root}/app/{}.php:{i}\"}}}}}},\"level\":300,\"level_name\":\"WARNING\",\"channel\":\"{b}\",\"datetime\":\"{}+00:00\",\"extra\":{{}}}}\n",
                name(300 + i % 3),
                code(i),
                name(100 + i % 5),
                name(i % 3),
                time.replace(' ', "T"),
            )),
            // Neighbouring tokens that are not known are one, however many there are
            4 => log.push_str(&format!(
                "[{time}] local.WARNING: order {a}{} declined\ncontinued {b}\n",
                " x".repeat(free(i).len() % 4)
            )),
            _ => log.push_str(&format!("[{time}] local.INFO: {a}={b}@{a}.test\n")),
        }
    }
    log
}

/// Theorem 3 of `src/safe.rs`: two logs that agree in the times, the levels, the lines, the known
/// words and in which records share a class and a place give the same report, byte for byte.
#[test]
fn safe_report_does_not_depend_on_the_rest() {
    let folder = Folder::new("same");
    // In the first log every value is another one, in the second they are all the same; their
    // lengths, letters, digits and signs have nothing in common
    let worlds = [
        log(
            |i| format!("Ayşe{}", i * 7919),
            |i| format!("Acme{}Shop", (b'a' + (i % 26) as u8) as char).repeat(1 + i / 26),
            |i| [404, 500, 503][i % 3],
        ),
        log(|_| "zq-%xx".to_owned(), |i| format!("n{i}"), |_| 0),
        log(
            |i| ["hunter2!", "naïve\u{200b}", "(((zq", "ORDER_ZQ"][i % 4].to_owned(),
            |i| format!("Zz\u{e9}{}", 1000 - i),
            |i| 400 + i % 200,
        ),
    ];
    let paths: Vec<PathBuf> = (worlds.iter().enumerate())
        .map(|(i, world)| folder.write(&format!("customer-{i}/laravel.log"), world))
        .collect();
    for format in FORMATS {
        let mut options = vec!["--safe"];
        options.extend(format);
        let reports: Vec<Output> = paths.iter().map(|path| veylog(&options, path)).collect();
        for other in &reports[1..] {
            let (one, two) = (text(&reports[0].stdout), text(&other.stdout));
            for (one, two) in one.lines().zip(two.lines()) {
                assert_eq!(one, two, "{format:?}: the reports differ");
            }
            assert_eq!(one.len(), two.len(), "{format:?}");
            assert_eq!(text(&reports[0].stderr), text(&other.stderr), "{format:?}");
        }
        // It is not equal because it is empty
        let report = text(&reports[0].stdout);
        for expected in [
            "laravel.log",
            "User",
            "logged in from",
            "PDOException",
            // Only as a previous exception
            "RuntimeException",
            // From the texts of exceptions
            "Payment rejected for ",
        ] {
            assert!(
                report.contains(expected),
                "{format:?}: {expected}\n{report}"
            );
        }
    }
}

/// The same for a comparison of two releases: of the names of their folders, which the log is divided
/// by, nothing is left.
#[test]
fn safe_report_names_no_release() {
    let folder = Folder::new("releases");
    let log = |place: &str, releases: [&str; 3]| {
        let mut log = String::new();
        for minute in 0..60 {
            // The oldest one writes at the start, the old one until and after the new one starts
            let release = releases[match minute {
                0..10 => 0,
                10..30 | 50 => 1,
                _ => 2,
            }];
            let root = format!("{place}/releases/{release}");
            log.push_str(&format!(
                "[2026-10-24 10:{minute:02}:00] local.ERROR: Payment {} {{\"exception\":\"[object] (RuntimeException(code: 0): x at {root}/app/Payment.php:{})\n[previous exception] [object] (PDOException(code: 0): y at {root}/vendor/Db.php:9)\"}} \n",
                if minute < 30 { "rejected" } else { "cancelled" },
                minute % 3 + 1
            ));
            log.push_str(&format!(
                "[2026-10-24 10:{minute:02}:30] local.INFO: Order saved\n"
            ));
        }
        log
    };
    let paths = [
        folder.write("a/laravel.log", &log("/srv/acme", ["40", "41", "42"])),
        folder.write(
            "b/laravel.log",
            &log(
                "/home/ayse/shop",
                ["20261024090000", "20261024093000", "20261024113000"],
            ),
        ),
    ];
    for format in [
        &["--all"][..],
        &["--format", "json"],
        &["--format", "markdown"],
        &["--format", "html"],
    ] {
        for lang in ["en", "tr"] {
            let options = [&["--safe", "--compare", "release", "--lang", lang], format].concat();
            let [one, two] = (paths.each_ref()).map(|path| text(&veylog(&options, path).stdout));
            assert_eq!(one, two, "{options:?}");
            assert!(one.contains("RELEASE-2"), "{one}");
            assert!(!one.contains("releases") && !one.contains("acme"), "{one}");
        }
    }
    let markdown = ["--safe", "--compare", "release", "--format", "markdown"];
    let markdown = text(&veylog(&markdown, &paths[0]).stdout);
    for expected in [
        // Not taken for HTML
        "### Comparison: release \\<RELEASE-1> → \\<RELEASE-2>\n",
        "after the new one: \\<RELEASE-1> (1 record, ",
    ] {
        assert!(markdown.contains(expected), "{expected}\n{markdown}");
    }
    let json = ["--safe", "--compare", "release", "--format", "json"];
    let json = text(&veylog(&json, &paths[0]).stdout);
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(report["comparison"]["release"]["directory"].is_null());
    // The same file in both releases is one place
    let previous = &report["patterns"]["rows"][0]["exception"]["previous"];
    assert_eq!(
        previous["values"],
        serde_json::json!([{
            "exceptions": [{"class": "PDOException", "file": "<FILE-4>", "line": null}],
            "skipped": 0,
            "count": report["patterns"]["rows"][0]["count"],
        }])
    );
}

/// The names in a safe report are numbers, and records with the same class and place still are one
/// group.
#[test]
fn safe_report_numbers_places_and_classes() {
    let folder = Folder::new("numbers");
    let record = |second: usize, class: &str, file: &str| {
        format!(
            "[2026-10-24 10:00:0{second}] local.ERROR: Payment failed {{\"exception\":\"[object] ({class}(code: 0): x at /srv/acme/app/{file}.php:4)\"}} \n"
        )
    };
    let path = folder.write(
        "a.log",
        &[
            record(0, "App\\\\Acme", "One"),
            record(1, "App\\\\Acme", "Two"),
            record(2, "App\\\\Acme", "One"),
            record(3, "RuntimeException", "Two"),
        ]
        .concat(),
    );
    let report = text(&veylog(&["--safe", "--format", "json"], &path).stdout);
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["safe"], true);
    assert_eq!(report["file"], "a.log");
    let mut groups: Vec<String> = (report["patterns"]["rows"].as_array().unwrap().iter())
        .map(|row| {
            let place = &row["exception"];
            assert!(
                place["line"].is_null() && place["method"].is_null(),
                "{row}"
            );
            format!("{} {} {}", row["count"], place["class"], place["file"])
        })
        .collect();
    groups.sort();
    assert_eq!(
        groups,
        [
            r#"1 "<CLASS-1>" "<FILE-2>""#,
            r#"1 "RuntimeException" "<FILE-2>""#,
            r#"2 "<CLASS-1>" "<FILE-1>""#,
        ]
    );
}

/// The class of an exception is a value of the log like any other, and in JSON it can be written
/// with escapes. Whatever they hide, it does not stop the program and is in no safe report; nor
/// does it pass for the response of a web server (`HTTP 500`).
#[test]
fn safe_report_of_escaped_class_names() {
    let folder = Folder::new("classes");
    let classes = [
        r"HTTP\u0020",
        r"HTTP\u0020ZQ7",
        r"HTTP\u0020\u015eZQ7",
        r"HTTP\u00205",
        r"HTTP\u0020500",
        r"HTTP\nZQ7",
        r"\u0048TTP\u0020ZQ7",
        r"\u00c7ZQ7\\Hata",
        r"ZQ7\u",
        r"ZQ7\",
    ];
    let mut log = String::new();
    for (minute, class) in (0..).step_by(4).zip(&classes) {
        log.push_str(&format!(
            "[2026-10-24 10:{minute:02}:00] local.ERROR: failed {{\"exception\":\"[object] ({class}(code: 0): x at /srv/a.php:3)\n[previous exception] [object] ({class}(code: 0): x at /srv/b.php:3)\"}}\n"
        ));
    }
    let text_log = folder.write("laravel.log", &log);
    log.clear();
    for (minute, class) in (0..).step_by(4).zip(&classes) {
        log.push_str(&format!(
            "{{\"message\":\"failed\",\"context\":{{\"exception\":{{\"class\":\"{class}\",\"message\":\"x\",\"code\":0,\"file\":\"/srv/a.php:3\",\"previous\":{{\"class\":\"{class}\",\"file\":\"/srv/b.php:3\"}}}}}},\"level\":400,\"level_name\":\"ERROR\",\"channel\":\"local\",\"datetime\":\"2026-10-24T10:{minute:02}:00+00:00\",\"extra\":{{}}}}\n"
        ));
    }
    let json_log = folder.write("json.log", &log);
    for path in [&text_log, &json_log] {
        for format in FORMATS {
            let output = veylog(&[&["--safe"], format].concat(), path);
            for written in [output.stdout, output.stderr] {
                let written = text(&written);
                assert!(!written.contains("ZQ7"), "{format:?}\n{written}");
                assert!(!written.contains("HTTP"), "{format:?}\n{written}");
            }
            // The ordinary report shows the names, but not as a response
            let report = text(&veylog(format, path).stdout);
            assert!(!report.contains("HTTP 500"), "{format:?}\n{report}");
        }
    }
}

/// Secrets of known shapes are in no output, without any option; nor in the memory file.
#[test]
fn secrets_are_in_no_report() {
    let folder = Folder::new("secrets");
    // The marker is in every secret, wherever it is cut
    let messages = [
        "connect mysql://app:gizliZQ7gizli@10.0.0.7/shop failed",
        "connect pgsql://app:gizliZQ7@gizliZQ7@db-primary/shop failed",
        "env DB_PASSWORD=gizliZQ7 loaded",
        "login {\\\"password\\\":\\\"gizliZQ7 gizliZQ7\\\",\\\"id\\\":5} refused",
        "Authorization: Bearer gizliZQ7gizliZQ7 refused",
        "Authorization: Basic Z2l6bGlgizliZQ7== refused",
        "reset /reset?token=gizliZQ7&page=2 opened",
        "key sk_live_gizliZQ7gizliZQ7 refused",
        "laravel_session=gizliZQ7 expired",
        "customer gizliZQ7 is unknown",
        "env DB_PASS=gizliZQ7 loaded",
        "login user=root pass=gizliZQ7 refused",
        "PHPSESSID=gizliZQ7gizli not found",
        "_csrf=gizliZQ7gizli refused",
        "form password[]=gizliZQ7 refused",
        "mysqldump --password gizliZQ7 shop failed",
        "next=%2Flogin%3Fpassword%3DgizliZQ7%26page%3D2 opened",
        "Authorization: Token gizliZQ7gizliZQ7 refused",
        "Authorization: ApiKey gizliZQ7gizliZQ7 refused",
        "callback?code=g1Zl8iZQ7gI2zLiZQ7Gx&state=x failed",
        "env password=gizli,ZQ7 loaded",
    ];
    let mut log = String::new();
    // Each three times with different numbers: samples, wildcards and spikes have them as well
    for (i, message) in messages.iter().cycle().take(3 * messages.len()).enumerate() {
        log.push_str(&format!(
            "[2026-10-24 10:{:02}:00] local.ERROR: {message} in {i} ms\n",
            i + 5
        ));
    }
    let path = folder.write("laravel.log", &log);
    let memory = folder.0.join("memory.json");
    let memory = memory.to_str().unwrap();
    let mask = ["--mask", "CUSTOMER=customer (gizliZQ7)"];
    for format in FORMATS
        .iter()
        .copied()
        .chain([&["--memory", memory][..]; 2])
    {
        let output = veylog(&[&mask[..], format].concat(), &path);
        for written in [output.stdout, output.stderr] {
            let written = text(&written);
            assert!(!written.contains("ZQ7"), "{format:?}\n{written}");
        }
    }
    let written = fs::read_to_string(memory).unwrap();
    assert!(!written.contains("ZQ7"), "{written}");
    assert!(written.contains("CUSTOMER#"), "{written}");
}

#[test]
fn options_that_do_not_go_with_safe() {
    for option in [&["--memory", "x.json"][..], &["--watch"], &["--tui"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_veylog"))
            .env_remove("VEYLOG_LANG")
            .env_remove("VEYLOG_DIL")
            .arg("--safe")
            .args(option)
            .arg("a.log")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{option:?}");
        let error = text(&output.stderr);
        assert!(
            error.contains("--safe") && error.contains(option[0]),
            "{error}"
        );
    }
}
