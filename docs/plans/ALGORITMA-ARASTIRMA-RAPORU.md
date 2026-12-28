# Algoritma araştırma raporu

Tarih: 27 Aralık 2026. İncelenen sürüm: `feat/bellek-siniri` dalı, `d48a2f5` (PR 20).

Bu rapor bir öneridir; yazıldığında veylog'un koduna hiçbir şey eklenmemişti, denemeler geçici bir
kopyada yapıldı. Ö1 ve Ö2 sonradan `feat/nadir-hata-koruma` dalında uygulandı; uygulamadaki paylar
prototipten farklıdır (CRITICAL ve üstü 1.000, ERROR 500, ötekiler 250 küme).

## 1. Kısa sonuç

1. **Nadir kritik hatalar bugün kaybolabiliyor ve bunun asıl yeri bellek sınırı değil.** Aynı
   uzunlukta birkaç bin farklı mesaj gelince Drain yaprağı doluyor ve sonraki yeni mesajlar tek bir
   joker satırında (`<*> <*> …`) toplanıyor. 200.000 kayıtlık bir selde 200 nadir CRITICAL hatanın
   yalnızca 6'sı kendi satırında kaldı. `<OTHER>` satırı bundan çok sonra, 512 MB'ta devreye giriyor.
2. **İki küçük değişiklik bunu düzeltiyor:** dolu yaprakta her seviyeye ayrı pay ve yedek belleği
   seviyeye göre kademeli açmak. Prototipte 200 hatanın 200'ü kaldı. Denenen olağan loglarda çıktı
   birebir aynı.
3. **100 GB log işlenebiliyor:** 246,4 milyon kayıt, 21 dakika, en yüksek 1.040 MB bellek. Bu bellek
   hâlâ kayıt sayısıyla büyüyor; sebebi kayıt sütunları.
4. **Ani artış tespiti dakikalık dilimlerde çok yanlış alarm veriyor.** Benzetimde düzgün trafikte
   alarmların yarısı, dalgalı trafikte %90'dan fazlası yanlıştı.
5. Derin öğrenme, dil modeli, yeni bağımlılık ve HyperLogLog değişimi **önerilmiyor**.

### Öncelik sırası

| Sıra | Öneri | Kazanç | Risk | Durum |
|---|---|---|---|---|
| 1 | Dolu yaprakta seviye payı (Ö1) | Nadir hata: 6 → 200 / 200 | Düşük | Prototip ölçüldü |
| 2 | Kademeli yedek bellek (Ö2) | Nadir hata: 147 → 200 / 200 | Düşük | Prototip ölçüldü |
| 3 | Parçalı kayıt sütunları (Ö3) | 100 GB'ta büyüme sıçramasını kaldırır | Düşük | Uygulandı (PR 23): 1.846 → 1.372 MB |
| 4 | `<OTHER>` ve joker satırına tanık (Ö4) | Kaybolanın ne olduğu görünür | Düşük | Uygulandı, [daha basit bir yöntemle](../nasil-calisir.md#bellek-sınırı): `<OTHER>` satırında türler, joker satırında işaret (PR 23) |
| 5 | Ani artışa güven etiketi (Ö5) | Yanlış alarmlar ayrılır | Orta | Uygulandı, [daha basit bir yöntemle](../karsilastirma-ve-ani-artis.md#güçlü-ve-zayıf-artışlar) |
| 6 | "Önce ne başladı?" ipucu (Ö6) | Kök neden ilk üçte: %0 → %99; zor durumlarda [%26–77](KOK-NEDEN-ARASTIRMASI.md) | Orta | Benzetim |
| 7 | Önem puanı (Ö7) | Sıralama | Orta | Tasarım |
| 8 | Paralel okuma (Ö8) | Hız | Yüksek | Yalnızca profil |

## 2. Nasıl ölçüldü

- Bilgisayar: i5-12450H, Windows 11. Bilgisayar başka işler için de kullanılıyordu; aynı ölçüm
  1 GB'ta 6,7 ile 9,2 saniye arasında oynadı. Küçük hız farklarından sonuç çıkarmayın.
- Büyük loglar diske yazılmadı. Sentetik bir blok, her turda bir gün ileri alınarak veylog'un standart
  girdisine verildi. "Olağan" log 121 kalıplıdır. "Sel" logunda her sipariş satırında yeni bir kelime
  vardır.
- **Gerçek veri sınırı:** 1–100 GB ölçümlerinin tamamı sentetik. Gerçek log olarak yalnızca daha önce
  ölçülmüş Loghub sonuçları var (bölüm 3.4). Gerçek bir Laravel logu ölçülmedi.
- Bölüm 4.5 ve 4.6'daki sayılar veylog'dan değil, benim yazdığım benzetimlerden geliyor. Yöntemleri
  birbiriyle karşılaştırmaya yarar; gerçek loglardaki başarıyı göstermez.

- **Prototipin denetimi:** Ö1, Ö2 ve Ö3 birlikte mevcut testlerden geçti (birim 603, doğruluk 118,
  laboratuvar 197, komut satırı 58). Taşma alanının türü değiştiği için bir testin beklentisi yeni
  türe uyarlandı. Uzun süren `full` doğruluk profili prototipte çalıştırılmadı.

## 3. Bugünkü durum

### 3.1 Hız ve bellek

| Senaryo | Kayıt | Süre | Hız | En yüksek RAM | Ayrılan bellek |
|---|---:|---:|---:|---:|---:|
| Olağan 1 GB | 2,5 milyon | 6,7–9,2 sn | 111–152 MB/sn | 30 MB | 25 MB |
| Olağan 1 GB, `--spikes 60` | 2,5 milyon | 13,9 sn | 73 MB/sn | 48 MB | 47 MB |
| Olağan 10 GB | 24,7 milyon | 131,5 sn | 76 MB/sn | 145 MB | 206 MB |
| **Olağan 100 GB** | **246,4 milyon** | **1.267 sn** | **79 MB/sn** | **1.040 MB** | **1.565 MB** |
| Sel 1 GB | 2,5 milyon | 10,6 sn | 95 MB/sn | 112 MB | 118 MB |
| Sel 10 GB | 24,8 milyon | 149,2 sn | 67 MB/sn | 429 MB | 534 MB |

10 GB ölçümleri aynı anda çalıştırıldı. 100 GB sürerken de derleme ve testler çalışıyordu. Bu yüzden
bu üç satırın hızı olduğundan düşük görünür. Sel 100 GB ölçülmedi.

### 3.2 Bellek yönetimi algoritması

Saklanan her mesajın yaklaşık maliyeti toplanır. 512 MB dolunca yeni bir mesaj, benzediği kalıba
yalnızca sayı olarak yazılır. Hiçbir kalıba benzemiyorsa 64 MB'lık yedekten yer alır; yedek de bitince
seviyesinin `<OTHER>` satırına gider.

| | |
|---|---|
| Zaman | Kayıt başına O(1) bütçe işi; sınırdan sonra fazladan bir Drain araması |
| Alan | O(sınır) + kayıt sütunları O(kayıt) |
| Doğru olan | Toplam, seviye ve zaman aralığı sayıları her zaman tam |
| Gerçek RAM | Sınırı aşan sentetik loglarda 379–612 MB. Bütçe bir tahmindir, ölçüm değildir |

Zayıf yanları:

1. **Yedek, ilk gelene veriliyor.** Bir INFO seli yedeği bitirirse sonraki CRITICAL yer bulamıyor.
2. **Kayıt sütunları bütçenin dışında.** Kayıt başına 2–3 bayt. Dizi dolunca iki katı büyüklükte
   yenisine kopyalanıyor. 100 GB ölçümünde RAM 422–631 MB iken en yüksek değer bu yüzden 1.040 MB
   oldu.
3. **Bir kez görülen önemsiz mesajlar yerini sonuna kadar koruyor.**

### 3.3 Drain yaprağı: asıl kayıp noktası

Drain mesajları kelime sayısına ve ilk kelimelere göre yapraklara ayırır. Bir yaprakta 1.000 kalıp
olunca hiçbirine benzemeyen mesajlar tek bir taşma kümesine gider. Bu, zamanı korumak için gerekli;
ancak seviyeye bakmıyor.

200 nadir CRITICAL kalıp, ikişer kez, INFO ve ERROR selinin içinde:

| Sel | Bugün kendi satırında | Bellek sınırına ulaşıldı mı? |
|---:|---:|---|
| 5.000 kayıt | 183 / 200 | Hayır |
| 20.000 kayıt | 53 / 200 | Hayır |
| 200.000 kayıt | **6 / 200** | **Hayır** |

Bu kayıtlar sayılıyor, ama raporda adları görünmüyor ve bir uyarı da çıkmıyor.

### 3.4 Gerçek loglarda doğruluk

14 Loghub kümesinde (her biri 2.000 kayıt) ortalama: kayıt gruplama (GA) 0,857, kalıp gruplama
(FGA) 0,830, metin doğruluğu 0,716 (PA) ve 0,662 (FTA). En kötüsü Proxifier: GA 0,040. Kalıp metni
Drain'in en zayıf yanı. Ayrıntı: [accuracy-lab.md](../accuracy-lab.md).

### 3.5 Süre nereye gidiyor?

Olağan log, 5 ölçümün ortalaması. Ölçme kodu da biraz süre ekliyor:

| İş | Pay |
|---|---:|
| Okuma, ayrıştırma ve rapor | %32 |
| Maskeleme | %22 |
| İstisna ve parmak izi | %18 |
| Drain | %12 |
| Farklı ham mesaj sayacı (HyperLogLog) | %4 |
| Kalan depo işleri | %13 |

Tek bir darboğaz yok. Drain'i iki kat hızlandırmak toplam süreyi en çok %6 azaltır.

## 4. Öneriler

Kısaltmalar: *n* kayıt, *T* dilim sayısı, *K* kalıp sayısı, *S* seviye sayısı (8).

### 4.1 Ö1 — Dolu yaprakta seviye payı (öncelik 1)

Yaprak dolu olsa da her seviye en az 250 kalıp açabilir. Taşma kümesi de seviyeye göre ayrılır.

| Sel | Bugün | Prototip |
|---:|---:|---:|
| 5.000 | 183 / 200 | **200 / 200** |
| 20.000 | 53 / 200 | **200 / 200** |
| 200.000 | 6 / 200 | **200 / 200** |

- **Zaman:** Yaprakta karşılaştırılan kalıp en çok 1.000'den 2.750'ye çıkar. 200.000 kayıtlık selde
  süre değişmedi (2,43 sn → 2,41 sn).
- **Alan:** Yaprak başına en çok 1.750 kalıp ve küçük sayaçlar.
- **Artı:** Bellek sınırından bağımsız çalışır, deterministiktir.
- **Eksi:** Sel de CRITICAL ise yararı yok: 53 / 200 kaldı. Aynı yaprakta aynı seviyeden 250'den
  fazla nadir kalıp olursa kayıp yeniden başlar. En kötü durum süresi ayrıca ölçülmeli.
- **Doğruluğa etkisi:** Denenen altı logda çıktı birebir aynı.

### 4.2 Ö2 — Kademeli yedek bellek (öncelik 2)

Yedeğin ne kadarının kullanılabileceği seviyeye bağlı olur: DEBUG ve INFO dörtte bir, NOTICE ve
WARNING yarısı, ERROR dörtte üçü, CRITICAL ve üstü tamamı. Telefon şebekelerindeki *hat ayırma*
(trunk reservation) fikrinin aynısıdır.

| Sel (204 MB, 20.000 uzun mesaj) | Bugün | Prototip |
|---|---:|---:|
| INFO ve ERROR seli | 147 / 200 | **200 / 200** |
| CRITICAL seli | 147 / 200 | 147 / 200 |

- **Zaman ve alan:** O(1). Yeni veri yapısı yok, üst sınır değişmez.
- **Artı:** Birkaç satırlık değişiklik.
- **Eksi:** Düşük seviyeli mesajlar `<OTHER>` satırına daha erken gider (6.676 → 7.204 kayıt).
- **Doğruluğa etkisi:** Bellek sınırına ulaşmayan loglarda yok.

**Denenip elenen seçenekler.** 600.000 kayıtlık benzetim, nadir hataların tabloda kalma oranı:

| Yöntem | INFO seli, 2–5 kez | CRITICAL seli, 2–5 kez | INFO seli, 1 kez | CRITICAL seli, 1 kez |
|---|---:|---:|---:|---:|
| Bugünkü (ilk gelen) | %2 | %2 | %3 | %3 |
| Seviye payı | **%100** | %2 | **%100** | %3 |
| LRU (Drain3'ün yöntemi) | %5 | %5 | %2 | %2 |
| Tek görülenleri ayrı kuyrukta tutma | %100 | %100 | %2 | %2 |
| En kalabalık sınıftan silme | %100 | %100 | %100 | %83 |

- **LRU kötü sonuç verdi:** tam da nadir olanı siliyor.
- **En kalabalık sınıftan silme en iyisi**, ama saklanan mesajı sonradan silmeyi gerektiriyor. Drain
  kalıpları, örnekler ve ikinci tur bu mesajlara bağlı. Ö1 ve Ö2 yetmezse ikinci aşama olmalı.
- **Kesin çözüm yok:** Her seviyeye ve uzunluğa yayılmış bir selde, bir kez görülen hatayı hiçbir
  yöntem koruyamadı (%2–3). Böyle bir kayıt selin kendisinden ayırt edilemez.

Tek görülenleri ayırma fikri [S3-FIFO](https://junchengyang.com/publication/sosp23-s3fifo.pdf)'dan,
en kalabalıktan silme fikri
[Longest Queue Drop](https://arxiv.org/abs/2012.03906)'dan geliyor.

### 4.3 Ö3 — Parçalı kayıt sütunları (öncelik 3)

Sütunlar tek büyük dizi yerine 1 MB'lık parçalarda tutulur. Büyürken kopyalama olmaz.

- **Zaman:** Ekleme O(1), kopyalama yok. 2 GB'ta 16,8 sn → 13,2 sn; bu fark gürültü olabilir.
- **Alan:** Hâlâ O(n), ama tepe değeri iki kat değil. 2 GB'ta ayrılan bellek 36 → 31 MB. 100 GB için
  **tahminim** en yüksek 1.040 yerine 600–700 MB; prototip 100 GB'ta ölçülmedi.
- **Doğruluğa etkisi:** Yok, çıktı aynı.
- **Eksi:** Büyüme kayıt sayısıyla sürer. Gerçek üst sınır için sonraki adım, belirli bir boyuttan
  sonra kayıtları dakikalık sayılara çevirmek. Bu, artış başlangıcını saniyeden dakikaya indirir ve
  ikinci turu etkiler. Bu yüzden şimdi önermiyorum.

### 4.4 Ö4 — Tanık satırları (öncelik 4)

`<OTHER>` ve taşma satırının altında "en çok görülen 5 istisna sınıfı" ile birkaç örnek gösterilir.
Örnekler, mesajın karması en küçük olanlardan seçilir; sonuç rastgele değildir. Taşma kümesi oluşunca
bugün hiç çıkmayan bir uyarı da eklenir.

- **Zaman:** Kayıt başına O(log k), k = 5–10. **Alan:** Seviye başına birkaç KB.
- **Artı:** Kaybolan kaydın en azından türü görünür. Sayılar
  [Space-Saving](https://cse.hkust.edu.hk/~raywong/comp5331/References/EfficientComputationOfFrequentAndTop-kElementsInDataStreams.pdf)
  ile sınırlı bellekte tutulur.
- **Eksi:** Sayılar yaklaşıktır ve öyle yazılmalıdır. Space-Saving sık olanı bulur, nadiri değil;
  bu yüzden Ö1 ve Ö2'nin yerini tutmaz. Güvenli raporda örnekler gösterilmemelidir.

### 4.5 Ö5 — Ani artışa güven etiketi (öncelik 5)

Bugünkü yöntem medyan ve MAD kullanır. Günlük 1.440 dakikalık dilimle benzetim (K: alarmların doğru
olma oranı, D: gerçek artışların bulunma oranı):

| Yöntem | Düzgün trafik | Gece/gündüz farkı | Çok dalgalı | Seyrek hata |
|---|---|---|---|---|
| Bugünkü (MAD) | K 0,47 · D 1,00 | K 1,00 · D 0,86 | K 0,06 · D 1,00 | K 1,00 · D 0,98 |
| **Yerel taban + negatif binom** | K 0,99 · D 1,00 | K 1,00 · D 1,00 | K 0,94 · D 0,35 | K 1,00 · D 1,00 |
| Poisson-CUSUM (FOCuS benzeri) | K 1,00 · D 1,00 | K 0,06 · D 1,00 | K 0,06 · D 1,00 | K 1,00 · D 1,00 |
| Kleinberg | K 0,99 · D 1,00 | K 0,06 · D 1,00 | K 0,03 · D 1,00 | K 1,00 · D 1,00 |
| Sentry kuralına benzer sınır | K 1,00 · D 0,55 | K 1,00 · D 0,62 | K 0,73 · D 0,70 | K 0,89 · D 1,00 |

MAD, yerel taban ve Sentry satırları ayrı tohumlarla yinelenen ölçümden, FOCuS ve Kleinberg satırları
ilk ölçümden. FOCuS ve Kleinberg sabit ortalama varsaydığı için gündüz artışını olay sanıyor.

Yerel taban üç durumda iyi, ama çok dalgalı trafikte gerçek artışların %65'ini kaçırıyor. Bu yüzden
**bugünkü yöntemin yerine geçmemeli**. Bugünkü alarmlar kalır, yanlarına "güçlü" ya da "zayıf" yazılır.
Hiçbir uyarı kaybolmaz.

- **Zaman:** Sıralı pencereyle kalıp başına O(T log w), w = 120. **Alan:** O(T), kalıplar sırayla
  işlenir.
- **Eksi:** Yeni etiket çıktıya alan ekler. Uzun dilimlerde (10–60 dakika) yanlış alarm daha azdır;
  bunu ayrıca ölçmedim.
- **Kaynaklar:** [Poisson-FOCuS](https://arxiv.org/pdf/2208.01494),
  [Kleinberg yönteminin eleştirisi](https://users.ics.aalto.fi/ntatti/papers/tatti17burst.pdf),
  [Sentry](https://docs.sentry.io/product/issues/states-triage/escalating-issues/).

### 4.6 Ö6 — "Önce ne başladı?" ipucu (öncelik 6)

Olay penceresinde olağandışı artan kalıplar bulunur ve ilk görüldükleri ana göre sıralanır. 1.500
benzetim olayı, ayrı tohumlar:

| Sıralama | Kök neden ilk sırada | İlk üçte |
|---|---:|---:|
| Bugünkü (önem, adet) | %0 | %0 |
| Ochiai benzerliği | %19 | %50 |
| **Artanlar içinde en erken başlayan** | **%61** | **%99** |
| Birleşik puan | %55 | %97 |

- **Zaman:** O(n + K log K), sütunlar bir kez daha okunur. **Alan:** O(K).
- **Artı:** Basit, açıklanabilir ve denediğim karmaşık puandan daha iyi.
- **Eksi:** Benzetimde kök çoğunlukla belirtiden önce başlıyor; bu varsayım sonucu iyimser yapar.
  Gerçek loglarda kök neden hiç yazılmamış olabilir. Çıktıda "neden" değil, **"ilk başlayanlar"**
  denmelidir.
- **Kaynak:** [Spectrum-Based Log Diagnosis](https://arxiv.org/pdf/2008.06948).

### 4.7 Ö7 — Önem puanı (öncelik 7)

Seviye, yenilik, artış ve yaygınlıktan oluşan toplam. Her bileşen satırda ayrı yazılır.

- **Zaman:** O(K log K). **Alan:** O(K).
- **Artı:** Çok satırlı raporda önce neye bakılacağını gösterir.
- **Eksi:** Ağırlıkları ayarlayacak etiketli gerçek veri yok. Etiketsiz ayar keyfî olur.
- **Öneri:** Varsayılan sıralamayı değiştirmeyin. Önce Ö5 ve Ö6 gelsin.
- **Kaynak:** Nadir kalıba ağırlık verme fikri LogCluster'dan;
  [bu çalışma](https://arxiv.org/pdf/2009.03257) anlatıyor.

### 4.8 Ö8 — Paralel okuma (öncelik 8)

Ayrıştırma, maskeleme ve parmak izi işçilere dağıtılır, kümeleme tek iş parçacığında sırayla yapılır.
Paralel yapılabilecek kısım sürenin yaklaşık %70'i. Dört işçiyle kuramsal üst sınır yaklaşık 2 kattır.

- **Zaman:** Toplam işlemci süresi artar, bekleme azalır. **Alan:** İşçi başına birkaç MB.
- **Eksi:** Kod belirgin biçimde karmaşıklaşır. "Düşük kaynak" hedefiyle çelişir. Sıra ve sonuç aynı
  kalmak zorundadır.
- **Öneri:** Hız gerçekten sorun olursa, seçenek olarak.

## 5. Dinamik bütçe ve yedek bellek

| Seçenek | Değerlendirme |
|---|---|
| Boş RAM'e göre otomatik sınır | **Önerilmez.** Aynı log iki bilgisayarda, hatta iki çalıştırmada farklı rapor verir |
| Sabit 512 MB (bugünkü) | Varsayılan kalsın |
| `--memory-limit` seçeneği | Uygun. Küçük sunucuda 128 MB, büyük işte 2 GB. Belirlenimlilik korunur |
| Sütunları bütçeye katmak | Ö3'ten sonra. Tek başına yapılırsa büyük loglarda ayrıntı daha erken kesilir |
| Yedeği büyütmek | Gerekmez. Sorun miktar değil, kimin kullandığı (Ö2) |

## 6. Drain ve HyperLogLog

**Drain.** Yeni ayrıştırıcılar daha iyi sonuç bildiriyor:
[LogLSHD](https://arxiv.org/html/2504.02172v1) (Drain'e göre %73 daha kısa süre, %15 daha iyi
ayrıştırma), [PIPLUP](https://arxiv.org/pdf/2508.09366),
[Tipping](https://arxiv.org/html/2408.00645v2). Bunlar yazarların kendi ölçümleri; ben denemedim.
Drain sürenin yalnızca %12'si olduğu için hız kazancı küçük kalır. Doğruluk kazancı ise
Laravel etiketlerinde yeniden kanıtlanmalıdır. Drain'i değiştirmek yerine Ö1'i öneriyorum.
[Drain3](https://github.com/logpai/Drain3) kalıp sayısını LRU ile sınırlar ve silinen kalıbın sayısını
kaybeder; veylog'un yöntemi sayıları korur.

**HyperLogLog.** Değiştirmeye değmez:

| Seçenek | Kazanç | Karar |
|---|---|---|
| [UltraLogLog](https://arxiv.org/abs/2308.16862), %28'e kadar az yer | 64 KB'ta en çok 18 KB | Hayır |
| [ExaLogLog](https://arxiv.org/abs/2402.13726), %43 az yer | 64 KB'ta en çok 28 KB | Hayır |
| Daha hızlı karma | Karma işinde %35–39; toplam sürede %1'den az | Hayır: SipHash çakışma saldırısına dayanıklı |
| Tam sayımı sıralı diziyle yapmak | 4,6 MB → 2 MB | Küçük kazanç, sonraya |

Benim HyperLogLog denememde hata %0,40 çıktı; kuramsal değer %0,41.

## 7. Özgün katkı alanları

Drain, HyperLogLog, MAD ve Space-Saving yayımlanmış yöntemler. Şunlar veylog'a özgü olabilir. Aynısının
hiçbir yerde olmadığını kanıtlamadım; incelediğim araçlarda rastlamadım.

1. **Seviye korumalı kalıp ağacı (Ö1 + Ö2).** Sınırlı bellekte "sel ne kadar büyürse büyüsün, daha
   yüksek seviyenin payına dokunamaz" garantisi. Bu, koddan doğrudan kanıtlanabilir.
2. **Sayı kaybetmeyen bellek sınırı.** Ayrıntı azalır, toplam hep tutar; raporda açıkça yazılır.
3. **Laravel'e özel "ilk başlayan" ipucu (Ö6).** Parmak izi, istisna zinciri ve zaman birlikte.
4. **Nadir hata ölçütü.** "Sel içinde kaç nadir hata adıyla kaldı?" Bu soruyu Accuracy Lab'a ekleyip
   her sürümde ölçmek.

## 8. Önerilmeyenler

- **Derin öğrenme ve dil modeli:** Eğitim verisi ve kaynak ister. Yayınlar bu yöntemlerin
  [başka loglara zor uyduğunu](https://arxiv.org/pdf/2202.04301) ve
  [basit yöntemlerin çoğu kez yettiğini](https://boxiyu.github.io/assets/pdf/LightAD.pdf) gösteriyor.
- **Daha doğru ayrıştırma uğruna karmaşıklık:** Ayrıştırma doğruluğu ile anomali tespiti arasında
  [güçlü bir ilişki bulunmamış](https://link.springer.com/article/10.1007/s10664-024-10533-w). Önemli
  olan, farklı olayların ayrı kalması. Ö1 tam bunu sağlıyor.
- **Yeni bağımlılık:** Önerilerin hiçbiri gerektirmiyor.

## 9. Uygulama planı

| Aşama | İçerik | Kabul ölçütü |
|---|---|---|
| A | Ö1 + Ö2 ve nadir hata ölçütü | 200 / 200; doğruluk kapısı aynı; sınır altındaki çıktı birebir aynı; en kötü durum süresi en çok %10 artar |
| B | Ö3 | Çıktı aynı; 100 GB'ta en yüksek RAM 750 MB altında |
| C | Ö4 | Yeni alanlar eklenir, eskiler değişmez; güvenli raporda örnek yok |
| D | Ö5 ve Ö6 | Önce etiketli sentetik küme, sonra kod; eski alarmların hiçbiri kaybolmaz |

Her aşama ayrı PR olur. Bir ölçüt tutmazsa o aşama geri alınır.

## 10. Bu raporun doğrulayamadıkları

- Gerçek Laravel loglarında 1 GB ve üstü davranış.
- Ö1'in saldırı amaçlı bir logdaki en kötü süresi.
- Ö3'ün 100 GB'taki gerçek bellek kazancı.
- Ö5 ve Ö6'nın gerçek olaylardaki başarısı.
- Linux ve macOS'ta bu ölçümler.
