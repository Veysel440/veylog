//! `--fail-on` (`--hata-ver`): conditions that make veylog exit with [`EXIT_CODE`] after the
//! report is written, so that a CI or deploy step can stop on what the report shows.
//!
//! ```text
//! veylog --fail-on error laravel.log                       # any ERROR or above record
//! veylog --compare 15:00 --fail-on new,increased laravel.log
//! veylog --last 1h --spikes 5 --fail-on spike,critical laravel.log
//! veylog --memory veylog-memory.json --fail-on first-seen laravel.log
//! ```
//!
//! A condition is a level (any record at that level or above), `new` and `increased` (rows of
//! `--compare`), `spike` (rows of `--spikes`), `first-seen` (rows that the memory of
//! `--memory` does not know) or `came-back` (rows that were marked as fixed in it). Several are separated by commas; the exit
//! code is [`EXIT_CODE`] if any of them holds. The report is the same as without the option.
//! The conditions look at what the report covers: with filters (`--level`, `--last`...) only
//! matching records count.

use crate::kayit::Seviye;
use crate::lang::{self, Lang};
use crate::rapor::Ozet;

/// Exit code when a condition holds. 1 and 2 are taken by read and usage errors.
pub const EXIT_CODE: i32 = 3;

/// One condition of `--fail-on`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// A record at this level or above.
    Level(Seviye),
    /// A pattern that appears only after the comparison point (`--compare`).
    New,
    /// A pattern that became significantly more frequent after the comparison point.
    Increased,
    /// A spike (`--spikes`).
    Spike,
    /// A group that no earlier report has seen (`--memory`).
    FirstSeen,
    /// A group marked as fixed that has a record after the mark (`--fixed`).
    CameBack,
}

impl Condition {
    /// The non-level conditions, for parsing and for the help text.
    pub const OTHERS: [Condition; 5] = [
        Condition::New,
        Condition::Increased,
        Condition::Spike,
        Condition::FirstSeen,
        Condition::CameBack,
    ];

    /// Turkish name on the command line.
    fn turkish_name(self) -> &'static str {
        match self {
            Condition::Level(_) => "",
            Condition::New => "yeni",
            Condition::Increased => "artan",
            Condition::Spike => "ani-artis",
            Condition::FirstSeen => "ilk-kez",
            Condition::CameBack => "geri-geldi",
        }
    }

    /// English name on the command line.
    fn english_name(self) -> &'static str {
        match self {
            Condition::Level(_) => "",
            Condition::New => "new",
            Condition::Increased => "increased",
            Condition::Spike => "spike",
            Condition::FirstSeen => "first-seen",
            Condition::CameBack => "came-back",
        }
    }

    /// Name in the selected language, for the help text and error messages.
    pub fn shown_name(self) -> String {
        match self {
            Condition::Level(level) => level.ad().to_lowercase(),
            other => lang::pick(other.turkish_name(), other.english_name()).to_owned(),
        }
    }

    /// The option this condition needs, by its Turkish name (`lang::option_name` translates it).
    pub fn needs(self) -> Option<&'static str> {
        match self {
            Condition::Level(_) => None,
            Condition::New | Condition::Increased => Some("--karsilastir"),
            Condition::Spike => Some("--ani-artis"),
            Condition::FirstSeen | Condition::CameBack => Some("--hafiza"),
        }
    }

    /// One condition, already lower-cased and folded to ASCII: `error`, `new`, `yeni`,
    /// `ani-artis`, `spikes`. Both languages are accepted.
    pub fn parse(name: &str) -> Option<Condition> {
        if let Some(level) = Seviye::HEPSI
            .into_iter()
            .find(|level| level.ad().eq_ignore_ascii_case(name))
        {
            return Some(Condition::Level(level));
        }
        // "spikes" too, as the option is written
        if name == "spikes" {
            return Some(Condition::Spike);
        }
        Condition::OTHERS
            .into_iter()
            .find(|other| other.turkish_name() == name || other.english_name() == name)
    }
}

/// A condition that held, with how many records or rows made it hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub condition: Condition,
    pub count: usize,
}

/// The conditions that hold for the report, in the order they were given. Duplicates count
/// once.
pub fn evaluate(conditions: &[Condition], summary: &Ozet) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    for &condition in conditions {
        if hits.iter().any(|hit| hit.condition == condition) {
            continue;
        }
        let count = match condition {
            Condition::Level(lowest) => summary
                .seviyeler
                .iter()
                .filter(|&&(level, _)| level >= lowest)
                .map(|&(_, count)| count)
                .sum(),
            Condition::New => summary.karsilastirma.as_ref().map_or(0, |c| c.yeni.len()),
            Condition::Increased => summary.karsilastirma.as_ref().map_or(0, |c| c.artan.len()),
            Condition::Spike => summary
                .ani_artislar
                .as_ref()
                .map_or(0, |spikes| spikes.artislar.len()),
            Condition::FirstSeen => summary.hafiza.as_ref().map_or(0, |m| m.ilk_kez.len()),
            Condition::CameBack => summary.hafiza.as_ref().map_or(0, |m| m.geri_gelen.len()),
        };
        if count > 0 {
            hits.push(Hit { condition, count });
        }
    }
    hits
}

/// The message written to standard error when conditions hold:
/// `--fail-on: 3 records at ERROR or above and 1 new pattern`.
pub fn message(hits: &[Hit]) -> String {
    let parts: Vec<String> = hits.iter().map(|&hit| describe(hit)).collect();
    format!(
        "{}: {}",
        lang::option_name("--hata-ver"),
        lang::list(&parts)
    )
}

fn describe(Hit { condition, count }: Hit) -> String {
    let turkish = lang::current() == Lang::Tr;
    match condition {
        Condition::Level(level) if turkish => {
            format!("en az {} seviyesinde {count} kayıt", level.ad())
        }
        Condition::Level(level) => format!(
            "{} at {} or above",
            lang::counted(count, "", "record", "records"),
            level.ad()
        ),
        Condition::New => lang::counted(count, "yeni kalıp", "new pattern", "new patterns"),
        Condition::Increased => lang::counted(
            count,
            "artan kalıp",
            "increased pattern",
            "increased patterns",
        ),
        Condition::Spike => lang::counted(count, "ani artış", "spike", "spikes"),
        Condition::FirstSeen => lang::counted(
            count,
            "ilk kez görülen grup",
            "group seen for the first time",
            "groups seen for the first time",
        ),
        Condition::CameBack => lang::counted(
            count,
            "geri gelen grup",
            "fixed group that came back",
            "fixed groups that came back",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rapor::RaporAyarlari;

    const LOG: &str = "\
[2026-10-24 10:00:00] local.INFO: Başladı
[2026-10-24 10:00:01] local.ERROR: Bağlantı koptu
[2026-10-24 10:00:02] local.ERROR: Bağlantı koptu
[2026-10-24 10:00:03] local.CRITICAL: Disk dolu
";

    fn summary(settings: &RaporAyarlari) -> Ozet {
        Ozet::metinden("laravel.log", LOG, settings).unwrap()
    }

    #[test]
    fn names_in_both_languages() {
        assert_eq!(
            Condition::parse("error"),
            Some(Condition::Level(Seviye::Error))
        );
        assert_eq!(
            Condition::parse("emergency"),
            Some(Condition::Level(Seviye::Emergency))
        );
        assert_eq!(Condition::parse("new"), Some(Condition::New));
        assert_eq!(Condition::parse("yeni"), Some(Condition::New));
        assert_eq!(Condition::parse("increased"), Some(Condition::Increased));
        assert_eq!(Condition::parse("artan"), Some(Condition::Increased));
        assert_eq!(Condition::parse("spike"), Some(Condition::Spike));
        assert_eq!(Condition::parse("spikes"), Some(Condition::Spike));
        assert_eq!(Condition::parse("ani-artis"), Some(Condition::Spike));
        assert_eq!(Condition::parse("first-seen"), Some(Condition::FirstSeen));
        assert_eq!(Condition::parse("ilk-kez"), Some(Condition::FirstSeen));
        assert_eq!(Condition::parse("came-back"), Some(Condition::CameBack));
        assert_eq!(Condition::parse("geri-geldi"), Some(Condition::CameBack));
        assert_eq!(Condition::parse("gone"), None);
        assert_eq!(Condition::parse(""), None);
    }

    #[test]
    fn level_counts_records_at_and_above() {
        let summary = summary(&RaporAyarlari::default());
        let hits = evaluate(
            &[
                Condition::Level(Seviye::Error),
                Condition::Level(Seviye::Critical),
                Condition::Level(Seviye::Alert),
                Condition::Level(Seviye::Debug),
            ],
            &summary,
        );
        assert_eq!(
            hits,
            [
                Hit {
                    condition: Condition::Level(Seviye::Error),
                    count: 3
                },
                Hit {
                    condition: Condition::Level(Seviye::Critical),
                    count: 1
                },
                Hit {
                    condition: Condition::Level(Seviye::Debug),
                    count: 4
                },
            ]
        );
    }

    #[test]
    fn duplicates_count_once_and_missing_sections_never_hold() {
        let summary = summary(&RaporAyarlari::default());
        let error = Condition::Level(Seviye::Error);
        assert_eq!(evaluate(&[error, error], &summary).len(), 1);
        // Without --compare, --spikes and --memory none of the others can hold
        assert!(evaluate(&Condition::OTHERS, &summary).is_empty());
    }

    #[test]
    fn message_lists_every_hit() {
        let hits = [
            Hit {
                condition: Condition::Level(Seviye::Error),
                count: 3,
            },
            Hit {
                condition: Condition::New,
                count: 1,
            },
            Hit {
                condition: Condition::Spike,
                count: 2,
            },
        ];
        let english = lang::scoped(Lang::En);
        assert_eq!(
            message(&hits),
            "--fail-on: 3 records at ERROR or above, 1 new pattern and 2 spikes"
        );
        assert_eq!(
            message(&hits[..1]),
            "--fail-on: 3 records at ERROR or above"
        );
        drop(english);
        let _turkish = lang::scoped(Lang::Tr);
        assert_eq!(
            message(&hits),
            "--hata-ver: en az ERROR seviyesinde 3 kayıt, 1 yeni kalıp ve 2 ani artış"
        );
    }
}
