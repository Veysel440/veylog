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
| 4 | Hız | — | `tekil-kritik-hata`'nın +%2,8'i kodun bellekteki yerinden geliyordu: sekiz dizilişin ortancası −%0,9. 17 Aralık'tan kalan +%5,2 gerçek: en büyük kalem gizli veri taraması. Denenen hızlandırma ~%0,7, eklenmedi (`docs/BENCHMARK-RAPORU.md`, PR 35) |
| 5 | Ani artış | `feat/adaptif-anomali` (1'in üstünde) | Bitti; güçlü etiketin yanlışı ~%45'ten ~%10'a indi, %5 hedefine ulaşılmadı |
| 6 | Kök neden | `arastirma/kok-neden` (PR 34) | Araştırma ve prototip bitti; `[previous exception]` gösterimi kullanıcının kararını bekliyor |
| 7 | Anlamsal kodlar | `feat/istisna-ayrimi`, `feat/anlamsal-kodlar` | İstisnaların HTTP durumu varsayılan olarak ayrılıyor. Mesajdaki kodlar kapalı: işlemci süresi +%14 (250 MB, yerel), laboratuvarda bir hata türü daha ayrılıyor |
| 8 | Laravel doğruluk laboratuvarı | `test/laravel-dogruluk` | Bitti: 23 aile, 85 hata; ayar ve değerlendirme seti ayrı |
| 9 | Ölçüm matrisi | — | 10 ve 100 GB'lık koşular 1. aşamayla başladı |
| 10 | 30–120 dakikalık kararlılık | `test/uzun-sureli-kararlilik` (PR 35, 28'in üstünde) | Bitti: 30 ve 120 dakika temiz (`docs/KARARLILIK-RAPORU.md`, o dalda) |

## Kaldığımız yer (28 Aralık 2026)

**PR 28–35 main'e birleştirildi (`a548d33`); CI'ın beş işi de geçti.** Aşağıdaki tablo birleştirmeden önceki sıradır.

**Açık soru: 100 GB'ta yavaşlama.** Üç koşuda da yeni sürüm yavaş: +%1,9 (yalnız PR 29), +%4,1 ve +%9,7 (birleşik,
`hacim-100-202612281936-968900`, EPYC 9V45: 629 → 690 sn, işlemci +%12,1). 10 GB'ta sekiz dizilişle +%0,7.

- Tek tekrarlı koşularda `main` hep önce, yeni sürüm hep sonra çalışır; makinenin zamanla yavaşlaması farka karışabilir.
  Sırası ters koşu: `hacim-100-202612282004-8dfe39` ("test" eski `28a3807`, "taban" yeni `a548d33`).
- Kayıt sütunları tek başına, yerelde, 300 milyon kayıt: özetleme yazarken kayıt başına ~11 ns pahalı, sonda okurken ~11 ns
  ucuz. 100 GB'ta en çok ~10 sn eder; görülen fark 19–61 sn.
- Yeni sürüm ters sırada da yavaşsa neden bulunup düzeltilecek; değilse ölçüm betiği düzeltilecek. Son rapor bundan sonra.

| PR | Dal | Not |
|---|---|---|
| 28 | `test/diger-siniri` | Test altyapısı |
| 29 | `feat/sabit-bellek` | main'e doğrudan |
| 30 | `feat/nadir-hata-v2` | main'e doğrudan |
| 31 | `feat/adaptif-anomali` | 29'un üstünde; önce 29 |
| 32 | `feat/tekil-kritik-hata` | 30'un üstünde; önce 30 |
| 33 | `feat/istisna-ayrimi` | main'e doğrudan; `test/laravel-dogruluk` içinde |
| 34 | `arastirma/kok-neden` | main'e doğrudan; yalnızca belge ve prototip |
| 35 | `test/uzun-sureli-kararlilik` | 28'in üstünde; önce 28 |
| yok | `feat/anlamsal-kodlar` | Kapalı deneysel özellik; PR açılmayacak, kanıt yetmedi |
| yok | `test/birlesik` | Deneme: 29–33 birlikte. Bütün testler geçti |

Bulut koşuları (`test/birlesik`, `1377b3f`; taban `28a3807`; betikler `test/uzun-sureli-kararlilik` dalında):

1. `hacim-10-202612281654-0db03b` bitti, kabul edildi. 10 GB, 3 tekrar, EPYC 7763: olağan log 112,2 → 110,9 sn (−%1,2),
   bellek 140 → 79 MB; sel 122,5 → 122,3 sn (−%0,2), bellek 524 → 463 MB. Bütün işler birlikte 10 GB'ta yavaşlatmıyor.
2. `kararlilik-30-202612281654-ddf226` ve `yerlesim-202612281723-0553bb` bitti, kabul edildi.
3. `dogruluk-202612281739-1d913c` (`46537fc`) bitti, kabul edildi: 61 senaryoda gerileme yok.
4. `hacim-100-202612281749-fdaabe` (`46537fc`) bitti, kabul edildi: 1.372 → 80 MB, süre +%4,1 (tek koşu, açıklanmadı).
   `yerlesim-202612281833-4b8e13`: birleşik sürüm 500 MB'ta main'e göre +%0,5, dizilişlerin oynamasının içinde.
   `yerlesim-202612281819-6788b4`: 17 Aralık'a göre main **+%5,2**, talimat +%0,3. Bu yavaşlama gerçek.
   `iz-202612281851-f79839` nedenini önbellek ve dal sayımıyla aradı; `iz-202612281933-ab7d46` aynı soruyu süre örnekleriyle.
   İlkinin yanıtı: önbellek değil; yanlış dallar +%4,6, farkın en çok 2 puanı.
   `yerlesim-10-202612281855-36abfc`: 10 GB'ta +%0,7. 100 GB yineleniyor (`hacim-100`, `46537fc`).
   `kararlilik-120-202612281728-715d5b`: temiz; işlemci süresi iki saatte %12 arttı, main'de de.

Bağımsız kod incelemesi (iki incelemeci, 28 Aralık). Bellek dalında hata bulunmadı. Bulunup düzeltilenler, her biri önce
düşen bir testle (`test/birlesik`: `46537fc`):

| PR | Hata |
|---|---|
| 30 | 350 kelimelik 50.000 farklı kritik mesaj 60 saniyeden uzun sürüyordu; iş sınırıyla 3,7 sn |
| 31 | Logun sonuna kadar süren artış, trafik düz olsa da "trafikle birlikte artıyor" diye zayıf sayılıyordu |
| 31 | Dalga hesabının küsuratı sayıdan bir kayıt düşürebiliyordu |
| 32 | CRITICAL'ların arasındaki az sayıda ERROR da ayrılıyordu; ayrılanların belleği sınırsızdı |
| 33 | Bellek sınırından sonra gelen hata başka bir modelin satırında sayılıyordu |
| 33 | Yeni hafıza dosyasının başlığı, kaydedilen gruplar yerine satırları sayıyordu |

Düzeltilmeyen, küçük: `--safe` raporda gizlenen durum kodları okurken yine de ayrı bellek harcar; yalnızca bellek
sınırına ulaşan bir logda `<OTHER>` sayısını etkileyebilir. Sınıf ve yol uzunlukları main'de de böyledir.

## 0. Denetimin bulguları

- Açık tek PR 28'dir (`test/diger-siniri`): yalnızca test altyapısı ve belge. Yarım kalmış bulut görevi yok.
- Ana klasörde (`feat/anlamsal-kodlar-varsayilan`) commit edilmemiş 15 dosya var. **Silinmemeli.** İçerik:
  anlamsal kod tespitinin düzeltmeleri ve testleri. main'de yoktur, değerlidir. Bir kopyası `feat/anlamsal-kodlar` dalında main'e uyarlandı.

## 3. Açık durumlar

| Durum | Neden kayboluyor |
|---|---|
| On kelimenin yalnızca sonuncusu farklı (`… zamanında yanıtlanmadı` / `reddedildi`) | Benzerlik eşiği (0,7) aşılır |
| Benzersiz kelimeli büyük bir ERROR selinde bir kez görülen ERROR | Metinde ayıran bilgi yok; çözülemez sayılıyor |
