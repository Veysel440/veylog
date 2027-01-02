# Karşılaştırma, ani artışlar ve düzenler

veylog bir logda üç soruya istatistikle cevap verir: "Dağıtımdan sonra ne değişti?"
(`--karsilastir`), "Hangi hata bir anda patladı?" (`--ani-artis`) ve "Hangi hata hep aynı
saatte geliyor?" ([`--duzenli`](#düzenli-tekrarlayan-hatalar)). Bu belge üç yöntemi, eşiklerin
neden öyle seçildiğini ve nasıl sınandıklarını anlatır. Kalıpların nasıl
çıkarıldığı [nasıl çalışır](nasil-calisir.md) belgesinde. Örneklerdeki çıktılar Türkçe
arayüzledir; varsayılan arayüz İngilizce olduğu için Türkçe çıktı `--dil tr` ya da
`VEYLOG_LANG=tr` ile alınır.

## Zaman aralıklarını karşılaştırma

Log bir anda ikiye bölünür: `--karsilastir 15:00`. Önce yarısı ilk kayıttan o ana kadar, sonra
yarısı o andan son kayda kadar sürer; tam o andaki kayıt sonraya sayılır. Kalıplar bütün log
üzerinde bir kez çıkarılır, sonra her tablo satırının kayıtları iki yarıya sayılır. Değişenler
dört bölümde listelenir:

| Bölüm | Şart |
|---|---|
| Yeni çıkanlar | Yalnızca sonra görülen kalıplar |
| Kaybolanlar | Yalnızca önce görülen kalıplar |
| Artanlar | İkisinde de görülen ve sonra en az 2 kat sık görülen kalıplar; sonra yarısında en az 2 kaydı olmalı ve artış tesadüf olmamalı. Trafik de arttıysa onun da en az 2 katı artmalı |
| Azalanlar | Aynı şartlar, yarıların yerleri değiştirilerek |

Her satırın yanında [kanıtının](#güçlü-ve-zayıf-kanıt) güçlü mü zayıf mı olduğu yazar.

Örnek logda 15:00'te bölünce dağıtımdan sonra başlayan `kargo_ucreti` hatası "yeni
çıkanlar" arasındadır. Ödeme zaman aşımlarının hepsi 15:00'ten sonra olduğu için onlar da
yenidir; zaman aşımlarının ortasında, 16:11'de bölünce artan olarak görünürler:

```text
$ veylog --karsilastir 16:11 --ilk 1 ornekler/laravel.log
...
Artanlar (sonra ≥ 2 kat sık, tesadüf ihtimali < %1): 1 (0 güçlü)
  önce  sonra  seviye     ilk       son       kalıp
     1      5  ERROR      16:10:02  16:16:02  cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…
                                              artış: saatte 0,1 → 2,1 (15,4 kat); kanıtı zayıf (birkaç olaydan gelebilir)
                                              örnek: cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes…
                                              kullanıcı: 5
                                              konum: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                              önceki istisna: ConnectException (CurlFactory.php:275)
```

`--ilk` her bölüme ayrı uygulanır; `--siralama` bölümlerin içindeki sırayı belirler.

Bir satır, kalıbı ve parmak izi aynı kayıtlardır. Parmak izi satır numarasıyla değil satırın
içinde bulunduğu fonksiyonla belirlenir: dağıtım dosyanın üstüne satır eklediyse hata başka bir
satırda görünür ama aynı tablo satırında kalır. Satırla belirlenseydi (`--konum satir`) aynı
hata dağıtımdan önce "kaybolan", sonra "yeni çıkan" olurdu
([satır değil fonksiyon](nasil-calisir.md#satır-değil-fonksiyon)).

### Sürüm değişikliğinden bölmek

Dağıtımın saatini bilmiyorsanız `--karsilastir surum` onu logda bulur:

```text
$ veylog --karsilastir surum laravel.log
...
Karşılaştırma: sürüm 41 → 42
  klasör: /srv/magaza/releases
  önce  : 08:00:00 → 10:50:00   2 sa 50 dk    74 kayıt, saatte 26,1
  arada : 15 kayıt sayılmadı; hangi sürümün yazdığı bilinmiyor
  sonra : 11:20:00 → 13:57:00   2 sa 37 dk    68 kayıt, saatte 26,0
  Eski sürüm yenisinden sonra da yazmış: 41 (1 kayıt, sonuncusu 2026-10-24 13:20:00). Yeniden başlatılmamış bir kuyruk işçisi ya da eski sürümde kalmış bir sunucu olabilir.

Yeni çıkanlar (yalnızca sonra): 3 (1 güçlü)
  önce  sonra  seviye     ilk       son       kalıp
     0      8  ERROR      11:05:00  13:45:00  Kargo ücreti bulunamadı
                                              kanıt: güçlü (11 zaman diliminin 8 tanesinde görüldü; arada 1 kez)
```

Kesintisiz dağıtım araçları her sürümü ayrı bir klasöre koyar ve `current` bağlantısını ona çevirir
([Capistrano](https://capistranorb.com/documentation/getting-started/structure/),
[Deployer](https://deployer.org/docs/7.x/recipe/deploy/release),
[Forge](https://laravel.com/forge/docs/sites/deployments)). PHP dosyaların yolunu
[bağlantıları çözülmüş olarak](https://www.php.net/manual/en/language.constants.magic.php) verir: yığın izinde
`current` değil, `/srv/magaza/releases/42/app/Sepet.php` yazar. Gerçek bir Laravel uygulamasında denendi: yığın izi olan
her kayıtta sürümün klasörü vardı.

1. Klasörün adı bir zaman (`20261024090000`) ya da sıra numarasıdır; yalnızca rakamlardan oluşan adlar tanınır. Aynı
   `releases` klasöründekilerden **sayısı en büyük olan yenidir**. Logda birkaç uygulama varsa en son değişeni alınır.
2. Yeninin ilk kaydı T, daha eski bir sürümün T'den önceki son kaydı X'tir. Önce yarısı X'te biter, sonra yarısı T'de
   başlar.
3. X ile T arasındaki kayıtları hangi sürümün yazdığı bilinmez, çünkü hepsinde yığın izi yoktur. Hiçbir yarıya sayılmazlar;
   kaç tane oldukları ve bir satırın arada kaç kez görüldüğü yazar.
4. Eski sürüm T'den sonra da yazmışsa rapor bunu söyler: çoğu zaman yeniden başlatılmamış bir kuyruk işçisidir. PHP bir
   bağlantının nereye gittiğini [iki dakika](https://www.php.net/manual/en/ini.core.php#ini.realpath-cache-ttl) sakladığı
   için o kadarı olağandır, nedeni yazılmaz.

Yukarıdaki `Kargo ücreti bulunamadı` hatasının yığın izi yoktur ve 11:05'te başlamıştır. Log yalnızca T'den (11:20) bölünseydi
ilk kaydı önceye düşer, "yeni" sayılmazdı.

Geçiş bulunamazsa rapor karşılaştırmasız çıkar; neden bulunamadığı standart hataya yazılır: yığın izlerinde sürüm klasörü
yoktur (kapsayıcılarda olmaz) ya da log yeni sürümle başlıyordur. `--hata-ver yeni` o zaman bir şey bulmaz.

Dağıtımın saatini biliyorsanız onu verin: T, yeni sürümün yazdığı ilk *yığın izidir*, seyrek bir logda dağıtımdan epey sonra
olabilir. Yeni sürüm henüz hiç yığın izi yazmadıysa bulunan, bir önceki dağıtımdır: başlıktaki sürümlere bakın. Log bu seçenekle bir kez daha, eski sürüm T'den sonra da yazmışsa iki kez daha okunur
([süresi](#nasıl-sınandı)); borudan gelen girdi bunun için geçici bir dosyaya kopyalanır.

### Sıklık saat başına sayılır

İki yarı farklı uzunlukta olabilir: 6 saatte 3 kez ile 1 saatte 3 kez aynı şey değildir. Bu
yüzden kayıt sayıları değil, saatlik sıklıklar karşılaştırılır:

```text
kat = (b / Ts) / (a / Tö)      a, b: öncedeki ve sonradaki kayıt sayısı
                               Tö, Ts: iki yarının süresi
```

Süreler saniye hassasiyetindedir; son kaydın saniyesi de sonra yarısına sayılır
(Ts = son − nokta + 1 sn). Seyrek bir logda saatlik sıklık 0,05'in altına düşebilir; o zaman
iki anlamlı basamakla yazılır (`saatte 0,048`).

Yarılar logundur: `--seviye error` kayıtları eler ama süreyi kısaltmaz. İlk hatadan önceki sessiz saatler de önce
yarısına dahildir. `--baslangic`, `--bitis` ve `--son` ise logun kendisini kısaltır.

### Tesadüf mü?

16:11'de "Ödeme sağlayıcısı yanıt vermedi" kalıbı da 1 kayıttan 2'ye çıkar ve saatlik sıklığı
6 kat artar. Ama toplam 3 kayıt tesadüfen de böyle dağılabilir. Bunu ayırt etmek için iki
Poisson sıklığını karşılaştıran koşullu binom testi kullanılır (Przyborowski ve Wilenski,
1940):

1. Sıklık değişmediyse bir kalıbın n = a + b kaydının her biri, sonra yarısına o yarının
   süredeki payı kadar ihtimalle düşer: p₀ = Ts / (Tö + Ts).
2. Sonraya düşen kayıt sayısı Binom(n, p₀) dağılımına uyar. En az gözlenen b kadarının
   tesadüfen sonraya düşme ihtimali, yani p değeri, P(X ≥ b)'dir.
3. p değeri %1'in altındaysa "sıklık değişmedi" varsayımı bu gözlemi açıklayamaz: artış
   tesadüf değildir.

Logun ilk ve son kaydı rastgele düşmez: yarıların sınırlarını onlar belirler, son kayıt
sonraya, ilk kayıt önceye kesin düşer. Test bu yüzden onlar çıkarılarak yapılır: son kaydı
taşıyan kalıpta n ve b'den, ilk kaydı taşıyandan n'den bir eksiltilir. Eksiltilmese son kaydı
taşıyan bir kalıp, sıklığı hiç değişmediği halde %1 yerine %2–%9 ihtimalle artan sayılırdı.

16:11'de p₀ = 8 408 / 34 270 ≈ 0,245:

| Kalıp | Önce → sonra | Kat | p değeri | Sonuç |
|---|---|---|---|---|
| cURL error (ödeme zaman aşımı) | 1 → 5 | 15,4 | 0,0042 | artan |
| Ödeme sağlayıcısı yanıt vermedi | 1 → 2 | 6,2 | 0,151 | tesadüf olabilir |

Bu test kesindir ama temkinlidir: yanlış alarm oranı %1'i geçmez, çoğu zaman altında kalır
([Krishnamoorthy ve Thomson, 2004](https://userweb.ucs.louisiana.edu/~kxk4695/JSPI-04.pdf)).
Python'da statsmodels'in
[`test_poisson_2indep`](https://www.statsmodels.org/dev/generated/statsmodels.stats.rates.test_poisson_2indep.html)
fonksiyonu `method="exact-cond"` ile aynı testi yapar; logun ilk ya da son kaydını taşımayan
kalıplarda aynı sonucu verir (taşıyanlarda o kayıt çıkarılarak verilen sayılarla).

Test üç şeyi bilmez; veylog onları ayrıca hesaba katar: trafik değişmiş olabilir, kayıtlar birlikte gelmiş olabilir,
sınanan kalıp yüzlerce olabilir.

### Trafik de artmış olabilir

Önce yarısı geceyse ya da log haftalar öncesinden kalan tek bir kayıtla başlıyorsa **her** kalıp sonra saatte daha sık
görülür. Bunların hiçbiri dağıtımın sonucu değildir. veylog önce kalıpların genelinin kaç kat arttığını ölçer; artan
bir kalıp onun da en az iki katı artandır. Gündüz trafiği gecenin on katı olan, 20 hatası öğleden sonra gerçekten dört
kat sıklaşan sentetik bir logda:

```text
Karşılaştırma: 2026-09-01 10:00:00 öncesi ve sonrası
  önce  : 00:00:00 → 10:00:00   10 sa 0 dk  8740 kayıt, saatte 874,0
  sonra : 10:00:00 → 23:59:59   14 sa 0 dk 48570 kayıt, saatte 3469,3
  Kalıpların geneli sonra 3,0 kat sık: trafik artmış. Artanlar bunun da en az 2 katı artanlardır.
...
Artanlar (sonra ≥ 6,1 kat sık, tesadüf ihtimali < %1): 15
```

Trafik hesaba katılmadan bu listede 197 satır vardı.

1. Trafiği WARNING'in altındaki kalıplar gösterir: istekler, işler, girişler. Hatalar trafiği göstermez, bir kesintide
   hepsi birden artar.
2. Kalıplar çok görülenden aza sıralanır ve iki yarıda da en az 5 kaydı olan öbeklerde birlikte sayılır. Az görülen
   bir kalıbın kendi payı bir şey söylemez: sonra yarısı beş dakikaysa çoğu kalıbın orada hiç kaydı yoktur, olanların
   artışı ise büyük görünür.
3. Genel artış, öbeklerin paylarının ortancasıdır; birkaç kalıp ne kadar artarsa artsın ortancayı değiştirmez. Alt
   sınırı alınır: %97,5 güvenle gerçeğinden büyük değildir (işaret testinin tersi, dağılımla ilgili bir varsayımı yok).
4. Yeni çıkmış ya da kaybolmuş olduğu belli kalıplar çıkarılıp bir kez daha ölçülür.

WARNING'in altında ölçmeye yetecek kayıt yoksa (6 öbek, en az 60 kayıt) bütün kalıplara bakılır. O zaman genel bir artışın nedeni
trafik de olabilir, bir kesinti de; ayırt edilemez. İki kata ulaşan bir artış bu yüzden **hiçbir şeyi gizlemez**: bütün
artanlar listelenir ve rapor nedeninin bilinmediğini söyler:

```text
  Kalıpların geneli sonra 9,7 kat sık. Trafiği gösterecek INFO kaydı az, nedeni bir olay da olabilir.
```

[`--kalite`](log-kalitesi.md) kayıtların 60'tan az olduğunu karşılaştırma yapmadan da söyler.

Azalanlarda aynı hesap ters yönde yapılır: kalıpların geneli önce kaç kat sıktı? Artanlarda genel bir azalış,
azalanlarda genel bir artış hesaba katılmaz: trafik üçte bire inerken aynı kalan bir hata artan sayılmaz.

### Birlikte gelen kayıtlar

Hatalar çoğu zaman birlikte gelir: bir kesinti aynı mesajı on kez yazdırır. Test ise her kaydı ayrı bir olay sayar ve
üç kesintinin dokuza çıkmasını 30 → 90 kayıt olarak görür. veylog her kalıbın önce yarısında ne kadar oynadığını ölçer:

1. Önce yarısı en çok 24 kutuya bölünür. Bir kalıbın kayıtlarının kutulara nasıl dağılması gerektiğini öteki kalıplar
   söyler: gece herkes susar, bu bir küme değildir.
2. Pearson'ın χ² istatistiğinin serbestlik derecesine oranı φ, bağımsız kayıtlarda 1 çevresindedir; onarlı kümelerle
   gelen kayıtlarda 10 çevresindedir.
3. Test kayıtlarla değil a / φ ve b / φ olayla yapılır (önceki yukarı, sonraki aşağı yuvarlanarak). Kaydı 20'den az
   olan kalıplarda φ en az bütün kalıplarınkinin ortancasıdır.

Yöntem quasi-Poisson modelindendir (Wedderburn, 1974; McCullagh ve Nelder, 1989). Önce yarısı en az dört çeyrek saate
değmiyorsa (yaklaşık 45 dakikadan kısaysa) dalga ölçülemez, kayıtlar bağımsız sayılır.

### Yüzlerce kalıp

%1'lik bir eşik, hiçbir şey değişmemiş yüz kalıptan ortalama birini artan sayar. Bu yüzden eşik kalıp sayısına göre
sıkılaşır: p değerleri küçükten büyüğe sıralanır, k'inci için eşik 0,05 · k / (sınanan kalıp sayısı) olur (Benjamini ve
Hochberg, 1995). Listelenenlerin ortalama en çok %5'i tesadüf olur. Güvence testler birbirinden bağımsızken ya da
aynı yönde bağlıyken geçerlidir
([Benjamini ve Yekutieli, 2001](https://projecteuclid.org/journals/annals-of-statistics/volume-29/issue-4/The-control-of-the-false-discovery-rate-in-multiple-testing/10.1214/aos/1013699998.full)).

### Şartlar

Üç şartın her biri bir hatayı önler:

- **En az 2 kat:** yalnızca p değerine bakılsa, çok kayıtta küçük farklar da "tesadüf değil"
  çıkar. Eşit yarılarda 1 000 → 1 200 kayıt tesadüf değildir (p ≈ 0,00001), ama %20'lik bir
  artışı trafikteki küçük bir değişim de yapar.
- **p değeri %1'in altında:** yalnızca kata bakılsa az kayıtlı kalıplardaki gürültü
  listelenir (yukarıdaki 1 → 2).
- **Sonra yarısında en az 2 kayıt:** tek kayıttan sıklık çıkarılamaz. Nokta logun sonuna çok
  yakınsa sonra yarısı birkaç saniye sürer ve oraya düşen tek bir kayıt yüzlerce kat artış
  gibi görünür. Son kayıt ise pencerenin sonunu kendisi belirlediği için sonraya her zaman
  düşer.

Yeni çıkan ve kaybolanlar için ek şart yoktur: ilk kez görülen bir hata tek kayıtla bile önemlidir.

İstatistik için kütüphane kullanılmadı. Binom dağılımının kuyruğu terim terim toplanır; çok
küçük olasılıklar (yaklaşık 10⁻³⁰⁸'in altı) `f64`'te sıfıra yuvarlanacağı için terimlerin
logaritmaları tutulur. Sonuçlar [scipy](https://scipy.org)'nin `binom.sf` fonksiyonuyla
karşılaştırılarak test edilir; yaklaşık 5 800 rastgele durumda (n bir milyona kadar) en büyük
göreli fark 3,7 × 10⁻⁸'dir ve %1 eşiğinde hiçbir karar değişmez.

### Güçlü ve zayıf kanıt

Az görülen bir hata tesadüfen de yalnızca bir yarıda olabilir: günde iki kez gelen bir hatanın ikisinin birden öğleden
sonraya düşme ihtimali dörtte birdir. Listeler bu yüzden hiçbir satırı atmaz ama her birinin kanıtını tartar:

```text
kanıt: güçlü (12 zaman diliminin 12 tanesinde görüldü)
kanıt: zayıf, tesadüf olabilir (12 zaman diliminin 1 tanesinde görüldü)
artış: saatte 0,1 → 2,1 (15,4 kat); kanıtı zayıf (birkaç olaydan gelebilir)
azalış: saatte 12,0 → 1,0 (11,6 kat); kanıtı güçlü
```

**Zayıf, "önemsiz" ya da "değişmedi" demek değildir.** Kalıpta hiçbir şey değişmeden de böyle görünebilirdi demektir.
Dağıtımdan on dakika sonra bakılan bir logda her yeni hatanın kanıtı zayıftır: o sürede tek bir kesinti ile kalıcı bir
hata ayırt edilemez. Karşılaştırma birkaç saat sonra yinelenirse kalıcı olanın kanıtı güçlenir.

**Yeni çıkan ve kaybolanlarda** kayıtlar değil, kalıbın görüldüğü zamanlar sayılır:

1. Kalıbın görüldüğü yarı, karşılaştırma noktasından başlayarak en çok 12 eşit dilime bölünür. Bir dilim 15 dakikadan,
   uzun loglarda logun yaklaşık yüzde birinden kısa olmaz. Bir kesintinin on dakikada yazdırdığı 300 kayıt böylece tek
   bir olay sayılır. Yarısına kesin düşen ilk ve son kaydın dilimi testte sayılmaz.
2. Kalıbın gerçek sıklığı bilinmez. Öteki yarıda hiç ve bu yarının en az o kadar diliminde görülme ihtimali **her
   sıklık için** hesaplanır, en büyüğü alınır. Sıklık ne olursa olsun tesadüf ihtimali bunu aşmaz
   ([ispatı](ALGORITMA-MATEMATIK-RAPORU.md#karşılaştırma-karsilastirmars)).
3. Trafik iki yarıda farklıysa hesap hem süreye hem trafiğe göre yapılır, ikisinden temkinli olanı geçerlidir.
4. İhtimal %1'in altındaysa, [yüzlerce kalıp](#yüzlerce-kalıp) için sıkılaşan eşiği de geçiyorsa ve kalıp en az iki ayrı
   dilimde görüldüyse kanıt güçlüdür.

12 dilimde tesadüf ihtimali en çok:

| Yarının logdaki payı | 1 dilimde | 2 | 3 | 4 | 5 | 6 | 8 |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1/2 | %50 | %11 | %3,9 | %1,4 | %0,52 | %0,17 | %0,015 |
| 1/4 | %25 | %2,2 | %0,36 | %0,061 | %0,010 | %0,0015 | %0,00002 |
| 1/6 | %17 | %0,91 | %0,098 | %0,011 | %0,0011 | %0,0001 | ≈ 0 |

**Artan ve azalanlarda** liste [yukarıdaki](#birlikte-gelen-kayıtlar) gibi önce yarısının dalgasıyla bulunur. Etiket iki
şeyi daha sorar:

- **Sonra yarısının dalgasıyla da öyle mi?** Önce az kaydı olan bir kalıbın kümelerle gelip gelmediği orada ölçülemez,
  sonra yarısında ölçülebilir. Olayları sayınca artış kalmıyorsa kayıtlar *birkaç olaydan gelebilir*. Sık yarı yaklaşık
  45 dakikadan kısaysa olaylar sayılamaz, kanıt güçlü denmez.
- **Kalıpların geneli de o kadar arttı mı?** Trafiği gösterecek INFO kaydı yoksa genel bir artış hiçbir satırı gizlemez,
  ama onunla açıklanabilen satırlar *genel artıştan olabilir*.

### Nasıl sınandı?

**Listeler.** Doğru cevabı bilinen sentetik loglarla: bir gün, 300 kalıp, kalıp başına günde 3–900 kayıt, kayıtların %30'u INFO. Bazı
senaryolarda 20 hata karşılaştırma noktasından sonra gerçekten 4 kat sıklaşır. "Yanlış", artan diye listelenen ama sıklığı değişmemiş
satırlardır. Her sayı 10 logun ortalamasıdır; loglar yöntem seçilirken kullanılmadı.

| Senaryo | Yanlış satır, önce → sonra | Bulunan gerçek artış, önce → sonra |
|---|---:|---:|
| Hiçbir şey değişmedi | 0,6 → 0,0 | |
| 20 hata 4 kat | 0,3 → 0,1 | %85 → %79 |
| Bir hafta öncesinden kalan tek kayıt | 251,6 → 0,0 | |
| Gündüz trafiği gecenin 10 katı, nokta 10:00 | 186,1 → 0,0 | |
| … ve 20 hata 4 kat | 177,1 → 0,3 | %91 → %72 |
| Gece hiç kayıt yok | 94,4 → 0,0 | |
| … ve 20 hata 4 kat | 87,1 → 0,6 | %95 → %77 |
| Son 15 dakika, gündüz trafiği | 53,4 → 0,3 | |
| … ve 20 hata 10 kat | 50,7 → 1,6 | %88 → %81 |
| Kayıtlar beşerli kümelerle | 24,8 → 0,4 | |
| … ve 20 hata 4 kat | 23,4 → 0,8 | %74 → %46 |
| Kesinti: bütün hatalar 10 kat | 0,2 → 0,2 | %98 → %98 |
| Yalnızca hata yazan log, gündüz trafiği | 186,1 → 183,8 | |
| Yalnızca hata yazan log, kesinti | 0,0 → 0,0 | %99 → %99 |

Bedeli gerçek artışların bir kısmıdır. Trafik üç kat arttığında bir hatanın "dört kat" artışı için saatte on iki kat
sıklaşması gerekir ve elde o kadar kayıt olmayabilir. Beşerli kümelerle gelen hatalarda ise sayılacak olay beşte bire
iner. Kaçan artışlar az kayıtlı kalıplardır; onların artışı tesadüften ayırt edilemez.

**Kanıt.** Listelenen bir kalıbın gerçekten değişip değişmediği yine sentetik loglarla ölçüldü: 150 hata ve 40 INFO kalıbı,
hataların yarısı tek tek, ötekiler birkaç dakikalık ya da yarım saatlik olaylarla gelir. İkinci bir deneyde 40 kalıp
gerçekten yeni çıkar ya da kaybolur. "Kayıtlar sayılsaydı", her kaydı ayrı bir olay sayan eski p değeridir (p₀ᵇ). Her satır
100 logun ortalamasıdır; loglar kural seçildikten sonra bir kez çalıştırıldı.

| Yeni çıkan ve kaybolanlar | Tesadüfen listelenen | Yanlış "güçlü", kayıtlar sayılsaydı → şimdi | Gerçek değişimlerden güçlü denen |
|---|---:|---:|---:|
| Bir gün, ortadan bölünmüş | 26,4 | 6,78 → 0,16 | %66 → %49 |
| … bütün hatalar yarım saatlik olaylarla | 26,2 | 21,14 → 0,36 | %95 → %55 |
| Gündüz trafiği gecenin 10 katı, ortadan | 35,5 | 7,31 → 0,01 | %57 → %27 |
| … 20:00'de bölünmüş | 60,5 | 6,62 → 0,13 | %45 → %24 |
| … 400 hata kalıbı | 88,5 | 18,49 → 0,00 | %55 → %20 |
| … 30 kalıp yalnızca mesai saatlerinde, 18:00 | 54,2 | 15,68 → 0,08 | %61 → %29 |
| … INFO kaydı yok | 34,0 | 7,09 → 0,02 | %55 → %21 |
| Son bir saat | 88,1 | 4,07 → 0,03 | %34 → %20 |
| Son on dakika | 133,0 | 0,18 → 0,00 | %9 → %0 |
| 3 gün, son 6 saat | 45,3 | 6,60 → 0,03 | %64 → %36 |
| 7 gün, son gün | 15,4 | 3,85 → 0,00 | %87 → %48 |
| 14 gün, son 2 gün | 7,5 | 2,02 → 0,00 | %94 → %83 |
| Bir saatlik log, ortadan | 33,3 | 5,39 → 0,00 | %48 → %0 |

Tesadüfen listelenen onlarca satırın hemen hepsine "zayıf" denir. Bedeli, seyrek görülen gerçek değişikliklerin de zayıf
kalmasıdır: sonra yarısında iki üç kez görülen yeni bir hata, gerçekten yeni olsa da kanıtlanamaz. Log uzunsa çoğu
bulunur. Yarım saatlik olaylar en zor durumdur: bir olay iki dilime yayılabilir, iki olay dört dilim gibi görünür.

Artanlarda liste aynı kaldı, etiket yanlışları ayırdı (20'şer log):

| Artanlar | Yanlış satır, listede → güçlü | Gerçek artışlar, listede → güçlü |
|---|---:|---:|
| Bir gün, ortadan bölünmüş | 2,10 → 0,00 | %51 → %43 |
| … bütün hatalar yarım saatlik olaylarla | 2,95 → 0,05 | %67 → %55 |
| Gündüz trafiği gecenin 10 katı, ortadan | 3,35 → 0,10 | %58 → %45 |
| … 400 hata kalıbı | 6,90 → 0,00 | %46 → %33 |
| … INFO kaydı yok | 15,50 → 0,00 | %54 → %38 |
| 7 gün, ortadan | 1,00 → 0,00 | %89 → %86 |
| Bir saatlik log, ortadan | 11,00 → 0,00 | %68 → %0 |

Azalanlarda yanlış satırlar azdır (listede 0–0,15; bir saatlik logda 4,40 → 0,00). Yanıldığı yer, yalnızca mesai
saatlerinde görülen hatalardır: 18:00'den sonra gerçekten görülmezler, log başına 0,75'i güçlü "azalan" sayıldı.

Bütün durumlar ve ikinci bir yazımla programın karşılaştırılması (57.471 satırda fark yok)
[`scripts/arastirma/kanit.mjs`](../scripts/arastirma/kanit.mjs) ile yinelenir.

**Sürüm değişikliği.** Aradaki kayıtları saymamak bir şey kazandırıyor mu? Dağıtımın anı bilinen yapay loglarla ölçüldü: bir gün,
40 INFO ve 150 hata kalıbı, hataların 80'i dağıtımla yeni çıkar, kaybolur, dört katına çıkar ya da dörtte bire iner. Log yalnızca T'den
bölünürse yeni bir hatanın T'den önceki kayıtları onu "artan" gösterir; yalnızca X'ten bölünürse kaybolan bir hata "azalan"
görünür. Durum başına 50 log, kural seçildikten sonra bir kez:

| Yığın izi olan hatalar | X–T arası: ortanca / %90'ı | Yeni hatalardan "yeni" denen, T'den bölünseydi → `surum` | Kaybolanlardan "kaybolan" denen, X'ten bölünseydi → `surum` |
|---|---:|---:|---:|
| Yarısı | 1 / 2 dk | %99,2 → %100 | %98,7 → %100 |
| Onda biri | 5 / 33 dk | %91,5 → %100 | %91,9 → %99,7 |
| Onda biri, hatalar üçte biri kadar | 34 / 68 dk | %86,8 → %100 | %87,5 → %99,5 |
| Onda biri, dağıtımdan iki saat sonra | 7 / 20 dk | %89,5 → %100 | %88,9 → %100 |
| Yarısı, kayıtlar kümelerle | 1 / 3 dk | %99,4 → %100 | %98,8 → %100 |
| Onda biri, kayıtlar kümelerle | 6 / 25 dk | %93,7 → %100 | %93,6 → %100 |
| Yarısı, bir işçi iki saat eski sürümde | 1 / 4 dk | %98,5 → %99,9 | %99,7 → %100 |

Sonuç, dağıtımın anını bilip vermekle aynıdır: değişmemiş satırlardan "güçlü" denen log başına 0,20 (an verilince 0,19); yeni
ve kaybolan hatalardan kanıtı güçlü olanların payı da en çok 1,2 puan ayrılır. X, T ve aradaki kayıtların sayısı betikte ayrıca hesaplanır; 490 logun
hepsinde programınkiyle aynıydı ([`surum-gecisi.mjs`](../scripts/arastirma/surum-gecisi.mjs)).

Süresi (yerel, 5–7 tekrarın ortancası): 3 milyon kayıtlık 369 MB'lık logda 1,9 → 4,4 sn; 28.590 kaydının hepsinde uzun bir yığın izi
olan 300 MB'lık logda 0,5 → 1,7 sn. Ek okumalar tek çekirdektedir. En yüksek bellek aynıdır (40 ve 58 MB).

### Zaman

İki an arasındaki süre için tarih, 1970-01-01'den bu yana geçen güne çevrilir. Bunun için
Howard Hinnant'ın [`days_from_civil`](https://howardhinnant.github.io/date_algorithms.html)
algoritması kullanılır: yıl Mart'ta başlıyormuş gibi sayılır, böylece Şubat yılın son ayı
olur ve artık gün yılın sonuna düşer. `--karsilastir` şu yazılışları kabul eder:

- `15:00` ya da `15:00:30`: tarih logun son kaydından alınır.
- `2026-10-24`: günün başı.
- `"2026-10-24 15:00"` ya da `2026-10-24T15:00`.
- `surum` (İngilizcesi `release`): zaman değil, [sürümün değiştiği yer](#sürüm-değişikliğinden-bölmek).

Takvimde olmayan bir an (`2026-02-29`, `24:00`) reddedilir. Nokta ilk kayıtta ya da
öncesindeyse, ya da son kayıttan sonraysa yarılardan biri boş kalacağı için veylog hata
verir (çıkış kodu 2).

Benzer bir özellik Sumo Logic'in
[LogCompare](https://www.sumologic.com/help/docs/search/behavior-insights/logcompare/)'ıdır:
iki zaman aralığının kalıplarını karşılaştırır, yenileri "New", kaybolanları "Gone" diye
işaretler. Değişimi kalıbın toplam loglar içindeki payıyla ölçer; veylog ise saatlik sıklığı
kullanır, böylece "saatte 0,1 → 2,1" doğrudan okunur.

## Hafıza: ilk kez görülenler

`--karsilastir` tek bir raporun iki yarısına bakar. `--hafiza <dosya>` ayrı çalıştırmaları birbirine
bağlar: önceki raporların gruplarını dosyada tutar ve orada olmayanları "ilk kez görülen" diye
listeler. Raporun kendisi değişmez, yalnızca bir bölüm eklenir.

```text
veylog --hafiza veylog-hafiza.json laravel.log                     # karşılaştır, sonra ekle
veylog --hafiza veylog-hafiza.json --hata-ver ilk-kez laravel.log  # yeni hata varsa 3
veylog --hafiza veylog-hafiza.json --hafiza-salt-okunur laravel.log
```

- **İlk çalıştırma** dosyayı oluşturur ve hiçbir şeyi ilk kez saymaz: karşılaştıracak bir şey yoktur.
  `--hata-ver ilk-kez` verildiyse veylog bunu uyarıyla söyler.
- **Kimlik:** kalıp ve istisnanın parmak izi. Kalıp loga göre değişebilir (dün `Kuyruk durdu:
  emails`, bugün `Kuyruk durdu: <*>`); bu yüzden `<*>` karşısındaki kelimeyle aynı sayılır. İstisnası
  olmayan mesajlarda iki kalıbın kelimelerinin en az yarısı ortak olmalıdır: `Aktarım <*> <*> <*> <*>`
  biliniyorken `Aktarım durdu çünkü disk doldu` yine ilk kez görülmüş sayılır. Kalıplardan biri de ötekini bütünüyle
  kapsamalıdır: `Kart <*> kullanıcı ayşe` biliniyorken `Kart bulunamadı kullanıcı <*>` yeni bir hatadır.
- **Seviye:** bir hata ancak daha önce de hata olarak görüldüyse bilinir. ERROR'ın altında bilinen bir
  kalıp ERROR olarak, ERROR bilinen bir kalıp CRITICAL ya da üstü olarak gelirse yeniden listelenir;
  böylece bir grup en çok üç kez ilk kez görülmüş sayılabilir.
- **Dosya** düz bir JSON'dur: kalıplar, istisna sınıfları ve yerleri, seviyeler, zamanlar. Örnek
  mesaj ve sayı yoktur; aynı log iki kez özetlenirse dosya değişmez. Kalıplar maskelenir ama
  tamamen anonim değildir: dosya rapor kadar özenle saklanmalıdır.
- **Yazma:** rapor yazıldıktan sonra, önce yanındaki geçici bir dosyaya. `3` koduyla çıkılsa da
  güncellenir: bir hata bir kez bildirilir. Her çalıştırmada bildirilsin isteniyorsa
  `--hafiza-salt-okunur` verilir. Bozuk ya da başka türden bir dosyanın üzerine yazılmaz (kod 1).

CI'da dosyanın çalıştırmalar arasında saklanması gerekir (önbellek, yapıt ya da depo).

### Bilinen ve düzeltilen hatalar

`--biliniyor <metin>` ve `--duzeltildi <metin>` bir gruba kullanıcının kararını yazar,
`--isareti-kaldir <metin>` onu siler. Üçü de yinelenebilir, `--hafiza` ister ve `--hafiza-salt-okunur`
ile kullanılamaz.

- **Hangi grup:** metin, grubun kalıbında ya da yerinde (`dosya:satır, fonksiyon() (Sınıf)`) aranır; büyük
  ve küçük harf ayrıdır. Önce rapordaki satırlara, hiçbiri uymazsa hafızadaki gruplara bakılır. Metin bir
  grubun kalıbının tamamıysa o grup seçilir, başkalarında da geçse bile. Birden çok grup uyarsa veylog
  onları listeler; uyan yoksa bunu söyler. İkisinde de rapor yazılmaz, dosya değişmez, kod 1'dir.
- **Yeri:** işaretli grup sayılmaya devam eder, tablonun sonuna geçer ve durumu yazılır. `--hata-ver error`
  gibi seviye koşulları işaretlere bakmaz.
- **Geri geldi:** işaret, konduğu raporun son kaydının zamanını taşır; bilgisayarın saatine bakılmaz. Grubun
  ondan sonraki bir kaydı, hatanın döndüğünü gösterir. Hata düzeltildikten ama yayına alınmadan önce
  işaretlenirse eski kodun kayıtları da dönüş sayılır. Aynı metinle yeniden `--duzeltildi` vermek zamanı
  yeniler.
- **Görülmedi:** düzeltildi denen bir hata o zamandan beri görülmediyse durumu, bunun ne kadar şey söylediğini de
  yazar ([aşağıda](#düzelmiş-mi-yalnızca-susmuş-mu)).
- **Emin olunmayan durumda hata öne çıkar.** İşaret bir satırı ancak bütünüyle anlatıyorsa sona alır:
  `Kuyruk durdu: emails` bilinirken gelen `Kuyruk durdu: <*>` satırında başka kuyruklar da vardır, satır
  yerinde kalır. Düzeltilmiş bir hatanın döndüğünü söylemek için ise eşleşmeleri yeter. ERROR olarak
  bilinen bir grup CRITICAL olarak gelirse artık bilinen sayılmaz.
- **Dosya:** işaretler gruplardan ayrı, `marks` alanındadır; gruplar genelleşse de işaret konduğu kalıpta
  kalır. İşaretli dosyanın biçim sürümü 2'dir: daha eski bir veylog onu okumayı reddeder, yoksa yazarken
  işaretleri silerdi. Son işaret kaldırılınca sürüm yine 1 olur.

### Düzelmiş mi, yalnızca susmuş mu?

Haftada iki kez gelen bir hata, hiç düzeltilmemiş olsa da çoğu gün görülmez. "O zamandan beri görülmedi" bu yüzden tek başına
bir şey kanıtlamaz. Düzeltildi denen bir satırın durumu üç şeyden birini yazar:

| Durum | Ne demek |
|---|---|
| `düzeltildi, 2026-10-13 23:00:00 sonrasında görülmedi; kanıtı güçlü (sürseydi büyük olasılıkla görülürdü)` | Sıklığı değişmeseydi, hiç görülmeden bu kadar süre geçmesinin ihtimali en çok %1'di |
| `düzeltildi, 2026-10-13 23:00:00 sonrasında görülmedi; kanıtı zayıf (sürüyor da olabilir)` | Susması şansla açıklanabilir ya da log bunu ayırt edecek kadar uzun değil |
| `düzeltildi; raporda 2026-10-13 23:00:00 sonrasına ait kayıt yok` | Log işaretten sonrasını içermiyor |

Kabaca: sürseydi o sürede ortalama beş kez görülecek bir hatanın yarısında, sekiz kez görülecek olanın onda dokuzunda kanıt güçlü çıkar.
Saatte bir görülen bir hata için sekiz saat, günde iki kez görülen için dört gün eder. Rapor işaretten önceki günleri de içermelidir:
yalnızca bugünün logu verilirse hatanın eskiden ne sıklıkta geldiği bilinmez.

Hesap [yeni çıkan ve kaybolan kalıplarınkidir](#güçlü-ve-zayıf-kanıt): kayıtlar değil, hatanın görüldüğü dilimler sayılır ve sıklığı
bilinmediği için ihtimalin her sıklıktaki en büyüğü alınır. Dört fark vardır:

1. **Geçmiş kısaltılır.** İşaretten önceki sürenin en çok, sonrakinin beş katı kullanılır ve 12 dilime bölünür. Otuz günlük bir logun
   12 dilimi iki buçuk gün sürer: bir günlük sessizlik onların yanında hiçbir zaman güçlü kanıt olamazdı.
2. **Hata bu logda daha önce bu kadar uzun susmamış olmalıdır.** Birkaç gün görülüp birkaç gün görülmeyen hatalar böyle ayrılır.
3. **Log, hatanın sustuğu saatleri bir gün önce de içermelidir.** Yoksa yalnızca mesaide görülen bir hata her akşam düzelmiş sayılırdı.
4. **Sessizlik hafta sonuna değiyorsa log bir hafta öncesini de içermelidir.** Kısa bir logda cuma işaretlenen bir hatanın kanıtı bu
   yüzden pazartesiye kadar zayıf kalabilir.

Trafik azaldıysa ya da logda işaretten sonra hiçbir kaydın olmadığı saatler varsa o kadar kısa bir süre geçmiş sayılır.

**Nasıl sınandı?** Yapay loglarda hangi hatanın gerçekten düzeldiği bilinir: her logda 40 hata sürer, 20'si işaretin anında biter. Program
hepsini düzeltildi diye işaretler, sonra log uzadıkça yeniden çalıştırılır. 13 durum, işaretten önce 3, 7, 14 ve 30 gün, işaretten
sonra 1, 6, 24, 48 ve 96 saat; her birinden 10 log, kural seçildikten sonra bir kez:

| Hatalar | Sürdüğü halde 24 saat görülmeyen | Sürdüğü halde "güçlü" denen: ortalama / en kötü | Düzelenlerden "güçlü" denen, 14 günlük logda 24 / 48 / 96 saat sonra |
|---|---:|---:|---:|
| Sıklığı hep aynı | %9 | %0,04 / %0,5 | %53 / %70 / %82 |
| Gündüz gecenin on katı | %8 | %0,06 / %0,3 | %56 / %81 / %93 |
| 5–20 kayıtlık kümelerle | %43 | %0,03 / %0,4 | %7 / %24 / %39 |
| Sıklığı saatten saate değişen | %10 | %0,03 / %0,5 | %45 / %71 / %86 |
| Sıklığı günden güne değişen | %13 | %0,18 / %1,0 | %42 / %64 / %81 |
| Bir saat görülüp dört saat kaybolan | %11 | %0,03 / %0,3 | %17 / %61 / %84 |
| Bir gün görülüp dört gün kaybolan | %62 | %0,28 / %1,8 | %0 / %1 / %2 |
| Logda yalnızca 3–6 kez | %58 | %0,00 / %0,0 | %0 / %0 / %0 |
| Yalnızca mesai saatlerinde | %10 | %0,00 / %0,0 | %0 / %82 / %89 |
| Yalnızca hafta içi mesaide | %41 | %0,00 / %0,0 | %0 / %0 / %76 |
| Hafta sonu trafik ve hatalar onda bir | %15 | %0,00 / %0,0 | %14 / %31 / %76 |
| Saatlik ve gecelik işler | %0 | %0,00 / %0,0 | %49 / %53 / %100 |
| Logda INFO kaydı yok | %8 | %0,01 / %0,3 | %55 / %78 / %89 |

Süren hataların ortalama on binde 5'ine yanlışlıkla "güçlü" dendi; 260 ölçüm noktasının 237'sinde hiç olmadı. En kötüsü bir gün görülüp dört gün
kaybolan hatalardadır: log işaretten önce yalnızca üç günse 24 saat sonra %1,8. Düzelen hataların bulunması logun uzunluğuna bağlıdır: ortalama olarak
30 günlük loglarda 24 / 48 / 96 saat sonra %24 / %46 / %64, 7 günlük loglarda %17 / %23 / %9, 3 günlüklerde %18 / %16 / %6'sına "güçlü" dendi. Kısa loglarda
süre uzadıkça azalmasının nedeni geçmişin sessizliğin yanında küçülmesidir.

Ölçüm [`scripts/arastirma/duzeltildi-kaniti.mjs`](../scripts/arastirma/duzeltildi-kaniti.mjs) ile yinelenir.

## Ani artışlar

Karşılaştırma için bakılacak anı bilmek gerekir. Ani artışlarda log tek bir anda bölünmez:
her kalıbın sıklığı dilim dilim izlenir (`--ani-artis 1` ile dakika dakika) ve olağan
seviyesinden sıçradığı anlar bulunur.

```text
$ veylog --ani-artis 10 --ilk 3 ornekler/laravel.log
...
Ani artışlar (WARNING ve üstü, 10 dakikalık 59 dilim, puan > 3,5): 1 (1 güçlü)
  zirve  olağan  puan  seviye     ilk       son       kalıp
      6       0   4,0  ERROR      16:10:02  16:16:02  cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…
                                                      artış: 16:10–16:20 arası 6 kayıt; güçlü
                                                      örnek: cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes…
                                                      konum: app/Services/OdemeServisi.php:64, tahsilEt() (ConnectionException)
                                                      önceki istisna: ConnectException (CurlFactory.php:275)
```

Ödeme zaman aşımı günün geri kalanında hiç görülmüyor, 16:10–16:20 diliminde ise 6 kez
görülüyor. `zirve` en çok kaydın düştüğü dilimdeki kayıt sayısı, `olağan` kalıbın dilim
başına olağan kayıt sayısı, `puan` da sıçramanın büyüklüğüdür. `seviye`, `ilk`, `son` ve
`örnek` burada kalıbın değil artışın kayıtlarındandır: artışın en yüksek seviyesi, ilk ve son
kaydı ve ilk kaydının mesajı.

### Dilimler

Logun kapsadığı süre eşit uzunlukta dilimlere bölünür. Bir kaydın dilimi, 1970-01-01
00:00'dan bu yana geçen saniyenin dilim uzunluğuna bölümüdür (aşağı yuvarlanır). Bu yüzden
dilimler ilk kayda göre değil saate göre hizalanır: 60'ı bölen uzunluklarda (1, 5, 10, 15,
30...) her saat başında bir dilim başlar; 10 dakikalık dilimler 16:00, 16:10, 16:20... diye
gider. Dilimler ilk kaydın diliminden son kaydın dilimine kadar uzanır ve kaydı olmayan
dilimler de 0 olarak sayılır. Süreyi bütün kayıtlar (INFO dahil) belirler, çünkü bir hatanın
saatlerce görülmemesi de onun olağanının parçasıdır.

### Olağan seviye: medyan ve MAD

Her kalıp için her dilimdeki kayıt sayısı bulunur. Kalıbın olağan seviyesi bu sayıların
medyanı, olağan dalgalanması ise
[MAD](https://en.wikipedia.org/wiki/Median_absolute_deviation)'ıdır: sayıların medyandan
mutlak sapmalarının medyanı. Ortalama ve standart sapma tek bir patlamayla kayardı; medyan ve
MAD ise dilimlerin yarısına kadarı patlama olsa bile yerinde kalır. Böylece aranan patlama
kendi ölçüsünü bozmaz.

Ayda birkaç kez görülen bir hatanın 43 200 dakikalık dizisi neredeyse tamamen sıfırdır. Bu
yüzden sıfırlar tek tek tutulmaz, yalnızca sayılır. Sıralı dizide sıfırlar baştadır: k'inci
eleman, k sıfır sayısından küçükse 0'dır; değilse kaydı olan dilimlerin sıralı sayılarından
`sayilar[k − sıfır sayısı]` elemanıdır. MAD'da her sıfırın sapması medyanın kendisidir; bu
değerin sıralı sapmalar arasındaki yeri ikili aramayla bulunur. Bellek, kaydı olan dilim
sayısı kadardır.

### Puan

Her dilim, Iglewicz ve Hoaglin'in (1993) değiştirilmiş z puanını alır:

```text
puan = 0,6745 × (sayı − medyan) / MAD        puan > 3,5 → sıçrama
```

0,6745 standart normal dağılımın üçüncü çeyreğidir. Normal dağılımda MAD ≈ 0,6745 σ olduğu
için puan, sayının olağandan kaç standart sapma uzakta olduğunun dayanıklı bir tahminidir.
3,5 eşiği de Iglewicz ve Hoaglin'in önerisidir;
[NIST'in istatistik el kitabı](https://itl.nist.gov/div898/handbook/eda/section3/eda35h.htm)
da bu eşiği verir.

Seyrek bir hatanın dilimlerinin yarısından fazlası boştur; MAD'ı 0 çıkar ve tek bir kayıt
bile sonsuz puan alırdı. Sayılar tam sayı olduğu için bir kayıttan küçük bir dalgalanma
zaten ölçülemez, bu yüzden MAD 1'den küçükse 1 sayılır. Sonuç olarak normalde görülmeyen bir
hata bir dilimde **en az 6 kayıtla** sıçrar: 0,6745 × 6 = 4,05, oysa 5 kayıt 3,37'de kalır.

Bunun yerine puanın paydasını (MAD / 0,6745) en az 1 yapmak da düşünülebilirdi; o zaman 4
kayıt yeterdi. Poisson dağılımıyla hesaplanınca, dakikada ortalama 0,69 kayıt yazan
(medyanı hâlâ 0 olan) bir kalıpta bu yol 1 dakikalık dilimlerle günde yaklaşık 8 yanlış
sıçrama verir, seçilen yol 0,12. Bedeli, küçük patlamaların kaçabilmesidir: dakikada 0,01
sıklıkta görülen bir hataya 5 dakika boyunca dakikada ortalama k kayıt eklenen benzetimde
patlamaların k = 4 iken %72'si, k = 5 iken %91'i, k = 6 iken %97'si, k ≥ 8 iken hepsi
yakalandı.

### Çift eşik

Bir ani artış, sayısı olağanın (medyanın) üstünde kalan art arda dilimlerin tamamıdır; yeter
ki en az biri sıçramış olsun. Artışı sıçrama başlatır, olağana dönüş bitirir. Görüntü
işlemedeki Canny kenar bulucusunun iki eşiği (histerezis) de bu fikre dayanır. Aşağıdaki
gerçekçi logda ödeme sağlayıcısı 15 dakika yanıt vermedi; zaman aşımlarının dakikalık
sayıları şöyleydi (sıçrayanlar, yani 6 ve üstü, işaretli):

```text
14:xx      20  21  22  23  24  25  26  27  28  29  30  31  32  33  34
kayıt       4   5   2   3   6   4   3   6   8   4   4   1   2   2   5
sıçrama                     ●           ●   ●
```

Yalnızca sıçrayan dakikalar birleştirilseydi arıza "14:24" ve "14:27–14:29" diye iki parçaya
bölünürdü. Çift eşikle tek satır çıkar: `14:20–14:35 arası 15 dilimde 59 kayıt, zirve
14:28–14:29`. Artışın puanı, zirve dilimin puanıdır.

### Güçlü ve zayıf artışlar

Puan, bir dilimi bütün logun medyanıyla karşılaştırır. Dakikada birkaç kayıt yazan bir kalıpta ya
da inişi çıkışı bol bir trafikte olağan bir dakika da 3,5'i geçebilir. Bu artışlar atılmaz, ama
**zayıf** diye işaretlenir. Bir artış ancak iki koşulu da sağlarsa **güçlüdür**:

1. **Yakın geçmişinden belirgin biçimde ayrılıyor.** Taban, sıçrayan dilimden önceki bir saatin (en
   az 12 dilimin) medyanıdır. Medyan 0 olabileceği için taban, kalıbın logdaki ortalamasının
   yarısından (en çok 1) ve 1/120'den küçük alınmaz. Dilimin sayısı tabanın en az 2 katı olmalı ve
   Poisson dağılımına göre o tabanla tesadüfen görülme ihtimali %1 / (dilim sayısı)'nın altında
   kalmalıdır. Dilim sayısına bölmek (Bonferroni düzeltmesi) olasılığı bütün log için %1'de tutar:
   1 440 dakikaya bakan biri, binde birlik bir dakikayı her gün görür. Artışın sıçrayan dilimlerinden
   birinin koşulu sağlaması yeter. Önünde 10 dilim yoksa taban artıştan sonraki dilimlerdendir; artış logun
   sonuna kadar sürüyorsa trafik önündeki dilimlerle karşılaştırılır.
   Sağlamıyorsa: `zayıf (yakın geçmişindeki düzeye yakın)`. İki düzeltme yapılır:
   - *Trafik.* Aynı dilimde WARNING'in altındaki kayıtlar kaç katına çıktıysa taban da o kadar
     (en çok 10 kat) büyür. Trafik beş katına, hata da beş katına çıktıysa hata oranı değişmemiştir:
     `zayıf (trafikle birlikte artıyor)`. Logda INFO ve DEBUG yoksa ya da filtre onları elediyse
     trafik bilinmez, bu düzeltme yapılmaz.
   - *Dalga.* Bazı kalıpların kayıtları kümeler hâlinde gelir ve sayıları Poisson'un izin verdiğinden çok
     oynar. Log 24 parçaya bölünür, her parçada varyansın ortalamaya oranı bulunur; bu oranların medyanı φ
     (en az 1), sayı ve taban φ'ye bölünerek hesaba katılır (*quasi-Poisson*). Medyan olduğu için logun
     yarısından azına sığan bir olay kendini dalga göstermez. Yalnızca bu yüzden elenen bir artış:
     `zayıf (sık yineleniyor)`.
   - *Dalganın tepeleri.* Kümeler hâlinde gelen kayıtların en yüksek dilimleri φ'nin düşündürdüğünden de
     yüksektir. Kalıp dalgalıysa (φ, ölçülmesindeki belirsizliğin iki standart sapmasından çok 1'i
     aşıyorsa ve bunu trafik açıklamıyorsa) her parçada tabanını en çok aşan dilim bulunur:
     `ln((sayı + 1) / (taban + 1))`. En büyüklerin dağılımı Gumbel'e yaklaşır (uç değer kuramı); yeri ve
     ölçeği 24 tepenin çeyreklerinden hesaplanır. Aynı şey art arda 3 dilimin toplamıyla da yapılır, çünkü
     süren bir olay tek tek dilimleri tepeleri aşmasa da toplamıyla aşabilir. Artış, ikisinden birinde böyle
     bir tepenin %0,5'ten (ikisi birlikte %1) seyrek ulaşacağı yükseklikte olmalıdır. Değilse:
     `zayıf (sık yineleniyor)`.
2. **Kalıbın alışkanlığı değil.** Log 24 eşit parçaya bölünür (bir günlük logda saatler). Benzer bir artış en
   az 6 başka parçada varsa artış yineleniyordur: `zayıf (sık yineleniyor)`. Saatte bir uyarılarını toplu
   yazan bir iş böyledir. Benzer: olağanı en az onda yedisi kadar aşan bir artış, ya da aradaki farkı
   tesadüf olabilecek bir artış (ihtimali %1 / 24'ten büyük; yalnızca kendisi de binde birden seyrek olanlar
   sayılır). Artışlar değil parçalar sayıldığı için, bir saat boyunca kesilip yeniden başlayan tek bir
   olay kendini "sık" göstermez. Önceki 6 parçada benzeri yoksa bu koşul aranmaz: bir dağıtımdan sonra
   başlayıp bütün gün süren bir hatanın ilk artışı güçlü kalır.

Etiketler, sabitlerin seçiminde kullanılmamış tohum ve sıklıklarla (dakikada 0,15, 1,5 ve 9 kayıt) bir günlük
yapay loglarda ölçüldü; her durum 120 log, dilim uzunluğu başına 2 280 log. *Doğruluk*, güçlü denen artışların
gerçek bir olaya denk gelen kısmı; *bulunan*, olayların güçlü bir artışla yakalanan kısmı (iki saatte
yavaşça yükselen durum sayılmadan). "Önce", dalganın tepelerine bakılmadan:

| Dilim | Doğruluk, önce | sonra | Bulunan, önce | sonra | F1, önce | sonra | Yanlış güçlü (kalıp başına günde), önce | sonra |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 dk | %91,9 | **%97,4** | %76,1 | %74,6 | 83,2 | **84,5** | 0,040 | **0,012** |
| 5 dk | %87,8 | **%97,1** | %89,9 | %87,5 | 88,9 | **92,0** | 0,072 | **0,015** |
| 10 dk | %89,8 | **%97,7** | %86,5 | %84,3 | 88,1 | **90,5** | 0,058 | **0,012** |

Trafik ve dalga düzeltmelerinden de önce doğruluk %49–60'tı. Durum durum (5 dakikalık dilim, yanlışlar kalıp
başına günde):

| Durum | Yanlış, önce | sonra | Bulunan, önce | sonra |
|---|---:|---:|---:|---:|
| Normal dalgalanma, günlük periyot, düşük trafik, kayıtsız saatler | ≤ 0,02 | ≤ 0,02 | | |
| Trafik artıyor, hata oranı sabit | 0,01 | 0,01 | | |
| **Yalnızca kalıp dalgalı** | 0,72 | **0,12** | | |
| **Yalnızca kalıp dalgalı, içinde olay** | 0,42 | **0,03** | %95 | **%68** |
| Saatlik iş | 0,10 | 0,01 | | |
| 10 dakikalık olay, dağıtımdan sonra geçici artış, trafik sabitken artan oran | ≤ 0,02 | ≤ 0,02 | %95–100 | %95–100 |
| Bir dakikalık patlama | 0,01 | 0,01 | %91 | %91 |

Bedel tek yerdedir: kayıtları zaten kümeler hâlinde gelen bir kalıpta, o kümelerin yüksekliğindeki bir olay artık
zayıf denir. Öteki durumlarda bulunan olaylar en çok iki puan değişir. Saatlerce süren kritik durumun %70'i
ve iki saatte yavaşça yükselmenin neredeyse hepsi bu etiketle güçlü denmeden kalır: logun büyük bölümünü kaplayan
bir sorun olağan seviyenin kendisi olur, medyan yükselir, sıçrama kalmaz. Onları [süren artışlar](#süren-artışlar)
bulur.

Tepeler yalnızca dalgalı bir kalıpta, sınanacak bir artışı varsa ölçülür. Bilerek kurulan en kötü durumda (30
günlük log, 1 dakikalık 43 200 dilim, her dakika dalgalanan beş kalıp) rapor 0,35 saniyeden 0,41 saniyeye çıktı
(yerel, 7 koşunun en hızlısı). `--ani-artis` verilmeyince hiçbir şey hesaplanmaz.

Yöntem dört zor dalga türünde de denendi (gamma dağılımlı, daha sert, saatlerce süren yavaş dalgalar ve
rastgele kümeler; hepsi kalıbın kendi dalgası, yarısında olay var). Olağan bir logu temsil etmezler. Sayısal
sabitler bunlara göre seçilmedi, ama tepelerin hangi tabana göre ölçüleceği seçilirken sonuçlarına bakıldı; bu
yüzden tam bağımsız bir sınav değildir. Aşağıdaki tohumlar yenidir:

| Dilim | Doğruluk, önce | sonra | Bulunan, önce | sonra | Yanlış güçlü, önce | sonra |
|---|---:|---:|---:|---:|---:|---:|
| 1 dk | %42 | **%85** | %66 | %49 | 0,50 | **0,05** |
| 5 dk | %35 | **%81** | %85 | %52 | 0,79 | **0,06** |
| 10 dk | %35 | **%80** | %87 | %54 | 0,81 | **0,07** |

Yanlışlar on kat azalır, ama böyle kalıplarda gerçek olayların yarısı güçlü denmez. %5'in altında yanlış, ilk
tablodaki karışım için ölçülmüş bir sonuçtur; her log için bir güvence değildir. Gerçek bir Laravel logunda
ölçülmedi. Bir olay INFO kayıtlarını da on katına yakın çoğaltıyorsa hatanın artışı "trafikle birlikte" sayılabilir.
Bu yüzden zayıf artışlar da listede durur ve `--hata-ver ani-artis` ikisini de sayar.

Benzetimdeki hesap, 486 log ve dilim çiftinde programın kendi etiketleriyle karşılaştırıldı: hepsi aynı.

### Süren artışlar

Sıçrama kuralı bir dilimi bütün logun medyanıyla karşılaştırır. Bu yüzden üç tür olayı göremez: logun yarısından
çoğunu kaplayanı, yavaşça yükseleni ve hiçbir dilimde 6 kayda ulaşmadan saatlerce süreni. Bunlar ayrıca aranır ve
aynı listeye yazılır. On iki saatlik yapay bir logda:

```text
$ veylog --ani-artis 1 --ilk 3 gun.log
...
Ani artışlar (WARNING ve üstü, 1 dakikalık 720 dilim, puan > 3,5): 3 (3 güçlü)
  zirve  olağan  puan  seviye     ilk       son       kalıp
     12       0   8,1  ERROR      11:20:40  11:20:51  Ödeme reddedildi
                                                      artış: 11:20–11:21 arası 12 kayıt; güçlü
      1       0   7,4  WARNING    18:00:30  19:58:30  Stok servisi yavaş
                                                      artış: 18:00–19:59 arası 119 dilimde 60 kayıt, zirve 18:00–18:01; güçlü (süren artış, logun sonunda hâlâ var)
      1       0   6,1  ERROR      14:00:20  16:57:20  Kargo servisi yanıt vermedi
                                                      artış: 14:00–16:58 arası 178 dilimde 60 kayıt, zirve 14:00–14:01; güçlü (süren artış)
```

Kargo hatası üç dakikada bir yazılmış: hiçbir dakikası sıçramaz, ama üç saat sürmüş. `olağan` süren artışta
kalıbın bütün logdaki medyanı değil, artışın hemen öncesinde dilim başına düşen kayıttır. `puan`, en belirgin
bölümündeki kayıtların öncesine göre beklenenden kaç standart sapma çok olduğudur. Süren bir artış hep güçlüdür:
koşulları sağlamayan yazılmaz. En az yarısı güçlü sıçramalardan oluşan bir artış da ikinci kez yazılmaz.

**Arama.** Tek dilimlere değil, art arda dilimlerin toplamına bakılır. 4, 8, 16… dilimlik pencereler (en çok 128
dakika ve logun sekizde biri) kalıbın kaydı olan her dilimde başlatılır ve hemen önlerindeki tabanla karşılaştırılır.
Taban bir saat (en az 12 dilim) ya da pencerenin iki katıdır, hangisi uzunsa; logun başında kısalabilir. Trafik
bilinmiyorsa pencere en çok 32 dakikadır ve kendisi kadar önceki süreyi de ikiye katlamalıdır: günün yavaşça
yoğunlaşması bir olay değildir. İş, kalıbın kaydı olan dilim başına en çok altı penceredir; boş dilimler gezilmez.

**Sınama.** Pencerede *a*, tabanında *b* kayıt varsa ve kalıbın sıklığı değişmediyse, *a + b* kaydın her biri
pencereye p = k·w / (k·w + u) ihtimalle düşer (*w* ve *u* pencerenin ve tabanın dilimleri, *k* ≥ 1 trafiğin kaç
katına çıktığı). *a*, binom dağılır; [karşılaştırmanın testi](#tesadüf-mü) de budur. Pencerede en az 10 kayıt ve
beklenenin en az iki katı bulunmalı, P(X ≥ a) de %1 / (dilim sayısı × pencere uzunluğu sayısı)'nın altında
kalmalıdır.

*Kanıtlanan:* kayıtları birbirinden bağımsız gelen ve sıklığı değişmeyen bir kalıpta, bütün logda tek bir yanlış
süren artış bulma ihtimali en çok %1'dir. Koşullu test kesindir, kalıbın gerçek sıklığını bilmek gerekmez; sınır
bakılabilecek pencerelerin sayısına bölündüğü için toplamları %1'i geçmez (birleşim sınırı); geri kalan her koşul
yalnızca eler. *Kanıtlanmayan:* kümeler hâlinde gelen ya da gün içinde inip çıkan kayıtlarda bu sınır geçerli
değildir. Aşağıdaki üç koşul onlar içindir, etkileri ölçülmüştür:

- *Dalga.* Komşu iki öbeğin sayıları *a* ve *b* ise (a − b)² / (a + b)'nin ortalaması bağımsız kayıtlarda 1'dir
  (Allan oranı). Logun öbür bölümlerinde bundan büyükse sayılar ona bölünür; belirgin büyükse pencere, logun öteki
  parçalarının aynı uzunluktaki tepelerini de (Gumbel) aşmalı ve benzeri en çok beş parçada görülmelidir. Ölçü
  artışın kendi yükselişini ve inişini saymaz: saatlerce süren bir olay kendini dalga gösteremez.
- *Günlük iş.* Önceki ve sonraki üçer günün aynı saatinde benzer bir yükselme varsa (sorulabilen en az iki günün üçte
  ikisinde) yazılmaz.
- *Sessizlik.* Bütün logun sustuğu uzun aralıklar (gece kapanan bir uygulama) zamandan çıkarılır: sabahın ilk saati
  gecenin boşluğuyla değil, önceki akşamla karşılaştırılır.

**Başı ve sonu.** Pencere yalnızca yeri gösterir. Artışın başı ve sonu, Poisson olabilirliği en yüksek olan
kesittir; değen artışlar birleşir. Süren bir artışı bitmiş sanıp aramayı erken bırakma ihtimali bütün logda en çok
%1'dir (Ville eşitsizliği; artışın sıklığı doğru kestirildiyse). Logun sonundaki düşüş belirgin değilse `logun
sonunda hâlâ var` yazılır.

**Ölçüm.** Yöntemin seçiminde hiç bakılmamış tohumlarla, her durum 120 yapay log (bir haftalıkların 1 dakikalık
dilimi 42). "Önce", yalnızca güçlü sıçramalar; "sonra", süren artışlarla birlikte (yavaşça yükselen durum ilk üç
satırın bulunanlarında yine sayılmadı):

| Loglar | Dilim | Doğruluk, önce | sonra | Bulunan, önce | sonra | Yanlış (log başına), önce | sonra |
|---|---|---:|---:|---:|---:|---:|---:|
| Yukarıdaki 19 durum | 1 dk | %96,7 | %96,5 | %75,4 | **%97,2** | 0,016 | 0,024 |
| | 5 dk | %98,2 | %98,1 | %88,1 | **%96,3** | 0,009 | 0,012 |
| | 10 dk | %97,8 | %98,0 | %84,9 | **%92,3** | 0,011 | 0,012 |
| Uzun süren olaylar, 13 durum | 1 dk | %97,0 | %98,8 | %20,5 | **%88,7** | 0,006 | 0,008 |
| | 5 dk | %98,5 | %99,4 | %30,0 | **%85,1** | 0,004 | 0,004 |
| | 10 dk | %98,4 | %99,2 | %40,5 | **%80,5** | 0,005 | 0,005 |
| Bir haftalık loglar | 1 dk | %75,0 | %96,5 | %3,6 | **%96,4** | 0,003 | 0,010 |
| | 5 dk | %90,9 | %97,8 | %16,7 | **%92,5** | 0,005 | 0,006 |
| | 10 dk | %97,4 | %98,2 | %31,3 | **%87,9** | 0,002 | 0,005 |
| Dört zor dalga türü | 1 dk | %83,8 | %77,1 | %47,5 | %55,8 | 0,051 | 0,095 |
| | 5 dk | %77,4 | %74,4 | %53,5 | %55,8 | 0,078 | 0,097 |
| | 10 dk | %72,6 | %69,9 | %51,9 | %53,5 | 0,098 | 0,116 |

Olay türüne göre bulunanlar (1 / 5 / 10 dakikalık dilim, %):

| Olay | Önce | Sonra |
|---|---|---|
| İki saatte yavaşça yükselir | 2 / 6 / 23 | 100 / 100 / 100 |
| Yarım saatte yükselip saatlerce kalır | 8 / 19 / 20 | 100 / 100 / 100 |
| Dört saatte yükselip kalır | 1 / 0 / 3 | 100 / 78 / 78 |
| Saatlerce süren kritik durum | 19 / 22 / 23 | 100 / 100 / 100 |
| Üç katına çıkıp logun sonuna kadar sürer | 11 / 21 / 26 | 100 / 100 / 100 |
| Aynısı, logda INFO yok | 15 / 23 / 26 | 76 / 71 / 26 |
| 2,5 katına çıkar, 3 saat | 37 / 55 / 80 | 98 / 94 / 98 |
| 2,5 katına çıkar, 1 saat | 37 / 55 / 78 | 77 / 81 / 87 |

Bulunan olayın başı ve sonu ortancada tam yerindedir; artışların %90'ında sonun yanılgısı 1 dakikalık dilimlerde
6, 5 dakikalıkta 20 dakikayı geçmez. Logun sonuna kadar süren 540 olaydan 511'ine `logun sonunda hâlâ var`
yazıldı. Düz ya da gün içinde inip çıkan, olaysız loglarda (durum başına 1.000 log) kalıpların en çok %2,0'sinde
yanlış bir süren artış çıktı; logda INFO yoksa en çok %3,8'inde, trafiği üç saatte bir yarısı kadar inip çıkan
bir logda dakikada 9 hata yazan kalıpta %6,7'sinde. Dalgalı kalıplarda bedel açıktır: 1 dakikalık dilimlerde
yanlışlar 0,05'ten 0,10'a çıkar, bulunan olaylar 8 puan artar.

Program, aynı hesabı bağımsız yazılmış bir benzetimle 4.700 log ve dilim çiftinde karşılaştırılarak denetlendi:
başları, sonları, olağan seviyeleri, puanları ve sürüp sürmedikleri aynı. Süre: 200 MB'lık olağan ve 100 MB'lık
sel logunda ölçülebilir bir fark çıkmadı. Bilerek kurulan en kötü durumda (30 günlük, 35 MB'lık log, 1 dakikalık
43.200 dilim, her dakika dalgalanan beş kalıp) rapor 0,88 saniyeden 1,11 saniyeye çıktı (yerel, 7 koşunun en
hızlısı). `--ani-artis` verilmeyince hiçbir şey hesaplanmaz.

### Denenen öteki yöntemler

Yukarıdaki 19 durum, aynı tohumlar; doğruluk / bulunan / F1:

| Yöntem | 1 dk | 5 dk | 10 dk | |
|---|---|---|---|---|
| Medyan + MAD, etiketsiz | 18 / 87 / 30 | 21 / 93 / 35 | 31 / 92 / 46 | Birinci adım; etiketin elediği artışlar |
| Ortalama + 3σ (Welford) | 40 / 100 / 57 | 31 / 100 / 47 | 38 / 100 / 55 | Ortalama yavaş değişir, bütün gün alarm |
| EWMA (üstel düzeltme) | 12 / 86 / 21 | 30 / 99 / 46 | 50 / 97 / 66 | Seyrek kalıpta her kayıt sapma |
| CUSUM (Poisson) | 16 / 100 / 28 | 28 / 97 / 44 | 40 / 93 / 56 | Trafikle artışı ve saatlik işi olay sayar |
| Page-Hinkley | 66 / 99 / 79 | 62 / 94 / 75 | 61 / 89 / 72 | Günde 2–9 yanlış alarm |
| Kayan medyan + MAD | 20 / 77 / 31 | 26 / 97 / 41 | 38 / 96 / 54 | |
| ADWIN benzeri | 71 / 90 / 79 | 67 / 49 / 56 | 60 / 17 / 27 | Uzun dilimlerde veri yetmiyor |
| Uyarlanan eşik (DSPOT) | 54 / 78 / 63 | 47 / 65 / 54 | 46 / 67 / 54 | Kuyruk modeli küçük tam sayılara oturmuyor: düz logda da günde 0,7 yanlış |
| Yerel Poisson, Bonferroni | 16 / 87 / 27 | 21 / 99 / 35 | 40 / 95 / 56 | |
| Yerel Poisson, Benjamini–Hochberg | 11 / 88 / 20 | 18 / 99 / 31 | 34 / 94 / 50 | |
| Yerel negatif binom, Bonferroni | 40 / 70 / 51 | 54 / 90 / 67 | 70 / 91 / 79 | Dalgayı tek saatten ölçer; kısa pencerede oynak |
| Yerel negatif binom, Benjamini–Hochberg | 32 / 69 / 44 | 47 / 91 / 62 | 67 / 91 / 77 | |
| Etiket, dalganın tepelerine bakmadan | 90 / 76 / 82 | 88 / 91 / 90 | 92 / 87 / 90 | Trafik, quasi-Poisson, alışkanlık |
| Güçlü sıçramalar | 97 / 75 / 85 | 98 / 88 / 93 | 98 / 85 / 91 | Gumbel tepeleriyle |
| Yalnızca süren artışlar | 99 / 95 / 97 | 100 / 87 / 93 | 100 / 77 / 87 | Bir iki dilimlik patlamayı göremez |
| **Seçilen: ikisi birlikte** | **97 / 97 / 97** | **98 / 96 / 97** | **98 / 92 / 95** | |

Öteki yöntemlerin sabitleri bu loglara göre ince ayarlanmadı, sonuçları kaba bir karşılaştırmadır. Çoklu sınama
düzeltmesini gevşetmek (Benjamini–Hochberg) hiçbir dilimde kazandırmadı: yanlışların çoğu eşikten değil, dalgalı
kalıplardan, saatlik işlerden ve trafikten gelir. Mevsimsel taban (haftanın aynı saati) denenmedi: bir haftadan
uzun log ister. Dalganın tepelerini parçanın tek bir medyanına göre ölçmek saatlerce süren dalgaları gözden
kaçırdı.

Seçilen yöntem bilinen parçaların Veylog'a uyarlanmış birleşimidir: medyan ve MAD, quasi-Poisson, Bonferroni,
maruziyete göre oranlama, parça tepelerine Gumbel uydurma; süren artışlarda koşullu binom testi
([Krishnamoorthy ve Thomson, 2004](https://userweb.ucs.louisiana.edu/~kxk4695/JSPI-04.pdf)), katlanan pencereler
([Zhu ve Shasha, 2003](https://cs.nyu.edu/~shasha/papers/burst.pdf)), Allan oranı
([Lowen ve Teich](https://arxiv.org/pdf/adap-org/9709006); serbestlik derecesi
[NIST SP 1065](https://tf.nist.gov/general/pdf/2220.pdf)), en yüksek puanlı aralık
([Karlin ve Altschul, 1990](https://pmc.ncbi.nlm.nih.gov/articles/PMC53667)) ve Ville eşitsizliği.

### Yalnızca WARNING ve üstü

INFO ve DEBUG kayıtları çoğu zaman trafikle birlikte gün içinde inip çıkar ve tek bir olağan
seviye bunu açıklayamaz. Gerçekçi bir logda bu sınır kaldırılınca 14 yanlış artış daha çıktı.
Hepsi yoğun saatlerdeki "Kullanıcı giriş yaptı" ve "Sipariş oluşturuldu" dakikalarıydı; biri
gerçek ödeme arızasının bile önüne geçti.

Seviyeye kalıp satırının değil her kaydın kendisine bakılır. Drain tek kelimesi farklı iki
mesajı birleştirebilir: `Kullanıcı 7 giriş yaptı` (INFO) ile `Kullanıcı 7 giriş yapamadı`
(WARNING) `Kullanıcı <SAYI> giriş <*>` kalıbında buluşur ve satırın seviyesi WARNING olur.
Satırın kayıtlarının hepsi sayılsaydı INFO trafiğinin her yoğun anı bir WARNING artışı gibi
görünür, gerçek bir WARNING patlaması da INFO'ların yükselttiği olağan seviyenin altında
kalabilirdi.

### Gerçekçi bir günde

Yöntem, Laravel 13.38 ile üretilen bir günlük log üzerinde denendi. Log uydurma bir
e-ticaret gününü anlatır; kayıtları Laravel'in kendisi yazar ve istisnalar gerçekten
fırlatılır (HTTP zaman aşımı, PDO bağlantı hatası, phpredis, PHP uyarısı). Trafik gece düşük,
gündüz yüksektir; toplam 3 821 kayıt.

| Olay | `--ani-artis 1` | `--ani-artis 5` |
|---|---|---|
| 03:15 veritabanı yük devri: 40 saniyede 40 hata | ✓ puan 27,0 | ✓ |
| 14:20–14:35 ödeme zaman aşımları, dakikada ~5 hata | ✓ tek parça, 15 dilimde 59 kayıt | ✓ 3 dilimde 59 kayıt |
| Aynı arızanın uyarıları (WARNING), dakikada ~4 | kısmen: 14:30–14:35, 55 kaydın 25'i | ✓ 55 kaydın tamamı |
| 19:42 Redis çöküşü: 2 dakikada 39 CRITICAL | ✓ 2 dilimde 39 kayıt | ✓ |
| 16:00 dağıtımından sonra başlayan kargo hatası, dakikada ~0,3 | yok (şimdi süren artış, aşağıda) | yok (aşağıda) |
| Saat başı stok senkronizasyonu uyarıları (2–4) ve seyrek hatalar | yok | yok |

İki dilim uzunluğunda da yanlış alarm çıkmadı. Uyarılar dakikalık dilimlerde kısmen bulundu:
ilk dokuz dakikada hiçbir dakika 6 kayda ulaşmadı ve 14:29'da hiç kayıt yoktu, çift eşik
orada koptu. Kargo hatası bir sıçrama değil, kalıcı bir seviye değişimidir; onu
`--karsilastir 16:00` yeni çıkanlar arasında gösterir.

Tablo, [süren artışlar](#süren-artışlar) eklenmeden önce ölçüldü ve o log artık yok. Yerine aynı trafikle,
16:00'dan sonra dakikada ortalama 0,3 kez yazılan bir hatayla 300 yapay gün üretildi: sıçrama kuralı hatayı 1
dakikalık dilimlerle hiç, 5 dakikalıkla günlerin %5'inde güçlü buluyordu; süren artışlarla %100'ünde ve
%97'sinde bulunuyor, başı ortancada 2 ve 0 dakika yanılgıyla.

Geliştirme sırasında yöntem numpy ve scipy ile yazılmış bağımsız bir hesapla karşılaştırıldı:
40 rastgele logda beş dilim uzunluğuyla bulunan 1 635 artışın ve gerçekçi loglardaki
artışların hepsi aynı çıktı. Hesap hızlıdır: 30 günlük, 92 MB'lık bir logda (43 195 dakikalık
dilim) `--ani-artis 1` ile çalıştırma yaklaşık bir saniyede biter.

### Dilim uzunluğu

Dilim, aranan olayın süresine yakın seçilmelidir. Örnek logdaki altı zaman aşımı altı ayrı
dakikaya düşer; dakikalık dilimlerde (`--ani-artis 1`) hiçbir dakika olağanın dışına çıkmaz.
10 dakikalık dilimde ise altısı bir aradadır. Gerçekçi logdaki dört olayın hepsini 5 ve 10
dakikalık dilimler eksiksiz bulur. Dilim uzadıkça yavaş değişimler de artış gibi görünür: 15
dakikalık dilimlerde kargo hatasının seviye değişimi, 60 dakikalık dilimlerde ayrıca gündüz
saatlerinde sıklaşan bir hata listeye girer. Kısa arızalar için 1–10 dakika iyi bir
başlangıçtır.

Süren artışlar için 1–5 dakika en iyisidir. En kısa pencere 4 dilim, en uzunu 128 dakika olduğu için 32
dakikadan uzun dilimlerde aranmazlar; logda INFO ve DEBUG yoksa (en uzun pencere 32 dakika) 8 dakikadan uzunlarda.
Log ayrıca en az 32 dilim olmalıdır.

### Sıra ve sınırlar

- Puanı en yüksek artış başta gelir; puanlar eşitse önce başlayan. Etiket sırayı değiştirmez.
  `--ilk` bu bölüme de uygulanır: başlıktaki güçlü sayısı görünenlerden çoksa kalanlar `--hepsi`
  iledir.
- Olağan seviyeyi ölçmek için log en az 10 dilim sürmelidir. Daha kısaysa artış aranmaz ve
  bölüm bunu söyler; bu bir hata değildir, çıkış kodu 0'dır. Örnek logda `--ani-artis 120`:
  `Ani artışlar (WARNING ve üstü, 120 dakikalık 6 dilim): olağan seviyeyi ölçmek için en az 10 dilim gerekir`
- Dilim 1 ile 1440 dakika (bir gün) arasında olabilir; bunun dışındaki bir değer kullanım
  hatasıdır (çıkış kodu 2).

Dilimlerin başı ve sonu yazılırken saniyeden tarihe geri dönülür. Bunun için yine Hinnant'ın
algoritmalarından, bu kez ters yöndeki
[`civil_from_days`](https://howardhinnant.github.io/date_algorithms.html) kullanılır. Test,
dört basamaklı yılların 3,6 milyon gününün her birini gidip geri dönerek denetler.

Twitter, bulut altyapısındaki ölçümlerde anormallik bulmak için benzer bir yöntem kullandı
([Vallis ve ark., 2014](https://usenix.org/system/files/conference/hotcloud14/hotcloud14-vallis.pdf);
açık kaynak [AnomalyDetection](https://github.com/twitter/AnomalyDetection) paketi). O da
ortalama ve standart sapma yerine medyan ve MAD kullanır, ama önce günlük ve haftalık döngüyü
seriden çıkarır. veylog döngüyü çıkarmaz; bu yüzden yalnızca WARNING ve üstüne bakar ve uzun
dilimlerde dikkat ister ([sınırlamalar](sinirlamalar.md)).

## Düzenli tekrarlayan hatalar

Her gece 03:00'te gelen bir hatanın nedeni ziyaretçilerin yaptıklarında değil, o saatte çalışan iştedir. Günde bir
kayıtla hiçbir dilimde sıçramaz, `--ani-artis` onu görmez. `--duzenli`, tablodaki her satırın WARNING ve üstündeki
kayıtlarında böyle bir düzen arar ([ornekler/zamanlayici.log](../ornekler/zamanlayici.log)):

```text
$ veylog --duzenli ornekler/zamanlayici.log
...
Düzenli tekrarlayan hatalar (WARNING ve üstü, en uzun dönem 1 gün): 2
  adet  seviye     ilk             son             kalıp
     7  ERROR      10-19 03:00:06  10-25 03:00:04  Yedek diske yazılamadı: No space left on device
                                                   düzen: her gün, 03:00; 7 turda 7 kez
                                                   konum: app/Console/Commands/GeceYedegi.php:38, handle() (RuntimeException)
    30  WARNING    10-24 00:07:04  10-25 23:07:02  Stok servisi yanıt vermedi, eski stoklar kullanılıyor
                                                   düzen: her saat, :07; 48 turda 30 kez
```

`48 turda 30 kez`: hatanın ilk ve son görüldüğü saatler arasındaki 48 saatin 30'unda, yedinci dakikada bir kayıt var.
Satırın bütün kayıtları bu işten gelmiyorsa payları da yazılır: `kayıtlardaki payı %62`. `en uzun dönem`, logun
süresinin yettiği en uzun dönemdir: bir düzen en az üç turda görülmelidir, bir haftalık bir logda haftada bir gelen
bir hata aranamaz.

### Kayıtlar değil, çalışmalar

Bir iş her çalıştığında bir kayıt da yazabilir, iki yüz kayıt da. Kayıtların sayısı ya da arka arkaya gelen iki
kaydın arası bu yüzden düzeni göstermez. veylog önce kayıtları *çalışmalara* böler: aralarındaki boşluk, denenen
dönemin yirmide birini (bir de dörtte birini) geçmeyen kayıtlar tek bir çalışmadır. Çalışmanın başladığı anın dönem
içindeki yeri onun *evresidir*: 03:02'de başlayan bir çalışmanın bir günlük dönemdeki evresi 03:02'dir. Gelişigüzel
gelen hataların evreleri dönemin her yerine dağılır, zamanlanmış bir işinkiler dar bir pencerede toplanır.

### Sınama

Bir zamanlayıcının her saat ya da her gün aynı anlara kurabildiği 20 dönem denenir: 1, 2, 3, 4, 5, 6, 10, 12, 15, 20
ve 30 dakika; 1, 2, 3, 4, 6, 8 ve 12 saat; bir gün; bir hafta. Her dönemde, genişliği 3 saniyeden 4 saate kadar
(dönemin en çok dörtte biri) 11 pencereden en çok çalışmanın başladığı yer bulunur. *R* çalışmanın *k*'sı aynı
penceredeyse, çalışmalar saatten bağımsız başlarken bunun olma ihtimali en çok

```text
R · exp(−(R−1) · KL((k−1)/(R−1) ‖ p))        p = D · pencere / dönem
KL(q ‖ p) = q · ln(q/p) + (1−q) · ln((1−q)/(1−p))
```

kadardır (Chernoff sınırı; *D* aşağıda). Bu ihtimal, bir satır için yapılan 268 sınamanın ve sınanan satırların
sayısıyla çarpılınca da %1'in altında kalıyorsa satır düzenlidir. Yani hataları gelişigüzel gelen bir logda **tek bir
satıra bile düzenli deme ihtimali en çok %1'dir**. İspatı ve hangi koşulda geçerli olduğu
[matematik raporundadır](ALGORITMA-MATEMATIK-RAPORU.md#düzenli-tekrarlayan-hatalar-duzenlirs).

İhtimal küçük olsa da üç şart daha aranır:

| Şart | Olmasaydı |
|---|---|
| En az 3 turda görülür | İki kez aynı saatte gelmek bir düzen sayılırdı |
| Çalışmaların en az yarısı düzene uyar | Gün boyu gelen bir hatanın onda biri bir işten geliyor diye bütününe "her saat" denirdi |
| İlk ve son görüldüğü tur arasındaki turların en az dörtte birinde vardır | Her gün 03:02'de gelen hata, "her saatin ikinci dakikasında" da gelir: 24 saatin birinde |

Birden çok dönem uyuyorsa (her saatin işi iki saatte bir de görünür) en çok çalışmayı ve turu açıklayan, eşitse en
kısası yazılır.

Bir düzenin görülmesi için kaç çalışma gerektiği, işin başlama saatinin ne kadar oynadığına bağlıdır. 50 satırlık bir
logda, satırın bütün çalışmaları düzene uyuyorsa (parantezde yarısı uyuyorsa):

| İş | 2 saniye oynar | 1 dakika | 10 dakika |
|---|---:|---:|---:|
| 5 dakikada bir | 5 (13) | | |
| Her saat | 4 (9) | 7 (23) | 19 (639) |
| Her gün | 3 (7) | 4 (9) | 6 (19) |
| Her hafta | 3 (5) | 4 (7) | 4 (11) |

### Günün her saati aynı değildir

Gelişigüzel gelen hatalar da günün saatlerine eşit dağılmaz; bu yüzden düzenli sanılabilirler. İki önlem vardır:

- **Trafik.** *D*, evrelerin bir pencerede ortalamanın en çok kaç katı sık olabileceğidir. Logun öteki kayıtları o
  saatlerde ortalamanın kaç katıysa, *D* onun bir buçuk katıdır (en çok 9). Altı saatten kısa dönemlerde en az 1,5,
  uzunlarda en az 3'tür.
- **Açılış.** Yalnızca mesai saatlerinde kullanılan bir sitede sık görülen bir hatanın her günkü ilk kaydı 09:00'dan
  hemen sonradır. Bu, 09:00'da çalışan bir iş değildir. Bir işin kayıtları kısa sürede biter; çalışmaları dönemin onda
  birinden (bir günde 2,4 saatten) uzun süren bir satırda *p*, site tam pencerenin başında açılsaydı satırın ilk
  kaydının pencereye düşme ihtimalinden küçük alınmaz.

### Saate bağlı olmayan işler

Bitince 90 saniye bekleyip yeniden çalışan bir döngü her turda biraz kayar: evreleri dağılır, ama çalışmaların arası
hep aynıdır. Saate bağlı bir düzen bulunamazsa art arda başlayan çalışmaların arasına bakılır. Yarısından çoğu
birbirinin %2'si ya da %10'u kadar yakınındaysa, en az sekizi de art arda böyleyse ve bu tesadüf olamazsa rapor
`düzen: yaklaşık 1 dk 31 sn arayla` yazar. Gelişigüzel gelen hatalarda iki kaydın arasının [a, a·(1+g)) içinde olma
ihtimali, hata ne kadar sık gelirse gelsin (1+g)^(−1/g) · g/(1+g)'yi geçmez: g = %2 için %0,7, %10 için %3,5. Bu yolla
en çok üç saatlik aralıklar bulunur.

### Yöntem nasıl sınandı?

Yöntem [bir betikte](../scripts/arastirma/duzenli.mjs) programdan bağımsız olarak bir kez daha yazıldı; aşağıdaki
oranlar onunla, yapay satırlarda ölçüldü. Yanına düzen aramak için yayımlanmış iki yöntemin sade biçimleri kondu: ardışık
kayıtların aralarına ki-kare sınaması (Ma ve Hellerstein) ve özilinti. İkisi de kayıtlara bakar, çalışmalara değil.

**Bulunan düzenler.** 22 tür iş, her birinden 100 satır, 50 satırlık bir logun eşiğiyle:

| İş | veylog | ki-kare | özilinti |
|---|---:|---:|---:|
| Her saat, her seferinde hata | %100 | %100 | %62 |
| Her saat, üç seferde bir hata | %98 | %90 | %11 |
| Her saat, bir de iki katı gelişigüzel kayıt | %94 | %73 | %41 |
| Her saat, 5 dakikaya yayılan 20–200 kayıt | %100 | %0 | %0 |
| Her gece, beş gecenin dördünde | %100 | %0 | %26 |
| Her gece, gündüzü yoğun bir sitede 1–50 kayıt | %100 | %0 | %4 |
| Her gece 02:00 ile 05:00 arasında bir kez, 30 gün | %100 | %100 | %0 |
| Bitince 90 saniye bekleyen bir döngü | %100 | %100 | %0 |
| Her gece 2.000 kayıt, 5–10 saniyede bir | %0 | %0 | %0 |
| 22 işin ortalaması | %95 | %74 | %36 |

Sondan ikinci satır yöntemin sınırıdır: kayıtları her gece saatlerce süren bir iş, o saatte açılan bir siteden ayırt
edilemez ([sınırlamalar](sinirlamalar.md#düzenli-tekrarlayan-hatalar)).

**Yanlış alarmlar.** 17 tür düzensiz satır, her birinden 400 (öteki iki yöntemde 100). Burada eşik daha gevşektir: tek
satırlık bir log, %5. Yöntem 6.800 satırdan birine düzenli dedi:

| Düzensiz satır | veylog | ki-kare | özilinti |
|---|---:|---:|---:|
| Sabit sıklıkta gelen | %0 | %67 | %0 |
| Giderek sıklaşan | %0 | %84 | %0 |
| Gündüz üç kat sık gelen | %0 | %55 | %1 |
| Yalnızca mesai saatlerinde, günde 20–1.000 | %0 | %100 | %65 |
| Yalnızca mesai saatlerinde, ilk saat on kat sık | %0,3 | %100 | %78 |
| Her gün 08:00–22:00 arasında | %0 | %100 | %48 |
| 2–8 arıza, kümeler hâlinde | %0 | %100 | %100 |
| Rastgele gelen, birer dakika arayla yeniden denenen | %0 | %97 | %97 |
| 17 türün ortalaması | %0,01 | %76 | %36 |

**Program ile betik.** 1.200 rastgele logda, bir ile sekiz satır karışık ve logların üçte biri sırasızken program ile betik
5.250 satırın hepsinde aynı düzeni, aynı sayılarla verdi. Düzenli üretilen satırların %94'ü doğru dönemle bulundu; 1.473
düzensiz satırın hiçbirine düzenli denmedi. Bu karışık loglar geliştirme sırasında bir kusur da gösterdi: açılış kuralı,
logda gece de çalışan başka bir şey varsa uygulanmıyordu ve yalnızca mesaide gelen hatalara `her gün, 10:44` gibi saatler
yazılıyordu (1.421 düzensiz satırın 64'ü). Kural artık logun geri kalanına bakmıyor.

**Gerçek bir uygulama.** Kurgusal bir mağazanın Laravel uygulamasında zamanlayıcının çalıştırdığı işlerin loglarında bilinen
dört düzen de bulundu: her saat `:07` (iki satır; 168 saatin 110'unda), her gün 03:02 ve 5 dakikada bir (288 turda 260 kez).
Düzenli gelen bir hatası olmayan bir haftalık logda ise, 27 hata satırından hiçbirine düzenli denmedi. Aynı uygulama artık bilinen
düzenlerle ve bilinen bir sürüm geçişiyle [her koşuda denetlenir](../scripts/bulut/laravel/README.md#düzenler-ve-sürüm-geçişi).

**Bedeli.** 276 MB'lık, 30 günlük, 3 milyon hatalı bir logda rapor 0,9 sn yerine 1,4 sn sürdü; tepe bellek 48 MB'tan
49 MB'a çıktı (yerel, başka işler de çalışırken, yedi koşunun ortancası). Seçenek verilmeyince hiçbir şey hesaplanmaz.

Bölümlerin JSON ve Markdown çıktısı: [çıktı biçimleri](cikti-bicimleri.md).
