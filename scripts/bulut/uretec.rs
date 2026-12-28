//! Synthetic logs for the cloud tests. One file, no dependencies: `rustc -O uretec.rs`.
//!
//! `uretec hacim <olagan|sel> <bytes> <seed>`
//! `uretec dogruluk <scenario> <flood records> <rare patterns> <dar|genis> <seed>`
//! `uretec diger <flood records> <seed>`
//!
//! The log goes to standard output, one JSON line with the truth to standard error. The same
//! arguments always give the same bytes. Words are letters only: masking does not touch them.
use std::io::{self, BufWriter, Write};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A word of `len` letters for the number: different numbers below 26^len give different words.
fn word(out: &mut Vec<u8>, n: u64, len: u32) {
    let size = 26u64.pow(len);
    // Multiplying by a number with no common factor with 26 only reorders the words
    let mut n = ((u128::from(n) * 1_000_003 + 12_345) % u128::from(size)) as u64;
    for _ in 0..len {
        out.push(b'a' + (n % 26) as u8);
        n /= 26;
    }
}

/// `2024-01-01 00:00:00` plus this many seconds.
fn time(out: &mut Vec<u8>, seconds: u64) {
    let (days, rest) = (seconds / 86_400 + 19_723, seconds % 86_400);
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    let day = doy - (153 * mp + 2) / 5 + 1;
    let _ = write!(
        out,
        "[{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}] local.",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    );
}

const LEVELS: [&str; 8] = [
    "DEBUG", "INFO", "NOTICE", "WARNING", "ERROR", "CRITICAL", "ALERT", "EMERGENCY",
];

fn volume(kind: &str, target: u64, seed: u64) -> io::Result<()> {
    let mut rng = Rng(seed);
    let mut out = BufWriter::with_capacity(1 << 20, io::stdout().lock());
    let (mut bytes, mut records, mut clock) = (0u64, 0u64, 0u64);
    let mut line = Vec::with_capacity(4096);
    while bytes < target {
        line.clear();
        clock += u64::from(rng.below(4) == 0);
        time(&mut line, clock);
        // 120 templates; the first ones are seen far more often
        let template = rng.below(120) * rng.below(120) / 120;
        let level = [1, 1, 1, 0, 3, 1, 4, 1, 2, 5][(template % 10) as usize];
        line.extend_from_slice(LEVELS[level].as_bytes());
        line.extend_from_slice(b": ");
        if kind == "sel" && rng.below(10) == 0 {
            line.extend_from_slice(b"Bilinmeyen kullanici ");
            word(&mut line, records, 8);
            line.extend_from_slice(b" icin istek reddedildi");
        } else {
            word(&mut line, template, 6);
            for i in 0..3 + template % 7 {
                line.push(b' ');
                word(&mut line, template * 31 + i + 7, 5);
            }
            let _ = write!(line, " {} sure {} ms", rng.below(1_000_000), rng.below(5_000));
        }
        if level == 4 {
            let _ = write!(
                line,
                " {{\"exception\":\"[object] (App\\\\Exceptions\\\\Hata{template}(code: 0): x at /var/www/app/Services/Servis{}.php:{})\n[stacktrace]\n#0 /var/www/app/Http/Controllers/A.php(44): App\\\\Services\\\\Servis->calis()\n#1 {{main}}\n\"}} ",
                template % 13,
                10 + template
            );
        }
        line.push(b'\n');
        out.write_all(&line)?;
        bytes += line.len() as u64;
        records += 1;
    }
    out.flush()?;
    eprintln!("{{\"records\":{records},\"bytes\":{bytes}}}");
    Ok(())
}

fn words(line: &mut Vec<u8>, rng: &mut Rng, count: u64) {
    for i in 0..count {
        if i > 0 {
            line.push(b' ');
        }
        word(line, rng.next() % 300_000_000, 6);
    }
}

fn accuracy(scenario: &str, flood: u64, rare: u64, shape: &str, seed: u64) -> io::Result<()> {
    let mut rng = Rng(seed);
    let mut out = BufWriter::with_capacity(1 << 20, io::stdout().lock());
    let mut line = Vec::with_capacity(1 << 16);
    let mut records = 0u64;
    // Each rare pattern twice: in the middle of its own share of the flood, then a little later
    let every = (flood / rare).max(1);
    let rare_level = match scenario {
        "info-seli-error" | "error-seli-error" => 4,
        _ => 5,
    };
    let exceptions = scenario == "cok-satirli";
    let mut broken = 0u64;
    for i in 0..flood {
        let clock = i / 20;
        line.clear();
        time(&mut line, clock);
        let level = match scenario {
            "info-seli" | "info-seli-error" => 1,
            "error-seli-error" | "error-seli-kritik" => 4,
            "kritik-sel" => 5,
            "degisen-kalip" => rng.below(8) as usize,
            _ => [1, 4][(i % 2) as usize],
        };
        line.extend_from_slice(LEVELS[level].as_bytes());
        line.extend_from_slice(b": ");
        match scenario {
            "yuksek-tekil" => {
                line.extend_from_slice(b"Oturum ");
                word(&mut line, i, 8);
                line.extend_from_slice(b" icin yeni anahtar uretildi");
            }
            "uzun-satir" | "bellek-siniri" => {
                let count = 7 + rng.below(1_500);
                words(&mut line, &mut rng, count);
            }
            "degisen-kalip" => {
                let count = 3 + rng.below(17);
                words(&mut line, &mut rng, count);
            }
            _ => words(&mut line, &mut rng, 7),
        }
        if exceptions {
            line.extend_from_slice(b" {\"exception\":\"[object] (App\\\\Exceptions\\\\");
            word(&mut line, i, 7);
            line.extend_from_slice(b"(code: 0): x at /var/www/app/Services/");
            word(&mut line, i, 7);
            line.extend_from_slice(b".php:12)\n[stacktrace]\n#0 {main}\n\"} ");
        }
        records += 1;
        if scenario == "bozuk-satir" && i % 10 == 9 {
            // A line that opens no record: it belongs to the record before it
            let cut = 1 + rng.below(18) as usize;
            line.truncate(cut);
            line.extend_from_slice(b"\xFF\xFE\x00 {\"yarim\": ");
            records -= 1;
            broken += 1;
        }
        line.push(b'\n');
        out.write_all(&line)?;
        for at in [every / 2, every / 2 + every / 4] {
            if i % every != at || i / every >= rare {
                continue;
            }
            let n = i / every;
            line.clear();
            time(&mut line, clock);
            line.extend_from_slice(LEVELS[rare_level].as_bytes());
            line.extend_from_slice(b": nadir");
            word(&mut line, n, 5);
            let count = if shape == "dar" { 6 } else { 3 + n % 17 };
            let mut own = Rng(seed ^ (n + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93));
            line.push(b' ');
            words(&mut line, &mut own, count);
            if exceptions {
                line.extend_from_slice(b" {\"exception\":\"[object] (App\\\\Exceptions\\\\Nadir");
                word(&mut line, n, 5);
                line.extend_from_slice(b"(code: 0): x at /var/www/app/Services/Odeme.php:77)\n[stacktrace]\n#0 {main}\n\"} ");
            }
            line.push(b'\n');
            out.write_all(&line)?;
            records += 1;
        }
    }
    out.flush()?;
    eprintln!(
        "{{\"records\":{records},\"flood\":{},\"rare\":{rare},\"rare_count\":2,\"broken\":{broken}}}",
        flood - broken
    );
    Ok(())
}

/// Errors for the `<OTHER>` row: name, records, and whether they come close together.
const KINDS: [(&str, u64, bool); 4] = [
    ("Kupon", 3, true),
    ("Fatura", 30, true),
    ("Kargo", 100, false),
    ("Stok", 1_000, false),
];

/// A flood of errors that are all different, each with its own exception, so that memory runs out.
/// The known errors come in the last third, when nothing fits any more. Close together: within five
/// times as many records of the flood; the others anywhere in that third.
fn other(flood: u64, seed: u64) -> io::Result<()> {
    let mut rng = Rng(seed);
    let from = flood / 3 * 2;
    let mut places = Vec::new();
    for (kind, &(_, count, close)) in KINDS.iter().enumerate() {
        let span = if close { 5 * count } else { flood - from };
        let start = from + rng.below(flood - from - span + 1);
        places.extend((0..count).map(|_| (start + rng.below(span), kind)));
    }
    places.sort_unstable();
    let mut places = places.into_iter().peekable();
    let mut out = BufWriter::with_capacity(1 << 20, io::stdout().lock());
    let mut line = Vec::with_capacity(4096);
    let mut records = 0u64;
    for i in 0..flood {
        let known = std::iter::from_fn(|| places.next_if(|&(at, _)| at == i));
        for kind in std::iter::once(None).chain(known.map(|(_, kind)| Some(KINDS[kind].0))) {
            line.clear();
            time(&mut line, i / 20);
            line.extend_from_slice(b"ERROR: ");
            match kind {
                Some(name) => {
                    line.extend_from_slice(name.as_bytes());
                    line.push(b' ');
                    word(&mut line, records, 7);
                    line.extend_from_slice(b" icin islem tamamlanamadi");
                }
                None => words(&mut line, &mut rng, 7),
            }
            line.extend_from_slice(b" {\"exception\":\"[object] (App\\\\Exceptions\\\\");
            match kind {
                Some(name) => line.extend_from_slice(name.as_bytes()),
                None => word(&mut line, records, 7),
            }
            line.extend_from_slice(b"(code: 0): x at /var/www/app/Services/");
            word(&mut line, records, 7);
            line.extend_from_slice(b".php:12)\n[stacktrace]\n#0 {main}\n\"} \n");
            out.write_all(&line)?;
            records += 1;
        }
    }
    out.flush()?;
    let kinds = KINDS.map(|(name, count, _)| format!("\"{name}\":{count}"));
    eprintln!("{{\"records\":{records},\"kinds\":{{{}}}}}", kinds.join(","));
    Ok(())
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args[i].parse::<u64>().expect("a number");
    let result = match args.first().map(String::as_str) {
        Some("hacim") if args.len() == 4 => volume(&args[1], number(2), number(3)),
        Some("dogruluk") if args.len() == 6 => {
            assert!(number(2) / number(3) >= 4, "at least 4 flood records per rare pattern");
            accuracy(&args[1], number(2), number(3), &args[4], number(5))
        }
        Some("diger") if args.len() == 3 => other(number(1), number(2)),
        _ => panic!("see the comment at the top of the file"),
    };
    // The reader stopped early: it reports its own error
    match result {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}
