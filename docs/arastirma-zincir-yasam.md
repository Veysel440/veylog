# Araştırma: olay zinciri, hata yaşam döngüsü

1 Ocak 2027. İki soru küçük prototiplerle denendi: "bu hata hangisinden sonra geliyor?" ve "bu hata durdu mu, büyüyor mu?"
Programda hiçbir şey değişmedi.

**İçindekiler:** [Karar](#karar) · [Nasıl denendi](#nasıl-denendi) · [1. Olay zinciri](#1-olay-zinciri) ·
[2. Yaşam döngüsü](#2-yaşam-döngüsü) · [Kanıtlanamayanlar](#kanıtlanamayanlar) · [Yinelemek için](#yinelemek-için) ·
[Kaynaklar](#kaynaklar)

## Karar

| Parça | Öneri | Neden |
|---|---|---|
| "Olası kök neden" adı vermek | **Yapma** | Neden, logdan çıkarılamaz. Asıl neden loga yazılmadıysa, sonra yazıldıysa ya da kaydında istek kimliği yoksa yöntem susmuyor, yanlış bir kök söylüyor (%0 doğru) |
| Zaman yakınlığından bağ kurmak | **Yapma** | Hatalı günde bağların beşte biri yanlış; aynı anda bozulan ilgisiz satırları da bağlıyor |
| "Aynı istekte önce şu satır yazıldı" | **Önkoşulla** | Bağların çoğu senaryoda %93–100'ü doğru, ama logda istek kimliği yazmalı. Kimlik yazan gerçek bir log görülmeden yapılmamalı |
| Her satıra durum adı (yeni, sürüyor, büyüyor, sönüyor, durdu) | **Yapma** | Basit kural log başına 59–73 yanlış söz söylüyor. Sınanmış hali satırların %40–53'ünde susuyor, değişenlerin yalnızca %22–36'sını doğru adlandırıyor |
| "Görülmedi" denen hata gerçekten sustu mu? | **Yapıldı** | Düzeltildi denen hatalar için: [PR 92](https://github.com/Veysel440/veylog/pull/92) |
| Yavaş büyüme, aralıklı hata | **Yapma** | Yavaşça 4 katına çıkan hataların %6–18'i, bir gelip bir giden hataların en çok %1'i bulunuyor |
| Hafızada gün bitleri | **Sıradaki aday** | "14 gündür yok" kuralı her çalıştırmada 12 hataya yanlışlıkla durdu diyor; gün bitleri 0,4 hataya |

## Nasıl denendi

- Prototipler JavaScript'tir, loglar tohumlu ve yapaydır, doğru cevap bilinir. Gerçek log kullanılmadı.
- Kurallar ve sabitler `ayar` tohumlarında seçildi. Buradaki sayılar ayrı `son` tohumlarındandır. İki kümenin üreticisi aynıdır:
  bu, rastlantıya uydurmayı önler, **gerçek loglara uyduğunu göstermez**.
- Zincirin son loglarına önce sekizer logluk bir denemede bakıldı; ondan sonra hiçbir sabit değişmedi.
- "Bugünkü" yöntemler, programın kurallarının prototipte yeniden yazılmış yaklaşık halidir; Rust programı çalıştırılmadı.

Etiketler [matematik raporundakilerle](ALGORITMA-MATEMATIK-RAPORU.md#kanıt-türleri) aynıdır: **[İspat]**, **[İstatistik]**, **[Ölçüm]**.
Ölçülmemiş beklentiler **[Tahmin]** diye yazılır.

## 1. Olay zinciri

### Sorun

Raporda her hata ayrı bir satırdır; "bu hatadan önce hangisi yazıldı?" sorusunun yanıtı yoktur. [Önceki araştırmada](plans/KOK-NEDEN-ARASTIRMASI.md)
30 saniyelik yakınlıkla kurulan bağların yalnızca beşte biri doğruydu. Burada daha sıkı kurallar ve daha çok zor durum denendi.

### Seçenekler

| Yöntem | Kaynak | Etiket | Sonuç |
|---|---|---|---|
| Hemen önceki kayıt | — | En basit | Bağların yarısını kaçırıyor; çok sık yazan ilgisiz bir satır varsa bağların %12'si doğru |
| 30 saniye yakınlık | Önceki araştırma | Bilinen | Bağların yaklaşık yarısı yanlış, çoğu da bulunmuyor |
| Aynı saniye, rastlantı sınaması | [Amarasingham ve ark.](#kaynaklar) | Uyarlanmış | Sakin sitede iyi, hatalı günde bozuluyor |
| Eski istek kuralı: 3 istek, tersinin 5 katı | Önceki araştırma | Bilinen | Log başına onlarca yanlış bağ |
| **İstekte pay, sıra ve ters pay** | Birlikte görülme ölçüleri ([Wu ve ark.](#kaynaklar)) | Uyarlanmış | **En iyisi**, istek kimliği ister |
| … ve birlikte görülme sınaması | [Hämäläinen ve Webb](#kaynaklar) | Karma | Doğru payı değiştirmiyor, bazen daha az buluyor |
| Aynı çalışanın (süreç, iş parçacığı) kısa arayla yazdıkları | — | Bilinen | Kimlik kadar iyi, ama yalnızca sakin bir yapay sitede denendi; Laravel çalışanın numarasını kendiliğinden yazmaz |

### Model

Birim istektir: aynı kimliği taşıyan, WARNING ve üstü kayıtlar. n_A ve n_B, A'nın ve B'nin görüldüğü istek sayısıdır.

```text
"B'den önce A" ancak dördü birden tutarsa yazılır:
  en az 3 istekte A önce
  sırası bilinen isteklerin en az %90'ında A önce
  pay        B'nin isteklerinin en az yarısında A önce
  ters pay   A'nın isteklerinin en az %20'sinde B de var
```

Ayrı dosyalarda ve aynı saniyede yazılmış iki kaydın sırası belirsiz sayılır.

### Neden doğru?

**[İspat] Neden, logdan çıkarılamaz.** Birinci programda A hatası B'ye yol açsın. İkincisinde gizli bir H hatası önce A'yı, sonra
B'yi yazdırsın. İki program aynı logu üretir; yalnızca loga bakan her yöntem ikisine aynı yanıtı verir, doğru yanıtlar ise
farklıdır. ∎ Bu yüzden çıktıda "neden" ya da "kök" denmemeli.

**[İspat] Rastlantıyla bağ kurma ihtimali.** A ile B birbirinden bağımsız olsun ve N isteğe rastgele dağılsın. Kural en az
k = max(3, n_B/2, n_A/5) ortak istek ister. B'nin belli k isteğinin hepsinde A'nın da bulunma ihtimali en çok (n_A/N)^k, böyle
seçimlerin sayısı C(n_B, k) ≤ (e·n_B/k)^k'dır. n_B ≤ 2k ve n_A ≤ 5k olduğundan ihtimal en çok (10e·k/N)^k, yaklaşık
(27,2·k/N)^k olur. ∎ k = 3 için bu, bir çiftte 5.000 istekte milyonda 4,3, 1.000 istekte binde 0,5'tir. 27,2·k, N'yi aşıyorsa sınır bir şey
söylemez: isteklerin büyük bölümünde yazan iki satır rastlantıyla da bağlanabilir. İki satır da yalnızca aynı sayfada yazıyorsa N, o sayfanın isteğidir.

**[İspat] İsteklerin bir bölümüne bakmak payı kaydırmaz.** Her istek, kimliğinin özetine göre ya bütünüyle alınır ya hiç alınmaz. Özet,
istekte ne yazdığına bağlı değilse alınanlar, B'nin isteklerinden rastgele bir örnektir; en az biri alındıysa A'nın aralarındaki
payının beklenen değeri gerçek paydır. ∎ Bellek sınırı için gerekir.

**[Ölçüm]** Rastlantı sınırı 20.000 rastgele durumun hiçbirinde aşılmadı.

### Ölçüm

Bir gün, 20.000 istek, 60 olağan satır, 2–4 satırlık 6 zincir; 23 senaryo, her birinden 40 log. Hücre: kurulan bağların doğru payı /
gerçek bağların bulunan payı.

| Senaryo | 30 saniye | Aynı saniye | Eski istek kuralı | Önerilen |
|---|---:|---:|---:|---:|
| Temel | %52 / %4 | %96 / %81 | %36 / %100 | %99,5 / %89 |
| Çok hatalı gün (5 kat istek, 15 kat kayıt) | %61 / %7 | %79 / %49 | %2 / %100 | %93 / %80 |
| Zincirler yalnızca 2–4 istekte | — / %0 | %90 / %71 | %19 / %100 | %99 / %100 |
| Kimlik isteklerin %30'unda | %44 / %2 | %96 / %83 | %69 / %69 | %98 / %65 |
| Kimlik hiç yok | %44 / %3 | %95 / %76 | — / %0 | — / %0 |
| Ortak kesinti, ayrı istekler | %0 / %0 | %97 / %82 | %22 / %100 | %99,7 / %92 |
| İsteklerin %60'ında yazan ilgisiz satır | %44 / %2 | %86 / %83 | %15 / %100 | %99 / %91 |
| Aynı sayfada bağımsız iki sık hata | %57 / %4 | %85 / %76 | %19 / %100 | %84 / %90 |
| Aynı istekte gizli ortak neden | %37 / %2 | %81 / %80 | %36 / %100 | %85 / %95 |
| İlk hata çoğu kez sonuçsuz kalıyor | %35 / %1 | %87 / %82 | %16 / %100 | %94 / %37 |
| Asıl neden belirtiden sonra yazılıyor | %45 / %3 | %46 / %31 | %16 / %40 | **%45** / %34 |
| Asıl neden başka bir istekte | — / %0 | %0 / %0 | %0 / %0 | %0 / %0 |

Log başına yanlış bağ, temel senaryoda: önerilen 0,1; aynı saniye 0,7; eski istek kuralı 32,9.

**Önerilen kuralın bulduğu ilk satıra "kök" denseydi:**

| Senaryo | Doğru | Log başına söz |
|---|---:|---:|
| Temel | %99 | 10,5 |
| İlk hata çoğu kez sonuçsuz kalıyor | %3 | 5,7 |
| İlk hatanın kaydında kimlik yok | %0 | 5,2 |
| Asıl neden belirtiden sonra yazılıyor | %0 | 10,4 |
| Asıl neden hiç yazılmıyor | %0 | 5,0 |

Hangi durumda olunduğu logdan anlaşılmaz: yöntem son dört satırda da aynı güvenle konuşur.

İki beklenmedik sonuç:

- **Zaman yakınlığı, doğru sınanınca önceki araştırmanın düşündürdüğünden iyi.** Sakin bir sitede "aynı saniye" neredeyse "aynı istek"
  demektir. Yine de önerilmiyor: birbirinden bağımsız iki satır birer saniyelik 60 ortak olayda yazıldığında denemelerin hepsinde, üçer
  saniyelik olaylarda %9'unda bağlandı.
- **İstatistik sınaması kazandırmadı.** Yanlış bağlar rastlantıdan değil, ortak sayfadan ve ortak nedenden geliyor. Kimlik aslında
  oturum numarasıysa sınama bulunan payı %83'ten %68'e indirdi.

### Başarısız olduğu yerler

- Kimlik yoksa susar. Laravel kimliği kendiliğinden yazmaz, uygulamanın [eklemesi](https://laravel.com/docs/12.x/context) gerekir.
- Asıl neden başka bir istekteyse ya da hiç yazılmadıysa bulamaz; sonra yazıldıysa yönü ters gösterir (log başına 8 yanlış bağ).
- Aynı sayfada sık yazan bağımsız iki hata bağlı görünür: log başına 3,3 yanlış bağ.
- Yanlış gruplanmış satırlarla (bölünen ya da birleşen hatalar) denenmedi.

**Karmaşıklık.** *m* kimlikli kayıt, *u* bir istekteki farklı satır sayısı: sıralama O(*m* log *m*), her istekte O(*u*²) çift, bellek O(*m*). **[Tahmin]**
Kayıt başına 16 bayt, bir milyon kayıtta 16 MB. **[Ölçüm]** Temel senaryoda isteklerin yarısıyla gerçek bağların %79'u, dörtte biriyle
%57'si bulundu; doğru payı %99'un altına inmedi.

### Yapılırsa

1. **Önce kod yazmadan bakılmalı:** gerçek bir logda kimlik var mı? Sonuç 0 ise durulmalı.

   ```sh
   grep -cE '"(request_id|requestId|request-id|trace_id|correlation_id)"' storage/logs/laravel.log
   ```

2. `--ayni-istek`, varsayılan kapalı. Verilmezse kimlik okunmaz, rapor değişmez.
3. Satırın ayrıntısında tek bir söz: "aynı istekte önce: 3 isteğin 3'ünde «…»". "Neden" ve "kök" hiçbir çıktıda geçmez. Logda kimlik
   bulunamadıysa bu da yazılır.

## 2. Yaşam döngüsü

### Sorun

Rapor son kaydın zamanını yazar: "6 saat önce". Hata durdu mu, yoksa iki görülme arasında mıyız? Gece azalan trafik, kümelerle gelen
kayıtlar ve nadir hatalar yanıltır. Yeni, geri gelen ve artan hataları programın başka bölümleri zaten bulur (`--hafiza`,
`--duzeltildi`, `--karsilastir`); belli saatlerde gelenler [PR 87](https://github.com/Veysel440/veylog/pull/87)'nin konusudur.

### Seçenekler

| Yöntem | Kaynak | Etiket | Sonuç |
|---|---|---|---|
| "1 saattir yok", "son %10'da yok" | İlk akla gelen | En basit | Log başına onlarca yanlış |
| "7, 14, 30 gündür yok" | [Datadog](#kaynaklar) 14 gün, [Rollbar](#kaynaklar) ayarlanabilir | Bilinen | Nadir hatada yanlış |
| İki dönemi karşılaştırma | [Edge Delta](#kaynaklar), [CloudWatch](#kaynaklar); bugünkü `--karsilastir` | Bilinen | Belgelerinde sessizlik için bir sınama görülmedi |
| Son kaydın yeri: (t/T)^n | Solow, [Roberts ve McInerny](#kaynaklar) aktarımıyla | Bilinen | Gece ve kümelerde bozuluyor |
| Aynısı, zaman yerine trafikle | McCarthy, aynı kaynakta | Uyarlanmış | Kümelerde bozuluyor |
| **Eşit trafikli 24 kutuda, sondaki boşlar** | Burgman'ın sınaması ([EDE](#kaynaklar)) ve trafik saati | Karma | **En az yanlış** |
| Eğilim: Laplace, Mann–Kendall | [NIST](#kaynaklar), [Kvaløy ve Lindqvist](#kaynaklar) | Bilinen, uyarlanmış | Az buluyor |

### Model

```text
trafik saati   en az 20 kayıtlı INFO satırlarının birikimli paylarının ortancası (0 → 1)
kutular        trafik saati 24 eşit parçaya bölünür; hatanın kaydı olan kutu doludur
N, n, k        ilk dolu kutudan sonraki kutular; onların dolusu; sondaki boşlar
p = C(N−k, n) / C(N, n)        "durdu" denmesi için p ≤ %1 ve Benjamini–Hochberg %5
```

Ortanca gereklidir: 40 INFO satırının 15'i logun sonunda toplu yazınca INFO toplamından kurulan saat log başına 49,5, ortanca 0,03
yanlış verdi.

### Neden doğru?

**[İspat]** Kutular bağımsız ve aynı dağılımlıysa *n* dolu kutunun *N* kutudaki her dizilişi eşit olasılıklıdır. Son *k* kutunun boş
olduğu dizilişler C(*N*−*k*, *n*) tanedir. ∎ Kayıtların kutunun içinde kümelenmesi önemsizdir; kutudan uzun süren dalgalarda kanıt geçerli değildir.

**[İspat] Nadir bir hatanın durduğunu hiçbir yöntem gösteremez.** Hatanın *n* kaydı birbirinden bağımsız olsun. Hata sürüyorsa kayıtlar
trafik saatinde [0, 1]'e, *u* anında durduysa [0, *u*]'ya düzgün dağılır; ikinci yoğunluk birincinin en çok *u*^(−*n*) katıdır. Süren
bir hataya en çok α ihtimalle "durdu" diyen her kural, durmuş olanı bu yüzden en çok α·*u*^(−*n*) ihtimalle bulur. ∎ α = %1 ve logun %80'inde
duran hata için tavan 5 kayıtta %3, 10 kayıtta %9, 20 kayıtta %87'dir.

**[İspat] Trafiğin son %8'indeki durma hiç görülemez.** Yalnızca son kutu boşsa p = (*N*−*n*)/*N* ≥ 1/23, yani en az %4,3'tür: en az iki
boş kutu gerekir. ∎

**[İspat] Bir günlük logda "18.00'de durdu" ile "yalnızca 18.00'e kadar görülür" ayrılamaz:** ikisi aynı logu üretir. ∎

### Ölçüm: durdu mu?

120 hata, 40 INFO satırı, senaryo başına 100 log. **Hiçbir hata durmadı**; log başına yanlışlıkla "durdu" denen:

| Senaryo | 1 saattir yok | Son %10'da yok | Solow, trafikle | 24 kutu |
|---|---:|---:|---:|---:|
| Düz trafik | 59,3 | 37,3 | 0,1 | 0,01 |
| Gündüz gecenin 10 katı, 06.00'da biter | 91,2 | 75,2 | 0,1 | 0,03 |
| Nadir hatalar (ortalama 2–5 kayıt) | 98,6 | 79,3 | 0,0 | 0,00 |
| Kümelerle (5–20 kayıt) | 60,1 | 50,1 | 59,3 | 0,07 |
| Hatanın kendi 2 saatlik dalgası | 64,8 | 43,6 | 4,9 | 0,36 |
| Hepsi karışık, 7 gün | 75,9 | 28,0 | 20,5 | 0,01 |
| Gece kapalı, 3 gün | 116,9 | 90,6 | 0,0 | 0,00 |
| 1 saat var, 4 saat yok | 87,3 | 68,9 | 36,6 | **1,76** |
| 30 hata yalnızca mesaide, **1 gün** | 88,2 | 63,9 | 15,0 | **11,83** |
| INFO düz, hatalar gündüz, **1 gün** | 91,2 | 74,9 | 33,8 | **17,69** |

Son iki satırda hatanın günlük düzeni trafiğinkinden başkadır ve log onu yalnızca bir kez içerir. Yanlış iki günlük loglarda en çok 0,41'e,
üç günlüklerde 0,01'e iner.

**10 hata logun %80'inde durdu**; bulunan / log başına yanlış:

| Senaryo | 1 saattir yok | Solow, trafikle | 24 kutu |
|---|---:|---:|---:|
| Düz trafik | %100 / 53,4 | %37 / 0,2 | %27 / 0,0 |
| Gündüz gecenin 10 katı | %100 / 41,0 | %59 / 0,3 | %53 / 0,1 |
| Kümelerle | %100 / 54,8 | %100 / 54,1 | %1 / 0,0 |
| Hepsi karışık | %100 / 42,9 | %74 / 15,9 | %46 / 0,3 |
| Hepsi karışık, 7 gün | %100 / 70,3 | %80 / 18,9 | %52 / 0,1 |

Bulunan pay, hatanın kayıt sayısına bağlıdır (düz trafik, 200 log):

| Kayıt sayısı | 1 | 2–5 | 6–20 | 21–100 | 100'den çok |
|---|---:|---:|---:|---:|---:|
| 24 kutu, p ≤ %1 | %0 | %1 | %13 | %88 | %100 |
| Hiçbir yöntemin geçemeyeceği tavan | %1 | %2 | %21 | %100 | %100 |

Kutu sayısı 12 olunca karışık loglarda duranların en çok %5'i bulundu; 48 ve 96 olunca bir gelip bir giden hatalarda yanlış 1,5'ten 9,4'e
ve 19,6'ya çıktı.

### Ölçüm: durum adları, büyüme, aralıklı hatalar

120 hatanın 10'u durdu, 10'u yarıda başladı, 10'u yavaşça 4 katına çıktı, 10'u dörtte birine indi (100 log):

| Log, kural | Doğru adlandırılan değişen | Log başına yanlış söz | Söz söylenmeyen satır |
|---|---:|---:|---:|
| Düz trafik, basit kural | %49 | 59,4 | %0 |
| Düz trafik, sınanmış adlar | %29 | 0,2 | %47 |
| Karışık, basit kural | %47 | 70,3 | %0 |
| Karışık, sınanmış adlar | %22 | 1,0 | %53 |
| Karışık 7 gün, basit kural | %39 | 72,8 | %0 |
| Karışık 7 gün, sınanmış adlar | %36 | 0,3 | %40 |

Basit kural: bir saattir yoksa durdu, ilk saatten sonra geldiyse yeni, ikinci yarısı iki katıysa büyüyor.
Değişenlerin yaklaşık yarısını doğru adlandırıyor, ama her raporda onlarca satır yanlış olurdu.

**Yavaş büyüme.** Yavaşça 4 katına çıkan hataların bulunan payı, kayıt sayısına göre (düz trafik, 200 log):

| Kayıt sayısı | 2–20 | 21–100 | 101–300 | 300'den çok |
|---|---:|---:|---:|---:|
| Bugünkü `--karsilastir`, yaklaşık | %1 | %25 | %52 | %44 |
| Laplace, 24 kutu, trafikle | %5 | %36 | %83 | %98 |

Hataların çoğu az kayıtlı olduğundan logun bütününde kazanç kalmıyor (%6–18'e karşı %7–16). Yalnızca çok sık hatalar için ileride
bakılabilir.

**Aralıklı hatalar.** "Arada bir saatten uzun boşluk var" kuralı aralıklıların %86–98'ini buldu, ama log başına 67–78 yanlışla. En uzun
boşluğu sınamak yanlışı en çok 0,1'e, bulunanı %0–1'e indirdi.

### Ölçüm: hafızada gün bitleri

`--hafiza` bugün her grup için son görüldüğü zamanı saklar. 64 günlük bir bit dizisi (grup başına 8 bayt) saklansa aynı sınama günler üzerinde
yapılabilir. 60 gün, 200 grup, 40'ı bir gün düzeliyor, 500 geçmiş; bulunan / çalıştırma başına yanlış "durdu":

| Okuma düzeni | 7 gündür yok | 14 gündür yok | 30 gündür yok | Gün bitleri |
|---|---:|---:|---:|---:|
| Her gün | %87 / 24,7 | %69 / 11,6 | %35 / 3,3 | %52 / 0,4 |
| Günlerin %60'ı | %90 / 35,0 | %73 / 17,7 | %38 / 5,4 | %37 / 0,2 |
| Son 10 gün okunmamış | %100 / 79,8 | %77 / 46,4 | %36 / 6,2 | %33 / 0,5 |
| Son 5 gün bayram, trafik onda bir | %89 / 57,0 | %70 / 18,4 | %34 / 4,3 | %42 / 0,5 |

Gün bitleri yalnızca okunan ve olağan sayıda grubun görüldüğü günleri sayar; bayramda bunu yapmasa 17,2 yanlış verirdi.

### Ne yapıldı, ne kaldı?

- **Yapıldı ([PR 92](https://github.com/Veysel440/veylog/pull/92)):** "düzeltildi" denen bir hata görülmediğinde bunun ne kadar şey
  söylediği yazılıyor. Programdaki hali buradaki 24 kutudan sonra yeniden kuruldu, daha uzun loglarla ve programın kendisiyle ölçüldü;
  oradaki sayılar geçerlidir.
- **`--karsilastir`'ın "kaybolanlar"ı:** JSON'daki bugünkü `p_value` bu iş için yetmez; trafik ve küme düzeltmesi yoktur. Ona göre
  "kanıt güçlü" denseydi, hiçbir hata durmamışken log başına en çok 16 satır yanlış olurdu (kümelerle gelen hatalar). Kanıt bu yüzden
  [PR 90](https://github.com/Veysel440/veylog/pull/90)'da ayrı hesaplanıyor.
- **Sıradaki aday:** hafızada gün bitleri. Hafıza dosyasının biçimi değişir; önce gerçek bir kullanım düzeninde denenmeli.

**Karmaşıklık.** *d* kayıt, *s* satır: zaman O(*d* + *s* log *s*), bellek satır başına 24 bit; trafik saati en çok 100 satır × 481 sayı.

## Kanıtlanamayanlar

1. Bir hatanın ötekine **yol açtığı**.
2. Bir hatanın düzeldiği. Onu yazan kod artık çağrılmıyorsa da susar; rapor "görülmedi" demeli, "düzeldi" dememeli.
3. Bu oranların gerçek loglarda da böyle çıkacağı. Senaryoları da zincirlerin gücünü de ben seçtim; sayılar yöntemleri
   karşılaştırır, başarı tahmini değildir.
4. Gerçek Laravel loglarının kaçında istek kimliği yazdığı. Bunu ölçen bir çalışma bulunamadı.
5. Sabitlerin en iyisi olduğu. Ayar loglarında yeterli çıktılar; ters payın %30 olması orada biraz daha iyiydi, değiştirilmedi.

Hiçbiri için "ilk" ya da "yeni" iddiası yoktur. Rust'taki hız ve bellek ölçülmedi.

## Yinelemek için

```sh
node scripts/arastirma/zincir.mjs                # yaklaşık 35 saniye
node scripts/arastirma/zincir.mjs 1 kanit        # ispatların sayısal denetimi, 5 saniye
node scripts/arastirma/yasam.mjs                 # bütün bölümler, yaklaşık 2 dakika
node scripts/arastirma/yasam.mjs 100 son durdu   # tek bölüm
```

Aynı komut her zaman aynı tabloları yazar. `ayar`, sabitlerin seçildiği logları kullanır.

## Kaynaklar

Bağlantılar 1 Ocak 2027'de denetlendi. Metni ya da ilgili bölümü okunanlar:

- **Amarasingham** ve ark. (2011), [Conditional modeling and the jitter method of spike re-sampling: supplement](https://arxiv.org/abs/1111.4296): kayıtları küçük bir pencerede oynatarak rastlantıyı ölçme.
- **Chow** ve ark. (2014), [The Mystery Machine](https://www.usenix.org/conference/osdi14/technical-sessions/presentation/chow), OSDI: istek kimliğiyle 1,3 milyon istekten sıra çıkarma.
- **EDE**: [Burgman ve McCarthy sınamalarının tanımı](https://cran.nics.utk.edu/cran/web/packages/EDE/vignettes/EDE.html).
- **Hämäläinen, Webb** (2019), [A tutorial on statistically sound pattern discovery](https://arxiv.org/abs/1709.03904).
- **Kobayashi** ve ark. (2018), [Mining causality of network events in log data](https://www.swlab.cs.okayama-u.ac.jp/~sat/papers/tnsm2018.pdf), TNSM: arıza kayıtlarının dörtte üçü bir bağla ilişkilendirilebilmiş; bu tür yöntemler her yerde işe yaramaz değildir.
- **Kvaløy, Lindqvist** (2018), [A class of tests for trend in time censored recurrent event data](https://arxiv.org/abs/1802.08339): Laplace sınaması aşırı yayılmada yanlış alarm verir.
- **NIST**, [The Laplace trend test](https://itl.nist.gov/div898/handbook/apr/section2/apr234.htm).
- **Roberts, McInerny** (2003), [When is a species extinct?](https://archivo.revistas.ucr.ac.cr//index.php/lankesteriana/article/download/23003/23224/55590), Lankesteriana: Solow ve McCarthy formülleri. Örneğindeki bir tür p = 0,012'ye karşın hâlâ yaşıyor.
- **Zhao** ve ark. (2023), [Studying and complementing the use of identifiers in logs](https://ece.uwaterloo.ca/~wshang/pubs/SANER2023_Jianchen.pdf), SANER: 21 Java projesinde log satırlarının ortalama %21'i bir kimlik taşıyor (istek kimliği değil, herhangi biri).
- Ürün belgeleri: **Datadog**, [hata durumları](https://docs.datadoghq.com/error_tracking/issue_states/); **Rollbar**, [kendiliğinden kapanma](https://docs.rollbar.com/docs/auto-resolve-old-items);
  **Edge Delta**, [kalıplar](https://docs.edgedelta.com/patterns-page); **CloudWatch**, [dönem karşılaştırması](https://docs.aws.amazon.com/AmazonCloudWatch/latest/logs/CWL_AnalyzeLogData_Compare.html);
  **Sentry**, [aynı izdeki başka hatalar](https://docs.sentry.io/product/issues/issue-details): gösterir, neden demez.

Yalnızca özeti ya da arama sonucu okunanlar:

- **Fang** ve ark. (2025), [Rethinking the evaluation of microservice RCA with a fault propagation-aware benchmark](https://arxiv.org/abs/2510.04711): denenen 11 yöntem asıl nedeni ilk sırada ortalama %21, en iyisi %37 bulmuş.
- **Wu, Chen, Han** (2010), [Re-examination of interestingness measures in pattern mining](https://doi.org/10.1007/s10618-009-0161-2), Data Mining and Knowledge Discovery.
- Solow (1993, Ecology 74), McCarthy (1998, Biological Conservation 83), Burgman ve ark. (1995, Conservation Biology 9).
