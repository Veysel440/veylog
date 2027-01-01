# Araştırma: sürüm farkı, önem puanı, log kalitesi

31 Aralık 2026. Üç olası özellik, Rust'ta yazılmadan önce küçük prototiplerle denendi. Programda hiçbir şey değişmedi.

**İçindekiler:** [Karar](#karar) · [Nasıl denendi](#nasıl-denendi) · [1. Sürüm farkı](#1-sürüm-farkı) ·
[2. Önem puanı](#2-önem-puanı) · [3. Log kalitesi](#3-log-kalitesi) · [Kanıtlanamayanlar](#kanıtlanamayanlar) ·
[Yinelemek için](#yinelemek-için) · [Kaynaklar](#kaynaklar)

## Karar

| | Öneri | Neden | En önemli sınırı |
|---|---|---|---|
| 1. Sürüm farkı | **Yap**, adım adım | Eski ve yeni sürüm bir süre birlikte çalıştıysa, sürüme bağlı değişimi aynı anda başlayan bir dış kesintiden ayırıyor (log başına en çok 0,1 yanlış satır) | Bir anda geçişte bunu hiçbir yöntem yapamaz; sürüm logda yazmalı |
| 2. Önem puanı | **Yapma** | "Önemli"nin yedi tanımında her birinin en iyisi başka; hiçbir puan hepsinde iyi değil | Karar yapay veriye dayanıyor; gerçek öncelik kararları bulunursa yeniden bakılmalı |
| 3. Log kalitesi | **Yap**, tek not vermeden | Kesintiyi trafiğe göre buluyor; "daha kaç yeni hata gelir?" sorusuna kümeli loglarda da yaklaşık 1 puan hatayla yanıt veriyor | Az kayıtlı ve kümeli loglarda kısa kesintilerin çoğunu kaçırıyor |

Önce 3'ün, sonra 1'in yapılmasını öneririm: 3 her loga uyar, 1 yalnızca sürümü yazan loglara.

## Nasıl denendi

- Prototipler JavaScript'tir, veriler tohumlu ve yapaydır, doğru cevap bilinir. Gerçek log kullanılmadı.
- Kurallar ve sabitler `ayar` tohumlarında seçildi. Buradaki sayılar ayrı `son` tohumlarındandır. İki kümenin üreticisi
  aynıdır: bu, rastlantıya uydurmayı önler, **gerçek loglara uyduğunu göstermez**.
- Bir istisna: kapsam bölümünün ilk son sınaması bir kusur gösterdi (gün boyu sık yazan tür tek olay sayılıyordu).
  Düzeltmeden sonra o bölüm hiç bakılmamış yeni tohumlarla yinelendi.
- "Bugünkü" yöntemler, programın kurallarının prototipte yeniden yazılmış yaklaşık halidir. Rust programı derlenip
  karşılaştırılmadı.

Etiketler [matematik raporundakilerle](ALGORITMA-MATEMATIK-RAPORU.md#kanıt-türleri) aynıdır: **[İspat]**, **[İstatistik]**,
**[Ölçüm]**. Ölçülmemiş beklentiler **[Tahmin]** diye yazılır.

## 1. Sürüm farkı

### Sorun

`--karsilastir` logu bir anda ikiye böler. Dört eksiği var:

- Kullanıcının dağıtım anını bilmesi gerekir.
- Dağıtım yayılarak yapılırsa o an yoktur: iki sürüm saatlerce birlikte çalışır.
- Dağıtımla aynı saatte başlayan bir dış kesinti, sürümün hatası gibi listelenir.
- "Yeni" ve "kaybolan" sınanmaz: haftada bir görülen hata, yalnızca rastlantıyla bir yarıda kalabilir. Tek kayıtlık yeni
  hatayı göstermek doğru bir seçimdir, ama rapor onun ne kadar zayıf bir kanıt olduğunu söylemez. "Azalan" listesi de yoktur.

**Sürüm nereden bilinir?** Dağıtım araçlarının klasörü (`releases/20261024090000/`) yığın izinde yazar;
[metin.rs](../src/metin.rs) onu bugün tanıyıp atıyor. Uygulama sürümü bağlama yazıyorsa o da olur.

### Seçenekler

| Yöntem | Kaynak | Değerlendirme |
|---|---|---|
| Kalıp kümelerinin farkı | Bilinen, en basit | Sınama yok |
| Bir anda bölüp sınama | Bugünkü yöntem | Aynı anda olan başka bir şeyi ayıramaz |
| Dağıtımla hatayı zaman ve yer üzerinden ilişkilendirme | [Gandalf](#kaynaklar) | Birçok sunucu ve dağıtımın sinyalini ister |
| Yeni sürümü aynı anda çalışan eskisiyle karşılaştırma | [Google CAS](#kaynaklar), [Netflix](#kaynaklar) | Doğru fikir; canlı ölçüm ister, burada elde yalnızca log var |
| Katmanlara ayırarak sınama | [Mantel–Haenszel](#kaynaklar) | Zamanla değişen sıklığı hesaptan çıkarır |

### Model

**Uyarlanmış** bir yöntem: katmanlı karşılaştırma, logdaki sürüm izine uygulanır. Log 10 dakikalık dilimlere bölünür. Dilim
*t*'de kalıbın sürümü yazan *m_t* kaydı var, *x_t* tanesi yeni sürümden. *p_t*, yeni sürümün o dilimdeki payıdır: sürümü yazan
INFO kayıtlarından, onlar yoksa öteki hatalardan ölçülür.

```text
sürüm fark etmiyorsa   x_t ~ Binom(m_t, p_t)
n = Σ m_t    k = Σ x_t    p̄ = Σ m_t·p_t / n
p değeri = P(Binom(n, p̄) ≥ k)          azalan için öteki kuyruk; k = 1 ise n·p̄
```

Sayılar, bugünkü karşılaştırmadaki gibi kalıbın dalgasına bölünür; eşik Benjamini–Hochberg iledir. Sonuç dört bölümdür:

1. **Sürüme bağlı:** iki sürüm birlikte çalışırken aralarında en az 2 kat fark var ve sınamayı geçiyor.
2. **Değişti, nedeni belirsiz:** önce ve sonra farklı, ama örtüşme yok ya da yetersiz.
3. **Bir yarıda yok, kanıt zayıf:** yeni ya da kaybolan görünüyor, rastlantı da olabilir.
4. **İki sürümde birlikte:** değişti, ama örtüşmede sürümler arasında 2 kat fark olmadığı görülüyor. Sürüme yazılmaz.

### Neden doğru?

**[İspat]** Bir kalıbın kayıtları bağımsız gelsin, sürüm bu kalıbı etkilemesin ve *p_t* doğru bilinsin. Kalıbın sıklığı zamanla
**nasıl değişirse değişsin**, 0,25'in altındaki bir p değeri
gerçek olasılıktan küçük değildir.

*m_t* verilince sıklık koşuldan düşer; *x_t*, *p_t* paylı bağımsız bir binomdur. Toplamları, ortalaması *n·p̄* olan bağımsız ama
eş olmayan denemelerin sayısıdır. Hoeffding'in 1956 teoremine göre *k* ≥ *n·p̄* + 1 için bu toplamın kuyruğu Binom(*n*, *p̄*)
kuyruğunu geçmez. *k* = 1 için birleşim
sınırı P ≤ *n·p̄* yeter. Kalan durumda *k* ≥ 2 ve *k* < *n·p̄* + 1'dir: orada binom kuyruğu 1/4'ü aşar
([Greenberg ve Mohri](#kaynaklar)), satır zaten seçilmez. ∎

**[İspat]** Bir anda geçişte sürümün etkisi ile aynı anda başlayan bir dış olay **ayrılamaz**: "yeni sürüm hatayı 4 katına
çıkardı" ile "ödeme servisi o anda bozuldu" aynı olasılıkla aynı logu üretir. Yalnızca loga bakan her yöntem ikisine aynı
yanıtı verir. ∎

**[Ölçüm]** 51.626 rastgele kuyruğun hiçbiri sınırı aşmadı. Sürümün etkilemediği, sıklığı oynayan 20.000 denemede p < 0,01 oranı
%0,23; dilimlere ayrılmazsa %86,4.

**[İstatistik]** Gerçekte *p_t* ölçülür, kayıtlar kümelenir ve sayılar dalgaya bölünür: bütünün güvencesi yaklaşıktır.

### Ölçüm

Bir gün, 160 hata kalıbı, senaryo başına 60 log; 8 yeni, 8 kaybolan, 10 artan, 10 azalan. Hücreler: bulunan değişim / log başına
yanlış satır. Bugünkü yöntemde azalan listesi olmadığından en çok %72 bulabilir.

| Senaryo | Küme farkı, 2 kat | Bugünkü | Önerilen: sürüme bağlı | Belirsizlerle birlikte |
|---|---:|---:|---:|---:|
| Bir anda geçiş | %99 / 35,8 | %72 / 15,1 | %0 / 0,0 | %93 / 0,1 |
| 2 saatte yayılma | %99 / 36,0 | %52 / 15,3 | %1 / 0,0 | %93 / 0,2 |
| 6 saat %10 kanarya | %79 / 34,8 | %48 / 14,8 | %15 / 0,0 | %89 / 0,1 |
| 6 saat yarı yarıya | %94 / 34,9 | %50 / 14,2 | %37 / 0,1 | %90 / 0,3 |
| … gündüz trafiği | %52 / 93,9 | %48 / 24,3 | %56 / 0,1 | %82 / 0,1 |
| … aynı anda dış kesinti | %94 / 56,3 | %50 / 36,0 | **%36 / 0,0** | %89 / 12,0 |
| Bir anda geçiş, aynı anda dış kesinti | %99 / 56,1 | %72 / 36,8 | %0 / 0,0 | %95 / **23,0** |
| Yarı yarıya, beşerli kümeler | %86 / 51,6 | %46 / 32,9 | %4 / 0,0 | %48 / 0,1 |
| … sürüm kayıtların %10'unda | %94 / 35,2 | %50 / 15,2 | %2 / 0,0 | %90 / 0,1 |
| … hiçbir şey değişmedi | — / 46,1 | — / 18,9 | — / 0,0 | — / 0,1 |
| 13 saatte yayılma, sonunda 4 saatlik kesinti | %69 / 47,8 | %48 / 25,0 | %14 / 0,0 | %56 / 0,2 |

"Yanlış" satırların çoğu, rastlantıyla bir yarıda kalmış seyrek kalıplardır. Önerilen yöntem onları silmez, "kanıt zayıf"
bölümüne koyar: hiçbir şey değişmediğinde log başına 22 satır. Yarar iki yerden gelir: çoğu, zayıf kanıtı ayırmaktan (yeni veri
istemez); kalanı, örtüşmeden.

### Başarısız olduğu yerler

- **Kısa ya da olmayan örtüşme:** "sürüme bağlı" bölümü boş kalır.
- **Yeni sürüm bütün hataları artırırsa:** pay öteki hatalardan ölçüldüğünde fark görünmez. İlk denemede bu durumda log başına 15
  gerçek değişim "iki sürümde birlikte" diye elendi. Şimdi hataların geneli 1,5 kattan çok değiştiyse örtüşme kullanılmaz,
  değişimler "belirsiz" olur (%61 / 0,0). Sürümü INFO kayıtları da yazıyorsa yeniden ölçülebilir (%14'ü sürüme bağlanır).
- **Sürümler farklı iş yapıyorsa** (yenisi yalnızca kuyrukta çalışıyorsa) *p_t* her kalıp için aynı değildir; sonuç yanlış olur.
- **Geri alma:** eski sürüm yeniden başlarsa denenmedi.

**Karmaşıklık.** Sayma O(kayıt). Sınama, dolu (kalıp, dilim, sürüm) hücreleri *h* ve kalıp sayısı *s* için O(*h* + *s* log *s* +
binom terimleri). Bellek O(*h*), en çok kalıp × dilim × 2.

### Yapılırsa

1. **Kanıt etiketi.** Yeni ve kaybolan satırlara "kanıt güçlü / zayıf". p değeri JSON'da zaten var; yalnızca çoklu sınama eşiği ve
   metin eklenir ([karsilastirma.rs](../src/karsilastirma.rs)). Hiçbir satır gizlenmez. Azalan listesi aynı sınamanın öteki kuyruğudur.
2. **Sürümü bulma.** `dagitim_koku` klasörün adını da verir; `--karsilastir surum` geçiş aralığını kendisi bulur.
3. **Örtüşme.** Yalnızca `--karsilastir surum` ile, alt grup başına (dilim, sürüm) sayıları. Kuyruk için
   `stats::binomial_upper_tail` ve *k* = 1 kuralı yeter. Kendi bellek sınırı olmalı.

Her adım ayrı PR. 3'ten önce, sıfır kesintili dağıtım yapan gerçek bir Laravel uygulamasının yığın izlerinde sürüm klasörünün ne
sıklıkta yazdığına bakılmalı; bu ölçülmedi.

## 2. Önem puanı

### Sorun

Tablo önce seviyeye, sonra adede göre dizilir. Seviyeler özensizse ya da tek kullanıcı döngüye girdiyse üst sıradaki en zararlı
hata olmayabilir. `--siralama kullanici` bunun bir bölümünü çözer, ama kullanıcı yazmayan (kuyruk, cron) hataları sona atar.

### Seçenekler

| Yöntem | Kaynak | Etiket |
|---|---|---|
| Seviye, sonra adet | Bugünkü | Bilinen |
| Yalnızca adet | En basit; [WER](#kaynaklar) da kümelerin büyüklüğünü kullanır | Bilinen |
| Sıklık ve kullanıcılara dağılım (entropi) | [Khomh ve ark.](#kaynaklar) | Uyarlanmış: dağılım bilinmediği için entropinin üst sınırı ln(kişi) kullanıldı, yayının yinelenmesi değildir |
| Geçmiş sürümlerden öğrenme | [Kim ve ark.](#kaynaklar) | Denenmedi: etiketli geçmiş ister |
| Sıraların birleştirilmesi (RRF) | [Cormack ve ark.](#kaynaklar) | Uyarlanmış |
| Pareto katmanları (skyline) | [Börzsönyi ve ark.](#kaynaklar) | Uyarlanmış |
| Ağırlıklı puan, eksik kullanıcıyı kestirerek | Bilinen parçalar | Karma |

### Model ve kanıtlar

Hata *h*'nin ölçütleri: seviye, ln(adet), ln(kişi), yeni mi. Puan bunların artan bir işlevidir.

**[İspat]** Bir hata her ölçütte ötekinden kötü değil, en az birinde iyiyse artan her puan onu öne koyar. Bu yüzden, tercih ne
olursa olsun en yüksek puanlı hata ilk Pareto katmanındadır. ∎

**[İspat]** Her tercihe uyan tek sıra yoktur. A: 1 kişi, 1.000 kayıt; B: 100 kişi, 100 kayıt; geri kalanı aynı. Kişiye bakan B'yi,
kayda bakan A'yı öne koyar; tek bir sıra ikisini birden sağlayamaz. ∎

Hangi tercihin "doğru" olduğu ne kanıtlanabilir ne de logdan ölçülebilir: kullanıcının kararıdır.

### Ölçüm

80 hatalık 1.800 yapay log (6 senaryo × 300). İlk 10 satırın topladığı zararın olabilecek en çoğa oranı, zararın yedi tanımıyla. Ağırlıklar
yalnızca ayar loglarında ve ilk üç tanımla seçildi.

| Yöntem | Etkilenen kişi | Başarısız işlem | Önce yeni | Yarınki zarar | İşi durduran | Adet | Önce seviye | En kötüsü |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Seviye, adet (bugünkü) | %43 | %44 | %40 | %41 | %52 | %28 | **%78** | %28 |
| `--siralama kullanici` | %69 | %24 | %64 | %65 | %47 | %21 | %32 | %21 |
| Adet | %58 | **%92** | %54 | %54 | %34 | **%100** | %29 | %29 |
| Adet × entropi sınırı | **%81** | %51 | %75 | **%75** | %46 | %52 | %25 | %25 |
| Sıra toplamı (RRF) | %78 | %62 | **%80** | %72 | **%60** | %53 | %46 | **%46** |
| Pareto katmanı | %59 | %81 | %70 | %55 | %45 | %81 | %48 | %45 |
| Ağırlıklı puan | %78 | %78 | %77 | %73 | %50 | %78 | %38 | %38 |

- Yedi tanım, logların %99'unda ilk sıraya aynı hatayı koymuyor.
- Seviyeler kusursuzsa bugünkü sıra ortalamada en iyisi (%79; RRF %78). Özensizse %37'ye iner (ağırlıklı puan %65).
- Pareto katmanı ortalama 6 hatadır, ama kanıt yalnızca **görülen** ölçütler içindir. Zararı görünmeyen bir özellik belirliyorsa
  en zararlı hata katmanın dışında kalır: "etkilenen kişi" tanımında onu logların %53'ünde içeriyor; aynı sayıda satırla
  ağırlıklı puan %76.

### Neden yapılmamalı?

Zararın tanımlarını da, seviyelerin ne kadar yanlış olduğunu da **ben seçtim**. Başka bir karışım başka bir kazanan verir: bu
ölçüm bir puanın iyi olduğunu gösteremez, yalnızca kazananın tercihe bağlı olduğunu gösterir. Kullanıcı "87 puan"ın nereden geldiğini de
göremez; "CRITICAL, 90 kullanıcı, yeni" açıktır. Bugünkü dört sıralama, bilinen hatalar ve ani artışlar bu tercihleri ayrı ayrı sunuyor.

**Başarısız olduğu yerler:** döngüye giren kullanıcılar (adet %35'e iner), kullanıcı yazmayan loglar, özensiz seviyeler.
**Karmaşıklık:** puanlar O(*s* log *s*), prototipteki Pareto katmanları en kötü O(*s*³); bellek O(*s*).

### Fikir değişirse

Gerçek kullanıcılar en az 10 logda "önce şunları düzelttim" sırasını verirse aynı betik o sırayla çalıştırılabilir. O zaman ilk aday
RRF'dir: ağırlık istemez, en kötü durumu en iyi olandır. Yeni bir seçenek (`--siralama etki`) olur, varsayılan değişmez.
Uygulaması [rapor.rs](../src/rapor.rs) içinde tek bir sıralama anahtarıdır.

## 3. Log kalitesi

### Sorun

Rapor eldeki logu özetler ama ne kadar eksik olduğunu söylemez: "03.10–04.40 arası neden boş?", "bütün hata türlerini gördüm mü?",
"trafik neden hesaba katılmadı?". Bugün yetim satırlar, dilimsiz kayıtlar ve tanınmayan seviyeler ayrı uyarılardır.

Yayınlar log yazan kodun sık sık sonradan düzeltildiğini ([Yuan ve ark.](#kaynaklar)) ve yinelenen kötü kalıpları olduğunu
([Chen ve Jiang](#kaynaklar)) gösterir; ama kaynak koda bakarlar. Burada yalnızca log var.

### 3a. Kesinti

**Uyarlanmış** yöntem. Bir sessizlik *G*, önündeki 30 ve ardındaki 30 aralıkla ayrı ayrı karşılaştırılır. *S* o aralıkların
toplamı, *x* = *G*/*S*, *m* = 30:

```text
p = (1 + x)^(−m)        iki yanda da p < 0,01 / (aralık sayısı) olmalı
```

10 saniyeyi geçmeyen aralıklar sayılmaz (bir isteğin kayıtları). Kalan dalga için *m*, aralıkların değişim katsayısının karesine
bölünür. Başka bir günün aynı saatinde de varsa uygulamanın düzenidir, yazılmaz. Bir dakikadan kısası hiç yazılmaz.

**[İspat]** Aralıklar bağımsız ve aynı üstel dağılımdansa P(*G* ≥ *xS*) = E[e^(−*xS*/μ)] = (1 + *x*)^(−*m*): ortalama μ
sadeleşir, sıklığı bilmek gerekmez. 10 saniyeden uzun aralıklar, belleksizlikten, 10 sn + üsteldir. Hem *G* hem *S* büyür; p < 0,01
için *xm* > 1 olduğundan gerçek olasılık yalnızca küçülür. Aralık sayısına bölmek (birleşim sınırı) bütün logda yanlış kesinti olasılığını
%1'de tutar; geri kalan koşullar yalnızca eler. ∎ Sıklık gün içinde değişiyorsa bu kanıt geçerli değildir.

**[Ölçüm]** Formül: 100.000 denemede p < 0,01 oranı %1,01. Üç günlük loglardan 10, 30 ya da 120 dakika silindi; durum başına 200
log. Hücreler: bulunan (10 / 30 / 120 dk) · log başına yanlış.

| Log | 10 dakika kuralı | 60 dakika kuralı | Genel sıklık | Önerilen |
|---|---:|---:|---:|---:|
| Düz trafik | 100 / 100 / 100 · 0,00 | 0 / 0 / 100 · 0,00 | 100 / 100 / 100 · 0,01 | 100 / 100 / 100 · 0,00 |
| Gündüz gecenin 10 katı | 100 / 100 / 100 · 0,48 | 0 / 0 / 100 · 0,00 | 100 / 100 / 100 · 28,01 | 76 / 99 / 100 · 0,00 |
| Günde 200 kayıt | 100 / 100 / 100 · **137,32** | 3 / 13 / 100 · 1,13 | 0 / 1 / 100 · 0,20 | 0 / 0 / **38** · 0,00 |
| 5 saniyelik kümeler | 100 / 100 / 100 · 38,70 | 0 / 0 / 100 · 0,00 | 100 / 100 / 100 · 287,39 | 0 / 21 / 97 · 0,00 |
| 2 dakikalık kümeler | 100 / 100 / 100 · 25,33 | 0 / 0 / 100 · 0,00 | 100 / 100 / 100 · 165,13 | 4 / 27 / 67 · **0,76** |
| Her gün 00–07 kapalı | 100 / 100 / 94 · 1,86 | 1 / 7 / 94 · 1,86 | 100 / 100 / 94 · 1,86 | 94 / 91 / 58 · 0,01 |
| Dakikada bir yazan iş | 100 / 100 / 100 · 0,00 | 0 / 0 / 100 · 0,00 | 0 / 100 / 100 · 0,00 | 0 / 100 / 100 · 0,00 |

Dürüst karşılaştırma: "60 dakika" kuralı çok basittir ve uzun kesintileri neredeyse her logda bulur. Önerilen yöntemin kazancı,
yoğun loglarda kısa kesintileri de bulması ve seyrek loglarda, kapalı gecelerde yanlış uyarı vermemesidir. Bedeli kaçırmaktır.

**[İspat]** "Log eksik" ile "uygulama sustu" ayrılamaz: ikisi de aynı dosyayı bırakır. Rapor "bu saatlerde beklenmedik biçimde
kayıt yok" demeli, "log silinmiş" dememeli. ∎

### 3b. Kapsam: daha kaç yeni hata var?

Good–Turing kestirimi, hiç görülmemiş türlerin payını bir kez görülenlerin payından bulur ([Good](#kaynaklar),
[Chao ve ark.](#kaynaklar)). Kayıtlar kümelerle gelince bozulur: bir kez olmuş hata 12 kayıt yazdıysa "bir kez görülen" sayılmaz.

**Uyarlanmış** kural: kayıt yerine olay sayılır (aynı türün, ilk kaydından sonraki 10 dakikadaki kayıtları tek olaydır). F1 yalnızca bir
olayı olan türlerin sayısı, R1 onların kayıtları, *n* bütün kayıtlardır:

```text
aynı uzunlukta bir sonraki logda, yeni türlerden beklenen olay  = F1
o türlerin kayıtlardaki payı                                    ≈ R1 / n
```

**[İspat]** Tür *i*'nin olayları logda Poisson(λ_i) sayıda ve bağımsız gelsin, bir olay ortalama *b_i* kayıt yazsın, sonraki log
aynı koşullarda olsun. Türün ilk logda hiç görülmeyip sonrakinde yazacağı beklenen olay, e^(−λ_i)·λ_i'dir. Bu, ilk logda tam bir
olayı olma olasılığına eşittir; toplamı E[F1]'dir. *b_i* ile çarpılırsa E[R1] çıkar. ∎ Olayların doğru ayrıldığı varsayılır; R1/*n*
bir oran olduğu için yaklaşıktır.

**[Ölçüm]** Bir gün, 200 log; ertesi gün üretilip bakıldı. Hata, payın ortalama mutlak yanılgısıdır (puan).

| Log | Gerçek pay | "Hepsi görüldü" | Good–Turing, kayıtla | Olayla | Beklenen → gelen yeni olay |
|---|---:|---:|---:|---:|---:|
| Az tür, çok yinelenir | %0,1 | 0,1 | 0,1 | 0,1 | 0,9 → 0,8 |
| Uzun kuyruk | %9,2 | 9,2 | 1,3 | 1,3 | 109,0 → 106,0 |
| … kümelerle | %9,1 | 9,1 | 9,1 | **1,2** | 108,6 → 106,5 |
| … sık türler daha kümeli | %3,5 | 3,5 | 3,4 | **0,7** | 107,6 → 106,5 |
| … ikinci gün sıklıklar değişiyor | %9,5 | 9,5 | 9,5 | 1,9 | 107,7 → **172,5** |

Tek log için F1 ± 2√(2·F1 + 1) aralığı ilk dört durumda gelen olayı %88–93 içerdi, sıklıklar değişince yalnızca %9.
Sonuç "koşullar aynı kalırsa" diye yazılmalı. Gelen yeni *tür*, yeni olaydan azdır (106 olay, 76 tür). Gruplama bir hatayı yüzlerce satıra
böldüyse F1 şişer: yüksek değer "çok çeşitli hata" kadar "kötü gruplama" da demek olabilir.

### 3c. Eksik bilgi listesi

Bunlar istatistik değil, tam sayımdır ve algoritma gerekmez. Her satır neyin etkilendiğini söylemelidir:

| Bulgu | Etkilediği sonuç |
|---|---|
| INFO kaydı az | Karşılaştırma ve ani artış trafiği hesaba katamaz |
| Hataların %x'inde istisna ya da yığın izi yok | Yer bilinmez, farklı hatalar birleşebilir |
| Hataların %x'inde kullanıcı yok | Etkilenen kullanıcı sayısı eksik |
| Yetim satır, dilimsiz kayıt, tanınmayan seviye | Bugünkü uyarılar, tek yerde |

**Tek bir "kalite notu" verilmemeli.** Oranları tek sayıda toplamak ağırlık seçmek demektir ve 2. bölümdeki sorunun aynısıdır.
Veri kalitesi ölçüleri için genel bir başlangıç: [Pipino ve ark.](#kaynaklar)

**Karmaşıklık.** Kesinti: sıralı zamanlarda O(*n*·*m*), kayan toplamla O(*n*); bellek O(*m* + aday). Birden çok gün için yalnızca adaylar
karşılaştırılır. Kapsam: tür başına sayaç, O(*n*) zaman ve O(tür) bellek.

### Yapılırsa

1. **Liste ve kapsam.** `--kalite` bölümü: 3c'nin sayımları ve "aynı uzunlukta bir log daha: yaklaşık *N* ilk kez görülen hata olayı".
   Alt grup başına olay sayısı ve son olayın başı yeter. F1 küçükse (10'un altı) aralık yazılır, tek sayı yazılmaz.
2. **Kesinti.** Kayıt zamanları sütunlarda var, ama [özetlenen parçalarda](ALGORITMA-MATEMATIK-RAPORU.md#d-kayıt-sütunları) sıra
   kayboluyor: aralıklar okurken hesaplanmalı ya da büyük loglarda bölüm "ölçülemedi" demeli. Zamanları sırasız gelen birden
   çok dosyada da öyle. Karar, yazılmadan önce bir bellek ölçümü ister.

İkisi ayrı PR. `--kalite` verilmeyince hiçbir şey hesaplanmaz.

## Kanıtlanamayanlar

1. Yapay loglardaki oranların gerçek loglarda da böyle çıkacağı. Üreticileri ben yazdım.
2. Bir değişikliğe sürümün **neden olduğu**. "Sürüme bağlı", iki sürüm birlikte çalışırken farkın görüldüğünü söyler; sürümler
   farklı sunucularda ya da farklı işlerde çalışıyorsa fark onlardan da gelebilir.
3. Hangi hatanın daha önemli olduğu.
4. Bir sessizliğin eksik logdan mı, susan uygulamadan mı geldiği.
5. Kümelerle gelen kayıtlarda %1 ve %5 sınırlarının tam olarak tutulduğu.
6. Eşiklerin (2 kat, 1,5 kat, 10 saniye, 10 dakika, 30 aralık) en iyisi olduğu. Ayar loglarında yeterli çıktılar.

Hiçbiri için "ilk" ya da "yeni" iddiası yoktur; aynısı literatürde sistemli olarak aranmadı. Rust'taki hız ve bellek ölçülmedi.

## Yinelemek için

```sh
node scripts/arastirma/surum-farki.mjs     # yaklaşık 25 saniye
node scripts/arastirma/onem-puani.mjs      # yaklaşık 15 saniye
node scripts/arastirma/log-kalitesi.mjs    # yaklaşık 25 saniye
```

İlk değişken log sayısı, ikincisi kümedir (`son` ya da `ayar`). Aynı komut her zaman aynı tabloları yazar.

## Kaynaklar

Künyeler 31 Aralık 2026'da internette denetlendi. Aksi yazılmadıkça yalnızca özet ya da arama sonucundaki alıntılar okundu.

- **Börzsönyi, Kossmann, Stocker** (2001), [The skyline operator](https://doi.org/10.1109/ICDE.2001.914855), ICDE.
- **Chao** ve ark. (2014), [Rarefaction and extrapolation with Hill numbers](https://www.uvm.edu/~ngotelli/manuscriptpdfs/ChaoHill.pdf), Ecological Monographs. Kapsam formülleri metinden okundu.
- **Chen, Jiang** (2017), [Characterizing and detecting anti-patterns in the logging code](https://www.eecs.yorku.ca/~zmjiang/publications/icse2017_chen.pdf), ICSE.
- **Cormack, Clarke, Büttcher** (2009), [Reciprocal rank fusion outperforms Condorcet and individual rank learning methods](https://plg.uwaterloo.ca/~gvcormac/cormacksigir09-rrf.pdf), SIGIR.
- **Gandalf**: Li ve ark. (2020), [An intelligent, end-to-end analytics service for safe deployment in large-scale cloud infrastructure](https://www.usenix.org/conference/nsdi20/presentation/li), NSDI.
- **Good** (1953), [The population frequencies of species and the estimation of population parameters](https://gwern.net/doc/statistics/order/capture/1953-good.pdf), Biometrika 40.
- **Google CAS**: [Canary analysis service](https://cacm.acm.org/practice/canary-analysis-service), Communications of the ACM.
- **Greenberg, Mohri** (2014), [Tight lower bound on the probability of a binomial exceeding its expectation](https://arxiv.org/abs/1306.1433), Statistics & Probability Letters 86.
- **Hoeffding** (1956), On the distribution of the number of successes in independent trials, Annals of Mathematical Statistics 27, 713–721. Teoremin koşulu, onu aktaran [şu yayından](https://arxiv.org/pdf/2212.12558) okundu.
- **Khomh** ve ark. (2011), [An entropy evaluation approach for triaging field crashes](https://cs.uwaterloo.ca/~m2nagapp/courses/CS846/1171/papers/khomh_wcre11.pdf), WCRE.
- **Kim** ve ark. (2011), [Which crashes should I fix first?](https://people.csail.mit.edu/hunkim/papers/top_crash_tse2011.pdf), IEEE TSE 37(3).
- **Mantel, Haenszel** (1959), [Statistical aspects of the analysis of data from retrospective studies of disease](https://jhanley.biostat.mcgill.ca/bios602/b-d-II-ch-1-2-3/MantelandHaenszel-1959.pdf), JNCI 22.
- **Netflix**: Lindon, Sanden, Shirikian (2022), [Rapid regression detection in software deployments through sequential testing](https://arxiv.org/abs/2205.14762), KDD.
- **Pipino, Lee, Wang** (2002), [Data quality assessment](https://doi.org/10.1145/505248.506010), Communications of the ACM 45(4).
- **WER**: Glerum ve ark. (2009), [Debugging in the (very) large](https://doi.org/10.1145/1629575.1629586), SOSP.
- **Yuan, Park, Zhou** (2012), [Characterizing logging practices in open-source software](https://cs.uwaterloo.ca/~m2nagapp/courses/CS846/1171/papers/yuan_icse12.pdf), ICSE.
