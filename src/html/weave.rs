//! The woven parts of the page. veylog gathers loose records into patterns; the page shows that as
//! a kilim. Every stripe and thread is drawn from the numbers of the report, nothing is decoration
//! that could be taken for data.

use std::fmt::Write as _;
use std::io::{self, Write};

use super::level_class;
use crate::datetime::DateTime;
use crate::kayit::Seviye;
use crate::rapor::Ozet;

/// One motif for each kind of level, 8×8 stitches; `style.css` has their colors.
const MOTIFS: [(&str, &str); 6] = [
    (
        "crit",
        "M3 0h2v1h-2zM2 1h4v1h-4zM1 2h2v1h-2zM5 2h2v1h-2zM0 3h2v1h-2zM6 3h2v1h-2zM0 4h2v1h-2zM6 4h2v1h-2zM1 5h2v1h-2zM5 5h2v1h-2zM2 6h4v1h-4zM3 7h2v1h-2z",
    ),
    (
        "err",
        "M0 0h1v1h-1zM7 0h1v1h-1zM0 1h2v1h-2zM6 1h2v1h-2zM1 2h2v1h-2zM5 2h2v1h-2zM2 3h4v1h-4zM3 4h2v1h-2z",
    ),
    ("warn", "M3 1h2v1h-2zM2 2h4v1h-4zM1 3h6v1h-6zM0 4h8v1h-8z"),
    (
        "note",
        "M3 1h2v1h-2zM3 2h2v1h-2zM1 3h6v1h-6zM1 4h6v1h-6zM3 5h2v1h-2zM3 6h2v1h-2z",
    ),
    ("info", "M1 1h2v1h-2zM1 2h2v1h-2zM5 5h2v1h-2zM5 6h2v1h-2z"),
    ("debug", "M0 0h8v1h-8zM0 4h8v1h-8z"),
];

/// The motifs, once for the border and once, smaller, for the threads.
pub fn write_motifs(out: &mut impl Write) -> io::Result<()> {
    write!(out, "<svg class=\"motifs\" aria-hidden=\"true\"><defs>")?;
    for (name, stitches) in MOTIFS {
        for (kind, size) in [("w", "6"), ("t", "2")] {
            write!(
                out,
                r#"<pattern id="{kind}-{name}" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="scale({size})"><rect class="ground {name}" width="8" height="8"/><path class="motif {name}" d="{stitches}"/></pattern>"#
            )?;
        }
    }
    writeln!(out, "</defs></svg>")
}

/// The border of the cloth: a stripe for each level, as long as its share of the records. On a wide
/// screen it runs down the left edge, on a narrow one along the top.
pub fn write_border(out: &mut impl Write, summary: &Ozet) -> io::Result<()> {
    let levels: Vec<_> = summary.seviyeler.iter().filter(|(_, n)| *n > 0).collect();
    let total: usize = levels.iter().map(|(_, count)| count).sum();
    // One record among a million still has a stripe; the exact numbers are written next to it
    const LEAST: f64 = 1.0;
    let room = 100.0 - LEAST * levels.len() as f64;
    for (class, start, length, other) in [
        ("down", "y", "height", "width"),
        ("along", "x", "width", "height"),
    ] {
        write!(out, "<svg class=\"border {class}\" aria-hidden=\"true\">")?;
        let mut at = 0.0;
        for &&(level, count) in &levels {
            let share = LEAST + room * count as f64 / total as f64;
            write!(
                out,
                r#"<rect {start}="{at:.2}%" {length}="{share:.2}%" {other}="100%" fill="url(#w-{})"/>"#,
                level_class(level)
            )?;
            at += share;
        }
        writeln!(out, "</svg>")?;
    }
    Ok(())
}

/// The time all threads are drawn on: the time range of the report.
pub struct Loom {
    start: i64,
    length: i64,
    largest: f64,
    cut: Option<DateTime>,
}

impl Loom {
    pub fn new(summary: &Ozet) -> Loom {
        let (start, end) = summary.zaman_araligi.map_or((0, 0), |(first, last)| {
            (first.epoch_seconds(), last.epoch_seconds())
        });
        // Only of the rows in the document: nothing in it may depend on those left out
        let rows = summary.gosterilecek_satirlar();
        Loom {
            start,
            length: end - start,
            largest: rows.iter().map(|row| row.adet).max().unwrap_or(1) as f64,
            cut: summary.karsilastirma.as_ref().map(|one| one.nokta),
        }
    }

    /// Percent of the width; a little is left free at both ends for the knots.
    fn place(&self, time: DateTime) -> f64 {
        let passed = (time.epoch_seconds() - self.start) as f64;
        let share = if self.length == 0 {
            0.5
        } else {
            passed / self.length as f64
        };
        3.0 + 94.0 * share.clamp(0.0, 1.0)
    }

    /// A thread from the first record to the last, the thicker the more records there are. A line
    /// crosses all threads at the time of the comparison.
    pub fn write_thread(
        &self,
        out: &mut impl Write,
        level: Seviye,
        count: usize,
        first: DateTime,
        last: DateTime,
    ) -> io::Result<()> {
        write!(out, "<td class=\"lane\"><svg aria-hidden=\"true\">")?;
        if let Some(cut) = self.cut {
            let at = self.place(cut);
            write!(
                out,
                r#"<line class="cut" x1="{at:.1}%" x2="{at:.1}%" y2="100%"/>"#
            )?;
        }
        let many = (count.max(1) as f64).ln() / self.largest.max(2.0).ln();
        let width = 10.0 + 10.0 * many.min(1.0);
        let (start, end) = (self.place(first), self.place(last));
        let level = level_class(level);
        // The motif needs some length to be seen; a moment is one plain knot
        let look = if end - start < 4.0 {
            format!("class=\"knot {level}\"")
        } else {
            format!("stroke=\"url(#t-{level})\"")
        };
        writeln!(
            out,
            r#"<line x1="{start:.1}%" x2="{end:.1}%" y1="50%" y2="50%" stroke-width="{width:.0}" {look}/></svg></td>"#
        )
    }
}

/// A number or the name of the program in stitches, seven high.
pub fn stitched(text: &str) -> String {
    let mut path = String::new();
    let mut left = 0;
    for letter in text.chars() {
        let rows: [u8; 7] = match letter {
            '0' => [14, 17, 17, 17, 17, 17, 14],
            '1' => [4, 12, 4, 4, 4, 4, 14],
            '2' => [14, 17, 1, 6, 8, 16, 31],
            '3' => [30, 1, 1, 14, 1, 1, 30],
            '4' => [18, 18, 18, 31, 2, 2, 2],
            '5' => [31, 16, 30, 1, 1, 17, 14],
            '6' => [14, 16, 16, 30, 17, 17, 14],
            '7' => [31, 1, 2, 4, 4, 4, 4],
            '8' => [14, 17, 17, 14, 17, 17, 14],
            '9' => [14, 17, 17, 15, 1, 1, 14],
            'V' => [17, 17, 17, 17, 10, 10, 4],
            'E' => [31, 16, 16, 30, 16, 16, 31],
            'Y' => [17, 17, 10, 4, 4, 4, 4],
            'L' => [16, 16, 16, 16, 16, 16, 31],
            'O' => [14, 17, 17, 17, 17, 17, 14],
            'G' => [14, 17, 16, 23, 17, 17, 14],
            _ => [0; 7],
        };
        for (y, row) in rows.into_iter().enumerate() {
            for x in (0..5).filter(|x| row & (16 >> x) != 0) {
                let _ = write!(path, "M{} {y}h.94v.84h-.94z", left + x);
            }
        }
        left += 6;
    }
    let width = (left - 1).max(1);
    format!(
        r#"<svg class="stitched" viewBox="0 0 {width} 7" width="{}" height="28" aria-hidden="true"><path d="{path}"/></svg>"#,
        width * 4
    )
}

#[cfg(test)]
mod tests {
    use super::stitched;

    /// The stitches as rows of text, read back from the drawing.
    fn drawn(text: &str) -> Vec<String> {
        let path = stitched(text);
        let path = path.split_once("<path d=\"").unwrap().1;
        let path = path.split_once('"').unwrap().0;
        let mut rows = vec![vec![' '; text.len() * 6]; 7];
        for stitch in path.split('M').skip(1) {
            let (x, rest) = stitch.split_once(' ').unwrap();
            let y: usize = rest.split_once('h').unwrap().0.parse().unwrap();
            rows[y][x.parse::<usize>().unwrap()] = '#';
        }
        let rows = rows.into_iter().map(String::from_iter);
        rows.map(|row: String| row.trim_end().to_owned()).collect()
    }

    #[test]
    fn numbers_are_drawn_as_they_are() {
        assert_eq!(
            drawn("104"),
            [
                "  #    ###  #  #",
                " ##   #   # #  #",
                "  #   #   # #  #",
                "  #   #   # #####",
                "  #   #   #    #",
                "  #   #   #    #",
                " ###   ###     #",
            ]
        );
        // No two digits look the same, and each is drawn
        let digits: Vec<_> = ('0'..='9').map(|digit| drawn(&digit.to_string())).collect();
        for (at, digit) in digits.iter().enumerate() {
            assert!(digit.iter().all(|row| !row.is_empty()), "{at}");
            assert!(!digits[..at].contains(digit), "{at}");
        }
    }
}
