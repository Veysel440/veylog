# veylog

[![CI](https://github.com/Veysel440/veylog/actions/workflows/ci.yml/badge.svg)](https://github.com/Veysel440/veylog/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Veysel440/veylog)](https://github.com/Veysel440/veylog/releases/latest)
[![crates.io](https://img.shields.io/crates/v/veylog.svg)](https://crates.io/crates/veylog)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**A fast command-line tool that turns Laravel log files into a readable summary of recurring
errors.** Written in Rust and shipped as a single binary: nothing to add to your project, no
PHP required.

[Installation](#installation) · [Usage](#usage) · [Examples](#examples) ·
[How it works](#how-it-works) · [Performance](#performance) · [Limitations](#limitations) ·
[Documentation](#documentation) · [Türkçe](README.tr.md)

`storage/logs/laravel.log` quickly grows to thousands of lines: the same error repeats
hundreds of times, stack traces inflate the line count, and the record that really matters
gets lost in the noise. veylog reads the file and answers these questions:

- Which errors keep recurring, how often, and at what level?
- Where in the code do they come from?
- When did they start, and what changed after the last deploy?
- Which error suddenly spiked, and which one was never seen before?

```text
$ veylog ornekler/laravel.log
ornekler/laravel.log: 205 lines
  Records       : 59
  Continuations : 143
  Orphan lines  : 3
  Time range    : 2026-10-24 08:59:58 → 2026-10-24 18:31:07

Levels:
  CRITICAL     2
  ERROR       16
  WARNING      6
  NOTICE       1
  INFO        31
  DEBUG        3

Patterns: 45 distinct messages → 27 after masking → 23 Drain patterns (threshold 0.7) → 24 groups by fingerprint
  count  level      first     last      pattern
      2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<NUM>]
                                        sample: Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]
                                        location: app/Http/Middleware/HizSiniri.php:22, handle() (RedisException)
      6  ERROR      16:10:02  16:16:02  cURL error <NUM>: Operation timed out after <NUM> milliseconds with <NUM> bytes…
                                        sample: cURL error 28: Operation timed out after 10001 milliseconds with 0 byte…
                                        users: 5
                                        location: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                        previous exception: ConnectException (CurlFactory.php:275)
      4  ERROR      15:02:11  16:58:12  Undefined array key "kargo_ucreti"
                                        users: 4
                                        location: app/Services/SepetHesaplayici.php:88, toplam() (ErrorException)
      3  ERROR      09:14:20  17:55:03  SQLSTATE[<NUM>]: Integrity constraint violation: <NUM> Duplicate entry '<EMAIL>…
                                        sample: SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry '…
                                        values: Ayşe ×1, Mehmet ×1, Zeynep ×1
                                        location: app/Http/Controllers/KayitController.php:38, store() (UniqueConstraintViolationException)
      1  ERROR      09:47:12  09:47:12  Attempt to read property "ad" on null
                                        location: app/Http/Controllers/KategoriController.php:54, goster() (ErrorException)
      1  ERROR      11:30:44  11:30:44  App\Jobs\FaturaGonder has been attempted too many times.
                                        location: not found in application code (MaxAttemptsExceededException)
      1  ERROR      13:18:20  13:18:20  Attempt to read property "ad" on null
                                        location: app/Http/Controllers/UrunController.php:72, goster() (ErrorException)
      3  WARNING    16:10:03  16:12:41  Ödeme sağlayıcısı yanıt vermedi, sipariş <NUM> için yeniden denenecek (deneme <…
                                        sample: Ödeme sağlayıcısı yanıt vermedi, sipariş 1047 için yeniden denenecek (d…
      1  WARNING    09:33:05  09:33:05  Yavaş sorgu (<NUM> ms): select * from `siparisler` where `kullanici_id` = <NUM>…
                                        sample: Yavaş sorgu (1532 ms): select * from `siparisler` where `kullanici_id` …
      1  WARNING    10:58:51  10:58:51  Yavaş sorgu (<NUM> ms): select * from `urunler` where `kategori_id` = <NUM> and…
                                        sample: Yavaş sorgu (2210 ms): select * from `urunler` where `kategori_id` = 12…
  … 14 more rows; use --all to see them all
```

The table tells the story of one day in the sample log: an undefined `kargo_ucreti` (shipping
fee) key that starts two minutes after the 15:00 deploy, payment timeouts between 16:10 and
16:16, and a Redis outage at 17:05. `Attempt to read property "ad" on null` appears on two
rows: the message is the same, but one error comes from the category page and the other from
the product page.

The sample logs come from a fictional Turkish online shop, so the log messages themselves are
in Turkish; the report around them is in English.

## Features

### Grouping

- **Patterns, not lines.** Variable parts of messages are masked (`<NUM>`, `<IP>`, `<PATH>`,
  …) and messages are clustered into patterns with the
  [Drain](https://jiemingzhu.github.io/pub/pjhe_icws2017.pdf) algorithm: the 59 records above
  fit into 24 rows.
- **Categorical positions.** Code-like values (class names, constants, event names, quoted
  keys) are told apart from ordinary words by their shape. `Job completed:
  App\Jobs\SendInvoice` and `Job completed: App\Jobs\SendEmail` merge into one pattern without
  waiting for a hundred different jobs, while `Payment received` and `Payment declined` stay
  apart. The most frequent values of every `<*>` position are listed with their counts.
- **Where the error happened.** The exception class, the first frame in application code and
  the function enclosing it are extracted from the stack trace. Vendor code, entry points and
  the middleware `$next($request)` frame are skipped; Blade errors point at the template
  itself. The same message from different places in the code, HTTP errors with different status
  codes and failures of different queue jobs have rows of their own.
- **Why it happened.** `Log::error('Order failed', ['exception' => $e])` only says what failed. The
  text of the exception is listed below the row, masked like messages, with a count when there are
  several: `exception: Card limit exceeded ×3`. A text that the message already contains is not
  repeated.
- **What it wraps.** Laravel writes the exceptions that an exception was made from into the same record. They
  are shown from the nearest to the deepest: `previous exception: QueryException (Connection.php:825) ←
  PDOException (Connector.php:66)`. The link is the log's own, nothing is guessed, and the grouping stays the same.
- **Who it happens to.** `users: 90` below a row is the number of different users in its records: 300 errors can
  be one user in a loop or 300 users. Laravel writes `userId` with every exception, so there is nothing to set
  up; `--sort users` puts the errors that reach the most users first. The numbers of the users are not shown.
- **Stable across deploys.** Errors are identified by function, not by line number: when a
  deploy adds lines at the top of a file, the same error stays the same. Closures are told apart
  by the function that defines them (`{closure:store()}`), and the project root is stripped from
  paths, so zero-downtime deployments (Forge, Envoyer) with a new release directory each time
  still produce a single row.
- **Rare errors survive a flood.** A few critical errors among hundreds of thousands of other
  messages keep their own rows: in a flood of 200,000 INFO records, 9,998 of 10,000 different
  critical errors, each logged twice, did ([measurements](docs/DOGRULUK-RAPORU.md), in Turkish;
  [what is still lost](#limitations)).

### Time

- **Before and after a deploy.** `--compare 15:00` splits the log in two and lists the
  patterns that are new, gone, or significantly more or less frequent afterwards. Each one says
  whether its evidence is strong, or weak because the same could be seen with nothing changed.
  If you do not know when the deploy was, `--compare release` finds it in the stack traces.
- **Spikes.** `--spikes 5` counts each pattern's WARNING and above records in five-minute
  slices and finds the moments when it jumps above its usual level. The usual level is the
  median and the spread is the MAD, so the burst being searched for cannot distort its own
  baseline. Each spike is marked strong or weak, with the reason. Problems that rise slowly or go on
  for hours without a single slice standing out are found as well.
- **Periodic errors.** `--periodic` finds the errors that come at the same minute of every hour,
  every night at 03:00 or every 90 seconds, and writes when: `every day, 03:00; 7 of 7 times`. What to look
  at is the job that runs then, not what the users did.
- **Errors never seen before.** `--memory <file>` remembers the error groups of earlier runs and
  lists the ones seen for the first time; `--fail-on first-seen` makes a CI step stop on them.
- **Known and fixed errors.** `--known` and `--fixed` move an error you have decided about to the end of
  the table; a fixed one that is seen again is reported as come back, and one that is not says whether its
  silence proves anything yet.
- **Live watching.** `--watch` prints the report, then keeps reading new records and redraws it
  as they arrive; with `--last 1h` it always shows the last hour. Rotated logs are picked up from
  the start, and a `tail -f` stream can be watched too.

### Privacy and safety

- **Secrets are masked by default.** Passwords, tokens and keys of known shapes become `<SECRET>`
  in every format, samples included. `--mask 'ORDER=SP-[0-9]+'` adds your own rules.
- **A secret named once is hidden everywhere.** If the log says `password=` before a value in one record,
  the same value is hidden in its other records too, where nothing tells that it is a secret
  ([example](#a-secret-that-the-log-names-only-once)).
- **Your own secrets.** `--secrets-file .env` hides the passwords and keys of that file wherever they
  are in the log, also a password that looks like an ordinary word
  ([example](#the-secrets-of-your-env-file)). The file is only read if you name it.
- **A report to share.** `--safe` works the other way round: only words on a list inside the
  program are written, everything else in a message becomes `<*>`
  ([example](#a-report-to-share)).
- **Untrusted input.** Control and invisible characters in log messages never reach the terminal
  as they are: whoever can write to the log cannot change how the report looks. The memory kept
  for messages is limited, and the known ways to slow veylog down with a crafted log are closed.
- **Local.** veylog opens no network connection, and neither does the HTML report.

### Input and output

- **Built for real-world logs.** Laravel's text format and Monolog's JSON lines (even mixed in
  one file), ISO 8601 timestamps, Windows paths (Herd, Laragon), standard input, damaged JSON
  lines and invalid UTF-8. The logs of nginx, Apache, PHP and PHP-FPM, syslog, and the text and JSON
  logs of Java, Python and other programs are read without any option; a different format can be given with `--pattern` and
  `--time-format`.
- **Container logs.** The files of Docker, Kubernetes and Podman and the output of `docker compose logs`,
  `docker service logs`, `aws logs tail` and `grep` are read as the logs inside them, also while watching. UTF-16
  files written by PowerShell are read too.
- **Compressed logs.** `.gz`, `.xz`, `.zst`, `.bz2`, `.lz4`, `.zip` and `.tar` files are read without
  extracting them to the disk, and without a library. Each file in a `.zip` or a `.tar.gz` counts as a log of
  its own; plain and compressed files can be mixed.
- **Several files, one report.** `veylog "laravel-*.log"` reads daily logs in the order of their
  records. Each row says which files it comes from: `log: web2/laravel.log ×5` is an error of one server.
- **Large logs.** A synthetic log of 100 GB is summarized in 6.5 to 9.5 minutes on four cores, depending on
  the processor, with 110 MB of memory ([performance](#performance)).
- **Four output formats.** A table for the terminal, JSON for scripts and CI steps, Markdown
  for GitHub issues and pull requests, and an [HTML report](#html-report) in one file with search,
  filters and a timeline.
- **Interactive interface.** `--tui` lets you browse the report with the keyboard: search, change
  the order, open the details of an error; with `--watch` the screen follows the log
  ([keys and limits](#interactive-interface)).
- **What the log leaves out.** `--quality` lists the information missing from the log and what it costs the report: errors
  without an exception, a location or a user, too few records to measure the traffic. It also estimates how many errors
  the log has not shown yet ([example](#what-the-log-leaves-out)).
- **Two languages.** The help, the report and every message are available in English (the
  default) and Turkish (`--lang tr`). JSON output is identical in both.
- **Two dependencies.** [regex](https://crates.io/crates/regex), and
  [Ratatui](https://ratatui.rs) with its Crossterm backend for `--tui`. The JSON reader and
  writer, Drain, the statistics and the argument parser are hand-written and tested against
  reference implementations (serde_json, SciPy, NumPy, Drain3).

## Installation

> The latest release is **0.3.0**. This page describes the `main` branch, which has more:
> `--tui`, `--format html`, `--fail-on`, `--memory`, `--mask`, `--safe`, several files in one
> report and most of the numbers under [performance](#performance). Until the next release,
> [install it from the repository](#with-cargo); [CHANGELOG.md](CHANGELOG.md) lists what is new.

### Prebuilt binaries

The [Releases](https://github.com/Veysel440/veylog/releases/latest) page has binaries for
Linux, macOS and Windows; no Rust toolchain is needed.

| Platform | File |
|---|---|
| Linux (x86_64, static; runs on any distribution) | `veylog-x86_64-unknown-linux-musl.tar.gz` |
| macOS (Apple Silicon) | `veylog-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `veylog-x86_64-apple-darwin.tar.gz` |
| Windows (x86_64) | `veylog-x86_64-pc-windows-msvc.zip` |

Every archive is published with its SHA-256 checksum (`.sha256`). To download, verify and
install on Linux (including WSL):

```bash
curl -LO https://github.com/Veysel440/veylog/releases/latest/download/veylog-x86_64-unknown-linux-musl.tar.gz
curl -LO https://github.com/Veysel440/veylog/releases/latest/download/veylog-x86_64-unknown-linux-musl.sha256
sha256sum -c veylog-x86_64-unknown-linux-musl.sha256
tar -xzf veylog-x86_64-unknown-linux-musl.tar.gz
sudo mv veylog /usr/local/bin/
veylog --version
```

On macOS, change the target in the file names and verify the checksum with
`shasum -a 256 -c`. If the archive was downloaded with a browser, macOS may block the first
run: `xattr -d com.apple.quarantine veylog`.

On Windows (PowerShell):

```powershell
Invoke-WebRequest https://github.com/Veysel440/veylog/releases/latest/download/veylog-x86_64-pc-windows-msvc.zip -OutFile veylog.zip
Expand-Archive veylog.zip -DestinationPath veylog
.\veylog\veylog.exe --version
```

`veylog.exe` runs on its own; no Visual C++ runtime or other installation is needed. Add the
`veylog` folder to your `PATH` to run it from anywhere.

Windows PowerShell 5.1, the version that ships with Windows, re-encodes output that is
redirected to a file or another program (`> report.md`, `| jq`) and garbles non-ASCII
characters. PowerShell 7.4 and later (`winget install Microsoft.PowerShell`) pass the bytes
through unchanged. On 5.1, redirect through `cmd`:

```powershell
cmd /c "veylog --format markdown storage\logs\laravel.log > report.md"
cmd /c "veylog --format html storage\logs\laravel.log > report.html"
```

### With Cargo

With [Rust](https://rustup.rs) 1.88 or later, install from
[crates.io](https://crates.io/crates/veylog):

```bash
cargo install veylog --locked
```

The binary is installed into `~/.cargo/bin`, which rustup adds to your `PATH`. For the latest
unreleased changes: `cargo install --git https://github.com/Veysel440/veylog --locked`

### From source

```bash
git clone https://github.com/Veysel440/veylog.git
cd veylog
cargo build --release
./target/release/veylog ornekler/laravel.log
```

## Usage

```text
veylog [OPTIONS] <log-file>...
```

| Option | Description | Default |
|---|---|---|
| `-e`, `--threshold <num>` | Drain similarity threshold, between 0 and 1. The higher it is, the less patterns merge. | 0.7 |
| `--location <kind>` | What identifies where an error happened: `method` (file and function; an error keeps its identity when line numbers shift) or `line` (file and line, as in 0.1). | `method` |
| `-n`, `--top <num>` | Number of rows in the table. | 10 |
| `--all` | Show the whole table. | |
| `-s`, `--sort <key>` | Order of the table: `severity`, `count`, `newest` or `users`. | `severity` |
| `-b`, `--format <name>` | Output format: `text`, `json`, `markdown` or `html`. | `text` |
| `-k`, `--compare <time>` | Split the log at this moment and compare the two halves. Time: `15:00`, `15:00:30`, `2026-10-24` or `"2026-10-24 15:00"`. `release`: where the log goes over to a new release (`releases/41/` → `releases/42/`). | |
| `-a`, `--spikes <minutes>` | Split the log into slices of this length and find the moments when a pattern's WARNING and above records jump above their usual level (1–1440). | |
| `--periodic` | Find the errors that repeat on a schedule, as those of a scheduled job do: patterns whose WARNING and above records come at the same times (every hour, :07; every day, 03:02; every 5 minutes) or at a fixed interval. Needs at least 3 repeats. | |
| `--quality` | Show what the log does not say, and so what the report cannot: errors without an exception, a location or a user, lines that belong to no record, traffic that cannot be measured. Also estimates how many errors the log has not shown yet. | |
| `--level <level>` | Only records at this level and above: `debug`, `info`, `notice`, `warning`, `error`, `critical`, `alert`, `emergency`. | |
| `--since <time>` | Only records from this moment on (inclusive). Times are written as for `--compare`. | |
| `--until <time>` | Only records before this moment (exclusive). | |
| `--last <duration>` | Only the end of the log: from this long before the newest record. Duration: `30m`, `2h`, `1d`, `1h30m`. | |
| `--timezone <zone>` | Show times in this time zone: `+03:00`, `-05:30`, `Z` (UTC). Records that carry a time zone are converted to it. | first zone in the log |
| `--pattern <pattern>` | Format of a line that starts a record: a Monolog format string (`"%datetime% [%level_name%] %message% %context%"`) or a regular expression with named groups. | Laravel's format |
| `--mask <NAME=REGEX>` | Also replace what this regular expression matches with `<NAME>`, so that messages differing only there form one pattern. With a group only the group is replaced. Can be repeated. | |
| `--secrets-file <file>` | Hide the passwords, keys and tokens of this `.env` file wherever they are in the log, also encoded as in a URL or in JSON. Values shorter than 8 characters and ordinary words are not taken; the names of their settings are written to standard error, never a value. Can be repeated. | |
| `--write-unshown <file>` | Also write the masked messages of the records of `ERROR` or above that have no row of their own to this file, tab-separated, one message per line. The file must not exist yet. Cannot be combined with `--watch` or `--tui`. | |
| `--safe` | A report to share: only the words on the program's own list are written from the log, everything else becomes `<*>`; files and the application's classes are numbered. Cannot be combined with `--memory`, `--watch` or `--tui`. | |
| `--time-format <format>` | Format of the timestamp, as a PHP `date()` string: `"d.m.Y H:i:s"`, `"d/M/Y:H:i:s O"`, `"U"`. | `2026-10-24 14:03:11` or ISO 8601 |
| `--watch` | Watch the log live: read it to the end, print the report, redraw as new records arrive. Text format only; cannot be combined with `--compare`. | |
| `--fail-on <conditions>` | Exit with code `3` after writing the report if any of these comma-separated conditions holds: a level (`error`: any record at that level or above), `new`, `increased` (need `--compare`), `spike` (needs `--spikes`) or `first-seen`, `came-back` (need `--memory`). Cannot be combined with `--watch`. | |
| `--memory <file>` | Compare the report with the errors saved in this file, list the groups seen for the first time, then add this report to the file. The first run creates it. Cannot be combined with `--watch` or `--tui`. | |
| `--memory-read-only` | With `--memory`: compare with the file but do not change it. | |
| `--known <text>` | With `--memory`: mark the group that has this text in its pattern or location as known. Later reports show it at the end of the table. Can be repeated. | |
| `--fixed <text>` | With `--memory`: mark the group as fixed. It goes to the end too, and is listed as come back if it is seen after what is now the end of the log. Can be repeated. | |
| `--unmark <text>` | With `--memory`: remove the mark of the group. Can be repeated. | |
| `--interval <duration>` | In watch mode, check the input this often and redraw at most this often. Durations as for `--last`, plus `ms` (`500ms`); between 100 ms and 1 h. | `2s` |
| `--tui` | Browse the report with the keyboard instead of printing it. Shows every pattern unless `--top` is given. Needs a terminal; cannot be combined with `-`, `--format json`, `markdown` or `html`, `--fail-on`, `--compare`, `--spikes`, `--periodic`, `--quality` or `--memory`. With `--watch` the screen follows a regular file. | |
| `--lang <language>` | Interface language: `en` or `tr`. Also set by the `VEYLOG_LANG` environment variable (or its Turkish name, `VEYLOG_DIL`). | `en` |
| `-h`, `--help` | Show the help. | |
| `-V`, `--version` | Show the version. | |

```bash
# Default settings
veylog storage/logs/laravel.log

# Most recently appeared problems first, the whole table
veylog --sort newest --all storage/logs/laravel.log

# Before and after the 15:00 deploy: new, gone and increased errors
veylog --compare 15:00 storage/logs/laravel.log

# Errors on different lines of the same function, on separate rows
veylog --location line storage/logs/laravel.log

# Errors that jump above their usual level in five-minute slices
veylog --spikes 5 storage/logs/laravel.log

# Errors that come at the same time every hour or every night
veylog --periodic storage/logs/laravel.log

# What should this application log to get a better report?
veylog --quality storage/logs/laravel.log

# Errors from the last two hours; or only yesterday between 14:00 and 16:00
veylog --level error --last 2h storage/logs/laravel.log
veylog --since "2026-10-23 14:00" --until "2026-10-23 16:00" storage/logs/laravel.log

# A log written in UTC, shown in UTC+3
veylog --timezone +03:00 storage/logs/laravel.log

# A log whose format was changed in config/logging.php: Monolog's format and date strings
veylog --pattern '%datetime% [%level_name%] %message% %context%' --time-format 'd.m.Y H:i:s' storage/logs/laravel.log

# Daily logs of October in one report; quotes let veylog expand the pattern itself
veylog "storage/logs/laravel-2026-10-*.log"

# Order numbers such as SP-1042 are this application's own: make them a placeholder too
veylog --mask 'ORDER=SP-[0-9]+' storage/logs/laravel.log

# The passwords and keys in this file are hidden wherever they are in the log
veylog --secrets-file .env storage/logs/laravel.log

# The masked messages of the severe errors that the table could not show on their own
veylog --write-unshown unshown.txt storage/logs/laravel.log

# A report for somebody outside: no names, values, files or classes of the application
veylog --safe --format html storage/logs/laravel.log > report.html

# Which errors were never seen before? The file remembers them between runs
veylog --memory veylog-memory.json storage/logs/laravel.log

# The log of a container, from its file or from Docker
sudo sh -c 'veylog /var/lib/docker/containers/*/*-json.log'
docker compose logs --no-color app | veylog -

# Compressed logs (.gz, .xz, .zst, .bz2, .lz4) and archives of logs (.zip, .tar.gz...) are read as they are
veylog storage/logs/laravel-2026-10-24.log.gz
veylog logs-of-december.zip

# A log on a server: - reads standard input
ssh server 'cat /var/www/shop/storage/logs/laravel.log' | veylog -

# Watch a log live: check every 2 seconds, show the last hour; quit with Ctrl+C
veylog --watch --last 1h storage/logs/laravel.log
ssh server 'tail -f /var/www/shop/storage/logs/laravel.log' | veylog --watch --spikes 1 -

# Browse the report with the keyboard, most frequent errors first
veylog --tui --level error --sort count storage/logs/laravel.log

# The same, following the log: Space pauses the screen
veylog --tui --watch --interval 2s --last 1h storage/logs/laravel.log

# From WSL, the log of a Herd project on Windows
veylog /mnt/c/Users/you/Herd/shop/storage/logs/laravel.log
```

Options can come before or after the file name. A value follows a space or `=`, and short
options also take it attached (`--threshold 0.8`, `--threshold=0.8`, `-n20`, `-n=20`). The
decimal separator can be a dot or a comma, and values are case-insensitive (`--format JSON`).
For a typo, the closest option is suggested:

```text
$ veylog --treshold 0.8 laravel.log
veylog: unknown option: --treshold (did you mean --threshold?)
Usage: veylog [OPTIONS] <log-file>...
For details: veylog --help
```

### Interface language

The interface is in English. `--lang tr` switches the help, the report and every message to
Turkish for one run; the `VEYLOG_LANG` environment variable makes the choice permanent
(`VEYLOG_DIL`, its Turkish name, works too; if both are set, `VEYLOG_LANG` wins):

```bash
# Linux and macOS: add the line to ~/.bashrc or ~/.zshrc to keep it
export VEYLOG_LANG=tr
```

```powershell
# Windows: applies to terminals opened afterwards
setx VEYLOG_LANG tr
```

Placeholders follow the interface language (`<NUM>`, `<PATH>`, `<EMAIL>`, `<TIME>` in English;
`<SAYI>`, `<YOL>`, `<EPOSTA>`, `<ZAMAN>` in Turkish); JSON output is the same in both
languages, with English field names and placeholders. Every option and every value also has a
Turkish name, accepted in either language. The detailed documentation is in Turkish and uses
these names:

| English | Turkish | English | Turkish |
|---|---|---|---|
| `--threshold` | `--esik` | `--since` | `--baslangic` |
| `--location method`, `line` | `--konum metot`, `satir` | `--until` | `--bitis` |
| `--top` | `--ilk` | `--last 2h` | `--son 2sa` |
| `--all` | `--hepsi` | `--timezone` | `--saat-dilimi` |
| `--sort severity`, `count`, `newest`, `users` | `--siralama onem`, `adet`, `yeni`, `kullanici` | `--pattern` | `--desen` |
| `--format text` | `--bicim metin` | `--time-format` | `--zaman-bicimi` |
| `--compare` | `--karsilastir` | `--watch` | `--izle` |
| `--spikes` | `--ani-artis` | `--interval` | `--aralik` |
| `--level` | `--seviye` | `--lang` | `--dil` |
| `--fail-on new`, `increased`, `spike`, `first-seen`, `came-back` | `--hata-ver yeni`, `artan`, `ani-artis`, `ilk-kez`, `geri-geldi` | `--tui` | `--arayuz` |
| `--memory` | `--hafiza` | `--memory-read-only` | `--hafiza-salt-okunur` |
| `--known` | `--biliniyor` | `--fixed` | `--duzeltildi` |
| `--unmark` | `--isareti-kaldir` | `--periodic` | `--duzenli` |
| `--mask` | `--maskele` | `--safe` | `--guvenli` |
| `--quality` | `--kalite` | `--secrets-file` | `--gizli-dosya` |
| `--write-unshown` | `--ayri-yaz` | | |

### Filters

Filters (`--level`, `--since`, `--until`, `--last`) build the report from matching records
only: patterns, levels, the time range, the comparison, spikes and schedules all come from them. Line and
record counts still describe the whole file; the number of matching records appears on the
`Filter` line. A bound given as a time of day only (`--since 15:00`) applies to the log's last
day, as with `--compare`. `--last` and time-only bounds need to know where the log ends, so
the log is scanned once beforehand; standard input arriving through a pipe is copied to a
temporary file meanwhile. Records outside the filter are neither masked nor clustered, so a
filtered report is faster: with version 0.3.0 the last two hours of a 500 MB log took 1.8
seconds, the whole log 3.8.

### Interactive interface

`--tui` reads the log once, then lets you browse the report instead of printing it. Here the
same message comes from two places; a search finds both, and the details tell them apart:

```text
 VEYLOG  ornekler/laravel.log                                STATIC  Sort: severity
 File: 59 records  Shown: 2 / 24 groups  Search: null  Last record: 18:31:07
━[Patterns]━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
    Count  Level      Last      08:59   18:31  Pattern
▌       1  ERROR      09:47:12  ·●···········  Attempt to read property "ad" on null
▌ >     1  ERROR      13:18:20  ·····●·······  Attempt to read property "ad" on null



─ Details ──────────────────────────────────────────────────────────────────────────
 Records    1
 Level      ERROR
 Exception  ErrorException
 File       app/Http/Controllers/UrunController.php:72
 Function   App\Http\Controllers\UrunController->goster
 First      2026-10-24 13:18:20
 Last       2026-10-24 13:18:20
 Pattern    Attempt to read property "ad" on null                                  ↓
────────────────────────────────────────────────────────────────────────────────────
 ↑↓ Select  Enter Details  / Search  s Sort  Esc Clear search  ? Help  q Quit
```

| Key | What it does |
|---|---|
| `↑` `↓` or `k` `j` | Select a row; scroll in the details |
| `PgUp` `PgDn`, `Home` `End` | Go a page, or to the first or last row |
| `/` | Search as you type. Plain text, case-insensitive; `Enter` applies it, `Esc` cancels it |
| `Enter` | Go to the details: beside the list from 110 columns on, below it from 60×20 on, otherwise on the whole screen |
| `Tab` | Switch between the list and the details when both are on the screen |
| `o` | In the details: show or hide the unmasked sample and the values of the variables |
| `s` | Change the order: severity, count, newest, users |
| `Esc` | Back to the list, or clear the applied search |
| `Space` | With `--watch`: pause or resume the screen |
| `?` | Keyboard help |
| `q`, `Ctrl+C` | Quit. While typing a search `q` is a letter; `Ctrl+C` always quits |

Every row starts with an edge, in a color where the group is at WARNING or above. Its track goes from the first record of the
group to the last (`●`: one moment), under the hours at both ends of the scale;
it does not show how the records are spread between them. A narrow terminal has neither.

The panel the keys act on has its name in brackets under a heavy line (`━[Details]━`); the selected
row keeps its `>` in both panels. Colors only repeat what the text says, and your terminal's own
background and palette are kept. Both interfaces follow the
[design catalogue](docs/tasarim-katalogu.md) (in Turkish).

Filters, `--sort`, `--location` and the other report options work as usual. Every pattern is
listed, not only the first 10; with `--top N` only the first N rows of the current order are
shown and searched. The header keeps three counts apart: the records of the file, the records
that pass the filter, and the groups left by the search.

Sample messages are not masked and may contain personal or secret data. They are hidden at
first, hidden again whenever you leave the row, and never searched. Patterns are masked but not
fully anonymous: a value veylog does not recognize as a variable stays in them.

Without `--watch` the interface is static (the header says `STATIC`). With `--watch` it says
`LIVE` and follows the log by the rules of [live watching](#live-watching): only new bytes are
read, rotated logs are picked up, `--last 1h` is a sliding window. Keys do not wait for
`--interval`. `Space` stops only the screen (`PAUSED +12`: 12 records were read since); resuming
shows the newest report. The selected row stays selected while counts and order change. If it
disappears, because it left the time window or its pattern became more general, the row that took
its place is selected and its details and sample are closed.

The interface does not show `--compare`, `--spikes`, `--periodic`, `--quality`, full stack traces or charts. It
reads a file, not standard input, and follows only a regular file. Warnings about the log can be read
on the normal screen after it closes; while watching, a new one also appears above the keys.

### Live watching

`--watch` follows a log live: it reads the log to the end, prints the report, then keeps
reading what is appended and redraws the report as new records arrive. In a terminal the
screen is cleared before each redraw; when the output goes to a file or a pipe, redraws follow
one another, separated by a divider line. The input is never re-read: each redraw processes
only the bytes appended since the previous one, and the report is regenerated from the
in-memory store. The first line of the report shows how many records have been read and the
time of the newest one.

In watch mode, time filters are a sliding window: `--last 1h` is applied at every redraw
relative to the newest record so far, so the report always shows the last hour. A rotated log
(logrotate, `copytruncate`) is read from the start, and earlier records stay in the report.
Standard input (`tail -f ... | veylog --watch -`) prints the final report and exits when the
input ends; a file is watched until Ctrl+C. Because a stack trace can arrive in several writes,
the last record read is committed when the next record header arrives or when the input stays
quiet for one interval (`--interval`, 2 seconds by default)
([details](docs/nasil-calisir.md#canlı-izleme), in Turkish).

### Time zones

When records carry a time zone (Monolog's ISO 8601 format and JSON lines:
`2026-10-24T14:03:11+03:00`), all times are converted to a single report time zone, so the log
of an application that crossed a daylight saving change, or whose time zone was changed, sorts
correctly. The report's zone is set with `--timezone`; by default it is the first zone written
in the log. The `Time zone` line of the report shows how many records were converted. Times
given to the filters and to `--compare` are in the same zone
([details](docs/nasil-calisir.md#saat-dilimleri), in Turkish).

### Log formats

Laravel's line format and Monolog's JSON lines are recognized automatically. `Log::error($e)`
does not put the exception in the context; it writes PHP's string form of the exception
(`RuntimeException: ... in /path:64` followed by `Stack trace:`). veylog reads the class, the
location and the message from that text too, so the same error logged with `report($e)` ends
up on the same row ([details](docs/nasil-calisir.md#php-istisna-metni), in Turkish). If the
application gives Monolog a different line format (`formatter_with` with `format` and
`dateFormat`), pass the same strings with `--pattern` and `--time-format`. Any other text log can be described with a regular expression with named groups:
`--pattern '(?P<time>\S+ \S+) (?P<level>\w+): (?P<message>.*)'`
([details](docs/nasil-calisir.md#log-biçimleri), in Turkish).

If no line of a file is recognized, veylog tries to work out the format from the lines themselves. If it can, the
warning contains options that it has tried on those lines ([ornekler/depo.log](ornekler/depo.log)):

```text
$ veylog ornekler/depo.log > report.txt
Warning: ornekler/depo.log has no records in a known format. These options read it (11 records in the 13 lines tried):
  --pattern "%datetime% | %level_name%%extra%| %message%" --time-format "j.n.Y H:i:s,v"
```

You pass the options yourself, they are never applied on their own: with the day and the month swapped, every date would
be wrong without a sign ([details](docs/nasil-calisir.md#biçimi-bilinmeyen-loglar), in Turkish).

The logs around the application need no option either
([details](docs/nasil-calisir.md#laravelin-yazmadığı-loglar), in Turkish):

| Log | What is read |
|---|---|
| nginx and Apache access logs (`combined`, `common`) | The message is the method and the path without the query: `GET /orders/<NUM>`. The level comes from the status: 5xx is ERROR, 4xx WARNING, the rest INFO. Errors have a row for each status (`response: HTTP 500`). Past a hundred different addresses the rows are routes: `GET /product/<*>`. Client addresses, users and referrers are not read. |
| Other servers and proxies: IIS (W3C), Caddy, Traefik and nginx as JSON, HAProxy (`httplog`), Squid, AWS load balancers, and the development servers of PHP (`php -S`, `artisan serve`), Django, Flask and `http.server` | The same: `GET /orders/<NUM>` and the level of the status. The fields of IIS may be chosen; the path and the status with its two sub-codes (`500 0 0`) must be among them. |
| nginx error log | The time, the level and the message up to `, client: ` |
| PHP and PHP-FPM error logs, Apache error log | The kind of the error and its message: `Warning: Undefined variable $a in <PATH> on line <NUM>`. Fatal and parse errors are CRITICAL, deprecations NOTICE. What the application writes with `error_log()` is INFO unless it starts with a level. Clients and referrers are not read. |
| Text logs with a time and a level: Java (Logback, Log4j, Spring Boot, Tomcat), Python (`logging`, Gunicorn, Celery, loguru), .NET (Serilog, the console logger), Go (zap, slog, `log`), Ruby (`Logger`, Rails), Rust (`tracing`, `env_logger`), PostgreSQL, MySQL, MariaDB, Redis, ClickHouse, SQL Server, Kafka, RabbitMQ, Elasticsearch, Supervisor, PM2 (`--time`), AWS Lambda, cloud-init... | The level, the name of the module and the message: `shop.payment: connection lost`. Java's `java.util.logging`, which writes a record on two lines, is read too. The class of the exception and its place in the application come from the stack trace (Java, Python, .NET, Node.js, Ruby, Go). Only fields like `[main]`, a number or ` - name - ` may stand between the time and the level, and the session that PostgreSQL writes there (`[812] shop@shop ERROR:`). Lines without a level, such as stack traces, belong to the record before them. |
| The same logs with a time of day only: Logback's default (`10:00:01.123 [main] ERROR ...`), Serilog's console (`[10:00:01 ERR] ...`) | The dates are counted back from when the file was last changed; a note on standard error says so. A silence longer than 23 hours cannot be seen in such a log. |
| `key=value` lines, logfmt (logrus, slog, go-kit, Prometheus, Grafana, Loki, Traefik) | A time (`time`, `ts`, `t`...), the message (`msg`, `message`, otherwise `err`; without them the other pairs) and the level (`level`, `lvl`...). |
| The output of Laravel's `queue:work`, `schedule:run` and `serve` (`worker.log` of supervisor) | The status and the job or command: `FAIL:App\Jobs\ChargeCard` (ERROR), `DONE:reports:send`. |
| syslog (`/var/log/syslog`, `messages`, `auth.log`; RFC 3164 and 5424), `journalctl`, `heroku logs` | The program and its message: `sshd: Failed password for root`. The traditional format has no year: it is found from the date of the file, and is right for the last year of the log. The level is read when the line has one (`error:`, `<34>`), otherwise INFO. What a service writes with a time and a level of its own (`mariadbd[812]: 2026-12-29 10:00:01 0 [ERROR] disk full`) has that level: MariaDB, PostgreSQL, Docker, nginx, Kubernetes, Java, Python... The records of Laravel (`syslog` driver), Monolog and PHP are read as in their own files, with their exceptions. |
| klog and glog (Kubernetes, Google's libraries: `E1229 10:00:01.123456 1 file.go:138] ...`), Android's `logcat` | The file or the tag and the message. The year is found as for syslog. |
| JSON objects, one per line, indented over several lines or in an array (zap, logrus, slog, pino, bunyan, structlog, winston, Serilog, Logstash, `journalctl -o json`, MongoDB, PostgreSQL's `jsonlog`, GELF, OpenTelemetry, Google Cloud...) | A time (`time`, `timestamp`, `@timestamp`, `ts`...), a message (`message`, `msg`, `event`...) and, if there is one, a level (`level`, `severity`, `levelname`...). A record without a level is INFO. |

They are only looked for until the first record of Laravel: after it, such a line is part of a
record.

### Error locations

An error's location is the file and the function that encloses the line:
`app/Services/SepetHesaplayici.php:88, toplam()`. The line number is shown but is not part of
the error's identity: if a deploy adds lines at the top of the file, the same error shows up at
line 91 and is still the same error; the line shown is that of the newest record. For closures,
the function that defines them is shown (`{closure:store()}`); PHP 8.4 writes it into the
closure's name, and for earlier versions it is recovered from the stack trace. To separate
errors on two lines of the same function, use `--location line`
([details](docs/nasil-calisir.md#satır-değil-fonksiyon), in Turkish).

### Exit codes

Exit codes let scripts tell failures apart: `0` success, `1` a file could not be read or the
output or the memory could not be written, `2` usage error (unknown option, invalid value, a comparison point
outside the log, an empty filter range), `3` a `--fail-on` condition held. With `--fail-on` the
report is written as usual and the conditions that held are listed on standard error:

```text
$ veylog --compare 16:11 --fail-on error,new ornekler/laravel.log > report.txt
veylog: --fail-on: 18 records at ERROR or above and 3 new patterns
$ echo $?
3
```

## Examples

### Before and after a deploy

`--compare` splits the log at the given moment. Patterns are extracted once over the whole
log, then each row's records are counted in the two halves. Since the halves can differ in
length, hourly rates are compared rather than raw counts.

```text
$ veylog --compare 16:11 --top 1 ornekler/laravel.log
...
Comparison: before and after 2026-10-24 16:11:00
  before: 08:59:58 → 16:11:00   7 h 11 min    39 records, 5.4 per hour
  after : 16:11:00 → 18:31:07   2 h 20 min    20 records, 8.6 per hour

New (only after): 3 (0 strong)
  before  after  level      first     last      pattern
       0      2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<NUM>]
                                                evidence: weak, may be chance (seen in 1 of 10 time slices)
                                                sample: Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]
                                                location: app/Http/Middleware/HizSiniri.php:22, handle() (RedisException)
  … 2 more rows; use --all to see them all

Gone (only before): 11 (0 strong)
  before  after  level      first     last      pattern
       1      0  ERROR      09:47:12  09:47:12  Attempt to read property "ad" on null
                                                evidence: weak, may be chance (seen in 1 of 12 time slices)
                                                location: app/Http/Controllers/KategoriController.php:54, goster() (ErrorException)
  … 10 more rows; use --all to see them all

Increased (after ≥ 2× as frequent, chance < 1%): 1 (0 strong)
  before  after  level      first     last      pattern
       1      5  ERROR      16:10:02  16:16:02  cURL error <NUM>: Operation timed out after <NUM> milliseconds with <NUM> bytes…
                                                increase: 0.1 → 2.1 per hour (15.4×); weak evidence (may be a few bursts)
                                                sample: cURL error 28: Operation timed out after 10001 milliseconds with 0 byte…
                                                users: 5
                                                location: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                                previous exception: ConnectException (CurlFactory.php:275)

Decreased (before ≥ 2× as frequent, chance < 1%): none
```

Because errors are identified by function rather than by line, an error stays on the same row
even if the deploy added lines to the top of its file; with `--location line` it would be
counted both as gone and as new.

A pattern counts as increased only when three conditions hold together: it is at least twice
as frequent afterwards, it has at least 2 records in the second half, and the increase is
unlikely to be chance (p < 0.01). In the same window the "Ödeme sağlayıcısı yanıt vermedi"
(payment provider did not respond) pattern also goes from 1 record to 2 and becomes six times
as frequent, but the chance that its 3 records split like that at random is 15%, so it is not
listed.

If there is simply more traffic after that moment, every pattern is more frequent. veylog measures this from the
patterns below WARNING, says so, and lists only what rose at least twice beyond it. Records that come in bursts count
as few events, and with hundreds of patterns the limit gets stricter
([how, and what it was tested on](docs/karsilastirma-ve-ani-artis.md), in Turkish). Decreased patterns are found in the
same way, with the halves swapped.

A rare error falls into one half by chance, so most rows of the new and gone lists never changed. No row is left out,
but each one says how strong its evidence is. What counts is in how many separate time slices the pattern was seen,
not how many records it has: the 300 records of one outage are one event. In the sample every change is weak, because
each of them happened within a few minutes. Weak does not mean unimportant or unchanged: an error that is really new
stays weak until it has come back at several different times.

If you do not know when the deploy was, `--compare release` finds it in the log. Zero-downtime deployment tools put
each release into a folder of its own, and the stack traces name that folder (`/srv/shop/releases/42/`):

```text
$ veylog --compare release laravel.log
...
Comparison: release 41 → 42
  folder: /srv/magaza/releases
  before: 08:00:00 → 10:50:00   2 h 50 min    74 records, 26.1 per hour
  gap   : 15 records not counted; which release wrote them is not known
  after : 11:20:00 → 13:57:00   2 h 37 min    68 records, 26.0 per hour
  The old release still wrote after the new one: 41 (1 record, the last at 2026-10-24 13:20:00). A queue worker may not have been restarted, or a server may still run it.
```

The records between the old release's last stack trace and the new one's first are counted in neither half
([why](docs/karsilastirma-ve-ani-artis.md), in Turkish). If no stack trace names a release folder, as in
containers, nothing is compared and a warning says so; give the time then.

### Spikes

`--compare` requires knowing which moment to look at. `--spikes` instead splits the log into
slices and finds, for each pattern, the moments when it jumps above its usual level:

```text
$ veylog --spikes 10 --top 3 ornekler/laravel.log
...
Spikes (WARNING and above, 59 slices of 10 min, score > 3.5): 1 (1 strong)
  peak  usual  score  level      first     last      pattern
     6      0    4.0  ERROR      16:10:02  16:16:02  cURL error <NUM>: Operation timed out after <NUM> milliseconds with <NUM> bytes…
                                                     spike: 6 records in 16:10–16:20; strong
                                                     sample: cURL error 28: Operation timed out after 10001 milliseconds with 0 byte…
                                                     location: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                                     previous exception: ConnectException (CurlFactory.php:275)
```

The payment timeout does not appear during the rest of the day, but occurs 6 times in the
16:10–16:20 slice. The score is Iglewicz and Hoaglin's modified z-score:
`0.6745 × (count − median) / MAD`.

No spike is left out, but each is marked. A **strong** one could hardly be chance given the hour
before it, and the pattern does not jump like that all over the log. The rest are **weak**, with
the reason: `close to its recent level`, `rises with the traffic` (the INFO and DEBUG records rose as
much) or `repeats often` (a job that writes its warnings every hour). `--fail-on spike` counts both.

An error logged every three minutes for three hours never jumps. For such **sustained** rises, stretches of
several slices are compared with the time just before them, and the report says when the rise began, when it
ended or that it was `still going at the end of the log`. For a pattern whose records come independently at a
constant rate, the chance of one false sustained rise in the whole log is at most 1%
([proof and measurements, in Turkish](docs/karsilastirma-ve-ani-artis.md#süren-artışlar)).

### Periodic errors

A backup that fails every night writes seven records a week. It is far down in the table, and it never jumps above
its usual level. `--periodic` finds it by its times ([ornekler/zamanlayici.log](ornekler/zamanlayici.log)):

```text
$ veylog --periodic ornekler/zamanlayici.log
...
Periodic errors (WARNING and above, periods up to 1 d): 2
  count  level      first           last            pattern
      7  ERROR      10-19 03:00:06  10-25 03:00:04  Yedek diske yazılamadı: No space left on device
                                                    schedule: every day, 03:00; 7 of 7 times
                                                    location: app/Console/Commands/GeceYedegi.php:38, handle() (RuntimeException)
     30  WARNING    10-24 00:07:04  10-25 23:07:02  Stok servisi yanıt vermedi, eski stoklar kullanılıyor
                                                    schedule: every hour, :07; 30 of 48 times
```

The nightly backup failed on all seven nights; the stock sync, which runs seven minutes past every hour, failed in 30
of the last 48 hours. The 16 rejected payments of the same log came at no fixed time and are not listed. Schedules from
every minute to every week are tried, and jobs that do not follow the clock (`about every 1 min 31 s`) are found too. An
error that is only frequent when the site is busy, or whose first record of the day comes when the site opens, is not
taken for a schedule. For a log whose errors come at random, the chance that any of them is listed is meant to be at most
1% ([proof, measurements and limits, in Turkish](docs/karsilastirma-ve-ani-artis.md#düzenli-tekrarlayan-hatalar)).

### What the log leaves out

A report can only show what was written. `--quality` lists what is missing, how much of it, and what that does to the
report:

```text
$ veylog --quality ornekler/laravel.log
...
Log quality: missing information: 4
  Errors whose exception has no line of the application's code: 1 of 18 (5%)
      Where in the application they come from is unknown.
  Errors without a user: 6 of 18 (33%)
      The user counts of the rows leave them out.
  Lines that belong to no record: 3
      They are missing from the report.
  Records below WARNING: 35
      Too few to measure the traffic: the increases that --compare finds may only be more traffic.
  Coverage: 5 of 7 kinds of errors were seen on one occasion only
      If conditions stay the same, expect about 5 occurrences of errors not seen here in the next 9 h 31 min (very likely at most 14).
```

The last line answers whether these are all the errors of the application. The more kinds of errors a log has shown only
once, the more it has not shown yet: their number estimates how many occurrences of unseen errors the next log of the
same length brings (the Good–Turing estimate, counted by occasions instead of records). It is an estimate, not a promise:
a new release or a busier day changes the conditions. What to change in a Laravel application for each line, the proof
and the measurements are in [log quality](docs/log-kalitesi.md) (in Turkish).

### Categorical positions

The log of a queue worker ([ornekler/kuyruk.log](ornekler/kuyruk.log)): job classes, event
names and status constants are variables, while queue names (`emails`, `default`) are
ordinary words.

```text
$ veylog ornekler/kuyruk.log
...
Patterns: 11 distinct messages → 11 after masking → 6 Drain patterns (threshold 0.7) → 6 groups by fingerprint
  count  level      first     last      pattern
      2  WARNING    09:02:40  09:05:40  Sipariş <NUM> durumu <*> olarak kaldı
                                        sample: Sipariş 1051 durumu ORDER_PENDING olarak kaldı
                                        values: ORDER_PENDING ×1, ORDER_FAILED ×1
      2  WARNING    09:06:18  09:06:19  Undefined array key "<*>"
                                        sample: Undefined array key "kargo_ucreti"
                                        values: kargo_ucreti ×1, indirim ×1
      4  INFO       09:00:03  09:01:12  İş tamamlandı: <*>
                                        sample: İş tamamlandı: App\Jobs\FaturaGonder
                                        values: App\Jobs\FaturaGonder ×2, App\Jobs\EpostaGonder ×1,
                                                App\Jobs\StokGuncelle ×1
      3  INFO       09:01:30  09:02:02  Olay işlendi: <*>
                                        sample: Olay işlendi: siparis.olusturuldu
                                        values: siparis.olusturuldu ×2, odeme.alindi ×1
      1  INFO       09:07:11  09:07:11  Kuyruk durdu: emails
      1  INFO       09:07:11  09:07:11  Kuyruk durdu: default
```

The five most frequent values of a position are listed and the rest are summarized as
`+N more`. In JSON, the `variables` array of each row carries the same information
([output formats](docs/cikti-bicimleri.md), in Turkish). Which tokens count as code-like, and
why queue names do not merge, is explained under
[categorical positions](docs/nasil-calisir.md#kategorik-konumlar) (in Turkish).

### JSON for scripts and CI

```bash
# Errors and their location in application code, tab-separated
veylog --format json --all laravel.log | jq -r '.patterns.rows[]
  | select(.level == "CRITICAL" or .level == "ERROR")
  | "\(.count)\t\(.exception.file // "-")\t\(.exception.method // "-")\t\(.pattern)"'

# CI step: fail if the log contains a CRITICAL record (exit code 3)
veylog --fail-on critical laravel.log

# CI step: fail if there is a spike in the last hour, or a new pattern after the deploy
veylog --last 1h --spikes 5 --fail-on spike laravel.log
veylog --compare "2026-10-24 15:00" --fail-on new,increased laravel.log

# CI step: fail if there is an error no earlier run has seen; keep the file between runs
veylog --level error --memory veylog-memory.json --fail-on first-seen laravel.log

# The same with jq, for conditions --fail-on does not cover
veylog --format json laravel.log | jq -e '.levels.CRITICAL // 0 | . == 0'
```

Every field is described in [output formats](docs/cikti-bicimleri.md) (in Turkish; the field
names are English). `--format markdown` writes the same summary as tables that can be pasted
into GitHub issues and pull request descriptions.

### Errors seen for the first time

`--compare` looks at the two halves of one log. `--memory` connects separate runs: it keeps the
groups of earlier reports in a file and lists the ones that are not there yet.

```text
$ veylog --memory veylog-memory.json --fail-on first-seen laravel.log
...
Memory (veylog-memory.json): 24 groups known before; 24 seen in this report, 0 not seen

First seen: 4
  count  level      first     last      pattern
     10  ERROR      10:00:00  10:30:00  AXQ-iade reddedildi: <NUM>
...
veylog: --fail-on: 4 groups seen for the first time
$ echo $?
3
```

The first run creates the file and lists nothing. The file is plain JSON: patterns, exception
classes and places, levels and times, no sample messages. A pattern can still hold a value veylog
did not recognize as variable, so treat the file like the report. After exit code 3 the file is
updated too, so an error is reported once; with `--memory-read-only` it is reported until a run
without that option accepts it.

An error is only known if it was an error before: a message known as INFO is listed when it comes as
ERROR, one known as ERROR when it comes as CRITICAL. Nor does a very general pattern
(`Import <*> <*> <*>`) make every message that fits it known.

### Known and fixed errors

An error you have already decided about should not stand at the top of every report. Name it by a part of
its message or its location, once:

```bash
veylog --memory veylog-memory.json --known "cURL error" laravel.log
veylog --memory veylog-memory.json --fixed "SepetHesaplayici.php" laravel.log

# CI step: fail if an error marked as fixed is seen again
veylog --memory veylog-memory.json --fail-on came-back laravel.log
```

Nothing is hidden: marked groups are counted and shown with their status, at the end of the table. A group
marked as fixed that has a record after the last one of the report it was marked in is back in its place, says
`status: came back` and is listed under "Came back". Mark an error after the fix is deployed: records the old
code writes later count as its return. A known error that comes at a more severe level (ERROR, then CRITICAL)
stands out again. If the text fits several groups, veylog lists them and changes nothing.

An error that comes twice a week is silent on most days, fixed or not. So the status of a fixed error says what
its silence is worth:

```text
status: fixed, not seen after 2026-10-13 23:00:00; strong evidence (it would very likely have been seen)
status: fixed, not seen after 2026-10-13 23:00:00; weak evidence (it may still be there)
```

Strong means: had the error gone on as often as before, the chance of a silence this long is at most 1%. It takes
about eight hours for an error that came every hour and four days for one that came twice a day. The report must cover the days
before the fix as well: with today's log alone nobody knows how often the error used to come. Errors that only come in
office hours or on working days are not called fixed every evening and weekend
([details](docs/karsilastirma-ve-ani-artis.md#düzelmiş-mi-yalnızca-susmuş-mu)).

### A secret that the log names only once

`password=` tells that the value after it is a secret. Elsewhere the same value can stand alone, as in the first two
records of this log:

```text
[2026-10-24 10:00:00] production.ERROR: giris reddedildi: kiraz-2024!
[2026-10-24 10:05:00] production.ERROR: duplicate entry (SQL: insert into users values (42, ali, kiraz-2024!))
[2026-10-24 10:06:00] production.INFO: kullanici olusturuldu {"id":42,"password":"kiraz-2024!"}
```

The third one names it, so it is hidden in all of them, without an option:

```text
  count  level      first     last      pattern
      1  ERROR      10:00:00  10:00:00  giris reddedildi: <SECRET>
      1  ERROR      10:05:00  10:05:00  duplicate entry (SQL: insert into users values (<NUM>, ali, <SECRET>))
                                        sample: duplicate entry (SQL: insert into users values (42, ali, <SECRET>))
      1  INFO       10:06:00  10:06:00  kullanici olusturuldu
```

Groups, counts and order stay as they are. A value that could be an ordinary word is not learned: one made only of
letters (`kirazbahcesi`), of known words and a number (`admin-2024`), or with a space in it. For those there are the two
options below ([the rules and what is not covered](docs/nasil-calisir.md#aynı-logdan-öğrenilen-değerler), in Turkish).

### The secrets of your .env file

A password that looks like a word is in no list and has no shape. `.env` knows it. In this example the
file has `DB_PASSWORD=kiraz-bahcesi`, `ODEME_SECRET="limon agaci!"`, an `APP_KEY` and `MAIL_PASSWORD=secret`:

```text
$ veylog --secrets-file .env storage/logs/laravel.log
Note: the secret values of 3 settings in .env are hidden wherever they are in the log. The value of 1 setting was not taken, it is short or ordinary: MAIL_PASSWORD.
...
  count  level      first     last      pattern
      1  ERROR      10:00:00  10:00:00  giris denemesi: <SECRET>
      1  ERROR      10:05:00  10:05:00  odeme istegi reddedildi: <URL>
                                        sample: odeme istegi reddedildi: https://odeme.ornek.com/v1?anahtar=<SECRET>
      1  ERROR      10:06:00  10:06:00  odeme yaniti: <SECRET> gecersiz
```

A value that was taken is in no output, in none of these forms: as it is in the file, encoded as in a URL
(`limon%20agaci%21`) or escaped as in JSON. Values that were not taken stay in the report: hiding every
`secret` or `root` would make it unreadable, and the note names their settings. A value of which
another program wrote only a part is not found either
([the rules and what is not covered](docs/nasil-calisir.md#env-dosyasındaki-değerler), in Turkish).

### A report to share

Known secrets are masked in every report, but a name or a password that looks like an ordinary word is
not a known secret. `--safe` writes only what is known to be harmless: words on a fixed list in the
program, placeholders, numbers of files and classes instead of their names.

```text
$ veylog --safe --top 2 ornekler/laravel.log
...
  count  level      first     last      pattern
      2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused <*>
                                        location: <FILE-6> (RedisException)
      6  ERROR      16:10:02  16:16:02  <*> error <NUM>: Operation timed out after <NUM> milliseconds with <NUM> bytes …
                                        location: <FILE-5> (ConnectionException)
                                        previous exception: ConnectException (<FILE-7>)
  … 22 more rows; use --all to see them all
```

Times, levels and counts stay, and so does the name of the log file. What is guaranteed, with proofs,
and what is not is under [safe report](docs/nasil-calisir.md#güvenli-rapor) (in Turkish) and at the top
of [src/safe.rs](src/safe.rs) (in English).

### HTML report

```bash
veylog --format html --all storage/logs/laravel.log > report.html
veylog --format html --all --compare 15:00 laravel.log > deploy.html
veylog --format html --spikes 5 --fail-on spike laravel.log > spikes.html   # still exits with 3
```

Open the file with a browser. It is a static summary of one moment, not a live page, and it
needs nothing else: style and script are inside, no address is contacted, and its content
security policy allows only those two parts. Without JavaScript the whole report can still be
read; only search, filters, order, copying and the theme choice are missing.

- **Layout.** The page is a quiet desk in three columns. At the top are the totals, the first groups to look
  at and a timeline: a lane for every level with its share of the records, and in it every group as
  a number where it was first seen, with a line to its last record. Press a group or a number to go
  to it. Below is the list, with the message of every group first. A level always has a
  word, a shape and a soft color. `--compare` draws one line across the timeline and all rows and marks
  the groups that are new, increased, decreased or gone. From 1200 px on the details of the selected group
  stay beside the list while you scroll, search and sort; on a smaller screen and on paper they are
  in the group's own row. The page is dark; it can be made light or follow the
  system.
- **Tools.** Press levels, `New`, `Increased`, `Decreased` or `Gone` to see only those groups, and move the
  two handles above the timeline to choose a time. `Copy` puts the selected group on the clipboard as
  text for a chat or an issue. On a wide screen the search and the filters stay beside the list.
  `Ctrl K` searches, `↑` and `↓` go from group to group.
- **What is in it.** The numbers of the other formats, for the same options: `--top` (10 by
  default) and `--all` decide which rows are written, and the page says when some were left
  out. Search looks only at the rows in the file. The level buttons of the page pick groups by
  their highest level exactly; `--level` selects records at that level *and above*.
- **What is not in it.** Sample messages, the values behind `<*>`, stack traces, the directory of
  the log and directories outside the project (`/home/ali/app/Cart.php` becomes `…/Cart.php`).
- **Check it before you share it.** Masking replaces e-mail addresses, IP addresses, numbers, known
  secrets and the like, but it is not anonymization: a name or a company in a message that occurs
  with one value only stays in the pattern. For a report that leaves your company add
  [`--safe`](#a-report-to-share); without it veylog writes a line about it to standard error.
- **Size.** About 70 KB for the default 10 rows. A report with 20,000 groups (`--all`) is 19 MB
  and opens in about three seconds; the page lists 500 groups at a time and searches all of them.

## How it works

```text
laravel.log
  → split into records   59 records, 45 distinct messages
  → mask                 27 distinct messages
  → Drain                23 patterns
  → fingerprint          24 groups
  → comparison           optional (--compare): new, gone, increased, decreased
  → spikes               optional (--spikes): moments above the usual level
  → schedules            optional (--periodic): errors that come at the same times
  → log quality          optional (--quality): what the log leaves out, errors not seen yet
  → summary              text, JSON, Markdown or HTML
```

1. **Splitting into records.** A header such as `[2026-10-24 14:03:11] production.ERROR: ...`
   (or a line that matches `--pattern`), or a Monolog JSON line, starts a new record (in an access
   log or another JSON log, every line is one); lines
   such as stack traces are attached to it until the next header. A JSON line
   that was cut while it was written, after a JSON record, is a record of its own, and a
   complete record glued to it is still found. If the message is PHP's
   exception text (`Log::error($e)`), the record's message is the exception's message.
2. **Masking.** Secrets, URLs, file paths, e-mail addresses, UUIDs, timestamps, IP addresses and
   numbers become placeholders: `User 381 logged in` → `User <NUM> logged in`.
3. **Drain.** Masked messages are clustered in a fixed-depth tree; positions that vary become
   `<*>`. The similarity threshold relaxes in three cases: differences with digits on both
   sides (`120ms`, `95ms`), two code-like values of the same shape (`ORDER_CREATED`,
   `ORDER_FAILED`), and a position that takes more than 100 different ordinary words in the
   same leaf (such as user names). Messages with nothing but a masked value in common, or with
   different HTTP methods or `artisan` commands, never merge. A key or punctuation that every value has stays in the
   pattern (`user=<*>,`), and the most frequent values of every `<*>` are counted for the report.
   In a flood of different messages every level has its own share of the tree, and when reading ends
   the room that is left goes to the severe errors that did not get a row.
4. **Fingerprinting.** The exception class, the first frame in application code and the
   function enclosing it are extracted from the stack trace, a simplified version of what
   error trackers such as [Sentry](https://docs.sentry.io/concepts/data-management/event-grouping/)
   do. The status code of an HTTP exception and the class of a failed queue job are part of it. The
   exception is read from the context, from JSON, or from PHP's exception text. A
   frame's function is the one called on the next line of the stack trace; the function that
   owns a closure is taken from the next frame outwards in the same file, and JSON records,
   whose traces carry no calls, learn theirs from the other traces in the log. Fingerprints
   only ever split Drain's patterns: the same message coming from two places is two different
   errors.
5. **Statistics.** For comparisons, a conditional binomial test of two Poisson rates, and for new and
   gone patterns the largest chance, over all rates, to miss one half and be in as many time slices of the other; for
   spikes, the median and MAD of the per-slice counts, then a check against the hour before, the
   traffic and the habits of the pattern that decides between strong and weak; for rises that last, the
   same binomial test on stretches of up to two hours. For schedules, a bound on the chance that so many
   runs would begin in the same part of the hour, day or week.
6. **Live watching.** With `--watch`, the store keeps its reading state: appended bytes flow
   into lines, lines into records and records into the store, and the report is regenerated
   from the store at every redraw. Because continuation lines may still follow, the last record
   read is considered complete when the next record starts or when the input stays quiet for
   one interval.

The details of each step, the reasoning behind them and how they were tested on real logs are
in [How it works](docs/nasil-calisir.md) and
[Comparison, spikes and schedules](docs/karsilastirma-ve-ani-artis.md) (in Turkish).

## Design decisions

| Decision | Why |
|---|---|
| Streaming | The file is read line by line and records are not kept; only what the summary needs accumulates, in compressed form, and after tens of millions of records as sums per group. Memory does not grow with the size of the file ([details](docs/BELLEK-ANALIZI.md)). |
| Exact counts | No sampling and no sketches: record, level and time counts are exact, also past the memory limit. Only the number of *distinct* messages is an estimate above 262,144 (marked with `≈`). |
| Few dependencies: `regex`, and Ratatui for `--tui` | Drawing on every terminal, including the Windows console, is not something to write by hand; Ratatui is used without its default features. The rest is: writing JSON with serde would have grown the dependencies from 5 crates to 15, and parsing arguments with clap to 22. JSON is only read and written, and its rules are short ([RFC 8259](https://www.rfc-editor.org/rfc/rfc8259)); clap's messages are English-only and it does not accept decimal commas. |
| Hand-written parts are tested against references | The JSON reader against serde_json (2,000 random values and 17,944 lines from real logs), the binomial tail against SciPy, median and MAD against NumPy, date arithmetic against Python's `datetime`, clustering against Drain3. |
| Median and MAD instead of the mean | The mean and the standard deviation shift with a single burst; the median and the MAD stay in place even if up to half of the slices are bursts. |
| An exact binomial test | Valid with few records too; the false alarm rate stays below 1%. Approximate tests (such as a z-test) are unreliable at small counts. |
| Fingerprints tied to functions, not lines | `Attempt to read property "ad" on null` in two controllers is two different errors, yet a deploy that shifts lines keeps an error's identity; Sentry does not use line numbers either. The cost: two errors with the same class and pattern in the same function merge; `--location line` separates them. |
| Control characters become symbols | A log is untrusted text: ESC sequences can clear the screen or hide lines ([CWE-150](https://cwe.mitre.org/data/definitions/150.html)). JSON loses nothing: the raw message is written with escapes. |
| Two hand-written interfaces | veylog started as a tool for Turkish-speaking Laravel developers, and its Turkish interface (`--lang tr`) follows Turkish conventions: decimal commas and options such as `--esik` (`--eşik`). Every text exists in both languages, written by hand rather than through a translation library; English is the default. JSON output is language-independent. |

## Performance

Measured on GitHub Actions runners (4 cores, 16 GB, Ubuntu 24.04) with synthetic logs and `--release`
builds of 30 December 2026. veylog reads on up to eight cores, and the report does not depend on how many
there are. Times are medians of 3 runs unless noted; memory is the peak resident set size.

| Log | Size | Records | Time | Memory |
|---|---:|---:|---:|---:|
| Ordinary, from disk | 1 GB | 8.7 million | 2.0 s | 45 MB |
| Flood of different messages, from a pipe | 1 GB | 8.8 million | 3.6 s | 440 MB |
| Ordinary, from a pipe | 10 GB | 87 million | 52 s | 106 MB |
| Flood of different messages, from a pipe | 10 GB | 88 million | 48 s | 495 MB |
| Ordinary, from a pipe (2 runs) | 100 GB | 870 million | 544 s | 107 MB |

An ordinary log has about 120 patterns with exceptions and numbers; in the flood one record in ten
carries words never seen before. The rows come from different processors: do not compare their times with each other.
The version before, which read on one core, took 1,154 s for the 100 GB on the same machine. On a faster
processor the 100 GB took 390 s instead of 805 s.

- **Memory follows the number of different messages, not the size of the file.** What is kept of them is
  limited to 512 MB; past it the counts of records, levels and times stay exact and the report says
  that the limit was reached. The process as a whole can take more: 714 MB in the worst log measured.
- **`--watch` is the exception.** It keeps the time of every record, about 1.2 bytes each. In a
  two-hour run it counted all 14.4 million records and showed each of 120 new errors within two seconds
  ([stability](docs/KARARLILIK-RAPORU.md), in Turkish).
- **A different value on every line** is the worst case for classic Drain. With
  [variable positions](docs/nasil-calisir.md#değişken-konumlar) 40,000 different user names make one
  pattern, `Bilinmeyen kullanıcı: <*>` (unknown user), instead of 40,000 rows.

How the numbers were measured, every result and what was not measured:
[benchmark report](docs/BENCHMARK-RAPORU.md) and [memory analysis](docs/BELLEK-ANALIZI.md) (in Turkish),
[benchmarks and accuracy baseline](docs/benchmarks.md) (in English, with the numbers of 0.3.0).

## Testing and quality

- **Tests:** more than 1,300. Unit tests cover each module on its own; end-to-end tests run the
  compiled binary and check what the user sees: output text character by character, JSON parsed with
  serde_json, Markdown tables line by line, the HTML report element by element against the
  JSON one, `--tui` in a real (pseudo) terminal. `scripts/html-report/browser_test.mjs` uses the HTML
  report in a real Chrome; it is run by hand.
- **Accuracy laboratories:** labeled synthetic logs with known answers. The
  [Accuracy Lab](docs/accuracy-lab.md) measures the clustering, the Laravel laboratory (23 error
  families, 85 errors) the whole way from log text to report rows, and 61 flood scenarios how many rare
  errors keep their row. A made-up shop that runs on a real Laravel in the cloud tests measures the same on
  logs we did not write ([results](docs/DOGRULUK-RAPORU.md), in Turkish). On 14 public
  [Loghub](https://github.com/logpai/loghub) sets the average grouping accuracy was 0.857 when it was
  last measured. Six real server logs (Apache, Linux, Mac, ZooKeeper, Hadoop and the access log of a shop,
  618,932 records) were read without losing a record
  ([numbers](docs/DOGRULUK-RAPORU.md#7-gerçek-sunucu-logları)).
- **Benchmarks:** `cargo bench` measures masking and Drain on
  deterministic workloads (repeated templates, high cardinality, long messages, stack traces,
  malformed input, realistic Laravel logs) and the binary end to end; `tests/accuracy.rs`
  scores the clustering against a labeled set (precision, recall, F1, false merges, false
  splits, template accuracy). The measured baseline and the procedure are in
  [docs/benchmarks.md](docs/benchmarks.md). Logs of 1 GB and more, long runs and stress tests run on
  GitHub Actions against an older version on the same machine
  ([how](docs/CLOUD-TEST-MIMARISI.md), in Turkish).
- **Reference comparisons:** see the table above. On real and synthetic logs, the clustering
  produces exactly the same clusters as [Drain3](https://github.com/logpai/Drain3); the
  flexible threshold only differs where it relaxes the threshold
  ([details](docs/nasil-calisir.md#değişken-konumlar), in Turkish).
- **Mutation testing:** small bugs were deliberately planted in the code (flipping a
  comparison, shifting a bound, deleting a rule) to check that the tests catch them; 463 of
  the 464 mutations tried during development and the final review were caught. The remaining
  one was an equivalent mutation that does not change any result.
- **CI/CD:** tests on Linux, macOS and Windows for every push to `main` and every pull request,
  along with `rustfmt`, `clippy -D warnings` and the minimum supported Rust version (1.88);
  `Cargo.lock` is checked against the RustSec advisories every week.
  Every release tag builds binaries for four targets and publishes them with SHA-256 checksums
  automatically.
- **Real logs:** the development logs of two personal Laravel projects (up to 13 MB), and logs
  produced with exceptions actually thrown by Laravel 13: in the context and as text via
  `Log::error($e)`; in Laravel's format, in JSON and in a custom line and date format. The
  pattern table is the same in all three formats. A deploy was simulated as well: lines were
  added to the top of a service and the same requests were replayed; every error stayed on the
  same row of the table. The sample logs (`ornekler/`) are fictional; IP addresses come from
  the documentation ranges ([RFC 5737](https://www.rfc-editor.org/rfc/rfc5737)) or from local
  and private networks (`127.0.0.1`, `10.0.3.12`), and e-mail addresses use the `.test`
  domain.

```bash
cargo test
```

## Limitations

- Drain looks at syntax, not meaning: `User <NUM> logged in` and `User <NUM> logged out` merge
  into one pattern; the `values` line of the report shows what was merged.
- In short messages, variables that are ordinary words (`Queue stopped: emails`) merge only
  after more than 100 different values have been seen; code-like values merge immediately.
- Two errors with the same exception class and the same pattern in the same function share a
  row; `--location line` separates them. If only the texts of the exceptions differ, the row lists the
  three most frequent ones.
- A status code is only read from an exception: `HTTP 404 for order 5` and `HTTP 500 for order 5`,
  logged as plain messages, share a row.
- Not every rare error survives a flood. One that is seen once and written in the flood's own words, or
  comes after the memory limit is reached, is counted but may have no row of its own. The report marks
  such rows as mixed. If records of ERROR or above have no row of their own, a warning at the top of the
  report says how many, from when to when, and gives the command that shows them. If the flood itself is at
  that level, no level filter can separate them, and the warning says that instead. `--write-unshown FILE`
  writes their masked messages to a file in both cases, but not their exception or location.
- Records without a time zone (Laravel's default format) are taken to be in the report's time
  zone; `--timezone` cannot change their times.
- Spike detection ignores daily cycles, which is why only WARNING and above are considered. In
  synthetic days 2–4% of the spikes marked strong were no real event; for patterns whose records come in
  irregular bursts it was 23–30%.
- `--periodic` needs three cycles: three days of log for a nightly job, three weeks for a weekly one. It does not
  know monthly schedules, does not find a nightly job that writes errors for hours without a pause, and a job set in
  local time moves by an hour in a log written in UTC when the clocks change.
- `--quality` counts only what leaves a trace in the log: an exception swallowed by an empty `catch` does not. Its estimate
  of errors not seen yet assumes that the next log is like this one, and that errors do not all come from one outage.
- veylog shows what happened together, not what caused it: it does not name root causes.
- Passwords and tokens are recognized by their shape or the name before them, somewhere in the log; one that
  looks like an ordinary word stays. `--secrets-file .env` hides the ones your application uses, `--safe` writes only
  known words instead.
- `--watch` follows one file; other reports can read several (`veylog "laravel-*.log"`).

The full list is in [limitations](docs/sinirlamalar.md) (in Turkish).

## Documentation

The detailed documents are mostly in Turkish; the full list is in [docs](docs/README.md).

| Document | What is in it |
|---|---|
| [How it works](docs/nasil-calisir.md) | Every step with its reasoning: reading, masking, Drain, fingerprints, memory |
| [Comparison, spikes and schedules](docs/karsilastirma-ve-ani-artis.md) | The statistics behind `--compare`, `--spikes`, `--periodic` and `--memory` |
| [Log quality](docs/log-kalitesi.md) | What `--quality` counts, what to write into a Laravel log, the errors not seen yet |
| [Output formats](docs/cikti-bicimleri.md) | Every JSON field, Markdown, HTML |
| [Limitations](docs/sinirlamalar.md) | What veylog cannot do, and why |
| [Benchmark](docs/BENCHMARK-RAPORU.md), [memory](docs/BELLEK-ANALIZI.md), [accuracy](docs/DOGRULUK-RAPORU.md), [stability](docs/KARARLILIK-RAPORU.md) reports | Measured results, with the runs they come from |
| [Benchmarks](docs/benchmarks.md), [Accuracy Lab](docs/accuracy-lab.md) | How to measure (in English) |

## Project layout

Translation of the code from Turkish to English is in progress: some module names, identifiers
and comments are still in Turkish.

```text
src/
├── main.rs          opens the input (file or standard input), writes the summary in the requested format
├── komut_satiri.rs  command line: options, help text, error messages, typo suggestions
├── kullanici.rs     how many different users a row happened to: exact up to 1024, then an estimate
├── lang.rs          interface language (--lang): text in the selected language, numbers and lists
├── girdiler.rs      several files: * and ? in names, the order of the files
├── gorunmeyen.rs    errors with no row of their own: the warning and the command that shows them
├── ayri_liste.rs    --write-unshown: the masked messages of those errors, in a file
├── acici.rs         reads gzip and zip files: DEFLATE without a library, checked with CRC-32
├── acici/           the other compressions and tar, without a library either
│   ├── ortak.rs     what they share: the input, the window of past output, seeking
│   ├── xz.rs        .xz: LZMA2, with CRC-32, CRC-64 and SHA-256
│   ├── bzip2.rs     .bz2: Huffman codes and the Burrows–Wheeler transform
│   ├── zstd.rs      .zst: FSE and Huffman codes, with XXH64
│   ├── lz4.rs       .lz4: the frame format, with XXH32
│   ├── tar.rs       the logs in a tar, read one after the other from a single open stream
│   └── testler.rs   files written by the real tools, cut and damaged ones (testler/ornekler.rs)
├── paralel.rs       reads the log on several cores, with the result of reading it on one
├── okuyucu.rs       reads the input line by line; sparse index for re-reading a record
├── izle.rs          --watch: splits appended bytes into lines, detects rotation, redraws the report
├── tui/             --tui: the interactive interface
│   ├── mod.rs       the event loop, terminal events to keys
│   ├── live.rs      --tui --watch: reads the log on one thread, draws on another
│   ├── state.rs     visible rows, selection, search, sorting, scrolling
│   ├── ui.rs        drawing: layouts, list, details, help
│   ├── terminal.rs  raw mode and the alternate screen; restoring them on exit, error and panic
│   └── tests.rs     tests of the state and of the drawn screens
├── filtre.rs        --level, --since, --until, --last: resolves bounds relative to the end of the log
├── gate.rs          --fail-on: conditions checked after the report, exit code 3
├── hafiza.rs        --memory: the groups of earlier reports, in a file; the ones seen first
├── hafiza/          marks in that file: known and fixed errors, the ones that came back (isaret.rs)
├── kayit.rs         gathers lines into records: header or JSON line, level, message
├── satir_bicimi.rs  format of the header line: Laravel's or --pattern (Monolog string, regular expression)
├── bicim_onerisi.rs --pattern and --time-format for a log in an unknown format, worked out from its lines
├── genel_log.rs     lines Laravel does not write: access logs, the nginx error log, other JSON logs
├── metin_logu.rs    text lines with a time and a level: PHP, Apache's error log, Java, Python
├── zarf.rs          what others write around each line: Docker, Kubernetes, compose, UTF-16, colors
├── istek_logu.rs    requests: IIS, HAProxy, Squid, AWS load balancers, development servers
├── logfmt.rs        key=value lines
├── saatli.rs        logs with a time of day only; their dates, from the date of the file
├── yigin_izi.rs     stack traces of Java, Python and .NET: the class and the place in the application
├── yigin_izi/       those of Node.js, Ruby and Go (node.rs, ruby.rs, go.rs)
├── syslog.rs        syslog lines; the year they do not write, from the date of the file
├── yilsiz.rs        klog and logcat, which write no year either
├── json_blok.rs     JSON objects written over several lines
├── time_format.rs   --time-format: reads times written with a PHP date() format
├── depo.rs          what the summary needs from each record, collected while reading: subgroups, columns, roots
├── butce.rs         the memory limit: an estimate of the size of everything the store keeps
├── columns.rs       record times and subgroups, compressed with delta and LEB128 encoding
├── dosya_payi.rs    which files the records of a row come from
├── distinct.rs      distinct message counter: exact, HyperLogLog for many distinct values
├── json_okuyucu.rs  dependency-free JSON reader for Monolog's JSON lines
├── metin.rs         fast splitting of text at a short separator
├── mask.rs          replaces variables with placeholders: <NUM>, <IP>, <PATH>...
├── secrets.rs       passwords, tokens and keys of known shapes: <SECRET>
├── gizli.rs         --secrets-file: reads a .env file and hides its secret values in every line
├── ogrenme.rs       secrets that the log itself names somewhere, hidden in the whole report
├── safe.rs          --safe: the list of words that may stay, and proofs of what that guarantees
├── drain/           Drain: extracts patterns from masked messages
│   ├── mod.rs       the tree, the clusterer with its cache and the second pass; settings
│   ├── cluster.rs   a cluster: origin message, wildcard spans, count, pattern text
│   ├── tree.rs      tree nodes, leaf paths, variable positions, branch keys
│   ├── similarity.rs comparison of a message with a cluster: flexible threshold, categorical positions
│   ├── outliers.rs  which messages of an overflow cluster stand out from the flood
│   ├── routes.rs    the rows of the requests of an access log, by the segments of their paths
│   ├── shape.rs     token shapes (class name, constant, identifier...) and token_core
│   ├── tests.rs     unit tests
│   └── semantic_tests.rs tests of the experimental semantic codes
├── semantic.rs      experimental, off: codes in a message that name the event (HTTP status, SQLSTATE)
├── tanik.rs         examples of what is in the <OTHER> row, past the memory limit
├── parmak_izi.rs    exception class, first application frame and its function
├── istisna_metni.rs PHP's exception text (Log::error($e)): class, location, stack trace, Next
├── rapor.rs         summary and pattern table; text output, control character cleanup
├── karsilastirma.rs comparison of two time ranges
├── surum.rs         when the log goes over from one release to the next
├── susma.rs         whether the silence of a fixed error can be chance
├── artisan.rs       the output of Laravel's queue:work, schedule:run and serve
├── ani_artis.rs     slices, median and MAD, modified z-score, double threshold
├── guven.rs         how far to trust a spike: strong or weak, and why
├── duzenli.rs       errors that come on a schedule: runs, their phases, the opening of the day
├── kalite.rs        what the log leaves out, and how many errors it has not shown yet
├── guven/           how high a bursty pattern's own peaks go (tepeler.rs), rises that last (suren.rs)
├── stats.rs         binomial and Poisson tails; median and MAD over sparse arrays
├── datetime.rs      date and time arithmetic, time zones
├── json.rs          JSON output
├── markdown.rs      Markdown output
├── laravel_lab.rs   test only: labeled Laravel logs, from log text to report rows
├── laravel_gercek.rs  test only: the same on the logs of a real Laravel, run by hand and in the cloud
├── accuracy_*.rs    test only: the Accuracy Lab against the real reading path
└── html/            HTML output
    ├── mod.rs       the document, written piece by piece
    ├── chart.rs     the timeline: hours, lanes of the levels, numbers and lines of the groups
    ├── escape.rs    escaping of text from the log
    ├── report.js    search, filters, order, copying and theme of the page
    └── style.css    dark and light theme, small screens, print
tests/cli.rs         end-to-end tests that run the compiled binary
tests/safe.rs        what must not leave the log: secrets, and everything unknown with --safe
tests/secrets_file.rs  --secrets-file: no value of the file is in any output, on generated logs
tests/learned_secrets.rs  a secret named once is hidden everywhere, and nothing else changes
tests/html.rs        the HTML report: its numbers, its structure and what must not be in it
tests/tui.rs         the interface in a real (pseudo) terminal, on Unix; tui_windows.rs on Windows
tests/accuracy.rs    clustering accuracy against the labeled set in tests/data/accuracy.txt
tests/accuracy_lab.rs the Accuracy Lab: a larger labeled dataset, reports and the quality gate
tests/semantic_equivalence.rs the same results for semantic codes as an older commit
tests/reading_model.rs every interleaving of a small model of the reading threads
benches/             criterion benchmarks: masking and Drain on generated workloads, the binary end to end
examples/            workload_dump: writes the benchmark workloads to files
scripts/             measure_memory.sh: wall time and peak memory of the binary (Linux);
                     html-report/: the HTML report in a real Chrome;
                     bulut/: large and long tests on GitHub Actions;
                     accuracy-lab/, semantic-equivalence/, arastirma/: datasets and research
docs/                detailed documentation; docs/README.md is the list
ornekler/            fictional sample logs
```

## Contributing

Bug reports and suggestions are welcome as [issues](https://github.com/Veysel440/veylog/issues).
If a log format is not recognized, a short sample with personal data removed helps a lot. Pull
requests are expected to pass:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Do not attach real logs with personal data; logs in the repository are synthetic. Release notes are in [CHANGELOG.md](CHANGELOG.md).

## License

[MIT](LICENSE) © 2026 Veysel Tulu
