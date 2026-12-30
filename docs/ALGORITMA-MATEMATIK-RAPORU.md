# Algoritmaların matematiği

30 Aralık 2026, `main` `fda5193`. Veylog'un algoritmaları ne yapar, haklarında ne kanıtlanabilir, ne yalnızca
ölçülmüştür? Programı kullanmak için bu belge gerekmez; hesapların ayrıntısı [Nasıl çalışır](nasil-calisir.md) ile
[Karşılaştırma ve ani artışlar](karsilastirma-ve-ani-artis.md) belgelerindedir.

**İçindekiler:** [Özet](#özet) · [Kanıt türleri](#kanıt-türleri) · [İstenen özellikler](#istenen-özellikler) ·
[Altı geliştirme](#altı-geliştirme) (A–F) · [Öteki algoritmalar](#öteki-algoritmalar) ·
[Kanıtlanamayanlar](#kanıtlanamayanlar) · [Bulunan kusurlar](#bulunan-kusurlar) ·
[Özgün geliştirme alanları](#özgün-geliştirme-alanları) · [Süren ölçümler](#süren-ölçümler) · [Kaynaklar](#kaynaklar)

## Özet

| | Konu | Durum | En önemli sonuç | Bedeli ya da sınırı |
|---|---|---|---|---|
| A | Selden nadir hata ayırma | `main`'de (PR 50) | Ad taşıyan hata aileleri 0/20 → 20/20; bir hata fazla gelince ötekiler kaybolmuyor | Beş ayarın ikisinde gereksiz satır arttı |
| B | Kalıp genişletme | `main`'de (PR 54) | O(w + k²) → O(w); 4.096 kelimede 1.147 → 82 µs | Bütün programda ölçülebilir kazanç yok |
| C | Kalan yerin dağıtılması | `main`'de (PR 55) | 12.000 tekil CRITICAL'da 1.000 → 10.000 satır | Bellek bütçesi dolmuşsa çoğu yine sığmaz |
| D | Kayıt sütunları | `main`'de | 100 GB'ta 1.372 → 80 MB; sayılar tam | Özetlenen parçada sıra kaybolur; [bir açık bulundu](#bulunan-kusurlar) |
| E | Ani artışlar | **`main`'de değil** (PR 48 ve 58 açık) | Yapay loglarda bulunan olay %75,4 → %97,2 (1 dk) | Zor dalgalarda yanlışlar da artar |
| F | Çok çekirdekli okuma | `main`'de (PR 49) | 4 vCPU'da 2,0–2,6 kat hızlı, rapor aynı | Diskten okurken işlemci süresi %42–47 arttı |

## Kanıt türleri

Her iddianın başında dayanağı yazar. Bunlar birbirinin yerine geçmez.

| Etiket | Ne demek | Ne demek değil |
|---|---|---|
| **[İspat]** | Yazılı varsayımlarla her girdi için doğru; kanıtı burada ya da kodun yanında | Kodun kanıta uyduğu makineyle denetlenmedi |
| **[Kani]** | Bir araç, verilen sınırlar içindeki bütün girdileri denedi ([ayrıntı](KANI-DOGRULAMA.md)) | Sınırların dışı ve bütün program |
| **[İstatistik]** | Bir olasılık modeli altında geçerli güvence | Gerçek logun o modele uyduğu |
| **[Ölçüm]** | Şu logda, şu makinede böyle çıktı. Loglar yapaydır | Başka loglarda da böyle olacağı |
| **[Test]** | Rastgele ya da seçilmiş girdilerde kural bozulmadı | Bozan bir girdinin olmadığı |

**Simgeler.** n: kayıt; w: bir mesajın kelimesi; K: bir yapraktaki küme (en çok 2.750 ve taşma kümeleri); a: alt grup (mesajı,
kümesi, istisnası ve seviyesi aynı kayıtlar); m: bir taşma kümesindeki farklı mesaj; C: işçi iş parçacığı.

## İstenen özellikler

| Soru | Yanıt | Dayanak |
|---|---|---|
| Erken eleme geçerli bir adayı kaybeder mi? | Hayır | [İspat](#benzerlik-drainsimilarityrs) |
| Kalıp genişletme kapsamı daraltır mı? | Hayır | [İspat](#b-kalıp-genişletme) |
| Özet birleştirme kayıt sayısını korur mu? | Evet | [İspat ve Kani](#d-kayıt-sütunları) |
| Birleştirme değişmeli ve birleşmeli mi? | Evet | [İspat ve Kani](#d-kayıt-sütunları) |
| Bellek için kuramsal bir sınır var mı? | Hesaplanan bütçe için yaklaşık; gerçek bellek için yok | [Bütçe](#bellek-bütçesi-butcers), [kusurlar](#bulunan-kusurlar) |
| Paralel sonuç sıralı sonuçla aynı mı? | Evet, bölme yerlerinin doğru seçilmesi koşuluyla | [İspat, koşulu testli](#f-çok-çekirdekli-okuma) |
| Yaklaşık sayaç ne kadar yanılır? | 262.144'e kadar tam; sonra standart hata %0,41 | [İstatistik ve ölçüm](#farklı-mesaj-sayacı-distinctrs) |
| Nadir hatanın seçileceği güvence altında mı? | Yalnızca belirli koşullarda; genel bir güvence **olanaksızdır** | [Nadir hata güvenceleri](#nadir-hata-için-ne-söylenebilir) |

## Altı geliştirme

### A. Selden ayırma

[`src/drain/outliers.rs`](../src/drain/outliers.rs). Dolu bir yapraktan taşan mesajlar tek bir karışık satırda toplanır.
Okuma bitince, bunlardan selin kendisine benzemeyenler geri çıkarılır.

**Önceki yöntem.** Tekrar eden ya da kelimeleri nadir olan mesajlar seçilirdi. Bir ölçüt mesajların %5'inden
fazlasını seçerse hiçbiri kullanılmazdı: 100 mesajda 5 hatanın 5'i, 6 hatanın 0'ı görünürdü.

**Model.** cᵢ, i. konumdaki kelimenin geçtiği mesaj sayısıdır. Kelimeler konumlarında birbirinden bağımsız
karıştırılmış olsaydı bir S kelime kümesi ortalama μ = m·∏(cᵢ/m) mesajda birlikte görülürdü. Bundan yeterince sık
görülen küme bir **ailedir**. Bir mesajdaki nadir kelimelerin sayısı ise olasılıkları farklı, bağımsız olayların
sayısıdır (Poisson-binom [[Hong]](#kaynaklar)); dağılım O(w²) işlemle tam hesaplanır.

**Yeni yöntem.** Sırayla aileler, tekrar edenler, yabancı kelimeliler. Her ölçüt rastlantıyla karşılaştırılır; %5
uçurumunun yerini kademeli bir azalma aldı.

**Doğruluk**

- **[İspat] Uçurum yok.** f mesaj seçilmiş, R = max(⌊m/20⌋, 50) ve T = min(R, 1.000) olsun. Gösterilen satır
  min(f, max(⌊T·min(R, 2R − f)/R⌋, 50))'dir. f bir artınca min(R, 2R − f) en çok 1 azalır; T/R ≤ 1 olduğundan
  çarpımın tam kısmı da en çok 1 azalır; min ve max bunu büyütmez. Bir hata daha bulmak en çok bir satır eksiltir. ∎
- **[İstatistik] Rastlantı, model altında ortalama 28'den az aile açar.** Bir mesajın bir kümesinin en az k başka mesajda da
  bulunma ihtimali en çok (e·μ/k)ᵏ/e'dir. Küme ancak (e·μ/k)ᵏ ≤ 50/m ise açılır; mesaj başına en çok üç küme denenir,
  bir aileyi en az iki mesaj bulur: 3m · 50/(e·m) / 2 = 75/e < 28 ([tam kanıt](plans/AYNI-SEVIYE-SEL-TASARIMI.md#ölçütlerin-yenilenmesi)).
- **[İspat] Özet çakışması nadirliği abartmaz.** Aynı göze düşen kelimelerin sayıları toplanır; kelime olduğundan
  yalnızca daha sık görünür.
- **Yaklaşık:** Yabancılarda yanlışların payını %5'te tutmayı amaçlayan eşik Benjamini–Hochberg kuralına benzer. Mesajlar bağımsız
  olmadığı için güvencesi yoktur. Tekrar edenlerin rastlantı sınaması da yaklaşıktır.

**Karmaşıklık.** Zaman beklenen O(m·w) (bulunan ailelerle karşılaştırma mesaj başına ortalama en çok 50 adayla sınırlı) ve
O(w²); öncekinin sınıfı aynı, O(m·w). Bellek mesaj başına birkaç bayt ve sınırlı sayaç tabloları (en çok 2²² ve 2¹⁶ göz).

**[Ölçüm]**

| Ne | Önce | Sonra |
|---|---:|---:|
| Seçimin bulduğu hata payı (198 durum × 5 ayar) | %18–24 | %67–70 |
| Aynı durumlarda gereksiz satır, beş ayar | 7.645 · 428 · 6.957 · 0 · 12.272 | 2.167 · 13.591 · 2.386 · 2.196 · 2.063 |
| Benzersiz kelimeli WARNING seli: 20 aile / 4.000 tekrar eden | 0 / 0 | 20 / 728 |
| Yarısı sabit kelimeli WARNING seli: 20 aile / 4.000 tekrar eden / 4.000 tekil | 0 / 0 / 0 | 20 / 1.645 / 710 |
| 500 MB olağan log; sel (bulut) | 2,62; 3,23 sn | 2,63; 3,24 sn |
| 25 MB sel, üç log (yerel) | | süre +%4–7 |
| Tepe bellek, dört sel (yerel) | 663 · 427 · 494 · 567 MB | 666 · 431 · 490 · 567 MB |

Buluttaki 61 senaryonun hiçbirinde korunan hata azalmadı ya da artmadı. O senaryolarda aile yoktur; kazanç oradan görülmez.

**Başarısız olduğu yerler.** Benzersiz kelimeli bir selde bir kez görülen hata (0 → 0). Kendi mesajlarını tekrarlayan
bir selde tekrar eden 200 WARNING (0 → 0). Adı, sabit kelimeleri kadar sık geçen iki kişilik aile. Eşikler yapay loglarla seçildi.

#### Nadir hata için ne söylenebilir?

- **[İspat] Genel güvence yoktur.** Her mesajı benzersiz kelimelerden oluşan bir selde, bir kez görülen
  hatanın kelimeleri selin bir mesajınınkilerle yer değiştirsin. Log, sırası dışında aynı kalır. Kelimelerin anlamına ve
  mesajın yerine bakmayan hiçbir kural ikisini ayıramaz. ∎
- **[İspat] Küçük kümede kayıp yoktur.** Taşma kümesinde en çok 50 mesaj varsa seçim hepsini ayrı satır olarak önerir.
- **[İspat] Seçilen azsa sıralamayla kayıp yoktur.** Bir ölçütün seçtikleri mesajların %5'ini ve 1.000'i aşmıyorsa hepsi
  önerilir. Önerilen satırın açılması ayrıca [bellek yerine](#c-kalan-yerin-dağıtılması) bağlıdır.

### B. Kalıp genişletme

[`Cluster::widen`](../src/drain/cluster.rs). İkinci tur, metni saklanmamış kayıtlar için bir kalıbı başka bir kalıbın kapsadığı her
şeyi kapsayacak kadar genişletir.

**Önceki yöntem.** Her joker için kenar bilgisi listede baştan aranırdı: k joker için O(w + k²).
**Yeni yöntem.** İki kenar listesi de konum sırasındadır; ikisi tek geçişte birlikte ilerler: O(w). Bellek O(k), değişmedi.

**[İspat] Sonuç q'nun kapsadığı her mesajı kapsar.** p genişletilen, q öteki kalıp, o ikisinin de kapsadığı bir mesaj olsun.
Her konumda iki durum vardır:

1. q'da joker varsa sonuçta da joker vardır. Jokerin çevresinde gösterilen sabit önek ve sonek, p'dekinin ve q'dakinin
   ortak kısmına iner. q'ya uyan kelime q'nun kenarlarını taşır, öyleyse ortak kısmı da taşır.
2. q'da kelime varsa bu, o'nun kelimesidir, çünkü q o'yu kapsar. p de o'yu kapsadığından p'de ya aynı kelime ya da
   kenarları bu kelimeye uyan bir joker vardır; p burada değişmez. ∎

**p'nin kapsadıkları da kaybolmaz:** 1. durumda kelime jokere döner ya da kenar kısalır, 2. durumda hiçbir şey değişmez.
Koşul o'nun varlığıdır; o olmadan 2. durum doğru değildir.

**[Test]** Rastgele 20.000 kalıp çiftinde eski yöntemle aynı sonuç. **[Ölçüm]** Tek çağrı, mikrosaniye:

| Kelime | 8 | 64 | 256 | 1.024 | 4.096 |
|---|---:|---:|---:|---:|---:|
| Önce | 0,24 | 1,8 | 10,9 | 93 | 1.147 |
| Sonra | 0,22 | 1,4 | 5,4 | 21 | 82 |

196 raporun hepsi aynı kaldı. Bütün programda ölçülebilir bir hızlanma yoktur: işlev seyrek çağrılır. Değeri en kötü durumdadır.

**Başarısız olduğu yer.** Genişletme bilgi siler: birbirinden uzak iki kalıp neredeyse bütünüyle jokere dönebilir.

### C. Kalan yerin dağıtılması

[`yer_dagit`](../src/depo.rs). Okuma bitince raporda ve bütçede kalan yer, taşan önemli hatalara verilir.

**Model.** Her mesaj üç kaynaktan yer ister: satır, bayt ve karşılaştırma işi (kelime çifti). Bu, çok boyutlu bir sırt
çantası problemidir. **Önceki yöntem** bir grubu ya bütünüyle açar ya hiç açmazdı. **Yeni yöntem:** önce selden ayrılanlar,
sonra bütünüyle sığan gruplar (CRITICAL önce, küçükler önce), sonra sığmayanlara eşit bölüşme.

**Doğruluk**

- **[İspat] Eskisinin açtığını yine açar.** İlk iki adım aynı sırayla aynı grupları açar; üçüncüsü yalnızca artan yeri kullanır ve
  açılmış olanı kapatmaz. Eski yöntemle karşılaştıran bir özellik testi de vardır.
- **[İspat, Kani] İstek bir mesajla en çok bir değişir.** İstek min(a, 2s − a)'dır (a mesaj, s sınır; 2s'den sonra 0). İki kol da eğimi
  ±1 olan doğrulardır. Kani 150.000 mesaja kadar denedi.
- **[İspat] İş sınırı tamdır.** a mesaj açıkken r mesaj daha en çok r·(a + r) çift ister. r(a + r) ≤ c'nin en büyük tam çözümü
  ⌊(⌊√(a² + 4c)⌋ − a)/2⌋'dir: eşitsizlik (2r + a)² ≤ a² + 4c'ye denktir, 2r + a tam sayı olduğundan kökün tam kısmı yeter. ∎
- **[İspat] Tek kaynak bağlıyorsa max-min adildir.** Az isteyenden çoğa gidip her gruba kalanın eşit payını vermek su doldurma
  yöntemidir ([[Radunović–Le Boudec]](#kaynaklar)); tam sayıya yuvarlama en çok birer satır fark ettirir. Aynı anda birden çok kaynak bağlıyorsa
  (uzun ve kısa mesajlar bir arada) bu güvence yoktur.
- **En iyi çözüm iddia edilmiyor.** Küçükten büyüğe açmak, açılan grup sayısını yalnızca tek kaynak varken en çoğa çıkarır.

**Karmaşıklık.** Sıralama O(m log m); önceki ile aynı. Sonraki kümeleme en çok 40·10⁹ kelime çiftidir. Bellek O(m), bütçeyle sınırlı.

**[Ölçüm]** Kendi satırını alan farklı hata:

| Log | Önce | Sonra |
|---|---:|---:|
| 1.100 tekil ERROR | 499 | 899 |
| 12.000 tekil CRITICAL | 1.000 | 10.000 |
| 16.000 tekil CRITICAL | 998 | 5.999 |
| 52.000 tekrar eden ERROR | 499 | 49.003 |

Bulutta 61 senaryoda korunan hata değişmedi, süre ortanca +%0,3, en kötü +%6,4, bellek aynı
(`dogruluk-202612300843-7e0326`). 500 MB: olağan +%1,6, sel +%0,2, komut sayısı +%0,0 (`hiz-202612300843-6d8089`).

**Başarısız olduğu yerler.** Bütçe okurken dolduysa kalan yer azdır: 10.000 hatanın 1.003'ü ya da 2.203'ü satır alabildi. Sınırın iki
katını aşan bir grup bu adımda hiç satır almaz (500'lük ERROR sınırında 1.000 tekil hata). Bu bilerek böyledir: öyle bir grup selin kendisidir.

### D. Kayıt sütunları

[`src/columns.rs`](../src/columns.rs). Her kaydın zamanı ve alt grubu; ilk 64 MB'tan sonra yalnızca özetleri.

**Önceki yöntem.** Kayıt başına 1–3 bayt, sınırsız: O(n). **Yeni yöntem.** Sonraki her 1 MB'lık parçada alt grup ve zaman dilimi
başına bir özet: (sayı, ilk numara, en erken (zaman, numara), en geç (zaman, numara)). Toplam 32 MB'ı geçince komşu parçalar birleşir.

**Doğruluk**

- **[İspat, Kani] Birleştirme değişmeli ve birleşmelidir, sayıyı korur.** Özetin bileşenleri toplama, en küçük, sıralı ikilide en
  küçük ve sıralı ikilide en büyüktür. Tam sıralı bir kümede en küçük ve en büyük, tam sayılarda toplama değişmeli ve birleşmelidir;
  bileşen bileşen uygulanınca da öyle kalır. Sonuç birleştirme sırasına bağlı değildir. ∎ Bu tür işlevlere
  dağılımlı denir ([[Gray]](#kaynaklar)); daha genel kuramı birleştirilebilir özetlerdir ([[Agarwal]](#kaynaklar)).
  Boş özet tanımlı olmadığından yapı bir yarı gruptur, monoid değildir.
- **[İspat] Kayıt eklemek, tek kayıtlık özetle birleştirmektir.** Yeni kaydın numarası öncekilerden büyüktür: zaman eşitse en geçte yenisi, en
  erkende eskisi kalır. Birleştirme de böyle seçer. (Kani, aynı koşulla.)
- **[İspat] Hiçbir özet bir sınırı aşmaz.** Sınır değeri, zamana göre azalmayan terimlerin toplamıdır. İki zamanda toplam eşitse her terim
  eşittir. Karşılaştırma ve ani artış yalnızca bu terimleri sorar; yanıtları kayıtlardan alınmış gibidir. ∎

**Kayıt sırasının kaybı ikinci turu nasıl etkiler?** Özet, ilk kaydının yerinde durur.

- **[İspat]** Parçadaki tekrarlar kümeleri değiştirmiyorsa sonuç aynıdır: ilk değişikliğe kadar bir mesajın her tekrarı ilk
  kaydının kümesine düşer, öyleyse değişikliği ancak bir ilk kayıt yapabilir; ilk kayıtların sırası da bellidir. Yeterli koşul
  budur, gerekli değildir.
- **[İspat]** Değiştiriyorsa sonuç, kayıtları o parça içinde yer değiştirmiş bir logun kesin sonucudur. Toplam sayılar tamdır,
  sınırdaki bir mesaj başka satırda sayılabilir. İlk 64 MB'lık sütunda (kabaca 20–67 milyon kayıt) sıra hiç kaybolmaz.
- **[Ölçüm]** 60.000 kayıtlık 20 log, 100, 1.000, 10.000 kayıtlık ve tek parça: satır sayısı hiç değişmedi. Yer değiştiren
  kayıt gerçekçi 8 logda en çok %0,002; bilerek sıraya duyarlı kurulan 8 logda en çok %0,112.

**Karmaşıklık.** Kayıt başına O(1). Birleştirme, iki birleştirme arasında en az eşiğin yarısı kadar yeni bayt geldiği için
yayılmış maliyetle kayıtlarla orantılıdır; bir birleştirmede grup boyu log₂(parça) kez katlanabildiğinden **kanıtlanan** sınır
O(n·log n)'dir. `--ani-artis` ile tek katlama yapılır: O(n). Koddaki "kayıtlarla orantılı kalır" notu ilk durum için kanıtlı değildir.

| Rapor | Bellek, önce | Sonra | Koşul |
|---|---|---|---|
| Düz | O(n) | O(a) | yok |
| `--karsilastir` | O(n) | O(a), alt grup başına en çok yüz kadar özet | **Zamanlar kabaca sıralıysa** |
| `--ani-artis` | O(n) | O(dolu dakika × alt grup) | **Zamanlar kabaca sıralıysa** |

**[Ölçüm]** 100 GB: 1.372 → 80 MB, süre −%0,8 (2 tekrar, `hacim-100-202612290738-b3588d`). 10 GB: 144 → 79 MB.

**Başarısız olduğu yer.** Zamanları sürekli bir sınırın iki yanına gidip gelen bir log: [aşağıda](#1-iç-içe-zamanlarda-sütunlar-büyümeyi-sürdürüyor).

### E. Ani artışlar

[`src/ani_artis.rs`](../src/ani_artis.rs), [`src/guven.rs`](../src/guven.rs), [`src/stats.rs`](../src/stats.rs).

> **Bu bölümün yeni yöntemleri `main`'de değildir.** Gumbel tepeleri [PR 48](https://github.com/Veysel440/veylog/pull/48),
> süren artışlar onu da içeren [PR 58](https://github.com/Veysel440/veylog/pull/58) dalındadır; ikisi de açıktır.

**`main`'deki yöntem.** Dilimdeki sayı 0,6745·(x − medyan)/max(MAD, 1) > 3,5 ise sıçramadır (NIST'in de önerdiği dayanıklı z puanı). Sonra her sıçrama son
bir saatle karşılaştırılır: en az iki kat ve Poisson kuyruğu %1/(dilim sayısı)'nın altında olmalı. Trafik ve dalga (varyans/ortalama, quasi-Poisson
[[Wedderburn]](#kaynaklar)) hesaba katılır; alışkanlık olan artış zayıf sayılır.

**Model neden değişti?** Medyan, logun yarısından çoğunu kaplayan bir sorunu olağan sayar; yavaş yükselen bir hatanın hiçbir
dilimi sıçramaz. Kayıtları kümeler hâlinde gelen kalıplarda ise Poisson kuyruğu fazla incedir ve yanlış alarm verir.

**Yeni yöntem (dallarda)**

1. *Dalganın tepeleri (PR 48).* Log 24 parçaya bölünür, parçaların en yüksek dilimlerine Gumbel dağılımı uydurulur. Artış,
   tepelerin seyrek ulaşacağı yükseklikte olmalıdır.
2. *Süren artışlar (PR 58).* 4, 8, 16… dilimlik pencereler önlerindeki tabanla karşılaştırılır (katlanan pencere fikri:
   [[Zhu–Shasha]](#kaynaklar)). Kalıbın sıklığı değişmediyse pencerede a, tabanda b kayıt varken a | a + b ~ Binom(a + b, p), p = k·w/(k·w + u)
   (w, u: pencerenin ve tabanın dilimleri; k: trafiğin katı).

**Doğruluk**

- **[İstatistik] Bir logda, bir kalıpta yanlış bir süren artış bulma ihtimali en çok %1'dir**; kayıtlar bağımsızsa, sıklık sabitse ve trafik katı
  doğruysa. Koşullu test kesindir, bilinmeyen sıklık dağılımdan düşer ([[Krishnamoorthy–Thomson]](#kaynaklar)); sınır, denenebilecek
  pencere sayısına bölünür (Bonferroni, bağımlı testlerde de geçerlidir); öteki koşullar yalnızca eler. Güvence **kalıp başınadır**: çok kalıplı bir
  logda herhangi birinde yanlış bulma ihtimali daha büyüktür.
- **[İstatistik]** Süren bir artışı erken bitmiş sayma ihtimali bütün logda en çok %1'dir (Ville eşitsizliği, [[Wang–Ramdas]](#kaynaklar)); artışın
  sıklığı biliniyorsa. Program onu kestirir, yani güvence yaklaşıktır.
- **Kanıtlanmayan:** Gumbel uydurması bir sınır değer yaklaşımıdır; 24 parçayla ne kadar yanıldığı yalnızca ölçülmüştür. Bağımsız gelmeyen
  kayıtlarda hiçbir güvence yoktur.

**Karşılaştırılan yöntemler.** Doğruluk / bulunan / F1, yüzde; 19 yapay durum, aynı tohumlar **[Ölçüm]**:

| Yöntem | 1 dk | 5 dk | 10 dk | Zayıf yanı |
|---|---|---|---|---|
| Medyan + MAD, etiketsiz | 18/87/30 | 21/93/35 | 31/92/46 | Her küçük sıçrama |
| Uyarlanan eşik, DSPOT ([[Siffer]](#kaynaklar)) | 54/78/63 | 47/65/54 | 46/67/54 | Kuyruk modeli küçük tam sayılara uymuyor |
| Yerel Poisson, Bonferroni | 16/87/27 | 21/99/35 | 40/95/56 | Dalgayı yok sayar |
| Yerel Poisson, Benjamini–Hochberg | 11/88/20 | 18/99/31 | 34/94/50 | Düzeltmeyi gevşetmek kazandırmadı |
| Yerel negatif binom, Bonferroni | 40/70/51 | 54/90/67 | 70/91/79 | Dalgayı tek saatten ölçer |
| Yerel negatif binom, Benjamini–Hochberg | 32/69/44 | 47/91/62 | 67/91/77 | Aynı |
| Trafik, quasi-Poisson, alışkanlık (`main`) | 90/76/82 | 88/91/90 | 92/87/90 | Dalganın tepeleri |
| + Gumbel (PR 48) | 97/75/85 | 98/88/93 | 98/85/91 | Süren olaylar |
| **+ süren artışlar (PR 58)** | **97/97/97** | **98/96/97** | **98/92/95** | Zor dalgalar |

Öteki yöntemlerin sabitleri bu loglara göre ayarlanmadı; karşılaştırma kabadır. Gumbel ile Poisson birbirinin yerine geçmez: Poisson olağan
sayının, Gumbel en büyük sayının dağılımıdır. Gumbel yalnızca dalgalı kalıplarda kullanılır.

**PR 58, ayrı tohumlarla, 1 dakikalık dilim [Ölçüm].** "Önce", PR 48'in sonucudur:

| Loglar | Bulunan | Doğruluk | Yanlış (log başına) |
|---|---|---|---|
| 19 durum | %75,4 → %97,2 | %96,7 → %96,5 | 0,016 → 0,024 |
| Uzun süren olaylar | %20,5 → %88,7 | %97,0 → %98,8 | 0,006 → 0,008 |
| Bir haftalık | %3,6 → %96,4 | %75,0 → %96,5 | 0,003 → 0,010 |
| Dört zor dalga türü | %47,5 → %55,8 | %83,8 → %77,1 | 0,051 → 0,095 |

**Karmaşıklık.** d dolu dilimli bir kalıpta: `main` O(d log d), sıçrayan her dilim için ayrıca en çok 60 dilimlik bir taban. PR 58 aday aramada en çok altı uzunluk ekler; boş dilimleri gezmez. Bellek
O(d). Bilerek kurulan en kötü durumda (43.200 dilim) rapor 0,88 → 1,11 sn. Bulut ölçümü: **ölçülüyor**.

**Başarısız olduğu yerler.** Zaten dalgalı bir kalıptaki gerçek olay: PR 48 ile bulunan %95 → %68. INFO'su olmayan logda trafik artışı
hatadan ayrılamaz. Bir haftadan uzun mevsimsellik hesaba katılmaz. Gerçek bir Laravel logunda ölçülmedi.

### F. Çok çekirdekli okuma

[`src/paralel.rs`](../src/paralel.rs). Satır ayırma, ayrıştırma, maskeleme ve istisna çıkarma en çok 8 işçide; Drain, numaralar ve bellek bütçesi
tek iş parçacığında, logdaki sırayla.

**[İspat, koşullu] Rapor sıralı okumayla aynıdır.** f bir parçanın kayıtlarını çıkarsın, g onları sırayla depoya katsın.
Varsayımlar: (1) f yalnızca parçaya ve başındaki bağlama bağlıdır; (2) metin biçiminde başlık satırı önceki her şeyi kapatır, öteki biçimlerde bağlam
tahmin edilip katılırken denetlenir, tutmazsa parça baştan sıralı okunur. Tümevarım: ilk j parça katıldığında depo sıralı okumadakiyle aynı
olsun. (j+1). parçanın başlangıç bağlamı doğruysa f aynı kayıtları verir; doğru değilse sıralı okunur. g belirlenimlidir ve aynı sırayla çalışır,
öyleyse j+1'de de aynıdır. ∎

Sonuç işçilerin bitiş sırasına bağlı değildir, çünkü parçalar numaralarıyla sıraya konur. **[Test]** 1. ve 2. varsayım kanıtlanmadı; değişik parça ve iş
parçacığı sayılarıyla sınanıyor. Eşzamanlılığın kendisi bir model denetleyicisiyle denenmedi.

**Karmaşıklık.** Toplam iş O(n·w), süre O(sıralı iş + paralel iş/C). Ek bellek O(C) parça: aynı anda en çok 2C parça ve önden okunan 16 blok.

**[Ölçüm]** 4 vCPU, `eb8fe50` → `b0f488b`:

| Log | Süre | Kat | Tepe bellek | Etkin sıralı pay e |
|---|---|---:|---|---:|
| 500 MB, disk | 2,56 → 0,98 sn | 2,61 | 13,5 → 38,2 MB | 0,18 |
| 500 MB, boru | 3,88 → 1,94 sn | 2,00 | | 0,33 |
| 500 MB, sel | 3,37 → 1,50 sn | 2,25 | 239 → 247 MB | 0,26 |
| 10 GB | 97,4 → 47,9 sn | 2,03 | 79 → 105 MB | 0,32 |
| 10 GB, sel | 108,9 → 46,4 sn | 2,35 | 470 → 496 MB | 0,23 |
| 100 GB (2 tekrar) | 805 → 390 sn | 2,06 | 79 → 110 MB | 0,31 |
| 200 MB, yerel, 8 çekirdek | 1,22 → 0,25 sn | 4,88 | | 0,09 |

**Amdahl.** e, ölçülen S kat hızlanmadan hesaplanır: e = (1/S − 1/p)/(1 − 1/p) ([[Karp–Flatt]](#kaynaklar)). Saf sıralı kod payı değildir; bellek
yolu, disk, eşitleme ve paylaşılan çekirdekler de içindedir. Bu yüzden e = 0,09'dan 1/e ≈ 11 kat gibi bir tavan **çıkarılamaz**: farklı makinelerin
e'leri de aynı değildir. Koddaki "sıralı iş onda bir" notu yalnızca yerel sonuçla uyumludur.

| Konu | Ne yapılıyor |
|---|---|
| Yük dağılımı | Boşalan işçi sıradaki 1 MB'lık parçayı alır; bir parça en çok kendi süresi kadar bekletir |
| Önbellek yerelliği | Parça bir işçide baştan sona işlenir; depo yalnızca ana iş parçacığındadır. Önbellek ıskaları ölçülmedi |
| Eşitleme | Parça başına birkaç kanal işlemi; kayıt başına kilit yok |
| Birleştirme | Log sırasıyla; işçi sayısından bağımsız |

Bedel: diskten okurken toplam işlemci süresi %42–47, borudan %3–17 arttı. Çekirdek sayısına göre ölçeklenme (1, 2, 4, 8): **ölçülüyor**.

**Başarısız olduğu yerler.** Megabaytlarca süren tek bir kayıt ve sık biçim değiştiren loglar sıralı okunur. Sıkıştırılmış dosyanın açılması,
`--izle` ve `--son`'un ilk okuması tek çekirdektedir.

## Öteki algoritmalar

### Karşılaştırma (`karsilastirma.rs`)

`main`'de değişti (PR 56). **Önce:** iki yarıdaki sayılar yalnızca süreyle oranlanırdı; genel trafik artışı her kalıbı "artan" yapardı.
**Şimdi:** genel artış, kalıp öbeklerinin medyanının %97,5 güvenli alt sınırından bulunur; koşullu binom testi buna göre yapılır; sayılar
kalıbın dalgasına bölünür; %5 yanlış payı için Benjamini–Hochberg.

- **[İstatistik]** Medyan sınırı dağılımdan bağımsızdır, öbekler bağımsızsa. BH, bağımsız ya da olumlu bağımlı testlerde yanlış payını
  sınırlar ([[Benjamini–Hochberg]](#kaynaklar), [[Benjamini–Yekutieli]](#kaynaklar)). Dalgaya bölme ve trafik katını aynı veriden kestirme bu
  koşulları bozar: bütünü **yaklaşıktır**.
- **[Ölçüm]** Log başına yanlış "artan" satır: tek eski kayıt 251,6 → 0; gündüz on kat trafik 186,1 → 0; boş gece 94,4 → 0; beşerli kümeler
  24,8 → 0,4. Bedel: trafik de artmışken dört katına çıkan gerçek hataların bulunanı %91 → %72, kümelerde %74 → %46.
- **Karmaşıklık:** s satır, n' özet için O(n' + s log s + test terimleri); bellek O(s). 200 MB'ta 1.273 → 1.281 ms.
- **Başarısız:** Gündüz yalnızca hata yazan logda trafik bilinemez: 186,1 → 183,8. "Yeni" ve "kaybolan" listeleri sınanmaz.

### Bellek bütçesi (`butce.rs`)

Yöntem değişmedi: boylar ölçülmez, hesaplanır; böylece aynı log her makinede aynı yerde sınıra gelir. 512 MB sınır, sekizde biri kadar yedek;
yedek seviyeye göre dörtte bir adımlarla açılır. O(1).

- **[İspat, Kani]** `sigar` denen pay harcanırsa sınır + yedek aşılmaz; düşük seviye, yükseğin ayrılmış kısmına dokunamaz; düşük seviyeye
  sığan pay yükseğe de sığar.
- **Kanıtlanmayan:** Bütün deponun bu sınırda kaldığı. Bazı harcamalar sorulmadan yapılır ([kusurlar](#2-bütçe-sınırı-yazıldığı-kadar-kesin-değil)). Gerçek bellek
  modelin üstündedir: küçük kalıplarda modelin 66, 131 ve 262 MB dediği yerde 94, 180 ve 350 MB ölçüldü.

### Ağaç (`drain/tree.rs`)

Yöntem Drain'in sabit derinlikli ağacıdır ([[Drain]](#kaynaklar)); bu programda değişmedi. Yaprağa 1.000 küme sığar, seviyelere ayrılmış
paylarla en çok 2.750. Dolu bir yaprak yeni mesajı taşma kümesine verir.

- **[İspat] Bir seviyenin seli ötekinin payını yemez:** paylar ayrı sayılır.
- **[İspat] Önbellek sonucu değiştirmez:** aramanın baktığı her şey o uzunluğun sürümüyle değişir; sürüm aynıysa arama da aynı sonucu verirdi.
- Arama O(w + K·w); K sabitle sınırlı. **Sıraya bağlıdır**, en iyi kümeleme olduğu iddia edilmez. Neden değişmedi: sorun ağacın aramasında
  değil, dolu yaprağın gösteriminde çıktı; o da A ve C ile çözüldü.

### Benzerlik (`drain/similarity.rs`)

Değişmedi: eleme zaten kayıpsızdı.

**[İspat] Erken eleme geçerli adayı kaybetmez.** Eşik t, n kelime, şimdiye kadar e eşit ve v değişken fark, kalan r konum olsun. Sonda
eşitler e + x, değişken farklar v + y, x + y ≤ r. Kabul koşulu e + x ≥ t·(n − v − y), yani e + x + t·y ≥ t·(n − v)'dir. 0 ≤ t ≤ 1 iken x + t·y ≤ x + y ≤ r;
öyleyse geçen her aday e + r ≥ t·(n − v)'yi sağlar. Program yalnızca bunu (10⁻⁹ payla) bozanı eler. t > 1 ya da NaN ise eleme yapmaz. ∎

**[İspat] İzle eleme de kaybetmez.** Eşit kelimelerin 16 bitlik izi eşittir; izlerden sayılan eşitlik gerçeğin üst sınırıdır. Çakışma yalnızca fazladan
karşılaştırma yaptırır. Adaylar üst sınıra göre sıralanır; kalanların üst sınırı bulunanı geçemiyorsa durulur.

HTTP yöntemi farklı olanların ayrılması bir eleme değil, anlam kuralıdır; ispatın dışındadır. En kötü O(K·w).

### Farklı mesaj sayacı (`distinct.rs`)

Değişmedi. 2¹⁸ farklı değere kadar 64 bitlik özetler tutulur; sonra 65.536 baytlık HyperLogLog ([[Flajolet]](#kaynaklar)), Ertl'in tahmincisiyle
([[Ertl]](#kaynaklar)).

- **[İstatistik]** Tam kısımda hata ancak özet çakışmasıyla olur: iyi bir özette en çok 2³⁶/2⁶⁵ = 2⁻²⁹. Sonrasında bağıl standart hata 1,04/√65.536 ≈ %0,41;
  yaklaşık normal dağılımda %95'i ±%0,8 içindedir. Bunlar ortalama davranıştır, her log için üst sınır değildir.
- **[İspat]** Tahmin geliş sırasına bağlı değildir: kovadaki en büyük değer sıradan bağımsızdır.
- **[Ölçüm]** 1–18 milyon arasında en büyük hata %0,6. Bellek O(1): 4–8 MB, sonra 64 KB.
- **Başarısız:** Özetin anahtarı sabittir; bilerek çakışan mesajlar üreten biri sayıyı yanıltabilir. Yalnızca "farklı mesaj" sayısı etkilenir.

### Tanıklar (`tanik.rs`)

Değişmedi. `<OTHER>` satırındaki türler için seviye başına 64 yer; en az yarısı bir kez görülmüş türlere kalır.

- **[İspat] Bellek sabittir**, kayıt başına iş en çok 64 karşılaştırmadır.
- **[İspat] Yeni bir tür,** ikinci kaydı araya 32 yeni tür girmeden gelirse silinmez. **Sayılar** o seviyede hiç silme yoksa tam, varsa alt sınırdır.
- **[Ölçüm]** 75.000 ilgisiz mesajın içinde dağınık 30 kayıtlık hata 13 denemenin 5'inde, 100 kayıtlık 13'ünde görüldü; 10 kayıtlık hiç görülmedi.

### Anlamsal kodlar (`semantic.rs`)

Deneyseldir ve kapalıdır; kapalı kalması kararlaştırıldı. Açıkken kod sayılan bir kelime jokere dönüşmez, yani farklı kodlu iki mesaj
birleşmez. Kod tanıma düzenli ifadelere dayanır; hangi kelimenin gerçekten kod olduğu kanıtlanamaz.

### Parmak izi (`parmak_izi.rs`)

Değişmedi: (sınıf, yer, HTTP durumu, konu) eşitliği. İşi yığın izinin satırlarıyla orantılıdır. **[İspat]** Eşitlik bir denklik
bağıntısıdır, satırlar bu yüzden kayıtları tam olarak böler. Sonuç bütün logdan öğrenilen proje köklerine bağlıdır: aynı kayıt
başka bir logda başka görünebilir. İnceleme sırasında `resources/views/vendor/…` altındaki şablonların uygulama dışı sayıldığı bildirildi; **doğrulanmadı**.

### İstatistik işlevleri (`stats.rs`)

Binom ve Poisson kuyrukları logaritmayla toplanır; medyan ve MAD, sıfırları tek tek tutmadan bulunur (**[İspat]**: sıfırlar sıralı dizinin
başındadır, k'inci eleman doğrudan okunur). **[Ölçüm]** Bağımsız hesapla en büyük bağıl fark binomda 3·10⁻¹³, Poisson'da 8·10⁻¹²; daha eski
bir karşılaştırmada, yaklaşık 5.800 durumda 3,7·10⁻⁸. Hatanın kuramsal sınırı çıkarılmadı.

### Değişen öteki parçalar

| Parça | Ne değişti | Dayanak |
|---|---|---|
| Gizli değer maskeleme (`secrets.rs`, PR 51) | Aynı metni yeniden taramak yerine sonuç saklanıyor: O(n²) → O(n) | [İspat] kodun yanında; 64 KB'lık satır 2.969 → 178 ms |
| Güvenli rapor (`safe.rs`, PR 52) | Rapora yalnızca bilinen kelimeler girer | [İspat] dosyanın başında; 66.430 mesaj tek tek karşılaştırıldı |
| Hafıza (`hafiza.rs`, PR 53) | Değişen kalıpları eskileriyle eşleştirir | [Test] 600 rastgele tur; bulunan yeni hata 56 → 82 (84'te), günlük yanlış aynı (7,68) |

## Kanıtlanamayanlar

1. Kümelemenin doğru ya da en iyi olduğu. "Aynı hata" insan yargısıdır; [etiketli loglarda](accuracy-lab.md) ölçülür.
2. Bir kez görülen her nadir hatanın gösterileceği: [olanaksız](#nadir-hata-için-ne-söylenebilir).
3. Gerçek bellek kullanımının üst sınırı. Ayırıcı, küçük nesne payları ve rapor kurulması modelde yaklaşıktır.
4. Kayıtları bağımsız gelmeyen kalıplarda ani artış ve karşılaştırma için yanlış alarm oranı.
5. Karşılaştırmada, dalga ve trafik düzeltmesinden sonra %5 yanlış payı.
6. İkinci turun sonucunun, özetlenmiş bir parçada, özgün sıradakiyle aynı olduğu (yeterli koşul yukarıda).
7. Paralel okumada kilitlenme ve yarış olmadığı. Rust veri yarışını derlerken önler; kilitlenmeyi önlemez.
8. `yer_dagit`in en çok önemli hatayı gösterdiği: çok boyutlu sırt çantasında açgözlü seçim en iyi olmayabilir.
9. Eşiklerin (2 kat, %5, 3,5, 0,7…) gerçek loglar için doğru olduğu. Yapay loglarla seçildiler.

## Bulunan kusurlar

Bu rapor yazılırken iddialar kodla karşılaştırıldı. Kod değiştirilmedi.

### 1. İç içe zamanlarda sütunlar büyümeyi sürdürüyor

`columns.rs`'nin başında karşılaştırmada alt grup başına en çok yüz kadar özet kalacağı yazar. Program bir alt grubun yalnızca **son** özetine bakar;
zaman önceki dilime dönerse yeni özet açılır. İki sunucusu farklı saat diliminde aynı dosyaya yazan bir logda bu her kayıtta olabilir.

**[Ölçüm]** `columns.rs`'nin kendisi, küçültülmüş sınırlarla (16 KB parça, 128 KB özet), 20 alt grup. İkinci kaynak bir saat geriden yazıyor.
Tutulan öğe sayısı (`--karsilastir` sınırlarıyla):

| Kayıt | Sıralı zamanlar | İç içe zamanlar |
|---:|---:|---:|
| 400.000 | 32.714 | 400.000 |
| 1.600.000 | 34.696 | 1.600.000 |
| 6.400.000 | 42.256 | 6.400.000 |

Sayılar yine doğrudur; yalnızca bellek eski O(n) davranışına (kayıt başına 1–3 bayt) döner. Düz raporda sorun yoktur.
Bir dakikalık `--ani-artis` dilimleriyle de aynı oldu: 6.400.000 kayıtta sıralı zamanlarda 79.478, iç içe zamanlarda 6.400.000 öğe. Olası çözüm: son özet yerine (alt grup, dilim) çiftiyle aramak.

### 2. Bütçe sınırı yazıldığı kadar kesin değil

`butce.rs`, `sigar` denmeden bir şey saklanmadığını söyler. Kodda üç yer buna uymaz: saklanmış bir mesaj yeniden kümelenip yeni bir küme açınca
(`Depo::kumele`) payı sorulmadan harcanır; istisna kökü sorulandan 100 bayt çok harcar; yöntem haritasının büyümesi önceden bilinmez. Kani belgesindeki
"yalnızca o tek harcama kadar aşabilir" cümlesi de ilk durumda birikebileceği için fazla kesindir. Önceki bir incelemede, bütçesi dolu
bir depoda 40.000 tekrar 39.842 yeni satır açtı ve hesabı 9 MB büyüttü.

### 3. Küçük uyuşmazlık

Sütun birleştirmesinin "kayıtlarla orantılı" süresi yalnızca `--ani-artis` ile kanıtlıdır ([D](#d-kayıt-sütunları)). Ölçülmüş bir yavaşlık yoktur.

## Özgün geliştirme alanları

Yapı taşlarının hepsi bilinen yöntemlerdir. Aşağıdakiler onların bu probleme göre kurulmuş birleşimleridir. Literatürde aynısı **sistemli
olarak aranmadı**; hiçbiri için "ilk" ya da "yeni" iddiası yoktur.

| Alan | Bilinen kısım | Buraya özgü olabilecek kısım | İddia için ne gerekir |
|---|---|---|---|
| Dolu yapraktan aile çıkarma | Anlamlı sık kümeler ([[Kirsch]](#kaynaklar)) | Selin kendi kelime dağılımını boş varsayım yapıp log kümelemesinin taşmasına uygulamak; mesaj başına üç kümeyle O(m·w) | Yayımlanmış log ayrıştırıcılarıyla ortak veri kümesinde karşılaştırma |
| Okuma bitince yer dağıtma | Su doldurma, sırt çantası | Seviye önceliği ve sel büyüdükçe birer birer azalan istek | Çok kaynaklı durumda bir güvence |
| Sınır aşmayan özetler | Dağılımlı işlevler | Sırası kısmen kayıp özetlerle ikinci kümeleme turu ve "yer değiştirmiş logun kesin sonucu" güvencesi | Etkinin üst sınırı |
| Süren artışlar | Koşullu test, katlanan pencere, Gumbel | Olayın kendi yükselişini dalga ölçüsünden çıkarmak | Gerçek loglar, bağımlı kayıtlar için kanıt |

Denenmeye değer sonraki adımlar: sütunlarda (alt grup, dilim) araması; ani artış eşikleri için bağımlı kayıtlarda blok yeniden örnekleme;
`yer_dagit` için küçük örneklerde en iyi çözümle karşılaştırma.

## Süren ölçümler

| Ölçüm | Durum |
|---|---|
| 1, 10 ve 100 GB, yeni sürümlerin karşılaştırması | **ölçülüyor** |
| F: çekirdek sayısına göre ölçeklenme | **ölçülüyor** |
| E: PR 58'in bulut doğruluk ve hız ölçümü | **ölçülüyor** |

Sonuçlar gelince bu tabloya ve ilgili bölümlere yazılacak. Yukarıdaki 10 ve 100 GB değerleri daha önce tamamlanmış ölçümlerdir
([benchmark raporu](BENCHMARK-RAPORU.md), [bellek analizi](BELLEK-ANALIZI.md)).

## Kaynaklar

Varlıkları ve künyeleri 30 Aralık 2026'da internette denetlendi; çoğunun yalnızca özeti okundu.

- **Agarwal** ve ark. (2012), [Mergeable summaries](https://cse.hkust.edu.hk/~yike/pods12-mergeable.pdf), PODS.
- **Benjamini–Hochberg** (1995), Controlling the false discovery rate, JRSS-B 57, 289–300.
- **Benjamini–Yekutieli** (2001), [The control of the false discovery rate in multiple testing under dependency](https://projecteuclid.org/journals/annals-of-statistics/volume-29/issue-4/The-control-of-the-false-discovery-rate-in-multiple-testing/10.1214/aos/1013699998.pdf), Annals of Statistics 29(4).
- **Drain**: He, Zhu, Zheng, Lyu (2017), [Drain: An online log parsing approach with fixed depth tree](https://pinjiahe.github.io/files/pdf/research/ICWS17.pdf), ICWS.
- **Ertl** (2017), [New cardinality estimation algorithms for HyperLogLog sketches](https://arxiv.org/abs/1702.01284).
- **Flajolet** ve ark. (2007), [HyperLogLog](https://dmtcs.episciences.org/3545/pdf), DMTCS.
- **Gray** ve ark., [Data Cube](https://arxiv.org/abs/cs/0701155).
- **Hong** (2013), [On computing the distribution function for the Poisson binomial distribution](https://ideas.repec.org/a/eee/csdana/v59y2013icp41-51.html), CSDA 59.
- **Kani** (2026), [Kani: A model checker for Rust](https://arxiv.org/abs/2607.01504).
- **Karp–Flatt** (1990), [Measuring parallel processor performance](https://doi.org/10.1145/78607.78614), CACM 33(5). Temeli: **Amdahl** (1967), [Validity of the single processor approach](https://doi.org/10.1145/1465482.1465560), AFIPS.
- **Kirsch** ve ark., [An efficient rigorous approach for identifying statistically significant frequent itemsets](https://arxiv.org/pdf/1002.1104) (ilk biçimi PODS 2009).
- **Krishnamoorthy–Thomson** (2004), [A more powerful test for comparing two Poisson means](https://userweb.ucs.louisiana.edu/~kxk4695/JSPI-04.pdf), JSPI 119. Buradaki koşullu testi (Przyborowski ve Wilenski, 1940) da anlatır; kendi önerdikleri test daha güçlüdür ama kesin değildir.
- **NIST**, [Detection of outliers](https://itl.nist.gov/div898/handbook/eda/section3/eda35h.htm): 0,6745 ve 3,5 (Iglewicz ve Hoaglin, 1993).
- **Radunović–Le Boudec** (2007), [A unified framework for max-min and min-max fairness](https://infoscience.epfl.ch/record/90817/files/mmf-ton.pdf?version=1), IEEE/ACM ToN 15(5).
- **Siffer** ve ark. (2017), [Anomaly detection in streams with extreme value theory](https://doi.org/10.1145/3097983.3098144), KDD.
- **Wang–Ramdas** (2023), [The extended Ville's inequality](https://arxiv.org/abs/2304.01163).
- **Wedderburn** (1974), [Quasi-likelihood functions, generalized linear models, and the Gauss–Newton method](https://doi.org/10.1093/biomet/61.3.439), Biometrika 61(3).
- **Zhu–Shasha** (2003), [Efficient elastic burst detection in data streams](https://cs.nyu.edu/~shasha/papers/burst.pdf), KDD.
