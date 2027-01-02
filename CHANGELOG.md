# Changelog

All notable changes to this project are documented in this file. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

In short: secrets are masked and `--safe` writes a report to share, `--memory` finds the errors never seen
before, several files make one report, rare severe errors keep their rows in a flood, and memory no longer
grows with the number of records.

### Added

- A secret that the log names in one place is hidden where it stands without a name too: if one record has
  `"password":"kiraz-2024!"`, then `login failed with kiraz-2024!` is written with `<SECRET>`, also when it came
  first. It works without an option, in every format, in the interface, with `--watch`, in the `--write-unshown` list and in the `--memory` file,
  where the error stays known and marked on days when the log does not name the secret. Passwords, keys and tokens
  are learned from messages, contexts, the fields of JSON lines and addresses (`mysql://app:...@db`). Groups, counts
  and order do not change, and neither does the report of a log in which nothing is learned. What could be an
  ordinary word is not learned: values made only of letters, of known words with a number, or with a space. At most
  300 passwords and 300 keys are remembered; if a log has more, a warning says so. `--safe` is still the report to
  share.
- Severe errors that have no row of their own are announced: in a flood of different messages, or past the memory
  limit, some records are counted in a mixed row or in `<OTHER>`. If records of ERROR or above are among them, the top
  of the report now says how many are CRITICAL or above and how many ERROR, from when to when, and gives the command
  that shows them: the same log read with only that level, because the level filter drops the flood before it is
  grouped. If the flood is at that level itself, the warning says that the filter does not help. The command repeats
  the options that decide how the log is read, and quotes file names for sh and PowerShell; for standard input,
  `--safe` and `--mask` only the options to add are written. Text, Markdown, HTML and `--watch` have the warning, the
  interface the number, JSON `patterns.without_own_row`. Other reports do not change.
- The messages of those errors: `--write-unshown FILE` (`--ayri-yaz`) writes the masked message of every record of
  ERROR or above without its own row to a new file, tab-separated: level, count, first and last time, message. It is
  the way out if the flood itself consists of errors and no filter separates them; the warning names it there. The log
  is read once, also from a pipe, and no copy of it is made. The file has the same masking as the report, never
  replaces an existing one, is readable only by its owner on Unix, and is removed if it cannot be written to the end.
  It stops at 1 GB, with room kept for CRITICAL and above; its first line and standard error say how many are missing
  then. Cannot be combined with `--watch` or `--tui`. Without the option only that sentence of the warning changes.
- The secrets of your application: `--secrets-file .env` (`--gizli-dosya`) hides the passwords, keys and tokens of that
  file wherever they are in the log, also a password that looks like an ordinary word. A value that was taken is in no
  output as it is, encoded as in a URL or escaped as in JSON; an older `--memory` file is cleaned as well. Passwords
  inside addresses (`DATABASE_URL`) count, values shorter than 8 characters and ordinary words (`local`, `password`) are
  not taken: standard error says how many and names their settings, never a value. The file is read as Laravel reads it
  and only if it is named; one that cannot be used is an error with exit code 1. Values that another program cut or
  encoded in another way are not found.
- A report in Markdown or HTML without `--safe` ends with one line on standard error that says there is a report to
  share. Standard output and the exit codes do not change.
- The exceptions that an error wraps: Laravel writes them into the same record, and below the location of a row it now
  says which (`previous exception: QueryException (Connection.php:825) ← PDOException (Connector.php:66)`), from the
  nearest to the deepest. It is the link the log itself has written, not a guess. The groups do not change; if the
  records of one error wrap different exceptions, the most frequent three are listed with their counts. Read from
  Monolog's line format, on one line as well and in syslog, from its JSON and from PHP's own text of an exception.
  Only classes and places are shown, not their messages; `--safe` numbers them. JSON: `exception.previous`.
- "What is known" in the details of a group in the HTML report: what the comparison, the spikes, the schedules, the
  memory and the users say about it, which was spread over the sections of the page, is now together, in the same
  words and only for the options that were given. `Copy` takes it along.
- A log in an unknown format gets a proposal: if no line of a file is recognized, the warning now contains options that
  veylog has tried on the lines at its beginning and its end, such as
  `--pattern "%datetime% | %level_name%%extra%| %message%" --time-format "j.n.Y H:i:s,v"`, and how many records they
  read there. The order of day and month comes from the dates themselves (there is no month 13), then from the time the
  file was last written; if both orders remain, the warning names the other one too. Nothing is applied on its own and
  the report does not change. Only punctuation of the log can enter the proposal. Files that do not look like a log, and
  formats without a year or a day, get the old warning.
- `--compare release` (`--karsilastir surum`) finds the last deployment by itself: zero-downtime tools keep each
  release in a folder of its own, and stack traces name it (`releases/42/`). The records up to the old release's last
  trace are compared with those from the new one's first; the ones in between, which either may have written, are
  counted in neither half but shown (`in the gap 3 times`). Releases that still wrote after the new one, such as a
  queue worker that was not restarted, are named. Without a change of release nothing is compared and a warning says
  why. `--safe` writes `<RELEASE-1>` and `<RELEASE-2>`. JSON: `comparison.release`.
- Errors that come on a schedule: `--periodic` finds the rows whose records of WARNING and above come at the same
  times, like those of a scheduled job (`schedule: every hour, :07; 30 of 48 times`, `every day, 03:02`, `every 5
  minutes (:02, :07, :12…)`) or at a fixed interval (`about every 1 min 31 s`). Periods from a minute to a week are
  tried, at least three cycles are needed. All records of one run of a job count as one event, and errors that only
  follow the busy hours or the opening hours of a site are not listed. In a log whose errors come at random, the
  chance that any row is listed is meant to be at most 1%. Markdown and HTML have a section for it, JSON a
  `periodic` object. Without the option nothing is computed.
- How sure a change is: in `--compare` each row says whether its evidence is strong or weak. A pattern with few records
  falls into one half of the log by chance, so most of the rows listed as new or gone never changed: in synthetic logs
  of one day in which nothing changes, 26 to 133 rows are listed on average, and 0 to 0.4 of them are called strong.
  Time slices are counted instead of records, so that the 300 records of one outage count once, and the chance is the
  largest one over all frequencies the pattern can have. For increased patterns the bursts of the later half are now counted as well: of 3.4
  wrong rows per log 0.1 is called strong. No row is left out. In JSON the lists have `strong`, their rows
  `confidence` and `weak_reason`; `new` and `gone` also have `slices`, `slice_seconds` and, in the rows, `slices_seen`.
- `--compare` also lists the decreased patterns, those at least twice as frequent before. If there is less traffic in
  general, only what fell at least twice beyond it is listed, and the report says so. In JSON `decreased`,
  `overall_decrease_factor` and `required_decrease_factor`.
- What the log leaves out: `--quality` lists the information missing from the log and what that does to the report: errors
  without an exception, without a line of the application's code or without a user, records without a time zone or
  with an unknown level, lines of another program, lines that belong to no record, and too few records below WARNING
  to measure the traffic. It also estimates how many occurrences of errors not seen in this log the next one of the
  same length brings, from the kinds of errors seen on one occasion only. Markdown and HTML have a section for it,
  JSON a `quality` object. Without the option nothing is computed.
- Errors you have decided about: `--known <text>` and `--fixed <text>` mark a group in the file of `--memory`
  by a part of its message or location, `--unmark <text>` removes the mark. Marked groups are still counted
  and shown, with a `status:` line, but at the end of the table. A group marked as fixed that is seen after the
  last record of the report it was marked in is listed under "Came back", and `--fail-on came-back` stops a CI
  step on it. A known error that comes at a more severe level stands out again. In JSON such rows have a `mark`
  object, and `memory` has `marks` and `came_back`. A file with marks has format version 2, which older
  versions refuse to read instead of losing the marks; a file without them does not change.
- What the silence of a fixed error is worth: a group marked as fixed that has not been seen since says whether that is
  strong evidence (`it would very likely have been seen`) or weak (`it may still be there`), or that the report has no
  records after the mark. Strong means that an error going on as often as before would be silent for that long with a chance
  of at most 1%. Errors that come in office hours, on working days, or for hours at a time are not taken for fixed in
  the evening, at the weekend, or between two bursts. In synthetic logs 0.05% of the errors that went on were called
  strong (1.8% in the worst of 260 cases: errors that last a day and pause for four). Of the fixed ones 26%, 47% and
  69% were, after 24, 48 and 96 hours with two weeks of log before the mark. In JSON the `mark` of a fixed row has
  `confidence`: `strong`, `weak` or `null`.
- Each row says how many different users it happened to: `users: 90 (in records: 100/120)`. 300 records can be
  one user in a loop or 300 users. The number of the user is read from the context, where Laravel writes it with
  every exception (`userId`), or from `user_id` there or in `extra`; only the count is shown. `--sort users`
  puts the errors that reach the most users first, and in JSON the rows have a `users` object.
- With several files, each row says which of them its records come from: `log: web2/laravel.log ×5,
  web1/laravel.log ×2`. An error on one server is told from an error on all of them. In JSON the rows have a
  `files` array; a report of one file does not change.
- The text of an exception given in the context (`Log::error('Order failed', ['exception' => $e])`) is in the
  report when the message of the record does not say it: `exception: Card limit exceeded ×3` below the row, in
  Markdown, HTML and the details of `--tui` as well, and in JSON as `exception.messages` (`values`, `others`,
  `unlisted_records`), only on such rows. Before, the reason was in no output. The texts are masked like messages,
  only their first line is read, up to 300 characters, and the first 32 different ones of a message and an exception
  are kept. The rows themselves do not change. This includes the exceptions of Java, Python, .NET, Node.js, Ruby and Go.
- The logs of containers are read as the logs inside them: Docker's `json-file`, Kubernetes and Podman (CRI),
  `docker logs -t`, `docker compose logs` and `kubectl logs --prefix`. Lines that the runtime has split are put
  together again. Where a program writes a level but no time, as Python, .NET and Node.js do by default, the time
  of the container's log is used. With `--pattern` the lines are left as they are: the pattern describes them.
- The output of `heroku logs`, `journalctl -o short-precise` and `-o short-full`, `docker service logs`,
  `aws logs tail` and `grep -H` or `-n` (also `findstr` and `Select-String`) is read as the log inside it, with
  stack traces and exceptions. Before, no record was found in it. The router of Heroku writes its level (`at=error`).
- Requests are read from more servers: IIS, Caddy, Traefik and nginx as JSON, HAProxy, Squid, the load balancers
  of AWS, and the development servers of PHP, Django and Python.
- What Laravel (the `syslog` driver), Monolog, Symfony and PHP write to syslog is read as in their own files: with its
  level, context, exception and place, so an error gives the same row as in `laravel.log`. Before, such a record was
  INFO, its context was a part of the message, and each line of a stack trace was a record of its own. The same goes
  for records written as JSON, of Laravel's `JsonFormatter` and of any program that writes its level (`{"level":50,"msg":...}`).
- So is what other services write to syslog or to the journal of systemd with a time and a level of their own:
  `mariadbd[812]: 2026-12-29 10:00:01 0 [ERROR] disk full` is an ERROR with the message `mariadbd: disk full`. Before,
  these records were INFO, or had the priority the journal gives to everything a program prints, and their own time
  was a part of the message. MariaDB, MySQL, PostgreSQL, nginx, Redis, Docker, containerd, Kubernetes, and what
  programs in Java, Python, Ruby, Rust and Go usually write. The records that PostgreSQL sends to syslog in parts
  (`[3-1] ERROR: ...`, `[3-2] STATEMENT: ...`) are one record each.
- The records of Laravel and PHP that nginx (`FastCGI sent in stderr: "PHP message: ..."`) and PHP-FPM (`child 12 said
  into stderr: "..."`) wrap in their own lines are read as in their own files, with exception, place and level. A PHP
  warning in the error log of nginx is now a WARNING, not an ERROR, and a fatal error is CRITICAL; with PHP-FPM each
  line of a stack trace was a record of its own. Of several messages of a request the most severe one is read.
- The output of Laravel's `queue:work`, `schedule:run` and `serve`, as supervisor, systemd or Docker collect it
  (`worker.log`), is read: `FAIL:App\Jobs\ChargeCard` is an ERROR, each job has a row of its own. The format of
  Laravel 8 (`[2026-12-29 10:00:01][812] Failed: ...`) is read too. Before, no record was found in it.
- `queue:work --json`, whose message is empty unless there is an exception, shows the status and the job:
  `success:App\Jobs\ChargeCard`.
- More programs are read without any option: klog and `logcat` (their year is found as for syslog), Redis,
  ClickHouse, SQL Server, Django's recommended format, CodeIgniter, PM2 with `--time`, AWS Lambda, Rust's
  `env_logger`, and the JSON of systemd (`journalctl -o json`), MongoDB, GELF, OpenTelemetry and Google Cloud.
- UTF-16 files (PowerShell's `>`) and colored logs are read. Before, a UTF-16 file only got a warning. The colors
  may start after a plain banner, as Spring Boot's do, within the first 8 KB. A container's log that PowerShell saved
  with `Out-File -Encoding utf8` starts with a byte order mark; it is read like any other.
- Logs that only write a time of day are read without any option: Logback's default and Serilog's console.
  Their dates are counted back from when the file was last changed, and a note on standard error says so. The
  log is read once more for this; other logs are not. From a pipe such a log is first copied to a temporary
  file, as with `--last`.
- `key=value` lines (logfmt: logrus, slog, go-kit, Prometheus, Grafana, Loki) and the two-line records of
  `java.util.logging` are read without any option.
- Go's standard `log` package is read without any option. It writes no level: a panic is CRITICAL, everything
  else INFO.
- Ruby's `Logger`, .NET's console logger (as text, with a `TimestampFormat`, and as JSON), cloud-init, and the
  `[System]` and `[Note]` lines of MySQL and MariaDB are read without any option.
- The exceptions of Java, Python, .NET, Node.js, Ruby (also Rails) and Go are read from the stack trace below a
  record, or from a JSON field (`exc_info`, `exception`, `stack_trace`, `error.stack_trace`, `@x`, `stack`,
  `stacktrace`, and the `err` or `error` object of pino, bunyan and Datadog): the class, and the innermost place that
  belongs to the application. These records are now grouped by them like Laravel's, no longer by the message
  alone. Go does not write the type of an error; its class is `panic` or `error`. The class of an uncaught exception in PHP's error log is read too; its pattern is now
  `Fatal error: Uncaught connection lost`, with the class in the location.
- PHP's and PHP-FPM's error logs, Apache's error log and text logs with a time and a level are read without
  any option: Logback, Log4j, Spring Boot, Tomcat, Python's `logging`, Gunicorn, Celery, loguru, Serilog, zap,
  slog, PostgreSQL, MySQL, Supervisor and others. The layouts are not listed one by one: between the time and
  the level only fields such as `[main]`, a number or ` - name - ` are allowed, so a sentence that begins with
  a time is not a record. The message is the name of the module and the text; lines without a level, such as
  stack traces, belong to the record before them. PostgreSQL may also write the session before the level, as it
  does on Debian, Ubuntu and Amazon RDS (`[812] shop@shop ERROR:`), and its JSON logs (`jsonlog`) are read too.
- Compressed logs are read as they are: `veylog laravel-2026-10-24.log.gz`. gzip, xz, bzip2, zstd and lz4 files,
  also from a pipe, and zip and tar files are recognized by their first bytes and decompressed while reading, without a
  library and without writing the text of a file to the disk. The report is the same as that of the plain file.
  A damaged or cut off file is an error with exit code 1, not a report of what could be read. Before, such a
  file gave an empty report and a warning.
- A zip or a tar (`.tar.gz`, `.tar.zst`...) with several files in it is read as if they were given one by one:
  `logs.zip/laravel-1.log` and so on, in the order of their records. From a pipe the files of a tar are read as
  one log. Directories and the files macOS adds are left out, and a `.gz` inside is
  decompressed too.
- syslog is read without any option: the traditional format, rsyslog's with ISO 8601 times and RFC 5424.
  The traditional format does not write the year; it is found from the date of the file, or from now for
  standard input and `--watch`. That is right for every record of the last year of the file. The message is
  the program and its text; the host name and the process number are left out. The level is the one the text begins
  with (`error: ...`, `ERROR ...`), otherwise that of the priority (`<34>`), otherwise INFO.
- JSON logs whose objects are written over several lines, or are in an array, are read like those with one
  object per line. An object that was cut off does not take the records after it with it.
- nginx and Apache access logs, the nginx error log and logs with one JSON object per line (zap, logrus,
  slog, pino, structlog, winston, Serilog and others) are read without any option. In an access log the
  message is the method and the path without the query, the level comes from the status (5xx ERROR, 4xx
  WARNING) and each status of a path has its own row (`response: HTTP 500`; `response` in JSON, only on
  those rows). Client addresses are not read. These lines are only looked for until Laravel's first
  record, so reports of Laravel logs do not change; such a file used to give an empty report and a
  warning.
- Spikes are marked strong or weak. A strong one could hardly be chance given the hour before it, and
  the pattern does not jump like that in many other parts of the log. No spike is left out, the order
  is the same and `--fail-on spike` still counts all of them. JSON has `spikes.strong` (how many), and
  `confidence` (`strong`, `weak`) and `weak_reason` (`recent_level`, `traffic`, `repeats` or null) in
  each `spike`. A spike is also weak when the records below WARNING rose as much, or when the pattern's
  counts vary that much all through the log: a pattern that comes in bursts is compared with its own
  highest bursts. In synthetic days, 97% of the strong spikes were real events.
- `--spikes` also finds problems that last: an error that rises slowly, or is logged every few minutes for
  hours without one slice standing out. They are strong rows of the same list, marked `sustained`, and say
  whether they were still going at the end of the log. For a pattern whose records come independently at a
  constant rate, the chance of one false sustained rise in the whole log is at most 1%. In synthetic logs,
  the share of long events that are found rose from 21–41% to 81–89%. `--fail-on spike` counts them, so it
  can now fail on a log it used to pass. In JSON each `spike` has `kind` (`jump` or `sustained`) and
  `ongoing`.
- The `<OTHER>` row, where records go that no longer fit in memory, lists up to five kinds of messages
  in it, with their level, exception class and count. The count says `at least` when earlier records of
  the kind may have been forgotten. JSON has `includes` only on that row.
- `--memory <file>` (`--hafiza`): remembers the error groups of earlier reports in a file and lists
  the ones seen for the first time, in every format. `--fail-on first-seen` (`--hata-ver ilk-kez`)
  exits with 3 when there is one, `--memory-read-only` leaves the file as it is. The file has
  patterns, exception classes and places, levels and times, no sample messages.
- Several files in one report: `veylog "laravel-*.log"`. veylog expands `*` and `?` in file names
  itself, reads the files in the order of their first records and never joins a line or a record
  across two files. JSON has `files` only then; a report of one file does not change.
- `--mask <NAME=REGEX>` (`--maskele`): your own masking rules, for values only your application
  has: `--mask 'ORDER=SP-[0-9]+'`. JSON has `patterns.masks` only then.
- `--safe` (`--guvenli`): a report to share. Only the words on a fixed list in the program are written
  from the log, everything else becomes `<*>`; files and the application's own classes are numbered
  (`<FILE-1>`, `<CLASS-1>`). What this guarantees, with proofs, and what it does not is in
  `src/safe.rs`. JSON has `"safe": true` only then. Cannot be used with `--memory`, `--watch` or
  `--tui`.
- A limit on memory: a log in which every record is different could fill it. What is kept of the
  messages now stops at 512 MB. Past it a new message of a known pattern is only counted there, new
  errors open rows from a reserve, and what does not fit is counted in one `<OTHER>` row. The
  counts of records, levels and times stay exact, and every format says that the limit was
  reached; JSON has `patterns.memory_limit` only then. Other reports do not change.
- Accuracy Lab: `loghub_scores` measures GA, FGA, PA and FTA on Loghub data that you download
  yourself. On the 14 sets of 2,000 records the averages are 0.857, 0.830, 0.716 and 0.662
  (`docs/accuracy-lab.md`, with what goes wrong).
- Rows that hold messages which may be unrelated say so. When there are too many different messages,
  the ones that no longer get a pattern of their own are put together in one row; until now that row
  looked like a single error. JSON has `patterns.mixed` and `"mixed": true` on the row only then.

### Security

- Secrets of known shapes become `<SECRET>` in patterns, values and samples, in every format and
  without an option: passwords in URLs, values after names such as `password`, `token` or `api_key`,
  `Bearer` and `Basic`, keys with a known prefix (`sk_live_`, `ghp_`, `AKIA`...), long random texts, 32 and more
  hexadecimal digits, also inside a longer key (`shpat_<SECRET>`), the addresses of Slack webhooks, the text of XML elements
  such as `<wsse:Password>`, what `var_dump` writes, and the values of `otp`, `pin` and `card_number`; in
  samples also IBANs and card numbers. A list of shapes misses the secret that looks like nothing:
  for a report that leaves your company use `--safe`.
- More of these shapes are found: `pass=` and `DB_PASS=`, `PHPSESSID=`, `_csrf=`, `password[]=`,
  `--password hunter2`, `password%3Dhunter2`, `Authorization: Token ...` and `ApiKey ...`, the random
  `code=` of an OAuth login, and the part of a password after a comma. Test results (`pass=3 fail=0`) and error
  codes (`code=404`, `code=E_CONN`) stay. A word that says how a token or a session is stays as well:
  `token=expired` and `token=revoked` were one row and are now two.
- `--safe` no longer stops with an error or shows a word of the log when an exception class is written with
  JSON escapes (`HTTP\u0020`...). It also hides surnames that are ordinary words, next to the rest of the
  name (`Sally Field`, `Mehmet Yavaş`, `Field, Sally`), no longer knows first names such as `metin`, and
  leaves out the last word of a message that was cut, which may be the beginning of a secret.
- Samples have what `--mask` hides as a placeholder too, and neither JSON nor the memory file has the
  regular expressions of `--mask` anymore, only their names (the file also a hash of the rule).
- A list as context (`Log::info('Login', ['ali'])`) no longer gets into the pattern where the
  formatter also writes the extra part.
- Invisible characters and those that change the direction of text are escaped in every format, all
  of them and not only the best known. In Markdown exception classes are code: a made-up class
  name such as `@someone` no longer notifies anybody on GitHub.
- A `<*>` written in a message is only text for `--memory`: nobody can make later errors count as
  known by logging one.
- `--memory` no longer takes a new error for a known one. A very general pattern such as
  `Import <*> <*> <*> <*>` made every message that fits it known, also a CRITICAL one after a day of INFO
  records: it was not listed and `--fail-on first-seen` exited with 0. Now at least half of the words must
  be the same, one of the two patterns must cover the other (`Card <*> user alice` no longer makes
  `Card locked user <*>` known), and an error is known only if it was seen as an error, a critical one only as a
  critical one. Memory files stay valid. And a temporary file left by a run that was killed no longer keeps later
  runs with the same process number, as in a container, from updating the memory.
- Logs written to slow veylog down no longer do: very long closure names took 946 MB and more for a
  log of 0.26 MB, thousands of parentheses in a token 3.3 s, a line of 64 KB with the name of a secret
  again and again (`cvv:cvv:cvv:`) 2.2 s, comparing with a memory file of 50,000 groups 11 minutes. Now the
  first three take 0.2 s or less, the memory file about one.

### Fixed

- The requests of an access log with more than a hundred different addresses were one row for each method and status:
  `GET <*>`. They have a row for each route now: `GET /cart`, `GET /product/<*>`, `GET /user/<*>/orders`. An address that
  causes all the errors, or a good part of the traffic, keeps its own row, and `--memory` finds an address that fails for the
  first time. Addresses with a file name (`/css/app.css`) are shown; they were `GET <PATH>`. Messages that are not
  requests do not change. With an older `--memory` file the rows of such a log are new once.
- The failures of different scheduled commands shared one row: `Scheduled command ['<PATH>' 'artisan' <*>] failed with exit
  code [<NUM>].` Each command has its own row now, so `--periodic` finds the schedule of each, and `--memory` reports a
  command that fails for the first time. The same goes for other messages that name an `artisan` command. A memory file
  of an older version keeps the shared row, which also covers commands that fail later: start a new file to have them
  reported.
- A message that is itself a JSON object (`Log::error($response->body())`, `Log::info($model)`) was taken for the
  context of an empty message: all of them shared one row without a text. The message is shown and grouped now;
  `--memory` reports such rows as new once.
- The same error has one row, and is not new to `--memory`, after a deployment to a new `releases/<number>/`
  folder when the log shows no `vendor` path.
- A query run with lists of different lengths is one pattern: `in (?, ?, ?)` is shown as `in (?)`, and
  `in (4, 8, 15)` as `in (<NUM>)`. Lists of words written in the query (`in ('new', 'paid')`) stay as they are.
  `--memory` reports such patterns as new once.
- In JSON logs, whose traces have no function names, an error whose line moved in a new release keeps one row when
  the path names the release (`releases/42/`). Lines are paired by their order in the file, and only when it leaves
  no doubt.
- Database errors without a place in the application, as in JSON logs without traces, are told apart by the column,
  table or constraint the database names: `column "a" does not exist` and `column "b" does not exist` shared one
  row. `--memory` and `--safe` do not use the name.
- An exception that follows another object in the context (`"user":"[object] (App\\User: ...)"`) is found.
- `public/frankenphp-worker.php` (Octane) and `bin/console` (Symfony) are not shown as the place of an error.
- On Windows, Monolog 3.10 (January 2026) and later write `/` for every backslash in a stack trace, also in the
  names of classes. The template of an error in a Blade view was not found then, an error behind a middleware was
  placed at the middleware's `$next($request)`, and JSON showed `App/Services/Cart->total`. `--memory` reports such
  rows as new once.
- `--since 15:00` in a log whose last record is at 00:10 matches no record, since a time alone means the log's last
  day. A note on standard error now says so and how to ask for the day before.
- One record dated in the future no longer moves the window of `--last` and `--since 15:00` to itself: a record more
  than a day later than the last change of the file is not the end of the log. A note on standard error names it.
- The lines of a container whose program writes only the time of day (`10:00:01 ERROR ...`) get the day the
  container wrote them, not one counted back from the date of the file.
- A line with a time but no level, such as `[2026-12-30 10:00:00] application started`, no longer hides the
  records of other programs after it. At the start of a log all of them were lost, in the middle those after it,
  without a warning. `docker logs -t` is also recognized when the program first prints a banner. Lines that look
  like records of another program but follow a Laravel line in a mixed log are now reported on standard error.
- A record after bytes that are not valid UTF-8, which an interrupted write can leave at the start of a line, is
  read. It was counted as a line of the record before it, whatever its level.
- In the HTML report the columns that hold a sentence (evidence, frequency, spike, schedule) were squeezed to a few
  letters a line, which made a row up to four times as high as it is now.

### Changed

- `j`, `n`, `G` and `g` in `--time-format` also read a single digit that is padded with a space instead of a zero, as C
  programs write it (`Nov  7`).
- In the JSON of `--compare`, the `p_value` of `new` and `gone` rows is now the chance by time slices. It was the
  chance that all records fall into one half if each of them came on its own, which is far too small for records that
  come together.
- The estimated number of distinct messages (`≈`, above 262,144 of them) is never higher than the number of records
  or lower than the number of masked messages.
- An error in a view that was published from a package (`resources/views/vendor/...`) has that view as its place.
  These files belong to the application; they were taken for Composer's, and errors of different views were one row.
- Logs are read on several cores, eight at most: a log of 10 GB takes half the time on a machine with four, and
  100 GB took 6.5 minutes instead of 13.4. The lines are split, parsed and masked side by side in pieces of 1 MB;
  the patterns, the counts and the memory limit still follow the log record by record, so every report is the
  same as with one core. On four cores it takes up to 31 MB more memory, and more processor time in all: 3 to 17%
  from a pipe, 42 to 47% from a disk. `--watch` and logs of less than 256 KB are read on one core; `taskset` and
  the limits of a container are respected.
- HTTP errors with different status codes, and failures of different queue jobs, have rows of their own.
  `HTTP request returned status code 404` and `500` from the same place used to share one, and so did
  every job's `has been attempted too many times`. The status is written next to the class:
  `RequestException 404`; JSON has `http_status` in `exception` only then. A pattern with several
  statuses can now have several rows, which `--compare` and `--top` count apart. A `--safe` report
  has neither: both are values of the log.
- Memory no longer grows with the number of records. After the first tens of millions the records are
  kept as summaries, one for each group: how many, the first, the earliest and the latest.
  All counts and times, `--compare` and `--spikes` give the same numbers as before. Only when a log is
  grouped in two passes and its patterns still change that late can a record on the border be counted
  in another row. `--watch` still keeps every record. An ordinary log of 100 GB took 80 MB instead of
  1,372, in the same time (`docs/BELLEK-ANALIZI.md`).
- Faster reports: 16% fewer instructions on an ordinary log. The lines of stack traces were searched
  for the fields of a JSON record in a costly way, and the search for what to mask looked closely at
  every character of a message. No report changes.
- Less memory for logs with very many records. The time and the group that are kept for each
  record take one byte instead of two when the record is in the same second as the one before it,
  which is most records of a large log. They are kept in chunks of 1 MB, so growing no longer
  copies them. No report changes.
- Rare severe errors keep their own rows inside a flood of other messages. In a full Drain leaf
  each level now has a guaranteed share and an overflow cluster of its own, and the memory reserve
  opens in steps: INFO can fill a quarter of it, WARNING half, ERROR three quarters, CRITICAL and
  above all of it. Before, 200,000 different INFO and ERROR messages of one length left 6 of 200
  rare CRITICAL patterns in the report. Logs that fill no leaf and do not reach the memory limit give
  the same report as before.
- A rare error in a flood of its own level gets its own row. It used to be counted in the mixed row,
  because nothing told it from the flood. After reading, three kinds of messages are taken out of a mixed
  row: those that share most of their words and differ in the others, all in one row (an error that writes a
  name into its message); those that are repeated more than the flood; and those written in other words. None is
  taken out where chance alone explains it. In a flood of 200,000 errors, 200 of 200 rare errors seen twice
  now have a row; it was 1. A message seen once in the flood's own words still cannot be told apart. Reports
  without a mixed row do not change.
- Up to 50,000 different ERROR and CRITICAL messages seen more than once, and 10,000 seen once, get
  their own rows even when their level has filled its share of the pattern tree. What a level gets is
  decided while reading, when nobody knows what will come; the room that is left at the end now goes
  to them. Of 10,000 different CRITICAL messages 1,003 had a row, now all of them do. When there are more,
  they share the rows, the most frequent ones first, and the rows end gradually instead of all at once. Reports
  without a mixed row do not change. Of tens of thousands of messages with hundreds of words each only some get
  a row: comparing them all would take minutes.
- A severe error that fits a loose pattern gets its own row. One CRITICAL in 150,000 INFO records of
  `Job <*> <*> <*>` made the row look like 150,001 CRITICAL records and was itself not to be seen. Only for
  patterns with more wildcards than words, and when the more severe records are at most one in twenty.
- The memory limit also holds when messages seen before come back with a more severe level. In a full leaf of the
  pattern tree each could open a row of its own past the limit and its reserve; now the records that do not fit
  are counted in `<OTHER>`, with their level, like any other. Logs that do not reach the limit do not change.
- 10,000 records in which every word is new take 0.2 s of processor time instead of 5.5.
- Bringing two patterns together takes time in proportion to their words. For messages of 4,096 words it is
  14 times faster, for ordinary ones about 10%; the reports are the same.
- All changes together, an ordinary log takes about 5% more processor time than in the middle of December,
  mostly for the search for secrets (`docs/BENCHMARK-RAPORU.md`).
- A pattern keeps what is constant around a variable: `Login user=<*>, ok` instead of
  `Login <*> ok`, `Undefined array key "<*>"` instead of `Undefined array key <*>`. The listed
  values are without it: `price` instead of `"price"`. This changes `pattern` and `variables` in JSON
  too; a script that looks for a pattern by its text may need the new one.
- Grouping makes fewer mistakes, found by measuring on Loghub: requests with different HTTP methods
  are different events, two messages are not merged because of a masked value alone, and a first
  word with a masked value in it (`db-1.eu:3306`) no longer keeps the same message apart.
- Masking knows the sign of a number (`delta=-5`), hexadecimal numbers (`0x7ffd4a`), the long number
  at the end of an identifier (`job_1537864556`) and a list of IP addresses (one `<IP>`).
- Logs with very many different messages are summarized about twice as fast: 400,000 records 7.3 s →
  3.6 s of processor time. Other logs take as long as before or up to 5% longer (`docs/benchmarks.md`).
- New design for the HTML report and `--tui`, made for reading: a quiet desk in three columns instead
  of a kilim (`docs/tasarim-katalogu.md`). Every level has a soft color, a word and a shape. The
  report opens with the totals, the first three groups to look at with the number of severe records,
  and a timeline: a lane for every level with its share of the records, and every group as a number
  where it was first seen. Pressing a group or a number goes to its row. In the list the message
  comes first, in a larger type and up to three lines, with its placeholders set apart; with
  `--compare` the groups that are new, increased or gone are marked. On a phone every group is a
  small page instead of a row that has to be moved sideways. The details of the selected group are
  to the right of the list. The page is dark unless the reader chooses the light theme or the
  system's. In `--tui` every row starts with an edge, in a color from WARNING on,
  instead of a strip with the shares of all levels, the numbers of the levels are above the list
  where there is room, and the title of the tracks has the hours at both ends of the range. The keys
  and the other formats do not change.
- The HTML report does more: buttons for the levels, of which several can be on, and with `--compare`
  for the new, increased and gone groups; two handles on the timeline that choose a time; `Copy` for
  the selected group as text; the search and the filters stay beside the list on a wide screen;
  `Ctrl K` for the search and `↑` `↓` from group to group.
- Sorting the page of a report with 20,000 groups takes about 0.01 seconds instead of 0.4: only the
  listed rows stay in the document.
- `--compare` no longer lists every pattern as increased when only the traffic did. A night in the first half, or one
  record left from weeks ago, made all of them "more frequent". The general increase is measured from the patterns below
  WARNING and written in the report; an increased pattern rose at least twice beyond it. A log without such records
  lists them all as before, because then it could be an outage. Records that come in bursts count as few events, and
  the limit gets stricter with the number of patterns, so that at most 5% of the listed ones are chance on average. On
  synthetic logs of 300 patterns with ten times more traffic by day 186 wrong rows became 0, with bursts of five 25
  became 0.4; of the real fourfold increases 79% are found instead of 85%, with bursts 46% instead of 74%. JSON has
  `overall_factor`, `overall_is_traffic`, `required_factor` and `false_discovery_rate` in `comparison`.
- With `--level`, `--compare` splits the time of the whole log, not only that of the records shown. A quiet morning before
  the first error counts, and a moment after the last error is not "outside the log" any more.

## [0.4.0] - 2026-12-25

Prepared but not published: the latest release is 0.3.0.

### Added

- Semantic codes (experimental, off by default, not reachable from the command line):
  `drain::Settings::semantic_codes` keeps HTTP statuses, SQLSTATEs, database driver codes, cURL
  errors and SMTP replies out of number masking, recognized by their context only (`status code
  404`, `SQLSTATE[HY000] (1205)`, `cURL error 28`, `SMTP error 550`; not `User 404` or `port
  500`), and Drain lets a message join only a cluster with the same codes, in both passes and in
  overflow clusters. Measured with the Accuracy Lab (`semantic_codes_experiment`); the default
  engine, its output and the accepted baseline are unchanged.
- Structured context (experimental, off by default, not reachable from the command line,
  independent of semantic codes): `drain::Settings::structured_context` keeps the status of an
  access log line (`"GET /orders/15 HTTP/1.1" 200`) and the event fields of a JSON written with
  spaces (`"rule": "required"`, `"status": 409`) like semantic codes, and counts a JSON object
  written without spaces as one variable token, so an extra or reordered key does not split an
  event. Measured with the Accuracy Lab (`structured_context_experiment`,
  `semantic_and_context_experiment`); the default engine, its output and the accepted baseline
  are unchanged.
- `--tui` (`--arayuz`): browse the report with the keyboard instead of printing it, in English
  or Turkish. Search patterns, exceptions, files and functions while typing, change the order,
  open the details of an error; the unmasked sample stays hidden until asked for. With
  `--watch` the screen follows a growing or rotated file; Space pauses the screen while reading
  goes on. `--compare` and `--spikes` give a usage error with it. Adds Ratatui (with its Crossterm backend) as a dependency. Reports
  without `--tui` do not change.
- `--format html` (`--bicim html`): the report as one self-contained HTML file for the browser,
  in English or Turkish: totals and levels, the groups with search, level filter, sortable
  columns and details, `--compare` and `--spikes`; light and dark theme, small screens, print. It
  contacts no address and can be read without JavaScript. Sample messages, the values behind
  `<*>`, stack traces and directories outside the project are not in the file. Not available
  with `--watch` and `--tui`. Adds no dependency; the other formats do not change.
- One design for the two interfaces, described in `docs/tasarim-katalogu.md`: the report as a
  kilim. A woven border shows the share of every level, each level has its own motif, and every
  group has a thread from its first record to its last on one time axis; in the HTML report the
  time of `--compare` crosses all threads. Nothing is drawn that is not a number of the report,
  and the numbers are written as text too. In `--tui` the panel the keys act on has its name in
  brackets under a heavy line, `Tab` switches between the list and the details when both are
  visible, the details stay below the list from 60×20 on instead of covering it, paths break
  after a directory, and the header shows the time of the last record. In the HTML report the
  details of the selected group stay on the left of the list from 1200 px on; the palette, focus
  and control borders are measured for contrast; equal totals are written once. The HTML file
  holds no more data than before. Text, JSON and Markdown output do not change.
- `--fail-on` (`--hata-ver`): exit with code `3` after writing the report if any of the given
  comma-separated conditions holds: a level (`--fail-on error`: any record at ERROR or above),
  `new` and `increased` (rows of `--compare`) or `spike` (rows of `--spikes`). The conditions
  that held are written to standard error; the report itself does not change. A condition that
  needs `--compare` or `--spikes` without it is a usage error, and so is `--fail-on` with
  `--watch`. Lets a CI or deploy step stop on the report without `jq`.
- Accuracy Lab (test-only): measures masking and Drain clustering on a versioned, labeled,
  synthetic dataset (`tests/data/accuracy_lab/v1`, labels pending human review) in several input
  orders, with pairwise, exact-group, template, rare-group and critical-case metrics, a
  versioned JSON and Markdown report, and a baseline comparison. The binary, its output and the
  clustering are unchanged. See `docs/accuracy-lab.md`.
- Accuracy Lab hardening (test-only, Faz 01.1): a fail-closed quality gate that validates the
  baseline and the current report (complete run matrix, no duplicate or unknown runs, every
  metric and critical case, consistent ratios, matching digests) and reports separate execution,
  dataset review, baseline review, comparison and overall statuses; JSON files with a key
  written twice are rejected; a `REVIEWED` baseline needs a clean commit and a review record; a
  separate second-pass experiment set (`second-pass-v1`) where Drain's second pass really runs;
  a source-format fixture (`source-formats-v1`) that measures the real reading path on raw
  Laravel and Monolog logs; review worksheets and a labeling-policy v2 decision table under
  `docs/review/`. The v1 dataset, its baseline, the historical accuracy test and the binary are
  unchanged; a missing metric in a comparison is now `INCOMPARABLE` instead of `CHANGED`.
- Accuracy Lab (test-only): the baseline of the source-format fixture now records the commit and
  the state of the tree it was measured on, the digests of its payload and its fixture, and a
  review record once accepted, under the same rules as the baselines of the datasets. Before, it
  could not be accepted at all. The measured numbers are the same.

- A file in which no record is found and which is compressed in a way veylog cannot read (7z, rar) now gets a
  warning that says so and what to do, instead of the advice to describe its format with `--pattern`. The
  report and the exit code do not change.
- `--html`, `--json`, `--markdown` and `--md` are still unknown options, but the error now
  suggests `--format html` and so on.

### Security

- A stack trace with thousands of closures nested in one another (`{closure:{closure:...`)
  overflowed the stack and ended veylog: a 0.6 MB log was enough with a stack of 1 MB, as on
  Windows, and a 5.6 MB log with the 8 MB of Linux. Nothing but the report was lost, but whoever
  can write to the log could stop it from being read. The nesting is now followed with a loop;
  800,000 levels are read with a stack of 1 MB.
- `serde_json` 1.0.154 → 1.0.157 (RUSTSEC-2026-0649, -0650, -0659). Only the tests use it; it has
  never been part of the binary.
- A new workflow checks `Cargo.lock` against the RustSec advisories every week and whenever it
  changes. The release workflow, which can write to the repository, now pins its actions to
  commits instead of tags.

### Fixes

- Damaged Monolog JSON lines (a full disk, a process killed while writing) hid records. A cut
  line was taken for a continuation of the record before it, and the next record, written to the
  same line because the line break was missing too, was lost with it. Such a line is now split:
  complete records on it are read as usual, and a cut one after a JSON record is a record of its
  own, with the fragment (at most 1 KB) as its message and the time of the record before it. Its
  level is read from the fragment if it is there; otherwise it is ERROR if an exception starts in
  its context and WARNING if not. NUL bytes at the start of a line, in text logs too, no longer
  hide the record after them. With `--watch`, a JSON line that arrives in two halves is waited
  for longer before it counts as cut. A complete record quoted in a plain line of a JSON log
  counts as a record too, since it cannot be told from one glued to that line. Logs without such
  lines give the same report.
- IPv6 addresses are masked as `<IP>`, like IPv4 addresses. Before, only their groups of decimal
  digits were (`2001:db8::8a2e:370:7334` → `<NUM>:db8::8a2e:<NUM>:<NUM>`), so the rest of an
  address could stay in the pattern of a shared report, and a pattern with several addresses had
  `<*>` in their place, with the brackets and the port (`tcp://[::1]:6379`) lost in it. Names
  with PHP's `::` are not taken for addresses. Patterns of messages with IPv6 addresses change.
- Characters that change how text is displayed without being control characters reached the
  terminal and Markdown unchanged: bidirectional overrides and isolates (U+202A–U+202E,
  U+2066–U+2069, U+200E, U+200F, U+061C), the zero-width space (U+200B), the word joiner
  (U+2060) and a BOM inside the text (U+FEFF). A log message could use them to make a pattern
  or a sample read like a different one ("Trojan Source", CVE-2021-42574). They are now
  written as `\u{202e}` in text and Markdown output and escaped as `\u202e` in JSON, which
  reads back unchanged. ZWJ and ZWNJ (U+200D, U+200C), which shape emoji and scripts such as
  Persian, are left as they are.

- JSON output wrote the values of variable positions (`patterns.rows[].variables[].values`)
  with Turkish placeholders, such as `varchar(<SAYI>`; they now use the English ones
  (`<NUM>`), like the patterns. Placeholders are now kept in English internally and translated
  only for the Turkish interface.

### Performance

- Reading is faster on all but one of the measured logs, with the same output and the same
  memory: 41% less time for a million similar records, 19–28% less for realistic Laravel logs,
  about 65% less for long messages, and 45% less for 20,000 messages that nearly all differ.
  Malformed logs take about the same time. Masking looks at a message once and runs only the
  rules it has a sign of; numbers are found without a regular expression; splitting text in
  stack traces and headers is cheaper; and a message is held against short hashes of a full
  leaf's patterns before their text is read. A million different messages are summarized in 27
  seconds instead of 188. See `docs/benchmarks.md`.
- Drain gives a candidate cluster up as soon as it can no longer pass the similarity threshold
  or beat the best cluster found so far. The clusters are the same as before. On
  high-cardinality logs (almost every message a new pattern) clustering is 22–36% faster with
  10k–50k records; the gain shrinks with size and is not measurable at 1M records. Memory use is
  unchanged. See `docs/benchmarks.md`.
- Drain reads a candidate pattern's tokens only when it needs them: tokens of different lengths
  are not equal, and a differing token is only looked at when the message's token has a digit or
  is code-like. Whether the message's tokens have digits is found once per message instead of
  once per candidate. The clusters are the same as before. On high-cardinality logs a whole run
  takes 34% less time with 300k records and 26% less with 1M records; on the other workloads
  the instruction count changes by less than 1%. Memory use is unchanged. See
  `docs/benchmarks.md`.

### Other

- The source code is being translated to English: module names, identifiers, comments and
  tests.
- Benchmarks and an accuracy baseline: `cargo bench` (criterion, dev-dependency only) measures
  masking and Drain on deterministic workloads and the binary end to end;
  `scripts/measure_memory.sh` records wall time and peak memory; `tests/accuracy.rs` scores
  clustering against a labeled set of 182 messages (pairwise precision, recall, F1, false
  merges, false splits, template accuracy) and asserts the measured baseline. See
  `docs/benchmarks.md`.
- Accuracy Lab (test-only): the quality gate computes the numerator of every metric again from the
  findings of the run and the dataset, so an edited exact group, record grouping, legacy template,
  rare group or singleton count no longer passes as a valid report.
- `src/drain.rs` is split into `src/drain/` by responsibility (tree, cluster, similarity,
  token shapes, tests). No change in behaviour: the golden outputs, the unit tests and the
  accuracy baseline are unchanged.

## [0.3.0] - 2026-10-28

### Changed

- **Breaking:** the interface is now in English by default. Turkish is selected with
  `--lang tr` (`--dil tr`) or the new `VEYLOG_LANG=tr` environment variable; `VEYLOG_DIL=tr`
  keeps working, and `VEYLOG_LANG` is read first when both are set. The English help says
  how to get the Turkish one.
- **Breaking:** JSON output is now in English: field names (`patterns.rows`, `level`,
  `count`, `exception.method`, `spikes.count`...), fixed values (`location`: `method` or
  `line`; `sort`: `severity`, `count` or `newest`; `time_zone.source`: `option` or `log`),
  the placeholders in patterns (`<NUM>`, `<PATH>`, `<EMAIL>`, `<TIME>`) and the name of
  standard input (`<standard input>`). JSON is still the same in both interface languages.
  Every old name and its new one are listed in
  [docs/cikti-bicimleri.md](https://github.com/Veysel440/veylog/blob/main/docs/cikti-bicimleri.md#eski-alan-adları).

### Fixes

- On Windows, standard input from a pipe (`type laravel.log | veylog --last 1h -`) was taken
  for a regular file and could not be read again: with `--last` and time-only bounds the
  report came out empty, and `--spikes` samples fell back to the first record of the
  subgroup. The type of standard input is now checked with `GetFileType` on Windows.
- On Windows, `--watch` did not notice a log rotated by renaming when the new file was not
  shorter than the old one: NTFS gives a file created under the same name within 15 seconds
  the creation time of the old one (file name tunneling). Files are now compared by volume
  serial number and file ID.

### Other

- The README and this changelog are now in English; the Turkish README is `README.tr.md`.
  The package description on crates.io is in English, and its keywords include
  `log-analysis` and `monolog`.

## [0.2.0] - 2026-10-28

### Memory and speed

- The log is streamed line by line; the file is never loaded into memory as a whole. Memory
  grows with the number and length of distinct messages rather than with the file size: a
  2 GB log is summarized with 27 MB instead of 4 GB, a 500 MB log with 16 MB instead of
  976 MB.
- Faster reading: the 2 GB log is summarized in 15 seconds instead of 36, the 500 MB log in
  3.8 seconds instead of 8. Valid UTF-8 lines take a fast path; masking and Drain got faster
  with the changes below.
- Record times and subgroups are kept in compressed columns (delta, zigzag and LEB128
  encoding): 2–3 bytes per record.
- Records are clustered while they are read, in log order. When a message repeats and the
  part of the tree for its length has not changed, Drain's previous result is reused
  (versioned cache); the result is the same as clustering every record with a search. If
  Drain needs a second round, records are re-clustered from the columns; the input is not
  read again.
- Drain's patterns no longer store their tokens separately: the masked message that opened a
  cluster is shared with the store, and 8 bytes are kept per token. A 34 MB log of 1,500
  exceptions, each carrying a different batch SQL query, is read with 208 MB instead of
  421 MB.
- When a spike needs a sample, the record is read again from the file (sparse index). The
  masked message and the level of the record read are checked: if the file was rotated in the
  meantime, a wrong record does not become the sample, and a warning is written.
- Standard input from a pipe is copied to a temporary file while it is read, if it has to be
  read again (`--spikes`, a filter resolved relative to the end of the log); the file is
  deleted right away, does not stay on disk, and on Unix only its owner can read it.
  Standard input redirected from a file (`veylog - < laravel.log`) is not copied; the file
  itself is read again. If the copy is only needed for spike samples and cannot be created or
  written (disk full), a warning is written and the report is still produced.
- Beyond 262,144 distinct raw messages, their number is estimated with HyperLogLog (64 KB,
  ±0.4%, Ertl's unbiased estimator). The text output prefixes the number with `≈`; JSON has a
  new `ham_mesaj_yaklasik` field. The estimate never drops below the exact count reached
  before it.
- Limits against huge lines and records: at most 256 MB of a line is read; the first 1 MB of
  a header line and of a JSON record's message, and the first 64 KB of a message, are used;
  at most 256 MB and one million continuation lines of a record are kept. In JSON lines, only
  the fields a record needs (`message`, `level_name`, `datetime`, the context's `exception`)
  are built. A 300 MB file without line breaks is read with 262 MB, a single 100 MB header
  line with 102 MB, and a 50 MB JSON line carrying a huge array in its context with 52 MB.

### Filters

- `--level warning`: only records at this level and above.
- `--since` and `--until`: only records in a time range (start inclusive, end exclusive). A
  time of day alone means the log's last day.
- `--last 2h`: the end of the log, going back from the newest record. Duration units: `s`,
  `m`, `h`, `d` (or `sn`, `dk`, `sa`, `g`); they can be combined: `1h30m`.
- Filters narrow the patterns, levels, time range, comparison and spikes; the file's line and
  record counts do not change. The `Filter` line in text and Markdown, and the `filtre` object
  in JSON, are written only when a filter is given. Records outside the filter are neither
  masked nor clustered: the last two hours of a 500 MB log are summarized in 1.8 seconds.
- `--last` and time-only bounds require knowing where the log ends: the log is scanned once
  beforehand, and standard input from a pipe is copied to a temporary file during that scan.
  If the log has no records, these bounds are not resolved; an unresolved bound is `null` in
  JSON.
- If the start is not before the end, the filter's range is empty: a usage error, exit
  code 2.

### Time zones

- Time zones in record timestamps (`+03:00`, `Z`) are taken into account: all times are
  compared and shown in a single zone, the report's time zone. The log of an application that
  crossed a daylight saving change, or whose time zone was changed, sorts correctly;
  durations, comparisons and spikes do not shift.
- `--timezone +03:00`: the report's time zone. By default it is the zone of the first record
  that has one; records without a time zone are counted in it. Times given to the filters and
  to `--compare` are in this zone too.
- A `Time zone` line in text and Markdown output: the report's zone, how many records were
  converted from another zone, and how many had no zone. In JSON, a `saat_dilimi` object;
  `null` if the log has no zones and none was given.
- Times are written in one format everywhere: `2026-10-24 14:03:11`. 0.1.0 showed the time
  range and the pattern times in JSON as written in the log
  (`2026-10-24T14:03:11.123456+03:00`).
- A line with a time zone that does not exist (`+25:00`) is not a record header.

### Log formats

- Exceptions turned into text by `Log::error($e)` are read: the class, the location where it
  was thrown and the stack trace come from PHP's exception text
  (`RuntimeException: ... in file:line`, `Stack trace:`, `Next`). The record's message is the
  exception's message; the same error logged with `report($e)` lands on the same row. When
  previous exceptions are written with `Next`, the outermost exception, the one that was
  logged, is used. Text with a description is recognized too:
  `Log::error('Payment failed: ' . $e)`.
- `--pattern`: a custom line format. A Monolog format string (`format` in
  `config/logging.php`) is turned into a regular expression; a regular expression with named
  groups can be given as well (`time`, `message`; optionally `level`, `context`, `channel`).
  JSON lines are read with any format.
- Levels read with a pattern also accept other tools' names and abbreviations: `WARN`, `ERR`,
  `FATAL`, `TRACE`; Serilog's `VRB`, `DBG`, `INF`, `WRN`, `FTL`; .NET's `fail`, `dbug`;
  Java's `SEVERE`, `FINE`. Unambiguous prefixes of at least three letters of these names
  (`ERRO`, `NOTI`, as shortened by Monolog's `setMaxLevelNameLength`) and Monolog's numbers
  (`%level%`) are read too. Lines that match the pattern and the time but have an
  unrecognized level are counted and reported in a warning.
- `--time-format`: the timestamp's format as a PHP `date()` string (Monolog's
  `dateFormat`): `d.m.Y H:i:s`, `d/M/Y:H:i:s O`, `U`. It also works with Laravel's line
  format.
- A warning is written if no line starts a record.
- Class names and paths are unescaped from JSON while reading: on Windows, the same error
  written in the context (`\\`) and in exception text (`\`) gets the same fingerprint.
- When a spike's sample is read again, the record is gathered with its continuation lines:
  the message of exception text is in the continuation lines.

### Line-independent fingerprints

- An error's location is the file and the function that encloses the line:
  `app/Services/SepetHesaplayici.php:88, toplam()`. If a deploy adds lines at the top of the
  file, the same error stays on the same row of the table, and `--compare` does not count it
  as gone and new. The function is the one called on the next line of the stack trace. For
  an `ErrorException` raised from a PHP warning, the location where it was thrown also
  appears in the stack trace; its function is that line's.
- The identity uses the function's name without its class; the file is already part of it.
  PHP writes a trait method with the name of the class that uses it
  (`App\Models\Product->save()`, `App\Models\Order->save()`): an error in a trait is still a
  single row.
- The line shown is that of the error's newest record: the current line if the code changed.
- Closures are told apart by the function that defines them: `{closure:store()}`. The
  function is read from the closure's name in PHP 8.4
  (`{closure:App\Services\OrderService::store():12}`); for earlier versions it is taken from
  the stack trace: the function of the first frame further out in the same file. Closures in
  route files are written as `{closure}`.
- Code at the top level of a file (an included file, a script) is not inside a function; its
  location is identified by its line.
- Records whose stack traces carry no calls (Monolog's JSON stack trace, a collapsed stack
  trace) learn their function from the other stack traces in the log: JSON and text records
  of the same error merge. A line seen in two different functions is not used.
- `--location line`: file and line, as in 0.1.
- In JSON output, the `istisna.metot` (full name of the function) and `kaliplar.konum`
  fields; in Markdown, the function in the location cell.

### Categorical positions

- Code-like values are recognized by their shape: namespaced class names
  (`App\Jobs\SendInvoice`), upper-case constants (`ORDER_CREATED`), camelCase and snake_case
  identifiers, PHP variables (`$product`), dotted or colon-separated names
  (`payment.failed`, `rates:update`), and single words in single or double quotes
  (`'price'`). When two messages differ only in two code-like values of the same shape, the
  difference relaxes the threshold the way differences with digits do:
  `Job completed: App\Jobs\SendInvoice` and `Job completed: App\Jobs\SendEmail` merge into one
  pattern without waiting for 100 different jobs. Ordinary words (`Payment received`,
  `Payment declined`; queue names, status words) stay apart as before, and the limit of 100
  distinct values still applies to them. Code-like leading tokens go to the tree's shared
  `<*>` branch, like tokens with digits.
- The report lists the five most frequent values of every `<*>` position with their counts,
  and the rest as `+N more`: the `values:` line under the pattern in text (values that do not
  fit wrap to the following lines), the `Values` column in Markdown, and the `degiskenler`
  array of each row in JSON (`konum`, `degerler`, `baska`). Values are counted at report time
  from the masked messages in the store, so no extra memory is needed. The values of patterns
  merged by syntax, such as `User <NUM> logged <*>`, become visible too.
- A new sample log, `ornekler/kuyruk.log`: job classes, event names and status constants.

### Live watching

- `--watch`: the log is read to the end and the report is written; then appended records
  keep being read and the report is redrawn as new records arrive. The input is not read
  again: the store keeps its reading state and each redraw processes only the new bytes; if
  Drain finds a variable position, the records are re-clustered for that redraw. A status
  line shows the file, the interval, the number of records and the time of the newest one.
- In a terminal, the screen and the scrollback are cleared at every redraw; the status line
  and warnings are below the report, so they stay visible even when the report is longer than
  the screen. On the legacy Windows console, the escape sequences that clear the screen are
  enabled by the program. When the output goes to a file or a pipe, redraws are written one
  after another, separated by a divider line.
- `--interval 500ms`: how often the input is checked, and the shortest time between two
  redraws (2 s by default; between 100 ms and 1 h). Durations gained the `ms` unit.
- The last record read is committed when the next record header arrives or when the input
  stays quiet for one interval: a record whose stack trace arrives in several writes is not
  split. Reads cut in the middle of a line are held back too; when the input is quiet, a line
  without a line break is read as well. A report drawn at a quiet moment is therefore the
  same as summarizing all the bytes received so far in one go (in logs with many variable
  positions, patterns can rarely differ, because positions are learned piece by piece). The
  last record of a file that has not changed for a while appears in the first redraw.
- Rotated logs (logrotate, `copytruncate`) are detected and read from the start; earlier
  records stay in the report, and the status line says `rotated`. The old file is first read
  to its end, so records written just before the rotation are not lost. The sparse index
  also keeps the records' sequence numbers; records of the new file are read again at their
  positions in the new file.
- In watch mode, time filters are a sliding window: `--last 1h` is applied at every redraw
  relative to the newest record read so far; as in a one-off run, the newest record is found
  among the records that do not match the level filter too. If the range becomes empty as
  the log moves on, the window has no records and watching continues. Samples of subgroups
  whose first record is outside the window are kept between redraws.
- Standard input can be watched (`tail -f laravel.log | veylog --watch -`): when the input
  ends, the final report is written and the program exits. The temporary copy kept for
  `--spikes` samples is dropped when it exceeds 256 MB.
- `--watch` works with the text format only; with `--format json`, `--format markdown` or
  `--compare` it is a usage error.

### Interface language

- `--lang en` (`--dil en`) or `VEYLOG_DIL=en`: the help, the text report, Markdown, warnings
  and error messages are in English. In English, the decimal separator is a dot (`0.7`), the
  percent sign comes last (`1%`), durations read `2 h 30 min`, and nouns are singular or
  plural by count (`1 record`, `3 records`). Placeholders in patterns are shown in English:
  `<NUM>`, `<PATH>`, `<EMAIL>`, `<TIME>`.
- Every long option has an English name that works in either language: `--threshold`,
  `--location`, `--top`, `--all`, `--sort`, `--format`, `--compare`, `--spikes`, `--level`,
  `--since`, `--until`, `--last`, `--timezone`, `--pattern`, `--time-format`, `--watch`,
  `--interval`, `--lang`. So do the values: `severity`, `count`, `newest`, `text`, `method`,
  `line`. Typo suggestions are drawn from the names in both languages.
- The language is chosen before the arguments are parsed: the message for a mistake that
  comes before `--lang` is in the chosen language too. An unrecognized `VEYLOG_DIL` value is
  reported in both languages.
- JSON output is identical byte for byte in both languages: field names, values and
  placeholders do not change; when reading from standard input, `dosya` is
  `<standart girdi>` in both.
- The Turkish help text starts by saying how to get the English help.

### Command line

- Values are case-insensitive: `--format JSON`, `--sort COUNT`, `--location LINE`, and in
  Turkish `--sıralama ÖNEM`.
- Short options also take their value after `=`: `-n=20`.
- Long options written with a single dash (`-all`) and short options with the wrong case
  (`-v`) get a suggestion: `--all`, `-V`.

### Fixes

- The message is separated from the context where the context starts as valid JSON: inline
  JSON inside a message (`Payment {"amount":50} approved`) stays in the message. 0.1.0 cut the
  message at the first ` {"`: the part after the JSON went to the context, and different
  events merged into one pattern.
- An empty context and extra at the end of a message (`Queue full [] []`, written by a
  Monolog format set up with `formatter_with`) are not part of the message: the same message
  with and without context lands in the same pattern.
- Masking: a backtick after a URL is not part of the URL (Guzzle's
  `` `POST https://...` resulted in ``); a path that continues after an extension
  (`/api/v1.2/products`) is not a file path; a `name@version` whose domain does not end in a
  part starting with a letter (`laravel/framework@11.9.2`) is not an e-mail address.
- Word boundaries and digits in masking are ASCII: a log of 400,000 records with Turkish
  messages is read in 0.7 seconds instead of 1.7. The only difference is for digits attached
  to a non-ASCII letter: the digit in `Sipariş5` is now masked.
- In Drain, once a leaf reaches 1,000 clusters, new messages that resemble no cluster are
  gathered in the leaf's overflow cluster. Messages whose positions each take few values but
  whose combinations are countless (`<name> <action> <object>`) made every new message be
  compared with all clusters, so the time grew with the square of the number of messages:
  40,000 such lines are read in 1.7 seconds instead of 33.
- The location where an exception was thrown is read correctly in projects whose path
  contains parentheses (`C:\Program Files (x86)\...`) or ` at `; 0.1.0 cut at the first `)`
  and moved the location to the calling line.
- If the project is under a directory named `vendor` (`/home/ali/vendor/shop`), the root is
  found correctly: every `vendor` in the paths is a candidate, and the root is the candidate
  that has an entry point or application code under it. 0.1.0 took the part before the first
  `vendor` as the root and found the location of no error.
- The root of exceptions whose own paths do not contain it is found without walking all the
  roots in the log: a log with thousands of roots (the directories of zero-downtime
  deployments) and thousands of such exceptions is read in 0.3 seconds instead of 15.
- In comparisons, the first and the last record of the log are left out of the test: they
  define the boundary of the halves and do not fall at random. A pattern carrying the last
  record could be reported as increased with a 2–9% chance instead of 1% while its frequency
  did not change.

### Other

- The stack trace of the Redis error in the sample log gained the line that calls the
  middleware.
- Lines longer than 92 characters in the help text are wrapped.
- The README notes that Windows PowerShell 5.1 garbles non-ASCII characters in redirected
  output.

## [0.1.0] - 2026-10-26

First release.

### Reading

- Records in Laravel's text format and Monolog's JSON lines; both formats can be mixed in one
  file.
- Laravel's time format and ISO 8601 (with fractions and time zones). Times that do not exist
  in the calendar (`2026-02-30`) are not record headers.
- Continuation lines such as stack traces, orphan lines at the start of the file, invalid
  UTF-8 bytes and CRLF line endings. A UTF-8 BOM is dropped at the start of every line, so no
  record is lost in concatenated files (`cat a.log b.log | veylog -`) either.
- Standard input with `-`: `zcat laravel-2026-10-24.log.gz | veylog -`

### Patterns

- Masking of variable parts: URLs, file paths, e-mail addresses, UUIDs, times, IP addresses,
  numbers.
- Pattern extraction with the Drain algorithm; the threshold relaxes for differences with
  digits on both sides and for positions that have taken more than 100 values. Merges that
  keep no token or join one-word messages are not made; a `<*>` written in a message is an
  ordinary word. With the flexible threshold off, the result is the same as Drain3's.
- Error fingerprints: the exception class and the first frame in application code. Vendor
  code, entry points, compiled templates and the middleware `$next($request)` frame are
  skipped; for Blade errors the location is the template itself. The project root is found
  correctly for zero-downtime deployments (shared `storage`) and on Vapor too. Linux, macOS
  and Windows (Herd, Laragon) paths.
- A report sorted by severity, count or first appearance.

### Analysis

- `--karsilastir` (now also `--compare`): splits the log at a moment and finds new, gone and
  increased patterns; an increase is tested with a conditional binomial test.
- `--ani-artis` (now also `--spikes`): finds the moments when a pattern's WARNING and above
  records jump above their usual level, using the median, the MAD and the modified z-score.
  The level, the sample and the first and last times of a spike come from its own records.

### Output

- A table for the terminal, JSON for scripts, Markdown for GitHub.
- Prebuilt binaries for Linux (static), macOS and Windows; no extra runtime is needed on
  Windows. With Rust installed, from crates.io: `cargo install veylog`.
- Control characters in the log never reach the terminal.
- A Turkish command line: decimal commas, option names with Turkish characters, typo
  suggestions, distinct exit codes.

[Unreleased]: https://github.com/Veysel440/veylog/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/Veysel440/veylog/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/Veysel440/veylog/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Veysel440/veylog/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Veysel440/veylog/releases/tag/v0.1.0
