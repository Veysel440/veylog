//! Exercise the Windows console backend with a real ConPTY.
#![cfg(windows)]

use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn windows_console_draws_and_quits() {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: 30,
            cols: 120,
            ..Default::default()
        })
        .unwrap();
    let mut reader = pair.master.try_clone_reader().unwrap();
    let mut input = pair.master.take_writer().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0; 4096];
        while let Ok(n @ 1..) = reader.read(&mut buf) {
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut cmd = CommandBuilder::new(env!("CARGO_BIN_EXE_veylog"));
    cmd.cwd(env!("CARGO_MANIFEST_DIR"));
    cmd.args(["--lang", "en", "--tui", "ornekler/laravel.log"]);
    let mut child = pair.slave.spawn_command(cmd).unwrap();
    drop(pair.slave);
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut screen = Vec::new();
    let mut sent = false;
    // ConPTY can encode blank cells as cursor-forward commands.
    let gaps = regex::Regex::new(r"\x1b\[[0-9]*C").unwrap();
    while Instant::now() < deadline {
        if let Ok(bytes) = rx.recv_timeout(Duration::from_millis(50)) {
            let start = screen.len().saturating_sub(3);
            screen.extend(bytes);
            // ConPTY may request the initial cursor position before starting the child.
            for query in screen[start..].windows(4) {
                if query == b"\x1b[6n" {
                    input.write_all(b"\x1b[1;1R").unwrap();
                }
            }
            if !sent
                && gaps
                    .replace_all(&String::from_utf8_lossy(&screen), " ")
                    .contains("24 / 24 groups")
            {
                input.write_all(b"q").unwrap();
                sent = true;
            }
        }
        if let Some(status) = child.try_wait().unwrap() {
            assert!(
                sent && status.success(),
                "{status:?}: {:?}",
                String::from_utf8_lossy(&screen)
            );
            return;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("ConPTY timed out: {:?}", String::from_utf8_lossy(&screen));
}
