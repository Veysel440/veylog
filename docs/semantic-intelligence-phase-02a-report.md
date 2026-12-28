# Semantic Intelligence — Paket 02A raporu: Semantic Code Protection

**Tarih:** 12 Aralık 2026 · **Dal:** `feat/semantic-intelligence-engine`
**Nihai durum:** **Deneysel özellik olarak kabul edildi** (kullanıcı, 12 Aralık 2026).
`semantic_codes` varsayılan olarak kapalı kalıyor. Varsayılan motor, CLI çıktısı ve kabul
edilmiş baseline değişmedi. Varsayılana geçiş, §16'daki engeller kalkmadan yapılmayacak.

Bu raporu yapay zeka hazırladı. Ölçümler bu dalın koduyla, aynı makinede (WSL2 Ubuntu,
x86_64) alındı.

## 1. Başlangıç commit'i

- `main` = `20bb5df` (PR #3 birleşmesi). Birleşme sonrası CI başarılı.
- v1 veri seti ve baseline REVIEWED; smoke ve full kapısı PASS.
- Başlangıç ölçümü (baseline, 8 sırada aynı):

  | Bölüm | Precision | Recall | F1 | Başarısız vaka |
  |---|---|---|---|---|
  | dev | 0,7117 | 1,0 | 0,8316 | 10 |
  | eval | 0,5365 | 0,9881 | 0,6954 | 17 |

- Test sayıları:

  | Takım | Sayı |
  |---|---|
  | Birim | 413 |
  | `accuracy` | 57 |
  | `accuracy_lab` | 129 (6 ignored) |
  | `cli` | 56 |

## 2. Problem

Sayı maskelemesi (`mask`) her sayıyı `<NUM>` yapıyor. HTTP durum kodu, SQLSTATE, veritabanı
sürücü kodu ve cURL hata kodu da birer sayı olduğu için siliniyor. Bu yüzden farklı olaylar
aynı metne ve aynı kümeye düşüyor. Kodların hangi aşamada kaybolduğu, üretim adaptörüyle v1
üzerinde gerçek koşularak belirlendi:

| Vaka | Kayıp aşaması | Kanıt |
|---|---|---|
| cl-001, 002, 003 | Maskeleme | `HTTP request to <URL> returned status <NUM>`: 404, 500 ve 503 aynı metin oluyor |
| cl-036, 037, 038 | Maskeleme | `Import row <NUM> rejected: SQLSTATE[<NUM>] code <NUM>`: aynı metin |
| cl-030, 031 | Maskeleme ve Drain genellemesi | JSON gövdesi farklı olduğundan metinler farklı, ama 7 token'ın 1'i farklı (6/7 = 0,86 ≥ 0,7) ve birleşiyorlar |
| cl-034 | Maskeleme ve Drain genellemesi | `SQLSTATE[<NUM>]` ile `SQLSTATE[HY000]` farklı, ama 9 token'ın 1'i farklı (8/9) ve birleşiyorlar |

**Hipotez doğrulaması.** cl-030, cl-031 ve cl-034 için "maske ve genelleme birlikte"
hipotezi doğru çıktı. Kodları maskeden korumak tek başına yetmiyor:

- cl-030/031: kod korunsa bile 7 token'ın 2'si farklı olur; 5/7 = 0,71 ≥ 0,7 ile yine birleşir.
- cl-034: kod korunsa bile 9 token'ın 2'si farklı olur; 7/9 = 0,78 ile yine birleşir.

Bu yüzden Drain'de ayrı bir uyumluluk guard'ı gerekiyor.

## 3. Alternatifler

| Seçenek | Neden seçilmedi |
|---|---|
| Kodu maskede `<HTTP:404>` gibi bir işaretle değiştirmek | Metne işaret eklemek gerekir. Günlükte aynı metni yazan bir satır sahte kod üretebilir (işaret enjeksiyonu). Tarif de dize işaretini istemiyor |
| Yalnızca maskeleme | cl-030, 031 ve 034'ü çözmez (§2) |
| Benzerlik eşiğini yükseltmek | Bütün aileleri etkiler ve must-link vakalarını bozar; kodlarla ilgisi yok |
| 100–599 arasındaki her sayıyı HTTP kodu saymak | `User 404 not found`, `port 500` ve `latency 404ms` için yanlış pozitif üretir |
| Kodu maskeden geçirip Drain'e ayrı bir yan kanalla taşımak | Önbellek ve interning maskelenmiş metin üzerinden çalışıyor. Yan kanal, aynı metne farklı kod bağlayabilirdi |

## 4. Seçilen algoritma

**Algılama (`src/semantic.rs`).** Kodlar yalnızca bağlamlarıyla tanınıyor. Tür tip güvenli bir
`CodeKind` ile tutuluyor: `HttpStatus`, `SqlState`, `DriverCode`, `CurlError`, `SmtpStatus`.
Her kodun bir türü ve metindeki bayt aralığı var.

| Tür | Bağlam | Geçerli değer |
|---|---|---|
| HTTP | `status code N`, `HTTP N`, `HTTP/1.1 N`; HTTP bağlamı olan mesajda (`http`, `request`, `response`, `api`, `endpoint`, `webhook`, `url`) `status N`; `N Not Found` gibi gerekçe ifadeleri | 100–599 |
| SQLSTATE | `SQLSTATE[X]`, `SQLSTATE X`, `ERROR 1045 (X)` | 5 karakter, `0-9A-Z` |
| Sürücü kodu | Yalnızca SQLSTATE'in hemen ardından: `SQLSTATE[X]: Metin: N`, `[N]`, `(N)`, `code N`; ayrıca MySQL `ERROR N (X)` | 1–5 rakam |
| cURL | `cURL error N`, `[curl N]`, `curl_errno N` | 1–99 |
| SMTP | Posta bağlamında (`smtp`, `mailer`, `mail server`): `code N`, `SMTP N`, `SMTP error N`, `N X.Y.Z` (genişletilmiş kod da) | 200–599 |

Diğer kurallar:

- Bir kod kelime sınırında bitmeli ve ondalıkla devam etmemeli: `404.5` kod değil.
- Çakışmada önce yazılan kural kazanır. SMTP kuralları HTTP'den önce; bu yüzden `SMTP status
  500` bir SMTP kodu, `HTTP status 500` bir HTTP kodu.
- Ucuz bir literal ön filtre, anahtar kelimelerin hiçbirini içermeyen mesajlarda desen
  kümesini hiç çalıştırmıyor.
- Kod, eşleşmeden yakalama grubuyla değil, her kuralın sabit biçimine göre kesilerek alınıyor
  (`Take`: son 3 bayt, kapanış parantezinden önceki 5 bayt...). Desenler kodu yine bir grup
  olarak gösteriyor ve bir test her kuralda ikisinin aynı aralığı verdiğini doğruluyor. Bağlam
  regex'leri mesaj başına en çok bir kez çalışıyor (§12, optimizasyon).

**Korumalı maskeleme (`mask::mask_with`).**

- Yapısal kurallar (URL, yol, e-posta, UUID, zaman, IP) önce uygulanıyor. Ardından kodlar, sayı
  kuralının üzerinde çalışacağı ara metinde aranıyor. Böylece URL ve IP içindeki sayılar kod
  olamıyor ve bulunan aralıklar sayı kuralının metniyle birebir örtüşüyor.
- Sayı kuralı, eşleşmesi bir kodun aralığıyla **tam aynı** olan sayıyı bırakıyor; diğerlerini
  her zamanki gibi `<NUM>` yapıyor. Sayılar ve kodlar tek geçişte, tek bir tampona yazılıyor.
- Metne hiçbir şey eklenmiyor. `mask()` = `mask_with(_, false)` ve çıktısı eskisiyle aynı.

**Semantic guard (`src/drain`).**

- Drain, kodları maskelenmiş metinden yeniden buluyor ve her kodu bulunduğu token'ın sırasıyla
  eşliyor. Kod, metinde yazıldığı gibi durduğu için aynı metin her zaman aynı kodları verir.
  Bu sayede önbellek ve interning güvenli.
- Bir mesajın kodları, mesaj kimliği başına bir kez bulunup `Clusterer`'da saklanıyor;
  ikinci tur aynı kimlikleri kullandığı için bu tabloyu devralıyor.
- Kodu olan cluster'ların kodları yan bir tabloda tutuluyor.
- Bir mesaj bir cluster'a yalnızca şu koşullarda katılabiliyor:
  - aynı türden aynı kodlar,
  - aynı token sıralarında,
  - aynı yazımla.
- Guard benzerlikten **önce** çalışıyor ve şu yerlerin hepsinde geçerli:
  - ilk ve ikinci tur,
  - tek token'lık mesajların adayları,
  - dolu yaprağın taşma cluster'ı (her kod kümesine ayrı bir taşma cluster'ı açılıyor).
- Yalnızca bir tarafta kod varsa kayıtlar ayrı tutuluyor. Bu, tarifin istediği açık
  politikadır: belirsiz durumda birleştirmemek.
- Kod token'ları hiçbir zaman wildcard'a dönüşmüyor. Bu, guard'ın sonucu; `join` içindeki
  `debug_assert` ve testlerle de doğrulanıyor.

**Ayar.** `drain::Settings::semantic_codes`. Varsayılanı `false`; komut satırından erişilemiyor.
Depo (`maskeli_no`) ve laboratuvar adaptörü bu ayarla maskeliyor.

## 5. Dosyalar

| Dosya | Değişiklik |
|---|---|
| `src/semantic.rs` | Yeni: algılama ve 5 test |
| `src/mask.rs` | `mask_with`; `mask` bunun kapalı hali; 3 test |
| `src/drain/mod.rs` | `Settings::semantic_codes`, `token_codes`, `compatible`, `open`, guard'lı taşma, kod tabloları, `Clusterer::settings` |
| `src/drain/cluster.rs` | `TokenCodes` türü, `keeps_tokens` |
| `src/drain/semantic_tests.rs` | Yeni: 9 guard testi |
| `src/drain/tests.rs` | İki iç çağrının imzası |
| `src/depo.rs` | `maskeli_no` ayarı izliyor |
| `src/main.rs` | `mod semantic` |
| `src/accuracy_parity.rs` | `assert_text_parity_with` ve deney kipi pariteti testi |
| `tests/support/accuracy_lab/adapter.rs` | Ayara göre maskeleme |
| `tests/support/accuracy_lab/report.rs` | `semantic_codes` yalnızca açıkken payload'a yazılıyor |
| `tests/accuracy_lab.rs` | `lab_payload_with` ve `semantic_codes_experiment` |
| `tests/accuracy.rs`, `benches/drain.rs` | `#[path]` ile `semantic`; benchmark'ta `semantic` grubu ve maskeleme varyantı |
| `benches/support/workloads.rs` | `semantic_codes` ve `json_heavy` iş yükleri |
| `docs/accuracy-lab.md`, `CHANGELOG.md`, `docs/plans/…V2.md`, bu rapor | Belgeler |

`Cargo.toml`, `Cargo.lock`, v1 verisi, tarihsel fixture ve baseline'lar **değişmedi**.

## 6. Matematik

Drain'in benzerliği `equal / n`. Esnek eşik `t·(n − v)/n`; burada `v`, değişken sayılan farklar.
Bir kod farkı her iki tarafta da rakam taşıdığı için `v`'ye eklenir ve eşiği daha da düşürür.
Yani yalnızca kodu koruyunca bile iki mesaj birleşebilir:

- **cl-030** (n = 7, kod ve JSON token'ı farklı): `equal` = 5; 5/7 = 0,71. Rakamlı iki fark
  eşiği 0,7·5/7 = 0,5'e indirir. Mesajlar birleşir.
- **cl-034** (n = 9, `SQLSTATE[...]` ve `(...)` farklı): `equal` = 7; 7/9 = 0,78. Birleşir.

Guard bunu benzerlikten bağımsız bir eşitlik koşuluna çeviriyor. Bir cluster, mesajın
kodlarıyla aynı değilse aday bile sayılmıyor. Böylece kodlar arasındaki ayrım, eşik ne olursa
olsun korunuyor.

## 7. Karmaşıklık

- **Algılama:** mesaj uzunluğunda doğrusal. Ön filtre tek geçişte çalışıyor. Ön filtreden
  geçen mesajlarda desen kümesi bir geçiş daha yapıyor; yalnızca eşleşen kuralların deseni
  aranıyor (yakalama grubu çıkarılmadan). Geri izleme yok.
- **Drain'de tekrar algılama:** ayrı maskeli metin başına bir kez (kimliğe göre saklanıyor).
- **Guard:** aday başına O(k); k, mesajdaki kod sayısı (pratikte 1–3). Kodu olmayan
  cluster'larda karşılaştırma bir boş dilim karşılaştırmasıyla bitiyor.
- **Bellek:** yalnızca kodu olan cluster'lar için yan tablo kaydı; deney kipinde ayrıca mesaj
  kimliği başına bir kod listesi. Varsayılan kipte iki boş `HashMap` ve bir boş `Vec`
  dışında ek bellek yok (§12).

## 8. Önce / sonra

**Maskeleme çıktısı.** Varsayılan kip, sonra deney kipi:

```text
HTTP request to <URL> returned status <NUM>
HTTP request to <URL> returned status 404
HTTP request returned status code <NUM>: {"error":"not_found","id":<NUM>}
HTTP request returned status code 404: {"error":"not_found","id":<NUM>}
Retrying transaction after SQLSTATE[<NUM>] (<NUM>) attempt <NUM> of <NUM>
Retrying transaction after SQLSTATE[40001] (1213) attempt <NUM> of <NUM>
SQLSTATE[<NUM>]: Integrity constraint violation: <NUM> Duplicate entry 'ORD-<NUM>-<NUM>' ...
SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-<NUM>-<NUM>' ...
SQLSTATE[42P01]: Undefined table: <NUM> ERROR: relation "audit_logs" does not exist LINE <NUM>: ...
SQLSTATE[42P01]: Undefined table: 7 ERROR: relation "audit_logs" does not exist LINE <NUM>: ...
cURL error <NUM>: Connection timed out after <NUM> milliseconds (see <URL>) for <URL>
cURL error 28: Connection timed out after <NUM> milliseconds (see <URL>) for <URL>
```

- Maskelenmiş metni değişen kayıtlar:
  - dev: 313 kaydın 75'i. Farklı metin sayısı 160 → 162.
  - eval: probe'un satır satır okuduğu 268 kaydın 68'i. Farklı metin sayısı 127 → 130. Çok
    satırlı 2 kayıt bu sayıma girmedi; laboratuvar ölçümleri bütün kayıtları kapsıyor.
- Kodun dışındaki sayılar her iki kipte de maskeli kalıyor: kullanıcı kimliği, deneme sayısı,
  süre, satır numarası ve SQL değerleri.

**Laboratuvar** (`semantic_codes_experiment`, 16 koşu; 8 sıranın hepsinde aynı değerler):

| Ölçüt | dev önce | dev sonra | eval önce | eval sonra |
|---|---|---|---|---|
| Precision | 0,7117 | **0,7865** | 0,5365 | **0,6268** |
| Recall | 1,0 | 1,0 | 0,9881 | 0,9881 |
| F1 | 0,8316 | **0,8805** | 0,6954 | **0,7670** |
| Cannot-link | 0,6552 | 0,7586 | 0,4286 | 0,6429 |
| Must-link | 1,0 | 1,0 | 0,9375 | 0,9375 |
| Exact groups | 0,7308 | 0,7692 | 0,5634 | 0,6901 |
| Strict template | 0,4744 | **0,6923** | 0,4085 | **0,6620** |
| Rare groups | 0,7917 | 0,8333 | 0,6250 | 0,7083 |
| Singletons | 0,7143 | 0,7143 | 0,8462 | 1,0 |
| Cluster sayısı | 66 | 68 | 54 | 60 |
| Yanlış birleşme | 9 | 8 | 12 | 9 |
| Yanlış bölünme | 0 | 0 | 1 | 1 |
| Başarısız vaka | 10 | 7 | 17 | 11 |

**Cluster atama farkları.** Kaldırılan yanlış birleşmeler grup kümesi düzeyinde; **yeni
yanlış birleşme yok**:

- dev: `request-status-404/500/503`.
- eval:
  - `import-row-22001-1406 / 23000-1048 / 23000-1062 / 23000-1452`
  - `retry-40001-1213 / retry-hy000-1205`
  - `client-status-404/500/503`

Kalan tek yanlış bölünme `eval.json.order-created` (ml-032, ek `coupon` anahtarı); baseline'da
da vardı ve Paket 02B'nin kapsamında.

**Tarihsel set** (182 mesaj; varsayılan kipe karşı deney kipi; yalnızca raporlanıyor,
varsayılan kipteki assert'ler aynı):

| Ölçüt | Varsayılan | Deney kipi |
|---|---|---|
| Precision | 0,8994 | 0,9306 |
| Recall | 0,8429 | 0,8429 |
| F1 | 0,8703 | 0,8846 |
| Legacy şablon | 0,7385 | 0,8923 |
| Cluster | 70 | 71 |
| Yanlış birleşme | 3 | 2 |
| Yanlış bölünme | 2 | 2 |

## 9. Kritik vakalar

Dokuz hedef vakanın dokuzu da 8 sıranın 8'inde geçiyor:

| Vaka | Önce | Sonra (8/8 sıra) |
|---|---|---|
| cl-001 (404 / 500) | Başarısız | Geçti |
| cl-002 (500 / 503, aynı URL) | Başarısız | Geçti |
| cl-003 (404 / 503) | Başarısız | Geçti |
| cl-030 (404 / 500, JSON gövdeli) | Başarısız | Geçti |
| cl-031 (500 / 503, JSON gövdeli) | Başarısız | Geçti |
| cl-034 (40001-1213 / HY000-1205) | Başarısız | Geçti |
| cl-036 (1062 / 1452) | Başarısız | Geçti |
| cl-037 (1062 / 1048) | Başarısız | Geçti |
| cl-038 (23000-1048 / 22001-1406) | Başarısız | Geçti |

Önceden geçen 66 vakanın hiçbiri bozulmadı. Must-link başarısızlığı eklenmedi.

## 10. Başarısız vakalar

Hâlâ başarısız olan 18 vaka hedef dışı ve sonraki paketlere ait:

| Paket | Vakalar |
|---|---|
| 02B | cl-021, cl-032, cl-033, ml-032 |
| 03 | cl-013, cl-022, cl-023, cl-025, cl-027, cl-028, cl-046, cl-047, cl-048, cl-049, cl-052, cl-054, cl-056, cl-057 |

## 11. Gerilemeler

- **Varsayılan motor:**
  - v1 full kapısı PASS / IDENTICAL; second-pass full kapısı IDENTICAL.
  - Tarihsel test aynı. Üretim pariteti testleri geçiyor.
  - CLI: optimizasyondan önce ve sonra 136 çağrıda (7 günlük × 12 seçenek ve 4 bağımsız
    çağrı) `main` ile stdout, stderr ve çıkış kodu birebir aynı.
- **Deney kipi:**
  - Önceden geçen vaka bozulmadı; yeni yanlış bölünme ve yeni yanlış birleşme yok.
  - Recall değişmedi.
  - Depo ile adaptör arasındaki parite deney kipinde de korunuyor
    (`semantic_codes_match_the_store`).

## 12. Performans

Tüm ölçümler release build ile, aynı makinede alındı.

**Varsayılan kip, `main`'e karşı.** Önce criterion'un `--baseline main` karşılaştırması
denendi: `main` önceden ölçülüp kaydediliyor, dal sonra ölçülüyor. Aynı kod için bu yöntem üç
denemede tutarsız sonuç verdi. Bir denemede her şey "değişmedi" çıktı; birinde
`mask/realistic` +44%, `drain/high_cardinality/50000` −41%; birinde de 11 benchmark'ın 9'u
+3…+30% gerilemiş göründü. Bu tutarsızlık makinenin zamanla kaymasından geliyor (WSL2).

Bu yüzden ölçüm, iki derlenmiş benchmark ikilisi **dönüşümlü** çalıştırılarak tekrarlandı: 5
tur, her turda önce `main`, hemen ardından dal. Tablo turların medyanını ve her turun farkını
gösteriyor:

| Benchmark | main | dal | Fark (medyan) | Tur farkları |
|---|---|---|---|---|
| mask/repeated | 4,60 ms | 4,51 ms | −2,0% | −11 +6 −2 −0 +1 |
| mask/high_cardinality | 4,65 ms | 4,50 ms | −3,2% | −9 +5 −10 +1 +0 |
| mask/long_messages | 9,84 ms | 10,11 ms | +2,8% | −6 +7 −0 +4 −1 |
| mask/realistic | 5,23 ms | 5,31 ms | +1,5% | −17 −0 +2 +0 −1 |
| drain/repeated/100000 | 60,4 ms | 59,1 ms | −2,2% | −1 +4 −2 −2 −2 |
| drain/high_cardinality/10000 | 42,8 ms | 41,5 ms | −3,1% | −8 +27 −4 +1 +1 |
| drain/high_cardinality/50000 | 691 ms | 697 ms | +0,9% | (aykırı) +24 −6 −0 +0 |
| drain/long_messages/20000 | 0,285 ms | 0,283 ms | −0,7% | −5 +2 −1 +2 −0 |
| drain/realistic/100000 | 6,96 ms | 6,97 ms | +0,1% | −3 +1 +1 −0 −1 |
| passes/high_cardinality/first_pass | 67,4 ms | 67,5 ms | +0,0% | −4 −2 +0 −1 +1 |
| passes/high_cardinality/second_pass | 68,1 ms | 68,9 ms | +1,2% | −8 −22 +1 −4 +4 |

Notlar:

- Mask ve bazı drain satırlarındaki değer criterion güven aralığının alt sınırı; diğerleri
  medyan. Her satırda main ve dal aynı türden değerle karşılaştırılıyor.
- `drain/high_cardinality/50000`'in ilk turunda `main` ölçümü bozuldu (ortam kesintisi), o yüzden
  aykırı olarak işaretlendi.

Bütün farklar %5 inceleme eşiğinin altında ve iki yöne de dağılıyor. Varsayılan kipte zaman
gerilemesi yok.

**Uçtan uca, varsayılan kip** (release CLI, 15 koşu, medyan; `/usr/bin/time`):

| Günlük | Satır | Süre main | Süre dal | RSS main (KB) | RSS dal (KB) |
|---|---|---|---|---|---|
| repeated | 100.000 | 0,26 s | 0,25 s | 37.260 | 37.304 |
| high_cardinality | 20.000 | 0,21 s | 0,20 s | 31.760 | 31.840 |
| long_messages | 20.000 | 0,13 s | 0,13 s | 5.832 | 5.864 |
| realistic | 282.265 | 0,23 s | 0,23 s | 18.744 | 18.800 |
| realistic × 10 | 2.822.650 | 2,09 s | 2,06 s | 21.172 | 21.196 |
| stack_traces | 220.000 | 0,09 s | 0,09 s | 11.880 | 11.960 |
| malformed | 20.000 | 0,13 s | 0,14 s | 91.532 | 91.656 |

RSS farkı en fazla %0,7.

İlk sürümde kod listesi her cluster'da, ek taşma listesi her ağaç düğümünde bir alandı. Bu
yapıyla high_cardinality'de RSS +%4,4 ölçüldü (31.792 → 33.192 KB). Veriler yan tablolara
taşındıktan sonra fark %0,3'e indi.

**Deney kipi: profil ile optimizasyon.** İlk sürümün deney kipi maliyeti inceleme eşiğinin çok
üstündeydi (criterion; realistic 100k +%57, semantic_codes +%128…147). Kullanıcı varsayılana ya
da 02B'ye geçmeden önce optimizasyon istedi. WSL'de `perf` için yetki yok; profil `valgrind
--tool=callgrind` ile alındı. Ölçüm, regex derlemesi dışarıda kalacak biçimde, ısınmadan sonra
çağrılan bir ölçüm fonksiyonuyla sınırlandı. Komut sayısı deterministik olduğu için bu makinenin
gürültüsünden etkilenmiyor.

Profilin gösterdikleri (ilk sürüm, kodlu mesajlar):

| Kalem | `find` içindeki pay |
|---|---|
| `RegexSet::matches` (hangi kurallar çalışacak) | ~%36 |
| Kural desenlerinin yakalama gruplarıyla aranması | ~%34 |
| Ön filtre | ~%12 |
| `SetMatches` ayırma | ~%5 |

Aşama aşama zamanlamada yakalama gruplarının çıkarılması, yalnızca eşleşme aramanın yaklaşık
iki katı sürdü (kodlu 10k mesajda 5,6 ms'ye karşı 3,1 ms). Ayrıca kodlu mesajlarda sayı değiştirme her sayı için ayrı bir `String` ayırıyordu. Drain de
her önbellek ıskalamasında kodları yeniden arıyordu.

Yapılan değişiklikler; hepsi çıktıyı değiştirmiyor:

1. **Kod eşleşmeden kesiliyor (`Take`).** Yakalama grubu aranmıyor; `find_iter` yetiyor.
2. **Bağlam regex'leri** mesaj başına en çok bir kez çalışıyor.
3. **Sayı değiştirme** tek geçişte, tek tampona yapılıyor (`Cow` sahipliği eskisiyle aynı).
4. **Drain**, kodları mesaj kimliği başına bir kez buluyor; ikinci tur bunları devralıyor.

Eşdeğerlik kanıtı:

- **Tekrar üretilebilir farksal test:** `tests/semantic_equivalence.rs` (ignored) ve
  `scripts/semantic-equivalence/compare.py`. Betik, referans commit'i geçici bir git worktree'ye
  açar, testi iki tarafta da çalıştırır ve çıktıları satır satır karşılaştırır; depoda hiçbir
  şeyi değiştirmez. `--reference 99efa92` (optimizasyondan önceki commit) ile sonuç:
  `identical: 267210 texts`. Kodlu ham metin sayısı 29.972.
  - Karşılaştırmanın farkı gerçekten yakaladığı da denendi: bir kuralın `Take`'i geçici olarak
    bozulunca betik farklı satırları gösterip 1 ile çıktı.
  - Test yalnızca genel API'yi kullanıyor: ham metindeki kodlar, `mask_with(_, true)` çıktısı
    ve `Cow` sahipliği, maskeli metinde yeniden bulunan kodlar (Drain'in gördüğü).
- **İlk, geçici farksal test** (optimizasyon sırasında): 267.210 metin, eski ve yeni `find` ile
  `mask_with` karşılaştırıldı.
  Kaynaklar: bütün benchmark iş yükleri, v1 ve second-pass verisi, tarihsel set ve 200.000
  rastgele birleşim. Rastgele birleşimlerde `statusmtp`, `ſtatus`, `\u{a0}` gibi zorlayıcı
  parçalar da vardı. Ham ve yapısı maskelenmiş metinde kodlar ve aralıklar aynı çıktı; maske
  çıktısı ve `Cow` sahipliği de aynı.
- **Kalıcı test** (`the_part_taken_is_the_capture_group`): 18 kuralın her birinde kesilen
  aralık yakalama grubuyla aynı.
- Deney kipinin aday payload özeti optimizasyondan önce ve sonra aynı: `0b2b1f3f…`.

Denenip **alınmayan** seçenekler (eşdeğerdi ama daha yavaştı):

- Ön filtreyi kaldırmak ya da yerine kümenin `is_match`'ini koymak: fark ölçüm gürültüsü içinde.
- `RegexSet` yerine ön filtrenin bulduğu anahtar kelimelerden kural seçmek ("kelime bitleri").
  Uzun mesajlarda daha iyi (+%23 → +%12), ama kodlu mesajlarda daha kötü (+%55 → +%70). Birden
  çok kural kendi taramasını yaptığı için.

**Sonuç, callgrind komut sayısı** (20k mesaj; maskeleme, kümeleme ve ikinci tur birlikte;
varsayılan kipe göre ek maliyet):

| İş yükü | Önce | Sonra |
|---|---|---|
| realistic | +%35 | **+%27** |
| semantic_codes | +%82 | **+%51** |
| repeated | +%13 | +%13 |
| high_cardinality | +%10 | +%9 |
| long_messages | +%21 | +%21 |
| json_heavy | +%13 | +%13 |

Yalnızca maskeleme (aynı yöntem): realistic +%37 → +%29, semantic_codes +%88 → +%55.

Varsayılan kip bu değişikliklerden etkilenmiyor: bütün hatta komut sayısı HEAD ile aynı
(realistic 191.634.497 → 191.643.884; fark %0,01'den az).

**Duvar saati, criterion** (aynı koşu içinde; bu makinede koşular arası %5–15 gürültü var):

| İş yükü | Varsayılan | Deney | Fark (önce) | Fark (sonra) |
|---|---|---|---|---|
| realistic 100k | 75,2 ms | 106,3 ms | +%57 | **+%41** |
| repeated 100k | 164,9 ms | 190,9 ms | +%8 | +%16 |
| high_cardinality 20k (ikinci tur) | 199,1 ms | 210,3 ms | +%3 | +%6 |
| semantic_codes 10k | 6,73 ms | 13,74 ms | +%146 | **+%104** |
| semantic_codes 100k | 64,9 ms | 120,6 ms | +%128 | **+%86** |
| semantic_codes 300k | 192,3 ms | 360,8 ms | +%147 | **+%88** |
| json_heavy 100k | 55,2 ms | 64,9 ms | +%22 | +%18 |
| long_messages 20k | 126,1 ms | 173,0 ms | +%33 | +%37 |

repeated, high_cardinality ve long_messages satırlarındaki farklar gürültü içinde; callgrind bu
iş yüklerinde değişiklik göstermiyor (§ yukarıdaki tablo).

**Kalan maliyet.** Kodsuz mesajlarda maliyetin çoğu ön filtre taraması: mesaj başına ~600 komut.
Bu tarama iki kez yapılıyor, bir kez maskelemede, bir kez her ayrı maskeli metin için Drain'de.
Ön filtredeki büyük/küçük harf duyarsız kelimeler (`sqlstate` gibi) çok sayıda harf varyantına
açılıyor.

Kodlu mesajlarda ise maliyetin çoğu `RegexSet`'in çakışan araması ve kural desenleri. Bunları
daha da düşürmek için iki yol var: elle yazılmış bir anahtar kelime tarayıcısı, ya da kodları
sayı kuralının eşleşmelerinden sol bağlama bakarak tanımak. İkisi de algılamanın biçimini
değiştirir, bu yüzden ayrı bir eşdeğerlik çalışması gerektirir.

Deney kipi hâlâ %5 inceleme eşiğinin üstünde. Varsayılana geçiş kararı bu maliyetle birlikte
verilmeli.

Ölçüm ortamının gürültüsü: iki ayrı koşuda aynı varsayılan benchmark %5–13 arası oynadı
(realistic 82,7 ve 71,4 ms). Bu yüzden deney kipi ile varsayılan kip hep aynı koşu içinde,
`main` ile dal ise dönüşümlü turlarla karşılaştırıldı.

## 13. Komutlar

```text
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked --no-fail-fast
cargo +1.88 test --locked --no-fail-fast
cargo test --locked --test accuracy_lab full_profile -- --ignored --exact --nocapture
cargo test --locked --test accuracy_lab second_pass_full_profile -- --ignored --exact --nocapture
cargo test --locked --test accuracy_lab semantic_codes_experiment -- --ignored --exact --nocapture
# main ve dal için derlenmiş drain benchmark ikilileri, 5 tur dönüşümlü:
<ikili> --bench '^(mask/…|drain/|passes/)' --noplot --warm-up-time 1 --measurement-time 2 --discard-baseline
cargo bench --bench drain --locked -- semantic
python3 scripts/semantic-equivalence/compare.py --reference 99efa92
# profil (WSL; release, strip kapalı, satır tabloları açık; ölçüm fonksiyonu dışı sayılmaz):
CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=line-tables-only \
  valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*measure_pipeline*' <test ikilisi> ...
```

Sonuçlar:

- Bütün komutlar 0 ile çıktı.
- Test sayıları:

  | Takım | Önce | Sonra |
  |---|---|---|
  | Birim | 413 | 433 |
  | `accuracy` | 57 | 76 |
  | `accuracy_lab` | 129 (6 ignored) | 148 (7 ignored) |
  | `cli` | 56 | 56 |
  | `semantic_equivalence` | — | 16 (1 ignored) |

  `accuracy`, `accuracy_lab` ve `semantic_equivalence` kaynakları `#[path]` ile içerdiği için
  `semantic` ve `mask` birim testleri o takımlarda da sayılıyor.

- MSRV 1.88 ile aynı sayılar.
- Kabul öncesi son doğrulama (12 Aralık 2026, kod `ada7808` ve bu belgedeki ek test):
  - rustfmt, clippy `-D warnings`, stable ve 1.88 testleri geçti.
  - v1 full kapısı PASS / IDENTICAL; second-pass full kapısı IDENTICAL.
  - Üretim pariteti testleri (`accuracy_parity`, 5 test) geçti.
  - `semantic_codes_experiment`: 16 koşunun hepsinde 9 hedef vaka düzeliyor, önceden geçen
    vakalardan hiçbiri bozulmuyor, yanlış bölünme artmıyor. Aday payload özeti `0b2b1f3f…`.
  - `main`'e göre `tests/data` (baseline'lar, tarihsel fixture, gold etiketler), `Cargo.toml`
    ve `Cargo.lock` değişmedi. `git diff --check` temiz.
- **Ortam notu, branch:** Uygulama arayüzü bu oturumda branch olarak `feat/accuracy-lab-hardening`
  gösterebilir. Bunun nedeni, oturumun birleşmiş PR #3'e bağlı kalması; o PR'ın head'i bu
  branch. Yerel git (Windows ve WSL) `feat/semantic-intelligence-engine` üzerinde. Commit'ler
  doğru branch'te.

## 14. MSRV ve bağımlılıklar

- MSRV 1.88 korunuyor; `Option::is_none_or` 1.82'den beri kararlı.
- Yeni runtime bağımlılığı yok: yalnızca mevcut `regex` (`Regex`, `RegexSet`).
- `Cargo.toml` ve `Cargo.lock` değişmedi.
- Clippy, 1.88 araç zincirine kurulu olmadığı için yalnızca stable'da koştu. Testler iki araç
  zincirinde de koştu.

## 15. Güvenlik ve kenar durumlar

Testle kapsanan kenar durumlar:

- **İşaret enjeksiyonu:** metne işaret eklenmiyor. Günlükte yazılmış `<NUM>`, `<*>` ve `< * >`
  sıradan kelime olarak kalıyor ve kod sayılmıyor.
- **Yanlış pozitifler:** `user_id=404`, `order_id=500`, `port 500`, `latency 404ms`,
  `attempt 3`, `HTTP/1.1` sürümü, URL ve SQL içindeki sayılar, UUID, IP, zaman damgası,
  HTTP dışındaki `status` (`Order status 404 changed`).
- **Geçersiz kodlar:** `status code 999`, `SQLSTATE[4000]`, `SQLSTATE[hy000]`, `cURL error
  280`, `404.5`.
- **Birden çok kod:** aynı mesajda HTTP, SQLSTATE, sürücü ve cURL kodu birlikte; SMTP temel ve
  genişletilmiş kod birlikte.
- **Türkçe metin ve UTF-8:** kod aralıkları karakter sınırlarında.
- **Uzun mesajlar:** 100 KB'lık mesaj ve 3.000 token'lık Türkçe mesaj.
- **İkinci tur:** değişken pozisyon öğrenilse de kodlar `<*>` olmuyor
  (`codes_survive_the_second_pass`).
- **Dolu yaprak:** taşma cluster'ları kod kümesine göre ayrılıyor.

## 16. Riskler

> **Güncelleme (27 Aralık 2026):** Maskeleme ayarı uyumsuzluğu ve `User 404 Not Found` yanlış
> pozitifi giderildi. Bir konum 100'den fazla farklı kod alırsa artık korunmuyor. Hız maliyeti
> azaldı ama sürüyor: ayarlar birlikte açıkken gerçekçi logda işlemci süresi yaklaşık %30 artıyor
> (milyon kayıtta yarım saniye kadar). Kullanıcının kararıyla ayarlar kapalı kalıyor. Aşağıdaki
> metin paketin yazıldığı günkü durumdur.

- **Performans:** profil ile yapılan optimizasyondan sonra da deney kipinin maliyeti inceleme
  eşiğinin üstünde (realistic +%27, kodlu iş yükü +%51 komut; §12). Varsayılana geçiş bu
  maliyetin kabulünü ya da algılamanın yeniden tasarımını gerektiriyor.
- **Varsayılana geçiş engeli: maskeleme ayarı uyumsuzluğu.** Üç yer mesajları ayardan bağımsız
  `mask` ile yeniden maskeliyor:
  - `src/okuyucu.rs:394`: örnek kaydı dosyadan yeniden bulurken maskeli metinleri
    karşılaştırıyor.
  - `src/okuyucu.rs:699`: aynı yolun toplu hali.
  - `src/rapor.rs:2510`: v0.1.0 başvuru tablosu, yalnızca testte.

  Ayar açıkken depo kodları koruyarak maskeliyor, bu yollar ise korumadan maskeliyor. Bu
  yüzden kodlu bir mesajın örnek kaydı bulunamaz. Deney kipi CLI'dan açılamadığı için bugün
  etkisi yok. `semantic_codes` varsayılan yapılmadan önce bu yollar ayarı izlemeli ve kodlu
  mesajlar için örnek kayıt testi eklenmeli.
- **Bağlam kelimeleri ve gerekçe ifadeleri sabit listeler:**
  - Listede olmayan biçimler korunmuyor; örneğin JSON içindeki `"status":404` Paket 02B'de ele
    alınacak.
  - **Açık teknik borç: bilinen yanlış pozitif.** Gerekçe ifadeleri yalnızca büyük harfleriyle
    tanınıyor. Bu yüzden `User 404 Not Found` ve `Order 201 Created` HTTP kodu sayılıyor;
    küçük harfli `User 404 not found` sayılmıyor. Bugünkü davranışı
    `known_false_positive_user_404_not_found` testi kayıt altına alıyor. Borç ödendiğinde bu
    test "kod yok" bekleyecek biçimde değişmeli. Olası çözüm: gerekçe ifadesini yalnızca HTTP
    bağlamı olan mesajlarda ya da tırnak/parantez içinde kabul etmek. v1'de bu kalıba uyan
    etiketli vaka yok.
- **Tek taraflı kod politikası:** biri kodlu, diğeri kodsuz iki mesaj artık ayrı tutuluyor.
  v1'de must-link kaybı yok, ama gerçek günlüklerde bölünme artabilir.
- **Etiket kaynağı:** v1 etiketleri yapay zeka yardımıyla hazırlandı ve kullanıcı tarafından
  toplu onaylandı. Ölçümler bu etiketlere göre.

## 17. Baseline durumu

- İzlenen v1 baseline'ı (`c28bd02f…`, REVIEWED) **değişmedi**; kapı varsayılan motorda
  PASS / IDENTICAL.
- Deney kipinin aday payload özeti `0b2b1f3f…`. Bu yalnızca deney raporunda duruyor; baseline
  adayı olarak yazılmadı.
- Varsayılana geçişte aşağıdaki adımlar gerekiyor; hiçbiri kendiliğinden yapılmayacak:
  1. Kullanıcının kabulü.
  2. Ayarı açık yeni bir baseline adayı.
  3. Ayrı bir baseline kabulü.

## 18. Karar

**Deneysel özellik olarak kabul edildi** (kullanıcı, 12 Aralık 2026). Kabul kapsamı:

- 9/9 hedef vaka 8/8 sırada geçiyor; önceden geçen vakalardan hiçbiri bozulmuyor.
- Varsayılan motor, CLI ve baseline birebir aynı; varsayılan kipte performans ve bellek değişmedi.
- Deney kipinin maliyeti profil alınarak düşürüldü (realistic +%35 → +%27, kodlu iş yükü
  +%82 → +%51 komut), sonuçlar baytı baytına aynı; eşdeğerlik tekrar üretilebilir.
- Algılama şu anda yeniden tasarlanmayacak; kapsamlı performans çalışması Faz 03 sonrasına
  bırakıldı.

`semantic_codes` varsayılan olarak `false` kalıyor. **Varsayılana geçiş engelleri:**

1. `okuyucu.rs` ve `rapor.rs` içindeki maskeleme ayarı uyumsuzluğu (§16).
2. Deney kipinin %5 eşiğinin üstündeki maliyeti (§12).
3. Bilinen yanlış pozitif `User 404 Not Found` (§16, teknik borç).
4. Ayarı açık yeni bir baseline adayı ve onun ayrı kabulü (§17).

Sonraki adım: Paket 02B (Structured Context Masking), aynı deney ayarı düzeninde.
