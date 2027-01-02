# veylog

[![CI](https://github.com/Veysel440/veylog/actions/workflows/ci.yml/badge.svg)](https://github.com/Veysel440/veylog/actions/workflows/ci.yml)
[![Sürüm](https://img.shields.io/github/v/release/Veysel440/veylog?label=s%C3%BCr%C3%BCm)](https://github.com/Veysel440/veylog/releases/latest)
[![crates.io](https://img.shields.io/crates/v/veylog.svg)](https://crates.io/crates/veylog)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange.svg)](https://www.rust-lang.org)
[![Lisans: MIT](https://img.shields.io/badge/lisans-MIT-blue.svg)](LICENSE)

**Laravel log dosyalarını, tekrar eden hataların okunabilir bir özetine çeviren hızlı komut satırı
aracı.** Rust ile yazıldı; tek bir çalıştırılabilir dosyadır, projeye paket eklemek ya da PHP kurmak
gerekmez.

[Kurulum](#kurulum) · [Kullanım](#kullanım) · [Örnekler](#örnekler) ·
[Nasıl çalışır](#nasıl-çalışır) · [Performans](#performans) · [Sınırlamalar](#sınırlamalar) ·
[Belgeler](#belgeler) · [English](README.md)

`storage/logs/laravel.log` kısa sürede binlerce satıra ulaşır: aynı hata yüzlerce kez
tekrarlanır, stack trace'ler satır sayısını şişirir, gerçekten önemli olan kayıt kalabalıkta
kaybolur. veylog dosyayı okur ve şu sorulara cevap verir:

- Hangi hatalar tekrar ediyor, kaç kez, hangi seviyede?
- Kodun neresinde oluşuyorlar?
- Ne zaman başladılar, son dağıtımdan sonra ne değişti?
- Hangi hata bir anda patladı, hangisi daha önce hiç görülmemişti?

```text
$ veylog ornekler/laravel.log
ornekler/laravel.log: 205 satır
  Kayıt         : 59
  Devam satırı  : 143
  Yetim satır   : 3
  Zaman aralığı : 2026-10-24 08:59:58 → 2026-10-24 18:31:07

Seviyeler:
  CRITICAL     2
  ERROR       16
  WARNING      6
  NOTICE       1
  INFO        31
  DEBUG        3

Kalıplar: 45 farklı mesaj → maskeleyince 27 → Drain ile 23 kalıp (eşik 0,7) → parmak iziyle 24 grup
  adet  seviye     ilk       son       kalıp
     2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<SAYI>]
                                       örnek: Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]
                                       konum: app/Http/Middleware/HizSiniri.php:22, handle() (RedisException)
     6  ERROR      16:10:02  16:16:02  cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…
                                       örnek: cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes…
                                       kullanıcı: 5
                                       konum: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                       önceki istisna: ConnectException (CurlFactory.php:275)
     4  ERROR      15:02:11  16:58:12  Undefined array key "kargo_ucreti"
                                       kullanıcı: 4
                                       konum: app/Services/SepetHesaplayici.php:88, toplam() (ErrorException)
     3  ERROR      09:14:20  17:55:03  SQLSTATE[<SAYI>]: Integrity constraint violation: <SAYI> Duplicate entry '<EPOS…
                                       örnek: SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'a…
                                       değerler: Ayşe ×1, Mehmet ×1, Zeynep ×1
                                       konum: app/Http/Controllers/KayitController.php:38, store() (UniqueConstraintViolationException)
     1  ERROR      09:47:12  09:47:12  Attempt to read property "ad" on null
                                       konum: app/Http/Controllers/KategoriController.php:54, goster() (ErrorException)
     1  ERROR      11:30:44  11:30:44  App\Jobs\FaturaGonder has been attempted too many times.
                                       konum: uygulama kodunda bulunamadı (MaxAttemptsExceededException)
     1  ERROR      13:18:20  13:18:20  Attempt to read property "ad" on null
                                       konum: app/Http/Controllers/UrunController.php:72, goster() (ErrorException)
     3  WARNING    16:10:03  16:12:41  Ödeme sağlayıcısı yanıt vermedi, sipariş <SAYI> için yeniden denenecek (deneme …
                                       örnek: Ödeme sağlayıcısı yanıt vermedi, sipariş 1047 için yeniden denenecek (de…
     1  WARNING    09:33:05  09:33:05  Yavaş sorgu (<SAYI> ms): select * from `siparisler` where `kullanici_id` = <SAY…
                                       örnek: Yavaş sorgu (1532 ms): select * from `siparisler` where `kullanici_id` =…
     1  WARNING    10:58:51  10:58:51  Yavaş sorgu (<SAYI> ms): select * from `urunler` where `kategori_id` = <SAYI> a…
                                       örnek: Yavaş sorgu (2210 ms): select * from `urunler` where `kategori_id` = 12 …
  … 14 satır daha; tümünü görmek için --hepsi
```

Tablo, örnek logdaki bir günün hikâyesini anlatıyor: 15:00'teki dağıtımdan iki dakika sonra
başlayan `kargo_ucreti` hatası, 16:10–16:16 arasındaki ödeme zaman aşımları ve 17:05'teki
Redis çöküşü. `Attempt to read property "ad" on null` iki ayrı satırda: mesajları aynı, ama
biri kategori sayfasında, öteki ürün sayfasında oluşan iki ayrı hata.

> **Not:** Arayüz varsayılan olarak İngilizcedir. Türkçe için `--dil tr` verin ya da bir kez
> `VEYLOG_LANG=tr` ortam değişkenini ayarlayın ([arayüz dili](#arayüz-dili)); bu sayfadaki
> örnekler Türkçe arayüzledir.

## Öne çıkanlar

### Gruplama

- **Satırlar değil, kalıplar.** Mesajlardaki değişken kısımlar maskelenir (`<SAYI>`, `<IP>`,
  `<YOL>`...) ve mesajlar [Drain](https://jiemingzhu.github.io/pub/pjhe_icws2017.pdf)
  algoritmasıyla kalıplara ayrılır: yukarıdaki 59 kayıt 24 satıra iner.
- **Kategorik konumlar.** Koddan gelen değerler (sınıf adları, sabitler, olay adları,
  tırnaklı anahtarlar) sıradan kelimelerden biçimleriyle ayrılır: `İş tamamlandı:
  App\Jobs\FaturaGonder` ile `İş tamamlandı: App\Jobs\EpostaGonder` yüz farklı iş beklenmeden
  tek kalıpta birleşir, `Ödeme alındı` ile `Ödeme reddedildi` birleşmez. Her `<*>` konumunun
  en sık değerleri adetleriyle raporda yazılır.
- **Hatanın yeri.** Stack trace'ten istisna sınıfı, uygulama kodundaki ilk satır ve o satırın
  içinde bulunduğu fonksiyon çıkarılır. Vendor, giriş noktaları ve middleware'in
  `$next($request)` satırı atlanır; Blade hatalarında şablonun kendisi gösterilir. Kodun farklı
  yerlerinden gelen aynı mesaj, farklı durum kodlu HTTP hataları ve farklı kuyruk işlerinin
  başarısızlıkları ayrı satırlardadır.
- **Hatanın nedeni.** `Log::error('Sipariş tamamlanamadı', ['exception' => $e])` yalnızca neyin
  olmadığını söyler. İstisnanın kendi metni satırın altında, mesajlar gibi maskelenmiş olarak
  yazılır; birden çoksa adetleriyle: `istisna: Kart limiti yetersiz ×3`. Mesajda zaten geçen bir
  metin yinelenmez.
- **Sardığı istisnalar.** Laravel, bir istisnanın sardığı istisnaları da aynı kayda yazar. En yakınından en
  derindekine gösterilirler: `önceki istisna: QueryException (Connection.php:825) ← PDOException
  (Connector.php:66)`. Bağı logun kendisi yazmıştır, tahmin yoktur; gruplama değişmez.
- **Kaç kişinin başına geldi.** Satırın altındaki `kullanıcı: 90`, kayıtlarındaki farklı kullanıcıların sayısıdır:
  300 hata döngüye girmiş tek bir kullanıcı da olabilir 300 kullanıcı da. Laravel her istisnayla `userId` yazar,
  ayar gerekmez; `--siralama kullanici` en çok kişinin karşılaştığı hataları başa alır. Kullanıcı numaraları
  yazılmaz.
- **Dağıtımlara dayanıklı.** Hata satırla değil fonksiyonla tanınır: bir dağıtım dosyanın
  üstüne satır eklese de aynı hata aynı kalır. Closure'lar tanımlandıkları fonksiyonla ayrılır
  (`{closure:olustur()}`). Proje kökü yollardan silinir: sıfır kesintili dağıtımlarda (Forge,
  Envoyer) klasör her seferinde değişse de aynı hata tek satırda kalır.
- **Nadir hatalar selden ayrılır.** Yüz binlerce başka mesajın arasındaki birkaç kritik hata kendi
  satırında kalır: 200.000 kayıtlık bir INFO selinde, her biri iki kez yazılmış 10.000 farklı kritik
  hatanın 9.998'i kaldı ([ölçümler](docs/DOGRULUK-RAPORU.md), [hâlâ kaybolanlar](#sınırlamalar)).

### Zaman

- **Dağıtımdan önce ve sonra.** `--karsilastir 15:00` logu ikiye böler ve o andan sonra yeni
  çıkan, kaybolan, belirgin şekilde artan ya da azalan hataları listeler. Her birinin yanında
  kanıtının güçlü mü, yoksa hiçbir şey değişmeden de görülebilecek kadar zayıf mı olduğu yazar.
  Dağıtımın saatini bilmiyorsanız `--karsilastir surum` onu yığın izlerinden bulur.
- **Ani artışlar.** `--ani-artis 5` her kalıbın WARNING ve üstündeki kayıtlarını beşer
  dakikalık dilimlerde sayar ve olağan seviyesinden sıçradığı anları bulur. Olağan seviye
  medyanla, dalgalanma MAD ile ölçülür; aranan patlama kendi ölçüsünü bozmaz.
  Her artış, nedeniyle birlikte güçlü ya da zayıf diye etiketlenir. Yavaşça yükselen ya da hiçbir dilimi
  göze çarpmadan saatlerce süren sorunlar da bulunur.
- **Düzenli tekrarlayan hatalar.** `--duzenli` her saatin aynı dakikasında, her gece 03:00'te ya da 90 saniyede bir gelen
  hataları bulur ve zamanını yazar: `her gün, 03:00; 7 turda 7 kez`. Bakılacak yer kullanıcıların yaptıkları değil,
  o saatte çalışan iştir.
- **Daha önce hiç görülmemiş hatalar.** `--hafiza <dosya>` önceki çalıştırmaların hata gruplarını
  hatırlar ve ilk kez görülenleri listeler; `--hata-ver ilk-kez` bir CI adımını onlarda durdurur.
- **Bilinen ve düzeltilen hatalar.** `--biliniyor` ve `--duzeltildi` hakkında karar verdiğiniz hatayı
  tablonun sonuna alır; düzeltildi denen hata yeniden görülürse geri geldiği, görülmezse bunun bir şey
  kanıtlayıp kanıtlamadığı yazılır.
- **Canlı izleme.** `--izle` raporu yazar, sonra eklenen kayıtları okumaya devam eder ve yeni kayıt
  geldikçe raporu yeniden çizer; `--son 1sa` ile hep son bir saat görünür. Döndürülen log baştan
  okunur, `tail -f` ile gelen bir akış da izlenebilir.

### Gizlilik ve güvenlik

- **Gizli veriler kendiliğinden maskelenir.** Bilinen biçimlerdeki parola, jeton ve anahtarlar,
  örnekler dahil her biçimde `<GIZLI>` olur. `--maskele 'SIPARIS=SP-[0-9]+'` kendi kurallarınızı
  ekler.
- **Bir kez adıyla geçen değer her yerde gizlenir.** Log bir kayıtta değerin önüne `password=` yazdıysa aynı
  değer, gizli olduğunu söyleyen bir şeyin olmadığı öteki kayıtlarda da gizlenir
  ([örnek](#logun-yalnızca-bir-kez-adıyla-yazdığı-değer)).
- **Kendi gizli değerleriniz.** `--gizli-dosya .env` o dosyadaki parolaları ve anahtarları logda
  geçtikleri her yerde gizler; sıradan bir kelimeye benzeyen parolayı da
  ([örnek](#env-dosyanızdaki-gizli-değerler)). Dosya ancak siz adını verirseniz okunur.
- **Paylaşılacak rapor.** `--guvenli` ters yoldan gider: yalnızca programın içindeki listede bulunan
  kelimeler yazılır, mesajdaki öteki her şey `<*>` olur ([örnek](#paylaşılacak-rapor)).
- **Güvenilmeyen girdi.** Log mesajlarındaki kontrol karakterleri ve görünmeyen karakterler terminale
  olduğu gibi ulaşmaz: logu yazabilen biri raporun nasıl göründüğünü değiştiremez. Mesajlar için
  ayrılan bellek sınırlıdır; özel yazılmış bir logla veylog'u yavaşlatmanın bilinen yolları kapatıldı.
- **Yerel.** veylog hiçbir ağ bağlantısı açmaz; HTML rapor da açmaz.

### Girdi ve çıktı

- **Gerçek loglara dayanıklı.** Laravel'in metin biçimi ve Monolog'un JSON satırları (aynı
  dosyada karışık olsalar bile), ISO 8601 zamanlar, Windows yolları (Herd, Laragon),
  standart girdi, bozuk JSON satırları ve geçersiz UTF-8. nginx, Apache, PHP ve PHP-FPM
  logları, syslog, Java, Python ve başka programların metin ve JSON logları da seçeneksiz okunur; başka bir biçim `--desen` ve
  `--zaman-bicimi` ile verilir.
- **Kapsayıcı logları.** Docker'ın, Kubernetes'in ve Podman'ın dosyaları ve `docker compose logs`,
  `docker service logs`, `aws logs tail` ve `grep` çıktıları, canlı izlenirken de, içlerindeki log gibi okunur.
  PowerShell'in UTF-16 yazdığı dosyalar da okunur.
- **Sıkıştırılmış loglar.** `.gz`, `.xz`, `.zst`, `.bz2`, `.lz4`, `.zip` ve `.tar` dosyaları diske açılmadan,
  kütüphanesiz okunur. Bir `.zip`'in ya da `.tar.gz`'nin içindeki her dosya ayrı bir logdur; düz ve sıkıştırılmış
  dosyalar birlikte verilebilir.
- **Birden çok dosya, tek rapor.** `veylog "laravel-*.log"` günlük logları kayıtlarının sırasıyla
  okur. Her satırda hangi dosyalardan geldiği yazar: `log: web2/laravel.log ×5` tek bir sunucunun hatasıdır.
- **Büyük loglar.** 100 GB'lık yapay bir log dört çekirdekte, işlemciye göre 6,5–9,5 dakikada, 110 MB
  bellekle özetlenir ([performans](#performans)).
- **Dört çıktı biçimi.** Terminal için tablo, betikler ve CI adımları için JSON, GitHub issue'ları ve
  PR'lar için Markdown, arama, filtreler ve zaman çizelgesiyle tek dosyalık [HTML rapor](#html-rapor).
- **Etkileşimli arayüz.** `--arayuz` (`--tui`) raporu klavyeyle gezdirir: arama, sırayı değiştirme,
  bir hatanın ayrıntısı; `--izle` ile ekran logu izler ([tuşlar ve sınırlar](#etkileşimli-arayüz)).
- **Logda yazmayanlar.** `--kalite` logda eksik olan bilgileri ve raporu nasıl etkilediklerini listeler: istisnası, yeri ya
  da kullanıcısı yazılmamış hatalar, trafiği ölçmeye yetmeyen kayıtlar. Logun henüz göstermediği hataları da kestirir
  ([örnek](#logda-yazmayanlar)).
- **İki dil.** Yardım, rapor ve bütün mesajlar İngilizce (varsayılan) ve Türkçedir
  (`--dil tr`). JSON çıktısı her dilde aynıdır.
- **İki bağımlılık.** [regex](https://crates.io/crates/regex) ve `--arayuz` için Crossterm arka
  ucuyla [Ratatui](https://ratatui.rs). JSON okuyucu ve yazıcı, Drain, istatistik hesapları ve
  komut satırı ayrıştırıcı elle yazıldı; doğrulukları referans uygulamalarla (serde_json, SciPy,
  NumPy, Drain3) karşılaştırılarak sınanır.

## Kurulum

> Son sürüm **0.3.0**'dır. Bu sayfa `main` dalını anlatır, orada daha çoğu var: `--arayuz`,
> `--bicim html`, `--hata-ver`, `--hafiza`, `--maskele`, `--guvenli`, tek raporda birden çok dosya ve
> [performans](#performans) bölümündeki sayıların çoğu. Yeni sürüm çıkana kadar bunlar için
> [depodan kurun](#cargo-ile); yenilikler [CHANGELOG.md](CHANGELOG.md) dosyasındadır (İngilizce).

### Hazır program

[Sürümler](https://github.com/Veysel440/veylog/releases/latest) sayfasında Linux, macOS ve
Windows için derlenmiş program bulunur; Rust kurmak gerekmez.

| Sistem | Dosya |
|---|---|
| Linux (x86_64, statik; her dağıtımda çalışır) | `veylog-x86_64-unknown-linux-musl.tar.gz` |
| macOS (Apple Silicon) | `veylog-aarch64-apple-darwin.tar.gz` |
| macOS (Intel) | `veylog-x86_64-apple-darwin.tar.gz` |
| Windows (x86_64) | `veylog-x86_64-pc-windows-msvc.zip` |

Her arşivin yanında SHA-256 özeti (`.sha256`) de yayımlanır. Linux'ta (WSL dahil) indirme,
doğrulama ve kurulum:

```bash
curl -LO https://github.com/Veysel440/veylog/releases/latest/download/veylog-x86_64-unknown-linux-musl.tar.gz
curl -LO https://github.com/Veysel440/veylog/releases/latest/download/veylog-x86_64-unknown-linux-musl.sha256
sha256sum -c veylog-x86_64-unknown-linux-musl.sha256
tar -xzf veylog-x86_64-unknown-linux-musl.tar.gz
sudo mv veylog /usr/local/bin/
veylog --surum
```

macOS'ta dosya adlarındaki hedefi değiştirmek yeterlidir; özet `shasum -a 256 -c` ile
doğrulanır. Arşiv tarayıcıyla indirildiyse macOS ilk çalıştırmada uyarabilir:
`xattr -d com.apple.quarantine veylog`.

Windows'ta (PowerShell):

```powershell
Invoke-WebRequest https://github.com/Veysel440/veylog/releases/latest/download/veylog-x86_64-pc-windows-msvc.zip -OutFile veylog.zip
Expand-Archive veylog.zip -DestinationPath veylog
.\veylog\veylog.exe --surum
```

`veylog.exe` tek başına çalışır; Visual C++ çalışma zamanı gibi ek bir kurulum gerekmez. Her
klasörden çalıştırmak için `veylog` klasörünü `PATH`'e ekleyin.

Ekranda Türkçe harfler doğru görünür. Windows'la gelen Windows PowerShell 5.1 ise bir dosyaya
ya da başka bir programa yönlendirilen çıktıyı (`> rapor.md`, `| jq`) yeniden kodlar ve
Türkçe harfleri bozar; PowerShell 7.4 ve sonrası (`winget install Microsoft.PowerShell`)
baytları olduğu gibi aktarır. 5.1'de yönlendirme `cmd` ile yapılabilir:

```powershell
cmd /c "veylog --bicim markdown storage\logs\laravel.log > rapor.md"
cmd /c "veylog --dil tr --bicim html storage\logs\laravel.log > rapor.html"
```

### Cargo ile

[Rust](https://rustup.rs) 1.88 ya da daha yenisi kuruluysa
[crates.io](https://crates.io/crates/veylog)'dan:

```bash
cargo install veylog --locked
```

Program `~/.cargo/bin` klasörüne kurulur; rustup bu klasörü `PATH`'e ekler. Henüz sürüme
girmemiş son değişiklikler için: `cargo install --git https://github.com/Veysel440/veylog --locked`

### Kaynaktan

```bash
git clone https://github.com/Veysel440/veylog.git
cd veylog
cargo build --release
./target/release/veylog ornekler/laravel.log
```

## Kullanım

```text
veylog [SEÇENEKLER] <log-dosyası>...
```

| Seçenek | Açıklama | Varsayılan |
|---|---|---|
| `-e`, `--esik <sayı>` | Drain benzerlik eşiği, 0 ile 1 arası. Büyüdükçe kalıplar daha az birleşir. | 0,7 |
| `--konum <tür>` | Bir hatanın yeri neyle belirlensin: `metot` (dosya ve fonksiyon; satırlar kaysa da hata aynı kalır) ya da `satir` (dosya ve satır, 0.1'deki gibi). | `metot` |
| `-n`, `--ilk <sayı>` | Tabloda gösterilecek satır sayısı. | 10 |
| `--hepsi` | Tablonun tamamını göster. | |
| `-s`, `--siralama <ölçüt>` | Tablonun sırası: `onem`, `adet`, `yeni` ya da `kullanici`. | `onem` |
| `-b`, `--bicim <ad>` | Çıktının biçimi: `metin`, `json`, `markdown` ya da `html`. | `metin` |
| `-k`, `--karsilastir <zaman>` | Logu bu anda ikiye böl ve iki yarıyı karşılaştır. Zaman: `15:00`, `15:00:30`, `2026-10-24` ya da `"2026-10-24 15:00"`. `surum`: logun yeni sürüme geçtiği yerden (`releases/41/` → `releases/42/`). | |
| `-a`, `--ani-artis <dakika>` | Logu bu uzunlukta dilimlere böl; her kalıbın WARNING ve üstündeki kayıtlarının olağan seviyesinden sıçradığı anları bul (1–1440). | |
| `--duzenli` | Zamanlanmış bir işinkiler gibi düzenli tekrarlayan hataları bul: WARNING ve üstündeki kayıtları aynı saatlerde (her saat, :07; her gün, 03:02; 5 dakikada bir) ya da sabit aralıkla gelen kalıplar. En az 3 tekrar gerekir. | |
| `--kalite` | Logda ne yazmadığını, raporun bu yüzden neyi gösteremediğini yaz: istisnası, yeri ya da kullanıcısı olmayan hatalar, hiçbir kayda ait olmayan satırlar, ölçülemeyen trafik. Logun henüz göstermediği hataları da kestirir. | |
| `--seviye <seviye>` | Yalnızca bu seviye ve üstündeki kayıtlar: `debug`, `info`, `notice`, `warning`, `error`, `critical`, `alert`, `emergency`. | |
| `--baslangic <zaman>` | Yalnızca bu andan (dahil) sonraki kayıtlar. Zaman `--karsilastir` gibi yazılır. | |
| `--bitis <zaman>` | Yalnızca bu andan (hariç) önceki kayıtlar. | |
| `--son <süre>` | Yalnızca logun son kısmı: en yeni kayıttan bu kadar öncesinden bu yana. Süre: `30dk`, `2sa`, `1g`, `1sa30dk`. | |
| `--saat-dilimi <dilim>` | Zamanları bu saat diliminde göster: `+03:00`, `-05:30`, `Z` (UTC). Saat dilimi yazılı kayıtlar bu dilime çevrilir. | logda yazılı ilk dilim |
| `--desen <desen>` | Bir kaydı başlatan satırın biçimi: Monolog'un biçim dizgesi (`"%datetime% [%level_name%] %message% %context%"`) ya da adlandırılmış gruplu bir düzenli ifade. | Laravel'in biçimi |
| `--maskele <AD=DESEN>` | Bu düzenli ifadeye uyan parçalar da `<AD>` olsun: yalnızca orada ayrılan mesajlar tek kalıp olur. Desende grup varsa yalnızca grup değişir. Yinelenebilir. | |
| `--gizli-dosya <dosya>` | Bu `.env` dosyasındaki parolaları, anahtarları ve jetonları logda geçtikleri her yerde gizle; URL'deki ya da JSON'daki gibi kodlanmış olsalar da. 8 karakterden kısa değerler ve sıradan kelimeler alınmaz; standart hataya ayarlarının adı yazılır, hiçbir değer yazılmaz. Yinelenebilir. | |
| `--ayri-yaz <dosya>` | `ERROR` ve üstünde kendi satırı olmayan kayıtların maskeli mesajlarını bu dosyaya da yaz; sütunları sekmeyle ayrılır, her mesaj bir satırdır. Dosya daha olmamalı. `--izle` ve `--arayuz` ile birlikte kullanılamaz. | |
| `--guvenli` | Paylaşılabilir rapor: logdan yalnızca programın listesindeki kelimeler yazılır, öteki her şey `<*>` olur; dosyalar ve uygulamanın sınıfları numaralanır. `--hafiza`, `--izle` ve `--arayuz` ile kullanılamaz. | |
| `--zaman-bicimi <biçim>` | Zamanın biçimi, PHP'nin `date()` dizgesiyle: `"d.m.Y H:i:s"`, `"d/M/Y:H:i:s O"`, `"U"`. | `2026-10-24 14:03:11` ya da ISO 8601 |
| `--izle` | Logu canlı izle: sonuna kadar oku, raporu yaz, eklenen kayıtlar geldikçe yeniden çiz. Yalnızca metin biçiminde; `--karsilastir` ile kullanılamaz. | |
| `--hata-ver <koşullar>` | Rapor yazıldıktan sonra virgülle ayrılmış bu koşullardan biri tutarsa `3` koduyla çık: bir seviye (`error`: o seviyede ya da üstünde bir kayıt), `yeni`, `artan` (`--karsilastir` gerekir), `ani-artis` (`--ani-artis` gerekir) ya da `ilk-kez`, `geri-geldi` (`--hafiza` gerekir). `--izle` ile kullanılamaz. | |
| `--hafiza <dosya>` | Raporu bu dosyadaki hatalarla karşılaştır, ilk kez görülen grupları listele, sonra bu raporu dosyaya ekle. İlk çalıştırma dosyayı oluşturur. `--izle` ve `--arayuz` ile kullanılamaz. | |
| `--hafiza-salt-okunur` | `--hafiza` ile: dosyayla karşılaştır ama dosyayı değiştirme. | |
| `--biliniyor <metin>` | `--hafiza` ile: kalıbında ya da yerinde bu metin geçen grubu bilinen diye işaretle. Sonraki raporlarda tablonun sonunda durur. Yinelenebilir. | |
| `--duzeltildi <metin>` | `--hafiza` ile: grubu düzeltildi diye işaretle. O da sona alınır; logun bugünkü sonundan sonra yine görülürse geri gelenler listesine girer. Yinelenebilir. | |
| `--isareti-kaldir <metin>` | `--hafiza` ile: grubun işaretini kaldır. Yinelenebilir. | |
| `--aralik <süre>` | İzlemede girdiye bu sıklıkla bak; raporu en sık bu kadarda bir çiz. Süre `--son` gibi, `ms` de olur (`500ms`); 100 ms ile 1 sa arası. | `2sn` |
| `--arayuz` | Raporu yazmak yerine klavyeyle gezdir. `--ilk` verilmezse bütün kalıplar gösterilir. Terminal gerektirir; `-`, `--bicim json`, `markdown` ya da `html`, `--hata-ver`, `--karsilastir`, `--ani-artis`, `--duzenli`, `--kalite` ve `--hafiza` ile kullanılamaz. `--izle` ile ekran normal bir dosyayı izler. | |
| `--dil <dil>` | Arayüzün dili: `en` ya da `tr`. `VEYLOG_LANG` (ya da `VEYLOG_DIL`) ortam değişkeniyle de seçilir. | `en` |
| `-h`, `--yardim` | Yardımı göster (`--help` da olur). | |
| `-V`, `--surum` | Sürümü göster (`--version` da olur). | |

```bash
# Varsayılan ayarlarla
veylog storage/logs/laravel.log

# Son ortaya çıkan sorunlar önce, tablonun tamamı
veylog --siralama yeni --hepsi storage/logs/laravel.log

# 15:00'teki dağıtımdan önce ve sonra: yeni çıkan, kaybolan ve artan hatalar
veylog --karsilastir 15:00 storage/logs/laravel.log

# Aynı fonksiyonun farklı satırlarındaki hatalar ayrı ayrı
veylog --konum satir storage/logs/laravel.log

# Beşer dakikalık dilimlerde olağan seviyesinden sıçrayan hatalar
veylog --ani-artis 5 storage/logs/laravel.log

# Her saat ya da her gece aynı anda gelen hatalar
veylog --duzenli storage/logs/laravel.log

# Daha iyi bir rapor için bu uygulama loga ne yazmalı?
veylog --kalite storage/logs/laravel.log

# Logun son iki saatindeki hatalar; ya da yalnızca dünkü 14:00–16:00
veylog --seviye error --son 2sa storage/logs/laravel.log
veylog --baslangic "2026-10-23 14:00" --bitis "2026-10-23 16:00" storage/logs/laravel.log

# UTC'de yazılmış bir log, Türkiye saatiyle
veylog --saat-dilimi +03:00 storage/logs/laravel.log

# Biçimi config/logging.php'de değiştirilmiş bir log: Monolog'un biçim ve tarih dizgeleri
veylog --desen '%datetime% [%level_name%] %message% %context%' --zaman-bicimi 'd.m.Y H:i:s' storage/logs/laravel.log

# Ekim ayının günlük logları tek raporda; tırnak, deseni veylog'un kendisinin açması içindir
veylog "storage/logs/laravel-2026-10-*.log"

# SP-1042 gibi sipariş numaraları bu uygulamaya özgü: onlar da yer tutucu olsun
veylog --maskele 'SIPARIS=SP-[0-9]+' storage/logs/laravel.log

# Bu dosyadaki parolalar ve anahtarlar logda geçtikleri her yerde gizlensin
veylog --gizli-dosya .env storage/logs/laravel.log

# Tablonun tek tek gösteremediği önemli hataların maskeli mesajları
veylog --ayri-yaz ayri-gorunmeyen.txt storage/logs/laravel.log

# Dışarıdan birine verilecek rapor: uygulamanın adı, değeri, dosyası, sınıfı yazılmaz
veylog --dil tr --guvenli --bicim html storage/logs/laravel.log > rapor.html

# Hangi hatalar daha önce hiç görülmedi? Dosya onları çalıştırmalar arasında hatırlar
veylog --hafiza veylog-hafiza.json storage/logs/laravel.log

# Bir kapsayıcının logu, dosyasından ya da Docker'dan
sudo sh -c 'veylog /var/lib/docker/containers/*/*-json.log'
docker compose logs --no-color app | veylog -

# Sıkıştırılmış loglar (.gz, .xz, .zst, .bz2, .lz4) ve log arşivleri (.zip, .tar.gz...) olduğu gibi okunur
veylog storage/logs/laravel-2026-10-24.log.gz
veylog aralik-loglari.zip

# Sunucudaki bir log: dosya yerine - standart girdidir
ssh sunucu 'cat /var/www/magaza/storage/logs/laravel.log' | veylog -

# Logu canlı izle: her 2 saniyede yeni kayıtlara bak, son bir saati göster; Ctrl+C ile çık
veylog --izle --son 1sa storage/logs/laravel.log
ssh sunucu 'tail -f /var/www/magaza/storage/logs/laravel.log' | veylog --izle --ani-artis 1 -

# Raporu klavyeyle gez, en sık tekrarlanan hata önce
veylog --arayuz --seviye error --siralama adet storage/logs/laravel.log

# Aynısı, logu izleyerek: boşluk tuşu ekranı duraklatır
veylog --arayuz --izle --aralik 2sn --son 1sa storage/logs/laravel.log

# WSL'den, Windows'taki bir Herd projesinin logu
veylog /mnt/c/Users/Ad/Herd/proje/storage/logs/laravel.log
```

Seçenekler dosya adından önce ya da sonra yazılabilir; değer boşlukla, `=` ile ya da kısa
seçeneklerde bitişik verilir (`--esik 0,8`, `--esik=0,8`, `-n20`, `-n=20`). Ondalık ayracı
virgül de olabilir, nokta da; değerlerde büyük ve küçük harf fark etmez (`--bicim JSON`).
Türkçe karakterli yazımlar da geçerlidir (`--eşik`, `--sıralama önem`). Yazım hatalarında en yakın
seçenek önerilir:

```text
$ veylog --esk 0,8 laravel.log
veylog: bilinmeyen seçenek: --esk (bunu mu demek istediniz: --esik)
Kullanım: veylog [SEÇENEKLER] <log-dosyası>...
Ayrıntılar için: veylog --dil tr --yardim
```

### Arayüz dili

Arayüz İngilizcedir. `--dil tr` tek bir çalıştırmayı, `VEYLOG_LANG` ortam değişkeni (Türkçe adıyla
`VEYLOG_DIL`; ikisi de varsa `VEYLOG_LANG` geçerlidir) hepsini Türkçe yapar:

```bash
# Linux ve macOS: kalıcı olması için ~/.bashrc ya da ~/.zshrc dosyasına ekleyin
export VEYLOG_LANG=tr
```

```powershell
# Windows: sonra açılan terminallerde geçerlidir
setx VEYLOG_LANG tr
```

Her uzun seçeneğin ve her değerin İngilizce adı da her dilde geçerlidir; yardım ve mesajlar
seçili dildeki adları gösterir:

| Türkçe | İngilizce | Türkçe | İngilizce |
|---|---|---|---|
| `--esik` | `--threshold` | `--baslangic` | `--since` |
| `--konum metot`, `satir` | `--location method`, `line` | `--bitis` | `--until` |
| `--ilk` | `--top` | `--son 2sa` | `--last 2h` |
| `--hepsi` | `--all` | `--saat-dilimi` | `--timezone` |
| `--siralama onem`, `adet`, `yeni`, `kullanici` | `--sort severity`, `count`, `newest`, `users` | `--desen` | `--pattern` |
| `--bicim metin` | `--format text` | `--zaman-bicimi` | `--time-format` |
| `--karsilastir` | `--compare` | `--izle` | `--watch` |
| `--ani-artis` | `--spikes` | `--aralik` | `--interval` |
| `--seviye` | `--level` | `--dil` | `--lang` |
| `--hata-ver yeni`, `artan`, `ani-artis`, `ilk-kez`, `geri-geldi` | `--fail-on new`, `increased`, `spike`, `first-seen`, `came-back` | `--arayuz` | `--tui` |
| `--hafiza` | `--memory` | `--hafiza-salt-okunur` | `--memory-read-only` |
| `--biliniyor` | `--known` | `--duzeltildi` | `--fixed` |
| `--isareti-kaldir` | `--unmark` | `--duzenli` | `--periodic` |
| `--maskele` | `--mask` | `--guvenli` | `--safe` |
| `--kalite` | `--quality` | `--gizli-dosya` | `--secrets-file` |
| `--ayri-yaz` | `--write-unshown` | | |

### Filtreler

Filtreler (`--seviye`, `--baslangic`, `--bitis`, `--son`) raporu yalnızca uyan kayıtlarla
çıkarır: kalıplar, seviyeler, zaman aralığı, karşılaştırma, ani artışlar ve düzenler onlardandır.
Dosyanın satır ve kayıt sayıları dosyanın tamamınındır; uyan kayıt sayısı `Filtre` satırında
yazar. Yalnızca saat verilmiş bir sınır (`--baslangic 15:00`) `--karsilastir` gibi logun son
gününe uygulanır. `--son` ve yalnızca saat verilmiş sınırlar logun sonunu bilmeyi gerektirir:
log önce bir kez taranır (standart girdi bir borudan geliyorsa o sırada geçici bir dosyaya
kopyalanır). Filtreye
uymayan kayıtlar maskelenmediği ve kümelenmediği için filtreli bir rapor daha hızlı çıkar: 0.3.0
sürümünde 500 MB'lık bir logun son iki saati 1,8 saniyede, tamamı 3,8 saniyede özetlendi.

### Canlı izleme

`--izle` logu canlı izler: sonuna kadar okur, raporu yazar, sonra eklenen kayıtları okumaya
devam eder ve yeni kayıt geldikçe raporu yeniden çizer (terminalde ekranı temizleyerek; bir
dosyaya ya da boruya yazılıyorsa çizimler bir ayırıcı satırla art arda). Girdi yeniden
okunmaz: her çizim yalnızca o çizimden beri eklenen baytları işler, rapor depodan yeniden
üretilir. Raporun başındaki satır kaç kaydın okunduğunu ve en yeni kaydın zamanını söyler.
Zaman filtreleri izlemede kayan penceredir: `--son 1sa` her çizimde o ana kadarki en yeni
kayda göre uygulanır, rapor hep son bir saati gösterir. Döndürülen log (logrotate,
`copytruncate`) baştan okunur, önceki kayıtlar raporda kalır. Standart girdi (`tail -f ... |
veylog --izle -`) bitince son rapor yazılır ve çıkılır; dosya Ctrl+C'ye kadar izlenir. Bir
kaydın yığın izi birkaç yazma işlemiyle gelebileceği için okunan son kayıt, ondan sonra bir
kayıt başlığı gelince ya da girdi bir aralık (`--aralik`, varsayılan 2 saniye) boyunca sessiz
kalınca depoya alınır ([ayrıntılar](docs/nasil-calisir.md#canlı-izleme)).

### Saat dilimleri

Kayıtlarda saat dilimi yazılıysa (Monolog'un ISO 8601 biçimi ve JSON satırları:
`2026-10-24T14:03:11+03:00`) bütün zamanlar tek bir dilime, raporun saat dilimine çevrilir:
yaz saatine geçişi kapsayan ya da saat dilimi değiştirilmiş bir uygulamanın logu doğru sıralanır.
Raporun dilimi `--saat-dilimi` ile verilir; verilmezse logda yazılı ilk dilimdir. Raporda
`Saat dilimi` satırı kaç kaydın çevrildiğini söyler. Filtrelerin ve `--karsilastir`'ın zamanları
da bu dilimdedir ([ayrıntılar](docs/nasil-calisir.md#saat-dilimleri)).

### Log biçimleri

Laravel'in satır biçimi ve Monolog'un JSON satırları kendiliğinden tanınır. `Log::error($e)`
istisnayı bağlama koymaz, PHP'nin metni olarak yazar (`RuntimeException: ... in /yol:64` ve
`Stack trace:`); veylog sınıfı, yeri ve mesajı bu metinden de okur: aynı hata `report($e)` ile
loglanmış olsa da tek satırdır ([ayrıntılar](docs/nasil-calisir.md#php-istisna-metni)).
Uygulama Monolog'a başka bir satır biçimi verdiyse (`formatter_with` ile `format` ve
`dateFormat`) aynı dizgeler `--desen` ve `--zaman-bicimi` ile verilir. Başka bir
metin logu adlandırılmış gruplu bir düzenli ifadeyle tanıtılır:
`--desen '(?P<zaman>\S+ \S+) (?P<seviye>\w+): (?P<mesaj>.*)'`
([ayrıntılar](docs/nasil-calisir.md#log-biçimleri)).

Hiçbir satırı tanınmayan bir dosyada veylog biçimi satırlardan çıkarmayı dener. Çıkarabilirse, o satırlarda
denediği seçenekleri uyarıya yazar ([ornekler/depo.log](ornekler/depo.log)):

```text
$ veylog ornekler/depo.log > rapor.txt
Uyarı: ornekler/depo.log içinde tanınan bir biçimde kayıt yok. Şu seçenekler okuyor (denenen 13 satırda 11 kayıt):
  --desen "%datetime% | %level_name%%extra%| %message%" --zaman-bicimi "j.n.Y H:i:s,v"
```

Seçenekleri siz verirsiniz, kendiliğinden uygulanmazlar: günle ay karışsa bütün tarihler sessizce yanlış
çıkardı ([ayrıntılar](docs/nasil-calisir.md#biçimi-bilinmeyen-loglar)).

Uygulamanın çevresindeki loglar da seçenek istemez
([ayrıntılar](docs/nasil-calisir.md#laravelin-yazmadığı-loglar)):

| Log | Ne okunur |
|---|---|
| nginx ve Apache erişim logları (`combined`, `common`) | Mesaj yöntem ve sorgusuz yoldur: `GET /siparis/<SAYI>`. Seviye durumdan gelir: 5xx ERROR, 4xx WARNING, gerisi INFO. Hataların her durumu ayrı satırdır (`yanıt: HTTP 500`). Yüzden fazla farklı adreste satırlar rotalardır: `GET /urun/<*>`. İstemcinin adresi, kullanıcı ve `Referer` okunmaz. |
| Başka sunucular ve vekiller: IIS (W3C), JSON yazan Caddy, Traefik ve nginx, HAProxy (`httplog`), Squid, AWS yük dengeleyicileri; PHP'nin (`php -S`, `artisan serve`), Django'nun, Flask'ın ve `http.server`ın geliştirme sunucuları | Aynısı: `GET /siparis/<SAYI>` ve durumun seviyesi. IIS'te hangi alanların yazıldığı ayarlanabilir; yol ve durum, yanındaki iki alt koduyla (`500 0 0`), aralarında olmalıdır. |
| nginx'in hata logu | Zaman, seviye ve `, client: `'a kadar mesaj |
| PHP'nin ve PHP-FPM'in hata logları, Apache'nin hata logu | Hatanın türü ve mesajı: `Warning: Undefined variable $a in <YOL> on line <SAYI>`. Fatal error ve Parse error CRITICAL, Deprecated NOTICE'tir. Uygulamanın `error_log()` ile yazdığı, başında bir seviye yoksa INFO'dur. İstemci ve `referer` okunmaz. |
| Zamanı ve seviyesi yazan metin logları: Java (Logback, Log4j, Spring Boot, Tomcat), Python (`logging`, Gunicorn, Celery, loguru), .NET (Serilog, terminal günlüğü), Go (zap, slog, `log`), Ruby (`Logger`, Rails), Rust (`tracing`, `env_logger`), PostgreSQL, MySQL, MariaDB, Redis, ClickHouse, SQL Server, Kafka, RabbitMQ, Elasticsearch, Supervisor, PM2 (`--time`), AWS Lambda, cloud-init... | Seviye, modülün adı ve mesaj: `magaza.odeme: baglanti koptu`. Kaydı iki satıra yazan `java.util.logging` de okunur. İstisnanın sınıfı ve uygulamadaki yeri yığın izinden gelir (Java, Python, .NET, Node.js, Ruby, Go). Zamanla seviye arasında yalnızca `[main]`, bir sayı ya da ` - ad - ` gibi alanlar ve PostgreSQL'in yazdığı oturum (`[812] magaza@magaza ERROR:`) bulunabilir. Seviyesi yazmayan satırlar (yığın izleri) bir önceki kaydındır. |
| Aynı loglar, yalnızca saatle: Logback'in varsayılanı (`10:00:01.123 [main] ERROR ...`), Serilog'un terminal biçimi (`[10:00:01 ERR] ...`) | Günler dosyanın son değiştiği andan geriye sayılarak bulunur; standart hataya bir not yazılır. 23 saatten uzun bir sessizlik böyle bir logda görülemez. |
| `anahtar=değer` satırları, logfmt (logrus, slog, go-kit, Prometheus, Grafana, Loki, Traefik) | Bir zaman (`time`, `ts`, `t`...), mesaj (`msg`, `message`, yoksa `err`; hiçbiri yoksa öteki çiftler) ve seviye (`level`, `lvl`...). |
| Laravel'in `queue:work`, `schedule:run` ve `serve` komutlarının çıktısı (supervisor'ın `worker.log`u) | Durum ve iş ya da komut: `FAIL:App\Jobs\OdemeAl` (ERROR), `DONE:rapor:gonder`. |
| syslog (`/var/log/syslog`, `messages`, `auth.log`; RFC 3164 ve 5424), `journalctl`, `heroku logs` | Program ve mesajı: `sshd: Failed password for root`. Geleneksel biçimde yıl yazmaz: dosyanın tarihinden bulunur, logun son bir yılı için doğrudur. Seviye satırda yazıyorsa (`error:`, `<34>`) okunur, yoksa INFO'dur. Bir servisin kendi zamanı ve seviyesiyle yazdığı satır (`mariadbd[812]: 2026-12-29 10:00:01 0 [ERROR] disk dolu`) o seviyededir: MariaDB, PostgreSQL, Docker, nginx, Kubernetes, Java, Python... Laravel'in (`syslog` sürücüsü), Monolog'un ve PHP'nin kayıtları kendi dosyalarındaki gibi, istisnalarıyla okunur. |
| klog ve glog (Kubernetes, Google'ın kütüphaneleri: `E1229 10:00:01.123456 1 file.go:138] ...`), Android'in `logcat`'i | Dosya ya da etiket, ve mesaj. Yıl syslog'daki gibi bulunur. |
| JSON nesneleri: satır başına bir tane, birden çok satıra yayılmış ya da bir dizide (zap, logrus, slog, pino, bunyan, structlog, winston, Serilog, Logstash, `journalctl -o json`, MongoDB, PostgreSQL'in `jsonlog`u, GELF, OpenTelemetry, Google Cloud...) | Bir zaman (`time`, `timestamp`, `@timestamp`, `ts`...), bir mesaj (`message`, `msg`, `event`...) ve varsa seviye (`level`, `severity`, `levelname`...). Seviyesi yazmayan kayıt INFO'dur. |

Bunlara Laravel'in ilk kaydına kadar bakılır: ondan sonra böyle bir satır bir kaydın parçasıdır.

### Hatanın yeri

Bir hatanın yeri dosya ve satırın içinde bulunduğu fonksiyondur:
`app/Services/SepetHesaplayici.php:88, toplam()`. Satır numarası gösterilir ama kimliğe
katılmaz: bir dağıtım dosyanın üstüne satır eklerse aynı hata 91. satırda görünür ve yine aynı
hatadır; gösterilen satır en yeni kaydınkidir. Closure'larda tanımlandıkları fonksiyon yazılır
(`{closure:olustur()}`); PHP 8.4 onu closure'ın adına kendisi yazar, öncesinde yığın izinden
bulunur. Aynı fonksiyonun iki satırındaki hataları ayırmak için `--konum satir`
([ayrıntılar](docs/nasil-calisir.md#satır-değil-fonksiyon)).

### Çıkış kodları

Çıkış kodları betiklerin hatanın türünü ayırt edebilmesi içindir: `0` başarılı, `1` dosya
okunamadı ya da çıktı veya hafıza yazılamadı, `2` kullanım hatası (bilinmeyen seçenek, geçersiz değer,
logun dışında kalan bir karşılaştırma noktası, boş bir filtre aralığı), `3` bir `--hata-ver`
koşulu tuttu. `--hata-ver` verildiğinde rapor her zamanki gibi yazılır, tutan koşullar standart
hataya yazılır:

```text
$ veylog --dil tr --karsilastir 16:11 --hata-ver error,yeni ornekler/laravel.log > rapor.txt
veylog: --hata-ver: en az ERROR seviyesinde 18 kayıt ve 3 yeni kalıp
$ echo $?
3
```

### Etkileşimli arayüz

`--arayuz` (İngilizce adıyla `--tui`) logu bir kez okur, raporu yazmak yerine klavyeyle
gezdirir. Aşağıda aynı mesaj iki ayrı yerden geliyor; arama ikisini de buluyor, ayrıntı onları
ayırıyor:

```text
 VEYLOG  ornekler/laravel.log                                 SABİT  Sıralama: önem
 Dosya: 59 kayıt  Görünen: 2 / 24 grup  Arama: null  Son kayıt: 18:31:07
━[Kalıplar]━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
    Adet  Seviye     Son       08:59   18:31  Kalıp
▌      1  ERROR      09:47:12  ·●···········  Attempt to read property "ad" on null
▌ >    1  ERROR      13:18:20  ·····●·······  Attempt to read property "ad" on null



─ Ayrıntı ──────────────────────────────────────────────────────────────────────────
 Kayıt      1
 Seviye     ERROR
 İstisna    ErrorException
 Dosya      app/Http/Controllers/UrunController.php:72
 Fonksiyon  App\Http\Controllers\UrunController->goster
 İlk        2026-10-24 13:18:20
 Son        2026-10-24 13:18:20
 Kalıp      Attempt to read property "ad" on null                                  ↓
────────────────────────────────────────────────────────────────────────────────────
 ↑↓ Seç  Enter Ayrıntı  / Ara  s Sırala  Esc Aramayı temizle  ? Yardım  q Çık
```

| Tuş | İşlevi |
|---|---|
| `↑` `↓` ya da `k` `j` | Satır seç; ayrıntıda kaydır |
| `PgUp` `PgDn`, `Home` `End` | Bir sayfa ya da ilk, son satıra git |
| `/` | Yazdıkça arar. Düz metindir, büyük küçük harf fark etmez; `Enter` uygular, `Esc` vazgeçer |
| `Enter` | Ayrıntıya geç: 110 sütundan başlayarak listenin yanında, 60×20'den başlayarak altında, değilse tam ekran |
| `Tab` | İkisi de ekrandaysa liste ile ayrıntı arasında geç |
| `o` | Ayrıntıda: maskelenmemiş örneği ve değişkenlerin değerlerini göster ya da gizle |
| `s` | Sırayı değiştir: önem, adet, yeni, kullanıcı |
| `Esc` | Listeye dön ya da uygulanmış aramayı temizle |
| `Boşluk` | `--izle` ile: ekranı duraklat ya da sürdür |
| `?` | Klavye yardımı |
| `q`, `Ctrl+C` | Çık. Arama yazılırken `q` harftir; `Ctrl+C` her zaman çıkar |

Her satır bir kenarla başlar; WARNING ve üstü gruplarda kenar renklidir. Satırdaki çizgi,
sütun başlığındaki iki saatin altında, grubun ilk kaydından son kaydına uzanır (`●`: tek bir an);
aradaki dağılımı göstermez. Dar terminalde ikisi de yoktur.

Tuşların çalıştığı panelin adı kalın çizginin üstünde köşeli ayraç içindedir (`━[Ayrıntı]━`);
seçili satırın `>` işareti iki panelde de kalır. Renkler yalnızca metnin söylediğini yineler,
terminalinizin arka planı ve paleti değişmez. İki arayüzün ortak kuralları
[tasarım kataloğundadır](docs/tasarim-katalogu.md).

Filtreler, `--siralama`, `--konum` ve raporun öteki seçenekleri aynı çalışır. Yalnızca ilk 10
değil bütün kalıplar listelenir; `--ilk N` verilirse o anki sıranın ilk N satırı gösterilir ve
aranır. Başlık üç sayıyı ayırır: dosyadaki kayıtlar, filtreye uyan kayıtlar ve aramada görünen
gruplar.

Örnek mesajlar maskelenmemiştir; kişisel ya da gizli veri içerebilir. Başta gizlidirler, satırdan
ayrılınca yeniden gizlenirler ve aramaya katılmazlar. Kalıplar maskelenir ama tamamen anonim
değildir: veylog'un değişken olarak tanımadığı bir değer içlerinde kalır.

`--izle` verilmezse arayüz sabittir (başlıkta `SABİT` yazar). `--izle` ile `CANLI` yazar ve logu
canlı izlemenin kurallarıyla izler: yalnızca yeni baytlar okunur, döndürülen log baştan okunur,
`--son 1sa` kayan bir penceredir. Tuşlar `--aralik` süresini beklemez. Boşluk tuşu yalnızca
ekranı durdurur (`DURAKLATILDI +12`: o zamandan beri 12 kayıt okundu); sürdürünce en yeni rapor
gösterilir. Adetler ve sıra değişirken seçili satır seçili kalır. Satır zaman penceresinden
çıktığı ya da kalıbı genelleştiği için kaybolursa yerine gelen satır seçilir, ayrıntısı ve örneği
kapanır.

Arayüz `--karsilastir`, `--ani-artis`, `--duzenli`, `--kalite`, tam yığın izi ve grafik göstermez. Standart girdiyi değil
bir dosyayı okur, yalnızca normal bir dosyayı izler. Logla ilgili uyarılar arayüz kapanınca olağan
ekranda okunabilir; izlerken gelen yenisi tuşların üstünde de görünür.

## Örnekler

### Dağıtımdan önce ve sonra

`--karsilastir` logu verilen anda ikiye böler. Kalıplar bütün log üzerinde bir kez çıkarılır,
sonra her satırın kayıtları iki yarıya sayılır. Yarılar farklı uzunlukta olabileceği için
kayıt sayıları değil saatlik sıklıklar karşılaştırılır.

```text
$ veylog --karsilastir 16:11 --ilk 1 ornekler/laravel.log
...
Karşılaştırma: 2026-10-24 16:11:00 öncesi ve sonrası
  önce  : 08:59:58 → 16:11:00   7 sa 11 dk    39 kayıt, saatte 5,4
  sonra : 16:11:00 → 18:31:07   2 sa 20 dk    20 kayıt, saatte 8,6

Yeni çıkanlar (yalnızca sonra): 3 (0 güçlü)
  önce  sonra  seviye     ilk       son       kalıp
     0      2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<SAYI>]
                                              kanıt: zayıf, tesadüf olabilir (10 zaman diliminin 1 tanesinde görüldü)
                                              örnek: Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]
                                              konum: app/Http/Middleware/HizSiniri.php:22, handle() (RedisException)
  … 2 satır daha; tümünü görmek için --hepsi

Kaybolanlar (yalnızca önce): 11 (0 güçlü)
  önce  sonra  seviye     ilk       son       kalıp
     1      0  ERROR      09:47:12  09:47:12  Attempt to read property "ad" on null
                                              kanıt: zayıf, tesadüf olabilir (12 zaman diliminin 1 tanesinde görüldü)
                                              konum: app/Http/Controllers/KategoriController.php:54, goster() (ErrorException)
  … 10 satır daha; tümünü görmek için --hepsi

Artanlar (sonra ≥ 2 kat sık, tesadüf ihtimali < %1): 1 (0 güçlü)
  önce  sonra  seviye     ilk       son       kalıp
     1      5  ERROR      16:10:02  16:16:02  cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…
                                              artış: saatte 0,1 → 2,1 (15,4 kat); kanıtı zayıf (birkaç olaydan gelebilir)
                                              örnek: cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes…
                                              kullanıcı: 5
                                              konum: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                              önceki istisna: ConnectException (CurlFactory.php:275)

Azalanlar (önce ≥ 2 kat sık, tesadüf ihtimali < %1): yok
```

Hatalar satırla değil fonksiyonla tanındığı için dağıtım dosyaların üstüne satır eklediyse
de aynı hata tablonun aynı satırında kalır; `--konum satir` ile hem "kaybolan" hem "yeni çıkan"
sayılırdı.

Bir kalıbın "artan" sayılması için üç şart birlikte aranır: sonra en az 2 kat sık görülmeli,
sonra yarısında en az 2 kaydı olmalı ve artış tesadüf olmamalı (p < 0,01). Aynı anda
"Ödeme sağlayıcısı yanıt vermedi" kalıbı da 1 kayıttan 2'ye çıkar ve sıklığı 6 kat artar;
ama toplam 3 kaydın tesadüfen böyle dağılma ihtimali %15'tir, listeye girmez.

O andan sonra yalnızca trafik arttıysa her kalıp daha sık görülür. veylog bunu WARNING'in altındaki
kalıplardan ölçer, raporda söyler ve yalnızca trafiğin de en az iki katı artanları listeler. Kümeler
halinde gelen kayıtlar az sayıda olay sayılır, yüzlerce kalıpta eşik sıkılaşır
([nasıl ve neyle sınandı](docs/karsilastirma-ve-ani-artis.md#trafik-de-artmış-olabilir)). Azalanlar
yarıların yerleri değiştirilerek aynı şekilde bulunur.

Az görülen bir hata tesadüfen de yalnızca bir yarıda olabilir; yeni çıkan ve kaybolanların çoğunda
aslında hiçbir şey değişmemiştir. Hiçbir satır atılmaz ama her birinin yanında
[kanıtının gücü](docs/karsilastirma-ve-ani-artis.md#güçlü-ve-zayıf-kanıt) yazar. Kayıtların sayısına
değil, kalıbın kaç ayrı zaman diliminde görüldüğüne bakılır: bir kesintinin 300 kaydı tek bir olaydır.
Örnekteki değişikliklerin hepsi zayıftır, çünkü her biri birkaç dakika içinde olup bitmiştir. Zayıf
kanıt "önemsiz" ya da "değişmedi" demek değildir: gerçekten yeni bir hatanın kanıtı, başka zamanlarda
da görüldükçe güçlenir.

Dağıtımın saati bilinmiyorsa `--karsilastir surum` onu logda bulur. Kesintisiz dağıtım araçları her sürümü
ayrı bir klasöre koyar ve yığın izlerinde o klasör yazar (`/srv/magaza/releases/42/`):

```text
$ veylog --karsilastir surum laravel.log
...
Karşılaştırma: sürüm 41 → 42
  klasör: /srv/magaza/releases
  önce  : 08:00:00 → 10:50:00   2 sa 50 dk    74 kayıt, saatte 26,1
  arada : 15 kayıt sayılmadı; hangi sürümün yazdığı bilinmiyor
  sonra : 11:20:00 → 13:57:00   2 sa 37 dk    68 kayıt, saatte 26,0
  Eski sürüm yenisinden sonra da yazmış: 41 (1 kayıt, sonuncusu 2026-10-24 13:20:00). Yeniden başlatılmamış bir kuyruk işçisi ya da eski sürümde kalmış bir sunucu olabilir.
```

Eski sürümün son yığın iziyle yenisinin ilki arasındaki kayıtlar iki yarıya da sayılmaz
([neden](docs/karsilastirma-ve-ani-artis.md#sürüm-değişikliğinden-bölmek)). Logda sürüm klasörü yoksa
(kapsayıcılarda olmaz) karşılaştırma yapılmaz ve bu söylenir; o zaman saati verin.

### Ani artışlar

Karşılaştırma için bakılacak anı bilmek gerekir. `--ani-artis` ise logu dilimlere böler ve her
kalıbın olağan seviyesinden sıçradığı anları kendisi bulur:

```text
$ veylog --ani-artis 10 --ilk 3 ornekler/laravel.log
...
Ani artışlar (WARNING ve üstü, 10 dakikalık 59 dilim, puan > 3,5): 1 (1 güçlü)
  zirve  olağan  puan  seviye     ilk       son       kalıp
      6       0   4,0  ERROR      16:10:02  16:16:02  cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…
                                                      artış: 16:10–16:20 arası 6 kayıt; güçlü
                                                      örnek: cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes…
                                                      konum: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                                      önceki istisna: ConnectException (CurlFactory.php:275)
```

Ödeme zaman aşımı günün geri kalanında hiç görülmüyor; 16:10–16:20 diliminde 6 kez. Puan,
Iglewicz ve Hoaglin'in değiştirilmiş z puanıdır: `0,6745 × (sayı − medyan) / MAD`.

Hiçbir artış atılmaz, ama her birine bir etiket verilir. **Güçlü** bir artış, önündeki bir saate
göre tesadüfle açıklanamaz ve kalıp logun her yanında böyle sıçramıyordur. Ötekiler **zayıftır** ve
nedeni yazar: `yakın geçmişindeki düzeye yakın`, `trafikle birlikte artıyor` (INFO ve DEBUG kayıtları da
o kadar arttı) ya da `sık yineleniyor` (uyarılarını saatte bir toplu yazan bir iş). `--hata-ver ani-artis` ikisini de sayar.

Üç saat boyunca üç dakikada bir yazılan bir hata hiç sıçramaz. Böyle **süren** artışlar için art arda dilimler hemen
öncesiyle karşılaştırılır; rapor artışın ne zaman başladığını, ne zaman bittiğini ya da `logun sonunda hâlâ var`
olduğunu yazar. Kayıtları birbirinden bağımsız ve sabit sıklıkta gelen bir kalıpta bütün logda tek bir yanlış süren
artış çıkma ihtimali en çok %1'dir ([kanıt ve ölçümler](docs/karsilastirma-ve-ani-artis.md#süren-artışlar)).

### Düzenli tekrarlayan hatalar

Her gece başarısız olan bir yedek haftada yedi kayıt yazar: tablonun altlarında kalır, olağan seviyesinden de hiç
sıçramaz. `--duzenli` onu saatinden bulur ([ornekler/zamanlayici.log](ornekler/zamanlayici.log)):

```text
$ veylog --duzenli ornekler/zamanlayici.log
...
Düzenli tekrarlayan hatalar (WARNING ve üstü, en uzun dönem 1 gün): 2
  adet  seviye     ilk             son             kalıp
     7  ERROR      10-19 03:00:06  10-25 03:00:04  Yedek diske yazılamadı: No space left on device
                                                   düzen: her gün, 03:00; 7 turda 7 kez
                                                   konum: app/Console/Commands/GeceYedegi.php:38, handle() (RuntimeException)
    30  WARNING    10-24 00:07:04  10-25 23:07:02  Stok servisi yanıt vermedi, eski stoklar kullanılıyor
                                                   düzen: her saat, :07; 48 turda 30 kez
```

Gece yedeği yedi gecenin yedisinde, her saati yedi geçe çalışan stok eşitleme son 48 saatin 30'unda başarısız olmuş. Aynı
logdaki 16 reddedilen ödeme belli bir saatte gelmediği için listede yoktur. Dakikada birden haftada bire kadar düzenler
denenir; saate bağlı olmayan işler de bulunur (`yaklaşık 1 dk 31 sn arayla`). Yalnızca sitenin yoğun saatlerinde sık
görülen ya da günün ilk kaydı sitenin açılışına denk gelen bir hata düzenli sayılmaz. Hataları gelişigüzel gelen bir
logda herhangi birinin listelenme ihtimalinin en çok %1 olması amaçlanır
([kanıt, ölçümler ve sınırları](docs/karsilastirma-ve-ani-artis.md#düzenli-tekrarlayan-hatalar)).

### Logda yazmayanlar

Bir rapor yalnızca yazılanı gösterebilir. `--kalite` logda neyin eksik olduğunu, ne kadar olduğunu ve raporu nasıl
etkilediğini listeler:

```text
$ veylog --kalite ornekler/laravel.log
...
Log kalitesi: 4 eksik bilgi
  İstisnasında uygulama kodundan satır olmayan hata: 1 / 18 (%5)
      Uygulamanın neresinden geldikleri bilinmez.
  Kullanıcısı yazılmamış hata: 6 / 18 (%33)
      Satırların kullanıcı sayılarında yoklar.
  Hiçbir kayda ait olmayan satır: 3
      Raporda yoklar.
  WARNING'in altındaki kayıt: 35
      Trafiği ölçmeye yetmez: --karsilastir ile bulunan artışlar yalnızca trafiğin artışı olabilir.
  Kapsam: 5 / 7 hata türü yalnızca tek seferde görüldü
      Koşullar değişmezse sonraki 9 sa 31 dk içinde bu raporda olmayan hatalardan yaklaşık 5 olay beklenir (büyük olasılıkla en çok 14).
```

Son satır, uygulamanın bütün hatalarının bunlar olup olmadığını söyler. Bir log ne kadar çok hata türünü yalnızca bir kez
gösterdiyse, göstermediği de o kadar çoktur: bu sayı, aynı uzunlukta bir sonraki logda daha önce hiç görülmemiş hatalardan kaç olay
geleceğini kestirir (Good–Turing kestirimi; kayıtlarla değil, olaylarla). Bir kestirimdir, söz değildir: yeni bir sürüm
ya da daha yoğun bir gün koşulları değiştirir. Her satır için bir Laravel uygulamasında ne değiştirileceği, ispat ve ölçümler
[log kalitesi](docs/log-kalitesi.md) belgesindedir.

### Kategorik konumlar

Bir kuyruk işçisinin logu ([ornekler/kuyruk.log](ornekler/kuyruk.log)): iş sınıfları, olay
adları ve durum sabitleri birer değişkendir, kuyruk adları (`emails`, `default`) sıradan
kelimelerdir.

```text
$ veylog ornekler/kuyruk.log
...
Kalıplar: 11 farklı mesaj → maskeleyince 11 → Drain ile 6 kalıp (eşik 0,7) → parmak iziyle 6 grup
  adet  seviye     ilk       son       kalıp
     2  WARNING    09:02:40  09:05:40  Sipariş <SAYI> durumu <*> olarak kaldı
                                       örnek: Sipariş 1051 durumu ORDER_PENDING olarak kaldı
                                       değerler: ORDER_PENDING ×1, ORDER_FAILED ×1
     2  WARNING    09:06:18  09:06:19  Undefined array key "<*>"
                                       örnek: Undefined array key "kargo_ucreti"
                                       değerler: kargo_ucreti ×1, indirim ×1
     4  INFO       09:00:03  09:01:12  İş tamamlandı: <*>
                                       örnek: İş tamamlandı: App\Jobs\FaturaGonder
                                       değerler: App\Jobs\FaturaGonder ×2, App\Jobs\EpostaGonder ×1,
                                                 App\Jobs\StokGuncelle ×1
     3  INFO       09:01:30  09:02:02  Olay işlendi: <*>
                                       örnek: Olay işlendi: siparis.olusturuldu
                                       değerler: siparis.olusturuldu ×2, odeme.alindi ×1
     1  INFO       09:07:11  09:07:11  Kuyruk durdu: emails
     1  INFO       09:07:11  09:07:11  Kuyruk durdu: default
```

Bir konumun en sık beş değeri yazılır, kalanı `+N başka` olur. JSON'da her satırın
`variables` dizisi aynı bilgiyi taşır ([çıktı biçimleri](docs/cikti-bicimleri.md)).
Hangi belirteçlerin kodsal sayıldığı ve neden kuyruk adlarının birleşmediği
[kategorik konumlar](docs/nasil-calisir.md#kategorik-konumlar) bölümünde.

### Betikler ve CI için JSON

```bash
# Hatalar ve uygulama kodundaki yerleri, sekmeyle ayrılmış
veylog --bicim json --hepsi laravel.log | jq -r '.patterns.rows[]
  | select(.level == "CRITICAL" or .level == "ERROR")
  | "\(.count)\t\(.exception.file // "-")\t\(.exception.method // "-")\t\(.pattern)"'

# CI adımı: logda CRITICAL varsa başarısız ol (3 koduyla)
veylog --hata-ver critical laravel.log

# CI adımı: son bir saatte ani artış ya da dağıtımdan sonra yeni bir kalıp varsa başarısız ol
veylog --son 1sa --ani-artis 5 --hata-ver ani-artis laravel.log
veylog --karsilastir "2026-10-24 15:00" --hata-ver yeni,artan laravel.log

# CI adımı: önceki çalıştırmaların görmediği bir hata varsa başarısız ol; dosyayı saklayın
veylog --seviye error --hafiza veylog-hafiza.json --hata-ver ilk-kez laravel.log

# --hata-ver'in kapsamadığı koşullar için jq ile
veylog --bicim json laravel.log | jq -e '.levels.CRITICAL // 0 | . == 0'
```

`--bicim markdown` aynı özeti GitHub issue ve PR açıklamalarına yapıştırılabilecek tablolar
olarak yazar. Alanların hepsi [çıktı biçimleri](docs/cikti-bicimleri.md) belgesinde.

### İlk kez görülen hatalar

`--karsilastir` tek bir logun iki yarısına bakar. `--hafiza` ayrı çalıştırmaları birbirine bağlar:
önceki raporların gruplarını bir dosyada tutar ve orada henüz olmayanları listeler.

```text
$ veylog --hafiza veylog-hafiza.json --hata-ver ilk-kez laravel.log
...
Hafıza (veylog-hafiza.json): önceden bilinen 19 grup; bu raporda görülen 19, görülmeyen 0

İlk kez görülenler: 5
  adet  seviye     ilk       son       kalıp
     2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<SAYI>]
...
veylog: --hata-ver: 5 ilk kez görülen grup
$ echo $?
3
```

İlk çalıştırma dosyayı oluşturur ve hiçbir şey listelemez. Dosya düz JSON'dur: kalıplar, istisna
sınıfları ve yerleri, seviyeler ve zamanlar; örnek mesaj yoktur. Bir kalıpta yine de veylog'un
değişken olarak tanımadığı bir değer kalabilir; dosyaya rapor gibi davranın. Çıkış kodu 3 olduğunda da
dosya güncellenir, yani bir hata bir kez bildirilir; `--hafiza-salt-okunur` ile, bu seçenek olmadan
yapılan bir çalıştırma onu kabul edene kadar bildirilir.

Bir hata ancak daha önce de hataysa bilinir: INFO bilinen bir mesaj ERROR olarak, ERROR bilinen bir mesaj
CRITICAL olarak gelirse listelenir. Çok genel bir kalıp da (`Aktarım <*> <*> <*>`) ona uyan her mesajı
bilinen yapmaz.

### Bilinen ve düzeltilen hatalar

Hakkında karar verdiğiniz bir hata her raporun başında durmasın. Mesajından ya da yerinden bir parçayla bir
kez işaretleyin:

```bash
veylog --hafiza veylog-hafiza.json --biliniyor "cURL error" laravel.log
veylog --hafiza veylog-hafiza.json --duzeltildi "SepetHesaplayici.php" laravel.log

# CI adımı: düzeltildi denen bir hata yeniden görülürse başarısız ol
veylog --hafiza veylog-hafiza.json --hata-ver geri-geldi laravel.log
```

Hiçbir şey gizlenmez: işaretli gruplar sayılır ve durumlarıyla, tablonun sonunda yazılır. Düzeltildi denen bir
grubun, işaretlendiği raporun son kaydından sonra bir kaydı görülürse grup yerine döner, altında
`durum: geri geldi` yazar ve "Geri gelenler" listesine girer. Hatayı düzeltme yayına alındıktan sonra
işaretleyin: eski kodun daha sonra yazdığı kayıtlar da dönüş sayılır. Bilinen bir hata daha önemli bir
seviyede gelirse (ERROR iken CRITICAL) yeniden öne çıkar. Metin birden çok gruba uyarsa veylog onları
listeler ve hiçbir şeyi değiştirmez.

Haftada iki kez gelen bir hata, düzeltilse de düzeltilmese de çoğu gün görülmez. Düzeltildi denen bir hatanın durumu
bu yüzden susmasının ne kadar şey söylediğini de yazar:

```text
durum: düzeltildi, 2026-10-13 23:00:00 sonrasında görülmedi; kanıtı güçlü (sürseydi büyük olasılıkla görülürdü)
durum: düzeltildi, 2026-10-13 23:00:00 sonrasında görülmedi; kanıtı zayıf (sürüyor da olabilir)
```

Güçlü demek şudur: hata eski sıklığıyla sürseydi bu kadar uzun susmasının ihtimali en çok %1'di. Saatte bir gelen bir hata için
yaklaşık sekiz saat, günde iki kez gelen için dört gün gerekir. Rapor düzeltmeden önceki günleri de içermelidir: yalnızca bugünün
logundan hatanın eskiden ne sıklıkta geldiği anlaşılmaz. Yalnızca mesaide ya da hafta içi gelen hatalar her akşam ve her
hafta sonu düzelmiş sayılmaz ([ayrıntılar](docs/karsilastirma-ve-ani-artis.md#düzelmiş-mi-yalnızca-susmuş-mu)).

### Logun yalnızca bir kez adıyla yazdığı değer

`password=` ardından gelenin gizli olduğunu söyler. Aynı değer başka yerde tek başına da durabilir; bu logun ilk iki
kaydında olduğu gibi:

```text
[2026-10-24 10:00:00] production.ERROR: giris reddedildi: kiraz-2024!
[2026-10-24 10:05:00] production.ERROR: duplicate entry (SQL: insert into users values (42, ali, kiraz-2024!))
[2026-10-24 10:06:00] production.INFO: kullanici olusturuldu {"id":42,"password":"kiraz-2024!"}
```

Üçüncü kayıt adını yazdığı için değer hepsinde gizlenir, seçenek gerekmez:

```text
  adet  seviye     ilk       son       kalıp
     1  ERROR      10:00:00  10:00:00  giris reddedildi: <GIZLI>
     1  ERROR      10:05:00  10:05:00  duplicate entry (SQL: insert into users values (<SAYI>, ali, <GIZLI>))
                                       örnek: duplicate entry (SQL: insert into users values (42, ali, <SECRET>))
     1  INFO       10:06:00  10:06:00  kullanici olusturuldu
```

Gruplar, sayılar ve sıra değişmez. Sıradan bir kelime olabilecek değer öğrenilmez: yalnızca harflerden oluşan
(`kirazbahcesi`), bilinen kelimelerle bir sayıdan oluşan (`admin-2024`) ya da içinde boşluk olan. Onlar için aşağıdaki
iki seçenek vardır ([kurallar ve kapsamadıkları](docs/nasil-calisir.md#aynı-logdan-öğrenilen-değerler)).

### .env dosyanızdaki gizli değerler

Kelimeye benzeyen bir parolanın ne listesi vardır ne biçimi; onu `.env` bilir. Bu örnekte dosyada
`DB_PASSWORD=kiraz-bahcesi`, `ODEME_SECRET="limon agaci!"`, bir `APP_KEY` ve `MAIL_PASSWORD=secret` var:

```text
$ veylog --gizli-dosya .env storage/logs/laravel.log
Not: .env içindeki 3 ayarın gizli değeri logda geçtiği her yerde gizleniyor. 1 ayarın değeri alınmadı, kısa ya da sıradan: MAIL_PASSWORD.
...
  adet  seviye     ilk       son       kalıp
     1  ERROR      10:00:00  10:00:00  giris denemesi: <GIZLI>
     1  ERROR      10:05:00  10:05:00  odeme istegi reddedildi: <URL>
                                       örnek: odeme istegi reddedildi: https://odeme.ornek.com/v1?anahtar=<SECRET>
     1  ERROR      10:06:00  10:06:00  odeme yaniti: <GIZLI> gecersiz
```

Alınan bir değer şu yazılışlarının hiçbiriyle hiçbir çıktıda yer almaz: dosyada yazdığı gibi, URL'deki gibi
kodlanmış (`limon%20agaci%21`), JSON'daki gibi kaçışlı. Alınmayan değerler raporda kalır: her `secret` ya da
`root` gizlense rapor okunmaz olurdu; not bu ayarların adını yazar. Başka bir programın yalnızca bir parçasını
yazdığı değer de bulunmaz ([kurallar ve kapsamadıkları](docs/nasil-calisir.md#env-dosyasındaki-değerler)).

### Paylaşılacak rapor

Bilinen gizli veriler her raporda maskelenir, ama sıradan bir kelimeye benzeyen bir ad ya da parola
bilinen bir gizli veri değildir. `--guvenli` yalnızca zararsız olduğu bilineni yazar: programdaki sabit
listenin kelimeleri, yer tutucular, dosya ve sınıf adları yerine numaralar.

```text
$ veylog --guvenli --ilk 2 ornekler/laravel.log
...
  adet  seviye     ilk       son       kalıp
     2  CRITICAL   17:05:13  17:06:45  Redis bağlantısı kurulamadı: Connection refused <*>
                                       konum: <FILE-6> (RedisException)
     6  ERROR      16:10:02  16:16:02  <*> error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> byt…
                                       konum: <FILE-5> (ConnectionException)
                                       önceki istisna: ConnectException (<FILE-7>)
  … 22 satır daha; tümünü görmek için --hepsi
```

Zamanlar, seviyeler, adetler ve log dosyasının adı kalır. Neyin güvence altında olduğu, ispatları ve
neyin olmadığı [güvenli rapor](docs/nasil-calisir.md#güvenli-rapor) bölümündedir.

### HTML rapor

```bash
veylog --dil tr --bicim html --hepsi storage/logs/laravel.log > rapor.html
veylog --dil tr --bicim html --hepsi --karsilastir 15:00 laravel.log > dagitim.html
veylog --dil tr --bicim html --ani-artis 5 --hata-ver ani-artis laravel.log > artis.html   # kod yine 3
```

Dosyayı tarayıcıyla açın. Rapor canlı bir sayfa değil, logun bir andaki özetidir ve başka hiçbir
şeye ihtiyacı yoktur: stil ve betik dosyanın içindedir, hiçbir adrese bağlanmaz, içerik
güvenlik politikası yalnızca bu iki parçaya izin verir. JavaScript kapalıyken de raporun tümü
okunur; yalnızca arama, filtreler, sıralama, kopyalama ve tema seçimi olmaz.

- **Düzen.** Sayfa üç sütunlu, sakin bir çalışma masasıdır. Üstte toplamlar, ilk bakılacak gruplar ve zaman çizelgesi
  durur. Çizelgede her seviyenin bir şeridi vardır; kayıtlardaki payı adının altında, her grup ise
  ilk görüldüğü anda bir sayı olarak yazar, çizgi son kayda uzanır. Bir gruba ya da sayıya basınca
  listede oraya gidersiniz. Altta grupların listesi vardır; önce mesaj okunur. Seviye her yerde
  sözcük, şekil ve yumuşak bir renkle birlikte gösterilir. `--karsilastir` çizelgeyi ve listeyi kesen tek bir
  çizgi çizer; yeni, artan, azalan ve kaybolan grupları işaretler. 1200 pikselden geniş ekranda seçili
  grubun ayrıntısı, siz kaydırırken, ararken ve sıralarken listenin yanında kalır; küçük ekranda ve
  kâğıtta grubun kendi satırındadır. Sayfa koyudur; açık yapılabilir ya da sisteme uydurulabilir.
- **Araçlar.** Seviyelere, `Yeni`, `Artan`, `Azalan` ya da `Kaybolan` düğmesine basınca yalnızca o gruplar
  kalır; çizelgenin üstündeki iki tutamak zaman seçer. `Kopyala` seçili grubu sohbete ya da issue'ya
  yapıştırılacak metin olarak panoya alır. Geniş ekranda arama ve filtreler listenin yanında kalır.
  `Ctrl K` arar, `↑` ve `↓` gruplar arasında gezer.
- **İçinde ne var.** Aynı seçeneklerle öteki biçimlerin verdiği sayılar. Hangi satırların
  yazılacağını `--ilk` (varsayılan 10) ve `--hepsi` belirler; dışarıda kalan varsa sayfa söyler.
  Arama yalnızca dosyadaki satırlara bakar. Sayfadaki seviye düğmeleri grubu en yüksek
  seviyesiyle birebir seçer; `--seviye` ise o seviye *ve üstündeki* kayıtları seçer.
- **İçinde ne yok.** Örnek mesajlar, `<*>` yerine gelen değerler, yığın izleri, logun klasörü ve
  proje dışındaki klasörler (`/home/ali/app/Cart.php` yerine `…/Cart.php`).
- **Paylaşmadan önce bakın.** Maskeleme e-posta, IP, sayı, bilinen gizli veri gibi değerleri
  değiştirir ama anonimleştirme değildir: mesajda hep aynı değerle geçen bir kişi ya da şirket adı
  kalıpta kalır. Şirketinizin dışına çıkacak bir rapora [`--guvenli`](#paylaşılacak-rapor) ekleyin;
  eklemezseniz veylog standart hataya bunu hatırlatan bir satır yazar.
- **Boyut.** Varsayılan 10 satırla yaklaşık 70 KB. 20.000 gruplu bir rapor (`--hepsi`) 19 MB
  tutar ve yaklaşık üç saniyede açılır; sayfa grupları 500'er listeler, aramayı hepsinde yapar.

## Nasıl çalışır

```text
laravel.log
  → kayıtlara ayır    59 kayıt, 45 farklı mesaj
  → maskele           27 farklı mesaj
  → Drain             23 kalıp
  → parmak izi        24 grup
  → karşılaştırma     isteğe bağlı (--karsilastir): yeni çıkan, kaybolan, artan, azalan
  → ani artışlar      isteğe bağlı (--ani-artis): olağan seviyesinden sıçrayan anlar
  → düzenler          isteğe bağlı (--duzenli): hep aynı saatlerde gelen hatalar
  → log kalitesi      isteğe bağlı (--kalite): logda yazmayanlar, daha görülmemiş hatalar
  → özet              metin, JSON, Markdown ya da HTML
```

1. **Kayıtlara ayırma.** `[2026-10-24 14:03:11] production.ERROR: ...` başlığı (ya da
   `--desen`'e uyan bir satır) veya Monolog'un bir JSON satırı yeni bir kayıt başlatır (erişim
   logunda ve başka JSON loglarında her satır bir kayıttır); stack
   trace gibi satırlar bir sonraki başlığa kadar o kayda bağlanır. Bir JSON kaydından sonra
   gelen, yazılırken yarım kalmış bir JSON satırı kendi kaydıdır; ona yapışan tam kayıt da
   bulunur. Mesaj PHP'nin istisna metniyse (`Log::error($e)`) kaydın mesajı istisnanın
   mesajıdır.
2. **Maskeleme.** Gizli veriler, URL, dosya yolu, e-posta, UUID, zaman, IP ve sayılar yer tutucu olur:
   `Kullanıcı 381 giriş yaptı` → `Kullanıcı <SAYI> giriş yaptı`.
3. **Drain.** Maskelenmiş mesajlar sabit derinlikli bir ağaçta kümelenir; değişen konumlar
   `<*>` olur. Eşik üç durumda gevşer: iki tarafında da rakam olan farklılıklarda (`120ms`,
   `95ms`), aynı biçimdeki iki kodsal değerde (`ORDER_CREATED`, `ORDER_FAILED`) ve bir
   konumun 100'den fazla farklı sıradan kelime aldığı yaprakta (kullanıcı adları gibi). Tek
   ortak yanı maskelenmiş bir değer olan, HTTP yöntemi ya da `artisan` komutu farklı mesajlar birleşmez. Bütün
   değerlerde aynı olan anahtar ve noktalama kalıpta kalır (`kullanıcı=<*>,`); her `<*>`
   konumunun en sık değerleri raporda sayılır. Farklı mesajlardan oluşan bir selde her seviyenin
   ağaçta kendi payı vardır; okuma bitince boş kalan yer, satır alamamış önemli hatalara verilir.
4. **Parmak izi.** Stack trace'ten istisna sınıfı, uygulama kodundaki ilk satır ve o satırın
   içinde bulunduğu fonksiyon çıkarılır
   ([Sentry](https://docs.sentry.io/concepts/data-management/event-grouping/) gibi hata
   takip araçlarının yaptığının sade bir hali). HTTP istisnasının durum kodu ve başarısız kuyruk işinin
   sınıfı da buna katılır. İstisna bağlamdan, JSON'dan ya da PHP'nin
   istisna metninden okunur. Bir yerin fonksiyonu yığın izinde bir sonraki satırda çağrılan
   fonksiyondur; closure'ların sahibi dışa doğru aynı dosyadaki ilk satırdan, çağrıları
   yazılmayan JSON kayıtlarınınki logun öteki yığın izlerinden öğrenilir. Drain'in kalıplarını
   yalnızca böler: aynı mesaj iki yerden geliyorsa iki ayrı hatadır.
5. **İstatistik.** Karşılaştırmada iki Poisson sıklığını karşılaştıran koşullu binom testi; yeni çıkan ve
   kaybolanlarda bir yarıda hiç, ötekinin o kadar zaman diliminde görülmenin bütün sıklıklardaki en büyük ihtimali;
   ani artışlarda dilim başına kayıt sayılarının medyanı ve MAD'ı; güçlü mü zayıf mı olduğuna bir önceki
   saat, trafik ve kalıbın alışkanlığı karar verir. Süren artışlarda aynı binom testi en çok iki saatlik
   bölümlere uygulanır. Düzenlerde bu kadar çok çalışmanın saatin, günün ya da haftanın aynı yerinde başlamasının
   tesadüf olma ihtimali sınırlanır.
6. **Canlı izleme.** `--izle` ile depo okuma durumunu korur: eklenen baytlar satırlara,
   satırlar kayıtlara, kayıtlar depoya akar; rapor her çizimde depodan yeniden üretilir.
   Okunan son kayıt, devam satırları gelebileceği için, bir sonraki kayıt başlayınca ya da
   girdi bir aralık boyunca sessiz kalınca tamamlanmış sayılır.

Her adımın ayrıntısı, gerekçesi ve gerçek loglarda nasıl sınandığı
[nasıl çalışır](docs/nasil-calisir.md) ve
[karşılaştırma, ani artışlar ve düzenler](docs/karsilastirma-ve-ani-artis.md) belgelerinde.

## Tasarım kararları

| Karar | Neden |
|---|---|
| Akışlı okuma | Dosya satır satır okunur, kayıtlar saklanmaz; özet için gerekenler sıkıştırılmış olarak, on milyonlarca kayıttan sonra da grup başına toplamlar olarak birikir. Bellek dosyanın boyuyla büyümez ([ayrıntılar](docs/BELLEK-ANALIZI.md)). |
| Kesin sayılar | Örnekleme ve yaklaşık sayım yoktur: kayıt, seviye ve zaman sayıları bellek sınırından sonra da kesindir. Yalnızca *farklı* mesaj sayısı 262.144'ün üstünde bir tahmindir (`≈` ile yazılır). |
| Az bağımlılık: `regex`, `--arayuz` için Ratatui | Windows konsolu dahil her terminalde çizim yapmak elle yazılacak bir iş değil; Ratatui varsayılan özellikleri kapalı kullanılır. Gerisi elle yazılır: serde ile JSON yazmak bağımlılıkları 5 paketten 15'e, clap ile argüman ayrıştırmak 22'ye çıkarırdı. JSON yalnızca okunuyor ve yazılıyor, kuralları kısa ([RFC 8259](https://www.rfc-editor.org/rfc/rfc8259)); clap'in mesajları İngilizce ve virgüllü ondalığı tanımıyor. |
| Elle yazılan parçalar referansla sınanır | JSON okuyucu serde_json ile (2 000 rastgele değer, gerçek loglardan 17 944 satır), binom kuyruğu scipy ile, medyan ve MAD numpy ile, tarih hesabı Python'un `datetime`'ı ile, kümeleme Drain3 ile karşılaştırılır. |
| Ortalama yerine medyan ve MAD | Ortalama ve standart sapma tek bir patlamayla kayar; medyan ve MAD dilimlerin yarısına kadarı patlama olsa bile yerinde kalır. |
| Kesin binom testi | Az kayıtta da geçerlidir; yanlış alarm oranı %1'i geçmez. Yaklaşık testler (z testi) küçük sayılarda yanılır. |
| Parmak izi fonksiyona bağlı, satıra değil | `Attempt to read property "ad" on null` iki denetleyicide iki ayrı hatadır, ama bir dağıtım satırları kaydırsa da aynı hata aynı kalır; Sentry de satır numarası kullanmaz. Bedeli: aynı fonksiyonda aynı sınıf ve kalıpla oluşan iki hata birleşir; `--konum satir` ayırır. |
| Kontrol karakterleri sembole çevrilir | Log güvenilmez metindir; ESC dizileri ekranı silebilir, satırları gizleyebilir ([CWE-150](https://cwe.mitre.org/data/definitions/150.html)). JSON'da veri kaybı yoktur: ham mesaj kaçışlarıyla yazılır. |
| Elle yazılmış iki arayüz | veylog Türkçe konuşan Laravel geliştiricileri için başladı; Türkçe arayüz (`--dil tr`) Türkçenin kurallarına uyar: virgüllü ondalık sayılar, `--esik` (`--eşik`) gibi seçenekler. Her metin iki dilde de elle yazıldı; çeviri kütüphanesi yok. Varsayılan dil İngilizce. JSON dilden bağımsızdır. |

## Performans

GitHub Actions makinelerinde (4 çekirdek, 16 GB, Ubuntu 24.04), yapay loglarla ve 30 Aralık 2026'nın
`--release` derlemeleriyle ölçüldü. veylog en çok sekiz çekirdekte okur; rapor çekirdek sayısına bağlı değildir.
Süre, ayrıca yazmıyorsa 3 koşunun ortancasıdır; bellek en yüksek yerleşik bellektir.

| Log | Boyut | Kayıt | Süre | Bellek |
|---|---:|---:|---:|---:|
| Olağan, diskten | 1 GB | 8,7 milyon | 2,0 sn | 45 MB |
| Farklı mesajlar seli, borudan | 1 GB | 8,8 milyon | 3,6 sn | 440 MB |
| Olağan, borudan | 10 GB | 87 milyon | 52 sn | 106 MB |
| Farklı mesajlar seli, borudan | 10 GB | 88 milyon | 48 sn | 495 MB |
| Olağan, borudan (2 koşu) | 100 GB | 870 milyon | 544 sn | 107 MB |

Olağan logda istisnaları ve sayılarıyla yaklaşık 120 kalıp vardır; selde kayıtların onda biri daha önce hiç
görülmemiş kelimeler taşır. Satırlar farklı işlemcilerde ölçüldü: sürelerini birbiriyle karşılaştırmayın.
Tek çekirdekte okuyan önceki sürüm 100 GB'ı aynı makinede 1.154 saniyede okudu. Daha hızlı bir
işlemcide 100 GB, 805 yerine 390 saniye sürdü.

- **Bellek dosyanın boyuyla değil, farklı mesajların sayısıyla büyür.** Onlardan saklanan 512 MB'la
  sınırlıdır; sınırdan sonra da kayıt, seviye ve zaman sayıları kesin kalır, rapor sınıra ulaşıldığını
  yazar. Programın bütünü daha çok tutabilir: ölçülen en kötü logda 714 MB.
- **`--izle` bunun dışındadır.** Her kaydın zamanını saklar, yaklaşık 1,2 bayt. İki saatlik bir koşuda
  14,4 milyon kaydın hepsini saydı, 120 yeni hatanın her birini iki saniye içinde gösterdi
  ([kararlılık](docs/KARARLILIK-RAPORU.md)).
- **Her satırda başka bir değer** klasik Drain için en kötü durumdur.
  [Değişken konumlarla](docs/nasil-calisir.md#değişken-konumlar) 40.000 farklı kullanıcı adı 40.000 satır
  yerine tek kalıp olur: `Bilinmeyen kullanıcı: <*>`.

Nasıl ölçüldüğü, bütün sonuçlar ve ölçülmeyenler: [benchmark raporu](docs/BENCHMARK-RAPORU.md),
[bellek analizi](docs/BELLEK-ANALIZI.md) ve İngilizce [docs/benchmarks.md](docs/benchmarks.md) (0.3.0'ın
sayıları da orada).

## Testler ve kalite

- **Testler:** 1.300'den fazla. Birim testleri her modülü ayrı ayrı, uçtan uca testler derlenmiş
  programı çalıştırıp kullanıcının gördüğünü sınar: çıktı metinleri karakter karakter, JSON
  serde_json ile ayrıştırılarak, Markdown tablosu satır satır, HTML rapor öğe öğe ve JSON
  raporuyla karşılaştırılarak, `--arayuz` gerçek (sözde) bir terminalde.
  `scripts/html-report/browser_test.mjs` HTML raporu gerçek bir Chrome'da kullanır; elle çalıştırılır.
- **Doğruluk laboratuvarları:** yanıtı bilinen, etiketli yapay loglar. [Accuracy Lab](docs/accuracy-lab.md)
  (İngilizce) kümelemeyi, Laravel laboratuvarı (23 hata ailesi, 85 hata) log metninden rapor satırına kadar
  bütün yolu, 61 sel senaryosu ise kaç nadir hatanın satırını koruduğunu ölçer. Bulut testlerinde gerçek
  Laravel üstünde çalışan kurgusal bir mağaza aynısını bizim yazmadığımız loglarda ölçer
  ([sonuçlar](docs/DOGRULUK-RAPORU.md)). Herkese açık 14 [Loghub](https://github.com/logpai/loghub) setinde
  ortalama gruplama doğruluğu son ölçümde 0,857'ydi. Altı gerçek sunucu logu (Apache, Linux, Mac, ZooKeeper, Hadoop ve
  bir mağazanın erişim logu, 618.932 kayıt) kayıp vermeden okundu ([sayılar](docs/DOGRULUK-RAPORU.md#7-gerçek-sunucu-logları)).
- **Hız ölçümleri:** `cargo bench` maskelemeyi, Drain'i ve programın bütününü ölçer. 1 GB ve üstü loglar,
  uzun koşular ve stres testleri GitHub Actions'ta, aynı makinede eski bir sürümle yan yana çalışır
  ([nasıl](docs/CLOUD-TEST-MIMARISI.md)).
- **Referans karşılaştırmaları:** yukarıdaki tabloda. Kümeleme gerçek ve sentetik loglarda
  [Drain3](https://github.com/logpai/Drain3) ile birebir aynı kümeleri veriyor; esnek eşik
  yalnızca eşiği gevşeten farklılıklarda ayrılır
  ([ayrıntılar](docs/nasil-calisir.md#değişken-konumlar)).
- **Mutasyon testleri:** koda bilerek küçük hatalar yerleştirilip (bir karşılaştırmayı
  çevirmek, bir sınırı kaydırmak, bir kuralı silmek) testlerin yakaladığı denetlendi;
  geliştirme adımlarında ve son incelemede denenen 464 mutasyonun 463'ü yakalandı. Kalan
  biri sonucu hiç değiştirmeyen (eşdeğer) bir mutasyondu.
- **CI/CD:** `main` dalına her gönderimde ve her PR'da Linux, macOS ve Windows'ta testler;
  `rustfmt`, `clippy -D warnings` ve en düşük Rust sürümü (1.88). `Cargo.lock` her hafta RustSec
  uyarılarına karşı denetlenir. Her sürüm etiketinde dört
  sistem için programlar derlenir ve SHA-256 özetleriyle otomatik yayımlanır.
- **Gerçek loglar:** iki kişisel Laravel projesinin geliştirme logları (13 MB'a kadar) ve
  Laravel 13 ile gerçekten fırlatılan istisnalarla üretilmiş loglar: bağlamda ve
  `Log::error($e)` ile metin olarak; Laravel'in biçiminde, JSON'da ve özel bir satır ve tarih
  biçiminde. Üç biçimde de kalıp tablosu aynıdır. Bir dağıtım da taklit edildi: servisin
  başına satırlar eklenip aynı istekler tekrarlandı; her hata tablonun aynı satırında kaldı.
  Örnek loglar (`ornekler/`) kurgusaldır; IP adresleri dokümantasyon aralıklarından
  ([RFC 5737](https://www.rfc-editor.org/rfc/rfc5737)) ya da yerel ve özel ağdandır
  (`127.0.0.1`, `10.0.3.12`), e-postalar `.test` uzantılıdır.

```bash
cargo test
```

## Sınırlamalar

- Drain sözdizimine bakar, anlama bakmaz: `Kullanıcı <SAYI> giriş yaptı` ile
  `Kullanıcı <SAYI> çıkış yaptı` aynı kalıpta birleşir; raporun `değerler` satırı birleşenleri
  gösterir.
- Kısa mesajlarda sıradan bir kelime olan değişkenler (`Kuyruk durdu: emails`) ancak 100'den
  fazla farklı değer görülünce birleşir; kodsal biçimli değerler hemen birleşir.
- Aynı fonksiyonda aynı istisna sınıfı ve aynı kalıpla oluşan iki hata tek satırdır;
  `--konum satir` ayırır. Yalnızca istisnalarının metni farklıysa satır en sık üç metni listeler.
- Durum kodu yalnızca istisnadan okunur: düz mesaj olarak yazılmış `HTTP 404 for order 5` ile
  `HTTP 500 for order 5` tek satırdadır.
- Her nadir hata selden sağ çıkmaz. Bir kez görülen ve selin kelimeleriyle yazılmış olan ya da bellek
  sınırından sonra gelen bir hata sayılır, ama kendi satırı olmayabilir. Rapor böyle satırları karışık
  diye işaretler. ERROR ve üstünde kendi satırı olmayan kayıt varsa raporun başındaki bir uyarı kaç
  tane olduklarını ve hangi aralıkta geldiklerini söyler, onları gösteren komutu yazar. Selin kendisi o
  seviyedeyse seviye filtresi onları ayıramaz; uyarı o zaman bunu söyler. `--ayri-yaz DOSYA` iki durumda da
  maskeli mesajlarını bir dosyaya yazar, ama istisnalarını ve yerlerini yazmaz.
- Saat dilimi yazılmamış kayıtlar (Laravel'in varsayılan biçimi) raporun diliminde yazılmış
  sayılır; `--saat-dilimi` onların zamanını değiştiremez.
- Ani artışlarda günlük döngü hesaba katılmaz; bu yüzden yalnızca WARNING ve üstüne bakılır. Yapay
  günlerde güçlü denen artışların %2–4'ü gerçek bir olay değildi; kayıtları düzensiz kümeler hâlinde gelen
  kalıplarda %23–30'u.
- Parolalar ve jetonlar biçimlerinden ya da logun bir yerinde önlerindeki addan tanınır; sıradan bir kelimeye
  benzeyen kalır. `--gizli-dosya .env` uygulamanızın kullandıklarını gizler, `--guvenli` yalnızca bilinen
  kelimeleri yazar.
- `--duzenli` üç tur ister: her gece çalışan bir iş için üç günlük, haftada bir çalışan için üç haftalık log. Aylık
  düzenleri bilmez, her çalışmasında saatlerce aralıksız hata yazan bir gece işini de bulmaz; yerel saate kurulmuş bir
  iş, UTC yazan bir logda saatler değişince bir saat kayar.
- `--kalite` yalnızca logda iz bırakan eksikleri sayar: boş bir `catch` bloğunda yutulan istisna görünmez. Görülmemiş hata
  kestirimi, sonraki logun bu loga benzediğini ve hataların hepsinin tek bir kesintiden gelmediğini varsayar.
- veylog nelerin birlikte olduğunu gösterir, neyin neye yol açtığını değil: kök neden adı vermez.
- `--izle` tek dosya izler; öteki raporlar birden çok dosya okuyabilir (`veylog "laravel-*.log"`).

Tam liste: [sınırlamalar](docs/sinirlamalar.md).

## Belgeler

Tam liste [docs](docs/README.md) klasöründedir.

| Belge | İçinde ne var |
|---|---|
| [Nasıl çalışır](docs/nasil-calisir.md) | Her adım ve gerekçesi: okuma, maskeleme, Drain, parmak izi, bellek |
| [Karşılaştırma, ani artışlar ve düzenler](docs/karsilastirma-ve-ani-artis.md) | `--karsilastir`, `--ani-artis`, `--duzenli` ve `--hafiza`nın arkasındaki hesaplar |
| [Log kalitesi](docs/log-kalitesi.md) | `--kalite` neyi sayar, bir Laravel loguna ne yazmalı, daha görülmemiş hatalar |
| [Çıktı biçimleri](docs/cikti-bicimleri.md) | JSON'un bütün alanları, Markdown, HTML |
| [Sınırlamalar](docs/sinirlamalar.md) | veylog neyi yapamaz, neden |
| [Benchmark](docs/BENCHMARK-RAPORU.md), [bellek](docs/BELLEK-ANALIZI.md), [doğruluk](docs/DOGRULUK-RAPORU.md), [kararlılık](docs/KARARLILIK-RAPORU.md) raporları | Ölçülen sonuçlar ve geldikleri koşular |

## Proje yapısı

Kodun Türkçeden İngilizceye çevrilmesi sürüyor: bazı modül adları, tanımlayıcılar ve yorumlar hâlâ
Türkçedir.

```text
src/
├── main.rs          girişi açar (dosya ya da standart girdi), özeti istenen biçimde yazar
├── komut_satiri.rs  seçenekler, yardım metni, hata mesajları, yazım hatasına öneri
├── kullanici.rs     bir satır kaç farklı kullanıcının başına geldi: 1024'e kadar kesin, sonrası tahmin
├── lang.rs          arayüzün dili (--dil): seçili dildeki metin, sayıların ve listelerin yazılışı
├── girdiler.rs      birden çok dosya: adlardaki * ve ?, dosyaların sırası
├── gorunmeyen.rs    kendi satırı olmayan hatalar: uyarı ve onları gösteren komut
├── ayri_liste.rs    --ayri-yaz: o hataların maskeli mesajları, bir dosyada
├── acici.rs         gzip ve zip dosyalarını okur: kütüphanesiz DEFLATE, CRC-32 ile denetlenir
├── acici/           öteki sıkıştırmalar ve tar, onlar da kütüphanesiz
│   ├── ortak.rs     ortak yanları: girdi, açılan verinin penceresi, bir yere gitmek
│   ├── xz.rs        .xz: LZMA2; CRC-32, CRC-64 ve SHA-256 ile
│   ├── bzip2.rs     .bz2: Huffman kodları ve Burrows–Wheeler dönüşümü
│   ├── zstd.rs      .zst: FSE ve Huffman kodları; XXH64 ile
│   ├── lz4.rs       .lz4: çerçeve biçimi; XXH32 ile
│   ├── tar.rs       bir tar'ın içindeki loglar, açık tek bir akıştan sırayla
│   └── testler.rs   gerçek araçların yazdığı dosyalar, kesilmiş ve bozulmuş halleri (testler/ornekler.rs)
├── paralel.rs       logu birden çok çekirdekle okur; sonuç tek çekirdekle okunmuş gibidir
├── okuyucu.rs       girdiyi satır satır okur; bir kaydı yeniden okumak için seyrek dizin
├── izle.rs          --izle: eklenen baytları satırlara ayırır, döndürmeyi algılar, raporu yeniden çizer
├── tui/             --arayuz: etkileşimli arayüz
│   ├── mod.rs       olay döngüsü, terminal olaylarından tuşlara
│   ├── live.rs      --arayuz --izle: logu bir iş parçacığında okur, ötekinde çizer
│   ├── state.rs     görünen satırlar, seçim, arama, sıralama, kaydırma
│   ├── ui.rs        çizim: yerleşimler, liste, ayrıntı, yardım
│   ├── terminal.rs  ham kip ve alternatif ekran; çıkışta, hatada ve panikte geri alınması
│   └── tests.rs     durumun ve çizilen ekranların testleri
├── filtre.rs        --seviye, --baslangic, --bitis, --son: sınırların logun sonuna göre çözülmesi
├── gate.rs          --hata-ver: rapordan sonra denetlenen koşullar, 3 çıkış kodu
├── hafiza.rs        --hafiza: önceki raporların grupları bir dosyada; ilk kez görülenler
├── hafiza/          o dosyadaki işaretler: bilinen, düzeltilen ve geri gelen hatalar (isaret.rs)
├── kayit.rs         satırları kayıtlara toplar: başlık ya da JSON satırı, seviye, mesaj
├── satir_bicimi.rs  başlık satırının biçimi: Laravel'inki ya da --desen (Monolog dizgesi, düzenli ifade)
├── bicim_onerisi.rs biçimi bilinmeyen bir log için, satırlarından çıkarılan --desen ve --zaman-bicimi
├── genel_log.rs     Laravel'in yazmadığı satırlar: erişim logları, nginx'in hata logu, başka JSON logları
├── metin_logu.rs    zamanı ve seviyesi yazan metin satırları: PHP, Apache'nin hata logu, Java, Python
├── zarf.rs          her satırın çevresine yazılanlar: Docker, Kubernetes, compose, UTF-16, renkler
├── istek_logu.rs    istekler: IIS, HAProxy, Squid, AWS yük dengeleyicileri, geliştirme sunucuları
├── logfmt.rs        anahtar=değer satırları
├── saatli.rs        yalnızca saat yazan loglar; günleri, dosyanın tarihinden
├── yigin_izi.rs     Java, Python ve .NET'in yığın izleri: istisnanın sınıfı ve uygulamadaki yeri
├── yigin_izi/       Node.js, Ruby ve Go'nunkiler (node.rs, ruby.rs, go.rs)
├── syslog.rs        syslog satırları; yazmadıkları yıl, dosyanın tarihinden
├── yilsiz.rs        klog ve logcat: yılı onlar da yazmaz
├── json_blok.rs     birden çok satıra yayılmış JSON nesneleri
├── time_format.rs   --zaman-bicimi: PHP'nin date() dizgesiyle yazılmış zamanları okur
├── depo.rs          okunurken her kayıttan özet için gerekenler: alt gruplar, sütunlar, kökler
├── butce.rs         bellek sınırı: deponun sakladığı her şeyin hesaplanan boyu
├── columns.rs       kayıtların zamanları ve alt grupları, delta ve LEB128 ile sıkıştırılmış
├── dosya_payi.rs    bir satırın kayıtlarının hangi dosyalardan geldiği
├── distinct.rs      farklı mesaj sayacı: tam, çok sayıda farklı değerde HyperLogLog
├── json_okuyucu.rs  Monolog'un JSON satırları için kütüphanesiz JSON okuyucu
├── metin.rs         metni kısa bir ayraçtan hızlı böler
├── mask.rs          değişkenleri yer tutucularla değiştirir: <SAYI>, <IP>, <YOL>...
├── secrets.rs       bilinen biçimlerdeki parola, jeton ve anahtarlar: <GIZLI>
├── gizli.rs         --gizli-dosya: .env dosyasını okur, gizli değerlerini her satırda gizler
├── ogrenme.rs       logun bir yerde adıyla yazdığı gizli değerler, bütün raporda gizlenir
├── safe.rs          --guvenli: kalabilecek kelimelerin listesi, neyi güvenceye aldığı ve ispatları
├── drain/           Drain: maskelenmiş mesajlardan kalıp çıkarır
│   ├── mod.rs       ağaç, önbellekli kümeleyici ve ikinci geçiş; ayarlar
│   ├── cluster.rs   bir küme: kaynak mesaj, joker aralıkları, sayı, kalıp metni
│   ├── tree.rs      ağaç düğümleri, yaprak yolları, değişken konumlar, dal anahtarları
│   ├── similarity.rs mesajın kümeyle karşılaştırılması: esnek eşik, kategorik konumlar
│   ├── outliers.rs  taşma kümesindeki hangi mesajlar selden ayrılıyor
│   ├── routes.rs    erişim logundaki isteklerin satırları, adreslerinin bölümlerine göre
│   ├── shape.rs     belirteç biçimleri (sınıf adı, sabit, tanımlayıcı...) ve token_core
│   ├── tests.rs     birim testleri
│   └── semantic_tests.rs deneysel anlamsal kodların testleri
├── semantic.rs      deneysel, kapalı: mesajdaki, olayın adı olan kodlar (HTTP durumu, SQLSTATE)
├── tanik.rs         bellek sınırından sonraki <DIGER> satırının içinden örnekler
├── parmak_izi.rs    istisna sınıfı, uygulama kodundaki ilk satır ve fonksiyonu
├── istisna_metni.rs PHP'nin istisna metni (Log::error($e)): sınıf, yer, yığın izi, Next
├── rapor.rs         özet ve kalıp tablosu; metin çıktısı, kontrol karakterlerinin temizlenmesi
├── karsilastirma.rs iki zaman aralığının karşılaştırılması
├── surum.rs         logda bir sürümden yenisine ne zaman geçildiği
├── susma.rs         düzeltilen bir hatanın susması şansla açıklanabilir mi
├── artisan.rs       Laravel'in queue:work, schedule:run ve serve komutlarının çıktısı
├── ani_artis.rs     dilimler, medyan ve MAD, değiştirilmiş z puanı, çift eşik
├── guven.rs         bir artışa ne kadar güvenilir: güçlü ya da zayıf, ve nedeni
├── duzenli.rs       düzenli tekrarlayan hatalar: çalışmalar, evreleri, günün açılışı
├── kalite.rs        logda yazmayanlar ve logun henüz göstermediği hatalar
├── guven/           dalgalı bir kalıbın kendi tepeleri ne kadar yükselir (tepeler.rs), süren artışlar (suren.rs)
├── stats.rs         binom ve Poisson dağılımlarının kuyruğu; seyrek dizilerde medyan ve MAD
├── datetime.rs      tarih ve saat hesapları, saat dilimleri
├── json.rs          JSON çıktısı
├── markdown.rs      Markdown çıktısı
├── laravel_lab.rs   yalnızca test: etiketli Laravel logları, log metninden rapor satırına
├── laravel_gercek.rs  yalnızca test: aynısı gerçek Laravel'in loglarında; elle ve bulutta çalışır
├── accuracy_*.rs    yalnızca test: Accuracy Lab'in gerçek okuma yoluyla karşılaştırılması
└── html/            HTML çıktısı
    ├── mod.rs       belge; parça parça yazılır
    ├── chart.rs     zaman çizelgesi: saatler, seviye şeritleri, grupların sayıları ve çizgileri
    ├── escape.rs    logdan gelen metnin kaçırılması
    ├── report.js    sayfadaki arama, filtreler, sıralama, kopyalama ve tema
    └── style.css    koyu ve açık tema, dar ekran, baskı
tests/cli.rs         derlenmiş programı çalıştıran uçtan uca testler
tests/safe.rs        logdan çıkmaması gerekenler: gizli veriler, --guvenli ile bilinmeyen her şey
tests/secrets_file.rs  --gizli-dosya: dosyanın hiçbir değeri hiçbir çıktıda yok, üretilmiş loglarda
tests/learned_secrets.rs  bir kez adıyla geçen değer her yerde gizli, başka hiçbir şey değişmiyor
tests/html.rs        HTML rapor: sayıları, yapısı ve içinde olmaması gerekenler
tests/tui.rs         gerçek (sözde) terminalde arayüz, Unix'te; Windows'ta tui_windows.rs
tests/accuracy.rs    etiketli kümeye (tests/data/accuracy.txt) göre kümeleme doğruluğu
tests/accuracy_lab.rs Accuracy Lab: daha büyük etiketli set, raporlar ve kalite kapısı
tests/semantic_equivalence.rs anlamsal kodların eski bir commit'le aynı sonucu verdiği
tests/reading_model.rs okuyan iş parçacıklarının küçük bir modelinde bütün zamanlamalar
benches/             criterion ölçümleri: üretilen iş yüklerinde maskeleme ve Drain, program uçtan uca
examples/            workload_dump: ölçüm iş yüklerini dosyaya yazar
scripts/             measure_memory.sh: programın süresi ve en yüksek belleği (Linux);
                     html-report/: HTML rapor gerçek bir Chrome'da;
                     bulut/: GitHub Actions'taki büyük ve uzun testler;
                     accuracy-lab/, semantic-equivalence/, arastirma/: veri setleri ve araştırma
docs/                ayrıntılı belgeler; listesi docs/README.md
ornekler/            kurgusal örnek loglar
```

## Katkı

Hata bildirimleri ve öneriler için bir [issue](https://github.com/Veysel440/veylog/issues)
açabilirsiniz. Bir log biçimi tanınmıyorsa, kişisel bilgileri çıkarılmış kısa bir örnek
çok yardımcı olur. Pull request'lerde şu komutların temiz geçmesi beklenir:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Kişisel veri içeren gerçek logları eklemeyin; depodaki loglar yapaydır. Sürümlerde nelerin değiştiği: [CHANGELOG.md](CHANGELOG.md) (İngilizce).

## Lisans

[MIT](LICENSE) © 2026 Veysel Tulu
