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
   `JsonFormatter`, yığın izi yok) ve `dogru.jsonl` (beklenen grup, seviye ve kalıp).
5. `src/laravel_gercek.rs` logları okumadan rapora kadar bütün zincirden geçirir ve ölçer.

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

Önem ve zaman, artışların, düzenli tekrarların ve sürüm farkının bilinen cevabıdır; aşağıdaki ölçüler onları
kullanmaz.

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

Kurulumun, ortam değişkenlerinin ve çalıştırma sırasının tamamı [`magaza.py`](../magaza.py)'dedir.
