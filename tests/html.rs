//! `--format html` from the outside: the document veylog writes, its numbers against the JSON
//! report of the same options, and what must never be in it.
//!
//! A small tokenizer reads the document; it accepts only what the writer is meant to produce. How
//! the page looks and what its script does is checked in a real browser by
//! `scripts/html-report/browser_test.mjs`, which is run by hand.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{self, Command, Output, Stdio};

use serde_json::Value;

#[path = "support/accuracy_lab/sha256.rs"]
mod sha256;

const SAMPLE: &str = "ornekler/laravel.log";
const STYLE: &str = include_str!("../src/html/style.css");
const SCRIPT: &str = include_str!("../src/html/report.js");

fn command(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_veylog"));
    command
        .env_remove("VEYLOG_LANG")
        .env_remove("VEYLOG_DIL")
        .args(args);
    command
}

fn veylog(args: &[&str]) -> Output {
    command(args).output().expect("veylog runs")
}

/// The HTML report; the program must succeed without a warning. Only the line about `--safe` is written.
fn html(args: &[&str]) -> String {
    let output = veylog(&[&["--format", "html"], args].concat());
    assert_eq!(output.status.code(), Some(0), "{args:?}");
    let notes = String::from_utf8(output.stderr).expect("UTF-8");
    let notes: Vec<&str> = notes.lines().collect();
    let safe = args.iter().any(|arg| ["--safe", "--guvenli"].contains(arg));
    assert_eq!(notes.len(), usize::from(!safe), "{args:?}: {notes:?}");
    assert!(
        notes
            .iter()
            .all(|note| note.contains("--safe") || note.contains("--guvenli")),
        "{notes:?}"
    );
    String::from_utf8(output.stdout).expect("UTF-8")
}

fn json(args: &[&str]) -> Value {
    let output = veylog(&[&["--format", "json"], args].concat());
    serde_json::from_slice(&output.stdout).expect("JSON")
}

/// A log in a directory of its own, deleted with the test.
struct Log(PathBuf);

impl Log {
    fn new(directory: &str, text: &str) -> Log {
        let directory = std::env::temp_dir().join(format!("veylog-{}-{directory}", process::id()));
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("app.log"), text).unwrap();
        Log(directory)
    }

    fn path(&self) -> String {
        self.0.join("app.log").to_str().unwrap().to_owned()
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug)]
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    /// The text inside it, its children's included, with the entities decoded.
    text: String,
}

impl Element {
    fn attribute(&self, name: &str) -> Option<&str> {
        let mut attributes = self.attributes.iter();
        attributes
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    fn is(&self, name: &str, class: &str) -> bool {
        let classes = self.attribute("class").unwrap_or_default();
        self.name == name && classes.split(' ').any(|one| one == class)
    }
}

fn decode(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// The elements of the document in the order they start. Fails if a tag is not closed, if an
/// attribute is not written as `name="value"` and if a character that should have been escaped
/// is not.
fn elements(document: &str) -> Vec<Element> {
    let mut rest = document
        .strip_prefix("<!DOCTYPE html>\n")
        .expect("the document type comes first");
    let mut elements: Vec<Element> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    while let Some(at) = rest.find('<') {
        let text = &rest[..at];
        assert!(!text.contains('>'), "unescaped text: {text}");
        for part in text.split('&').skip(1) {
            let known = ["lt;", "gt;", "quot;", "#39;", "amp;"];
            assert!(known.iter().any(|one| part.starts_with(one)), "{text}");
        }
        for &element in &open {
            elements[element].text.push_str(&decode(text));
        }
        let end = at + rest[at..].find('>').expect("a tag ends");
        let tag = &rest[at + 1..end];
        rest = &rest[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            let last = open.pop().expect("an element is open");
            assert_eq!(elements[last].name, name);
            continue;
        }
        let closed = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let (name, mut left) = tag.split_once(' ').unwrap_or((tag, ""));
        let mut attributes = Vec::new();
        while !left.is_empty() {
            let name_end = left.find([' ', '=']).unwrap_or(left.len());
            let key = left[..name_end].to_owned();
            left = &left[name_end..];
            let mut value = "";
            if let Some(after) = left.strip_prefix("=\"") {
                let quote = after.find('"').expect("a value ends");
                value = &after[..quote];
                left = &after[quote + 1..];
            }
            attributes.push((key, decode(value)));
            left = left.strip_prefix(' ').unwrap_or(left);
        }
        elements.push(Element {
            name: name.to_owned(),
            attributes,
            text: String::new(),
        });
        if closed || ["meta", "input", "wbr"].contains(&name) {
            continue;
        }
        if ["style", "script"].contains(&name) {
            let (content, after) = rest.split_once(&format!("</{name}>")).expect("it ends");
            elements.last_mut().unwrap().text = content.to_owned();
            rest = after;
            continue;
        }
        open.push(elements.len() - 1);
    }
    assert!(open.is_empty(), "not closed: {open:?}");
    elements
}

/// The text of every element with this name and class, in order.
fn texts(elements: &[Element], name: &str, class: &str) -> Vec<String> {
    let mut matching = elements
        .iter()
        .filter(|element| element.is(name, class))
        .peekable();
    assert!(matching.peek().is_some(), "no {name}.{class}");
    matching.map(|element| element.text.clone()).collect()
}

/// What the details of the groups gather under "What is known": the number of the row in the group
/// table, and the names with their sentences. Nothing else may have such a part.
fn known(elements: &[Element]) -> Vec<(usize, Vec<(String, String)>)> {
    let mut known: Vec<(usize, Vec<(String, String)>)> = Vec::new();
    let (mut row, mut inside) = (None, false);
    for element in elements {
        if element.name == "tr" {
            let id = element.attribute("id").and_then(|id| id.strip_prefix('g'));
            (row, inside) = (id.map(|id| id.parse().unwrap()), false);
        } else if element.is("p", "known") {
            known.push((row.expect("a row of the group table"), Vec::new()));
            inside = true;
        } else if element.name == "td" {
            inside = false;
        } else if inside && element.name == "dt" {
            let findings = &mut known.last_mut().unwrap().1;
            findings.push((element.text.clone(), String::new()));
        } else if inside && element.name == "dd" {
            known.last_mut().unwrap().1.last_mut().unwrap().1 = element.text.clone();
        }
    }
    known
}

/// The rows of the group table: count, level number, first and last time as the script sorts
/// them.
fn group_keys(elements: &[Element]) -> Vec<[u64; 4]> {
    elements
        .iter()
        .filter(|element| element.name == "tr" && element.attribute("data-count").is_some())
        .map(|row| {
            ["data-count", "data-level", "data-first", "data-last"]
                .map(|key| row.attribute(key).unwrap().parse().unwrap())
        })
        .collect()
}

fn base64(hex: &str) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bits: String = hex
        .chars()
        .map(|digit| format!("{:04b}", digit.to_digit(16).unwrap()))
        .collect();
    let mut text: String = bits
        .as_bytes()
        .chunks(6)
        .map(|six| {
            let six = format!("{:0<6}", std::str::from_utf8(six).unwrap());
            char::from(LETTERS[usize::from_str_radix(&six, 2).unwrap()])
        })
        .collect();
    while !text.len().is_multiple_of(4) {
        text.push('=');
    }
    text
}

const LEVELS: [&str; 8] = [
    "DEBUG",
    "INFO",
    "NOTICE",
    "WARNING",
    "ERROR",
    "CRITICAL",
    "ALERT",
    "EMERGENCY",
];

#[test]
fn the_numbers_are_those_of_the_json_report() {
    for options in [
        &["--all"][..],
        &[],
        &["--top", "1"],
        &["--all", "--sort", "count"],
        &["--sort", "newest"],
        &["--all", "--level", "error"],
        &["--all", "--last", "2h", "--timezone", "+03:00"],
        &["--all", "--location", "line"],
    ] {
        let report = json(&[options, &[SAMPLE]].concat());
        for language in ["tr", "en"] {
            let args = [&["--lang", language], options, &[SAMPLE]].concat();
            let elements = elements(&html(&args));
            // Each number, and the note below it if there is one
            let start = elements.iter().position(|one| one.is("dl", "totals"));
            let end = elements.iter().position(|one| one.name == "section");
            let overview = &elements[start.unwrap()..end.unwrap()];
            let totals: Vec<(u64, &str)> = overview
                .iter()
                .enumerate()
                .filter(|(_, element)| element.name == "dd")
                .map(|(at, total)| {
                    let inside = overview[at + 1..].iter().take_while(|one| one.name != "dt");
                    let note = inside.clone().find(|one| one.is("span", "small"));
                    let note = note.map_or("", |note| note.text.as_str());
                    (
                        total.text.strip_suffix(note).unwrap().parse().unwrap(),
                        note,
                    )
                })
                .collect();
            let levels = report["levels"].as_object().unwrap();
            let count = |from: usize| -> u64 {
                let names = &LEVELS[from..];
                let counts = levels
                    .iter()
                    .filter(|(name, _)| names.contains(&name.to_uppercase().as_str()));
                counts.map(|(_, count)| count.as_u64().unwrap()).sum()
            };
            let groups = report["patterns"]["groups"].as_u64().unwrap();
            let rows = report["patterns"]["rows"].as_array().unwrap();
            let records = report["records"].as_u64().unwrap();
            let in_report = match rows.len() as u64 {
                shown if shown == groups => String::new(),
                shown if language == "tr" => format!("{shown} tanesi raporda"),
                shown => format!("{shown} in this report"),
            };
            let last = [(count(4), ""), (groups, &in_report)];
            // Without a filter the matching records are all of them: the number is not repeated
            let first = if options
                .iter()
                .any(|one| ["--level", "--last"].contains(one))
            {
                vec![(records, ""), (count(0), "")]
            } else {
                assert_eq!(records, count(0));
                let no_filter = ["filtre verilmedi", "no filter given"];
                vec![(records, no_filter[usize::from(language == "en")])]
            };
            assert_eq!(totals, [first, last.to_vec()].concat(), "{args:?}");
            let expected: Vec<[u64; 4]> = rows
                .iter()
                .map(|row| {
                    let time = |name: &str| {
                        let time = row[name].as_str().unwrap();
                        let digits: String = time.chars().filter(char::is_ascii_digit).collect();
                        digits.parse().unwrap()
                    };
                    let level = LEVELS.iter().position(|name| row["level"] == **name);
                    [
                        row["count"].as_u64().unwrap(),
                        level.unwrap() as u64,
                        time("first"),
                        time("last"),
                    ]
                })
                .collect();
            assert_eq!(group_keys(&elements), expected, "{args:?}");
            if language == "en" {
                let patterns: Vec<&str> = rows
                    .iter()
                    .map(|row| row["pattern"].as_str().unwrap())
                    .collect();
                assert_eq!(texts(&elements, "code", "find"), patterns, "{args:?}");
            }
            // The limit is said only when something was left out
            let shown = rows.len() as u64;
            let left_out = texts(&elements, "p", "hint").iter().any(|hint| {
                hint.contains(&format!("{shown} of {groups} rows"))
                    || hint.contains(&format!("{groups} satırdan {shown} tanesi"))
            });
            assert_eq!(left_out, shown < groups, "{args:?}");
        }
    }
}

/// What the chart shows is in the JSON report too: a lane for every level, a pill for every group
/// in it, and a track from the first record of a group to its last one.
#[test]
fn the_chart_is_drawn_from_the_numbers() {
    let percent = |element: &Element, name: &str| -> f64 {
        let value = element.attribute(name).unwrap();
        value.strip_suffix('%').unwrap().parse().unwrap()
    };
    let args = ["--lang", "en", "--all", "--compare", "15:00", SAMPLE];
    let report = json(&args);
    let elements = elements(&html(&args));

    // All records of the sample are of one day
    let second = |time: &str| -> f64 {
        let parts = time[11..]
            .split(':')
            .map(|part| part.parse::<f64>().unwrap());
        parts.fold(0.0, |sum, part| sum * 60.0 + part)
    };
    let rows = report["patterns"]["rows"].as_array().unwrap();
    let times = |name: &str| -> Vec<f64> {
        let times = rows.iter().map(|row| second(row[name].as_str().unwrap()));
        times.collect()
    };
    let (first, last) = (times("first"), times("last"));
    let start = first.iter().copied().fold(f64::MAX, f64::min);
    let end = last.iter().copied().fold(0.0, f64::max);
    let place = |time: f64| 3.0 + 94.0 * (time - start) / (end - start);

    let mut levels: Vec<(usize, &str, f64)> = report["levels"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, count)| {
            let level = LEVELS.iter().position(|one| *one == name.to_uppercase());
            (level.unwrap(), name.as_str(), count.as_f64().unwrap())
        })
        .filter(|(_, _, count)| *count > 0.0)
        .collect();
    levels.sort_by_key(|(level, _, _)| std::cmp::Reverse(*level));
    let total: f64 = levels.iter().map(|(_, _, count)| count).sum();
    let zones: Vec<usize> = (0..elements.len())
        .filter(|at| elements[*at].is("div", "zone"))
        .collect();
    assert_eq!(zones.len(), levels.len());
    let after = |at: usize| zones.get(at + 1).copied().unwrap_or(elements.len());
    let mut drawn = 0;
    for (at, (level, name, count)) in levels.iter().enumerate() {
        let class = ["debug", "info", "note", "warn", "err", "crit"][*level.min(&5)];
        let zone = &elements[zones[at]..after(at)];
        assert!(zone[0].is("div", class), "{name}");
        assert_eq!(zone[1].text, name.to_uppercase());
        let word = if *count == 1.0 { "record" } else { "records" };
        assert_eq!(zone[2].text, format!("{count} {word}"));
        let share = zone.iter().find(|one| one.name == "rect").unwrap();
        let expected = (100.0 * count / total).max(1.0);
        assert!((percent(share, "width") - expected).abs() < 0.01, "{name}");

        // Every group of the level is a number in its zone, or is counted as left out
        let water = zone.iter().find(|one| one.is("dd", "water")).unwrap();
        let links: Vec<usize> = (0..zone.len())
            .filter(|at| zone[*at].name == "a" && zone[*at].attribute("tabindex").is_some())
            .collect();
        for &link in &links {
            let target = zone[link].attribute("href").unwrap();
            let group: usize = target.strip_prefix("#g").unwrap().parse().unwrap();
            assert_eq!(rows[group]["level"], name.to_uppercase());
            let [title, line, pill, _, number] = &zone[link + 1..link + 6] else {
                unreachable!()
            };
            assert_eq!(title.text, rows[group]["pattern"].as_str().unwrap());
            assert!((percent(line, "x1") - place(first[group])).abs() < 0.06);
            assert!((percent(line, "x2") - place(last[group])).abs() < 0.06);
            assert_eq!(number.text, rows[group]["count"].to_string());
            assert!((percent(pill, "x") - place(first[group])).abs() < 0.06);
        }
        let groups = rows
            .iter()
            .filter(|row| row["level"] == name.to_uppercase())
            .count();
        let left_out = groups - links.len();
        assert_eq!(
            water.text.contains(&format!("{left_out} more in the list")),
            left_out > 0
        );
        drawn += links.len();
    }
    assert!(drawn > rows.len() / 2, "{drawn}");

    let mut tracks = elements
        .iter()
        .filter(|one| one.is("line", "run") && one.attribute("stroke-width").is_some());
    let mut widths: Vec<(u64, f64)> = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let track = tracks.next().unwrap();
        assert!((percent(track, "x1") - place(first[at])).abs() < 0.06);
        assert!((percent(track, "x2") - place(last[at])).abs() < 0.06);
        let width = track.attribute("stroke-width").unwrap().parse().unwrap();
        widths.push((row["count"].as_u64().unwrap(), width));
    }
    // More records, a thicker track
    widths.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(
        widths.windows(2).all(|two| two[0].1 <= two[1].1),
        "{widths:?}"
    );
    assert!(widths[0].1 < widths.last().unwrap().1);
    // The line of the comparison is at the same place in the chart and in every row
    let cuts: Vec<f64> = elements
        .iter()
        .filter(|one| one.is("line", "cut"))
        .map(|cut| percent(cut, "x1"))
        .collect();
    assert!(cuts.len() > rows.len());
    let cut = place(15.0 * 3600.0);
    assert!(cuts.iter().all(|at| (at - cut).abs() < 0.06), "{cuts:?}");

    // What the comparison found is said in the list too
    for (list, name) in [("new", "New"), ("gone", "Gone"), ("increased", "Increased")] {
        let expected = report["comparison"][list]["rows"].as_array().unwrap().len();
        let said = texts(&elements, "p", "change");
        assert_eq!(said.iter().filter(|one| *one == name).count(), expected);
    }

    // Without a comparison there is none of it
    let plain = html(&["--all", SAMPLE]);
    assert!(!plain.contains("class=\"cut") && !plain.contains("class=\"change\""));
}

/// The top of the page: the number of severe records and of their groups, and the first rows.
#[test]
fn the_page_says_where_to_start() {
    let first = |args: &[&str]| -> (String, Vec<String>) {
        let elements = elements(&html(&[&["--lang", "en"], args].concat()));
        let links = elements.iter().filter(|one| one.name == "li");
        let lead = elements.iter().find(|one| one.is("p", "lead"));
        let lead = lead.map(|one| one.text.clone()).unwrap_or_default();
        (lead, links.map(|one| one.text.clone()).collect())
    };
    for args in [
        &[SAMPLE][..],
        &["--all", "--sort", "count", SAMPLE],
        &["--top", "2", SAMPLE],
    ] {
        let (lead, links) = first(args);
        let rows = &json(args)["patterns"]["rows"];
        let rows = rows.as_array().unwrap();
        assert_eq!(lead, "18 records at ERROR or above, in 7 groups.");
        assert_eq!(links.len(), rows.len().min(3));
        for (link, row) in links.iter().zip(rows) {
            assert!(link.starts_with(row["level"].as_str().unwrap()), "{link}");
            assert!(
                link.contains(&format!(" {} record", row["count"])),
                "{link}"
            );
            assert!(link.contains(row["pattern"].as_str().unwrap()), "{link}");
        }
    }
    let calm = Log::new("calm", "[2026-10-24 10:00:00] local.INFO: Started\n");
    let (lead, links) = first(&[&calm.path()]);
    assert_eq!(
        (lead.as_str(), links.len()),
        ("No record is at ERROR or above.", 1)
    );
    let one = Log::new("one", "[2026-10-24 10:00:00] local.ERROR: Refused\n");
    assert_eq!(
        first(&[&one.path()]).0,
        "1 record at ERROR or above, in 1 group."
    );
    let empty = Log::new("nothing", "");
    assert_eq!(first(&[&empty.path()]), (String::new(), Vec::new()));
}

/// The story of the task: what appeared after a deploy at 15:00, and two errors with the same
/// text in two places.
#[test]
fn the_comparison_has_the_rows_of_the_report() {
    let args = ["--lang", "en", "--all", "--compare", "15:00", SAMPLE];
    let report = &json(&args)["comparison"];
    let document = html(&args);
    let (_, section) = document.split_once("id=\"comparison\"").unwrap();
    let mut parts = section.split("<h3>").skip(1);
    for name in ["new", "gone", "increased", "decreased"] {
        let part = parts.next().unwrap();
        let expected = report[name]["rows"].as_array().unwrap();
        let count = match (expected.len(), report[name]["strong"].as_u64()) {
            (0, _) => "none".to_owned(),
            (count, None) => count.to_string(),
            (count, Some(strong)) => format!("{count} ({strong} strong)"),
        };
        let heading = part.split_once("</h3>").unwrap().0;
        assert!(heading.ends_with(&format!(": {count}")), "{heading}");
        assert_eq!(part.matches("<tbody>").count(), expected.len().min(1));
        assert_eq!(part.matches("<th scope=\"row\"").count(), expected.len());
        for row in expected {
            let counts = format!(
                "<tr><td class=\"n\">{}</td><td class=\"n\">{}</td>",
                row["before"], row["after"]
            );
            assert!(part.contains(&counts), "{name}: {counts}");
            if name == "new" || name == "gone" {
                let evidence = format!(
                    "{counts}\n<td class=\"period\">weak, may be chance (seen in {} of 12 time slices)</td>",
                    row["slices_seen"]
                );
                assert!(part.contains(&evidence), "{name}: {evidence}");
            }
        }
    }
    assert!(parts.next().is_none());
    let elements = elements(&document);
    let new = elements
        .iter()
        .position(|element| {
            element.is("table", "rows")
                && element
                    .attribute("aria-label")
                    .is_some_and(|label| label.starts_with("New"))
        })
        .unwrap();
    let key = elements[new..]
        .iter()
        .find(|element| element.name == "tr" && element.text.contains("kargo_ucreti"))
        .expect("the new error");
    for part in ["15:02:11", "app/Services/SepetHesaplayici.php:88"] {
        assert!(key.text.contains(part), "{}", key.text);
    }

    let nulls: Vec<&Element> = elements
        .iter()
        .filter(|element| element.attribute("data-count").is_some())
        .filter(|row| row.text.contains("on null"))
        .collect();
    assert_eq!(nulls.len(), 2);
    assert!(nulls[0].text.contains("KategoriController.php"));
    assert!(nulls[1].text.contains("UrunController.php"));
}

#[test]
fn an_increase_has_its_ratio_and_no_ratio_is_invented() {
    let mut log = String::new();
    for minute in 0..60 {
        if minute % 30 == 0 {
            log += &format!("[2026-10-24 10:{minute:02}:00] local.ERROR: Payment refused\n");
        }
        log += &format!("[2026-10-24 11:{minute:02}:00] local.ERROR: Payment refused\n");
    }
    log += "[2026-10-24 11:30:00] local.ERROR: Only after\n";
    let log = Log::new("increase", &log);
    let document = html(&["--lang", "tr", "--compare", "11:00", &log.path()]);
    let elements = elements(&document);
    let periods = texts(&elements, "td", "period");
    assert_eq!(periods.len(), 2, "{periods:?}");
    // A pattern seen in only one half has no ratio
    assert_eq!(
        periods[0],
        "zayıf, tesadüf olabilir (4 zaman diliminin 1 tanesinde görüldü)"
    );
    assert!(periods[1].starts_with("saatte 2,0 → "), "{periods:?}");
    assert!(periods[1].ends_with(" kat); kanıtı güçlü"), "{periods:?}");
    for infinite in ["inf kat", "NaN", "∞"] {
        assert!(!document.contains(infinite), "{infinite}");
    }
}

#[test]
fn the_spikes_have_the_measures_of_the_report() {
    let args = ["--lang", "en", "--spikes", "10", SAMPLE];
    let spikes = &json(&args)["spikes"];
    let spikes = spikes["rows"].as_array().unwrap();
    assert_eq!(spikes.len(), 1);
    let found = elements(&html(&args));
    let periods = texts(&found, "td", "period");
    assert_eq!(periods, ["6 records in 16:10–16:20; strong"]);
    let heading = found
        .iter()
        .find(|element| element.attribute("id") == Some("spikes-title"));
    assert!(heading.unwrap().text.ends_with(": 1 (1 strong)"));
    let row = found
        .iter()
        .rev()
        .find(|element| element.name == "tr")
        .unwrap();
    let count = spikes[0]["count"].to_string();
    assert!(row.text.trim_start().starts_with(&count), "{}", row.text);
    assert!(row.text.contains("OdemeServisi.php:64"), "{}", row.text);

    // The track is of the spike: six minutes of nine hours
    let mut tracks = found.iter().rev().filter(|one| one.is("line", "run"));
    let track = tracks.next().unwrap();
    let [start, end] = ["x1", "x2"].map(|name| -> f64 {
        let value = track.attribute(name).unwrap();
        value.strip_suffix('%').unwrap().parse().unwrap()
    });
    assert!((0.5..1.5).contains(&(end - start)), "{track:?}");

    // No spike, and a log too short to look for one
    let none = html(&["--lang", "en", "--spikes", "5", SAMPLE]);
    assert!(none.contains("score &gt; 3.5): none</h2>"));
    let short = html(&["--lang", "en", "--spikes", "5", "ornekler/kuyruk.log"]);
    assert!(short.contains("at least 10 slices are needed"));
    assert!(short.contains("<dd>not measured</dd>"));
}

#[test]
fn the_periodic_errors_have_the_schedules_of_the_report() {
    // Every ten minutes for five hours; another error comes at no particular time
    let mut log = String::new();
    for minute in 0..300 {
        let time = format!("[2026-10-24 {:02}:{:02}", 10 + minute / 60, minute % 60);
        if minute % 10 == 4 {
            log += &format!("{time}:07] local.ERROR: Price list {minute} not found\n");
        }
        if minute * minute % 101 % 13 == 5 {
            log += &format!("{time}:41] local.ERROR: Card declined\n");
        }
        log += &format!("{time}:50] local.INFO: Page {minute} shown\n");
    }
    let log = Log::new("periodic", &log);
    let path = log.path();
    let args = ["--lang", "en", "--periodic", &path];
    let periodic = &json(&args)["periodic"];
    assert_eq!(periodic["count"], 1);
    let schedule = &periodic["rows"][0]["schedule"];
    assert_eq!(
        (&schedule["period_seconds"], &schedule["seen"]),
        (&600.into(), &30.into())
    );

    let document = html(&args);
    let found = elements(&document);
    let periods = texts(&found, "td", "period");
    assert_eq!(
        periods,
        ["every 10 minutes (:04, :14, :24…); 30 of 30 times"]
    );
    let heading = found
        .iter()
        .find(|element| element.attribute("id") == Some("periodic-title"));
    let title = "Periodic errors (WARNING and above, periods up to 1 h): 1";
    assert_eq!(heading.unwrap().text.trim(), title);
    let row = found.iter().rev().find(|element| element.name == "tr");
    let row = &row.unwrap().text;
    assert!(
        row.trim_start().starts_with("30") && row.contains("Price list"),
        "{row}"
    );
    assert!(document.contains("<a href=\"#periodic\">"));

    // No schedule, and a log too short to look for one
    let none = html(&["--lang", "en", "--periodic", SAMPLE]);
    assert!(none.contains("periods up to 3 h): none</h2>"));
    let short = html(&["--lang", "en", "--periodic", "--last", "1m", SAMPLE]);
    assert!(short.contains("a log of at least 3 minutes is needed"));
    assert!(short.contains("<dd>not measured</dd>"));
}

/// An error's details gather what the other parts of the report say about it, only what was asked
/// for, and only if there is more than one thing to gather.
#[test]
fn the_findings_about_a_group_are_together() {
    let mut log = String::new();
    for minute in 0..300 {
        let time = format!("[2026-10-24 {:02}:{:02}", 10 + minute / 60, minute % 60);
        if minute % 10 == 4 {
            log += &format!(
                "{time}:07] local.ERROR: Price list not found {{\"userId\":{minute},\"exception\":\"[object] (App\\\\NoPrices(code: 0): Price list not found at /srv/shop/app/Prices.php:3)\n[previous exception] [object] (PDOException(code: 0): x at /srv/shop/app/Db.php:9)\"}} \n"
            );
        }
        log += &format!("{time}:50] local.INFO: Page {minute} shown\n");
    }
    let directory = Log::new("known", "[2026-10-24 09:00:00] local.INFO: Page 1 shown\n");
    let path = directory.path();
    let memory = directory.0.join("memory.json");
    let memory = memory.to_str().unwrap();
    html(&["--memory", memory, &path]);
    fs::write(&path, log).unwrap();

    let pair = |name: &str, text: &str| (name.to_owned(), text.to_owned());
    let previous = pair("Previous exception", "PDOException (Db.php:9)");
    let users = pair("Users", "30");
    let page = |options: &[&str]| elements(&html(&[&["--lang", "en"], options, &[&path]].concat()));
    assert_eq!(
        known(&page(&[])),
        [(0, vec![previous.clone(), users.clone()])]
    );
    let all = page(&["--periodic", "--memory", memory, "--memory-read-only"]);
    let schedule = &texts(&all, "td", "period")[0];
    assert!(schedule.starts_with("every 10 minutes"), "{schedule}");
    assert_eq!(
        known(&all),
        [(
            0,
            vec![
                previous,
                pair("Schedule", schedule),
                pair("Memory", "seen for the first time"),
                users
            ]
        )]
    );
    // It is there once, not also where a single finding would stand
    let names = texts(&all, "dt", "");
    let previous = names.iter().filter(|name| *name == "Previous exception");
    // In the group table, in the table of the periodic errors and in the one of the memory
    assert_eq!(previous.count(), 3);

    let turkish = elements(&html(&["--lang", "tr", &path]));
    assert_eq!(texts(&turkish, "p", "known"), ["Ne biliniyor"]);
    assert_eq!(
        known(&turkish)[0].1,
        [
            pair("Önceki istisna", "PDOException (Db.php:9)"),
            pair("Kullanıcı", "30")
        ]
    );
}

/// One finding is not a collection: it stays where it was.
#[test]
fn a_single_finding_is_not_gathered() {
    for options in [
        &["--compare", "15:00"][..],
        &["--spikes", "10"],
        &["--periodic"],
        &[],
    ] {
        let found = elements(&html(&[&["--lang", "en"], options, &[SAMPLE]].concat()));
        for (row, findings) in known(&found) {
            let mut names: Vec<&str> = findings.iter().map(|one| one.0.as_str()).collect();
            names.dedup();
            assert!(names.len() > 1, "{options:?} {row}: {findings:?}");
        }
        // The Redis error has only its mark of the comparison
        assert!(
            known(&found).iter().all(|(row, _)| *row != 0),
            "{options:?}"
        );
    }
    // A chain alone is among the facts of the group
    let chain = "[2026-10-24 10:00:00] local.ERROR: a {\"exception\":\"[object] (B(code: 0): a at /srv/app/B.php:1)\n[previous exception] [object] (C(code: 0): x at /srv/app/C.php:2)\"} \n";
    let log = Log::new("single", chain);
    let found = elements(&html(&["--lang", "en", &log.path()]));
    assert_eq!(known(&found), []);
    let names = texts(&found, "dt", "");
    assert_eq!(
        names[names.len() - 5..],
        ["Exception", "File", "Previous exception", "First", "Last"]
    );
}

/// A new release, several spikes and a mark: the sentences are those of their own parts, the third
/// spike is the last one that is told, and no word says that one thing came from another.
#[test]
fn the_findings_are_the_sentences_of_their_parts() {
    let mut log = String::new();
    let error = |time: &str, release: usize, text: &str| {
        format!(
            "[2026-10-24 {time}] local.ERROR: {text} {{\"exception\":\"[object] (RuntimeException(code: 0): {text} at /srv/shop/releases/{release}/app/Queue.php:3)\"}} \n"
        )
    };
    for minute in 0..1_200 {
        let time = format!("{:02}:{:02}", minute / 60, minute % 60);
        let release = 41 + usize::from(minute >= 300);
        if minute % 7 == 0 {
            log += &error(&format!("{time}:10"), release, "Card declined");
        }
        // Five times after the release
        if minute > 300 && minute % 180 == 30 {
            for second in 0..40 {
                log += &error(&format!("{time}:{second:02}"), release, "Queue is full");
            }
        }
    }
    let log = Log::new("sentences", &log);
    let path = log.path();
    let memory = log.0.join("memory.json");
    let memory = memory.to_str().unwrap();
    let marked = veylog(&["--memory", memory, "--known", "is full", &path]);
    assert!(marked.status.success());
    for lang in ["en", "tr"] {
        let options = [
            "--lang",
            lang,
            "--compare",
            "release",
            "--spikes",
            "10",
            "--memory",
            memory,
            "--memory-read-only",
            &path,
        ];
        let found = elements(&html(&options));
        let periods = texts(&found, "td", "period");
        let [evidence, spikes @ ..] = &periods[..] else {
            panic!("{periods:?}");
        };
        let queue = known(&found);
        let queue = queue.iter().find(|(_, findings)| findings.len() > 3);
        let findings = &queue.expect("the queue has findings").1;
        let (comparison, spike, more, status) = match lang {
            "en" => (
                (
                    "Comparison",
                    "New: release 41 → 42, 0 records before, 200 after; evidence: ",
                ),
                "Spike",
                "+2 more",
                ("Status", "known"),
            ),
            _ => (
                (
                    "Karşılaştırma",
                    "Yeni: sürüm 41 → 42, önce 0, sonra 200 kayıt; kanıt: ",
                ),
                "Ani artış",
                "+2 başka",
                ("Durum", "biliniyor"),
            ),
        };
        assert_eq!(spikes.len(), 5, "{spikes:?}");
        let mut expected = vec![(
            comparison.0.to_owned(),
            format!("{}{evidence}", comparison.1),
        )];
        let told = spikes[..3].iter().map(String::as_str).chain([more]);
        expected.extend(told.map(|text| (spike.to_owned(), text.to_owned())));
        expected.push((status.0.to_owned(), status.1.to_owned()));
        assert_eq!(findings, &expected);
        for (name, text) in findings {
            let said = format!("{name} {text}").to_lowercase();
            for word in ["cause", "because", "due to", "neden", "yüzünden", "kaynak"] {
                assert!(!said.contains(word), "{said}");
            }
        }
    }
}

#[test]
fn the_log_quality_has_the_numbers_of_the_report() {
    let args = ["--lang", "en", "--quality", SAMPLE];
    let quality = &json(&args)["quality"];
    let document = html(&args);
    let found = elements(&document);
    let heading = found
        .iter()
        .find(|element| element.attribute("id") == Some("quality-title"));
    assert_eq!(
        heading.unwrap().text.trim(),
        "Log quality: missing information: 4"
    );
    let list = found.iter().find(|element| element.name == "ul").unwrap();
    let (errors, coverage) = (&quality["error_records"], &quality["coverage"]);
    for line in [
        format!(
            "Errors without a user: {} of {errors} (33%)",
            quality["errors_without_user"]
        ),
        format!("no record: {}", quality["orphan_lines"]),
        format!("below WARNING: {}", quality["records_below_warning"]),
        format!(
            "{} of {} kinds of errors",
            coverage["seen_once"], coverage["error_kinds"]
        ),
        format!("at most {})", coverage["expected_new_events_max"]),
    ] {
        assert!(list.text.contains(&line), "{line}\n{}", list.text);
    }
    assert!(document.contains("<a href=\"#quality\">"));
    assert!(!html(&["--lang", "en", SAMPLE]).contains("quality"));
}

/// The rows `--top` leaves out are not in the document, not even hidden.
#[test]
fn rows_left_out_are_not_in_the_document() {
    let all = html(&["--lang", "en", "--all", "--compare", "15:00", SAMPLE]);
    let one = html(&["--lang", "en", "--top", "1", "--compare", "15:00", SAMPLE]);
    assert!(all.contains("kargo_ucreti") && all.contains("UrunController"));
    assert!(!one.contains("kargo_ucreti") && !one.contains("UrunController"));
    assert!(one.contains("1 of 24 rows"));
    assert!(one.contains("1 of 7 rows") && one.contains("1 of 10 rows"));
}

/// Personal data that masking takes out of the patterns, and the directories of the server.
#[test]
fn raw_values_are_not_in_the_document() {
    let record = |time: String, number: u32| {
        format!(
            r#"[2026-10-24 {time}] local.ERROR: Login of canary{number}@example.com from 203.0.113.{number} refused {{"userId":7716,"token":"canary-context","exception":"[object] (RuntimeException(code: 0): Login refused at /home/canaryuser/Sites/shop/app/Login.php:12)
[stacktrace]
#0 /home/canaryuser/Sites/shop/app/Http/Kernel.php(44): loginFrame()
"}}
[2026-10-24 {time}] local.WARNING: Account of canaryname{} was locked
"#,
            ["anna", "bora", "cem"][number as usize % 3]
        )
    };
    let mut log = String::new();
    for slice in 0..12 {
        let (hour, minute) = (10 + slice / 6, slice % 6 * 10);
        log += &record(format!("{hour}:{minute:02}:00"), slice);
        if slice == 6 {
            for second in 1..9 {
                log += &record(format!("{hour}:{minute:02}:{second:02}"), 20 + second);
            }
        }
    }
    // Only after the comparison point
    log += "[2026-10-24 11:55:00] local.ERROR: Signup of canary@example.com failed\n";
    let log = Log::new("canarydirectory", &log);
    let path = log.path();
    let options = ["--all", "--spikes", "10", "--compare", "11:00", &path];
    // The other formats do show them: the log really holds what the page must not
    let markdown = veylog(&[&["--format", "markdown"], &options[..]].concat());
    let markdown = String::from_utf8(markdown.stdout).unwrap();
    for shown in [
        "@example.com",
        "203.0.113.",
        "canaryname",
        "/home/canaryuser",
        "canarydirectory",
    ] {
        assert!(markdown.contains(shown), "{shown}:\n{markdown}");
    }
    for language in ["en", "tr"] {
        let document = html(&[&["--lang", language], &options[..]].concat());
        // A place where a path may break must not hide it from this test
        let whole = document.replace("<wbr>", "");
        for hidden in [
            "canary",
            "example.com",
            "203.0.113",
            "7716",
            "Sites",
            "/home",
        ] {
            assert!(
                !document.contains(hidden) && !whole.contains(hidden),
                "{language}: {hidden}"
            );
        }
        assert!(whole.contains("…/Login.php:12"));
        assert!(document.contains("<title>veylog: app.log</title>"));
        // Both sections had rows to leak from
        let elements = elements(&document);
        assert!(texts(&elements, "table", "rows").len() >= 3);
    }
}

/// Markup, quotes, control characters and a closing script in every place the log reaches.
#[test]
fn log_text_is_only_text() {
    let nasty = r#"</code><script>alert(1)</script><img src=x onerror=alert(2)> "q" 'a' &lt; &amp; <!-- ]]> {{x}} 👩‍💻 ığüşöç"#;
    let log = format!(
        "[2026-10-24 10:00:00] local.ERROR: {nasty} \u{1b}[2J\u{202e}ters\n\
         [2026-10-24 10:00:01] local.ERROR: Bad path {{\"exception\":\"[object] (RuntimeException(code: 0): Bad path at /var/www/shop/app/<b>\\\"x'&.php:5)\\n[stacktrace]\\n#0 /var/www/shop/vendor/laravel/a.php(1): total()\\n\"}}\n"
    );
    let log = Log::new("nasty", &log);
    let path = log.path();
    let args = ["--lang", "en", "--compare", "10:00:01", &path];
    let document = html(&args);
    let found = elements(&document);
    let pattern = texts(&found, "code", "find")
        .into_iter()
        .find(|text| text.contains("alert"))
        .unwrap();
    // Spaces are the same as in the pattern of the JSON report
    let report = json(&["--all", &path]);
    let rows = report["patterns"]["rows"].as_array().unwrap();
    let original = rows
        .iter()
        .map(|row| row["pattern"].as_str().unwrap())
        .find(|text| text.contains("alert"))
        .unwrap();
    assert_eq!(
        pattern,
        original
            .replace('\u{1b}', "␛")
            .replace('\u{202e}', "\\u{202e}")
    );
    assert!(pattern.contains("👩‍💻 ığüşöç"));
    let files = texts(&found, "p", "place");
    assert!(
        files.iter().any(|file| file.contains("<b>\"x'&.php:5")),
        "{files:?}"
    );

    // Only the elements the writer makes, one style and one script, no handler, no address
    let known = [
        "html", "head", "meta", "title", "style", "body", "header", "div", "h1", "span", "label",
        "select", "option", "dl", "dt", "dd", "p", "main", "section", "h2", "h3", "table", "thead",
        "tbody", "tr", "th", "td", "ol", "li", "svg", "text", "rect", "line", "a", "b", "i",
        "input", "button", "kbd", "path", "details", "summary", "code", "time", "wbr", "aside",
        "footer", "script",
    ];
    for element in &found {
        assert!(known.contains(&element.name.as_str()), "{element:?}");
        for (name, value) in &element.attributes {
            assert!(!name.starts_with("on") && name != "src" && name != "style");
            assert!(name != "href" || value.starts_with('#'), "{value}");
            assert!(!value.contains("alert"), "{value}");
            if name.starts_with("data-") && name != "data-key" {
                assert!(value.bytes().all(|byte| byte.is_ascii_digit()), "{value}");
            }
        }
    }
    for single in ["style", "script"] {
        let count = found.iter().filter(|element| element.name == single);
        assert_eq!(count.count(), 1, "{single}");
    }
    let body = document.split_once("<body>").unwrap().1;
    let body = body.split_once("<script>").unwrap().0;
    assert!(!body.chars().any(|c| c.is_control() && c != '\n'));
}

/// The page works alone: it names no other address, and its policy allows only its own two parts.
#[test]
fn the_document_needs_nothing_else() {
    let document = html(&["--lang", "tr", "--all", SAMPLE]);
    assert!(
        document
            .starts_with("<!DOCTYPE html>\n<html lang=\"tr\">\n<head>\n<meta charset=\"utf-8\">\n")
    );
    assert!(document.ends_with("</script>\n</body>\n</html>\n"));
    assert!(html(&["--lang", "en", SAMPLE]).contains("<html lang=\"en\">"));
    for part in [STYLE, SCRIPT] {
        assert_eq!(document.matches(part).count(), 1);
        for forbidden in [
            "://",
            "url(",
            "@import",
            "</",
            "innerHTML",
            "eval(",
            "fetch(",
            "XMLHttpRequest",
            "Storage",
            "cookie",
            "import(",
        ] {
            assert!(!part.contains(forbidden), "{forbidden}");
        }
    }
    let elements = elements(&document);
    let policy = elements
        .iter()
        .find(|element| element.attribute("http-equiv") == Some("Content-Security-Policy"))
        .and_then(|element| element.attribute("content"))
        .unwrap();
    let [style, script] = [STYLE, SCRIPT].map(|part| base64(&sha256::sha256_hex(part.as_bytes())));
    assert_eq!(
        policy,
        format!(
            "default-src 'none'; style-src 'sha256-{style}'; script-src 'sha256-{script}'; base-uri 'none'; form-action 'none'"
        ),
        "put the new hashes in src/html/mod.rs"
    );
}

/// Without the script the report is whole, and nothing that needs the script is shown.
#[test]
fn controls_are_hidden_until_the_script_starts() {
    let found = elements(&html(&["--lang", "en", SAMPLE]));
    let mut controls = 0;
    for element in &found {
        if element.is(&element.name, "needs-js") {
            assert!(element.attribute("hidden").is_some(), "{element:?}");
            controls += 1;
        }
        // Hidden parts other than the controls: the text for a search without a result, the
        // button of a long table, the panel for the details and, inside the controls, the chosen
        // time and the word after copying
        if element.attribute("hidden").is_some() && !element.is(&element.name, "needs-js") {
            let id = element.attribute("id").unwrap_or(&element.text);
            assert!(
                ["no-match", "more", "panel", "chosen-time", "Copied"].contains(&id),
                "{id}"
            );
        }
    }
    assert_eq!(controls, 5);
    // The panel holds nothing of the report: the script copies one group into it
    let panel = texts(&found, "aside", "");
    let words = "Selected groupCopyCopied No group is selected. Choose a pattern in the list to see its details.";
    assert_eq!(
        panel[0].split_whitespace().collect::<Vec<_>>().join(" "),
        words
    );
    let sorted: Vec<&str> = found
        .iter()
        .filter(|element| element.attribute("aria-sort") == Some("descending"))
        .map(|element| element.text.as_str())
        .collect();
    assert_eq!(sorted, ["Level"]);
    // Every control has a label around it or a name of its own
    for (id, name) in [
        ("from", "Start of the time range"),
        ("to", "End of the time range"),
        ("previous", "Previous group"),
        ("next", "Next group"),
    ] {
        let mut same = found.iter().filter(|one| one.attribute("id") == Some(id));
        assert_eq!(same.next().unwrap().attribute("aria-label"), Some(name));
    }
    for (id, element) in [("theme", "select"), ("search", "input")] {
        let label = format!("<{element} id=\"{id}\"");
        let document = html(&["--lang", "en", SAMPLE]);
        let before = document.split_once(&label).unwrap().0;
        assert!(before.rfind("<label") > before.rfind("</label>"), "{id}");
    }
}

#[test]
fn every_kind_of_nothing_has_its_own_text() {
    let empty = Log::new("empty", "");
    for (language, text) in [("en", "The file is empty."), ("tr", "Dosya boş.")] {
        let found = elements(&html(&["--lang", language, &empty.path()]));
        assert_eq!(texts(&found, "p", "empty"), [text]);
        assert!(!found.iter().any(|element| element.name == "input"));
    }
    let other = Log::new("other", "not a log\n");
    let output = veylog(&["--format", "html", &other.path()]);
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("Warning: "));
    let found = elements(std::str::from_utf8(&output.stdout).unwrap());
    let reason = "The file has no record in a known log format.";
    assert_eq!(texts(&found, "p", "empty"), [reason]);

    let found = elements(&html(&["--level", "emergency", SAMPLE]));
    let reason = texts(&found, "p", "empty");
    assert!(reason[0].starts_with("No record matches the filter."));
    let totals: Vec<&str> = found
        .iter()
        .skip_while(|element| !element.is("dl", "totals"))
        .filter(|element| element.name == "dd")
        .take(4)
        .map(|element| element.text.as_str())
        .collect();
    assert_eq!(totals, ["59", "0", "0", "0"]);
}

#[test]
fn standard_input_has_a_name_in_the_language() {
    for (language, name) in [("en", "<standard input>"), ("tr", "<standart girdi>")] {
        let mut child = command(&["--lang", language, "--format", "html", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let log = fs::read(SAMPLE).unwrap();
        child.stdin.take().unwrap().write_all(&log).unwrap();
        let output = child.wait_with_output().unwrap();
        let found = elements(std::str::from_utf8(&output.stdout).unwrap());
        let title = found
            .iter()
            .find(|element| element.name == "title")
            .unwrap();
        assert_eq!(title.text, format!("veylog: {name}"));
        // The same log, the same page
        let file = html(&["--lang", language, SAMPLE]);
        assert_eq!(group_keys(&elements(&file)), group_keys(&found));
    }
}

#[test]
fn the_report_is_whole_before_fail_on_exits() {
    let output = veylog(&["--format", "html", "--fail-on", "error", SAMPLE]);
    assert_eq!(output.status.code(), Some(3));
    let document = String::from_utf8(output.stdout).unwrap();
    assert_eq!(document, html(&[SAMPLE]));
    let message = String::from_utf8(output.stderr).unwrap();
    assert!(message.contains("--fail-on: 18 records"), "{message}");
}

#[test]
fn html_cannot_be_used_with_the_interface_or_watching() {
    for args in [
        &["--tui", "--format", "html", SAMPLE][..],
        &["--format", "html", "--tui", SAMPLE],
        &["--watch", "--format=html", SAMPLE],
        &["-b", "html", SAMPLE, "--watch"],
        &["-b", "html", "--watch", "--tui", SAMPLE],
        &["--watch", "--tui", SAMPLE, "-b", "html"],
    ] {
        let output = veylog(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        let message = String::from_utf8(output.stderr).unwrap();
        assert!(message.contains("html cannot be used with --"), "{message}");
        assert!(!message.contains('\u{1b}'));
    }
}

/// The readable text of the English page has no Turkish left in it. The log is English.
/// The memory has a section, a number at the top, and a mark on the groups it does not know.
#[test]
fn the_memory_marks_the_groups_seen_for_the_first_time() {
    let known = "[2026-10-24 10:00:00] local.ERROR: Disk full\n";
    let first_seen = "[2026-10-24 11:00:00] local.ERROR: Payment <b>declined</b>\n";
    let log = Log::new("memory", known);
    let path = log.path();
    let memory = log.0.join("memory.json");
    let memory = memory.to_str().unwrap();
    let page = html(&["--memory", memory, &path]);
    let titles = texts(&elements(&page), "h2", "");
    let title = "Memory (memory.json): new file, no earlier report to compare with; saving 1 group";
    assert!(titles.iter().any(|one| one == title), "{titles:?}");

    fs::write(&path, format!("{known}{first_seen}")).unwrap();
    let args = ["--memory", memory, "--memory-read-only", &path];
    let page = html(&args);
    // The directory of the file is not in the page
    assert!(!page.contains(log.0.to_str().unwrap()));
    let all = elements(&page);
    let marked: Vec<&Element> = all
        .iter()
        .filter(|one| one.name == "tr" && one.attribute("data-change").is_some())
        .collect();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].attribute("data-change"), Some("3"));
    assert!(marked[0].text.contains("Payment <b>declined</b>"));
    assert_eq!(texts(&all, "p", "change"), ["First seen"]);
    let button = all
        .iter()
        .find(|one| one.name == "button" && one.attribute("data-change") == Some("3"));
    assert_eq!(button.unwrap().text, "First seen 1");

    // A group can be both new in the comparison and unknown to the memory
    let page = html(&[&["--compare", "10:30"][..], &args].concat());
    let all = elements(&page);
    let marks: Vec<&str> = all
        .iter()
        .filter(|one| one.name == "tr")
        .filter_map(|one| one.attribute("data-change"))
        .collect();
    assert_eq!(marks, ["2", "0 3"]);
    assert_eq!(texts(&all, "p", "change"), ["Gone", "New · First seen"]);
}

/// Marked groups say so; a fixed one that is back has a mark of its own and a number at the top.
#[test]
fn a_fixed_group_that_came_back_is_marked() {
    let first = "[2026-10-24 10:00:00] local.ERROR: Disk full\n[2026-10-24 10:00:01] local.ERROR: No card\n";
    let log = Log::new("marks", first);
    let path = log.path();
    let memory = log.0.join("memory.json");
    let memory = memory.to_str().unwrap();
    let marked = veylog(&[
        "--memory", memory, "--fixed", "Disk", "--known", "card", &path,
    ]);
    assert!(marked.status.success());
    fs::write(
        &path,
        format!("{first}[2026-10-24 11:00:00] local.ERROR: Disk full\n"),
    )
    .unwrap();
    let page = html(&["--memory", memory, &path]);
    let all = elements(&page);
    assert_eq!(texts(&all, "p", "change"), ["Came back"]);
    let inside = texts(&all, "p", "inside");
    for status in [
        "status: came back, was fixed as of 2026-10-24 10:00:01",
        "status: known",
    ] {
        assert!(inside.iter().any(|one| one == status), "{inside:?}");
    }
    let button = all
        .iter()
        .find(|one| one.name == "button" && one.attribute("data-change").is_some());
    assert_eq!(button.unwrap().text, "Came back 1");
    assert!(
        texts(&all, "h3", "")
            .iter()
            .any(|one| one == "Came back: 1")
    );
    assert!(texts(&all, "dt", "").iter().any(|one| one == "Came back"));
}

/// Several files: their names, without directories, are in a section of their own.
#[test]
fn several_files_are_listed() {
    let log = Log::new("files", "[2026-10-24 10:00:00] local.ERROR: One\n");
    let two = log.0.join("<b>2.log");
    // Windows does not allow < in a name
    let two = if cfg!(windows) {
        log.0.join("2.log")
    } else {
        two
    };
    fs::write(&two, "[2026-10-23 10:00:00] local.ERROR: Two\nmore\n").unwrap();
    let page = html(&[&log.path(), two.to_str().unwrap()]);
    assert!(!page.contains(log.0.to_str().unwrap()));
    let all = elements(&page);
    assert_eq!(texts(&all, "h1", ""), ["2 files"]);
    let names: Vec<String> = texts(&all, "th", "pattern");
    let first = two.file_name().unwrap().to_str().unwrap();
    assert_eq!(names[names.len() - 2..], [first, "app.log"]);
    assert!(texts(&all, "h2", "").contains(&"Files: 2".to_owned()));
}

#[test]
fn the_english_page_is_english() {
    let mut log = String::new();
    for minute in 0..59 {
        log += &format!("[2026-10-24 10:{minute:02}:00] local.ERROR: Cart {minute} failed\n");
    }
    for second in 0..30 {
        log += &format!("[2026-10-24 10:40:{second:02}] local.ERROR: Cart {second} failed\n");
    }
    let log = Log::new("english", &log);
    let path = log.path();
    for options in [
        &["--spikes", "5", "--compare", "10:30"][..],
        &["--level", "emergency", "--spikes", "5"],
        &["--periodic"],
        &["--quality"],
        &["--last", "10m", "--timezone", "+03:00", "--top", "1"],
    ] {
        let found = elements(&html(&[&["--lang", "en"], options, &[&path]].concat()));
        let page = found.iter().find(|element| element.name == "body").unwrap();
        let labels = found.iter().filter_map(|one| one.attribute("aria-label"));
        for text in labels.chain([page.text.as_str()]) {
            let letters: String = text
                .chars()
                .filter(|c| "ğüşıöçĞÜŞİÖÇ".contains(*c))
                .collect();
            assert_eq!(letters, "", "{text}");
        }
        for word in ["Kalıp", "Dosya", "kayıt", "Adet", "Seviye"] {
            assert!(!page.text.contains(word), "{word}");
        }
    }
}

/// The buttons say how many groups they show, and only what the report has gets a button.
#[test]
fn the_filters_count_the_groups_of_the_report() {
    let args = ["--lang", "en", "--all", "--compare", "15:00", SAMPLE];
    let found = elements(&html(&args));
    let count = |name: &str, value: &str| {
        let rows = found.iter().filter(|one| one.name == "tr");
        rows.filter(|row| row.attribute(name) == Some(value))
            .count()
    };
    let buttons = |name: &str| -> Vec<(String, String)> {
        let all = found.iter().filter(|one| one.name == "button");
        all.filter_map(|one| Some((one.attribute(name)?.to_string(), one.text.clone())))
            .collect()
    };
    let levels = buttons("data-level");
    assert_eq!(levels.len(), 6);
    for (value, text) in &levels {
        let shown = text.rsplit(' ').next().unwrap();
        assert_eq!(shown, count("data-level", value).to_string(), "{text}");
    }
    // Nothing has increased in the sample
    let changes = buttons("data-change");
    let names: Vec<&str> = changes.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(names, ["New 7", "Gone 10"]);
    for (value, text) in &changes {
        assert!(text.ends_with(&format!(" {}", count("data-change", value))));
    }
    // Without a comparison there is nothing to say about it
    let plain = html(&["--lang", "en", "--all", SAMPLE]);
    assert!(!plain.contains("data-change=\""));
}

/// One moment has no part to choose.
#[test]
fn one_moment_has_no_time_range() {
    let log = Log::new(
        "one-moment",
        "[2026-10-24 10:00:00] production.ERROR: one\n",
    );
    let page = html(&[&log.path()]);
    assert!(!page.contains("id=\"from\""));
}
