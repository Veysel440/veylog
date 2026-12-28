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
| 10 | 30–120 dakikalık kararlılık | `test/uzun-sureli-kararlilik` (PR 28'in üstünde) | Betik yazıldı (`scripts/bulut/kararlilik.py`), uzak makinede henüz hiç denenmedi |

## Kaldığımız yer (28 Aralık 2026)

| PR | Dal | Not |
|---|---|---|
| 28 | `test/diger-siniri` | Test altyapısı |
| 29 | `feat/sabit-bellek` | main'e doğrudan |
| 30 | `feat/nadir-hata-v2` | main'e doğrudan |
| 31 | `feat/adaptif-anomali` | 29'un üstünde; önce 29 |
| yok | `feat/tekil-kritik-hata` | 30'un üstünde |
| yok | `feat/istisna-ayrimi` | main'den; `test/laravel-dogruluk` içinde |
| yok | `feat/anlamsal-kodlar` | Kapalı deneysel özellik; PR açılmayacak, kanıt yetmedi |
| yok | `test/birlesik` | Deneme: 29, 30, 31 ile iki PR'sız dalın hepsi birlikte. Bütün testler geçti |

Birleştirme kullanıcının onayını bekler. 29 ile 30 `src/depo.rs`'te yalnızca testlerde, 29 ile `istisna-ayrimi`
CHANGELOG'da çakışır; ikisinin çözümü `test/birlesik` dalındadır.

Sıradaki adımlar:

1. Süren bulut koşusu yok; hız sonuçları (500 MB, taban `28a3807`):
   - `hiz-202612281459-be35e2`, `istisna-ayrimi`: süre −%0,6 ile −%1,5, talimat +%0,2–0,3; selde bellek 228 → 242 MB.
   - `hiz-202612281459-d21846`, `tekil-kritik-hata`: süre +%2,2 ile +%2,8, talimat aynı. %2 sınırının biraz üstünde,
     incelenecek. Talimat aynıyken süre farkı makineden makineye değişiyor (5. adım).
2. `tekil-kritik-hata` (tabanı 30'un dalı) ve `istisna-ayrimi` için PR aç.
3. `kararlilik-30` profilini `test/uzun-sureli-kararlilik` dalından, `test/birlesik` sürümüyle başlat; betik
   çalışırsa `kararlilik-120`.
4. `test/birlesik` ile ölçüm matrisi (1, 10, 100 GB).
5. Hız: aynı talimat sayısıyla kalan yavaşlamanın nedeni. Sonra kök neden araştırması ve prototipi.

## 0. Denetimin bulguları

- Açık tek PR 28'dir (`test/diger-siniri`): yalnızca test altyapısı ve belge. Yarım kalmış bulut görevi yok.
- Ana klasörde (`feat/anlamsal-kodlar-varsayilan`) commit edilmemiş 15 dosya var. **Silinmemeli.** İçerik:
  anlamsal kod tespitinin düzeltmeleri ve testleri. main'de yoktur, değerlidir. Bir kopyası `feat/anlamsal-kodlar` dalında main'e uyarlandı.

## 3. Açık durumlar

| Durum | Neden kayboluyor |
|---|---|
| On kelimenin yalnızca sonuncusu farklı (`… zamanında yanıtlanmadı` / `reddedildi`) | Benzerlik eşiği (0,7) aşılır |
| Benzersiz kelimeli büyük bir ERROR selinde bir kez görülen ERROR | Metinde ayıran bilgi yok; çözülemez sayılıyor |
