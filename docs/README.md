# veylog belgeleri

Programa giriş, kurulum ve seçenekler: [README.tr.md](../README.tr.md) (Türkçe),
[README.md](../README.md) (English). Sürümlerde değişenler: [CHANGELOG.md](../CHANGELOG.md) (İngilizce).

*In English: [benchmarks](benchmarks.md) and [Accuracy Lab](accuracy-lab.md). The other documents are in
Turkish.*

## Kullanırken

| Belge | İçinde ne var |
|---|---|
| [Nasıl çalışır](nasil-calisir.md) | Logdan rapora her adım ve gerekçesi |
| [Karşılaştırma, ani artışlar ve düzenler](karsilastirma-ve-ani-artis.md) | `--karsilastir`, `--ani-artis`, `--duzenli`, `--hafiza`: hesaplar ve sınırları |
| [Log kalitesi](log-kalitesi.md) | `--kalite`: rapor neyi gösteremiyor, loga ne yazmalı, daha görülmemiş kaç hata var |
| [Çıktı biçimleri](cikti-bicimleri.md) | Metin, JSON (bütün alanlar), Markdown, HTML |
| [Sınırlamalar](sinirlamalar.md) | Neyi yapamaz, neden |

## Ölçümler

| Belge | Hangi soruya yanıt verir |
|---|---|
| [Benchmark raporu](BENCHMARK-RAPORU.md) | Ne kadar hızlı, süre nereye gidiyor? |
| [Bellek analizi](BELLEK-ANALIZI.md) | 100 GB'lık bir log kaç MB ister? |
| [Doğruluk raporu](DOGRULUK-RAPORU.md) | Hataları ne kadar doğru ayırıyor, hangileri kayboluyor? |
| [Kararlılık raporu](KARARLILIK-RAPORU.md) | Saatlerce açık kalınca ne oluyor? |
| [Benchmarks](benchmarks.md) (İngilizce) | `cargo bench` nasıl çalıştırılır; 0.3.0'dan beri tek tek değişiklikler |

## Geliştirirken

| Belge | İçinde ne var |
|---|---|
| [Tasarım kataloğu](tasarim-katalogu.md) | HTML raporun ve `--arayuz`ün görünüm kuralları |
| [Bulut test mimarisi](CLOUD-TEST-MIMARISI.md) | Büyük ve uzun testler GitHub Actions'ta nasıl çalışır |
| [Algoritmaların matematiği](ALGORITMA-MATEMATIK-RAPORU.md) | Her algoritmada ne kanıtlandı, ne ölçüldü, ne bilinmiyor |
| [Kani ile doğrulama](KANI-DOGRULAMA.md) | Hangi küçük fonksiyonlar, hangi sınırla bütün girdiler için denetlendi |
| [Accuracy Lab](accuracy-lab.md) (İngilizce) | Kümelemeyi ölçen laboratuvar, Loghub sonuçları |
| [Algoritma karşılaştırması](ALGORITMA-KARSILASTIRMA.md) | Nadir hatalar için denenen ve seçilen yöntemler |
| [Geliştirme planı](plans/ALGORITMA-GELISTIRME-PLANI.md) | Ne bitti, ne kaldı, hangi kararlar bekliyor |

## Araştırma ve tasarım kayıtları

Yazıldıkları günü anlatır, sonradan güncellenmezler.

- [Algoritma araştırma raporu](plans/ALGORITMA-ARASTIRMA-RAPORU.md),
  [aynı seviyedeki sel](plans/AYNI-SEVIYE-SEL-TASARIMI.md),
  [kök neden araştırması](plans/KOK-NEDEN-ARASTIRMASI.md),
  [bir kelimeyle ayrılan olaylar](arastirma-farkli-olaylar.md)
- Accuracy Lab: plan [01](plans/VEYLOG-FAZ-01-ACCURACY-LAB.md) ve [01.1](plans/VEYLOG-FAZ-01.1-HARDENING.md),
  rapor [01](accuracy-lab-phase-01-report.md) ve [01.1](accuracy-lab-phase-01.1-report.md),
  [etiket incelemesi](review/accuracy-label-review.md),
  [kritik vakalar](review/accuracy-critical-cases.md),
  [karar tablosu](review/accuracy-policy-decisions.md), [kararların özeti](review/accuracy-policy-decision-summary.md),
  [toplu onay](review/accuracy-bulk-approval-proposal.md), [baseline kabulü](review/accuracy-baseline-acceptance.md),
  [açık işler](review/accuracy-open-issues.md)
- Anlamsal kodlar (deneysel, kapalı): [plan](plans/VEYLOG-SEMANTIC-INTELLIGENCE-ENGINE-V2.md),
  rapor [02A](semantic-intelligence-phase-02a-report.md) ve [02B](semantic-intelligence-phase-02b-report.md)
- [Olay zinciri ve hata yaşam döngüsü](arastirma-zincir-yasam.md): neden yapılmadıkları
