# Faz 01 — Accuracy Lab: nihai teknik doğrulama ve kapanış raporu

Tarih: 2026-12-12 · Dal: `feat/accuracy-lab` · Denetlenen HEAD: `7a51a60` · Başlangıç: `971cae00a615b6db077faada8df131e43f786bbd` (`origin/main`) · PR: [Veysel440/veylog#2](https://github.com/Veysel440/veylog/pull/2)

Bu rapor, faz sonunda yapılan bağımsız denetimin çıktısıdır. Bütün komutlar denetim sırasında yeniden çalıştırıldı. Önceki teslim raporundaki sayılar kabul edilmedi, yeniden ölçüldü.

## 1. Yönetici özeti

**Nihai teknik durum: `REVIEW_PENDING`** (§18).

- Şartnamedeki 13 bileşenin hepsi depoda mevcut ve her biri kendi testleriyle çalışır durumda gösterildi (§4, §6, §13).
- Denetim sırasında çalıştırılan 17 komutun hepsi 0 ile çıktı. GitHub CI'da son commit için 5 kontrolün 5'i geçti.
- Üretim davranışı değişmedi. Faz öncesi kaynak ağacı (`971cae0`) ile güncel HEAD aynı v1 veri setinde ölçüldü. İkisi byte düzeyinde aynı rapor verdi: `payload_sha256 86773e21…`.
- Tarihsel v0.3.0 değerleri birebir yeniden üretildi: F1 0.8703, şablon 48/65.
- Kritik teknik blocker bulunmadı. Bağımsız denetim 2 orta ve 4 düşük önemde kusur buldu (§15). En önemlisi, `baseline.json` yoksa regresyon kapısının sessizce atlanması, denetimden sonra düzeltildi (§15 kusur 1).

Faz **tamamlandı sayılmaz**, çünkü iki iş insan kararı bekliyor:

1. v1 veri setinin etiketleri yapay zekâ yardımıyla yazıldı ve hiçbir insan tarafından incelenmedi (`review_status: REVIEW_PENDING`).
2. `tests/data/accuracy_lab/v1/baseline.json` dosyası da aynı nedenle `review: REVIEW_PENDING` durumunda.

Faz 02'ye geçilmedi. Bu raporda Faz 02 için yalnızca bir vaka listesi var (§17).

## 2. Başlangıç ve güncel proje durumu

| Öğe | Başlangıç (`971cae0`) | Güncel (`7a51a60`) |
|---|---|---|
| Çalışma ağacı | temiz | temiz (`git status --short` boş) |
| Dal | `main` | `feat/accuracy-lab`, `origin`'e push edildi, PR #2 açık |
| Faz 01 commit'leri | — | 6 commit: `a3ee861`, `e0c4140`, `d878018`, `30e170b`, `66ebfd0`, `7a51a60` |
| `cargo test` | 393 + 57 + 54 | 397 + 57 + 93 (+4 ignored) + 54 |
| Runtime bağımlılığı | `regex` | `regex` (değişmedi) |
| Tarihsel accuracy | F1 0.8703, şablon 48/65 | F1 0.8703, şablon 48/65 |

Ölçüm ortamı:

- WSL2 Ubuntu, Linux 6.18.58.1-microsoft-standard-WSL2 x86_64.
- `rustc 1.99.1 (58cf8f9c3 2026-10-13)`; MSRV için `rustc 1.88.0 (6b00bc388 2025-06-23)`.
- Windows'ta yerel derleme bu makinede yapılamadı: x86_64-pc-windows-gnu araç zinciri, dlltool/LTO eklentisi ve yoldaki `İ` nedeniyle hata verdi. Windows ve macOS yalnız CI'da doğrulandı.

## 3. Eklenen ve değiştirilen dosyalar

`git diff --stat 971cae0..HEAD`: 24 dosya, 8 742 ekleme, 0 silme. Var olan dosyalardan yalnızca üçü değişti, üçünde de yalnızca ekleme yapıldı.

| Dosya | Tür | Gerekçe |
|---|---|---|
| `src/main.rs` | değişti (+2) | `#[cfg(test)] mod accuracy_parity;` — release derlemesinde yok |
| `CHANGELOG.md` | değişti (+8) | Unreleased / Added girdisi |
| `docs/benchmarks.md` | değişti (+8) | Laboratuvar bağlantısı ve komutu |
| `src/accuracy_parity.rs` | yeni | Üretim paritesi testleri (yalnız test derlemesi) |
| `tests/accuracy_lab.rs` | yeni | Giriş noktası; legacy, smoke, full, baseline adayı ve stress profilleri |
| `tests/support/accuracy_lab/{mod,sha256,metrics,ordering,adapter,dataset,runner,report,comparison}.rs` | yeni | §4'teki bileşenler |
| `tests/data/accuracy_lab/v1/{development.jsonl,evaluation.jsonl,cases.json,manifest.json,README.md,baseline.json}` | yeni | Veri seti, etiketleme politikası, baseline |
| `scripts/accuracy-lab/generate_dataset_v1.py` | yeni | Deterministik veri üretici |
| `docs/accuracy-lab.md` | yeni | Kullanım ve bakım belgesi |
| `docs/accuracy-lab-phase-01-report.md` | yeni | Bu rapor |
| `docs/plans/VEYLOG-FAZ-01-ACCURACY-LAB.md` | yeni | Faz şartnamesi (kullanıcının dosyası) |

Değişmeyenler kanıtla:

- `git diff 971cae0..HEAD -- Cargo.toml Cargo.lock`: boş.
- `git diff 971cae0..HEAD -- src/mask.rs src/drain`: boş.
- `tests/data/accuracy.txt` SHA-256 `6f2b47c1…7767` ve `tests/accuracy.rs` SHA-256 `9d1b8c9c…3788`: başlangıçla aynı.

## 4. AL-01–AL-07 gereksinim karşılaştırması

| ID | Gereksinim | Durum | Kanıt | Eksik / sınırlama |
|---|---|---|---|---|
| AL-01 | Mevcut test ve referansları koruma, HEAD envanteri | **Uygulandı** | Legacy hash'ler aynı; `legacy_profile_matches_the_historical_test` geçiyor; faz öncesi ağaçta ölçüm (§7) | — |
| AL-02 | Etiketli, sürümlü, izlenebilir veri seti ve politika | **Kısmen** | 583 kayıt, 149 grup, 93 case; manifest hash'leri; fail-closed doğrulayıcı (6 test); `.gitattributes` `eol=lf`, `git ls-files --eol` hepsi `i/lf w/lf` | İnsan incelemesi yok (REVIEW_PENDING). Yinelenen JSON anahtarları fark edilmiyor (§15). |
| AL-03 | Hızlı ve matematiksel olarak doğrulanmış ölçüm motoru | **Uygulandı** | O(N) contingency, `u128` + checked; O(N²) oracle ile 200 rastgele bölmede eşit; 100k/1M stres (§6, §12) | — |
| AL-04 | Gerçek mask/Drain'e dayalı adaptör ve üretim paritesi | **Uygulandı, sınırlamayla** | `#[path]` ile gerçek `src/mask.rs` ve `src/drain`; 4 parite testi, 14 senaryo, 2'si ikinci turlu | 48 v1 mesajı ` {...}` ile bitiyor; Laravel metin logu bunu bağlam olarak ayırır, laboratuvar ayırmaz (§15) |
| AL-05 | Deterministik çoklu sıra deneyleri ve hata analizi | **Kısmen** | 8 sıra, sıra hash'leri, iki süreçte aynı payload; hata kategorileri | v1 veri setinde ikinci tur hiç tetiklenmiyor; sıra duyarlılığı v1'de ölçülemiyor (§9) |
| AL-06 | JSON/Markdown rapor, baseline karşılaştırması, regresyon kapısı | **Uygulandı** | Smoke ve full `IDENTICAL`; `payload_sha256` kurcalama testi; `REGRESSION` ⇒ `FAIL` birim testi; eksik baseline'da smoke/full çıkış 101 | Baseline insan onayı bekliyor. Eksik baseline açığı denetimde bulunup düzeltildi (§15 kusur 1) |
| AL-07 | Offline CI smoke, tekrarlanabilir komutlar, belge | **Uygulandı** | CI kayıtlarında `smoke_profile ... ok` 4 işte; `docs/accuracy-lab.md` komutları bu denetimde çalıştı | Full, baseline ve stress profilleri CI'da koşmuyor (`#[ignore]`), tasarım gereği |

Uygulanmamış bir gereksinim yok. İki gereksinim "kısmen": AL-02 insan incelemesi, AL-05 veri kapsamı nedeniyle.

## 5. Veri seti istatistikleri

| | development | evaluation |
|---|---|---|
| Kayıt | 313 | 270 |
| Grup | 78 | 71 |
| Sık / orta / nadir / tekil grup | 11 / 29 / 24 / 14 | 10 / 24 / 24 / 13 |
| must-link / cannot-link case | 20 / 29 | 16 / 28 |

- Manifest SHA-256: `c247df8fc5e7180709039646511bca6da5e9e8cc6d5476cdded8743c0f0e4fa1`
- development.jsonl SHA-256: `47d7bc4852bcbe46b29045ff0baa5c2d02cedcf05b7d08c1c70bb837526f24bd`
- evaluation.jsonl SHA-256: `d961d408085b4b852a62fb0db14c17db5237bea1fdfd60fbd73cc9d2cb120a3c`
- Veri tamamen sentetik: IP'ler belgeleme aralıklarında, alan adları `*.test`, kişiler kurgusal.
- evaluation seti depoda açık. Bu yüzden kör test değildir; README bunu "fixed evaluation" olarak yazıyor.

**İnsan incelemesi gerekiyor.** Etiketler yapay zekâ yardımıyla politikadan yazıldı. Ayrıca bir yapay zekâ ajanı tarafından denetlendi; bu bir insan incelemesi değildir. İnsan kararı bekleyen politika soruları:

- Veritabanı mesajlarındaki tablo ve kolon adları: `dev.db.sqlstate-23000-1452-order-items` ve `dev.db.sqlstate-23505-pgsql-unique` adları sabit tutuyor, politika değişken diyor.
- Politikanın 4. kuralı (anlam değiştiren kelimeler) açık uçlu.
- Tek token'lık JSON içindeki olay adları (`dev.json.webhook-payload`) birleşik, JSON dışındaki created/deleted ayrı.

## 6. Matematiksel doğrulama sonuçları

| Kontrol | Komut / test | Sonuç |
|---|---|---|
| Spec örneği (TP 1, FP 2, FN 1, P 1/3, R 1/2, F1 0.4) | `metrics::` testleri | PASS |
| Contingency = O(N²) oracle, 200 rastgele bölme | `contingency_counts_equal_the_pairwise_oracle` | PASS, çıkış 0 |
| Uç durumlar: mükemmel, tek küme, tamamen bölünmüş, tekil kayıt, boş set reddi, eksik/fazla/geçersiz atama, `u128` sınırları | `metrics::` | PASS |
| Tanımsız oranlar `null`, 0 değil | `metrics::` + rapor şeması | PASS |
| Kapalı formda stres 100k, 1M | `stress_` testleri (`--include-ignored`) | 3 test PASS |
| SHA-256: FIPS vektörleri ve blok sınırları | `sha256::` | PASS |
| Seed 42 permütasyonu bağımsız Python hesabıyla eşit | `ordering::` | PASS |

Bu denetimde ayrıca rapordaki her oranın pay ve paydası, TP/FP/FN'den elle yeniden hesaplandı:

- development: P = 711/(711+288) = 711/999; R = 711/711; F1 = 1422/(1422+288+0) = 1422/1710.
- evaluation: P = 581/(581+502) = 581/1083; R = 581/(581+7) = 581/588; F1 = 1162/1671.

Rapordaki değerlerle aynı.

## 7. Legacy before/after karşılaştırması

Üç ölçüm birbirinden ayrı tutuldu:

| Metrik | A. Tarihsel v0.3.0 (belgelenmiş) | B. Faz 01 öncesi HEAD (`971cae0`) | C. Faz 01 sonrası HEAD (`7a51a60`) |
|---|---|---|---|
| Mesaj / grup / küme | 182 / 65 / 70 | 182 / 65 / 70 | 182 / 65 / 70 |
| Precision | 0.8994 | 0.8994 | 0.8994 |
| Recall | 0.8429 | 0.8429 | 0.8429 |
| F1 | 0.8703 | 0.8703 | 0.8703 |
| Yanlış birleşme / bölünme | 3 / 2 | 3 / 2 | 3 / 2 |
| Legacy şablon | 48 / 65 | 48 / 65 | 48 / 65 |

- A: depoda yayımlanmış değerler, yeniden çalıştırılmadı.
- B: faz başında `cargo test --test accuracy` ile ölçüldü. Bu denetimde de `971cae0` ağacı ayrı bir dizine çıkarıldı ve tarihsel test orada yeniden geçti (57 test).
- C: bu denetimde `cargo test --test accuracy -- --nocapture`, çıkış 0.

v1 veri seti için de B ve C karşılaştırıldı. `971cae0` kaynak ağacına yalnızca laboratuvar test dosyaları kopyalandı ve full profil orada çalıştırıldı:

- Sonuç: baseline'a göre `IDENTICAL`.
- `payload_sha256`: B'de `86773e21d1de5ad1ace7a0e672814d0e3f96630d4bafdc01f8a826280b117fe0`, C'de aynı.

Faz 01, mask ve Drain davranışını değiştirmedi. Bu iddia artık kod diff'ine ek olarak ölçümle de kanıtlı.

## 8. Yeni doğruluk baseline sonuçları (v1, REVIEW_PENDING)

Bunlar yeni ve farklı bir veri setinin ilk ölçümüdür. Legacy F1 (0.8703) ile v1 F1 (0.8316 / 0.6954) farklı veri setlerinden geldiği için birbirine göre iyileşme ya da gerileme olarak yorumlanmamalıdır.

| Metrik | development | evaluation |
|---|---|---|
| Küme | 66 | 54 |
| TP / FP / FN | 711 / 288 / 0 | 581 / 502 / 7 |
| Precision | 711/999 = 0.7117 | 581/1083 = 0.5365 |
| Recall | 711/711 = 1.0000 | 581/588 = 0.9881 |
| F1 | 1422/1710 = 0.8316 | 1162/1671 = 0.6954 |
| False merge sayısı (küme) | 9 | 12 |
| False split sayısı (grup) | 0 | 1 |
| Exact group accuracy | 57/78 = 0.7308 | 40/71 = 0.5634 |
| Kayıt gruplama | 221/313 = 0.7061 | 118/270 = 0.4370 |
| Strict template accuracy | 37/78 = 0.4744 | 29/71 = 0.4085 |
| Legacy template accuracy | 37/78 = 0.4744 | 29/71 = 0.4085 |
| Critical must-link | 20/20 = 1.0000 | 15/16 = 0.9375 |
| Critical cannot-link | 19/29 = 0.6552 | 12/28 = 0.4286 |
| Rare group accuracy | 19/24 = 0.7917 | 15/24 = 0.6250 |
| Singleton accuracy | 10/14 = 0.7143 | 11/13 = 0.8462 |

Baseline dosyası: `tests/data/accuracy_lab/v1/baseline.json`, `review: REVIEW_PENDING`. Smoke ve full profiller bu dosyaya göre `IDENTICAL`.

## 9. Sekiz sıralama deneyinin sonuçları

| Sıra | development sıra SHA-256 (ilk 12) | evaluation sıra SHA-256 (ilk 12) |
|---|---|---|
| canonical | `58f9ca094d11` | `84c3021780b8` |
| reverse | `ca914bc19fa6` | `60df91a29902` |
| interleave | `5132bccc721d` | `71cff0a26440` |
| shuffle-42 | `f181354bf693` | `401dada51035` |
| shuffle-1337 | `ea6c26aa9d20` | `509d323f0640` |
| shuffle-2026 | `7f0d54c90d6c` | `08b80de8c23e` |
| shuffle-314159 | `995184e30561` | `a6bf86cb1d35` |
| shuffle-8675309 | `ef838e27b1b8` | `02995dff6fb9` |

Her split'te 8 sıranın 8'i, sıra hash'i dışındaki bütün alanlarda aynı sonucu verdi. `uniq -c` ile her split için tek satır kaldı. Bu yüzden minimum, medyan ve maksimum aynı:

| Metrik | development min / medyan / maks | evaluation min / medyan / maks |
|---|---|---|
| Precision | 0.7117 / 0.7117 / 0.7117 | 0.5365 / 0.5365 / 0.5365 |
| Recall | 1.0000 / 1.0000 / 1.0000 | 0.9881 / 0.9881 / 0.9881 |
| F1 | 0.8316 / 0.8316 / 0.8316 | 0.6954 / 0.6954 / 0.6954 |
| Küme | 66 / 66 / 66 | 54 / 54 / 54 |
| False merge / split | 9 / 0 (sabit) | 12 / 1 (sabit) |
| Exact / strict / legacy | sabit, §8 | sabit, §8 |
| must-link / cannot-link | sabit, §8 | sabit, §8 |
| Rare / singleton | sabit, §8 | sabit, §8 |

Yayılım her metrikte 0, tanımsız metrik yok. Rapordaki `order_sensitive` listeleri (case, birleşen çift, bölünen grup) boş.

Bu sonuç bir eksikliği gösteriyor, Drain'in sıraya duyarsız olduğunu kanıtlamıyor. v1'de hiçbir yaprak konumu 100 farklı değeri (`max_children`) aşmıyor, bu yüzden ikinci tur hiç çalışmıyor. Sıra duyarlılığı parite testlerinde gösterildi (ilk turda 101 küme, ikinci turda 1), ama v1 veri seti bunu ölçmüyor.

## 10. False merge ve false split vakaları

**development, 9 yanlış birleşme:**

- 8 `semantic_merge`: login succeeded/failed, oturum açıldı/kapatıldı, ödeme alındı/reddedildi, checkout pending/cancelled, token issued/revoked, payment intent durumları, disk read-only/unreachable, validation kuralları.
- 1 `mask_collision`: HTTP 404/500/503 durum kodları `<NUM>` olarak maskeleniyor ve metinler aynılaşıyor.

**evaluation, 12 yanlış birleşme:**

- 8 `semantic_merge`.
- 2 `mask_collision`: erişim logu durum kodları; SQLSTATE ve sürücü kodları.
- 2 `unknown`: HTTP client durum kodu + JSON gövdesi; retry mesajında SQLSTATE farkı.

**evaluation, 1 yanlış bölünme:** `eval.json.order-created`. Fazladan anahtarı olan JSON gövdesi ayrı kümeye düşüyor. Bu yüzden must-link `ml-032` başarısız.

**Strict şablon kaçırmaları:**

| Kategori | development | evaluation | Anlamı |
|---|---|---|---|
| `mask_collision` | 19 | 17 | Semantik kod (HTTP, SQLSTATE, sürücü, cURL, SMTP) `<NUM>` olmuş |
| `semantic_merge` | 18 | 17 | Etiketteki anlamlı kelime `<*>` olmuş |
| `variable_under_generalization` | 3 | 2 | Etiket `<*>` beklerken desen sabit bir değer tutuyor |
| `unknown` | 1 | 6 | Kanıta dayalı kategori atanamadı |
| **Toplam** | **41** | **42** | |

Kategori yalnızca kanıt olduğunda atanır. `mask_collision` için maskeli metinlerin aynı olması, `semantic_merge` için etiket şablonlarının yalnız sabit kelimelerde farklı olması ve desenin tam o konumlarda `<*>` içermesi gerekir.

## 11. Kritik semantik hata örnekleri

Başarısız case'ler, canonical sıradan (bütün sıralarda aynı):

| Case | Tür | Kayıtlar | Gold gruplar | Kök neden |
|---|---|---|---|---|
| cl-001, cl-002, cl-003 | cannot | dev-http-001/011, 011/016, 002/018 | request-status 404 / 500 / 503 | Durum kodu `<NUM>` |
| cl-013 | cannot | dev-auth-001 / 011 | login-succeeded / login-failed | Anlamlı kelime `<*>` |
| cl-021 | cannot | dev-json-007 / 012 | validation-required / unique | JSON içindeki değer `<*>` |
| cl-022 | cannot | dev-unicode-001 / 009 | oturum açıldı / kapatıldı | Anlamlı kelime `<*>` |
| cl-023 | cannot | dev-unicode-013 / 018 | ödeme alındı / reddedildi | Anlamlı kelime `<*>` |
| cl-025 | cannot | dev-long-001 / 006 | checkout pending / cancelled | Uzun ortak önek + kelime |
| cl-027 | cannot | dev-payment-001 / 009 | intent succeeded / failed | Anlamlı kelime `<*>` |
| cl-028 | cannot | dev-storage-005 / 006 | disk read-only / unreachable | Anlamlı kelime `<*>` |
| cl-030, cl-031 | cannot | eval-http-001/010, 010/015 | client-status 404 / 500 / 503 | Durum kodu `<NUM>` |
| cl-032, cl-033 | cannot | eval-http-018/028, 028/032 | access-get 200 / 404 / 500 | Erişim logu yapısı `<*>` |
| cl-034 | cannot | eval-database-001 / 009 | retry 40001-1213 / HY000-1205 | SQLSTATE `<NUM>` ile `HY000` birleşiyor |
| cl-036, cl-037, cl-038 | cannot | eval-database-015/021, 017/024, 024/025 | import-row 1062 / 1452 / 1048 / 22001-1406 | SQLSTATE ve sürücü kodu `<NUM>` |
| cl-046 | cannot | eval-auth-020 / 024 | two-factor passed / failed | Anlamlı kelime `<*>` |
| cl-047 | cannot | eval-auth-027 / 031 | giriş başarılı / başarısız | Anlamlı kelime `<*>` |
| cl-048 | cannot | eval-queue-001 / 010 | media-timeout / default-timeout | Kuyruk adı `<*>` |
| cl-049 | cannot | eval-queue-001 / 012 | media timeout / model-not-found | İstisna sınıfı aynı biçimde, `<*>` |
| cl-052 | cannot | eval-api-001 / 010 | partner latency / timeout | Anlamlı kelime `<*>` |
| cl-054 | cannot | eval-unicode-001 / 008 | ödeme başarılı / başarısız | Anlamlı kelime `<*>` |
| cl-056 | cannot | eval-long-001 / 006 | report accepted / refused | Uzun ortak önek + kelime |
| cl-057 | cannot | eval-ids-001 / 009 | session started / ended | Anlamlı kelime `<*>` |
| ml-032 | must | eval-json-001 / 005 | order-created / order-created | Farklı anahtar sayılı JSON ayrı kümede |

Toplam: development'ta 10 cannot-link, evaluation'da 16 cannot-link ve 1 must-link başarısız.

## 12. Performance ve stress test sonuçları

Skorlayıcının süreleri (release, WSL, 3 koşunun en iyisi), bu denetimde yeniden ölçüldü:

| Atama | Süre (bu denetim) | Süre (faz teslimi) |
|---|---|---|
| 10 000 | 0.610 ms | 0.57 ms |
| 100 000 | 6.059 ms | 6.64 ms |
| 1 000 000 | 104.514 ms | 94.8 ms |

- 100k/10k oranı 9.9 (doğrusal beklenti 10). Bu değerler bilgi amaçlıdır, CI kapısı değildir; koşudan koşuya ±%10 oynuyor.
- Full profil (16 koşu, debug derleme) faz öncesi ağaçta 133 ms sürdü.
- Üretim kodu değişmediği için üretim performansı regresyonu olamaz. Criterion benchmark'ları ve tepe RSS ölçümü bu nedenle `NOT_RUN`.

## 13. Test komutları, exit code ve gerçek sonuçlar

Bu denetimde, WSL'de, HEAD `7a51a60` üzerinde çalıştırıldı:

| # | Komut | Çıkış | Sonuç |
|---|---|---|---|
| 1 | `cargo fmt --check` | 0 | PASS |
| 2 | `cargo clippy --all-targets -- -D warnings` | 0 | PASS, uyarı yok |
| 3 | `cargo test` | 0 | PASS: binary 397, accuracy 57, accuracy_lab 93 (+4 ignored), cli 54 |
| 4 | `cargo test --test accuracy -- --nocapture` | 0 | PASS: 182/65/70, P 0.8994, R 0.8429, F1 0.8703, 3/2, 48/65 |
| 5 | `cargo test --test accuracy_lab smoke_profile -- --nocapture` | 0 | PASS (1 test) |
| 6 | `cargo test --test accuracy_lab full_profile -- --ignored --exact --nocapture` | 0 | PASS (16 koşu, baseline `IDENTICAL`) |
| 7 | `cargo test --test accuracy_lab dataset::` | 0 | PASS (6 doğrulayıcı testi) |
| 8 | `cargo test --test accuracy_lab contingency_counts_equal_the_pairwise_oracle` | 0 | PASS |
| 9 | `cargo test --test accuracy_lab stress_ -- --include-ignored --nocapture` | 0 | PASS (3 test, 1M dahil) |
| 10 | `cargo test --bin veylog accuracy_parity` | 0 | PASS (4 test) |
| 11 | `cargo test --test cli` | 0 | PASS (54 CLI çıktı regresyon testi) |
| 12 | `cargo +1.88 test --locked` | 0 | PASS (aynı sayılar) |
| 13 | `cargo tree --edges normal` | 0 | Yalnız `regex` ve alt bağımlılıkları (aho-corasick, memchr, regex-automata, regex-syntax) |
| 14 | `git diff 971cae0..HEAD -- Cargo.toml Cargo.lock` | 0 | Boş: bağımlılık değişmedi |
| 15 | Full profil iki ayrı süreçte | 0, 0 | Payload SHA-256 ve Markdown SHA-256 iki koşuda aynı |
| 16 | `cargo test --release --test accuracy_lab stress_profile -- --ignored --exact --nocapture` | 0 | PASS (§12) |
| 17 | `971cae0` ağacında full profil ve `cargo test --test accuracy` | 0, 0 | `IDENTICAL`, payload SHA-256 HEAD ile aynı; 57 test geçti |

Kusur 1'in düzeltmesinden sonra (WSL):

| # | Komut | Çıkış | Sonuç |
|---|---|---|---|
| 18 | fmt `--check`, clippy `-D warnings`, `cargo test`, full profil, `cargo +1.88 test --locked` | 0 | PASS, test sayıları değişmedi |
| 19 | `baseline.json` geçici olarak kaldırıldı: smoke ve full | 101, 101 | Beklenen başarısızlık: "baseline.json is missing: the smoke/full profile is gated on it" |
| 20 | `baseline.json` yokken `baseline_candidate`; sonra dosya geri kondu | 0 | Aday üretilebiliyor; geri konan dosyanın hash'i aynı |

Çalıştırılmayanlar:

- `cargo +1.88 clippy`: `NOT_RUN`. 1.88 araç zincirinde clippy kurulu değil; CI de clippy'yi yalnız stable'da çalıştırıyor.
- Yerel Windows ve macOS: `NOT_RUN` (yalnız CI'da çalıştı, §14).
- `baseline_candidate` bu denetimde çalıştırılmadı, çünkü baseline'ı yeniden üretmek denetimin işi değil. Faz teslimindeki son koşusu 0 ile çıkmıştı.

## 14. CI/CD ve MSRV durumu

GitHub Actions, PR #2, son commit `7a51a60`, çalıştırma [48972852049](https://github.com/Veysel440/veylog/actions/runs/48972852049): `completed / success`.

| Kontrol | Sonuç | Süre |
|---|---|---|
| Biçim ve Clippy | PASS | 17 sn |
| En düşük Rust sürümü (1.88) | PASS | 37 sn |
| Testler (ubuntu-latest) | PASS | 37 sn |
| Testler (macos-latest) | PASS | 29 sn |
| Testler (windows-latest) | PASS | 1 dk 3 sn |

- Bir önceki commit `66ebfd0` için çalıştırma [48972331438](https://github.com/Veysel440/veylog/actions/runs/48972331438) da `success`.
- CI kayıtlarında `smoke_profile ... ok` ve `93 passed; 0 failed; 4 ignored` satırları 4 işte görünüyor (3 işletim sistemi + MSRV). Laboratuvarın smoke kapısı CI'da gerçekten koşuyor.
- MSRV 1.88: yerelde `cargo +1.88 test --locked` 0, CI'da da PASS. `as_chunks`, `is_multiple_of` ve let-chain kullanımları 1.88'de derleniyor.
- CI `#[ignore]` profilleri (full, baseline adayı, stress, 1M) çalıştırmıyor. Bunlar elle çalıştırılır.

## 15. Açık problemler ve riskler

Bağımsız denetim, ayrı bir yapay zekâ ajanı tarafından yapıldı; bu bir insan incelemesi değildir. Ajan depoyu değiştirmedi, cargo çalıştırmadı ve yazarın raporuna güvenmeden kod ile veriden doğruladı. Aşağıdaki 1 numaralı kusur bu raporun yazarı tarafından kodda ayrıca doğrulandı.

### 15.1 Kanıtlanmış kusurlar

| # | Önem | Konum | Kusur | Somut senaryo |
|---|---|---|---|---|
| 1 | **Orta — DÜZELTİLDİ** | `tests/accuracy_lab.rs` (`baseline()`, eski `.ok()?`) | Baseline dosyası yoksa ya da okunamıyorsa `baseline()` `None` döner. Karşılaştırma ve regresyon kapısı sessizce atlanır; smoke ve full yine geçer. | `baseline.json` silinir veya yanlış yere taşınır → CI yeşil kalır, hiçbir gerileme yakalanmaz. Dosya varsa kapı çalışıyor: `INCOMPARABLE` ve boş olmayan `regressions` testleri düşürüyor. **Düzeltme:** smoke ve full artık baseline'ı zorunlu tutuyor; okunamayan dosya her profilde hata. Yalnız `baseline_candidate` baseline'sız çalışabiliyor (ilk baseline üretilebilsin diye). Doğrulama §13 komut 18–20. |
| 2 | **Orta (temsil)** | `tests/data/accuracy_lab/v1/*.jsonl`, 48 mesaj | ` {...}` ile biten mesajlar laboratuvarda mesajın parçası olarak kümeleniyor; Laravel metin logu bu kısmı bağlam olarak ayırır. | development'ta 16 kayıt / 4 grup, evaluation'da 32 kayıt / 6 grup. Metin logu yolunda `dev.json.validation-required` ve `-unique` aynı metne ("Validation failed:") düşerdi; `eval.http.client-status-*` yalnız sayıyla ayrılırdı. Bu grupların v1 sayıları metin logları için temsilî değil. Sınırlama `LIMITATIONS`'ta belgeli, ama metriklerde ayrı tutulmuyor. |
| 3 | Düşük | `tests/support/accuracy_lab/comparison.rs` | Kapı yalnız geçen case'in düşmesini, yeni birleşen çifti ve yeni bölünmeyi regresyon sayıyor. F1, strict ve exact düşüşü `CHANGED` olarak geçiyor. Digest anahtarsız: baseline'ı düzenleyen biri hash'i yeniden hesaplayabilir. | Şartnamenin §10'una uygun; tek koruma git incelemesi. Bilinmesi gereken bir tasarım sınırı. |
| 4 | Düşük | `baseline.json` → `environment` | Baseline `commit 971cae0`, `dirty: true` ile kayıtlı: ölçüm commit'lenmemiş çalışma ağacında yapıldı. | Köken bilgisi zayıf. Etkisi sınırlı: §7'de `971cae0` ağacı ve HEAD aynı `payload_sha256` değerini verdi. |
| 5 | Düşük | v1 veri seti | İkinci tur hiç tetiklenmiyor; 16 koşunun hepsinde `second_pass: false`. | Sıra duyarlılığı yalnız parite testleriyle sınanıyor (§9). |
| 6 | Düşük | `comparison.rs` (`runs_by_key`) | Elle düzenlenmiş bir baseline'da aynı (split, order) anahtarı iki kez varsa sessizce tek kayda iniyor. | Normal akışta oluşmaz; yalnız elle düzenleme. |

Kritik veya yüksek önemde kusur bulunmadı.

### 15.2 Risk denetimi özeti

| Risk | Sonuç | Kanıt |
|---|---|---|
| Gold label leakage | Bulunamadı | `runner.rs:136-141` motora yalnız `message` geçiriyor; `adapter::run` her çağrıda yeni `Clusterer`; mask ve Drain'de değişken global durum yok. Etiketin etkisi yalnız `interleave` sırası (şartnamede tanımlı). |
| Yanlış metrik hesabı | Bulunamadı | `metrics.rs:186-197` formülleri; oracle testi; §6'daki elle yeniden hesap |
| Integer overflow | Bulunamadı | `u128` + `checked_*`; `choose2` önce ikiye bölüyor; JSON'da u64'e sığmayan değer string |
| Kayıp / duplicate kayıt | Bulunamadı | `is_permutation`; `runner.rs:143-172` eksik ve çift atamayı reddediyor; `dataset.rs:365-400` ID ve split kuralları |
| Production–adaptör farkı | Orta, kusur 2 | Algoritma `Depo::kayit` / `ikinci_tur` ile aynı (parite testleri); bağlam ayrımı farkı |
| Second pass hatası | Bulunamadı | Parite testinde ikinci tur store ile aynı gruplıyor; v1'de çalışmıyor (kusur 5) |
| Nondeterminizm | Bulunamadı | Çıktıya giden HashMap'ler sıralanıyor; BTreeMap rapor; iki süreçte aynı SHA-256 (§13 komut 15) |
| Baseline poisoning | Düşük, kusur 3 (kusur 1 düzeltildi) | Kurcalanmış payload hash kontrolünde düşüyor; dosyanın yokluğu da artık düşüyor |
| Otomatik baseline güncellemesi | Bulunamadı | `baseline_candidate` `#[ignore]` ve yalnız `target/` altına yazıyor; kaynak ağacına yazan yol yok |
| Etiketlerin algoritmaya göre değiştirilmesi | Kanıt bulunamadı | Veri seti tek commit'te (`e0c4140`) eklendi, sonradan satır değişmedi; üretici betik 5 dosyayı byte düzeyinde aynı üretiyor; etiketlerdeki literal sayılar motorun `<NUM>` yaptığı semantik kodlar — motora uydurulmuş etiketle bağdaşmıyor |
| Performans regresyonu | Yok | Üretim kodu değişmedi (§3, §7) |
| Hassas veri sızıntısı | Bulunamadı | IP'ler belgeleme aralıklarında, alan adları `.test`, secret deseni yok |

### 15.3 Açık problemler

1. Etiketler ve baseline insan incelemesi bekliyor (§5, §18).
2. ~~Kusur 1~~: düzeltildi. Baseline bulunamazsa smoke ve full başarısız oluyor; yalnız laboratuvar test kodu değişti.
3. Kusur 2 için v2'de ` {...}` ile biten mesajlar ya kaldırılmalı ya da ayrı bir "metin logu" profilinde bağlam ayrılarak ölçülmeli.
4. Baseline, inceleme sonrası temiz bir commit'te yeniden üretilmeli (kusur 4).
5. v2'ye ikinci turu tetikleyen veri ailesi eklenmeli (kusur 5).

## 16. Definition of Done kontrol tablosu

| DoD maddesi | Durum | Kanıt |
|---|---|---|
| AL-01..07 tamamlandı veya blocker açıkça raporlandı | Teknik olarak tamam; AL-02 ve AL-05 kısmen | §4 |
| Legacy fixture ve assertion'lar değişmedi | PASS | §3 hash'ler, §7 |
| Veri seti kapsamı, manifest, doğrulayıcı | PASS | §5, komut 7 |
| Etiketler insan tarafından incelendi | **REVIEW_PENDING** | §5 |
| Skorlayıcı: oracle, uç durumlar, stres | PASS | §6, komut 8–9, 16 |
| Gerçek mask+Drain, ikinci tur, üretim paritesi | PASS | komut 10 |
| Smoke ve full koşuldu, determinizm kanıtlandı | PASS | komut 5, 6, 15 |
| JSON/Markdown, baseline hash, sessiz güncelleme yok, eksik baseline kapıyı kapatmıyor | PASS | §15 kusur 1, §13 komut 18–20 |
| Baseline insan tarafından kabul edildi | **REVIEW_PENDING** | `baseline.json` |
| Runtime, CLI çıktısı ve bağımlılıklar korundu | PASS | komut 11, 13, 14 |
| fmt, clippy, test, MSRV | PASS (WSL ve CI) | komut 1–3, 12; §14 |
| Dokümandaki komutlar çalışıyor | PASS | §13 |
| Çalıştırılmayan test başarılı gösterilmedi | Evet | §13 "Çalıştırılmayanlar" |
| Faz 02'ye başlanmadı | Evet | — |

## 17. Faz 02 için önerilen iyileştirmeler

Faz 02 uygulanmadı. Aşağıdaki liste yalnız ölçüm sonuçlarından çıkarıldı ve Faz 02 başlamadan insan incelemesinden geçmeli.

İlk ayrım önemli: listelenen kayıpların bir kısmı maskelemeyle çözülür, bir kısmı çözülmez. Context-Aware Masking yalnız F2-01…F2-06'yı hedefleyebilir. F2-07…F2-09 Drain'in benzerlik kurallarından kaynaklanır ve maskelemeyle düzelmez.

### Context-Aware Masking kapsamındaki vakalar

| ID | Kayıt / case | Mevcut yanlış davranış | Beklenen davranış | Kaynak | Muhtemel teknik neden | Önerilen çözüm | Regresyon riski |
|---|---|---|---|---|---|---|---|
| F2-01 | cl-001/002/003, cl-030/031; gruplar `dev.http.request-status-*`, `eval.http.client-status-*` | `returned status 404` ve `500` → `status <NUM>`, gruplar birleşiyor | Durum kodu korunur: `returned status 404` | `src/mask.rs:89` (`<NUM>` kuralı) | Sayı kuralı bağlamsız; her sayı aynı maskeyi alıyor | `status`, `status code`, `` `NNN `` gibi bağlamlardan sonra gelen 3 haneli HTTP kodunu maskelememe | Orta: süre, port ve sayaç gibi gerçek değişkenler yanlışlıkla korunursa küme sayısı artar; legacy `status-code-*` şablonları ise iyileşir |
| F2-02 | cl-034, cl-036/037/038; gruplar `dev.db.sqlstate-*`, `eval.db.import-row-*`, `eval.db.retry-*`, `eval.db.mysql-*` | `SQLSTATE[23000]` → `SQLSTATE[<NUM>]`, `1062` → `<NUM>`; harfli kodlar (`HY000`, `42S02`) maskelenmiyor, tutarsız | SQLSTATE ve sürücü kodu korunur | `src/mask.rs:89` | Rakamdan oluşan SQLSTATE `<NUM>`'a düşüyor; harfli SQLSTATE düşmüyor | `SQLSTATE[...]` içeriğini ve `SQLSTATE` sonrası `[NNNN]`, `(NNNN)`, `code NNNN`, `violation: NNNN` kalıplarındaki sürücü kodunu koruma | Düşük–orta: sürücü kodları düşük kardinaliteli; satır numarası gibi gerçek değişkenler aynı kalıba girmemeli |
| F2-03 | gruplar `dev.curl.*`, `eval.curl.*` (strict şablon) | `cURL error 28` / `[curl 28]` → `<NUM>` | cURL kodu korunur | `src/mask.rs:89` | Bağlamsız sayı kuralı | `cURL error N` ve `[curl N]` kalıbında kodu koruma | Düşük |
| F2-04 | gruplar `dev.mail.smtp-535/550` | `got code "535"` ve `"535 5.7.8"` → `<NUM>` | SMTP yanıt ve gelişmiş durum kodu korunur | `src/mask.rs:89` | Bağlamsız sayı kuralı | `response code "NNN"`, `got code "NNN"` ve `NNN N.N.N` kalıbını koruma | Düşük |
| F2-05 | cl-032/033; gruplar `eval.http.access-*` | `"GET /api/v1/orders/15 HTTP/1.1" 200 1532 18ms` → `<IP> <*> <*> HTTP/<NUM>" <NUM> <NUM> <*>`; 200/404/500 birleşiyor | Yöntem ve yol şablonu korunur, durum kodu ayrı | `src/mask.rs` (yol kuralı 70–76, `<NUM>` 89) | Tırnaklı istek satırı tek token kalıyor; yol uzantısız olduğu için `<PATH>` almıyor; durum kodu `<NUM>` | Erişim logu biçimini tanıyan bir kural: istek satırındaki yolun sayısal parçalarını maskeleyip yöntemi ve durum kodunu koruma | Yüksek: genel bir kalıp; erişim logu dışındaki mesajlara sıçramamalı |
| F2-06 | ml-032; cl-021; gruplar `eval.json.order-created/deleted`, `dev.json.validation-*` | JSON gövdesi tek token kalıyor; anahtar sayısı değişince ayrı küme (ml-032); `"rule": "required"` ile `"unique"` birleşiyor (cl-021) | JSON değerleri değişken, olay/eylem alanları anlamlı | `src/mask.rs` (JSON kuralı yok), `src/drain` | JSON yapısı maskeden önce ayrıştırılmıyor | JSON değerlerini anahtar bazlı maskeleme; `event`, `action`, `rule` gibi anahtarların değerini koruma politikası | Yüksek: politika kararı gerekiyor (§5'teki JSON sorusu); cl-021 ve ml-032 çelişebilir |

### Maskeleme kapsamı dışında kalan vakalar (Drain / politika)

| ID | Kayıt / case | Mevcut davranış | Beklenen | Kaynak | Neden | Not |
|---|---|---|---|---|---|---|
| F2-07 | cl-013, 022, 023, 025, 027, 028, 046, 047, 052, 054, 056, 057 | succeeded/failed, açıldı/kapatıldı gibi tek kelime farkı `<*>` | Ayrı kümeler | `src/drain/similarity.rs:115` (`passes_threshold`), eşik 0.7 | Uzun mesajda tek kelime farkı eşiği geçiyor | Maskelemeyle çözülmez. Eşik değiştirmek yasak; ayrı bir faz konusu (ör. anlam kelimesi sözlüğü) |
| F2-08 | cl-048, cl-049 | Kuyruk adı (`media`/`default`) ve istisna sınıfı birleşiyor | Kuyruk ve istisna türü ayrı | `src/drain/mod.rs:47–55` (kod biçimli değerler kuralı) | Aynı biçimdeki sınıf adları değişken sayılıyor | Politika kararı gerekiyor (§5); maskeleme değil |
| F2-09 | gruplar `dev.http.method-*-not-allowed`, `dev.queue.failed-emails-model-not-found`, `dev.curl.35-ssl-connect` | Az değerli konumlar sabit kalıyor (`<*>` beklenirken) | Değişken konum `<*>` | `src/drain/mod.rs:56–64` | Az sayıda farklı kelime eşiği geçemiyor; `sso.example.test` gibi URL dışı host adı maskelenmiyor | Host adı maskeleme Faz 02'ye girebilir; diğerleri Drain konusu |

Önerilen ek veri işi: v2'ye ikinci turu ve sıra duyarlılığını tetikleyen, bir konumda 100'den fazla farklı kelime içeren bir aile eklenmeli. Böylece AL-05 v1'deki boşluğu kapanır.

## 18. Nihai teknik durum

**`REVIEW_PENDING`**

- PASS değil: veri seti etiketleri ve baseline insan tarafından incelenmedi. Bu açıkça zorunlu bir adım.
- FAIL değil: hiçbir test başarısız değil ve kanıtlanmış bir gerileme yok.
- BLOCKED değil: teknik bir engel yok; gereken iş insan incelemesi.

Faz 01'in kapanması için:

1. ~~§15 kusur 1 düzeltilir~~: yapıldı.
2. Geliştirici, `tests/data/accuracy_lab/v1/` altındaki etiketleri ve case'leri inceleyip kabul eder ya da düzeltme ister.
3. §5'teki üç politika sorusuna karar verilir.
4. İnceleme sonrası `review_status` ve baseline `review` alanı güncellenir; etiket değişirse veri seti v2 ve yeni baseline üretilir.
5. PR #2 kullanıcı onayıyla birleştirilir.

Bu adımlar tamamlanmadan Faz 02'ye geçilmemeli.
