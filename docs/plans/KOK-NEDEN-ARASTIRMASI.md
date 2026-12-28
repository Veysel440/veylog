# Kök neden araştırması

Tarih: 28 Aralık 2026. Taban: `main` (`28a3807`). Programa hiçbir şey eklenmedi; bu bir araştırma ve
prototiptir ([scripts/arastirma/kok-neden.mjs](../../scripts/arastirma/kok-neden.mjs)).

## Kısa sonuç

1. **Zaman yakınlığından "neden" çıkarılmamalı.** Prototipte kurulan bağların yalnızca %19–21'i
   doğruydu. Asıl neden loga hiç yazılmadığında bu yöntem olayların %95'inde yine de birini suçladı.
2. **Logun kendi yazdığı bağ güvenilirdir.** Laravel, bir hataya yol açan önceki hatayı
   `[previous exception]` satırıyla yazar. veylog bugün bu satırı okuyup atlıyor.
3. **Aynı istek kimliği yararlı ama tek başına yetmez.** Kök önce yazıldığında %96–100 bulundu,
   belirtilerden sonra yazıldığında hiç bulunamadı.
4. **"İlk başlayan" bir neden değil, bir ipucudur.** Kökü ilk sırada bulma oranı %0–39.

**Öneri:** İlk adım olarak yalnızca `[previous exception]` gösterilsin (aşağıda K1). Ötekiler
kullanıcının kararını beklesin.

## Neden yeni bir ölçüm

[Önceki araştırma](ALGORITMA-ARASTIRMA-RAPORU.md) (Ö6) "en erken başlayan"ın kökü ilk üçte %99
bulduğunu ölçmüştü ve bunun iyimser olduğunu yazmıştı. O benzetimde kök hep önce yazılıyordu. Bu
prototip aynı yöntemi zor durumlarda da dener. Bir fark daha var: kök burada başladığı saniyede değil,
400 saniye içinde rastgele anlarda yazılır. Bu yüzden kolay durumda bile oran %99'dan %63–79'a düştü.

## Ölçüm

Her durum 400 yapay gün, 60 olağan kalıp, tohum 2 (yöntemler tohum 1'de yazıldı, sonra
değiştirilmedi). Hücre: kök ilk sırada / ilk üçte. Kayıtların %30'unda istek kimliği, belirtilerin
%5'inde zincir var.

| Durum | Bugünkü tablo | En erken başlayan | Zaman yakınlığı | Aynı istek | Önceki istisna |
|---|---|---|---|---|---|
| Kök önce yazılır | %0 / %0 | %39 / %77 | %61 / %61 | %97 / %97 | %100 / %100 |
| Kök belirtilerden sonra yazılır | %0 / %0 | %4 / %26 | %36 / %36 | %0 / %0 | %100 / %100 |
| İlgisiz patlama daha önce başlar | %0 / %0 | %0 / %61 | %30 / %32 | %96 / %96 | %100 / %100 |
| Saatlik iş olayla çakışır | %0 / %0 | %0 / %61 | %53 / %53 | %99 / %99 | %100 / %100 |
| Kök hiç yazılmaz: yanlış iddia | — | %100 | %95 | %0 | %0 |
| Olay yok: yanlış iddia | — | %4 | %0 | %0 | %0 |

Kurulan bağların doğru olanı: zaman yakınlığı %19, aynı istek %75, önceki istisna %100. Kimlik ve
zincir yoksa son iki yöntem susar, yanlış bir şey söylemez.

## Ölçümün sınırları

- "Önceki istisna"nın %100'ü bir başarı ölçüsü **değildir**: benzetimde zincir doğru yazılır, yöntem
  yalnızca okur. Gerçek loglarda ne sıklıkta bulunduğu bilinmiyor.
- İstek kimliği Laravel'de kendiliğinden yazılmaz; uygulama `Context::add` ya da `Log::withContext`
  ile eklemelidir. Yoksa bu yöntem hiçbir şey bulamaz.
- Sonuçlar yapay verinindir. Mikroservis hataları üzerine bir karşılaştırma, yapay veride alınan sonucun
  gerçek sistemi yansıtmayabileceğini ve nedensellik yöntemlerinin çoğunun rastgele seçime yakın
  kaldığını bildiriyor ([Pham ve ark. 2024](https://arxiv.org/abs/2408.13729)). O çalışma log değil ölçüm
  verisi kullanır.

## Seçenekler

n kayıt, K kalıp, b artan kalıp sayısıdır.

| | Ne yapar | Tür | Zaman | Alan | Yanılabileceği yer |
|---|---|---|---|---|---|
| **K1** | Satırın ayrıntısında "loga yazılan önceki istisna: `PDOException`" | veylog'a özgü, basit | O(n), ayrıştırılan satırlardan | satır başına en çok birkaç sınıf adı | Zincir yazılmamışsa susar |
| K2 | "Aynı istekte birlikte görülenler" | Bilinen (izleme kimliği) | O(n) | istek sayısıyla büyür; sınır gerekir | Kök sonra yazılırsa yön ters çıkar |
| K3 | "Bu olayda ilk başlayanlar" | Bilinen, uyarlanmış | O(n + K log K) | O(K) | İlgisiz patlama; kök yazılmamışsa |
| K4 | Zaman yakınlığından ok çizmek | Bilinen | O(b² · n) | O(n) | Bağların %80'i yanlış: **önerilmiyor** |
| K5 | PC, Granger gibi nedensellik yöntemleri | Bilinen | Kalıp sayısıyla hızla büyür | O(K²) | Prototipte denenmedi; yukarıdaki çalışma yüzünden **önerilmiyor** |

Hiçbiri özgün bir algoritma değildir.

## K1 uygulanırsa

- Metin: "önceki istisna". "Neden" sözcüğü hiçbir çıktıda geçmez.
- Sınıf adı logun bir değeridir: `--safe` raporda gösterilmez.
- JSON'a yeni alan eklenir (`exception.previous`), var olan alanlar değişmez.
- Kabul: Laravel laboratuvarında kesinlik ve duyarlılık değişmemeli, olağan logda süre %2'den fazla
  artmamalı.

## Kaynaklar

- Pham, Ha, Zhang: [Root Cause Analysis for Microservices based on Causal Inference: How Far Are
  We?](https://arxiv.org/abs/2408.13729) (ASE 2024). Sayfanın bir bölümü özet üzerinden okundu.
- Kobayashi ve ark.: [ağ syslog'larında nedensellik](https://www.swlab.cs.okayama-u.ac.jp/~sat/papers/tnsm2018.pdf)
  (TNSM 2018). Metni açılamadı; yalnızca arama özeti okundu, bu rapordaki hiçbir karar ona dayanmaz.
- Laravel: [Context](https://laravel.com/docs/12.x/context), [Logging](https://laravel.com/docs/12.x/logging).
