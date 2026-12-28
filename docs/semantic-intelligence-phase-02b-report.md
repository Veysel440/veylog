# Semantic Intelligence — Paket 02B raporu: Structured Context Masking

**Tarih:** 12 Aralık 2026 · **Dal:** `feat/semantic-intelligence-engine`
**Durum:** Deneysel; kullanıcının değerlendirmesini bekliyor. `structured_context` varsayılan
olarak kapalı. Varsayılan motor, CLI çıktısı, kabul edilmiş baseline, v1 verisi, tarihsel
fixture ve gold etiketler değişmedi. Paket 02A'nın (`semantic_codes`) davranışı da birebir aynı
(§11).

Bu raporu yapay zeka hazırladı. Ölçümler bu dalın koduyla, aynı makinede (WSL2 Ubuntu,
x86_64) alındı.

## 1. Başlangıç commit'i

- Başlangıç: `8417664` (Paket 02A deneysel olarak kabul edildi). Çalışma ağacı temizdi.
- Başlangıç ölçümü (kabul edilmiş baseline, 8 sırada aynı):

  | Bölüm | Motor | Precision | Recall | F1 | Başarısız vaka |
  |---|---|---|---|---|---|
  | dev | varsayılan | 0,7117 | 1,0 | 0,8316 | 10 |
  | dev | 02A (`semantic_codes`) | 0,7865 | 1,0 | 0,8805 | 7 |
  | eval | varsayılan | 0,5365 | 0,9881 | 0,6954 | 17 |
  | eval | 02A (`semantic_codes`) | 0,6268 | 0,9881 | 0,7670 | 11 |

- 93 etiketli vakanın 66'sı varsayılan motorda geçiyor; 02A ile 75'i.
- Test sayıları: birim 433, `accuracy` 76, `accuracy_lab` 148 (7 ignored), `cli` 56,
  `semantic_equivalence` 16 (1 ignored).

## 2. Problem

Hedef vakaların kayıp aşaması, üretim adaptörüyle v1 üzerinde gerçek koşularak belirlendi
(02A açıkken ve kapalıyken aynı):

| Vaka | Tür | Kayıp aşaması | Kanıt |
|---|---|---|---|
| cl-021 | cannot-link | Drain genellemesi | `Validation failed: {"field": "email", "rule": "required"}` ve `... "rule": "unique"}`: 6 token'ın 2'si farklı; `"email",` ve `"name",` tırnaklı kelime şekliyle değişken sayılıyor, eşik 0,7·5/6 = 0,58'e iniyor, 4/6 = 0,67 ile birleşiyorlar. Şablon `Validation failed: {"field": <*> "rule": <*>` |
| cl-032, cl-033 | cannot-link | Maskeleme ve Drain genellemesi | `<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" <NUM> <NUM> <*>`: durum kodu sayı olarak maskeleniyor; 200, 404 ve 500 aynı metin. POST 201 de aynı küme (`<IP> <*> <*> HTTP/<NUM>" <*> <NUM> <*>`) |
| ml-032 | must-link | Drain benzerliği | `Order created {"order_id":<NUM>,"user_id":<NUM>}` (7 kayıt) ve aynı olayın `,"coupon":"YAZ10"` eklenmiş hali (1 kayıt): boşluksuz JSON tek token; 3 token'ın 1'i farklı, 2/3 = 0,67 < 0,7. JSON token'ı ne rakam taşıyor (`<NUM>` maskeli) ne de tanınan bir şekli var; fark değişken sayılmıyor |

**Politikalar (docs/review/accuracy-policy-decisions.md):**

- **P04:** boşluksuz bir JSON gövdesi tek bir değişken token. İçindeki olay adı grubu
  bölmez.
- **P05:** boşluklu JSON'da `rule` değeri kimliktir (`required` ≠ `unique`), `field` değildir.
- **P10:** Laravel metin biçiminde sondaki ` {...}` bağlamdır. Ayrıştırıcı onu ayırır ve
  mesaja katmaz.
- **P11:** mesajın ortasındaki JSON mesajın parçasıdır.
- **P12:** bozuk JSON satırı kendi kaydı olmalı; üretim davranışı değiştirilmedi (O2).
- **D044:** v1'de `dev.json.webhook-payload` grubu `order.paid` ve `order.refunded`
  olaylarını birlikte tutuyor. Bu yüzden `event` alanı v1'de **kimlik sayılamaz**: boşluksuz
  JSON'un içine bakılmıyor.

## 3. Alternatifler

| Seçenek | Neden seçilmedi |
|---|---|
| JSON'u ayrıştırıp anahtarları normalleştirmek (sıralamak, değişken anahtarları atmak) ve metni yeniden yazmak | Maskelenmiş metni değiştirir; interning ve örnek kayıt yolu metne dayanıyor. Anahtar adı tek başına kimlik kanıtı değil (şartname). `event` değerini metinde tutmak D044'ü bozar |
| Boşluksuz JSON token'ını maskede `<*>`/`<JSON>` yapmak | Metne işaret ekler (02A'da reddedilen işaret enjeksiyonu riski) ve `order-snapshot` gibi gruplarda beklenen şablonu bozar |
| Benzerlik eşiğini düşürmek | Bütün aileleri etkiler; `Order created` ile `Order deleted` da birleşir |
| `rule` gibi alanları anahtar listesiyle değil, değerin biçimine bakmadan korumak | `"rule": "7days"`, `"rule": "two words"` gibi değerler kimlik olmamalı |
| Access log durumunu 02A'nın HTTP kuralına eklemek | 02A kabul edildi ve dondu; davranışının değişmemesi isteniyor. Ayrı bir ayar, iki paketin ayrı ölçülmesini sağlıyor |
| Mevcut `json_okuyucu` ile tam JSON ayrıştırma | Maskeden sonra token artık katı JSON değil (`<NUM>`); ayrıştırıcı reddeder. Yalnızca yapı denetimi gerekiyor (§4) |

## 4. Seçilen algoritma

Yeni deneysel ayar: `drain::Settings::structured_context`, varsayılanı `false`, komut
satırından erişilemiyor. 02A'nın `semantic_codes` ayarından bağımsız; ikisi ayrı ayrı ya da
birlikte açılabiliyor (`Settings::detect()` → `semantic::Detect { codes, context }`).

**1. Bağlam algılama (`src/semantic.rs`, `CONTEXT_RULES`).** 02A'nın kural altyapısı (ön
filtre, `RegexSet`, `Take`) aynen kullanılıyor; kurallar ayrı bir listede:

| Kural | Desen (özet) | Alınan | Tür |
|---|---|---|---|
| Access log durumu | `"METHOD path HTTP/x.y" NNN` (METHOD: GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS, CONNECT, TRACE; sürüm yazıldığı gibi ya da maskeli `HTTP/<NUM>`) | Son 3 bayt, 100–599 | `HttpStatus` |
| JSON olay alanı | `"event"`, `"action"`, `"rule"`, `"type"`, `"status"`, `"error_code"` + `:` + **en az bir boşluk** + tırnaklı ad (harfle başlar, en çok 64 karakter, `A-Za-z0-9_.:-`) | Tırnaklarıyla değer | `ContextField` (yeni) |
| JSON sayısal kod | `"status"`, `"error_code"` + `:` + boşluk + 1–5 rakam | Rakamlar | `ContextField` |

- Boşluk koşulu P04'ü uyguluyor: boşluksuz JSON (`{"event":"order.paid",...}`) tek token ve
  içine bakılmıyor. D044 korunuyor.
- Sürüm sayısı ve boyut/süre kod değil. Durum, yalnızca tırnaklı istek satırının hemen
  ardından geliyorsa alınıyor.
- İki ayar birlikte açıkken önce 02A kuralları çalışıyor; çakışmada 02A kodu kazanıyor.
- Drain guard'ı kodları maskeli metinde arıyor. Bu yüzden access log deseni sürümü iki biçimde
  de kabul ediyor (ilk denemede yalnız `HTTP/1.1` kabul edildiği için guard kodu
  göremiyordu; deney bunu yakaladı).

**2. Korumalı maskeleme (`mask::mask_semantic`).** 02A'nın `mask_with` yolu genelleştirildi:
sayı kuralı, eşleşmesi bulunan bir kodun aralığıyla tam aynı olan sayıyı bırakıyor. Access log
durumu ve `"status": 409` gibi sayısal alanlar böylece korunuyor. Tırnaklı değerlerde rakam
olmadığından maskeleme değişmiyor; onları guard koruyor. `mask_with(m, b)` =
`mask_semantic(m, Detect { codes: b, context: false })`.

**3. Guard.** 02A'nın guard'ı (`Cluster::compatible`) `detect().any()` iken çalışıyor:
`"required"` ve `"unique"` farklı kod olduğundan aynı cluster'a giremiyor; `field` değeri
korunmadığı için genelleşiyor.

**4. Boşluksuz JSON şekli (`src/drain/shape.rs`, `Shape::JsonObject`).** Ayar açıkken, `{` ile
başlayıp onu kapatan `}` ile biten, en az bir anahtarı olan, dizgileri ve kaçışları geçerli, iç
içe nesne/dizileri sırayla kapanan tek bir token "JSON nesnesi" şeklinde sayılıyor. Drain'in
esnek eşiği aynı koddan gelen şekildeki iki farklı token'ı değişken fark sayıyordu (02A
öncesinden beri, `ORDER_CREATED`/`ORDER_FAILED` gibi); JSON nesnesi de bu şekillerden biri
oldu. Böylece anahtar eklenmiş ya da sırası değişmiş bir payload aynı olayın parçası sayılıyor,
ama sabit kelimeler (`created` ≠ `deleted`) eşleşmek zorunda kalıyor.

- Denetim maskeden sonra yapılıyor (`<NUM>` değerlerine izin var), bu yüzden JSON ayrıştırıcısı
  kullanılmadı; yalnızca yapı denetleniyor. Yeni bağımlılık yok.
- Sınırlar: en çok 8 KiB (`JSON_OBJECT_MAX_LEN`) ve 32 düzey (`JSON_OBJECT_MAX_DEPTH`).
  Döngüsel, özyinelemesiz; aşan token sıradan şeklini koruyor.
- Geçersiz kaçış (`\x`, eksik `\u`), kapanmamış dizgi, sırasız kapanış, iki ardışık nesne,
  anahtarsız nesne JSON nesnesi sayılmıyor. Yinelenen anahtarlar önemli değil.
- Ağaç yönlendirmesi (`tree.rs`) şekli eski `token_shape` ile hesaplıyor; yönlendirme
  değişmedi.

## 5. Dosyalar

| Dosya | Değişiklik |
|---|---|
| `src/semantic.rs` | `CodeKind::ContextField`, `Detect`, `find_with`, `CONTEXT_RULES`, `Take::LastQuoted`; `find` artık yalnızca testte (`find_with(_, Detect::CODES)`); 4 test |
| `src/mask.rs` | `mask_semantic`; `mask_with` onun 02A hali |
| `src/drain/mod.rs` | `Settings::structured_context`, `Settings::detect`; guard ve kod tabloları `detect()` ile |
| `src/drain/shape.rs` | `Shape::JsonObject`, `shape_of`, `is_json_object` ve sınırları; 4 test |
| `src/drain/similarity.rs` | `Shapes` ayarı taşıyor; karşılaştırma `shape_of` ile |
| `src/drain/semantic_tests.rs` | 6 Drain testi (ek anahtar, `rule`, access log, D044, ayar bağımsızlığı, ikinci tur) |
| `src/drain/tests.rs` | `Shapes::new` imzası |
| `src/depo.rs` | `maskeli_no` → `mask_semantic(_, detect())` |
| `src/accuracy_parity.rs` | `structured_context_matches_the_store` (iki ayar birleşimi, Monolog JSON satırlarıyla) |
| `src/accuracy_source_formats.rs` | `raw_parsed_messages`: ham mesaj denetimi (§8) |
| `tests/support/accuracy_lab/adapter.rs`, `report.rs` | Ayara göre maskeleme; `structured_context` yalnızca açıkken payload'a yazılıyor |
| `tests/accuracy_lab.rs` | `settings_experiment` ortak gövde; `structured_context_experiment`, `semantic_and_context_experiment` |
| `benches/drain.rs`, `benches/support/workloads.rs` | `semantic` grubunda `context` ve `both` motorları; `structured_context` iş yükü |
| `docs/…`, `CHANGELOG.md` | Belgeler |

`Cargo.toml`, `Cargo.lock`, `tests/data` (v1, baseline'lar, tarihsel fixture, gold etiketler,
kaynak biçimi baseline'ı) **değişmedi**.

## 6. Matematik

Esnek eşik `t·(n − v)/n` (t = 0,7; v = değişken farklar). Şekli aynı, kodu taşıyan iki farklı
token `v`'ye ekleniyor.

- **ml-032** (n = 3): `Order`, `created` eşit; JSON token'ları farklı. Önce: v = 0, eşik 0,7,
  2/3 = 0,67 → ayrı. Şimdi: iki taraf da `JsonObject`, v = 1, eşik 0,7·2/3 = 0,47,
  2/3 ≥ 0,47 → birleşir.
- **Created/deleted** (n = 3): yalnızca `Order` eşit; `created`/`deleted` sıradan kelime (v'ye
  girmez), JSON farkı v = 1. 1/3 = 0,33 < 0,47 → ayrı.
- **cl-021** (n = 6): benzerlik birleşmeye izin veriyor (4/6 ≥ 0,58) ama guard
  `"required"` ≠ `"unique"` olduğu için cluster'ı aday saymıyor. Ayrım eşikten bağımsız.
- **cl-032/033:** durum kodu maskede korunuyor ve guard'a giriyor; 200, 404 ve 500 eşikten
  bağımsız olarak ayrı.

## 7. Karmaşıklık

- **Bağlam algılama:** mesaj uzunluğunda doğrusal. Ön filtre (`HTTP/` ya da altı anahtardan
  biri) geçmeyen mesajlarda desen kümesi çalışmıyor.
- **JSON şekli:** token uzunluğunda doğrusal, tek geçiş; yığın yerine en çok 32 öğelik bir
  `Vec`. 8 KiB'den uzun token hiç okunmuyor (O(1)). Şekil mesaj başına, gerektiğinde ve bir
  kez hesaplanıyor (`Shapes` önbelleği).
- **Guard:** 02A ile aynı, aday başına O(k).
- **Bellek:** yalnızca kod taşıyan mesaj ve cluster'lar için 02A'nın yan tablolarına kayıt.
  Ayar kapalıyken ek bellek yok.

## 8. Önce / sonra

16 koşu (2 bölüm × 8 sıra); her motorda 8 sıranın sonuçları birebir aynı.

| Bölüm | Motor | Precision | Recall | F1 | Exact grup | Strict şablon | Cannot-link | Must-link | Cluster | Yanlış birleşme | Yanlış bölünme | Başarısız |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| dev | varsayılan | 0,7117 | 1,0 | 0,8316 | 0,7308 | 0,4744 | 0,6552 | 1,0 | 66 | 9 | 0 | 10 |
| dev | 02A | 0,7865 | 1,0 | 0,8805 | 0,7692 | 0,6923 | 0,7586 | 1,0 | 68 | 8 | 0 | 7 |
| dev | **02B** | 0,7189 | 1,0 | 0,8365 | 0,7564 | 0,5000 | 0,6897 | 1,0 | 67 | 8 | 0 | 9 |
| dev | **02A + 02B** | 0,7953 | 1,0 | 0,8860 | 0,7949 | 0,7179 | 0,7931 | 1,0 | 69 | 7 | 0 | 6 |
| eval | varsayılan | 0,5365 | 0,9881 | 0,6954 | 0,5634 | 0,4085 | 0,4286 | 0,9375 | 54 | 12 | 1 | 17 |
| eval | 02A | 0,6268 | 0,9881 | 0,7670 | 0,6901 | 0,6620 | 0,6429 | 0,9375 | 60 | 9 | 1 | 11 |
| eval | **02B** | 0,6138 | 1,0 | 0,7607 | 0,6338 | 0,4789 | 0,5000 | 1,0 | 56 | 11 | 0 | 14 |
| eval | **02A + 02B** | 0,7332 | 1,0 | 0,8460 | 0,7606 | 0,7324 | 0,7143 | 1,0 | 62 | 8 | 0 | 8 |

**Düzelen vakalar (16 koşunun hepsinde):**

- 02B tek başına: cl-021 (dev); cl-032, cl-033, ml-032 (eval). Dört hedefin dördü.
- 02A + 02B: 02A'nın dokuz vakası (cl-001, 002, 003, 030, 031, 034, 036, 037, 038) ve 02B'nin
  dört vakası; toplam 13. Geçen vaka 66'dan 79'a çıkıyor.
- Hiçbir motorda önceden geçen bir vaka bozulmuyor; yanlış bölünme artmıyor.
- **Yeni yanlış birleşme yok:** her koşunun yanlış birleşme grupları baseline koşusununkiyle
  karşılaştırıldı; hiçbir motorda baseline'da olmayan bir grup çifti yok.

**Şablonlar (eval, canonical, 02A + 02B):** access log grupları beklenen şablonla birebir:
`<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" 200 <NUM> <*>`. cl-021 şablonu
`Validation failed: {"field": <*> "rule": "required"}`, ml-032 şablonu `Order created <*>`.

**Legacy set (tarihsel, raporlanıyor, kapı değil):**

| Motor | Cluster | Precision | Recall | F1 | Legacy şablon | Yanlış birleşme | Yanlış bölünme |
|---|---|---|---|---|---|---|---|
| varsayılan | 70 | 0,8994 | 0,8429 | 0,8703 | 0,7385 | 3 | 2 |
| 02A | 71 | 0,9306 | 0,8429 | 0,8846 | 0,8923 | 2 | 2 |
| 02B | 69 | 0,9006 | 0,8534 | 0,8763 | 0,7538 | 3 | 1 |
| 02A + 02B | 70 | 0,9314 | 0,8534 | 0,8907 | 0,9077 | 2 | 1 |

Varsayılan motorun tarihsel sayıları (`legacy_profile_matches_the_historical_test`)
değişmedi.

**Aday payload özetleri:** 02A `0b2b1f3f…` (02A kabulündeki değerle aynı), 02B `4b75d38f…`,
02A + 02B `8aabeb10…`. Hiçbiri baseline adayı olarak yazılmadı.

**Kaynak biçimi: ham ve maskeli ayrıştırıcı denetimi.** Depo yalnızca maskeli mesajı tuttuğu
için kaynak biçimi profili mesajları maskeli karşılaştırıyor ve maskelenmiş bir sayıdaki farkı
göremiyor. Yeni `raw_parsed_messages` testi, gerçek okuma yolunu (deponun tespit ettiği biçim,
`okuyucu::oku`) kullanarak her kaydın mesajını maskelemeden alıyor ve beklenen mesajla bayt
bayt karşılaştırıyor. Ayrıca bu ham mesajların maskesinin, deponun maskeli mesajlarıyla aynı
olduğunu doğruluyor.

| Senaryo | Kayıt | Ham tam | Maskeli tam |
|---|---|---|---|
| trailing-context | 4/4 | 4/4 | 4/4 |
| embedded-json | 3/3 | 3/3 | 3/3 |
| monolog-message | 4/4 | 4/4 | 4/4 |
| monolog-context | 3/3 | 3/3 | 3/3 |
| multiline | 4/4 | 4/4 | 4/4 |
| escaped-quotes | 3/3 | 3/3 | 3/3 |
| broken-json | 2/3 | 1/2 | 1/2 |
| nested-context | 3/3 | 3/3 | 3/3 |
| whitespace | 4/4 | 4/4 | 4/4 |
| **Toplam** | | **29/30** | **29/30** |

Ham ve maskeli denetim arasında fark yok: maskeleme hiçbir ayrıştırma hatasını gizlemiyor.
Tek kayıp O2 (bozuk JSON satırı önceki kayda ekleniyor). Sayılar testte sabitlendi; izlenen
kaynak biçimi baseline'ı değişmedi.

## 9. Kritik vakalar

| Vaka | Beklenen | 02B | 02A + 02B |
|---|---|---|---|
| cl-021 `rule` required ≠ unique | ayrı | ✓ | ✓ |
| cl-032 access 200 ≠ 404 | ayrı | ✓ | ✓ |
| cl-033 access 200 ≠ 500 | ayrı | ✓ | ✓ |
| ml-032 ek anahtarlı aynı olay | birlikte | ✓ | ✓ |
| `order-created` ≠ `order-deleted` | ayrı | ✓ | ✓ |
| `dev.json.webhook-payload` (`order.paid` + `order.refunded`, D044) | birlikte | ✓ | ✓ |
| `eval.json.push-notification` (`"type": "push"`) | tek grup | ✓ | ✓ |
| `dev.json.order-snapshot` | tek grup | ✓ | ✓ |
| `eval.http.client-status-404/500/503` | ayrı (02A) | — (02B HTTP kodlarını korumaz) | ✓ |

Birim ve Drain testleri ayrıca şunları kapsıyor: anahtar sırası değişen payload aynı olay;
`"email",` gibi `field` değerleri genelleşiyor; varsayılan motor cl-021'i ve ml-032'yi eskisi
gibi yanlış birleştiriyor/bölüyor; `structured_context` tek başına 02A kodlarını korumuyor.

## 10. Başarısız vakalar

02A + 02B ile hâlâ başarısız (16 koşuda aynı):

- dev: cl-013, cl-022, cl-023, cl-025, cl-027, cl-028.
- eval: cl-046, cl-047, cl-048, cl-049, cl-052, cl-054, cl-056, cl-057.

Bu vakalar 02B'nin kapsamı dışında (çok satırlı istisnalar, kuyruk/iş adları, doğal dil
varyasyonları; Paket 02C ve sonrası). 02B tek başına açıkken 02A'nın dokuz vakası da başarısız
kalıyor; bu beklenen davranış, çünkü ayarlar bağımsız.

Hedef dışı şablon kaçırmaları: `eval.json.order-deleted` şablonu
`Order deleted {"order_id":<NUM>,"user_id":<NUM>}` (beklenen `Order deleted <*>`): bütün
kayıtların maskeli payload'ı aynı olduğundan genelleşecek bir fark yok. Gruplama doğru.

## 11. Gerilemeler

- **Varsayılan motor:** davranış değişmedi.
  - v1 full kapısı PASS / IDENTICAL, second-pass full kapısı IDENTICAL.
  - CLI, `main` ile karşılaştırıldı: 136 çağrı, 0 fark.
  - `accuracy` testindeki tarihsel sayılar ve kaynak biçimi baseline'ı aynı.
  - Varsayılan kipin komut sayısı 02A commit'ine göre +%0,03 … +%1,06 (§12).
- **02A:** davranışı birebir aynı.
  - Tekrarlanabilir eşdeğerlik betiği, `8417664`'e karşı: `identical: 267210 texts` (29.972
    kodlu metin; kodlar, maskeli metin, Cow türü ve maskeli metindeki kodlar).
  - 02A deneyinin aday payload özeti kabuldeki değerle aynı (`0b2b1f3f…`).
- **02B ve 02A + 02B:** bozulan vaka yok, yeni yanlış birleşme yok, yanlış bölünme azalıyor
  (eval 1 → 0).

## 12. Performans

Bütün ölçümler release build ile, aynı makinede alındı. WSL2'de duvar saati gürültülü olduğu
için (02A raporu §12) karar, komut sayısına (callgrind) dayanıyor; duvar saati ve bellek onu
destekliyor. İki paket ayrı ayrı ve birlikte ölçüldü.

**Komut sayısı (callgrind).** Boru hattı: maskeleme ve Drain, ikinci tur dahil (laboratuvar
adaptörü, deponun yaptığı iş). 20.000 mesaj (high_card 5.000, long 2.000). Regex derlemesi
ölçüm dışında. Milyon komut; yüzdeler aynı dalın varsayılan kipine göre:

| İş yükü | Varsayılan, `8417664` | Varsayılan | 02A | 02B | 02A + 02B |
|---|---|---|---|---|---|
| realistic | 193,34 | 193,41 (+%0,04) | 248,68 (+%28,6) | 204,40 (+%5,7) | 257,66 (+%33,2) |
| semantic_codes | 181,71 | 182,12 (+%0,22) | 279,22 (+%53,3) | 190,59 (+%4,7) | 287,39 (+%57,8) |
| structured_context (yeni) | — | 282,35 | 343,64 (+%21,7) | 448,16 (+%58,7) | 506,61 (+%79,4) |
| repeated | 281,62 | 282,62 (+%0,35) | 324,25 (+%14,7) | 305,43 (+%8,1) | 337,31 (+%19,4) |
| high_cardinality | 119,90 | 121,17 (+%1,06) | 136,44 (+%12,6) | 129,16 (+%6,6) | 140,58 (+%16,0) |
| long_messages | 145,25 | 145,40 (+%0,10) | 177,61 (+%22,2) | 147,27 (+%1,3) | 179,40 (+%23,4) |
| json_heavy | 154,89 | 154,94 (+%0,03) | 176,51 (+%13,9) | 187,60 (+%21,1) | 208,31 (+%34,4) |

- **Varsayılan kip:** 02A commit'ine göre +%0,03 … +%1,06. Kaynak, şekil hesabındaki ayar
  dalı ve `Settings::detect()` denetimi. %5 inceleme eşiğinin altında; davranış aynı (§11).
- **02A kipi:** 02A commit'ine göre +%0,05 … +%1,26 (aynı nedenle). Çıktısı birebir aynı.
- **02B kipi:**
  - Sıradan iş yüklerinde +%1,3 … +%8,1.
  - JSON ağırlıklı iş yükünde +%21.
  - Yapılandırılmış bağlam yoğun iş yükünde +%59.

**02B'nin maliyet profili** (structured_context iş yükü, 02B kipi, varsayılana göre +166 M
komut):

| Kalem | Pay |
|---|---|
| Bağlam algılama (`semantic::search`): regex ön filtresi ve desen kümesi | ~100 M (artışın ~%60'ı). Mesaj başına iki kez çalışıyor: maskeleme için ham metinde, guard için maskeli metinde |
| Guard (`Drain::compatible`, 02A'dan) | ~53 M. Kod taşıyan çok sayıda cluster adayla karşılaştırılıyor |
| `token_codes` (guard'ın kod eşlemesi, algılama dahil) | ~39 M |
| JSON şekli (`is_json_object`) | ilk 25 kalemde yok (ihmal edilebilir) |

Kullanıcının kararıyla kapsamlı performans yeniden tasarımı Faz 03 sonrasına bırakıldı.
Profildeki aday iyileştirmeler:
- algılamayı mesaj başına bire indirmek: maskelemenin bulduğu kodları guard'a taşımak;
- desen kümesini 02A'nınkiyle birleştirmek.

**Duvar saati (criterion, `semantic` grubu, 100.000 mesaj, high_cardinality 20.000; 10
örnek, medyan):**

| İş yükü | Varsayılan | 02A | 02B | 02A + 02B |
|---|---|---|---|---|
| realistic | 76,3 ms | 104,6 ms | 97,3 ms | 112,7 ms |
| repeated | 172,0 ms | 222,3 ms | 198,1 ms | 191,7 ms |
| high_cardinality | 205,1 ms | 199,1 ms | 188,9 ms | 193,2 ms |
| semantic_codes | 63,0 ms | 125,7 ms | 68,7 ms | 123,0 ms |
| json_heavy | 51,8 ms | 69,3 ms | 69,3 ms | 82,4 ms |
| structured_context | 126,1 ms | 185,5 ms | 212,4 ms | 323,9 ms |

Tek oturumluk criterion ölçümü. Gürültü, yön ve büyüklük olarak komut sayısıyla tutarlı değil:
repeated'ta 02A + 02B, 02B'den hızlı; high_cardinality'de varsayılan en yavaş. Bu yüzden
yalnızca büyüklük sırasını gösteriyor.

**Peak RSS** (`VmHWM`, 200.000 mesaj, high_card 50.000; 5 koşunun medyanı). Değerler bütün
test sürecini kapsıyor, girdinin kendisi dahil; yalnızca motorun payı daha küçük, göreli
artışı daha büyük:

| İş yükü | Varsayılan | 02A | 02B | 02A + 02B |
|---|---|---|---|---|
| realistic | 49.796 kB | 51.940 (+%4,3) | 50.620 (+%1,7) | 52.016 (+%4,5) |
| semantic_codes | 43.984 kB | 45.948 (+%4,5) | 44.448 (+%1,1) | 46.180 (+%5,0) |
| structured_context | 52.472 kB | 54.588 (+%4,0) | 62.940 (**+%19,9**) | 64.284 (**+%22,5**) |
| json_heavy | 42.956 kB | 44.168 (+%2,8) | 43.468 (+%1,2) | 44.720 (+%4,1) |
| repeated | 61.504 kB | 64.520 (+%4,9) | 63.472 (+%3,2) | 64.700 (+%5,2) |
| high_cardinality | 36.828 kB | 38.900 (+%5,6) | 37.780 (+%2,6) | 39.140 (+%6,3) |

- **Bağlam yoğun iş yükündeki bellek artışı %10 inceleme eşiğinin üstünde.** Kaynakları:
  - kod taşıyan her ayrı maskeli mesaj için guard'ın kod listesi;
  - kod taşıyan cluster'ların yan tablosu;
  - durum kodları korunduğu için daha fazla ayrı maskeli metin ve cluster.
- Diğer iş yüklerinde artış eşiğin altında.
- Varsayılan kipte ek bellek yok.

## 13. Komutlar

```text
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked --no-fail-fast
cargo +1.88 test --locked --no-fail-fast
cargo test --locked --test accuracy_lab full_profile -- --ignored --exact --nocapture
cargo test --locked --test accuracy_lab second_pass_full_profile -- --ignored --exact --nocapture
cargo test --release --locked --test accuracy_lab semantic_codes_experiment -- --ignored --exact --nocapture
cargo test --release --locked --test accuracy_lab structured_context_experiment -- --ignored --exact --nocapture
cargo test --release --locked --test accuracy_lab semantic_and_context_experiment -- --ignored --exact --nocapture
cargo test --locked --bin veylog raw_parsed_messages -- --nocapture
python3 scripts/semantic-equivalence/compare.py --reference 8417664
cargo bench --bench drain --locked -- semantic
# profil (WSL; release, strip kapalı, satır tabloları açık; ölçüm fonksiyonu dışı sayılmaz):
CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=line-tables-only \
  valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*measure_pipeline*' <test ikilisi> ...
```

Sonuçlar:

- Bütün komutlar 0 ile çıktı. Bir istisna: ilk `fmt --check` yeni bir testin biçimini
  yakaladı; `cargo fmt` sonrası geçti.
- Test sayıları:

  | Takım | Önce (`8417664`) | Sonra |
  |---|---|---|
  | Birim | 433 | 449 |
  | `accuracy` | 76 | 90 |
  | `accuracy_lab` | 148 (7 ignored) | 162 (9 ignored) |
  | `cli` | 56 | 56 |
  | `semantic_equivalence` | 16 (1 ignored) | 20 (1 ignored) |

  `accuracy`, `accuracy_lab` ve `semantic_equivalence` `semantic`, `mask` ve `drain`
  kaynaklarını `#[path]` ile içerdiği için yeni birim testleri o takımlarda da sayılıyor.

- MSRV 1.88 ile aynı sayılar.
- Son doğrulama (12 Aralık 2026):
  - rustfmt, clippy `-D warnings`, stable ve 1.88 testleri geçti.
  - v1 full kapısı PASS / IDENTICAL; second-pass full kapısı IDENTICAL.
  - Üretim pariteti testleri (`accuracy_parity`, 6 test) geçti.
  - Üç deney:

    | Deney | Bozulan vaka | Düzelen vaka | Aday özeti |
    |---|---|---|---|
    | 02A | yok | 9 | `0b2b1f3f…` |
    | 02B | yok | 4 | `4b75d38f…` |
    | 02A + 02B | yok | 13 | `8aabeb10…` |

  - Eşdeğerlik betiği `8417664`'e karşı: 267.210 metin birebir aynı.
  - CLI, `main` (`20bb5df`) ile: 136 çağrı, 0 fark (stdout, stderr, çıkış kodu).
  - `main`'e göre `tests/data`, `Cargo.toml` ve `Cargo.lock` değişmedi.
  - `git diff --check` temiz.
- **Ortam notu, branch:** Uygulama arayüzü bu oturumda branch olarak
  `feat/accuracy-lab-hardening` gösterebilir (birleşmiş PR #3'e bağlılık; 02A raporu §13).
  Yerel git `feat/semantic-intelligence-engine` üzerinde.

## 14. MSRV ve bağımlılıklar

- MSRV 1.88 korunuyor; yeni dil özelliği kullanılmadı.
- Yeni runtime bağımlılığı yok: yalnızca mevcut `regex`. JSON yapı denetimi elle yazıldı;
  `json_okuyucu` maskeli token'ı (katı JSON değil) okuyamayacağı için kullanılmadı.
- `Cargo.toml` ve `Cargo.lock` değişmedi.

## 15. Güvenlik ve kenar durumlar

Testle kapsananlar:

- **Ayrıştırıcı güvenliği (`is_json_object`):**
  - En çok 32 düzey; 10.000 düzeylik token özyinelemesiz reddediliyor.
  - En çok 8 KiB; daha uzunu okunmuyor.
  - Geçersiz kaçış (`\x`, eksik `\u12`), kapanmamış dizgi, sırasız kapanış (`{"a":[1}`), fazla
    kapanış, ardışık nesneler (`{...}{...}`), anahtarsız nesne, dizi kökü reddediliyor.
  - Tırnak içindeki `}` ve `{`, kaçışlı tırnak ve ters bölü doğru okunuyor.
  - Yinelenen anahtarlar kabul ediliyor (anahtarlar kimlik sayılmadığı için önemsiz).
  - Bozuk UTF-8: token zaten `&str`; okuma yolu geçersiz baytları U+FFFD yapıyor (değişmedi).
- **Kimlik olmayan alanlar:** `"field"`, `"user_id"`, boş değer, boşluklu değer, rakamla
  başlayan değer (`"7days"`), 64 karakterden uzun değer, 5 rakamdan uzun ya da ondalıklı
  `status`, önekli anahtar (`"sub_rule"`).
- **Access log yanlış pozitifleri:** sürüm sayısı, boyut, süre, 3 haneli olmayan sayı,
  tırnaksız istek satırı, tanınmayan yöntem.
- **İşaret enjeksiyonu:** metne bir şey eklenmiyor; günlükte yazılmış `<NUM>` sıradan metin.
  Access log deseninin `HTTP/<NUM>` kabul etmesi, metinde `HTTP/<NUM>` yazılmış bir satırın
  durumunu da kod sayar; bu yalnızca ayar açıkken ve yalnızca 100–599 aralığındaki üç haneli
  sayıyı korur (zararsız).
- **İkinci tur:** değişken pozisyon öğrenilse de `"rule"` değeri ve access log durumu `<*>`
  olmuyor (`context_survives_the_second_pass`); laboratuvar deneyleri de ikinci turla koşuyor.
- **Ayar bağımsızlığı:** 02B tek başına 02A kodlarını korumuyor; 02A tek başına 02B
  alanlarını korumuyor (`find` ile `find_with(_, CODES)` aynı).

## 16. Riskler

- **Performans:** structured context yoğun iş yükünde maliyet inceleme eşiğinin üstünde
  (§12). Kapsamlı performans tasarımı, kullanıcının kararıyla Faz 03 sonrasına bırakıldı.
- **Varsayılana geçiş engelleri (02A'dan devralınan):** `src/okuyucu.rs:394`,
  `src/okuyucu.rs:699` ve `src/rapor.rs:2510` ayardan bağımsız `mask` kullanıyor. 02B de
  maskeli metni değiştirdiği için (access log durumu, sayısal `status`) aynı engel geçerli.
- **`event` kimliği ertelendi:** boşluksuz JSON içindeki olay adları v1'de (D044) kimlik
  değil. v2'de `event` kimliği istenirse payload'ın içine bakan ayrı bir kural ve D044'ün
  yeniden değerlendirilmesi gerekiyor.
- **JSON nesnesi değişken sayılıyor:** aynı sabit metinle başlayıp payload'ı tamamen farklı iki
  olay (ör. `Payload {"a":1}` ve `Payload {"b":"x"}`) artık birleşebilir. Bu P04'ün bilinçli
  sonucu; v1'de yeni yanlış birleşme üretmedi.
- **Anahtar listesi sabit:** `event`, `action`, `rule`, `type`, `status`, `error_code`.
  Başka adlı kimlik alanları korunmuyor; listedeki adla gelen değişken bir değer (ör.
  `"type": "<rastgele ad>"`) grupları bölebilir. v1'de böyle bir vaka yok.
- **O2 açık:** bozuk JSON satırı önceki kayda ekleniyor (P12, üretim davranışı değişmedi).
  Düzeltme ayrıştırıcı mimarisini etkilediği için bu pakette yapılmadı; ham denetim testinde
  sabitlendi.
- **Etiket kaynağı:** v1 etiketleri yapay zeka yardımıyla hazırlandı ve kullanıcı tarafından
  toplu onaylandı.

## 17. Baseline durumu

- İzlenen v1 baseline'ı (`c28bd02f…`, REVIEWED) **değişmedi**; kapı varsayılan motorda
  PASS / IDENTICAL.
- Kaynak biçimi baseline'ı değişmedi; ham denetim ayrı bir testte.
- 02B ve 02A + 02B aday payload'ları yalnızca deney raporlarında
  (`<target>/tmp/accuracy-lab/context-02b/`, `semantic-context-02ab/`). Baseline adayı
  olarak yazılmadı.

## 18. Karar

**Öneri: deneysel özellik olarak kabul; varsayılan yapılmasın.** Karar kullanıcının.

Gerekçe:

- **Hedefler:**
  - 4/4 hedef vaka 16 koşunun hepsinde düzeliyor.
  - Önceden geçen 66 vakanın ve 02A'nın 9 vakasının hiçbiri bozulmuyor.
  - Yeni yanlış birleşme yok; yanlış bölünme azalıyor.
  - 02A + 02B ile geçen vaka 79/93. F1: dev 0,8860, eval 0,8460. Araştırma hedefleri dev
    0,90 ve eval 0,85; ikisi de az farkla tutmuyor. Kalan 14 vaka Faz 03'ün hedefleri.
- **Güvenlik:**
  - Varsayılan motor, CLI ve baseline değişmedi.
  - 02A birebir aynı.
  - Yeni bağımlılık yok; MSRV 1.88.
- **Kabul öncesi bilinmesi gerekenler:**
  - Bağlam yoğun iş yükünde maliyet yüksek: +%59 komut, +%20 peak RSS. Bu %10 bellek
    eşiğinin üstünde. Sıradan iş yüklerinde ise +%1–8 komut ve +%1–3 bellek.

> **Güncelleme (27 Aralık 2026):** Aşağıdaki 1., 3. ve 5. engeller giderildi, 2. engel azaltıldı
> (bkz. 02A raporu, §16). 4. ve 6. duruyor. Kullanıcının kararıyla ayarlar kapalı kalıyor.

**Varsayılana geçiş engelleri** (hiçbiri bu pakette yapılmadı):

1. 02A'nın maskeleme ayarı uyumsuzluğu (`okuyucu.rs:394`, `okuyucu.rs:699`, `rapor.rs:2510`).
   02B de maskeli metni değiştirdiği için aynı engel geçerli.
2. Performans ve bellek (§12): algılamanın mesaj başına bire indirilmesi Faz 03 sonrasına.
3. 02A teknik borcu: `User 404 Not Found` yanlış pozitifi.
4. `event` kimliği ve D044: v2 kararına bağlı.
5. O2: bozuk JSON satırı.
6. Baseline: iki ayar açıkken yeni bir aday ve onun ayrı kabulü.

Bu paket burada durdu. Push, merge, release, tag ya da yayın yapılmadı.
