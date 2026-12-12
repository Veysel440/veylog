# Accuracy Lab — P01–P15 karar özeti ve başarısız vakaların sınıflandırması

**Durum:** REVIEW_PENDING. Hiçbir karar kabul edilmedi. Bu özet yapay zeka yardımıyla
hazırlandı; ayrıntılı gerekçe `accuracy-policy-decisions.md`'de, vaka kayıtları
`accuracy-critical-cases.md`'de.
**Kaynak:** izlenen v1 baseline'ı (`tests/data/accuracy_lab/v1/baseline.json`, 16 koşu),
second-pass ve source-formats ölçümleri.

## 1. Karar tablosu

"Doğruluk etkisi" ve "performans etkisi" tahmindir, ölçüm değildir. Bir etiket kararının
çalışma zamanı maliyeti yoktur; maliyet, kararın ileride motora uygulanmasındadır (Faz 02).

| ID | Konu | Mevcut politika (v1) | Tespit edilen çelişki | Seçenekler | Teknik öneri | İlgili gold gruplar | Doğruluğa olası etki | Performansa olası etki | İnsan onayı |
|---|---|---|---|---|---|---|---|---|---|
| P01 | Anlamsal kodlar | Kod literal, farklı kod farklı grup | Maskeleyici kodları `<NUM>` yapıyor; farklı kodlar tek kümede | a) koru · b) kod sınıfı kimlik · c) kod değişken | a | `dev.http.request-status-{404,500,503}`, `eval.http.client-status-{404,500,503}`, `eval.http.access-get-{200,404,500}`, `eval.db.import-row-23000-{1062,1452,1048}`, `eval.db.import-row-22001-1406`, `eval.db.retry-40001-1213`, `eval.db.retry-hy000-1205` | a: 11 vaka başarısız kalır, ta ki motor kodları ayırana kadar. c seçilirse bu vakalar silinir, ölçülen F1 yükselir ama gerçek ayrım kaybolur | Motorda kod ayrımı: daha çok küme, bağlam kuralı başına küçük maskeleme maliyeti | Bekliyor |
| P02 | Anlam değiştiren tek kelime | Ayrı gruplar | Drain tek farklı kelimeyi `<*>` yapıyor | a) koru · b) yalnız sözlük çiftleri | a | `dev.auth.login-{succeeded,failed}`, `dev.unicode.oturum-{acildi,kapatildi}`, `dev.unicode.siparis-odeme-{alindi,reddedildi}`, `dev.payment.intent-{succeeded,failed}`, `eval.auth.two-factor-{passed,failed}`, `eval.auth.tr-giris-{basarili,basarisiz}`, `eval.unicode.odeme-{basarili,basarisiz}`, `eval.ids.session-{started,ended}` | a: 8 vaka başarısız kalır. b, ölçümü sözlüğe bağımlı kılar | Sözlük tabanlı ayrım: token başına arama, ihmal edilebilir; küme sayısı artar | Bekliyor |
| P03 | Uzun metinde tek kritik kelime | Ayrı gruplar | ≥40 token'da tek fark eşiğin çok üstünde benzerlik veriyor | a) koru · b) aynı olay | a | `dev.long.checkout-{pending,cancelled}`, `eval.long.report-{accepted,refused}` | a: 2 vaka başarısız kalır | Konuma duyarlı ağırlık: benzerlik hesabında küçük maliyet | Bekliyor |
| P04 | Boşluksuz JSON gövdesi (tek token) | Değişken token, tek grup | Anahtar kümesi farklı gövdeler ayrı kümede | a) koru · b) anahtar kümesi kimlik | a | `eval.json.order-created` | a: `ml-032` başarısız kalır | JSON yapısını anlamak: satır başına ayrıştırma maliyeti | Bekliyor |
| P05 | Boşluklu JSON'da `rule` | Literal (kimlik) | `required`/`unique` tek kümede | a) koru · b) değişken | a | `dev.json.validation-{required,unique}` | a: `cl-021` başarısız kalır | P04 ile aynı | Bekliyor |
| P06 | Kuyruk adı | Kimlik | `media`/`default` tek kümede | a) koru · b) değişken | **Belirsiz**: operasyonel ihtiyaca bağlı | `eval.queue.media-timeout`, `eval.queue.default-timeout` | b seçilirse `cl-048` kalkar | Yok / küçük | Bekliyor |
| P07 | İstisna sınıfı | Kimlik | Farklı istisnalar tek kümede | a) koru · b) değişken | a | `eval.queue.media-timeout`, `eval.queue.media-model-not-found` | a: `cl-049` başarısız kalır | Küçük | Bekliyor |
| P08 | Benzer tekil kayıtlar | Ayrı gruplar | Tekiller tek kümede | a) koru · b) birleştir | a | `dev.storage.disk-{read-only,unreachable}`, `eval.db.import-row-23000-1048`, `eval.db.import-row-22001-1406` | a: `cl-028`, `cl-038` başarısız kalır | Yok | Bekliyor |
| P09 | `latency` / `timeout` | Ayrı gruplar | Tek kümede | a) koru · b) aynı olay | a | `eval.api.partner-{latency,timeout}` | a: `cl-052` başarısız kalır | Yok | Bekliyor |
| P10 | Sondaki ` {...}` bağlam | 48 v1 mesajı bağlamla yazıldı; Monolog gibi ölçülüyor | Metin logunda ayrıştırıcı bağlamı atar; lab atmaz | a) koru, kaynak biçimi ayrı · b) v2'de bağlamsız | a (yapıldı) | `dev.json.{webhook-payload,validation-required,validation-unique,order-snapshot}`, `eval.http.client-status-{404,500,503}`, `eval.json.{order-created,order-deleted,push-notification}` | b: bu grupların ölçümü metin loguna yaklaşır | Yok | Bekliyor |
| P11 | Mesaj ortasındaki JSON | Politika söylemiyor | Ayrıştırıcı mesajda bırakıyor | a) mesajın parçası · b) bağlam | a | source-formats `webhook-rejected`, `webhook-accepted` | Karar yalnızca beklenen değeri sabitler | Yok | Bekliyor |
| P12 | Yarım JSON satırı | Politika söylemiyor | Ayrıştırıcı önceki kayda ekliyor (3 kayıttan 2'si) | a) kendi kaydı · b) önceki kaydın devamı | a beklenen yazıldı; üretim sorusu | source-formats `cache-warmed`, `broken-line` | a uygulanırsa bir kayıt kazanılır | Satır sınıflandırmasında küçük maliyet | Bekliyor |
| P13 | Yalnız boşluk farkı | Politika söylemiyor | Maskeli karşılaştırma farkı göremiyor | a) aynı olay · b) aynı grup, yazıldığı gibi | b beklenen yazıldı | source-formats `backup-completed` | Yok (bugün ayırt edilemiyor) | Yok | Bekliyor |
| P14 | `max_children` sınırı | Etiket sınırdan bağımsız | 100 değer hiç birleşmiyor, 101 değer tek küme | a) koru · b) sınır altını etiketten çıkar | a | second-pass `spd.missing-tenant-100`, `spd.rejected-coupon-99`, `spe.skipped-job-40` (ve kıyas için `spd.unknown-user-101`, `spd.expired-voucher-150`) | a: `sp-ml-002`, `sp-ml-003`, `sp-ml-007` başarısız kalır | Sınırı düşürmek ikinci turu daha sık tetikler: tam ikinci geçiş maliyeti | Bekliyor |
| P15 | Türkçe büyük/küçük harf | Politika söylemiyor; harf duyarlı | Ölçülmedi | a) duyarlı · b) Türkçe kurallarla duyarsız | a; ayrı deney gerekir | — | Bilinmiyor | b: harf dönüştürme maliyeti | Bekliyor |

## 2. 27 başarısız kritik vakanın sınıflandırması

"Kanıt", lab'ın kendi teşhisidir (`runner.rs`): `mask_collision` = farklı grupların kayıtları
maskelendikten sonra aynı metin; `semantic_merge` = beklenen şablonlar yalnız literal token'da
ayrılıyor ve kalıp tam orada `<*>`. `unknown` olanlar için verilen neden **hipotezdir**.
Her vaka 8 sıranın 8'inde başarısız.

| Neden | Vakalar | Sayı | Kanıt düzeyi | İlgili karar |
|---|---|---|---|---|
| **Maskeleme**: anlamsal kod `<NUM>` oluyor | `cl-001`, `cl-002`, `cl-003` (kalıp `HTTP request to <URL> returned status <NUM>`), `cl-032`, `cl-033` (access log durum kodu), `cl-036`, `cl-037`, `cl-038` (`SQLSTATE[<NUM>] code <NUM>`) | 8 | Kanıt (`mask_collision`) | P01 (`cl-038` ayrıca P08) |
| **Maskeleme + token genelleştirme**: kod `<NUM>`, JSON gövdesi `<*>` | `cl-030`, `cl-031` (`status code <NUM>: <*>`) | 2 | **Hipotez** (`unknown`; maskeli metinler farklı, birleştirme Drain'in) | P01, P04 |
| **Maskeleme + token genelleştirme**: SQLSTATE token'ı `<*>`, sürücü kodu `<NUM>` | `cl-034` (`after <*> (<NUM>)`) | 1 | **Hipotez** (`unknown`) | P01 |
| **Drain benzerliği / token genelleştirme**: anlam değiştiren tek kelime `<*>` | `cl-013`, `cl-022`, `cl-023`, `cl-027`, `cl-046`, `cl-047`, `cl-054`, `cl-057` (`Session <UUID> <*> for user`), `cl-028`, `cl-052` | 10 | Kanıt (`semantic_merge`) | P02, P08, P09 |
| **Drain benzerliği, uzun mesaj**: tek kelime, çok yüksek ortak oran | `cl-025`, `cl-056` | 2 | Kanıt (`semantic_merge`) | P03 |
| **Token genelleştirme, kimlik değerleri**: kuyruk adı / istisna sınıfı `<*>` | `cl-048`, `cl-049` (`failed on queue <*> <*>`) | 2 | Kanıt (`semantic_merge`) | P06, P07 |
| **JSON yapısı**: boşluklu JSON'da `rule` değeri `<*>` | `cl-021` | 1 | Kanıt (`semantic_merge`) | P05 |
| **JSON yapısı + kısa mesaj eşiği**: anahtar kümesi farklı tek token'lık gövde, aynı olay iki kümeye bölünüyor | `ml-032` | 1 | **Hipotez** (bölünme `unknown`): 3 token'da 2/3 benzerlik, eşik 0,7 | P04 |
| **Toplam** | | **27** | 23 kanıt, 4 hipotez (`cl-030`, `cl-031`, `cl-034`, `ml-032`) | |

Hiçbir başarısızlık sıraya bağlı değil (`order_sensitive` teşhisi yok). Hiçbiri etiket
değiştirerek "düzeltilmemeli": hepsi politika v1'e göre doğru etiketlenmiş görünüyor, ama bunu
bir insan onaylamalı.
