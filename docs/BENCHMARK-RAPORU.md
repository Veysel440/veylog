# Benchmark raporu

Ölçümler yapıldıkları sırayla durur; her bölüm kendi eski ve yeni sürümünü söyler. Son durum aşağıdaki tablodadır.

## Son durum (30 Aralık 2026)

Yapay loglar, 4 çekirdek; süre ortancadır. Ölçülen sürüm `84631a3` (PR 58), karşılaştırılan önceki sürüm tek çekirdekte okuyan `eb8fe50`'dir.
Ayrıntı: [1, 10 ve 100 GB](#1-10-ve-100-gb).

| Log | Süre | Tepe bellek | Önceki sürüme göre |
|---|---:|---:|---|
| Olağan 1 GB, akış | 3,78 sn | 45,8 MB | süre −%47,4, bellek 19,9 → 45,8 MB |
| Olağan 1 GB, disk | 1,97 sn | 45,3 MB | süre −%62,3, bellek 19,9 → 45,3 MB |
| Sel 1 GB, akış | 3,59 sn | 440 MB | süre −%57,5, bellek 407 → 440 MB |
| Olağan 10 GB, akış | 51,6 sn | 106 MB | süre −%52,9, bellek 79,2 → 106 MB |
| Sel 10 GB, akış | 48,4 sn | 495 MB | süre −%60,3, bellek 470 → 495 MB |
| Olağan 100 GB, akış | 544 sn | 107 MB | süre −%52,9, bellek 79,1 → 107 MB |

Satırlar farklı işlemcilerde ölçüldü: süreleri birbiriyle değil, yalnızca önceki sürümle karşılaştırılır.

Toplam işlemci süresi önceki sürümden borudan okurken %7–29, diskten okurken %47 fazladır
([neden](#birden-çok-çekirdek)). Ondan önce de olağan log 17 Aralık'taki sürüme göre %5,2 daha
çok işlemci süresi istiyordu; en büyük kalem gizli verilerin aranmasıdır ([kalan yavaşlama](#kalan-yavaşlamanın-nedeni)).

## Nadir hata koruması: ilk ölçümler

27 Aralık 2026. Ölçümler GitHub Actions'ın uzak makinelerinde yapıldı
([nasıl](CLOUD-TEST-MIMARISI.md)); buradaki her sayı doğrulanmış bir sonuç dosyasından gelir. Ölçüm
olmayan yerler ayrıca belirtilir. Nadir hataların bugünkü sonuçları [doğruluk raporundadır](DOGRULUK-RAPORU.md).

### Sonuç

- **Nadir ve önemli hatalar selin içinde kaybolmuyor.** 200.000 kayıtlık bir INFO selindeki 200 kritik
  hatadan eskiden 1'i kendi satırında kalıyordu, şimdi 200'ü kalıyor.
- **Bedeli küçük.** Yeni sürüm %0,1–0,2 fazla talimat çalıştırıyor. Süre farkı işlemciye göre çoğunlukla
  %1–4, tek bir makinede diskten okurken %7. Olağan logda tepe bellek aynı.
- **Testler bir bellek hatası buldu, düzeltildi.** Her kaydı başka bir istisna olan log, 512 MB'lık
  sınırı fark etmeden 1.070 MB kullanıyordu; şimdi 675 MB.
- **Aynı seviyedeki sel ayırt edilemiyordu.** Bu ölçümlerde kritik bir selin içindeki kritik hata korunmaz;
  sonradan çözüldü ([tasarım ve ölçümler](plans/AYNI-SEVIYE-SEL-TASARIMI.md)).

### Ne karşılaştırıldı

| | Commit | İçerik |
|---|---|---|
| Eski | `d48a2f5` (`feat/bellek-siniri`) | Bellek sınırı var, seviye payı yok |
| Yeni 1 | `6fc0ef7` | Dolu yaprakta seviye payı, kademeli yedek bellek |
| Yeni 2 | `097e362` | Yeni 1 ve istisna satırlarının bellek hesabı |

| Görev | Yeni sürüm | İşlemci |
|---|---|---|
| `duman-202612271804-62f52f` (otomasyonun denemesi) | Yeni 1 | Xeon 6973P-C |
| `hacim-kucuk-202612271807-4c08ad` | Yeni 1 | Xeon 8573C |
| `dogruluk-202612271807-16f2ed` | Yeni 1 | Xeon 6975P-C |
| `hacim-10-202612271816-84e94c` | Yeni 1 | Xeon 8573C |
| `hiz-202612271839-a6aa12` | Yeni 2 | Xeon 6975P-C |
| `dogruluk-202612271848-5928bc` | Yeni 2 | EPYC 9V74 |
| `hacim-100-202612271844-aafe4a` | Yeni 2 | EPYC 9V45 |

Bütün makineler 4 çekirdekli, 16 GB bellekli, Ubuntu 24.04 ve rustc 1.101.0'dı. Süreler yalnızca aynı
satırın içinde karşılaştırılabilir: görevler farklı işlemcilere düştü.

### Hız ve bellek

Süre medyandır, köşeli parantez en küçük ve en büyük değerdir. "Olağan": 120 kalıp, istisnalar, sayılar.
"Sel": bunların onda biri her seferinde başka bir kelime taşır.

| Log | Kaynak | Tekrar | Eski (sn) | Yeni (sn) | Fark | Tepe bellek, eski → yeni |
|---|---|---:|---|---|---:|---|
| Olağan 100 MB | akış | 3 | 1,14 [1,12–1,24] | 1,15 [1,13–1,22] | +%0,9 | 12,3 → 12,6 MB |
| Olağan 100 MB | disk | 3 | 0,84 [0,84–0,85] | 0,89 [0,89–0,90] | +%6,0 | 12,6 → 12,6 MB |
| Sel 100 MB | akış | 3 | 1,31 [1,30–1,32] | 1,36 [1,34–1,40] | +%3,8 | 52,4 → 52,7 MB |
| Olağan 500 MB | disk | 9 | 3,13 [3,13–3,15] | 3,22 [3,21–3,24] | +%2,8 | 19,2 → 19,3 MB |
| Olağan 500 MB | akış | 9 | 4,08 [4,07–4,32] | 4,13 [4,09–4,27] | +%1,2 | 19,2 → 19,3 MB |
| Sel 500 MB | disk | 5 | 3,71 [3,70–3,74] | 3,81 [3,79–3,82] | +%2,7 | 226 → 231 MB |
| Olağan 1 GB | akış | 3 | 11,42 [11,26–11,45] | 11,48 [11,34–11,50] | +%0,5 | 27,9 → 27,9 MB |
| Olağan 1 GB | disk | 3 | 8,06 [8,02–8,13] | 8,60 [8,52–8,64] | +%6,7 | 27,9 → 28,0 MB |
| Sel 1 GB | akış | 3 | 12,79 [12,66–13,11] | 13,18 [13,03–13,26] | +%3,1 | 397 → 401 MB |
| Olağan 10 GB | akış | 3 | 113,6 [113,3–113,7] | 115,0 [114,5–115,0] | +%1,2 | 189 → 189 MB |
| Sel 10 GB | akış | 3 | 123,7 [123,3–124,1] | 126,3 [125,9–126,8] | +%2,1 | 590 → 590 MB |
| Olağan 100 GB | akış | 1 | 724,2 | 706,5 | −%2,4 | 1.845 → 1.846 MB |

- 10 GB'lık olağan log 87 milyon kayıttır: saniyede yaklaşık 760 bin kayıt, 87–88 MB. Diskten okurken
  saniyede 105–160 MB; akışta üreteç aynı anda çalışır ve boru beklemesi süreye girer.
- 100 GB'lık log 870 milyon kayıttır: saniyede 1,2 milyon kayıt, 138–142 MB (daha hızlı bir işlemci). Tepe
  bellek 1,85 GB'tır, kayıt başına yaklaşık 2 bayt. Kalıp ve satır sayısı iki sürümde aynıdır.
- Üretecin tek başına süresi 1 GB için 2,4, 10 GB için 24, 100 GB için 155 saniyedir (işlemciler farklı).
- 10 GB'lık selde bellek sınırına ulaşıldı. Sayılar tam kaldı, 8 milyon kaydın yalnızca değerleri
  listelenmedi; `<OTHER>` satırına düşen kayıt olmadı.
- 512 MB programın kendi hesabıdır (537 milyon bayt); tablodaki bellek ise işletim sisteminin ölçtüğü en
  yüksek değerdir. Kayıt sütunları (kayıt başına 2–3 bayt) hesaba girmez, bu yüzden bellek olağan logda da
  kayıt sayısıyla yavaşça büyür.

#### Yavaşlama nereden geliyor

Süre tek başına yanıltıcı olduğu için çalışan talimatlar da sayıldı (`callgrind`, 20 MB):

| Log | Eski | Yeni | Fark |
|---|---:|---:|---:|
| Olağan | 1.826.545.429 | 1.828.800.804 | +%0,1 |
| Sel | 2.017.182.783 | 2.020.824.851 | +%0,2 |

Program neredeyse aynı işi yapıyor. *Yorum, ölçüm değil:* kalan fark büyük olasılıkla derlenen kodun
bellekte başka adreslere düşmesindendir; işlemciye göre %1 ile %7 arasında değişmesi bununla uyuşuyor.
Kod bu yüzden değiştirilmedi.

### Nadir hatalar

200.000 kayıtlık bir sel (uzun satırlarda 20.000, bellek sınırında 100.000), içinde her biri iki kez görülen
nadir hatalar. "Korunan": raporda kendi satırında ve doğru sayıyla duran hata. "Dar": bütün nadir hatalar
selle aynı uzunluktadır, en zor durum. "Geniş": 3–19 kelime arasında dağılırlar.

| Sel → nadir hata | Biçim | Nadir | Eski | Yeni | F1, eski → yeni |
|---|---|---:|---:|---:|---|
| INFO → CRITICAL | dar | 200 | 1 | **200** | 0,010 → 1,000 |
| | dar | 1.000 | 5 | **999** | 0,010 → 1,000 |
| | dar | 10.000 | 52 | **1.003** | 0,010 → 0,182 |
| | geniş | 10.000 | 9.415 | **10.000** | 0,970 → 1,000 |
| INFO → ERROR | dar | 200 | 1 | **200** | 0,010 → 1,000 |
| | dar | 1.000 | 5 | **499** | 0,010 → 0,666 |
| | geniş | 10.000 | 9.415 | **9.912** | 0,970 → 0,996 |
| ERROR → CRITICAL | dar | 1.000 | 5 | **999** | 0,010 → 1,000 |
| ERROR → ERROR | dar | 200 | 1 | 1 | değişmedi |
| CRITICAL → CRITICAL | dar | 200 | 1 | 1 | değişmedi |
| Sürekli değişen kalıp, bütün seviyeler | dar | 200 | 18 | **45** | 0,165 → 0,367 |
| Tek kalıbın 200.000 hali | dar | 1.000 | 1.000 | 1.000 | değişmedi |
| Bozuk satırlar | dar | 200 | 1 | **199** | 0,010 → 0,997 |
| Çok satırlı istisnalar | dar | 200 | 1 | **200** | 0,010 → 1,000 |
| Uzun satırlar | dar | 1.000 | 1.000 | 1.000 | değişmedi |
| Bellek sınırı aşılmış | dar | 200 | 50 | **200** | 0,400 → 1,000 |
| | dar | 1.000 | 249 | **1.000** | 0,399 → 1,000 |

- 61 senaryonun hiçbirinde gerileme yok. Toplamda 215.200 nadir hatadan korunan 93.735'ten 109.198'e çıktı;
  bu toplam, kapasiteyi bilerek aşan 10.000'lik senaryoların ağırlığını taşır.
- Korunan satırların hepsi doğru: kesinlik (precision) her senaryoda 1, yanlış pozitif oranı 0. Kaybolan
  hatalar sayılır ama kendi satırları olmaz.
- İki doğruluk koşusu iki farklı işlemcideydi. Bellek hesabının değiştirdiği 6 ölçüm dışında satır, kalıp ve
  korunan hata sayılarının hepsi aynı çıktı.
- Uzaktaki testler: 819 birim, doğruluk ve CLI testi, 199 laboratuvar testi, 16 koşuluk `full` profili. Kalan
  yok.

#### Hatalar neden kayboluyor

1. **Kapasite.** Aynı uzunluktaki farklı hatalar için bir yaprakta CRITICAL ve üstüne 1.000, ERROR'a 500,
   ötekilere 250 yer ayrılır. Fazlası taşma satırına gider.
2. **Aynı seviye.** Selle aynı seviyedeki nadir hatayı seviye ayırt edemez. "Sürekli değişen kalıp"
   senaryosunda da selin sekizde üçü zaten CRITICAL ve üstüdür.

Bunun ücreti sel senaryolarındadır: dolu bir yaprakta karşılaştırılan küme arttığı için süre bir ölçümde 1,50
saniyeden 2,20 saniyeye çıktı (`degisen-kalip`). Bir yaprakta en çok 2.750 küme olabildiği için artış sınırlıdır.

### Bellek hatası ve düzeltmesi

| Her kaydı başka bir istisna olan 200.000 kayıt | Eski | Yeni 1 | Yeni 2 |
|---|---:|---:|---:|
| Tepe bellek | 1.020 MB | 1.019 MB | 673 MB |
| Bellek sınırı fark edildi mi | hayır | hayır | evet |
| Korunan nadir kritik hata (200) | 1 | 200 | 200 |
| `<OTHER>` satırındaki kayıt | 0 | 0 | 59.376 |

Her istisna kendi satırını açar, satır da kalıptaki her `<*>` için bir değer listesi tutar. Bütçe bu listeleri
saymıyordu. Düzeltmeden sonra yerelde hesaplanan 166,8 MB, ölçülen 167 MB'tır (40.000 kayıt). Bedeli: sınıra
ulaşınca selin fazlası kendi satırı yerine `<OTHER>` satırında sayılır.

## `<OTHER>` satırının içindekiler, gerçek sınırda

Koşu `diger-202612281259-247a80` (`85b8cab` → `28a3807`): birbirinden farklı 300.000 istisna, son üçte birinde
sayısı bilinen dört hata. 10 tohumun hepsinde 512 MB sınırına ulaşıldı ve 160.413 kayıt `<OTHER>` satırına düştü.

| Hata | Göründüğü koşu, önce | Sonra | Yazan sayı |
|---|---:|---:|---:|
| 3 kayıt, art arda | 0 / 10 | 10 / 10 | 3 |
| 30 kayıt, art arda | 0 / 10 | 10 / 10 | 30 |
| 100 kayıt, dağınık | 0 / 10 | 10 / 10 | en az 43–97 |
| 1.000 kayıt, dağınık | 0 / 10 | 10 / 10 | en az 996–1.000 |

Gerçek sayıyı aşan ya da yanlış yere "tam" denen sayı çıkmadı. Süre medyanı 4,17 → 4,22 saniye (+%1,3), tepe
bellek 677 → 681 MB (+%0,5). Hatalar dört türdü, satır beş tür gösterir: daha çok tür tekrar ederse az
görülenler listeye giremez. 10 kayıt gibi daha seyrek dağınık hatalar burada denenmedi; yerel denemelerde
görünmediler.

Hata PR 20 ile geldi, düzeltmesi PR 21 ile birleşti.

## Sonraki değişiklik: kayıt sütunları ve gizli veri ön elemesi

PR 23, `main` (`99abdde`) ile karşılaştırıldı. "Sütunlar" (`41d8529`): aynı saniyedeki kayıtta zaman farkı
yazılmaz, sütunlar 1 MB'lık parçalardadır. "Son" (`fc7ff05`): ek olarak gizli veri araması yalnızca gizli veri
taşıyabilecek mesajlarda yapılır; önceki eleme sıradan mesajları da geçiriyordu.

| Log | Kaynak | Tekrar | Sürüm | `main` (sn) | Yeni (sn) | Fark | Tepe bellek |
|---|---|---:|---|---|---|---:|---|
| Olağan 500 MB | disk | 9 | Sütunlar | 3,24 [3,23–3,26] | 3,20 [3,19–3,23] | −%1,2 | 19,3 → 12,7 MB |
| Olağan 500 MB | disk | 9 | Son | 3,26 [3,24–3,26] | 2,94 [2,94–2,95] | −%9,6 | 19,4 → 12,8 MB |
| Olağan 500 MB | akış | 9 | Son | 4,17 [4,13–4,19] | 3,88 [3,86–3,94] | −%7,0 | 19,3 → 12,7 MB |
| Sel 500 MB | disk | 5 | Son | 3,85 [3,84–3,87] | 3,50 [3,49–3,52] | −%9,0 | 231 → 228 MB |
| Olağan 100 GB | akış | 1 | Sütunlar | 944 | 938 | −%0,7 | 1.846 → 1.372 MB |

- Talimat sayısı (20 MB, son sürüm): olağan logda −%8,0, selde −%7,1.
- 100 GB'ta kayıt başına 2,1 yerine 1,6 bayt düşüyor. Bellek hâlâ kayıt sayısıyla doğrusal büyür. Üreteç
  saniyede ortalama 4 kayıt yazar; saniyesine daha çok kayıt düşen bir logda kazanç daha büyük olmalıdır
  (ölçülmedi).
- Kalıp ve kayıt sayıları iki sürümde aynıdır.
- **Biriken yavaşlama.** 17 Aralık'taki `2566837` ile 500 MB'lık olağan logda (disk, EPYC 9V74) sütunlu ilk
  sürüm (`0c2917a`) %26,6 yavaştı: 2,84 → 3,59 saniye, talimat +%29,8. Arada gizli veri maskeleme, bellek
  sınırı ve yeni gruplama kuralları geldi. Ön eleme bunun yalnızca bir kısmını geri alır.
- Görevler: `hiz-202612271950-d40ed0`, `hiz-202612272010-ddccbd`, `hacim-100-202612271950-1e1f47`,
  `hiz-202612271940-d13a37` (son madde; eski yerel `main` dalı yüzünden yanlış tabanla başlamıştı, araç
  düzeltildi). Aynı nedenle `hacim-100-202612271940-837d7d` iptal edildi.

## Birikmiş yavaşlamanın giderilmesi

PR 24 (`429663a`). Talimatların hangi fonksiyonda çalıştığı dört sürümde sayıldı (`iz` profili, olağan 20 MB):

| Sürüm | Talimat (milyon) | En büyük değişiklik |
|---|---:|---|
| 17 Aralık (`2566837`) | 1.410 | |
| PR 18 (`6b8a2bb`) | 1.553 | Yığın izi satırlarında JSON alan adlarının aranması |
| PR 19 (`930e4ef`) | 1.818 | Gizli veri maskeleme |
| PR 23 (`caf68b7`) | 1.682 | Gizli veri ön elemesi |
| PR 24 (`429663a`) | 1.414 | Ucuz kısa metin araması, maskelemenin ön taraması |

17 Aralık sürümü ile PR 24, aynı makinede (EPYC 7763):

| Log | Kaynak | Tekrar | 17 Aralık (sn) | PR 24 (sn) | Fark | Tepe bellek |
|---|---|---:|---|---|---:|---|
| Olağan 500 MB | disk | 9 | 3,74 [3,69–3,75] | 4,03 [4,00–4,07] | +%7,8 | 18,7 → 12,7 MB |
| Olağan 500 MB | akış | 9 | 5,27 [5,22–5,34] | 5,55 [5,39–5,77] | +%5,4 | 18,6 → 12,5 MB |
| Sel 500 MB | disk | 5 | 4,73 [4,71–4,79] | 5,07 [5,02–5,11] | +%7,1 | 223 → 228 MB |

- Talimat farkı olağan logda +%0,3, selde +%1,7. Süre farkı kapanmadı: aynı sayıda talimat yaklaşık %7 daha
  uzun sürüyor. Nedeni sonradan ölçüldü: [kalan yavaşlama](#kalan-yavaşlamanın-nedeni).
- Önceki +%26,6 başka bir işlemcide ölçüldü, bu yüzden iki yüzde doğrudan çıkarılamaz. PR 23'e göre süre
  ayrıca ölçülmedi.
- Görevler: `iz-202612280738-5b99fd`, `iz-202612280738-2a8672`, `iz-202612280748-7d2d93`,
  `hiz-202612280748-b419e3`.

## Kayıt sayısından bağımsız bellek

100 GB'lık olağan logda tepe bellek 1.372 → 81 MB (−%94), süre +%1,9 (tek koşu); 10 GB'ta 144 → 79 MB, süre
+%3,2 (üç koşu). Kayıtlar doğrudan özete eklenince 100 GB'ta fark −%0,8 oldu (iki koşu). Bütün ölçümler ve yöntem: [bellek analizi](BELLEK-ANALIZI.md#ölçümler).

## Kalan yavaşlamanın nedeni

17 Aralık (`2566837`) ile 28 Aralık'taki `main` (`28a3807`), olağan 500 MB, disk:

| Ölçüm | 17 Aralık | main | Fark |
|---|---:|---:|---:|
| İşlemci süresi, 8 dizilişin ortancası (Xeon 6975P-C) | 2,476 sn | 2,605 sn | **+%5,2** |
| Süre örneklemesi, 15 koşu (EPYC 9V74) | 2.847 ms | 2.955 ms | +%3,8 |
| Talimat (20 MB) | 1.410 milyon | 1.414 milyon | +%0,3 |
| L1 önbellek ıskası (20 MB, benzetim) | 2,2 milyon | 1,9 milyon | −%15 |
| Yanlış tahmin edilen dal (20 MB, benzetim) | 10,8 milyon | 11,2 milyon | +%4,3 |

- Yavaşlama gerçektir: kodun bellekteki yerinden gelen oynama (%1,9–4,0) ortancalarda büyük ölçüde elenir. Önbellek neden değildir.
- Süre örneklerinde en büyük yeni kalem **gizli veri ön taramasıdır** (`secrets::possible`): 123 ms, mesaj başına yaklaşık
  28 ns. Farkın tamamı (108 ms) kadardır. Öteki artışlar (farklı mesaj sayımı, istisna çözümlemesi) ve azalmalar (metin
  araması, kümeleme) birbirini götürür. Fonksiyonlar iki sürümde ayrı bölündüğü için kalemler birebir eşlenemez.
- Yerelde iki ucuz tarama denendi: 64 baytlık bloklarla bit maskesi (32 → 64 ns, yavaş) ve artık baytsız döngü
  (32 → 28 ns, toplamda yaklaşık %0,7). İkisi de eklenmedi. Bedel, parolaları ve anahtarları gizlemenin karşılığıdır.
- Görevler: `yerlesim-202612281819-6788b4`, `iz-202612281851-f79839`, `iz-202612281933-ab7d46`.

## Birden çok çekirdek

29 Aralık 2026. Satırlar ayrılırken, ayrıştırılırken ve maskelenirken birkaç çekirdek çalışır; kalıplar, sayılar ve
bellek sınırı logun sırasıyla tek iş parçacığında ilerler
([nasıl](nasil-calisir.md#akışlı-okuma-ve-bellek)). Taban `eb8fe50` (`main`), ölçülen `b0f488b`; 4 çekirdek,
ortanca [en az–en çok].

| Log | Tekrar | Süre (sn) | İşlemci süresi (sn) | Tepe bellek (MB) | İşlemci |
|---|---:|---|---|---|---|
| Olağan 500 MB, disk | 9 | 2,56 [2,51–2,77] → **0,98** [0,96–1,09] (−%61,7) | 2,56 → 3,76 (+%47,1) | 13,5 → 38,2 | Xeon 6973P-C |
| Olağan 500 MB, akış | 9 | 3,88 [3,79–4,11] → **1,94** [1,55–2,10] (−%50,1) | 3,12 → 3,22 (+%3,4) | 13,6 → 38,1 | aynı |
| Sel 500 MB, disk | 5 | 3,37 [3,34–3,50] → **1,50** [1,44–1,52] (−%55,4) | 3,36 → 4,78 (+%42,0) | 239 → 247 | aynı |
| Olağan 10 GB, akış | 3 | 97,4 [96,3–99,4] → **47,9** [47,8–48,9] (−%50,8) | 77,9 → 84,5 (+%8,4) | 79 → 105 | EPYC 9V74 |
| Sel 10 GB, akış | 3 | 108,9 [108,5–109,9] → **46,4** [45,1–47,6] (−%57,4) | 90,7 → 106,5 (+%17,4) | 470 → 496 | aynı |
| Olağan 100 GB, akış | 2 | 805 [802–809] → **390** [390–390] (−%51,5) | 647 → 669 (+%3,3) | 79 → 110 | Xeon 6973P-C |

- 100 GB 870 milyon kayıttır: saniyede 2,2 milyon kayıt, 256 MB. Tek çekirdekte 1,1 milyondu.
- **İşlemci süresi neden artıyor?** Yapılan iş artmadı: aynı 20 MB'lık log %4,6 (sel %2,1) daha az talimatla okunuyor.
  Diskten okurken dört sanal çekirdeğin dördü de doludur; ikisi bir gerçek çekirdeği paylaştığında her biri yavaşlar.
  Artışın bundan geldiği büyük olasılıktır, ayrıca ölçülmedi.
- **Ara sürüm.** İlk paralel sürüm (`4185c09`) 100 GB'ı EPYC 7763'te 1.129 saniyeden 566 saniyeye indirdi
  (−%49,9, 2 tekrar), 10 GB'ta dört çekirdeğin ortalama 1,75'ini kullanabildi: boruyu okuyan iş parçacığı
  ötekileri bekletiyordu. Girdiyi önden okuyan ayrı bir iş parçacığı eklendi.
- **Neden dört kat değil?** Üreteç de aynı dört çekirdekte çalışır, kümeleme tek iş parçacığındadır ve makinenin dört
  çekirdeği sanaldır. Yerelde, 8 çekirdekli bir dizüstü işlemcide (i5-12450H) diskten okunan olağan 200 MB 4,8 kat hızlandı
  (1,22 → 0,25 sn).
- **Bellek.** Fark, okunmayı bekleyen parçalar ve iş parçacıklarının kendi arabellekleridir; logun boyuyla büyümez.
- **Doğruluk.** 196 rapor (7 log × 7 seçenek × 4 biçim) ve sıkıştırılmış, borudan ya da birden çok dosyayla okunan
  50'den çok rapor daha önceki sürümle bayt bayt aynı. Testler rastgele, karışık biçimli logları 97 bayttan 5 KB'a
  parçalarla, iki ve üç işçiyle okur; sonuç tek iş parçacığındakiyle aynı olmalıdır.
- Görevler: `hiz-202612292052-e985f6`, `hacim-10-202612291923-2529a5`, `hacim-100-202612291948-44743f`, `hacim-100-202612291914-1835e3` (ara
  sürüm), `hacim-10-202612291852-aeb9c1` (ara sürüm).

### Başka araçların yanında

Aynı makine (EPYC 9V74, 4 çekirdek), aynı 1 GB'lık yapay erişim logu (5,0 milyon kayıt), 5 tekrarın ortancası. Her araç logun
bütününü okudu; bunu kendi raporundaki sayı gösterir.

| Araç | Ne yaptı | Süre (sn) | Saniyede kayıt | Tepe bellek (MB) |
|---|---|---:|---:|---:|
| `wc -l` (alt sınır) | satırları saydı | 0,11 | — | — |
| **veylog** | kalıpları, sayıları ve zamanları çıkardı, maskeledi | **2,24** | 2,25 milyon | 33 |
| veylog, önceki sürüm | aynısı, tek çekirdekte | 5,81 | 864 bin | 17 |
| lnav 0.14.1 | durum kodlarını saydı (SQL) | 15,56 | 323 bin | 288 |
| angle-grinder 0.19.6 | durum kodlarını saydı | 22,56 | 223 bin | 5 |
| GoAccess 1.13.1, 4 iş parçacığı | bütün panelleri, JSON | 47,43 | 106 bin | 334 |
| GoAccess 1.13.1, 1 iş parçacığı | aynısı | 71,37 | 70 bin | 321 |

Kalıp çıkaran en yakın akraba Drain3 0.9.11'dir (Python). 50 MB'lık olağan Laravel logunda Drain3 2,52 saniye (saniyede 173 bin
kayıt), veylog 0,13 saniye (3,4 milyon) sürdü.

Bu tablo "hangisi daha iyi" sorusunu yanıtlamaz:

- Araçlar başka işler yapar. GoAccess ziyaretçi, adres ve tarayıcı panelleri üretir; lnav etkileşimli bir görüntüleyicidir ve
  logu dizinler. Her birine kendi yapabildiğine göre hafif bir iş verildi, aynı iş değil.
- Tek bir yapay log, tek bir makine. Ayarları her aracın varsayılanıdır; kendi yazarları daha hızlısını bulabilir.
- Drain3 yorumlanan bir dilde yazılmıştır; fark algoritmanın değil, büyük ölçüde dilin farkıdır.

Görev: `benzerler-202612291855-fdedc9` (veylog'un ara sürümüyle, `4185c09`).

## 1, 10 ve 100 GB

30 Aralık 2026. Taban `eb8fe50`: çok çekirdekli okumadan ve [algoritma değişikliklerinden](ALGORITMA-MATEMATIK-RAPORU.md) önceki sürüm. Ölçülen `84631a3`: PR 49–58'in
hepsi. 4 çekirdek; üreteç ile program aynı makinede çalışır. Ortanca [en az–en çok].

| Log | Tekrar | Süre (sn) | İşlemci süresi (sn) | Tepe bellek (MB) | İşlemci |
|---|---:|---|---|---|---|
| Olağan 1 GB, akış | 3 | 7,18 [7,18–7,19] → **3,78** [3,43–3,87] (−%47,4) | 5,64 → 6,32 (+%12,1) | 19,9 → 45,8 | Xeon 6975P-C |
| Olağan 1 GB, disk | 3 | 5,22 [5,22–5,23] → **1,97** [1,97–1,98] (−%62,3) | 5,22 → 7,68 (+%47,1) | 19,9 → 45,3 | Xeon 6975P-C |
| Sel 1 GB, akış | 3 | 8,45 [8,37–8,45] → **3,59** [3,55–3,60] (−%57,5) | 6,94 → 8,99 (+%29,4) | 407 → 440 | Xeon 6975P-C |
| Olağan 10 GB, akış | 3 | 109,5 [109,0–109,7] → **51,6** [51,5–51,7] (−%52,9) | 88,1 → 94,1 (+%6,8) | 79,2 → 106 | EPYC 9V74 |
| Sel 10 GB, akış | 3 | 121,9 [121,1–122,1] → **48,4** [48,3–48,4] (−%60,3) | 101,8 → 125,7 (+%23,5) | 470 → 495 | EPYC 9V74 |
| Olağan 100 GB, akış | 2 | 1.154 [1.144–1.164] → **544** [543–545] (−%52,9) | 934 → 1.058 (+%13,3) | 79,1 → 107 | EPYC 7763 |

- **100 GB 9 dakika 4 saniyede okundu:** saniyede 1,6 milyon kayıt, 184 MB. Önceki sürüm aynı makinede 19 dakika 14 saniye sürdü.
- **İşlemci süreyi çok, kazancı az değiştirir.** 29 Aralık'taki 100 GB koşusu daha hızlı bir işlemcideydi: 805 → 390 sn, −%51,5
  ([üstteki bölüm](#birden-çok-çekirdek)). Aynı tür işlemcide bile iki 10 GB koşusunun tabanı 97,4 ve 109,5 saniyeydi (%12). Bir satırın
  süresi yalnızca kendi tabanıyla karşılaştırılır.
- **Bellek logun boyuyla büyümedi:** olağan logda 10 GB'ta 106, 100 GB'ta 107 MB.
- **Diskten okuma borudan hızlıdır,** çünkü boruda üreteç de aynı dört çekirdekte çalışır. Diskten 1 GB: saniyede 4,4 milyon kayıt.
- Taban bütün değişikliklerden öncedir, bu yüzden hangisinin ne kattığı bu tablodan okunamaz. Süreyi kısaltan çok çekirdekli okumadır;
  ötekilerin etkisi tek tek ölçüldü ([özet](ALGORITMA-MATEMATIK-RAPORU.md#bütün-algoritmalar-tek-bakışta)).
- Sonraki üç değişiklik 500 MB'lık loglarda ayrı ölçüldü (taban `fda5193`): süre PR 60'ta (bellek sınırı) en çok %1,9, PR 62'de (gizli değerler)
  en çok %1,7, PR 63'te (log biçiminin tanınması) en çok %0,9 uzadı (`hiz-202612301210-35c5d1`, `hiz-202612301211-d97aa8`,
  `hiz-202612301257-36b1ff`).

Görevler: `hacim-kucuk-202612301220-bd56c2`, `hacim-10-202612301135-6ebc1e`, `hacim-100-202612301129-3dc83b`.

## Yapılmayan ve tamamlanmayan testler

- `benzerler-duman-202612291852-4a65a3` başarısız oldu: Drain3'ün satır sayımı yığın izlerini kayıt sayıyordu.
  Düzeltilip yinelendi.

- `hiz-202612271830-78ffe0`: uzak makinede valgrind kurulamadığı için başarısız oldu. Sonucu kabul edilmedi,
  kurulum düzeltilip yinelendi.
- `duman-202612271805-f2c2cf`: uzak oturum sonucunu gönderemedi (GitHub 403), ölçüm yok.
- 100 GB'lık koşular 28 Aralık'a kadar tek tekrardır ve iki sürüm hep aynı sırayla çalıştı: tek bir farktan sonuç
  çıkarılmamalı. 29 ve 30 Aralık'taki koşular iki tekrardır; üç tekrar bir görevin süre sınırına sığmaz.
- 100 GB koşusunun bellek eğrisi baş kısımda seyrektir (ölçüm aracındaki kusur sonradan düzeltildi); tepe
  değer çekirdekten geldiği için bundan etkilenmez.
- 100 GB diskten okuma: makinenin diski yetmez, yalnızca akışla ölçüldü.
- Sabit yük altında en uzun koşu iki saattir: [kararlılık raporu](KARARLILIK-RAPORU.md).
- Gerçek log kullanılmadı. Bütün oranlar sentetik veriye aittir.
