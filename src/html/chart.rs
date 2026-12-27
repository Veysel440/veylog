//! The drawn parts of the page: the timeline of the report, a lane for every level with a pill
//! for every group, and the small track in every row of the list. Everything is drawn from the
//! numbers of the report; nothing is decoration that could be taken for data.

use std::io::{self, Write};

use super::escape::{pattern, text};
use super::level_class;
use crate::datetime::DateTime;
use crate::kayit::Seviye;
use crate::lang::{Lang, current, pick};
use crate::rapor::{KalipSatiri, Ozet, ZamanGosterimi};

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// Distances between two marks of the scale. Longer ranges use whole multiples of the last one.
const STEPS: [i64; 20] = [
    1,
    5,
    15,
    30,
    MINUTE,
    5 * MINUTE,
    10 * MINUTE,
    30 * MINUTE,
    HOUR,
    2 * HOUR,
    3 * HOUR,
    6 * HOUR,
    12 * HOUR,
    DAY,
    2 * DAY,
    7 * DAY,
    14 * DAY,
    30 * DAY,
    90 * DAY,
    365 * DAY,
];
/// At most this many parts, so that their times fit next to each other on a phone.
const PARTS: i64 = 6;

/// Rows of pills in the lane of one level. What does not fit is counted in words; the list has it.
const LANES: usize = 3;
const LANE_HEIGHT: usize = 28;

/// The time everything is drawn on: the time range of the report.
pub struct Scale {
    start: i64,
    length: i64,
    largest: f64,
    cut: Option<DateTime>,
    /// How the times next to the drawing are written.
    pub times: ZamanGosterimi,
}

impl Scale {
    pub fn new(summary: &Ozet) -> Scale {
        let (start, end) = summary.zaman_araligi.map_or((0, 0), |(first, last)| {
            (first.epoch_seconds(), last.epoch_seconds())
        });
        // Only of the rows in the document: nothing in it may depend on those left out
        let rows = summary.gosterilecek_satirlar();
        Scale {
            start,
            length: end - start,
            largest: rows.iter().map(|row| row.adet).max().unwrap_or(1) as f64,
            cut: summary.karsilastirma.as_ref().map(|one| one.nokta),
            times: summary.zaman_gosterimi(),
        }
    }

    /// Percent of the width; a little is left free at both ends.
    fn place(&self, time: DateTime) -> f64 {
        self.place_of(time.epoch_seconds())
    }

    fn place_of(&self, seconds: i64) -> f64 {
        let share = if self.length == 0 {
            0.5
        } else {
            (seconds - self.start) as f64 / self.length as f64
        };
        3.0 + 94.0 * share.clamp(0.0, 1.0)
    }

    /// The round times inside the range, and the distance between them.
    fn marks(&self) -> (Vec<i64>, i64) {
        let step = STEPS
            .into_iter()
            .find(|step| self.length / step <= PARTS)
            .unwrap_or_else(|| {
                let year = STEPS[STEPS.len() - 1];
                year * (self.length / year / PARTS + 1)
            });
        let first = self.start.div_euclid(step) * step;
        let marks = (first..=self.start + self.length)
            .step_by(step as usize)
            .filter(|mark| *mark >= self.start)
            .collect();
        (marks, step)
    }

    /// The times above the lanes.
    fn write_ruler(&self, out: &mut impl Write) -> io::Result<()> {
        write!(
            out,
            "<svg class=\"ruler\" height=\"24\" aria-hidden=\"true\">"
        )?;
        let (marks, step) = self.marks();
        for mark in marks {
            let time = DateTime::from_epoch_seconds(mark).to_string();
            // Midnight is written as its day
            let name = if mark.rem_euclid(DAY) != 0 {
                &time[11..if step < MINUTE { 19 } else { 16 }]
            } else if step >= 90 * DAY {
                &time[..10]
            } else {
                &time[5..10]
            };
            let at = self.place_of(mark);
            write!(
                out,
                r#"<text x="{at:.2}%" y="15"{}>{name}</text>"#,
                anchor(at, 4.0)
            )?;
        }
        write!(out, "</svg>")
    }

    /// The marks of the scale and the time of the comparison, through all lanes.
    fn write_lines(&self, out: &mut impl Write) -> io::Result<()> {
        write!(out, "<svg class=\"lines\" aria-hidden=\"true\">")?;
        for mark in self.marks().0 {
            let at = self.place_of(mark);
            write!(
                out,
                r#"<line class="mark" x1="{at:.2}%" x2="{at:.2}%" y2="100%"/>"#
            )?;
        }
        self.write_cut(out)?;
        writeln!(out, "</svg>")
    }

    fn write_cut(&self, out: &mut impl Write) -> io::Result<()> {
        let Some(cut) = self.cut else { return Ok(()) };
        let at = self.place(cut);
        write!(
            out,
            r#"<line class="cut" x1="{at:.1}%" x2="{at:.1}%" y2="100%"/>"#
        )
    }

    /// The track of a row of a table, from its first record to its last, the thicker the more
    /// records there are. A line crosses all tracks at the time of the comparison.
    pub fn write_track(
        &self,
        out: &mut impl Write,
        count: usize,
        first: DateTime,
        last: DateTime,
    ) -> io::Result<()> {
        write!(out, "<svg class=\"track\" aria-hidden=\"true\">")?;
        self.write_cut(out)?;
        let many = (count.max(1) as f64).ln() / self.largest.max(2.0).ln();
        write!(
            out,
            r#"<line class="run" x1="{:.1}%" x2="{:.1}%" y1="50%" y2="50%" stroke-width="{:.0}"/></svg>"#,
            self.place(first),
            self.place(last),
            6.0 + 6.0 * many.min(1.0)
        )
    }

    /// The timeline: a lane for every level with records, the most severe first.
    pub fn write_chart(&self, out: &mut impl Write, summary: &Ozet) -> io::Result<()> {
        let levels: Vec<_> = summary.seviyeler.iter().filter(|(_, n)| *n > 0).collect();
        let total: usize = levels.iter().map(|(_, count)| count).sum();
        // For the script, which names the times that are chosen
        writeln!(
            out,
            "<div class=\"chart\" data-start=\"{}\" data-length=\"{}\">",
            self.start, self.length
        )?;
        self.write_ruler(out)?;
        if self.length > 0 {
            writeln!(
                out,
                "\n<div class=\"range needs-js\" hidden><input id=\"from\" type=\"range\" min=\"0\" max=\"200\" value=\"0\" autocomplete=\"off\" aria-label=\"{}\"><input id=\"to\" type=\"range\" min=\"0\" max=\"200\" value=\"200\" autocomplete=\"off\" aria-label=\"{}\"></div>",
                text(pick("Zaman aralığının başı", "Start of the time range")),
                text(pick("Zaman aralığının sonu", "End of the time range")),
            )?;
        }
        writeln!(out, "\n<div class=\"zones\">")?;
        self.write_lines(out)?;
        writeln!(out, "<dl class=\"levels\">")?;
        for &&(level, count) in &levels {
            let class = level_class(level);
            // One record among a million still has a bar; the exact number is next to it
            let share = (100.0 * count as f64 / total as f64).max(1.0);
            write!(
                out,
                r#"<div class="zone {class}"><dt>{}</dt><dd class="amount">{}<svg class="share" aria-hidden="true"><rect width="{share:.2}%" height="100%"/></svg></dd>"#,
                level.ad(),
                text(crate::lang::counted(count, "kayıt", "record", "records")),
            )?;
            self.write_zone(out, summary.gosterilecek_satirlar(), level)?;
            writeln!(out, "</div>")?;
        }
        writeln!(out, "</dl>\n</div>")?;
        if let Some(cut) = self.cut {
            let at = self.place(cut);
            writeln!(
                out,
                r#"<svg class="cut-name" height="22" aria-hidden="true"><text x="{at:.1}%" y="16"{}>▲ {} {}</text></svg>"#,
                anchor(at, 27.0),
                text(pick("karşılaştırma", "comparison")),
                &cut.to_string()[11..16]
            )?;
        }
        writeln!(out, "</div>")
    }

    /// The groups whose highest level is `level`: the number of records in a pill where the group
    /// was first seen, and a line from there to its last record. They are placed in the order of
    /// the report, each in the first row with room for it.
    fn write_zone(
        &self,
        out: &mut impl Write,
        rows: &[KalipSatiri],
        level: Seviye,
    ) -> io::Result<()> {
        // Where each row is taken; the pills must not touch on a screen 360 pixels wide
        let mut lanes: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut placed = Vec::new();
        let mut left_out = 0;
        for (at, row) in rows.iter().enumerate() {
            if row.seviye != level {
                continue;
            }
            let (first, last) = (self.place(row.ilk), self.place(row.son));
            let width = pill(row.adet);
            let half = (width as f64 / 2.0 + 2.0) / 3.2;
            let (from, to) = (first - half, (last + 1.0).max(first + half));
            let free = |lane: &Vec<(f64, f64)>| lane.iter().all(|&(a, b)| to <= a || b <= from);
            let lane = match lanes.iter().position(free) {
                Some(lane) => lane,
                None if lanes.len() < LANES => {
                    lanes.push(Vec::new());
                    lanes.len() - 1
                }
                None => {
                    left_out += 1;
                    continue;
                }
            };
            lanes[lane].push((from, to));
            placed.push((at, row, lane, first, last, width));
        }
        write!(
            out,
            r#"<dd class="water"><svg height="{}" aria-hidden="true">"#,
            lanes.len().max(1) * LANE_HEIGHT + 8
        )?;
        for (at, row, lane, first, last, width) in placed {
            let top = 4 + lane * LANE_HEIGHT;
            // The list says all of it again, so the links are for the pointer only
            write!(
                out,
                r##"<a href="#g{at}" tabindex="-1"><title>{}</title><line class="run" x1="{first:.1}%" x2="{last:.1}%" y1="{y}" y2="{y}"/><svg x="{first:.1}%" y="{}"><rect x="-{}" width="{width}" height="22" rx="11"/><text y="16" text-anchor="middle">{}</text></svg></a>"##,
                pattern(&row.kalip),
                top + 3,
                width / 2,
                row.adet,
                y = top + 14,
            )?;
        }
        write!(out, "</svg>")?;
        if left_out > 0 {
            let note = match current() {
                Lang::Tr => format!("{left_out} grup daha listede"),
                Lang::En => format!("{left_out} more in the list"),
            };
            write!(out, "<span class=\"rest\">{}</span>", text(note))?;
        }
        write!(out, "</dd>")
    }
}

/// The width of the pill with this number, in pixels.
fn pill(count: usize) -> usize {
    14 + 8 * count.to_string().len()
}

/// A text closer than `edge` percent to an end of the drawing goes inward from its place.
fn anchor(at: f64, edge: f64) -> &'static str {
    if at < edge {
        ""
    } else if at > 100.0 - edge {
        " text-anchor=\"end\""
    } else {
        " text-anchor=\"middle\""
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale(start: &str, end: &str) -> Scale {
        let [start, end] = [start, end].map(|time| DateTime::from_record(time).epoch_seconds());
        Scale {
            start,
            length: end - start,
            largest: 1.0,
            cut: None,
            times: ZamanGosterimi::Saat,
        }
    }

    #[test]
    fn the_scale_has_round_times() {
        for (start, end, names) in [
            (
                "2026-10-24 08:59:58",
                "2026-10-24 18:31:07",
                "10:00 12:00 14:00 16:00 18:00",
            ),
            (
                "2026-10-24 23:00:00",
                "2026-10-25 01:00:00",
                "23:00 23:30 10-25 00:30 01:00",
            ),
            (
                "2026-10-24 10:00:02",
                "2026-10-24 10:00:06",
                "10:00:02 10:00:03 10:00:04 10:00:05 10:00:06",
            ),
            ("2026-10-24 10:00:00", "2026-10-24 10:00:00", "10:00:00"),
            (
                "2026-10-24 12:00:00",
                "2026-10-28 12:00:00",
                "10-25 10-26 10-27 10-28",
            ),
        ] {
            let mut drawn = Vec::new();
            scale(start, end).write_ruler(&mut drawn).unwrap();
            let drawn = String::from_utf8(drawn).unwrap();
            let found: Vec<&str> = drawn
                .split("</text>")
                .filter_map(|part| Some(part.rsplit_once('>')?.1))
                .filter(|name| !name.is_empty())
                .collect();
            assert_eq!(found.join(" "), names, "{start}");
        }
    }

    /// From a second to a thousand years: a few marks, all inside the range.
    #[test]
    fn every_range_has_few_marks() {
        let mut length = 1;
        while length < 1000 * 365 * DAY {
            let scale = Scale {
                start: 1_792_832_398,
                length,
                largest: 1.0,
                cut: None,
                times: ZamanGosterimi::Saat,
            };
            let (marks, _) = scale.marks();
            assert!(marks.len() <= PARTS as usize + 1, "{length}: {marks:?}");
            let inside = scale.start..=scale.start + length;
            assert!(marks.iter().all(|mark| inside.contains(mark)), "{length}");
            length = length * 3 / 2 + 1;
        }
    }
}
