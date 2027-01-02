# Çıktı biçimleri

Özet bir kez hesaplanır, sonra istenen biçimde yazılır; bu yüzden dört biçimdeki sayılar hep
aynıdır. `--ilk` ve `--siralama` her biçimde geçerlidir. Örneklerdeki çıktılar Türkçe
arayüzledir; varsayılan arayüz İngilizce olduğu için Türkçe çıktı `--dil tr` ya da
`VEYLOG_LANG=tr` ile alınır.

| Biçim | Seçenek | Ne için |
|---|---|---|
| Metin | varsayılan | Terminalde okumak |
| JSON | `--bicim json` | Betikler, `jq`, CI adımları |
| Markdown | `--bicim markdown` | GitHub issue ve PR açıklamaları |
| HTML | `--bicim html` | Tarayıcıda okumak, aramak, paylaşmak |

Metin, Markdown ve HTML seçili dilde yazılır (varsayılan İngilizce; `--dil tr` ile başlıklar,
etiketler, ondalık ayracı, süre birimleri ve yer tutucular Türkçe: `<NUM>` yerine `<SAYI>`).
JSON her dilde aynıdır ve İngilizcedir: alan adları, sabit değerler ve yer tutucular
([arayüz dili](nasil-calisir.md#arayüz-dili)). `--ayri-yaz` her biçimin yanında [ayrı bir liste](#ayrı-liste) yazar.

| Yer tutucu (İngilizce, JSON) | Türkçe arayüzde | Ne yerine |
|---|---|---|
| `<NUM>` | `<SAYI>` | sayı |
| `<PATH>` | `<YOL>` | dosya yolu |
| `<EMAIL>` | `<EPOSTA>` | e-posta adresi |
| `<TIME>` | `<ZAMAN>` | tarih ve saat |
| `<URL>`, `<UUID>`, `<IP>` | aynı | adres, UUID, IP adresi (IPv4, IPv6) |
| `<SECRET>` | `<GIZLI>` | parola, jeton, anahtar ([kurallar](nasil-calisir.md#gizli-veriler)); `--gizli-dosya`'nın ve [logdan öğrenilen](nasil-calisir.md#aynı-logdan-öğrenilen-değerler) değerler |
| `<*>` | aynı | Drain'in değişken konumu; güvenli raporda listede olmayan kelimeler |
| `<OTHER>` | `<DIGER>` | bellek sınırından sonra hiçbir yere sığmayan kayıtların satırı ([bellek sınırı](nasil-calisir.md#bellek-sınırı)) |
| `<FILE-1>`, `<CLASS-1>`, `<RELEASE-1>` | aynı | güvenli raporda dosya, sınıf ve sürüm adı ([güvenli rapor](nasil-calisir.md#güvenli-rapor)) |

Canlı izlemede (`--izle`) yalnızca metin biçimi vardır. Her çizim, olağan metin raporunun
başına bir durum satırı eklenmiş halidir:

```text
İzleniyor: storage/logs/laravel.log · her 2 sn · 59 kayıt · son kayıt 2026-10-24 18:31:07
storage/logs/laravel.log: 205 satır
  Kayıt         : 59
...
```

Durum satırında izlenen dosya, aralık, depodaki kayıt sayısı, en yeni kaydın zamanı ve dosya
döndürüldüyse `döndürüldü` yazar. Çıktı bir terminalse her çizimden önce ekran temizlenir
(ANSI `ESC[2J ESC[H`). Bir dosyaya ya da boruya yazılıyorsa çizimler, aralarında 40 `─`
karakterinden oluşan bir ayırıcı satırla art arda yazılır; son çizim son ayırıcıdan sonrakidir.

## JSON

Örnek logun yalnızca ilk satırıyla (`--ilk 1`):

<!-- denetim: veylog --bicim json --ilk 1 ornekler/laravel.log -->
```json
{
  "version": "0.3.0",
  "file": "ornekler/laravel.log",
  "lines": 205,
  "records": 59,
  "continuation_lines": 143,
  "orphan_lines": 3,
  "time_range": {
    "oldest": "2026-10-24 08:59:58",
    "newest": "2026-10-24 18:31:07"
  },
  "time_zone": null,
  "levels": {
    "CRITICAL": 2,
    "ERROR": 16,
    "WARNING": 6,
    "NOTICE": 1,
    "INFO": 31,
    "DEBUG": 3
  },
  "patterns": {
    "distinct_messages": 45,
    "distinct_messages_estimated": false,
    "masked_messages": 27,
    "drain_patterns": 23,
    "groups": 24,
    "threshold": 0.7,
    "location": "method",
    "sort": "severity",
    "omitted": 23,
    "rows": [
      {
        "count": 2,
        "level": "CRITICAL",
        "first": "2026-10-24 17:05:13",
        "last": "2026-10-24 17:06:45",
        "pattern": "Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<NUM>]",
        "sample": "Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]",
        "variables": [],
        "exception": {
          "class": "RedisException",
          "file": "app/Http/Middleware/HizSiniri.php",
          "line": 22,
          "method": "App\\Http\\Middleware\\HizSiniri->handle"
        }
      }
    ]
  }
}
```

- Hiçbir şey kısaltılmaz: kalıplar ve örnekler tam haliyle yazılır. Terminalde 80
  karakterde kesilen SQL kalıbı JSON'da 251 karakterin tamamıdır. Sınıf adı da tam
  haliyledir: `Illuminate\Database\UniqueConstraintViolationException`.
- Bütün zamanlar raporun saat diliminde ve tek biçimdedir: `2026-10-24 17:05:13` (yıl, ay,
  gün, saat, dakika, saniye; kesir ve dilim yazılmaz). Dilim `time_zone` alanındadır.
- `file` logun yoludur; standart girdiden okunduysa `<standard input>`. Birden çok dosya
  okunduysa kaç dosya olduğudur (`2 files`, desenle verildiyse `laravel-*.log (2 files)`); o zaman
  `files` dizisi de gelir ([birden çok dosya](#birden-çok-dosya)).
- `exception`, kayıtlar bir istisnadan gelmiyorsa `null`'dır. İstisnanın kodu bir HTTP hatasıysa (400–599)
  içinde `http_status` da vardır (`404`); değilse bu alan hiç yazılmaz. `method` konumun içinde
  bulunduğu fonksiyonun tam adıdır: `App\Http\Middleware\HizSiniri->handle`, closure'larda
  `App\Services\SiparisServisi->{closure:olustur()}`. O zaman `line` o hatanın en yeni
  kaydının satırıdır ([satır değil fonksiyon](nasil-calisir.md#satır-değil-fonksiyon)).
  Hatayı sınıf adı değil dosya ve fonksiyon tanıtır: bir trait'teki metodun hatası onu
  kullanan bütün sınıflarda tek satırdır, `method` kayıtların ilkinin yazdığı sınıfla yazılır.
  Konum satırla belirlendiyse (`--konum satir`, bir dosyanın en üst düzeyindeki kod,
  fonksiyonu bilinmeyen JSON kayıtları) `method` `null`'dır. İstisnanın uygulama kodunda yeri
  bulunamadıysa `file`, `line` ve `method` `null`'dır. View hatalarında `file` şablondur;
  `line` ve `method` `null`'dır.
- `exception` içinde `messages` yalnızca istisnaların [kendi metni](nasil-calisir.md#istisnanın-metni) kaydın
  mesajında yazmıyorsa vardır: `Log::error('Sipariş tamamlanamadı', ['exception' => $e])`. `values` en sık üç
  metin (`value`, maskelenmiş) adetleriyle (`count`), `others` listelenmeyen farklı metin sayısı,
  `unlisted_records` metni saklanmamış kayıtların sayısıdır:

  ```json
  "messages": {
    "values": [
      {"value": "Kart limiti yetersiz", "count": 3},
      {"value": "Banka baglantisi koptu", "count": 3}
    ],
    "others": 0,
    "unlisted_records": 0
  }
  ```

  Adetlerin toplamı satırın kayıt sayısından az olabilir: metni kaydın mesajında geçen kayıtlar, güvenli raporda
  da hiçbir kelimesi bilinmeyen metinler burada sayılmaz.
- `exception` içinde `previous` yalnızca kayıtlarda [önceki istisna](nasil-calisir.md#önceki-istisnalar) varsa
  vardır. `values` en sık üç zincirdir, adetleriyle (`count`). `exceptions` zincirin halkalarıdır, en yakınından
  en derindekine; yalnızca ilk ikisi ve sonuncusu yazılır, aradan yazılmayanların sayısı `skipped`dır. `file` ve
  `line`, istisnanın fırlatıldığı yerdir: çoğunlukla vendor içinde, `exception.file` gibi uygulama kodunda değil.
  Kayıt yerden önce kesildiyse `null`'dırlar; güvenli raporda `line` hep `null`'dır. `others` ve `unlisted_records`
  `messages`daki gibidir. Adetlerin toplamı satırın kayıt sayısından azsa kalan kayıtlarda önceki istisna yoktur. Örnek
  (`values`ın yalnızca ilki):

  ```json
  "previous": {
    "values": [
      {
        "exceptions": [
          {
            "class": "Illuminate\\Database\\QueryException",
            "file": "vendor/laravel/framework/src/Illuminate/Database/Connection.php",
            "line": 825
          },
          {
            "class": "PDOException",
            "file": "vendor/laravel/framework/src/Illuminate/Database/Connectors/Connector.php",
            "line": 66
          }
        ],
        "skipped": 0,
        "count": 4
      }
    ],
    "others": 0,
    "unlisted_records": 0
  }
  ```
- `response` yalnızca bir erişim logundaki hatalarda vardır: sunucunun yanıtı, `HTTP 500` (güvenli
  raporda `HTTP 5xx`). O satırlarda `exception` `null`'dır.
- `location`: konumun neyle belirlendiği (`--konum`): `method` ya da `line`. `sort`:
  tablonun sırası (`--siralama`): `severity`, `count`, `newest` ya da `users`.
- `users`: satırın farklı kullanıcıları, yalnızca kayıtlarında kullanıcı yazıyorsa. `count` sayıları, `records`
  kullanıcı yazan kayıt sayısıdır; `estimated` doğruysa `count` bir tahmindir
  ([nasıl sayılır](nasil-calisir.md#kaç-kullanıcının-başına-geldi)). Kullanıcı numaraları yazılmaz.
- `levels` yalnızca logda geçen seviyeleri, en önemlisi başta olacak şekilde içerir.
- `distinct_messages` farklı ham mesaj sayısıdır; `masked_messages` maskelemeden sonraki,
  `drain_patterns` Drain'in kalıp, `groups` parmak iziyle bölünmüş satır sayısıdır.
- `distinct_messages_estimated`: `distinct_messages` bir tahmin mi? 262 144'ten fazla farklı
  ham mesaj varsa sayı HyperLogLog ile tahmin edilir (±%0,4,
  [ayrıntılar](nasil-calisir.md#akışlı-okuma-ve-bellek)); bellek sınırına ulaşılmadıysa öteki
  bütün sayılar tamdır.
- `memory_limit` yalnızca [bellek sınırına](nasil-calisir.md#bellek-sınırı) ulaşıldıysa vardır:
  `values_not_listed` bilinen bir kalıpta sayılan ama değerleri listelenmeyen, `other` ise
  `<OTHER>` satırında toplanan kayıtların sayısıdır; `masked_messages_estimated`
  `masked_messages`ın bir tahmin olup olmadığını söyler. Kayıt sayıları tam kalır. O satırın
  kendisinde `includes` de vardır: içindeki mesaj türlerinden en çok beşi. Her birinde `level`,
  `pattern`, `exception_class` (yoksa ya da `--guvenli` ile `null`), `count` ve `count_exact` yazar;
  `count_exact` `false` ise `count` bir alt sınırdır.
- `mixed` yalnızca [karışık satırlar](nasil-calisir.md#karışık-satırlar) varsa vardır: `rows` kaç
  satır, `records` onlardaki kayıt sayısıdır. O satırların kendisinde de `"mixed": true` yazar;
  öteki satırlarda bu alan yoktur.
- `without_own_row` yalnızca ERROR ve üstünde
  [kendi satırı olmayan](nasil-calisir.md#kendi-satırı-olmayan-hatalar) kayıt varsa vardır. `critical`
  (CRITICAL ve üstü) ve `error` birer nesne ya da `null`'dur: `records` kaç kayıt, `mixed` kaçı karışık
  satırlarda, `other` kaçı `<OTHER>` satırında, `first` ve `last` ilk ve son zamanları. `separate` onları
  ayıracak seviye filtreleridir, bir ya da iki tane. `level` filtrenin seviyesidir; `separates` ise
  `"all"` (hepsini ayırır), `"some"` (ayrılmayanlar kalabilir) ya da `"none"` (raporda bu seviyenin
  altında kayıt yok, filtre bir şey değiştirmez). `command` hazır komuttur: yazdığınız seçenekler
  yazıldıkları gibi, eklenenler her dilde İngilizce (`--level error --all`). `"none"` ise ya da aynı
  çağrı yinelenemiyorsa (standart girdi, boru, `--maskele`, `--guvenli`, tırnaklanamayan bir ad)
  `null`'dur. `--ilk` yüzünden yazılmayan satırlar burada sayılmaz, onlar `omitted`'dadır.
- `rows` en fazla `--ilk` kadar satırdır; `omitted` dışarıda kalanların sayısıdır. Bütün
  satırlar için `--hepsi`.
- `variables`: kalıptaki her `<*>` konumu için bir nesne, kalıptaki sırayla; `<*>` yoksa boş
  dizi. `position` konumun kalıptaki belirteç sırasıdır (1'den); adreslerine göre ayrılmış isteklerde
  ([istek adresleri](nasil-calisir.md#istek-adresleri)) adresin her bölümü bir belirteçtir, `GET /urun/<*>`
  kalıbında 3'tür. `values` en sık beş değer
  (`value`) adetleriyle (`count`; adede göre azalan, eşitlikte logda önce görülen önce),
  `others` listelenmeyen farklı değer sayısı. `<*>` bir belirtecin ortasında olabilir
  (`kullanıcı=<*>,`): bütün mesajlarda aynı olan kısım kalıpta kalır ve değere katılmaz
  ([kalıbın metni](nasil-calisir.md#drain)).

Örnek logdaki `Kullanıcı <NUM> <*> yaptı` kalıbının `variables` dizisi:

<!-- denetim: veylog --bicim json --hepsi ornekler/laravel.log | jq '.patterns.rows[] | select(.pattern == "Kullanıcı <NUM> <*> yaptı") | .variables' -->
```json
[
  {
    "position": 3,
    "values": [
      { "value": "giriş", "count": 8 },
      { "value": "çıkış", "count": 1 }
    ],
    "others": 0
  }
]
```

### Birden çok dosya

Yalnızca birden çok dosya okunduysa vardır; dosyalar okundukları sıradadır. Üstteki `lines`,
`records`, `continuation_lines` ve `orphan_lines` hepsinin toplamıdır.

```json
"files": [
  { "file": "laravel-2026-10-23.log", "lines": 205, "records": 59, "continuation_lines": 143, "orphan_lines": 3 },
  { "file": "laravel-2026-10-24.log", "lines": 40, "records": 40, "continuation_lines": 0, "orphan_lines": 0 }
]
```

Kalıp satırlarında da bir `files` dizisi olur: satırın kayıtlarının geldiği dosyalar, aynı adlarla ve aynı
sırada. Sayıların toplamı kalıbın bütün kayıtlarıdır; ani artış satırlarında da artışın değil kalıbındır. Paylar
bilinemiyorsa alan yoktur ([ne zaman](nasil-calisir.md#birden-çok-dosya)).

```json
"files": [{ "file": "web1/laravel.log", "count": 2 }, { "file": "web2/laravel.log", "count": 5 }]
```

### Maskeler

`--maskele` verildiyse `patterns.masks` kuralların adlarını taşır: `"masks": ["ORDER"]`. Desenleri
yazılmaz: gizlenen değerin kendisi desende geçebilir. Verilmediyse alan yoktur.

### Güvenli rapor

`--guvenli` verildiyse belgede `"safe": true` vardır; verilmediyse alan yoktur. O zaman dosya
adlarının klasörü yazılmaz, sınıf ve dosya yerine `<CLASS-1>`, `<FILE-1>` yazılır, fonksiyon ve
satır `null`'dır ([neyi güvenceye alır](nasil-calisir.md#güvenli-rapor)).

### Hafıza

Yalnızca `--hafiza` ile vardır.

```json
"memory": {
  "file": "veylog-hafiza.json",
  "new_file": false,
  "seen_groups": 24,
  "unseen_groups": 0,
  "first_seen": { "count": 4, "omitted": 3, "rows": [ ... ] }
}
```

- `new_file`: dosya bu çalıştırmadan önce yok muydu? O zaman hiçbir grup ilk kez sayılmaz.
- `seen_groups` ve `unseen_groups`: önceden bilinen gruplardan bu raporda görülenler ve
  görülmeyenler. İlk kez görülenler ikisinde de yoktur. Bilinen bir kalıp yalnızca
  [seviyesi yükseldiği için](karsilastirma-ve-ani-artis.md#hafıza-ilk-kez-görülenler) listelendiyse
  grubu görülenlerde sayılır, satırı da `first_seen` içindedir.
- `first_seen.rows` tablo satırlarıyla aynı alanları taşır; `--ilk` onlara da uygulanır.
- Dosyada [işaret](karsilastirma-ve-ani-artis.md#bilinen-ve-düzeltilen-hatalar) varsa iki alan daha yazılır:
  `marks` (`{"known": 1, "fixed": 2}`, dosyadaki işaretlerin sayısı) ve `came_back` (`first_seen` gibi;
  düzeltilmişken yeniden görülenler).
- İşaretli bir tablo satırında `mark` vardır: `{"state": "known", "as_of": "2026-10-24 18:31:07"}`. `state`
  `known`, `fixed` ya da `came_back`tir; `as_of` işaretin konduğu raporun son kaydının zamanıdır.
  `fixed` satırlarında `confidence` da vardır: hatanın o zamandan beri görülmemesinin
  [kanıtı](karsilastirma-ve-ani-artis.md#düzelmiş-mi-yalnızca-susmuş-mu) `strong` ya da `weak`; log `as_of`tan
  sonrasını içermiyorsa `null`.

Hafıza dosyasının kendisi de JSON'dur. `groups` içindeki `pattern` kalıbın metni, `wildcards`
kalıptaki jokerlerin başladıkları baytlardır (0'dan, UTF-8). Listede olmayan bir `<*>` mesajda
yazılıdır ve yalnızca kendisiyle eşleşir; joker yoksa alan da yoktur. Alanın hiç olmadığı eski
dosyalar okunur, ama `<*>`ları düz metin sayılır: aynı kalıp bilinir, özel bir hali
(`Kuyruk durdu: <*>` biliniyorken `Kuyruk durdu: emails`) kalıp yeniden kaydedilene kadar ilk kez
görülmüş sayılabilir. İşaretler `marks` içindedir: `mark` (`known` ya da `fixed`), `as_of` ve grubun
alanları.

### Saat dilimi

`time_zone` raporun saat dilimidir
([saat dilimleri](nasil-calisir.md#saat-dilimleri)). Logda hiç saat dilimi yazılmamışsa ve
`--saat-dilimi` verilmediyse `null`'dır: zamanlar logda yazıldığı gibidir. Laravel'in metin
kayıtlarıyla Monolog'un JSON satırlarının karıştığı örnek logda:

<!-- denetim: veylog --bicim json ornekler/karisik.log | jq '.time_zone' -->
```json
{
  "zone": "+00:00",
  "source": "log",
  "converted_records": 0,
  "converted_from": [],
  "records_without_zone": 12
}
```

- `source`: `option` (`--saat-dilimi` ile verildi) ya da `log` (logda yazılı ilk dilim).
- `converted_records`: başka bir dilimde yazılmış, raporun dilimine çevrilmiş kayıtlar;
  `converted_from` onların dilimleri, küçükten büyüğe.
- `records_without_zone`: saat dilimi yazılmamış, raporun diliminde sayılan kayıtlar.
  Sayılar filtreye uyan kayıtlarındır.

### Filtre

`filter` alanı yalnızca bir filtre (`--seviye`, `--baslangic`, `--bitis`, `--son`) verilince,
yetim satır sayısından (`orphan_lines`) sonra eklenir. Zaman sınırları (`since`, `until`)
logun sonuna göre çözülmüş halleriyle yazılır; verilmeyenler `null`'dır. `last_seconds`
`--son`'un süresidir, saniye olarak. `records` filtreye uyan kayıtlardır; dosyanın bütün
kayıtları en üstteki `records`tır.

<!-- denetim: veylog --bicim json --seviye warning --baslangic 16:00 ornekler/laravel.log | jq '.filter' -->
```json
{
  "min_level": "WARNING",
  "since": "2026-10-24 16:00:00",
  "until": null,
  "last_seconds": null,
  "records": 13
}
```

### Karşılaştırma

`comparison` alanı yalnızca `--karsilastir` verilince eklenir; normal raporun biçimi
değişmez.

<!-- denetim: veylog --bicim json --karsilastir 16:11 ornekler/laravel.log | jq '.comparison.increased.rows[] | {pattern, before, after, factor, p_value, confidence, weak_reason}' -->
```bash
veylog --bicim json --karsilastir 16:11 ornekler/laravel.log | jq '.comparison.increased.rows[] | {pattern, before, after, factor, p_value, confidence, weak_reason}'
```

```json
{
  "pattern": "cURL error <NUM>: Operation timed out after <NUM> milliseconds with <NUM> bytes received (see <URL>) for <URL>",
  "before": 1,
  "after": 5,
  "factor": 15.379400570884872,
  "p_value": 0.004243352322045974,
  "confidence": "weak",
  "weak_reason": "few_events"
}
```

- `point`, `before` ve `after`: bölme anı ile iki yarının başlangıcı (`start`), bitişi
  (`end`), süresi (`seconds`) ve kayıt sayısı (`records`). Zamanlar logdaki biçimden
  bağımsız olarak `2026-10-24 16:11:00` biçimindedir.
- `min_factor`, `significance`, `min_records`, `false_discovery_rate`: "artan" şartları.
- `overall_factor`: kalıpların geneli sonra kaç kat sık; genel bir artış ölçülmediyse 1. `overall_is_traffic`, bunun
  WARNING'in altındaki kalıplardan ölçülüp ölçülmediğini söyler. `required_factor`: artan sayılmak için gereken en
  küçük kat, trafik arttıysa `min_factor`'dan büyüktür
  ([trafik de artmış olabilir](karsilastirma-ve-ani-artis.md#trafik-de-artmış-olabilir)).
  `overall_decrease_factor` ve `required_decrease_factor` aynısının azalışı: kalıpların geneli önce kaç kat sıktı?
- `new`, `gone`, `increased`, `decreased`: her biri `count`, `omitted`, `strong` (kanıtı güçlü satırlar, yazılmayanlar
  da sayılır) ve `rows` içerir. Satırlar tablo satırının alanlarına ek olarak `before`, `after`, `factor` (sonraki
  sıklığın öncekine oranı) ve `p_value` taşır. Yenilerde kat sonsuzdur; JSON'da sonsuz olmadığı için `null` yazılır.
- `confidence`: değişimin [kanıtı](karsilastirma-ve-ani-artis.md#güçlü-ve-zayıf-kanıt), `strong` ya da `weak`.
  `weak_reason` zayıfsa `chance` (tesadüfen de yalnızca bir yarıda görülebilirdi), `few_events` (birkaç olaydan
  gelebilir) ya da `overall_change` (genel artış ya da azalıştan olabilir), güçlüyse `null`'dır.
- `new` ve `gone`, yarının kaç zaman dilimine bölündüğünü (`slices`) ve bir dilimin süresini (`slice_seconds`) de
  yazar; satırlarında `slices_seen` kalıbın kaçında görüldüğüdür. `p_value` orada bu dilimlerle hesaplanır.

`--karsilastir surum` logu [sürümün değiştiği yerden](karsilastirma-ve-ani-artis.md#sürüm-değişikliğinden-bölmek) böler ve
`point`ten sonra `release` nesnesini ekler:

```json
{
  "directory": "/srv/magaza/releases",
  "from": "41",
  "to": "42",
  "uncounted": 15,
  "still_writing": [
    {
      "release": "41",
      "records": 1,
      "last": "2026-10-24 13:20:00"
    }
  ]
}
```

- `point` yeni sürümün ilk kaydıdır, `before.end` eskisinin ondan önceki son kaydı. `uncounted` ikisinin arasındaki, hiçbir
  yarıya sayılmayan kayıtların sayısıdır; her satırda da yazar.
- `still_writing`: yenisinden sonra da yazan eski sürümler, `point`ten sonraki kayıtlarının sayısı ve sonuncusu.
- Sürüm değişikliği bulunamazsa `comparison` `null`'dır, nedeni standart hataya yazılır. Güvenli raporda `directory` `null`'dır,
  sürümlerin yerine `<RELEASE-1>`, `<RELEASE-2>` yazar.

### Ani artışlar

`spikes` alanı yalnızca `--ani-artis` verilince eklenir.

<!-- denetim: veylog --bicim json --ani-artis 10 ornekler/laravel.log | jq '.spikes.rows[] | {pattern, usual, mad, spike}' -->
```bash
veylog --bicim json --ani-artis 10 ornekler/laravel.log | jq '.spikes.rows[] | {pattern, usual, mad, spike}'
```

```json
{
  "pattern": "cURL error <NUM>: Operation timed out after <NUM> milliseconds with <NUM> bytes received (see <URL>) for <URL>",
  "usual": 0,
  "mad": 0,
  "spike": {
    "start": "2026-10-24 16:10:00",
    "end": "2026-10-24 16:20:00",
    "slices": 1,
    "records": 6,
    "level": "ERROR",
    "first": "2026-10-24 16:10:02",
    "last": "2026-10-24 16:16:02",
    "sample": "cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes received (see https://curl.haxx.se/libcurl/c/libcurl-errors.html) for https://api.odeme.test/v1/tahsilat",
    "kind": "jump",
    "ongoing": false,
    "confidence": "strong",
    "weak_reason": null,
    "peak": {
      "start": "2026-10-24 16:10:00",
      "end": "2026-10-24 16:20:00",
      "count": 6,
      "score": 4.047
    }
  }
}
```

- `slice_minutes`, `min_level`, `min_slices`, `threshold`, `min_mad`: ayarlar ve eşikler.
- `start`, `end`, `slices`: izlenen süre, ilk dilimin başından son dilimin sonuna. Logda kayıt
  yoksa `start` ve `end` `null`'dır.
- `count` bütün artışların, `strong` güçlü olanların, `omitted` `--ilk` yüzünden yazılmayanların sayısıdır.
  `rows`, tablo satırının alanlarına ek olarak kalıbın olağan seviyesini (`usual`), `mad`'ını ve artışın
  kendisini (`spike`) taşır: dilim sınırları, dilim ve kayıt sayısı, artıştaki kayıtların en yüksek seviyesi,
  ilk ve son kayıt, ilk kaydın mesajı (`sample`), zirve dilim ve puanı (`peak`). `kind` bir sıçramada `jump`,
  [süren bir artışta](karsilastirma-ve-ani-artis.md#süren-artışlar) `sustained`'dir; süren artışta `usual` hemen
  öncesinde dilim başına düşen kayıt, `score` en belirgin bölümünün puanıdır. `ongoing`, artış logun sonunda
  hâlâ sürüyorsa `true`'dur. `confidence` artışın
  [etiketidir](karsilastirma-ve-ani-artis.md#güçlü-ve-zayıf-artışlar): `strong` ya da `weak`. `weak_reason`
  zayıf bir artışta `recent_level` (yakın geçmişindeki düzeye yakın), `traffic` (trafikle birlikte artıyor) ya
  da `repeats` (sık yineleniyor), güçlüde `null`'dır. Satırın kendi `level`, `first`, `last` ve `sample`
  alanları bütün kalıbındır; artışta yalnızca WARNING ve üstündeki kayıtlar sayıldığı için ikisi farklı
  olabilir.

### Düzenli tekrarlayan hatalar

`periodic` alanı yalnızca `--duzenli` verilince eklenir.

<!-- denetim: veylog --bicim json --duzenli ornekler/zamanlayici.log | jq '.periodic.rows[] | {pattern, schedule}' -->
```bash
veylog --bicim json --duzenli ornekler/zamanlayici.log | jq '.periodic.rows[] | {pattern, schedule}'
```

```json
{
  "pattern": "Yedek diske yazılamadı: No space left on device",
  "schedule": {
    "kind": "calendar",
    "period_seconds": 86400,
    "offset_seconds": 10804,
    "spread_seconds": 2,
    "seen": 7,
    "cycles": 7,
    "records": 7,
    "scheduled_records": 7
  }
}
{
  "pattern": "Stok servisi yanıt vermedi, eski stoklar kullanılıyor",
  "schedule": {
    "kind": "calendar",
    "period_seconds": 3600,
    "offset_seconds": 421,
    "spread_seconds": 3,
    "seen": 30,
    "cycles": 48,
    "records": 30,
    "scheduled_records": 30
  }
}
```

- `min_level`: bakılan en düşük seviye. `longest_period_seconds`: logun süresinin yettiği en uzun dönem; log üç
  dakikadan kısaysa `null`'dır ve hiçbir düzen aranmamıştır.
- `count` düzenli satırların, `omitted` `--ilk` yüzünden yazılmayanların sayısıdır. `rows`, tablo satırının alanlarına
  ek olarak düzeni (`schedule`) taşır.
- `kind` saate bağlı bir düzende `calendar`, [sabit aralıkta](karsilastirma-ve-ani-artis.md#saate-bağlı-olmayan-işler)
  `interval`'dır. `period_seconds`, iki çalışma arasındaki süredir.
- `offset_seconds`: çalışmanın dönemin başından kaç saniye sonra başladığı. 86400 saniyelik dönemde 10804, 03:00:04'tür;
  hafta pazartesi 00:00'da başlar. `spread_seconds`: en geç başlayan çalışma bundan kaç saniye sonra. Sabit aralıkta ikisi
  de `null`'dır.
- `seen` ve `cycles`: düzenin görüldüğü turlar ve ilk görüldüğünden sonuncusuna bütün turlar. Sabit aralıkta: çalışmaların
  aralarından kaçının bu uzunlukta olduğu ve hepsi.
- `records`: satırın WARNING ve üstündeki kayıtları, `scheduled_records`: bunlardan düzenli çalışmalarda olanlar.

### Log kalitesi

`quality` alanı yalnızca `--kalite` verilince eklenir. Ne anlattığı [ayrı belgededir](log-kalitesi.md).

<!-- denetim: veylog --bicim json --kalite ornekler/laravel.log | jq .quality -->
```bash
veylog --bicim json --kalite ornekler/laravel.log | jq .quality
```

```json
{
  "error_records": 18,
  "errors_without_exception": 0,
  "errors_without_location": 1,
  "errors_without_user": 6,
  "records_below_warning": 35,
  "records_without_zone": 0,
  "unrecognized_levels": 0,
  "other_program_lines": 0,
  "orphan_lines": 3,
  "coverage": {
    "log_seconds": 34269,
    "error_kinds": 7,
    "seen_once": 5,
    "expected_new_events": 5,
    "expected_new_events_max": 14,
    "records_of_unknown_kind": 0
  }
}
```

- `error_records`: ERROR ve üstündeki kayıtlar. `errors_without_exception`, `errors_without_location` ve
  `errors_without_user` bunların içindendir: istisnası yazılmamış, istisnasında uygulama kodundan satır olmayan,
  kullanıcısı yazılmamış olanlar.
- `errors_without_user` rapor kullanıcı saymıyorsa `null`'dır: logda hiç yazmıyor, rapor `--guvenli` ya da canlı
  izlemenin kayan penceresi.
- `records_below_warning`: trafiği gösterecek kayıtlar. Metin raporu 60'tan azsa yazar, JSON hep. `--seviye` onları
  ayırdıysa ya da rapora hiç kayıt girmediyse `null`'dır.
- `records_without_zone`: öteki kayıtlarda yazarken saat dilimi yazılmamış kayıtlar; hiçbirinde yazmıyorsa 0'dır.
- `unrecognized_levels`: seviyesi tanınmayan kayıtlar, `--desen` ile satırlar. `other_program_lines`: bir Laravel
  kaydının devamı sayılan, başka bir programın kaydına benzeyen satırlar. `orphan_lines` raporun başındakiyle aynıdır.
- `coverage` hesaplanamayınca `null`'dır: türü belli bir hata yok ya da log bir saatten kısa. `log_seconds`, iki ucundaki
  birkaç aykırı kayıt sayılmadan logun süresidir. `error_kinds` hata satırlarının, `seen_once` bunlardan tek seferde
  görülenlerin sayısıdır.
- `expected_new_events`: aynı koşullarda, aynı uzunlukta bir sonraki logda, bu logda hiç görülmemiş hatalardan beklenen
  olaylar; `expected_new_events_max` büyük olasılıkla aşılmayacak sınırı. `records_of_unknown_kind`: karışık satırlardaki
  ya da bellek sınırından sonraki, hangi tür olduğu bilinmeyen hata kayıtları.

### jq ile

[jq](https://jqlang.org) ile birkaç kullanım:

```bash
# Tablonun en önemli satırı
veylog --bicim json --hepsi laravel.log | jq '.patterns.rows[0]'

# Hatalar ve uygulama kodundaki yerleri, sekmeyle ayrılmış
veylog --bicim json --hepsi laravel.log | jq -r '.patterns.rows[]
  | select(.level == "CRITICAL" or .level == "ERROR")
  | "\(.count)\t\(.exception.file // "-")\t\(.exception.method // "-")\t\(.pattern)"'

# CI adımı: logda CRITICAL varsa başarısız ol (jq -e, sonuç false ise 1 koduyla çıkar).
# Seviye, yeni/artan kalıp ve ani artış için jq'suz yolu: --hata-ver critical (3 koduyla çıkar)
veylog --bicim json laravel.log | jq -e '.levels.CRITICAL // 0 | . == 0'

# CI adımı: logda ani artış varsa başarısız ol
veylog --bicim json --ani-artis 5 laravel.log | jq -e '.spikes.count == 0'

# Yalnızca güçlü artışlar için
veylog --bicim json --ani-artis 5 laravel.log | jq -e '.spikes.strong == 0'

# Her saat ya da daha sık gelen düzenli hatalar
veylog --bicim json --duzenli --hepsi laravel.log | jq -r '.periodic.rows[]
  | select(.schedule.period_seconds <= 3600) | "\(.schedule.period_seconds)\t\(.pattern)"'
```

### Eski alan adları

veylog 0.2'ye kadar JSON'un alan adları, sabit değerleri ve yer tutucuları Türkçeydi. Eski
adlarla yazılmış bir betiği güncellemek için:

| Yer | Eski ad | Yeni ad |
|---|---|---|
| en üst | `surum`, `dosya`, `satir_sayisi`, `kayit_sayisi` | `version`, `file`, `lines`, `records` |
| en üst | `devam_satiri_sayisi`, `yetim_satir_sayisi` | `continuation_lines`, `orphan_lines` |
| en üst | `zaman_araligi` (`en_eski`, `en_yeni`) | `time_range` (`oldest`, `newest`) |
| en üst | `seviyeler`, `kaliplar`, `filtre` | `levels`, `patterns`, `filter` |
| en üst | `saat_dilimi`, `karsilastirma`, `ani_artislar` | `time_zone`, `comparison`, `spikes` |
| `time_zone` | `dilim`, `kaynak` (`secenek`, `log`) | `zone`, `source` (`option`, `log`) |
| `time_zone` | `cevrilen_kayit`, `cevrilen_dilimler`, `dilimsiz_kayit` | `converted_records`, `converted_from`, `records_without_zone` |
| `filter` | `en_dusuk_seviye`, `baslangic`, `bitis`, `son_saniye`, `kayit_sayisi` | `min_level`, `since`, `until`, `last_seconds`, `records` |
| `patterns` | `ham_mesaj_sayisi`, `ham_mesaj_yaklasik`, `maskeli_mesaj_sayisi` | `distinct_messages`, `distinct_messages_estimated`, `masked_messages` |
| `patterns` | `kalip_sayisi`, `grup_sayisi`, `esik` | `drain_patterns`, `groups`, `threshold` |
| `patterns` | `konum` (`metot`, `satir`) | `location` (`method`, `line`) |
| `patterns` | `siralama` (`onem`, `adet`, `yeni`, `kullanici`) | `sort` (`severity`, `count`, `newest`, `users`) |
| her bölüm | `gosterilmeyen`, `satirlar` | `omitted`, `rows` |
| satır | `adet`, `seviye`, `ilk`, `son`, `kalip`, `ornek` | `count`, `level`, `first`, `last`, `pattern`, `sample` |
| satır | `degiskenler` (`konum`, `degerler`, `deger`, `adet`, `baska`) | `variables` (`position`, `values`, `value`, `count`, `others`) |
| satır | `istisna` (`sinif`, `dosya`, `satir`, `metot`) | `exception` (`class`, `file`, `line`, `method`) |
| `comparison` | `nokta`, `once`, `sonra` | `point`, `before`, `after` |
| `comparison` | `once` ve `sonra` içinde `baslangic`, `bitis`, `saniye`, `kayit_sayisi` | `start`, `end`, `seconds`, `records` |
| `comparison` | `artis_kati`, `anlamlilik`, `en_az_kayit` | `min_factor`, `significance`, `min_records` |
| `comparison` | `yeni`, `kaybolan`, `artan`; içlerinde `kalip_sayisi` | `new`, `gone`, `increased`; içlerinde `count` |
| `comparison` satırı | `once`, `sonra`, `kat`, `p_degeri` | `before`, `after`, `factor`, `p_value` |
| `spikes` | `dilim_dakika`, `en_dusuk_seviye`, `baslangic`, `bitis` | `slice_minutes`, `min_level`, `start`, `end` |
| `spikes` | `dilim_sayisi`, `en_az_dilim`, `esik`, `en_az_mad`, `artis_sayisi` | `slices`, `min_slices`, `threshold`, `min_mad`, `count` |
| `spikes` satırı | `olagan`, `artis` | `usual`, `spike` |
| `spike` | `baslangic`, `bitis`, `dilim_sayisi`, `kayit_sayisi` | `start`, `end`, `slices`, `records` |
| `spike` | `seviye`, `ilk`, `son`, `ornek`, `zirve` | `level`, `first`, `last`, `sample`, `peak` |
| `peak` | `baslangic`, `bitis`, `adet`, `puan` | `start`, `end`, `count`, `score` |
| kalıp | `<SAYI>`, `<YOL>`, `<EPOSTA>`, `<ZAMAN>` | `<NUM>`, `<PATH>`, `<EMAIL>`, `<TIME>` |
| `file` | `<standart girdi>` | `<standard input>` |

### Yazıcı

JSON'u yazmak için kütüphane kullanılmadı. Rust'ta alışılmış yol
[serde](https://serde.rs)'nin `#[derive(Serialize)]` özelliğidir, ama programın
bağımlılıklarını 5 paketten 15'e çıkarırdı; yalnızca serde_json bile 9'a. Kurallar kısa
([RFC 8259](https://www.rfc-editor.org/rfc/rfc8259)):

- JSON değeri bir `enum` ile modellenir (`Yok`, `Sayi`, `Ondalik`, `Metin`, `Dizi`, `Nesne`)
  ve özyinelemeli olarak yazılır. Nesnelerin alanları eklendikleri sırayla yazılır.
- Metinlerde `"` ve `\` kaçılır; kontrol karakterleri `\n`, `\t` gibi kısa biçimleriyle ya da
  `\u001b` olarak yazılır. RFC'nin zorunlu tuttuğu U+0000–U+001F'ye ek olarak DEL ve C1
  karakterleri de kaçılır; böylece JSON doğrudan terminale yazıldığında da güvenlidir.
  Görünmeyen Unicode karakterleri de öteki biçimlerdeki kuralla
  ([terminal güvenliği](nasil-calisir.md#terminal-güvenliği)) kaçılır: `\u202e`, U+FFFF'in
  üstündekiler vekil çiftiyle `\udb40\udc41`. Türkçe harfler olduğu gibi kalır.
- NaN ve sonsuz JSON'da olmadığı için `null` yazılır.

Testler çıktıyı [serde_json](https://crates.io/crates/serde_json) ile ayrıştırarak denetler:
tırnak, ters bölü, ESC, emoji gibi zor metinler yazılıp geri okunduğunda aynısı çıkmalı.

## Markdown

`--bicim markdown` GitHub issue ve PR açıklamalarına yapıştırmak içindir:

```text
$ veylog --bicim markdown --ilk 2 ornekler/laravel.log
## veylog: `ornekler/laravel.log`

- **Satır:** 205 · **Kayıt:** 59 · **Devam satırı:** 143 · **Yetim satır:** 3
- **Zaman aralığı:** 2026-10-24 08:59:58 → 2026-10-24 18:31:07
- **Seviyeler:** CRITICAL 2 · ERROR 16 · WARNING 6 · NOTICE 1 · INFO 31 · DEBUG 3
- **Kalıplar:** 45 farklı mesaj → maskeleyince 27 → Drain ile 23 kalıp (eşik 0,7) → parmak iziyle 24 grup

| Adet | Seviye | İlk | Son | Kalıp | Örnek | Değerler | Konum |
|---:|---|---|---|---|---|---|---|
| 2 | CRITICAL | 17:05:13 | 17:06:45 | `Redis bağlantısı kurulamadı: Connection refused [tcp://<IP>:<SAYI>]` | `Redis bağlantısı kurulamadı: Connection refused [tcp://10.0.3.12:6379]` |  | `app/Http/Middleware/HizSiniri.php:22, handle()` `RedisException` |
| 6 | ERROR | 16:10:02 | 16:16:02 | `cURL error <SAYI>: Operation timed out after <SAYI> milliseconds with <SAYI> by…` | `cURL error 28: Operation timed out after 10001 milliseconds with 0 bytes receiv…` |  | `app/Services/OdemeServisi.php:64, tahsilEt()` `ConnectionException` — *önceki istisna:* `ConnectException (CurlFactory.php:275)` *kullanıcı:* 5 |

… 22 satır daha; tümünü görmek için `--hepsi`
```

Karşılaştırmanın her bölümü ayrı bir tablodur ve artanların "Sonra" sütununda kat da yazar: `5 (15,4 kat)`. Ani
artışlar da ayrı bir tablodur; `Zirve` hücresine zirve dilimin aralığı yazılır: `6 (16:10–16:20)`, `Puan`
hücresine de güveni: `4,0 (güçlü)`, `6,1 (güçlü, süren)`. `--kalite` bölümü bir listedir. `Değerler` sütunu kalıptaki `<*>` konumlarının en sık
değerlerini taşır, her değer kod olarak: `` `giriş` ×8, `çıkış` ×1 ``; birden çok `<*>` varsa konum sırasıyla
(`` 2: `ahmet` ×4; 4: `giriş` ×5 ``). Kalıpta `<*>` yoksa hücre boştur.

Markdown'da logdan gelen metin için dört tuzak var; ilk üçü GitHub'ın ayrıştırıcısıyla
([cmark-gfm](https://github.com/github/cmark-gfm)) denendi:

- `<SAYI>`, `<IP>` gibi yer tutucular düz metin olsa HTML etiketi sanılıp silinir. Bu yüzden
  logdan gelen her metin satır içi kod olarak yazılır; kodun içinde `<`, `*` ve `_` olduğu
  gibi görünür.
- SQL mesajlarındaki ters tırnaklar (`` `siparisler` ``) tek ters tırnaklı kodu ortadan
  böler. Kod, açan çerçeveyle aynı uzunluktaki ilk ters tırnak dizisinde kapandığı için
  çerçeve, metindeki en uzun ters tırnak dizisinden bir uzun seçilir ve iki yanına boşluk
  konur: ``` `` select * from `siparisler` `` ```.
- `|` tabloda sütun ayırıcıdır, kodun içinde bile; hücrelerde `\|` yazılır. Bu kaçış yalnızca
  tabloda geçerlidir: tablo dışında `\|` ters bölüyle birlikte görünür. Bu yüzden başlıktaki
  dosya adında yapılmaz.
- Düz metindeki `@ad` GitHub'da o kişiye bildirim gönderir, `#12` başka bir issue'ya bağlanır.
  İstisna sınıfının adı da logdan gelir ve uydurulabilir (`@octocat`, `__Foo__`); bu yüzden o
  da kod olarak yazılır. Kural: logdan ya da komut satırından gelen hiçbir metin (kalıp,
  örnek, değer, yol, metot, sınıf, dosya ve hafıza dosyası adı) kod dışında yazılmaz.

Ayrıca CR, Markdown'da da satır sonudur ve tablonun satırını ikiye böler; kontrol
karakterleri bu yüzden önce sembollere çevrilir
([terminal güvenliği](nasil-calisir.md#terminal-güvenliği)).

## HTML

`--bicim html` raporu tek bir dosya olarak standart çıktıya yazar; dosyaya yönlendirip
tarayıcıyla açın:

```text
$ veylog --dil tr --bicim html --hepsi --karsilastir 15:00 laravel.log > rapor.html
```

Windows PowerShell 5.1 yönlendirilen çıktıyı yeniden kodlar; orada
`cmd /c "veylog … > rapor.html"` kullanın.

Belge parça parça yazılır, bellekte biriktirilmez. Uyarılar ve hatalar standart hataya gider;
`--hata-ver` koşulu tutunca belge yine tam yazılır ve program 3 koduyla biter. `--izle` ve
`--arayuz` ile birlikte kullanılamaz (kod 2).

### Sayfa

- Sayfa koyudur ve her seviyenin yumuşak bir rengi vardır. En üstte dosyadaki kayıt, filtreye uyan
  kayıt, ERROR ve üstü kayıt ve grup sayıları durur. Arama ve filtre bu sayıları değiştirmez;
  çizelgede filtrenin dışında kalan gruplar solar. Komut satırında filtre verilmediyse ilk iki sayı
  aynıdır ve bir kez yazılır.
- `Önce bunlara bakın` kartı, ERROR ve üstü kayıtların kaç grupta toplandığını ve raporun ilk üç
  grubunu yazar. Sıra komut satırındaki sıradır; `--siralama adet` ile kartın adı `En sık görülenler`,
  `--siralama yeni` ile `En yeniler`, `--siralama kullanici` ile `En çok kullanıcının gördükleri` olur.
- Zaman çizelgesinde her seviyenin bir şeridi vardır; kayıt sayısı ve bütün kayıtlardaki payı adının
  yanında ve altındadır. Şeritteki her sayı, en yüksek seviyesi o olan bir grubun kayıt sayısıdır:
  grubun ilk görüldüğü anda durur, çizgi son kayda uzanır ve aradaki dağılımı göstermez. Bir şeritte
  en çok üç sıra olur; çizilmeyen grupların sayısı şeritte yazar, hepsi listededir. `--karsilastir`
  anı bütün şeritleri kesen dik çizgidir.
- Karttaki bir gruba ya da çizelgedeki bir sayıya basmak o grubu listede gösterir; grup arama ya da
  bir filtre yüzünden gizliyse hepsi sıfırlanır.
- `--karsilastir` ile listedeki her grubun altında, varsa `Yeni`, `Artan`, `Azalan` ya da `Kaybolan` yazar;
  `--hafiza` ile ilk kez görülen ve geri gelen gruplar da işaretlenir ve kendi düğmeleri olur.
- `--kalite` ile sayıların altında eksik bilgi sayısı ve sayfanın sonundaki `Log kalitesi` bölümüne bir bağlantı durur.
- Birden çok dosya okunduysa dosyalar satır ve kayıt sayılarıyla bir tabloda durur; her grupta hangilerinden
  geldiği yazar. Klasörler yazılmadığı için aynı adlı dosyalar numaralanır: `laravel.log (2)`.
- 1200 piksel ve üstünde seçili grubun ayrıntısı listenin sağında sabit durur. Daha dar ekranda,
  baskıda ve JavaScript kapalıyken ayrıntı grubun kendi satırında açılır. Panel yalnızca listede
  görünen bir grubu gösterir; kuralların tamamı [tasarım kataloğundadır](tasarim-katalogu.md).
- **Ne biliniyor.** Ayrıntının sonunda, raporun öteki bölümlerinin o grup için söyledikleri bir arada durur: önceki
  istisna, karşılaştırma (`Yeni: sürüm 41 → 42, önce 0, sonra 12 kayıt; …`), ani artışları (en çok üçü), düzeni,
  hafızada ilk kez görülüp görülmediği, işareti ve kullanıcı sayısı. Cümleler bölümlerdekilerin aynısıdır; yeni bir
  sonuç çıkarılmaz, biri ötekinden önemli sayılmaz. Yalnızca istenen bölümler vardır: `--ani-artis` verilmediyse
  ani artıştan söz edilmez, bu "artış yok" demek değildir. Söylenecek tek şey varsa bölüm açılmaz. Öteki biçimlerde bu
  bölüm yoktur: metin ve Markdown her bölümde satırın altına bildiklerini zaten yazar, `--arayuz` bu seçeneklerle
  birlikte kullanılamaz.
- Grup tablosu yazıldığı sırayla gelir; `Adet`, `Seviye`, `İlk` ve `Son` başlıkları sıralar,
  ikinci basış yönü çevirir. Eşit satırlar raporun sırasını korur; zamanlar ekranda kısa
  yazılsa da tam tarihle sıralanır.
- Arama kalıpta, istisnada, dosyada ve fonksiyonda düz metin arar. `I`, `ı`, `İ` ve `i` iki dilde
  de aynı harf sayılır; bir kelimenin hangi dilde olduğu bilinemez.
- Seviye düğmeleri birebir eşleşir: `ERROR`, en yüksek seviyesi ERROR olan gruplardır. Komut
  satırındaki `--seviye error` ise ERROR ve üstündeki kayıtları seçer. Birkaç seviye birlikte
  seçilebilir. `--karsilastir` ile `Yeni`, `Artan`, `Azalan` ve `Kaybolan` düğmeleri de gelir; seviyeyle
  birlikte seçilince ikisine de uyan gruplar kalır. Düğmedeki sayı, dosyadaki grupların sayısıdır.
- Çizelgenin üstündeki iki tutamak bir zaman seçer. İlk ve son kaydının arası bu zamana değen gruplar
  kalır; arada kaydı olmayan bir grup da kalabilir, çünkü dosyada aradaki anlar yoktur. Ölçeğe
  basmak yakın tutamağı oraya götürür. Tek ana ait raporda tutamak yoktur.
- `Kopyala`, seçili grubun seviyesini, kalıbını ve ayrıntılarını düz metin olarak panoya alır.
- Geniş ekranda filtreler listenin solunda durur; liste kayarken arama ve filtreler ekranda kalır. `Ctrl K` aramaya gider, `Esc` aramayı temizler, listede `↑` ve `↓` gruplar arasında gezer.
- Sayfa koyu temayla açılır; `Açık` ve `Sistem` seçilebilir, seçim saklanmaz.
- 500'den uzun tablo 500'er satır listelenir; arama ve sıralama yine bütün satırlarla yapılır.
- `--ilk` dışarıda bırakırsa o satırlar dosyada hiç yoktur; sayfa kaçının olmadığını yazar.
- JavaScript kapalıyken bütün satırlar ve ayrıntılar görünür, denetimler gizli kalır.

### Gizlilik ve güvenlik

Dosyaya konmayanlar: örnek mesajlar, `<*>` konumlarının değerleri, yığın izleri, logun
klasörü (yalnızca adı yazılır), proje kökünün dışındaki klasörler (`…/Cart.php:12`). Bunun
karşılığında HTML, Markdown'daki `Örnek` ve `Değerler` sütunlarını taşımaz.

Maskeleme anonimleştirme değildir. Kalıpta kalan bir ad, sınıf ve dosya adları ya da
tablo adları kurumunuza ait bilgi olabilir. Kurum dışına verilecek bir rapor için `--guvenli`
vardır ([güvenli rapor](nasil-calisir.md#güvenli-rapor)). HTML ya da Markdown onsuz istenirse
rapor yazıldıktan sonra standart hataya bunu hatırlatan bir satır yazılır; standart çıktı ve çıkış kodu değişmez.

Logdan gelen her metin HTML için kaçırılır, kontrol ve yön değiştiren karakterler görünür
sembollere çevrilir. Belgenin içerik güvenlik politikası (`Content-Security-Policy`) yalnızca
özetiyle (SHA-256) tanıttığı tek stile ve tek betiğe izin verir: kaçırmada bir hata olsa bile
logdaki bir betik çalışmaz ve sayfa dışarıya istek gönderemez.

## Ayrı liste

`--ayri-yaz DOSYA`, [kendi satırı olmayan](nasil-calisir.md#kendi-satırı-olmayan-hatalar) ERROR ve üstündeki kayıtların
maskeli mesajlarını yazar. Rapor standart çıktıya her zamanki gibi gider. Her kaydı farklı 2 994 ERROR'luk bir logda:

```text
# TAMAM: raporda kendi satırı olmayan, ERROR ve üstündeki 1960 kayıt; 1960 satır.
# seviye	adet	ilk kayıt	son kayıt	maskeli mesaj
ERROR	1	2026-10-24 10:16:47	2026-10-24 10:16:47	İstek <SAYI> işlenemedi: görsel depo kullanıcı anahtar değer kütüphane
ERROR	1	2026-10-24 10:16:48	2026-10-24 10:16:48	İstek <SAYI> işlenemedi: paket yazıcı kayıt geçit anahtar önbellek
…
```

- UTF-8 metindir. `#` ile başlayan satırlar açıklamadır, ötekiler sekmeyle ayrılmış beş sütundur. Mesajdaki sekme, satır
  sonu ve kontrol karakterleri görünür sembol olur: bir mesaj satırından ve sütunundan taşamaz. Mesaj ilk sütunda
  olmadığı için `#` ile başlaması karışıklık yaratmaz.
- Açıklamalar ve yer tutucular seçili dildedir, sütunların sırası her dilde aynıdır.
- İlk satırın ilk kelimesi listenin durumudur: `TAMAM` (`COMPLETE`), `EKSİK` (`INCOMPLETE`) ya da yazarken durdurulan
  programda `BİTMEDİ` (`NOT FINISHED`). Başlık 768 bayttır, sonu boşlukla dolar: yazarken sonucu bilinmez, yerine
  sonradan konur.
- Aynı seviyedeki aynı mesajlar bir satırdır; `adet` toplamları ilk satırdaki kayıt sayısını verir. Başlıkta
  `# 38 kayıt fazladır` gibi bir satır varsa toplam o kadar çoktur: [neden](nasil-calisir.md#ayrı-liste). Sıra: önemliden
  önemsize, çok görülenden aza, sonra ilk kaydın zamanı. 8 MB'tan çok mesaj bellek sınırından sonra geldiyse bir
  bölümü logdaki sırasıyla başta durur, aynı mesaj da birkaç satırda olabilir.
- `≈` ile başlayan mesaj o kayıtların kendi mesajı değil, onlara benzeyen bir mesajdır; başlık bunu açıklar.
- `=`, `+`, `-` ya da `@` ile başlayan mesajın önüne `'` konur: dosyayı açan bir tablo programı onu formül sayıp
  çalıştırmasın.
- Dosya 1 GB'a gelirse sonunda `# BURADA DURDU (ERROR): …` (`# STOPPED HERE`) satırı kaç kaydın, hangi aralıktakilerin
  yazılmadığını söyler.
- Kendi satırı olmayan kayıt yoksa dosya yine yazılır, başlığı listenin boş olduğunu söyler.

Listenin durumu standart hataya da yazılır. Nasıl yazıldığı ve neden ikinci bir okuma gerekmediği:
[ayrı liste](nasil-calisir.md#ayrı-liste).
