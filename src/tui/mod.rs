//! The interactive interface (`--tui`): browses the patterns of a finished report.
//!
//! The report (`rapor::Ozet`) is computed before the terminal is touched and never changes
//! here; keys only change what is shown (`state`), drawing only reads it (`ui`). The program
//! waits for the next event without a timer and draws only when something changed.

mod state;
mod terminal;
mod ui;

use std::io;

use ratatui::Terminal;
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::rapor::Ozet;
use state::{Action, App, Key};

/// Shows the report until the user quits. When this returns, also with an error, the terminal
/// is in its previous state.
pub fn run(summary: &Ozet) -> io::Result<()> {
    let mut app = App::new(summary);
    let session = terminal::Session::open()?;
    let result = Terminal::new(CrosstermBackend::new(io::stdout()))
        .and_then(|mut screen| event_loop(&mut screen, &mut app, event::read));
    // The first error is the cause; a failed restore matters only if there was none
    result.and(session.close())
}

/// Draws, waits for an event, applies it. `next` is the terminal's events; tests give their own.
fn event_loop<B: Backend<Error = io::Error>>(
    screen: &mut Terminal<B>,
    app: &mut App<'_>,
    mut next: impl FnMut() -> io::Result<Event>,
) -> io::Result<()> {
    loop {
        screen.draw(|frame| ui::draw(frame, app))?;
        loop {
            let action = match next()? {
                Event::Key(event) => key(event).map_or(Action::Nothing, |key| app.key(key)),
                Event::Resize(..) => Action::Redraw,
                _ => Action::Nothing,
            };
            match action {
                Action::Redraw => break,
                Action::Nothing => {}
                Action::Quit => return Ok(()),
            }
        }
    }
}

/// The key of a terminal event; None if the interface does not use it.
fn key(event: KeyEvent) -> Option<Key> {
    // Windows reports a key's release too: acting on it would do everything twice
    if event.kind == KeyEventKind::Release {
        return None;
    }
    let control = event.modifiers.contains(KeyModifiers::CONTROL);
    let alt = event.modifiers.contains(KeyModifiers::ALT);
    Some(match event.code {
        KeyCode::Char('c' | 'C') if control && !alt => Key::Interrupt,
        // Some terminals send Ctrl+H for Backspace
        KeyCode::Char('h') if control && !alt => Key::Backspace,
        // Windows reports AltGr as Ctrl+Alt: on a Turkish keyboard `\`, `@` and `[` are typed
        // with it. Ctrl or Alt alone is not text.
        KeyCode::Char(letter) if control == alt => Key::Char(letter),
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Esc,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
