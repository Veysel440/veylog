# Algoritmaların matematiği

30 Aralık 2026. İncelenen sürüm `main` `fda5193`'tür; anlatılan değişikliklerin hepsi artık `main`'dedir. 31 Aralık'ta
[düzenli tekrarlayan hatalar](#düzenli-tekrarlayan-hatalar-duzenlirs), 1 Ocak 2027'de
[log kalitesi ve kapsam](#log-kalitesi-ve-kapsam-kaliters), [karşılaştırmanın kanıtı](#karşılaştırmanın-kanıtı-karsilastirmars),
[sürüm değişikliği](#sürüm-değişikliği-surumrs), [düzeltilen hatanın susması](#düzeltilen-hatanın-susması-susmars) ve
[biçim önerisi](#biçim-önerisi-bicim_onerisirs) eklendi.
Veylog'un algoritmaları ne yapar, haklarında ne kanıtlanabilir, ne yalnızca ölçülmüştür? Programı kullanmak için
bu belge gerekmez; hesapların ayrıntısı [Nasıl çalışır](nasil-calisir.md) ile
[Karşılaştırma, ani artışlar ve düzenler](karsilastirma-ve-ani-artis.md) belgelerindedir.

**İçindekiler:** [Özet](#özet) · [Kanıt türleri](#kanıt-türleri) · [İstenen özellikler](#istenen-özellikler) ·
[Altı geliştirme](#altı-geliştirme) (A–F) · [Öteki algoritmalar](#öteki-algoritmalar) ·
[Senaryolar](#senaryolar) · [1, 10 ve 100 GB](#1-10-ve-100-gb) · [Kanıtlanamayanlar](#kanıtlanamayanlar) ·
[Bulunan kusurlar](#bulunan-kusurlar) · [Özgün geliştirme alanları](#özgün-geliştirme-alanları) ·
[Yinelemek için](#yinelemek-için) · [Kaynaklar](#kaynaklar)

## Özet

| | Konu | Durum | En önemli sonuç | Bedeli ya da sınırı |
|---|---|---|---|---|
| A | Selden nadir hata ayırma | `main`'de (PR 50) | Ad taşıyan hata aileleri 0/20 → 20/20; bir hata fazla gelince ötekiler kaybolmuyor | Beş ayarın ikisinde gereksiz satır arttı |
| B | Kalıp genişletme | `main`'de (PR 54) | O(w + k²) → O(w); 4.096 kelimede 1.147 → 82 µs | Bütün programda ölçülebilir kazanç yok |
| C | Kalan yerin dağıtılması | `main`'de (PR 55) | 12.000 tekil CRITICAL'da 1.000 → 10.000 satır | Bellek bütçesi dolmuşsa çoğu yine sığmaz |
| D | Kayıt sütunları | `main`'de | 100 GB'ta 1.372 → 80 MB; sayılar tam | Özetlenen parçada sıra kaybolur; bulunan bellek açığını [PR 61](#1-iç-içe-zamanlarda-sütunlar-büyümeyi-sürdürüyordu) kapatır |
| E | Ani artışlar | `main`'de (PR 48 ve 58) | Yapay loglarda bulunan olay %75,4 → %97,2 (1 dk) | Zor dalgalarda yanlışlar da artar |
| F | Çok çekirdekli okuma | `main`'de (PR 49) | 4 vCPU'da 1,9–2,7 kat hızlı, rapor aynı | Diskten okurken işlemci süresi %42–47 arttı |

## Kanıt türleri

Her iddianın başında dayanağı yazar. Bunlar birbirinin yerine geçmez.

| Etiket | Ne demek | Ne demek değil |
|---|---|---|
| **[İspat]** | Yazılı varsayımlarla her girdi için doğru; kanıtı burada ya da kodun yanında | Kodun kanıta uyduğu makineyle denetlenmedi |
| **[Kani]** | Bir araç, verilen sınırlar içindeki bütün girdileri denedi ([ayrıntı](KANI-DOGRULAMA.md)) | Sınırların dışı ve bütün program |
| **[Model]** | Elle yazılmış küçük bir modelin bütün zamanlamaları gezildi | Kodun kendisi |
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
| Bellek için kuramsal bir sınır var mı? | Hesaplanan bütçe için evet: 576 MB ve bir kayıt ([PR 60](https://github.com/Veysel440/veylog/pull/60) ile). Gerçek bellek için yok | [Bütçe](#bellek-bütçesi-butcers) |
| Paralel sonuç sıralı sonuçla aynı mı? | Evet, bölme yerlerinin doğru seçilmesi koşuluyla | [İspat, koşulu testli; zamanlamalar modelde](#f-çok-çekirdekli-okuma) |
| Yaklaşık sayaç ne kadar yanılır? | 262.144'e kadar tam; sonra standart hata %0,41, 4.300 denemede en çok %1,4 | [İstatistik ve ölçüm](#farklı-mesaj-sayacı-distinctrs) |
| Nadir hatanın seçileceği güvence altında mı? | Yalnızca belirli koşullarda; genel bir güvence **olanaksızdır** | [Nadir hata güvenceleri](#nadir-hata-için-ne-söylenebilir) |

### Hangi yöntem nerede işe yaradı?

| Yöntem | Nerede | Ne verdi |
|---|---|---|
| Tümevarım | F, bütçe, D | Paralel rapor sıralıyla aynı; hesap sınırı bir kayıttan fazla aşılmaz |
| Değişmezler | B, benzerlik, ağaç, C | Kapsam daralmaz, aday kaybolmaz, bir seviye ötekinin payını yemez |
| Yayılmış maliyet | D | Birleştirmeler O(n) (`--ani-artis`), ötekilerde O(n·log n) |
| Birleşimsel en iyileme | C | Kalan yer çok boyutlu bir sırt çantasıdır; tek kaynak bağlıyorsa çözüm max-min adildir |
| Bilgi kuramı | A, D, sayaç | Aile ölçütünün anlamı; sırayı ve farklı mesajları **kesin** tutmanın bellek alt sınırları |
| Olasılık | A, sayaç, E, düzenler, kapsam | Poisson-binom, Chernoff sınırı, sayacın hata dağılımı, Good–Turing |
| Hipotez sınamaları | E, karşılaştırma, düzenler | Koşullu kesin test, Bonferroni, Benjamini–Hochberg |
| Uç değer kuramı | E | Dalganın tepeleri için Gumbel; yanlış "güçlü" uyarıları azaltan parça budur |
| Akış algoritmaları | sayaç, tanıklar, D | Sabit bellekle sayım ve özet |
| Biçimsel doğrulama | D, C, bütçe, F | Kani ile sınırlı kanıtlar, okumanın zamanlamaları için bir model |

### Bütün algoritmalar, tek bakışta

Ayrıntı ve koşullar aşağıdaki bölümlerdedir. Farklar **[Ölçüm]**'dür; "—" ölçülecek bir değişiklik olmadığını gösterir.

| Dosya | Değişen | Zaman: önce → sonra | Bellek: önce → sonra | Hız farkı | Doğruluk farkı |
|---|---|---|---|---|---|
| `drain/outliers.rs` (A) | PR 50 | O(m·w) → beklenen O(m·w + w²) | aynı, mesaj başına birkaç bayt | 500 MB: +%0,4; yalnızca sel: +%4–7 | bulunan hata %18–24 → %67–70 |
| `drain/cluster.rs` (B) | PR 54 | O(w + k²) → O(w) | O(k), aynı | 4.096 kelimede 14 kat; bütün programda fark yok | 196 rapor aynı |
| `depo.rs` (C) | PR 55 | O(m log m), aynı | O(m), aynı | 61 sel: ortanca +%0,3 | 12.000 tekil hatada 1.000 → 10.000 satır |
| `columns.rs` (D) | programdan önce; PR 61 | O(n) → kanıtlanan O(n·log n) | O(n) → O(a): 1.372 → 80 MB | 100 GB: −%0,8 | sayılar tam; satır sayısı değişmedi |
| `ani_artis.rs`, `guven.rs` (E) | PR 48 ve 58 | O(d log d), aynı | O(d), aynı | seçenek yoksa fark yok; en kötü 0,88 → 1,11 sn | bulunan olay %75 → %97 |
| `paralel.rs` (F) | PR 49 | O(n·w) → O(sıralı + paralel/C) | 8–33 MB eklenir | 1,9–2,7 kat hızlı | rapor aynı |
| `karsilastirma.rs` | PR 56 | O(n' + s log s), aynı | O(s), aynı | 200 MB: +%0,6 | yanlış "artan" 186 → 0; bulunan %91 → %72 |
| `karsilastirma.rs`, kanıt | yeni etiket | O(n' + s log s), aynı | O(s), aynı | 3 milyon kayıtta fark ölçülemedi | değişmeyen satıra "güçlü" denmesi, log başına 6,44 → 0,04 |
| `surum.rs` | yeni seçenek | O(n), log bir ya da iki kez daha okunur | sürüm başına bir ad, en çok 100.000 | seçenek yoksa hesaplanmaz; 3 milyon kayıtta 1,9 → 4,4 sn | [aşağıda](#sürüm-değişikliği-surumrs) |
| `susma.rs` | yeni etiket | O(n' + k·s), k düzeltme zamanı | satır başına en çok 176 bayt | düzeltildi denen hata yoksa hesaplanmaz; 3 milyon kayıtta bir zamanla +0,11, on zamanla +0,21 sn | [aşağıda](#düzeltilen-hatanın-susması-susmars) |
| `duzenli.rs` | yeni seçenek | O(n' + e log e), satır başına e olay | olay başına 12, dakika başına 8 bayt | seçenek yoksa hesaplanmaz; 3 milyon hatada +0,5 sn | [aşağıda](#düzenli-tekrarlayan-hatalar-duzenlirs) |
| `kalite.rs` | yeni seçenek | O(n' + s) | 512 KB, satır başına 24 bayt | seçenek yoksa hesaplanmaz | [aşağıda](#log-kalitesi-ve-kapsam-kaliters) |
| `bicim_onerisi.rs` | yeni uyarı | logun boyundan bağımsız: en çok 600 satırın 240'ar baytı | en çok 320 KB satır ve bulunan yerler | kaydı okunan dosyada çalışmaz; okunamayan dosya başına 0,3–5 ms | [aşağıda](#biçim-önerisi-bicim_onerisirs) |
| `butce.rs` | PR 60 | O(1), aynı | hesap ≤ 576 MB + bir kayıt | 61 sel: ortanca +%0,5 | 196 rapor ve 61 senaryo aynı |
| `stats.rs` | PR 56 ve 58: yeni istatistik sınamaları | terim sayısıyla doğrusal | O(1) | — | son denetimde bağımsız hesapla fark ≤ 8·10⁻¹² |
| `drain/routes.rs` | yeni adım | yalnızca birleşmiş isteklerde, O(d·n) | istek başına bölümleri | birkaç adresli erişim logu −%15; gerçek mağaza +59 ms; her adresi başka olan 1,30 → 1,72 sn | [aşağıda](#istek-adresleri-drainroutesrs) |
| `drain/tree.rs`, `drain/similarity.rs` | değişmedi | mesaj başına O(K·w) | yaprak başına en çok 2.750 küme | — | — |
| `distinct.rs` | değişmedi | kayıt başına O(1) | 4–8 MB, sonra 64 KB | — | standart hata %0,41 |
| `tanik.rs` | değişmedi | kayıt başına en çok 64 karşılaştırma | sabit | — | — |
| `parmak_izi.rs` | değişmedi | yığın izinin satırlarıyla doğrusal | farklı istisna sayısıyla | — | — |
| `semantic.rs` | değişmedi, kapalı | O(b + k²): b bayt, k bulunan kod | — | — | — |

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
- **Ölçütün anlamı.** Bir kelimenin *sürprizi* −ln(cᵢ/m)'dir (öz bilgi); kelimeler bağımsızsa sürprizler toplanır. Ölçüt k·ln(k/μ) − k ≥ ln(m/50) demektir.
  Sol yan, ortalaması k ve μ olan iki Poisson dağılımının Kullback–Leibler uzaklığının μ eksiğidir: aile, log onu rastlantıdan yeterince uzakta gösterdiğinde açılır.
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

**Sıra kaybedilmeden olur muydu?** Hayır.

- **[İspat]** nⱼ, j. alt grubun kayıt sayısı, H bu payların entropisi olsun ([[Shannon]](#kaynaklar)). Aynı sayılarla n!/∏nⱼ! farklı sıra vardır ve iki farklı
  sıra aynı bellek içeriğine düşemez. Öyleyse sırayı bütünüyle saklayan her yöntem bunların en az birinde, rastgele sıralıların da neredeyse hepsinde,
  log₂(n!/∏nⱼ!) ≈ n·H bit kullanır. ∎ Sabit bellek ancak sıradan vazgeçilerek olur.
- **[Ölçüm]** Olağan yapay logda H = 6,27 bit (119 satır): 100 GB'taki 870 milyon kayıtta yaklaşık 680 MB, zamanlar sayılmadan. Sırayı saklayan sütunlarla
  program 1.372 MB kullanıyordu, özetlerle 80 MB.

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
| `--karsilastir` | O(n) | O(a), alt grup başına en çok yüz kadar özet; nokta yalnızca bir saatse her gün için bir tane daha | PR 61'den önce: zamanlar kabaca sıralıysa |
| `--ani-artis` | O(n) | O(dolu dakika × alt grup) | PR 61'den önce: zamanlar kabaca sıralıysa |

**[Ölçüm]** 100 GB: 1.372 → 80 MB, süre −%0,8 (2 tekrar, `hacim-100-202612290738-b3588d`). 10 GB: 144 → 79 MB.

**Başarısız olduğu yer.** `--ani-artis` ile bellek dolu dakika sayısıyla büyümeyi sürdürür. PR 61'den önce, zamanları bir sınırın iki yanına gidip gelen bir
logda da büyürdü: [aşağıda](#1-iç-içe-zamanlarda-sütunlar-büyümeyi-sürdürüyordu).

### E. Ani artışlar

[`src/ani_artis.rs`](../src/ani_artis.rs), [`src/guven.rs`](../src/guven.rs), [`src/stats.rs`](../src/stats.rs).

Yeni yöntem iki adımda geldi: dalganın tepeleri [PR 48](https://github.com/Veysel440/veylog/pull/48), süren artışlar [PR 58](https://github.com/Veysel440/veylog/pull/58) ile.

**Önceki yöntem.** Dilimdeki sayı 0,6745·(x − medyan)/max(MAD, 1) > 3,5 ise sıçramadır (NIST'in de önerdiği dayanıklı z puanı). Sonra her sıçrama son
bir saatle karşılaştırılır: en az iki kat ve Poisson kuyruğu %1/(dilim sayısı)'nın altında olmalı. Trafik ve dalga (varyans/ortalama, quasi-Poisson
[[Wedderburn]](#kaynaklar)) hesaba katılır; alışkanlık olan artış zayıf sayılır.

**Model neden değişti?** Medyan, logun yarısından çoğunu kaplayan bir sorunu olağan sayar; yavaş yükselen bir hatanın hiçbir
dilimi sıçramaz. Kayıtları kümeler hâlinde gelen kalıplarda ise Poisson kuyruğu fazla incedir ve yanlış alarm verir.

**Yeni yöntem**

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
| Trafik, quasi-Poisson, alışkanlık (önceki yöntem) | 90/76/82 | 88/91/90 | 92/87/90 | Dalganın tepeleri |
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

**Karmaşıklık.** d dolu dilimli bir kalıpta önceki yöntem O(d log d), sıçrayan her dilim için ayrıca en çok 60 dilimlik bir taban. PR 58 aday aramada en çok altı uzunluk ekler; boş dilimleri gezmez. Bellek
O(d). Bilerek kurulan en kötü durumda (43.200 dilim) rapor 0,88 → 1,11 sn.

**[Ölçüm]** Bulutta PR 58: 61 senaryoda korunan hata aynı, süre ortanca +%0,1 (`dogruluk-202612301122-dfe9d7`). `--ani-artis` verilmeyen 500 MB'lık
loglarda süre 1,51 → 1,49, 2,50 → 2,47 ve 2,13 → 2,12 sn (`hiz-202612301121-6a3720`).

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
parçacığı sayılarıyla sınanıyor.

**[Model] Hiçbir zamanlama kilitlenmez.** [`tests/reading_model.rs`](../tests/reading_model.rs), okuyanın, işçilerin ve ana iş parçacığının
elle yazılmış bir modelinde bütün zamanlamaları gezer: üç boyda toplam 134.711 durum. Hiçbirinde kilitlenme ya da bitmeyen bir döngü yoktur; parçalar
sırayla ve birer kez katılır, yolda en çok 2C parça bulunur. Okuma hatası ve çöken işçi de modeldedir. Bilerek bozulmuş altı modelin altısı da yakalanır.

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

Bedel: diskten okurken toplam işlemci süresi %42–47, borudan %3–17 arttı.

**Ölçeklenme.** Amdahl yasası sıralı ve paralel işin art arda yapıldığını varsayar; burada üst üste binerler. Uygun model bir boru hattıdır. İşçilerin
toplam işi W, katmanınki M, okumanınki R, çekirdek sayısı p ise süre en az max(W/C, M, R, (W + M + R)/p)'dir.

**[Ölçüm]** Yerel i5-12450H, dört hızlı çekirdeğe sabitlenmiş, diskten, 5 tekrarın ortancası, yalnızca okuma döngüsü, milisaniye. İki işçili koşuda olağan
logda W = 1.479, M = 222, R = 75; selde W = 820, M = 305, R = 50.

| İşçi | Olağan 200 MB: alt sınır | ölçülen | Sel 100 MB: alt sınır | ölçülen |
|---|---:|---:|---:|---:|
| Sıralı okuma | | 2.108 | | 1.295 |
| 2 | 740 | 752 | 410 | 424 |
| 3 | 493 | 529 | 305 | 313 |
| 4 | 444 | 506 | 305 | 325 |
| 8 | 444 | 488 | 305 | 319 |

- Ölçülen süre alt sınırın %2–14 üstündedir: işin dağıtılmasında ve beklemede kazanılacak pek bir şey kalmadı.
- İşçi sayısı W/M'yi geçince yeni işçi yardım etmez: olağan logda 6,7, selde 2,7. En çok 8 işçi buna uyar. Selde darboğaz tek iş parçacığındaki kümelemedir.
- Parça boyu: 256 KB ile 4 MB arasında süre ölçüm gürültüsü kadar oynar; 64 KB %13–15, 16 MB %16–17 daha yavaştır. 1 MB kaldı. Parçalar eşit değilse
  kaybedilen süre en çok bir parçanın işidir ([[Graham]](#kaynaklar)).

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
- **Başarısız:** Gündüz yalnızca hata yazan logda trafik bilinemez: 186,1 → 183,8.

### Karşılaştırmanın kanıtı (`karsilastirma.rs`)

Yeni geldi. **Önce:** "yeni" ve "kaybolan" listeleri hiç sınanmazdı; JSON'daki p değeri her kaydı bağımsız bir olay sayardı. **Şimdi:** listeler yine hiçbir
satırı atmaz, ama her satır kanıtının güçlü mü, zayıf mı olduğunu söyler. Kullanımı ve ölçümlerin tamamı
[ayrı belgededir](karsilastirma-ve-ani-artis.md#güçlü-ve-zayıf-kanıt).

**Model.** Kalıbın olayları, sıklığı trafikle orantılı bir Poisson sürecidir; bir olay, kaç kayıt yazarsa yazsın, tek dilimde kalır. Kalıbın görüldüğü yarı
n dilimdir ve logdaki payı π'dir; öteki yarı bu dilimlerle a = n(1−π)/π uzunluktadır. x, bir dilimin boş kalma ihtimalidir; kalıbın sıklığı bilinmediği
için o da bilinmez. Kalıp öteki yarıda hiç, bu yarının m diliminde görüldüyse p değeri, 0 < x < 1 üzerinden şunun en büyüğüdür:

```text
p(m) = en büyük   x^a · P(Binom(n, 1−x) ≥ m) / (1 − x^(a+n))
```

- **[İspat] Değişmeyen bir kalıpta, sıklığı ne olursa olsun, P(p ≤ t) ≤ t.** Kesir, *görülmüş* bir kalıbın öteki yarıda hiç, bu yarının en az m diliminde
  görülme ihtimalidir: iki yarı bağımsızdır, payda log boyunca en az bir olay olma ihtimalidir. p(m), m ile azalır; k, p(k) ≤ t olan en küçük sayı olsun.
  Öyleyse P(p ≤ t) = P(öteki yarı boş, dolu dilim ≥ k) ≤ p(k) ≤ t. ∎ Bilinmeyen sıklık yerine en kötüsünü almak Barnard'ın düşüncesidir
  ([[Barnard]](#kaynaklar)). Sonucu: kalıplar birbirinden bağımsızsa Benjamini–Hochberg, güçlü denen satırlardan değişmemiş olanların beklenen payını %5 ile
  sınırlar. %1'i aşan ya da tek dilimdeki satırlar bu hesaba p = 1 ile girer; sınırı onlar yükseltip sonra elenselerdi güvence bozulurdu.
- **[İspat] Tek dilimde görülmenin p değeri π'dir.** y = x^(a+n) denirse m = 1 için kesir (y^(1−π) − y)/(1 − y) olur. Ağırlıklı aritmetik–geometrik
  ortalamadan y^(1−π) ≤ (1−π)·y + π, yani kesir en çok π'dir; y → 1 iken π'ye gider. ∎ Nokta logun ortasındaysa tek bir olay yazı turadan iyi kanıt değildir.
- **[İspat] Dilimlerin trafiği eşit değilse p yalnızca küçülür.** İki dilimin trafiği u ve v olsun, ötekiler sabit kalsın. En az birinin dolma ihtimali
  1 − x^(u+v), yalnızca toplama bağlıdır; ikisinin birden dolma ihtimali 1 − x^u − x^v + x^(u+v), x^u dışbükey olduğu için u = v iken en büyüktür. Demek ki iki
  dilimi eşitlemek, en az m dilimin dolma ihtimalini azaltmaz. Aynı toplam trafiği bu ihtimali en büyük yapacak biçimde bölenlerden kareleri toplamı en
  küçük olan alınsın: dilimleri eşittir, yoksa farklı iki dilimi eşitlenip kareler toplamı küçültülebilirdi. ∎ Gece ile gündüzün farkı ve yarım kalan son
  dilim bu yüzden zarar vermez. Yakın bir sonuç: [[Pledger–Proschan]](#kaynaklar).
- **[İspat] Payı büyük tutmak temkinlidir.** x^a / (1 − x^(a+n))'nin a'ya göre türevi x^a · ln x / (1 − x^(a+n))² < 0'dır; pay büyürse a küçülür, p büyür. ∎
  Program payı hem süreden hem trafikten bulur ve büyüğünü kullanır. Trafiğin payı yukarıdaki medyan sınırından gelir; o sınır %97,5 güvenlidir.
- **[İspat] Sonuç bellek tasarrufundan etkilenmez.** Bir kayıt özeti en çok bir dilim uzunluğunda bir zamana yayılır, yani en çok iki dilime değer; en erken ve
  en geç kaydı onları işaretler. Özetlenmemiş kayıtlarla aynı dilimler dolu sayılır. ∎
- **[İstatistik; yaklaşık]** Karşılaştırma noktası, pencerenin uçları ve trafiğin payı kalıptan bağımsız sayılır; oysa pay aynı logdan kestirilir, uçları
  logun ilk ve son kaydı belirler (onların dilimi testte sayılmaz). Artan ve azalanların etiketi yukarıdaki koşullu testin yinelenmesidir: bir kez öteki
  yarının dalgasıyla, bir kez nedeni bilinmeyen genel değişimle. Dalga da kestirilir; orada güvence yoktur, ölçüm vardır.
- **Karmaşıklık:** p tablosu iki yön için birer kez, O(n²) terim ve n ≤ 12; dolu dilimleri bulmak O(n'), bellek satır başına bir sayı.

**[Ölçüm]** Kural [`kanit.mjs`](../scripts/arastirma/kanit.mjs)'nin 17 `ayar` durumuyla seçildi, sonra 26 durumun ayrı tohumlu loglarında (`son`) bir kez çalıştırıldı.
Sonra yanlış payının sınırı yukarıdaki ispata uydurulup sıkılaştırıldı; bütün bu logların 491.360 satırında hiçbir etiket değişmedi. Durumların ortalaması
ve en kötüsü; log başına satır:

| Yeni çıkan ve kaybolanların kanıtı neye bakarak "güçlü"? | Hiçbir şey değişmedi: yanlış güçlü | En kötüsü | 40 gerçek değişiklikten güçlü denen |
|---|---:|---:|---:|
| Kayıtların sayısı: hepsinin bu yarıya düşmesi (eski p değeri) | 6,44 | 21,14 | %58 |
| Logun trafiği eşit 24 kutusundan doluların hepsinin bu yarıda olması (hipergeometrik) | 0,12 | 1,69 | %33 |
| Yarının dolu dilimleri, yan yana ikisi tek olay sayılarak | 0,00 | 0,03 | %12 |
| **Yarının dolu dilimleri (programdaki)** | **0,04** | **0,36** | **%33** |

Listelerde log başına ortalama 46 satır vardı, hepsi tesadüftü. 24 kutu bir günlük logun son bir saatini tek kutuya koyduğu için dağıtımdan kısa süre sonra
hiçbir şey bulamaz (programdaki %20 bulur) ve mesai saatlerinde yanılır. Artanlarda yanlış satır listede 2,46, güçlülerde 0,07; azalanlarda 0,22 ve 0,04.
Programla betiğin ayrı yazımları 57.471 satırın hepsinde aynı etiketi verdi.

- **Başarısız:** Bir dilimden uzun süren olay birkaç dilim doldurur: yarım saatlik olaylarda 0,36 (en kötü durum). Yalnızca mesai saatlerinde görülen hata
  18:00'den sonra gerçekten azalır: log başına 0,75. On beş dakikadan kısa bir yarı hiçbir zaman, bir saatlik log pratikte hiç güçlü kanıt vermez. İki üç kez
  görülen gerçekten yeni bir hata zayıf kalır. Değişimin *nedeni* kayıtlardan çıkmaz: aynı anda olan bir dağıtımla bir dış kesinti aynı satırları yazar.

### Sürüm değişikliği (`surum.rs`)

`--karsilastir surum` ile yeni geldi. **Soru:** Dağıtımın anı bilinmiyorsa log nereden bölünmeli? Kullanımı ve ölçümlerin tamamı
[ayrı belgededir](karsilastirma-ve-ani-artis.md#sürüm-değişikliğinden-bölmek).

**Model.** Kalıpların kayıtları birbirinden bağımsız Poisson süreçleridir. Sürüm bir D anında değişir; D dağıtım takvimidir, hatalardan bağımsızdır. Kalıpların
bir bölümü *izlidir*: kayıtları hangi sürümün yazdığını gösterir. Ötekiler göstermez, hangi kalıpların izli olduğu da önceden bilinmez. T, yeni sürümün ilk izli
kaydı, X ondan önceki son izli kayıttır; D, X ile T arasındadır. Karşılaştırma X'e kadarki kayıtları T'den sonrakilerle yapılır, aradakiler sayılmaz.

- **[İspat] Sınırları kayıtların belirlemesi sınamayı bozmaz.** {X = x, T = t} olayı şunu söyler: x'te ve t'de izli bir kayıt var, ikisinin arasında yok.
  Bu yalnızca x'ten t'ye kadarki kayıtlara bağlıdır. Poisson süreçlerinin ayrık aralıklardaki kayıtları bağımsızdır; x'ten önceki ve t'den sonraki
  kayıtlar bu bilgiden etkilenmez, sıklığı değişmemiş bağımsız Poisson süreçleri olarak kalır. Hem p(m) hem koşullu binom testi yalnızca bunu varsayar. ∎
- **[İspat] X'in ve T'nin kendi kayıtları sonucu şişirmez.** O saniyede kaydı olan bir kalıbın oradaki kayıtları, en az bir tane oldukları bilinen bir
  Poisson sayısıdır, N. Testten biri çıkarılır. P(N − 1 ≥ k | N ≥ 1) = P(N ≥ k + 1) / P(N ≥ 1) ≤ P(N ≥ k)'dır: k + 1 olayın bir süreye sığması için hem
  ilk k olayın hem son bekleyişin o süreye sığması gerekir, ikisi bağımsızdır, yani P(N ≥ k + 1) ≤ P(N ≥ k) · P(N ≥ 1). Kalan sayı koşulsuz bir sayıdan
  (stokastik olarak) büyük değildir. Ters yönün testinde kayıt yerinde kalır, orada fazlası p'yi yalnızca büyütür. Yeni ve kaybolanlarda o kaydın dilimi
  sayılmaz. ∎ Logun ilk ve son kaydı için de aynısı yapılıyordu.
- **Yalnızca arada görülen** bir kalıbın p değeri 1'dir: hangi sürümün yazdığı bilinmez. Satırı "yeni" listesindedir, kanıtı her zaman zayıftır.
- **Neden iki sınır?** T'den bölmek, D ile T arasında başlayan yeni bir hatanın kayıtlarını önceye koyar; X'ten bölmek, X ile D arasında hâlâ görülen eski
  bir hatanınkileri sonraya. İkisi de listeyi değiştirir. Aradakileri atmanın bedeli, atılan sürenin payı kadar veridir.
- **Hangisi yeni?** Aynı klasördeki adlardan sayısı en büyük olan. İlk kaydı en geç olanı almak yetmez: log dağıtımdan sonra başlıyorsa, eski sürümde
  kalmış bir kuyruk işçisinin ilk kaydı yeni sürümünkinden sonradır ve "42 → 41" bulunurdu. Bunu bir test gösterdi. Bedeli: log geri alınan sürümle
  başlıyorsa geri alma bulunmaz.
- **Karmaşıklık:** O(n). T logun sonunda belli olur; eski sürüm T'den sonra da yazmışsa X için ikinci bir okuma gerekir. Bellek, sürüm başına bir ad ve iki
  zaman: kayıt sayısıyla değil, dağıtım sayısıyla büyür, 100.000 sürümde durur.

**[Ölçüm]** Dağıtımın anı bilinen 350 yapay logda (7 durum, kural seçildikten sonra bir kez): hataların onda birinin yığın izi varken yalnızca T'den bölmek
yeni hataların %86,8–93,7'sine "yeni" diyor, `surum` %100'üne. X'ten bölmek kaybolanların %87,5–93,6'sına "kaybolan" diyor, `surum` %99,5–100'üne. Değişmemiş
satırlardan güçlü denen log başına 0,20; dağıtımın anı verilince 0,19. Sınırların program ve betikteki ayrı yazımları 490 logda aynıydı.

- **Başarısız:** Sürüm bir anda değişmezse (sunucular sırayla güncellenirse) X, D'den sonraya kayar: yeni sürümün izsiz kayıtları önceye, eskininkiler
  sonraya karışabilir ve ispatın varsayımı tutmaz. Böyle bir geçişte iki sürümün aynı saatlerdeki kayıtlarını karşılaştırmak gerekir
  ([araştırma](https://github.com/Veysel440/veylog/pull/85); yapılmadı). Yeni sürüm yığın izi yazmadıkça görünmez. Aynı anda başlayan bir dış kesinti
  sürümün hatası gibi görünür: kayıtlar ikisini ayırt ettirmez.
- **Kaynağı:** Poisson süreçlerinin bağımsızlığı bilinir; iki sınırla bölme ve aradakileri saymama bu iş için uyarlandı.

### Düzeltilen hatanın susması (`susma.rs`)

`--duzeltildi` denen satırlarla yeni geldi. **Soru:** Düzeltildiği söylenen bir hata o andan beri görülmedi; hiç düzelmemiş olsaydı da
görülmeyebilir miydi? Kullanımı ve ölçümlerin tamamı [ayrı belgededir](karsilastirma-ve-ani-artis.md#düzelmiş-mi-yalnızca-susmuş-mu).

**Model** [karşılaştırmanın kanıtınınkidir](#karşılaştırmanın-kanıtı-karsilastirmars): hatanın olayları, sıklığı trafikle orantılı bir Poisson sürecidir,
bir olay tek dilimde kalır. Logda işaretten önce G, sonra s kadar süre vardır. Geçmişin son g = min(G, 5s) kadarı n = 12 dilime bölünür;
sessizlik bu dilimlerle a = 12·s/g ≥ 2,4 uzunluktadır. Hata geçmişin m diliminde, sonra hiç görülmediyse ihtimali oradaki p(m)'dir.
Güçlü denmesi için p(m) ≤ %1 ve üç koşul daha gerekir: hata daha önce bu kadar uzun susmamış, log sustuğu saatleri bir gün önce, sessizlik
hafta sonuna değiyorsa bir hafta önce de içeriyor olmalıdır. Geçmişte tek bir kez görülen hata hiç güçlü olamaz: a en çok 64 sayılır,
p(1) = 12/(12 + a) ≥ %15,8'dir.

- **[İspat] Modelde, süren bir hataya en çok %1 ihtimalle "güçlü" denir.** g yalnızca G ve s'den bulunur, hatanın kayıtlarına bakılmaz. Kısaltılmış log
  bu yüzden aynı modelin bir logudur ve [oradaki sınır](#karşılaştırmanın-kanıtı-karsilastirmars) onda da geçerlidir: P(p(m) ≤ %1, sonra hiç kayıt yok) ≤ %1.
  Öteki koşullar yalnızca "güçlü" denenleri azaltır. ∎ Sınır satır başınadır: yüz süren hatanın birine yanlışlıkla güçlü denebilir.
- **[İspat] Geçmiş kısaltılmazsa uzun logda hiçbir hata güçlü olamaz.** On iki dilimin on ikisinde görülmüş bir hatanın bile p(12) ≤ %1 olması için a ≥ 1,453
  gerekir; G ≤ 8,26·s demektir. Otuz günlük bir logda sessizliğin üç buçuk günü geçmesi beklenirdi. Beş katta a = 2,4, p(12) = %0,15, p(11) = %0,59, p(10) = %1,4'tür:
  hata, on iki dilimin en az on birinde görülmüş olmalıdır. Ortalaması o sürede λ olan bir hatada bunun ihtimali q = e^(−5λ/12) ile
  (1−q)¹² + 12q(1−q)¹¹'dir: λ = 5 için %55, λ = 8 için %93. ∎
- **[İspat] Log yazılmayan süreyi saymamak temkinlidir.** İşaretten sonraki, logda hiçbir kaydın olmadığı dilimler a'dan düşülür. Hangi dilimlerin boş olduğunu
  öteki satırlar belirler, onlar hatadan bağımsızdır; a küçülünce de p büyür. ∎ Trafiğin payı da yalnızca a'yı küçültebilir: süreden ve
  trafikten bulunan iki paydan büyüğü alınır.
- **[İspat] Önceki en uzun sessizlik olduğundan kısa hesaplanmaz.** Logun süresi k uzunluğunda en çok 1.024 kutuya bölünür. Hatanın art arda iki kaydı arasında
  e boş kutu varsa aradaki süre (e + 2)·k'dan kısadır; program bunu, logun başından ilk kayda kadarki süre de içinde olmak üzere, en büyük e için hesaplar. ∎
- **[İspat] Çok uzun logların özetleri kanıtı güçlendirmez.** Bir özetin en erken ve en geç kaydı gerçek kayıtlardır, aradakilerin zamanı bilinmez: dolu dilimler
  eksik, önceki sessizlikler uzun, işaretten sonraki dolu dilimler eksik sayılabilir. Üçü de "güçlü" demeyi zorlaştırır. Özetler son düzeltme
  zamanında bölünür, hiçbiri onu aşmaz. ∎ Trafiğin payı orada yaklaşık kalır, ama a'yı yine yalnızca küçültebilir.

**[Ölçüm]** 13 durum, işaretten önce 3, 7, 14, 30 gün, sonra 1, 6, 24, 48, 96 saat, her birinden 10 log (260 ölçüm noktası, her birinde süren 400 ve düzelen 200 hata);
kural ve sabitler başka tohumlarla seçildi, bu loglar bir kez okundu. Süren hatalardan "güçlü" denen ortalama %0,05, en kötü noktada %1,8; 237 noktada hiç yok. Aynı hataların
24 saat hiç görülmeyenleri %22, 96 saat hiç görülmeyenleri %6,5'ti: yalnızca "görülmedi" demek bu kadar yanıltırdı. Düzelen hatalardan "güçlü" denen, 14 günlük loglarda
24 / 48 / 96 saat sonra %26 / %47 / %69.

- **Seçenekler, ayar loglarında:** geçmişin katı 8 iken 30 günlük loglarda 24 saat sonra düzelenlerin %0'ı bulundu (5 iken %24), 4 ve 6 iken sonuçlar 5'inkine yakındı.
  Hafta sonu koşulu olmasa yalnızca hafta içi mesaide görülen hataların 3 günlük loglarda 48 saat sonra %16,5'ine yanlışlıkla güçlü denirdi (koşulla %0), trafiğin
  payı olmasa hafta sonu onda bire inen hataların en çok %0,8'ine (payla %0).
- **Başarısız:** Olaylar bir dilimden uzun sürüyorsa sınır geçerli değildir. Bir gün görülüp dört gün kaybolan hatalarda ölçülen en kötü oran %1,8'dir. Seyrek hatalar hep zayıf kalır. Susmanın *nedeni* kayıtlardan çıkmaz:
  hata, onu yazan kod artık çağrılmadığı için de susar.
- **Karmaşıklık:** farklı düzeltme zamanlarının her sekizi için kayıt özetlerinin üzerinden bir geçiş, güçlü adayı varsa bir geçiş daha. Bir kaydın işi
  zamanların sayısına bağlı değildir; yalnızca o zamandan beri susan satırların kayıtları her biri için ayrı sayılır. Bellek satır başına en çok 176
  (sekiz zamanla), güçlü adayı başına 128 bayt. Logun başından eski zamanlar için hiç geçilmez. **[Ölçüm]** 3 milyon kayıtlık (369 MB) yapay
  logda 1,89 sn süren rapora bir zaman 0,11, on farklı zaman 0,21 sn ekledi (yerel, 11 tekrarın ortancası).

### Düzenli tekrarlayan hatalar (`duzenli.rs`)

`--duzenli` ile yeni geldi. **Soru:** Bir satırın hataları hep aynı saatte ya da hep aynı aralıkla mı geliyor? Kullanımı, koşulları ve ölçümlerin tamamı
[ayrı belgededir](karsilastirma-ve-ani-artis.md#düzenli-tekrarlayan-hatalar).

**Model.** Aralarında en çok b saniye boşluk olan kayıtlar bir *çalışmadır*. R çalışmanın başlangıçları t₁ < … < t_R, P dönemindeki evreleri
φᵢ = tᵢ mod P'dir. Boş varsayım: R verilmişken her evre, w genişliğindeki bir pencereye ötekilerden bağımsız olarak ve en çok p = D·w/P ihtimalle düşer.
D, evrelerin bir yerde ortalamanın en çok kaç katı sıkışabileceğidir.

- **[İspat] Pencere sınırı.** Boş varsayımda, w genişliğindeki *herhangi* bir pencerede k ya da daha çok evre bulunma ihtimali en çok
  R · exp(−(R−1) · KL((k−1)/(R−1) ‖ p))'dir. Bir pencere, sol ucu içindeki ilk evreye gelene kadar sağa kaydırılırsa evre kaybetmez; bu yüzden bir evreyle
  başlayan R pencereye bakmak yeter. Böyle bir pencereye öteki R − 1 evreden kaçının düştüğü Binom(R − 1, p)'yi aşmaz (stokastik sıralama); o dağılımın
  kuyruğu Chernoff sınırıyla kesilir ([[Chernoff]](#kaynaklar)). R pencerenin ihtimalleri toplanır. ∎ En kalabalık pencerenin kesin dağılımı tarama
  istatistiğinin konusudur ([[Naus]](#kaynaklar)); burada onu üstten kesmek yeter.
- **[İspat] Boş varsayımda bütün logda tek bir yanlış alarm ihtimali en çok %1'dir.** Satır başına 268 sınama yapılır: 20 dönem, 2 boşluk, 11 genişlik ve
  8 aralık sınaması. s satırda her birinin payı 0,01/(268·s)'dir; ihtimaller, sınamalar birbirine bağlı olsa da toplanır. Geri kalan şartlar ve "en uygununu
  seçme" yalnızca eler. ∎
- **[İstatistik] Boş varsayım ne zaman doğrudur?** Kayıtları birbirinden bağımsız, sabit sıklıkta gelen ve b'den yakın düşmeyen bir satırda: sayıları
  verilmişken anları log boyunca düzgün dağılır, log en az 3 dönem sürdüğü için bir evrenin yoğunluğu ortalamanın en çok 4/3 katıdır ve D ≥ 1,5'tir. Çalışmaları
  birkaç kayıttan oluşan ya da günün saatlerine göre sıklaşan satırlarda D bir kestirimdir: güvence **yaklaşıktır**, aşağıda ölçülmüştür.
- **[İspat] Aralık sınırı sıklığa bağlı değildir.** Bağımsız gelen kayıtlarda iki kaydın arası X ~ Exp(λ)'dır. u = e^(−λa) denirse
  P(a ≤ X < a(1+g)) = u − u^(1+g); en büyük değerini u^g = 1/(1+g) iken alır: q(g) = (1+g)^(−1/g) · g/(1+g). λ düşer: hatanın ne sıklıkta
  geldiğini bilmek ya da kestirmek gerekmez. ∎
- **[İspat; son adımı sayısal tarama] Birleşmiş çalışmalarda 2·q(g) yeter.** X bir çalışmanın başından sonrakininkine geçen süre, S(x) = P(X > x) olsun. x anında
  bir çalışma, orada bir kayıt ve önünde b saniye sessizlik varsa başlar: S'(x) = −h·S(x−b), h = λe^(−λb). Kayıp hızı r = −S'/S, r(x) = h·exp(∫r) olur
  (tümlev x−b'den x'e). r azalmaz: r' = r·(r(x) − r(x−b)) ilk kez eksi olsa, o âna kadar azalmayan r için r(x) < r(x−b) gerekirdi. r, z·e^(−zb) = h'nin küçük
  kökü z'yi aşmaz: o âna kadar r ≤ z ise h·exp(∫r) ≤ h·e^(zb) = z. Öyleyse a ≥ 4b iken P(a ≤ X < a(1+g)) ≤ S(4b) · e^(−(a−4b)·r(4b)) · (1 − e^(−zga)). Bu
  sınırın z ve a üzerindeki en büyük değeri sayısal olarak tarandı: 0,005 ≤ g ≤ 0,36 için 2·q(g)'nin en çok %86'sı, saniyeye yuvarlama da katılınca %97'si. ∎
  Pencere sınırı bu aralara da aynı biçimde uygulanır: bir çalışma başlayınca gerisi geçmişten bağımsızdır, aralar da öyle; sayılarının aralara bakılmadan
  belirlendiği varsayılır.
- **Kanıtlanmayan:** D'nin en az 1,5 ve 3 olması, açılış kuralının "sıklığın iki katı", şartların eşikleri (3 tur, yarı, dörtte bir). Kümeler hâlinde gelen
  hatalarda yanlış alarm oranı yalnızca ölçüldü.

**[Ölçüm]** Yapay satırlar, dört ayrı log yoğunluğu ([betik](../scripts/arastirma/duzenli.mjs)):

| Yöntem | 22 düzenli durum, ortalama | Yanlış alarm: 17 düzensiz durumun ortalaması | En kötüsü |
|---|---:|---:|---:|
| Çalışmaların evresi (programdaki) | %95 | %0,01 (6.800 satırda 1) | %0,3 |
| Ardışık aralara ki-kare sınaması [[Ma–Hellerstein]](#kaynaklar) | %74 | %76 | %100 |
| Özilinti, eşiği karıştırılmış dizilerden [[Vlachos]](#kaynaklar) | %36 | %36 | %100 |

Karşılaştırılanlar yayımlanmış yazılımlar değil, betikteki sade biçimleridir; sabitleri bu loglara göre ayarlanmadı. İkisi de çalışmalara değil kayıtlara bakar:
bir çalışmanın yüz kaydı düzeni örter, her hata kümesi düzen gibi görünür. Evreler için de sıklıktan bağımsız bir sınır denendi: w < b iken bir pencerede
çalışma başlaması için önünde b − w saniye sessizlik gerekir, ihtimali en çok q(w/(b−w))'dir. Hiç yanlış alarm vermedi, ama düzenlerin en çok yarısını buldu;
bırakıldı.

**[Test]** Yöntem programdan bağımsız bir betikte bir kez daha yazıldı: 1.200 rastgele logdaki 5.250 satırda ikisinin düzenleri ve sayıları
aynıdır. Düzenli üretilen satırların %94'ü doğru dönemle bulundu, 1.473 düzensiz satırın hiçbirine düzenli denmedi. Açılış kuralının ilk biçimi 1.421 düzensiz
satırın 64'ünde yanılıyordu; kusuru bu karşılaştırma buldu.

**Karmaşıklık.** n' özet, bir satırda e olay, T saniyelik log. Özetler en az iki kez okunur: O(n'). Satır başına sıralama O(e log e); bir dönem ancak çalışmaları
turlarının iki katını (artı dördü) geçmiyorsa sınanır, bu yüzden dönemlerin toplam işi O(Σ_P (T/P) · log(T/P))'dir. Bellek: olay başına 12 bayt (o an sınanan
satırda en çok 48), logun dakikası başına 8 bayt; aynı anda en çok 2²¹ olay ve 2²⁰ dilim. Seçenek verilmeyince hiçbir şey hesaplanmaz.

**[Ölçüm]** Üç milyon hatalı, 30 günlük, 276 MB'lık bir logda rapor 0,9 → 1,4 sn; tepe bellek 48 → 49 MB (yerel, başka işler de çalışırken, 7 koşu).

**Başarısız olduğu yerler.** Her çalışmada saatlerce yazan bir iş, o saatte açılan bir siteden ayırt edilemez (yukarıdaki 22 durumdan biri). Aylık işler, üç turdan
kısa loglar, satırın yarısından azını oluşturan düzenler ve yaz saatiyle bir saat kayan işler de bulunmaz. Yöntem saati görür, nedeni bilmez: her gün aynı
saatte elle yapılan bir iş de düzenlidir.

### Log kalitesi ve kapsam (`kalite.rs`)

`--kalite` ile yeni geldi. Eksik bilgilerin sayıları tamdır, ispat istemez. **Soru:** Bu logda hiç görülmemiş hatalardan, aynı uzunlukta bir
sonraki logda kaç olay gelir? Kullanımı ve ölçümlerin tamamı [ayrı belgededir](log-kalitesi.md).

**Model.** i türünün olayları bir logda Poisson(λᵢ) sayıdadır; türler ve loglar birbirinden bağımsızdır, λᵢ iki logda aynıdır. F₁ ve F₂: ilk logda tam
bir ve tam iki olayı olan türlerin sayısı. U: ikinci logda, ilkinde hiç olayı olmayan türlerden gelen olayların sayısı. U bilinmez, F₁ görülür.

- **[İspat] E[U] = E[F₁].** i türü ilk logda e^(−λᵢ) ihtimalle hiç görünmez, ikincisinde ortalama λᵢ olayı olur; iki log bağımsız olduğu için U'ya katkısı
  λᵢ·e^(−λᵢ)'dir. Bir türün ilk logda tam bir olayı olma ihtimali de λᵢ·e^(−λᵢ)'dir. Türler üzerinden toplanır. ∎ Türlerin sayısını ya da sıklıklarının
  dağılımını bilmek gerekmez. Bilinen Good–Turing kestirimidir ([[Good]](#kaynaklar), [[Robbins]](#kaynaklar)).
- **[İspat] Var(U − F₁) = 2·E[F₁] + 2·E[F₂].** Bir türün ilk logdaki olayları A, ikincideki B olsun. Katkıları B·1[A=0] ve 1[A=1]'dir; ikisi aynı anda
  sıfırdan farklı olamaz. Farkın karesinin beklenen değeri e^(−λ)·(λ + λ²) + λ·e^(−λ) = 2·λe^(−λ) + 2·(λ²/2)·e^(−λ)'dir: 2·P(A=1) + 2·P(A=2).
  Farkın ortalaması sıfırdır, türler bağımsızdır. ∎
- **[İspat] Türlerin çoğu seyrekse varyans en çok 4·E[F₁]'dir.** E[F₂] ≤ E[F₁] yeter. Bütün λᵢ ≤ 2 iken doğrudur: λ²/2 ≤ λ. Türlerin sıklıkları bir kuvvet
  yasasına uyuyorsa da doğrudur: λ'nın yoğunluğu λ^(−1−α) (0 < α < 1) iken E[F_k], Γ(k−α)/k! ile orantılıdır, E[F₂]/E[F₁] = (1−α)/2 ≤ ½. ∎ (Karlin'in sonsuz
  kavanoz modelindeki oran da budur, [[Karlin]](#kaynaklar).)
- **[İstatistik] Üst sınır F₁ + 4·√(F₁ + 1)** iki standart sapma üstüdür. Türler çoksa fark yaklaşık normaldir ve sınır %97,7 ihtimalle aşılmaz; normal
  değilse Cantelli eşitsizliği en az %80 der. İkisi de yaklaşıktır: standart sapma, bilinmeyen E[F₁] yerine görülen F₁'den hesaplanır.
- **[İspat] Olaylar tek an iken "logun sekizde biri" kuralı F₁'i küçültmez.** Program olayları göremez, kayıtları görür: bütün kayıtları logun 1/8'i içinde olan
  türü bir kez görülmüş sayar. Tam bir olayı olan her tür sayılır. N olayı olan bir tür de, olaylar log boyunca düzgün dağılıyorsa,
  N·w^(N−1) − (N−1)·w^N ihtimalle sayılır (w = 1/8): iki olayda %23, üçte %4, dörtte %1. Kestirim bu yüzden biraz fazladır. ∎ Bir olay logun sekizde
  birinden uzun sürüyorsa tersi olur: türü sayılmaz, kestirim eksik kalır.

**[Ölçüm]** 17 yapay uygulamanın 15'inde kestirim gerçekte gelenin %98–133'ü, üst sınır logların %97,5–100'ünde tuttu. Bir kesinti 40 türü birden
yazdırıyorsa (türler bağımsız değil) %85,5'inde, sonraki logda sıklıklar iki kat değişiyorsa %86'sında tuttu
([tablo](log-kalitesi.md#nasıl-sınandı), [betik](../scripts/arastirma/kapsam.mjs)). Kayıtlarla hesaplanan Good–Turing, olay başına birden çok kayıt yazan
uygulamalarda 107 yeni olay gelirken 0 dedi.

**Karmaşıklık.** n' özet, s tablo satırı için O(n' + s); bellek 65.536 sayaç (512 KB) ve satır başına 24 bayt. Logun uzunluğu sıralamadan, zamanların
histogramından bulunur; hatası iki uçta en çok birer dilimdir, ilk ve son kaydın arasının 65.536'da biri. 3 milyon kayıtlık yapay bir logda (369 MB, yerel,
31 tekrarın ortancası) rapor 0,71 yerine 0,75 saniye sürdü; en yüksek bellekte fark ölçülemedi (ikisinde de 57–59 MB).

**Kanıtlanmayan:** Sekizde bir, iki yüzde bir ve bir saat eşikleri yapay loglarla seçildi. Gerçek bir uygulamanın ardışık iki logu denenmedi.

### Biçim önerisi (`bicim_onerisi.rs`)

Yeni geldi; hiçbir satırı tanınmayan dosyalarda çalışır. **Soru:** Bu logu hangi `--desen` ve `--zaman-bicimi` okur? Kuralların hepsi
[kullanım belgesindedir](nasil-calisir.md#biçimi-bilinmeyen-loglar).

**Model.** S: denenen satırlar (en çok 600). Y: 1.530 zaman yazımı; 34 tarih, 9 ayraç ve 5 saatin birleşimleri (yılı belirsiz bırakan 7'si dışında) ve 7
bütün yazım. y yazımı için o(y) ⊆ S: y'nin takvimde var olan bir zaman okuduğu satırlar. Seçilen, |o(y)|'yi en büyük yapandır; eşitlikte
önce yalnızca rakam olmayan ve satırın başına en yakın olan, sonra aşağıdaki tercihler. Seçilen loga uymuyorsa (zamanlar geri gidiyor, aynı yerde okunamayan zamanlar var) sıradaki denenir.

- **[İspat] 12'den büyük tek bir gün, günle ayın sırasını belirler.** n satırın her birinde, gün önce yazılmış tek bir zaman olsun; k'sinde gün 12'den
  büyük olsun. Gün önce okuyan yazım n satırın hepsini okur. Ay önce okuyan, günü ayın yerinde bulur; ay en çok 12 olduğu için o k satırı okuyamaz:
  en çok n − k satır okur. k ≥ 1 ise ters sıra, doğrusundan sonra denenir; doğru sıra loga uyuyorsa ters sıra seçilemez. Ay önce yazan
  loglarda da aynısıdır. ∎ Mesajında ikinci bir zaman yazan satırlar bu varsayımın dışındadır.
- **[İspat] Öyle bir gün kısa loglarda bulunmayabilir.** Art arda d gün yazan bir logun bütün günleri 12'yi geçmiyorsa log aynı ayın içindedir ve ayın ilk
  13 − d gününden birinde başlar. Başlangıç günü rastgeleyse ihtimal (13 − d)/30,44'tür: bir günlük logda %39, bir haftalıkta %20, on iki günlükte %3.
  13 gün üst üste yazan her logda 12'den büyük bir gün vardır. ∎ Denenen satırlar logun başı ve sonudur; ortadaki günler görülmeyebilir.
- **Kalan durumlarda seçim bir tercihtir, kanıt değildir:** dosyanın son yazıldığı andan sonraki kayıt olamaz, zamanlar ilerler, son kayıt dosyanın son
  yazıldığı ana yakındır, log gereksiz uzun değildir. Kopyalanınca son yazılma zamanı değişen bir dosyada yanıltabilir; o yüzden
  bunlar yalnızca eleme yapar, ikisi de kalıyorsa öteki yazım da söylenir.
- **[İspat] Uyarıdaki sayılar tahmin değildir.** Önerilen seçenekler, programın bir dosyayı okurken kullandığı ayrıştırıcıyla (`SatirBicimi`) aynı satırlarda
  çalıştırılır; yazılan, kayıt başlatan satırların sayısıdır. Dosyanın denenmeyen ortası için bir şey söylemez. ∎
- **[İspat] Öneriye logdan hiçbir harf ve rakam geçmez.** Desen dört sabit parçadan (`%datetime%`, `%level_name%`, `%extra%`, `%message%`) ve sabit bir
  listedeki 26 işaretten kurulur; zaman biçimi yalnızca programdaki tablolardan gelir. Bir sır uyarıya en çok noktalama işaretleriyle sızabilir. ∎
- **[İspat] Aynı satırlar ve aynı son yazılma zamanı aynı öneriyi verir.** Tablolar sabittir, kümeler sıralıdır, rastgelelik yoktur. ∎

**[Ölçüm]** Gerçek program yapay loglarda iki kez çalıştırıldı: önce seçeneksiz, sonra önerdiği seçeneklerle; kayıt sayısı, ilk ve son zaman ve
seviyeler gerçekle karşılaştırıldı ([betik](../scripts/arastirma/bicim-onerisi.mjs)). *Yarım*: zamanlar doğru, seviyeler değil.

| Küme | Log | Doğru | Yarım | Sustu | Yanlış | Önerisiz de okunuyor |
|---|---:|---:|---:|---:|---:|---:|
| Kurallar yazılırken bakılan 34 biçim | 204 | 168 | 12 | 18 | 0 | 6 |
| Sonra denenen ve iki hatası düzeltilen 48 biçim | 240 | 150 | 15 | 60 | 5 | 10 |
| **Kurallar bittikten sonra hazırlanan 40 biçim, tek çalıştırma** | 200 | 126 | 10 | 61 | 3 | 0 |
| İki program tek dosyada | 62 | 42 | 2 | 14 | 0 | 4 |
| Biçim dosyanın ortasında değişiyor | 62 | 46 | 4 | 8 | 0 | 4 |
| Kayıtların sırası karışık | 62 | 56 | 4 | 0 | 0 | 2 |
| Uzun yığın izleri | 62 | 56 | 4 | 0 | 0 | 2 |

İlk üç kümede susulan 139 logun en az 72'si `--desen` ile anlatılamaz (yılı, günü ya da zamanı yok; ay adı İngilizce değil). Son kümenin üç yanlışından ikisinde gün ile ay
yer değiştirdi, uyarı doğru yazımı da söylüyordu. Üçüncüsünde `27 Oct 14:03:11` 2014 yılı sanıldı; bundan sonra iki kural eklendi (o yazım artık
denenmez; satırlar zamandan önceki sözcüklerden çok olmalı), kümenin öteki 199 sonucu değişmedi. Bu düzeltme için bağımsız bir küme kalmadı.
İkinci kümenin beş yanlışı tek biçimdendir: kayıtların %5'inin seviye adı tanınmıyor; uyarı okunmayan satırların sayısını söyler.
Log olmayan 24 tür dosyadan üretilen 408 dosyanın 368'inde sustu; 40 öneri, her satırında zaman yazan iki türdendi (sözcüklü ölçüm tablosu, GPX izi).

**Karmaşıklık.** Süre logun boyundan bağımsızdır: en çok 600 satır × 240 bayt; her yerde 41 yazımın başı, tarih okunan yerde 45 saat daha denenir. Kaydı
okunan bir dosyada hiç çalışmaz. Okunamayan bir dosyaya 0,3–5 ms ekledi (yerel; 100–200 KB'lık sekiz log, 21 tekrarın ortancası); 106 MB'lık bir logda fark ölçülemedi
(605 ve 596 ms). Program dosyası 180 KB büyüdü.

**Kanıtlanmayan:** Eşikler (%5, beş dakika, 26 saat, beş kat, beşte iki) yapay loglarla seçildi. Gerçek bir uygulamanın bilinmeyen biçimdeki logu denenmedi.

### Bellek bütçesi (`butce.rs`)

Yöntem değişmedi: boylar ölçülmez, hesaplanır; böylece aynı log her makinede aynı yerde sınıra gelir. 512 MB sınır, sekizde biri kadar yedek;
yedek seviyeye göre dörtte bir adımlarla açılır. O(1).

- **[İspat, Kani]** `sigar` denen pay harcanırsa sınır + yedek aşılmaz; düşük seviye, yükseğin ayrılmış kısmına dokunamaz; düşük seviyeye
  sığan pay yükseğe de sığar.
- **[İspat] Hesap sınırı, yedeği ve tek bir kaydın payını aşmaz** ([PR 60](https://github.com/Veysel440/veylog/pull/60) ile). Kayıtlar üzerinde tümevarım: sınırın altındayken eklenen pay
  harcananı en çok sınır + bir kayda çıkarır; sınırdan sonra bir şey ancak yedeğe sığıyorsa saklanır. İstisna kökü ve yöntem haritası sorduğundan biraz çok
  harcayabilir, ama bir kez: ondan sonra o seviyede hiçbir şey sığmaz. `<OTHER>` satırının kendi kümesi sorulmaz; birkaç yüz bayttır ve sınıra katılmamıştır. ∎
- **Kanıtlanmayan:** Gerçek belleğin sınırı. Küçük kalıplarda modelin 66, 131 ve 262 MB dediği yerde 94, 180 ve 350 MB ölçüldü. Bulutta ölçülen en yüksek
  değer 714 MB'tır (çok satırlı istisnalar, `dogruluk-202612301122-dfe9d7`).

### Ağaç (`drain/tree.rs`)

Yöntem Drain'in sabit derinlikli ağacıdır ([[Drain]](#kaynaklar)); bu programda değişmedi. Yaprağa 1.000 küme sığar, seviyelere ayrılmış
paylarla en çok 2.750. Dolu bir yaprak yeni mesajı taşma kümesine verir.

- **[İspat] Bir seviyenin seli ötekinin payını yemez:** paylar ayrı sayılır.
- **[İspat] Önbellek sonucu değiştirmez:** aramanın baktığı her şey o uzunluğun sürümüyle değişir; sürüm aynıysa arama da aynı sonucu verirdi.
- Arama O(w + K·w); K sabitle sınırlı. **Sıraya bağlıdır**, en iyi kümeleme olduğu iddia edilmez. Neden değişmedi: sorun ağacın aramasında
  değil, dolu yaprağın gösteriminde çıktı; o da A ve C ile çözüldü.

### İstek adresleri (`drain/routes.rs`)

Yüzden fazla farklı adresi olan bir erişim logunda Drain bütün istekleri `GET <*>` yapar. İstekler burada adreslerinin
bölümlerinden kurulan ağaçla yeniden satırlara ayrılır ([kurallar](nasil-calisir.md#istek-adresleri)).

**Model.** Bir yerin (ağaçta bir düğümün) çocukları c₁…c_k, seviyedeki kayıt sayıları n₁…n_k, toplamları N, ortancaları m'dir.
k ≤ L (L = 100) ise çocuklar sabittir; değilse çocuk i, n_i·L ≥ N, n_i ≥ 2m ve (n_i − m)² ≥ 9m ise. Sonuncu, rastgele gelen
istekler için (Poisson, varyans = ortalama) ortalamanın üç standart sapma üstüdür.

- **[İspat] Hiçbir kayıt kaybolmaz ya da iki kez sayılmaz.** Her yerde üyeler, adresi orada biten ve bitmeyenlere, ikinciler
  çocuklara, çocuklar da sabitlere ve tek bir ortak dala bölünür. Her adım bir bölüntüdür ve derinlik en çok 17'dir. ∎
- **[İspat] Kayıtların sırası satırları değiştirmez.** Her karar yalnızca bir kümedeki farklı bölümlere ve toplamlarına bakar. ∎
- **[İspat] Bir yerde bir seviye, 10 ya da daha az farklı bölümü yoksa, en çok L çocuğu sabit yapar:** her birinin payı en az
  1/L'dir, paylar toplamı 1'dir. ∎
- **Kanıtlanmayan:** Bir bölümün gerçekten sayfa mı ürün mü olduğu adresten bilinemez. Çok istenen ürün sayfa gibi ayrılır, az
  istenen sayfa ürünlere karışır. Eşikler seçilmiştir, kanıtlanmamıştır.
- Zaman beklenen O(d·n): n farklı istek, d derinlik (en çok 17); sınır yarılandıkça en çok 7 kez. Bellek O(n·d).

**[Ölçüm]** Yerel bilgisayar, önceki sürümle dönüşümlü:

| Log | Süre: önce → sonra | Satır: önce → sonra |
|---|---:|---:|
| Gerçek bir mağaza, 178.939 istek | 148 → 207 ms | 22 → 429 |
| Uydurma: 5 adres, 400.000 istek | 120 → 102 ms | değişmedi |
| Uydurma: 5.000 ürün, 400.000 istek | 258 → 256 ms | 2 → 8 |
| Uydurma: her isteğin adresi başka, 300.000 istek | 1,30 → 1,72 sn | 2 → 2 |

Gerçek logda ek sürenin nedeni, `<PATH>` olmayan dosya adlı adreslerdir: farklı maskeli mesaj 6.679'dan 14.335'e çıkar.
Rotaların doğruluğu [doğruluk raporundadır](DOGRULUK-RAPORU.md#7-gerçek-sunucu-logları).

### Benzerlik (`drain/similarity.rs`)

Değişmedi: eleme zaten kayıpsızdı.

**[İspat] Erken eleme geçerli adayı kaybetmez.** Eşik t, n kelime, şimdiye kadar e eşit ve v değişken fark, kalan r konum olsun. Sonda
eşitler e + x, değişken farklar v + y, x + y ≤ r. Kabul koşulu e + x ≥ t·(n − v − y), yani e + x + t·y ≥ t·(n − v)'dir. 0 ≤ t ≤ 1 iken x + t·y ≤ x + y ≤ r;
öyleyse geçen her aday e + r ≥ t·(n − v)'yi sağlar. Program yalnızca bunu (10⁻⁹ payla) bozanı eler. t > 1 ya da NaN ise eleme yapmaz. ∎

**[İspat] İzle eleme de kaybetmez.** Eşit kelimelerin 16 bitlik izi eşittir; izlerden sayılan eşitlik gerçeğin üst sınırıdır. Çakışma yalnızca fazladan
karşılaştırma yaptırır. Adaylar üst sınıra göre sıralanır; kalanların üst sınırı bulunanı geçemiyorsa durulur.

HTTP yöntemi ya da `artisan` komutu farklı olanların ayrılması bir eleme değil, anlam kuralıdır; ispatın dışındadır. Komut
kuralı yalnızca farklı çıkan konumda, önceki bir iki kelimeye bakar. En kötü O(K·w).

### Farklı mesaj sayacı (`distinct.rs`)

Değişmedi. 2¹⁸ farklı değere kadar 64 bitlik özetler tutulur; sonra 65.536 baytlık HyperLogLog ([[Flajolet]](#kaynaklar)), Ertl'in tahmincisiyle
([[Ertl]](#kaynaklar)).

- **[İstatistik]** Tam kısımda hata ancak özet çakışmasıyla olur: iyi bir özette en çok 2³⁶/2⁶⁵ = 2⁻²⁹. Sonrasında bağıl standart hata 1,04/√65.536 ≈ %0,41;
  yaklaşık normal dağılımda %95'i ±%0,8 içindedir. Bunlar ortalama davranıştır, her log için üst sınır değildir.
- **[İspat]** Tahmin geliş sırasına bağlı değildir: kovadaki en büyük değer sıradan bağımsızdır.
- **[Ölçüm]** Programın kendi sayacı, her denemede yeni rastgele özetler:

  | Farklı mesaj | Deneme | Ortalama hata | Standart sapma | En büyük hata | ±%0,41, 0,81, 1,22 içinde |
  |---:|---:|---:|---:|---:|---|
  | 300 bin | 2.000 | −%0,01 | %0,37 | %1,24 | %73,7 · 96,9 · 100,0 |
  | 1 milyon | 2.000 | +%0,00 | %0,40 | %1,37 | %68,5 · 96,1 · 99,9 |
  | 10 milyon | 300 | −%0,04 | %0,40 | %1,31 | %69,3 · 96,0 · 99,7 |

  Normal dağılımda beklenen paylar %68,3, 95,4 ve 99,7'dir: dağılım kurama uyuyor. Gerçek mesajlarla 1–18 milyon arasında en büyük hata %0,6 çıktı.
- Bellek O(1): 4–8 MB, sonra 64 KB.
- **Alt sınır.** Farklı mesajı kesin sayan her yöntem, rastgelelik kullansa da, en kötü durumda farklı mesaj sayısıyla orantılı bellek ister; rastgelelik
  kullanmayan bir yöntem %10 yanılma payıyla bile öyle ([[Alon–Matias–Szegedy]](#kaynaklar), önerme 3.8 ve 3.7). Yaklaşık olmak bir eksik değil, sabit belleğin bedelidir.
- **Başarısız:** Özetin anahtarı sabittir, yani sayaç rastgelelik kullanmaz: önerme 3.7'ye göre onu %10'dan çok yanıltan büyük bir log **mutlaka vardır**. Bilerek
  çakışan mesajlar üreten biri bunu yapabilir. Yalnızca "farklı mesaj" sayısı etkilenir.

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
başka bir logda başka görünebilir.

**Başarısız olduğu yer (denendi).** Yayımlanmış şablonlar (`resources/views/vendor/…`), yığın izlerinde framework yolu geçen bir logda doğru gösterilir. Logda
hiç `vendor/laravel` yolu yoksa kök yanlış bulunur ve iki ayrı şablonun hatası "uygulama kodunda bulunamadı" diye tek satıra düşer. Laravel framework yollarını
her yığın izine yazdığı için bu durum olağan değildir.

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

## Senaryolar

| Senaryo | Nerede denendi | Sonuç |
|---|---|---|
| Tek seferlik kritik hata | [Doğruluk raporu](DOGRULUK-RAPORU.md#2-tek-kritik-hata) | INFO selinde görünür; ERROR selinde 2'de 1; kendi seviyesindeki benzersiz selde ayırt edilemez |
| 1–50.000 farklı nadir hata | [Doğruluk raporu](DOGRULUK-RAPORU.md#yeri-aşan-sayıda-hatada) | Bir kez görülen 10.000'in 9.997'si, tekrar eden 50.000'in 49.995'i kendi satırında |
| Aynı seviyedeki sel | A'nın tabloları; bulutta 12 sel | Bulutta iki kez görülen 10.000 hatanın hepsi |
| Sürekli değişen kalıplar | Bulutta 6 sel | 10.000 hatanın en az 9.997'si |
| Uzun ve çok satırlı mesajlar | Bulutta 10 sel | Uzun satırda 1.000'in hepsi; çok satırlı istisnada aynı uzunlukta 10.000 hatanın 1.003'ü |
| Bellek sınırından önce ve sonra | `butce` ve `depo` testleri; bulutta 3 sel | Sayılar tam; 1.000 hatanın hepsi, 10.000'in 2.203'ü kendi satırında |
| UTF-8, karışık ve bozuk biçimler | Birim testleri; bulutta 6 sel | Sayılar tam; bozuk satır selinde 10.000 hatanın en az 9.999'u |
| Zaman sırası bozuk kayıtlar | `columns.rs` testleri, Kani | Sayılar ve özetlerin uçları tam; [bellek](#1-iç-içe-zamanlarda-sütunlar-büyümeyi-sürdürüyordu) PR 61 ile kayıt sayısıyla büyümez |
| Paralel parça sınırları | 97 bayttan 5 KB'a parçalar, karışık biçimler, iki ve üç işçi | Sıralı okumayla aynı |
| Yavaş gelişen ve periyodik olaylar | PR 58'in 19 durumu, ayrı tohumlar | Yavaş yükselen %2–23'ten %100'e; saatlik ve günlük işler olay sayılmaz; dalgalı kalıplar zayıf yan |
| Zamanlanmış işlerin hataları | [`duzenli.mjs`](../scripts/arastirma/duzenli.mjs): 22 düzenli, 17 düzensiz durum | Düzenlerin %95'i bulunur; uzun süre sık yazan bir gece işi bulunmaz |
| İki yarıda hiçbir şey değişmedi | [`kanit.mjs`](../scripts/arastirma/kanit.mjs): 26 durum, durum başına 100 log | Tesadüfen listelenen 46 yeni ve kaybolan satırdan 0,04'ü güçlü |
| Düzeltildi denen hata hâlâ sürüyor | [`duzeltildi-kaniti.mjs`](../scripts/arastirma/duzeltildi-kaniti.mjs): 13 durum, 4 uzunluk, 5 süre, her birinden 10 log | Süren hataya "güçlü" denmesi ortalama %0,05, en kötü %1,8; düzelenlerin 14 günlük logda 96 saat sonra %69'u bulunuyor |
| Log bir dağıtımı içeriyor | [`surum-gecisi.mjs`](../scripts/arastirma/surum-gecisi.mjs): 7 durum, durum başına 50 log | Yeni hataların en az %99,9'u, kaybolanların en az %99,5'i doğru listede |
| Biçimi bilinmeyen log | [`bicim-onerisi.mjs`](../scripts/arastirma/bicim-onerisi.mjs): 122 satır biçimi, log olmayan 24 tür dosya | Sonradan hazırlanan ve `--desen` ile anlatılabilen 170 logun 126'sına doğru, 10'una seviyesiz öneri; 32'sinde susar, 2'sinde gün ile ay karışır |
| Henüz görülmemiş hatalar | [`kapsam.mjs`](../scripts/arastirma/kapsam.mjs): 17 uygulama, durum başına 200 log çifti | 15 durumda üst sınır logların en az %97,5'inde tutar; toplu kesintide ve değişen sıklıkta %86 |

## 1, 10 ve 100 GB

**[Ölçüm]** Bütün değişiklikler birlikte: taban `eb8fe50` (programdan önce), ölçülen `84631a3` (PR 49–58). GitHub Actions, 4 vCPU, yapay loglar; aynı makine, aynı
tohum, aynı derleme ayarları; üreteç ile program aynı makinede çalışır. Ortanca [en az–en çok]:

| Log | Tekrar | Süre (sn) | İşlemci süresi (sn) | Tepe bellek (MB) | İşlemci |
|---|---:|---|---|---|---|
| Olağan 1 GB, akış | 3 | 7,18 [7,18–7,19] → **3,78** [3,43–3,87] (−%47,4) | 5,64 → 6,32 (+%12,1) | 19,9 → 45,8 | Xeon 6975P-C |
| Olağan 1 GB, disk | 3 | 5,22 [5,22–5,23] → **1,97** [1,97–1,98] (−%62,3) | 5,22 → 7,68 (+%47,1) | 19,9 → 45,3 | Xeon 6975P-C |
| Sel 1 GB, akış | 3 | 8,45 [8,37–8,45] → **3,59** [3,55–3,60] (−%57,5) | 6,94 → 8,99 (+%29,4) | 407 → 440 | Xeon 6975P-C |
| Olağan 10 GB, akış | 3 | 109,5 [109,0–109,7] → **51,6** [51,5–51,7] (−%52,9) | 88,1 → 94,1 (+%6,8) | 79,2 → 106 | EPYC 9V74 |
| Sel 10 GB, akış | 3 | 121,9 [121,1–122,1] → **48,4** [48,3–48,4] (−%60,3) | 101,8 → 125,7 (+%23,5) | 470 → 495 | EPYC 9V74 |
| Olağan 100 GB, akış | 2 | 1.154 [1.144–1.164] → **544** [543–545] (−%52,9) | 934 → 1.058 (+%13,3) | 79,1 → 107 | EPYC 7763 |

- 100 GB 9 dakikada okundu; önceki sürüm aynı makinede 19 dakika sürdü. Daha hızlı bir işlemcide çok çekirdekli okumanın ilk sürümü 805 yerine 390 saniye sürmüştü.
- Aynı tür işlemcide bile iki 10 GB koşusunun tabanı %12 ayrıştı (97,4 ve 109,5 sn). Bir satırın süresi yalnızca kendi tabanıyla karşılaştırılır.
- Süreyi kısaltan çok çekirdekli okumadır (F). Öteki değişikliklerin etkisi [tek tek ölçüldü](#bütün-algoritmalar-tek-bakışta); bu tablodan ayrılamaz.
- Bellek logun boyuyla büyümüyor: olağan logda 10 GB'ta 106, 100 GB'ta 107 MB.

Görevler ve eski ölçümler: [benchmark raporu](BENCHMARK-RAPORU.md#1-10-ve-100-gb).

## Kanıtlanamayanlar

1. Kümelemenin doğru ya da en iyi olduğu. "Aynı hata" insan yargısıdır; [etiketli loglarda](accuracy-lab.md) ölçülür.
2. Bir kez görülen her nadir hatanın gösterileceği: [olanaksız](#nadir-hata-için-ne-söylenebilir).
3. Gerçek bellek kullanımının üst sınırı. Ayırıcı, küçük nesne payları ve rapor kurulması modelde yaklaşıktır.
4. Kayıtları bağımsız gelmeyen kalıplarda ani artış ve karşılaştırma için yanlış alarm oranı.
5. Karşılaştırmanın artan ve azalanlarında, dalga ve trafik düzeltmesinden sonra %5 yanlış payı.
6. İkinci turun sonucunun, özetlenmiş bir parçada, özgün sıradakiyle aynı olduğu (yeterli koşul yukarıda).
7. Paralel okumanın **kodunda** kilitlenme olmadığı. [Modelinde](#f-çok-çekirdekli-okuma) yoktur; veri yarışını Rust derlerken önler.
8. `yer_dagit`in en çok önemli hatayı gösterdiği: çok boyutlu sırt çantasında açgözlü seçim en iyi olmayabilir.
9. Eşiklerin (2 kat, %5, 3,5, 0,7…) gerçek loglar için doğru olduğu. Yapay loglarla seçildiler.
10. Kümeler hâlinde gelen ya da günün saatlerine göre sıklaşan hatalarda `--duzenli`'nin yanlış alarm oranı.
11. Kapsamın üst sınırı: türler bağımsız değilse ya da sonraki log bu loga benzemiyorsa aşılabilir.
12. Karşılaştırmanın "güçlü" kanıtı, olaylar bir zaman diliminden uzun sürüyorsa; ve bir değişimin nedeninin dağıtım olduğu.
13. Düzeltildi denen bir hatanın güçlü kanıtı da aynı durumda; ve susmasının nedeninin düzeltme olduğu.
14. Önerilen biçimin logun bütününe uyduğu (yalnızca başı ve sonu denenir); günü 12'yi geçmeyen bir logda günle ayın sırası.

## Bulunan kusurlar

Bu rapor yazılırken iddialar kodla karşılaştırıldı. İlk ikisi düzeltildi, düzeltmeleri `main`'dedir.

### 1. İç içe zamanlarda sütunlar büyümeyi sürdürüyordu

**Düzeltildi** ([PR 61](https://github.com/Veysel440/veylog/pull/61)): bir alt grup önceki bir dilime dönünce o dilimin özeti (alt grup, dilim) çiftiyle bulunur. Aynı 6.400.000 kayıtlık denemede
en çok 43.281 öğe tutulur (sıralı zamanlarda 42.477), bir dakikalık `--ani-artis` dilimleriyle 143.789 (sıralı 90.141: iki kaynağın dolu dakikaları ayrıdır).
Büyük bir logla bulutta denenmedi. Aşağısı `fda5193`'ün durumudur.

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
Bir dakikalık `--ani-artis` dilimleriyle de aynı oldu: 6.400.000 kayıtta sıralı zamanlarda 79.478, iç içe zamanlarda 6.400.000 öğe.

### 2. Bütçe sınırı yazıldığı kadar kesin değildi

**Düzeltildi** ([PR 60](https://github.com/Veysel440/veylog/pull/60)): bilinen bir mesajın açacağı yeni kümenin payı da sorulur. Aşağısı `fda5193`'ün durumudur.

`butce.rs`, `sigar` denmeden bir şey saklanmadığını söyler. Kodda üç yer buna uymaz: saklanmış bir mesaj yeniden kümelenip yeni bir küme açınca
(`Depo::kumele`) payı sorulmadan harcanır; istisna kökü sorulandan 100 bayt çok harcar; yöntem haritasının büyümesi önceden bilinmez. Kani belgesindeki
"yalnızca o tek harcama kadar aşabilir" cümlesi de ilk durumda birikebileceği için fazla kesindir. Önceki bir incelemede, bütçesi dolu
bir depoda 40.000 tekrar 39.842 yeni satır açtı ve hesabı 9 MB büyüttü. 500.000 baytlık bir sınırda 562.500 yerine 620.360 bayt harcandı.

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
| Biçim önerisi | Biçimi veriden çıkarma ([[Fisher]](#kaynaklar)), hazır zaman yazımlarını deneme ([[Elastic]](#kaynaklar)) | Günle ayın sırasını önce takvimden, sonra dosyanın son yazılma zamanından bulmak; aynı yerdeki okunamayan zamanları karşı kanıt saymak; öneriyi programın kendi ayrıştırıcısıyla denemek | Aynı loglarda o araçlarla karşılaştırma, gerçek uygulamaların logları |
| Kapsam | Good–Turing ([[Good]](#kaynaklar), [[Robbins]](#kaynaklar)) | Kayıt yerine, logun uzunluğuna oranla ayrılan olayları saymak | Gerçek uygulamaların ardışık logları |
| Karşılaştırmanın kanıtı | Bilinmeyen sıklığın en kötüsüyle kesin sınama ([[Barnard]](#kaynaklar)), Benjamini–Hochberg | Kayıtları değil dolu dilimleri saymak; *görülmüş olma* koşulu; eşit trafiğin en kötü durum olması | Bir dilimden uzun olaylar için sınır, gerçek dağıtımların logları |
| Düzenli hatalar | Tarama istatistiği, Chernoff, Bonferroni, dönem arama ([[Ma–Hellerstein]](#kaynaklar), [[GMPDA]](#kaynaklar)) | Kayıtların değil çalışmaların evresine bakmak; bir sitenin açılışını bir işin başlamasından ayırmak; birleşmiş çalışmaların arası için sıklıktan bağımsız sınır | Aynı veri kümesinde o yöntemlerle karşılaştırma, etiketli gerçek loglar |

Denenmeye değer sonraki adımlar: ani artış eşikleri için bağımlı kayıtlarda blok yeniden örnekleme;
`yer_dagit` için küçük örneklerde en iyi çözümle karşılaştırma.

## Yinelemek için

```sh
cargo test                                             # birim, özellik ve karşılaştırma testleri
cargo test --test reading_model                        # okumanın bütün zamanlamaları
gh workflow run kani.yml                               # Kani, GitHub Actions'ta
node scripts/bulut/bulut.mjs yeni dogruluk HEAD main   # 61 sel senaryosu, GitHub Actions'ta
node scripts/bulut/bulut.mjs yeni hacim-10 HEAD main   # 10 GB, GitHub Actions'ta
node scripts/arastirma/duzenli.mjs bul 100 7           # düzenli hatalar: 22 düzenli durum
node scripts/arastirma/duzenli.mjs alarm 400 7         # 17 düzensiz durum
node scripts/arastirma/duzenli.mjs program target/release/veylog 400  # programla karşılaştırma
node scripts/arastirma/kapsam.mjs 200 son              # henüz görülmemiş hatalar: 17 uygulama
node scripts/arastirma/kanit.mjs ayni 100 son          # karşılaştırmanın kanıtı: hiçbir şey değişmeyen 26 durum
node scripts/arastirma/kanit.mjs degisen 100 son       # 40 kalıp gerçekten yeni ya da kaybolmuş
node scripts/arastirma/kanit.mjs program target/release/veylog 20 son  # programla karşılaştırma
node scripts/arastirma/surum-gecisi.mjs target/release/veylog 50 son   # dağıtımı kendi bulan karşılaştırma: 7 durum
node scripts/arastirma/duzeltildi-kaniti.mjs target/release/veylog 10 son  # düzeltildi denen hatalar: 13 durum
node scripts/arastirma/bicim-onerisi.mjs target/release/veylog ilk 6       # biçim önerisi: kurallar yazılırken bakılan 34 biçim
node scripts/arastirma/bicim-onerisi.mjs target/release/veylog ikinci 5 101  # 48 biçim
node scripts/arastirma/bicim-onerisi.mjs target/release/veylog son 5 201   # sonradan hazırlanan 40 biçim
```

Bulut komutları ilk sürümü ikincisiyle karşılaştırır; ikisi de GitHub'a gönderilmiş olmalıdır ([ayrıntı](CLOUD-TEST-MIMARISI.md)). Ani artışların, karşılaştırma
listelerinin (PR 56) ve ölçeklenmenin ölçüm betikleri depoda değildir.

## Kaynaklar

Varlıkları ve künyeleri 30 Aralık 2026 – 1 Ocak 2027'de internette denetlendi; çoğunun yalnızca özeti okundu.

- **Agarwal** ve ark. (2012), [Mergeable summaries](https://cse.hkust.edu.hk/~yike/pods12-mergeable.pdf), PODS.
- **Alon–Matias–Szegedy** (1999), [The space complexity of approximating the frequency moments](https://web.math.princeton.edu/~nalon/PDFS/amsz4.pdf), JCSS 58, 137–147. Önermeler metinden okundu.
- **Barnard** (1945), [A new test for 2×2 tables](https://doi.org/10.1038/156177a0), Nature 156, 177. Yalnızca künyesi denetlendi.
- **Benjamini–Hochberg** (1995), Controlling the false discovery rate, JRSS-B 57, 289–300.
- **Benjamini–Yekutieli** (2001), [The control of the false discovery rate in multiple testing under dependency](https://projecteuclid.org/journals/annals-of-statistics/volume-29/issue-4/The-control-of-the-false-discovery-rate-in-multiple-testing/10.1214/aos/1013699998.pdf), Annals of Statistics 29(4).
- **Chernoff** (1952), [A measure of asymptotic efficiency for tests of a hypothesis based on the sum of observations](https://doi.org/10.1214/aoms/1177729330), Annals of Mathematical Statistics 23(4), 493–507.
- **Drain**: He, Zhu, Zheng, Lyu (2017), [Drain: An online log parsing approach with fixed depth tree](https://pinjiahe.github.io/files/pdf/research/ICWS17.pdf), ICWS.
- **Elastic**, [Find the structure of a text file](https://www.elastic.co/docs/api/doc/elasticsearch/operation/operation-text-structure-find-structure): zamanın biçimi hazır bir listeden seçilir, varsayılan olarak ilk 1.000 satıra bakılır.
- **Ertl** (2017), [New cardinality estimation algorithms for HyperLogLog sketches](https://arxiv.org/abs/1702.01284).
- **Fisher** ve ark. (2008), [From dirt to shovels: fully automatic tool generation from ad hoc data](https://doi.org/10.1145/1328438.1328488), POPL, 421–434.
- **Flajolet** ve ark. (2007), [HyperLogLog](https://dmtcs.episciences.org/3545/pdf), DMTCS.
- **GMPDA** (2022), [arXiv 2201.07896](https://arxiv.org/abs/2201.07896): gürültülü olay dizilerinde birden çok dönem.
- **Good** (1953), [The population frequencies of species and the estimation of population parameters](https://gwern.net/doc/statistics/order/capture/1953-good.pdf), Biometrika 40, 237–264.
- **Gray** ve ark., [Data Cube](https://arxiv.org/abs/cs/0701155).
- **Graham** (1966), [Bounds for certain multiprocessing anomalies](https://ia801900.us.archive.org/27/items/bstj45-9-1563/bstj45-9-1563_text.pdf), Bell System Technical Journal 45(9).
- **Hong** (2013), [On computing the distribution function for the Poisson binomial distribution](https://ideas.repec.org/a/eee/csdana/v59y2013icp41-51.html), CSDA 59.
- **Kani** (2026), [Kani: A model checker for Rust](https://arxiv.org/abs/2607.01504).
- **Karlin** (1967), Central limit theorems for certain infinite urn schemes, J. Math. Mech. 17. Modeli ve künyesi [Chebunin–Kovalevskii'den](https://arxiv.org/abs/1606.08044) (2016).
- **Karp–Flatt** (1990), [Measuring parallel processor performance](https://doi.org/10.1145/78607.78614), CACM 33(5). Temeli: **Amdahl** (1967), [Validity of the single processor approach](https://doi.org/10.1145/1465482.1465560), AFIPS.
- **Kirsch** ve ark., [An efficient rigorous approach for identifying statistically significant frequent itemsets](https://arxiv.org/pdf/1002.1104) (ilk biçimi PODS 2009).
- **Krishnamoorthy–Thomson** (2004), [A more powerful test for comparing two Poisson means](https://userweb.ucs.louisiana.edu/~kxk4695/JSPI-04.pdf), JSPI 119. Buradaki koşullu testi (Przyborowski ve Wilenski, 1940) da anlatır; kendi önerdikleri test daha güçlüdür ama kesin değildir.
- **Ma–Hellerstein** (2001), [Mining partially periodic event patterns with unknown periods](https://research.ibm.com/publications/mining-partially-periodic-event-patterns-with-unknown-periods), ICDE, 205–214. Yöntem aynı yazarların [patentinden](https://patents.google.com/patent/US6996551) okundu.
- **Naus** (1965), The distribution of the size of the maximum cluster of points on a line, JASA 60, 532–538. Künyesi [tarama istatistikleri kitabından](https://www.doi.org/10.1007/978-0-8176-4749-0_1).
- **NIST**, [Detection of outliers](https://itl.nist.gov/div898/handbook/eda/section3/eda35h.htm): 0,6745 ve 3,5 (Iglewicz ve Hoaglin, 1993).
- **Pledger–Proschan** (1971), Comparisons of order statistics and of spacings from heterogeneous distributions, *Optimizing Methods in Statistics* içinde, Academic Press, 89–113. Sonucu [Kochar'ın derlemesinden](https://web.pdx.edu/~kochar/Papers/d_papers/baha/baha_kochar.pdf) okundu.
- **Radunović–Le Boudec** (2007), [A unified framework for max-min and min-max fairness](https://infoscience.epfl.ch/record/90817/files/mmf-ton.pdf?version=1), IEEE/ACM ToN 15(5).
- **Robbins** (1968), Estimating the total probability of the unobserved outcomes of an experiment, Annals of Mathematical Statistics 39, 256–257. Künyesi [scikit-bio belgesinden](https://scikit.bio/docs/dev/generated/skbio.diversity.alpha.robbins.html).
- **Shannon** (1948), [A mathematical theory of communication](https://ia803209.us.archive.org/27/items/bstj27-3-379/bstj27-3-379_text.pdf), Bell System Technical Journal 27, 379–423 ve 623–656.
- **Siffer** ve ark. (2017), [Anomaly detection in streams with extreme value theory](https://doi.org/10.1145/3097983.3098144), KDD.
- **Vlachos–Yu–Castelli** (2005), [On periodicity detection and structural periodic similarity](https://doi.org/10.1137/1.9781611972757.40), SDM: özilinti, eşiği karıştırılmış dizilerden.
- **Wang–Ramdas** (2023), [The extended Ville's inequality](https://arxiv.org/abs/2304.01163).
- **Wedderburn** (1974), [Quasi-likelihood functions, generalized linear models, and the Gauss–Newton method](https://doi.org/10.1093/biomet/61.3.439), Biometrika 61(3).
- **Wesley–Setlur–Cory** (2018), [Does anybody really know what time it is?](https://tableau.com/sites/default/files/2023-01/TR-2018-01.pdf), Tableau TR 2018-01: elle yazılan tarih biçimlerinin %15'inde yazım hatası; belirsiz gün ve ay, bölge ayarıyla seçilir.
- **Zhu–Shasha** (2003), [Efficient elastic burst detection in data streams](https://cs.nyu.edu/~shasha/papers/burst.pdf), KDD.
