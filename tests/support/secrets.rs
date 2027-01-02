//! What the tests that look for made-up secrets in everything the program writes have in common.

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{self, Command, Output, Stdio};

// Not every test needs all of it
#[allow(dead_code)]
mod made_up;
pub use made_up::*;

/// Every form of output, with the sections that are only written on request.
pub const FORMATS: [&[&str]; 8] = [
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
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("veylog-secret-{}-{name}", process::id()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn write(&self, name: &str, bytes: impl AsRef<[u8]>) -> String {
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
pub fn run(arguments: &[&str], input: Option<&[u8]>) -> Output {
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

pub fn written(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// What of the value is in the text, in any of its forms; also a part of six letters and digits.
pub fn leak(text: &str, value: &str) -> Option<String> {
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
pub fn readings(text: String) -> [String; 3] {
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
