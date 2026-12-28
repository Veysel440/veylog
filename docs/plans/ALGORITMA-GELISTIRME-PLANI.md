# Algoritma geliştirme planı

Başlangıç: 28 Aralık 2026, main `28a3807`. Bu dosya programın durumunu tutar; yeni bir oturum buradan sürer.

## Değişmeyen kurallar

- main'de geliştirme yok, force push yok. Birleştirme, etiket ve sürüm yalnızca kullanıcının onayıyla.
- 1 GB ve üstü veri, 5 dakikadan uzun test yalnızca GitHub Actions'ta
  ([nasıl](../CLOUD-TEST-MIMARISI.md)); aynı anda en çok iki koşu, sorun başına en çok iki düzeltme.
- Yeni çalışma zamanı bağımlılığı, dış servis ve gerçek log yok.
- Olağan logda %2'den fazla yavaşlama incelenir, %5'ten fazlası açıkça bildirilir.
- Kanıt olmadan deneysel özellik varsayılan yapılmaz.

## Durum

| Aşama | Konu | Dal | Durum |
|---|---|---|---|
| 0 | Durum denetimi | — | Bitti (aşağıda) |
| 1 | Kayıt sayısından bağımsız bellek | `feat/sabit-bellek` | Bitti; 100 GB'ta 1.372 → 81 MB: [bellek analizi](../BELLEK-ANALIZI.md) |
| 2 | Nadir hataları saklamak | `feat/nadir-hata-v2` | Bitti, bulutta doğrulandı (`docs/ALGORITMA-KARSILASTIRMA.md`, o dalda) |
| 3 | Tek bir kritik hata | `feat/tekil-kritik-hata` (2'nin üstünde) | Bitti, bulutta doğrulandı; açık kalanlar aşağıda |
| 4 | Hız | — | Sırada |
| 5 | Ani artış | `feat/adaptif-anomali` (1'in üstünde) | Bitti; güçlü etiketin yanlışı ~%45'ten ~%10'a indi, %5 hedefine ulaşılmadı |
| 6 | Kök neden | — | Yalnızca araştırma ve prototip; üretime girmeden sunulacak |
| 7 | Anlamsal kodlar | `feat/istisna-ayrimi`, `feat/anlamsal-kodlar` | İstisnaların HTTP durumu varsayılan olarak ayrılıyor. Mesajdaki kodlar kapalı: işlemci süresi +%14 (250 MB, yerel), laboratuvarda bir hata türü daha ayrılıyor |
| 8 | Laravel doğruluk laboratuvarı | `test/laravel-dogruluk` | Bitti: 23 aile, 85 hata; ayar ve değerlendirme seti ayrı |
| 9 | Ölçüm matrisi | — | 10 ve 100 GB'lık koşular 1. aşamayla başladı |
| 10 | 30–120 dakikalık kararlılık | — | Sırada |

## 0. Denetimin bulguları

- Açık tek PR 28'dir (`test/diger-siniri`): yalnızca test altyapısı ve belge. Yarım kalmış bulut görevi yok.
- Ana klasörde (`feat/anlamsal-kodlar-varsayilan`) commit edilmemiş 15 dosya var. **Silinmemeli.** İçerik:
  anlamsal kod tespitinin düzeltmeleri ve testleri. main'de yoktur, değerlidir. Bir kopyası `feat/anlamsal-kodlar` dalında main'e uyarlandı.

## 3. Açık durumlar

| Durum | Neden kayboluyor |
|---|---|
| On kelimenin yalnızca sonuncusu farklı (`… zamanında yanıtlanmadı` / `reddedildi`) | Benzerlik eşiği (0,7) aşılır |
| Benzersiz kelimeli büyük bir ERROR selinde bir kez görülen ERROR | Metinde ayıran bilgi yok; çözülemez sayılıyor |
