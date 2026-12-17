//! `--tui --watch`: the interface over a growing log.
//!
//! This thread reads the log at every interval and computes its report (`izle::Izleyici`, the
//! same as for the text output); another one draws and listens to the keyboard, so neither a
//! long interval nor a slow report blocks the keys. Between them is a place for one report: a
//! newer one replaces a report that was not taken yet, so they never pile up.

use std::io;
use std::panic;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use ratatui::crossterm::event;

use super::state::App;
use super::{Input, show};
use crate::izle::{DosyaKaynagi, Goruntu, Izleyici};
use crate::komut_satiri::{Izleme, Secenekler};
use crate::{Hata, dosyayi_ac, duz_dosya_mi, lang};

/// How long the keyboard is waited for before looking for a new report: the longest delay of a
/// report that is ready. Keys are answered at once; nothing is drawn meanwhile.
const LOOK: Duration = Duration::from_millis(100);

/// Watches the file until the user quits. The first report is made before the terminal is
/// touched, like without `--watch`: errors and warnings up to then appear on the normal screen.
/// Later warnings are shown in the interface and printed after it closes.
pub fn watch(
    options: &Secenekler,
    watching: Izleme,
    path: &str,
    shown_path: &str,
) -> Result<(), Hata> {
    let mut source = open(&options.dosya)?;
    let file = Some(options.dosya.as_path());
    let mut watcher = Izleyici::new(options, watching, path, shown_path, file, None);
    let first = watcher
        .goruntu_adimi(&mut source, true, &|| true)?
        .expect("the first step always makes a report");
    print(&first.uyarilar);
    let printed = first.uyarilar.len();

    let language = lang::current();
    let latest = &Latest::default();
    let (shown, watched) = thread::scope(|scope| {
        // Each thread holds a sender the other one looks at: when either ends, also by a panic,
        // its sender is dropped and the other one stops
        let (reading, read_ended) = mpsc::channel::<()>();
        let (showing, show_ended) = mpsc::channel::<()>();
        let screen = scope.spawn(move || {
            let _showing = showing;
            // The language belongs to the thread
            lang::set(language);
            let mut app = App::watching(first, watching.aralik);
            show(&mut app, || next(latest, &read_ended))
        });
        let watched = produce(
            &mut watcher,
            &mut source,
            watching.aralik,
            latest,
            &show_ended,
        );
        drop(reading);
        (screen.join(), watched)
    });
    // The panic hook has already restored the terminal and printed the message
    let shown = shown.unwrap_or_else(|panic| panic::resume_unwind(panic));
    print(&watcher.uyarilar()[printed..]);
    watched?;
    shown.map_err(Hata::Arayuz)
}

/// The next input of the interface: a new report, a key, or the end of watching.
fn next(latest: &Latest, read_ended: &Receiver<()>) -> io::Result<Input> {
    loop {
        if let Some(report) = latest.take() {
            return Ok(Input::Update(Box::new(report)));
        }
        if !runs(read_ended) {
            return Ok(Input::End);
        }
        if event::poll(LOOK)? {
            return event::read().map(Input::Terminal);
        }
    }
}

/// Does the thread holding the sender still run?
fn runs(ended: &Receiver<()>) -> bool {
    matches!(ended.try_recv(), Err(TryRecvError::Empty))
}

/// Only a regular file can be watched here: it has no end and its samples are read again. This
/// is checked before opening too, because opening a pipe waits for its writer.
fn open(path: &Path) -> Result<DosyaKaynagi, Hata> {
    let kind = path.metadata().map_err(Hata::Okuma)?;
    if !kind.is_file() && !kind.is_dir() {
        return Err(Hata::ArayuzDuzDosyaIzler);
    }
    // A directory gets its own message here
    let file = dosyayi_ac(path).map_err(Hata::Okuma)?;
    if !duz_dosya_mi(&file) {
        return Err(Hata::ArayuzDuzDosyaIzler);
    }
    Ok(DosyaKaynagi::new(path, file))
}

fn print(warnings: &[String]) {
    for warning in warnings {
        eprintln!("{warning}");
    }
}

/// The newest report that was not shown yet.
#[derive(Default)]
struct Latest(Mutex<Option<Goruntu>>);

impl Latest {
    fn put(&self, report: Goruntu) {
        let mut place = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let old = place.replace(report);
        // Freeing a large report takes time: not while the other thread waits
        drop(place);
        drop(old);
    }

    fn take(&self) -> Option<Goruntu> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Looks at the file at every interval until the interface is closed; a long reading is left in
/// the middle then. Ends by itself only with an error.
fn produce(
    watcher: &mut Izleyici<'_>,
    source: &mut DosyaKaynagi,
    interval: Duration,
    latest: &Latest,
    show_ended: &Receiver<()>,
) -> Result<(), Hata> {
    while let Err(RecvTimeoutError::Timeout) = show_ended.recv_timeout(interval) {
        if let Some(report) = watcher.goruntu_adimi(source, false, &|| runs(show_ended))? {
            latest.put(report);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rapor::{Ozet, RaporAyarlari};
    use std::time::Instant;

    fn report(records: usize) -> Goruntu {
        let log = "[2026-10-24 10:00:00] local.ERROR: a\n".repeat(records);
        Goruntu {
            ozet: Ozet::metinden("a.log", &log, &RaporAyarlari::default()).unwrap(),
            donduruldu: false,
            uyarilar: Vec::new(),
        }
    }

    #[test]
    fn only_the_newest_report_waits() {
        let latest = Latest::default();
        let (reading, read_ended) = mpsc::channel();
        latest.put(report(1));
        latest.put(report(2));
        match next(&latest, &read_ended).unwrap() {
            Input::Update(report) => assert_eq!(report.ozet.kayit_sayisi, 2),
            _ => panic!("a report was ready"),
        }
        assert!(latest.take().is_none());
        // Watching ended: after the last report, without waiting for a key
        latest.put(report(3));
        drop(reading);
        assert!(matches!(next(&latest, &read_ended), Ok(Input::Update(_))));
        assert!(matches!(next(&latest, &read_ended), Ok(Input::End)));
    }

    #[test]
    fn closing_the_interface_ends_a_long_interval() {
        let options = match crate::komut_satiri::ayristir(
            ["--tui", "--watch", "ornekler/laravel.log"].map(Into::into),
        ) {
            Ok(crate::komut_satiri::Komut::Ozet(options)) => *options,
            other => panic!("{other:?}"),
        };
        let mut source = open(&options.dosya).ok().unwrap();
        let mut watcher = Izleyici::new(&options, options.izleme.unwrap(), "a", "a", None, None);
        let (showing, show_ended) = mpsc::channel::<()>();
        let start = Instant::now();
        thread::scope(|scope| {
            scope.spawn(move || {
                thread::sleep(Duration::from_millis(50));
                drop(showing);
            });
            let hour = Duration::from_secs(3_600);
            let result = produce(
                &mut watcher,
                &mut source,
                hour,
                &Latest::default(),
                &show_ended,
            );
            assert!(result.is_ok());
        });
        assert!(start.elapsed() < Duration::from_secs(30));
    }

    #[test]
    fn a_directory_and_a_missing_file_cannot_be_watched() {
        for (path, kind) in [
            ("src", io::ErrorKind::IsADirectory),
            ("no-such-file.log", io::ErrorKind::NotFound),
        ] {
            match open(Path::new(path)) {
                Err(Hata::Okuma(error)) => assert_eq!(error.kind(), kind, "{path}"),
                _ => panic!("{path}"),
            }
        }
    }
}
