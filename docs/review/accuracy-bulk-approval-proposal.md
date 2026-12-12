# Accuracy Lab v1 — toplu onay önerisi

**Durum:** ONAYLANDI. 12 Aralık 2026, Veysel Tülü: "Onayla, D044 v1'de kalsın". Bu öneriyi yapay
zeka hazırladı; onay kullanıcının açık kararıdır ve `accuracy-policy-decisions.md` içindeki
inceleme kaydına işlendi. Baseline'ın REVIEWED yapılması ayrı bir onay gerektirir.
**Hazırlayan:** yapay zeka yardımıyla. **Başlangıç:** `749cb42` (PR #3, CI 5/5 başarılı).

## 1. Politika kararları (P01–P15)

Teknik inceleme önerisi kullanıcıdan geldi. Benim değerlendirmem, ayrıntılı gerekçeyle
`accuracy-policy-decision-summary.md` dosyasında.

| ID | Öneri | Değerlendirmem | Not |
|---|---|---|---|
| P01 | A | Aynı | Anlamsal kodlar kimliktir |
| P02 | A | Aynı | |
| P03 | A | Aynı | |
| P04 | A, koşullu | Aynı | Değişken JSON payload aynı olayı bölmez. `event`, `action` ve `rule` gibi alanlar olay tanımına göre ayrı değerlendirilebilir; v1'de bu koşul yalnız D044'e dokunuyor (bölüm 3) |
| P05 | A | Aynı | `rule` kimliktir |
| P06 | A | Farklıydı (belirsiz demiştim); öneriyi kabul ediyorum | Kuyruk adı kimliktir |
| P07 | A | Aynı | |
| P08 | A | Aynı | |
| P09 | A | Aynı | |
| P10 | A | Aynı | |
| P11 | A | Aynı | Kaynak biçimi seti |
| P12 | A, koşullu | Aynı | Bağımsız bozuk JSON kaydı, gerçek devam satırı ve çok satırlı kayıt birbirinden ayrılır; JSON'a benzeyen her satır otomatik olarak bağımsız kayıt sayılmaz. Bu bir üretim davranışı sorusu (O2) |
| P13 | B | Aynı | Kaynak biçimi seti |
| P14 | A | Aynı | Second-pass seti |
| P15 | A | Aynı | |

**Veritabanı tanımlayıcı politikası** (P01'e ek, bağlama duyarlı): constraint ve key adı olay
kimliğidir (literal). Hata mesajında adı geçen tablo veya kolon, aynı hata türünün değişken
nesnesidir (`<*>`). Grupta sabit kalan bir tablo adı, kural 3 gereği literal kalır.

## 2. İstenen grupların kontrolü

| Grup | Konu | Sonuç |
|---|---|---|
| D008 `dev.db.sqlstate-23000-1452-order-items` | Constraint kimliği | Tutarlı. Constraint `order_items_order_id_foreign` literal; tablo adları grupta sabit olduğu için literal; değerler `<NUM>` |
| D016 `dev.db.sqlstate-23505-pgsql-unique` | Constraint kimliği | Tutarlı. `customers_email_unique` literal, e-posta `<EMAIL>`, sürücü kodu `7` literal |
| D009 `dev.db.sqlstate-23000-1048-not-null` | Değişken kolon | Tutarlı. Kolon `<*>` |
| D017 `dev.db.sqlstate-42p01-pgsql-undefined-table` | Değişken tablo | Tutarlı. Tablo `<*>` (iki yerde), `LINE <NUM>`, `$<NUM>` |
| D044 `dev.json.webhook-payload` | Olay ayrımı | **Belirsiz** (bölüm 3) |
| D045, D046 `dev.json.validation-{required,unique}` | `rule` ayrımı | Tutarlı (P05 A). İki ayrı grup, `cl-021` |
| E048 `eval.json.order-created` | Farklı anahtarlı aynı olay | Tutarlı (P04 A). Ek `coupon` anahtarı grubu bölmüyor (`ml-032`) |
| E035–E037 `eval.queue.*` | Kuyruk ve istisna kimliği | Tutarlı (P06 A, P07 A). İş sınıfı `<*>` |

Bütün v1 JSON gruplarında tarama yapıldı: grup içinde `event`, `action`, `rule`, `type`,
`status`, `error_code`, `kind` veya `state` değeri değişen **tek grup D044**. Anahtar kümesi
değişen gruplar `eval.http.client-status-404` ve `eval.json.order-created`; ikisinde de değişen
anahtarlar değişken payload taşıyor.

## 3. Belirsiz gruplar

| Grup | Durum | Seçenekler |
|---|---|---|
| D044 `dev.json.webhook-payload` (6 kayıt) | Dört farklı `event` değeri (`order.paid`, `order.refunded`, `order.cancelled`, `shipment.created`) tek grupta. v1 politikasının açık kuralına uygun ("boşluksuz JSON tek token'dır; içindeki olay adları grubu bölmez"), ama P04'ün koşuluyla ve P05'in `rule` kararıyla gerilimde. `ml-013` aynı olayı (`order.paid`) bağladığı için iki yorumda da doğru | **a)** v1 olduğu gibi kabul edilir; olaya göre bölme bir v2 adayı olarak not edilir (v1 değişmez). **b)** v1 kabul edilmez; önce bölünmüş bir v2 hazırlanır |

## v2 adayı notu (D044)

`dev.json.webhook-payload` grubunu `event` alanına göre bölmek bir v2 adayıdır. v1'de değişiklik
yapılmaz.

## 4. Toplu onay kapsamı

Onay şunları kapsar:
- P01–P15 (bölüm 1)
- 149 grubun 148'i olduğu gibi; D044 için bölüm 3'te seçilen seçenek
- 93 kritik vakanın tamamı

Onaydan sonra yapılacaklar (`accuracy-baseline-acceptance.md`):
1. İnceleme kaydına onay veren kişinin adı ve tarih yazılır.
2. v1 manifestinde `review_status` alanı `REVIEWED` yapılır. Bu ayrı bir commit olur.
3. Temiz ağaçta yeni bir baseline adayı üretilir ve bütün koşular eski baseline ile
   karşılaştırılır.
4. Baseline'ın `REVIEWED` yapılması **ayrı bir onay** gerektirir.

Ayrı tutulanlar: second-pass-v1 ve source-formats-v1 bu onayın kapsamında değildir ve
REVIEW_PENDING kalır. Source-formats baseline'ı mevcut tasarımda REVIEWED olamaz; bu açık iş
O4 olarak kalır.
