# Accuracy Lab — baseline kabul prosedürü

**Durum:** v1 için uygulandı (12 Aralık 2026, Veysel Tülü). Second-pass ve source-formats
setleri REVIEW_PENDING kalıyor. Protokolün kuralları `docs/accuracy-lab.md` içindeki "Baseline transition protocol" ve
"Baseline provenance" bölümlerinde.

## Ön koşullar (hepsi sağlanmadan başlanmaz)

1. `accuracy-label-review.md` dosyasındaki 149 grubun hepsinde karar işaretlenmiş olmalı.
2. `accuracy-critical-cases.md` dosyasındaki 93 vakanın hepsinde karar işaretlenmiş olmalı.
3. P01–P15 kararları `accuracy-policy-decisions.md` içinde işaretlenmiş ve tarihlenmiş olmalı.
4. İnceleme kaydı tablosu (`accuracy-policy-decisions.md`, "İnsan incelemesi kaydı")
   doldurulmuş olmalı.
5. Bir karar v1 etiketlerini değiştirmeyi gerektiriyorsa v1 kabul edilmez. Onun yerine v2 hazırlanır
   (`accuracy-policy-decisions.md`, "v2 adayına geçiş").

## Mevcut v1 baseline'ı korunur

`tests/data/accuracy_lab/v1/baseline.json` dosyası `971cae0` commit'inde, kirli ağaçta ölçüldü
(`dirty: true`). Bu yüzden `REVIEWED` olamaz (kapı reddeder). Dosya, Faz 01 ölçümünün kanıtı
olarak git geçmişinde kalır. Yeni baseline onun yerine geçtiğinde eski özet bu belgeye yazılır:
payload SHA-256 `5f5e7b238391a7f0…`, dosya SHA-256 `436e03c94544e964…`.

## Adımlar (v1)

Manifest özeti manifestin kendisini de kapsar. `review_status` değişince manifest özeti değişir
ve o andan sonra mevcut baseline INCOMPARABLE olur. Bu yüzden sıra şudur:

1. **Veri seti kararı.** `tests/data/accuracy_lab/v1/manifest.json` içinde `review_status`
   değeri `REVIEWED` yapılır. Bu değişiklik ayrı bir commit olur ve mesajında inceleyen ile
   tarih yazar. v1'in üreteci (`generate_dataset_v1.py`) manifesti yazıyorsa, aynı değer
   üretece de işlenir. Aynı commit'te kayıtlar, etiketler ve vakalar değişmez. Kontrol:
   `git diff` yalnızca manifesti göstermeli.
2. **Temiz ağaç.** `git status` boş olmalı. Commit'in tam hash'i not edilir.
3. **Aday üretimi.**
   `cargo test --locked --test accuracy_lab baseline_candidate -- --ignored --exact --nocapture`
   Çıktıda `WARNING: ... uncommitted changes` görülmemeli. Aday
   `<target>/tmp/accuracy-lab/baseline/baseline-candidate.json` dosyasına yazılır. Gate satırı
   `comparison INCOMPARABLE` gösterir ("only the manifest changed"); bu beklenen bir durumdur.
4. **Aday incelemesi.** Adayın koşuları eski baseline ile karşılaştırılır. Manifest özeti
   dışında hiçbir koşu farklı olmamalı: aynı metrikler, birleşmeler ve vakalar. Fark varsa durulur
   ve nedeni karar kaydına yazılır.
5. **Kabul.** Aday `tests/data/accuracy_lab/v1/baseline.json` olarak kopyalanır. Belgeye şunlar
   eklenir:
   - `review` alanına `"REVIEWED"`
   - `review_record` nesnesine
     `{"reviewed_by": "<ad>", "reviewed_on": "YYYY-MM-DD", "decision_record": "docs/review/accuracy-policy-decisions.md"}`

   `review` ve `review_record`, `payload_sha256` kapsamı dışındadır; payload değişmez. Kabul ayrı
   bir commit olur.
6. **Doğrulama.** `smoke_profile` ve `full_profile` çalıştırılır. Beklenen sonuç: overall
   `PASS` (dataset REVIEWED, baseline REVIEWED, comparison IDENTICAL).

## Diğer setlerin kapsamı (ayrı incelemeler)

| Set | İncelenecek | Baseline durumu | Not |
|---|---|---|---|
| `second-pass-v1` | `development.jsonl`, `evaluation.jsonl`, `cases.json` (772 kayıt, 11 grup, 10 vaka) | `ca0aa8a` commit'inde, temiz ağaçta, REVIEW_PENDING | Aynı prosedür: manifest kararı → yeni aday (`second_pass_baseline_candidate`) → kabul. Eski baseline'ın commit'i üretecin commit'idir |
| `source-formats-v1` | `expected.json` (9 senaryo; P11, P12, P13 açık soruları) | Commit, ağaç durumu ve özet kayıtlı (O4), REVIEW_PENDING | Aynı prosedür. Manifesti yoktur: etiket kararı `expected.json` içindeki `review_status` alanına üreteç üzerinden işlenir; dosyanın özeti değiştiği için ardından temiz ağaçta yeni aday gerekir (`cargo test --locked --bin veylog source_format_profile`; test eski baseline'a göre kırmızı olur, adayı yine yazar) |

v1'in kabulü bu iki seti kabul edilmiş saymaz. Her setin kaydı ayrı tutulur.

## Uygulama kaydı (v1)

| Adım | Commit | Sonuç |
|---|---|---|
| İnceleme kaydı (P01–P15, 149 grup, 93 vaka; toplu onay) | `fdc5120` | Kaydedildi |
| Manifest `REVIEWED` (yalnızca manifest değişti; üreteç üzerinden) | `49f37ae` | Bu commit'te smoke profili beklendiği gibi INCOMPARABLE: "the change is in the manifest only" |
| Aday, temiz ağaçta (`dirty: false`) | `f534594` | Eski baseline'a göre yalnızca `manifest_sha256` ve `review_status` farklı; 16 koşunun hepsi birebir aynı. Yeni payload SHA-256 `c28bd02f…`; eski `5f5e7b23…` (`971cae0`, kirli ağaç) git geçmişinde |
| Baseline `REVIEWED` ve `review_record` (ayrı onay) | bu kaydı ekleyen commit | smoke ve full: overall **PASS** (dataset REVIEWED, baseline REVIEWED, comparison IDENTICAL) |

Bundan sonra kabul edilmiş baseline'a göre her CHANGED sonucu kapıyı durdurur. Algoritma
değişiklikleri ayrı bir deney yolunda ölçülür ve yeni bir aday, ancak açık bir kabulle izlenen
baseline'ın yerine geçer.

## İkinci kabul (v1, 27 Aralık 2026)

| Adım | Commit | Sonuç |
|---|---|---|
| Motor değişikliği (HTTP yöntemi, ortak kelime, maskeleme; `docs/accuracy-lab.md`, "What the first measurement changed") | `35020dd` | smoke ve full: CHANGED, gerileme yok |
| Aday, temiz ağaçta (`dirty: false`) | `35020dd` üzerinde ölçüldü | Veri seti, etiketler ve manifest aynı. Tek gruplama farkı evaluation'daki `POST` isteklerinin `GET`'lerden ayrılması; şablon kaçırmalarının kalıp metinleri ve kategorileri buna göre değişti. Yeni payload SHA-256 `5951cebd…`; eski `c28bd02f…` git geçmişinde |
| Baseline `REVIEWED` ve `review_record` | bu kaydı ekleyen commit | smoke ve full: overall **PASS** (comparison IDENTICAL) |

Baseline `35020dd` commit'ini adıyla anar: dal `main`'e birleştirme commit'iyle alınmalıdır,
squash ya da rebase ile değil.
