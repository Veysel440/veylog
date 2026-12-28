# Tasarım: aynı seviyedeki selde kaybolan nadir hatalar

Durum: **uygulandı** (`src/drain/outliers.rs`, `Depo::ayrilanlar`). Ölçümler main'in `d3988c9` sürümü ile,
aksi yazılmadıkça geçici bir kopyadaki prototip arasında, 28 Aralık 2026'da yerel bilgisayarda (Windows 11)
yapıldı. Loglar yapaydır. Uygulamanın tasarımdan farkları ve kendi ölçümleri: [Uygulanan](#uygulanan).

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
