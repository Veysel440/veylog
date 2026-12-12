# VEYLOG — FAZ 01: Accuracy Lab

**Belge:** Teknik geliştirme şartnamesi ve kabul protokolü  
**Proje:** [Veysel440/veylog](https://github.com/Veysel440/veylog)  
**Tarih:** 12 Aralık 2026 · **Revizyon:** 1.0  
**Durum:** Öneri — uygulama ve ölçüm henüz yapılmadı  
**Öncelik:** P0 — algoritmik iyileştirmelerden önce tamamlanması gereken ölçüm temeli  
**Önerilen branch:** `feat/accuracy-lab`  
**Tahmini efor:** 5–10 geliştirici günü; gerçek kapsam başlangıç envanterinden sonra kesinleşir.

## 1. Yönetici özeti

Veylog Accuracy Lab, mevcut maskeleme ve Drain kümeleme algoritmalarının doğruluğunu, sıra duyarlılığını, hata türlerini ve ileride yapılacak değişikliklerin etkisini tekrarlanabilir şekilde ölçen geliştirici odaklı bir test ve deney altyapısıdır. Kullanıcıya yönelik yeni CLI özelliği değildir.

İlk fazın başarısı F1 skorunu yükseltmek değil, skorun güvenilir biçimde hesaplandığını, ölçümün gerçek uygulama davranışını temsil ettiğini ve yeni algoritma geliştirmelerinde karşılaştırılabilir kaldığını kanıtlamaktır. Bu fazda üretim algoritması değiştirilmez. Context-Aware Masking, Weighted Drain, High Cardinality Index ve Privacy Engine ayrı geliştirmelerdir.

**Temel ilke:** Önce doğru ölç, sonra değiştir, ardından aynı protokolle tekrar ölç. Bilinen yanlış birleştirmeler veya bölünmeler bu aşamada gizlenmez ve düzeltilmiş gibi raporlanmaz.

## 2. Mevcut durum ve doğrulanmış başlangıç referansı

12 Aralık 2026 tarihinde erişilebilen `main` kaynakları aşağıdaki mevcut bileşenleri gösteriyor. Yerel çalışma ağacındaki HEAD farklı olabilir; gerçek uygulamadan önce yeniden doğrulanmalıdır.

| Kaynak | Mevcut görev |
|---|---|
| `tests/accuracy.rs` | Mask + Drain test adaptörü, ikinci geçiş, çift bazlı ölçüm, sabit davranış referansı |
| `tests/data/accuracy.txt` | 182 kurgusal mesaj, 65 etiketli grup |
| `docs/benchmarks.md` | v0.3.0 referansları, performans yöntemleri, sonraki optimizasyonların kayıtları |
| `src/mask.rs` | Mesaj maskeleme |
| `src/drain/` | Kümeleme, benzerlik ve token sınıflandırma |
| `src/depo.rs` | Üretim akışı, kayıt sırası, ikinci geçiş ve rapor alt grupları |
| `tests/cli.rs`, `benches/` | Kullanıcıya görünen davranış ve performans testleri |
| `Cargo.toml` | Rust 2024, MSRV 1.88; çalışma zamanı bağımlılığı regex; test bağımlılıkları criterion ve serde_json |

### 2.1 Tarihsel v0.3.0 referansı

| Metrik | Belgelenen sonuç |
|---|---:|
| Mesaj / gerçek grup / bulunan küme | 182 / 65 / 70 |
| Pairwise precision | 0.8994 |
| Pairwise recall | 0.8429 |
| Pairwise F1 | 0.8703 |
| Yanlış birleştirme (küme sayısı) | 3 |
| Yanlış bölünme (gerçek grup sayısı) | 2 |
| Legacy template accuracy | 48 / 65 (%73.85) |

Bunlar depoda yayımlanmış tarihsel değerlerdir, bu belge için yeniden çalıştırılmış sonuçlar değildir. `BASELINE_HEAD` değerleri çalışma öncesinde gerçek komut çıktısından üretilir. Tarihsel değerler ile yeni HEAD karıştırılmaz. Fark görülürse neden araştırılır; test eşiği sessizce değiştirilmez.

### 2.2 Bilinen hata alanları

- Hata durum kodları: 404 ve 500 gibi sayılar aynı maske altında birleşebiliyor.
- Türkçe giriş/çıkış gibi anlamsal karşıtlıklar ve farklı kuyruk adları birleşebiliyor.
- Az sayıda farklı değişken isim içeren örnekler aşırı bölünebiliyor; gömülü JSON da sorunlu olabilir.
- SQLSTATE, sürücü ve cURL kodları beklenen şablonda korunması gereken durumlarda kaybolabiliyor.
- Mevcut değerlendirici her mesaj çiftini dolaşıyor; büyüyen veri setinde bu yaklaşım O(N²).
- Test doğrudan kaynak modüllerini dahil ediyor ve kayıt ayrıştırıcısının sınırlı bir taklidini içeriyor. Bu test, uçtan uca üretim hattıyla otomatik olarak aynı şey değildir.
- Drain sıralamaya duyarlı. Mevcut gruplu fixture sırası tek başına gerçek log karışımlarını temsil edemez.

## 3. Amaçlar, kapsam ve kapsam dışı işler

| ID | Zorunlu çıktı |
|---|---|
| AL-01 | Mevcut test ve referansları koruma, gerçek HEAD envanteri |
| AL-02 | Etiketli, sürümlü, izlenebilir veri seti ve etiketleme politikası |
| AL-03 | Hızlı ve matematiksel olarak doğrulanmış ölçüm motoru |
| AL-04 | Gerçek maskeleme/kümeleme koduna dayanan test adaptörü; üretim akışı parite testleri |
| AL-05 | Deterministik çoklu sıra deneyleri ve hata analizi |
| AL-06 | JSON/Markdown raporları, baseline karşılaştırması ve regresyon kapısı |
| AL-07 | Offline CI smoke testi, tekrar üretilebilir komutlar, bakım dokümantasyonu |

**Kapsam dışı:** yeni Drain kuralları, benzerlik eşiğinin ayarlanması, maskeleme davranışının değiştirilmesi, fingerprint geliştirmesi, üretim CLI komut/JSON şema değişikliği, public library API, TUI, yapay zekâ API'si, dış servis, yeni runtime bağımlılığı, v0.4.0 sürüm yayımlama. Harici büyük veri seti entegrasyonu ve fuzz altyapısı bu fazda zorunlu değil.

## 4. Mimari ve dosya planı

Mevcut yapıya uyum sağla; bu şema öneridir, aynı işi yapan mevcut modül varsa onu kullan. Rust crate'i sırf laboratuvar için kütüphaneye dönüştürme.

```text
veylog/
├── tests/
│   ├── accuracy.rs                   # Tarihsel test; davranışı korunur
│   ├── accuracy_lab.rs               # Yeni test/runner giriş noktası (öneri)
│   ├── support/accuracy_lab/         # Yalnız test/deney kodu
│   │   ├── dataset.rs                # Okuma, doğrulama, ID eşleme
│   │   ├── adapter.rs                # Gerçek mask + Drain çalıştırma
│   │   ├── metrics.rs                # Saf hesaplama
│   │   ├── ordering.rs               # Deterministik deney sıraları
│   │   ├── comparison.rs             # Karşılaştırma ve regresyon kuralları
│   │   └── report.rs                 # Sürümlü rapor
│   └── data/
│       ├── accuracy.txt             # Tarihsel veri seti, değişmez
│       └── accuracy_lab/v1/
│           ├── manifest.json
│           ├── development.jsonl
│           ├── evaluation.jsonl
│           ├── cases.json
│           └── README.md
├── docs/
│   ├── benchmarks.md                 # Yeni yönteme bağlantı
│   └── accuracy-lab.md               # Kullanım, kapsam ve metrik tanımları
└── scripts/                         # Gerekirse ince bir runner/compare wrapper
```

Baseline küçük ve incelemeye elverişli ise `tests/data/accuracy_lab/v1/baseline.json` olarak saklanabilir. Büyük çıktı, performans logları ve geçici raporlar gitignore altında `target/accuracy-lab/` gibi bir dizine yazılır. Paketleme kuralları nedeniyle crate'e dahil olacak yeni dosyaların boyutunu kontrol et.

Veri akışı:

```text
Manifest + labeled records
          -> validate
          -> choose order + strip labels from engine input
          -> actual mask + Drain (default settings, production pass rules)
          -> final assignment per occurrence + final templates
          -> strict ID join with gold labels
          -> metrics + slice/case diagnostics
          -> JSON + Markdown + baseline comparison
```

Saf ölçüm modülü Rust std ile çalışabilir. JSON okumak için zaten dev-dependency olan `serde_json` kullanılabilir. Yeni bağımlılık eklenmesi varsayılan olarak yasaktır. Test kodu ile üretim kodu ayrılır. Üretim modülünde zorunlu erişim değişikliği varsa önce gerekçelendir; `cfg(test)` veya mevcut test içi erişim ile sınırlı tut, davranış değişikliği yapma.

## 5. Veri seti tasarımı

### 5.1 Veri setleri ve hedefler

| Set | İçerik | Kabul hedefi |
|---|---|---|
| legacy | Mevcut 182 mesaj/65 grup | Byte düzeyinde değişmez fixture, mevcut test aynen geçer |
| development | Yeni, sentetik ve elle etiketlenmiş Laravel/Monolog mesajları | En az 240 kayıt, en az 40 grup |
| evaluation | Ayrı şablon aileleri/senaryolar; tuning için kullanılmaz | En az 160 kayıt, en az 30 grup |
| end-to-end parity | Laravel metin ve Monolog JSON örnekleri | En az 12 küçük karşılaştırmalı senaryo (normal, context, multiline, level, exception, second pass dahil) |
| stress | Deterministik üretilen sentetik atamalar ve/veya mesajlar | Metrik motorunda 100k+ kayıt; algoritma stres ölçümü ayrıca |

Sayılar tasarım hedefidir, mevcut veri seti istatistiği değildir. Yalnız tekrarları çoğaltıp hedefi doldurma. Yeni iki sette toplam en az 400 kayıt ve 70 grup; farklı ailelere yayılan pozitif/negatif örnekler. Sık, nadir (2–3 kayıt) ve singleton (1 kayıt) gruplar bulunmalı. Aynı gerçek gruba ait mesajlar development/evaluation arasında bölünmez. Yakın kopyalar ve senaryo aileleri kontrol edilir; mümkünse aile bazında ayrılır. Açık depodaki evaluation seti gerçek kör test değildir; sonraki fazlar bunu dürüstçe "fixed evaluation" olarak tanımlar, bağımsız/genellenebilirlik iddiası için yeni gizli veya bağımsız set gerekir.

### 5.2 Zorunlu kapsama matrisi

| Alan | Aynı grupta tutulması beklenen örnekler | Ayrı tutulması beklenen örnekler |
|---|---|---|
| HTTP | Aynı 404, farklı istek kimliği | 404 / 500 / 503 |
| SQLSTATE | Aynı hata kodu, farklı değer | 23000 / 40001; aynı SQLSTATE içinde farklı sürücü kodları |
| cURL | Aynı kod, farklı host/istek | 6 / 7 / 28 |
| Auth | Aynı login eylemi, farklı ID | login / logout; success / failure |
| Queue | Aynı job hatası, farklı deneme sayısı | Etiketleme politikasına göre farklı queue veya kritik job türü |
| Cache/Redis | Aynı hata, farklı IP | timeout / refused / auth failure |
| UUID/ID | Farklı ID ile aynı anlam | Kimlik benzeri sayının semantik kod olduğu bağlam |
| SQL sorguları | Aynı sorgu şekli, farklı ID | SELECT / UPDATE; anlam değiştiren operasyon |
| Ölçüm | 20ms / 200ms aynı şablon | latency / timeout türü, farklı birimlerin tanımlı politikası |
| Çok dilli/Unicode | Aynı Türkçe mesaj, farklı ID | giriş / çıkış; accepted / rejected |
| JSON payload | Aynı olay, değişken değer | Farklı anlamlı event/action alanı |
| Nadir olaylar | Aynı az tekrarlı hata | Birçok benzer ama farklı singleton |
| Token kenar durumları | Belirlenmiş whitespace/escape davranışı | Literal wildcard vs özel placeholder çakışmaları |
| Uzun mesajlar | Aynı yapı, değişken parametre | Uzun ortak prefix içinde farklı kritik kelime |
| Boş/bozuk girdi | Geçerli boş mesaj politikasına göre | Ayrıştırılamayan satırlar kümeleme gold setinden ayrı; E2E parser testinde ölçülür |

Pozitif/negatif kritik örnekler için `cases.json` ile açık `must_link` ve `cannot_link` ilişkileri tanımla. Önerilen en az 25 negatif, 25 pozitif ilişki; semantik açıdan farklı örnekler tercih edilmeli. Bu fazda bilinen başarısız ilişkiler raporlanır; yeni regresyon kabul edilmez. Başlangıçtaki hataları düzeltmeye çalışma.

### 5.3 JSONL veri sözleşmesi (örnek, gerçek veri değil)

```json
{"record_id":"dev-http-001","group_id":"http-404","message":"Request failed with status code 404","expected_template":"Request failed with status code 404","family":"http-status","tags":["http","semantic-code","critical"]}
{"record_id":"dev-http-002","group_id":"http-500","message":"Request failed with status code 500","expected_template":"Request failed with status code 500","family":"http-status","tags":["http","semantic-code","critical"]}
```

Alan kuralları:
- `record_id`: her kayıt oluşumu için eşsiz, kalıcı ASCII ID; mesaj aynı olsa bile ayrı ID. Satır numarası veya içerik hash'i kayıt kimliği değildir.
- `group_id`: gold küme kimliği; aynı set içinde tek bir beklenen şablonla eşleşir.
- `message`: engine'e girecek tam, maskelenmemiş sentetik mesaj. JSON escaping korunur. Boş string bilinçli test olabilir; eksik/null alan geçersiz.
- `expected_template`: belgelenen canonical şablon sözleşmesine uygun gold değer; mevcut algoritmanın çıktısından türetilmez.
- `family`, `tags`: kapsama, dil, nadirlik ve hata türü analizi için metadata; engine bunları göremez.
- E2E fixture ayrı raw input + occurrence/expected mapping kullanır; continuation/stack satırları bağımsız log kayıtları sayılmaz.

Manifest: `schema_version`, `dataset_version`, split listesi, dosya SHA-256 değerleri, kayıt/grup adetleri, provenance, lisans/izin, etiketleme politikası sürümü, oluşturma tarihi, varsa generator adı ve seed. Hash hesaplama için mevcut OS/CI araçları veya doğrulanmış helper; zorunlu yeni crate yok. Hash'in LF/CRLF etkisini önlemek için dosyaları LF olarak sabitle ve `.gitattributes` uyumunu kontrol et.

Loader fail-closed: duplicate ID, eksik alan, boş grup kimliği, tutarsız template, bilinmeyen case referansı, çapraz split ilişki, bozuk JSON, manifest count/hash uyuşmazlığı ve boş dataset reddedilir. Bilinen UTF-8/escape örneklerinin semantiği korunur.

### 5.4 Etiketleme ve gizlilik politikası

Etiketleme bir geliştiricinin raporda ayrı hata olarak görmek isteyeceği olay tanımına dayanır. Aynı anlamdaki değişken ID/değerleri birleştir; anlam değiştiren eylem, sonuç ve semantik kodları ayır. Job sınıfı, kuyruk adı, severity ve exception fingerprint gibi bağlama duyarlı ayrımlar için politika yaz; mesaj düzeyi ile rapor düzeyi aynı değildir. Belirsiz vakaları ayrı işaretle, değerlendirmeye neden dahil edildiğini yaz; engine çıktısını gold label yapmak yasak. Sentetik örnekler elle gözden geçirilir. İnsan gözden geçirmesi henüz yoksa `REVIEW_PENDING` yaz; bağımsız çift etiketleme yapıldı iddiasında bulunma.

Gerçek production logu, gerçek kullanıcı verisi, token, parola, kurum içi URL veya erişim bilgisi depoya konmaz. `example.test`, dokümantasyon IP aralıkları ve tamamen kurgusal değerler kullan. Geçici raporlarda da mümkünse yalnız ID, kategori ve kurgusal örnekler bulunur. Harici veri setleri sonraki fazda ancak lisans/provenance ve biçim uyumu onaylanarak eklenebilir; LogHub-2.0 Laravel doğruluğunun yerini tutmaz.

## 6. Ölçüm motoru

### 6.1 Birincil metrik: pairwise precision / recall / F1

N adet kayıt oluşumunun gerçek grup `g` ve tahmin edilen küme `c` eşleşmelerinden contingency table oluştur. `n_gc` kesişim sayısı, `n_g` gold grup toplamı, `n_c` tahmin küme toplamıdır.

```text
choose2(n) = n * (n - 1) / 2  (n < 2 ise 0)
TP = Σ_gc choose2(n_gc)
PRED_POS = Σ_c choose2(n_c)
GOLD_POS = Σ_g choose2(n_g)
FP = PRED_POS - TP
FN = GOLD_POS - TP
precision = TP / PRED_POS
recall = TP / GOLD_POS
F1 = 2TP / (2TP + FP + FN)
```

Beklenen hesaplama karmaşıklığı hash map ile O(N), bellek O(dolu kesişim + grup + küme). Sıralı rapor üretiminin ek maliyeti ayrı değerlendirilir. `u128` veya checked arithmetic kullan; taşma, çıkarma alt taşması ve geçersiz count sessizce kabul edilmez. Float sadece oran oluştururken kullanılır. `TP + FP`, `TP + FN` ve kayıt toplamları doğrulanır. Büyük atamaları ikili çift listesine dönüştürme.

Payda sıfırsa metrik `null` / `N/A` ve açıklama. F1 formülü paydası pozitifse hesaplanır (örneğin hiç TP yok ama FP/FN var ise 0). Her ikisi de 0 ise F1 N/A. Legacy testin mevcut sıfır payda davranışını değiştirme; yeni rapor şemasında farkı açıkça belirt. N/A başarı olarak değerlendirilmez. Boş set reddedilir, tek kayıt ve tüm singleton senaryoları test edilir.

### 6.2 Diğer metrikler

| Metrik | Kesin tanım |
|---|---|
| False merge count | Birden fazla gold grup içeren tahmin kümesi sayısı |
| False split count | Birden fazla tahmin kümesine yayılan gold grup sayısı |
| Exact group accuracy | Üye kümesi herhangi bir tahmin kümesiyle tam eşleşen gold grup / tüm gold grup |
| Record grouping accuracy | Tam eşleşen gold gruplardaki kayıt sayısı / N |
| Legacy template accuracy | Gold grubun en çok üyesini içeren tahmin kümesinin final pattern'i expected pattern ile birebir aynıysa hit; eşitlikte en küçük mevcut cluster ID (legacy kuralı) |
| Strict template accuracy | Gold grubu tam eşleşiyor **ve** final şablon birebir aynıysa hit / gold grup |
| Critical case pass rate | Tanımlı must_link/cannot_link ilişkisinin sağlandığı sayı / geçerli case sayısı; iki tür ayrı raporlanır |
| Rare-group exact accuracy | Boyutu 2–3 olan gold grupların exact group accuracy; singleton ayrı |
| B³ precision/recall/F1 | İsteğe bağlı: her kayıt için kesişim / tahmin kümesi veya gerçek grup boyutu; kayıt ortalaması, ardından harmonik ortalama |

Pairwise F1 büyük grupların etkisiyle nadir hataları örtebilir; exact group, rare ve critical case sonuçları zorunlu tamamlayıcıdır. Template metriklerini birbirine karıştırma. Yeni metrik adlarına şema sürümü ver. Template karşılaştırmasında kendiliğinden küçük harfe dönüştürme, whitespace normalize etme ya da placeholder değiştirme yok; format dönüşümü gerekiyorsa açık sürümlü kural olmalı. Final pattern kullan; ekleme anındaki geçici şablon değil.

### 6.3 Doğrulama örneği

Gold: `[A,A,B,B]`; tahmin: `[X,X,X,Y]`. TP=1, FP=2, FN=1, precision=1/3, recall=1/2, F1=0.4; false merge=1, false split=1, exact group=0/2. Bu örneği sabit test olarak kullan.

Ayrıca perfect partition, tamamen birleşik, tamamen bölünmüş, karışık, duplicate message/unique ID, label renaming invariance, singleton, tie, yanlış/eksik/çoklu assignment, 100k kayıt stres ve integer bound testleri. Küçük deterministik rastgele partition'larda O(N²) referans oracle ile TP/FP/FN eşitliği doğrulanmalı (örn. 100 vaka, N≤80). Oracle yalnız testte kalır.

## 7. Engine adaptörü ve üretim paritesi

- Mevcut `mask::mask`, `Clusterer`, `Settings` ve mevcut ikinci geçiş davranışını kullan. Alternatif Drain implementasyonu yazma.
- Her occurrence için eşsiz gold ID, motorun maskeli metin intern ID'sinden ayrı tutulmalı. Aynı masked message farklı kayıt ve gold gruplarda bulunabilir; ikisi de ölçümde sayılır.
- Kayıtları deney sırasıyla motora ilet, unique text cache ve second pass koşulunu mevcut davranışa uygun uygula. Gerekirse `src/depo.rs` üzerinden kod yolunu izleyip final assignment'ı doğrula.
- Final küme ID ve pattern listesi geçerli olmalı. Eksik/fazla/duplicate ID, bozuk cluster referansı veya farklı kayıt sayısı başarısızlık; `zip` ile sessizce kırpma yasak.
- Engine'e gold etiket, beklenen şablon, kritik vaka bilgisi, test split/family verilmez. Her koşu yeni engine; önceki koşudan durum taşınmaz.
- İki katmanı ayrı raporla: (1) message masking + Drain; (2) gerçek parser/store/report akışının küçük parite testleri. Üretim raporu severity ve fingerprint ile bölünebilir, bu yüzden report rows doğrudan Drain cluster ID sanılmaz.
- Uçtan uca küçük örneklerde aynı severity ve fingerprint durumu kontrollü tutulup beklenen occurrence üyelikleri mümkünse gerçek test-only store erişimiyle veya kontrollü fixture'larda çıktı pattern/count karşılaştırmasıyla doğrulanır. JSON raporu kayıt bazlı üyelik sunmuyorsa üyelik varmış gibi uydurma; doğrulanabilen parite seviyesini raporla. Mevcut CLI sözleşmesini sırf bu iş için değiştirme.
- Aynı mesajın sırasının farklı yerlerinde ve second pass sonunda assignment değişebildiği senaryoları özel test et. Üretim davranışı ile adaptör farkı bulunursa düzeltme laboratuvar adaptöründe yapılır; üretim algoritması değişikliği ayrı faza bırakılır.

## 8. Deney matrisi ve deterministik sıra analizi

| Profil | Çalıştırılan sıralar | Amaç |
|---|---|---|
| legacy | Tarihsel orijinal sıra | Mevcut sözleşme |
| smoke | development ve evaluation canonical + sabit seed 42 | Her PR, ağsız |
| full | canonical, reverse, round-robin interleave ve 5 shuffle (42, 1337, 2026, 314159, 8675309) | Sıra duyarlılığı |
| stress | Sentetik assignment ve var olan benchmark workload'ları | Ölçüm maliyeti ve performans sınırları |

Canonical = dosya kayıt sırası; reverse = bunun tersi; interleave = gold grupları stable group ID sırasıyla round-robin (yalnız deney sırası üretiminde etiket kullanılır, engine'e aktarılmaz). Shuffle = sürümlenmiş Fisher–Yates + sabit, platform bağımsız PRNG (ör. mevcut uygun generator veya belgelenmiş xorshift64), seçim yanlılığından kaçın; fixed test vector ve seed kaydı. Rastgele hash map sırası kullanma. Her sıralamanın tüm kayıtları tam bir kez içermesi gerekir. ID join sayesinde deney sırası rapor değerleriyle karışmaz.

Her split ve order için ayrı metrik. Özet: min, median, max, F1 spread = max-min; tanımsız metrik sayısı da gösterilir. Sadece en iyi koşuyu yayımlamak yasak. Canonical dışında aynı sayıları beklemek zorunlu değil; her sıra kendi referansına göre kıyaslanır. Parametre tuning bu fazda yok; gerçek default ayarlar snapshot'ta kaydedilir, farklı threshold deneyleri sonraki faza aittir.

## 9. Rapor sözleşmesi ve hata analizi

`accuracy-report.json` (makine için), `accuracy-report.md` (insan için). Önerilen şema `schema_version=1`:

```json
{
  "schema_version": 1,
  "status": "NOT_RUN",
  "engine": {"commit": null, "dirty": null, "settings": null},
  "dataset": {"version": "v1", "manifest_sha256": null},
  "environment": {"rustc": null, "target": null, "os": null, "profile": null},
  "runs": [],
  "comparison": null,
  "limitations": ["Illustrative schema, not measured results"]
}
```

Her gerçek `runs[]` öğesi: split, order_id, seed (uygunsa), order hash, kayıt/grup/küme adedi, TP/FP/FN, bütün metrikler, per-group/slice sayıları, false merge/split detayları, case sonuçları, first/second pass bilgisi (erişilebiliyorsa), execution status. `NOT_RUN` ile sayısal sıfır ayrı. Tamamlanmış ölçümde zorunlu alanlar null bırakılmaz; payda sıfır veya platform ölçümü yoksa neden ver. Rapor sürümü, dataset hash, ayarlar veya deney protokolü eşleşmiyorsa karşılaştırmayı `INCOMPARABLE` yap; eşdeğer baseline gibi sunma.

Her false merge: ilgili gold grup ID'leri, tahmin kümesi, üye count, kurgusal temsilî mesaj ve case tag. Her false split: gold grup, tahmin küme dağılımı. Template miss: expected/actual final pattern. Hata sınıfları: `mask_collision`, `semantic_merge`, `variable_under_generalization`, `order_sensitive`, `parser_mismatch`, `unknown`. İlk aşamada yalnız kanıt varsa kategori ata; bilinmeyenler `unknown`. Hipotez ve gözlemi ayır. Rapor dizileri stable sort; cluster ID sayısal adları order değişiminde aynı kimlik varsayılmaz. Deterministik metrik payload'ı timestamp, süre ve ortam alanlarından ayrı canonicalize et. Aynı binary, veri ve sıra için iki çalıştırmada canonical payload byte-identical olmalı. Zaman/süre farklı olabilir.

## 10. Baseline, CI ve regresyon kapıları

### 10.1 Başlangıç protokolü

İşe başlamadan `git status --short`, `git rev-parse HEAD`, `rustc -Vv`, `cargo -V` çıktısını kaydet. Mevcut kullanıcı değişikliklerini silme. Testleri çalıştır, gerçek sonuçları kaydet. Tarihsel fixture/test ve demo JSON çıktılarının hash'ini sakla. Yeni evaluator hazır olduğunda legacy veriyi adaptör üzerinden de ölçüp mevcut testin sonuçlarıyla karşılaştır; farklı metrik tanımları varsa ayrı göster. Baseline oluşturma işlemi normal regression testinden ayrılır; test çalıştırmak baseline dosyasını değiştirmez. Yeni v1 setinde gerçek HEAD ölçümünü manuel gözden geçirmeye sun; candidate ile aynı koşuda kendini onaylayan baseline üretme.

### 10.2 Faz 01 kapıları

| Kapı | Beklenen |
|---|---|
| Legacy | 182/65 fixture ve mevcut assertion'lar değişmeden geçer; mevcut HEAD farklıysa sebebi belgelenir |
| Scorer | Oracle ile exact count eşitliği, edge testleri ve 100k+ stres testi geçer |
| Assignment | Her kayıt tam bir kez, sıfır kayıp / fazla / duplicate |
| Determinizm | Aynı input/config/order için canonical payload byte-identical |
| Üretim paritesi | Kontrol edilmiş E2E senaryoları ve mevcut CLI/JSON golden testleri geçer |
| Dataset | Manifest, kapsam ve etiket doğrulaması geçer; privacy ihlali yok |
| Build/CI | fmt, clippy, test, MSRV 1.88 mevcut CI ile uyumlu |
| Runtime | Yeni runtime dependency yok, CLI ve üretim davranışı değişmiyor |
| Baseline | Gerçek ölçüm, metadata, hash ve gözden geçirme kaydı; uydurma sonuç yok |

Bu fazda F1 için +X puan hedefi yok; yeni veri setinde düşük skor başarısız ölçüm anlamına gelmez. Bilinen mevcut başarısızlıklar korunur ve belgelenir. Sonraki fazlar için önerilen default gate: karşılaştırılabilir her split/order'da kritik previously-passing case başarısız olmasın, yeni false merge/split örnekleri incelemesiz kabul edilmesin; F1, precision, recall, strict template ve rare-group değişimleri ayrı raporlansın. Semantik iyileştirmeler onaylı davranış değişikliğiyle baseline güncelleyebilir. Genel F1 artışı kritik bir gerilemeyi otomatik affetmez. Sayısal toleranslar gerçek varyasyon ve hedefe göre bir sonraki fazda belirlenir; deterministik correctness testinde rastgele performans toleransı kullanılmaz.

### 10.3 Çalıştırma ve CI tasarımı

Mevcut doğrulanmış komutlar:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --test accuracy -- --nocapture
cargo +1.88.0 test --locked
```

MSRV komutunu mevcut CI bağımlılık politikası ve kurulu toolchain'e göre doğrula. Eksik toolchain veya ağ engeli varsa NOT_RUN + sebep. Yeni test hedefi için önerilen komutlar (uygulama sonrası doğrulanacak):

```bash
cargo test --test accuracy_lab -- --nocapture
cargo test --test accuracy_lab full_lab -- --ignored --exact --nocapture
```

`full_lab` gerçek test adı ve runner tasarımına uyarlanır; dokümana yalnız çalışan komut yaz. Smoke normal `cargo test` ile veya tek açık CI adımıyla çalışsın, iki kez gereksiz çalıştırma. Full profil yerel/manual workflow; dış ağ ve ücretli servis yok, kurulu/önceden önbelleklenmiş bağımlılıklar yeterli. İlk dependency çözümlemesi için mevcut Cargo davranışı ayrı konudur. CI çıktılarında ham log/secret bulunmaz. Rapor dosyaları test thread'leri arasında çakışmasın: tek orchestrator veya eşsiz temp/output dizini. Normal test source tree'deki tracked baseline'ı yazmaz.

## 11. Performans protokolü

Metrik motoru ve üretim engine performansını birbirinden ayır. Scorer 100k ve mümkünse 1M sentetik assignment'ı ölç; 1M opsiyonel, atama verisi log workload'u değildir. 10k/100k oranını raporla; O(N²) davranış görülürse araştır. Deterministik stress testte integer counts doğrulanır, makineye bağlı mutlak süre CI hard gate değildir. Algoritmik karmaşıklık kod incelemesi ve oracle ile doğrulanır.

Üretim kaynakları değişmediyse mevcut benchmark'ları zorunlu olarak baştan koşmak gerekmeyebilir; davranış paritesi zorunludur. Üretim hot path veya ortak helper değişmişse mevcut Criterion `drain` / `end_to_end` ile before/after; realistic, repeated, high_cardinality profilleri; aynı makine, Rust sürümü, release ayarı, input hash; en az 3 koşu, medyan ve dağılım, peak RSS Linux'ta mevcut araçla. Ölçüm gürültüsünden büyük tekrarlanabilir gerileme varsa merge engeli; örneğin %5 inceleme eşiği olarak kullanılabilir, kesin gate mevcut varyasyona göre onaylanır. Windows'ta GNU time yoksa RSS ölçümü NOT_RUN; sıfır yazma. Debug ve release ölçümleri karşılaştırılmaz. Üretim ölçümü ile rapor oluşturma süresini ayrı tut.

## 12. Uygulama adımları ve görevler

| Adım | İş | Çıkış koşulu |
|---|---|---|
| 01 | Repo envanteri, gerçek HEAD ve test baseline | Başlangıç raporu; blocker listesi |
| 02 | Dataset schema, policy ve validator | Bozuk veri testleri geçer |
| 03 | Development/evaluation etiketleme | Kapsama matrisi ve review durumu |
| 04 | Contingency scorer + oracle | Exact count/edge/stress doğrulaması |
| 05 | Engine adapter + production parity | Mevcut engine ve second pass doğrulanır |
| 06 | Order generator + run orchestration | Seed, order hash, deterministik çıktı |
| 07 | JSON/Markdown + comparator | Gerçek referans ve hata raporu |
| 08 | CI, docs, testler, review | DoD tablosu ve gerçek kanıt |

Mantıksal küçük commit/PR dilimleri önerilir (otomatik commit/push yetkisi verilmiş sayılmaz). Örneğin: dataset schema; metrics; adapter; runner/report; CI/docs. Her adım sonunda ilgili testleri çalıştır. Kullanıcı değişikliklerini geri alma, gereksiz dosya yeniden adlandırma veya mimari refactor yapma.

## 13. Risk kaydı

| Risk | Seviye | Azaltım |
|---|---|---|
| Gold label'ların engine çıktısına göre oluşturulması | Kritik | Önceden politika, insan review, bağımsız evaluation aileleri |
| Test adaptörü üretim davranışından sapıyor | Kritik | Second pass ve kontrollü E2E parite; doğrulanamayanı açıkça belirt |
| Bilinen hataların baseline ile kalıcılaşması | Yüksek | Başlangıç hata listesi; sonraki fazda onaylı baseline değişikliği |
| Sıra duyarlılığının gizlenmesi | Yüksek | Canonical/reverse/interleave/seed seti, en kötü koşu |
| Büyük grupların F1'i domine etmesi | Yüksek | Exact group, rare, singleton, kritik case metrikleri |
| Metrik O(N²) veya overflow | Yüksek | Contingency, checked arithmetic, oracle, stress |
| Hassas veri veya lisans ihlali | Kritik | Tamamen sentetik set; dış veri ayrı izin |
| CI süresinin şişmesi | Orta | Smoke/full ayrımı, gerçek süre ölçümü |
| Rapor nondeterminism / auto-update baseline | Yüksek | Stable sort, canonical payload, manuel baseline onayı |
| Yeni bağımlılık veya MSRV gerilemesi | Yüksek | Mevcut bağımlılıklar, CI/toolchain kontrolü |

## 14. Definition of Done (DoD)

- [ ] AL-01..07 tamamlandı veya açıkça blocker olarak raporlandı; zorunlu blocker varken faz tamamlandı denmez.
- [ ] Legacy fixture ve assertion'lar değişmedi; gerçek başlangıç test sonuçları saklandı.
- [ ] Yeni veri setleri hedef kapsamı sağlıyor, manifest ve strict validator mevcut, kurgusal veri ve review durumu belgeli.
- [ ] Scorer matematiksel testler, oracle, edge ve stres senaryolarını geçiyor.
- [ ] Mask+Drain gerçek kodu kullanılıyor; final assignment / second pass ve üretim paritesi kanıtlandı; sınırlar belgelendi.
- [ ] Smoke ve full profiller çalıştırıldı, her sıra ve split raporlandı; aynı koşuda deterministik metrik kanıtı var.
- [ ] JSON/Markdown raporları, baseline hash/metadata ve karşılaştırıcı mevcut; baseline sessizce güncellenmiyor.
- [ ] Runtime davranışı, output sözleşmesi ve bağımlılıklar korunuyor; mevcut testler geçiyor.
- [ ] fmt/clippy/test/MSRV ve ilgili CI durumu gerçek sonuçlarla belirtiliyor; çalıştırılmayan testler NOT_RUN.
- [ ] Dokümantasyondaki komutlar gerçekten çalışıyor; bilinen hatalar ve sonraki faza aktarılacak maddeler listelendi.
- [ ] Kullanıcı veri etiketi/baseline incelemesi bekleniyorsa `REVIEW_PENDING`; otomatik onay yok.

## 15. Teslim raporu şablonu

Önerilen `docs/accuracy-lab-phase-01-report.md` içeriği:

1. Executive summary ve `PASS / FAIL / BLOCKED / REVIEW_PENDING` durum kararı.
2. Başlangıç HEAD, çalışma ağacı, ortam ve doğrulanmış mevcut dosyalar.
3. Değiştirilen/eklenen dosyalar ve gerekçeleri, kapsam dışı kalanlar.
4. Dataset manifest/hash, grup/kayıt/tags dağılımı, etiket review durumu.
5. Legacy tarihsel / before / after metrikleri; gerçek v1 baseline (split/order ayrı).
6. Bilinen false merge/split, template miss, critical case ve order sensitivity bulguları.
7. Production parity, scorer oracle, stress ve deterministik çıktı kanıtı.
8. Komut, exit code, ilgili çıktı özeti, `PASS/FAIL/NOT_RUN` ve nedeni.
9. Performans ölçümü varsa kapsam, ortam ve medyan; yoksa NOT_RUN.
10. DoD tablosu, riskler, açık işler ve Faz 02'ye geçiş önerisi.

Faz 02 (Context-Aware Masking) yalnız Faz 01'in zorunlu teknik kapıları sağlanıp dataset/baseline geliştirici tarafından kabul edildikten sonra başlar. Weighted Drain ve Privacy Engine ayrı görevler olarak kalır. Accuracy Lab bir güvenlik denetimi veya gerçek dünya doğruluğu garantisi değildir.

## 16. Kaynaklar ve doğrulama sınırı

- [Veylog README / repo](https://github.com/Veysel440/veylog)
- [Mevcut accuracy testi](https://github.com/Veysel440/veylog/blob/main/tests/accuracy.rs)
- [Legacy etiketli fixture](https://github.com/Veysel440/veylog/blob/main/tests/data/accuracy.txt)
- [Benchmark ve doğruluk referansı](https://github.com/Veysel440/veylog/blob/main/docs/benchmarks.md)
- [Üretim store akışı](https://github.com/Veysel440/veylog/blob/main/src/depo.rs)
- [Cargo yapılandırması](https://github.com/Veysel440/veylog/blob/main/Cargo.toml)
- [LogHub-2.0 — gelecekte harici karşılaştırma adayı](https://github.com/logpai/loghub-2.0)

Kaynaklar erişilebilen `main` görünümüne dayanır; bu belge için repo derlenmemiş, benchmark tekrarlanmamış ve tam kaynak denetimi yapılmamıştır. Dosya yapısı, veri seti hedefi, seed listesi ve CI profilleri önerilen mühendislik kararlarıdır. Uygulama sırasında mevcut checkout ve proje kuralları önceliklidir; her sapma gerekçelendirilmelidir.
