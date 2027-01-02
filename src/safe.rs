//! The closed vocabulary of a safe report (`--safe`): what is not on a fixed list does not get
//! into the report.
//!
//! `secrets.rs` recognizes what a secret looks like, and will miss the one that looks like
//! nothing. This is the other way around: nothing is recognized, a token of a masked message stays
//! only if all of it is known to be harmless. The rest becomes `<*>`:
//!
//! ```text
//! Payment failed for Ayşe Yılmaz, card visa-4242   →  Payment failed for <*> card <*>
//! Login failed for user 'veli' from <IP>           →  Login failed for user <*> from <IP>
//! ```
//!
//! # What is guaranteed
//!
//! Let D be the words of `WORDS`, P the placeholders (`PLACEHOLDERS`, `<*>` and the names the user
//! gave with `--mask`) and S the ASCII punctuation. An *atom* of a text is a placeholder of P, or
//! a longest run of characters that are neither in S nor whitespace. ρ is `redact`.
//!
//! **1. Vocabulary.** For every text m, every atom of ρ(m) is in D ∪ P. *Proof:* ρ writes, apart
//! from single spaces, only `<*>` and tokens for which `is_known` is true (it hides some of them
//! as well, see `redact`). `is_known` reads the token from left to right and at each place accepts
//! only a placeholder of P, a character of S, or the longest run of other characters if it is in D;
//! that is the definition of an atom, so all its atoms are in D ∪ P. ∎
//!
//! **2. It reaches the report.** Drain gets ρ(m) instead of the message, splits it only at
//! whitespace, and shows a token of it, `<*>`, or `<*>` between a start of a token that ends with
//! an opening character (`=([{"'` and the backtick) and an end of a token made of closing
//! characters. All of these are in S, so an atom is never cut, and 1. holds for patterns, values
//! and samples as well. *Corollary:* a secret without a character of S or whitespace in it appears
//! nowhere in the report unless it is itself a word of D; in particular none that is longer than
//! the longest word (`LONGEST`) or has a digit that no word of D has.
//!
//! **3. Nothing else depends on the log.** The rest of the report is computed from the times, the
//! levels, the numbers of lines, ρ(m), ρ(e) of the exception's own text e, and which records share an
//! exception class and a place, of the exception itself or of the ones it wraps (their numbers, not
//! their names: `<CLASS-1>`, `<FILE-1>`). With `--compare release` it is also
//! computed from which records name the folder of a release, which of these folders are in the same
//! one, and how their names sort (`<RELEASE-1>`, `<RELEASE-2>`). So two logs that agree in these give
//! the same report, byte for byte: from the report nobody can tell which of the two it was, however
//! much they know or compute. The property tests `safe_report_does_not_depend_on_the_rest` and
//! `safe_report_names_no_release` replace everything outside the list by something else and compare
//! the reports.
//!
//! Here m is the message as it is read: only up to 64 KB, or 1 KB of a damaged JSON line. How many
//! words of a longer one are in m also depends on the length of what is hidden. Its last word may be
//! only the beginning of one, and the beginning of a secret can be a word of D; `Masker` leaves it
//! out.
//!
//! # What is not
//!
//! A secret made of words of the list (`user-test-error`) stays if nothing shows that it is one;
//! `secrets.rs` runs first and hides it after `password=` and the like. Times, levels, counts and
//! how many different values there were are in the report, because it is made of them. And the
//! file's name and what the user writes in options are the user's own choice.

use std::collections::HashSet;
use std::sync::LazyLock;

/// What a token that is not known becomes.
pub const HIDDEN: &str = "<*>";

/// The placeholders of masking; `<*>` is one as well.
const PLACEHOLDERS: [&str; 10] = [
    "*", "NUM", "PATH", "EMAIL", "TIME", "URL", "UUID", "IP", "SECRET", "OTHER",
];

/// The most punctuation in a row in a token that stays, `...` aside: `'),` is ordinary, a password
/// of signs is not.
const PUNCTUATION: usize = 3;

/// The tokens without a word that stay.
const SIGNS: [&str; 8] = ["-", ":", "=", "=>", "->", "/", "|", "..."];

/// The longest word of the list, in characters.
#[cfg(test)]
const LONGEST: usize = 15;

/// The words of ordinary log messages, in English and in Turkish, and the names of the things
/// Laravel and PHP messages are about. Lower case; in a message a word can also be capitalized or
/// all in capitals, but not in mixed case: which letters are capitals could say something.
///
/// A word belongs here only if it says nothing about a person, a customer or a machine wherever it
/// stands. So words that are also first names are left out, even useful ones (`will`, `mark`,
/// `can`, `metin`); a test keeps them out. Almost any word is a surname somewhere (`Field`,
/// `Long`, `Yavaş`): next to the rest of the name it is hidden (`redact`).
const WORDS: &str = "
a about above abort aborted accept accepted access account action active add added address admin
after again against ago all allow allowed already also an and another any api app application apply
are argument arguments array artisan as assert at attempt attempted attempts attribute auth
authenticate authenticated authentication authorization authorize authorized available away
back backup bad base based batch be because become been before begin being below between bind binding
block blocked body bool boolean both broadcast broken bucket buffer build bulk busy but by byte bytes
cache cached call callback called calling cancel cancelled cannot capacity card cart catch category
certificate change changed channel character charge charged check checked checkout child class clean
cleanup clear cleared client clock close closed closing code collection column command commit
committed complete completed config configuration configured confirm confirmed conflict connect
connected connecting connection connections console constraint consumer container content context
continue controller convert cookie copy corrupt corrupted could count create created creating
credentials critical cron csrf csv curl currency current currently customer cycle
daemon data database date datetime day days deadlock debug decode decrease default defined delay
delayed delete deleted deliver delivered delivery denied deprecated deserialize destination detected
device did different directory disabled disconnect disconnected discount disk dispatch dispatched
does domain done down download downloaded driver dropped due duplicate duration during
each element email empty enabled encode encoding encrypt encrypted end ended endpoint engine entity
entry environment error errors escape event events every exceed exceeded except exception execute
executed executing execution exist existing exists exit exited expected expire expired expires
export exported extension external
factory fail failed failing failure fatal feature feed fetch fetched fetching field file files
filesystem filter final find finish finished first float flush folder for forbidden force foreign
form format found from full function
gateway generate generated generating get given global got group guard guest
handle handled handler handshake has have header headers health heartbeat high hook horizon host hour
hours html http https
id identifier if ignore ignored image import imported in inactive incoming incorrect increase index
info initialize initialized input insert inserted inside install installed instance insufficient int
integer integrity interface internal interrupted into invalid invoice is issue issued it item items
its
job jobs join json
key keys kill killed known
last latency later layout left length less level library limit line lines link list listen listener
load loaded loading local lock locked log logged login logout long lost low
machine mail mailer main maintenance make manifest manual many match matched memory merge message
messages method metric middleware migrate migrated migration milliseconds minute minutes mismatch
missing mode model modified module month more move moved ms multiple must mysql
name near nested network new next no node none not nothing notice notification notified null number
object of off offline offset ok old on once online only open opened operation option options or order
orders other out outgoing output over overflow own owner
package page parallel parameter parameters parent parse parsed parser partial partially password path
paused payload payment payments peer pending per percent permission permissions persist php ping
pipeline please point policy pool port post postgres prefix prepare prepared previous primary
priority private process processed processes processing product products production profile program
progress property protocol provided provider proxy public publish published pull push pushed put
query queue queued quota
random range rate read reading ready reason receive received recipient record records recover
recovered redirect redis refund refunded refused register registered registration reject rejected
relation release released reload remote remove removed rename renew renewed replace replica reply
report request requested requests require required reserved reset resolve resolved resource response
restart restarted restore restored result results resume retries retry retrying return returned
returning revoked role rollback root route row rows rule run running runtime
same save saved scan schedule scheduled scheduler schema scope search second seconds secret section
seed select send sender sending sent sequence server service session set setting settings shared
shipment shipping should shutdown sign signal signature signed since size skip skipped slot slow smtp
socket some soon source space sql sqlite sqlstate ssl stack staging stale start started starting state
statement status step stock stop stopped storage store stored stream strict string stuck subject
submit submitted subscribe subscription success successful successfully supervisor support supported
suspended sync synced syntax system
table tag target task tasks taxes template temporary terminated test than that the their then there
these they this thread threshold throttle through throw thrown tier time timed timeout times timestamp
tls to token tokens too took total trace traffic transaction transfer transferred tried trigger
trying type
unable unauthenticated unauthorized unavailable undefined under unexpected unhandled unique unit
unknown unlock unprocessable unreachable unresolved unsupported until up update updated updating
upload uploaded upstream uri usage use used user username users using uuid
valid validate validated validation value values variable vendor verified verify version via view
violation visible
wait waited waiting warmed warning was webhook websocket week were when where which while with within
without worker workers write writing written wrong
xml year yes yet you your zero zip zone
adet adres ağ aktarıldı aktarım aktif alındı alınamadı alınan alıcı altında ama anahtar
aralık arama arandı arası arıza atandı atlandı ayar ayarlar ayarı ayrıldı az azaldı bakım bakıma açık açıldı
açılamadı aşıldı aşımı
başarılı başarıyla başarısız başarısızlık başka başladı başlatıldı başlatılamadı başlatılıyor
başlıyor bağlandı bağlanılamadı bağlantı bağlantısı bekleniyor beklenmeyen bekliyor bellek belge
belirtilmedi bildirim bildirimi bilgi bilgisi bilinmeyen bir birden biten bitti boş boyut boyutu bozuk
bu bulunamadı bulundu bölüm bütün büyük
cevap ciddi
çalışma çalışmıyor çalıştı çalıştırıldı çalıştırılamadı çağrıldı çekildi çerez çevrildi çıkarıldı
çıktı çıkış çok çözüldü
da daha dakika de değer değeri değil değişti değiştirildi dene denenecek deneme denendi denetim depo derlendi
desteklenmiyor devam devre dışı dizin doğrulama doğrulandı doğrulanamadı dolu doldu durdu durduruldu
durum durumu dosya dosyası dönüş döndü döviz dış dışa düzey düştü düşük
eklendi eklenemedi eksik erişim erişilemiyor eski eşleşmedi eşleşti eşzamanlama etkin en
fatura faturası fazla fiyat
gecikme geçerli geçersiz geçici geldi gelen genel gerekli geri gibi girdi giriş gizli göre görev
gönderildi gönderilemedi gönderiliyor gönderim güncel güncelleme güncellendi güncellenemedi gün günlük
güvenlik
hafıza hareketsiz hariç hata hatalı hatası hazır hazırlandı hedef hesap hesabı hiç hizmet her
için içe içerik ile iletildi iletilemedi ilk imza imzası indirildi indirim ise istek isteği istemci
işlem işlemi işlendi işlenemedi işleniyor işçi iade iptal iptali izin izni
kabul kaldı kaldırıldı kalan kanal kapalı kapandı kapatıldı kargo karşı kart kategori kayboldu kaydedildi
kaydedilemedi kayıt kaydı kaynak kendi kere kesildi kez kilit kilitlendi kimlik kimliği kod kodu
komut kontrol konum kopyalandı kota kullanıcı kullanıcının kullanıldı kullanılan kullanım kullanımı
kuruldu kurulamadı kuyruk kuyruğu kuyruğa kur kurları küçük
mesaj mesajı mevcut müşteri modu moduna
ne neden nedeniyle nesne
okunamadı okundu olarak oldu olmadı oluştu oluşturuldu oluşturulamadı onaylandı ortam oturum
oturumu otomatik
önbellek önbelleğe önbellekten önce ödeme ödemesi öğe ön özel
paket parola parametre parça sağlayıcı sağlayıcısı
rapor raporu reddedildi rol
saat saniye satır sayfa sayı sayısı sepet sepeti servis servisi seviye silindi silinemedi sipariş
siparişi sistem son sonlandı sonra sonuç sonucu sorgu sorun stok sunucu sunucuya sunucusu süre süresi
sürüm sürümü sürüyor şablon şifre şimdi
tablo talep tamamlandı tamamlanamadı tanımlı tanımsız tarafından taraf tarih tekrar temizlendi test
toplam tür tüm
uygulama uyarı uzak uzun
üretildi ürün üst üzerinde
var varsayılan veri veritabanı verildi verilmedi vermedi veriyor ve veya
yanlış yanıt yanıtı yapı yapıldı yapılamadı yaptı yavaş yayına yayınlandı yazılamadı yazıldı yazma yedek
yeni yeniden yenilendi yer yerel yetersiz yetki yetkisiz yok yol yolu yöntem yük yüklendi yüklenemedi
yükleme yüksek yürütüldü
zaman zamanlanmış zaten zorunlu
";

static KNOWN: LazyLock<HashSet<&str>> = LazyLock::new(|| WORDS.split_whitespace().collect());

/// The exception classes of PHP, Laravel and the packages it is built on. Their names are the same
/// in every application, so a report can have them; those of the application itself get a number.
const CLASSES: &str = r"
ArgumentCountError ArithmeticError AssertionError BadFunctionCallException BadMethodCallException
DivisionByZeroError DomainException Error ErrorException Exception InvalidArgumentException
JsonException LengthException LogicException OutOfBoundsException OutOfRangeException
OverflowException PDOException RangeException RedisException RuntimeException SoapFault TypeError
UnderflowException UnexpectedValueException UnhandledMatchError ValueError
GuzzleHttp\Exception\BadResponseException GuzzleHttp\Exception\ClientException
GuzzleHttp\Exception\ConnectException GuzzleHttp\Exception\RequestException
GuzzleHttp\Exception\ServerException GuzzleHttp\Exception\TooManyRedirectsException
Illuminate\Auth\Access\AuthorizationException Illuminate\Auth\AuthenticationException
Illuminate\Broadcasting\BroadcastException Illuminate\Cache\LockTimeoutException
Illuminate\Contracts\Container\BindingResolutionException
Illuminate\Contracts\Encryption\DecryptException Illuminate\Contracts\Encryption\EncryptException
Illuminate\Contracts\Filesystem\FileNotFoundException
Illuminate\Contracts\Queue\EntityNotFoundException
Illuminate\Database\DeadlockException Illuminate\Database\Eloquent\MassAssignmentException
Illuminate\Database\Eloquent\MissingAttributeException
Illuminate\Database\Eloquent\ModelNotFoundException
Illuminate\Database\Eloquent\RelationNotFoundException
Illuminate\Database\LazyLoadingViolationException Illuminate\Database\LostConnectionException
Illuminate\Database\MultipleRecordsFoundException Illuminate\Database\QueryException
Illuminate\Database\RecordsNotFoundException
Illuminate\Database\UniqueConstraintViolationException
Illuminate\Encryption\MissingAppKeyException
Illuminate\Foundation\Http\Exceptions\MaintenanceModeException
Illuminate\Foundation\ViteManifestNotFoundException Illuminate\Http\Client\ConnectionException
Illuminate\Http\Client\RequestException Illuminate\Http\Exceptions\HttpResponseException
Illuminate\Http\Exceptions\PostTooLargeException
Illuminate\Http\Exceptions\ThrottleRequestsException
Illuminate\Queue\MaxAttemptsExceededException Illuminate\Queue\TimeoutExceededException
Illuminate\Routing\Exceptions\InvalidSignatureException
Illuminate\Routing\Exceptions\UrlGenerationException
Illuminate\Session\TokenMismatchException Illuminate\Validation\ValidationException
Illuminate\View\ViewException
Predis\Connection\ConnectionException
Spatie\LaravelIgnition\Exceptions\ViewException
Symfony\Component\Console\Exception\CommandNotFoundException
Symfony\Component\ErrorHandler\Error\ClassNotFoundError
Symfony\Component\ErrorHandler\Error\FatalError
Symfony\Component\ErrorHandler\Error\UndefinedFunctionError
Symfony\Component\ErrorHandler\Error\UndefinedMethodError
Symfony\Component\HttpKernel\Exception\AccessDeniedHttpException
Symfony\Component\HttpKernel\Exception\BadRequestHttpException
Symfony\Component\HttpKernel\Exception\HttpException
Symfony\Component\HttpKernel\Exception\MethodNotAllowedHttpException
Symfony\Component\HttpKernel\Exception\NotFoundHttpException
Symfony\Component\HttpKernel\Exception\ServiceUnavailableHttpException
Symfony\Component\HttpKernel\Exception\TooManyRequestsHttpException
Symfony\Component\HttpKernel\Exception\UnprocessableEntityHttpException
Symfony\Component\Mailer\Exception\TransportException
Symfony\Component\Process\Exception\ProcessFailedException
Symfony\Component\Process\Exception\ProcessTimedOutException
Symfony\Component\Routing\Exception\RouteNotFoundException
";

/// Is it the name of an exception class that every application has?
pub fn is_common_class(name: &str) -> bool {
    static CLASS_NAMES: LazyLock<HashSet<&str>> =
        LazyLock::new(|| CLASSES.split_whitespace().collect());
    CLASS_NAMES.contains(name)
}

/// ρ: the masked message with every token that is not known replaced by `<*>`, neighbouring ones
/// by a single one, and with single spaces in between. `custom` says whether a name is that of a
/// placeholder of the user (`ORDER`, without the angle brackets).
///
/// A known word is hidden as well where it may be a surname: capitalized and right after a hidden
/// capitalized word (`Sally Field`, `Mehmet KART`), or in front of one with a comma in between
/// (`Field, Sally`).
pub fn redact(masked: &str, custom: impl Fn(&str) -> bool) -> String {
    let mut redacted = String::with_capacity(masked.len());
    let mut tokens = (masked.split_whitespace())
        .map(|token| (token, is_known(token, &custom)))
        .peekable();
    let mut hidden = false;
    let mut after_name = false;
    while let Some((token, known)) = tokens.next() {
        let before_name = token.ends_with(',')
            && (tokens.peek()).is_some_and(|&(next, known)| !known && is_capitalized(next));
        let surname = (after_name || before_name)
            && token.starts_with(char::is_uppercase)
            && is_capitalized(token);
        let stays = known && !surname;
        after_name = !known && token.ends_with(char::is_alphabetic) && is_capitalized(token);
        if !stays && hidden {
            continue;
        }
        if !redacted.is_empty() {
            redacted.push(' ');
        }
        redacted.push_str(if stays { token } else { HIDDEN });
        hidden = !stays;
    }
    redacted
}

/// Is it one capitalized word, apart from the punctuation around it, like a part of a name:
/// `Sally`, `'O'Neill'`, `KART,`?
fn is_capitalized(token: &str) -> bool {
    let word = token.trim_matches(|letter: char| letter.is_ascii_punctuation());
    word.starts_with(char::is_uppercase)
        && (word.chars()).all(|letter| letter.is_alphabetic() || matches!(letter, '-' | '\'' | '’'))
}

/// May the token stay as it is? Only if it is made of placeholders, words and a little
/// punctuation between them.
fn is_known(token: &str, custom: &impl Fn(&str) -> bool) -> bool {
    if SIGNS.contains(&token) {
        return true;
    }
    let mut rest = token;
    // A token of `<*>` alone is hidden: next to another one they become one
    let mut atoms = 0;
    let mut punctuation = 0;
    while let Some(first) = rest.chars().next() {
        if let Some(length) = placeholder(rest, custom) {
            atoms += usize::from(&rest[..length] != HIDDEN);
            punctuation = 0;
            rest = &rest[length..];
        } else if first.is_ascii_punctuation() {
            punctuation += 1;
            if punctuation > PUNCTUATION {
                return false;
            }
            rest = &rest[1..];
        } else {
            let end = rest.find(|letter: char| letter.is_ascii_punctuation());
            let (word, after) = rest.split_at(end.unwrap_or(rest.len()));
            if !is_word(word) {
                return false;
            }
            atoms += 1;
            punctuation = 0;
            rest = after;
        }
    }
    atoms > 0
}

/// The length of the placeholder the text begins with, brackets included.
///
/// There is no `<` in a name. Looking for the `>` beyond the next one would read a token like
/// `a<a<a<` again from each of them, in quadratic time.
fn placeholder(text: &str, custom: &impl Fn(&str) -> bool) -> Option<usize> {
    let inside = text.strip_prefix('<')?;
    let (name, after) = inside.split_at(inside.find(['<', '>'])?);
    (after.starts_with('>') && (PLACEHOLDERS.contains(&name) || custom(name)))
        .then_some(name.len() + 2)
}

/// Is it a word of the list? In small letters.
pub fn is_listed(word: &str) -> bool {
    KNOWN.contains(word)
}

/// Is it a word of the list, in small letters, capitalized or in capitals?
fn is_word(word: &str) -> bool {
    if KNOWN.contains(word) {
        return true;
    }
    let mut letters = word.chars();
    let first_is_capital = letters.next().is_some_and(char::is_uppercase);
    let rest = letters.as_str();
    if !first_is_capital
        || rest.contains(char::is_uppercase) && rest.contains(char::is_lowercase)
        // The Kelvin sign is a capital `k` too, but not the one of the list
        || word.contains('\u{212a}')
    {
        return false;
    }
    // In Turkish the capitals of `i` and `ı` are `İ` and `I`
    KNOWN.contains(word.to_lowercase().as_str())
        || KNOWN.contains(
            word.replace('İ', "i")
                .replace('I', "ı")
                .to_lowercase()
                .as_str(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn redacted(text: &str) -> String {
        redact(text, |name| name == "ORDER")
    }

    /// The definition of an atom, written a second time and differently, to check the results of
    /// `redact` with it: placeholders are blanked out first, then the text is split.
    fn atoms_outside_the_vocabulary(text: &str) -> Vec<String> {
        let mut text = text.to_owned();
        for name in PLACEHOLDERS.iter().chain(&["ORDER"]) {
            text = text.replace(&format!("<{name}>"), " ");
        }
        text.split(|letter: char| letter.is_whitespace() || letter.is_ascii_punctuation())
            .filter(|atom| !atom.is_empty())
            .filter(|atom| {
                let turkish = atom.replace('İ', "i").replace('I', "ı").to_lowercase();
                let lower = atom.to_lowercase();
                !(WORDS.split_whitespace()).any(|word| word == lower || word == turkish)
            })
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn only_known_tokens_stay() {
        for (text, expected) in [
            (
                "Payment failed for Ayşe Yılmaz, card visa-4242",
                "Payment failed for <*> card <*>",
            ),
            (
                "Payment failed for Ayşe Yılmaz, card visa-<NUM>",
                "Payment failed for <*> card <*>",
            ),
            (
                "Login failed for user 'veli' from <IP>",
                "Login failed for user <*> from <IP>",
            ),
            ("Kullanıcı <NUM> giriş yaptı", "Kullanıcı <NUM> giriş yaptı"),
            (
                "İstek BAŞARISIZ: zaman aşımı",
                "İstek BAŞARISIZ: zaman aşımı",
            ),
            (
                "Order <ORDER> (<NUM> items) - ok",
                "Order <ORDER> (<NUM> items) - ok",
            ),
            ("Order <ACME> done", "Order <*> done"),
            ("order_created user.login", "order_created user.login"),
            ("passWord TimeOut", "<*>"),
            ("retry ...  now?", "retry ... <*>"),
            ("!!!! error!!!!", "<*>"),
            ("<*> <*> done", "<*> done"),
            ("hunter2 user hunter2", "<*> user <*>"),
            ("user\u{200b} error", "<*> error"),
            // Words that are surnames here
            ("User Sally Field logged in", "User <*> logged in"),
            ("Sayın Mansur Yavaş", "<*>"),
            ("Yavaş sorgu", "Yavaş sorgu"),
            ("Müşteri 'Mehmet KART' bulunamadı", "Müşteri <*> bulunamadı"),
            ("user O'Neill Lock: denied", "user <*> denied"),
            ("user Field, Sally not found", "user <*> not found"),
            // and are not here
            ("Acme: Field missing", "<*> Field missing"),
            ("acme Field, field missing", "<*> Field, field missing"),
            ("Acme field missing", "<*> field missing"),
            ("Acme (Field missing)", "<*> (Field missing)"),
            ("Stripe Webhook Error", "<*> Error"),
            ("Field, sally", "Field, <*>"),
            // The Kelvin sign
            ("\u{212a}ey key Key", "<*> key Key"),
            ("", ""),
        ] {
            assert_eq!(redacted(text), expected, "{text}");
        }
    }

    /// Theorem 1 on every text of up to seven pieces over an alphabet with a character of each
    /// kind; and ρ(ρ(m)) = ρ(m).
    #[test]
    fn no_atom_outside_the_vocabulary_exhaustively() {
        const PIECES: [&str; 9] = ["a", "x", "É", "7", " ", "'", "<", ">", "<IP>"];
        let mut texts = 0;
        for length in 0..=6_u32 {
            for no in 0..PIECES.len().pow(length) {
                let text: String = (0..length)
                    .map(|i| PIECES[no / PIECES.len().pow(i) % PIECES.len()])
                    .collect();
                let once = redacted(&text);
                // `a` is the only word that can be written with these pieces
                let left = once.replace("<IP>", " ").replace("<*>", " ");
                assert!(!left.contains(['x', 'É', '7']), "{text} → {once}");
                assert!(!left.contains("aa"), "{text} → {once}");
                assert_eq!(redacted(&once), once, "{text}");
                texts += 1;
            }
        }
        assert!(texts > 500_000);
    }

    /// Theorem 1 on random messages of words, near words, signs and random characters, checked
    /// with the second definition.
    #[test]
    fn no_atom_outside_the_vocabulary_in_random_messages() {
        let words: Vec<&str> = WORDS.split_whitespace().collect();
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut random = |below: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % below as u64) as usize
        };
        let mut kept = 0;
        for _ in 0..3_000 {
            let mut message = String::new();
            for _ in 0..random(20) {
                match random(8) {
                    0..=2 => message.push_str(words[random(words.len())]),
                    3 => message.push_str(&words[random(words.len())].to_uppercase()),
                    4 => message.push(char::from(33 + random(94) as u8)),
                    5 => message.extend(char::from_u32(random(0x3000) as u32)),
                    6 => message.push_str(["<IP>", "<ORDER>", "<X>", "<*>"][random(4)]),
                    _ => message.push(' '),
                }
            }
            let safe = redacted(&message);
            let outside = atoms_outside_the_vocabulary(&safe);
            assert!(outside.is_empty(), "{message:?} → {safe:?}: {outside:?}");
            kept += usize::from(safe.contains(char::is_alphabetic));
        }
        assert!(kept > 500);
    }

    /// The other half of a name, on every message of up to five tokens of nine kinds, against the
    /// rule written down token by token.
    #[test]
    fn known_words_next_to_a_hidden_name_are_hidden() {
        const TOKENS: [&str; 9] = [
            "field", "Field", "LOCK'", "Field,", "x1", "sally", "Sally", "Sally:", "<IP>",
        ];
        for length in 0..=5_u32 {
            for no in 0..TOKENS.len().pow(length) {
                let tokens: Vec<&str> = (0..length)
                    .map(|i| TOKENS[no / TOKENS.len().pow(i) % TOKENS.len()])
                    .collect();
                let mut expected = Vec::new();
                for (i, token) in tokens.iter().enumerate() {
                    let previous = i.checked_sub(1).map(|i| tokens[i]);
                    let next = tokens.get(i + 1).copied();
                    let stays = match *token {
                        "field" | "<IP>" => true,
                        "Field" | "LOCK'" => previous != Some("Sally"),
                        "Field," => {
                            previous != Some("Sally") && !matches!(next, Some("Sally" | "Sally:"))
                        }
                        _ => false,
                    };
                    let shown = if stays { token } else { HIDDEN };
                    if shown != HIDDEN || expected.last() != Some(&HIDDEN) {
                        expected.push(shown);
                    }
                }
                let once = redacted(&tokens.join(" "));
                assert_eq!(once, expected.join(" "), "{tokens:?}");
                assert_eq!(redacted(&once), once, "{tokens:?}");
            }
        }
    }

    /// Every capital that a letter of the list has in Unicode, but only the ordinary one is
    /// accepted: which one was written would be a value of the log.
    #[test]
    fn only_ordinary_capitals_are_accepted() {
        let mut accepted = Vec::new();
        for letter in ('\0'..=char::MAX).filter(|letter| letter.is_alphabetic()) {
            for rest in ["ey", "ession", "ptal", "şlem"] {
                if is_word(&format!("{letter}{rest}")) {
                    accepted.push(format!("{letter}{rest}"));
                }
            }
        }
        accepted.sort_unstable();
        let mut expected = [
            "key", "Key", "session", "Session", "iptal", "Iptal", "İptal", "işlem", "Işlem",
            "İşlem",
        ];
        expected.sort_unstable();
        assert_eq!(accepted, expected);
    }

    #[test]
    fn the_word_list_is_as_described() {
        let words: Vec<&str> = WORDS.split_whitespace().collect();
        for word in &words {
            assert!(word.chars().all(char::is_alphabetic), "{word}");
            assert!(!word.contains(char::is_uppercase), "{word}");
        }
        let longest = words.iter().map(|word| word.chars().count()).max();
        assert_eq!(longest, Some(LONGEST));
        // First names, and surnames that no message needs; many are, or look like, words of messages
        for name in "
            abel ada adem ahmet akın alan ali alp amber angel angela april arda art aslan asya aslı
            august austin aydın ayla ayşe barış basil bilge bill bora bulut burak can cem ceren
            chase chuck cihan constant coşkun çelik çınar dale daisy damla dawn dean demir deniz
            derya destiny devrim dilek doğan doğu drew duman ece efe ege ekin elif emir emre engin
            erdem ersin esen eylül faith fatma fidan fırat frank gökçe gonca grace grant güneş gül
            güven hakan harmony hasan hikmet hope hunter hüseyin ışık ilker ivy jack jade jasmine
            jay john joy june kadir kaya kemal kerem kılıç kurt lance lily mark marşal mason max
            may mehmet melek merve mert mike mine murat mustafa nur olive onur ozan özgür öztürk
            pat pearl penny pınar polat rich rob robin rose ruby savaş sedef serkan sevgi sinan
            stone summer şahin şeker taylor tekin toprak tuna turan umut uğur ünal veli violet wade
            will yağmur yaşar yıldız yılmaz yusuf zafer zeynep arzu burcu çağla çağrı defne eda
            erkan fatih gamze hasret haydar imdat işıl metin nehir nisan onay özlem poyraz selim
            sevinç simge sude şen tarık yeter acar akın aksoy aktaş arslan ateş avcı bozkurt çakır
            çetin duman er erdoğan güler güngör güzel ince kaplan kara karaca keskin kısa koç
            korkmaz köse özcan özdemir özer özkan sarı sezer sönmez şimşek taş turan tunç uçar
            uysal yalçın yavuz yıldırım yüksel ali baker banks bell best black bond brooks brown
            bush carter church clark cole cook cooper cross fisher ford foster fox good gray green
            hall hardy hill holder house hughes king knight lane lee little love major marsh miles
            miller moore moss noble parker parks pope porter powers price quick ray reed rice sharp
            short small smith street strong turner walker ward waters weaver wells west white
            winter wise wolf wood wright young"
            .split_whitespace()
        {
            assert!(!words.contains(&name), "{name}");
        }
        for class in CLASSES.split_whitespace() {
            assert!(is_common_class(class));
        }
        assert!(!is_common_class(r"App\Exceptions\AcmeException"));
    }
}
