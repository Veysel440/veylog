# VEYLOG — FAZ 01.1: Accuracy Lab Hardening & Baseline Integrity

**Belge:** Uygulama planı ve kabul ölçütleri  
**Tarih:** 12 Aralık 2026 · **Branch:** `feat/accuracy-lab-hardening` (başlangıç `97d9684`)  
**Durum:** Uygulandı; insan incelemesi bekliyor (REVIEW_PENDING). Sonuçlar:
`docs/accuracy-lab-phase-01.1-report.md`.

## 1. Amaç

Faz 01'in Accuracy Lab'i ölçüyordu ama kendi kalite kapısını doğrulamıyordu. Eksik veya
yinelenen bir baseline'la "geçti" diyebiliyordu. İnceleme durumlarını tek bir alanda
karıştırıyordu ve Drain'in ikinci turunu hiç çalıştırmıyordu. Faz 01.1 bu boşlukları kapatır.
Üretim algoritmasına dokunmaz ve Faz 02'ye geçmez.

## 2. Değişmez kurallar (özet)

- Üretim davranışı, `src/mask.rs`, `src/drain/`, CLI ve JSON sözleşmesi değişmez; `--fail-on`
  ve güvenlik düzeltmeleri korunur.
- MSRV 1.88 korunur. Yeni runtime veya dev bağımlılığı eklenmez.
- `tests/data/accuracy.txt`, v1 kayıtları ve etiketleri değişmez. Mevcut doğruluk
  assertion'ları gevşetilmez.
- Baseline testlerle otomatik güncellenmez. İnsan incelemesi olmadan hiçbir şey `REVIEWED`
  olmaz.
- Gerçek production logu, ücretli servis veya dış API kullanılmaz. Push, merge ve release
  kullanıcı onayı olmadan yapılmaz.

## 3. Yöntem

Her kusur, düzeltmeden önce eski kodda bir testle veya ölçümle yeniden üretilir. Düzeltme,
yeniden üretimi kalıcı bir teste çevirir. Sıra H01'den başlar ve bağımlılığa göre ilerler:
H06 (JSON okuma) → H01/H02 (kapı ve durumlar) → H05 (ikinci tur) → H09 (köken) → H04 (kaynak
biçimi) → H03/H07/H08 (belgeler) → H10 (bağımsız doğrulama).

## 4. Kapsam ve kabul ölçütleri

| No | İş | Kabul ölçütü |
|---|---|---|
| H01 | Fail-closed baseline kapısı | Kesilmiş, yinelenmiş, eksik metrikli veya vakalı, bilinmeyen split/sıralı, yanlış oranlı ya da özetli baseline'lar smoke ve full profillerini durdurur; her biri adlı bir testle sabitlenir |
| H02 | Ayrı durumlar | `execution`, `dataset_review`, `baseline_review`, `comparison` ve `overall` ayrı raporlanır; durum matrisi (dataset REVIEWED + baseline bekliyor dahil) testli |
| H03 | Baseline geçiş protokolü | Tarihsel v0.3.0, Lab v1 referansı, kabul edilmiş baseline ve aday ayrı tanımlanır; legacy assertion'lar değişmez |
| H04 | Kaynak biçimi fixture'ı | v1'den ayrı fixture; 9 senaryo; ayrıştırıcı metrikleri kümeleme metriklerinden ayrı; yeni maskeleme yok |
| H05 | İkinci tur deney ailesi | Ayrı sürümlü set ve kendi baseline'ı; ikinci turun tetiklendiği assertion'la doğrulanır; sıra farkı dürüstçe raporlanır |
| H06 | Yinelenen JSON anahtarı | std-only, regex'siz tarayıcı; manifest, kayıt, vaka ve baseline dosyalarında reddedilir |
| H07 | Politika v2 karar tablosu | v1 etiketleri değişmez; v2 adayı ayrı belgelenir |
| H08 | İnceleme belgeleri | 583 kayıt ve 149 grubun tamamı, 93 vaka; hiçbir şey `REVIEWED` işaretlenmez |
| H09 | Köken protokolü | Commit, ağaç durumu, veri ve manifest özetleri, protokol, ayarlar, araç zinciri, mimari, matris ve inceleme kaydı; `REVIEWED` için temiz ağaç ve kayıt zorunlu |
| H10 | Bağımsız doğrulama | Bütün komutlar gerçek çıkış kodlarıyla raporlanır; üretim dosyalarının değişmediği hash'le kanıtlanır |

## 5. Teslimatlar

- `tests/support/accuracy_lab/gate.rs`, `json_keys.rs`; `comparison.rs`, `report.rs` ve
  `dataset.rs` sertleştirmeleri; `tests/accuracy_lab.rs` içinde `gate_scenarios`.
- `tests/data/accuracy_lab/second-pass-v1/`, `source-formats-v1/` ve üreteçleri.
- `src/accuracy_source_formats.rs` (yalnızca `#[cfg(test)]`).
- `docs/review/accuracy-label-review.md`, `accuracy-policy-decisions.md`,
  `accuracy-critical-cases.md`; `docs/accuracy-lab.md` ve `CHANGELOG.md` güncellemeleri.
- `docs/accuracy-lab-phase-01.1-report.md`.

## 6. Faz 02A'ya geçiş ölçütleri

Faz 02A, bu fazın kapsamında **başlatılmaz**. Geçiş için:

1. v1 etiketlerinin ve vakalarının insan incelemesi tamamlanmış ve kaydedilmiş olmalı.
2. Politika kararları (`accuracy-policy-decisions.md`, P01–P15) verilmiş olmalı.
3. v1 baseline'ı temiz bir commit'te yeniden üretilmiş ve `review_record` ile kabul edilmiş
   olmalı.
4. Faz 01.1 branch'i kullanıcı onayıyla birleştirilmiş ve CI yeşil olmalı.
