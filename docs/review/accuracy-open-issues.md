# Accuracy Lab — açık teknik işler (Faz 01.1 sonrası)

**25 Aralık 2026 güncellemesi** — Aşağıdaki tablo Faz 01.1 sonundaki durumu gösterir.
O3, Faz 02B'de eklenen `raw_parsed_messages` ile giderildi. Test artık her senaryodaki
ham mesajları sırayla da denetliyor. O2 giderildi: bir JSON kaydından sonra gelen,
`{"message"` ile başlayan ama geçerli JSON olmayan satır kendi kaydıdır (P12, a seçeneği).
`broken-json` örneğinde üç kayıt da okunuyor. O5 giderildi: kapı bütün metrik paylarını birleşme, bölünme ve şablon
listelerinden, veri setinin grup boyutları ve şablonlarıyla yeniden hesaplıyor
(`numerators_are_recomputed`, `findings_that_do_not_fit`). P12'nin koşullu v1 onayı kaynak biçimi veri setini kapsamıyor.
O4 giderildi: source-formats baseline'ı lab baseline'larıyla aynı belgeye (`environment`,
`payload_sha256`, `review_record`) ve aynı kurallara geçti (`provenance.rs`,
`a_wrong_baseline_is_refused`). Etiketleri incelenmediği için REVIEW_PENDING kalıyor.
v1 kabul kaydı için [kabul prosedürüne](accuracy-baseline-acceptance.md) bakın.

**Faz 01.1 sonunda:** Kayıt altına alındı, hiçbiri başlatılmadı. Bu görevde yeni bir üretim algoritması
veya büyük bir refactoring yapılmadı. Faz 02A başlatılmadı.

| No | Başlık | Kanıt | Etki | Önerilen sonraki adım | Kapsam |
|---|---|---|---|---|---|
| O1 | **Cardinality Threshold Discontinuity** | second-pass-v1: 100 farklı değer 100 küme, 101 farklı değer 1 küme; sekiz sırada da aynı | Sınırın hemen altındaki bir olay, değer sayısına göre tek satır ya da yüzlerce satır olarak raporlanıyor | Davranışı ölçen deneyler hazır. Bir değişiklik (eşik, kademeli genelleştirme) ancak P14 kararından sonra ve ayrı bir fazda | Üretim (Drain); Faz 02 adayı |
| O2 | Bozuk JSON satırı önceki kayda ekleniyor | source-formats-v1 `broken-json`: 3 kayıttan 2'si bulunuyor | Yarım yazılmış bir satır, kendinden önceki kaydın devam satırı sayılıyor; sayımdan düşüyor | P12 kararı. Ardından okuyucuda satır sınıflandırma kuralı ve bir regresyon testi | Üretim (okuyucu) |
| O3 | Kaynak biçimi testleri maskeli mesaj karşılaştırıyor | `src/accuracy_source_formats.rs`: depo yalnızca maskeli mesajı tutuyor | Maskelenen bir değerdeki (sayı, adres) ayrıştırma hatası görülmez. Boşluk farkı (P13) ölçülemez | Ham mesajı yalnızca testte okuyan bir yol (ör. okuyucunun kayıt geri çağrısı). Üretim davranışı değişmemeli | Test |
| O4 | source-formats baseline'ının köken ve onay sınırlaması | Baseline'da commit, ağaç durumu ve özet alanı yok; test yalnızca REVIEW_PENDING kabul ediyor | Bu set kabul edilemez durumda | Lab baseline'larındaki `environment`, `payload_sha256` ve `review_record` yapısını bu sete de taşımak | Test |
| O5 | Bazı metrik payları tam doğrulanamıyor | `gate.rs`: exact groups, legacy template ve record grouping için yalnızca payda; rare groups ve singletons için yalnızca pay ≤ payda | Bu metriklerin payında yapılan tutarlı bir oynama, karşılaştırma değişikliği olarak görülür; tek başına geçersiz sayılmaz | Payları birleşme, bölünme ve şablon listelerinden yeniden hesaplamak | Test |
| O6 | REVIEW_PENDING sırasında regresyon sayılmayan metrik düşüşleri kabul ediliyor | `overall_status`: CHANGED + inceleme bekliyor → REVIEW_PENDING (geçer) | Yeni birleşme veya vaka kaybı olmadan F1 düşüşü yalnızca raporlanıyor | Ya baseline kabulü (REVIEWED olunca CHANGED → FAIL) ya da metrik düşüşü için açık eşik (tolerans politikası) | Test / süreç |
| O7 | Windows'ta uzun dosya yolu uyarıları | Commit sonrası `git gc --auto` sırasında `Filename too long`; `git fsck` temiz | Otomatik paketleme yarım kalıyor; `.git/objects/pack` altında geçici dosyalar birikiyor | `git config core.longpaths true` veya depoyu kısa bir yola almak. Geçici pack dosyaları elle silinmemeli; `git gc` ile temizlenmeli | Ortam |

Kaynak: `docs/accuracy-lab-phase-01.1-report.md` bölüm 16 ve bağımsız inceleme.
