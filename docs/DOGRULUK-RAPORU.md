# Doğruluk raporu

28 Aralık 2026. "Önce" her yerde 28 Aralık sabahındaki `main` (`28a3807`), "sonra" aynı günkü değişikliklerin
birleşmiş hâlidir (`a548d33`). 7. bölüme kadar bütün loglar yapaydır; gerçek Laravel'in kurgusal bir uygulamada yazdığı
loglar [6. bölümdedir](#6-gerçek-laravel), açık veri kümelerinden gerçek sunucu logları [7. bölümde](#7-gerçek-sunucu-logları).
Çalışan bir şirketin Laravel logunda ölçüm yapılmadı.

## Özet

| Soru | Önce | Sonra | Hedef | Nerede |
|---|---|---|---|---|
| Seldeki 10.000 nadir hatanın kaçı kendi satırında? | çoğu senaryoda ~1.000 | çoğu senaryoda ≥ 9.997 | %99 | PR 30 |
| INFO selindeki tek CRITICAL görünür mü? | 0 / 2 | 2 / 2 | hepsi | PR 32 |
| Farklı Laravel hataları ayrı satırda mı? (kesinlik) | 0,928 | 0,992 | — | PR 33 |
| "Güçlü" denen ani artışların yanlışı | %40–51 | %2,3–2,9 | < %5: ulaşıldı, yapay loglarda | PR 31, 48 |
| Saatlerce süren olayların kaçı bulunuyor? | %21–41 | %81–89 | — | süren artışlar, [bölüm 4](#4-ani-artışlar) |
| Gerçek Laravel'in yazdığı 29 hata kaç satır? | — | 29–36 | 29 | 31 Aralık, [bölüm 6](#6-gerçek-laravel) |
| Gerçek bir sitenin 178.939 isteği kaç satır? | 22 | 429 | — | 2 Ocak 2027, [bölüm 7](#7-gerçek-sunucu-logları) |

## 1. Nadir hatalar

Bulut, `dogruluk-202612281739-1d913c`, `46537fc` (PR 29–33 birlikte, inceleme düzeltmeleriyle). 200.000 kayıtlık sel; hata kendi satırında ve
doğru sayıyla duruyorsa "korunan" sayılır. 61 senaryonun hiçbirinde gerileme yok. Dar ve geniş, üretecin iki
sel biçimidir. 200 ve 1.000 hatada sonuçların hepsi en az %99,5'tir; tablo zor olanı, 10.000 hatayı gösterir.

| Sel → nadir hata | Dar: önce | sonra | Geniş: önce | sonra |
|---|---:|---:|---:|---:|
| INFO → CRITICAL | 1.003 | **9.998** | 10.000 | 10.000 |
| INFO → ERROR | 504 | **9.999** | 9.912 | 10.000 |
| ERROR → ERROR | 1.052 | **10.000** | 10.000 | 10.000 |
| ERROR → CRITICAL | 1.003 | **9.998** | 10.000 | 10.000 |
| CRITICAL → CRITICAL | 1.052 | **10.000** | 10.000 | 10.000 |
| Sürekli değişen kalıplar | 745 | **10.000** | 2.553 | **9.997** |
| Çok sayıda tekil hata | 1.099 | **10.000** | 10.000 | 10.000 |
| Bozuk satırlar | 1.004 | **9.999** | 10.000 | 10.000 |
| Çok satırlı yığın izleri | 1.003 | **1.003** | 10.000 | 10.000 |
| Bellek sınırı dolu | 1.098 | **2.203** | — | — |

Son iki satırda hedefe ulaşılmadı: mesajlara bellek bütçesinde yer kalmıyor. Kayıtlar kaybolmaz, ortak bir
satırda sayılır.

Bedeli: bu sellerde tepe bellek 2–22 MB (%0,3–9,9) artıyor, süre −0,03 ile +0,11 sn arasında değişiyor (tek koşu). Aynı koşuda 888 birim testi,
210 laboratuvar testi ve tam doğruluk profili geçti.

## 2. Tek kritik hata

| Durum | Önce | Sonra |
|---|---|---|
| Kısa, hep değişen INFO selinde iki CRITICAL | 0 / 2 | 2 / 2 |
| Aynısı ERROR selinde | 0 / 2 | 1 / 2 |
| Uzun bir mesajın tek kelimesi farklı olan önemli hali | ayrılmaz | ayrılmaz |
| Benzersiz ERROR selinde bir kez görülen ERROR | ayrılmaz | ayrılmaz |

Bu yüzden "hiçbir kritik hata kaybolmaz" denemez.

### Kendi seviyesindeki selde

30 Aralık'ta ölçütler yenilendi. Yerel, 60.000 kayıtlık WARNING selleri; kendi satırını bulan nadir WARNING'ler:

| Sel | Nadir hata | Önce | Sonra |
|---|---|---:|---:|
| Bütün kelimeleri benzersiz | mesajına ad yazan 20 hata | 0 | **20** |
| | iki kez görülen 4.000 hata | 0 | **728** |
| | bir kez görülen 200 hata | 0 | 0 |
| Kelimelerinin yarısı sabit | mesajına ad yazan 20 hata | 0 | **20** |
| | iki kez görülen 4.000 hata | 0 | **1.645** |
| | bir kez görülen 4.000 hata | 0 | **710** |

Seçilenler mesajların %5'ini aşınca satırları orantılı azalır; 4.000 hatanın hepsi bu yüzden görünmez. Kanıtlar, öteki
seller ve sınırlar: [tasarım](plans/AYNI-SEVIYE-SEL-TASARIMI.md#ölçütlerin-yenilenmesi).

### Yeri aşan sayıda hatada

Ayrılan yer rapor başına bir kez görülen 10.000, tekrar eden 50.000 satırdır; bir kez görülen ERROR'larda küme başına
500. Bunları aşan bir grup eskiden hiç açılmazdı, şimdi artan yeri paylaşır. Yerel, benzersiz kelimeli INFO seli; kendi
satırını bulan hatalar:

| Selin içindeki farklı hatalar | Önce | Sonra |
|---|---:|---:|
| bir kez görülen 900 ERROR | 900 | 900 |
| bir kez görülen 1.100 ERROR | 499 | **899** |
| bir kez görülen 1.300 ERROR | 500 | **700** |
| bir kez görülen 3.000 ERROR | 500 | 500 |
| bir kez görülen 10.000 CRITICAL | 9.997 | 9.997 |
| bir kez görülen 12.000 CRITICAL | 1.000 | **10.000** |
| bir kez görülen 16.000 CRITICAL | 998 | **5.999** |
| tekrar eden 50.000 ERROR | 49.995 | 49.995 |
| tekrar eden 52.000 ERROR | 499 | **49.003** |
| tekrar eden 70.000 ERROR | 499 | **31.000** |

Sınır aşıldıkça satırlar birden değil, birer birer azalır; iki katında hiçbiri kalmaz. Bulutta 61 senaryonun hiçbirinde
korunan hata azalmadı ya da artmadı (`dogruluk-202612300843-7e0326`, süre ortancası +%0,3, bellek aynı); hız da değişmedi
(`hiz-202612300843-6d8089`, 500 MB olağan logda +%1,6, selde +%0,2, 20 MB'ta komut sayısı +%0,0). Bellek sınırı dolmuşsa
artan yer yoktur: ad kalıbı dar 10.000 hatadan çok satırlı logda 1.003'ünün, sınırdaki logda 2.203'ünün satırı vardır.

## 3. Laravel hata aileleri

23 aile, 85 etiketli hata, 10 tohum, set başına ~11.500 kayıt. Kurallar değerlendirme setine bakılarak seçilmedi.

| Set | Biçim | Kesinlik: önce | sonra | Duyarlılık |
|---|---|---:|---:|---:|
| Geliştirme | satır | 0,9961 | 0,9981 | 1,0 |
| Geliştirme | JSON | 0,9856 | 0,9981 | 1,0 |
| Değerlendirme | satır | 0,9281 | 0,9915 | 1,0 |
| Değerlendirme | JSON | 0,9296 | 0,9917 | 1,0 |

Hâlâ birleşen: istisnası olmayan mesajlardaki durum kodları (`HTTP 404 for order 5` ile `HTTP 500 for order 5`). Bunu
ayıran deneysel ayar (`semantic_codes`) işlemci süresini %14 artırdı (yerel, 250 MB) ve değerlendirme setinde
yeni bir hatayı ayırmadı; bu yüzden kapalı kaldı.

## 4. Ani artışlar

Günlük yapay loglar, her dilim uzunluğu için 2.280 log.

| Dilim | Güçlü denenlerin yanlışı: ilk | PR 31 | PR 48 | Bulunan olay: ilk | PR 31 | PR 48 |
|---|---:|---:|---:|---:|---:|---:|
| 1 dk | %40 | %8–10 | **%2,6** | %78 | %75–76 | %75 |
| 5 dk | %51 | %12–13 | **%2,9** | %91 | %90–91 | %88 |
| 10 dk | %44 | %9–10 | **%2,3** | %89 | %87–88 | %84 |

PR 31 sütunundaki aralık iki ayrı ölçümdür; ikincisi PR 48 ile aynı loglardadır. PR 48, kendi başına dalgalanan bir
kalıpta artışı kalıbın kendi tepeleriyle [karşılaştırır](karsilastirma-ve-ani-artis.md#güçlü-ve-zayıf-artışlar). Bedeli:
böyle bir kalıptaki gerçek olayların güçlü denenleri %95'ten %68'e indi (5 dakikalık dilim). Bilerek zor seçilmiş
dört dalga türünde yanlış %58–65'ten %15–20'ye, bulunan olay %66–87'den %49–54'e indi.

Bu etiketin göremediği iki olay türü vardı: saatlerce süren (yaklaşık %20'si bulunurdu) ve yavaşça yükselen (%2–23).

**Süren artışlar** (30 Aralık 2026). Tek dilimler yerine art arda dilimlerin toplamına bakan ikinci bir kural onları
bulur; [yöntemi ve kanıtı](karsilastirma-ve-ani-artis.md#süren-artışlar). Yöntemin seçiminde bakılmamış tohumlarla, her
durum 120 log; "önce" PR 48:

| Loglar | Dilim | Yanlış, önce | sonra | Bulunan olay, önce | sonra |
|---|---|---:|---:|---:|---:|
| Yukarıdaki karışım | 1 / 5 / 10 dk | %3,3 / 1,8 / 2,2 | %3,5 / 1,9 / 2,0 | %75 / 88 / 85 | **%97 / 96 / 92** |
| Uzun süren olaylar | 1 / 5 / 10 dk | %3,0 / 1,5 / 1,6 | %1,2 / 0,6 / 0,8 | %21 / 30 / 41 | **%89 / 85 / 81** |
| Bir haftalık loglar | 1 / 5 / 10 dk | %25 / 9,1 / 2,6 | %3,5 / 2,2 / 1,8 | %4 / 17 / 31 | **%96 / 93 / 88** |
| Dört zor dalga türü | 1 / 5 / 10 dk | %16 / 23 / 27 | %23 / 26 / 30 | %48 / 54 / 52 | %56 / 56 / 54 |

Zayıf yan: kayıtları kümeler hâlinde gelen kalıplar. Orada bulunan olay 2–8 puan artarken güçlü denenlerin yanlışı da
3–7 puan arttı. Zayıf denen artışlar listede kalır.

**Gerçek Laravel loglarında** (1 Ocak 2027, `laravel-202701012044-1c0948`): zamanı ve sayısı önceden bilinen yedi artışın
(üç ile on dakikada 20–80 kayıt) yedisi de kendi satırında ve bütün kayıtlarıyla bulundu, başka hiçbir satıra artış denmedi; üç
veritabanında ve iki biçimde aynı. Yedi olay bir oran vermez, oranları yukarıdaki yapay loglar ölçer
([laboratuvar](../scripts/bulut/laravel/README.md#sonuç)).

## 5. Kök neden

Programda yok. [Araştırma](https://github.com/Veysel440/veylog/pull/34): zaman yakınlığından kurulan bağların
yalnızca %19–21'i doğruydu, bu yüzden neden olarak gösterilmeyecek.

## 6. Gerçek Laravel

31 Aralık, bulut, `laravel-202612311821-82e1d0`. Kurgusal bir mağaza gerçek Laravel 13.49 ve Monolog ile çalıştırılır;
mesajları, istisna zincirlerini ve yığın izlerini Laravel, PHP, PDO, Redis istemcisi, Guzzle, Symfony Mailer ve Flysystem
üretir. Her kaydın doğru cevabı yazılırken bilinir. Hiçbir kural bu loglara bakılarak değiştirilmedi.
[Kurulum, senaryolar ve on iki ölçümün tamamı](../scripts/bulut/laravel/README.md).

Nihai değerlendirme seti (29 hata, 5.916 kayıt); SQLite ve MySQL aynı sonucu verdi:

| Ölçü | SQLite ve MySQL: satır | JSON | PostgreSQL: satır | JSON |
|---|---:|---:|---:|---:|
| Kayıt başına gruplama (GA) | 0,997 | 0,993 | 1,000 | 0,997 |
| Kalıp başına gruplama (FGA) | 0,875 | 0,831 | 1,000 | 0,949 |
| Kayıt başına kalıp metni (PA) | 0,996 | 1,000 | 0,996 | 1,000 |
| Kalıp başına kalıp metni (FTA) | 0,929 | 1,000 | 0,929 | 1,000 |
| Kesinlik | 1,0000 | 1,0000 | 1,0000 | 1,0000 |
| Duyarlılık | 1,0000 | 0,9999 | 1,0000 | 1,0000 |
| Yanlış birleşme / yanlış ayrılma | 0 / 1 | 0 / 2 | 0 / 0 | 0 / 1 |
| Tek ya da birkaç kez görülen hata | 2 / 2 | 2 / 2 | 2 / 2 | 2 / 2 |
| Okunamayan satır | 0 | 0 | 0 | 0 |
| `--safe` raporunda görünen gizli değer | 0 / 107 | 0 / 107 | 0 / 107 | 0 / 107 |

**Düzeltmelerden sonra.** Bulunan dört kusurdan üçü düzeldi; `son` setinde, üç veritabanında da yanlış ayrılma ve birleşme kalmadı.
Düzeltmeler bitene kadar bakılmayan üçüncü sette (`kapali`: 27 yeni hata, 4.769 kayıt), önce → sonra:

| Ölçü | SQLite ve MySQL: satır | JSON | PostgreSQL: satır | JSON |
|---|---:|---:|---:|---:|
| GA | 0,706 → 0,968 | 0,664 → 0,968 | 0,719 → 0,971 | 0,658 → 0,971 |
| FGA | 0,433 → 0,686 | 0,247 → 0,686 | 0,593 → 0,746 | 0,275 → 0,746 |
| Yanlış birleşme | 0 → 0 | 3 → 0 | 0 → 0 | 2 → 0 |
| Yanlış ayrılma | 6 → 3 | 11 → 3 | 3 → 2 | 8 → 2 |

Bu set o kusurların türlerini yoklamak için yazıldı; kusurlar orada gerçek bir logdakinden sıktır.
[Tamamı ve kalanlar](../scripts/bulut/laravel/README.md#düzeltmelerden-sonra).

**Düzenler ve sürüm geçişi.** 2 Ocak 2027, `laravel-202701021640-4a00b6`. Beklenen cevaplar loglardan önce yazıldı. `--duzenli`
yeni setteki 8 düzenli hatanın 8'ini (zamanlanmış komutlar adlarıyla ayrılmadan önce 6'sını), öteki setlerdeki 6'nın
hepsini buldu; düzensiz hiçbir hataya düzenli demedi.
`--karsilastir surum` geçişi her logda doğru buldu; değişen 10 hatanın satır biçiminde 10'unu, JSON'da 8'ini doğru listeye koydu,
değişmeyen hiçbirini listelemedi. JSON'daki iki eksiğin nedeni, iki farklı hatanın tek satırda birleşmesidir
([ayrıntısı](../scripts/bulut/laravel/README.md#sonuç)).

Ayar setinde (29 başka hata, 6.280 kayıt) FGA 0,708–0,889, kesinlik 0,9994–1,0000'dır; PostgreSQL'in JSON logunda iki farklı
kolon hatası birleşti. Bölünen hataların nedeni: mesajın değişen bir adla başlaması, `in (?, ?)` listesinin uzunluğu ve
yığın izi yazılmayan JSON'da yeni sürümle kayan satır numaraları.

## 7. Gerçek sunucu logları

2 Ocak 2027, yerel bilgisayar. Altı açık veri kümesi: Loghub'ın [Apache, Linux, Mac, ZooKeeper ve Hadoop
logları](https://zenodo.org/records/8196385) ile bir e-ticaret sitesinin [anonimleştirilmiş erişim
logu](https://zenodo.org/records/18895701). İki kayıt da CC BY 4.0'dır; [Loghub](https://github.com/logpai/loghub) verisini
araştırma ve akademik çalışma için sunar. Dosyalar bu ölçümden sonra silindi, hiçbir yere gönderilmedi; burada yalnızca
sayılar vardır. Kayıtlar, seviyeler ve satır toplamları programdan bağımsız yazılmış bir okuyucuyla sayıldı.

| Log | Dosya | Boyut | Fiziksel satır | Kayıt (ikisi de) | Okunamayan | Rapordaki satır |
|---|---:|---:|---:|---:|---:|---:|
| Apache hata logu | 1 | 5,1 MB | 56.482 | 52.004 | 0 | 31 |
| Linux syslog | 1 | 2,3 MB | 25.567 | 25.567 | 0 | 436 |
| Mac | 1 | 16,9 MB | 117.283 | 107.145 | 0 | 684 |
| ZooKeeper | 1 | 10,4 MB | 74.380 | 74.380 | 0 | 68 |
| Hadoop | 978 | 48,6 MB | 394.310 | 180.897 | 0 | 8.615, 55 raporda |
| E-ticaret erişim logu | 1 | 28,6 MB | 178.939 | 178.939 | 0 | 22 → 429 |

Kayıttan çok olan satırlar yığın izleri ve devam satırlarıdır. Hiçbir logda program çökmedi; aynı log iki kez aynı raporu verdi. Logun
seviye yazdığı dört kümede (Apache, ZooKeeper, Hadoop, erişim logu) seviyeler birebir tuttu.

- **Gruplama.** ZooKeeper'ın her kaydı kendisini yazan sınıfı ve satır numarasını taşır; ikisi doğru cevap sayılırsa GA 0,959,
  FGA 0,679 (84 etiket, 78 kalıp). Öteki loglarda böyle bir cevap yoktur.
- **Arıza bulma.** Hadoop loglarında hangi işe hangi arızanın verildiği bilinir. Hafızası sağlam işlerle doldurulan program, hiç
  görmediği bir WARNING ya da üstünü şu kadar işte bildirdi: ağ kesintisi 7 / 7, dolu disk 6 / 9, kapanan makine 16 / 28.
  Sağlam işler sırayla dışarıda bırakılınca 5 / 11'inde de yeni hata bildirdi: az sayıda sağlam işle doldurulmuş bir hafıza
  arızayı sağlamdan güvenle ayırmaz.
- **Bulunan kusur.** Erişim logundaki 6.679 farklı istek 22 satırda toplanmıştı; bütün `GET`ler `GET <*>` idi. Yüzden fazla farklı
  adresi olan her sitede böyleydi. Düzeltmeyle ([istek adresleri](nasil-calisir.md#istek-adresleri)) 429 satır var ve ilk 20'si
  kayıtların %75'ini taşır. Kurallar uydurma loglarla seçildi ama kusur bu logda görüldü: bu sayı bağımsız bir sınama
  değildir. Adreslerin gerçek rotaları bilinmediği için burada doğruluk da ölçülemez. Öteki beş logun raporu değişmedi
  (Hadoop'ta 978 dosyanın 49'una bakıldı).

Rotası bilinen uydurma sitelerde (16 log, 20.000'er kayıt; ürünler bir klasörde ya da doğrudan kökte), önce → sonra:

| Ürünler | GA | Kesinlik | Duyarlılık | Satır |
|---|---:|---:|---:|---:|
| klasörde | 0,011 → 0,608 | 0,190 → 1,000 | 1,000 → 0,513 | 5 → 105 |
| kökte | 0,012 → 0,592 | 0,190 → 0,927 | 1,000 → 0,649 | 5 → 86 |

Duyarlılığın düşmesi, çok istenen ürünlerin kendi satırlarında kalmasındandır. Önceki 1,000'in anlamı yoktu: her şey tek satırdaydı.
