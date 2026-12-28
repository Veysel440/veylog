# Algoritma karşılaştırması: nadir hataları saklamak

28 Aralık 2026. Soru: binlerce farklı önemli hata, yüz binlerce kayıtlık bir selin içinde nasıl kaybolmaz?
Buradaki "yerel" ölçümler Windows 11'de küçük loglarla, "bulut" ölçümleri GitHub Actions'ta yapıldı
([nasıl](CLOUD-TEST-MIMARISI.md)). Loglar yapaydır.

## Sorun

Drain ağacının bir yaprağı en çok 1.000 küme alır; dolduktan sonra CRITICAL'a 1.000, ERROR'a 500 küme daha
açılır. 10.000 farklı kritik hatanın 9.000'i bu yüzden tek bir karışık satıra düşüyordu. Ama metinleri bellekteydi:
bilgi kaybolmuyor, gösterilmiyordu. İki kural onları orada tutuyordu: küme başına 1.000 mesaj tavanı ve "bir
ölçüt mesajların %5'inden fazlasını seçiyorsa kullanılmaz" kuralı.

## Seçilen yöntem: boş yerin okuma bitince dağıtılması

Okurken verilen paylar küçüktür, çünkü sonra ne geleceği bilinmez. Okuma bitince ise raporda ve bellek
bütçesinde ne kadar yer kaldığı bellidir. Kalan yer ERROR ve üstüne gruplar hâlinde verilir
([kurallar](nasil-calisir.md#selden-ayırma)).

| | |
|---|---|
| Süre | O(k²) en kötü, k: açılan mesaj (≤ 60.000); taşma yoksa sıfır. En çok 40 milyar kelime çifti: 350 kelimelik 50.000 mesajda sınırsız > 60 sn |
| Bellek | O(k), bütçede kalan yerle sınırlı |
| Sayılar | tam; bir mesaj yalnızca satır değiştirir |
| Ne zaman yetmez | Büyük bir selin kelimeleriyle yazılmış, **bir kez** görülen hata; bellek bütçesi dolmuşsa; selle aynı ilk kelimeyi taşıyıp öteki konumları değişken sayılan kısa mesajlar |
| Sınıflandırma | Tabakalı pay ve öncelik kuyruğu fikirlerinin Veylog'a özgü birleşimi. Literatürde aynısı aranmadı, "ilk" olduğu iddia edilmiyor |

## Değerlendirilen algoritmalar

"Metin var mı?" sütunu belirleyicidir: Veylog taşan mesajların metnini zaten saklar, bu yüzden örneklemeye ya da
yaklaşık saymaya gerek kalmaz.

| Algoritma | Bu soruna uygun mu? | Neden |
|---|---|---|
| Uyarlanır kapasite / saklama | **seçildi** | Yer, okuma bitince ihtiyaca göre dağıtılır |
| Tabakalı rezervuar | kısmen | Seviye payları zaten tabakadır; içinden rastgele seçmek hata kaybettirir |
| Öncelikli ve ağırlıklı örnekleme | kısmen | Öncelik sırası alındı (seviye, tekrar), rastgelelik alınmadı: rapor her çalıştırmada aynı olmalı |
| Sıklığa duyarlı örnekleme | kısmen | "Birden çok görülen" ayrımı bundan gelir |
| Çeşitliliğe duyarlı örnekleme | kısmen | Yabancı kelime ölçütü (`outliers`) bu işi görüyor |
| Nadir öğe bulma | kısmen | Aynı ölçüt; bir kez görüleni selden yalnızca kelimeleri ayırabilir |
| Lossy Counting, Space-Saving, Misra-Gries | hayır | Sık görüleni saklar, nadir olanı **atar** |
| Count-Min, Count Sketch | hayır | Sayı tahmini; kesin sayılar zaten var, metni ve kimliği vermez |
| Heavy hitters, heavy distinct hitters | hayır | Nadir hata tanımı gereği heavy hitter değildir |
| Entropi | hayır | Selin varlığını gösterir, hangi mesajın nadir olduğunu göstermez |

## Yerel ölçümler

200.000 kayıtlık sel. "Korunan": kendi satırında ve doğru sayıyla duran hata.

| Senaryo | Nadir | Önce | Sonra | Süre (sn) |
|---|---:|---:|---:|---|
| INFO seli → CRITICAL | 10.000 × 2 | 1.004 | **9.999** | 1,78 → 1,84 |
| INFO seli → ERROR | 1.000 × 2 | 500 | **1.000** | 1,45 → 1,52 |
| INFO seli → ERROR | 10.000 × 2 | 505 | **10.000** | 1,67 → 1,69 |
| ERROR seli → ERROR | 10.000 × 2 | 1.052 | **10.000** | 1,36 → 1,45 |
| ERROR seli → ERROR | 50.000 × 2 | 220 | **50.000** | 1,96 → 2,11 |
| CRITICAL seli → CRITICAL | 10.000 × 2 | 1.052 | **10.000** | 1,40 → 1,38 |
| Sürekli değişen kalıp → CRITICAL | 1.000 × 2 | 194 | **1.000** | 3,06 → 3,12 |
| Sürekli değişen kalıp → CRITICAL | 10.000 × 2 | 718 | **10.000** | 3,15 → 3,24 |

Süreler tek ölçümdür, eğilim gösterir. Kural bu senaryolara bakılarak seçildi. Seçimde **kullanılmayan**
senaryolarda (150.000 kayıt, başka üreteç):

| Senaryo | Nadir | Önce | Sonra |
|---|---:|---:|---:|
| INFO selinde bir kez görülen ERROR'lar | 1.000 | 500 | **1.000** |
| INFO selinde bir kez görülen CRITICAL'lar | 3.000 | 997 | **2.997** |
| Benzersiz ERROR selinde tek CRITICAL | 1 | 1 | 1 |
| Aynı istisnanın başka mesajı; aynı mesajın başka yeri | 1 + 1 | 2 | 2 |
| Benzersiz ERROR selinde bir kez görülen ERROR | 1 | 0 | 0 |
| Ortak ilk kelimeli kısa mesaj seli | 2 | 0 | 0 |
| Tek kelimesi farklı uzun mesaj | 1 | 0 | 0 |

Son üç satır taşma değil, birleşme sorunudur:

- **Ortak ilk kelimeli sel.** Sonradan çözüldü: gevşek bir kalıpta kayıtların azı daha önemli bir seviyedeyse
  onlar ayrılır ([kural](nasil-calisir.md#gevşek-kalıptaki-önemli-hatalar)). INFO selinde CRITICAL ve ERROR
  0 → 2 / 2, ERROR selinde CRITICAL 0 → 1 / 1. Aynı seviyedeki hata hâlâ ayrılmaz.
- **Tek kelimesi farklı uzun mesaj.** Benzerlik eşiğinin (0,7) altında ayrılmaz; farklı kelime satırın
  değerlerinde görünür. Eşiği yükseltmek olağan logları böler.
- **Benzersiz ERROR selinde bir kez görülen ERROR.** Metinde ayıran bilgi yok.

`ornekler/` altındaki üç logun dört biçimdeki çıktısı birebir aynıdır.

## Bedeli

- Rapor uzar: 10.000 kritik hatada JSON 0,7 → 3,8 MB, sürekli değişen kalıpta 15 → 23 MB (`--all`). Varsayılan
  rapor yine ilk 10 satırı gösterir.
- Birkaç bin farklı mesajlık küçük bir CRITICAL seli artık tek karışık satır değil, binlerce satırdır.

## Kaynaklar

- Metwally, Agrawal, El Abbadi, *Space-Saving*, 2005:
  <https://cse.hkust.edu.hk/~raywong/comp5331/References/EfficientComputationOfFrequentAndTop-kElementsInDataStreams.pdf>
- Cormode, Muthukrishnan, *Count-Min Sketch*, 2004: <https://dsf.berkeley.edu/cs286/papers/countmin-latin2004.pdf>
- Drain3 (küme sayısını en eskiyi silerek sınırlar): <https://github.com/logpai/Drain3>
