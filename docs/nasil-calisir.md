# Nasıl çalışır

Bu belge veylog'un bir log dosyasını adım adım nasıl özetlediğini, her adımın gerekçesini
ve gerçek loglarda nasıl sınandığını anlatır. Örnekler depodaki kurgusal loglardandır
(`ornekler/`). Karşılaştırmanın, ani artışların ve düzenli hataların istatistiği ayrı bir belgede:
[karşılaştırma, ani artışlar ve düzenler](karsilastirma-ve-ani-artis.md). Logda neyin eksik olduğu da:
[log kalitesi](log-kalitesi.md). Örneklerdeki çıktılar
Türkçe arayüzledir; varsayılan arayüz İngilizce olduğu için Türkçe çıktı `--dil tr` ya da
`VEYLOG_LANG=tr` ile alınır.

```text
laravel.log
  → kayıtlara ayır    59 kayıt, 45 farklı mesaj
  → saat dilimi       zamanlar tek bir dilime çevrilir (--saat-dilimi)
  → filtre            isteğe bağlı (--seviye, --baslangic, --bitis, --son)
  → maskele           27 farklı mesaj
  → Drain             23 kalıp
  → parmak izi        24 grup
  → karşılaştırma     isteğe bağlı (--karsilastir): yeni çıkan, kaybolan, artan, azalan
  → ani artışlar      isteğe bağlı (--ani-artis): olağan seviyesinden sıçrayan anlar
  → düzenler          isteğe bağlı (--duzenli): hep aynı saatlerde gelen hatalar
  → log kalitesi      isteğe bağlı (--kalite): logda yazmayanlar, daha görülmemiş hatalar
  → hafıza            isteğe bağlı (--hafiza): önceki çalıştırmalarda hiç görülmemiş gruplar,
                      işaretli olanlar (--biliniyor, --duzeltildi) tablonun sonuna,
                      düzeltilen görülmediyse bunun ne kadar şey söylediği
  → özet              metin, JSON, Markdown ya da HTML olarak yazılır
  → canlı izleme      isteğe bağlı (--izle): eklenen kayıtlar okunur, özet yeniden çizilir
```

## Kayıtlara ayırma

Bir Laravel kaydı bir başlık satırıyla başlar:

```text
[2026-10-24 14:03:11] production.ERROR: Mesaj {"bağlam":"..."}
[2026-10-24T14:03:11.123456+03:00] production.ERROR: Mesaj
```

Başlıktan sonra gelen satırlar (stack trace, çok satırlı mesajlar) bir sonraki başlığa kadar o
kayda aittir. Dosya bir kaydın ortasından başlıyorsa (log döndürüldüğünde olur), hiçbir kayda
ait olmayan ilk satırlar "yetim satır" olarak ayrıca sayılır. Her satır tam olarak bir yere
gider: başlık, devam ya da yetim.

- Zaman Laravel'in biçiminde (`2026-10-24 14:03:11`) ya da Monolog'un varsayılanı ISO 8601
  biçiminde olabilir; saniyeden sonra kesir ve saat dilimi (`Z`, `+03:00`, `+0300`) gelebilir
  ([saat dilimleri](#saat-dilimleri)).
- Biçimi doğru ama takvimde olmayan bir zaman (`2026-02-30`, `24:00:00`) ya da saat dilimi
  (`+25:00`) başlık sayılmaz.
  Laravel böyle bir zaman yazmaz; ama mesajlar satır sonu içerebildiği için loglanan bir
  kullanıcı girdisindeki bir satır başlık gibi görünebilir. Kabul edilseydi süre hesapları
  bozulurdu: 30 Şubat sıralamada 1 Mart'tan önce gelir ama saniyesi 2 Mart'ınkidir.
- Satırın başındaki UTF-8 BOM (bazı Windows araçları yazar) atılır; atılmasa satır `[` ile
  başlamaz ve kayıt kaybolurdu. Her satıra bakılır: birleştirilmiş dosyalarda
  (`cat a.log b.log | veylog -`) her dosyanın BOM'u kendi ilk satırındadır.
- Geçersiz UTF-8 baytları dosyanın tamamını reddetmek yerine `�` ile değiştirilir ve bir
  uyarı yazılır.
- Dosya adı yerine `-` verilirse log standart girdiden okunur:
  `ssh sunucu 'cat laravel.log' | veylog -`.
- **Sıkıştırılmış dosya** (gzip, xz, bzip2, zstd, lz4, zip ve tar) okunurken açılır (`src/acici.rs`, `src/acici/`);
  adına değil ilk baytlarına bakılır. Açılmış hali diske yazılmaz. Rapor düz dosyanınkiyle aynıdır.
  - Bellekte açılan verinin yalnızca sonu durur, dosya ne kadar büyürse büyüsün: sıkıştırma ne kadar geriye
    bakabiliyorsa o kadarı. gzip'te 32 KB, bzip2'de bir blok (900 KB), `xz`'nin varsayılanında 8 MB, `zstd`'nin
    varsayılanında 2 MB. En fazla 128 MB saklanır; daha çoğunu isteyen bir dosya (`zstd --ultra --long=31`) hata verir.
  - Açılan verinin sağlaması (CRC, SHA-256, XXH64, XXH32) ve boyu dosyada yazanla karşılaştırılır. Dosya bozuk ya da
    yarımsa rapor çıkmaz, çıkış kodu 1'dir: eksik bir log tam gibi gösterilmez. Sağlaması olmayan bir dosyada
    (`zstd --no-check`, `xz --check=none`, `lz4 --no-frame-crc`) bazı bozulmalar anlaşılamaz.
  - **zip'in ve tar'ın içindeki** her dosya ayrı bir logdur, tek tek verilmiş gibi: `loglar.zip/laravel-1.log`.
    Klasörler, bağlantılar ve macOS'un eklediği dosyalar (`__MACOSX/`, `._*`, `.DS_Store`) atlanır.
  - tar'ın dizini yoktur: içindekileri bulmak için arşiv önce bir kez baştan sona açılır (`src/acici/tar.rs`). Loglar
    sonra tek bir açık akıştan sırayla okunur; arşivdeki sıraları kayıtlarının sırasıysa akış geriye dönmez.
    Sıra tersse (`logrotate`: en yeni önce) sıkıştırılmış bir arşivde her log için baştan başlanır.
  - Açılan veri de sıkıştırılmışsa (bir arşivin içindeki `.gz`) o da açılır, en fazla üç kat.
  - Ani artışların ve bazı kalıpların örnekleri için logun bir yeri yeniden okunur. Sıkıştırılmış bir
    dosyanın ortasına gidilemez; başa dönülüp oraya kadar yeniden açılır.
  - gzip, xz, bzip2, zstd ve lz4 borudan da tanınır (`curl ... | veylog -`). Borudan gelen bir tar'ın içindeki
    loglar arşivdeki sırayla art arda, tek bir log gibi okunur. Boru bir kez okunabildiği için `--son` ve `--ani-artis`
    düz bir borudaki gibi açılmış logu geçici bir dosyaya kopyalar. zip'in dizini sonunda olduğu için borudan okunamaz.
- **Zarflar** (`src/zarf.rs`): başka bir programın her satırın çevresine yazdıkları okunmadan önce soyulur.
  İçindeki log kendi dosyasındaymış gibi okunur, raporu aynıdır.

  | Zarf | Satır |
  |---|---|
  | Docker'ın `json-file`'ı | `{"log":"...\n","stream":"stderr","time":"..."}` |
  | Kubernetes'in düğümdeki logları, Podman (CRI) | `2026-12-29T10:00:01.123456789Z stderr F ...` |
  | `docker logs -t`, `kubectl logs --timestamps` | `2026-12-29T10:00:01.123456789Z ...` |
  | `docker compose logs`, `kubectl logs --prefix` | `app-1  \| ...`, `[pod/web-5d/app] ...` |
  | `docker service logs` (Swarm) | `app_web.1.x7k2j4h5g6@node1    \| ...` |
  | `aws logs tail` | `2026-12-29T10:00:01.123000+00:00 web/3f2a [2026-12-29 10:00:01] ...` |
  | `grep -H`, `grep -n`, `findstr`, `Select-String` | `laravel.log:12:[2026-12-29 10:00:01] ...` |
  | UTF-16 (PowerShell'in `>`'ı) | ilk iki baytı `ff fe` ya da `fe ff` |
  | Terminal renkleri | `ESC[31mERROR ESC[0m` |

  - Zarf olup olmadığına bir kez, logun başına bakılarak karar verilir. Baştaki UTF-8 işaretinin (PowerShell'in
    `Out-File -Encoding utf8`'i yazar) önemi yoktur. Renkler daha sonra başlayabilir: Spring Boot'un açılış yazısı
    çoğu zaman renksizdir. Bu yüzden ilk 8 KB'ta aranırlar. Zarfsız bir log buradan geçmez,
    hızı değişmez. Zarflar iç içe olabilir (üç kat).
  - `docker logs -t` zamanından tanınır: kapsayıcılar saniyenin kesrini hep dokuz haneyle yazar. İlk satır
    programın başlangıç metni olsa da olur. Başka türlü yazılmış bir zaman ancak ardında ikinci bir zaman ya
    da JSON varsa zarftır. Bir program da dokuz hane yazabilir: orada satır yalnızca o zamanla okunuyorsa
    zaman satırda kalır.
  - `grep`in çıktısı ilk satırın başındaki dosya adından (içinde `.log` geçen, boşluksuz bir yol) ya da
    ardında bir kaydın zamanı olan satır numarasından tanınır. `-C`nin çevre satırlarındaki `-` ayracı da
    okunur (`laravel.log-13-#0 ...`).
  - Docker ve Kubernetes uzun satırları böler (16 KB). Parçalar birleştirilir; `stdout` ile `stderr`in
    parçaları karışmaz.
  - Python, .NET ve Node varsayılan olarak zaman yazmaz (`ERROR:root:...`, `fail: Magaza[0]`, `Error: ...`).
    Satır yalnızca bu yüzden okunamıyorsa zarfın zamanı kullanılır. Program kendi zamanını yazıyorsa
    kullanılmaz: orada `Error: ...` bir önceki kaydın devamıdır.
  - Program yalnızca saati yazıyorsa (`10:00:01 ERROR ...`) günü zarfın zamanından bulunur: ona en yakın gün.
  - Örnekler için geri dönülünce log baştan soyulmaz: her 1 MB'ta bir soyulmuş ve ham konum birlikte saklanır.
  - `--desen` verilmişse yalnızca UTF-16 çözülür: desen satırın dosyadaki haline göre yazılmıştır.
- Uygulama Monolog'a başka bir satır ya da tarih biçimi verdiyse biçim `--desen` ve
  `--zaman-bicimi` ile tanıtılır ([log biçimleri](#log-biçimleri)). Satırlardan hiçbiri bir
  kayıt başlatmıyorsa bir uyarı yazılır; biçim satırlardan çıkarılabiliyorsa uyarı okuyan seçenekleri
  de söyler ([biçimi bilinmeyen loglar](#biçimi-bilinmeyen-loglar)). Dosya başka bir yolla
  sıkıştırılmışsa (7z, rar; ilk baytlarından anlaşılır) uyarı bunu ve ne yapılacağını söyler.
- Mesaj PHP'nin istisna metniyse (`Log::error($e)`) kaydın mesajı istisnanın mesajıdır
  ([PHP istisna metni](#php-istisna-metni)).
- Laravel bağlamı mesajın arkasına JSON olarak yazar: `Mesaj {"bağlam":"..."}`. Bağlam ` {"`
  ile başlayan geçerli bir JSON nesnesidir; bağlamdaki istisnanın yığın izi sonraki satırlara
  uzandığı için satır sonunda yarım kalan bir JSON da bağlamdır. Mesajın kendisi de JSON
  içerebilir (`Ödeme {"tutar":50} onaylandı {"siparis":5}`): ardından bir kelime gelen JSON
  mesajın parçasıdır, bağlam sondaki nesnedir. Monolog boş bağlamı ve eki `[]` diye yazıyorsa
  (`ignoreEmptyContextAndExtra` kapalıyken) mesajın sonundaki `[]`'lar atılır; yoksa aynı mesaj
  bağlamlı ve bağlamsız haliyle iki kalıba bölünürdü.
- Mesajın tamamı bir JSON nesnesi olabilir: `Log::error($yanit->body())`, `Log::info($model)`. Boşluktan ayırt
  edilir: `ERROR: {"error":"x"}` bir mesajdır, `ERROR:  {"a":1}` (iki boşluk) boş bir mesajın bağlamı. İçinde
  `"exception":"[object] (` geçen nesne her durumda bağlamdır.
- Bağlam bir liste de olabilir: `Log::info('Giriş', ['ali'])` → `Giriş ["ali"] []`. Köşeli
  parantez dürüst mesajlarda da olağan olduğu için liste yalnızca Monolog'un `BAĞLAM EK`
  ikilisinin ilk yarısıysa bağlam sayılır: geçerli bir JSON dizisidir, ardından yalnızca boş
  ek (`["ali"] []`) ya da bir nesne (`["ali"] {"uid":"ab"}`) gelir ve satır onunla biter.
  Boş ekten önceki listede en az bir metin, sayı ya da nesne; nesneden önceki listede en az
  bir metin ya da nesne bulunmalıdır (`Sipariş [12] {"id":5}` satırında `[12]` mesajındır).
  Nesneden sonra satır boşlukla bitiyorsa liste mesajda kalır: Laravel'in varsayılan
  biçimlendiricisi boş eki yazmaz ama önündeki boşluğu yazar, demek ki nesne bağlamın
  kendisidir. `Undefined index [foo]`, `Allowed: [GET, POST]` ve tek başına duran
  `values [1, 2]` kesilmez.

## JSON satırları

Laravel'de bir kanalın biçimlendiricisi Monolog'un `JsonFormatter`'ı yapılırsa her kayıt tek
satırlık bir JSON nesnesi olur. Logları toplayan servisler (Loki, Elasticsearch, CloudWatch)
bu biçimi kolay okur:

```php
// config/logging.php
'single' => [
    'driver' => 'single',
    'path' => storage_path('logs/laravel.log'),
    'formatter' => Monolog\Formatter\JsonFormatter::class,
    // Yığın izi de yazılsın: parmak izinin konumu için gerekir
    'formatter_with' => ['includeStacktraces' => true],
],
```

```text
{"message":"Kullanıcı 57 giriş yaptı","context":{"ip":"203.0.113.99"},"level":200,"level_name":"INFO","channel":"local","datetime":"2026-10-25T10:02:05.635543+00:00","extra":{}}
```

veylog bir satırı şu şartlarla kayıt sayar: `{` ile başlar, baştan sona geçerli bir JSON
nesnesidir ve `datetime` (geçerli bir zaman), `level_name` (bilinen bir seviye) ve `message`
alanları vardır. Biri eksikse satır, metin biçimindeki gibi bir önceki kaydın devam satırıdır.

Bir yazma yarım kalabilir (disk doldu, süreç yazarken öldü):

```text
{"message":"Ödeme alınamadı","context":{"sip{"message":"Kuyruk dolu","context":{},"level":400,...}
```

Yarım satırın satır sonu da yazılmamıştır; sonraki kayıt aynı satıra yapışır. Böyle bir satır
parçalarına ayrılır: içindeki tam kayıtlar öteki kayıtlar gibi okunur. Yarım parça bir JSON
kaydından sonra geliyorsa kendi kaydıdır: mesajı parçanın kendisi, zamanı önceki kaydınkidir.
Seviyesi parçadan okunur; okunamıyorsa, bağlamında bir istisna başlıyorsa ERROR, yoksa
WARNING'dir. Satır başındaki NUL baytları (`copytruncate` ile döndürülen loglarda olur) atılır.

İki biçim aynı dosyada karışık olabilir: kanalın biçimlendiricisi değiştirilince eski kayıtlar
metin, yenileri JSON olarak kalır.

- Mesajın kaçışları çözülür (`\"` → `"`, `\u00e7` → `ç`) ve metin biçimindeki gibi yalnızca
  ilk satırı alınır. Böylece aynı hata iki biçimde de aynı kalıba düşer.
- İstisna bağlamda bir nesnedir: sınıfı `class`, fırlatıldığı yer `file` (`/yol/Dosya.php:26`),
  çağrıların yerleri `trace` alanındadır ve parmak izi metin biçimindeki kuralla bulunur.
  `trace` yalnızca `includeStacktraces` açıksa yazılır; kapalıysa yalnızca fırlatıldığı yer
  bilinir. Çağrılan fonksiyonlar hiç yazılmaz; satırın fonksiyonu logun başka kayıtlarından
  öğrenilir ([satır değil fonksiyon](#satır-değil-fonksiyon)).
- Kanal (`channel`) ve `extra` kullanılmaz.

`ornekler/karisik.log` bu durumu anlatır: Windows'ta Herd ile çalışan uydurma bir mağazanın
kanalı 10:00'da JSON'a geçirilmiş.

```text
$ veylog --ilk 4 ornekler/karisik.log
ornekler/karisik.log: 683 satır
  Kayıt         : 21
...
     2  ERROR      09:05:40  09:06:02  SQLSTATE[HY000] [<SAYI>] Connection refused (Connection: mysql_yok, Host: <IP>,…
                                       örnek: SQLSTATE[HY000] [2002] Connection refused (Connection: mysql_yok, Host: …
                                       konum: database/migrations/2026_10_25_090000_create_kuponlar_table.php:11, up() (QueryException)
     2  ERROR      09:20:11  10:15:30  Undefined array key "kargo_ucreti"
                                       konum: app/Services/SepetHesaplayici.php:10, kargoUcreti() (ErrorException)
  … 9 satır daha; tümünü görmek için --hepsi
```

`kargo_ucreti` hatasının 09:20'deki kaydı metin, 10:15'teki kaydı JSON biçimindedir; ikisi aynı
satırda birleşir. JSON kaydının yığın izinde çağrılar olmadığı için `kargoUcreti()` metin
kaydının yığın izinden öğrenilir. Migration hatasının konumu ise Windows yolundan bulunmuştur
([aşağıda](#windows-yolları)).

**Okuyucu.** JSON'u yazarken olduğu gibi okurken de kütüphane kullanılmadı. Okuyucu
[RFC 8259](https://www.rfc-editor.org/rfc/rfc8259)'u izler ve özyinelemeli inişle çalışır: her
değer türü için bir fonksiyon vardır; bir nesne okunurken içindeki değerler için aynı
fonksiyonlar çağrılır.

- Okunan değerler satırdan ödünç alınır. Metinler tırnakların arasındaki ham halleriyle
  tutulur, kaçışları yalnızca gerektiğinde çözülür; kaçış yoksa kopya da yoktur (`Cow`).
- `\u` kaçışları UTF-16 birimidir: U+FFFF'in üstündeki karakterler (emoji gibi) iki birimle, bir
  vekil (surrogate) çiftiyle yazılır: `\ud83d\ude80` → 🚀.
- İç içe en fazla 127 dizi ya da nesne okunur. Sınır olmasa `[[[[...` diye on binlerce düzey
  açan tek bir log satırı yığını taşırıp programı çökertebilirdi.

Doğruluğu [serde_json](https://crates.io/crates/serde_json) ile karşılaştırılarak denetlenir:
2 000 rastgele değer (sıkışık ve girintili yazılışlarıyla), elle seçilmiş geçerli ve geçersiz
metinler ve Laravel'in yazdığı loglardaki 17 944 satır iki okuyucuda aynı sonucu verir. İki
bilinen fark var, ikisi de RFC'ye göre geçerli metinlerde: `f64`'e sığmayan bir sayıyı
(`1E400`) serde_json çeviremediği için reddeder, veylog sayıları çevirmediği için kabul eder.
Eşi olmayan bir vekil kaçışını (`"\ud800"`) serde_json reddeder, veylog `�` olarak okur.
Monolog ikisini de yazmaz.

## Log biçimleri

Laravel'in satır biçimi ve Monolog'un JSON satırları kendiliğinden tanınır. Uygulama
Monolog'a başka bir satır biçimi verdiyse veylog'a da aynısı verilir:

```php
// config/logging.php
'single' => [
    'driver' => 'single',
    'path' => storage_path('logs/laravel.log'),
    'formatter' => Monolog\Formatter\LineFormatter::class,
    'formatter_with' => [
        'format' => "%datetime% [%level_name%] %channel%: %message% %context% %extra%\n",
        'dateFormat' => 'd.m.Y H:i:s',
        'allowInlineLineBreaks' => true,
        'ignoreEmptyContextAndExtra' => true,
        'includeStacktraces' => true,
    ],
],
```

```bash
veylog --desen '%datetime% [%level_name%] %channel%: %message% %context% %extra%' \
       --zaman-bicimi 'd.m.Y H:i:s' storage/logs/laravel.log
```

**Monolog'un biçim dizgesi** düzenli ifadeye çevrilir. Harfler olduğu gibi aranır (düzenli
ifadede özel olan `[`, `.`, `(` kaçışlanır); `%datetime%` zamanı, `%level_name%` (ya da sayı
olarak `%level%`) seviyeyi, `%channel%` kanalı yakalar; mesajdan önceki öteki yer tutucular
(`%extra.istek_no%`) herhangi bir metne uyar. `%message%`'dan sonrası mesaja katılır: Monolog
bağlamı ve ek alanları mesajın arkasına yazar, bağlam Laravel'in biçimindeki gibi ` {"` ile
ayrılır. Yukarıdaki dizge şu ifadeye dönüşür:

```text
^(?:(?P<zaman>[0-9]{2}\.[0-9]{2}\.[0-9]{4} [0-9]{2}:[0-9]{2}:[0-9]{2}) \[(?P<seviye>[A-Za-z]+)\] (?P<kanal>.*?): (?P<mesaj>.*))
```

**Düzenli ifade** doğrudan da verilebilir; Monolog'la yazılmamış loglar böyle okunur. `zaman`
ve `mesaj` grupları gerekir; `seviye`, `baglam` ve `kanal` isteğe bağlıdır (İngilizce adları da
olur: `time`, `message`, `level`, `context`, `channel`):

```bash
veylog --desen '(?P<zaman>\S+ \S+) (?P<seviye>\w+) +(?P<mesaj>.*)' app.log
```

- İfade satırın başına bağlanır. Uymayan satırlar bir önceki kaydın devamıdır (stack trace, çok
  satırlı mesajlar), Laravel'in biçimindeki gibi. JSON satırları her biçimde tanınır.
- Seviye büyük küçük harf ayrımı olmadan okunur. Laravel'in adlarından başka şunlar da olur:
  başka araçların adları ve kısaltmaları (`WARN`, `WRN`; `ERR`, `FAIL`, `SEVERE`; `CRIT`,
  `FATAL`, `FTL`, `PANIC` CRITICAL; `EMERG`; `INFORMATION`, `CONFIG`, `LOG` INFO; `TRACE`,
  `VERBOSE`, `VRB`, `DBG`, `FINE` DEBUG), bütün bu adların en az üç harflik başları (`INF`,
  `ERRO`, `WARNI`: Monolog'un `setMaxLevelNameLength`'i ve logrus böyle yazar) ve Monolog'un
  sayıları (100 DEBUG … 600 EMERGENCY). Desene ve zamana uyup bilinmeyen bir seviye yakalayan
  satır kayıt sayılmaz; kaç satır olduğu bir uyarıyla söylenir. Seviye grubu yoksa her kayıt
  INFO'dur.
- Bağlam grubu yoksa bağlam mesajın sonundan Laravel'in biçimindeki kuralla ayrılır
  ([kayıtlara ayırma](#kayıtlara-ayırma)).
- Derlenemeyen bir ifade, eksik ya da bilinmeyen bir grup adı (`(?P<mesage>...)`) kullanım
  hatasıdır.

**Zaman biçimi** PHP'nin `date()` biçim dizgesidir, yani Monolog'un `dateFormat`'ı. Dizge bir
kez derlenir: her harf bir parçaya dönüşür (`d` iki basamaklı gün, `j` bir ya da iki basamaklı
gün, `M` ayın kısa adı, `P` saat dilimi...). Harf olmayan karakterler ve PHP'nin tanımadığı
harfler olduğu gibi aranır, `\` kendinden sonrakini harf olmaktan çıkarır: PHP de böyle yazar.
Kaydın zamanı bu parçalarla soldan sağa okunur ve zamanın tamamı okunmalıdır. Sonuç veylog'un
iç biçimidir (`2026-10-27 14:03:11+03:00`): kayıt bundan sonra Laravel'in biçiminde yazılmış
gibi işlenir. Okunan tarih takvimde var olmalıdır.

| Harfler | Okunan |
|---|---|
| `Y`, `y` | Dört ya da iki basamaklı yıl (`y`: 00–69 2000'li, 70–99 1900'lü yıllar) |
| `m`, `n`, `M`, `F` | Ay: iki ya da bir-iki basamaklı, kısa (`Oct`) ya da uzun (`October`) adıyla |
| `d`, `j` | Gün |
| `H`, `G`; `h`, `g` ve `A`, `a` | Saat: 24 saatlik ya da 12 saatlik (`AM`/`PM` ile) |
| `i`, `s` | Dakika ve saniye; saniye yoksa 0 |
| `u`, `v` | Saniyenin kesri: mikrosaniye, milisaniye |
| `P`, `p`, `O`, `Z`, `T`, `e` | Saat dilimi: `+03:00`, `Z`, `+0300`, saniye (`10800`), kısaltma, ad |
| `U` | Unix zamanı (UTC) |
| `c`, `r` | ISO 8601 ve RFC 2822 biçimlerinin tamamı |
| `D`, `l`, `S`, `N`, `w`, `z`, `W`, `t`, `L`, `o`, `B`, `I` | Okunur, kullanılmaz |

Yıl, ay, gün, saat ve dakikadan biri eksikse (ya da `U` yoksa) ve 12 saatlik saatin yanında
`A` yoksa dizge kullanım hatasıdır. PHP ay ve gün adlarını her zaman İngilizce yazar; adlar
İngilizce okunur. Saat dilimi kısaltmalarından yalnızca `UTC`, `GMT` ve sayıyla yazılanlar
(`+03`) çevrilir: `CET`, `EST` gibi kısaltmalar birden çok dilime karşılık gelebilir. Dilimin
adı (`Europe/Istanbul`) yaz saatini bilmeden farka çevrilemez. İkisi de dilimi yazılmamış
sayılır ([saat dilimleri](#saat-dilimleri)). Bir ya da iki basamaklı harfler (`j`, `n`, `G`, `g`), C'nin
yaptığı gibi sıfır yerine boşlukla doldurulmuş tek rakamı da okur: `Nov  7`.

Laravel'in satır biçimindeki ama tarih biçimi değiştirilmiş bir log için `--zaman-bicimi` yeter:
`[27.10.2026 14:03:11] production.ERROR: ...`. Zaman biçimi verilince zamanlar yalnızca o
biçimde okunur. JSON satırlarının zamanı ise hep ISO 8601'dir.

Bir desenle okumak daha yavaştır: her satır düzenli ifadeyle sınanır. 500 MB'lık sentetik log
Laravel'in biçimiyle 7,7, aynı biçimi tarif eden bir desenle 10,3 saniyede okunur. Başlığın
parçalarının satırdaki yerleri saklanır; kayıt tamamlanınca başlık bunlardan kurulur, ifade
satıra ikinci kez uygulanmaz.

**Doğrulama.** Laravel 13 ile kurulan bir uygulamada aynı istisnalar üç kanala yazdırıldı:
Laravel'in biçimi, `JsonFormatter` ve yukarıdaki özel biçim. Laravel'in biçimiyle özel biçimin
raporu baştan sona aynıdır; JSON'un raporunda yalnızca devam satırı sayısı (JSON kaydı tek
satırdır) ve saat dilimi satırı farklıdır, kalıp tablosu aynıdır. 500 MB'lık sentetik log,
Laravel'in biçimini tarif eden bir desenle okununca da varsayılanla aynı raporu verir.

### Biçimi bilinmeyen loglar

Hiçbir satırı tanınan bir biçimde olmayan bir dosyada veylog biçimi satırlardan çıkarmayı dener
(`src/bicim_onerisi.rs`). Çıkarabilirse uyarıya, o satırlarda denenmiş seçenekleri yazar
([ornekler/depo.log](../ornekler/depo.log)):

```text
$ veylog ornekler/depo.log > rapor.txt
Uyarı: ornekler/depo.log içinde tanınan bir biçimde kayıt yok. Şu seçenekler okuyor (denenen 13 satırda 11 kayıt):
  --desen "%datetime% | %level_name%%extra%| %message%" --zaman-bicimi "j.n.Y H:i:s,v"
```

Öneri kendiliğinden uygulanmaz, rapor yine boştur: günle ay karışsa bütün tarihler sessizce yanlış çıkardı.

- **Nereye bakılır?** Dosyanın ilk 256 KB'ından en çok 400, son 64 KB'ından en çok 200 satıra; bir satırın ilk
  240 baytına. Sıkıştırılmış bir dosyanın sonuna gidilemez, yalnızca başına bakılır. Borudan gelen logda ve
  `--izle`'de öneri yapılmaz. Tek bir kaydı bile okunan dosyada bunların hiçbiri çalışmaz.
- **Zaman.** 34 tarih ve 5 saat yazımı, aralarında 9 ayraçla, satırın her yerinde denenir; yanlarında yedi bütün
  yazım daha (`Sat Nov  7 14:03:11 2026`, Unix saniyesi…). Takvimde var olan bir zamanı en çok satırda okuyan
  seçilir. Eşitlikte sırasıyla yalnızca rakamlardan oluşmayan, satırın başına en yakın olan ve zamanın en uzununu
  okuyan öne geçer; saniyenin kesri, `AM`/`PM` ve saat dilimi biçime böyle girer. ISO 8601 zamanlar için
  `--zaman-bicimi` gerekmez, yazılmaz. Yılı ya da günü yazmayan zamanlar (`27 Oct 14:03:11`) okunmaz.
- **Yeri.** Logun zamanı satırlarda hep aynı yerdedir: kendinden önce aynı sayıda sözcük ve aynı işaret vardır. Bir
  kaydın devamındaki `"at": "2026-10-27 …"` bu yüzden deseni bozmaz.
- **Gün mü önce, ay mı?** `13/10/2026` ay önce okunamaz: 12'den büyük tek bir gün sırayı belirler. Öyle bir satır
  yoksa sırayla şunlara bakılır: log, dosyanın son yazıldığı andan 26 saatten sonraki bir zamanı taşıyamaz; kayıtlar
  zamanda en az geri giden sıradadır; son kayıt dosyanın son yazıldığı ana yakındır; log ötekinin beş katı uzun sürmemiştir.
  Yine ayrılmıyorsa önce gün (12 saatlik saatte ay) seçilir, öteki yazım da uyarıda söylenir.
- **Seviye.** En çok satırda aynı iki işaretin arasında duran, bilinen bir seviye adıdır. Yerini içeren desen kayıtların
  %95'ini okumuyorsa seviye desene girmez; uyarı, kayıtların hepsinin INFO sayılacağını söyler.
- **Deneme.** Desen ve zaman aynı satırlarda programın kendi ayrıştırıcısıyla çalıştırılır; uyarıdaki sayılar bunun
  sonucudur. Şu durumlarda hiçbir şey önerilmez:
  - üçten az satırda zaman varsa ya da o satırlar, zamandan önceki sözcüklerden çok değilse (mesajlarda geçen zamanlar),
  - logun zamanlarının %5'inden çoğu kayıt olmuyorsa ya da bir o kadar başka satır kayıt oluyorsa,
  - zamanların %5'inden çoğu beş dakikadan fazla geri gidiyorsa,
  - aynı yerde, okunanların %5'inden çok satırda başka biçimli ya da takvimde olmayan bir zaman yazıyorsa,
  - zaman yazan satırlardan okunmayanlar okunanlardan çoksa,
  - seviyesiz kayıtların beşte ikisinde bile iki sözcük yoksa (ölçüm tablosu).
- **Okunmayanlar.** Zaman yazdığı halde kayıt olmayan satırlar uyarıda sayılır: dosyaya ikinci bir program yazıyor ya da
  bir seviyenin adı tanınmıyor olabilir.
- **Gizlilik.** Öneriye logdan yalnızca noktalama işaretleri geçer, sözcüklerle sayıların yerinde `%extra%` yazar.
  Kabukların çift tırnak içinde yorumladığı işaretler (`$`, `"`, `\`, `!`, `%` ve ters tırnak) hiç alınmaz.

Birden çok dosyada her dosyaya ayrı bakılır; bir öncekinin seçenekleri onu da okuyorsa yinelenmez.

**Ölçüm.** Yapay loglarla ([betik](../scripts/arastirma/bicim-onerisi.mjs)): 122 satır biçimi, çoğu bilinen bir yazılımınkine
benzer. Kurallar ilk 34 biçime bakılarak yazıldı, sonraki 48 biçimde görülen hatalar düzeltildi. Son 40 biçim, kurallar bittikten
sonra ayrıca hazırlandı ve bir kez çalıştırıldı:

| Son 40 biçim | Log | Doğru | Seviyesi kaçtı | Öneri yok | Yanlış |
|---|---:|---:|---:|---:|---:|
| `--desen` ile anlatılabilen 34 biçim | 170 | 126 | 10 | 32 | 2 |
| Anlatılamayan 6 biçim (zamanı, yılı ya da günü yazmıyor; ay adı Türkçe) | 30 | | | 29 | 1 |

İki yanlışta gün ile ay yer değiştirdi; uyarı doğru yazımı da söylüyordu. Üçüncüsünde yılı yazılmamış bir zamanın saati yıl
sanıldı; bu sonradan düzeltildi. Log olmayan 24 tür dosyadan (takvim, dizin listesi, veritabanı dökümü…) üretilen 408 dosyanın
40'ına da öneri yapıldı: hepsi, her satırında zaman yazan iki türdendi (sözcüklü ölçüm tablosu, GPX izi).

### Laravel'in yazmadığı loglar

Uygulamanın önündeki sunucunun ve çevresindeki programların logları da çoğu zaman aynı yerdedir.
Bunların en yaygın türleri seçeneksiz okunur (`src/genel_log.rs`):

```text
203.0.113.7 - - [29/Dec/2026:10:00:01 +0300] "GET /siparis/15?a=1 HTTP/1.1" 500 12 "-" "Mozilla/5.0"
2026/12/29 10:00:01 [error] 12#12: *5 connect() failed (111: Connection refused), client: 203.0.113.7
{"time":"2026-12-29T10:00:01Z","level":"error","msg":"odeme reddedildi"}
Dec 29 10:00:01 web1 sshd[812]: Failed password for root
[29-Dec-2026 10:00:01 UTC] PHP Warning:  Undefined variable $a in /srv/a.php on line 3
2026-12-29 10:00:01,123 ERROR [main] com.magaza.Odeme - baglanti koptu
2026-12-29 10:00:01,123 - magaza.odeme - ERROR - baglanti koptu
```

- **Erişim logunda** (nginx'in `combined`'ı, Apache'nin `common`, `combined` ve `vhost_combined`'ı)
  seviye yazmaz; sunucunun yanıtından çıkarılır: 5xx ERROR, 4xx WARNING, gerisi INFO. Mesaj yöntem
  ve yoldur. Yolun `?`'den sonrası okunmaz: her istekte başkadır ve jeton, e-posta taşır. İstemcinin
  adresi, kullanıcı, `Referer` ve tarayıcı da okunmaz, hiçbir rapora girmez. Boş ya da HTTP olmayan
  bir istek (ör. 80. kapıya gelen TLS) `invalid request` olur. Yüzden fazla farklı adresi olan bir logda satırlar
  [adresin bölümlerine göre](#istek-adresleri) kurulur: `GET /urun/<*>`.
- Yanıt 400 ve üstüyse `HTTP 500` gibi durumu, istisnanın sınıfı gibi, kaydın kimliğine katılır. Aynı
  yolun 404'leri ve 500'leri böylece ayrı satırlardır; `--hafiza` da ikisini ayrı hatırlar. Güvenli
  raporda yalnızca ilk basamağı yazılır (`HTTP 5xx`): o zaten seviyeden bellidir.
- **Öteki sunucuların istekleri** (`src/istek_logu.rs`) erişim loguyla aynı kuralla okunur; vekillerin yazdığı
  tam adresten yalnızca yol kalır. Satırda alanların adı yazmaz, her biri yerinden ve türünden tanınır:

  | Program | Durumun yeri |
  |---|---|
  | IIS | yoldan sonra, ardında iki sayı daha olan ilk durum (`500 0 0`); zaman UTC'dir |
  | HAProxy | syslog satırında, süreç bilgisinden sonraki dördüncü alan |
  | Squid | `TCP_MISS/500`; istemci yanıtı beklemediyse (`000`) INFO |
  | AWS yük dengeleyicisi | istekten önceki yedinci alan |
  | PHP, Django, Flask'ın sunucuları | `[500]: GET /a`, `"GET /a HTTP/1.1" 500` |

- **nginx'in hata logunda** mesaj `, client: `'a kadardır; ondan sonrası isteğin bilgileridir.
- **JSON satırlarında** bir zaman ve bir mesaj alanı aranır; ikisi de yoksa satır kayıt değildir.
  Alanlar şu sırayla denenir:

  | Alan | Adları |
  |---|---|
  | zaman | `time`, `timestamp`, `@timestamp`, `ts`, `datetime`, `asctime`, `@t`, `Timestamp`, `time_iso8601`, `time_local`, `__REALTIME_TIMESTAMP` |
  | mesaj | `message`, `msg`, `event`, `@m`, `@mt`, `MESSAGE`, `short_message`, `Body`, `textPayload`, `jsonPayload` içindeki `message` |
  | seviye | `level`, `severity`, `levelname`, `level_name`, `log.level`, `lvl`, `@l`, `SeverityText`, `log` içindeki `level` |

  Zaman ISO 8601 ya da 1970'ten bu yana geçen süredir; saniye mi, milisaniye, mikrosaniye ya da
  nanosaniye mi olduğu büyüklüğünden anlaşılır. Seviye bir ad, Monolog'un sayısı ya da pino ve
  bunyan'ınkidir (10 … 60). Seviyesi yazmayan kayıt INFO'dur (Serilog olağan seviyeyi yazmaz).
  Yazılı olup da tanınmayan da INFO sayılır, ama kaç tane olduğu bir uyarıyla söylenir.

  systemd'nin `PRIORITY`si ve GELF'in `level`ı syslog'un derecesidir (3 ERROR'dur). systemd'nin `MESSAGE`ı bir syslog
  satırının metni gibi okunur: içinde yazan seviye `PRIORITY`den önce gelir. `PRIORITY`, `SYSLOG_IDENTIFIER` gibi bir
  alanı da yoksa `MESSAGE` sıradan bir mesajdır. MongoDB'nin kayıtları
  `t`, `s`, `c` ve `msg` alanlarından okunur. Mesajı olmayan, ya da mesajı her istekte aynı olan
  (`handled request`) bir kayıtta yöntem, yol ve durum varsa kayıt bir istektir: Caddy, Traefik ve
  nginx'in JSON `log_format`ı.

- **Satırlara yayılmış JSON.** Nesne birden çok satıra yazılmışsa (girintili) ya da nesneler bir dizinin
  içindeyse de okunur (`src/json_blok.rs`). Satırlar nesne kapanana kadar biriktirilir; metinler atlanıp
  parantezler sayıldığı için her satıra bir kez bakılır. Yarım kalmış bir nesne ardındaki kayıtları yutmaz:
  JSON'da metin satır sonunu aşamaz, bir nesnenin içinde `{` yalnızca `:`'dan sonra gelir. Buna uymayan ilk
  satırda birikenler bırakılır, satır kendi başına okunur. Bir nesne en fazla 1 MB'tır.
- **Laravel'in komutları** (`src/artisan.rs`). `queue:work`, `schedule:run` ve `serve` bir servis olarak çalışınca
  terminale yazdıkları bir dosyada birikir (`worker.log`). Satır başındaki zamandan ve sonundaki durumdan tanınır:
  `  2026-12-29 10:00:01 App\Jobs\OdemeAl .... 812.34ms FAIL`. Laravel 8'in `[2026-12-29 10:00:01][812] Failed: ...`
  yazılışı da okunur.
  - Mesaj durum ve işin adıdır, bitişik: `FAIL:App\Jobs\OdemeAl`. Ayrı yazılsa Drain farklı işleri `FAIL <*>` diye
    birleştirirdi. `FAIL` ve `Failed` ERROR'dur, gerisi INFO. Süre ve `-v`nin eklediği iş numarası okunmaz.
  - `queue:work --json` satırlarında mesaj yalnızca bir istisna varsa doludur; boşsa durum ve iş gösterilir:
    `success:App\Jobs\OdemeAl`.
  - Hatanın nedeni bu satırlarda yazmaz, `laravel.log`dadır. Aynı dosyada Laravel'in kayıtları da varsa
    (`LOG_CHANNEL=stderr`) onlardan sonraki komut satırları kayıt sayılmaz; log bir komut
    satırıyla başlıyorsa veylog bunun için uyarır.
- **syslog** (`src/syslog.rs`) üç yazılışıyla okunur: geleneksel (RFC 3164, `Dec 29 10:00:01`), rsyslog'un
  ISO 8601 zamanlısı ve RFC 5424. Mesaj programın adı ve metnidir; makinenin adı ve sürecin numarası
  okunmaz. Seviye mesajın başındaki seviye adından (`error: `, `<warn> `, `ERROR `), o yoksa `<34>` gibi bir
  önekten gelir, o da yoksa INFO'dur: "failed" gibi kelimelerden seviye çıkarılmaz.

  `journalctl`in öteki yazılışları da okunur: `-o short-precise` (`Dec 29 10:00:01.123456`) ve `-o short-full`
  (`Tue 2026-12-29 10:00:01 +03`). Heroku'nun logu (`2026-12-29T10:00:01.123456+00:00 app[web.1]: ...`) makinenin
  adı olmayan bir syslog satırıdır; yönlendiricisinin seviyesi `at=error`dan gelir.

  **Servislerin kendi kayıtları.** systemd'nin başlattığı bir servisin ekrana yazdığı her satır günlüğe aynı (INFO)
  öncelikle girer; zamanı ve seviyesi metnin içinde kalır:

  ```text
  Dec 29 10:00:01 web1 mariadbd[812]: 2026-12-29 10:00:01 0 [ERROR] InnoDB: disk dolu
  Dec 29 10:00:01 web1 dockerd[742]: time="2026-12-29T10:00:01.123Z" level=error msg="kapsayici yok"
  ```

  Metnin tamamı, servisin kendi dosyasında seviyesi yazan bir kayıt olacaksa öyle okunur: `mariadbd: InnoDB: disk
  dolu`, ERROR. Zaman syslog'unkidir. Seviyesi syslog'un önceliğinden kesindir: Docker, kapsayıcının standart
  hataya yazdığı her satırı hata önceliğiyle gönderir. Çekirdek ayrıdır: takılan bir işi `INFO: task ...` diye, ama hata
  önceliğiyle bildirir; onun önceliği geçerlidir. Bu sayfadaki biçimlerin yalnızca seviyesi yazanlarına bakılır,
  sunucuların `combined` erişim loguna da; Go'nun `log`u ve PHP'nin `error_log()`u gibi seviyesiz bir metnin önceliği
  geçerli kalır. Bir erişim satırını kendi mesajının içinde alıntılayan kayıt bir istek sayılmaz.
  PostgreSQL bir kaydı syslog'a parça parça gönderir: kayıt ilk parçadır (`[3-1] ERROR:  ...`), ötekiler
  (`[3-2] STATEMENT:  ...`) onun devamıdır.

  **Laravel ve PHP.** Laravel'in `syslog` sürücüsünün (`laravel[3]: [2026-12-29 10:00:01] production.ERROR: ...`),
  Monolog'un ve Symfony'nin zamansız yazdığı (`app.ERROR: ...`) ve PHP'nin (`php-fpm[12]: PHP Fatal error: ...`)
  kayıtları kendi dosyalarındaki gibi okunur: seviyesi, bağlamı ve istisnasıyla. Mesajın önüne programın adı
  yazılmaz, aynı hata `laravel.log`dakiyle aynı satırı verir. Zaman syslog'unkidir. PHP yığın izinin her satırını
  ayrı bir syslog satırı olarak gönderir; rsyslog satır sonunu olduğu gibi alırsa `#012` diye yazar. İkisi de
  kaydın devamıdır, ayrı gelenler yalnızca programın adı ve süreç numarası kaydınkiyle aynıysa. Mesajın tamamı
  seviyesi yazan bir JSON nesnesiyse (Laravel'in `JsonFormatter`ı, pino) o okunur. syslog'un kestiği bir Laravel
  JSON'u, JSON logundaki bozuk bir satır gibi sayılır.

  nginx'in hata logundaki `FastCGI sent in stderr: "PHP message: ..."` ve PHP-FPM'in `catch_workers_output` ile
  yazdığı `[pool www] child 12 said into stderr: "..."` satırlarının içindeki Laravel ve PHP kayıtları da böyle
  okunur. Seviye sunucununki değil kaydınkidir: bir PHP uyarısı nginx'te `[error]` olsa da WARNING'dir. nginx bir
  isteğin bütün mesajlarını tek satıra yazar, en ağırı okunur. Uygulamanın düz notları (`error_log("...")`) ve
  PHP'nin olmayan metinler sunucunun kaydı olarak kalır.

  **Yazmayan yıl.** Dosyanın son değiştiği an (standart girdide ve canlı izlemede şimdi) logun sonudur.
  Kaydın yılı, onu bu andan en fazla bir gün sonraya koyan en büyük yıldır; bir gün, saat dilimlerinin
  payıdır. Dosya 3 Ocak 2027'de yazıldıysa `Jan  2` 2027'dir, `Dec 30` 2026. Sonuç dosyanın son bir yılındaki
  her kayıt için kesindir: aynı günün bir yıl sonrası sınırı aşar. Önceki satırlara bakılmadığı için logun
  ortasından okumak da aynı yılı verir.
- **klog ve logcat** (`src/yilsiz.rs`) da yılı yazmaz; aynı kuralla bulunur. Mesaj kaynak dosyanın ya da
  etiketin adıyla başlar, satır numarası okunmaz.
- **Zamanı ve seviyesi yazan metin logları** (`src/metin_logu.rs`). Java, Python, .NET ve Go
  kütüphanelerinin satır düzeni ayarlanabilir, bu yüzden biçimler tek tek sayılmaz. Ortak olan kural
  şudur: satır tarihli bir zamanla başlar; seviyeye kadar yalnızca köşeli parantezli bir alan (`[main]`),
  bir sayı ya da ayraçlar (`-`, `|`, sekme) arasında tek bir kelime gelebilir. Seviye zamandan önce de
  yazılabilir. Aralarında başka bir şey varsa satır bir cümledir, kayıt değildir:
  `2026-12-29 10:00:01 Yedek alındı, ERROR yok`.
  - Mesaj modülün adı ve metindir: `magaza.odeme: baglanti koptu`. Modül adının önündeki süreç numarası
    ve iş parçacığı her satırda başkadır, okunmaz. Ada yapışık satır numarası da (`odeme.py:42`) atılır.
  - Seviyesi yazmayan satır bir önceki kaydın devamıdır: yığın izleri, PostgreSQL'in `DETAIL` satırları.
  - PostgreSQL'in `LOG`'u ve loguru'nun `SUCCESS`'i INFO'dur.
  - PostgreSQL seviyeden önce oturumu da yazabilir; hangi alanları yazacağı `log_line_prefix`ten gelir.
    Debian ve Ubuntu'da `[812] magaza@magaza ERROR:  ...`, pgBadger'ın önerdiği ayarda
    `[812]: user=magaza,db=magaza ERROR:  ...`, Amazon RDS'te `:10.0.0.5(51234):magaza@magaza:[812]:ERROR:  ...`.
    Alanlar tek tek okunmaz. Satır, köşeli parantezde süreç numarası yazıyorsa ve PostgreSQL'in seviyelerinden
    birinin ardında iki nokta ile iki boşluk varsa kayıttır; numarasız bir ayarda hatalar okunmaz.
  - MariaDB tek haneli saati boşlukla doldurur: `2026-12-29  9:00:01`.
  - `java.util.logging` kaydı iki satıra yazar: zaman ve yer, altında seviye ve metin. İkisi birlikte bir
    kayıttır; ikinci satır beklenen gibi değilse ilki de kayıt sayılmaz.
  - .NET'in terminal biçimi metni alttaki satıra yazar: kaydın mesajı modülün adı ve o satırdır.
  - Rails istisnaya boş bir satırla başlar: kaydın mesajı alttaki `Sınıf (mesaj):` satırından gelir. İsteğin
    etiketleri (`[istek-no]`) orada atılır.
  - Go'nun `log` paketi seviye yazmaz ama zamanı başka kütüphanelerin yazmadığı biçimdedir
    (`2026/12/29 10:00:01 metin`). Kaydı INFO'dur, `http: panic serving` ve `panic:` CRITICAL.
- **Yalnızca saat yazan loglar** (`src/saatli.rs`): `10:00:01.123 [main] ERROR ...`, `[10:00:01 ERR] ...`.
  Log önce bir kez taranır. Saat bir öncekinden bir saatten çok geriye gittiyse gün değişmiştir; daha küçük
  bir geri gidiş karışan satırlar ya da yaz saatinin bitişidir. Son kaydın günü, onu dosyanın son değiştiği
  ana en yakın koyan gündür (yerel saatle UTC'nin farkı 12 saati aşmaz sayılır), ötekiler geriye sayılır. Ardışık
  iki kaydın arası 23 saatten kısaysa bütün günler doğrudur. Bulunan aralık standart hataya yazılır.
  - İlk 64 KB'ında böyle bir kayıt bulunmayan, ilk kaydı tarihli ya da içinde Laravel'in bir kaydı olan bir
    log böyle sayılmaz; tarihli bir logda ön tarama ilk kayıtta biter.
  - Boru iki kez okunamadığı için geçici bir dosyaya kopyalanır. Canlı izlemede yeni satırların günü
    yazıldıkları andan bulunur.
- **`anahtar=değer` çiftleri** (`src/logfmt.rs`). Satır bir çiftle başlamalı, çiftlerden biri zaman, biri mesaj
  ya da seviye olmalıdır. Adlar JSON'dakilerle aynıdır. Tırnak içindeki kaçışlar (`\n`, `\u015f`) çözülür.
- **Java, Python, .NET, Node.js, Ruby ve Go istisnaları** (`src/yigin_izi.rs`, `src/yigin_izi/`). Kaydın altındaki
  yığın izinden, JSON'da `exc_info`, `exception`, `stack_trace`, `error.stack_trace`, `@x`, `stack` ya da
  `stacktrace` alanından, yoksa `err`, `error` ya da `exception` nesnesinin sınıfından ve `stack`ından okunur.
  - Sınıf, logu yazdıran en dıştaki istisnanındır: Java, .NET ve Node'da ilk satır, Python'da sonuncusu.
    Ruby'de `mesaj (Sınıf)`, `Sınıf (mesaj):` ya da `Sınıf: mesaj` satırındadır; hiçbiri yoksa iz okunmaz.
    Go hatanın türünü yazmaz: sınıfın yerinde `panic` ya da `error` durur.
  - Yer, uygulama kodundaki en içteki çerçevedir. Python'da `site-packages` ve standart kütüphane atlanır,
    Node'da `node_modules` ve `node:`, Ruby'de gem'ler, Go'da standart kütüphane ve indirilen modüller.
    Java ve .NET'te yollar yazmaz; yaygın kütüphaneler paket adlarından tanınır (`org.springframework.`,
    `Microsoft.`). Listede olmayan bir kütüphane uygulama sanılırsa yer onunkidir, ama hep aynıdır.
  - Derleyicinin ürettiği adlar sadeleştirilir: `lambda$al$3` → `lambda$al`, `<AlAsync>d__5.MoveNext` →
    `AlAsync`, `main.al.func1` → `main.al`. Yoksa bir satır eklenince aynı hata başka görünürdü.
  - Dağıtımın klasörü (`/srv/magaza/releases/20261024/`) yerden atılır: her dağıtımda değişir, hata aynıdır.
  - Java ve .NET'te metodun sınıfı da yerin parçasıdır: bir dosyadaki `Odeme$1.run` ile `Odeme$2.run` iki yerdir.
    Anonim sınıfın sırası (`$1`), dosyaya öncesine bir anonim sınıf eklenince kayar.
- **PHP'nin hata logu** ve PHP-FPM'inki. Fatal error ve Parse error CRITICAL, Recoverable fatal error ERROR,
  Warning WARNING, Notice, Deprecated ve Strict Standards NOTICE'tir. Türü mesajda kalır. `error_log()` ile yazılan metin,
  başında bir seviye yoksa INFO'dur. Saat dilimi adla yazıldığı için (`Europe/Istanbul`) yalnızca `UTC`
  okunur, ötekiler dilimi yazılmamış sayılır.
- **Apache'nin hata logunda** sürecin, istemcinin ve `referer`in bilgileri okunmaz. mod_php'nin yazdığı
  hatanın seviyesi türünden gelir.

**Yanlış tanıma.** Bu satırlar bir Laravel kaydının içinde de geçebilir: bir komutun çıktısı, bir
isteğin gövdesi. Bu yüzden yalnızca Laravel'in hiçbir kaydı okunmamışken denenirler; ilk Laravel
kaydından sonra dosyada bir daha bakılmaz ve böyle bir satır o kaydın metnidir. `--desen`
verildiyse de bakılmaz: kullanıcı biçimi söylemiştir.

Seviyesi yazmayan bir satır (`[2026-12-29 10:00:00] uygulama başladı`) logun Laravel'in olduğunu
göstermez; başka bir programın logunda önceki kaydın devamıdır, sonraki kayıtlar okunur. Logun başındaki
`[zaman] kanal.SEVİYE:` ise seviyesi tanınmasa da (`local.TRACE`) Laravel'indir: ardındaki satırlar onun
devamıdır.

Kimin olduğu kesin olmayan satırlar sessizce geçilmez. Laravel'in ilk kaydından önce başka bir programın
kaydı ya da seviyesi tanınmayan bir Laravel başlığı okunduysa, sonradan devam sayılan ama başka bir
programın kaydına benzeyen satırların sayısı standart hataya yazılır.

## Maskeleme

Değişken kısımlar düzenli ifadelerle şu sırayla yer tutuculara çevrilir: URL, dosya yolu,
e-posta, UUID, zaman, IP, sayı. Sıra önemlidir: geniş yapılar önce, tek tek sayılar en son
yakalanır. Yoksa `10.0.3.12` bir IP olarak değil, sayılara bölünmüş olarak maskelenirdi. URL
boşlukta, kapanan parantezde, tırnakta, ters tırnakta ve açılı ayraçta biter: `value
"https://..." is invalid` içindeki kapanış tırnağı ve Guzzle'ın `` `POST https://...` ``
yazdığı ters tırnak maskeye katılmaz. E-posta adresinin alan adı harfle başlayan bir parçayla
biter: `laravel/framework@11.9.2` bir paket sürümüdür, e-posta değildir.

IPv6 adresleri de `<IP>` olur (`2001:db8::1`, `::ffff:192.0.2.1`, `fe80::1%eth0`); köşeli
parantez, port ve ağ uzunluğu yerinde kalır: `[::1]:6379` → `[<IP>]:<SAYI>`. PHP'nin `::`
işareti adres sanılmaz: `Cafe::add()` olduğu gibi kalır.

Sayı, IP, UUID ve zaman bir kelimenin parçası değilse maskelenir: `oauth2` olduğu gibi kalır.
Kelime sınırları ASCII'dir: ASCII olmayan bir harfe yapışık rakam (`Sipariş5`, `4üncü`)
maskelenir. Unicode kelime sınırı daha doğru olurdu ama düzenli ifade kütüphanesinin hızlı
motoru onu ASCII olmayan her baytta çok daha yavaş bir motora devreder: Türkçe mesajlı 400 bin
kayıtlık bir log 0,7 yerine 1,7 saniyede okunurdu.

Sayının üç biçimi daha tanınır:

- **Eksi işareti sayıya dahildir:** `fark=-5` ve `fark=7` ikisi de `fark=<SAYI>` olur; yoksa
  aynı değişkenin iki değeri iki ayrı metin olurdu. İşaret mesajın başında ya da boşluk, `=`,
  `:`, `_`, ayraç gibi ardından değer gelebilen bir karakterden sonra sayılır; `2026-10-24`,
  `sunucu-7` ve `3-5` içindeki çizgi olduğu gibi kalır.
- **Onaltılık sayı:** `0x7ffd4a`.
- **Bir kimliğin sonundaki uzun numara:** alt çizgiden sonra en az altı rakam, `is_1537864556` →
  `is_<SAYI>`. Daha kısası bir adın parçası olabilir (`utf8mb4_0900`, `user_42`).

Virgülle ayrılmış IP adresleri tek bir `<IP>` olur: isteğin kaç vekil sunucudan geçtiği
(`X-Forwarded-For`) olayı değiştirmez.

Bir sorgunun listesi de tek değer olur: `where "id" in (4, 8, 15)` → `where "id" in (<SAYI>)`,
`in (?, ?, ?)` → `in (?)`. Sepette kaç ürün olduğu olayı değiştirmez; yoksa her uzunluk ayrı bir
kalıp olurdu. Yalnızca bütün değerleri aynı yer tutucu olan liste kısalır: `in ('new', 'paid')`
sorgunun kendi parçası olabilir, olduğu gibi kalır.

Dosya yolları `<YOL>` olur. Laravel bir Blade hatasının mesajının sonuna şablonun tam yolunu
ekler:

```text
Route [panel.kampanya.olustur] not defined. (View: C:\Users\İrem\Herd\magaza\resources\views\panel\kampanyalar.blade.php)
→ Route [panel.kampanya.olustur] not defined. (View: <YOL>)
```

Yol maskelenmese aynı hata her şablon için, hatta projeyi açan her bilgisayar için ayrı bir
kalıp olurdu; tablodaki kalıp da 80 karakterde, şablonun adına gelmeden kesilirdi. Hangi
şablon olduğu konum sütununda yazar ([aşağıda](#view-hataları)). Bu ekin yolu `.php)` ile
bittiği için boşluk içerse de (`C:\Users\Ali Veli\Herd\...`) tamamı maskelenir.

Öteki yollar: Windows'ta bir yol sürücü harfiyle başlar (`C:\`, `C:/`). Linux ve macOS'ta `/`
ile başlayan bir yol ancak bir dosya uzantısıyla bitiyorsa maskelenir
(`/var/www/magaza/app/X.php`): böylece `GET /api/urunler/15` gibi URL yolları kalıpta kalır.
Uzantıdan sonra yol sürmemelidir: `GET /api/v1.2/urunler` de bir URL yoludur.

### Gizli veriler

Parola, jeton ve anahtarlar `<GIZLI>` olur; bunun için seçenek gerekmez. Metin soldan sağa bir kez
okunur ve şunlar aranır:

- URL'deki kullanıcı bilgisi: `mysql://app:parola@db/shop` (tamamı zaten `<URL>` değilse).
- Gizli bir adın değeri: `password=`, `"api_key":"…"`, `'token' => '…'`, `DB_PASSWORD=`, `DB_PASS=`,
  `laravel_session=`, `PHPSESSID=`, `_csrf=`; adın sonuna bakılır. `password[]=`, URL'de kodlanmış
  `password%3D` ve komut satırındaki `--password …` da bulunur; XML öğesinin metni
  (`<wsse:Password>…</wsse:Password>`, CDATA ile de) ve `var_dump` çıktısı da. İki noktadan, `Bearer` ve `Basic`ten sonra tırnaksız
  bir metin ancak anahtara benziyorsa (rakam, karışık harf) gizlenir: `Invalid token: expected
  string` ve `Bearer token missing` birer cümledir. `şifre: kiraz` bu yüzden kalır.
  `--password`ten sonraki kelime de böyledir; tırnaktaysa ya da ardından başka bir seçenek geliyorsa her
  kelime gizlenir.
- `Authorization:` satırında şemadan (`Token`, `ApiKey`, `Bearer`…) sonraki anahtar.
- `code=` değeri, yalnızca rastgele görünüyorsa (en az 16 karakter, harf ve rakam sık sık yer değiştirir):
  OAuth dönüşündeki kod gizlenir, `code=404`, `code=E_CONN` ve `code=Oauth2TokenExpiredException` kalır.
- Tek kullanımlık kod, PIN ve kart bilgisi: `otp=`, `pin=`, `cvc=`, `card_number=`, `verification_code=`. Yalnızca
  rakamsa kalıpta zaten `<SAYI>` olur, örnekte gizlenir.
- Bilinen bir önekle başlayan anahtarlar (`sk_live_`, `ghp_`, `AKIA`…), harfi ve rakamı karışık uzun
  metinler, SendGrid'in anahtarı, Slack webhook adresinin yolu, Laravel'in `base64:` anahtarı.
- En az 32 onaltılık rakam, daha uzun bir metnin içindeyse de. Yanındaki metin kalır, çünkü yalnızca anahtarın
  kimin olduğunu söyler: `shpat_<GIZLI>`, `key-<GIZLI>`, `<GIZLI>-us12`.
- Boşluksuz yazılmış IBAN. Kart numarası ise yalnızca örneklerde: kalıpta rakamları zaten maskelenir.

Bir adın ardındaki her şey gizli değildir. Jetonu, oturumu ve anahtarı program üretir; `token=expired` ya da
`session=closed` bir durum bildirir ve kalır, böylece `token=revoked` ile aynı satırda birleşmez. Parolayı ise
insan seçer: `password=expired` yine gizlenir. `pass=` test sonucu da olabilir: `pass=3 fail=0`,
`pass=120ms` ve `pass=ok` kalır. Paroladaki virgül parolanın parçasıdır (`password=abc,def`); ardından yeni bir
ad geliyorsa değer orada biter (`password=abc,user=x`).

Örnek mesaj ve değerler de bu taramadan geçer. Biçime bakan her tarama gibi eksik kalabilir:
sıradan bir kelimeye benzeyen parola (`giriş denemesi: kiraz`) tanınmaz.

### Aynı logdan öğrenilen değerler

Log o parolayı başka bir kayıtta adıyla yazmış olabilir: `giriş başarısız: kiraz-2024!` satırında bir şey belli etmez,
ama `{"password":"kiraz-2024!"}` satırı onun parola olduğunu söyler. Böyle bir değer bütün raporda `<GIZLI>` olur
(`src/ogrenme.rs`); bunun için seçenek yoktur.

**Ne zaman.** Adlar log okunurken toplanır, değerler rapor çıkarılınca gizlenir: log değeri önce adsız, sonra adıyla
yazmış olabilir. Filtreye uymayan kayıtlardan da öğrenilir. Gruplar, sayılar ve satırların sırası hesaplandıktan sonra
olduğu için değişmez; yalnızca gizli değerde ayrılan iki satır ayrı kalır, kalıpları aynı görünür.

Mesajlar bunun için bir kez daha okunmaz: bir mesajda adlı bir değer olabileceğini maskeleme söyler. Yalnızca bir ad
gördüğü ya da içindeki bir adı yutmuş olabilecek bir URL'yi, yolu değiştirdiği mesaja yeniden bakılır. Filtreye uymayan
bir kayıt maskelenmez, onun mesajı ayrıca okunur.

**Hafıza dosyası.** Değer dosyaya yazılmaz, daha önce yazılmış olan silinir. Log değeri bir gün adıyla yazıp ertesi
gün yazmasa da hata aynı hatadır, ilk kez görülmüş sayılmaz; işareti de geçerlidir. Bugünkü log değeri biliyorsa
dosyadaki eski hali de gizlenir. Bilmiyorsa kalıpta değerin kendisi yazar: dosyadaki `<SECRET>` o zaman yerindeki
metni de anlatır, ama yalnızca öğrenilebilecek bir değerse. `giriş başarısız: <SECRET>` biliniyorken
`giriş başarısız: timeout`, `ApiZamanAsimi` ya da `SQLSTATE[42S02]` yazan kayıtlar yeni bir hatadır. Değerin kendisi
saklanmadığı için aynı yerdeki başka bir parola ya da parolaya benzeyen bir numara (`siparis-4821`) ayırt edilmez,
bilinen sayılır. Üretilmiş altı tür 900 değer iki günde iki sırayla denendi: hiçbirinde bilinen hata yeni görünmedi.
Ayırt edilemeyip yeni sayılanlar [sınırlamalarda](sinirlamalar.md) yazar.

**Ayrı liste.** [`--ayri-yaz`](#ayrı-liste) dosyasında da gizlenir. Bellek sınırından sonra gelen mesajlar oraya okunurken
yazılır, değer ise daha sonra öğrenilebilir: okuma bitince yazılmış satırlar aynı dosyanın içinde yeniden gizlenir, ikinci
bir dosya oluşturulmaz. O ana kadar, ya da program yarıda durdurulursa, değer `BİTMEDİ` diye başlayan dosyada durur.
O satırların özgün mesajı saklanmaz: kalıbında yalnızca `admin-<SAYI>!` kadarı kalan bir değer onlarda böyle görünür,
sayısı yine gizlidir.

**Nereden.** Mesajlardan, bağlamdan (`{"password":"…"}`) ve JSON satırlarının bütün alanlarından. Yalnızca parolalar
(`password`, `sifre`, `secret`…), anahtar ve jetonlar (`api_key`, `token`…) ve adreslerdeki parolalar
(`mysql://app:…@db`). Oturum, çerez, tek kullanımlık kod ve `Bearer` ardındaki metin alınmaz: her seferinde
yenidirler ve çoğu biçiminden zaten tanınır.

**Hangi değerler alınmaz.** Yanlış öğrenilen bir kelime bütün rapordan silinirdi:

- 8 karakterden kısa, 256 bayttan uzun ya da boşluklu değerler.
- Yalnızca harflerden ve tirelerden oluşanlar (`kirazbahcesi`): sıradan bir kelime olabilir. Anahtarlarda rakam aranır.
- Bilinen kelimeler ve kısa sayılar çıkınca geriye dört karakter kalmayanlar: `admin-2024`, `password123`.
- Bir programın parçası olanlar: `$yeniParola`, `Hash::make(...)`, `App\Models\User`, `/run/secrets/db`.

**Yazılışlar.** `.env` değerlerindeki gibi (aşağıda): kodlanmış ve kaçışlı halleri de bulunur. Kalıpta bir parçası
yer tutucuya dönüşen değer de (`kiraz-<SAYI>!`) bütün olarak gizlenir. Uzunluk sınırında kesilmiş bir mesajın sonunda
yalnızca başı kalmışsa o da, en az dört karakterse.

**Sınır.** En çok 300 parola ve 300 anahtar hatırlanır; işaretlerden oluşan uzun değerlerde daha az. Dolunca sonrakiler
öğrenilmez, standart hataya bir uyarı yazılır. Listeler doluyken belleğe 3–4 MB eklenir; yalnızca işaretlerden oluşan
"parolalar" yazılmış bir logda 24 MB (geliştirme derlemesinde ölçüldü).

**Ölçüm.** Üretilmiş loglarda, kurallar yazılırken bakılmamış 300 tohumda: içinde rakam ya da işaret olan beş türden
1.500 değerin 1.500'ü adsız geçtiği yerde görünüyordu, öğrenmeyle hiçbiri görünmedi. Yalnızca harflerden oluşan iki
türün 600 değerinin hepsi görünmeye devam etti. Yanlış gizleme: içinde böyle bir değer geçmeyen örnek loglarla
etiketli veride 175 raporun hiçbiri bir bayt değişmedi; örnek listelerindeki bütün değerler öğrenilmişken üç
binden çok sıradan satırın hiçbirinde bir şey gizlenmedi. Bunlar üretilmiş ve seçilmiş verilerdir, gerçek bir logdaki oranı
söylemez.

**Kapsamadıkları.** Değerin adı yalnızca devam satırlarındaysa (bir dizinin dökümü, PostgreSQL'in `STATEMENT` satırı)
ya da başka bir logdaysa öğrenilmez. `--izle` adı okumadan çizdiği bir raporu geri alamaz; sonraki çizimde
gizler. Başka bir programın ortasından böldüğü bir değerin parçası kalabilir. Standart hataya yazılan uyarılarda dosyanın
adı, komuta yazdığınız gibi kalır. Kesin güvence isteyen
[`--guvenli`](#güvenli-rapor) kullanır.

### .env dosyasındaki değerler

`--gizli-dosya .env` o parolayı da bulur, çünkü biçimine değil değerin kendisine bakar: dosyadaki gizli
değerler logda nerede geçerse geçsin `<GIZLI>` olur (`src/gizli.rs`). Program kendiliğinden bir `.env`
aramaz; dosya ancak adı verilirse okunur. Seçenek yinelenebilir.

**Hangi değerler alınır.** Adı gizli olan ayarlarınki; adlara yukarıdaki kurallar karar verir, `.env`'de
`_KEY` ile biten her ad da sayılır. Ayarın adı ne olursa olsun, değerinin içindeki parola da: `DATABASE_URL`
ve `REDIS_URL`'deki parola, Sentry adresindeki anahtar, Slack webhook'unun yolu. Adresin geri kalanı (sunucu,
kullanıcı, veritabanı) gizlenmez.

**Hangileri alınmaz.** Raporu bozacak olanlar:

- 8 karakterden kısa ya da dörtten az farklı karakteri olan değerler. Kısa bir değer başka metinlerin içinde şans
  eseri de geçer: 6 onaltılık basamak bir milyon özetin içinde ortalama iki kez, 8 basamak yüzde bir
  olasılıkla.
- Sıradan değerler: en çok üç bilinen kelimeden ve kısa sayılardan oluşanlar (`password`, `changeme`,
  `connection-refused`, `127.0.0.1`, `2026-10-24`).
- Programın ürettiği bir anahtarın adını taşıyıp anahtara benzemeyenler: `SESSION_COOKIE=magaza_session`,
  `PASSPORT_PRIVATE_KEY=storage/oauth-private.key`.
- `null`, `true`, `false`, `empty` ve boş değerler; bunlar sayılmaz da.

Standart hataya kaç ayarın alındığı, alınmayanların sayısı ve en çok beşinin adı yazılır. Değer yazılmaz. Hiçbir
değer alınmadıysa bu bir uyarıdır.

**Dosya nasıl okunur.** Laravel'in okuduğu gibi (`vlucas/phpdotenv`): `export`, tek ve çift tırnak, kaçışlar,
`#` ile başlayan açıklamalar, tırnak içinde birkaç satır süren değerler (bir PEM anahtarının her satırı ve bütünü
aranır), CRLF, BOM. `${AD}` yerine dosyada daha önce geçen ayarın değeri konur; ortam değişkenlerine bakılmaz.
Tırnaksız `a#b` Laravel için `a`dır; yanlış yazılmış bir parola da logda kalmasın diye `a#b` da aranır.
Okunamayan, klasör olan, 64 KB'tan büyük, UTF-8 olmayan ya da tırnağı kapanmayan bir dosya hatadır: log okunmadan 1
koduyla çıkılır, mesajda dosyanın içeriği yoktur.

**Nerede ve hangi yazılışları aranır.** Her satırda, kaydı toplayan koda girer girmez: satır bundan sonra bölünür,
kesilir, maskelenir ve saklanır. Örnekler, bağlam, yığın izi, hafıza, `--izle` ve arayüz satırı oradan alır.
Değer dosyada yazdığı gibi, URL'de kodlanmış (`%21`, iki kez kodlanmışsa `%2521`) ve JSON'daki gibi kaçışlı
(`\/`, `\"`, `\u00e7`, iç içe JSON'daki `\\\"`) yazılışıyla bulunur. Bütün değerler tek bir düzenli ifadedir, uzunlar
önce; satır bir kez taranır. Dosya adları ve önceden doldurulmuş bir hafıza dosyasının kalıpları da taranır.
Seçenek verilmediyse satırlar taranmaz.

**Gruplar.** Değer geçmeyen bir logun raporu seçenekle ve seçeneksiz bayt bayt aynıdır. Değer bir URL'nin ya da
yolun içindeyse kalıp yine `<URL>` ya da `<YOL>` olur. `--guvenli` ile birlikte verilebilir: orada da
listedeki kelimelerden oluşan dört kelimelik bir parolayı gizler.

**Ne ölçüldü.** `tests/secrets_file.rs` rastgele değerlerle `.env` dosyaları ve bu değerleri mesajda, bağlamda,
istisnada, yığın izinde, adreste, JSON'da ve programın mesajı kestiği yerde taşıyan loglar üretir. Kural
yazılırken kullanılmayan 40 tohumla 320 değerin hiçbiri 440 çıktıda (metin, JSON, Markdown, HTML, `--guvenli`,
`--izle`, boru, birkaç dosya) ve 80 hafıza dosyasında bulunmadı; altı harf ve rakamlık parçaları da arandı.

**Kapsamadıkları:** başka bir programın yalnızca bir parçasını yazdığı değer (PHP yığın izindeki argümanları 15
karakterde keser) ya da iki satıra böldüğü; base64'e, özete ya da HTML'e çevrilmiş değer; UTF-8 olmayan bir
logdaki Türkçe harfli parola; alınmayan değerler; ortam değişkenlerinden gelen `${AD}`. Çok satırlı bir
anahtarın 8 karakterden kısa son satırı, tek başına bir satırda duruyorsa kalır. `--izle` bir satırın sonunu beklemeden
okuyacak olursa değerin ilk yarısı görülebilir. Borudan gelen girdinin geçici kopyası diskte ham haliyle durur.

### Güvenli rapor

`--guvenli` ters yoldan gider: gizli olanı tanımaya çalışmaz, zararsız olduğu bilinen kalır. Programda
sabit bir kelime listesi vardır (`src/safe.rs`). Maskelenmiş mesajın bir belirteci ancak bütün
parçaları bu listede, bir yer tutucu ya da ASCII noktalama ise yazılır; öteki her belirteç `<*>` olur,
yan yana olanlar tek `<*>`. PHP'nin ve Laravel'in kendi istisna sınıfları kalır, ötekilerin,
dosyaların ve `--karsilastir surum`un bulduğu sürümlerin yerine numara yazılır (`<CLASS-1>`, `<FILE-1>`, `<RELEASE-1>`).

```text
Payment failed for Ayşe Yılmaz, card visa-4242   →  Payment failed for <*> card <*>
```

Önad olarak da kullanılan kelimeler listede yoktur (`Metin`, `Çağrı`, `Mark`). Soyadları için bu yetmez,
çünkü hemen her kelime birinin soyadıdır (`Yavaş`, `Kaynak`, `Field`). Bu yüzden büyük harfle başlayan bir
kelime, büyük harfle başlayan gizli bir kelimenin hemen ardındaysa (`Mehmet Yavaş`, `Sally Field`) ya da bir
virgülle önündeyse (`Field, Sally`) listede olsa da gizlenir. `Yavaş sorgu` olduğu gibi kalır.

Bunun üç sonucu ispatlanır (ispatlar `src/safe.rs`'in başında, İngilizce):

1. **Sözlük:** raporda logdan gelen her parça listedeki bir kelime, bir yer tutucu ya da
   noktalamadır.
2. **Rapora kadar geçerlidir:** Drain metni yalnızca boşluktan ve noktalamadan böler; kalıp, değer ve
   örnekte de listede olmayan bir parça oluşamaz.
3. **Bağımsızlık:** zamanları, seviyeleri, satır sayıları, gizlenmeyen kelimeleri ve hangi kayıtların
   aynı sınıf ile yeri paylaştığı aynı olan iki log bayt bayt aynı raporu verir. Rapora bakan biri
   gizlenen metnin ne olduğunu bu yüzden hesapla da bulamaz. `--karsilastir surum` verildiyse hangi kayıtların
   sürüm klasörü yazdığı ve bu klasörlerin sırası da aynı olmalıdır.

`tests/safe.rs` üçüncüyü derlenmiş programla dener: listede olmayan her şeyi değiştirilmiş üç logun
raporları sekiz biçimde karşılaştırılır.

**Güvenceye almadıkları:** yalnızca listedeki kelimelerden oluşan bir parola (`user-test-error`),
önünde `password=` gibi bir ad yoksa kalır. Listedeki bir kelimeyle aynı olan bir soyadı da, yanında
büyük harfle yazılmış gizli bir ad yoksa kalır (`Sayın Yavaş`, `mehmet yavaş`). Zamanlar, seviyeler,
adetler ve kaç farklı değer olduğu rapordadır. Bir mesajın ilk 64 KB'ı okunur: daha uzun bir mesajda kaç
kelimenin sığdığı gizlenen metnin uzunluğuna da bağlıdır. Logun dosya adı (klasörü değil) ve `--maskele`
ile verilen adlar da yazılır; onları siz seçersiniz. İspat programın bu kuralı içindir; testler onu denetler
ama her girdiyi deneyemez.

### Kendi kurallarınız

Uygulamaya özgü değerleri (`SP-1042` gibi bir sipariş numarası, `TR-KDK-8841` gibi bir kod) veylog
bilemez. `--maskele AD=DESEN` ile verilen düzenli ifadeye uyan parça `<AD>` olur:

```text
veylog --maskele 'SIPARIS=SP-[0-9]+' --maskele 'REF=ref=(\w+)' laravel.log
```

Desende grup varsa yalnızca eşleşen ilk grup değişir: `ref=a1b2` → `ref=<REF>`. Kurallar URL, yol,
e-posta, UUID, zaman ve IP'den sonra, sayıdan önce çalışır; sayılar önce maskelense `SP-1042`
çoktan `SP-<SAYI>` olurdu. Verildikleri sırayla uygulanırlar ve bir yer tutucunun içini
değiştirmezler. Boş metne uyan bir desen reddedilir.

### Hız

Kuralların hepsi her mesajda denenmez. Önce mesajın baytlarına bir kez bakılır ve hangi kuralın
bir işareti olduğu bulunur (`://`, `@`, bir rakam...); işareti olmayan kural çalışmaz. En sık
kural olan sayı düzenli ifadesiz, elle aranır. Sonuç bütün kuralları denemekle aynıdır; bunu
rastgele 40 bin mesajla bir test sınar.

## Drain

Kalıp çıkarma için He ve arkadaşlarının
[Drain](https://jiemingzhu.github.io/pub/pjhe_icws2017.pdf) algoritması (ICWS 2017) kullanılır.
Mesajlar teker teker işlenir:

1. Mesaj boşluklardan belirteçlere bölünür.
2. Sabit derinlikli bir ağaçta önce belirteç sayısına, sonra ilk belirtece göre dal seçilir.
   İçinde rakam ya da maskelenmiş bir değer olan belirteçler (`db-<SAYI>.ic:<SAYI>`) ve dolmuş
   bir düğüme gelen yeni belirteçler ortak `<*>` dalına gider. Böylece her mesaj bütün kalıplarla değil, yalnızca birkaç adayla
   karşılaştırılır.
3. Varılan yapraktaki her kalıp için benzerlik hesaplanır: aynı konumda aynı olan
   belirteçlerin oranı.
4. En iyi benzerlik eşiği geçerse mesaj o kümeye katılır ve kalıpta farklı olan konumlar
   `<*>` olur; geçmezse yeni bir küme açılır.

```text
Zamanlanmış görev başladı: kurlar:guncelle
Zamanlanmış görev başladı: yedek:al
→ 4 belirtecin 3'ü aynı: 3/4 = 0,75 ≥ 0,7
→ Zamanlanmış görev başladı: <*>
```

| Ayar | Varsayılan | Açıklama |
|---|---|---|
| Önek derinliği | 1 | Kaç baş belirtece göre dallanılacağı. Laravel hata mesajlarında değişken çoğu zaman ikinci sıradadır (`View [x] not found.`), bu yüzden yalnızca ilk belirteç kullanılır. |
| Benzerlik eşiği | 0,7 | Bir mesajın kümeye katılması için gereken en düşük benzerlik. `--esik` ile değiştirilebilir. |
| En fazla çocuk | 100 | Bir düğümün en fazla dal sayısı; dolunca yeni belirteçler `<*>` dalına gider. Bir yaprakta bundan fazla değer alan konum [değişkendir](#değişken-konumlar). |
| Esnek eşik | açık | Eşik, büyük ihtimalle değişken olan farklılıkların oranında gevşer (aşağıda). |

Eşiğin örnek logdaki etkisi:

| Eşik | Kalıp | Etkisi |
|---|---|---|
| 0,4 | 22 | İki farklı yavaş SQL sorgusu anlamsız tek bir kalıpta birleşir. |
| **0,7** | 23 | Sorgular ayrı kalır; zamanlanmış görevler birleşir. |
| 0,8 | 24 | `giriş` ve `çıkış` ayrılır; zamanlanmış görevler, adları [kodsal biçimde](#kategorik-konumlar) olduğu için birleşmeye devam eder. |

Yanlışlıkla birleştirilen yeni bir hata eski bir kalıbın içinde kaybolacağı için varsayılan
eşik temkinli seçildi.

### Esnek eşik

Sabit bir eşik kısa mesajlarda sorun çıkarır: `Yanıt süresi 120ms` ile `Yanıt süresi 95ms`
mesajlarında 3 belirtecin 2'si aynıdır (0,67 < 0,7) ve her değer ayrı bir kalıp olur. Eşiği
düşürmek ise uzun mesajlarda farklı SQL sorgularını birleştirir. Bunun yerine eşik, büyük
ihtimalle değişken olan farklılıkların oranında gevşer:

```text
eşik = 0,7 × (n − değişken fark) / n
```

Burada `değişken fark`, farklı olan (ya da kalıpta `<*>` olan) ve iki şarttan birini sağlayan
konumların sayısıdır: iki tarafında da rakam var (kalıpta `<*>` varsa mesajın tarafında) ya
da konum yaprakta [değişken](#değişken-konumlar). Rakam fikri Drain'in
[genişletilmiş sürümünden](https://arxiv.org/pdf/1806.04356) gelir: içinde rakam olan
belirteçler büyük ihtimalle değişkendir.

| Mesajlar | Değişken fark | Eşik | Benzerlik | Sonuç |
|---|---|---|---|---|
| `Yanıt süresi 120ms` / `95ms` | 1 | 0,47 | 0,67 | Birleşir: `Yanıt süresi <*>` |
| `Yanıt süresi 120ms` / `uzun` | 0 | 0,70 | 0,67 | Ayrı kalır: rakam yalnızca bir tarafta |
| `Ödeme alındı` / `Ödeme reddedildi` | 0 | 0,70 | 0,50 | Ayrı kalır |
| `S3 yüklemesi tamamlandı` / `başarısız` | 0 | 0,70 | 0,67 | Ayrı kalır |

Makaledeki formülden farkı, bütün rakamlı belirteçleri değil yalnızca iki tarafında da rakam
olan **farklılıkları** saymasıdır. `S3` gibi rakam içeren ama sabit olan bir kelime eşiği
gevşetmez; `Unauthenticated.` ile `kullanici42` gibi yalnızca birinde rakam olan iki mesaj da
birleşmez.

Kümelerin eşikleri böylece farklı olabilir. Mesaj, eşiği geçen kümelerin en benzerine katılır
(eşitlikte Drain'deki gibi daha çok `<*>` içeren, yani daha genel kalıba): en benzer küme
eşiği geçmese de bir başkası geçebilir. Esnek eşik kapalıyken eşik herkes için aynıdır ve bu
kural klasik Drain'in kuralıyla aynı sonucu verir.

Birleşmenin üç sınırı vardır:

- **Tutunacak yer.** Ortak belirteçlerden en az biri bir kelime olmalıdır. Yalnızca
  maskelenmiş bir değeri ya da noktalaması ortak olan iki mesaj birleşmez: `onExtend <SAYI>` ile
  `onStandUp <SAYI>` ayrı olaylardır. Ortak kelimesi olmayan bir birleşme, ancak bütün
  farklılıkların iki tarafında da rakam varsa (`a1b2 c3d4` ile `e5f6 g7h8`) ya da farklı
  konumların hepsi yaprakta değişken, geri kalanı aynıysa (`ayşe <SAYI>`, 100'den çok adla) olur.
  Tek ortak yanı bir değişken konum olan iki mesaj birleşmez.
- **HTTP yöntemi.** Aynı konumunda farklı yöntemler (`GET`, `HEAD`, `POST`, `PUT`, `PATCH`,
  `DELETE`, `OPTIONS`) olan iki mesaj, geri kalanı ne kadar benzerse benzesin birleşmez: erişim
  loglarında on belirtecin sekizi aynıdır ama `GET` ile `DELETE` aynı olay değildir.
- **Komut adı.** `artisan`'dan sonra yazan komutu farklı olan iki mesaj da birleşmez:
  `Scheduled command ['…' 'artisan' stok:esitle] failed with exit code [1].` ile aynı cümlenin `sepet:temizle` yazanı iki
  ayrı görevin hatasıdır. Zamanlayıcının çalıştırdığı başka programlar da (`Scheduled command [yedekle.sh] …`) adlarıyla
  ayrılır. Komutun seçenekleri (`--tur=gunluk`) değişken kalır. `artisan`, tırnak içindeyse, bir klasörle yazılmışsa
  (`/srv/app/artisan`) ya da `php`'den sonra geliyorsa komuttur; `New artisan ayse.demir approved` bir cümledir.
- **Tek kelimelik mesajlar.** Bütün tek belirteçli mesajlar (`Unauthenticated.`,
  `odeme.basarisiz`) aynı yapraktadır; orada değişken konum aranmaz. Rakamsız olanlar yalnızca
  birebir aynıysa birleşir, rakamlı olanlar (kimlikler, özetler) tek bir `<*>` kümesinde
  toplanır. Böylece binlerce farklı olay adı olsa da her mesaj en fazla iki kümeyle
  karşılaştırılır.

Kalıptaki `<*>` içeride boşluk içeren bir işaretle tutulur; belirteçler boşluklardan
bölündüğü için mesajdaki hiçbir kelimeyle karışmaz. Mesajda yazılı bir `<*>` bu yüzden
sıradan bir kelimedir ve birebir aynı mesajlar birleşir; hafıza dosyası da ikisini ayrı tutar
([hafıza](cikti-bicimleri.md#hafıza)). Karışsaydı her biri ayrı bir küme
açar, 20 bin satırlık bir log yaklaşık 10 saniye sürerdi.

**Kalıbın metni.** Kümeleme bütün belirteçleri karşılaştırır, ama raporda `<*>` belirtecin
yalnızca değişen kısmının yerine yazılır: o konumdaki bütün belirteçlerde aynı olan anahtar,
ayraç, tırnak ve noktalama kalır.

```text
Giriş kullanıcı=ayşe, tamam
Giriş kullanıcı=ali, tamam     → Giriş kullanıcı=<*>, tamam     (Giriş <*> tamam değil)
Undefined array key "ad"
Undefined array key "fiyat"    → Undefined array key "<*>"
```

Baştan en çok son `=`, ayraç ya da tırnağa kadar, sondan yalnızca kapanan ayraç, tırnak ve
noktalama tutulur; kelimeler harflerinden bölünmez (`SendInvoice` ile `SendEmail` `Send<*>`
olmaz). Bir kapanan ayraç, açıldığı değere aittir: `run()` ile `handle()` `<*>)` değil `<*>`
olur. Yeni bir mesaj ortak kısmı yalnızca daraltabilir; yazılan metin bu yüzden kümedeki her
mesaj için doğrudur ve kümelemeyi etkilemez.

### Değişken konumlar

Rakam içermeyen bir değer kısa mesajlarda birleşmez. Kaba kuvvetle giriş denenen bir
uygulamanın logu:

```text
[2026-10-24 03:12:07] production.WARNING: Bilinmeyen kullanıcı: ahmet
[2026-10-24 03:12:07] production.WARNING: Bilinmeyen kullanıcı: admin
[2026-10-24 03:12:08] production.WARNING: Bilinmeyen kullanıcı: root
```

Üç belirtecin ikisi aynıdır (0,67 < 0,7) ve rakam yoktur: her ad ayrı bir küme açar. 40 bin
denemelik bir log 40 bin satırlık bir tabloya dönüşür; üstelik her yeni mesaj yapraktaki
bütün kümelerle karşılaştırıldığı için süre mesaj sayısının karesiyle artar (bu kural
eklenmeden önce yaklaşık bir dakika).

Drain'in 2. adımdaki dolu düğüm kuralı (en fazla 100 dal) yaprakta da uygulanır: bir
yapraktaki kümelerin kalıplarında bir konum **100'den fazla farklı belirteç** aldıysa o konum
değişkendir ve oradaki farklılıklar rakamlı farklılıklar gibi eşiği gevşetir. Kalıp
`Bilinmeyen kullanıcı: <*>` olur ve yaprak büyümeyi bırakır.

Konumun değişken olduğu ancak 101. değer görülünce anlaşılır; o zamana kadar açılmış 100
küme ayrı kalırdı. Bu yüzden böyle bir konum bulunursa mesajlar bu bilgiyle bir kez daha,
baştan kümelenir. Değişken konum yoksa (logların çoğunda) tek tur yeter. Sonuç: 40 bin
deneme tek bir satırda, saniyenin dörtte birinde.

Sınırın 100 olması temkinlidir: `Ödeme alındı` ile `Ödeme reddedildi` gibi farklı olaylar
aynı konumda yüz farklı kelime almaz. Sayım da ancak bir yaprakta 100'den fazla küme olunca
başlar; yaprakların çoğunda hiç yapılmaz. Değerlerin kendisi değil 64 bitlik özetleri
saklanır: yalnızca kaç farklı değer görüldüğü önemlidir.

Her konumu 100'den az değer alan ama değerlerinin birleşimleri sayısız olan mesajlar (üç
konumda yüzer ad: `<ad> <eylem> <nesne>`) hiçbir konumu değişken yapmaz; yaprak yine büyür.
Bir yaprakta 1 000 küme olunca (en fazla çocuk × 10) hiçbir kümeye benzemeyen yeni mesajlar
yaprağın tek bir taşma kümesinde toplanır; kalıbında yalnızca onlarda ortak olan belirteçler
kalır. Böylece bir mesajın karşılaştırıldığı kümelerin sayısı sınırlı olur: 40 bin böyle mesaj 33
yerine 1,7 saniyede kümelenir. Gerçek loglarda yapraklar bunun çok altındadır.

Yaprağı bir INFO seli doldurduğunda ondan sonra gelen nadir bir kritik hata taşma kümesinde
kaybolmamalıdır. Bu yüzden dolu bir yaprakta da her seviyenin kendi payı ve kendi taşma kümesi
vardır: DEBUG, INFO ve NOTICE birlikte 250, WARNING 250, ERROR 500, CRITICAL ve üstü 1 000 küme
(`drain::Share`). Bir seviyenin seli ötekinin payını kullanamaz. Bir yaprakta en çok 2 750 küme olur.
Dolmamış yapraklarda pay yoktur; kümeler paysız olacaklarıyla aynıdır. Nadir hata selle aynı
seviyedeyse pay onu korumaz; onu [selden ayırma](#selden-ayırma) arar.

8'den fazla kümesi olan bir yaprakta kalıpların belirteçlerinin 4 baytlık özetleri de yan yana
tutulur. Mesaj önce bu özetlerle karşılaştırılır; seçilmesi artık mümkün olmayan kümelerin metni
hiç okunmaz. Özetler yalnızca hangi kümelere bakılacağını belirler, sonucu değiştirmez.

İlk belirteci rakamlı mesajların ortak `<*>` dalında birbiriyle ilgisiz mesajlar yan yana
durur. Orada bir mesaj ailesinden öğrenilen değişken konum, başka bir mesajı ancak öteki
konumları da tutuyorsa birleştirir: 101 farklı adla `Kod7 dosyası <*>` kalıbı oluşsa da
`Rapor dosyası hazır` ona katılmaz, çünkü `Rapor` ile `Kod7`'nin yalnızca birinde rakam var.

Geliştirme sırasında [Drain3](https://github.com/logpai/Drain3) (Python, 0.9.11) ile
karşılaştırıldı. Depodaki örnek loglarda, iki gerçek geliştirme logunda ve 20 bin ile 124 bin
mesaj arasındaki üç sentetik logda birebir aynı kümeleri ve kalıpları veriyor. Esnek eşik
açıkken de: eşiğin gevşemesi bu loglarda hiçbir birleşmeyi değiştirmiyor. Esnek eşik
Drain3'ten yalnızca eşiği gevşeten farklılıklarda (iki tarafında da rakam olan ya da 100'den
fazla değer alan bir konumda) ayrılır; 40 bin farklı kullanıcı adlı logda olduğu gibi.

Esnek eşik kapalıyken bilinen farklar, gerçek loglarda görülmeyen girdilerdedir: Drain3
rakamı Unicode'a göre tanır (`²`, `٣`), belirteçleri Python'un `split()`'iyle böler (`\x1c`
gibi ayırıcılar da boşluk sayılır) ve mesajda yazılı bir `<*>`'ı joker sayar.

#### İstek adresleri

Bir erişim logunun mesajı iki belirteçtir: `GET /urun/mavi-kazak`. Yüzden fazla ürünü olan bir sitede ikinci
belirteç değişken sayılır ve bütün istekler `GET <*>` satırında toplanır; 500 dönen `/odeme` binlerce değerden biri
olur. Oysa adres tek bir değer değil, ağaçta bir yerdir. Bu yüzden saklanmış bütün istekler, rapor kurulurken yöntem
ve adresin bölümleriyle bir ağaca konur (`src/drain/routes.rs`):

```text
GET ─┬─ /sepet                      → GET /sepet
     ├─ /urun ─┬─ /mavi-kazak    ┐
     │         ├─ /kirmizi-etek  ├─ → GET /urun/<*>
     │         └─ …              ┘
     └─ /uye ─ /<*> ─ /siparis      → GET /uye/<*>/siparis
```

Kökten başlayarak her yerde, ardından gelen bölümler ya sabittir (her biri kendi dalıdır) ya da değerdir (hepsi tek
`<*>` dalıdır):

1. Rakamlı bir bölüm (`ab12cd`) kimliktir; aynı yerde iki farklısı varsa değerdir. API sürümü (`/v2`) sabittir.
2. Farklı bölüm sayısı 100'ü geçmiyorsa ötekiler sabittir.
3. Geçiyorsa yalnızca öne çıkanlar sabittir. Her seviyeye ayrı bakılır: bölüm, o yerdeki kayıtların en az yüzde
   birindeyse ve ortanca bölümden rastlantıyla açıklanamayacak kadar sıksa (en az iki kat, farkı da ortancanın
   karekökünün en az üç katı) öne çıkar. O seviyede en çok 10 farklı bölüm varsa hepsi öne çıkar: trafiğin binde biri ama
   hataların tamamı olan `/odeme` böylece kendi satırında kalır.

Satırlar 1.000'i geçerse 100 sınırı, geçmeyene kadar yarıya indirilir. Seçimler bütün isteklerin toplamlarından
yapıldığı için satırlar kayıtların sırasına bağlı değildir. İstekler hiç birleşmemişse bu adım
çalışmaz.

Bir isteğin adresi dosya yolu olarak maskelenmez: `GET /css/site.css`, `GET <PATH>` olmaz. Sayılar, UUID'ler, e-postalar ve
jetonlar maskelenir.

#### Karışık satırlar

Taşma kümesindeki mesajların ortak yanı neredeyse yalnızca uzunluklarıdır. Tek bir satır gibi
görünürler ama aynı hata olmayabilirler. Rapor bunu gizlemez: başında kaç kaydın kaç satırda
toplandığını, satırın kendisinde de karışık olduğunu yazar. Kümede tek bir mesaj varsa satır karışık
sayılmaz. Hangi mesajların toplandığı logda aranabilir; örnek ve en sık değerler satırda durur.

#### Selden ayırma

Selle aynı seviyedeki nadir bir hata da taşma kümesine düşer. Okuma bitince sel artık tarif edilebilir;
ona benzemeyenler kendi satırlarına çıkarılır (`drain::outliers`). Kümede en çok 50 mesaj varsa ortada sel
yoktur, her biri kendi satırını alır. Daha çoksa üç şey ayrılır, bu sırayla:

- **Aile:** kelimelerinin yarısından çoğu ortak, ötekileri değişen mesajlar. Mesajına kullanıcı adı ya da
  kupon kodu yazan bir hatanın kayıtları böyledir; hepsi tek satır olur.
- **Tekrar eden:** kümedeki ortanca mesajın en az iki katı kadar görülmüş mesaj.
- **Yabancı:** kelimelerinin yarısından çoğu, kendi konumunda en çok 5 farklı mesajda geçen mesaj.

**Rastlantı.** Birkaç kelimeyi karıştırıp duran bir sel kendini de tekrarlar, kelimelerini de paylaşır. Bu yüzden
sel her kelimenin kaç mesajda geçtiğiyle tarif edilir ve her ölçüt, kelimeler birbirinden bağımsız dağılsaydı ne
bulunacağıyla karşılaştırılır: payları p₁, p₂, … olan kelimeler bir arada n·p₁·p₂·… mesajda beklenir. Bir satır,
ancak rastlantı bütün selde o türden en çok 50 satır açabilecek kadar şaşırtıcıysa açılır
([kanıtlar ve ölçümler](plans/AYNI-SEVIYE-SEL-TASARIMI.md#ölçütlerin-yenilenmesi)).

**Satır sayısı.** Bir ölçüt mesajların yirmide birini ya da daha azını seçtiyse hepsi gösterilir, en çok 1 000 satır.
Daha çoğunu seçtiyse selin kendisini tarif etmeye başlamıştır: satırlar orantılı azalır, onda birde 50'ye iner ve en
belirginleri kalır. Seçilenler bir artınca satırlar en çok bir eksilir.

Ayrılanlar kendi aralarında yeniden kümelenir, bu kez değişken konum aranmadan: birbiriyle ilgisiz yüz hata her
konumu değişken gösterir ve hepsi yeniden tek kalıpta birleşirdi.

**Boş yerin dağıtılması.** Yaprağın payları (CRITICAL'a 1 000, ERROR'a 500 küme) okurken dağıtılır ve ne
geleceği bilinmediği için küçüktür. Okuma bitince raporda ve [bellek bütçesinde](#bellek-sınırı) ne kadar yer
kaldığı bellidir (`depo::yer_dagit`). Önce yukarıda ayrılan satırlar açılır: ağır seviyeler önde, yer yetmezse
taşma kümeleri arasında eşit bölünür. Kalan yer, taşan öteki CRITICAL ve ERROR mesajlarına kendi satırlarını açar:

- Bir taşma kümesinin **birden çok kez görülen** mesajları bir gruptur, **bir kez görülenleri** ayrı bir grup.
- Yer: tekrar edenlere rapor başına 50 000, bir kez görülenlere 10 000 satır, ikisi de bellek bütçesinde kalan
  yer kadar. Açılan mesajlar birbirleriyle karşılaştırılır; bu iş raporda en çok 40 milyar kelime çiftidir
  (birkaç saniye). 50 000 mesaj 16 kelimeye, 10 000 mesaj 400 kelimeye kadar açılır, daha uzunlarından sığan
  kadarı.
- Önce bütünüyle sığan gruplar açılır: CRITICAL ve üstü, sonra ERROR; içlerinde önce küçük gruplar.
- Sığmayanlar artan yeri aynı sırayla bölüşür. Aynı seviyedekilerin payı eşittir, az isteyenin artırdığı
  ötekilere kalır. Bir gruptan önce en çok görülen mesajlar açılır, eşitlerde önce gelen. Daha önce sığmayan
  bir grup hiç açılmazdı: 12 000 farklı CRITICAL'dan 1 000'inin satırı vardı, şimdi 10 000'inin.
- Bir grup sınırını (bir kez görülen ERROR'larda küme başına 500, ötekilerde yukarıdaki satır sayıları) aştıkça
  selin kendisi olmaya başlar: her fazla mesaj bir satır eksiltir, sınırın iki katında hiçbiri kalmaz. Böylece bir
  mesaj daha gelince yüzlerce satır birden kapanmaz. Her satırı başka olan bir ERROR seli de her çalıştırmada yeni
  satırlar açıp `--hafiza`nın "ilk kez" listesini doldurmaz.

İstisnası olan kayıtlara bakılmaz; onları parmak izi zaten ayırır. Selin kelimeleriyle yazılmış ve bir kez
görülmüş bir hatayı büyük bir selden ayıracak bir bilgi yoktur, o karışık satırda kalır. Canlı izlemede ayırma her
çizimde o ana kadar okunanla (süre sınırı varsa penceredekilerle) yeniden yapılır.

#### Kendi satırı olmayan hatalar

Selden ayırmadan sonra da bazı önemli kayıtlar karışık bir satırda ya da [bellek sınırından](#bellek-sınırı)
sonraki `<DIGER>` satırında kalabilir. Sayıları tamdır ama tabloda görünmezler. ERROR ve üstünde böyle bir
kayıt varsa rapor bunu başında söyler (`src/gorunmeyen.rs`):

```text
  Karışık       : 2 satırda 501 kayıt; çok fazla farklı mesaj olduğu için toplandılar, aynı hata olmayabilirler
  Uyarı         : 400 ERROR kaydı (2026-10-24 10:28:20 → 2026-10-24 10:34:59) tabloda ayrı görünmüyor: kendi satırı yok, karışık satırlarda sayıldı
                  Ayrı görmek için: veylog --lang tr --seviye error --hepsi storage/logs/laravel.log
```

**Sayım.** CRITICAL ve üstü ile ERROR ayrı sayılır. Her [alt grubun](#akışlı-okuma-ve-bellek) seviyesi tektir, kayıt sayısı, ilk ve
son zamanı tamdır; uyarı karışık ve `<DIGER>` satırlarındakileri toplar. Bir kaydın alt grubu, onun da satırı tek
olduğu için kendi satırında sayılanlarla uyarıdakilerin toplamı o seviyedeki bütün kayıtlardır. Yalnızca böyle bir
satır varsa hesaplanır, okurken bir iş yapılmaz. `--ilk` yüzünden yazılmayan satırlar uyarıya girmez: satırları
vardır, tablonun altında "… satır daha" diye söylenir.

**Komut.** `--seviye` kayıtları maskelemeden ve kümelemeden önce eler, yani düşük seviyeli bir sel o okumada ne
yaprak ne bellek harcar. O seviye ve üstünde bir yaprağın aldığından (1 000) çok farklı mesaj yoksa hiçbir yaprak
dolamaz, hepsi ayrılır; mesajı saklanmamış her kayıt burada ayrı bir mesaj sayılır. Bellek sınırına ulaşıldıysa bir
koşul daha vardır: en çok 10 000 alt grup. Bu kesin değildir, her birine ortalama 50 KB yeteceğini varsayar. Bu
koşullar tutmuyorsa komutun yanına hepsinin ayrılmayabileceği yazılır; çoğu zaman yine ayrılırlar. Raporda daha düşük
seviyeli kayıt yoksa sel o seviyededir ve filtre bir şey değiştirmez: komut yazılmaz, `--ayri-yaz` ve daha kısa
bir zaman aralığı önerilir.

Komut, logu aynı biçimde okuyan seçenekleri (`--baslangic`, `--desen`, `--gizli-dosya`…) ve dosyaları yazıldıkları
gibi yineler; çıktı biçimini, karşılaştırmayı, `--hafiza`yı yinelemez, hiçbir dosyayı değiştirmez. Boşluklu adlar
tırnaklanır. Şu durumlarda komut yerine yalnızca eklenecek seçenekler yazılır: log standart girdiden ya da bir borudan
okunduysa, `--guvenli` ya da `--maskele` verildiyse (yol ve desen gizli olabilir), ad `--gizli-dosya`nın bir değerini
taşıyorsa ya da bir kabuğa güvenle yazılamıyorsa. HTML raporu klasörleri hiç göstermediği için, klasörlü bir yolda da böyledir.

##### Ayrı liste

`--ayri-yaz DOSYA` bu kayıtların maskeli mesajlarını bir dosyaya yazar (`src/ayri_liste.rs`;
[dosyanın biçimi](cikti-bicimleri.md#ayrı-liste)). Selin kendisi ERROR olduğunda seviye filtresi işe yaramaz, mesajları
görmenin yolu budur. `--ilk` ve sıralama listeyi değiştirmez: tabloya yazılmayan satırların da satırı vardır.

**Tek okuma.** Log liste için ikinci kez okunmaz:

- Karışık satırlardaki mesajlar zaten depodadır; okuma bitince sayıları, ilk ve son zamanlarıyla yazılırlar.
- [Bellek sınırından](#bellek-sınırı) sonra gelip mesajı saklanmayan ve hiçbir kalıba benzemeyen kayıtlar geldikleri
  anda listeye geçer. Hangilerinin olduğu ikinci bir okumada bulunamazdı: bir mesajın sığıp sığmadığı o anki belleğe
  bağlıdır.

Bu yüzden boru, birkaç dosya ve sıkıştırılmış dosya da düz bir dosya gibi çalışır. Logun kopyası diske yazılmaz,
geçici dosya açılmaz; okunurken büyüyen ya da döndürülen bir log listeyi rapordan farklı kılmaz. Sınırdan sonra gelenler
8 MB'a kadar bellekte bekler ve aynı mesajlar tek satırda toplanır; daha çoğu geldiği sırayla yazılır, o zaman bir mesaj
birkaç satırda olabilir. Seçenek verilmediyse okurken fazladan bir iş yapılmaz.

**Sağlama.** Sonda listedekilerin sayısı uyarının saydıklarıyla karşılaştırılır; tutmuyorsa dosya `EKSİK` diye başlar.
Kendi satırında sayılanlar ve listedekiler o seviyedeki bütün kayıtlardır. Dosya sınırına gelmedikçe eksik olmaz, fazla olabilir:
bir yaprak dolduktan sonra bellek de dolduysa, Drain'in [ikinci turu](#değişken-konumlar) yazılmış bir kaydı sonradan
karışık sayılmayan bir satıra koyabilir. Başlık ve standart hatadaki not fazlaların sayısını söyler.

**Dosya.** Yalnızca seçenek verilince ve okumadan önce oluşturulur; o adda bir dosya, klasör ya da bağlantı varsa
program 1 koduyla biter ve hiçbir şeyin üzerine yazmaz. Unix'te yalnızca sahibi okuyabilir. Yazarken `BİTMEDİ` diye
başlar, bitince `TAMAM` ya da `EKSİK` olur: Ctrl+C ile durdurulan bir çalıştırmanın dosyası tam görünmez. Disk dolarsa
dosya silinir, rapor yine çıkar ve kod 1 olur. Log okunamazsa liste de kalmaz.

**Boyu.** En çok 1 GB. Önce CRITICAL ve üstü yazılır; ERROR'lar sekizde birini onlara bırakır, okunurken yazılanlar
yarısında durur. Sığmayanların sayısı ve zamanları dosyanın sonunda `BURADA DURDU` diye yazar, başında ve standart
hatada da söylenir. Çıkış kodu değişmez.

`--izle` ve `--arayuz` ile birlikte kullanılamaz: ikisinin de raporu bitmez. `--hafiza` ile aynı dosya verilemez.

#### Gevşek kalıptaki önemli hatalar

Konumlarının yarısından çoğu joker olan bir kalıp (`Islem <*> <*> <*>`) birçok olayı toplayabilir. İçine tek bir
CRITICAL düşerse satırın tamamı CRITICAL görünür: "150 001 kayıt, CRITICAL". Bu yüzden böyle bir kümede daha
önemli olan azınlık okuma bitince kendi satırlarına çıkarılır (`Depo::onemli_azinliklar`): önce CRITICAL ve
üstü, sonra ERROR. Şu durumlarda ayrılmaz:

- Kendi seviyesindeki ve daha önemsiz kayıtların yirmide birinden çoğuysa: azınlık değildir.
- Aynı mesaj daha düşük bir seviyede de yazılmışsa: aynı olaydır.
- 100'den çok farklı mesajı varsa: kendisi de değişken bir kalıptır.

### Kategorik konumlar

Yüz farklı değer sınırı sıradan kelimeler içindir. Oysa kısa mesajlardaki değişkenlerin
çoğu koddan gelir ve kelimeye benzemez:

```text
[2026-10-25 09:00:03] production.INFO: İş tamamlandı: App\Jobs\FaturaGonder
[2026-10-25 09:00:05] production.INFO: İş tamamlandı: App\Jobs\EpostaGonder
[2026-10-25 09:02:40] production.WARNING: Sipariş 1051 durumu ORDER_PENDING olarak kaldı
[2026-10-25 09:05:40] production.WARNING: Sipariş 1052 durumu ORDER_FAILED olarak kaldı
```

Bir uygulamada yüz farklı iş sınıfı olmaz; her sınıf ayrı bir kalıp olurdu. Bir belirtecin
**biçimi** ise ne olduğunu söyler. Belirtecin cümleden gelen kısmı (baştaki açan ayraç,
sondaki kapatan ayraç ve noktalama: `[App\Jobs\X]`, `ORDER_CREATED:`) soyulduktan sonra
biçimi şunlardan biridir:

| Biçim | Örnek | Ne? |
|---|---|---|
| sınıf | `App\Jobs\FaturaGonder`, `\App\Models\Urun`, JSON'daki `App\\Jobs\\X` | Ters bölüyle ayrılmış ad alanlı PHP sınıf adı |
| sabit | `ORDER_CREATED`, `HTTP_2` | Büyük harfli, en az bir alt çizgili |
| tanımlayıcı | `FaturaGonder`, `hizSiniri`, `fatura_gonder`, `$urun` | deveAdı, PascalAdı, yilan_adi, PHP değişkeni |
| noktalı | `odeme.basarisiz`, `kurlar:guncelle`, `ornek.test` | Noktayla ya da iki noktayla parçalanmış ad: olay, komut, yapılandırma anahtarı, sunucu adı |
| tırnaklı | `'fiyat'`, `"dsn"` | Tek ya da çift tırnakla sarılı tek kelime |
| sözcük | `Ödeme`, `alındı`, `GET`, `SQLSTATE` | Yalnızca harfler; kısa büyük harfli kelimeler de |
| diğer | `<SAYI>`, `oauth2`, `->`, `` `urunler` `` | Geri kalan her şey |

İlk beşi **kodsal** biçimlerdir. İki belirteç farklı ama ikisi de aynı kodsal biçimdeyse
fark, iki tarafında da rakam olan bir fark gibi [eşiği gevşetir](#esnek-eşik):
`İş tamamlandı: App\Jobs\FaturaGonder` ile `İş tamamlandı: App\Jobs\EpostaGonder` 3 belirtecin
2'sinde aynıdır (0,67 < 0,7); eşik 0,7 × 2/3 ≈ 0,47'ye iner ve ikisi `İş tamamlandı: <*>`
olur. Konum **kategoriktir**: değerleri bir kümeden gelir. `Ödeme alındı` ile
`Ödeme reddedildi` iki sıradan kelimede ayrılır, eşik gevşemez ve iki olay ayrı kalır. Kodsal
bir değerle sıradan bir kelime (`Durum: ORDER_FAILED`, `Durum: hazır`) ya da iki ayrı kodsal
biçim (`ORDER_FAILED`, `odeme.bekliyor`) de birleşmez. Karar anlıktır,
[ikinci tur](#değişken-konumlar) gerekmez.

Ağacın [ilk belirteç dalı](#drain) da bunu bilir: kodsal biçimli bir baş belirteç, rakamlı
belirteçler gibi ortak `<*>` dalına gider. Yoksa `ORDER_CREATED olayı işlendi` ile
`ORDER_FAILED olayı işlendi` hiç karşılaştırılmazdı.

Temkinli kalan yerler:

- Kısa büyük harfli kelimeler sözcüktür: `GET /api/urunler` ile `POST /api/urunler` farklı
  olaylardır; `ORDER_CREATED` ancak alt çizgisiyle sabit olur.
- SQL'in ters tırnaklı tablo ve sütun adları (`` `urunler` ``) kodsal sayılmaz: tablosu farklı
  iki yavaş sorgu, iki ayrı sorgudur ve [eşik tablosundaki](#drain) gibi ayrı kalır.
- Tek kelimelik mesajlar değişmez: `odeme.basarisiz` tek başına bir olay adıdır,
  `odeme.basarili` ile birleşmez.
- Kuyruk adları, durum kelimeleri (`emails`, `default`, `pending`) sıradan kelimelerdir; yüz
  farklı değer sınırı onlar için geçerlidir.

Örnek logdaki `Zamanlanmış görev başladı: kurlar:guncelle` ve `yedek:al` kayıtları zaten
0,7'de birleşiyordu; eşik 0,8'e çıkarılınca da birleşmeye devam eder, çünkü komut adları
noktalı biçimdedir.

Rapor her kalıbın her `<*>` konumunun değerlerini sayar ([kalıp raporu](#kalıp-raporu)):
`değerler: App\Jobs\FaturaGonder ×2, App\Jobs\EpostaGonder ×1`. Bu sayım rapor zamanında,
depodaki maskeli mesajlardan yapılır; her farklı maskeli mesaj zaten bir
[alt gruptur](#akışlı-okuma-ve-bellek), ek bellek gerekmez. Rakamlı farklılıklarla ya da
yüz değer sınırıyla açılan konumlar da sayılır: `Kullanıcı <SAYI> <*> yaptı` kalıbının
`giriş ×8, çıkış ×1` değerleri, Drain'in sözdizimine bakıp birleştirdiği iki olayı görünür
kılar.

## Hata parmak izi

Aynı PHP mesajı kodun birçok yerinden gelebilir: `Attempt to read property "ad" on null`
hem kategori sayfasında hem ürün sayfasında oluşabilir. Drain yalnızca mesaja baktığı için
bunları tek kalıpta birleştirir, oysa bunlar iki ayrı hatadır.
[Sentry](https://docs.sentry.io/concepts/data-management/event-grouping/) gibi hata takip
araçları bu yüzden hataları mesajla değil, stack trace'in uygulamaya ait kısmıyla tanır.
veylog bunun sade bir halini kullanır: istisna sınıfı, uygulama kodundaki ilk satır ve o
satırın içinde bulunduğu fonksiyon.

Laravel bir istisnayı loglarken bağlama sınıfını, fırlatıldığı yeri ve stack trace'i yazar
(satırlar kısaltıldı):

```text
[2026-10-24 09:14:20] production.ERROR: SQLSTATE[23000]: ... {"exception":"[object] (Illuminate\\Database\\UniqueConstraintViolationException(code: 23000): ... at /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connection.php:819)
[stacktrace]
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Connection.php(779): ...
#1 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Query/Builder.php(3780): ...
#2 /var/www/magaza/app/Http/Controllers/KayitController.php(38): Illuminate\\Database\\Eloquent\\Model->save()
#3 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/ControllerDispatcher.php(46): ...
#4 /var/www/magaza/public/index.php(17): ...
#5 {main}
"}
```

Parmak izi şöyle çıkarılır:

1. Bağlamda `[object] (Sınıf(code: ...` başlığı aranır; buradan istisna sınıfı alınır.
   Mesaj çok satırlıysa bağlam bir sonraki satırlardan birinde başlar.
2. Başlık `[stacktrace]` satırına kadar sürer, çünkü istisna mesajı da çok satırlı olabilir.
   Son satırının sonundaki `at dosya:satır` istisnanın fırlatıldığı yerdir. Yol parantez
   (`C:\Program Files (x86)\...`) ya da ` at ` içerebilir: ardından `:satır)` gelen ve mutlak
   olan yol seçilir.
3. Stack trace'in çerçeveleri (`#2 dosya(satır): çağrı`) okunur. `[previous exception]` ile
   başlayan kısım bu istisnanın sardığı önceki istisnadır: parmak izine katılmaz,
   [ayrıca gösterilir](#önceki-istisnalar).
4. Proje kökü vendor klasöründen önceki kısımdır (`/var/www/magaza/`) ve yollardan silinir;
   hiçbir yolda vendor yoksa `/storage/framework/views/` içeren ilk yoldan bulunur. Yollarda
   birden çok vendor geçiyorsa (proje `vendor` adlı bir klasörde, `/home/ali/vendor/magaza/`;
   ya da bir paket kendi vendor klasörünü taşıyor) kök, hemen altında bir giriş noktası
   (`public/index.php`, `artisan`) ya da uygulama kodu olan vendor'dan bulunur. Böylece
   her dağıtımda klasör adı değişse de (`releases/20261024/`) konum aynı kalır. Sıra
   önemlidir: sıfır kesintili dağıtımlarda (Forge, Envoyer, Deployer) `storage` bütün
   dağıtımların paylaştığı bir klasördür ve derlenmiş şablonun yolu dağıtımın klasörünün
   dışındadır; yığın izinde vendor'dan önce gelse de kök vendor'dan bulunur. Kaydın kendi
   yollarında ikisi de yoksa, örneğin yığın izi olmayan ölümcül bir hatada, logun başka
   kayıtlarında bulunan kökler denenir. Onlar da yoksa kök, dağıtımın klasörüdür
   (`releases/` altında adı yalnızca rakam olan klasör).
5. Adaylar içten dışa taranır: önce fırlatıldığı yer, sonra onu çağıranlar. `vendor/` ve
   `storage/framework/views/` altında olmayan, giriş noktası da (`artisan`,
   `public/index.php`, Octane'de `public/frankenphp-worker.php`, Symfony'de `bin/console`, eski
   Laravel'lerde `server.php`) olmayan ilk dosya seçilir.
   Middleware'in isteği bir sonraki adıma ilettiği satır atlanır.
6. Seçilen satırın içinde bulunduğu fonksiyon, yığın izinde bir sonraki satırda çağrılan
   fonksiyondur ([satır değil fonksiyon](#satır-değil-fonksiyon)).

Örnekteki istisna vendor'da fırlatıldı; uygulama kodundaki ilk satır `#2`'dir, `#3` onun
`store()`'un içinde olduğunu söyler:
`app/Http/Controllers/KayitController.php:38, store() (UniqueConstraintViolationException)`. Hata
tamamen vendor içinde oluştuysa, örneğin bir kuyruk işinin deneme hakkı bittiyse, konum
"uygulama kodunda bulunamadı" olarak gösterilir.

Sınıf ve konum iki durumda yetmez; kimliğe birer şey daha katılır:

- **HTTP durumu.** `HTTP request returned status code 404` ile `500` aynı sınıftan, aynı yerden gelir ve sayılar
  maskelendiği için aynı kalıptadır. İstisnanın kodu bir HTTP hatasıysa (400–599) ayrı satırdadır ve sınıfın
  yanında yazar: `(RequestException 404)`. Başka kodlar katılmaz: bir uygulama koda sipariş numarası da
  yazabilir.
- **Konu.** Hatanın uygulama kodunda yeri yoksa mesajdaki ilk sınıf adı:
  `App\Jobs\FaturaGonder has been attempted too many times.` Kuyruk hataları hep vendor içinde oluşur; konu
  olmasa bütün işlerinki tek satırda toplanırdı. Mesajda sınıf yoksa ve mesaj bir veritabanı hatasıysa
  (`SQLSTATE[` ile başlıyorsa) konu, veritabanının söylediği kolon, tablo ya da kısıt adıdır:
  `column "kargo_firmasi" does not exist` ile `column "stok" does not exist` JSON'da da iki hatadır. İçinde rakam olan
  ad (`siparisler_2026_10`) sayılmaz; bir kalıpta 100'den çok farklı ad görülürse ad değişkendir, hiçbiri sayılmaz.

Etiketli Laravel hatalarındaki etkisi:
[tests/data/laravel_lab](../tests/data/laravel_lab/README.md). Gerçek Laravel'in yazdığı loglarda ölçülen sonuç:
[doğruluk raporu](DOGRULUK-RAPORU.md#6-gerçek-laravel).

Parmak izi Drain'in kalıplarını yalnızca **böler**: aynı kalıptaki kayıtlar farklı yerlerden
geliyorsa ayrı satırlarda görünür. Aynı yerden gelen farklı kalıplar ise birleştirilmez,
çünkü bir yardımcı fonksiyondaki tek bir `throw` birbirinden bağımsız birçok hatanın ortak
yeri olabilir.

### İstisnanın metni

Bağlamda verilen bir istisnada kaydın mesajı yalnızca ne yapılamadığını söyler, neden istisnanın
metnindedir:

```php
Log::error('Siparis tamamlanamadi', ['exception' => $e]);
```

Metin satırın altında, `istisna:` ile gösterilir (aşağıdaki, programın gerçek çıktısıdır):

```text
$ veylog --dil tr laravel.log
laravel.log: 30 satır
  Kayıt         : 6
  Devam satırı  : 24
  Yetim satır   : 0
  Zaman aralığı : 2026-12-30 11:00:00 → 2026-12-30 11:00:05

Seviyeler:
  ERROR        6

Kalıplar: 1 farklı mesaj → maskeleyince 1 → Drain ile 1 kalıp (eşik 0,7) → parmak iziyle 1 grup
  adet  seviye     ilk       son       kalıp
     6  ERROR      11:00:00  11:00:05  Siparis tamamlanamadi
                                       konum: /var/www/app/Services/Odeme.php:12, cek() (OdemeHatasi)
                                       istisna: Kart limiti yetersiz ×3
                                                Banka baglantisi koptu ×3
```

- **Yinelenmez.** Kaydın mesajında geçen bir metin gösterilmez: `report($e)`, yakalanmayan istisna ve
  `'Olmadı: '.$e->getMessage()` onu zaten söyler. `Log::error($e)`de mesaj metnin kendisidir. Önce mesajın ve
  metnin logda yazılan hallerine, sonra maskelenmişlerine bakılır; birinde geçmesi yeter. Böylece
  `password=...` mesajında gizlenen bir değer, tek başına bir istisna metni olarak da görünmez. Güvenli raporda
  yalnızca maskelenmiş hallerine bakılır.
- **Mesajlar gibi maskelenir.** Gizli değerler, e-postalar ve sayılar yer tutucu olur; güvenli raporda yalnızca
  bilinen kelimeler kalır.
- **Kısadır.** Boş olmayan ilk satırı alınır, en çok 300 karakteri; bir SQL sorgusu sayfalarca sürebilir.
  Terminalde her metin 80 karakterlik sütuna sığdırılır.
- **Gruplamaz.** Farklı metinler aynı satırda kalır: en sık üçü adetleriyle, kalanı `+4 başka` diye yazılır.
- **Sınırlıdır.** Bir mesajın bir istisnasıyla ilk 32 farklı metin saklanır (güvenli raporda bir mesajla 256);
  sonrakiler sayılır ama listelenmez: `68 kayıtta listelenmeyen metinler`. Saklanan her metin 200 bayt ve kendi
  boyu kadar, o metnin kayıtları için açılan alt grup da ötekiler kadar yer tutar; ikisi de
  [bellek bütçesine](#bellek-sınırı) yazılır. Bütçe dolduktan sonra yeni metin saklanmaz: yer, yeni hatalara kalır.

Java, Python, .NET, Node.js, Ruby ve Go istisnalarında metin yığın izinin başlığından okunur; iç içe istisnalarda
sınıfı gösterilen istisnanınkidir.

### Önceki istisnalar

PHP'de yakalanan bir istisna başka bir istisnayla sarılabilir (`new OdemeHatasi('...', previous: $e)`). Laravel bunu
kendisi de yapar: her `QueryException`'ın içinde PDO'nun istisnası vardır. Monolog hepsini aynı kayda yazar, dıştakinin
yığın izinden sonra `[previous exception]` ile. veylog bu bağı kurmaz, logdan okur:

```text
$ veylog --dil tr laravel.log
...
  adet  seviye     ilk       son       kalıp
     6  ERROR      11:00:00  11:00:05  Siparis tamamlanamadi
                                       kullanıcı: 4
                                       konum: app/Services/Odeme.php:12, cek() (OdemeHatasi)
                                       önceki istisna: QueryException (Connection.php:825) ← PDOException (Connector.php:66) ×4
                                                       RedisException (PhpRedisConnector.php:161) ×2
```

- **Dıştan içe yazılır.** Satırdaki hatanın doğrudan sardığı istisna baştadır, en derindeki sonda. Ok yalnızca
  hangisinin hangisini sardığını söyler; "neden" denmez, çünkü logda yazan bu değildir
  ([araştırma](arastirma-zincir-yasam.md)). Uzun bir zincirin ilk ikisi ve sonuncusu yazılır:
  `A (a.php:1) ← B (b.php:2) ← +5 başka ← C (c.php:3)`.
- **Sınıfı ve fırlatıldığı yer gösterilir, mesajı gösterilmez.** Yer çoğunlukla vendor içindedir. Klasörü yalnızca
  JSON'da yazar. Derlenmiş bir Blade şablonunda dosyanın adı bir özettir; yerine `derlenmiş şablon` yazılır.
- **Gruplamaz.** Parmak izi aynı kalır. Bir hatanın kayıtları farklı istisnaları sarıyorsa en sık üç zincir
  adetleriyle yazılır (eşitlikte logda önce görülen), kalanı `+4 başka` olur. Satırın her kaydında aynı zincir
  varsa adet yazılmaz; adetler satırınkinden azsa öteki kayıtlarda önceki istisna yoktur.
- **Okunan biçimler.** Monolog'un satır biçimi (yığın izleriyle ya da onlarsız; satır sonları `\n` diye tek satıra
  yazılmışsa da, syslog'da `#012` ile de), `JsonFormatter`'ın iç içe `previous` nesneleri ve PHP'nin kendi istisna
  metni (`Next ...`). Sonuncusu en içtekinden başlar; sırası çevrilir.
- **Yollar proje köküne göredir**, hatanın yerindeki gibi: her dağıtımın kendi klasörü olsa da zincir aynıdır.
- **Güvenli raporda** sınıflar ve yerler, hatanın kendisindeki gibi, numaradır: `<CLASS-2> (<FILE-7>)`. Aynı numara aynı
  sınıf ya da yer demektir. Önceki istisnanın fonksiyonu yazılmadığı için bir hatanın fonksiyonla tanınan yeriyle
  aynı satırda olsa bile ayrı bir numara alır.
- **Sınırlıdır.** Bir mesajın bir istisnasıyla ilk 256 farklı zincir saklanır; sonrakiler sayılır ama listelenmez:
  `44 kayıtta listelenmeyenler`. Saklananlar [bellek bütçesine](#bellek-sınırı) yazılır, bütçe dolunca yenisi saklanmaz.
- **Maliyeti yalnızca zinciri olan kayıtlardadır.** Yığın izi zaten `[previous exception]` satırına kadar okunuyordu;
  şimdi kalan satırlara da bir kez, yalnızca nasıl başladıklarına bakılır. Yığın izi olmayan istisnalarda başlığın
  satırı bir kez daha aranır.

### Satır değil fonksiyon

Satır numarası kodla birlikte değişir. Bir dağıtım `SiparisServisi.php`'nin başına dört satır
eklerse dosyadaki her hata dört satır aşağı kayar: satırla tanınan bir hata dağıtımdan sonra
başka bir hata gibi görünür ve `--karsilastir` onu hem "kaybolan" hem "yeni çıkan" sayar.
Konum bu yüzden dosya ve satırın içinde bulunduğu fonksiyondur:
`app/Services/SiparisServisi.php:38, kargoUcreti()`. Satır gösterilir ama kimliğe katılmaz;
gösterilen, o hatanın en yeni kaydınınkidir: kod değiştiyse güncel satır.

Yığın izinin her satırı bir yeri ve o yerde çağrılan fonksiyonu yazar. Bir yerin içinde
bulunduğu fonksiyon, bir sonraki satırda çağrılan fonksiyondur (gerçek bir Laravel 13
logundan, kısaltıldı):

```text
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Foundation/Bootstrap/HandleExceptions.php(265): Illuminate\\Foundation\\Bootstrap\\HandleExceptions->handleError()
#1 /var/www/magaza/app/Services/SiparisServisi.php(34): Illuminate\\Foundation\\Bootstrap\\HandleExceptions->Illuminate\\Foundation\\Bootstrap\\{closure}()
#2 /var/www/magaza/app/Http/Controllers/SiparisController.php(23): App\\Services\\SiparisServisi->kargoUcreti()
```

`SiparisServisi.php:34`, `kargoUcreti()`'nin içindedir. İstisna çoğu zaman yığın izinde
bulunmayan bir yerde fırlatılır; o yerin fonksiyonu ilk satırda çağrılan fonksiyondur. PHP'nin
bir uyarısından doğan `ErrorException`'da (`Undefined array key`) ise fırlatıldığı yer yığın
izinde de görünür: Laravel'in hata işleyicisi oradan çağrılmış gibidir (`#1`). Fonksiyonu da o
satırınkidir.

Kimliğe fonksiyonun sınıfsız adı katılır (`kargoUcreti`); dosya zaten kimliktedir. Sınıf
katılsaydı bir trait'teki tek bir hata, trait'i kullanan her sınıf için ayrı bir satır olurdu:
PHP trait'teki bir metodu onu kullanan sınıfın adıyla yazar (`App\Models\Urun->kaydet()`,
`App\Models\Siparis->kaydet()`), dosya ve satır ise aynıdır. Gösterilen ad da sınıfsızdır:
`kargoUcreti()`, `bul()`, migration'ların anonim sınıfında `up()`. Tam ad JSON çıktısındadır:
`App\Services\SiparisServisi->kargoUcreti` (trait'teki bir metotta kayıtların ilkininki).

**Closure'lar.** PHP 8.4'ten önce bir sınıftaki bütün closure'lar aynı adla yazılır:
`App\Services\SiparisServisi->App\Services\{closure}`. İki metottaki iki closure'ı ayırmak için
closure'ın tanımlandığı fonksiyon da bulunur. Closure çoğu zaman tanımlandığı yerden bir
fonksiyona verilir, o fonksiyon da onu çağırır:

```text
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/Concerns/ManagesTransactions.php(35): App\\Services\\SiparisServisi->App\\Services\\{closure}()
#1 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Database/DatabaseManager.php(502): Illuminate\\Database\\Connection->transaction()
#2 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Support/Facades/Facade.php(364): Illuminate\\Database\\DatabaseManager->__call()
#3 /var/www/magaza/app/Services/SiparisServisi.php(12): Illuminate\\Support\\Facades\\Facade::__callStatic()
#4 /var/www/magaza/app/Http/Controllers/SiparisController.php(11): App\\Services\\SiparisServisi->olustur()
```

Closure `DB::transaction()`'a 12. satırda verildi. Yığın izinde closure'dan dışa doğru aynı
dosyadaki ilk satır (`#3`) onu tanımlayan fonksiyonun içindedir: `olustur()`. Konum
`{closure:olustur()}` olur. PHP 8.4 bunu closure'ın adına kendisi yazar
(`{closure:App\Services\SiparisServisi::olustur():12}`); o zaman addan okunur, sonuç aynıdır.
Satır numarası addan atılır. Tanımlandığı satır yığın izinde yoksa (closure bir değişkende
saklanıp başka bir yerden çağrıldıysa) yalnızca `{closure}` yazılır. Rota dosyalarındaki
closure'ların sahibi yoktur: `routes/web.php` Laravel'in kendi sınıfının içinde yüklenir ve
closure'ları onun adıyla yazılır; bu ad gösterilmez.

**En üst düzey.** Rota dosyası yüklenirken oluşan bir hatada kod bir fonksiyonun içinde
değildir: yığın izinde bir sonraki satır `require(...)`'dır. Çalıştırılan bir betiğin en üst
düzeyinde de `{main}`'dir. Bu konumlar satırla belirlenir.

**Çağrısız yığın izi.** Monolog'un JSON biçiminde yığın izinde yalnızca yerler yazılır
(`"trace":["/var/www/magaza/app/Http/Controllers/KayitController.php:38", ...]`); yığın izi
kapalıysa yalnızca fırlatıldığı yer bilinir. Böyle bir kaydın fonksiyonu logun başka
kayıtlarından öğrenilir: okunan her yığın izinin uygulama kodundaki satırları bir haritaya
yazılır (`dosya:satır` → fonksiyon). Okuma bitince satırla kalmış konumlar bu haritaya bakılarak
fonksiyonla belirlenir; bir kanal JSON yazıyorsa ya da log biçimi değiştirildiyse aynı hatanın
JSON ve metin kayıtları böyle birleşir. Harita yalnızca kesin bilgiyle çalışır: aynı satır iki
farklı fonksiyonda görüldüyse (log bir dağıtımı aşıyor ve satır başka bir fonksiyona kaymış)
o satır kullanılmaz; trait'teki bir satırın farklı sınıflarla görülmesi aynı fonksiyondur. Logun
hiçbir yığın izinde geçmeyen bir satır da satırla kalır.

**Kayan satırlar.** Satırla kalmış bir konum yeni sürümde birkaç satır kayınca başka bir hata gibi
görünürdü. Sıfır kesintili dağıtımlarda kaydın sürümü yolunda yazar (`releases/41/`, `releases/42/`);
veylog iki sürümün satırlarını bununla eşler. Bir dosyada aynı kalıptan, sınıftan ve HTTP durumundan
hatalar iki sürümde de aynı sayıda satırdaysa satırlar sırayla eşlenir: 38 ve 90, yeni sürümde 41 ve
93 olmuştur. Kod eklemek satırları kaydırır, sıralarını bozmaz; dosyanın öteki hatalarıyla bu sırada
çelişen eş alınmaz. Hangisinin yanlış olduğu belli değilse ikisi de alınmaz ve hata iki satırda
kalır. `--konum satir` ile satırlar eşlenmez.

`--konum satir` 0.1'in davranışıdır: konum dosya ve satırdır. Aynı fonksiyonun iki satırında
aynı istisna sınıfı ve aynı kalıpla oluşan iki hata fonksiyonla tek satır olur; satırla
ayrılır.

Gerçek Laravel 13 çıktısıyla sınandı. Dört hata (bir `DB::transaction()` closure'ında, bir
`Collection::map()` closure'ında, bir PHP uyarısında ve bir rota closure'ında) hem Laravel'in
metin biçiminde hem yığın izi kapalı JSON'da loglandı; sonra servisin başına dört satır eklenip
aynı istekler tekrarlandı. Varsayılan konumla 16 kayıt 4 satırda kaldı, JSON kayıtları metin
kayıtlarıyla birleşti ve `--karsilastir` dağıtımda hiçbir hatayı yeni saymadı. `--konum satir`
ile 7 satır oldu; üç hata hem kaybolan hem yeni çıkan sayıldı. Kişisel bir projenin 13 MB'lık
geliştirme logunda 169 satır 158'e indi: farklı sürümlerde başka satırlarda görünen aynı
hatalar birleşti. Satır numarası ters yönde de yanıltıyordu: bir denetleyicinin 19. satırı bir
sürümde `create()`'in, sonraki bir sürümde `show()`'un içindeydi. Satırla iki ayrı metodun
hataları tek satırdı; fonksiyonla ayrıldılar.

### PHP istisna metni

`report($e)` ve yakalanmayan istisnalar bağlama yazılır. `Log::error($e)` ise istisnayı
bağlama koymaz: Laravel onu metne çevirip mesaj olarak yazar. Metin PHP'nin
`Throwable::__toString()`'idir (gerçek bir Laravel 13 logundan, yollar kısaltıldı):

```text
[2026-10-25 17:38:17] local.ERROR: RuntimeException: Dize olarak loglanan istisna in /var/www/magaza/routes/web.php:24
Stack trace:
#0 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/CallableDispatcher.php(39): Illuminate\Routing\RouteFileRegistrar->{closure}()
#1 /var/www/magaza/vendor/laravel/framework/src/Illuminate/Routing/Route.php(254): Illuminate\Routing\CallableDispatcher->dispatch()
...
#48 {main}
```

veylog bu metni şöyle okur:

1. Kaydın satırlarında `Stack trace:` aranır; yoksa kayıt bir istisna metni değildir. Başka
   hiçbir şey ayrıştırılmaz.
2. `Stack trace:`'ten önceki satırın sonu ` in dosya:satır`'dır: istisnanın fırlatıldığı yer.
   Mesaj ` in ` içerebilir, yer sondan aranır. Mesajı satır sonu içeren istisnalarda
   (Laravel'in HTTP istemcisinin hataları) başlık birkaç satır sürer.
3. Sınıf başlığın ilk satırındadır: `Sınıf: mesaj`. Mesaj boşsa başlık yalnızca `Sınıf in yer`
   olur.
4. İstisna başka bir istisnadan doğduysa PHP önce en içtekini yazar, sonra her birini boş bir
   satır ve `Next` ile. Logu yazdıran istisna en sondadır; parmak izi ve mesaj ondan alınır.
   Bağlamdaki istisnada da önceki istisnanın yığın izi okunmaz.
5. Yığın izinin satırları bağlamdakiyle aynı biçimdedir (`#2 dosya(satır): çağrı`) ve aynı
   kurallarla taranır.

Kaydın mesajı istisnanın mesajıdır, `report($e)`'nin yazdığı gibi; aynı hata iki yolla
loglansa da tek satırda birleşir:

```text
     2  ERROR      14:03:11  14:05:40  Ödeme alınamadı: sipariş <SAYI>
                                       örnek: Ödeme alınamadı: sipariş 1047
                                       konum: app/Services/OdemeServisi.php:64, tahsilEt() (RuntimeException)
```

İstisnanın önüne bir açıklama da yazılabilir: `Log::error('Ödeme başarısız: ' . $e)`. PHP sınıf
adlarına bir kısıt koymaz, `Ödeme` de bir sınıf adı olabilir; bu yüzden yalnızca istisna adı
gibi görünen bir ad sınıf sayılır: ad alanı içeren (`App\Exceptions\OdemeHatasi`) ya da
`Exception` veya `Error` ile biten (`RuntimeException`, `TypeError`). Satır böyle bir adla
başlıyorsa açıklama yoktur; başlamıyorsa bir boşluktan sonra gelen ilk böyle ad sınıftır,
öncesi açıklamadır. Kaydın mesajı açıklamayla istisnanın mesajıdır:
`Ödeme başarısız: Bağlantı koptu`.

Bağlamda `\` işareti JSON kaçışıyla `\\` diye yazılır, istisna metninde ise tektir
(`App\Services\X`, `C:\Users\...`). Okunan her sınıf adı ve yol bu yüzden önce çözülür;
parmak izleri çözülmüş halleriyle karşılaştırılır. Aynı hata hangi yolla loglanmış olursa olsun
aynı parmak izini taşır. Kök de çözülmüş yollardan bulunur: istisna metnindeki bir kaydın
vendor yolu, bağlamla loglanmış ve kendi yollarında vendor geçmeyen bir kaydın kökünü verir.

Gerçek Laravel 13 çıktısıyla sınandı: aynı istisnalar (çok satırlı mesajı olan bir HTTP
istemcisi hatası, önceki istisnası olan bir ödeme hatası, mesajsız bir istisna) bağlamla,
`Log::error($e)` ile ve açıklamalı `Log::error('...' . $e)` ile loglandı. Bağlamla ve
`Log::error($e)` ile loglananlar aynı satırda birleşti; açıklamalılar aynı yeri gösteren ayrı
satırlar oldu.

### Middleware

Bir route middleware'inden geçen her istekte, sonraki adımlarda oluşan her hatanın yığın
izinde middleware'in `return $next($request);` satırı da bulunur. Denetleyicide tanımsız bir
metot çağrıldıysa (`Call to undefined method ...::duzenle()`) uygulama kodundaki tek satır
budur; ama hatanın yeri orası değildir, istek yalnızca oradan geçmiştir. Yığın izinin her
satırı o satırda yapılan çağrıyı da yazar ve bu satırdaki çağrı, Laravel'in Pipeline'ındaki
bir closure'dır:

```text
#3 /var/www/magaza/app/Http/Middleware/YoneticiMi.php(13): Illuminate\\Pipeline\\Pipeline->Illuminate\\Pipeline\\{closure}()
```

PHP 8.4'ten beri closure'ın adında nerede tanımlandığı da yazar:
`Illuminate\\Pipeline\\Pipeline->{closure:Illuminate\\Pipeline\\Pipeline::carry():184}`. İki
yazılış da tanınır ve bu satırlar aday sayılmaz. Middleware'in başka bir çağrısı (ör.
`abort_if()`) hatanın yeri olabileceği için atlanmaz.

### View hataları

Blade şablonundaki bir hata `ViewException` olarak loglanır ve Laravel mesajın sonuna
şablonun yolunu ekler: `Undefined variable $urun (View: /var/www/magaza/resources/views/vitrin.blade.php)`.
Hata, şablonun PHP'ye derlenmiş halinde (`storage/framework/views/8748fa....php`) oluşur; o
dosyanın adı bir özettir ve satırı Blade dosyasındaki satıra karşılık gelmez. Şablondaki bir
`route()` hatası da yanıt hazırlanırken, denetleyici döndükten sonra oluştuğu için yığın
izinde denetleyici bulunmaz. Bu yüzden view hatalarının konumu şablonun kendisidir, satır
numarası olmadan. Şablon başka bir şablonun içindeyse Laravel her düzey için bir `(View: ...)`
ekler; ilki hatanın oluştuğu şablondur. Şablon bir paketin vendor klasöründeyse uygulama kodu
sayılmaz ve yığın izine bakılır.

```text
$ veylog --ilk 8 ornekler/karisik.log
...
     2  ERROR      09:48:21  09:49:05  Route [panel.kampanya.olustur] not defined. (View: <YOL>)
                                       örnek: Route [panel.kampanya.olustur] not defined. (View: C:\Users\İrem\Herd\ma…
                                       konum: resources/views/panel/kampanyalar.blade.php (ViewException)
     1  ERROR      09:52:37  09:52:37  Call to undefined method App\Http\Controllers\KampanyaController::duzenle()
                                       konum: uygulama kodunda bulunamadı (Error)
     1  ERROR      09:55:10  09:55:10  Undefined variable $urun (View: <YOL>) (View: <YOL>)
                                       örnek: Undefined variable $urun (View: C:\Users\İrem\Herd\magaza\resources\view…
                                       konum: resources/views/partials/urun-karti.blade.php (ViewException)
     1  ERROR      09:57:44  09:57:44  Trait "App\Traits\Disariaktarilabilir" not found
                                       konum: app/Http/Controllers/RaporController.php:5 (FatalError)
  … 5 satır daha; tümünü görmek için --hepsi
```

Son satırdaki ölümcül hatanın yığın izi yoktur (`#0 {main}`); yalnızca fırlatıldığı yer
bilinir ve orada vendor geçmez. Kök, logun diğer kayıtlarından bulunur.

**Derlenmiş şablonlar** uygulama kodu sayılmaz. Şablondaki sıradan bir hata `ViewException`
olarak loglandığı için derlenmiş şablonda kalan hatalar yalnızca ölümcül hatalardır
(`Maximum execution time of 30 seconds exceeded`); onların yeri de rastgeledir: süre o an
nerede dolduysa orasıdır. Böylece aynı zaman aşımı, bir kez şablonda bir kez vendor'da
yakalansa da tek satırda kalır.

Kişisel bir Laravel projesinin 13 MB'lık geliştirme logunda (699 kayıt) 282 view hatasının
hepsi kendi şablonunu gösteriyor; middleware'e bağlanmıyor. Tanımsız bir denetleyici metodunu
çağıran 53 kayıt "uygulama kodunda bulunamadı" diyor (eksik metot mesajda yazıyor) ve süre
sınırına takılan 9 ölümcül hata tek satırda toplanıyor.

### Windows yolları

Herd ya da Laragon'da yolların ayracı `\`'dir ve bağlam JSON olduğu için logda `\\` diye
yazılır: `C:\\Users\\İrem\\Herd\\magaza\\vendor\\...`. Yol okunurken kaçış çözülür, proje kökü
`\vendor\`'dan da bulunur ve konum gösterilirken ayraç `/` olur:
`database/migrations/2026_10_25_090000_create_kuponlar_table.php:11, up()`. Giriş noktası da
(logda `public\\index.php`) aynı yolla tanınır. Gerçek bir geliştirme logunda migration hatalarının
konumu böylece migration dosyası olarak bulundu; önceden vendor'daki `Connection.php:822`
görünüyordu.

Monolog 3.10 (Ocak 2026) ve sonrası, Windows'ta istisnanın yerindeki ve yığın izindeki her ters bölüyü `/` yapar,
sınıf adlarındakileri de: `C:/Users/İrem/Herd/magaza/app/Services/Sepet.php(12): App/Models/Urun->fiyat()`.
Mesajdaki `(View: C:\Users\...)` olduğu gibi kalır. Bu yüzden şablonun yolu kökle ayraçların yazılışına bakılmadan
karşılaştırılır; sınıf ve fonksiyon adlarındaki `/` de `\` sayılır: PHP'de bir adda `/` olamaz.

## Saat dilimleri

Laravel'in varsayılan biçimi saat dilimi yazmaz (`2026-10-24 14:03:11`); zaman uygulamanın
saat dilimindedir (`config/app.php`'deki `timezone`). Monolog'un ISO 8601 biçimi ve JSON
satırları yazar (`2026-10-24T14:03:11.123456+03:00`). Bir logda saat dilimleri karışabilir:

- Yaz saatine geçişi kapsayan bir log: `+03:00` ile yazılmış kayıtların ardından `+02:00`
  ile yazılmışlar gelir. Saat dilimi yok sayılsa 02:30'da yazılan bir kayıt 03:10'dakinden
  sonra sıralanırdı; gerçekte ondan 40 dakika öncedir.
- Saat dilimi değiştirilmiş bir uygulama ya da farklı dilimlerdeki sunucuların birleştirilmiş
  logları.

Bütün zamanlar bu yüzden tek bir dilimde, raporun saat diliminde karşılaştırılır ve
gösterilir. Raporun dilimi `--saat-dilimi` ile verilir (`+03:00`, `-05:30`, `Z`); verilmezse
logda saat dilimi yazılı ilk kaydınkidir. Her kaydın zamanı okunurken bu dilime çevrilir:

```text
zaman (raporun diliminde) = yazılan zaman − kaydın dilimi + raporun dilimi
2026-10-25T02:10:00+02:00 → 02:10 − 2 sa + 3 sa = 03:10 (+03:00'da)
```

Saat dilimi yazılmamış bir kayıt raporun diliminde yazılmış sayılır: gerçek dilimini bilmenin
yolu yoktur. Raporun dilimi verilmediyse ilk dilimli kayıtta belirlenir ve bir daha değişmez;
ondan önce gelen dilimsiz kayıtlar zaten bu dilimde sayılacakları için çevrilmeleri gerekmez.
Böylece her kayıt geldiği anda çevrilir; logun tamamını önce okumak gerekmez.

Raporda saat dilimi ayrı bir satırdadır; kaç kaydın çevrildiği de yazar:

```text
  Zaman aralığı : 2026-10-24 12:00:00 → 2026-10-24 14:45:00
  Saat dilimi   : +03:00 (--saat-dilimi); 2 kayıt +00:00 diliminden çevrildi
```

Logda hiç saat dilimi yazılmamışsa ve verilmediyse satır çıkmaz; zamanlar logdaki gibidir.
`--saat-dilimi` saat dilimi yazılmamış bir loga verilirse zamanlar değişmez, rapor bunu söyler.
Zamanlar her yerde tek biçimde yazılır: `2026-10-24 14:03:11`; kesir ve dilim yazılmaz.

Logun sonunu bilmeyi gerektiren filtreler (`--son`) için yapılan ön tarama, ani artışların
örneklerini bulmak için logun ortasından yapılan yeniden okuma da aynı çeviriyi yapar. Ön tarama
logu aynı sırayla okuduğu için aynı dilimi bulur. Yeniden okuma deponun bulduğu dilimle başlar:
dilim belliyken bir kaydın zamanı yalnızca kendisine bağlıdır, okumaya nereden başlandığına
bağlı değildir. Filtrelerin, `--karsilastir`'ın ve ani artış dilimlerinin zamanları da raporun
dilimindedir: `--saat-dilimi +03:00 --baslangic 14:00` UTC'de yazılmış bir logun 11:00'den
sonrasıdır.

Saat dilimleri adla (`Europe/Istanbul`) değil farkla (`+03:00`) verilir. Adla verilen bir
dilimin farkı yaz saatine göre değişir; bunu bilmek için IANA saat dilimi veritabanı gerekir.
Logda zaten her kaydın kendi farkı yazılıdır.

## Filtreler

Filtre kayıtlar okunurken uygulanır: filtreye uymayan bir kayıt maskelenmez, kümelenmez,
depoya girmez. Rapor böylece log yalnızca uyan kayıtlardan oluşuyormuş gibi çıkar; kalıplar,
seviyeler, zaman aralığı, karşılaştırma ve ani artışlar onlardandır. Dosyanın satır ve kayıt
sayıları ise dosyanın tamamınındır; uyan kayıt sayısı `Filtre` satırında yazar:

```text
$ veylog --seviye error --son 1sa30dk ornekler/laravel.log
ornekler/laravel.log: 205 satır
  Kayıt         : 59
  Devam satırı  : 143
  Yetim satır   : 3
  Filtre        : ERROR ve üstü, 2026-10-24 17:01:07 ve sonrası (son 1 sa 30 dk): 3 kayıt
  Zaman aralığı : 2026-10-24 17:05:13 → 2026-10-24 17:55:03
```

| Filtre | Kayıt | Sınır |
|---|---|---|
| `--seviye warning` | WARNING ve üstü | Seviyeler büyük ya da küçük harfle yazılabilir. |
| `--baslangic 15:00` | Bu andan sonraki | Dahil. |
| `--bitis 2026-10-25` | Bu andan önceki | Hariç: `--bitis 2026-10-25` 24 Ekim'in son saniyesine kadardır. |
| `--son 2sa` | En yeni kayıttan iki saat öncesinden bu yana | Dahil. Birimler `sn`, `dk`, `sa`, `g` (ya da `s`, `m`, `h`, `d`); birleştirilebilir: `1sa30dk`. |

Zamanlar `--karsilastir` gibi yazılır; yalnızca saat verilirse logun son gününe uygulanır. Log o gün
`--baslangic`ın saatinden önce bitiyorsa (son kayıt 00:10, `--baslangic 15:00`) hiçbir kayıt uymaz; standart hataya
yazılan not önceki günün nasıl isteneceğini söyler.
`--son` ve yalnızca saat verilmiş sınırlar logun sonunu, yani en yeni kaydı bilmeyi
gerektirir. Kayıtlar her zaman zaman sırasıyla yazılmadığı için en yeni kayıt dosyanın
sonundaki kayıt olmayabilir: log önce baştan sona taranır. Dosyanın son yazıldığı andan bir günden fazla ileri
tarihli bir kayıt (saati bozuk bir sunucu) logun sonu sayılmaz, standart hataya yazılır; bütün kayıtlar
öyleyse yanlış olan dosyanın tarihidir ve en yenileri alınır. Taramada kayıtlar toplanmaz,
yalnızca bir kaydın başladığı satırlara bakılır. Bir borudan gelen standart girdi
(`ssh ... | veylog -`) yalnızca bir kez okunabildiği için tarama sırasında geçici bir dosyaya
kopyalanır ve asıl okuma kopyadan yapılır; kopya yazılamazsa (disk dolu) rapor çıkmaz, çıkış
kodu 1'dir. Dosyaya yönlendirilmiş standart girdi (`veylog - < laravel.log`) kopyalanmaz,
dosyanın kendisi yeniden okunur. Logda hiç kayıt yoksa sona göre verilen sınırlar (`--son`,
yalnızca saat verilmiş sınırlar) çözülmez: `Filtre` satırında tarih yerine `son 1 sa` yazar,
JSON'da çözülmeyen sınır `null`dur.

Filtreye uymayan kayıtlar en pahalı adımları (maskeleme, Drain, parmak izi) atladığı için
filtreli bir rapor daha hızlı çıkar. 500 MB'lık sentetik bir logda:

| Komut | Süre | Bellek |
|---|---|---|
| filtresiz | 3,8 sn | 16 MB |
| `--seviye error` | 1,8 sn | 6 MB |
| `--son 2sa` (tarama dahil) | 1,8 sn | 8 MB |

## Birden çok dosya

Birden çok dosya (`veylog "laravel-*.log"`) tek bir log gibi raporlanır. `*` ve `?` dosya adında
genişletilir; Windows'un kabukları bunu yapmaz. Aynı dosya iki kez verilirse bir kez okunur.

Dosyalar ilk kayıtlarının zamanına göre sıralanır: Drain kayıtların sırasına bağlıdır, rapor
dosyaların yazılış sırasıyla değişmemelidir. Her dosya kendi başına okunur: bir dosyanın sonundaki
yarım satır sonrakinin ilk satırıyla birleşmez, bir dosyanın başındaki sahipsiz satırlar öncekinin
son kaydına eklenmez. `cat a.log b.log | veylog -` ile fark budur. Filtreler, karşılaştırma ve ani
artışlar bütün dosyaların kayıtlarına birlikte uygulanır.

**Hangi dosyadan?** (`src/dosya_payi.rs`) Tabloda her satırın altında kayıtlarının geldiği dosyalar yazar, en çok
kaydı olan başta: `log: web2/laravel.log ×5, web1/laravel.log ×2`. Hepsinin içinde olduğu klasör yazılmaz. Paylar
kayıt başına iş yapmadan bulunur: bir dosya bitince alt grupların sayıları bir önceki sınırdakilerle
karşılaştırılır. Sayılar kesindir; bilinemediklerinde hiç yazılmazlar. Bu iki durumda olur: on milyonlarca
kayıtlık bir logda sütunlar özetlenmişken ikinci kümeleme turu bir alt grubu bölerse, ya da iki milyondan çok pay
varsa. Etkileşimli arayüz (`--arayuz`) ve ani artış satırları dosyaları göstermez.

## Kalıp raporu

Drain yalnızca metinle ilgilenir; seviyeyi, zamanı ve stack trace'i bilmez. Rapor, Drain'in
her mesaj için bulduğu kümeyi kaydın parmak iziyle birlikte kullanır: ikisi de aynı olan
kayıtlar tablonun bir satırını oluşturur ([bellekte nasıl toplandıkları](#akışlı-okuma-ve-bellek)).
Her satıra şu bilgiler eklenir:

- **seviye:** satırdaki kayıtların en önemlisi.
- **ilk / son:** ilk ve son görülme zamanı, raporun saat diliminde. Tek günlük logda yalnızca
  saat, birden çok günü kapsayan logda ay ve gün de (`10-23 23:59:58`), birden çok yıla
  yayılan logda yıl da (`2025-07-23 08:37:53`) gösterilir. Zamanlar metin olarak değil tarih
  olarak karşılaştırılır; aynı logdaki iki zaman biçimi (`2026-10-24 10:00:00` ve
  `2026-10-24T09:00:00+00:00`) doğru sıralanır.
- **örnek:** satırdaki ilk kaydın mesajı; `<SAYI>` ve `<*>`'ın arkasındaki gerçek değerleri
  gösterir. Yalnızca [gizli veriler](#gizli-veriler) ve `--maskele`'nin gizledikleri örnekte de
  maskelidir. Kalıp örnekle aynıysa gösterilmez.
- **değerler:** kalıptaki her `<*>` konumunun satırdaki kayıtlarda aldığı en sık beş değer,
  adetleriyle; kalanı `+N başka` (N: listelenmeyen farklı değer sayısı). Adetler alt
  grupların adetlerinin toplamıdır; eşit adette logda önce görülen önce. Birden çok `<*>`
  varsa her konum kalıptaki sırasıyla, 1'den sayılarak (`2: ahmet ×4; 4: giriş ×5`).
  Kalıpta `<*>`ın yanında yazılı olan anahtar ve cümleden gelen ayraç ve noktalama değere
  katılmaz: `kullanıcı=<*>` kalıbında `kullanıcı=ayşe` belirtecinin değeri `ayşe`dir.
  Liste kalıp genişliğine sığmıyorsa değerler bölünmeden alt satırlara taşar. Kalıpta `<*>`
  yoksa gösterilmez.
- **konum:** kayıtlar bir istisnadan geliyorsa uygulama kodundaki ilk satır, içinde
  bulunduğu fonksiyon ve istisna sınıfı. Satır, satırdaki kayıtların en yenisininkidir. Dosya
  yolu kısaltılmaz; birçok editörün terminalinde `dosya:satır` tıklanarak açılabilir.

Tablo varsayılan olarak önem sırasına göre dizilir: önce seviye, aynı seviyede adet. İlk 10
satır gösterilir; gösterilmeyen satır sayısı tablonun altında (JSON'da `gosterilmeyen`
alanında) yazar. Sayı sütunları en uzun sayıya göre genişler; 12 345 kayıtlı bir kalıp tabloyu
kaydırmaz. Dört sıralama vardır (`--siralama`):

| Sıralama | Ölçüt | Ne zaman işe yarar? |
|---|---|---|
| `onem` | Seviye, aynı seviyede adet | Önce neyi düzeltmeli? |
| `adet` | Adet, aynı adette seviye | Logu en çok ne dolduruyor? |
| `yeni` | İlk görülme zamanı (en yeni önce), aynı anda seviye | Son dağıtımdan sonra ne çıktı? |
| `kullanici` | Farklı kullanıcı sayısı, sonra seviye ve adet | Hangi hata en çok kişinin başına geldi? |

Bütün sıralamalar kararlıdır: ölçütleri eşit olan satırlar logda ilk görüldükleri sırada
kalır. Örnek logda `--siralama yeni` günü sondan başa anlatır: 17:07'de toparlanan Redis,
17:05'teki çöküşü, 16:10'daki ödeme zaman aşımları...

### Kaç kullanıcının başına geldi?

Adet, döngüye girmiş tek bir kullanıcıyı 300 kullanıcıdan ayırmaz. Laravel istisna kayıtlarına oturumdaki
kullanıcının numarasını kendiliğinden yazar (`{"userId":2210,"exception":...`); satırın altındaki `kullanıcı: 90`
bunların farklı olanlarını sayar (`src/kullanici.rs`). Numara sırasıyla bağlamın `userId` ve `user_id` alanlarında,
sonra Monolog'un `extra`sında (Laravel'in `Context`i oraya yazar) aranır; iç içe nesnelere bakılmaz. Kayıtların
hepsinde yoksa kaçında olduğu da yazar: `kullanıcı: 90 (yazan kayıt: 100/120)`.

Numaralar saklanmaz ve yazılmaz; her alt grupta 64 bitlik özetlerinin en küçük 1024 tanesi tutulur ("bottom-k").
1024 kullanıcıya kadar sayı kesindir. Fazlasında `≈` ile işaretli bir tahmindir: en büyük saklanan özet, [0, 1)
aralığında `x` ise sayı yaklaşık `(k - 1) / x`'tir ve standart hatası `1 / √(k - 2)`, yaklaşık %3'tür. Bütün
özetler 8 MB'ı aşarsa `k` yarılanır (en az 16): çok kullanıcılı satırların tahmini kabalaşır.

Sayı şu durumlarda yazılmaz: tek kayıtlık satırda (JSON'da yazar), güvenli raporda (gizlenen değerlere bağlıdır), canlı izlemede bir filtre varken, ani
artış satırlarında (sayı bütün satırındır) ve ikinci kümeleme turu bir alt grubu iki satıra böldüyse. Laravel'in
yazmadığı loglarda kullanıcı aranmaz.

## Akışlı okuma ve bellek

Log dosyası belleğe alınmaz, satır satır okunur. Bellekte o an okunan satır, toplanmakta olan
kayıt ve özet için biriktirilenler durur. Bir kaydın bittiği ancak bir sonraki kayıt
başladığında anlaşılır; o zaman kayıt işlenir ve bırakılır. İstisnası bağlamında olan bir
JSON kaydı beklemez: gereken her şey kendi satırındadır.

Her kayıttan özet için gerekenler bir depoya alınır:

| Depoda | Ne kadar yer tutar | Ne için |
|---|---|---|
| Alt gruplar: maskeli mesajı, Drain kümesi, istisnası (konumun gösterilen satırıyla), istisnasının metni, önceki istisnaları ve seviyesi aynı olan kayıtlar; her birinin kayıt sayısı, ilk kaydının mesajı, ilk ve son zamanı, en geç kaydının sırası | farklı alt grup başına | Kalıp tablosu |
| Her farklı maskeli mesaj, bir kez; Drain'in o mesaj için son bulduğu küme | farklı mesaj başına | Drain |
| Drain'in kalıpları: kümeyi açan maskeli mesajın metni (yukarıdakiyle paylaşılır) ve belirteçlerinin yerleri | kalıbın belirteci başına 8 bayt | Kalıp tablosu |
| Kayıt sütunları: kayıtların zamanı ve alt grubu | kayıt başına 1–3 bayt, 64 MB'tan sonra özetlenir | İkinci tur, karşılaştırma, ani artışlar, düzenler |
| Seyrek dizin: her 1024 kayıtta bir (çok uzun loglarda daha seyrek) kaydın dosyadaki yeri | en fazla birkaç MB | Bir kaydın mesajını yeniden okumak |
| Parmak izleri, proje kökleri, kökü bekleyen istisnalar | farklı istisna başına | Konum sütunu |
| İstisnaların mesajda yazmayan metinleri, maskelenmiş | mesaj ve istisna başına en çok 32 farklı metin | `istisna:` satırı |
| Önceki istisnaların sınıfları ve yerleri | mesaj ve istisna başına en çok 256 farklı zincir | `önceki istisna:` satırı |
| Farklı ham mesaj sayısı | en fazla 4–8 MB, sonra 64 KB | "45 farklı mesaj" |

Bellek böylece dosyanın boyuyla değil, farklı mesajların sayısı ve uzunluğuyla büyür:

| Log | Boyut | 0.1.0 | 0.3.0 |
|---|---|---|---|
| Gerçek bir geliştirme logu | 13 MB | 20 MB | 5 MB |
| 30 günlük log, `--ani-artis 1` | 92 MB | 138 MB | 7 MB |
| Sentetik üretim logu, 1,5 milyon kayıt | 500 MB | 976 MB | 16 MB |
| Aynı, 6,3 milyon kayıt | 2 GB | 3 975 MB | 27 MB |

Bellek GNU `time`'ın ölçtüğü en yüksek yerleşik bellektir. Süre de kısaldı: 2 GB'lık log iki
çekirdekli bir makinede 0.1.0'da 36, 0.3.0'da 15 saniyede okundu. Kazanç satırların
okunmasından (geçerli UTF-8 hızlı yoldan denetlenir), maskelemeden (ASCII kelime sınırları) ve
Drain'in sıkışık kalıplarından gelir. O sürümden sonra kayıt sütunları özetlenmeye başladı ve büyüme
durdu: 100 GB'lık yapay bir log tek çekirdekte 80, dört çekirdekte 110 MB bellekle okunur
([bellek analizi](BELLEK-ANALIZI.md)).

**Birden çok çekirdek, tek sonuç.** Bir kaydın işinin büyük kısmı yalnızca kendisine bağlıdır: satırları
ayırmak, ayrıştırmak, maskelemek, istisnasını bulmak. Log 1 MB'lık parçalara bölünür ve bu iş en çok sekiz iş
parçacığında yapılır; ayrı bir iş parçacığı girdiyi önden okur, boru ötekileri bekletmez. Drain, sayılar ve bellek
sınırı ise tek iş parçacığında, logdaki sırayla ilerler. Rapor bu yüzden çekirdek sayısına bağlı değildir. Parça, yeni bir kaydın başladığı satırdan bölünür. JSON'da ve erişim
loglarında bir satırın kayıt başı olması öncekilere bağlıdır: tahmin edilir, parça katılırken denetlenir,
tutmazsa o parça satır satır yeniden okunur. İlk 256 KB ve tek çekirdekli makineler eski yoldan geçer. İşletim
sistemi programı birkaç çekirdeğe sınırladıysa (`taskset`, konteyner sınırı) o kadar iş parçacığı açılır.
`--son`'un en yeni kaydı arayan ilk okuması, `--izle` ve sıkıştırılmış dosyaların açılması tek çekirdektedir.

**Drain sıraya bağlıdır.** Her kaydın maskeli mesajı, okunurken, logdaki sırasıyla Drain'e
verilir. Aynı mesaj logun farklı yerlerinde farklı kümelere katılabilir. Dört kayıtlık bir
örnek:

```text
Sepet güncellenemedi kullanıcı oturumu kapalı mobil uygulama   → 1. küme
Sepet güncellenemedi kullanıcı oturumu kapalı web tarayıcı     → 1. küme: … kapalı <*> <*>
Sepet boşaltılamadı kullanıcı oturumu kapalı web tarayıcı      → 2. küme (1.'ye 7'de 4)
Sepet güncellenemedi kullanıcı oturumu kapalı web tarayıcı     → 2. küme (2.'ye 7'de 6, 1.'ye 5)
```

İkinci ve dördüncü kayıt aynı mesajdır ama farklı kümelerdedir: dördüncü geldiğinde ona daha
çok benzeyen bir küme açılmıştır. Bu yüzden alt grubun anahtarında kümesi de vardır ve her
kayıt kendi sırasında kümelenir; her farklı mesajı bir kez kümelemek tabloyu değiştirirdi
(bu örnekte 2 + 2 yerine 3 + 1).

**Önbellek.** Logların çoğunda kayıtların büyük kısmı daha önce görülmüş bir mesajın
tekrarıdır; her tekrarda ağaçta arama yapmak gereksizdir. Ağacın her uzunluktaki kısmının
(belirteç sayısı aynı mesajların dalının) bir sürümü vardır: o uzunlukta bir küme açılınca ya
da bir kalıp değişince artar. Her mesajın son kümelenişi, o andaki sürümle birlikte saklanır.
Mesaj yeniden geldiğinde sürüm değişmemişse arama aynı kümeyi bulurdu ve kalıp (mesaja zaten
uyduğu için) değişmezdi: sonuç aramadan verilir. Bir mesajın aramasını etkileyen her şey
(dallar, yapraktaki kümelerin kalıpları ve değişken konumları, tek belirteçli kümeler) yalnızca
o uzunlukta değişir; sonuç her kaydı aramayla kümelemekle birebir aynıdır. Bu, rastgele
mesaj dizileriyle ve her ayarla, önbelleksiz kümelemeyle karşılaştırılarak sınanır.

**İkinci tur.** Drain bir yaprakta değişken bir konum bulursa
([değişken konumlar](#değişken-konumlar)) kayıtlar bu bilgiyle baştan, aynı sırayla bir kez
daha kümelenir. Girdi yeniden okunmaz: her kaydın maskeli mesajı kayıt sütunlarındaki alt
grubundan bilinir. Alt gruplar yeni kümeleriyle yeniden kurulur. Bir alt grubun kayıtları
ikinci turda farklı kümelere düşebilir; bölünen parçanın ilk kaydı alt grubun ilk kaydı
değilse mesajı depoda yoktur, girdiden yeniden okunur (aşağıda). Standart girdi
`--ani-artis` olmadan kopyalanmadığı için yeniden okunamaz; o zaman, nadiren, parçanın örneği
aynı maskeli mesajlı ilk kaydın mesajı olur.

0.1.0'la karşılaştırmada (60 log ve sıraya bağlılığı, ikinci turu ve bölünmeyi sınayan 228
rastgele log; dosyadan, standart girdiden ve süreç ikamesiyle) bütün tablolar aynı çıktı.

**Kayıt sütunları.** İkinci tur, karşılaştırma, ani artışlar ve düzenler her kaydın zamanını ve hangi
alt gruba düştüğünü bilmelidir: kayıt başına iki sayı. Düz tutulsalar 12 bayt ederdi; sütunlar
onları değişken uzunluklu tamsayılar (LEB128) olarak yazar. Zaman bir önceki kaydın
zamanından farkı olarak yazılır (delta kodlaması): kayıtlar çoğunlukla zaman sırasıyla
yazıldığı için fark birkaç saniyedir ve tek bayta sığar. Fark eksi de olabilir (aynı anda
yazan iki işlem); zigzag kodlaması küçük eksi sayıları küçük artı sayılara çevirir (0 → 0,
−1 → 1, 1 → 2, −2 → 3).

Fark 0 ise hiç yazılmaz: alt grup numarasının en düşük biti farkın yazılıp yazılmadığını
söyler. Sütunlar yalnızca büyük loglarda yer tutar, onlarda da saniyeye çok kayıt düşer;
aynı saniyedeki bir kayıt ilk 64 alt grupta tek bayttır. Bunun bedeli seyrek loglarda ödenir:
yeni bir saniyede 64–127 numaralı bir alt grubun kaydı 2 yerine 3 bayttır.

Sütunlar 1 MB'lık parçalarda tutulur. Tek bir dizi dolunca iki katı büyüklükte bir diziye
kopyalanırdı ve kopyalama sürerken ikisi de bellekte olurdu. İkinci tur sütunları yeniden
yazarken de okunan parçalar bırakılır.

**Özetlenen kayıtlar.** Kayıt başına bir bayt da bir milyar kayıtta bir gigabayttır. İlk 64 parça (on
milyonlarca kayıt, birkaç GB log) olduğu gibi durur. Sonraki parçalarda alt grup başına tek bir özet vardır:
kaç kayıt, ilki ve sonuncusu kaçıncı kayıt, en erken ve en geç zaman. Kayıt yazılmaz, geldiği anda özetine
eklenir. Hemen hiçbir alt grubun iki kez geçmediği bir logda özetler kayıtlardan büyük olurdu; orada sonraki
parça yine kayıt kayıt yazılır, dolunca küçülüyorsa özetlenir. Özetlerin toplamı 32 MB'ı geçince komşu parçalar
birleştirilir: önce ikişer, sonra dörder... En sonunda alt grup başına bir özet kalır, alt grupların sayısını da [bellek sınırı](#bellek-sınırı) sınırlar.

- **Sayılar, ilk ve son zamanlar** tamdır: bu özetler birleştirilirken hiçbir şey kaybetmez.
- **Karşılaştırma ve ani artışlar** da birebir aynıdır. Kaydın noktanın hangi yanında, hangi dakikada olduğunu
  sorarlar ve ikisi de okumadan önce bellidir: farklı yandaki kayıtlar tek özete girmez. Bu yüzden
  `--ani-artis` ile özetler dolu dakika sayısıyla büyümeyi sürdürür. Karşılaştırma kayıtların kümelenip
  kümelenmediğine de bakar; bunun için 15 dakikalık dilimler yeter. Bir günden uzun loglarda dilim, log uzadıkça
  ikiye katlanır: alt grup başına en çok yüz kadar özet kalır (nokta yalnızca bir saatse her gün için bir tane
  daha). Uzun bir dilim kısalarının tam katıdır, hiçbir özet bir sınırı aşmaz. Zamanlar geri gidebilir: saatleri
  bir saat farklı iki sunucu aynı dosyaya yazıyorsa her kayıt kendi diliminin özetine eklenir, yeni bir özet açılmaz.
- **Düzenler** (`--duzenli`) için özetler dakika dakikadır. Bir dakikanın ilk ve son kaydının zamanı tamdır; arasındaki
  bir dakikadan kısa duraklar görünmez. Bu yüzden, yalnızca bu kadar büyük loglarda, dakikada bir ya da daha sık gelen
  bir düzen kaçabilir.
- **Log kalitesi** (`--kalite`) tam sayılara bakar. Yalnızca logun uzunluğu özetlerin uçlarından bulunur: uçlardaki birkaç
  aykırı kaydı ayırt ederken bir özetin kayıtlarının yarısı başında, yarısı sonunda sayılır.
- **İkinci tur** kayıtların sırasını ister, özet ise sırayı yalnızca ilk kaydına kadar bilir. Parçadaki
  kayıtlar kümeleri değiştirmiyorsa sonuç yine birebir aynıdır (bir mesajın tekrarı o zaman ilk kaydının
  kümesine düşer). Değiştiriyorsa sonuç, kayıtları o parçanın içinde yer değiştirmiş bir logun kesin
  sonucudur: toplamlar tam kalır, sınırdaki bir mesaj başka bir satırda sayılabilir.
- **Canlı izleme** her kaydı saklar: kayan pencere herhangi bir saniyede başlayabilir.

**Örneği yeniden okumak.** Bir ani artışın örneği, artışın ilk kaydının mesajıdır. O kayıt
bir alt grubun ilk kaydıysa mesajı depodadır; değilse dosyadan yeniden okunur: seyrek
dizindeki en yakın konuma atlanır, oradan aranan kayda kadar okunur: en fazla 1024 kayıt.
Dizin 65 536 konuma varınca aralık iki katına çıkar, konumların yarısı atılır; 870 milyon
kayıtta aralık 16 384'tür. Bulunan kaydın maskeli mesajı ve seviyesi depodakiyle
karşılaştırılır. Dosya okunduktan sonra değiştiyse (ör. log döndürülürken `copytruncate` ile
kesilip yeniden yazıldıysa) o sırada başka bir kayıt vardır; o kayıt örnek olmaz, yerine alt
grubunun örneği (maskeli mesajı, seviyesi ve istisnası aynı ilk kaydın mesajı) yazılır ve bir
uyarı çıkar.

Borudan gelen standart girdi yalnızca bir kez okunabildiği için `--ani-artis` verildiyse
okunurken geçici bir dosyaya kopyalanır (dosyaya yönlendirilmiş standart girdi kopyalanmaz,
dosyanın kendisi yeniden okunur). Dosya oluşturulur oluşturulmaz silinir: açık kaldıkça
kullanılır, program nasıl biterse bitsin (Ctrl+C dahil) diskte kalmaz. Unix'te yalnızca sahibi
okuyup yazabilir; silinmeden önceki kısa sürede başka bir kullanıcı açamaz. Kopya girdi kadar
yer tutar. Kopya oluşturulamaz ya da yazılamazsa (geçici klasör yok, disk dolu) bir uyarı
yazılır ve girdi kopyasız okunur: rapor yine çıkar, yeniden okunamayan örneklerin yerine alt
gruplarının örneği yazılır.

**Farklı mesajları saymak.** "45 farklı mesaj" için her ham mesajın 64 bitlik özeti saklanır
ve tam sayılır. Her mesajı başka olan bir logda (bir kimlik, bir zaman damgası) bu, kayıt
sayısıyla büyüyen bir bellek demektir. Farklı mesaj 262 144'ü geçince sayaç
[HyperLogLog](https://algo.inria.fr/flajolet/Publications/FlFuGaMe07.pdf)'a geçer: 64 KB'lık
sabit bir bellekle tahmin eder. Fikir şu: iyi bir özet rastgele bitler gibidir; başı k sıfırla
başlayan bir özete ortalama 2^k farklı değerde bir rastlanır. Tek bir ölçüm çok oynak olduğu
için özetler ilk 16 bitlerine göre 65 536 kovaya dağıtılır, her kova kendi en uzun sıfır
dizisini tutar. Tahmin Ertl'in sapmasız tahmincisiyle hesaplanır
([2017](https://arxiv.org/abs/1702.01284)); asıl formül küçük sayılarda saptığı için başka
araçlar deneysel düzeltme tabloları kullanır, bu tahminci kullanmaz. Standart hata %0,41;
1'den 18 milyona kadar denenen sayılarda en büyük hata %0,6 çıktı. Tahmin olan sayının önünde
`≈` yazar; JSON'da `distinct_messages_estimated` alanı `true` olur.

### Bellek sınırı

Farklı mesajların, istisnaların ve kalıpların sayısı olağan bir logda azdır. Her kaydı başka olan
(belki de bunun için yazılmış) bir logda ise bellek dosyadan hızlı büyürdü: her uzunlukta bir
mesaj taşıyan 107 MB'lık bir log 489 MB istiyordu. Depo bu yüzden sakladığı her şeyin boyunu
hesaplar ve 512 MB'da durur (`src/butce.rs`). Boy ölçülmez, hesaplanır: aynı log her bilgisayarda
aynı yerde sınıra ulaşır, rapor aynı çıkar.

Sınırdan sonra hiçbir kayıt atılmaz, yalnızca daha az şey saklanır:

1. **Daha önce görülmüş bir mesaj** eskisi gibi sayılır. Daha önemli bir seviyeyle gelip kendi kalıbını
   açması gerekiyorsa 3. madde geçerlidir.
2. **Bilinen bir kalıba uyan yeni bir mesaj** o kalıpta sayılır, kendisi saklanmaz: değerleri
   listelenmez. Tek bir kalıbın milyonlarca hali böylece yer kaplamaz.
3. **Hiçbir kalıba uymayan bir mesaj ya da yeni bir istisna** sınırın sekizde biri kadar (64 MB) bir
   yedekten yer alır: sel başladıktan sonra çıkan yeni bir hata yine kendi satırını açar. Yedek
   seviyeye göre kademeli açılır: DEBUG ve INFO ilk dörtte birini, NOTICE ve WARNING yarısını,
   ERROR dörtte üçünü, CRITICAL ve üstü tamamını doldurabilir. Bir INFO ya da ERROR seli, kritik
   hatalara kalan son 16 MB'a dokunamaz.
4. Seviyesine açılan yer de bitince kayıt, seviyesiyle, `<DIGER>` (`<OTHER>`) satırında sayılır.

Kayıt sayıları, seviyeler ve ilk–son zamanlar her durumda tamdır; rapor sınıra ulaşıldığını ve kaç
kaydın eksik saklandığını bütün biçimlerde söyler. Maskeli mesajların hepsi saklanmadığı için
farklı olanlarının sayısı ham mesajlarınki gibi özetlerden bulunur. `--hafiza` `<DIGER>` satırını
hatırlamaz ve her zaman ilk kez görülmüş sayar: içinde bilinmeyen bir hata olabilir.

`<DIGER>` satırının altında, içindeki mesaj türlerinden en çok beşi yazar (`src/tanik.rs`):

```text
  içinde: Kupon <*> geçersiz (ERROR, KuponHatasi, 412 kayıt)
          Ödeme servisi yanıt vermiyor: <*> (ERROR, en az 38 kayıt)
```

- **Tür:** sınıfı ve kelime sayısı aynı, kelimelerinin en az yarısı ortak olan mesajlar.
- **Bellek:** Her seviye için en çok 64 tür izlenir, her birinin en çok 400 baytı saklanır. Log büyüse
  de bu artmaz.
- **Yer açma:** Yerlerin yarısı bir kez görülmüş türlere, yarısı tekrar edenlere kalır. Hep değişen bir
  sel tekrar eden hataları silemez, eski türler de yeni başlayan bir hatayı dışarıda bırakmaz.
- **Seçim:** Önce her seviyenin en çok görüleni, sonra kalanların en çok görülenleri.
- **Sayı:** O seviyede bir tür silindiyse sayı alt sınırdır, `en az` diye yazar.

Birbirine benzemeyen 75 000 mesajın içine konan bir hatanın göründüğü deneme sayısı (13 deneme):

| Hatanın kaydı | Dağınık | Art arda |
|---|---:|---:|
| 3 | 0 | 13 |
| 10 | 0 | 13 |
| 30 | 5 | 13 |
| 100 | 13 | 13 |
| 300 | 13 | 13 |

Dağınık gelen birkaç kayıt bu yüzden kaçabilir. İzleme yalnızca bu satıra düşen kayıtlarda çalışır;
yüz binlerce kaydın hepsi buraya düştüğünde kayıt başına yaklaşık 0,75 µs ekledi.

İkinci tur mesajları baştan kümeler, saklanmamış bir mesaj ise kümelenemez. Yerine, sayıldığı eski
kümenin saklanan bir mesajı geçer; düştüğü yeni kümenin kalıbı, eski kalıbın kapsadığı her şeyi
kapsayacak kadar genişletilir (`Cluster::widen`, kanıtı yanında). Böylece bir kalıp, saydığı her
kayda uyar. Bu, küçük sınırlarla ve rastgele loglarla sınanır.

Sınırı aşan sentetik loglarda ölçülen en yüksek bellek (Windows, tek çekirdek):

| Log | Kayıt | Boyut | Sınırsız | Şimdi |
|---|---|---|---|---|
| Tek kalıp, her kayıtta başka bir kelime | 2 000 000 | 132 MB | 933 MB | 379 MB |
| Her kelimesi yeni | 1 000 000 | 77 MB | 841 MB | 610 MB |
| Her kayıtta başka bir istisna sınıfı | 700 000 | 83 MB | 1 026 MB | 529 MB |

Hesap hiçbir logda sınırı, yedeği ve tek bir kaydın payını (birlikte 576 MB ve o kayıt) aşmaz. Gerçek bellek
ise hesaptan büyüktür: bu log türlerinde en çok 612 MB oldu. Her kaydı başka bir istisna olan ve kalıbı neredeyse
bütünüyle jokerden oluşan 200 000 kayıtlık bir logda 675 MB (Linux, `--format json --all`): her istisna kendi
satırını açar, satır da her joker için bir değer listesi tutar. Birkaç çekirdekle okurken bulutta ölçülen en
yükseği, çok satırlı kayıtlardan bir selde 714 MB'tır.
Kayıt sütunları sınıra dahil değildir: atılsalardı sayılar yanlış olurdu. Onların sınırı ayrıdır
(yukarıda, "Özetlenen kayıtlar"): yaklaşık 100 MB.

Dev satırlara ve kayıtlara karşı sınırlar:

- Bir satırın en fazla 256 MB'ı okunur.
- Bir başlık satırının ilk 1 MB'ı saklanır (toplayıcı başlığı, kayıt tamamlanana kadar
  kopyalar); JSON kaydının mesajının da ilk 1 MB'ı. Kaydın parçaları satırın başındadır:
  zaman, seviye, mesaj ve bağlamın başı; istisnanın yığın izi devam satırlarındadır.
- Bir mesajın ilk 64 KB'ı maskelenir, kümelenir ve örnek olur. Daha uzun mesajlar ilk
  64 KB'ları aynıysa aynı mesaj sayılır.
- Bir JSON satırında yalnızca kaydın gerektirdiği alanlar (`message`, `level_name`,
  `datetime`, bağlamdaki `exception`) kurulur; ötekiler okunup denetlenir ama bellekte bir ağaç
  olmaz. Bağlamında dev bir dizi taşıyan satır, satırın on katı bellek istemez.
- Bir kaydın devam satırlarının en fazla 256 MB'ı ve bir milyon satırı saklanır; sığmayan ilk
  satırdan sonrakiler sayılır ama saklanmaz. Saklanan kısım kaydın başıdır: istisnanın sınıfı
  ve yeri, uygulama kodunun çerçeveleri.

Satır sonu olmayan 300 MB'lık bir dosya 262 MB, 100 MB'lık tek bir başlık satırı 102 MB,
50 MB'lık bir JSON satırı 52 MB bellekle okunur. Gerçek loglardaki en uzun satırlar bağlamında
dev bir SQL sorgusu taşıyan istisnalardır (MySQL'in bir sorguya izin verdiği en büyük boy
64 MB'tır).

### Canlı izleme

`--izle` logu `tail -f` gibi izler: sonuna kadar okur, raporu yazar, sonra eklenen kayıtları
okumaya devam eder ve yeni kayıt geldikçe raporu yeniden çizer. Dört parçadan oluşur.

**Artımlı depo.** Girdi hiçbir çizimde yeniden okunmaz. Depo okuma durumunu (alt grupların
anahtar sözlüğünü, toplanmakta olan kaydı) çizimler arasında korur; eklenen baytlar satırlara
ayrılır, satırlar kayıt toplayıcıya, tamamlanan kayıtlar depoya gider. Rapor her çizimde
depodan yeniden üretilir: maliyeti alt grupların sayısıyla orantılıdır, dosyanın boyuyla değil.
Zaman penceresi (aşağıda) ve ani artışlar kayıt sütunlarını da dolaşır: onlarla bir çizim kayıt
sayısıyla orantılıdır (2 milyon kayıtta 30–100 ms).
Drain bir çizimde değişken bir konum bulduysa kayıtlar o çizimde yeniden kümelenir (ikinci
tur); sonraki çizimlerde yeni bir değişken konum bulunursa bir tur daha yapılır ve önceki
turlarda öğrenilenler unutulmaz. Log bir kerede okunurken en fazla iki tur vardır; izlemede
konumlar parça parça öğrenildiği için kümeleme nadiren bir kerede okumadakinden farklı
olabilir.

**Kayıt tamamlanma kuralı.** Bir kaydın devam satırları (yığın izi) başlığından sonra gelir
ve yazan süreç onları birkaç yazma işlemiyle yazabilir. Okunan son kayıt bu yüzden hemen
depoya alınmaz: ondan sonra bir kayıt başlığı gelince ya da girdi bir aralık (`--aralik`,
varsayılan 2 saniye) boyunca sessiz kalınca (hiç bayt gelmeyince) tamamlanmış sayılır.
Laravel bir kaydı tek yazma işlemiyle yazar; kural, parça parça yazan süreçler ve satır
ortasında kesilen okumalar içindir. `\n` ile bitmemiş son satır da bekletilir: bir okuma
satırın ortasında bitebilir, satır o halde ne bir başlık ne de bir devam satırıdır. Sessizlikte
o da son satır sayılır, tıpkı bir dosyanın satır sonu olmayan son satırı gibi. Böylece girdi bir
aralık sessiz kaldıktan sonra çizilen rapor, o ana kadar gelen baytların bir kerede
özetlenmesiyle aynıdır. Bedeli: bir kayıt en geç bir aralık sonra raporda görünür. Yazan süreç
bir kaydın ya da satırın ortasında bir aralıktan uzun duraklarsa kalanı ayrı satırlar olur
(devam satırları yetim sayılır).

İzleme başlarken dosya bir aralıktan uzun süredir değişmemişse (değiştirilme zamanına
bakılır) sessizlik o zamandan sayılır: durgun bir logun son kaydı ilk çizimde görünür, bir
aralık sonra değil.

**Döndürme.** Her aralıkta önce eldeki dosya sonuna kadar okunur, sonra yolundaki dosyayla
karşılaştırılır; eski dosyaya döndürülmeden hemen önce yazılan ve o ana kadar okunmamış
kayıtlar böylece kaybolmaz. Döndürme fark edildikten sonra eski dosyaya yazılanlar
(dosyayı açık tutan bir kuyruk işçisi) ve `copytruncate`'te son okumayla kesme arasında
yazılanlar ise okunmaz ([sınırlamalar](sinirlamalar.md#canlı-izleme)).
Unix'te yolun düğüm (inode) numarası değiştiyse (logrotate dosyayı yeniden adlandırıp yenisini
açmıştır) eski dosya bitmiş sayılır (satır sonu olmayan son satırı da okunur), yeni dosya
açılıp baştan okunur; eldeki dosya okunandan kısaysa (`copytruncate`) başa sarılır.
Windows'ta yoldaki dosya her seferinde yeniden açılır ve eldekiyle birimin seri numarası ve
dosya numarasıyla karşılaştırılır (`GetFileInformationByHandle`): yeniden adlandırılan dosya
numarasını korur, yerine açılan dosya başka bir numara alır. Oluşturulma zamanı bunun için
güvenilir değildir: NTFS, yeniden adlandırılan ya da silinen bir dosyanın yerine 15 saniye
içinde aynı adla açılan dosyaya eskisinin oluşturulma zamanını verir (dosya adı tünellemesi).
Dosya numarası okunamazsa oluşturulma zamanı başkaysa ya da yoldaki dosya eldekinden kısaysa
başka bir dosya sayılır. Depo korunur: eski dosyanın kayıtları raporda kalır, yalnızca
örnekleri artık yeniden okunamaz. Yeni dosyanın ilk kaydı seyrek dizine yeni dosyadaki
konumuyla yazılır; dizinin öteki kayıtları her 1024 kayıtta birdir ve döndürmenin ortasına
düşen bloktaki yeni kayıtlar, o olmasa eski dosyanın konumlarıyla aranırdı. Yol geçici olarak
yoksa (döndürmenin ortası) eldeki dosya okunmaya devam eder, sonraki aralıkta yeniden bakılır.
Durum satırına `döndürüldü` yazılır.

**Kayan pencere.** Zaman filtreleri okunurken değil her çizimde, o ana kadar okunan en yeni
kayda göre uygulanır: `--son 1sa` hep son bir saati, `--baslangic 15:00` hep logun son
gününün 15:00'inden sonrasını gösterir. En yeni kayıt, toplu okumadaki ön taramada olduğu
gibi seviye filtresine uymayanlarla birlikte bulunur: `--seviye error --son 1sa` son bir
saatin hatalarıdır, son hatadan önceki bir saatin değil. Log ilerledikçe aralık boşalabilir
(`--bitis 2026-10-25` ve log 25 Ekim'e geçti): pencerede kayıt kalmaz, izleme sürer. Bir kayıt
gelene kadar sona göre verilen sınırlar çözülmez. Pencerenin dışında ilk kaydı kalan alt
grupların örnekleri girdiden yeniden okunur; pencere her çizimde biraz kaydığı için bir önceki
çizimde okunanlar saklanır, yalnızca yenileri okunur. Deponun pencere görünümü
(`Depo::pencere`) kayıt sütunlarını bir kez dolaşıp alt grupların sayılarını ve zamanlarını
yalnızca pencereye giren kayıtlardan toplar; kalıplar, maskeli mesajlar, parmak izleri ve proje
kökleri okunan bütün kayıtlardan gelir (kümeleme yinelenmez; pencerenin dışına çıkan kayıtlar
da öğretir). Farklı ham mesaj sayısı ve saat dilimi sayıları kayıt başına saklanmadığı için
okunan bütün kayıtlar içindir. Seviye filtresi ise okunurken uygulanır: uymayan kayıt depoya
hiç girmez.

Standart girdi ayrı bir iş parçacığında okunur; ana döngü parçaları bir kanaldan alır ve bir
aralık boyunca parça gelmezse sessizlik sayar. Girdi bitince son rapor yazılır ve çıkılır.
`--ani-artis` istendiyse girdi okunurken geçici bir dosyaya da kopyalanır; artışların
örnekleri ondan okunur. Kopya izleme sürdükçe büyür; `/tmp` birçok dağıtımda bellekte olduğu
için 256 MB'ı aşınca bırakılır (o zamana kadar okunan örnekler saklanır). Dosya izlenirken
örnekler dosyanın kendisinden okunur.

**Çizim.** Çıktı bir terminalse her çizimde ekran ve kaydırma geçmişi temizlenir; durum satırı
en alta yazılır: rapor ekrandan uzunsa başı yukarı kayar, durum satırı hep görünür. Uyarılar
(standart hataya yazılır yazılmaz ekran temizlendiği için) durum satırının üstünde
tekrarlanır. Windows'un eski konsolunda ekranı temizleyen kaçış dizileri program tarafından
açılır; açılamazsa çizimler terminal değilmiş gibi yazılır. Çıktı bir dosya ya da boruysa
çizimler bir ayırıcı satırla art arda yazılır, durum satırı her çizimin başındadır.

Doğrulama: örnek log satır ortalarından üç parçaya bölünüp aralıklarla bir dosyaya eklenirken
(ve standart girdiye yazılırken) izlenir; son çizim, durum satırı dışında, dosyanın bir kerede
özetlenmesiyle birebir aynı çıkar (`tests/cli.rs`). Gerçek bir geliştirme logu parçalar
halinde eklenerek de aynı denklik görüldü.

## Komut satırı

Argümanlar için yaygın bir kütüphane ([clap](https://crates.io/crates/clap)) yerine küçük
bir ayrıştırıcı yazıldı. clap projeye 17 kütüphane ekliyor, mesajları İngilizce ve Türkçedeki
gibi virgüllü ondalık sayıları (`0,8`) tanımıyor. Kendi ayrıştırıcımız şu kuralları izler:

- Seçenekler dosya adından önce ya da sonra gelebilir. Aynı seçenek iki kez yazılırsa
  sonuncusu geçerlidir (`--ilk 5 --hepsi` hepsini gösterir).
- Değer boşlukla (`--esik 0,8`), `=` ile (`--esik=0,8`) ya da kısa seçeneklerde bitişik
  (`-n20`) verilebilir.
- `--`'dan sonraki her şey dosya adıdır: `veylog -- -garip-ad.log`. Tek başına `-` standart
  girdidir; `-` adlı bir dosya `./-` diye verilir.
- Türkçe karakterli yazımlar da geçerlidir: `--eşik`, `--sıralama önem`, `--biçim`, `--yardım`.
- Argümanlar işletim sisteminin verdiği ham haliyle (`OsString`) okunur. Linux'ta bir dosya
  adı geçerli UTF-8 olmayabilir; program böyle bir adla da çökmez. Boş bir dosya adı
  (`veylog "$LOG"`, LOG tanımsız) kullanım hatasıdır.
- Tanınmayan bir seçeneğe en çok benzeyen seçenek önerilir. Benzerlik
  [Levenshtein uzaklığıyla](https://en.wikipedia.org/wiki/Levenshtein_distance) ölçülür:
  birini ötekine çevirmek için gereken en az harf ekleme, silme ya da değiştirme sayısı
  (`--esk` → `--esik`: 1). Yanlış öneri vermemek için 5 harften kısa adlarda en fazla 1,
  uzunlarda en fazla 2 harf farka izin verilir.
- Okuma hataları Türkçe anlatılır: `dosya bulunamadı`, `okuma izni yok`, bir klasör
  verildiyse `bu bir klasör; log dosyasını verin`.
- Her uzun seçeneğin İngilizce adı da her dilde geçerlidir (`--threshold`, `--last`,
  `--watch`); değer adlarının da (`--sort count`, `--format text`, `--location line`).
  Öneriler iki dilin adları arasından seçilir; eşit yakınlıkta seçili dildeki ad önerilir:
  `--sor` Türkçede `--son`, İngilizcede `--sort` olur.

### Arayüz dili

Arayüz varsayılan olarak İngilizcedir. `--dil tr` (`--lang tr`) ya da `VEYLOG_LANG=tr` ortam
değişkeni (Türkçe adıyla `VEYLOG_DIL=tr`) arayüzü Türkçeye çevirir: yardım, rapor, Markdown,
uyarılar ve hata mesajları. Seçenek ortam değişkeninden önce gelir; iki değişken birden
verilirse `VEYLOG_LANG` geçerlidir. Değeri tanınmayan bir değişken iki dilde uyarılır,
varsayılan dil sürer.

Dil, argümanlar ayrıştırılmadan önce seçilir: `veylog --esk 1 --dil tr x.log` gibi
`--dil`'den önce gelen bir yanlışlığın mesajı da Türkçedir. Seçilen dil iş parçacığına
yazılır ve metin üreten her yer onu oradan okur; böylece hata türlerinin `Display`'i ve
sayıları yazan küçük işlevler bir dil parametresi taşımaz. Çıktı yalnızca ana iş
parçacığında üretilir; testler kendi iş parçacıklarında çalıştığı için bir testin seçtiği dil
ötekileri etkilemez. Seçilmeden önceki dil Türkçedir: birim testlerinin çoğu Türkçe çıktıyı
denetler.

İki dil arasındaki farklar yalnızca metinde değildir:

- Ondalık ayracı: `eşik 0,7` ↔ `threshold 0.7`; yüzde işareti: `%1` ↔ `1%`; kat: `15,4 kat`
  ↔ `15.4×`. Komut satırı iki ayracı da her dilde kabul eder.
- Süre birimleri: `2 sa 30 dk` ↔ `2 h 30 min`; `--son` ve `--aralik` iki dilin birimlerini
  de okur (`2sa`, `2h`).
- Tekil ve çoğul: Türkçede sayıdan sonra ad çekimsizdir (`1 kayıt`, `3 kayıt`), İngilizcede
  değildir (`1 record`, `3 records`).
- Yer tutucular: kalıplar depoda Türkçe adlarla (`<SAYI>`) saklanır ve kümelenir; İngilizce
  arayüz ve JSON onları `<NUM>`, `<PATH>`, `<EMAIL>`, `<TIME>` diye gösterir.

JSON çıktısı her dilde aynıdır ve İngilizcedir: alan adları, değerler
(`"location": "method"`) ve yer tutucular değişmez. JSON'u okuyan bir betik, onu çalıştıranın dilinden bağımsız çalışmalıdır. Seviye
adları (`ERROR`) ve zamanlar zaten iki dilde aynıdır. Logun kendi içeriği (mesajlar, örnekler)
çevrilmez.

Doğrulama: İngilizce çıktıların her bölümü birim testlerinde karakter karakter denetlenir.
Bir uçtan uca test de İngilizce içerikli bir logu bütün bölümlerle (karşılaştırma, ani
artışlar, filtreler, saat dilimi, izleme, hatalar, yardım) İngilizce özetler ve çıktıda tek bir
Türkçe harf ya da arayüz kelimesi kalmadığını denetler; JSON'un iki dilde bayt bayt aynı
olduğu da sınanır.

## Terminal güvenliği

Log mesajları güvenilmez metindir: bir form alanı, bir URL ya da bir HTTP başlığı olduğu
gibi loga düşebilir. Laravel mesajı dosyaya ham yazar; bağlam dizisi ise JSON olduğu için
kaçışlıdır. Laravel 13.38'de:

```php
$ad = "Ali\e[1A\e[2K";   // kullanıcının forma yazdığı ad
Log::info("Kullanıcı kaydoldu: $ad", ['ad' => $ad]);
```

```text
[2026-10-26 08:31:30] local.INFO: Kullanıcı kaydoldu: Ali␛[1A␛[2K {"ad":"Ali\u001b[1A\u001b[2K"}
```

(Burada ␛, dosyadaki ham ESC baytını gösteriyor.)

Terminal, ESC ile başlayan dizileri yazı olarak değil komut olarak okur: `\e[1A` imleci bir
satır yukarı alır, `\e[2K` o satırı siler. CR (`\r`) imleci satır başına götürür, ardından
gelen yazı öncekinin üstüne yazılır. Böyle bir mesaj olduğu gibi terminale yazılırsa
kendinden önceki satırları silebilir; bir log özetinde bu, en önemli hatanın ekrandan
kaybolması demektir. Şu üç satırlık log (␛ ve ␍ yine ham baytları gösteriyor), veylog'un
önceki bir sürümünde CRITICAL satırını ve tablo başlığını ekrandan siliyordu:

```text
[2026-10-24 10:00:00] local.CRITICAL: Veritabani coktu
[2026-10-24 10:00:01] local.INFO: Giris ␛[1A␛[2K␛[1A␛[2Kyapildi
[2026-10-24 10:00:02] local.INFO: Odeme tamam␍HATA: kart reddedildi
```

Metin, Markdown ve HTML çıktısı bu yüzden logdan ve dosya adından gelen her metni temizler:

```text
     1  CRITICAL   10:00:00  10:00:00  Veritabani coktu
     1  INFO       10:00:01  10:00:01  Giris ␛[1A␛[2K␛[1A␛[2Kyapildi
     1  INFO       10:00:02  10:00:02  Odeme tamam HATA: kart reddedildi
                                       örnek: Odeme tamam␍HATA: kart reddedildi
```

- U+0000–U+001F arasındaki kontrol karakterleri, Unicode'un "Control Pictures" bloğunda aynı
  sırayla dizilmiş sembollerine çevrilir (U+2400 + kod): ESC → ␛, CR → ␍, sekme → ␉. Bir
  karakter yine tek karakter kalır; tablonun hizası bozulmaz.
- DEL (U+007F) → ␡. C1 karakterlerinin (U+0080–U+009F) sembolü yoktur, `\u{9b}` diye
  yazılır; VTE tabanlı terminaller, kitty ve WezTerm bunları da komut olarak okur.
- Görünmeyen ve yazının yönünü değiştiren Unicode karakterleri `\u{202e}` diye yazılır:
  Unicode 16.0'ın Biçim (`Cf`) kategorisi ile `Default_Ignorable_Code_Point` özelliğindeki
  bütün karakterler, U+2028 ve U+2029. Yön denetimi bir mesajı başka bir mesaj gibi gösterir;
  sıfır genişlikli karakterler ve boş görünen dolgu harfleri (U+200B, U+3164) iki farklı metni
  aynı gösterir; etiket karakterleri (U+E0000–U+E007F) ve biçim seçiciler görünmeyen bir
  metnin tamamını taşıyabilir. Emoji ve bazı yazılar için iki istisna vardır:
  - ZWJ ve ZWNJ (U+200D, U+200C) hiç kaçılmaz; `👩‍💻` tek bir simge kalır.
  - U+FE0F yalnızca bir emojinin hemen ardında (`⚠️`) ve tuş dizisinde (`1️⃣`) olduğu gibi
    kalır: dürüst loglarda orada görülür. Bir harfin, rakamın ya da başka bir seçicinin
    ardında hiçbir şey değiştirmez, yalnızca saklanır; orada kaçılır.
- Kullanıcının yazdığı argümanları geri yazan hata mesajları da aynı temizlikten geçer.
- JSON'da veri kaybı yoktur: ham mesaj kaçışlarıyla eksiksiz yazılır (`\u001b`, `\u202e`),
  okuyan program aslını alır.

Bu bilinen bir açık sınıfıdır ([CWE-150](https://cwe.mitre.org/data/definitions/150.html)).
Terminal emülatörlerinde bu yolla bulunan açıklar için
[ANSI Terminal security in 2023 and finding 10 CVEs](https://dgl.cx/2023/09/ansi-terminal-security),
bir log kütüphanesindeki karşılığı için Rust'ın tracing-subscriber kütüphanesinde düzeltilen
[CVE-2025-58160](https://advisories.gitlab.com/cargo/tracing-subscriber/CVE-2025-58160/)
incelenebilir.

Laravel tarafı için bir ipucu: kullanıcıdan gelen değeri mesaja gömmek yerine bağlama koyun
(`Log::info('Kullanıcı kaydoldu', ['ad' => $ad])`); bağlam JSON olarak kaçışlı yazılır.
