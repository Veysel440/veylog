//! A secret that the log names in one place is also hidden where the same log has it without a name,
//! before and after that place, and nothing else is hidden because of it. The program is really run on
//! generated files. All of the secrets are made up here.

use std::fmt::Write as _;
use std::ops::Range;

#[path = "support/secrets.rs"]
mod support;

use support::{
    FORMATS, Folder, LETTERS, LOWER, Random, json, leak, percent, readings, run, written,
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
                        Some(text.lines().find(|line| line.contains(&part))?.to_owned())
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
                    println!("{seed} {format:?}: {:?} in {line}", values[kind]);
                    println!("   named: {}", names[kind]);
                    if let Ok(folder) = std::env::var("KEEP") {
                        std::fs::copy(&with, format!("{folder}/{seed}.log")).unwrap();
                    }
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
