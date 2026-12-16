//! Tests of the interface without a terminal: keys change the state, `TestBackend` shows what
//! would be drawn. The real terminal is only touched by `terminal::Session`.

use std::collections::VecDeque;
use std::io::{self, Write};

use ratatui::backend::{CrosstermBackend, TestBackend};
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::Modifier;
use ratatui::text::Span;
use ratatui::{Terminal, TerminalOptions, Viewport};

use super::state::{Action, App, Key, Mode};
use super::{event_loop, key, ui};
use crate::filtre::Filtre;
use crate::kayit::Seviye;
use crate::lang::{self, Lang};
use crate::rapor::{KalipSatiri, Ozet, RaporAyarlari, Siralama};

const SAMPLE_LOG: &str = include_str!("../../ornekler/laravel.log");

fn report(log: &str, settings: &RaporAyarlari) -> Ozet {
    Ozet::metinden("ornekler/laravel.log", log, settings).unwrap()
}

/// The settings `--tui` uses: no limit unless `--top` is given.
fn all_rows() -> RaporAyarlari {
    RaporAyarlari {
        ilk: None,
        ..RaporAyarlari::default()
    }
}

fn level(level: Seviye) -> RaporAyarlari {
    RaporAyarlari {
        filtre: Filtre {
            seviye: Some(level),
            ..Filtre::default()
        },
        ..all_rows()
    }
}

fn sample() -> Ozet {
    report(SAMPLE_LOG, &all_rows())
}

fn press(app: &mut App<'_>, keys: &[Key]) {
    for &key in keys {
        app.key(key);
    }
}

fn type_text(app: &mut App<'_>, text: &str) {
    for letter in text.chars() {
        assert_eq!(app.key(Key::Char(letter)), Action::Redraw, "{letter}");
    }
}

/// Clears the previous search and applies this one.
fn search(app: &mut App<'_>, text: &str) {
    press(app, &[Key::Esc, Key::Char('/')]);
    type_text(app, text);
    press(app, &[Key::Enter]);
}

/// How many rows a search leaves.
fn count(summary: &Ozet, query: &str) -> usize {
    let mut app = App::new(summary);
    search(&mut app, query);
    app.visible.len()
}

/// The screen as text, one string per row, trailing spaces removed.
fn screen(app: &mut App<'_>, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| ui::draw(frame, app)).unwrap();
    let buffer = terminal.backend().buffer();
    (0..height)
        .map(|y| {
            let mut row = String::new();
            let mut x = 0;
            while x < width {
                // The second cell of a wide character is not text
                let symbol = buffer[(x, y)].symbol();
                row.push_str(symbol);
                x += (Span::raw(symbol).width() as u16).max(1);
            }
            row.trim_end().to_owned()
        })
        .collect()
}

fn text(app: &mut App<'_>, width: u16, height: u16) -> String {
    screen(app, width, height).join("\n")
}

/// The row with the `>` mark.
fn marked(rows: &[String]) -> &str {
    let marked: Vec<&String> = rows.iter().filter(|row| row.starts_with('>')).collect();
    assert_eq!(marked.len(), 1, "{rows:#?}");
    marked[0]
}

fn location(app: &App<'_>) -> String {
    let fingerprint = app.selected_row().unwrap().parmak_izi.as_ref().unwrap();
    fingerprint.konum_metni().unwrap()
}

#[test]
fn an_empty_list_has_no_selection() {
    let summary = report("", &all_rows());
    let mut app = App::new(&summary);
    assert_eq!(app.selected, None);
    for key in [
        Key::Up,
        Key::Down,
        Key::PageUp,
        Key::PageDown,
        Key::Home,
        Key::End,
        Key::Enter,
        Key::Esc,
        Key::Char('j'),
    ] {
        assert_eq!(app.key(key), Action::Nothing, "{key:?}");
        assert_eq!((app.selected, app.mode), (None, Mode::List));
    }
    // Sorting and searching nothing do not fail either
    press(&mut app, &[Key::Char('s')]);
    search(&mut app, "x");
    assert_eq!(app.selected, None);
    assert_eq!(app.key(Key::Char('q')), Action::Quit);
}

#[test]
fn a_single_row_stays_selected() {
    let summary = report("[2026-10-24 10:00:00] local.ERROR: Tek\n", &all_rows());
    let mut app = App::new(&summary);
    assert_eq!(app.selected, Some(0));
    for key in [Key::Up, Key::Down, Key::PageDown, Key::End, Key::Home] {
        assert_eq!(app.key(key), Action::Nothing, "{key:?}");
        assert_eq!(app.selected, Some(0));
    }
}

#[test]
fn selection_stops_at_the_ends() {
    let summary = sample();
    let mut app = App::new(&summary);
    screen(&mut app, 80, 24);
    assert_eq!(app.position(), Some(0));
    assert_eq!(app.key(Key::Up), Action::Nothing);
    press(&mut app, &[Key::Down, Key::Char('j')]);
    assert_eq!(app.position(), Some(2));
    press(&mut app, &[Key::Char('k')]);
    assert_eq!(app.position(), Some(1));
    press(&mut app, &[Key::End]);
    assert_eq!(app.position(), Some(23));
    assert_eq!(app.key(Key::Down), Action::Nothing);
    assert_eq!(app.key(Key::PageDown), Action::Nothing);
    press(&mut app, &[Key::Home]);
    assert_eq!(app.position(), Some(0));
    // A page is the rows on the screen
    press(&mut app, &[Key::PageDown]);
    let page = app.position().unwrap();
    assert!((5..15).contains(&page), "{page}");
    press(&mut app, &[Key::PageDown, Key::PageDown, Key::PageDown]);
    assert_eq!(app.position(), Some(23));
    press(&mut app, &[Key::PageUp]);
    assert_eq!(app.position(), Some(23 - page));
}

#[test]
fn the_same_row_stays_selected() {
    let summary = sample();
    let mut app = App::new(&summary);
    press(&mut app, &[Key::Down, Key::Down]);
    let selected = app.selected;
    assert!(app.selected_row().unwrap().kalip.contains("Undefined"));
    for sort in [Siralama::Adet, Siralama::Yeni, Siralama::Onem] {
        press(&mut app, &[Key::Char('s')]);
        assert_eq!(app.sort, sort);
        assert_eq!(app.selected, selected, "{sort:?}");
    }
    // It still matches
    search(&mut app, "kargo");
    assert_eq!(app.selected, selected);
    press(&mut app, &[Key::Esc]);
    assert_eq!((app.selected, app.visible.len()), (selected, 24));
    // It does not match: the first match
    search(&mut app, "null");
    assert_eq!(app.position(), Some(0));
    assert_ne!(app.selected, selected);
}

#[test]
fn the_same_message_at_two_places_is_two_rows() {
    let summary = sample();
    let mut app = App::new(&summary);
    search(&mut app, "null");
    assert_eq!(app.visible.len(), 2);
    assert_eq!(
        location(&app),
        "app/Http/Controllers/KategoriController.php:54, goster()"
    );
    assert!(text(&mut app, 80, 24).contains("KategoriController.php:54"));
    press(&mut app, &[Key::Down]);
    assert_eq!(
        location(&app),
        "app/Http/Controllers/UrunController.php:72, goster()"
    );
    assert!(text(&mut app, 80, 24).contains("UrunController.php:72"));
}

/// The interface reorders a report made with one order; the result is the order a report made
/// with the other one has, equal rows included.
#[test]
fn every_sort_order_is_the_order_of_the_report() {
    let sorted = |siralama| {
        report(
            SAMPLE_LOG,
            &RaporAyarlari {
                siralama,
                ..all_rows()
            },
        )
    };
    let describe = |row: &KalipSatiri| (row.kalip.clone(), row.ilk, row.ornek.clone());
    for start in Siralama::HEPSI {
        let summary = sorted(start);
        let mut app = App::new(&summary);
        assert_eq!(app.visible, (0..24).collect::<Vec<_>>(), "{start:?}");
        for _ in Siralama::HEPSI {
            press(&mut app, &[Key::Char('s')]);
            let rows = app.rows();
            let shown: Vec<_> = app
                .visible
                .iter()
                .map(|&row| describe(&rows[row]))
                .collect();
            let expected: Vec<_> = sorted(app.sort)
                .analiz
                .satirlar
                .iter()
                .map(describe)
                .collect();
            assert_eq!(shown, expected, "{start:?} → {:?}", app.sort);
        }
        assert_eq!(app.sort, start);
    }
}

#[test]
fn top_limits_the_rows_of_every_order() {
    let summary = report(
        SAMPLE_LOG,
        &RaporAyarlari {
            ilk: Some(3),
            ..RaporAyarlari::default()
        },
    );
    let mut app = App::new(&summary);
    assert_eq!(app.visible, [0, 1, 2]);
    assert!(text(&mut app, 80, 24).contains("Görünen: 3 / 24 grup  --ilk 3"));
    // The limit is the report's: the search does not find rows outside it
    search(&mut app, "null");
    assert!(app.visible.is_empty());
    press(&mut app, &[Key::Esc, Key::Char('s')]);
    let counts: Vec<usize> = app
        .visible
        .iter()
        .map(|&row| app.rows()[row].adet)
        .collect();
    assert_eq!(counts, [9, 6, 6]);
}

#[test]
fn search_updates_while_typing_and_can_be_cancelled() {
    let summary = sample();
    let mut app = App::new(&summary);
    press(&mut app, &[Key::Down, Key::Down]);
    let selected = app.selected;
    press(&mut app, &[Key::Char('/')]);
    // Shortcuts are letters here
    for letter in "qsjko?/".chars() {
        assert_eq!(app.key(Key::Char(letter)), Action::Redraw);
        assert_eq!(app.mode, Mode::Search);
    }
    assert_eq!(app.query, "qsjko?/");
    assert_eq!((app.visible.len(), app.selected), (0, None));
    assert_eq!(app.sort, Siralama::Onem);
    // Cancel: the query and the selection before the search
    press(&mut app, &[Key::Esc]);
    assert_eq!(app.mode, Mode::List);
    assert_eq!((app.query.as_str(), app.selected), ("", selected));
    assert_eq!(app.visible.len(), 24);

    // Cancelling an edit keeps the applied search
    search(&mut app, "null");
    press(&mut app, &[Key::Down]);
    let selected = app.selected;
    press(&mut app, &[Key::Char('/')]);
    type_text(&mut app, "zzz");
    assert_eq!(app.visible.len(), 0);
    press(&mut app, &[Key::Esc]);
    assert_eq!((app.query.as_str(), app.visible.len()), ("null", 2));
    assert_eq!(app.selected, selected);
    // Then Esc in the list clears it
    assert_eq!(app.key(Key::Esc), Action::Redraw);
    assert_eq!((app.query.as_str(), app.visible.len()), ("", 24));
    assert_eq!(app.selected, selected);
    assert_eq!(app.key(Key::Esc), Action::Nothing);
}

#[test]
fn backspace_removes_a_whole_letter() {
    let summary = sample();
    let mut app = App::new(&summary);
    press(&mut app, &[Key::Char('/')]);
    type_text(&mut app, "şğ");
    assert_eq!(app.visible.len(), 0);
    press(&mut app, &[Key::Backspace]);
    assert_eq!(app.query, "ş");
    assert!(!app.visible.is_empty());
    assert!(app.selected.is_some());
    press(&mut app, &[Key::Backspace]);
    assert_eq!((app.query.as_str(), app.visible.len()), ("", 24));
    assert_eq!(app.key(Key::Backspace), Action::Nothing);
    assert_eq!(app.mode, Mode::Search);
}

#[test]
fn search_ignores_case_in_both_languages() {
    let summary = sample();
    for (written, others) in [
        ("sipariş", &["SİPARİŞ", "SIPARIŞ", "Sipariş"][..]),
        ("iade", &["İADE", "IADE", "İade"]),
        ("zamanlanmış", &["ZAMANLANMIŞ"]),
        ("errorexception", &["ErrorException", "ERROREXCEPTION"]),
    ] {
        let expected = count(&summary, written);
        assert!(expected > 0, "{written}");
        for other in others {
            assert_eq!(count(&summary, other), expected, "{other}");
        }
    }
    // Plain text, not a regular expression
    assert!(count(&summary, "[") > 0);
    assert_eq!(count(&summary, ".*null"), 0);
}

#[test]
fn search_looks_at_what_is_shown_but_not_at_the_hidden_sample() {
    let summary = sample();
    assert_eq!(count(&summary, "RedisException"), 1); // the exception class
    assert_eq!(count(&summary, "HizSiniri.php:22"), 1); // the file and line
    assert_eq!(count(&summary, "SepetHesaplayici->toplam"), 1); // the function
    assert_eq!(count(&summary, "<SAYI> oluşturuldu"), 1); // the pattern as it is shown
    // Only in the samples and in the values of the variables
    let samples = || summary.analiz.satirlar.iter().map(|row| &row.ornek);
    assert!(samples().any(|sample| sample.contains("10.0.3.12")));
    assert_eq!(count(&summary, "10.0.3.12"), 0);
    assert_eq!(count(&summary, "Mehmet"), 0);
}

#[test]
fn the_sample_is_hidden_again_for_every_row() {
    let summary = sample();
    let mut app = App::new(&summary);
    // `o` works only in the details
    press(&mut app, &[Key::Char('o')]);
    assert!(!app.sample_shown);
    let secret = "10.0.3.12";
    assert!(!text(&mut app, 120, 36).contains(secret));
    press(&mut app, &[Key::Enter]);
    assert!(!text(&mut app, 120, 36).contains(secret));
    press(&mut app, &[Key::Char('o')]);
    let shown = text(&mut app, 100, 36);
    assert!(shown.contains(secret), "{shown}");
    assert!(shown.contains("DİKKAT: aşağısı maskelenmemiş"), "{shown}");
    press(&mut app, &[Key::Char('o')]);
    assert!(!text(&mut app, 120, 36).contains(secret));
    // Closing the details hides it, and so does any other change of the row
    press(&mut app, &[Key::Char('o'), Key::Esc]);
    assert!(!app.sample_shown);
    app.sample_shown = true;
    press(&mut app, &[Key::Down]);
    assert!(!app.sample_shown);
    app.sample_shown = true;
    search(&mut app, "null");
    assert!(!app.sample_shown);
    // The values of the variables are hidden with it
    search(&mut app, "SQLSTATE");
    press(&mut app, &[Key::Enter]);
    assert!(!text(&mut app, 100, 36).contains("Mehmet"));
    press(&mut app, &[Key::Char('o')]);
    assert!(text(&mut app, 100, 36).contains("Ayşe ×1"));
}

#[test]
fn panels_open_and_close() {
    let summary = sample();
    let mut app = App::new(&summary);
    press(&mut app, &[Key::Char('?')]);
    assert_eq!(app.mode, Mode::Help { from_detail: false });
    let help = text(&mut app, 80, 24);
    assert!(help.contains("Klavye: liste"), "{help}");
    assert!(help.contains("tamamen anonim değildir"), "{help}");
    press(&mut app, &[Key::Esc]);
    assert_eq!(app.mode, Mode::List);
    press(&mut app, &[Key::Enter, Key::Char('?')]);
    assert_eq!(app.mode, Mode::Help { from_detail: true });
    assert!(text(&mut app, 80, 24).contains("Klavye: ayrıntı"));
    // Back to the details, not to the list
    press(&mut app, &[Key::Char('?')]);
    assert_eq!(app.mode, Mode::Detail);
    press(&mut app, &[Key::Esc]);
    assert_eq!(app.mode, Mode::List);

    for (open, quits_with_q) in [
        (&[][..], true),
        (&[Key::Enter], true),
        (&[Key::Char('?')], true),
        (&[Key::Char('/'), Key::Char('a')], false),
    ] {
        let mut app = App::new(&summary);
        press(&mut app, open);
        assert_eq!(app.key(Key::Interrupt), Action::Quit, "{open:?}");
        let quits = app.key(Key::Char('q')) == Action::Quit;
        assert_eq!(quits, quits_with_q, "{open:?}");
    }
}

#[test]
fn layouts() {
    let summary = sample();
    let mut app = App::new(&summary);

    // Wide: the details are beside the list
    let rows = screen(&mut app, 120, 36);
    assert!(rows[0].starts_with(" VEYLOG  ornekler/laravel.log "));
    assert!(rows[0].ends_with("SABİT  Sıralama: önem"), "{}", rows[0]);
    assert_eq!(rows[1], " Dosya: 59 kayıt  Görünen: 24 / 24 grup");
    assert!(rows[3].contains("Kalıp") && rows[3].contains("│─ Ayrıntı ─"));
    assert!(marked(&rows).starts_with(">    2  CRITICAL   17:06:45  Redis"));
    let exception = "│ İstisna    RedisException";
    assert!(rows.iter().any(|row| row.contains(exception)), "{rows:#?}");
    assert!(rows[35].ends_with("? Yardım  q Çık"), "{}", rows[35]);

    // Medium: below it, with the location visible
    let rows = screen(&mut app, 80, 24);
    let title = rows.iter().position(|row| row.starts_with("─ Ayrıntı ─"));
    assert_eq!(title, Some(13), "{rows:#?}");
    assert!(marked(&rows).contains("Redis bağlantısı kurulamadı"));
    let file = "app/Http/Middleware/HizSiniri.php:22";
    assert!(rows[14..].iter().any(|row| row.contains(file)), "{rows:#?}");

    // Narrow: only the list; Enter opens the details on the whole screen
    let rows = screen(&mut app, 40, 10);
    assert!(
        rows.iter().all(|row| !row.contains("Ayrıntı ─")),
        "{rows:#?}"
    );
    assert!(marked(&rows).starts_with(">    2  CRITICAL   Redis"));
    assert_eq!(rows[9], " Enter Ayrıntı  / Ara  ? Yardım  q Çık");
    press(&mut app, &[Key::Enter]);
    let rows = screen(&mut app, 40, 10);
    assert!(rows[2].starts_with("─ Ayrıntı ─"), "{rows:#?}");
    assert!(rows.iter().any(|row| row.contains("RedisException")));
    assert!(rows.iter().all(|row| !row.starts_with('>')));
    // The rest can be scrolled to
    assert!(rows[8].ends_with('↓'), "{rows:#?}");
    press(&mut app, &[Key::End]);
    let rows = screen(&mut app, 40, 10);
    assert!(rows[3].ends_with('↑'), "{rows:#?}");
    assert!(rows[8].ends_with("için o."), "{rows:#?}");
}

#[test]
fn the_selected_row_stays_on_the_screen_when_the_window_shrinks() {
    let summary = sample();
    let mut app = App::new(&summary);
    screen(&mut app, 120, 36);
    for keys in [
        &[Key::End][..],
        &[Key::Up, Key::Up, Key::Up],
        &[Key::Home],
        &[Key::PageDown],
    ] {
        press(&mut app, keys);
        for (width, height) in [(120, 36), (80, 24), (40, 10), (40, 6), (30, 3), (80, 24)] {
            let position = app.position().unwrap();
            let rows = screen(&mut app, width, height);
            let from = format!("{keys:?} {width}×{height}");
            // `marked` fails if the selected row is not on the screen
            let pattern = &app.selected_row().unwrap().kalip;
            let start: String = pattern.chars().take(4).collect();
            assert!(marked(&rows).contains(&start), "{from}: {rows:#?}");
            assert_eq!(app.position(), Some(position), "{from}");
        }
    }
    // Growing again leaves no empty space below the last row
    press(&mut app, &[Key::End]);
    screen(&mut app, 40, 6);
    assert!(app.list_top > 0);
    screen(&mut app, 120, 36);
    assert_eq!(app.list_top, 0);
}

#[test]
fn every_size_can_be_drawn_in_every_mode() {
    let (sample, empty) = (sample(), report("", &all_rows()));
    for language in Lang::ALL {
        let _language = lang::scoped(language);
        for summary in [&sample, &empty] {
            for keys in [
                &[][..],
                &[Key::End],
                &[Key::Enter],
                &[Key::Enter, Key::Char('o'), Key::End],
                &[Key::Char('?')],
                &[Key::Char('/'), Key::Char('n'), Key::Char('u')],
            ] {
                let mut app = App::new(summary);
                press(&mut app, keys);
                for width in [0, 1, 2, 3, 5, 10, 17, 23, 39, 59, 60, 109, 110, 200] {
                    for height in [0, 1, 2, 3, 4, 5, 6, 7, 11, 12, 19, 20, 21, 50] {
                        screen(&mut app, width, height);
                    }
                }
            }
        }
    }
}

#[test]
fn every_kind_of_nothing_has_its_own_text() {
    let summary = report("", &all_rows());
    let shown = text(&mut App::new(&summary), 80, 24);
    assert!(shown.contains("Dosya boş."), "{shown}");

    let summary = report("no record\nat all\n", &all_rows());
    let shown = text(&mut App::new(&summary), 80, 24);
    assert!(shown.contains("Tanınan kayıt yok: 2 satır"), "{shown}");
    assert!(shown.contains("--desen"), "{shown}");

    let summary = report(SAMPLE_LOG, &level(Seviye::Emergency));
    let shown = text(&mut App::new(&summary), 80, 24);
    assert!(shown.contains("Filtreye uyan kayıt yok."), "{shown}");
    let counts = "Dosya: 59 kayıt  Filtre: 0 kayıt  Görünen: 0 / 0 grup";
    assert!(shown.contains(counts), "{shown}");

    let summary = sample();
    let mut app = App::new(&summary);
    search(&mut app, "böyle bir şey yok");
    let shown = text(&mut app, 80, 24);
    assert!(
        shown.contains("\"böyle bir şey yok\" için sonuç yok."),
        "{shown}"
    );
    assert!(shown.contains("Görünen: 0 / 24 grup"), "{shown}");
    assert!(shown.contains("Esc Aramayı temizle"), "{shown}");
}

#[test]
fn the_counts_of_the_file_the_filter_and_the_search_are_different() {
    let summary = report(SAMPLE_LOG, &level(Seviye::Error));
    let mut app = App::new(&summary);
    search(&mut app, "null");
    let mut counts = |width, height| screen(&mut app, width, height).swap_remove(1);
    assert_eq!(
        counts(80, 24),
        " Dosya: 59 kayıt  Filtre: 18 kayıt  Görünen: 2 / 7 grup  Arama: null"
    );
    // With room for it, the filter itself
    assert_eq!(
        counts(120, 36),
        " Dosya: 59 kayıt  Filtre: ERROR ve üstü: 18 kayıt  Görünen: 2 / 7 grup  Arama: null"
    );
    // Without room the groups and the search remain
    assert_eq!(counts(40, 10), " Görünen: 2 / 7 grup  Arama: null");
}

#[test]
fn the_english_screen_has_no_turkish() {
    let _language = lang::scoped(Lang::En);
    let log = "[2026-10-24 10:00:00] local.ERROR: Cart 15 failed\n\
               [2026-10-24 10:00:05] local.ERROR: Cart 16 failed\n";
    let summary = Ozet::metinden("app.log", log, &all_rows()).unwrap();
    for keys in [
        &[][..],
        &[Key::Enter],
        &[Key::Enter, Key::Char('o')],
        &[Key::Enter, Key::Char('?')],
        &[Key::Char('?')],
        &[Key::Char('/'), Key::Char('x')],
    ] {
        let mut app = App::new(&summary);
        press(&mut app, keys);
        for (width, height) in [(120, 36), (80, 24), (40, 10)] {
            let shown = text(&mut app, width, height);
            assert!(
                !shown.contains(|letter| "çğıöşüÇĞİÖŞÜ".contains(letter)),
                "{keys:?}\n{shown}"
            );
        }
    }
    let rows = screen(&mut App::new(&summary), 80, 24);
    assert!(rows[0].ends_with("STATIC  Sort: severity"), "{}", rows[0]);
    assert_eq!(rows[1], " File: 2 records  Shown: 1 / 1 group");
    assert!(marked(&rows).contains("Cart <NUM> failed"));
}

#[test]
fn log_text_cannot_control_the_terminal() {
    let log = "[2026-10-24 10:00:00] local.ERROR: \u{1b}[2Jsilindi\ttab\u{9b}31m\u{202e}ters {\"exception\":\"[object] (RuntimeException(code: 0): x at /var/www/app/K\u{1b}]0;baslik\u{7}otu.php:5)\"}\n";
    let summary = Ozet::metinden("kötü\u{1b}[31m\nad.log", log, &all_rows()).unwrap();
    let mut app = App::new(&summary);
    press(&mut app, &[Key::Enter, Key::Char('o')]);
    for (width, height) in [(120, 36), (80, 24), (40, 10)] {
        for row in screen(&mut app, width, height) {
            let hidden = |letter: char| letter.is_control() || letter == '\u{202e}';
            assert!(!row.contains(hidden), "{row:?}");
        }
    }
    let shown = text(&mut app, 120, 36);
    assert!(shown.contains("kötü␛[31m␊ad.log"), "{shown}");
    // The list too says that the characters are there; Ratatui alone would drop them silently
    let rows = screen(&mut app, 120, 36);
    assert!(marked(&rows).contains("␛[2Jsilindi tab\\u{9b}31m\\u{202e}ters"));
    assert!(shown.contains("␛[2Jsilindi␉tab"), "{shown}");
    assert!(shown.contains("app/K␛]0;baslik␇otu.php"), "{shown}");
}

#[test]
fn long_unicode_text_fits_its_column() {
    let long = "漢字テスト".repeat(40);
    let message = format!("日本語のログ {long} 👩\u{200d}💻 e\u{301}n son");
    let summary = report(
        &format!("[2026-10-24 10:00:00] local.ERROR: {message}\n"),
        &all_rows(),
    );
    let mut app = App::new(&summary);
    for width in 24..130 {
        let rows = screen(&mut app, width, 24);
        // `…` says that the text continues; it is not cut off by the edge
        let row = marked(&rows).split('│').next().unwrap();
        assert!(row.contains('…'), "{width}: {row}");
    }
    // The details show all of it
    press(&mut app, &[Key::Enter]);
    let shown: String = screen(&mut app, 60, 60)
        .iter()
        .map(|row| row.trim())
        .collect();
    assert!(shown.contains(&long), "{shown}");
    assert!(shown.contains("👩\u{200d}💻 e\u{301}n son"), "{shown}");
}

#[test]
fn missing_locations_are_said() {
    let log = "\
[2026-10-24 10:00:00] local.ERROR: Kuyruk durdu
[2026-10-24 10:00:01] local.ERROR: Kitaplik {\"exception\":\"[object] (RuntimeException(code: 0): Kitaplik at /var/www/shop/vendor/acme/lib/src/A.php:5)
[stacktrace]
#0 /var/www/shop/vendor/acme/lib/src/B.php(9): Acme\\\\A->run()
#1 {main}
\"}
";
    let summary = report(log, &all_rows());
    let mut app = App::new(&summary);
    search(&mut app, "kuyruk");
    let shown = text(&mut app, 80, 24);
    assert!(shown.contains("yok; bu kayıtların konumu"), "{shown}");
    search(&mut app, "kitaplik");
    let shown = text(&mut app, 80, 24);
    assert!(shown.contains("RuntimeException"), "{shown}");
    assert!(shown.contains("konum yok: uygulama kodunda"), "{shown}");
    assert!(!shown.contains("Fonksiyon"), "{shown}");
}

#[test]
fn the_selected_row_is_marked_and_highlighted() {
    let summary = sample();
    let mut app = App::new(&summary);
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(0, 4)].symbol(), ">");
    for x in 0..80 {
        assert!(buffer[(x, 4)].modifier.contains(Modifier::REVERSED), "{x}");
        assert!(!buffer[(x, 5)].modifier.contains(Modifier::REVERSED), "{x}");
    }
}

#[test]
fn the_cursor_follows_the_search() {
    let summary = sample();
    let mut app = App::new(&summary);
    press(&mut app, &[Key::Char('/')]);
    type_text(&mut app, "şu");
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
    terminal
        .backend_mut()
        .assert_cursor_position(Position::new(3, 23));
    // The end of a long query stays visible
    type_text(&mut app, &"uzun ".repeat(30));
    type_text(&mut app, "SON");
    let row = screen(&mut app, 40, 10).swap_remove(9);
    assert!(row.starts_with("/…") && row.ends_with("SON"), "{row}");
}

#[test]
fn terminal_events_become_keys() {
    let (none, shift) = (KeyModifiers::NONE, KeyModifiers::SHIFT);
    let (control, alt) = (KeyModifiers::CONTROL, KeyModifiers::ALT);
    for (code, modifiers, expected) in [
        (KeyCode::Char('a'), none, Some(Key::Char('a'))),
        (KeyCode::Char('A'), shift, Some(Key::Char('A'))),
        (KeyCode::Char('c'), control, Some(Key::Interrupt)),
        (KeyCode::Char('C'), control, Some(Key::Interrupt)),
        (KeyCode::Char('h'), control, Some(Key::Backspace)),
        // Ctrl+S is not `s`, Alt+Q is not `q`
        (KeyCode::Char('s'), control, None),
        (KeyCode::Char('q'), alt, None),
        // AltGr on Windows
        (KeyCode::Char('\\'), control | alt, Some(Key::Char('\\'))),
        (KeyCode::Esc, none, Some(Key::Esc)),
        (KeyCode::F(1), none, None),
    ] {
        let event = KeyEvent::new(code, modifiers);
        assert_eq!(key(event), expected, "{event:?}");
    }
    let mut event = KeyEvent::new(KeyCode::Char('s'), none);
    event.kind = KeyEventKind::Release;
    assert_eq!(key(event), None);
    event.kind = KeyEventKind::Repeat;
    assert_eq!(key(event), Some(Key::Char('s')));
}

/// Counts the frames and can start to fail, like a closed terminal.
struct Output<'a> {
    frames: &'a mut usize,
    fail_after: usize,
}

impl Write for Output<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // Hiding the cursor is the last thing a frame writes
        if bytes.ends_with(b"\x1b[?25l") {
            if *self.frames == self.fail_after {
                return Err(io::Error::other("terminal kapandı"));
            }
            *self.frames += 1;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Runs the event loop with these events: its result, the frames drawn, the events left.
fn run(events: Vec<io::Result<Event>>, fail_after: usize) -> (io::Result<()>, usize, usize) {
    let summary = sample();
    let mut app = App::new(&summary);
    let mut frames = 0;
    let mut events = VecDeque::from(events);
    let output = Output {
        frames: &mut frames,
        fail_after,
    };
    let options = TerminalOptions {
        viewport: Viewport::Fixed(Rect::new(0, 0, 80, 24)),
    };
    let mut terminal = Terminal::with_options(CrosstermBackend::new(output), options).unwrap();
    let result = event_loop(&mut terminal, &mut app, || {
        events.pop_front().expect("the loop should have ended")
    });
    drop(terminal);
    (result, frames, events.len())
}

fn pressed(code: KeyCode) -> io::Result<Event> {
    Ok(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
}

#[test]
fn the_screen_is_drawn_only_after_a_change() {
    let mut release = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    let events = vec![
        pressed(KeyCode::Up), // already at the top
        pressed(KeyCode::F(5)),
        Ok(Event::Key(release)),
        Ok(Event::FocusGained),
        pressed(KeyCode::Down),    // second frame
        Ok(Event::Resize(80, 24)), // third
        pressed(KeyCode::Char('q')),
        pressed(KeyCode::Down),
    ];
    let (result, frames, left) = run(events, usize::MAX);
    result.unwrap();
    assert_eq!((frames, left), (3, 1));
}

#[test]
fn terminal_errors_end_the_loop() {
    let (result, frames, _) = run(vec![Err(io::Error::other("okunamadı"))], usize::MAX);
    assert_eq!(result.unwrap_err().to_string(), "okunamadı");
    assert_eq!(frames, 1);

    let events = vec![pressed(KeyCode::Down), pressed(KeyCode::Down)];
    let (result, frames, left) = run(events, 1);
    assert_eq!(result.unwrap_err().to_string(), "terminal kapandı");
    assert_eq!((frames, left), (1, 1));
}

/// Random keys on random screen sizes: whatever the order, the state stays consistent and the
/// screen agrees with it. The generator is fixed, so a failure can be repeated.
#[test]
fn random_keys_keep_the_state_consistent() {
    let log = sample();
    let limited = report(
        SAMPLE_LOG,
        &RaporAyarlari {
            ilk: Some(5),
            ..RaporAyarlari::default()
        },
    );
    let keys = [
        Key::Up,
        Key::Down,
        Key::PageUp,
        Key::PageDown,
        Key::Home,
        Key::End,
        Key::Enter,
        Key::Esc,
        Key::Backspace,
        Key::Char('/'),
        Key::Char('s'),
        Key::Char('o'),
        Key::Char('?'),
        Key::Char('j'),
        Key::Char('a'),
        Key::Char('ş'),
    ];
    let mut state = 42_u32;
    let mut random = |limit: usize| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) as usize % limit
    };
    for summary in [&log, &limited] {
        let limit = summary.ayarlar.ilk.unwrap_or(24);
        let mut app = App::new(summary);
        let mut history = Vec::new();
        for _ in 0..1_000 {
            let key = keys[random(keys.len())];
            history.push(key);
            let recent = &history[history.len().saturating_sub(12)..];
            let before = (app.selected, app.sample_shown);
            assert_ne!(app.key(key), Action::Quit, "{recent:?}");
            // Something is selected exactly when something is visible, and it is visible
            assert_eq!(app.selected.is_none(), app.visible.is_empty(), "{recent:?}");
            assert_eq!(app.position().is_some(), app.selected.is_some());
            assert!(app.visible.len() <= limit, "{recent:?}");
            // A sample is shown only in the details and never moves to another row
            if app.sample_shown {
                let detail = matches!(app.mode, Mode::Detail | Mode::Help { from_detail: true });
                assert!(detail, "{recent:?}");
                assert!(!before.1 || before.0 == app.selected, "{recent:?}");
            }
            let (width, height) = (20 + random(120) as u16, 4 + random(40) as u16);
            let rows = screen(&mut app, width, height);
            let list = match app.mode {
                Mode::List | Mode::Search => true,
                Mode::Detail => width >= 110,
                Mode::Help { .. } => false,
            };
            if list && app.selected.is_some() {
                marked(&rows);
            }
        }
    }
}
