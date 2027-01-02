//! A secret that the log names in one place is also hidden where the same log has it without a name,
//! before and after that place, and nothing else is hidden because of it. The program is really run on
//! generated files. All of the secrets are made up here.

use std::fmt::Write as _;
use std::fs;
use std::ops::Range;

#[path = "support/secrets.rs"]
mod support;

use support::{
    FORMATS, Folder, LETTERS, LOWER, Random, json, leak, percent, readings, run, stderr, written,
};

/// The kinds of secrets, and whether they are learned. What is made only of letters can be a word, and is not.
const KINDS: [(&str, bool); 7] = [
    ("password with signs", true),
    ("word and year", true),
    ("short key", true),
    ("hexadecimal key", true),
    ("number", true),
    ("only letters", false),
    ("words with hyphens", false),
];

/// The words of the learned secrets. The others have words of their own: a word that is shown because
/// of them is not a part of a learned one.
const WORDS: [&str; 12] = [
    "papatya", "zambak", "karanfil", "lavanta", "menekse", "sardunya", "tavsan", "kaplumba",
    "nergis", "begonya", "leylak", "ortanca",
];
const OTHER_WORDS: [&str; 4] = ["kirlangic", "kumsal", "yakamoz", "gelincik"];

fn secret(random: &mut Random, kind: usize) -> String {
    let mut word = || WORDS[random.below(WORDS.len())];
    match kind {
        0 => {
            const SIGNS: &str = "!@#$%^*()-_=+[]{}:.?/~|";
            let (first, inside) = (random.of(SIGNS, 1), random.of(SIGNS, 2));
            let length = 6 + random.below(5);
            format!(
                "{first}{}7{inside}{}",
                random.of(LETTERS, length),
                random.of(LETTERS, 6)
            )
        }
        1 => {
            let (word, other) = (word(), word());
            match random.below(4) {
                0 => format!("{word}-{}", 1950 + random.below(80)),
                1 => format!("{word}{}!", 10 + random.below(90)),
                2 => format!("{}.{other}.{}", word.to_uppercase(), random.below(1000)),
                _ => format!("{word}@{}", 1950 + random.below(80)),
            }
        }
        2 => random.of(LETTERS, 11) + "4",
        3 => random.of("0123456789abcdef", 17) + "a7",
        4 => "4".to_owned() + &random.of("0123456789", 9),
        5 => random.of(LOWER, 10),
        _ => format!(
            "{}-{}-{}",
            OTHER_WORDS[random.below(4)],
            random.of(LOWER, 6),
            random.of(LOWER, 4)
        ),
    }
}

/// One record without its time, as text or as a line of JSON.
enum Entry {
    Text(&'static str, String),
    Json(String),
}

/// A record that names the secret.
fn named(random: &mut Random, value: &str, key: bool) -> Entry {
    let (json, url, n) = (json(value), percent(value), random.below(1000));
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.!@".contains(&byte);
    let plain = value.bytes().all(plain);
    let level = ["DEBUG", "INFO", "ERROR"][random.below(3)];
    let names = if key {
        ["api_token", "client_secret", "X-Api-Key"]
    } else {
        ["password", "DB_PASSWORD", "sifre"]
    };
    let name = names[random.below(3)];
    Entry::Text(
        level,
        match random.below(7) {
            0 => {
                format!("imported account {n} {{\"id\":{n},\"{name}\":\"{json}\",\"retry\":true}} ")
            }
            1 => {
                return Entry::Json(format!(
                    "{{\"message\":\"saved account {n}\",\"context\":{{\"form\":{{\"{name}\":\"{json}\"}}}},\"level\":200,\"level_name\":\"{level}\""
                ));
            }
            2 => format!("connecting to mysql://app:{url}@db:3306/shop, try {n}"),
            3 => format!("GET https://api.ornek.com/v1?{name}={url}&page={n} answered"),
            4 if !value.contains(['\'', '\\']) => {
                format!("options: ['{name}' => '{value}', 'page' => {n}]")
            }
            5 if plain => format!("account {n} with {name}={value} created"),
            6 if plain => format!("artisan account:add {n} --{name} {value} --quiet"),
            _ => format!(
                "posted {{\\\"{name}\\\":\\\"{}\\\"}} for {n}",
                self::json(&json)
            ),
        },
    )
}

/// Records with the same secret that do not name it.
fn nameless(random: &mut Random, value: &str) -> Vec<Entry> {
    let (json, url) = (json(value), percent(value));
    let twice = self::json(&json);
    let mut entries = Vec::new();
    for n in [random.below(1000), 1000 + random.below(1000)] {
        for text in [
            format!("login failed with {value} for user {n}"),
            format!("{value} kabul edilmedi, hesap {n}"),
            format!(
                "SQLSTATE[23000]: duplicate entry (SQL: insert into users values ({n}, ali, {value}))"
            ),
            format!("GET https://api.ornek.com/v2?k={url}&page={n} failed"),
            format!("could not parse {{\\\"k\\\":\\\"{twice}\\\"}} of {n}"),
            format!("command \"user:check '{value}' {n}\" ended"),
            format!("tried root/{value}, then gave up after {n}"),
            format!(
                "order {n} refused {{\"exception\":\"[object] (App\\\\Refused(code: 0): the gate said {json} at /srv/app/A.php:{n})\n[stacktrace]\n#0 {{main}}\n\"}} "
            ),
            format!("device {value} offline"),
            format!("device {} offline", random.of(LOWER, 7)),
            format!("device {} offline", random.of(LOWER, 7)),
        ] {
            entries.push(Entry::Text("ERROR", text));
        }
        entries.push(Entry::Json(format!(
            "{{\"message\":\"the key {json} of {n} is old\",\"context\":{{}},\"level\":400,\"level_name\":\"ERROR\""
        )));
    }
    entries
}

/// The records in any order, one every seven seconds.
fn log(random: &mut Random, mut entries: Vec<Entry>) -> String {
    let mut log = String::new();
    let mut second = 0;
    while !entries.is_empty() {
        second += 7;
        let time = format!("2026-10-24 10:{:02}:{:02}", second / 60 % 60, second % 60);
        match entries.swap_remove(random.below(entries.len())) {
            Entry::Text(level, text) => writeln!(log, "[{time}] local.{level}: {text}").unwrap(),
            Entry::Json(line) => {
                let time = time.replace(' ', "T");
                writeln!(
                    log,
                    "{line},\"channel\":\"local\",\"datetime\":\"{time}+00:00\",\"extra\":{{}}}}"
                )
                .unwrap();
            }
        }
    }
    log
}

/// How many secrets of each kind are in the output, without the record that names them and with it.
#[derive(Default)]
struct Missed {
    of: usize,
    before: [usize; KINDS.len()],
    after: [usize; KINDS.len()],
}

fn look_for_leaks(seeds: Range<u64>) -> Missed {
    let mut missed = Missed {
        of: seeds.clone().count(),
        ..Missed::default()
    };
    for seed in seeds {
        let folder = Folder::new(&format!("learned-{seed}"));
        let mut random = Random(0x1ea4_0000 + 7919 * seed);
        let values: Vec<String> = (0..KINDS.len())
            .map(|kind| secret(&mut random, kind))
            .collect();
        let others = |random: &mut Random| -> Vec<Entry> {
            values
                .iter()
                .flat_map(|value| nameless(random, value))
                .collect()
        };
        let without = others(&mut random);
        let without = folder.write("without.log", log(&mut random, without));
        let mut with = others(&mut random);
        let mut names = Vec::new();
        for (kind, value) in values.iter().enumerate() {
            let entry = named(&mut random, value, [2, 3].contains(&kind));
            let (Entry::Text(_, text) | Entry::Json(text)) = &entry;
            names.push(text.clone());
            with.push(entry);
        }
        let with = folder.write("with.log", log(&mut random, with));
        let shown = |text: String| -> Vec<Option<String>> {
            let texts = readings(text);
            (values.iter())
                .map(|value| {
                    texts.iter().find_map(|text| {
                        let part = leak(text, value)?;
                        let line = text.lines().find(|line| line.contains(&part))?;
                        // By its first and last digits a number can also be a part of a time
                        Some(format!("{part:?} in {line}"))
                    })
                })
                .collect()
        };
        for (kind, line) in shown(written(&run(
            &["--all", "--format", "json", &without],
            None,
        )))
        .iter()
        .enumerate()
        {
            missed.before[kind] += usize::from(line.is_some());
        }
        let mut found = vec![false; values.len()];
        for format in FORMATS {
            let output = run(&[format, &[&with]].concat(), None);
            assert!(output.status.success());
            for (kind, line) in shown(written(&output)).into_iter().enumerate() {
                if let Some(line) = line
                    && !std::mem::replace(&mut found[kind], true)
                    && KINDS[kind].1
                {
                    let line: String = line.chars().take(300).collect();
                    println!("{seed} {format:?}: {:?}: {line}", values[kind]);
                    println!("   named: {}", names[kind]);
                }
            }
        }
        for (kind, found) in found.iter().enumerate() {
            missed.after[kind] += usize::from(*found);
        }
    }
    for (kind, (name, _)) in KINDS.iter().enumerate() {
        println!(
            "{name:20} before {:3}, after {:3} of {}",
            missed.before[kind], missed.after[kind], missed.of
        );
    }
    missed
}

#[test]
fn a_named_secret_is_hidden_without_its_name_too() {
    let missed = look_for_leaks(0..4);
    for (kind, (name, learned)) in KINDS.iter().enumerate() {
        assert!(!learned || missed.after[kind] == 0, "{name}");
        assert!(missed.before[kind] == missed.of, "{name}");
    }
}

/// The same with files nobody looked at while the rules were written; takes minutes.
#[test]
#[ignore = "slow: cargo test --test learned_secrets -- --ignored --nocapture"]
fn many_more_named_secrets() {
    let seeds = std::env::var("SEEDS").unwrap_or_else(|_| "1000..1040".to_owned());
    let (first, last) = seeds.split_once("..").unwrap();
    look_for_leaks(first.parse().unwrap()..last.parse().unwrap());
}

const SECRET: &str = "kiraz-Bahcesi.48!x";

/// Is none of the secret in what the program writes in any format?
fn assert_hidden(name: &str, arguments: &[&str], input: Option<&[u8]>) {
    for format in FORMATS {
        // These logs are of one moment; `--watch` writes only text
        let watched = arguments.contains(&"--watch")
            && ["--format", "--safe"].iter().any(|o| format.contains(o));
        if format.contains(&"--compare") || watched {
            continue;
        }
        let output = run(&[format, arguments].concat(), input);
        assert!(output.status.success(), "{name}: {}", stderr(&output));
        let text = written(&output);
        for text in readings(text) {
            assert_eq!(leak(&text, SECRET), None, "{name} {format:?}: {text}");
        }
    }
}

/// A line of syslog.
fn syslog(program: &str, text: &str) -> String {
    format!("2026-10-24T10:00:02.000000+00:00 web1 {program}: {text}\n")
}

/// Services write their records to syslog in lines and pieces that are put together after the line was
/// read. None of these ways brings the secret back.
#[test]
fn records_of_syslog_do_not_bring_it_back() {
    let folder = Folder::new("syslog");
    let named = syslog(
        "laravel[3]",
        &format!("[2026-10-24 10:00:01] a.INFO: saved {{\"id\":4,\"password\":\"{SECRET}\"}} "),
    );
    let exception = format!(
        "[2026-10-24 10:00:02] a.ERROR: failed {{\"exception\":\"[object] (App\\\\A(code: 0): sent {SECRET} at /srv/a/A.php:3)#012[stacktrace]#012#0 {{main}}#012#012[previous exception] [object] (App\\\\B(code: 0): sent {SECRET} at /srv/{SECRET}/B.php:3)#012[stacktrace]#012#0 {{main}}#012\"}} "
    );
    let php = format!("PHP Fatal error:  Uncaught Exception: sent {SECRET} in /srv/a/A.php:3");
    for (name, lines) in [
        (
            "postgresql",
            syslog(
                "postgres[8]",
                &format!("[3-1] 2026-10-24 10:00:02 UTC [8] ERROR:  invalid input \"{SECRET}\""),
            ) + &syslog(
                "postgres[8]",
                &format!("[3-2] 2026-10-24 10:00:02 UTC [8] STATEMENT:  select '{SECRET}'"),
            ),
        ),
        (
            "mariadb",
            syslog(
                "mariadbd[9]",
                &format!("2026-10-24 10:00:02 0 [ERROR] unknown {SECRET}"),
            ),
        ),
        (
            "php",
            syslog("php-fpm[12]", &php) + &syslog("php-fpm[12]", "PHP Stack trace:"),
        ),
        (
            "php in one line",
            syslog(
                "php-fpm[12]",
                &format!("{php}#012Stack trace:#012#0 {{main}}"),
            ),
        ),
        (
            "nginx",
            syslog(
                "nginx",
                &format!(
                    "2026/10/24 10:00:02 [error] 7#7: *9 FastCGI sent in stderr: \"PHP message: {php}\" while reading response header from upstream, client: 203.0.113.5"
                ),
            ),
        ),
        ("laravel", syslog("laravel[3]", &exception)),
        (
            "json",
            syslog(
                "api[4]",
                &format!("{{\"level\":\"error\",\"msg\":\"sent {SECRET}\"}}"),
            ),
        ),
    ] {
        // Named before and after it is seen without its name
        for log in [named.clone() + &lines, lines.clone() + &named] {
            let log = folder.write("syslog", log);
            assert_hidden(name, &[&log], None);
        }
        // The lines show it when the log does not name it: the test looks at something
        let log = folder.write("alone", lines);
        let shown = written(&run(&["--all", "--format", "json", &log], None));
        assert!(leak(&shown, SECRET).is_some(), "{name}: {shown}");
    }
}

/// Whatever the log is read from, and also when the record with the name is not in the report.
#[test]
fn every_way_to_read_a_log_learns() {
    let folder = Folder::new("ways");
    let named =
        format!("[2026-10-24 09:00:00] a.DEBUG: saved {{\"db\":{{\"password\":\"{SECRET}\"}}}} \n");
    let nameless = format!(
        "[2026-10-24 10:00:00] a.ERROR: {SECRET} refused\r\n\
         [2026-10-24 10:00:01] a.ERROR: cannot open /srv/{SECRET}\r\n"
    );
    let both = nameless.clone() + &named;
    let log = folder.write("a.log", &both);
    let (first, second) = (
        folder.write("1.log", &nameless),
        folder.write("2.log", &named),
    );
    let strange = [
        &b"\xff\xfe \x00\n"[..],
        both.as_bytes(),
        b"[2026-10-24 10:00:02] a.ERROR: \xff",
    ]
    .concat();
    assert_hidden("file", &[&log], None);
    assert_hidden("pipe", &["-"], Some(both.as_bytes()));
    let named_first = named.clone() + &nameless;
    assert_hidden("watch", &["--watch", "-"], Some(named_first.as_bytes()));
    // A report that was drawn before the name was read cannot be taken back; the next one can
    let drawn = written(&run(&["--watch", "--all", "-"], Some(both.as_bytes())));
    let last = drawn.rsplit("Watching: ").next().unwrap();
    assert!(last.contains("<SECRET> refused"), "{drawn}");
    assert_eq!(leak(last, SECRET), None, "{drawn}");
    assert_hidden("several files", &[&first, &second], None);
    assert_hidden("not UTF-8", &["-"], Some(&strange));
    assert_hidden("level", &["--level", "error", &log], None);
    assert_hidden("time", &["--since", "09:30", &log], None);
    assert_hidden("no record is left", &["--level", "emergency", &log], None);
    let own = folder.write("own.env", "API_TOKEN=Zq8xVv0c3Gk8\n");
    assert_hidden("with a file", &["--secrets-file", &own, &log], None);
    for input in [
        "",
        "\n",
        "{",
        "password=",
        "[2026-10-24 10:00:00] a.ERROR: password=",
    ] {
        assert!(
            run(&["-"], Some(input.as_bytes())).status.success(),
            "{input}"
        );
    }
}

/// The report of a log that names the value has the same rows, counts and order as the report of a log that
/// does not: only the value is gone.
#[test]
fn the_groups_stay_the_same() {
    let folder = Folder::new("rows");
    let value = "kiraz!Bahcesi!x";
    let log = |named: &str| {
        let mut log =
            format!("[2026-10-24 09:00:00] a.INFO: saved {{\"password\":\"{named}\"}} \n");
        for no in 0..60 {
            let text = match no % 5 {
                0 => format!("{value} refused for {no}"),
                1 => format!("device {value} offline"),
                2 => format!("device {} offline", WORDS[no / 5 % 12]),
                3 => format!("GET https://api.ornek.com/{value}?n={no} failed"),
                _ => format!(
                    "login {{\"exception\":\"[object] (App\\\\A(code: 0): sent {value} at /srv/app/A.php:3)\"}} "
                ),
            };
            writeln!(log, "[2026-10-24 10:{no:02}:00] a.ERROR: {text}").unwrap();
        }
        log
    };
    let report = |named: &str| -> String {
        let log = folder.write("a.log", log(named));
        written(&run(
            &["--all", "--format", "json", "--spikes", "1", &log],
            None,
        ))
    };
    let (shown, hidden) = (report("kirazBahcesi"), report(value));
    assert!(shown.contains(value) && !hidden.contains(value));
    assert_eq!(shown.replace(value, "<SECRET>"), hidden);
}

/// The memory file never holds a learned secret, loses the ones it held, and the error is still known.
#[test]
fn the_memory_file_does_not_keep_it() {
    let folder = Folder::new("memory");
    let memory = folder.0.join("memory.json");
    let memory = memory.to_str().unwrap();
    let nameless = format!("[2026-10-24 10:00:00] a.ERROR: login failed with {SECRET} today\n");
    let named = format!("[2026-10-24 11:00:00] a.INFO: saved password={SECRET} now\n");
    let first = folder.write("first.log", &nameless);
    assert!(run(&["--memory", memory, &first], None).status.success());
    assert!(fs::read_to_string(memory).unwrap().contains("kiraz"));

    let second = folder.write("second.log", named + &nameless);
    let with = format!("failed with {SECRET}");
    for (known, mark) in [(1, &["--fixed", &with][..]), (2, &[])] {
        let arguments = ["--memory", memory, "--format", "json", &second];
        let output = run(&[&arguments[..], mark].concat(), None);
        assert!(output.status.success(), "{}", stderr(&output));
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["memory"]["seen_groups"], known);
        for text in [written(&output), fs::read_to_string(memory).unwrap()] {
            assert_eq!(leak(&text, SECRET), None, "{text}");
        }
    }
}

/// The log names the secret on some days only. The error is the same one on the other days, in either
/// order: it is not first seen, what was marked stays marked, and the file does not get the secret back.
#[test]
fn an_error_is_known_on_days_without_the_name_too() {
    // Masking leaves something of the first in a pattern, and only `admin@<NUM>` of the second
    for (number, secret) in [SECRET, "admin@12345"].into_iter().enumerate() {
        days_with_and_without_the_name(&Folder::new(&format!("days-{number}")), secret);
    }
}

fn days_with_and_without_the_name(folder: &Folder, secret: &str) {
    let login =
        |day: u32, what: &str| format!("[2026-10-{day} 10:00:00] a.ERROR: login failed: {what}\n");
    let named =
        |day: u32| format!("[2026-10-{day} 11:00:00] a.INFO: saved password={secret} now\n");
    // One run of the program: its exit code, what it has not seen before and the state of every row
    let day = |memory: &str, log: String, mark: &[&str]| -> (Option<i32>, u64, Vec<String>) {
        let log = folder.write("day.log", log);
        let memory = folder.0.join(memory);
        let known = [
            "--memory",
            memory.to_str().unwrap(),
            "--fail-on",
            "first-seen",
        ];
        let rest = ["--level", "error", "--format", "json", &log];
        let output = run(&[&known[..], mark, &rest].concat(), None);
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let rows = report["patterns"]["rows"].as_array().unwrap().iter();
        let states = rows.map(|row| row["mark"]["state"].as_str().unwrap_or("").to_owned());
        let new = report["memory"]["first_seen"]["count"].as_u64();
        (output.status.code(), new.unwrap_or(0), states.collect())
    };
    let kept = |memory: &str| fs::read_to_string(folder.0.join(memory)).unwrap();
    let known = (Some(0), 0, vec![String::new()]);
    let marked = |state: &str| (Some(0), 0, vec![state.to_owned()]);
    let fix = ["--fixed", "login failed"];

    // Named, not named, named
    day("a.json", login(20, secret) + &named(20), &[]);
    let file = kept("a.json");
    assert_eq!(leak(&file, secret), None, "{file}");
    for log in [login(20, secret), login(20, secret) + &named(20)] {
        assert_eq!(day("a.json", log, &[]), known);
        assert_eq!(kept("a.json"), file);
    }
    // Not named, named, not named
    day("b.json", login(20, secret), &[]);
    for log in [login(20, secret) + &named(20), login(20, secret)] {
        assert_eq!(day("b.json", log, &[]), known);
        assert_eq!(kept("b.json"), file);
    }
    // Fixed on a day with the name or without it; it comes back only when it is seen after that
    for (memory, first) in [("c.json", named(20)), ("d.json", String::new())] {
        day(memory, login(20, secret) + &first, &fix);
        for name in [named(20), String::new()] {
            assert_eq!(day(memory, login(20, secret) + &name, &[]), marked("fixed"));
        }
        assert_eq!(day(memory, login(21, secret), &[]), marked("came_back"));
        // Fixed again, on a day without the name: the later decision holds
        assert_eq!(day(memory, login(21, secret), &fix), marked("fixed"));
        assert_eq!(
            day(memory, login(21, secret) + &named(21), &[]),
            marked("fixed")
        );
        assert_eq!(
            day(memory, login(22, secret) + &named(22), &[]),
            marked("came_back")
        );
        let file = kept(memory);
        assert_eq!(leak(&file, secret), None, "{file}");
    }
    // What is in the place of the secret is not always a secret: this is another error
    for other in [
        "timeout",
        "account-locked",
        "StockMissing",
        "E-20245",
        "SQLSTATE[42S02]",
    ] {
        for memory in ["a.json", "c.json"] {
            let new = (Some(3), 1, vec![String::new()]);
            assert_eq!(
                day(memory, login(23, other), &["--memory-read-only"]),
                new,
                "{other}"
            );
        }
    }
}

/// Names of files are in the report too.
#[test]
fn names_of_files_hide_it() {
    let folder = Folder::new("files");
    let named = format!("[2026-10-24 10:00:00] a.INFO: saved password={SECRET} now\n");
    let first = folder.write(&format!("{SECRET}.log"), &named);
    let second = folder.write(
        &format!("b-{SECRET}.log"),
        "[2026-10-24 10:00:01] a.ERROR: failed\n",
    );
    assert_hidden("one", &[&first], None);
    assert_hidden("two", &[&first, &second], None);
}

/// A log with more secrets than are remembered says so, once and in both languages, without one of them.
#[test]
fn too_many_secrets_are_said() {
    let folder = Folder::new("many");
    let mut log = String::new();
    for no in 0..400 {
        writeln!(
            log,
            "[2026-10-24 10:00:00] a.INFO: saved password=kvz-{no}xq7 now"
        )
        .unwrap();
    }
    log += "[2026-10-24 10:00:01] a.ERROR: kvz-7xq7 refused\n";
    let log = folder.write("a.log", log);
    for (language, expected) in [
        ("en", "Warning: the log names more secret values"),
        ("tr", "Uyarı: logda adıyla geçen gizli değerler"),
    ] {
        for extra in [&["--format", "json"][..], &["--watch"], &[]] {
            // `--watch` of a file does not end
            let (path, input) = match extra {
                ["--watch"] => ("-", Some(fs::read(&log).unwrap())),
                _ => (log.as_str(), None),
            };
            let output = run(
                &[extra, &["--lang", language, path]].concat(),
                input.as_deref(),
            );
            let errors = stderr(&output);
            assert_eq!(errors.matches(expected).count(), 1, "{extra:?}: {errors}");
            assert!(!errors.contains("kvz"), "{errors}");
            assert!(written(&output).contains("<SECRET> refused") || language == "tr");
        }
    }
    let few = folder.write(
        "b.log",
        "[2026-10-24 10:00:00] a.INFO: saved password=kvz-1xq7 now\n",
    );
    assert_eq!(stderr(&run(&[&few], None)), "");
}
