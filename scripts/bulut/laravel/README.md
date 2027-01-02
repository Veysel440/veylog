# Gerçek Laravel laboratuvarı

Kurgusal bir mağaza, gerçek Laravel ve Monolog ile çalıştırılır; her kaydın hangi hata olduğu, seviyesi ve doğru
kalıbı kayıt yazılırken bilinir. veylog'un raporu bu cevapla karşılaştırılır. Müşteriler, siparişler, parolalar ve
jetonlar uydurmadır. Loglar depoda tutulmaz, test makinesinde üretilir ve iş bitince silinir.

[Elle yazılmış laboratuvardan](../../../tests/data/laravel_lab/README.md) farkı: buradaki mesajları, istisna
zincirlerini ve yığın izlerini tabloya biz yazmıyoruz; onları Laravel, PHP, PDO, Redis istemcisi, Guzzle, Symfony Mailer
ve Flysystem gerçekten üretiyor.

## Nasıl çalışır

    node scripts/bulut/bulut.mjs yeni laravel <test commit'i> <taban commit'i>

1. `composer` Laravel 13.49'u yalnızca o makineye kurar. Uygulamanın iki sürümü yan yana durur
   (`releases/41`, `releases/42`), dağıtım araçlarının bıraktığı gibi; ikincisinde aynı kod üç satır aşağıdadır.
2. `senaryolar.txt`'teki her hata gerçekten oluşturulur: olmayan bir kolon sorgulanır, bozuk JSON dönen bir sunucuya
   istek atılır, belleği yetmeyen bir iş çalıştırılır... Dışarıdaki servisler `laboratuvar/sahte-sunucu.php`'dir;
   makinenin dışına istek gitmez.
3. Saat ilerletilir (`laboratuvar/Saat.php`): yedi gün, dördüncü gün 14:00'te yeni sürüm.
4. Her kayıt üç yere yazılır: `laravel.log` (Laravel'in satır biçimi), `laravel-json.log` (kapsayıcılardaki
   `JsonFormatter`, yığın izi yok) ve `dogru.jsonl` (beklenen grup, seviye, kalıp, zaman ve sürüm).
5. `src/laravel_gercek.rs` logları okumadan rapora kadar bütün zincirden geçirir ve ölçer;
   `--duzenli`, `--ani-artis` ve `--karsilastir surum`un cevaplarını `beklenen.txt` ile karşılaştırır.

Aynısı SQLite, MySQL ve PostgreSQL ile yapılır; mesajları birbirinden farklıdır.

## Senaryolar

`senaryolar.txt`: `set | alan | grup | seviye | önem | kayıt | zaman`. Alanlar: veritabanı, Redis, kuyruk, HTTP, API, PHP,
mail, dosya sistemi, zamanlayıcı, dağıtım, log çağrısı ve olağan akış.

| Zaman | Anlamı |
|---|---|
| `dagilmis 40` | 40 kayıt yedi güne rastgele dağılır |
| `artis 60 2g11:20 5dk` | ikinci gün 11:20'de beş dakikada 60 kayıt |
| `her 60dk 7dk` | her saatin yedinci dakikasında |
| `once 18`, `sonra 40` | yalnızca eski ya da yeni sürümde |
| `once 30, sonra 80` | ikisinde de, ayrı sayılarda |
| `arayla 200 47dk 20sn` | bitince bekleyip yeniden çalışan bir döngü: 47 dakika ile 47 dakika 20 saniye arayla 200 kez |
| `mesai 200` | hafta içi 09:00–18:00 arasında rastgele |

Önem ve zaman, artışların, düzenli tekrarların ve sürüm farkının bilinen cevabıdır. Gruplama ölçüleri onları kullanmaz,
[düzenlerin ve sürüm geçişinin denetimi](#düzenler-ve-sürüm-geçişi) kullanır.

**Üç set.** `ayar` (29 hata, 6.280 kayıt) kurallar geliştirilirken incelenebilir. `son` (29 başka hata, 5.916 kayıt)
yalnızca ölçmek içindi; ilk sonuçları alındıktan sonra ayrıntısına bakıldı. Aşağıdaki kusurlar düzeltilirken bu yüzden
üçüncü bir set yazıldı: `kapali` (27 yeni hata, 4.769 kayıt). Düzeltmelerin kodu bitene kadar sonucuna bakılmadı. Artık
bakıldı: bir kural oradaki bir hataya göre değişirse nihai ölçüm için yeni bir set gerekir.

## İlk sonuç

31 Aralık 2026, `laravel-202612311821-82e1d0`, Laravel 13.49, Monolog 3.14, PHP 8.3. Hiçbir kural bu loglara bakılarak
değiştirilmedi.

| Set | Veritabanı | Biçim | GA | FGA | PA | FTA | Kesinlik | Duyarlılık | F1 | Yanlış birleşme | Yanlış ayrılma |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| ayar | SQLite | satır | 0,978 | 0,889 | 0,978 | 0,889 | 1,0000 | 0,9984 | 0,9992 | 0 | 1 |
| ayar | SQLite | JSON | 0,966 | 0,758 | 0,978 | 0,889 | 1,0000 | 0,9983 | 0,9992 | 0 | 4 |
| ayar | MySQL | satır | 0,978 | 0,889 | 0,978 | 0,889 | 1,0000 | 0,9984 | 0,9992 | 0 | 1 |
| ayar | MySQL | JSON | 0,966 | 0,758 | 0,978 | 0,889 | 1,0000 | 0,9983 | 0,9992 | 0 | 4 |
| ayar | PostgreSQL | satır | 0,978 | 0,889 | 0,948 | 0,839 | 1,0000 | 0,9984 | 0,9992 | 0 | 1 |
| ayar | PostgreSQL | JSON | 0,936 | 0,708 | 0,948 | 0,839 | 0,9994 | 0,9983 | 0,9989 | 1 | 4 |
| son | SQLite | satır | 0,997 | 0,875 | 0,996 | 0,929 | 1,0000 | 1,0000 | 1,0000 | 0 | 1 |
| son | SQLite | JSON | 0,993 | 0,831 | 1,000 | 1,000 | 1,0000 | 0,9999 | 1,0000 | 0 | 2 |
| son | MySQL | satır | 0,997 | 0,875 | 0,996 | 0,929 | 1,0000 | 1,0000 | 1,0000 | 0 | 1 |
| son | MySQL | JSON | 0,993 | 0,831 | 1,000 | 1,000 | 1,0000 | 0,9999 | 1,0000 | 0 | 2 |
| son | PostgreSQL | satır | 1,000 | 1,000 | 0,996 | 0,929 | 1,0000 | 1,0000 | 1,0000 | 0 | 0 |
| son | PostgreSQL | JSON | 0,997 | 0,949 | 1,000 | 1,000 | 1,0000 | 1,0000 | 1,0000 | 0 | 1 |

On iki ölçümün hepsinde: okunamayan satır 0, seviyesi doğru kayıt %100, en çok üç kez görülen hatalardan kendi
satırında duran 2/2, paylaşılabilir raporda (`--safe`) görünen uydurma parola, jeton, kart ve kişisel bilgi 0
(`ayar`da 499, `son`da 107 değer arandı).

GA ve FGA grupların, PA ve FTA kalıp metninin kayıt ve kalıp başına doğruluğudur
([tanımları](../../../docs/accuracy-lab.md#loghub-the-measures-of-other-log-parsers)). Kesinlik ve duyarlılık kayıt
çifti başınadır. FGA'nın düşük, F1'in yüksek olmasının nedeni bölünen hataların az kayıtlı olmasıdır: 29 hatadan
birinin yedi satıra bölünmesi FGA'yı 1,000'den 0,875'e indirir.

## Bulunan kusurlar

| Hata | Ne oluyordu | Neden | Şimdi |
|---|---|---|---|
| `log-stok-az` | altı satıra bölünüyor | mesaj değişen bir adla başlıyor: `Çelik Termos stoğu azaldı: 3 adet kaldı` | duruyor; `--maskele 'URUN=^(.+) stoğu azaldı'` ile tek satır |
| `vt-in-listesi` | yedi satıra bölünüyor (SQLite, MySQL) | `in (?, ?, ?)` listesinin uzunluğu kayıttan kayda değişiyor | düzeldi: [liste tek değer sayılır](../../../docs/nasil-calisir.md#maskeleme) |
| `kuyruk-fatura`, `php-anahtar`, `php-sifir`, `php-enum` | JSON'da ikiye bölünüyor | JSON'da yığın izi yok; yeni sürümde kod üç satır kayınca yer değişmiş görünüyor | düzeldi: [kayan satırlar eşlenir](../../../docs/nasil-calisir.md#satır-değil-fonksiyon) |
| `dagitim-kolon` + `zaman-stok-sorgu` | PostgreSQL ve JSON'da birleşiyor | `column "a" does not exist` mesajında kolonun adı değişken sayılıyor; JSON'da yer de yalnızca `vendor` içinde | düzeldi: [adı konudur](../../../docs/nasil-calisir.md#hata-parmak-izi) |

## Düzeltmelerden sonra

31 Aralık 2026; düzeltmesiz `laravel-202612312004-a2877f`, düzeltmeli `laravel-202612311959-df655a`. Önce → sonra:

| Set | Veritabanı | Biçim | GA | FGA | Kesinlik | Duyarlılık | F1 | Yanlış birleşme | Yanlış ayrılma |
|---|---|---|---|---|---|---|---|---|---|
| ayar | SQLite, MySQL | satır | 0,978 → 0,978 | 0,889 → 0,889 | 1,0000 → 1,0000 | 0,9984 → 0,9984 | 0,9992 → 0,9992 | 0 → 0 | 1 → 1 |
| ayar | SQLite, MySQL | JSON | 0,966 → 0,978 | 0,758 → 0,889 | 1,0000 → 1,0000 | 0,9983 → 0,9984 | 0,9992 → 0,9992 | 0 → 0 | 4 → 1 |
| ayar | PostgreSQL | satır | 0,978 → 0,978 | 0,889 → 0,889 | 1,0000 → 1,0000 | 0,9984 → 0,9984 | 0,9992 → 0,9992 | 0 → 0 | 1 → 1 |
| ayar | PostgreSQL | JSON | 0,936 → 0,978 | 0,708 → 0,889 | 0,9994 → 1,0000 | 0,9983 → 0,9984 | 0,9989 → 0,9992 | 1 → 0 | 4 → 1 |
| son | SQLite, MySQL | satır | 0,997 → 1,000 | 0,875 → 1,000 | 1,0000 → 1,0000 | 1,0000 → 1,0000 | 1,0000 → 1,0000 | 0 → 0 | 1 → 0 |
| son | SQLite, MySQL | JSON | 0,993 → 1,000 | 0,831 → 1,000 | 1,0000 → 1,0000 | 0,9999 → 1,0000 | 1,0000 → 1,0000 | 0 → 0 | 2 → 0 |
| son | PostgreSQL | satır | 1,000 → 1,000 | 1,000 → 1,000 | 1,0000 → 1,0000 | 1,0000 → 1,0000 | 1,0000 → 1,0000 | 0 → 0 | 0 → 0 |
| son | PostgreSQL | JSON | 0,997 → 1,000 | 0,949 → 1,000 | 1,0000 → 1,0000 | 1,0000 → 1,0000 | 1,0000 → 1,0000 | 0 → 0 | 1 → 0 |
| **kapali** | SQLite, MySQL | satır | 0,706 → 0,968 | 0,433 → 0,686 | 1,0000 → 1,0000 | 0,7404 → 0,9983 | 0,8509 → 0,9991 | 0 → 0 | 6 → 3 |
| **kapali** | SQLite, MySQL | JSON | 0,664 → 0,968 | 0,247 → 0,686 | 0,9996 → 1,0000 | 0,7401 → 0,9983 | 0,8505 → 0,9991 | 3 → 0 | 11 → 3 |
| **kapali** | PostgreSQL | satır | 0,719 → 0,971 | 0,593 → 0,746 | 1,0000 → 1,0000 | 0,7407 → 0,9983 | 0,8510 → 0,9992 | 0 → 0 | 3 → 2 |
| **kapali** | PostgreSQL | JSON | 0,658 → 0,971 | 0,275 → 0,746 | 0,9964 → 1,0000 | 0,7404 → 0,9983 | 0,8495 → 0,9992 | 2 → 0 | 8 → 2 |

`kapali`, bulunan dört kusurun türlerini yeni mesajlarla yoklamak için yazıldı: kusurlar orada gerçek bir logdakinden
sıktır, kazanç bu yüzden büyük görünür. Nihai sayı "sonra"dır. Orada kalanlar:

- `kl-tukendi` (7 satır), `kl-sehir` (8 satır): mesaj değişen bir adla başlıyor; bırakılan kusurun kendisi.
- `kv-etiket` (4 satır; SQLite, MySQL): `in (RAF-17, RAF-4)` listesinin değerleri yalnızca bir kısmı maskelenen kodlar.

Kalıp metni (PA, FTA) `ayar` ve `son`da değişmedi. `kapali`da PA MySQL'de 0,952 → 0,953, SQLite'ta 0,952 → 0,947: uzunluğu
eşitlenen birkaç SQLite sorgusu daha genel bir kalıpta toplanıyor; satırları yine ayrı. Okunamayan satır ve `--safe`
raporunda görünen gizli değer yine 0 (`kapali` gizli değer yazmaz).

## Düzenler ve sürüm geçişi

`duzen` ve `surum` setleri iki seçeneğin cevabını sınar. Ne denmesi gerektiği `beklenen.txt`'e loglar üretilmeden önce
yazıldı ve ölçüm kodundan önce commit'lendi. Takvimle tuttuğunu `bulut.test.mjs` denetler.

**`duzen`** (16 hata, 2 INFO kalıbı, 4.331 kayıt), `--duzenli` için. Düzenli hataları Laravel'in zamanlayıcısı
(`schedule:run`) üretir; her birinin yanında onunla aynı sayıda düzensiz bir hata vardır:

| Düzenli | Kez | Düzensiz eşi |
|---|---:|---|
| her saat :17 (komut ve zamanlayıcının kendi hatası: iki satır) | 168 saatin 120'si | 120 kayıt, rastgele |
| 15 dakikada bir, :05'ten | 672 turun 400'ü | 400 kayıt, rastgele |
| 4 saatte bir, :40 | 42 turun 30'u | 30 kayıt, yalnızca mesai saatlerinde |
| her gün 02:11, her seferinde 10 kayıt | 7 günün 7'si | her gün başka bir saatte 10 kayıt |
| her gün 04:32 | 7 günün 7'si | her gün başka bir saatte bir kayıt; rastgele 7 kayıt |
| 47 dakika arayla bir döngü | 200 | 200 kayıt, yalnızca mesai saatlerinde |

Bir de beş dakikalık altı arızada gelen 120 kayıt vardır. Denetlenenler: dönem, saat, kaç turda kaç kez görüldüğü, kayıt
sayısı ve düzensizlerin hiçbirine düzenli denmemesi. Öteki üç setin düzenli hataları da aynı yolla denetlenir.

**`surum`** (15 hata, 3 INFO kalıbı, 3.694 kayıt), `--karsilastir surum` için. Yayın 23 Ekim 14:00'tedir; rapora söylenmez.

| Beklenen | Hatalar (önce → sonra kayıt) |
|---|---|
| yeni, kanıtı güçlü | 0 → 40, 0 → 30, yığın izi yazmayan 0 → 30 |
| kaybolan, kanıtı güçlü | 60 → 0, 45 → 0 |
| artan, kanıtı güçlü | 30 → 80 (saatte 5,1 kat), 40 → 84 (4,0 kat) |
| azalan, kanıtı güçlü | 110 → 10 |
| yeni ya da kaybolan, kanıtı zayıf | 0 → 1, 1 → 0 |
| hiçbir listede değil | aynı sıklıkta süren beş hata ve üç INFO kalıbı |

Değişmeyen hataların kodu da yeni sürümde üç satır aşağıdadır. Geçişin doğrusu, her kaydın hangi sürümden yazıldığı
bilinerek hesaplanır: eski sürümün son, yeninin ilk istisnası. Denetlenenler: klasör, iki sürüm, bu iki an, her hatanın
listesi ve kanıtı ve önce, arada, sonra kaç kez sayıldığı.

**Ani artışlar.** Öteki üç setin takviminde yedi ani artış vardır: üç ile on dakika arasında 20–80 kayıt. `--ani-artis` her
birini kendi satırında ve bütün kayıtlarıyla bulmalı, başka hiçbir satırda artış bulmamalıdır. `duzen` ve `surum`da
sorulmaz: orada her gün toplu gelen kayıtlar ve yeni sürümle başlayan hatalar vardır, onlara artış demek de dememek de
yanlış sayılmaz.

### Sonuç

2 Ocak 2027, `laravel-202701021640-4a00b6`, `c2ba19c`. Üç veritabanında da aynı:

| Denetlenen | Satır | JSON |
|---|---:|---:|
| `duzen`: doğru dönem, saat ve sayıyla bulunan düzenli hata | 8 / 8 | 8 / 8 |
| `duzen`: düzenli denen düzensiz hata | 0 / 8 | 0 / 8 |
| `ayar`, `son`, `kapali`: bulunan düzenli hata | 6 / 6 | 6 / 6 |
| `ayar`, `son`, `kapali`: düzenli denen başka hata | 0 | 0 |
| `ayar`, `son`, `kapali`: kendi satırında ve bütün kayıtlarıyla bulunan ani artış | 7 / 7 | 7 / 7 |
| `ayar`, `son`, `kapali`: başka bir satırda bulunan artış | 0 | 0 |
| `surum`: geçişin klasörü, sürümleri ve iki anı | doğru | doğru |
| `surum`: doğru listede ve doğru kanıtla duran değişmiş hata | 10 / 10 | 8 / 10 |
| `surum`: değişti denen değişmemiş hata | 0 / 8 | 0 / 8 |

Geçişte eski sürümün son istisnası ile yeninin ilki arasında 18 dakika vardı. İlk koşuda (1 Ocak,
`laravel-202701011921-e8fb2f`) iki cevap gruplama yüzünden tutmadı. Beklenenler değiştirilmedi; biri düzeltildi, öteki
duruyor, `laravel` profili bu yüzden `surum` setinin JSON'unda `KUSUR` yazar:

- **İki zamanlanmış komut tek satırda (düzeltildi).** `Scheduled command ['…' 'artisan' stok:esitle] failed with exit
  code [1].` ile aynı cümlenin `sepet:temizle` yazanı birleşiyordu: komutun adı değişken sayılıyordu. `--duzenli` ortak
  satıra `her saat, :17` diyor, dört saatte bir çalışan komutun düzeni görünmüyordu (6 / 8). Komutlar artık adlarıyla
  ayrılır; `duzen`in FGA'sı 0,914'ten 1,000'e çıktı, öteki üç setin ve `surum`un hiçbir ölçüsü değişmedi.
- **JSON'da biri düzelen, öteki yeni çıkan iki hata tek satırda (bilinen sınır).** İkisi de `Division by zero`, aynı
  dosyada, her sürümde birer satırda. JSON'da fonksiyon yazmadığı için yeni hata, eskisinin kaymış satırı sanılıyor ve
  hiçbir listeye girmiyor ([sınırlamalar](../../../docs/sinirlamalar.md)). Yığın izi olan satır biçiminde ikisi de doğru.

Kurulumun, ortam değişkenlerinin ve çalıştırma sırasının tamamı [`magaza.py`](../magaza.py)'dedir.
