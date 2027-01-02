//! `--secrets-file`: a value of a `.env` file that the program took is in nothing it writes, however
//! the log had it: as it is, encoded as in a URL or escaped as in JSON. The program is really run on
//! generated files, and everything it writes is looked at. All of the secrets are made up here.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output, Stdio};

/// Every form of output, with the sections that are only written on request.
const FORMATS: [&[&str]; 8] = [
    &["--all"],
    &["--all", "--lang", "tr"],
    &["--all", "--format", "json"],
    &["--all", "--format", "markdown"],
    &["--all", "--format", "html"],
    &["--all", "--safe"],
    &[
        "--all",
        "--format",
        "json",
        "--compare",
        "10:07",
        "--spikes",
        "1",
        "--periodic",
        "--quality",
    ],
    &[
        "--all",
        "--format",
        "html",
        "--compare",
        "10:07",
        "--spikes",
        "1",
        "--periodic",
        "--quality",
        "--lang",
        "tr",
    ],
];

/// A folder of the test's own, deleted at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("veylog-env-{}-{name}", process::id()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) -> String {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path.to_str().unwrap().to_owned()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs the program; `input` is written to its standard input.
fn run(arguments: &[&str], input: Option<&[u8]>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_veylog"))
        .env_remove("VEYLOG_LANG")
        .env_remove("VEYLOG_DIL")
        .args(arguments)
        .stdin(match input {
            Some(_) => Stdio::piped(),
            None => Stdio::null(),
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(input) = input {
        // The program may have ended already: then its output says why
        let _ = child.stdin.take().unwrap().write_all(input);
    }
    child.wait_with_output().unwrap()
}

fn written(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005) + 1;
        (self.0 >> 33) as usize % limit
    }

    fn of(&mut self, alphabet: &str, length: usize) -> String {
        let letters: Vec<char> = alphabet.chars().collect();
        (0..length)
            .map(|_| letters[self.below(letters.len())])
            .collect()
    }
}

const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const SIGNS: &str = "!@#$%^&*()-_=+[]{};:'\",.<>/?\\|`~ ";

/// The kinds of values: in all of them a part of at least six letters and digits is random, so that
/// also what is left of a value is found.
const KINDS: usize = 8;

fn secret(random: &mut Random, kind: usize) -> String {
    let part = |random: &mut Random| {
        let length = 6 + random.below(6);
        random.of(LETTERS, length)
    };
    match kind {
        // A password with signs, also at its beginning and its end
        0 => {
            let signs = random.of(SIGNS, 3);
            let inside = random.of(SIGNS, 2);
            format!("{signs}{}{inside}{}", part(random), random.of(SIGNS, 2)).replace("  ", " -")
        }
        1 => random.of(LOWER, 9),
        2 => random.of("0123456789abcdef", 32),
        3 => random.of(&format!("{LETTERS}+/"), 43) + "=",
        4 => random.of("0123456789", 10),
        5 => format!("şifre {} ğ🔑 {}İ", part(random), part(random)),
        6 => format!("ornek_{}_{}", random.of(LOWER, 10), random.of(LOWER, 7)),
        _ => format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n{}\n-----END PRIVATE KEY-----",
            random.of(LOWER, 48),
            random.of(LOWER, 20)
        ),
    }
}

/// The line of the `.env` file with this value, in one of the ways in which it can be written.
fn setting(random: &mut Random, number: usize, value: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"+/=_-".contains(&byte);
    match random.below(4) {
        0 if value.bytes().all(plain) => format!("KEY{number}_SECRET={value}\n"),
        1 if !value.contains(['\'', '\n']) => {
            format!("export KEY{number}_PASSWORD = '{value}' # comment\r\n")
        }
        2 if !value.contains('\n') => format!(
            "DATABASE{number}_URL=\"mysql://app:{}@db:3306/shop\"\n",
            percent(value)
        ),
        _ => {
            let value = value.replace('\\', "\\\\").replace('"', "\\\"");
            format!("KEY{number}_PASSWORD=\"{}\"\n", value.replace('$', "\\$"))
        }
    }
}

/// As PHP's `json_encode` writes it, without the quotes.
fn json(value: &str) -> String {
    let mut json = String::new();
    for letter in value.chars() {
        match letter {
            '"' | '\\' | '/' => json.extend(['\\', letter]),
            '\n' => json.push_str("\\n"),
            ' '..='~' => json.push(letter),
            _ => {
                for unit in letter.encode_utf16(&mut [0; 2]) {
                    write!(json, "\\u{unit:04x}").unwrap();
                }
            }
        }
    }
    json
}

/// As PHP's `rawurlencode` writes it.
fn percent(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte.into());
        } else {
            write!(encoded, "%{byte:02X}").unwrap();
        }
    }
    encoded
}

/// A log in which each value is in messages, contexts, exceptions, traces and addresses, in text and
/// in JSON, and where the program cuts messages.
fn log(random: &mut Random, values: &[String]) -> String {
    let mut log = String::new();
    let mut second = 0;
    for value in values {
        let (json, url) = (json(value), percent(value));
        let twice = self::json(&json);
        let digits = value.bytes().all(|byte| byte.is_ascii_digit());
        let bare = if digits {
            value.clone()
        } else {
            format!("\"{json}\"")
        };
        for round in 0..2 {
            let mut time = || {
                second += 7;
                format!("2026-10-24 10:{:02}:{:02}", second / 60 % 60, second % 60)
            };
            let n = random.below(1000);
            // Up to where a damaged line is kept, and the value over that place
            let filler = "x".repeat(1024 - 60 - random.below(value.len().min(40)));
            let entries = [
                format!(
                    "[{}] local.ERROR: login failed with {value} for user {n}\n",
                    time()
                ),
                format!(
                    "[{}] local.ERROR: GET https://api.ornek.com/v1?k={url}&page={n} failed\n",
                    time()
                ),
                format!(
                    "[{}] local.ERROR: refused {n} {{\"exception\":\"[object] (App\\\\Refused(code: 0): key {json} refused at /srv/app/A.php:{n})\n[stacktrace]\n#0 /srv/app/B.php(3): App\\\\A->go('{value}', {n})\n#1 {{main}}\n\"}} \n",
                    time()
                ),
                format!(
                    "[{}] local.WARNING: settings {n} {{\"k\":{bare},\"list\":[\"{json}\"]}} \n",
                    time()
                ),
                format!(
                    "[{}] local.WARNING: body {{\\\"k\\\":\\\"{twice}\\\"}} of {n}\n",
                    time()
                ),
                format!(
                    "{{\"message\":\"key {json} of {n}\",\"context\":{{\"k\":{bare},\"url\":\"https:\\/\\/api.ornek.com\\/?k={url}\",\"exception\":{{\"class\":\"RuntimeException\",\"message\":\"{json}\",\"code\":0,\"file\":\"/srv/app/A.php:{n}\"}}}},\"level\":400,\"level_name\":\"ERROR\",\"channel\":\"local\",\"datetime\":\"{}+00:00\",\"extra\":{{}}}}\n",
                    time().replace(' ', "T")
                ),
                format!("{{\"message\":\"{filler} {json} {json}\n"),
                format!("[{}] local.ERROR: {} {value}\n", time(), "long ".repeat(4)),
            ];
            for entry in entries {
                log += &entry;
            }
            if round == 0 {
                // The same at the end of a message that is as long as a message can be
                let filler = "long ".repeat((1 << 16) / 5);
                let filler = &filler[..(1 << 16) - random.below(value.len().min(30)) - 1];
                writeln!(log, "[{}] local.INFO: {filler}{value}", time()).unwrap();
            }
        }
    }
    log
}

/// What of the value is in the text, in any of its forms; also a part of six letters and digits.
fn leak(text: &str, value: &str) -> Option<String> {
    let lines = value.lines().filter(|line| !line.starts_with("-----"));
    let whole = lines.flat_map(|line| [line.to_owned(), json(line), percent(line)]);
    let parts = value
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|part| part.len() >= 6 && *part != "PRIVATE")
        .flat_map(|part| [&part[..6], &part[part.len() - 6..]])
        .map(str::to_owned);
    whole.chain(parts).find(|form| text.contains(form.as_str()))
}

/// The output and what a browser or a JSON parser makes of it.
fn readings(text: String) -> [String; 3] {
    let html = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ];
    let html = (html.iter()).fold(text.clone(), |text, (from, to)| text.replace(from, to));
    let json = [("\\/", "/"), ("\\\"", "\""), ("\\\\", "\\")];
    let json = (json.iter()).fold(text.clone(), |text, (from, to)| text.replace(from, to));
    [text, html, json]
}

/// The leak rate of accepted values is 0 in every output, and without the option the same log does
/// show every one of them.
#[test]
fn an_accepted_value_is_in_no_output() {
    look_for_leaks(0..4);
}

/// The same with files nobody looked at while the option was written; takes minutes.
#[test]
#[ignore = "slow: cargo test --test secrets_file -- --ignored"]
fn an_accepted_value_is_in_no_output_of_many_more() {
    look_for_leaks(1000..1040);
}

fn look_for_leaks(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        let folder = Folder::new(&format!("leak-{seed}"));
        let mut random = Random(0x5eed_0000 + 7919 * seed);
        let values: Vec<String> = (0..KINDS).map(|kind| secret(&mut random, kind)).collect();
        let env: String = (values.iter().enumerate())
            .map(|(number, value)| setting(&mut random, number, value))
            .collect();
        let log = log(&mut random, &values);
        let env = folder.write(".env", env);
        let path = folder.write("laravel.log", &log);
        let second = folder.write("second.log", &log);
        let memory = folder.0.join("memory.json");
        let memory = memory.to_str().unwrap();

        let look = |arguments: &[&str], input: Option<&[u8]>| {
            let output = run(&[&["--secrets-file", &env], arguments].concat(), input);
            assert!(
                output.status.success(),
                "{arguments:?}: {}",
                stderr(&output)
            );
            let note = format!("of {KINDS} settings in {env} are hidden");
            let note_tr = format!("{env} içindeki {KINDS} ayarın");
            let errors = stderr(&output);
            assert!(
                errors.contains(&note) || errors.contains(&note_tr),
                "{seed}: {errors}"
            );
            for text in readings(written(&output)) {
                for value in &values {
                    if let Some(part) = leak(&text, value) {
                        let line = text.lines().find(|line| line.contains(&part));
                        panic!("{seed} {arguments:?}: {value:?}: {part:?} in {line:?}");
                    }
                }
            }
        };
        for format in FORMATS {
            look(&[format, &[&path]].concat(), None);
        }
        look(&["--all", &path, &second], None);
        look(&["--all", "--spikes", "1", "-"], Some(log.as_bytes()));
        look(&["--all", "--watch", "-"], Some(log.as_bytes()));
        // Without the option they are there. Hexadecimal and Base64 text can be hidden all the same,
        // because of its shape
        let shown = readings(written(&run(&["--all", "--format", "json", &path], None)));
        for (kind, value) in values.iter().enumerate() {
            let shown = shown.iter().any(|text| leak(text, value).is_some());
            assert!(shown || [2, 3].contains(&kind), "{seed}: {value:?}");
        }

        for _ in 0..2 {
            run(&["--secrets-file", &env, "--memory", memory, &path], None);
            let kept = fs::read_to_string(memory).unwrap();
            for value in &values {
                assert_eq!(leak(&kept, value), None, "{seed}");
            }
        }
    }
}

/// Without any of the values in the log the report is the same, byte for byte.
#[test]
fn a_log_without_the_values_gives_the_same_report() {
    let folder = Folder::new("same");
    let env = folder.write(
        ".env",
        "DB_PASSWORD=kedi-Mavi7\nAPI_TOKEN=Zq8xVv0c3Gk8bT7y\nWALLET_PIN=48151623\n",
    );
    let mut random = Random(77);
    let values: Vec<String> = (0..KINDS).map(|kind| secret(&mut random, kind)).collect();
    let generated = folder.write("a.log", log(&mut random, &values));
    let logs =
        ["laravel", "karisik", "kuyruk", "zamanlayici"].map(|name| format!("ornekler/{name}.log"));
    for log in logs.iter().chain([&generated]) {
        for format in FORMATS {
            // The examples are of other hours
            if format.contains(&"--compare") && log != &generated {
                continue;
            }
            let plain = run(&[format, &[log]].concat(), None);
            let hidden = run(&[format, &["--secrets-file", &env, log]].concat(), None);
            assert!(
                plain.status.success() && hidden.status.success(),
                "{log} {format:?}"
            );
            assert!(plain.stdout == hidden.stdout, "{log} {format:?}");
        }
    }
}

/// A password of words on the list of `--safe` is hidden by the two options together.
#[test]
fn the_safe_report_hides_a_password_of_known_words() {
    let folder = Folder::new("safe");
    let env = folder.write(".env", "ADMIN_PASSWORD='user order payment table'\n");
    let log = "[2026-10-24 10:00:00] a.ERROR: login failed with user order payment table\n";
    let log = folder.write("a.log", log);
    assert!(written(&run(&["--safe", &log], None)).contains("user order payment table"));
    let text = written(&run(&["--safe", "--secrets-file", &env, &log], None));
    assert!(text.contains("login failed with <SECRET>"), "{text}");
    assert!(!text.contains("payment"), "{text}");
}

/// The groups stay together whatever the value is a part of.
#[test]
fn a_hidden_value_does_not_split_a_group() {
    let folder = Folder::new("groups");
    let env = folder.write(".env", "DB_PASSWORD=kedi-Mavi7\n");
    let mut log = String::new();
    for (minute, key) in ["kedi-Mavi7", "a", "b", "kedi-Mavi7"].iter().enumerate() {
        for text in [
            format!("GET https://api.ornek.com/{key}/x?k={key}&page=2 failed"),
            format!("cannot open /srv/{key}/storage/app/x.pdf"),
            format!("C:\\{key}\\x is locked"),
            format!("mysql://app:{key}@db/shop refused"),
            format!("login password={key} refused"),
        ] {
            writeln!(log, "[2026-10-24 10:{minute:02}:00] a.ERROR: {text}").unwrap();
        }
    }
    let log = folder.write("a.log", log);
    for option in [&["--secrets-file", &env][..], &[]] {
        let output = run(&[option, &["--format", "json", &log]].concat(), None);
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let mut rows: Vec<String> = (report["patterns"]["rows"].as_array().unwrap().iter())
            .map(|row| format!("{} {}", row["count"], row["pattern"].as_str().unwrap()))
            .collect();
        rows.sort();
        assert_eq!(
            rows,
            [
                "4 <PATH> is locked",
                "4 GET <URL> failed",
                "4 cannot open <PATH>",
                "4 login password=<SECRET> refused",
                "4 mysql://<SECRET>@db/shop refused",
            ]
        );
    }
}

/// A memory file that was filled without the option loses the value, and the error is still known.
/// A text on the command line finds the group by the value, which is not repeated.
#[test]
fn an_old_memory_file_is_cleaned() {
    let folder = Folder::new("memory");
    let env = folder.write(
        ".env",
        "DB_PASSWORD=kedi-Mavi-balon\nJWT_SECRET=sunflower\n",
    );
    let log = folder.write(
        "a.log",
        "[2026-10-24 10:00:00] a.ERROR: login failed with kedi-Mavi-balon today\n\
         [2026-10-24 10:01:00] a.ERROR: failed {\"exception\":\"[object] (App\\\\Sunflower(code: 0): x at /srv/sunflower/A.php:3)\"} \n\
         [2026-10-24 10:02:00] a.ERROR: login refused for sunflower yesterday\n",
    );
    let memory = folder.0.join("memory.json");
    let memory = memory.to_str().unwrap();
    assert!(run(&["--memory", memory, &log], None).status.success());
    let old = fs::read_to_string(memory).unwrap();
    assert!(
        old.contains("kedi-Mavi-balon") && old.contains("sunflower"),
        "{old}"
    );

    let marked = ["--memory", memory, "--fixed", "with kedi-Mavi-balon"];
    let hidden = ["--secrets-file", &env, "--format", "json", &log];
    let output = run(&[&marked[..], &hidden].concat(), None);
    assert!(output.status.success(), "{}", stderr(&output));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["memory"]["first_seen"]["count"], 0);
    assert_eq!(report["memory"]["seen_groups"], 3);
    let errors = stderr(&output);
    assert!(
        errors.contains("fixed: login failed with <SECRET> today"),
        "{errors}"
    );
    let kept = fs::read_to_string(memory).unwrap();
    for text in [written(&output), kept] {
        assert!(
            !text.contains("kedi-") && !text.contains("sunflower"),
            "{text}"
        );
    }

    let unknown = ["--memory", memory, "--fixed", "no kedi-Mavi-balon"];
    let output = run(&[&unknown[..], &hidden].concat(), None);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("\"no <SECRET>\""),
        "{}",
        stderr(&output)
    );
}

/// Names of files are in the report and in messages too; the format that is suggested for an unknown log
/// has only signs of it.
#[test]
fn names_and_suggestions_hide_the_value() {
    let folder = Folder::new("names");
    let env = folder.write(".env", "JWT_SECRET=sunflower\n");
    let record = "[2026-10-24 10:00:00] a.ERROR: failed\n";
    let log = folder.write("sunflower.log", record);
    let other = folder.write("sunflower-2.log", record);
    let mut unknown = String::new();
    for second in 10..40 {
        writeln!(
            unknown,
            "sunflower|24.10.2026 10:00:{second}|ERROR|failed {second}"
        )
        .unwrap();
    }
    let unknown = folder.write("other.txt", unknown);
    let missing = log.replace("sunflower.log", "sunflower-*.txt");
    for (arguments, code) in [
        (&["--format", "json", &log][..], 0),
        (&["--format", "json", &log, &other], 0),
        (&["--format", "json", "--safe", &log, &other], 0),
        (&["--safe", &log], 0),
        (&[&unknown], 0),
        (&[&missing], 1),
        (&[&missing.replace('*', "3")], 1),
        (&["--memory", &log, &other], 1),
    ] {
        let output = run(&[&["--secrets-file", &env], arguments].concat(), None);
        assert_eq!(output.status.code(), Some(code), "{arguments:?}");
        let text = written(&output);
        assert!(!text.contains("sunflower"), "{arguments:?}: {text}");
        assert!(
            text.contains("<SECRET>") || arguments == [&unknown],
            "{text}"
        );
    }
}

/// A file that cannot be used is an error before the log is read, and nothing of it is written.
#[test]
fn a_file_that_cannot_be_used_is_an_error() {
    let folder = Folder::new("errors");
    let log = folder.write("a.log", "[2026-10-24 10:00:00] a.ERROR: failed\n");
    let good = folder.write("good.env", "DB_PASSWORD=sunflower\n");
    let huge = "DB_PASSWORD=sunflower\n".repeat(4000);
    for (file, expected) in [
        (
            folder.0.join("missing").to_str().unwrap().to_owned(),
            "cannot be read: ",
        ),
        (folder.0.to_str().unwrap().to_owned(), "this is a directory"),
        (folder.write("huge", huge), "larger than 64 KB"),
        (
            folder.write("latin1", b"DB_PASSWORD=sunfl\xf6wer\n"),
            "not UTF-8",
        ),
        (folder.write("utf16", b"\xff\xfeD\0B\0"), "not UTF-8"),
        (
            folder.write("quote", "A=b\nDB_PASSWORD=\"sunflower\n"),
            "on line 2 is never closed",
        ),
    ] {
        for files in [&[file.as_str()][..], &[&good, &file]] {
            let mut arguments: Vec<&str> = vec![&log];
            arguments.extend(files.iter().flat_map(|file| ["--secrets-file", file]));
            let output = run(&arguments, None);
            assert_eq!(output.status.code(), Some(1), "{file}");
            assert!(output.stdout.is_empty(), "{file}");
            let errors = stderr(&output);
            assert!(errors.contains(&format!("{file}: ")), "{errors}");
            assert!(errors.contains(expected), "{errors}");
            assert!(!errors.contains("sunfl"), "{errors}");
        }
    }
    for arguments in [
        &["--secrets-file"][..],
        &["--secrets-file="],
        &["--secrets-file", "-"],
    ] {
        let output = run(&[&[log.as_str()], arguments].concat(), None);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
    }
}

/// An empty file, or one without a value to take, hides nothing and says so.
#[test]
fn nothing_taken_is_said() {
    let folder = Folder::new("nothing");
    let log = folder.write("a.log", "[2026-10-24 10:00:00] a.ERROR: root failed\n");
    for (env, expected) in [
        ("", "nothing is hidden because of it.\n"),
        (
            "DB_PASSWORD=root\n",
            "1 setting was not taken, it is short or ordinary: DB_PASSWORD.\n",
        ),
    ] {
        let env = folder.write(".env", env);
        let output = run(&["--secrets-file", &env, &log], None);
        assert!(output.status.success());
        let errors = stderr(&output);
        assert!(
            errors.starts_with("Warning: no value was taken from "),
            "{errors}"
        );
        assert!(errors.ends_with(expected), "{errors}");
        assert!(!errors.contains("root"), "{errors}");
        assert!(written(&output).contains("root failed"));
    }
}

/// Values of several files are hidden, and of an archive's log as well.
#[test]
fn several_files_and_a_compressed_log() {
    let folder = Folder::new("several");
    let first = folder.write("first.env", "DB_PASSWORD=sunflower\n");
    let second = folder.write("second.env", "DB_PASSWORD=kedi-Mavi7\n");
    let log = b"[2026-10-24 10:00:00] a.ERROR: sunflower and kedi-Mavi7\n";
    let log = folder.write("a.log.gz", gzip(log));
    let output = run(
        &["--gizli-dosya", &first, "--secrets-file", &second, &log],
        None,
    );
    let text = written(&output);
    assert!(text.contains("<SECRET> and <SECRET>"), "{text}");
    assert!(
        text.contains(&format!("of 2 settings in {first} and {second} are hidden")),
        "{text}"
    );
}

/// What others put around and into a line is removed before the values are looked for: Docker splits a
/// long line anywhere, a program can begin a color inside the value, Windows writes UTF-16.
#[test]
fn a_value_cut_by_an_envelope_is_found() {
    let folder = Folder::new("envelope");
    let env = folder.write(".env", "DB_PASSWORD=kedi-Mavi7\n");
    let docker = |text: &str| {
        let (text, time) = (json(text), "2026-10-24T10:00:00.123456789Z");
        format!("{{\"log\":\"{text}\",\"stream\":\"stdout\",\"time\":\"{time}\"}}\n")
    };
    let record = "[2026-10-24 10:00:00] a.ERROR: login with kedi-";
    let kubernetes = "2026-10-24T10:00:00.123456789Z stdout";
    let utf16 = format!("\u{feff}{record}Mavi7 failed\r\n");
    let utf16: Vec<u8> = utf16.encode_utf16().flat_map(u16::to_le_bytes).collect();
    for (name, log) in [
        ("docker", (docker(record) + &docker("Mavi7 failed\n")).into_bytes()),
        (
            "kubernetes",
            format!("{kubernetes} P {record}\n{kubernetes} F Mavi7 failed\n").into_bytes(),
        ),
        (
            "color",
            b"\x1b[32m2026-10-24T10:00:00Z\x1b[0m ERROR login with kedi-\x1b[1mMavi7\x1b[0m failed\n"
                .to_vec(),
        ),
        ("utf16", utf16),
    ] {
        let log = folder.write(name, log);
        let text = written(&run(&["--all", "--secrets-file", &env, &log], None));
        assert!(text.contains("login with <SECRET> failed"), "{name}: {text}");
        assert!(!text.contains("Mavi7"), "{name}: {text}");
    }
}

/// A gzip file with one stored block.
fn gzip(data: &[u8]) -> Vec<u8> {
    let length = u16::try_from(data.len()).unwrap();
    let mut file = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255, 1];
    file.extend(length.to_le_bytes());
    file.extend((!length).to_le_bytes());
    file.extend(data);
    let mut crc = u32::MAX;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    file.extend((!crc).to_le_bytes());
    file.extend(u32::from(length).to_le_bytes());
    file
}

/// A report in a format that is meant to be handed on says that there is one to share.
#[test]
fn a_report_to_hand_on_mentions_the_safe_one() {
    let note = |arguments: &[&str]| {
        let output = run(&[arguments, &["ornekler/kuyruk.log"]].concat(), None);
        assert!(output.status.success());
        stderr(&output)
    };
    for format in ["markdown", "html"] {
        let text = note(&["--format", format]);
        assert!(
            text.contains("--safe") && text.lines().count() == 1,
            "{text}"
        );
        let text = note(&["--format", format, "--lang", "tr"]);
        assert!(
            text.contains("--guvenli") && text.lines().count() == 1,
            "{text}"
        );
        assert_eq!(note(&["--format", format, "--safe"]), "");
    }
    for format in ["text", "json"] {
        assert_eq!(note(&["--format", format]), "");
    }
    // The exit code is that of the condition
    let arguments = [
        "--format",
        "html",
        "--fail-on",
        "debug",
        "ornekler/laravel.log",
    ];
    assert_eq!(run(&arguments, None).status.code(), Some(3));
}

/// A `.env` beside the log is not read unless it is named.
#[test]
fn the_file_is_never_looked_for() {
    let folder = Folder::new("looked-for");
    folder.write(".env", "DB_PASSWORD=sunflower\n");
    folder.write("a.log", "[2026-10-24 10:00:00] a.ERROR: sunflower\n");
    let output = Command::new(env!("CARGO_BIN_EXE_veylog"))
        .current_dir(Path::new(&folder.0))
        .arg("a.log")
        .output()
        .unwrap();
    assert!(written(&output).contains("sunflower"));
    assert!(output.stderr.is_empty());
}
