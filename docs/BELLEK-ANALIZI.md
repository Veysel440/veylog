# Bellek analizi: 100 GB log kaç MB ister?

28 Aralık 2026. Buradaki değişiklik `main`'dedir (PR 29).
"Ölçüm" yazan her sayı GitHub Actions'ta ölçüldü ([nasıl](CLOUD-TEST-MIMARISI.md)); "hesap" yazanlar koddan
çıkarıldı.

## Sonuç

100 GB'lık olağan bir log artık **80 MB** tepe bellekle özetleniyor (ölçüm); önceki sürüm 1.372 MB
istiyordu. Bellek kayıt sayısıyla büyümüyor: 10 GB'ta 79 MB, 100 GB'ta 80 MB.

| Hedef (100 GB, tepe RSS) | Durum |
|---|---|
| < 1 GB | geçildi |
| < 750 MB | geçildi |
| ≤ 512 MB | geçildi (81 MB) |

Log artık birkaç çekirdekte okunur (29 Aralık): okunmayı bekleyen parçalar ve iş parçacıklarının arabellekleri dört
çekirdekte 8–33 MB ekler, logun boyuyla büyümez. 100 GB 110 MB'la özetlenir ([ölçümler](BENCHMARK-RAPORU.md#birden-çok-çekirdek));
bu belgedeki öteki sayılar tek çekirdekte okuyan sürümündür.

Bu, farklı mesaj sayısı az olan olağan log içindir. 512 MB'lık iç bütçe yalnızca programın saydığı metin ve
kümeleri sınırlar; işletim sisteminin gördüğü bellek ondan büyük olabilir. Bütçeyi dolduran sellerde tepe
444 MB (10 GB sel) ile 685 MB (çok satırlı kayıtlar, 512 MB sınırında; `dogruluk-202612281438-3b26b8`, eski sütunlarla) arasında ölçüldü;
birkaç çekirdekte okuyan sürümde en yükseği 714 MB'tır (`dogruluk-202612301122-dfe9d7`). Hesaplanan belleğin sınırı
[ispatlıdır](ALGORITMA-MATEMATIK-RAPORU.md#bellek-bütçesi-butcers), gerçek belleğinki değildir.

## Ne büyüyordu?

n: kayıt sayısı, a: alt grup (farklı mesaj, istisna, seviye), m: farklı mesaj.

| Yapı | Eski büyüme | 870 milyon kayıtta (hesap) | Şimdi |
|---|---|---:|---|
| Kayıt sütunları (zaman, alt grup) | O(n), kayıt başına 1–3 bayt | ~1.300 MB | O(a): 64 MB kesin kısım + en çok ~32 MB özet |
| Seyrek dizin | O(n), 1.024 kayıtta ~70 bayt | ~60 MB, dizi büyürken iki katı | en çok 65.536 konum, ~5 MB |
| Farklı mesajlar, kalıplar, istisnalar | O(m), bütçe 512 MB + 64 MB | olağan logda ~10 MB | aynı |
| Farklı mesaj sayacı (HyperLogLog) | sabit | 64 KB, geçişte 4–8 MB | aynı |
| `<OTHER>` satırının türleri | sabit | < 1 MB | aynı |
| Ani artış dilimleri | O(satır × dolu dakika) | loga bağlı | aynı |
| `--duzenli`: olaylar ve dakikalar | — | — | olay başına 12 bayt, dakika başına 8 bayt; en çok 2²¹ olay, 2²⁰ dilim |
| `--kalite`: zamanların histogramı | — | — | 512 KB ve satır başına 24 bayt, yalnızca rapor kurulurken |
| Raporun kendisi (JSON, HTML) | O(gösterilen satır) | küçük | aynı |

Yalnızca iki yapı kayıt sayısıyla büyüyordu; ölçülen tepe belleğin neredeyse bütünü sütunlardı.

## Her kayıt saklanmalı mı?

Hayır. Sütunları kimin okuduğuna bakıldı:

| Okuyan | Ne ister | Geçmişin tamamı gerekir mi? |
|---|---|---|
| Olağan rapor | hiçbir şey | hayır |
| `--karsilastir` | noktanın iki yanındaki sayılar | hayır, nokta okumadan önce bellidir |
| `--ani-artis` | dilim başına sayı, ilk ve son kayıt | hayır, dilim boyu okumadan önce bellidir |
| `--duzenli` | dakika başına sayı, ilk ve son kayıt | hayır, dakikalar okumadan önce bellidir |
| İkinci kümeleme turu | mesajların sırası | kümelerin değiştiği yerlerde |
| Canlı izlemenin kayan penceresi | her saniyedeki kayıtlar | evet |

Sayı, en küçük, en büyük, ilk ve son *dağılımlı* toplamlardır: parçaların toplamından bütününki kayıpsız
çıkar (Gray ve ötekiler, 1997). Kayıtlar gelirken toplanabilir, tek okuma yeter, standart girdi çalışmayı
sürdürür.

## Yöntem

1. İlk 64 parça (64 MB, on milyonlarca kayıt) olduğu gibi durur. Birkaç GB'a kadar loglarda çıktı bu yüzden
   bayt bayt aynıdır.
2. Sonraki kayıtlar hiç yazılmaz, geldikleri anda alt grubun (ve varsa dilimin) özetine eklenir; her 1.048.576
   kayıtta yeni bir parça başlar. Özetin yer kazandırmadığı yerde (parçada hemen hiçbir alt grup iki kez
   geçmiyorsa) sonraki parça yine kayıt kayıt yazılır, dolunca küçülüyorsa özetlenir.
3. Özetler 32 MB'ı geçince komşu parçalar 2, 4, 8... birleştirilir. Yer yetmezse sınır kalanın iki katına
   çıkar; birleştirmeye harcanan süre böylece kayıt sayısıyla orantılı kalır.

| | Eski | Yeni |
|---|---|---|
| Süre | O(n) | O(n); kayıt başına yazmak yerine bir özet güncellemesi, seyrek birleştirmeler |
| Bellek | O(n) | O(a), a'yı bellek bütçesi sınırlar; `--ani-artis` ve `--duzenli` ile O(a × dolu dilim) |
| Sayılar, seviyeler, zamanlar | tam | tam |
| Karşılaştırma, ani artışlar | tam | tam (özet hiçbir sınırı aşmaz) |
| İkinci tur | tam | kümeler değişmiyorsa tam; değişiyorsa parça içinde sırası değişmiş logun tam sonucu |

**Nerede yetersiz kalır?** Canlı izlemede (her kayıt gerekir), her kaydı başka bir alt grup olan logda (parça
özetlenince küçülmez; onu 512 MB'lık bütçe durdurur) ve yıllarca süren bir logda `--ani-artis 1` ya da `--duzenli` ile.

**Sınıflandırma:** bilinen yöntemlerin birleşimi. Dağılımlı toplamlar veri küpünden, eskiyi daha kaba
birleştirmek üstel histogramdan (Datar ve ötekiler, 2002) uyarlandı. Veylog'a özgü olan, özetlerin raporun
soracağı sınırlara göre kesilmesi ve ikinci turun önbellek özelliği sayesinde özetlerle yapılabilmesidir.

## Değerlendirilen teknikler

| Teknik | Uygun mu? | Neden |
|---|---|---|
| Sınırlı bellekli akış, çevrim içi / akış toplama | **kullanıldı** | Soruların hepsi dağılımlı toplam |
| Hiyerarşik toplama | **kullanıldı** | Parçaların özetleri kayıpsız birleşir |
| Parçalı saklama, delta kodlama | zaten vardı | Özetler de aynı kodlamayla yazılır |
| Bellek bütçesine uyum | **kullanıldı** | Birleştirme eşiği kalan veriye göre büyür |
| Sabit kapasiteli yapı, halka tampon | hayır | Eski kaydı atmak sayıları yanlış yapar |
| Rezervuar, ağırlıklı ve uyarlanır örnekleme | hayır | Sayılar tahmine döner; kesin yöntem daha küçük |
| Count-Min, Space-Saving, Misra-Gries | hayır | Sık görüleni bulurlar; burada her grubun kesin sayısı zaten var |
| Bit paketleme | hayır | Kayıt başına 1 baytı ~0,9'a indirir, büyümeyi durdurmaz |
| Sözlük kodlaması | zaten var | Alt grup numarası sözlük numarasıdır |
| Ardışık tekrar kodlaması | hayır | Kayıtlar iç içe gelir, art arda aynı grup seyrektir |
| Dış bellek (disk) | hayır | Log içeriği habersiz diske yazılmamalı; gerek de kalmadı |
| İki kez okuma | hayır | Standart girdi iki kez okunamaz |

## Ölçümler

Taban `28a3807`, ölçülen `1c805d6`. Ortanca [en az–en çok].

| Log | Tekrar | Tepe bellek (MB) | Süre (sn) | İşlemci süresi |
|---|---:|---|---|---:|
| Olağan 500 MB, disk | 9 | 12,7 → 12,7 | 3,56 → 3,58 (+%0,6) | +%0,3 |
| Olağan 500 MB, akış | 9 | 12,7 → 12,5 | 5,03 → 5,14 (+%2,3) | +%3,0 |
| Sel 500 MB, disk | 5 | 225 → 228 | 4,43 → 4,50 (+%1,6) | +%1,6 |
| Olağan 10 GB, akış | 3 | 144 → 79 (−%45) | 83,5 → 86,2 (+%3,2) | +%4,2 |
| Sel 10 GB, akış | 3 | 529 → 444 (−%16) | 93,3 → 95,5 (+%2,4) | +%3,0 |
| Olağan 100 GB, akış | 1 | **1.372 → 81 (−%94)** | 987 → 1.006 (+%1,9) | +%2,5 |

- 100 GB tek koşudur: bellek farkı koşular arası oynamadan çok büyüktür, süre farkı için kesin konuşulamaz.
- **Yavaşlama.** 10 GB'ta %2'lik sınır aşıldı ve incelendi. Talimat sayısı yalnızca +%0,1 (20 MB, olağan ve
  sel). Yerelde 400 MB'la dokuz koşuda fark çıkmadı (2,38 ve 2,34 sn). Nedeni bulunamadı; kodun bellekteki
  yerleşimi olabilir, ölçülmedi.
- **Bütün işler birlikte** (PR 29–33, bugünkü `main`; taban aynı):

  | Log | Tekrar | Tepe bellek (MB) | Süre (sn) | İşlemci süresi |
  |---|---:|---|---|---:|
  | Olağan 500 MB, disk, 8 diziliş | 5 | — | — | +%0,5 |
  | Olağan 10 GB, disk, 8 diziliş | 2 | — | — | +%0,7 |
  | Olağan 10 GB, akış | 3 | 140 → 79 | 112,2 → 110,9 (−%1,2) | −%0,8 |
  | Sel 10 GB, akış | 3 | 524 → 463 | 122,5 → 122,3 (−%0,2) | −%0,1 |
  | Olağan 100 GB, akış | 1 | 1.372 → 80 | 690 → 719 (+%4,1) | +%4,7 |
  | Olağan 100 GB, akış, ikinci koşu | 1 | 1.372 → 79 | 629 → 690 (+%9,7) | +%12,1 |
  | Olağan 100 GB, akış, sürümler ters sırada | 1 | — | +%2,5 | +%3,5 |

  Diziliş ölçümünde aynı kaynağın süresi yalnızca fonksiyonların sırasıyla %1,3–3,5 oynadı. 100 GB'taki +%4,1 bundan
  büyüktür; ikinci koşuda ve ters sırada da çıktı. Kayıtların özetlenmeye başladığı 10 GB'ta fark +%0,7. 10 GB koşuları
  inceleme düzeltmelerinden önceki `1377b3f` ile, ötekiler `46537fc` ile yapıldı. Görevler: `yerlesim-202612281833-4b8e13`, `yerlesim-10-202612281855-36abfc` ve
  `hacim-100-202612281749-fdaabe` (Xeon 6975P-C), `hacim-10-202612281654-0db03b` (EPYC 7763).
- **Doğrudan özetleme** (`8c00594`, 29 Aralık). Kayıtlar önce yazılıp sonra özetlenmek yerine geldikleri anda özete
  eklenir. Taban yine `28a3807`; iki tekrar, sürümlerin sırası her tekrarda tersine döner (EPYC 7763):

  | Log | Tekrar | Tepe bellek (MB) | Süre (sn) | İşlemci süresi |
  |---|---:|---|---|---:|
  | Olağan 100 GB, akış | 2 | **1.372 → 80 (−%94)** | 1.105 [1.101–1.109] → 1.096 [1.095–1.098] (**−%0,8**) | −%0,3 |

  Yavaşlama bu ölçümde kalmadı. Mutlak süreler üstteki satırlarla karşılaştırılamaz: işlemci başkadır.
  Görev: `hacim-100-202612290738-b3588d`.
- Görevler: `hiz-202612281451-8b6aa5` (Xeon 8370C), `hacim-10-202612281416-60e148` (EPYC 9V74),
  `hacim-100-202612281416-81f7f3` (Xeon 8573C).

## Nasıl doğrulandı

- Kayıtları doğrudan özete ekleyen sürüm (29 Aralık) aynı yolla `main` ile karşılaştırıldı: 4 KB parça, 2 kesin
  parça, 40 KB özet sınırıyla yine 196 çıktının 196'sı aynı.
- Küçük sınırlarla derlenen bir kopya (4 KB parça, 40 KB özet) ve gerçek sürüm, eski sürümle karşılaştırıldı:
  7 log × 7 seçenek × 4 biçim. İkisinde de 196 çıktının 196'sı aynı.
- Rastgele kayıtlarla: özetlerin her sayısı ve zamanı kayıtlardan hesaplananla aynı, beş dilim ayarında.
- İki milyon kayıtla: sütunların boyu kayıt sayısıyla artmaz.
- İkinci tur özetlerle ve özetleri açılmış kayıtlarla aynı kümeleri verir; dar bellek sınırında da.
- Seyrek dizin 400 milyon kayıtta 65.536 konumu aşmaz ve her kaydı kendi dosyasında bulur.

## Kaynaklar

- Gray, Chaudhuri ve ötekiler, *Data Cube*, 1997: <https://arxiv.org/abs/cs/0701155>
- Datar, Gionis, Indyk, Motwani, *Maintaining Stream Statistics over Sliding Windows*, 2002; anlatımı:
  <https://people.scs.carleton.ca/~maheshwa/courses/ADS/Lectures/DGIM/dgim.pdf>
- Metwally, Agrawal, El Abbadi, *Space-Saving*, 2005:
  <https://cse.hkust.edu.hk/~raywong/comp5331/References/EfficientComputationOfFrequentAndTop-kElementsInDataStreams.pdf>
- Cormode, Muthukrishnan, *Count-Min Sketch*, 2004: <https://dsf.berkeley.edu/cs286/papers/countmin-latin2004.pdf>
