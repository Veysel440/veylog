//! The text of an exception given in the context (`Log::error('Order failed', ['exception' => $e])`)
//! is in every report when the record's own message does not say it. The program is really run.

use std::fs;
use std::path::PathBuf;
use std::process::{self, Command};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Runs the program on a log and returns its report.
fn report(name: &str, log: &str, options: &[&str]) -> String {
    // The tests run at the same time
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let file = format!("veylog-exception-{}-{number}-{name}.log", process::id());
    let path: PathBuf = std::env::temp_dir().join(file);
    fs::write(&path, log).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_veylog"))
        .env_remove("VEYLOG_LANG")
        .env_remove("VEYLOG_DIL")
        .args(["--lang", "tr"])
        .args(options)
        .arg(&path)
        .output()
        .unwrap();
    fs::remove_file(&path).unwrap();
    assert!(output.status.success(), "{options:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// A record in Laravel's format. `text` is written as it is in the JSON of the context.
fn record(second: usize, message: &str, text: &str) -> String {
    format!(
        "[2026-12-30 11:{:02}:{:02}] production.ERROR: {message} {{\"exception\":\"[object] (App\\\\Exceptions\\\\OdemeHatasi(code: 0): {text} at /var/www/app/Services/Odeme.php:12)\n[stacktrace]\n#0 /var/www/app/Http/Controllers/SepetController.php(40): App\\\\Services\\\\Odeme->cek(0)\n#1 {{main}}\n\"}} \n",
        second / 60,
        second % 60
    )
}

fn two_reasons() -> String {
    (0..6)
        .map(|i| {
            let text = ["Kart limiti yetersiz", "Banka baglantisi koptu"][i % 2];
            record(i, "Siparis tamamlanamadi", text)
        })
        .collect()
}

fn json(report: &str) -> serde_json::Value {
    serde_json::from_str(report).unwrap()
}

#[test]
fn both_reasons_are_in_every_format() {
    let log = two_reasons();
    let text = report("text", &log, &[]);
    assert!(
        text.contains("istisna: Kart limiti yetersiz ×3\n"),
        "{text}"
    );
    assert!(text.contains(" Banka baglantisi koptu ×3\n"), "{text}");
    let english = report("english", &log, &["--lang", "en"]);
    assert!(
        english.contains("exception: Kart limiti yetersiz ×3\n"),
        "{english}"
    );

    let markdown = report("markdown", &log, &["--format", "markdown"]);
    let expected = "*istisna:* `Kart limiti yetersiz` ×3, `Banka baglantisi koptu` ×3 |";
    assert!(markdown.contains(expected), "{markdown}");

    let html = report("html", &log, &["--format", "html"]);
    for reason in ["Kart limiti yetersiz", "Banka baglantisi koptu"] {
        assert!(
            html.contains(&format!("<code class=\"find\">{reason}</code> ×3")),
            "{html}"
        );
    }

    let json = json(&report("json", &log, &["--format", "json"]));
    // The grouping has not changed: the same class and function is one row
    assert_eq!(json["patterns"]["rows"].as_array().unwrap().len(), 1);
    let exception = &json["patterns"]["rows"][0]["exception"];
    assert_eq!(exception["class"], "App\\Exceptions\\OdemeHatasi");
    assert_eq!(
        exception["messages"],
        serde_json::json!({
            "values": [
                {"value": "Kart limiti yetersiz", "count": 3},
                {"value": "Banka baglantisi koptu", "count": 3},
            ],
            "others": 0,
            "unlisted_records": 0,
        })
    );
}

#[test]
fn a_single_reason_has_no_count() {
    let log: String = (0..3)
        .map(|i| record(i, "Olmadi", "Kart gecersiz"))
        .collect();
    let text = report("single", &log, &[]);
    assert!(text.contains("istisna: Kart gecersiz\n"), "{text}");
}

/// `report($e)`, and a message that already ends with the exception's: nothing is said twice.
#[test]
fn a_message_that_says_it_is_not_repeated() {
    let mut log = record(0, r#"Kart "A" gecersiz"#, r#"Kart \"A\" gecersiz"#);
    log += &record(1, "Odeme alinamadi: Kart 17 gecersiz", "Kart 17 gecersiz");
    // Several lines: the message of the record is the first one
    log += &record(2, "ilk satir\nikinci satir", "ilk satir\nikinci satir");
    // The text of the exception is the message (`Log::error($e)`)
    log += "[2026-12-30 11:00:09] production.ERROR: RuntimeException: Koptu in /var/www/app/A.php:6\nStack trace:\n#0 {main}\n";
    // No text at all
    log += &record(10, "bos", "");
    for format in ["text", "json", "markdown", "html"] {
        let report = report(format, &log, &["--all", "--format", format]);
        for sign in ["istisna:", "\"messages\""] {
            assert!(!report.contains(sign), "{format}: {report}");
        }
    }
}

/// The message says it as it is written, but a secret in it is masked: the text alone, where nothing
/// shows that it is one, must not bring it back.
#[test]
fn a_secret_of_the_message_is_not_in_the_text() {
    let log = record(0, "password=abc123x", "abc123x");
    for options in [
        &[][..],
        &["--format", "json"],
        &["--format", "markdown"],
        &["--format", "html"],
        &["--safe"],
    ] {
        let report = report("secret", &log, options);
        assert!(!report.contains("abc123x"), "{options:?}: {report}");
    }
}

#[test]
fn the_text_is_masked_and_limited() {
    let secret = "sk_live_gizliZQ7gizliZQ7";
    let log: String = [
        (0..4)
            .map(|i| {
                record(
                    i,
                    "Olmadi",
                    &format!("Siparis {i} icin ali{i}@ornek.test reddedildi"),
                )
            })
            .collect::<String>(),
        record(
            5,
            "Anahtar",
            &format!("token={secret} gecersiz \u{1b}[2J<script>"),
        ),
        record(6, "Sorgu", &format!("select {}", "sutun, ".repeat(5_000))),
        record(7, "Satirlar", "ilk satir\nikinci satir"),
    ]
    .concat();
    for format in ["text", "json", "markdown", "html"] {
        let report = report(format, &log, &["--all", "--format", format]);
        assert!(!report.contains(secret), "{format}: {report}");
        assert!(!report.contains("@ornek.test"), "{format}: {report}");
        assert!(!report.contains('\u{1b}'), "{format}");
        assert!(!report.contains("ikinci satir"), "{format}: {report}");
        assert!(report.contains("ilk satir"), "{format}: {report}");
        assert!(report.matches("sutun").count() < 60, "{format}");
        assert!(!report.contains("[2J<script>") || format != "html");
    }
    let text = report("masked", &log, &[]);
    assert!(
        text.contains("istisna: Siparis <SAYI> icin <EPOSTA> reddedildi\n"),
        "{text}"
    );
}

/// Many different texts: a few are shown, the rest is counted.
#[test]
fn many_texts_are_counted() {
    let words = |i: usize| {
        format!(
            "neden-{}{}",
            (b'a' + (i / 26) as u8) as char,
            (b'a' + (i % 26) as u8) as char
        )
    };
    let log =
        |count: usize| -> String { (0..count).map(|i| record(i, "Olmadi", &words(i))).collect() };
    let ten = json(&report("ten", &log(10), &["--format", "json"]));
    let messages = &ten["patterns"]["rows"][0]["exception"]["messages"];
    assert_eq!(messages["values"].as_array().unwrap().len(), 3);
    assert_eq!(
        (&messages["others"], &messages["unlisted_records"]),
        (&7.into(), &0.into())
    );
    let text = report("ten-text", &log(10), &[]);
    assert!(text.contains(" +7 başka\n"), "{text}");

    // Only so many are kept for one exception
    let many = json(&report("many", &log(100), &["--format", "json"]));
    let row = &many["patterns"]["rows"][0];
    assert_eq!(row["count"], 100);
    let messages = &row["exception"]["messages"];
    assert_eq!(
        (&messages["others"], &messages["unlisted_records"]),
        (&29.into(), &68.into())
    );
}

#[test]
fn a_safe_report_has_only_known_words() {
    let log: String = (0..4)
        .map(|i| {
            let text = ["Payment rejected for Zeynep", "Zeynep"][i % 2];
            record(i, "Payment failed", text)
        })
        .collect();
    for format in ["text", "json", "markdown", "html"] {
        let report = report(format, &log, &["--safe", "--format", format]);
        assert!(!report.contains("Zeynep"), "{format}: {report}");
        assert!(!report.contains("OdemeHatasi"), "{format}: {report}");
        assert!(report.contains("rejected"), "{format}: {report}");
    }
}

/// The other languages, and Monolog's JSON.
#[test]
fn every_kind_of_exception() {
    let logs = [
        r#"{"message":"Olmadi","context":{"exception":{"class":"App\\X","message":"Asil neden: \"a\"","code":0,"file":"/srv/a/app/X.php:9"}},"level":400,"level_name":"ERROR","channel":"production","datetime":"2026-12-30T09:14:20.123456+00:00","extra":{}}"#,
        "2026-12-30 11:00:00,123 ERROR [main] com.magaza.Odeme - Olmadi\njava.lang.IllegalStateException: Asil neden: \"a\"\n\tat com.magaza.Odeme.al(Odeme.java:42)\nCaused by: java.net.ConnectException: baska\n\tat com.magaza.Ag.ac(Ag.java:1)\n",
        "2026-12-30 11:00:00,123 - magaza - ERROR - Olmadi\nTraceback (most recent call last):\n  File \"/srv/magaza/odeme.py\", line 42, in al\n    baglan(adres)\nConnectionError: Asil neden: \"a\"\n",
        "2026-12-30 11:00:00.123 +03:00 [ERR] Olmadi\nSystem.InvalidOperationException: Asil neden: \"a\"\n   at Magaza.Odeme.Al(Int32 id) in /src/Odeme.cs:line 42\n",
        "2026-12-30 11:00:00 ERROR Olmadi\nTypeError: Asil neden: \"a\"\n    at Odeme.al (/srv/magaza/src/odeme.js:42:11)\n",
        "2026-12-30 11:00:00 ERROR Olmadi\nAsil neden: \"a\" (Magaza::OdemeHatasi)\n/srv/magaza/app/odeme.rb:42:in 'Odeme#al'\n",
        "2026-12-30 11:00:00 ERROR Olmadi\npanic: Asil neden: \"a\"\n\ngoroutine 18 [running]:\nmain.(*Odeme).Al(0xc000012345, 0x5)\n\t/srv/magaza/odeme.go:42 +0x1d\n",
    ];
    for (i, log) in logs.iter().enumerate() {
        let report = json(&report(&format!("kind-{i}"), log, &["--format", "json"]));
        let row = &report["patterns"]["rows"][0];
        // Some have the name of the module in front
        let pattern = row["pattern"].as_str().unwrap();
        assert!(pattern.ends_with("Olmadi"), "{log}\n{row}");
        let values = &row["exception"]["messages"]["values"];
        assert_eq!(
            values,
            &serde_json::json!([{"value": "Asil neden: \"a\"", "count": 1}]),
            "{log}\n{row}"
        );
    }
}
