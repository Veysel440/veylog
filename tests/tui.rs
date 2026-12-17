//! The interface in a real terminal: the compiled program on a pseudo terminal, with real keys.
//!
//! The unit tests of `src/tui` draw on a buffer; here the program switches the terminal itself.
//! Pseudo terminals are opened with the C library, which every Unix has; Windows has no
//! equivalent that can be used without a dependency.
#![cfg(unix)]

use std::ffi::{CStr, c_char, c_int};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

unsafe extern "C" {
    fn posix_openpt(flags: c_int) -> c_int;
    fn grantpt(fd: c_int) -> c_int;
    fn unlockpt(fd: c_int) -> c_int;
    fn ptsname(fd: c_int) -> *mut c_char;
    fn setsid() -> c_int;
}

/// `ptsname` returns a shared buffer: tests open their terminals one at a time.
static OPENING: Mutex<()> = Mutex::new(());

const ENTER_SCREEN: &str = "\u{1b}[?1049h";
const LEAVE_SCREEN: &str = "\u{1b}[?1049l";
const SHOW_CURSOR: &str = "\u{1b}[?25h";

struct Terminal {
    /// The side of the terminal window: keys are written here, the screen is read here.
    window: File,
    /// The side of the program; kept open so that the settings can be read after it ends.
    program: File,
    output: Arc<Mutex<Vec<u8>>>,
}

impl Terminal {
    fn open() -> Terminal {
        let (window, program) = {
            let _guard = OPENING.lock().unwrap_or_else(|error| error.into_inner());
            // O_RDWR is 2 on every Unix. SAFETY: plain C calls on a descriptor that was just
            // opened and checked; the name is copied before another thread can call `ptsname`.
            unsafe {
                let fd = posix_openpt(2);
                assert!(fd >= 0, "no pseudo terminal");
                let window = File::from_raw_fd(fd);
                assert_eq!(grantpt(window.as_raw_fd()), 0);
                assert_eq!(unlockpt(window.as_raw_fd()), 0);
                let name = ptsname(window.as_raw_fd());
                assert!(!name.is_null());
                let path = std::ffi::OsStr::from_bytes(CStr::from_ptr(name).to_bytes()).to_owned();
                let program = OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(path)
                    .unwrap();
                (window, program)
            }
        };
        let terminal = Terminal {
            window,
            program,
            output: Arc::default(),
        };
        terminal.stty(&["rows", "24", "cols", "80"]);
        let mut window = terminal.window.try_clone().unwrap();
        let output = Arc::clone(&terminal.output);
        thread::spawn(move || {
            let mut bytes = [0; 4096];
            while let Ok(count @ 1..) = window.read(&mut bytes) {
                output.lock().unwrap().extend_from_slice(&bytes[..count]);
            }
        });
        terminal
    }

    fn stdio(&self) -> Stdio {
        self.program.try_clone().unwrap().into()
    }

    /// The terminal's settings (`-g`), or changes them.
    fn stty(&self, arguments: &[&str]) -> String {
        let output = Command::new("stty")
            .args(arguments)
            .stdin(self.stdio())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn start(&self, arguments: &[&str]) -> Program {
        let mut command = Command::new(env!("CARGO_BIN_EXE_veylog"));
        command
            .args(arguments)
            .env("VEYLOG_LANG", "en")
            .env("TERM", "xterm-256color")
            .stdin(self.stdio())
            .stdout(self.stdio())
            .stderr(self.stdio());
        // Detached from the terminal the tests run in: `/dev/tty`, asked first for the size of
        // the window, would be that one. SAFETY: `setsid` may be called between fork and exec.
        unsafe {
            command.pre_exec(|| {
                setsid();
                Ok(())
            });
        }
        Program(command.spawn().unwrap())
    }

    fn press(&mut self, keys: &str) {
        self.window.write_all(keys.as_bytes()).unwrap();
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    /// The output of a program that has ended: the last bytes may still be on their way.
    fn text_after_exit(&self) -> String {
        let start = Instant::now();
        while !self.text().ends_with(SHOW_CURSOR) && start.elapsed() < Duration::from_secs(20) {
            thread::sleep(Duration::from_millis(10));
        }
        self.text()
    }

    /// Waits until the window shows this.
    fn wait_for(&self, expected: &str) {
        let start = Instant::now();
        while !window(&self.text()).contains(expected) {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "{expected:?} did not appear:\n{}",
                window(&self.text())
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
}

/// What a window of 80×24 shows after this output. Understands what the interface writes: text,
/// moving the cursor and clearing the screen; other sequences do not change the text.
fn window(output: &str) -> String {
    let mut cells = vec![vec![' '; 80]; 24];
    let (mut row, mut column) = (0, 0);
    let mut letters = output.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\u{1b}' => {
                letters.next();
                let mut numbers = String::new();
                let last = letters.by_ref().find(|letter| {
                    let last = letter.is_ascii_alphabetic();
                    if !last {
                        numbers.push(*letter);
                    }
                    last
                });
                match last {
                    Some('H') => {
                        let (y, x) = numbers.split_once(';').unwrap_or(("1", "1"));
                        row = y.parse::<usize>().unwrap() - 1;
                        column = x.parse::<usize>().unwrap() - 1;
                    }
                    Some('J') => cells = vec![vec![' '; 80]; 24],
                    _ => {}
                }
            }
            '\r' => column = 0,
            '\n' => row += 1,
            letter => {
                if let Some(cell) = cells.get_mut(row).and_then(|row| row.get_mut(column)) {
                    *cell = letter;
                }
                column += 1;
            }
        }
    }
    let rows: Vec<String> = cells.iter().map(|row| row.iter().collect()).collect();
    rows.join("\n")
}

/// The program, ended with the test: a failed test must not leave it running in the background.
struct Program(Child);

impl Program {
    /// Waits for the end; a program that does not end fails the test instead of blocking it.
    fn exit_code(&mut self) -> Option<i32> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status.code();
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("the program did not end");
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        // Both fail harmlessly if the program has already ended
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn quitting_restores_the_terminal() {
    for keys in ["q", "\u{3}", "/q\u{3}", "\rq", "?q", "?\u{3}"] {
        let mut terminal = Terminal::open();
        let settings = terminal.stty(&["-g"]);
        let mut child = terminal.start(&["--tui", "ornekler/laravel.log"]);
        terminal.wait_for("Shown: 24 / 24 groups");
        assert_ne!(terminal.stty(&["-g"]), settings, "raw mode is on");
        terminal.press(keys);
        assert_eq!(child.exit_code(), Some(0), "{keys:?}");
        assert_eq!(terminal.stty(&["-g"]), settings, "{keys:?}");
        let text = terminal.text_after_exit();
        assert_eq!(text.matches(ENTER_SCREEN).count(), 1, "{keys:?}");
        assert_eq!(text.matches(LEAVE_SCREEN).count(), 1, "{keys:?}");
        let (_, after) = text.split_once(LEAVE_SCREEN).unwrap();
        assert!(after.contains(SHOW_CURSOR), "{keys:?}: {after:?}");
        // The report is not printed as well
        assert!(!after.contains("Patterns:"), "{keys:?}: {after:?}");
    }
}

#[test]
fn searching_and_selecting_with_real_keys() {
    let mut terminal = Terminal::open();
    let mut child = terminal.start(&["--tui", "ornekler/laravel.log"]);
    terminal.wait_for("app/Http/Middleware/HizSiniri.php:22");
    // The same message at two places
    terminal.press("/null");
    terminal.wait_for("Shown: 2 / 24 groups  Search: null");
    terminal.wait_for("app/Http/Controllers/KategoriController.php:54");
    terminal.press("\r\u{1b}[B");
    terminal.wait_for("app/Http/Controllers/UrunController.php:72");
    // The unmasked sample only after `o`; Esc alone is a key, not the start of a sequence
    terminal.press("\ro");
    terminal.wait_for("WARNING: not masked below");
    terminal.press("\u{1b}");
    terminal.wait_for("  Count  Level      Last      Pattern");
    terminal.press("\u{1b}");
    terminal.wait_for("Shown: 24 / 24 groups");
    terminal.press("s");
    terminal.wait_for("Sort: count");
    terminal.press("q");
    assert_eq!(child.exit_code(), Some(0));
}

/// Errors and warnings are written on the normal screen, where they stay.
#[test]
fn messages_are_not_lost_with_the_screen() {
    let terminal = Terminal::open();
    let mut child = terminal.start(&["--tui", "no-such-file.log"]);
    assert_eq!(child.exit_code(), Some(1));
    terminal.wait_for("cannot read no-such-file.log");
    assert!(!terminal.text().contains('\u{1b}'), "{:?}", terminal.text());

    let name = format!("veylog-tui-{}.log", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, b"[2026-10-24 10:00:00] local.ERROR: a\xff b\n").unwrap();
    let mut terminal = Terminal::open();
    let mut child = terminal.start(&["--tui", Path::to_str(&path).unwrap()]);
    terminal.wait_for("Shown: 1 / 1 group");
    terminal.press("q");
    assert_eq!(child.exit_code(), Some(0));
    std::fs::remove_file(&path).unwrap();
    let text = terminal.text();
    let (before, _) = text.split_once(ENTER_SCREEN).unwrap();
    assert!(before.contains("contains invalid UTF-8"), "{before:?}");
}

/// One end on a terminal is not enough.
#[test]
fn both_ends_must_be_a_terminal() {
    let terminal = Terminal::open();
    for (input, output) in [
        (Stdio::null(), terminal.stdio()),
        (terminal.stdio(), Stdio::null()),
    ] {
        let program = Command::new(env!("CARGO_BIN_EXE_veylog"))
            .args(["--lang", "en", "--tui", "ornekler/laravel.log"])
            .stdin(input)
            .stdout(output)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut child = Program(program);
        assert_eq!(child.exit_code(), Some(2));
        let mut error = String::new();
        let mut stderr = child.0.stderr.take().unwrap();
        stderr.read_to_string(&mut error).unwrap();
        assert!(error.contains("--tui needs a terminal"), "{error}");
    }
    assert!(terminal.text().is_empty(), "{:?}", terminal.text());
}
