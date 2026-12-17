//! The interactive interface (`--tui`): browses the patterns of a report.
//!
//! The first report (`rapor::Ozet`) is computed before the terminal is touched. Keys only change
//! what is shown (`state`), drawing only reads it (`ui`). Without `--watch` the report never
//! changes and the program waits for the next key without a timer; with it, `live` replaces the
//! report as the log grows. Either way the screen is drawn only when something changed.

mod live;
mod state;
mod terminal;
mod ui;

use std::io;
use std::rc::Rc;

use ratatui::Terminal;
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::izle::Goruntu;
use crate::rapor::Ozet;
pub use live::watch;
use state::{Action, App, Key};

/// Shows the report until the user quits. When this returns, also with an error, the terminal
/// is in its previous state.
pub fn run(summary: Ozet) -> io::Result<()> {
    let mut app = App::new(&Rc::new(summary));
    show(&mut app, || event::read().map(Input::Terminal))
}

/// Opens the interface, runs the event loop and restores the terminal.
fn show(app: &mut App, next: impl FnMut() -> io::Result<Input>) -> io::Result<()> {
    let session = terminal::Session::open()?;
    let result = Terminal::new(CrosstermBackend::new(io::stdout()))
        .and_then(|mut screen| event_loop(&mut screen, app, next));
    // The first error is the cause; a failed restore matters only if there was none
    result.and(session.close())
}

/// What the event loop waits for.
enum Input {
    Terminal(Event),
    /// The watched log changed.
    Update(Box<Goruntu>),
    /// Nothing more can come: watching stopped with an error.
    End,
}

/// Draws, waits for an input, applies it. `next` gives the inputs; tests give their own.
fn event_loop<B: Backend<Error = io::Error>>(
    screen: &mut Terminal<B>,
    app: &mut App,
    mut next: impl FnMut() -> io::Result<Input>,
) -> io::Result<()> {
    loop {
        screen.draw(|frame| ui::draw(frame, app))?;
        loop {
            let action = match next()? {
                Input::Terminal(Event::Key(event)) => {
                    key(event).map_or(Action::Nothing, |key| app.key(key))
                }
                Input::Terminal(Event::Resize(..)) => Action::Redraw,
                Input::Terminal(_) => Action::Nothing,
                Input::Update(update) => app.update(*update),
                Input::End => Action::Quit,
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
        // There are two panels: forward and backward are the same
        KeyCode::Tab | KeyCode::BackTab => Key::Tab,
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
