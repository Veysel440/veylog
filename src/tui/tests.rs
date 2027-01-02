//! Tests of the interface without a terminal: keys change the state, `TestBackend` shows what
//! would be drawn. The real terminal is only touched by `terminal::Session`.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::rc::Rc;
use std::time::Duration;

use ratatui::backend::{CrosstermBackend, TestBackend};
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier};
use ratatui::text::Span;
use ratatui::{Terminal, TerminalOptions, Viewport};

use super::state::{Action, App, Key, Mode};
use super::{Input, event_loop, key, ui};
use crate::filtre::Filtre;
use crate::izle::Goruntu;
use crate::kayit::Seviye;
use crate::lang::{self, Lang};
use crate::parmak_izi::KonumTuru;
use crate::rapor::{KalipSatiri, Ozet, RaporAyarlari, Siralama, gorunmez_bicim_mi};

const SAMPLE_LOG: &str = include_str!("../../ornekler/laravel.log");

fn report(log: &str, settings: &RaporAyarlari) -> Rc<Ozet> {
    Rc::new(Ozet::metinden("ornekler/laravel.log", log, settings).unwrap())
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

fn sample() -> Rc<Ozet> {
    report(SAMPLE_LOG, &all_rows())
}

fn press(app: &mut App, keys: &[Key]) {
    for &key in keys {
        app.key(key);
    }
}

fn type_text(app: &mut App, text: &str) {
    for letter in text.chars() {
        assert_eq!(app.key(Key::Char(letter)), Action::Redraw, "{letter}");
    }
}

/// Clears the previous search and applies this one.
fn search(app: &mut App, text: &str) {
    press(app, &[Key::Esc, Key::Char('/')]);
    type_text(app, text);
    press(app, &[Key::Enter]);
}

/// How many rows a search leaves.
fn count(summary: &Rc<Ozet>, query: &str) -> usize {
    let mut app = App::new(summary);
    search(&mut app, query);
    app.visible.len()
}

/// The screen as text, one string per row, trailing spaces removed.
fn screen(app: &mut App, width: u16, height: u16) -> Vec<String> {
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

fn text(app: &mut App, width: u16, height: u16) -> String {
    screen(app, width, height).join("\n")
}

/// A row without the edge, if it has one.
fn uncovered(row: &str) -> &str {
    row.strip_prefix("▌ ").unwrap_or(row)
}

/// The row with the `>` mark, from the mark on.
fn marked(rows: &[String]) -> &str {
    let uncovered_rows = rows.iter().map(|row| uncovered(row));
    let marked: Vec<&str> = uncovered_rows.filter(|row| row.starts_with('>')).collect();
    assert_eq!(marked.len(), 1, "{rows:#?}");
    marked[0]
}

fn location(app: &App) -> String {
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
    for sort in [
        Siralama::Adet,
        Siralama::Yeni,
        Siralama::Kullanici,
        Siralama::Onem,
    ] {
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
fn top_limits_the_uncovered_rowsof_every_order() {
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
    assert_eq!(
        rows[1],
        " Dosya: 59 kayıt  Görünen: 24 / 24 grup  Zaman aralığı: 2026-10-24 08:59:58 – 18:31:07"
    );
    // The names of the panels are on the line that was there before; the list has the keys
    assert!(rows[2].starts_with("━[Kalıplar]━"), "{}", rows[2]);
    assert!(rows[2].contains("━┬─ Ayrıntı ─"), "{}", rows[2]);
    assert!(rows[3].starts_with("    Adet  Seviye") && rows[3].contains("│ Kayıt      2"));
    assert!(rows[4].starts_with("▌ >    2  CRITICAL"), "{}", rows[4]);
    assert!(
        rows[3].contains("Son       08:59  18:31  Kalıp"),
        "{}",
        rows[3]
    );
    // The track of the row, and the row reaches its details
    let row = marked(&rows);
    assert!(
        row.starts_with(">    2  CRITICAL   17:06:45  ·········●··  Redis"),
        "{row}"
    );
    assert!(row.contains("…► Seviye     CRITICAL"), "{row}");
    let exception = "│ İstisna    RedisException";
    assert!(rows.iter().any(|row| row.contains(exception)), "{rows:#?}");
    assert!(rows[35].ends_with("? Yardım  q Çık"), "{}", rows[35]);

    // Medium: below it, with the location visible
    let rows = screen(&mut app, 80, 24);
    let title = rows.iter().position(|row| row.starts_with("─ Ayrıntı ─"));
    assert_eq!(title, Some(13), "{rows:#?}");
    assert!(rows[2].starts_with("━[Kalıplar]━"), "{}", rows[2]);
    assert!(
        rows[1].ends_with("24 grup  Son kayıt: 18:31:07"),
        "{}",
        rows[1]
    );
    assert!(marked(&rows).contains("Redis bağlantısı kurulamadı"));
    let file = "app/Http/Middleware/HizSiniri.php:22";
    assert!(rows[14..].iter().any(|row| row.contains(file)), "{rows:#?}");

    // Narrow: only the list; Enter opens the details on the whole screen
    let rows = screen(&mut app, 40, 10);
    assert!(
        rows.iter()
            .all(|row| !row.contains("Ayrıntı ─") && !row.contains("[Ayrıntı]")),
        "{rows:#?}"
    );
    assert!(marked(&rows).starts_with(">    2  CRITICAL   Redis"));
    assert_eq!(rows[9], " Enter Ayrıntı  / Ara  ? Yardım  q Çık");
    press(&mut app, &[Key::Enter]);
    let rows = screen(&mut app, 40, 10);
    assert!(rows[2].starts_with("━[Ayrıntı]━"), "{rows:#?}");
    assert!(rows.iter().any(|row| row.contains("RedisException")));
    assert!(rows.iter().all(|row| !uncovered(row).starts_with('>')));
    // The rest can be scrolled to
    assert!(rows[8].ends_with('↓'), "{rows:#?}");
    press(&mut app, &[Key::End]);
    let rows = screen(&mut app, 40, 10);
    assert!(rows[3].ends_with('↑'), "{rows:#?}");
    assert!(rows[8].ends_with("için o."), "{rows:#?}");
}

/// Tab goes between the two panels where both are on the screen, and does nothing elsewhere.
#[test]
fn tab_changes_the_panel_the_keys_act_on() {
    let summary = sample();
    for (width, height, docked) in [
        (120, 36, true),
        (110, 10, true),
        (80, 24, true),
        (60, 20, true),
        (59, 20, false),
        (60, 19, false),
        (40, 10, false),
        (12, 3, false),
    ] {
        let size = format!("{width}×{height}");
        let mut app = App::new(&summary);
        press(&mut app, &[Key::Down, Key::Down]);
        let list = screen(&mut app, width, height);
        assert_eq!(app.docked, docked, "{size}");
        if !docked {
            assert_eq!(app.key(Key::Tab), Action::Nothing, "{size}");
            press(&mut app, &[Key::Enter]);
            assert_eq!(app.key(Key::Tab), Action::Nothing, "{size}");
            assert_eq!(app.mode, Mode::Detail, "{size}");
            continue;
        }
        assert_eq!(app.key(Key::Tab), Action::Redraw, "{size}");
        assert_eq!(app.mode, Mode::Detail, "{size}");
        // The list stays, with the same row marked: only the focus has moved
        let detail = screen(&mut app, width, height);
        let start = |rows| marked(rows).chars().take(40).collect::<String>();
        assert_eq!(start(&detail), start(&list), "{size}");
        let shown = detail.join("\n");
        assert!(shown.contains("[Ayrıntı]━"), "{size}\n{shown}");
        assert!(!shown.contains("[Kalıplar]"), "{size}\n{shown}");
        if width >= 110 {
            assert!(shown.contains('┃') && !shown.contains('│'), "{shown}");
        }
        // The sample is not left open behind the list; the place in the text is kept
        press(&mut app, &[Key::Char('o')]);
        screen(&mut app, width, height);
        press(&mut app, &[Key::Down]);
        let top = app.detail_scroll.top;
        assert_eq!(app.key(Key::Tab), Action::Redraw, "{size}");
        assert_eq!((app.mode, app.sample_shown), (Mode::List, false), "{size}");
        assert_eq!(app.detail_scroll.top, top, "{size}");
        assert_eq!(app.position(), Some(2), "{size}");
    }

    // The key is named where it works, from the first frame on
    for (width, height, named) in [(120, 36, true), (80, 24, true), (50, 24, false)] {
        let rows = screen(&mut App::new(&summary), width, height);
        assert_eq!(
            rows.last().unwrap().contains("Tab Panel"),
            named,
            "{rows:#?}"
        );
    }

    // Not in the search, not in the help, not without a row
    let mut app = App::new(&summary);
    screen(&mut app, 120, 36);
    for open in [Key::Char('/'), Key::Char('?')] {
        press(&mut app, &[open]);
        let mode = app.mode;
        assert_eq!(app.key(Key::Tab), Action::Nothing);
        assert_eq!(app.mode, mode);
        press(&mut app, &[Key::Esc]);
    }
    search(&mut app, "zzz");
    screen(&mut app, 120, 36);
    assert_eq!(app.key(Key::Tab), Action::Nothing);
    assert_eq!(app.mode, Mode::List);
}

/// What a key opens must be visible: the sample is the last thing in the details.
#[test]
fn the_sample_is_on_the_screen_when_it_is_asked_for() {
    let summary = sample();
    for (width, height) in [(120, 36), (80, 24)] {
        let mut app = App::new(&summary);
        screen(&mut app, width, height);
        press(&mut app, &[Key::Tab, Key::Char('o')]);
        let rows = screen(&mut app, width, height);
        let shown = rows.join("\n");
        assert!(shown.contains("10.0.3.12"), "{shown}");
        // The row it belongs to is still there
        assert!(marked(&rows).contains("CRITICAL"), "{shown}");
    }
}

/// The search has the keys while it is typed, and its panel says so.
#[test]
fn the_list_is_called_search_while_searching() {
    let summary = sample();
    let mut app = App::new(&summary);
    press(&mut app, &[Key::Char('/')]);
    for (width, height) in [(120, 36), (80, 24)] {
        assert!(screen(&mut app, width, height)[2].starts_with("━[Arama]━"));
    }
    press(&mut app, &[Key::Enter]);
    assert!(screen(&mut app, 80, 24)[2].starts_with("━[Kalıplar]━"));
}

/// Nothing to read is faint: only the lines around the panels and the edges of the rows that are
/// below WARNING are.
#[test]
fn only_lines_are_faint() {
    let summary = sample();
    for keys in [&[][..], &[Key::Enter], &[Key::Char('?')]] {
        let mut app = App::new(&summary);
        press(&mut app, keys);
        let mut terminal = Terminal::new(TestBackend::new(120, 36)).unwrap();
        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
        for cell in terminal.backend().buffer().content() {
            if cell.modifier.contains(Modifier::DIM) {
                assert!(
                    ["─", "│", "┬", "·", "▌"].contains(&cell.symbol()),
                    "{cell:?}"
                );
            }
        }
    }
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
fn errors_without_a_row_are_counted_on_the_screen() {
    let log = crate::ani_artis::ilgisiz_sel(3_000, "ERROR").concat();
    let summary = report(&log, &all_rows());
    let unseen = summary.analiz.gorunmeyenler.as_ref().unwrap().adet();
    let mut app = App::new(&summary);
    let counts = |app: &mut App, width| screen(app, width, 24)[1].clone();
    let expected = format!("Satırı olmayan ERROR+: {unseen}");
    assert!(
        counts(&mut app, 80).contains(&expected),
        "{}",
        counts(&mut app, 80)
    );
    let _lang = lang::scoped(Lang::En);
    let expected = format!("ERROR+ without a row: {unseen}");
    assert!(
        counts(&mut app, 80).contains(&expected),
        "{}",
        counts(&mut app, 80)
    );

    let mut app = App::new(&sample());
    assert!(!text(&mut app, 120, 24).contains("without a row"));
}

#[test]
fn the_english_screen_has_no_turkish() {
    let _language = lang::scoped(Lang::En);
    let log = "[2026-10-24 10:00:00] local.ERROR: Cart 15 failed\n\
               [2026-10-24 10:00:05] local.ERROR: Cart 16 failed\n";
    let summary = Rc::new(Ozet::metinden("app.log", log, &all_rows()).unwrap());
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
    assert_eq!(
        rows[1],
        " File: 2 records  Shown: 1 / 1 group  Last record: 10:00:05  ERROR 2"
    );
    assert!(marked(&rows).contains("Cart <NUM> failed"));
}

#[test]
fn log_text_cannot_control_the_terminal() {
    let log = "[2026-10-24 10:00:00] local.ERROR: \u{1b}[2Jsilindi\ttab\u{9b}31m\u{202e}ters\u{e0041}\u{3164} {\"exception\":\"[object] (RuntimeException(code: 0): x at /var/www/app/K\u{1b}]0;baslik\u{7}otu.php:5)\"}\n";
    let summary = Ozet::metinden("kötü\u{1b}[31m\nad\u{ad}.log", log, &all_rows()).unwrap();
    let summary = Rc::new(summary);
    let mut app = App::new(&summary);
    press(&mut app, &[Key::Enter, Key::Char('o')]);
    for (width, height) in [(120, 36), (80, 24), (40, 10)] {
        for row in screen(&mut app, width, height) {
            let hidden = |letter: char| letter.is_control() || gorunmez_bicim_mi(letter);
            assert!(!row.contains(hidden), "{row:?}");
        }
    }
    let shown = text(&mut app, 120, 36);
    assert!(shown.contains("kötü␛[31m␊ad\\u{ad}.log"), "{shown}");
    // The list too says that the characters are there; Ratatui alone would drop them silently
    let rows = screen(&mut app, 160, 36);
    assert!(
        marked(&rows).contains("␛[2Jsilindi tab\\u{9b}31m\\u{202e}ters\\u{e0041}\\u{3164}"),
        "{rows:?}"
    );
    assert!(shown.contains("␛[2Jsilindi␉tab"), "{shown}");
    assert!(shown.contains("K␛]0;baslik␇otu.php:5"), "{shown}");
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
        let row = marked(&rows).split('►').next().unwrap();
        assert!(row.contains('…'), "{width}: {row}");
    }
    // The details show all of it, here on the whole screen
    press(&mut app, &[Key::Enter]);
    let shown: String = screen(&mut app, 59, 60)
        .iter()
        .map(|row| row.trim())
        .collect();
    assert!(shown.contains(&long), "{shown}");
    assert!(shown.contains("👩\u{200d}💻 e\u{301}n son"), "{shown}");
}

/// What an exception wraps is under it, each chain on its own line; the label only once.
#[test]
fn previous_exceptions_are_in_the_details() {
    let record = |second: usize, previous: &str| {
        format!(
            "[2026-10-24 10:00:0{second}] local.ERROR: Sorgu {{\"exception\":\"[object] (App\\\\Hata(code: 0): Sorgu at /srv/app/A.php:5)\n[previous exception] [object] ({previous})\"}} \n"
        )
    };
    let log = [
        record(0, "PDOException(code: 0): x at /srv/app/K\u{1b}[2J.php:7"),
        record(1, "PDOException(code: 0): x at /srv/app/K\u{1b}[2J.php:7"),
        record(2, "RedisException(code: 0): x at /srv/app/R.php:9"),
    ]
    .concat();
    let summary = report(&log, &all_rows());
    for (lang, label) in [(Lang::Tr, "Önceki"), (Lang::En, "Previous")] {
        let _lang = lang::scoped(lang);
        let mut app = App::new(&summary);
        let rows = screen(&mut app, 200, 36);
        let first = (rows.iter().position(|row| row.contains("PDOException"))).unwrap();
        let chain = "PDOException (K␛[2J.php:7) ×2";
        assert!(rows[first].contains(chain), "{rows:?}");
        let [one, two] = [&rows[first], &rows[first + 1]];
        assert!(one.contains(&format!("│ {label}  ")), "{one}");
        // Under the first one
        let column = |row: &str, text: &str| row[..row.find(text).unwrap()].chars().count();
        assert_eq!(
            column(one, "PDO"),
            column(two, "RedisException (R.php:9) ×1")
        );
        assert!(!two.contains(label), "{two}");
    }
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
    // The edge is left of it and stays as it is
    assert!(!buffer[(0, 4)].modifier.contains(Modifier::REVERSED));
    assert_eq!(buffer[(2, 4)].symbol(), ">");
    for x in 2..80 {
        let style = Modifier::REVERSED | Modifier::BOLD;
        assert!(buffer[(x, 4)].modifier.contains(style), "{x}");
        // One style: red would be hard to read on the reversed background
        assert_eq!(buffer[(x, 4)].fg, Color::Reset, "{x}");
        assert!(!buffer[(x, 5)].modifier.contains(Modifier::REVERSED), "{x}");
    }
}

/// Every row starts with an edge, also after scrolling; from WARNING on it has a color.
#[test]
fn every_row_has_an_edge_and_warnings_and_above_a_color() {
    let levels = [
        ("CRITICAL", Some(Color::Red), true),
        ("ERROR", Some(Color::Red), false),
        ("WARNING", Some(Color::Yellow), false),
        ("NOTICE", None, false),
        ("INFO", None, false),
        ("DEBUG", None, false),
    ];
    let mut log = String::new();
    for (level, ..) in levels {
        for name in ["bir", "iki uc", "dort bes alti", "yedi sekiz dokuz on"] {
            log += &record("10:00:00", level, &format!("{level} {name}"));
        }
    }
    let summary = report(&log, &all_rows());
    let mut app = App::new(&summary);
    for (keys, seen) in [(&[][..], "CRITICAL"), (&[Key::End], "DEBUG")] {
        press(&mut app, keys);
        for (width, height) in [(120, 18), (80, 24)] {
            let rows = screen(&mut app, width, height);
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
            let rows = rows.iter().enumerate().skip(4);
            let mut found = 0;
            for (y, row) in rows.take_while(|(_, row)| !row.starts_with('─')) {
                let mut words = row.split_whitespace();
                let level = words.find_map(|word| levels.iter().find(|one| one.0 == word));
                let (level, color, bold) = level.unwrap();
                assert!(row.starts_with("▌ "), "{row}");
                let edge = &terminal.backend().buffer()[(0, y as u16)];
                assert_eq!(edge.fg, color.unwrap_or(Color::Reset), "{row}");
                assert_eq!(edge.modifier.contains(Modifier::BOLD), *bold, "{row}");
                assert_eq!(
                    edge.modifier.contains(Modifier::DIM),
                    color.is_none(),
                    "{row}"
                );
                found += usize::from(*level == seen);
            }
            assert_eq!(found, 4, "{width}×{height}");
        }
    }
    // Not where the list is narrow
    let rows = screen(&mut App::new(&summary), 50, 30);
    assert!(rows.iter().all(|row| !row.starts_with('▌')));
    // The numbers of the levels are above the list where there is room for them
    let rows = screen(&mut App::new(&summary), 190, 36);
    let numbers = "CRITICAL 4 · ERROR 4 · WARNING 4 · NOTICE 4 · INFO 4 · DEBUG 4";
    assert!(rows[1].ends_with(numbers), "{}", rows[1]);
}

/// A track goes from the first record of its group to the last one, on one axis for all.
#[test]
fn tracks_show_when_the_records_were() {
    let log = [
        record("10:00:00", "ERROR", "bir"),
        record("11:30:00", "WARNING", "orta"),
        record("11:30:00", "INFO", "uzun"),
        record("13:00:00", "INFO", "uzun"),
        record("13:00:00", "ERROR", "son"),
    ]
    .concat();
    let summary = report(&log, &all_rows());
    let rows = screen(&mut App::new(&summary), 120, 36);
    let track = |name: &str| {
        let row = rows.iter().find(|row| row.contains(name)).unwrap();
        let cells: Vec<char> = row.chars().collect();
        // Edge, count, level and time come before it
        cells[31..43].iter().collect::<String>()
    };
    assert_eq!(track("  bir"), "●···········");
    assert_eq!(track("  orta"), "······●·····");
    assert_eq!(track("  uzun"), "······●━━━━●");
    assert_eq!(track("  son"), "···········●");

    // The title has the hours of the scale; over more than a day there is no room for the days
    assert!(rows[3].contains("10:00  13:00  Kalıp"), "{}", rows[3]);
    let days = record("10:00:00", "ERROR", "bir")
        + &record("11:00:00", "ERROR", "iki").replace("-24 ", "-25 ");
    let rows = screen(&mut App::new(&report(&days, &all_rows())), 120, 36);
    assert!(rows[3].contains("İlk → son"), "{}", rows[3]);

    // All at one moment: in the middle, and no division by zero
    let summary = report(&record("10:00:00", "ERROR", "tek"), &all_rows());
    let rows = screen(&mut App::new(&summary), 120, 36);
    assert!(marked(&rows).contains(" ······●·····  tek"), "{rows:#?}");

    // The pattern comes first: on a narrow screen there are no tracks
    let shown = text(&mut App::new(&sample()), 60, 20);
    assert!(
        !shown.contains('●') && !shown.contains("08:59  18:31"),
        "{shown}"
    );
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
        (KeyCode::Tab, none, Some(Key::Tab)),
        (KeyCode::BackTab, shift, Some(Key::Tab)),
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
    let inputs = events.into_iter().map(|event| event.map(Input::Terminal));
    run_app(&mut App::new(&sample()), inputs.collect(), fail_after)
}

fn run_app(
    app: &mut App,
    events: Vec<io::Result<Input>>,
    fail_after: usize,
) -> (io::Result<()>, usize, usize) {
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
    let result = event_loop(&mut terminal, app, || {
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
        Key::Tab,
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
                Mode::Detail => width >= 110 || (width >= 60 && height >= 20),
                Mode::Help { .. } => false,
            };
            if list && app.selected.is_some() {
                marked(&rows);
            }
        }
    }
}

/// A watched log at one moment.
fn moment(log: &str, settings: &RaporAyarlari) -> Goruntu {
    Goruntu {
        ozet: Ozet::metinden("ornekler/laravel.log", log, settings).unwrap(),
        donduruldu: false,
        uyarilar: Vec::new(),
    }
}

fn watching(log: &str, settings: &RaporAyarlari) -> App {
    App::watching(moment(log, settings), Duration::from_secs(2))
}

fn record(time: &str, level: &str, message: &str) -> String {
    format!("[2026-10-24 {time}] local.{level}: {message}\n")
}

/// An exception thrown in `Cart->total()` at this line of the file.
fn cart_error(time: &str, line: u32) -> String {
    record(
        time,
        "ERROR",
        &format!(
            "Undefined key {{\"exception\":\"[object] (ErrorException(code: 0): Undefined key at /var/www/shop/app/Cart.php:{line})\n[stacktrace]\n#0 /var/www/shop/app/Cart.php({line}): App\\\\Cart->price()\n#1 /var/www/shop/app/Shop.php(9): App\\\\Cart->total()\n#2 {{main}}\n\"}}"
        ),
    )
}

#[test]
fn a_new_report_keeps_what_the_user_is_doing() {
    let start = record("10:00:00", "ERROR", "Ödeme alınamadı")
        + &record("10:00:01", "INFO", "Sepet boşaltıldı");
    let mut app = watching(&start, &all_rows());
    press(&mut app, &[Key::Char('s'), Key::Char('s')]);
    search(&mut app, "boşal");
    press(&mut app, &[Key::Enter, Key::Char('o')]);
    screen(&mut app, 40, 10);
    press(&mut app, &[Key::Down]);
    let (sort, scroll, old) = (app.sort, app.detail_scroll, app.selected);
    assert!(scroll.top > 0);
    // New rows before it, and one more record of its own
    let grown = record("09:00:00", "CRITICAL", "Disk doldu")
        + &start
        + &record("10:00:02", "ALERT", "Yedek boşalmadı")
        + &record("10:00:03", "INFO", "Sepet boşaltıldı");
    assert_eq!(app.update(moment(&grown, &all_rows())), Action::Redraw);
    assert_ne!(app.selected, old, "the row has another number now");
    let row = app.selected_row().unwrap();
    assert_eq!((row.kalip.as_str(), row.adet), ("Sepet boşaltıldı", 2));
    assert_eq!(app.mode, Mode::Detail);
    assert!(app.sample_shown);
    assert_eq!((app.sort, app.detail_scroll), (sort, scroll));
    assert_eq!((app.query.as_str(), app.visible.len()), ("boşal", 2));
}

/// Whether a moved line is the same error is decided by `--location`, as in the report.
#[test]
fn the_selected_row_is_found_by_the_rules_of_the_location() {
    let settings = |konum_turu| RaporAyarlari {
        konum_turu,
        // A window the first record leaves
        filtre: Filtre {
            son: Some(3_600),
            ..Filtre::default()
        },
        ..all_rows()
    };
    let other = record("10:30:00", "CRITICAL", "Disk doldu");
    let before = cart_error("10:00:00", 12) + &other;
    let after = before.clone() + &cart_error("11:15:00", 15);
    for (kind, kept) in [(KonumTuru::Metot, true), (KonumTuru::Satir, false)] {
        let mut app = watching(&before, &settings(kind));
        search(&mut app, "undefined");
        press(&mut app, &[Key::Esc, Key::Enter, Key::Char('o')]);
        assert!(location(&app).contains("Cart.php:12"), "{kind:?}");
        app.update(moment(&after, &settings(kind)));
        assert_eq!(app.rows().len(), 2, "{kind:?}");
        assert_eq!(app.mode == Mode::Detail, kept, "{kind:?}");
        assert_eq!(app.sample_shown, kept, "{kind:?}");
        assert!(app.position().is_some());
        if kept {
            assert!(location(&app).contains("Cart.php:15"));
        }
    }
}

#[test]
fn a_lost_row_closes_its_details() {
    let start = record("10:00:00", "ERROR", "Ödeme alınamadı")
        + &record("10:00:01", "INFO", "Kullanıcı Ayşe giriş yaptı")
        + &record("10:00:02", "INFO", "Sepet boşaltıldı");
    // The pattern becomes `Kullanıcı <*> giriş yaptı`
    let names = ["Ali", "Can", "Ece", "Nil", "Efe"];
    let grown = start.clone()
        + &names
            .map(|name| record("10:01:00", "INFO", &format!("Kullanıcı {name} giriş yaptı")))
            .concat();
    for help in [false, true] {
        let mut app = watching(&start, &all_rows());
        press(&mut app, &[Key::Down, Key::Enter, Key::Char('o')]);
        assert!(app.selected_row().unwrap().kalip.contains("Ayşe"));
        if help {
            press(&mut app, &[Key::Char('?')]);
        }
        app.update(moment(&grown, &all_rows()));
        let list = if help {
            Mode::Help { from_detail: false }
        } else {
            Mode::List
        };
        assert_eq!((app.mode, app.sample_shown), (list, false));
        // The selection stays where it was on the list
        assert_eq!(app.position(), Some(1));
    }
    // Everything is gone, then something comes
    let mut app = watching(&start, &all_rows());
    press(&mut app, &[Key::End, Key::Enter]);
    app.update(moment("", &all_rows()));
    assert_eq!((app.selected, app.mode), (None, Mode::List));
    text(&mut app, 80, 24);
    app.update(moment(&start, &all_rows()));
    assert_eq!(app.position(), Some(0));
}

#[test]
fn a_new_report_does_not_disturb_the_search() {
    let start = record("10:00:00", "ERROR", "Ödeme alınamadı")
        + &record("10:00:01", "INFO", "Sepet boşaltıldı");
    let grown = record("09:00:00", "CRITICAL", "Disk doldu") + &start;
    let mut app = watching(&start, &all_rows());
    press(&mut app, &[Key::Down, Key::Char('/')]);
    // Space is a letter here
    type_text(&mut app, "ödeme a");
    assert_eq!(app.query, "ödeme a");
    assert!(!app.live.as_ref().unwrap().paused);
    app.update(moment(&grown, &all_rows()));
    assert_eq!((app.mode, app.visible.len()), (Mode::Search, 1));
    // Esc goes back to the row selected before the search, whatever its number is now
    press(&mut app, &[Key::Esc]);
    assert!(app.selected_row().unwrap().kalip.contains("Sepet"));
    assert_eq!(app.visible.len(), 3);
}

#[test]
fn space_pauses_only_the_screen() {
    let line = record("10:00:00", "ERROR", "Ödeme alınamadı");
    let mut app = watching(&line, &all_rows());
    let shown = |app: &mut App| text(app, 80, 24);
    assert!(shown(&mut app).contains("CANLI 2 sn  Sıralama: önem"));
    assert_eq!(app.key(Key::Char(' ')), Action::Redraw);
    let paused = shown(&mut app);
    assert!(paused.contains("DURAKLATILDI  Sıralama"), "{paused}");
    assert!(paused.contains("Boşluk Devam"), "{paused}");
    app.update(moment(&line.repeat(3), &all_rows()));
    app.update(moment(&line.repeat(8), &all_rows()));
    let waiting = shown(&mut app);
    assert!(waiting.contains("DURAKLATILDI +7"), "{waiting}");
    assert!(waiting.contains("Dosya: 1 kayıt"), "{waiting}");
    // The keys still work on the report shown
    press(&mut app, &[Key::Enter]);
    assert_eq!(app.selected_row().unwrap().adet, 1);
    assert_eq!(app.key(Key::Char(' ')), Action::Redraw);
    assert_eq!(
        (app.mode, app.selected_row().unwrap().adet),
        (Mode::Detail, 8)
    );
    assert!(!shown(&mut app).contains("DURAKLATILDI"));
    // Nothing came: pausing and resuming change nothing else
    press(&mut app, &[Key::Char(' '), Key::Char(' ')]);
    assert_eq!(app.selected_row().unwrap().adet, 8);

    let mut fixed = App::new(&sample());
    assert_eq!(fixed.key(Key::Char(' ')), Action::Nothing);
    assert!(!text(&mut fixed, 120, 36).contains("Boşluk"));
}

#[test]
fn the_watched_screen_says_its_state() {
    let line = record("10:00:00", "ERROR", "Cart 5 failed");
    for (language, live, paused, empty, rotated) in [
        (
            Lang::Tr,
            "CANLI",
            "DURAKLATILDI",
            "dosya izleniyor",
            "döndürüldü",
        ),
        (Lang::En, "LIVE", "PAUSED", "being watched", "rotated"),
    ] {
        let _language = lang::scoped(language);
        assert!(text(&mut watching("", &all_rows()), 80, 24).contains(empty));
        let mut app = watching(&line, &all_rows());
        for (width, height) in [(120, 36), (80, 24), (40, 10)] {
            let rows = screen(&mut app, width, height);
            assert!(rows[0].contains(live), "{rows:#?}");
        }
        let mut update = moment(&line, &all_rows());
        update.donduruldu = true;
        update.uyarilar = vec!["Dikkat\u{1b}[2J ".to_owned() + &"uzun ".repeat(40)];
        app.update(update);
        let rows = screen(&mut app, 80, 24);
        assert!(rows[1].contains(rotated), "{rows:#?}");
        assert!(rows[22].starts_with(" Dikkat␛[2J uzun"), "{rows:#?}");
        assert!(rows[22].ends_with('…'), "{rows:#?}");
        press(&mut app, &[Key::Char(' ')]);
        for (width, height) in [(120, 36), (80, 24), (40, 10), (30, 6)] {
            let rows = screen(&mut app, width, height);
            assert!(rows[0].contains(paused), "{rows:#?}");
        }
        press(&mut app, &[Key::Char('?')]);
        let help = lang::pick("okuma sürer", "reading goes on");
        assert!(text(&mut app, 80, 24).contains(help));
    }
    // A small screen has no line for the warning: it takes the place of the counts
    let mut app = watching(&line, &all_rows());
    let mut update = moment(&line, &all_rows());
    update.uyarilar = vec!["Dikkat".to_owned()];
    app.update(update);
    let rows = screen(&mut app, 40, 10);
    assert!(rows[0].contains("CANLI"), "{rows:#?}");
    assert_eq!(rows[1], " Dikkat");
    // Warnings printed before the interface was opened are not repeated
    let mut first = moment(&line, &all_rows());
    first.uyarilar = vec!["Eski".to_owned()];
    let mut app = App::watching(first, Duration::from_secs(2));
    let mut update = moment(&line, &all_rows());
    update.uyarilar = vec!["Eski".to_owned()];
    app.update(update);
    assert!(!text(&mut app, 80, 24).contains("Eski"));
}

#[test]
fn the_loop_draws_new_reports_and_ends_with_the_watching() {
    let line = record("10:00:00", "ERROR", "Ödeme alınamadı");
    let update = |count| {
        Ok(Input::Update(Box::new(moment(
            &line.repeat(count),
            &all_rows(),
        ))))
    };
    let mut app = watching(&line, &all_rows());
    let events = vec![
        pressed(KeyCode::Up).map(Input::Terminal),
        update(2),
        update(3),
        Ok(Input::End),
        update(4),
    ];
    let (result, frames, left) = run_app(&mut app, events, usize::MAX);
    result.unwrap();
    assert_eq!((frames, left), (3, 1));
    assert_eq!(app.selected_row().unwrap().adet, 3);
}

/// Fast typing while reports come: random keys, reports of a growing and a shrinking window.
#[test]
fn random_keys_and_reports_keep_the_state_consistent() {
    let starts: Vec<usize> = SAMPLE_LOG
        .match_indices("\n[2026")
        .map(|(at, _)| at + 1)
        .collect();
    let settings = RaporAyarlari {
        ilk: Some(9),
        ..RaporAyarlari::default()
    };
    let keys = [
        Key::Up,
        Key::Down,
        Key::End,
        Key::Enter,
        Key::Enter,
        Key::Esc,
        Key::Tab,
        Key::Backspace,
        Key::Char('/'),
        Key::Char('s'),
        Key::Char('o'),
        Key::Char('?'),
        Key::Char('a'),
        Key::Char(' '),
    ];
    let mut state = 7_u32;
    let mut random = |limit: usize| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) as usize % limit
    };
    let mut app = watching("", &settings);
    let mut samples = 0;
    for _ in 0..4_000 {
        if random(4) == 0 {
            // Mostly growing at the end, sometimes a later start: rows also disappear
            let (from, to) = (random(12), starts.len() - 1 - random(12));
            let log = &SAMPLE_LOG[starts[from]..starts[to]];
            let before = app.selected_row().map(|row| row.kalip.clone());
            let was_shown = app.sample_shown;
            app.update(moment(log, &settings));
            if app.sample_shown {
                samples += 1;
                assert!(was_shown);
                assert_eq!(app.selected_row().map(|row| row.kalip.clone()), before);
            }
        } else {
            assert_ne!(app.key(keys[random(keys.len())]), Action::Quit);
        }
        assert_eq!(app.selected.is_none(), app.visible.is_empty());
        assert_eq!(app.position().is_some(), app.selected.is_some());
        assert!(app.visible.len() <= 9);
        if app.sample_shown {
            let detail = matches!(app.mode, Mode::Detail | Mode::Help { from_detail: true });
            assert!(detail);
        }
        screen(&mut app, 20 + random(120) as u16, 2 + random(36) as u16);
    }
    assert!(samples > 5, "{samples}: the test saw too little");
}

/// How long a frame takes, without a terminal: `cargo test --release -- --ignored drawing_time
/// --nocapture`. The numbers depend on the machine; compare two versions on the same one.
#[test]
#[ignore = "a measurement, not a check"]
fn drawing_time() {
    let many: String = (0..20_000)
        .map(|at| {
            cart_error(
                &format!("{:02}:{:02}:{:02}", at / 3600, at / 60 % 60, at % 60),
                9,
            )
            .replace("Cart", &format!("Cart{at}"))
        })
        .collect();
    for (name, log) in [("sample", SAMPLE_LOG), ("20000 groups", &many)] {
        for (width, height) in [(80, 24), (120, 36)] {
            for (what, keys) in [("list", &[][..]), ("details", &[Key::Enter])] {
                let mut app = watching(log, &all_rows());
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
                press(&mut app, keys);
                let mut times: Vec<_> = (0..501)
                    .map(|turn| {
                        let start = std::time::Instant::now();
                        app.key([Key::Down, Key::Up][turn % 2]);
                        terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
                        start.elapsed()
                    })
                    .collect();
                times.sort();
                println!("{name} {width}x{height} {what}: {:?}", times[250]);
            }
            let mut app = watching(log, &all_rows());
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut times: Vec<_> = (0..9)
                .map(|_| {
                    let update = moment(log, &all_rows());
                    let start = std::time::Instant::now();
                    app.update(update);
                    terminal.draw(|frame| ui::draw(frame, &mut app)).unwrap();
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!("{name} {width}x{height} new report: {:?}", times[4]);
        }
    }
}
