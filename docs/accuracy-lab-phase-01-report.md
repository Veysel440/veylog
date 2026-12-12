# Faz 01 — Accuracy Lab teslim raporu

Tarih: 2026-12-12 · Dal: `feat/accuracy-lab` (başlangıç: `origin/main`, `971cae00a615b6db077faada8df131e43f786bbd`)

## 1. Yönetici özeti ve durum kararı

**Durum: `REVIEW_PENDING`**

Laboratuvarın teknik kapıları sağlandı. Ölçüm motoru, veri seti doğrulayıcısı, adaptör ve üretim paritesi, sıra deneyleri, rapor ve baseline karşılaştırıcısı çalışıyor. Bütün testler gerçek koşularda geçti. Kritik teknik blocker yok.

Faz yine de tamamlanmış sayılmaz. Bunun iki nedeni var:

1. v1 veri setinin etiketleri yapay zekâ yardımıyla politikadan yazıldı ve henüz insan tarafından incelenmedi (`review_status: REVIEW_PENDING`).
2. `baseline.json` de aynı nedenle `review: REVIEW_PENDING` durumunda.

İkisini de geliştiricinin incelemesi ve kabul etmesi gerekiyor. Faz 02'ye geçilmedi.

Üretim davranışı değişmedi. Üretim koduna tek dokunuş, `src/main.rs` içindeki `#[cfg(test)] mod accuracy_parity;` satırı. Bu modül yalnızca test derlemesinde var. CLI parametreleri, JSON sözleşmesi, maskeleme kuralları, Drain eşiği ve bağımlılıklar aynı kaldı.

## 2. Başlangıç durumu ve ortam

| Öğe | Değer |
|---|---|
| Başlangıç HEAD | `971cae00a615b6db077faada8df131e43f786bbd` (`origin/main`), çalışma ağacı temiz |
| Ölçüm ortamı | WSL2 Ubuntu, Linux 6.18.58.1-microsoft-standard-WSL2 x86_64 |
| Rust | `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1`; MSRV için `rustc 1.88.0 (6b00bc388 2025-06-23)` |
| Windows yerel derleme | Bu makinede derlenemedi: x86_64-pc-windows-gnu araç zinciri dlltool/LTO eklentisi ve yoldaki `İ` nedeniyle hata verdi. Yerel koşular WSL'de yapıldı; Windows CI'da doğrulandı. |
| macOS | Yerelde makine yok; CI'da doğrulandı |
| CI | PASS: PR #2, çalıştırma [48972331438](https://github.com/Veysel440/veylog/actions/runs/48972331438); 5 kontrolün 5'i geçti (§8) |

Tarihsel dosyaların hash'leri başta ve sonda aynı:

- `tests/data/accuracy.txt`: `6f2b47c12b1062ba958f699ec855c48bb1a750bf9654d6e9619175a577d47767`
- `tests/accuracy.rs`: `9d1b8c9c3528701f8b7b194c0ea1dc04d82860f9652e4f61194731cd67b03788`

Başlangıçta değişiklik yapmadan alınan sonuçlar:

- `cargo fmt --check`: 0
- `cargo clippy --all-targets -- -D warnings`: 0
- `cargo test`: 393 + 57 + 54 test geçti
- `cargo +1.88 test --locked`: 0
- `cargo test --test accuracy`: 182 mesaj / 65 grup / 70 küme, P 0.8994, R 0.8429, F1 0.8703, 3 yanlış birleşme, 2 yanlış bölünme, şablon 48/65. Bu değerler tarihsel v0.3.0 değerleriyle birebir aynı.

## 3. Eklenen ve değiştirilen dosyalar

| Dosya | Gerekçe |
|---|---|
| `tests/accuracy_lab.rs` | Giriş noktası. Profiller: legacy, smoke (her `cargo test`), full, baseline adayı, stress (son üçü `#[ignore]`). |
| `tests/support/accuracy_lab/metrics.rs` | Contingency table ile O(N) skorlayıcı, `u128` ve checked aritmetik. Testlerde O(N²) oracle. |
| `tests/support/accuracy_lab/dataset.rs` | Manifest, JSONL ve case doğrulaması, fail-closed. Şablon sözleşmesi denetleyicisi. Legacy okuyucu. |
| `tests/support/accuracy_lab/ordering.rs` | canonical, reverse, interleave ve 5 seed'li Fisher–Yates (splitmix64 + Lemire). |
| `tests/support/accuracy_lab/adapter.rs` | Gerçek `mask::mask` + `Clusterer`, store'un tur kurallarıyla. |
| `tests/support/accuracy_lab/runner.rs` | Tek deney: sıra, motor, ID ile katı eşleme, metrikler ve kanıta dayalı tanılar. |
| `tests/support/accuracy_lab/report.rs` | Sürümlü JSON ve Markdown. Deterministik payload ile ortam bilgisi ayrı tutuluyor. |
| `tests/support/accuracy_lab/comparison.rs` | Baseline karşılaştırması: `INCOMPARABLE`, `REGRESSION`, `CHANGED`, `IDENTICAL`. |
| `tests/support/accuracy_lab/sha256.rs` | Yeni bağımlılık eklememek için SHA-256 (FIPS vektörleri ve hashlib ile doğrulandı). |
| `src/accuracy_parity.rs` (+ `src/main.rs`'te 2 satır) | `#[cfg(test)]` üretim paritesi: aynı adaptör dosyası gerçek parser, store ve rapor ile karşılaştırılıyor. |
| `tests/data/accuracy_lab/v1/*` | Veri seti, manifest, case'ler, README (etiketleme politikası), `baseline.json`. |
| `scripts/accuracy-lab/generate_dataset_v1.py` | Veri setinin kaynağı. Rastgelelik yok; iki koşu byte düzeyinde aynı. |
| `docs/accuracy-lab.md`, `docs/benchmarks.md`, `CHANGELOG.md` | Kullanım, metrik tanımları ve bağlantılar. |
| `docs/plans/VEYLOG-FAZ-01-ACCURACY-LAB.md` | Faz tanımı (kullanıcının dosyası). |

Kapsam dışında kalanlar:

- Parametre ayarı (tuning).
- Üretim algoritmasında değişiklik.
- B³ metrikleri (spec'te isteğe bağlı).
- `parser_mismatch` kategorisinin atanması: laboratuvar mesaj düzeyinde çalışıyor, parser farkları parite testlerinde ele alınıyor.

Paket boyutu: `Cargo.toml` `include` alanı `tests/` dizinini kapsıyor. Bu yüzden crate yaklaşık 420 KB veri ve baseline ile büyür.

## 4. Veri seti

| | development | evaluation |
|---|---|---|
| Kayıt | 313 | 270 |
| Grup (sık / orta / nadir / tekil) | 78 (11 / 29 / 24 / 14) | 71 (10 / 24 / 24 / 13) |
| must_link / cannot_link | 20 / 29 | 16 / 28 |

- Manifest SHA-256: `c247df8fc5e7180709039646511bca6da5e9e8cc6d5476cdded8743c0f0e4fa1`
- development SHA-256: `47d7bc4852bcbe46b29045ff0baa5c2d02cedcf05b7d08c1c70bb837526f24bd`
- evaluation SHA-256: `d961d408085b4b852a62fb0db14c17db5237bea1fdfd60fbd73cc9d2cb120a3c`

Bütün veri sentetik. IP'ler belgeleme aralıklarında, alan adları `*.test`, kişiler kurgusal.

**Etiketlerin kaynağı.** Etiketler yapay zekâ yardımıyla, yazılı etiketleme politikasından (v1) üretildi. Bu iş sırasında veylog çalıştırılmadı ve kaynağı okunmadı. evaluation seti depoda açık durduğu için kör test değildir; README bunu "fixed evaluation" olarak açıkça yazıyor.

**Bağımsız doğrulama.** Ayrı bir yapay zekâ ajanı 149 grubun ve 583 kaydın tamamını, 93 case'i ve gizlilik kurallarını kontrol etti. Bu bir insan incelemesi değildir. Sonuçlar:

- Grup hatası yok. Bütün case'ler doğru. Gizlilik ihlali yok.
- Düzeltildi: 3 token'lık 5 grupta `short` etiketi eksikti. Etiket artık şablondan türetiliyor ve doğrulayıcı da kontrol ediyor. Şablonlar ve gruplar değişmedi.
- İnsan kararına bırakıldı, etiketler değiştirilmedi:
  - Veritabanı mesajlarındaki tablo ve kolon adlarının ele alınışı tutarsız: `dev.db.sqlstate-23000-1452-order-items` ve `dev.db.sqlstate-23505-pgsql-unique` grupları adları sabit tutuyor; politika ise değişken diyor.
  - Politikanın 4. kuralı (anlam değiştiren kelimeler) açık uçlu.
  - Tek token'lık JSON içindeki olay adları (`dev.json.webhook-payload`) birleşik, ama JSON dışındaki created/deleted ayrı tutuluyor.
- Bu kararlar ölçüm sonucuna bakılarak verilmemeli. İncelemede politika netleştirilip v2'de uygulanmalı.

## 5. Ölçümler

### Legacy (önce / sonra)

| Metrik | Tarihsel (`tests/accuracy.rs`) | Laboratuvar (`legacy_profile_matches_the_historical_test`) |
|---|---|---|
| Kayıt / grup / küme | 182 / 65 / 70 | 182 / 65 / 70 |
| Precision / Recall / F1 | 0.8994 / 0.8429 / 0.8703 | 0.8994 / 0.8429 / 0.8703 |
| Şablon (legacy kuralı) | 48 / 65 | 48 / 65 |
| Yanlış birleşme / bölünme | 3 / 2 | 3 / 2 (aynı grup çiftleri) |

Tarihsel test aynen geçiyor. Laboratuvar aynı sayıları bağımsız bir yoldan veriyor.

### v1 baseline (HEAD ölçümü, `REVIEW_PENDING`)

8 sıranın 8'inde de (canonical, reverse, interleave ve shuffle 42, 1337, 2026, 314159, 8675309) sonuçlar aynı çıktı. Her sıranın hash'i ayrı ve raporda kayıtlı.

| split | küme | TP / FP / FN | P | R | F1 | exact grup | kayıt gruplama | strict şablon | legacy şablon | nadir | tekil | must-link | cannot-link | birleşme | bölünme |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| development | 66 | 711 / 288 / 0 | 0.7117 | 1.0000 | 0.8316 | 57/78 | 221/313 | 37/78 | 37/78 | 19/24 | 10/14 | 20/20 | 19/29 | 9 | 0 |
| evaluation | 54 | 581 / 502 / 7 | 0.5365 | 0.9881 | 0.6954 | 40/71 | 118/270 | 29/71 | 29/71 | 15/24 | 11/13 | 15/16 | 12/28 | 12 | 1 |

Sıralar arası yayılım her metrikte 0, tanımsız metrik yok. Bu bir eksikliği gösteriyor, sıra duyarsızlığını kanıtlamıyor: v1'de hiçbir yaprak konumu 100 değeri (`max_children`) aşmıyor, bu yüzden ikinci tur hiç çalışmıyor. Sıra duyarlılığı parite testlerinde gösterildi (§7); v1 bunu ölçmüyor.

Düşük skorlar başarısız ölçüm anlamına gelmiyor. Bu fazın hedefi ölçmekti.

## 6. Bulgular

**Yanlış birleşmeler.**

- development (9):
  - 8 `semantic_merge`: login succeeded/failed, açıldı/kapatıldı, alındı/reddedildi, cancelled/pending, issued/revoked, intent durumları, disk durumları, validation kuralları.
  - 1 `mask_collision`: HTTP 404/500/503 kodları `<NUM>` olarak maskelendiği için aynı metne dönüşüyor.
- evaluation (12):
  - 8 `semantic_merge`.
  - 2 `mask_collision`: erişim logu durum kodları ve SQLSTATE/sürücü kodları.
  - 2 `unknown`: HTTP client status + JSON gövdesi, retry SQLSTATE farkı.

Kategori yalnızca kanıt olduğunda atanıyor:

- `mask_collision`: maskelenmiş metinler aynı.
- `semantic_merge`: etiket şablonları yalnızca sabit kelimelerde farklı ve desen tam bu konumlarda `<*>` içeriyor.

**Yanlış bölünme.** evaluation'da 1 tane: `eval.json.order-created`. Fazladan anahtarlı JSON gövdesi ayrı kümeye düşüyor. Bu yüzden must-link `ml-032` kalıyor.

**Şablon kaçırmaları** (strict). development 41, evaluation 42. Dağılım:

| Kategori | development | evaluation | Açıklama |
|---|---|---|---|
| `mask_collision` | 19 | 17 | Semantik kodlar (HTTP, SQLSTATE, sürücü, cURL) `<NUM>` oluyor |
| `semantic_merge` | 18 | 17 | Etiketteki kelime `<*>` olmuş |
| `variable_under_generalization` | 3 | 2 | Etiketin `<*>` beklediği yerde desen sabit bir kelime tutuyor |
| `unknown` | 1 | 6 | Neden belirlenemedi |

**Kritik case'ler.** development'ta 10/29, evaluation'da 16/28 cannot-link başarısız; must-link'lerde yalnızca `ml-032` kalıyor. Bu bilinen hata alanlarıyla örtüşüyor: semantik kelime birleşmeleri ve semantik kodların maskelenmesi.

**Sıra duyarlılığı.** v1'de yok (§5'teki nedenle).

## 7. Doğrulama kanıtları

**Skorlayıcı.**

- Spec örneği sabit test olarak duruyor: TP 1, FP 2, FN 1, P 1/3, R 1/2, F1 0.4.
- 200 rastgele bölmede O(N²) oracle ile TP/FP/FN birebir eşit.
- Uç durumlar test edildi: mükemmel, tamamen birleşik ve tamamen bölünmüş bölmeler; tekil kayıt; yinelenen mesaj; etiketlerin yeniden adlandırılması; eşitlik kuralı; eksik, fazla ve geçersiz atama; `u128` sınırları.
- Kapalı formdaki stres testleri: 100k her koşuda, 1M `--ignored` ile.

**Üretim paritesi** (`cargo test --bin veylog accuracy_parity`, 4 test).

- 14 kontrollü senaryo, karışık seviyeli bir log ve legacy mesajlar üzerinde kayıt başına final küme, final desenler ve maskeli mesaj numaraları gerçek parser ve store ile birebir aynı.
- Tek seviyeli ve istisnasız loglarda rapor satırları kümelere eşit.
- İki senaryoda ikinci tur kayıtları yeniden grupluyor: ilk turda 101 küme, ikinci turda 1. Store da aynı şekilde grupluyor.
- Spec'teki uçtan uca türler de eklendi: Laravel bağlam JSON'u, çok satırlı kayıt, istisna (farklı istisna sınıfları bir kümeyi birden çok rapor satırına bölüyor, kümeyi bölmüyor) ve Monolog JSON.

**Determinizm.**

- Smoke ve full profilleri her koşuda payload'u sıfırdan iki kez üretip byte düzeyinde karşılaştırıyor.
- Seed 42 permütasyonu bağımsız bir Python uygulamasıyla sabitlendi.
- splitmix64 referans değerleri ve SHA-256 FIPS vektörleri test ediliyor.

**Baseline.**

- Smoke ve full karşılaştırmasının sonucu `IDENTICAL`.
- Elle değiştirilmiş bir baseline `payload_sha256` kontrolünde hata veriyor (denendi, sonra geri alındı).
- Kimlik uyuşmazlığı `INCOMPARABLE`, gerileme ise `REGRESSION` veriyor ve rapor durumunu `FAIL` yapıyor (birim testlerle doğrulandı).

**Bağımsız kod incelemesi (yapay zekâ ajanı, insan incelemesi değil).** Metrik formülleri, legacy eşitlik kuralı, adaptör–store eşdeğerliği, etiket sızıntısı ve determinizm alanlarında hata bulunmadı. Bulunan açıkların ele alınışı:

- Düzeltilenler:
  - case kayıt dizisinde metin olmayan öğelerin sessizce atılması;
  - case etiketleri ve bilinmeyen alanların doğrulanmaması;
  - grup içi `family` tutarlılığı;
  - mesajda boşluk, kontrol karakteri ve 64 KiB sınırı;
  - full ve baseline profillerinin aynı çıktı dizinine yazması;
  - baseline bütünlük ve inceleme durumu kontrolü;
  - iki yönlü karşılaştırma;
  - false merge girdilerinde etiket ve grup başına sayılar;
  - Markdown'da grup kimliğinin kaçışlanması;
  - Windows sürücü-göreli dosya adı;
  - gerilemede `FAIL` durumu;
  - eksik uçtan uca parite senaryoları.
- Belgelenip bırakılanlar:
  - Yinelenen JSON anahtarları fark edilmiyor (serde_json son değeri tutuyor; yeni bağımlılık eklemeden çözümü yok).
  - 48 v1 mesajı ` {...}` ile bitiyor. Laravel metin logunda bu kısım bağlam olarak ayrılır; laboratuvar ise mesajı olduğu gibi, Monolog JSON'daki gibi ölçüyor. Bu sınırlama rapora ve dokümana yazıldı.

## 8. Komutlar ve sonuçlar (son durum, WSL)

| Komut | Çıkış | Sonuç |
|---|---|---|
| `cargo fmt --check` | 0 | PASS |
| `cargo clippy --all-targets -- -D warnings` | 0 | PASS |
| `cargo test --no-fail-fast` | 0 | PASS: binary 397, accuracy 57, accuracy_lab 93 (+4 ignored), cli 54 |
| `cargo +1.88 test --locked` | 0 | PASS (aynı sayılar) |
| `cargo +1.88 clippy …` | — | NOT_RUN: 1.88'de clippy kurulu değil; CI de çalıştırmıyor |
| `cargo test --test accuracy -- --nocapture` | 0 | PASS, tarihsel değerler |
| `cargo test --test accuracy_lab full_profile -- --ignored --exact --nocapture` | 0 | PASS, 16 koşu, baseline `IDENTICAL` |
| `cargo test --test accuracy_lab baseline_candidate -- --ignored --exact --nocapture` | 0 | PASS, aday yazıldı ve `baseline.json`'a kopyalandı |
| `cargo test --test accuracy_lab stress_1m -- --ignored` | 0 | PASS |
| `cargo test --release --test accuracy_lab stress_profile -- --ignored --exact --nocapture` | 0 | PASS |
| `cargo test --bin veylog accuracy_parity` | 0 | PASS (4 test) |
| GitHub CI: Biçim ve Clippy | 0 | PASS (24 sn) |
| GitHub CI: En düşük Rust sürümü (1.88) | 0 | PASS (1 dk 5 sn) |
| GitHub CI: Testler (ubuntu-latest) | 0 | PASS (43 sn) |
| GitHub CI: Testler (macos-latest) | 0 | PASS (49 sn) |
| GitHub CI: Testler (windows-latest) | 0 | PASS (1 dk 38 sn) |

CI satırları PR #2'nin [48972331438](https://github.com/Veysel440/veylog/actions/runs/48972331438) numaralı çalıştırmasından (commit `66ebfd0`). CI `cargo test --locked --no-fail-fast` çalıştırır; `#[ignore]`'lu full, baseline ve stres profilleri CI'da çalışmaz.

## 9. Performans

Skorlayıcının süreleri (release, WSL, 3 koşunun en iyisi):

| Atama sayısı | Süre |
|---|---|
| 10k | 0.57 ms |
| 100k | 6.64 ms |
| 1M | 94.8 ms |

100k/10k oranı 11.6, yani doğrusal davranış. Bunlar bilgi amaçlı değerler, CI kapısı değil.

Smoke profili debug derlemede yaklaşık 40 ms, full profili yaklaşık 120 ms sürüyor.

Üretim kodu değişmediği için Criterion benchmark'ları ve tepe RSS ölçümü `NOT_RUN`. Spec, üretim değişmediğinde paritenin yeterli olduğunu söylüyor.

## 10. DoD, riskler ve açık işler

| DoD maddesi | Durum |
|---|---|
| AL-01..07 tamamlandı veya blocker raporlandı | Teknik olarak tamam; blocker yok |
| Legacy fixture ve assertion'lar değişmedi | PASS (hash'ler aynı) |
| Veri seti kapsamı, manifest, doğrulayıcı, review durumu | PASS; etiketler REVIEW_PENDING |
| Skorlayıcı: oracle, uç durumlar, stres | PASS |
| Gerçek mask+Drain, second pass, üretim paritesi | PASS |
| Smoke ve full koşuldu, deterministiklik kanıtlandı | PASS |
| JSON/Markdown, baseline hash, sessiz güncelleme yok | PASS; baseline REVIEW_PENDING |
| Runtime, çıktı sözleşmesi ve bağımlılıklar korundu | PASS |
| fmt, clippy, test, MSRV | PASS (WSL ve CI: ubuntu, macOS, Windows, MSRV 1.88) |
| Dokümandaki komutlar çalışıyor | PASS (§8) |
| İnsan incelemesi bekleniyorsa REVIEW_PENDING | Evet |

**Açık işler.** Faz 02'den önce yapılmalı:

1. Veri seti etiketlerinin ve `baseline.json`'un insan tarafından incelenmesi ve kabulü.
2. §4'teki politika kararlarının netleştirilmesi.
3. ~~Dalın push edilip CI'da üç platformda koşulması~~: yapıldı, bütün kontroller geçti (PR #2).

**Faz 02 için öneri.** Ölçümler bağlama duyarlı maskelemenin (semantik kodların korunması) ve semantik kelime birleşmelerinin en büyük kayıp kaynakları olduğunu gösteriyor. Faz 02 ancak yukarıdaki inceleme ve kabulden sonra başlamalı. Ayrıca ikinci turu ve sıra duyarlılığını ölçen, 100'den fazla değer içeren bir veri ailesinin v2'ye eklenmesi önerilir.

**Riskler.**

- Etiketlerin yapay zekâ kaynaklı olması: incelemeyle azaltılır.
- evaluation setinin açık olması: development'la ilişkili sonuçlar verir; genellenebilirlik iddiası için bağımsız bir set gerekir.
- v1'in sıra duyarlılığını ölçmemesi.
- Baseline'ın kendi koşusunda üretilmiş olması: ayrı bir komutla üretildi, REVIEW_PENDING olarak işaretli, inceleme gerekiyor.
