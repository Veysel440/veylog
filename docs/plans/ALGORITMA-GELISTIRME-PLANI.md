# Algoritma geliştirme planı

28 Aralık 2026'da başladı. Bu dosya programın durumunu tutar; yeni bir oturum buradan sürer. `main`
`eb8fe50`'dedir. Birleştirme bekleyen: PR 48 (ani artış güveni) ve `perf/cok-cekirdekli-okuma` (aşama 11).
Süren: `feat/aykiri-secimi` (selden ayrılacak nadir mesajların seçimi) ve `perf/dogrusal-genisletme`
(kalıp genişletmenin doğrusal zamanlı hali).

## Değişmeyen kurallar

- main'de geliştirme yok, force push yok. Birleştirme, etiket ve sürüm yalnızca kullanıcının onayıyla.
- 1 GB ve üstü veri, 5 dakikadan uzun test yalnızca GitHub Actions'ta
  ([nasıl](../CLOUD-TEST-MIMARISI.md)); aynı anda en çok iki koşu, sorun başına en çok iki düzeltme.
- Yeni çalışma zamanı bağımlılığı, dış servis ve gerçek log yok.
- Olağan logda %2'den fazla yavaşlama incelenir, %5'ten fazlası açıkça bildirilir.
- Kanıt olmadan deneysel özellik varsayılan yapılmaz.

## Durum

| Aşama | Konu | PR | Sonuç |
|---|---|---|---|
| 0 | Durum denetimi | — | Bitti |
| 1 | Kayıt sayısından bağımsız bellek | 29 | Bitti; 100 GB'ta 1.372 → 80 MB: [bellek analizi](../BELLEK-ANALIZI.md) |
| 2 | Nadir hataları saklamak | 30 | Bitti; INFO selinde 10.000 kritik hatanın 1.003'ü yerine 9.998'i: [karşılaştırma](../ALGORITMA-KARSILASTIRMA.md) |
| 3 | Tek bir kritik hata | 32 | Bitti; kalan durumlar [aşağıda](#çözülmeyen-durumlar) |
| 4 | Hız | 24, 35 | 17 Aralık'tan kalan +%5,2'nin en büyük kalemi gizli veri taraması. Denenen hızlandırma ~%0,7, eklenmedi: [neden](../BENCHMARK-RAPORU.md#kalan-yavaşlamanın-nedeni) |
| 5 | Ani artış | 31, 48 | Bitti; güçlü etiketin yanlışı %40–51'den önce %9–13'e, sonra %2,3–2,9'a indi (yapay loglar; hedef %5). Çok dalgalı kalıplarda gerçek olayların bir kısmı zayıf denir |
| 6 | Kök neden | 34 | Araştırma bitti, programda yok: [araştırma](KOK-NEDEN-ARASTIRMASI.md) |
| 7 | Anlamsal kodlar | 33 | İstisnanın HTTP durumu ayrılıyor. Mesajdaki kodlar kapalı: işlemci süresi +%14 (250 MB, yerel), kazancı kanıtlanmadı |
| 8 | Laravel doğruluk laboratuvarı | 33 | Bitti: 23 aile, 85 hata, ayar ve değerlendirme seti ayrı: [doğruluk](../DOGRULUK-RAPORU.md) |
| 9 | Ölçüm matrisi, 100 MB – 100 GB | 28, 35 | Bitti; [100 GB'ta süre](#100-gbta-süre) düzeltildi |
| 10 | Kararlılık | 35 | Bitti; 30 ve 120 dakika temiz: [kararlılık](../KARARLILIK-RAPORU.md) |
| 11 | Birden çok çekirdek | açık | 4 çekirdekte süre %45–62 kısalır, 100 GB 390 sn; raporlar aynı: [ölçümler](../BENCHMARK-RAPORU.md#birden-çok-çekirdek) |

Birleştirmeden önce iki bağımsız kod incelemesi altı hata buldu (uzun mesajlarda süre, artış etiketi, sayının bir
eksilmesi, ayrılan mesajların belleği, sınırdan sonra yanlış satır, hafıza başlığının sayısı). Her biri önce düşen
bir testle düzeltildi.

## 100 GB'ta süre

PR 29'dan sonraki sürüm 100 GB'ta üç koşuda da daha yavaş çıktı: +%1,9 (yalnız PR 29), +%4,1 ve +%9,7 (hepsi birlikte). 10 GB'ta
sekiz dizilişin ortancası +%0,7, 500 MB'ta +%0,5.

- Tek tekrarlı koşularda önceki sürüm hep önce çalıştı. Sırası ters koşuda da yeni sürüm yavaştı: süre +%2,5, işlemci
  +%3,5 (`hacim-100-202612282004-8dfe39`). Yavaşlama ölçümden değil, programdandı.
- Kayıt sütunları tek başına, yerelde, 300 milyon kayıtla ölçüldü: özetleme yazarken kayıt başına ~11 ns pahalı,
  sonda okurken ~11 ns ucuz. 100 GB'ta en çok ~10 sn eder; görülen fark 19–61 sn.
- Düzeltme: kayıtlar önce yazılıp dolan parça sonra özetlenmek yerine, geldikleri anda özete eklenir. Rapor değişmez
  (196 çıktının 196'sı aynı). İki tekrarda, iki sırada da ölçüldü: süre −%0,8, işlemci −%0,3, bellek 1.372 → 80 MB
  (`hacim-100-202612290738-b3588d`).
- Nedenin ne kadarının bu olduğu ayrıca ölçülmedi; bilinen, düzeltmeden sonra farkın kalmadığıdır.

## Çözülmeyen durumlar

| Durum | Neden |
|---|---|
| On kelimenin yalnızca sonuncusu farklı (`… zamanında yanıtlanmadı` / `reddedildi`) | Benzerlik eşiği (0,7) aşılır; eşiği yükseltmek olağan logları böler |
| Benzersiz kelimeli büyük bir ERROR selinde bir kez görülen ERROR | Metinde ayıran bilgi yok |
| Çok satırlı yığın izleri ve bellek sınırı dolmuş selde 10.000 nadir hata | Mesajlara bütçede yer kalmıyor (1.003 ve 2.203'ü korunuyor) |
| `--safe` raporda gizlenen durum kodları okurken bellek harcar | Yalnızca sınıra ulaşan logda `<OTHER>` sayısını etkileyebilir |

## Bekleyen kararlar

| Karar | Öneri |
|---|---|
| `[previous exception]` satırını raporda göstermek | Evet: logun kendi yazdığı bağdır, tahmin değildir ([K1](KOK-NEDEN-ARASTIRMASI.md)) |
| 0.4.0 sürümü | Aşağıda |

## Sürüme hazırlık

| Koşul | Durum |
|---|---|
| Testler | 1.134 test geçti; Clippy ve biçim temiz |
| CI | Linux, macOS, Windows, biçim ve en düşük Rust sürümü geçti (`a548d33`) |
| Doğruluk | 61 senaryoda gerileme yok |
| Bellek ve kararlılık | 100 GB'ta 80 MB; iki saatlik izleme temiz |
| Hız | Önceki `main`'e göre 10 GB'a kadar fark %2'nin altında, [100 GB'ta](#100-gbta-süre) −%0,8 |
| Belgeler | README, kullanım belgeleri ve raporlar güncel |
| Sürüm numarası | `Cargo.toml` 0.4.0; yayımlanan son sürüm 0.3.0 |

Kod sürüme hazır görünüyor; bilinen açık bir teknik engel yok. Sürüm
çıkarılırsa önce CHANGELOG'daki `[Unreleased]` ile hiç yayımlanmamış `[0.4.0]` tek başlıkta birleştirilmelidir.
Etiket ve yayın kullanıcının kararıdır.
