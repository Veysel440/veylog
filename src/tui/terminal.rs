//! The terminal's settings while the interface is open: raw mode, the alternate screen and the
//! cursor. Whatever was changed is undone once, however the interface ends.

use std::io::{self, Write};
use std::panic;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ratatui::crossterm::cursor::Show;
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};

/// The four operations on the terminal; tests replace them to make a step fail.
#[derive(Clone, Copy)]
struct Operations {
    enable_raw: fn() -> io::Result<()>,
    disable_raw: fn() -> io::Result<()>,
    enter_screen: fn() -> io::Result<()>,
    leave_screen: fn() -> io::Result<()>,
}

const REAL: Operations = Operations {
    enable_raw: enable_raw_mode,
    disable_raw: disable_raw_mode,
    enter_screen: || execute!(io::stdout(), EnterAlternateScreen),
    leave_screen: || {
        execute!(io::stdout(), LeaveAlternateScreen, Show)?;
        io::stdout().flush()
    },
};

/// Which steps are applied. Shared with the panic hook; `restore` undoes each step once, so it
/// can be called from both.
struct Applied {
    raw: AtomicBool,
    screen: AtomicBool,
    operations: Operations,
}

impl Applied {
    /// Undoes the applied steps in reverse order. A failing step does not stop the others; the
    /// first error is returned.
    fn restore(&self) -> io::Result<()> {
        let screen = if self.screen.swap(false, Ordering::SeqCst) {
            (self.operations.leave_screen)()
        } else {
            Ok(())
        };
        let raw = if self.raw.swap(false, Ordering::SeqCst) {
            (self.operations.disable_raw)()
        } else {
            Ok(())
        };
        screen.and(raw)
    }
}

/// The open interface. Dropping it restores the terminal.
pub struct Session(Arc<Applied>);

impl Session {
    /// Switches the terminal to the interface. If a step fails, the earlier ones are undone.
    pub fn open() -> io::Result<Session> {
        let session = Session::open_with(REAL)?;
        // A panic message on the alternate screen would disappear with it: first the screen,
        // then the previous hook, which prints the message
        let applied = Arc::clone(&session.0);
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let _ = applied.restore();
            previous(info);
        }));
        Ok(session)
    }

    fn open_with(operations: Operations) -> io::Result<Session> {
        let session = Session(Arc::new(Applied {
            raw: AtomicBool::new(false),
            screen: AtomicBool::new(false),
            operations,
        }));
        (operations.enable_raw)()?;
        session.0.raw.store(true, Ordering::SeqCst);
        // Marked before the attempt: the sequence may reach the terminal even if writing it
        // reports an error, and leaving the screen without having entered it is harmless
        session.0.screen.store(true, Ordering::SeqCst);
        (operations.enter_screen)()?;
        Ok(session)
    }

    /// Restores the terminal and reports an error that `drop` would have to swallow.
    pub fn close(self) -> io::Result<()> {
        self.0.restore()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.0.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static CALLS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    }

    fn call(name: &'static str) -> io::Result<()> {
        CALLS.with_borrow_mut(|calls| calls.push(name));
        Ok(())
    }

    fn calls() -> Vec<&'static str> {
        CALLS.take()
    }

    const WORKING: Operations = Operations {
        enable_raw: || call("raw on"),
        disable_raw: || call("raw off"),
        enter_screen: || call("screen on"),
        leave_screen: || call("screen off"),
    };

    #[test]
    fn closing_undoes_every_step_once() {
        let session = Session::open_with(WORKING).unwrap();
        assert_eq!(calls(), ["raw on", "screen on"]);
        // As if the panic hook had already restored the terminal
        session.0.restore().unwrap();
        assert_eq!(calls(), ["screen off", "raw off"]);
        session.close().unwrap();
        assert!(calls().is_empty());

        drop(Session::open_with(WORKING).unwrap());
        assert_eq!(calls(), ["raw on", "screen on", "screen off", "raw off"]);
    }

    #[test]
    fn a_failed_setup_is_rolled_back() {
        let failing = Operations {
            enable_raw: || Err(io::Error::other("raw")),
            ..WORKING
        };
        assert!(Session::open_with(failing).is_err());
        assert!(calls().is_empty());

        let failing = Operations {
            enter_screen: || Err(io::Error::other("screen")),
            ..WORKING
        };
        assert!(Session::open_with(failing).is_err());
        assert_eq!(calls(), ["raw on", "screen off", "raw off"]);
    }

    #[test]
    fn a_failed_restore_step_does_not_stop_the_others() {
        let failing = Operations {
            leave_screen: || Err(io::Error::other("screen")),
            ..WORKING
        };
        let session = Session::open_with(failing).unwrap();
        calls();
        assert_eq!(session.close().unwrap_err().to_string(), "screen");
        assert_eq!(calls(), ["raw off"]);
    }

    #[test]
    fn a_panic_restores_the_terminal() {
        let result = panic::catch_unwind(|| {
            let _session = Session::open_with(WORKING).unwrap();
            calls();
            // Not `panic!`: the message would appear in the test output
            panic::resume_unwind(Box::new(()));
        });
        assert!(result.is_err());
        assert_eq!(calls(), ["screen off", "raw off"]);
    }
}
