# Accuracy Lab — Faz 01.1 raporu: Hardening & Baseline Integrity

**Tarih:** 12 Aralık 2026 · **Branch:** `feat/accuracy-lab-hardening` (yerel, push edilmedi)
**Başlangıç:** `97d96841afb028a2e3f3939acbd8c2dc48144853` · **Son kod commit'i:** `e0f7c06`
**Nihai durum:** **REVIEW_PENDING.** Teknik kapılar geçiyor; insan incelemesi bekleniyor.

Bu raporu ve içindeki bağımsız incelemeyi yapay zeka hazırladı. İnsan incelemesi yerine
geçmez.

## 1. Başlangıç durumu

- HEAD `97d9684`, çalışma ağacı temiz. Faz 01 ve `--fail-on` değişiklikleri `main`'de.
- `fmt`, `clippy -D warnings`, `test --locked` ve `+1.88 test --locked` hepsi 0 çıktı.
  Test sayıları: birim 402, `accuracy` 57, `accuracy_lab` 93 (4 ignored), `cli` 56.
- Tarihsel doğruluk: 182 mesaj, 65 grup; P 0,8994, R 0,8429, F1 0,8703. Lab full profili
  IDENTICAL.
- Runtime bağımlılıkları: `regex`, `aho-corasick`, `memchr`, `regex-automata`,
  `regex-syntax`.
- 40 dosyanın SHA-256'sı kaydedildi: `src/*.rs`, `src/drain/*.rs`, tarihsel fixture ve test,
  v1 verisi.

## 2. Kanıtlanmış yeni kusurlar

Düzeltmeden önce eski kodda yeniden üretildi:

| No | Kusur | Kanıt (eski kod) |
|---|---|---|
| K1 | Tek koşuya kesilmiş baseline geçiyordu | Özeti yeniden hesaplanmış 1 koşuluk baseline: smoke IDENTICAL ve geçti (`not_in_baseline` 3); full IDENTICAL ve geçti (`not_in_baseline` 15) |
| K2 | Yinelenen koşu sessizce yutuluyordu | 17 koşuluk baseline hatasız kabul edildi. Kopyalardan biri atıldı; sonuç hangi kopyanın kaldığına bağlıydı |
| K3 | Eksik metrik INCOMPARABLE değil CHANGED sayılıyordu | Karşılaştırıcının kendi testi bunu bekliyordu; CHANGED kapıdan geçer |
| K4 | Yinelenen JSON anahtarı fark edilmiyordu | serde_json son değeri tutar: `group_id` iki kez yazılmış bir kayıt tek anahtarlıymış gibi okunuyordu (belgede "not detected" diye yazıyordu) |
| K5 | İnceleme ve sonuç durumları tek alanda karışıyordu | `status` yalnızca REVIEW_PENDING veya FAIL olabiliyordu; veri seti incelemesi, baseline incelemesi ve karşılaştırma ayrı değildi |
| K6 | İkinci tur v1'de hiç çalışmıyordu | Hiçbir yaprak konumu 100 değeri aşmıyor; 16 koşunun hepsinde `second_pass: false` |
| K7 | Okuma yolu ölçülmüyordu | v1 çıplak mesaj tutuyor; ayrıştırıcının bağlamı, çok satırlı kayıtları ve bozuk satırları nasıl işlediği hiçbir doğruluk ölçümünde yoktu |

## 3. H01–H10 tablosu

| No | Durum | Kanıt |
|---|---|---|
| H01 Fail-closed kapı | Tamam | `gate.rs`; `gate_scenarios` testlerinin hepsi geçiyor; uçtan uca dosya denemesi (bölüm 5) |
| H02 Ayrı durumlar | Tamam | 5 durum; `status_matrix`, `review_statuses_on_real_payloads` (dataset REVIEWED + baseline bekliyor ayrı test edildi) |
| H03 Geçiş protokolü | Tamam (belge) | `docs/accuracy-lab.md` "Baseline transition protocol"; legacy assertion'lar değişmedi |
| H04 Kaynak biçimi | Tamam | `source-formats-v1`, 9 senaryo, `src/accuracy_source_formats.rs` |
| H05 İkinci tur | Tamam | `second-pass-v1`, kendi baseline'ı; ikinci tur 16/16 koşuda assertion'la doğrulandı |
| H06 Yinelenen anahtar | Tamam | `json_keys.rs` (yalnızca std, regex yok); manifest, kayıt, vaka ve baseline dosyalarında |
| H07 Politika v2 | Öneri hazır | `docs/review/accuracy-policy-decisions.md` P01–P15; v1 değişmedi; karar insanın |
| H08 İnceleme belgeleri | Hazır, inceleme bekliyor | 583 kayıt, 149 grup, 93 vaka; hiçbiri REVIEWED değil |
| H09 Köken | Tamam | `REVIEWED` için 40 haneli commit, `dirty:false` ve `review_record` zorunlu; testli |
| H10 Bağımsız doğrulama | Tamam | Bölüm 13; bağımsız ajan incelemesi bölüm 4'te |

## 4. Uygulanan düzeltmeler

- **Kapı (`gate.rs`):** baseline dosyası, belge anahtarları, özet ve tam matris (2 split × 8
  sıra, her biri bir kez) doğrulanıyor. Mevcut payload'da şema, protokol, ayarlar,
  split/sıra/tohum, sayımlar, metrikler, oran tutarlılığı, birleşme ve bölünme listeleri,
  vakalar ve manifest özeti denetleniyor. Profil matrisi birebir olmalı; smoke'ta yalnızca
  `full − smoke` koşuları eksik olabilir.
- **Karşılaştırma:** yinelenen veya anahtarsız koşu ve eksik zorunlu metrik INCOMPARABLE
  veriyor. Yalnızca manifest değiştiyse gerekçe bunu söylüyor.
- **Rapor:** JSON'a `gate` anahtarı, Markdown'a "Statuses" bölümü eklendi. `payload.status`
  artık overall durumu tutuyor. `REPORT_SCHEMA_VERSION` bilerek 1'de bırakıldı: karşılaştırma
  `status`'u okumuyor, v1 baseline'ı karşılaştırılabilir kalıyor.
- **Bağımsız inceleme sonrası:** ajan altı kısıtın hepsini korunmuş buldu.
  - Uygulanan düzeltmeler:
    - REVIEWED bir baseline'a göre CHANGED artık FAIL.
    - Koşu listesi olmayan payload FAILED.
    - Hata varken NOT_RUN da FAIL'e çevriliyor.
    - Baseline'da COMPLETED olmayan koşu hata.
    - `json_keys` testlerindeki `\u` kaçışları yazılırken kaybolmuştu; gerçek kaçışlar ve vekil
      çift testleri eklendi.
    - Derinlik sınırı serde_json'dan gevşek değil.
    - source-formats baseline'ı yalnızca REVIEW_PENDING olabiliyor.
    - Belgedeki iki ifade koda uyduruldu.
  - Uygulanmayan öneri: metrik `value` alanını zorunlu kılmak. Baseline yalnızca kesin oranları
    tutuyor; denendi, geri alındı.

## 5. Before/after gate davranışı

| Girdi | Önce | Sonra |
|---|---|---|
| Baseline tek koşu (özet doğru) | smoke ve full geçti | smoke ve full FAIL (INVALID_BASELINE, 15 "run missing") |
| Baseline'da yinelenen koşu (özet doğru) | kabul edildi | smoke ve full FAIL ("duplicate run development canonical") |
| Baseline dosyası yok | smoke ve full FAIL | FAIL (MISSING_BASELINE); değişmedi |
| Eksik metrik | CHANGED, geçer | INCOMPARABLE, FAIL |
| Yinelenen JSON anahtarı | son değer okunur | hata |
| Bilinmeyen split/sıra, tohum uyuşmazlığı, yanlış oran, vaka çakışması | denetlenmiyordu | hata (`gate_scenarios`) |
| İzlenen baseline, değişmemiş | REVIEW_PENDING, geçer | REVIEW_PENDING, geçer |

"Sonra" sütununun ilk üç satırı, izlenen `baseline.json` gerçekten değiştirilerek denendi:
`cargo test` çıkış kodu 101. Ardından dosya geri yüklendi; SHA-256 aynı (`436e03c9…`) ve
`git status` temiz.

## 6. Review status doğrulaması

- `overall_status` eşlemesi:
  - NOT_RUN → NOT_RUN
  - çalışmanın başarısız olması, REGRESSION, INVALID_BASELINE veya MISSING_BASELINE → FAIL
  - INCOMPARABLE → INCOMPARABLE (kapı başarısız olur)
  - IDENTICAL ve iki inceleme de REVIEWED → PASS
  - CHANGED ve iki inceleme de REVIEWED → FAIL
  - diğer durumlar → REVIEW_PENDING
- Gerçek payload'larla sınanan kombinasyonlar:
  - pending + pending → REVIEW_PENDING
  - dataset REVIEWED + baseline pending → REVIEW_PENDING
  - dataset pending + baseline REVIEWED → REVIEW_PENDING
  - ikisi de REVIEWED → PASS (köken kaydıyla)
  - köken kaydı olmadan REVIEWED → INVALID_BASELINE / FAIL
  - regresyon → FAIL
- Bugünkü v1 durumu: execution COMPLETED, dataset REVIEW_PENDING, baseline REVIEW_PENDING,
  comparison IDENTICAL → **overall REVIEW_PENDING**.

## 7. Dataset temsil düzeltmeleri

v1'e dokunulmadı. İki ayrı ve sürümlü set eklendi. Her ikisi de deterministik bir üreteçle
yazıldı (iki koşu byte düzeyinde aynı) ve REVIEW_PENDING durumunda:

- **`second-pass-v1`:** 772 kayıt, 11 grup, 10 vaka.
  - Sınır deneyleri: 99, 100, 101 ve 150 farklı değer.
  - Karışık sırada tekrarlanan değerler, Türkçe karakterli değerler, sık, nadir ve tekil
    mesajlar.
- **`source-formats-v1`:** 9 ham log senaryosu:
  - Laravel: sondaki, iç içe ve mesaj ortasındaki JSON; çok satırlı kayıtlar; boşluk farkları.
  - Monolog: mesaj, bağlam, kaçışlı tırnak, bozuk JSON satırı.
  - Ayrıştırıcı metrikleri, kümeleme metriklerinden ayrı raporlanıyor.
  - Ölçülen: 9 senaryonun 8'inde kayıtlar ve mesajlar beklendiği gibi. `broken-json`'da yarım
    satır kendi kaydı olmuyor (3 kayıttan 2'si bulunuyor). Mesajlar maskelendikten sonra
    karşılaştırılıyor; yalnızca maskeli bir değerde (sayı gibi) olan fark görülmez.

## 8. Second-pass sonuçları

Her satır `canonical` sırasından. Sekiz sırada da sonuç aynı.

| Aile | Kayıt | Farklı değer | 1. tur küme | Son küme | Yeniden atanan |
|---|---|---|---|---|---|
| `spd.unknown-user-101` | 101 | 101 | 101 | 1 | 101 |
| `spd.missing-tenant-100` | 100 | 100 | 100 | 100 | 0 |
| `spd.rejected-coupon-99` | 99 | 99 | 99 | 99 | 0 |
| `spd.expired-voucher-150` | 150 | 150 | 101 | 1 | 150 |
| `spe.unknown-user-mixed` | 143 | 110 | 101 | 1 | 143 |
| `spe.bilinmeyen-kullanici` (Türkçe) | 105 | 105 | 101 | 1 | 105 |
| `spe.skipped-job-40` | 40 | 40 | 40 | 40 | 0 |
| sık / nadir / tekil (4 grup) | 34 | 1 | 1 | 1 | 0 |

- İkinci tur 16 koşunun hepsinde tetiklendi (assertion ile doğrulandı).
- Split toplamları:
  - development: 401 → 201 küme, F1 0,7680; başarısız vakalar `sp-ml-002`, `sp-ml-003`
  - evaluation: 246 → 46 küme, F1 0,9763; başarısız vaka `sp-ml-007`
- **Sıra duyarlılığı görülmedi:** hiçbir ailenin son bölümlemesi sıraya göre değişmedi.
- Sınır davranışı keskin: 100 değer hiç birleşmiyor, 101 değer tek kümeye iniyor. Bu bir
  ölçümdür, ayar önerisi değildir.

## 9. Etiketleme kararları

- v1 etiketleri değişmedi.
- `accuracy-policy-decisions.md` 15 konuyu açıyor. Her biri için v1 kuralı, gözlenen durum,
  seçenekler ve öneri var. Örnekler:
  - P01: anlamsal kodlar
  - P02: anlam değiştiren tek kelime
  - P06: kuyruk adı (öneri belirsiz)
  - P12: bozuk JSON satırı
  - P14: `max_children` sınırı
- Hiçbir karar verilmiş sayılmıyor. Öneriler motor çıktısına değil, olayın anlamına dayanıyor.

## 10. İnsan incelemesi bekleyenler

1. `docs/review/accuracy-label-review.md`: 149 grubun her biri için karar alanı.
2. `docs/review/accuracy-critical-cases.md`: 93 vaka. Bunların 27'si 8 sıranın hepsinde
   başarısız.
3. `docs/review/accuracy-policy-decisions.md`: P01–P15 kararları ve inceleme kaydı tablosu.
4. Yeni setlerin etiketleri (`second-pass-v1`, `source-formats-v1` için `expected.json`).
5. Baseline'lar:
   - v1 baseline'ı kirli ağaçta ölçüldü (`971cae0`, `dirty: true`); temiz bir commit'te yeniden
     üretilmeden kabul edilemez.
   - second-pass baseline'ı temiz `ca0aa8a` üzerinde ölçüldü.
   - source-formats baseline'ının köken kaydı yok.

## 11. Baseline yönetimi

- Dört referans birbirinden ayrı tutuluyor:
  - tarihsel v0.3.0
  - Lab v1 referansı
  - kabul edilmiş baseline (henüz yok)
  - aday (`target/tmp` altında; testler izlenen bir dosyaya hiç yazmıyor)
- Aday üretimi deterministik: iki üretimin `payload_sha256` değeri aynı (`5f5e7b23…`) ve
  izlenen v1 baseline'ıyla da aynı.
- Manifestteki `review_status` değişince manifest özeti de değişir. Bu yüzden baseline o anda
  INCOMPARABLE olur ve yeniden üretilip incelenmesi gerekir. Bu bilinçli bir tasarım ve
  belgelendi.

## 12. Değiştirilen dosyalar

37 dosya, +9063 / −149 (`git diff --stat 97d9684 HEAD`):

- **Üretim dışı Rust:**
  - `tests/support/accuracy_lab/`: yeni `gate.rs` ve `json_keys.rs`; değişen `comparison.rs`,
    `dataset.rs`, `report.rs` ve `mod.rs`
  - `tests/accuracy_lab.rs`
- **`src/` altında yalnızca test kodu:**
  - yeni `src/accuracy_source_formats.rs` (`#[cfg(test)]`)
  - `src/main.rs`: `#[cfg(test)] mod` satırı eklendi
  - `src/accuracy_parity.rs`: test modülü; `mod adapter` → `pub(crate)`
- **Veri:**
  - `tests/data/accuracy_lab/second-pass-v1/` (6 dosya)
  - `tests/data/accuracy_lab/source-formats-v1/` (12 dosya)
- **Betikler:** `generate_second_pass_v1.py`, `generate_source_formats_v1.py`,
  `render_review_docs.py`
- **Belgeler:**
  - `docs/accuracy-lab.md`, `CHANGELOG.md`
  - `docs/plans/VEYLOG-FAZ-01.1-HARDENING.md`
  - `docs/review/` altında 3 dosya
  - bu rapor

Commit'ler: `f34779e`, `5f2f110`, `ca0aa8a`, `b48548f`, `11a1102`, `f354a05`, `e0f7c06` ve bu
raporun commit'i.

## 13. Test komutları ve gerçek sonuçlar

Hepsi WSL Ubuntu'da, `e0f7c06` üzerinde çalıştırıldı:

| Komut | Çıkış |
|---|---|
| `cargo fmt --check` | 0 |
| `cargo clippy --all-targets --locked -- -D warnings` | 0 |
| `cargo test --locked --no-fail-fast` (stable 1.99.1): birim 413, accuracy 57, accuracy_lab 129 (6 ignored), cli 56 | 0 |
| `cargo +1.88 test --locked --no-fail-fast`: aynı sayılar | 0 |
| legacy: `--test accuracy` ve `legacy_profile_matches_the_historical_test` | 0 / 0 |
| smoke / full (`--ignored`) | 0 / 0 |
| veri seti doğrulaması (`accuracy_lab::dataset::`) | 0 |
| baseline doğrulaması (`gate_scenarios::`) | 0 |
| eksik koşu regresyonu (`missing_baseline_run`) | 0 |
| yinelenen koşu regresyonu (`duplicate_`) | 0 |
| yinelenen anahtar regresyonu (`json_keys`, `duplicate_json_keys_are_rejected`) | 0 / 0 |
| inceleme matrisi (`review_statuses_on_real_payloads`, `status_matrix`) | 0 / 0 |
| parity (`--bin veylog accuracy_parity`) | 0 |
| second-pass: deneyler / smoke / full | 0 / 0 / 0 |
| kaynak biçimi (`--bin veylog accuracy_source_formats`) | 0 |
| belirlenimcilik: iki aday aynı özet, izlenenle aynı | evet |
| uçtan uca: kesik / yinelenen / eksik baseline ile smoke ve full | 101 (beklenen); dosya geri yüklendi, hash aynı |
| CLI: 97d9684 ve HEAD release ikili dosyaları, 11 log × 12 argüman + 4 genel çağrı | 136 çağrı, 0 fark (stdout, stderr, çıkış kodu) |
| `cargo tree -e normal` | regex, aho-corasick, memchr, regex-automata, regex-syntax (başlangıçla aynı) |

Bir not: ilk koşuda `review-matrix` satırı 1 ile çıktı. Sebep test değil, komutun kendisiydi:
cargo'ya iki filtre verilmişti. Komut ikiye bölündü ve iki parça da 0 ile çıktı.

## 14. MSRV ve dependency

- MSRV 1.88 ile bütün testler geçiyor.
- `Cargo.toml` ve `Cargo.lock` için `97d9684..HEAD` farkı boş. Yeni runtime veya dev
  bağımlılığı yok; `json_keys` ve SHA-256 yalnızca std kullanıyor.

## 15. Üretim davranışı koruma kanıtları

- Başlangıçta kaydedilen 40 dosyanın 38'inin SHA-256'sı aynı. Bunlara `src/mask.rs`,
  `src/drain/*`, tarihsel fixture ve test ve v1 verisi dahil. Farklı olan iki dosya
  `src/main.rs` (yalnızca `#[cfg(test)] mod` eklendi) ve `src/accuracy_parity.rs` (test
  modülü).
- Release ikili dosyalarının çıktısı 136 çağrıda birebir aynı. Bunlara metin, JSON ve Markdown
  çıktıları, `--lang`, `--fail-on`, `--compare`, `--spikes`, hata durumları ve `--help` dahil.
- İkili dosyaların SHA-256 değerleri farklı. Sebep, farklı dizinlerde derlenmeleri ve bu yüzden
  içlerine farklı yolların gömülmesi. Test kodu release derlemesine girmiyor.

## 16. Açık riskler

1. İnceleme beklerken regresyon sayılmayan bir değişiklik (ör. yeni birleşme olmadan F1
   düşüşü) kapıdan geçiyor; yalnızca raporlanıyor. REVIEWED bir baseline olunca bu durum FAIL
   oluyor.
2. Bazı oranların payı denetlenemiyor: exact groups, legacy template ve record grouping için
   yalnızca payda; rare groups ve singletons için yalnızca pay ≤ payda.
3. Kaynak biçimi profili mesajları maskelendikten sonra karşılaştırıyor. Hedef dizini test
   ikilisinin yolundan buluyor; `--target` veya nextest ile farklı bir yere yazar (izlenen bir
   dosyanın üstüne değil).
4. Bütün etiketler ve vakalar yapay zeka ile yazıldı ve henüz incelenmedi. Sayılar bu
   etiketlere göre ölçülüyor.
5. v1 baseline'ı kirli ağaçta ölçüldü.
6. Windows'ta git, commit sonrası uzun yol uyarısı veriyor (`Filename too long`).
   `git fsck` temiz; `.git/objects/pack` altında iki geçici dosya duruyor.

## 17. Faz 02A geçiş kriterleri

Faz 02A başlatılmadı. Geçiş için:

1. v1 etiketleri ve 93 vaka bir insan tarafından incelenip kaydedilmiş olmalı.
2. P01–P15 kararları verilmiş olmalı.
3. v1 baseline'ı temiz bir commit'te yeniden üretilmiş ve `review_record` ile kabul edilmiş
   olmalı.
4. Bu branch kullanıcı onayıyla birleştirilmiş ve CI yeşil olmalı.

## 18. Nihai durum

- **Teknik:** H01–H10 uygulandı ve doğrulandı. Bütün komutlar beklenen çıkış koduyla bitti.
  Üretim davranışı değişmedi.
- **Genel:** **REVIEW_PENDING.** Veri seti ve baseline incelemesi insan bekliyor.
- Push, merge, release ve publish yapılmadı. Faz 02A başlatılmadı.
