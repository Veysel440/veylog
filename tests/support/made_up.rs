//! Made-up secrets and the records that name them, the same on every run. Also read by the unit tests of
//! `ogrenme.rs`, which cannot start the program.

use std::fmt::Write as _;

pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005) + 1;
        (self.0 >> 33) as usize % limit
    }

    pub fn of(&mut self, alphabet: &str, length: usize) -> String {
        let letters: Vec<char> = alphabet.chars().collect();
        (0..length)
            .map(|_| letters[self.below(letters.len())])
            .collect()
    }
}

pub const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
pub const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
pub const SIGNS: &str = "!@#$%^&*()-_=+[]{};:'\",.<>/?\\|`~ ";

/// As PHP's `json_encode` writes it, without the quotes.
pub fn json(value: &str) -> String {
    let mut json = String::new();
    for letter in value.chars() {
        match letter {
            '"' | '\\' | '/' => json.extend(['\\', letter]),
            '\n' => json.push_str("\\n"),
            ' '..='~' => json.push(letter),
            _ => {
                for unit in letter.encode_utf16(&mut [0; 2]) {
                    write!(json, "\\u{unit:04x}").unwrap();
                }
            }
        }
    }
    json
}

/// As PHP's `rawurlencode` writes it.
pub fn percent(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte.into());
        } else {
            write!(encoded, "%{byte:02X}").unwrap();
        }
    }
    encoded
}

/// The kinds of secrets, and whether they are learned. What is made only of letters can be a word, and is not.
pub const KINDS: [(&str, bool); 7] = [
    ("password with signs", true),
    ("word and year", true),
    ("short key", true),
    ("hexadecimal key", true),
    ("number", true),
    ("only letters", false),
    ("words with hyphens", false),
];

/// The words of the learned secrets. The others have words of their own: a word that is shown because
/// of them is not a part of a learned one.
pub const WORDS: [&str; 12] = [
    "papatya", "zambak", "karanfil", "lavanta", "menekse", "sardunya", "tavsan", "kaplumba",
    "nergis", "begonya", "leylak", "ortanca",
];
const OTHER_WORDS: [&str; 4] = ["kirlangic", "kumsal", "yakamoz", "gelincik"];

pub fn secret(random: &mut Random, kind: usize) -> String {
    let mut word = || WORDS[random.below(WORDS.len())];
    match kind {
        0 => {
            const SIGNS: &str = "!@#$%^*()-_=+[]{}:.?/~|";
            let (first, inside) = (random.of(SIGNS, 1), random.of(SIGNS, 2));
            let length = 6 + random.below(5);
            format!(
                "{first}{}7{inside}{}",
                random.of(LETTERS, length),
                random.of(LETTERS, 6)
            )
        }
        1 => {
            let (word, other) = (word(), word());
            match random.below(4) {
                0 => format!("{word}-{}", 1950 + random.below(80)),
                1 => format!("{word}{}!", 10 + random.below(90)),
                2 => format!("{}.{other}.{}", word.to_uppercase(), random.below(1000)),
                _ => format!("{word}@{}", 1950 + random.below(80)),
            }
        }
        2 => random.of(LETTERS, 11) + "4",
        3 => random.of("0123456789abcdef", 17) + "a7",
        4 => "4".to_owned() + &random.of("0123456789", 9),
        5 => random.of(LOWER, 10),
        _ => format!(
            "{}-{}-{}",
            OTHER_WORDS[random.below(4)],
            random.of(LOWER, 6),
            random.of(LOWER, 4)
        ),
    }
}

/// One record without its time, as text or as a line of JSON.
pub enum Entry {
    Text(&'static str, String),
    Json(String),
}

/// A record that names the secret.
pub fn named(random: &mut Random, value: &str, key: bool) -> Entry {
    let (json, url, n) = (json(value), percent(value), random.below(1000));
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.!@".contains(&byte);
    let plain = value.bytes().all(plain);
    let level = ["DEBUG", "INFO", "ERROR"][random.below(3)];
    let names = if key {
        ["api_token", "client_secret", "X-Api-Key"]
    } else {
        ["password", "DB_PASSWORD", "sifre"]
    };
    let name = names[random.below(3)];
    Entry::Text(
        level,
        match random.below(7) {
            0 => {
                format!("imported account {n} {{\"id\":{n},\"{name}\":\"{json}\",\"retry\":true}} ")
            }
            1 => {
                return Entry::Json(format!(
                    "{{\"message\":\"saved account {n}\",\"context\":{{\"form\":{{\"{name}\":\"{json}\"}}}},\"level\":200,\"level_name\":\"{level}\""
                ));
            }
            2 => format!("connecting to mysql://app:{url}@db:3306/shop, try {n}"),
            3 => format!("GET https://api.ornek.com/v1?{name}={url}&page={n} answered"),
            4 if !value.contains(['\'', '\\']) => {
                format!("options: ['{name}' => '{value}', 'page' => {n}]")
            }
            5 if plain => format!("account {n} with {name}={value} created"),
            6 if plain => format!("artisan account:add {n} --{name} {value} --quiet"),
            _ => format!(
                "posted {{\\\"{name}\\\":\\\"{}\\\"}} for {n}",
                self::json(&json)
            ),
        },
    )
}
