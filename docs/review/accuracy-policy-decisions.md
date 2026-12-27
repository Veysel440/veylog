# Accuracy Lab — etiketleme politikası kararları ve v2 adayı

**Durum:** P01–P15 için karar verildi: 12 Aralık 2026, Veysel Tülü, toplu onay
(`accuracy-bulk-approval-proposal.md`). Belge yapay zeka yardımıyla hazırlandı; "Karar"
sütunundaki işaretler kullanıcının açık onayıdır. "Öneri" sütunu hazırlayanın önerisi olarak
değiştirilmeden bırakıldı.
**Kapsam:** Faz 01.1, H07 (etiketleme politikası v2 karar tablosu) ve H08 (insan incelemesinin
karar kaydı).

## Değişmez kurallar

- **v1 etiketleri değişmez.** `tests/data/accuracy_lab/v1/` kayıtları, gruplar, şablonlar ve
  vakalar bu belgedeki hiçbir öneri yüzünden düzenlenmez. Kabul edilen bir öneri, ayrı bir
  `v2` veri seti ve `labeling_policy_version: "2"` ile uygulanır; v1 ve baseline'ı karşılaştırma
  için yerinde kalır.
- **Etiket motorun çıktısına göre değiştirilmez.** Aşağıdaki "Gözlenen" sütunu, bir kuralın
  nerede tartışmalı olduğunu bulmak içindir. Bir v2 kararı, logu okuyan bir insanın neyi aynı
  olay sayacağına dayanmalıdır, veylog'un neyi birleştirdiğine değil.
- **Bir v2 kararı ölçüm sonucunu iyileştirmek için alınmaz.** Bir kural değiştiğinde, beklenen
  F1 artışı karar gerekçesi olamaz.

## Karar tablosu

Her satırda: v1'in bugünkü kuralı, gözlenen durum (v1 baseline, 16 koşu; ayrıntı
`accuracy-critical-cases.md`), v2 için seçenekler ve önerilen seçenek. "Önerilen", yalnızca
hazırlayanın önerisidir.

| No | Konu | v1 kuralı | Gözlenen | v2 seçenekleri | Öneri | Karar |
|---|---|---|---|---|---|---|
| P01 | Anlamsal kodlar (HTTP durum, SQLSTATE, sürücü kodları, SMTP) | Kod literaldir; farklı kod farklı gruptur (kural 2) | Maskeleyici kodları `<NUM>` yapıyor; 404/500/503 ve 1062/1452/1048 aynı kümede (`mask_collision`: 288 şablon kaçırması; `cl-001`, `cl-002`, `cl-003`, `cl-030`–`cl-038`) | (a) v1 gibi kalsın: kod kimliktir. (b) Kod sınıfı (4xx/5xx) kimlik olsun, tam kod değişken. (c) Kod değişken olsun. | (a): log okuyan biri 404 ile 500'ü farklı olay sayar. Etiketler doğru, eksik olan motor (Faz 02 bağlam duyarlı maskeleme adayı) | ☒ a ☐ b ☐ c |
| P02 | Anlam değiştiren tek kelime (login/logout, başarılı/başarısız, açıldı/kapatıldı) | Ayrı gruplar (kural 4) | Drain tek farklı kelimeyi `<*>` yapıyor (`semantic_merge`: 280 kaçırma; `cl-013`, `cl-022`, `cl-023`, `cl-027`, `cl-046`, `cl-047`, `cl-054`, `cl-057`) | (a) v1 gibi. (b) Yalnız belirli sözlük çiftleri ayrı, diğerleri motorun kararı. | (a). Sözlük, etiketin değil motorun konusu | ☒ a ☐ b |
| P03 | Uzun ortak metinde tek kritik kelime | Ayrı gruplar | `cl-025`, `cl-056` her sırada başarısız | (a) v1 gibi. (b) Uzun mesajlarda (≥40 token) tek kelime farkı aynı olay sayılsın. | (a) | ☒ a ☐ b |
| P04 | Boşluksuz JSON gövdesi (tek token) | Değişken token; içindeki olay adları grubu bölmez | `ml-032` (ek anahtarlı JSON) her sırada başarısız: maskeli JSON token'ları farklı ve üç token'lık mesajda bu tek fark birleşmeyi engelliyor (2/3 benzerlik, eşik 0,7) | (a) v1 gibi. (b) Anahtar kümesi farklı JSON'lar ayrı grup. | (a); olay aynı, ayrım motorun kısa mesaj sınırı | ☒ a (koşullu) ☐ b |
| P05 | Boşluklu JSON'da `rule` değeri | Literal (kimlik): required ≠ unique | `cl-021` başarısız | (a) v1 gibi. (b) Değişken. | (a) | ☒ a ☐ b |
| P06 | Kuyruk adı | Kimlik (`media` ≠ `default`) | `cl-048` başarısız | (a) v1 gibi. (b) Değişken (iş sınıfı gibi). | Belirsiz: operasyonel olarak kuyruk ayrımı anlamlı, ama aynı hata kuyruk değişince "yeni olay" sayılmayabilir. İnsan kararı gerekli | ☒ a ☐ b |
| P07 | İstisna sınıfı | Kimlik | `cl-049` başarısız | (a) v1 gibi. (b) Değişken. | (a) | ☒ a ☐ b |
| P08 | Benzer tekil kayıtlar (`read-only`/`unreachable`, 1048/1406) | Her biri ayrı grup | `cl-028`, `cl-038` başarısız | (a) v1 gibi. (b) Tekil yakın kayıtlar tek grup. | (a) | ☒ a ☐ b |
| P09 | `latency` / `timeout` | Ayrı gruplar | `cl-052` başarısız | (a) v1 gibi. (b) Aynı olay (gecikme ölçümü). | (a): timeout bir hatadır, latency bir ölçüm | ☒ a ☐ b |
| P10 | Laravel metin logunda sondaki ` {...}` bağlam | Veri seti mesajı bağlamla birlikte yazılmış 48 v1 mesajı var; lab bunları Monolog JSON gibi ölçüyor | Kaynak biçimi profili: ayrıştırıcı bağlamı doğru ayırıyor (`trailing-context`, `nested-context`) | (a) v1 gibi; kaynak biçimi ayrı ölçülsün (yapıldı: `source-formats-v1`). (b) v2'de mesajlar bağlamsız yazılsın. | (a) | ☒ a ☐ b |
| P11 | Mesajın ortasındaki JSON (`Webhook payload {"id":5} rejected by gateway`) | Politika söylemiyor | Ayrıştırıcı JSON'u mesajda bırakıyor (beklenen: evet, mesajın parçası) | (a) Mesajın parçası. (b) Bağlam, atılsın. | (a): geliştiricinin yazdığı metin | ☒ a ☐ b |
| P12 | Bozuk (yarım) JSON satırı | Politika söylemiyor | Ayrıştırıcı satırı önceki kaydın devamı sayıyor: 3 kayıttan 2'si (`broken-json`) | (a) Kendi kaydı, ham satır mesaj. (b) Önceki kaydın devamı (bugünkü davranış). | (a) beklenen olarak yazıldı; bu bir **üretim davranışı** sorusudur, Faz 01.1'de değiştirilmedi | ☒ a (koşullu) ☐ b |
| P13 | Yalnız iç boşlukta farklı mesajlar (çift boşluk, sekme) | Politika söylemiyor; v1'de token tek boşlukla ayrılır | Profil bunu göremiyor: karşılaştırma maskeli metin üzerinden (`whitespace`) | (a) Aynı olay, tek grup. (b) Yazıldığı gibi farklı mesaj ama aynı grup. | (b) beklenen olarak yazıldı | ☐ a ☒ b |
| P14 | `max_children` sınırındaki değişken (100 farklı değer) | Politika sınırdan bağımsız: değişen ad `<*>`, tek grup | Second-pass seti: 101+ değer tek kümeye iniyor, 100 ve altı hiç birleşmiyor (`sp-ml-002`, `sp-ml-003`, `sp-ml-007` başarısız) | (a) v1 gibi: etiket sınırdan bağımsız. (b) Sınırın altındaki aileler "öğrenilemez" diye etiketten çıkarılsın. | (a): sınır motorun parametresi; etiket olayı anlatır | ☒ a ☐ b |
| P15 | Türkçe büyük/küçük harf (İ/ı) | Politika söylemiyor; v1'de harf duyarlı | Ölçülmedi | (a) Harf duyarlı kalsın. (b) Türkçe kurallarla harf duyarsız. | (a); ayrı bir v2 deneyi gerekli | ☒ a ☐ b |

## İnsan incelemesi kaydı

Aşağıdaki tablo boş bırakıldı. Bir inceleme yapıldığında doldurulur; doldurulmadan hiçbir veri
seti veya baseline `REVIEWED` olmaz (kapı bunu denetler: `REVIEWED` bir baseline
`review_record.reviewed_by`, `reviewed_on` ve `decision_record` olmadan geçersizdir).

| Tarih | İnceleyen | Kapsam (dosya/grup/vaka) | Karar | Commit |
|---|---|---|---|---|
| 2026-12-12 | Veysel Tülü | v1: P01–P15; 149 grup (`accuracy-label-review.md`); 93 kritik vaka (`accuracy-critical-cases.md`). Second-pass ve source-formats setleri **kapsam dışı** | Toplu onay. P04 ve P12 koşullu, P13 B, diğerleri A. Veritabanı tanımlayıcıları için bağlama duyarlı politika: constraint adı kimlik, mesajdaki tablo/kolon değişken nesne. 148 grup ve 93 vaka olduğu gibi. D044 v1'de kalır (v1'in "boşluksuz JSON tek token" kuralı); olaya göre bölme bir v2 adayı. v1 etiketlerinde değişiklik yok | `fdc5120` |
| 2026-12-27 | Veysel Tülü | v1 baseline'ı: yalnızca motorun yeni sonucu, etiketler ve vakalar değil | Eski ve yeni sonucun karşılaştırma özetine bakılarak onaylandı. Tek gruplama farkı: `eval.http.access-post-201` artık `GET` isteklerinin kümesinde değil, kendi kümesinde (yanlış çift 502 → 438, tam doğru grup 40 → 41, F1 0,6954 → 0,7231; sekiz sırada da). Gerileme yok, development aynı | Bu kaydı ekleyen commit |

## v2 adayına geçiş (kabul edilirse)

1. Kabul edilen kararlar bu belgede işaretlenir ve tarihlenir.
2. Yeni bir üreteç (`scripts/accuracy-lab/generate_dataset_v2.py`) ve `tests/data/accuracy_lab/v2/`
   yazılır; `labeling_policy_version: "2"`. v1 dosyalarına dokunulmaz.
3. v2'nin kendi baseline adayı, temiz bir commit'te üretilir; aday da `REVIEW_PENDING` başlar.
4. v1 ile v2 sonuçları karşılaştırılamaz (manifest farklı → `INCOMPARABLE`); bu beklenen bir
   durumdur, ikisi yan yana raporlanır.
