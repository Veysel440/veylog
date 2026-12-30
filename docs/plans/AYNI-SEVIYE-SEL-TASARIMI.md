# Tasarım: aynı seviyedeki selde kaybolan nadir hatalar

Durum: **uygulandı** (`src/drain/outliers.rs`, `Depo::ayrilanlar`). Ölçümler main'in `d3988c9` sürümü ile,
aksi yazılmadıkça geçici bir kopyadaki prototip arasında, 28 Aralık 2026'da yerel bilgisayarda (Windows 11)
yapıldı. Loglar yapaydır. Uygulamanın tasarımdan farkları ve kendi ölçümleri: [Uygulanan](#uygulanan).
30 Aralık'ta ölçütler yeniden kuruldu: [Ölçütlerin yenilenmesi](#ölçütlerin-yenilenmesi). Oraya kadarki bölümler ilk
ölçütleri anlatır.

## Özet

- **Sorun:** 200.000 kayıtlık bir ERROR selinin içindeki 200 nadir ERROR'dan yalnızca 1'i raporda kendi
  satırında duruyor. Ötekiler sayılıyor ama karışık satırın içinde görünmüyor.
- **Öneri:** Okuma bitince karışık satıra bir kez daha bakmak ve selden belirgin biçimde ayrılan mesajları kendi
  satırına çıkarmak.
- **Sonuç:** Prototipte 1 / 200 yerine **200 / 200**. Uygulamada süre 61 senaryoda en çok %5
  arttı; sel olmayan loglarda ek iş yok denecek kadar az.
- **Sınır:** **Bir kez** görülen ve kelimeleri selden ayrılmayan hata yine kaybolur. Onu selden ayıran bir
  bilgi yoktur. Nadir hatalar taşma kümesinin %5'ini aşarsa da ayrılmazlar.

## Kayıp nerede oluyor

| Yer | Ne oluyor | Bu tasarım çözer mi? |
|---|---|---|
| Dolu yaprak | Aynı uzunluktaki 1.000 kalıptan sonra, seviyenin payı da dolunca yeni mesajlar taşma kümesine (karışık satıra) gider | **Evet** |
| Bellek sınırı | 512 MB ve seviyenin yedeği dolunca yeni mesaj saklanmaz, `<OTHER>` satırında sayılır | Hayır: metin artık yoktur |
| Değişken konum | Sel ile nadir hata aynı kelimeyle başlar ve öteki konumları sürekli değişirse hepsi `Islem <*> <*> …` kalıbına girer | Hayır: taşma değil, normal birleşme |

Seviye payı (`drain::Share`) yalnızca seli **farklı** seviyedeyse nadir hatayı korur. İstisnası olan hatalar bir
ölçüde korunuyor: rapor, taşma kümesini parmak izine göre zaten ayırıyor. Asıl kaybolan, istisnası olmayan
mesajlardır.

## Önerilen yöntem

Taşma kümesine düşen mesajların metni bugün de saklanıyor. Yani bilgi kaybolmuyor, yalnızca tek satırda
gösteriliyor. Yöntem okuma bitince, her taşma kümesi için ayrı ayrı çalışır:

1. **Sık tekrar eden:** Mesajın sayısı, kümedeki ortanca (medyan) sayının en az iki katı mı? Her mesajı bir kez
   görülen bir selde, iki kez görülen hata böyle ayrılır.
2. **Yabancı kelimeli:** Mesajın kelimelerinin yarısından fazlası, o konumda en çok 5 farklı mesajda mı geçiyor?
   Aynı kelimeleri karıştırıp duran bir selde, başka kelimelerle yazılmış hata böyle ayrılır.
3. **Güvenlik kuralı:** Bir ölçüt kümedeki mesajların %5'inden fazlasını seçiyorsa selin kendisini seçiyordur; o
   ölçüt kullanılmaz.
4. **Tavan:** Taşma kümesi başına en çok 1.000 mesaj ayrılır; önce çok tekrar eden, eşitse önce görülen.
5. Seçilenler kendi aralarında yeniden kümelenir. Geri kalanlar karışık satırda kalır.

Beşinci adımda değişken konum öğrenme **kapalı** olmalıdır. İlk prototipte açıktı: ayrılan mesajlar 100'ü
geçince Drain onları yeniden birleştirdi ve 200 hatadan yalnızca 103'ü kurtuldu.

Kelime sayımı sabit boyda (4 MB) bir tabloda yapılır. Özet çakışması bir kelimeyi olduğundan sık gösterebilir;
bu yalnızca bir hatanın ayrılmamasına yol açar, sayıları bozmaz.

## Ölçümler

"Korunan": kendi satırında ve doğru sayıyla duran nadir hata. Her nadir hata iki kez görülüyor. Bütün
senaryolarda toplam kayıt sayısı doğru kaldı.

| Senaryo (200.000 kayıt) | Nadir | Bugün | Prototip | Satır |
|---|---:|---:|---:|---|
| ERROR seli → ERROR, dar | 200 | 1 | **200** | 1.100 → 1.299 |
| ERROR seli → ERROR, dar | 1.000 | 5 | **1.000** | 1.100 → 2.095 |
| ERROR seli → ERROR, geniş | 10.000 | 9.415 | **10.000** | 10.511 → 11.096 |
| CRITICAL seli → CRITICAL, dar | 200 | 1 | **200** | 1.100 → 1.299 |
| CRITICAL seli → CRITICAL, dar | 10.000 | 52 | **1.052** | 1.100 → 2.100 |
| Sürekli değişen kalıp, dar | 200 | 45 | **200** | 37.934 → 38.089 |
| Sürekli değişen kalıp, geniş | 1.000 | 280 | **1.000** | 37.974 → 38.694 |
| INFO seli → CRITICAL, dar | 10.000 | 1.003 | 1.003 | değişmedi |

- **Değişmeyenler:** Bozuk satır, çok satırlı istisna, tek kalıbın 200.000 hali, uzun satır ve bellek sınırı
  senaryolarında korunan hata ve satır sayısı aynı. `ornekler/` altındaki üç logun JSON ve Markdown çıktısı
  birebir aynı.
- **INFO → CRITICAL, 10.000:** İyileşmedi, çünkü nadir hatalar CRITICAL payını kendileri dolduruyor. Taşma
  kümesinde selden değil birbirlerinden ayrılmaları gerekiyor; güvenlik kuralı bunu bilerek yapmıyor.
- **Süre:** 200 nadir ERROR senaryosu, dörder ölçüm: 3,75–3,83 → 3,98–4,08 sn. Ayıklamanın kendisi sel
  senaryolarında 0,2–0,6 saniye.
- **Bellek:** Aynı senaryoda en yüksek kullanım iki sürümde de 160 MB.
- **Testler:** Prototip mevcut testlerin hepsinden geçti (1.067 test; zaten devre dışı olan 12 test çalıştırılmadı).

### Bir kez görülen hatalar

60.000 kayıtlık ERROR seli, hepsi aynı kelimeyle başlıyor, 200 nadir hata:

| Sel | Görülme | Bugün | Prototip | Boşuna açılan satır |
|---|---:|---:|---:|---:|
| Aynı kelimelerin birleşimleri | 1 | 3 | **200** | 0 |
| Aynı, daha çok tekrarlı | 1 | 11 | **200** | 0 |
| Benzersiz kelimeler (ortak ilk kelime yok) | 1 | 4 | 4 | 0 |
| Benzersiz kelimeler (ortak ilk kelime yok) | 2 | 4 | **200** | 0 |
| Benzersiz ya da doğal dil gibi, ortak ilk kelimeli | 1 ve 2 | 0 | 0 | 0 |

Son satır "değişken konum" kaybıdır: 60.000 kaydın hepsi tek kalıpta birleşiyor.

Ölçütler ayrı bir benzetimde, 100.000 kayıtlık yedi sel türünde de denendi. Doğal dile benzeyen selde 200 hata
korunurken **112–136 sel mesajı da** boşuna satır aldı. Kelimelerinin yarısı selle ortak olan ve bir kez görülen
hatalar yedi selin altısında hiç korunamadı, doğal dile benzeyende 62 / 200 kaldı.

## Değerlendirilen öteki yollar

| Yol | Neden seçilmedi | Dayanak |
|---|---|---|
| Yaprağı büyütmek | Sel yeni yeri de doldurur; her mesaj daha çok kümeyle karşılaştırılır | Akıl yürütme |
| Eskiyi silmek (LRU) | Tam da nadir olanı siler: %2–5 korunuyor | Önceki benzetim |
| En kalabalık sınıftan silmek | Benzetimde %83–100, ama okurken küme silmeyi gerektirir; örnekler, ikinci tur ve önbellek buna bağlı | Önceki benzetim |
| İstisna sınıfına ayrı pay | İstisnalı kayıtlar zaten parmak iziyle ayrılıyor; istisnasız mesajlara yararı yok | Kod okuma |
| Yalnızca tekrar sayısı | Bir kez görülenleri ve tekrarlı seldeki hataları kaçırıyor | Bu benzetim |
| Yalnızca yabancı kelime | Seli de benzersiz kelimelerden oluşan hataları kaçırıyor | Bu benzetim |

Önceki benzetim: [ALGORITMA-ARASTIRMA-RAPORU.md](ALGORITMA-ARASTIRMA-RAPORU.md), §4.2.

## Uygulanan

Tasarımdan farkları:

- **İstisnası olan kayıtlar ayrılmaz.** Parmak izi onları zaten tek satırda toplar; ayrılsalardı aynı yerdeki tek
  bir hata birkaç satıra bölünürdü.
- **Önbellek ve seyrek yenileme yok.** Canlı izlemede ayırma, 200.000 kayıtlık bir selin çiziminde 0,13 saniye
  sürüyordu (hızlandırmadan önce); aynı çizimin öteki işleri yaklaşık 2 saniye.
- **20'den az mesajı olan** taşma kümesine bakılmaz.

Ölçümler. Uzaktakiler GitHub Actions'ta, main'in `d3988c9` sürümüyle karşılaştırılarak yapıldı:

- **Korunan hatalar:** 61 senaryonun 15'inde arttı, hiçbirinde azalmadı. Toplam 215.200 nadir hatadan korunan
  109.198 → **115.915**. Yukarıdaki iki tablonun bütün satırları da yerelde aynı çıktı.
- **Normal log:** 20 MB'ta komut sayısı 1.414,3 → 1.414,4 milyon (+%0,01; ilk sürümde ölçüldü).
- **Testler:** 1.095 test yerelde geçti. Yenileri ölçütleri, %5 kuralını, 1.000 tavanını, 100'den fazla ayrılan
  mesajı, istisnaları, `--memory`yi ve canlı izlemeyi sınar.
- **`--memory`:** Ayrılmış bir hata, sel büyüyünce yeniden "ilk kez" sayılmıyor.
- **Bellek:** En yüksek kullanım en çok %2,8 arttı.
- **Süre:** İlk sürüm (`fb424a5`) hedefi aşıyordu. Kelimelerin özeti artık mesaj tek kez taranırken çıkarılıyor
  (`e30fc75`): 200.000 mesajda 120 → 37 milisaniye.

| Senaryolar (her birinin ortancası; en kötüsü) | İlk sürüm | Son sürüm |
|---|---:|---:|
| ERROR seli → ERROR | +%10,4; +%11,7 | +%1,5; +%3,0 |
| CRITICAL seli → CRITICAL | +%10,9; +%13,7 | +%2,6; +%4,5 |
| INFO seli → CRITICAL | +%8,0; +%10,3 | +%1,4; +%3,1 |
| 61 senaryonun en kötüsü | +%13,7 | +%5,0 |

İki koşu farklı işlemcilere düştü (Intel, AMD); iyileşmenin ne kadarının koddan geldiği bu yüzden tam
bilinmiyor. Hiç ayırma yapılmayan uzun satır senaryosunda fark ilk koşuda −%1,6, ikincisinde +%3,3: birkaç
yüzdelik farklar ölçüm gürültüsüdür.

## Ölçütlerin yenilenmesi

30 Aralık 2026. İlk ölçütlerin iki eksiği vardı:

- **Uçurum.** Mesajların %5'inden bir fazlasını seçen ölçüt hiçbirini ayırmıyordu: 100 mesajlık bir kümede tekrar eden
  5 hatanın 5'i, 6 hatanın 0'ı kendi satırını alıyordu.
- **Aileler.** Mesajına bir ad yazan hatanın (`stok servisi <ad> için yanıt vermedi`) kayıtları hiç ayrılmıyordu: her mesaj
  bir kez görülür, kelimeleri de kendi aralarında yaygındır, yani "yabancı" sayılmaz.

### Yöntem

Sel, her kelimenin kendi konumunda kaç mesajda geçtiğiyle tarif edilir. Payı p olan kelimenin şaşırtıcılığı −ln p'dir;
kelimeler birbirinden bağımsız dağılsaydı bir kelime kümesi n·e^(−toplam şaşırtıcılık) mesajda birlikte görülürdü. Ölçülen bundan
yeterince çoksa kelimeleri bir araya getiren rastlantı değildir. Sıra: aileler (tek satır), tekrar edenler, yabancılar.
Süre O(n·w), bellek mesaj başına birkaç bayt ve en çok 4 milyon sayaçlık tablolardır.

Satır sayısı yalnızca seçilenlerin payına bakar: %5'e kadar hepsi (en çok 1.000), %10'da 50, arada orantılı.

### Neye ne kadar güvenilir?

n mesaj, w kelime. "Rastlantı" için model: her konumun kelimeleri birbirinden bağımsız karıştırılır, hangi kelimenin kaç
mesajda geçtiği aynı kalır.

| Özellik | Dayanağı |
|---|---|
| Rastlantı bütün selde ortalama en çok 28 aile açar | **İspat**, model altında, her n için (aşağıda) |
| Nadir kelime sayısının dağılımı | **İspat**, model altında: bağımsız ve farklı olasılıklı olayların sayısı (Poisson-binom), tam hesaplanır |
| Yabancılarda yanlışların payı en çok %5 | **Yaklaşık.** Eşik Benjamini–Hochberg kuralıdır; güvencesi mesajların bağımsızlığını ister, burada tam sağlanmaz |
| Tekrar edenlerin rastlantı sınaması | **Yaklaşık.** Paylar farklı mesajlardan sayılır; denemelerde en çok 50 gereksiz satır |
| Bir ölçütün seçtikleri bir artınca satırları en çok bir eksilir; %5'e kadar hepsi gösterilir | **İspat**; ayrıca 51 ile 1.000.000 mesaj arasında dokuz küme boyunda, 70.000'e kadar her seçim sayısıyla sınandı |
| Sonuç mesajların sırasına bağlı değildir | **Test**: karıştırılmış girdiler |
| Benzersiz kelimeli bir selde bir kez görülen hata ayrılamaz | **İspat**: hatanın kelimeleri selin bir mesajınınkilerle yer değiştirirse log, sırası dışında aynı kalır; kelimelerin anlamına ve mesajın yerine bakmayan hiçbir kural ikisini ayıramaz |

**Ailelerin ispatı.** Bir mesaj S kümesini taşısın; cᵢ, i. kelimenin geçtiği mesaj sayısı, q = ∏(cᵢ/n). Başka belirli k mesajın
hepsinin S'yi taşıma olasılığı ∏ᵢ∏ⱼ₌₁ᵏ (cᵢ−j)/(n−j) ≤ qᵏ'dir, çünkü cᵢ ≤ n iken (cᵢ−j)/(n−j) ≤ cᵢ/n. En az k başka mesajın
taşıma olasılığı bu yüzden en çok C(n−1,k)·qᵏ ≤ (nq)ᵏ/k! ≤ (e·nq/k)ᵏ/e'dir. Program S'yi ancak (e·nq/k)ᵏ ≤ 50/n ise açar; bu
koşulu sağlayan k'ler belli bir k₀'dan sonrakilerin hepsidir, o hâlde bir mesajın bir kümesi rastlantıyla en çok 50/(e·n) olasılıkla
açılır. Mesaj başına en çok üç küme denenir ve açılan bir aileyi en az iki mesaj bulur: beklenen aile sayısı
≤ 3n·50/(e·n)/2 = 75/e < 28. Sayaç tablosundaki çakışmalar kelimeyi olduğundan sık gösterir, yani yalnızca daha az aile açtırır. ∎

### Ölçümler

Bütün program, yerel; 60.000 kayıtlık, 6 kelimelik seller, nadir hatayla aynı seviyede. Kendi satırını bulan hatalar:

| Sel | Nadir hata | WARNING: önce → sonra | ERROR: önce → sonra |
|---|---|---:|---:|
| Bütün kelimeleri benzersiz | 20 aile | 0 → **20** | 0 → **20** |
| | 200 tekrar eden | 200 → 200 | 200 → 200 |
| | 4.000 tekrar eden | 0 → **728** | 4.000 → 4.000 |
| | 200 ya da 4.000 bir kez görülen | 0 → 0 | 0 → 0 |
| Kelimelerinin yarısı sabit | 20 aile | 0 → **20** | 0 → **20** |
| | 4.000 tekrar eden | 0 → **1.645** | 4.000 → 4.000 |
| | 200 bir kez görülen | 200 → 200 | 200 → 200 |
| | 4.000 bir kez görülen | 0 → **710** | 0 → **710** |
| Kendi mesajlarını tekrarlayan | 20 aile | 0 → **20** | 0 → **20** |
| | 200 tekrar eden | 0 → 0 | 200 → 200 |
| Az kelimeyi karıştıran; doğal dildeki gibi dağılan | hepsi | değişmedi | değişmedi |

ERROR'da tekrar edenler, seçime değil kalan yerin dağıtılmasına ([kurallar](../nasil-calisir.md#selden-ayırma)) borçludur.

Seçimin kendisi (taşma kümesi doğrudan verilir; 198 durum, ölçüt ayarlanırken kullanılmayan beş ayar): bulunan
hataların payı %18–24'ten %67–70'e çıktı. Aynı 198 durumdaki gereksiz satırların toplamı 7.645 → 2.167,
428 → 13.591, 6.957 → 2.386, 0 → 2.196 ve 12.272 → 2.063 oldu: beş ayarın ikisinde arttı.

Bedeli yalnızca selde vardır, çünkü seçim ancak taşma kümesinde çalışır: 25 MB'lık üç selde süre %4–7 uzadı (en iyi koşu; 5 tekrar),
1 milyon kayıtlık dört selde işlemci süresi −%3 ile +%3 arasında değişti (tek koşu). Tepe bellek aynı kaldı (663 → 666,
427 → 431, 494 → 490, 567 → 567 MB). 196 rapordan 184'ü birebir aynı; değişen 12'si tek bir sel logunundur, karışık
satırdaki kayıtlar 8.403'ten 8.095'e indi.

Bulut (`5a28161`, taban `eb8fe50`; aynı makine):

- Doğruluk (`dogruluk-202612300728-dabf54`): 61 senaryonun hiçbirinde korunan hata azalmadı ya da artmadı; bu
  senaryolarda aile ve %5'i aşan nadir grup yoktur. Tek koşuda süre ortanca 0,05 sn, en çok 0,10 sn uzadı; en büyük oran
  %7 (200.000 kayıtlık sel, 1,00 → 1,07 sn). 1.013 birim ve 219 laboratuvar testi geçti.
- Hız (`hiz-202612300728-7e2f92`), 500 MB: olağan log 2,62 → 2,63 sn (9 tekrar), sel 3,23 → 3,24 sn (5 tekrar);
  20 MB'ta komut sayısı +%0,1 ve +%0,0.

### Kalan sınırlar

- Adı, öteki kelimeleriyle aynı sıklıkta geçen iki kişilik bir aile ayrılamayabilir: hangisinin ad olduğu belli değildir.
- Mesajların yarısından çoğu tekrar ediyorsa ortanca da tekrarlıdır; "tekrar eden" ölçütü o noktada en çok 50 satırlık bir
  sıçrama yapar.
- Az kelimeli bir selde (konum başına 60 kelime) rastlantıyla birkaç ikili aile açılır.
- 50 ve daha az mesajlı taşma kümelerinin hepsi açılır. Böyle bir küme ancak dolu bir yapraktan taşar; yaprak zaten en
  az 1.000 satırdır, eklenen en çok %5'tir.
- Eşikler yapay loglarla seçildi, gerçek bir sel logunda denenmedi.

Aynı fikir başka alanlarda bilinir: bir kelime kümesinin rastlantıya göre anlamlı sıklıkta görülmesi (sık küme madenciliğinde
istatistiksel anlamlılık). Buradaki birleşim Veylog'a göre kuruldu; literatürde aynısı aranmadı, "ilk" olduğu iddia edilmiyor.

## Uygulama planı

- **`src/drain/`**: Ayırma, saf bir işlev olarak ayrı bir dosyada: taşma kümesinin mesajları ve sayıları girer,
  seçilenler çıkar.
- **`src/depo.rs`**: Okuma bitince çalışır. Sonuç okuma durumuna **yazılmaz**, rapor için ayrı tutulur. Canlı
  izlemede okuma sürdüğü için prototipteki gibi küme numarasını değiştirmek yanlış olur.
- **`src/rapor.rs`**: Ayrılan satır normal satır gibi görünür. Karışık satırın adedi ayrılanlar kadar azalır.
- **Canlı izleme**: Taşma kümesi değişmediyse yeniden hesaplanmaz. Değiştiyse çizim başına 0,2–0,6 saniye
  fazla olabilir; seyrek yenileme gerekir. Prototip izlemeyi kapsamıyor.
- Yeni bağımlılık, yeni komut satırı seçeneği ve çıkış kodu değişikliği yok.

## Riskler

1. **%5 kuralı küçük taşma kümelerinde erken devreye girer.** Sel birçok uzunluğa ve seviyeye dağılmışsa her
   kümede az mesaj olur: "sürekli değişen kalıp, dar" senaryosunda 1.000 nadir hatadan korunan 193'te kaldı.
   30 Aralık'taki ölçütlerde bu kural yumuşadı.
2. **`--memory` ile "ilk kez görüldü".** Bir mesaj bir raporda karışık satırda, ötekinde kendi satırında
   olabilir ve yanlışlıkla yeni sayılabilir. Uygulamada ayrıca sınanmalı; `--fail-on first-seen` buna bağlı.
3. **Boşuna satır.** Doğal dile benzeyen sellerde küme başına yüz kadar gereksiz satır çıkabilir. Tablo yine
   ilk 10'u gösterir, ama `--all` ve JSON uzar.
4. **Eşikler (2 kat, 5 mesaj, %5, 1.000) yapay loglarla seçildi.** Gerçek bir sel logunda denenmedi.

## Kabul koşulları

- `error-seli-error` ve `kritik-sel`, 200 dar: en az 199 / 200.
- Taşma kümesi olmayan her logda çıktı birebir aynı; doğruluk laboratuvarı aynı.
- 61 uzak senaryonun hiçbirinde korunan hata sayısı düşmez.
- Selsiz logda süre farkı ölçüm gürültüsünün içinde; selde en çok +%10. En yüksek bellek en çok +%5.
- Canlı izleme ile bir kerede okuma, aynı kayıtlarda aynı satırları verir.
- Kayıt sırası dışındaki hiçbir şey sonucu değiştirmez: aynı log her çalıştırmada aynı raporu verir.
- Yeni testler: ölçütlerin her biri, %5 kuralı, 1.000 tavanı, 100'den fazla ayrılan mesaj, `--memory` ve izleme.
