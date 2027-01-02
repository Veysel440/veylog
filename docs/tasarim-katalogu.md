# Tasarım kataloğu: sakin masa

Terminal arayüzü (`--arayuz`) ile HTML raporun (`--bicim html`) ortak görünüm kuralları. Kaynak:
[src/tui/ui.rs](../src/tui/ui.rs), [src/html/chart.rs](../src/html/chart.rs),
[src/html/style.css](../src/html/style.css), [src/html/report.js](../src/html/report.js). Görünüm
değişirse bu belge de değişir.

## Fikir

Rapor, bir sorun çıktığında başına oturulan bir çalışma masasıdır ve üç soruyu bu sırayla yanıtlar:

1. **Nereye bakmalıyım?** Ciddi kayıtların sayısı ve raporun ilk üç grubu.
2. **Ne zaman oldu?** Seviyelere ayrılmış zaman çizelgesi.
3. **Tam olarak ne oldu?** Grupların listesi ve seçili grubun ayrıntısı.

Masanın üç sütunu vardır ve üst bölümle liste aynı sütunları kullanır: **solda** sayılar ve filtreler,
**ortada** çizelge ve liste, **sağda** okunacak olan (önce bakılacaklar, sonra seçili grup).

HTML rapor koyudur ama siyah değildir. Her seviyenin yumuşak bir rengi vardır; hepsi eşit parlaklıkta
ve düşük doygunluktadır, hiçbiri ötekinden önce göze batmaz. Renk zemini hafifçe boyar; mesajın
kendisi hep nötr renktedir.

| Parça | Neyi anlatır | Terminal | HTML |
|---|---|---|---|
| Toplamlar | kayıt, ERROR ve üstü, grup | üst satır | sol sütunda tek kart |
| İlk gruplar | raporun sırasındaki ilk üç grup | listenin başı | sağ sütunda `Önce bunlara bakın` |
| Şerit | seviye ve bütün kayıtlardaki payı | üst satırda sayılar (yer varsa) | çizelgede bir satır |
| Kenar | grubun seviyesi | `▌`, WARNING ve üstünde renkli | — |
| Araçlar | arama, filtreler | `/` ve `s` | arama listenin üstünde, filtreler solunda; kaydırınca ekranda kalırlar |
| Sayı | grubun kayıt sayısı | `Adet` sütunu | çizelgede daire, listede satırın başı |
| Çizgi | grubun ilk kaydından son kaydına kadar geçen süre | `●━━━●` | çizelgede sayının yanında, listede saatlerin üstünde |
| Noktalı dik çizgi | `--karsilastir` anı | — | çizelgeyi ve listeyi keser |

## İlkeler

1. Önce mesaj okunur. En geniş yer hata mesajınındır; geri kalan her şey onun çevresinde durur.
2. Çizilen her şey bir sayıdır ve o sayı yanında yazıyla da durur. Veri yoksa çizelge de yoktur.
3. Çizgi yalnızca ilk ve son anı bilir. Aradaki dağılımı göstermez, sayfa bunu açıkça yazar.
4. Renk öne çıkmaz: doygun renk ve ışıma yoktur. Deniz yeşili sayfanındır (seçim, odak, bağlantı,
   karşılaştırma); geri kalan her renk bir seviyedir.
5. Renk hiçbir şeyi tek başına anlatmaz. Seviye her zaman sözcüktür; HTML'de ayrıca şekli vardır.
6. Dar terminalde önce çizgi, sonra zaman düşer; mesaj kalır.
7. Satır seçimi ile klavye odağı ayrı iki durumdur ve ayrı gösterilir.
8. Terminalin arka planı ve paleti kullanıcınındır; değiştirilmez.
9. Basılabilen her şeyin çerçevesi vardır ve işaretçiye rengiyle yanıt verir. Kayan öğe yoktur;
   geçişler 0,15 saniyeyi aşmaz, hareketi azaltmayı seçen sistemde hiç olmaz.
10. Sürükleyerek yapılan her şey basarak ve klavyeyle de yapılır.
11. Sayfa beklemez: belgede yalnızca listelenen satırlar durur, ekranın dışındakiler yaklaşana kadar
    çizilmez.

## Çizelgenin kuralları

- **Eksen.** Raporun zaman aralığıdır; çizelgede ve bütün satırlarda aynıdır. En çok altı parçaya
  bölünür ve yuvarlak anlara (saat başı, gece yarısı) denk gelir. Gece yarısı gün olarak yazılır.
- **Şerit.** Kaydı olan her seviye, en önemlisi üstte. Pay çubuğu kayıt oranıdır; en az yüzde 1
  çizilir ki milyonda bir kayıt da görünsün. Kesin sayı yanında yazar.
- **Sayı.** Grup, en yüksek seviyesinin şeridindedir. Gruplar raporun sırasıyla, sığdıkları ilk
  sıraya yerleşir; bir şeritte en çok üç sıra olur. 360 piksellik ekranda da birbirine değmezler.
  Sığmayan grupların sayısı şeritte yazar.
- **Satırdaki çizgi.** Kalınlığı (6–12 px) kayıt sayısının logaritmasıyla artar ve yalnızca dosyadaki
  gruplara göre ölçülür.
- **Çizelge listenin kopyası değildir.** Sayılar yalnızca işaretçi içindir; klavye ve ekran okuyucu
  aynı bilgiyi listeden alır.

| Seviye | HTML rengi | HTML şekli | Terminal rengi |
|---|---|---|---|
| CRITICAL, ALERT, EMERGENCY | gül kurusu | çarpı | kalın kırmızı |
| ERROR | kayısı | baklava | kırmızı |
| WARNING | kum | üçgen | sarı |
| NOTICE | lavanta | kare | terminalin yazı rengi |
| INFO | soluk mavi | daire | terminalin yazı rengi |
| DEBUG | gri | kısa çizgi | terminalin yazı rengi |

## Durumlar

| Anlam | Terminal | HTML |
|---|---|---|
| Seçili satır | `>`, ters renk, kalın, `►` | solda 4 px deniz yeşili çizgi, hafif boyalı zemin, `aria-current` |
| Klavyenin bulunduğu yer | `━[Kalıplar]━` ters renkli ad ve kalın çizgi | 2 px deniz yeşili halka |
| Odakta olmayan panel | `─ Ayrıntı ─` ince çizgi | — |
| Karşılaştırmanın bulduğu | — | boyalı `Yeni`, `Artan`, `Azalan`, `Kaybolan` |
| Açık filtre | — | kendi renginde çerçeve ve zemin, `✓`; `aria-pressed` |
| Raporun durumu | `SABİT`, `CANLI 2 sn`, `DURAKLATILDI +12` | `Sabit rapor` notu |

## Renkler (HTML)

Oranlar WCAG karşıtlığıdır. Metin için en az 4,5, denetim kenarı, odak ve çizgi için en az 3
istenir; tarayıcı testi bunları ölçer.

| Rol | Değişken | Açık | Koyu | Nerede | Zemin | Açıkta | Koyuda |
|---|---|---|---|---|---|---|---|
| Sayfa | `--page` | `#f3f4f6` | `#12151b` | en arka | — | — | — |
| Kart | `--card` | `#ffffff` | `#191d25` | kartlar, çizelge, liste, panel | — | — | — |
| Ana metin | `--ink` | `#1f2430` | `#e5e8ef` | mesaj, sayı, başlık | `--card` | 15,5 | 13,8 |
| İkincil metin | `--soft` | `#565e6e` | `#a2aaba` | etiket, açıklama, konum | `--page` | 5,9 | 7,8 |
| Denetim kenarı | `--edge` | `#79818f` | `#6b7486` | arama, tema, düğme | `--page` | 3,6 | 3,9 |
| Kart kenarı | `--line` | `#dfe2e8` | `#2a303c` | bilgi taşımaz | — | — | — |
| Vurgu ve odak | `--accent` | `#2b6a63` | `#8cc5bb` | seçim, odak, bağlantı, `Kopyala` | `--page` | 5,7 | 9,4 |
| Seçili satır | `--chosen` | `#f4f8f7` | `#222a31` | satırın zemini | `--ink` | 14,5 | 11,9 |
| Yer tutucu | `--mark` | `#e9ebf0` | `#2a303c` | `<SAYI>` gibi parçaların zemini | `--soft` | 5,5 | 5,7 |

Her seviyenin iki rengi vardır: kendi rengi ve kartın rengine onun yüzde 16'sı (açıkta yüzde 10'u)
katılarak bulunan zemini. Rozet, açık filtre ve çizelgedeki daire bu zemini kullanır.

| Seviye | Renk (açık / koyu) | Kartta | Zemin (açık / koyu) | Zeminde |
|---|---|---|---|---|
| CRITICAL | `#a13d4b` / `#e58f9a` | 6,4 / 7,0 | `#f6eced` / `#3a2f38` | 5,5 / 5,3 |
| ERROR | `#96532a` / `#dfa585` | 5,9 / 7,9 | `#f5eeea` / `#393334` | 5,1 / 5,8 |
| WARNING | `#75601a` / `#d3c08b` | 6,1 / 9,4 | `#f1efe8` / `#373735` | 5,3 / 6,6 |
| NOTICE | `#65569b` / `#b5abdc` | 6,3 / 7,9 | `#f0eef5` / `#323442` | 5,4 / 5,8 |
| INFO | `#35648f` / `#93b6db` | 6,2 / 8,0 | `#ebf0f4` / `#2d3542` | 5,4 / 5,9 |
| DEBUG | `#5b6472` / `#a0a9b8` | 6,0 / 7,1 | `#eff0f1` / `#2f333d` | 5,2 / 5,3 |

Tema `Koyu` ile açılır; `Açık` ya da `Sistem` seçilebilir, seçim hiçbir yere yazılmaz. Baskı her zaman açık temadır.

Terminal yalnızca kırmızı, sarı, kalın, ters renk ve soluk kullanır. Soluk yalnızca çizgiler,
eksenin boş yeri ve WARNING'den hafif satırların kenarı içindir. Seçili satırda renk kalkar, çünkü ters zeminde zor okunur;
satırın başındaki kenar rengini korur.

## Yazı ve ölçü (HTML)

| Öğe | Yazı |
|---|---|
| Toplamlar | 26 px, yarı kalın, sabit genişlikli (telefonda 24 px) |
| Dosya adı (h1) | 18 px, yarı kalın, sabit genişlikli |
| İlk cümle | 18 px, yarı kalın |
| Liste başlığı (h2) / alt bölüm (h3) | 18 px / 16 px; bölüm adları 13 px |
| Kalıp | 17 px, yarı kalın, en çok üç satır; açılınca tamamı |
| Seçili kalıp (panel) | 18 px, yarı kalın |
| Listede adet / çizelgede adet | 18 px / 13 px, kalın |
| Düğme | 14 px, yarı kalın; en az 40 px yüksek (telefonda 44 px) |
| Zaman, etiket, açıklama, konum | 13–14 px |

Mesaj orantılı yazıyla; sayılar, seviyeler, saatler ve dosya yolları sabit genişlikli yazıyla
yazılır. Yer tutucular (`<SAYI>`, `<*>`) küçük ve soluktur; göz mesajın sözcüklerine gider. JetBrains
Mono ve IBM Plex Sans yüklüyse onlar, değilse sistemin yazı tipleri kullanılır; hiçbiri indirilmez.
Kartların köşesi 14 px, düğmelerin 10 px yuvarlaktır. Düğmelerdeki işaretler tek çizgiyle
çizilir ve hepsinin yazılı bir adı vardır.

## Düzenler

### Terminal

| Ekran | Düzen |
|---|---|
| en az 110 sütun | liste solda (üçte iki), ayrıntı sağda |
| en az 60×20 | liste üstte, ayrıntı altta 9 satır; maskelenmemiş örnek açıkken ayrıntı büyür, kenar kalkar |
| daha küçük | yalnızca liste, kenarsız; `Enter` ayrıntıyı tam ekran açar |
| çizgi ve kalıba 42 sütundan az kalırsa | çizgi yok |
| çizgiye 12 sütundan az kalırsa ya da rapor birden çok günse | başlıkta saatler yerine `İlk → son` |
| 12 satırdan kısa | panel çizgileri ve kenarlar kalkar; uyarı, sayaç satırının yerine geçer |
| 6 ve 5 satırdan kısa | önce sayaçlar, sonra başlık kalkar |

Canlı izlemede önce sıralama düşer, `CANLI` ya da `DURAKLATILDI` kalır. Sayaç satırında önce
seviyelerin sayıları düşer, en son `Görünen` kalır.

```text
 VEYLOG  ornekler/laravel.log                                                             SABİT  Sıralama: önem
 Dosya: 59 kayıt  Görünen: 24 / 24 grup  Zaman aralığı: 2026-10-24 08:59:58 – 18:31:07
─ Kalıplar ───────────────────────────────────────────────────────────────┳━[Ayrıntı]━━━━━━━━━━━━━━━━━━━━━━━━━━━
    Adet  Seviye     Son       İlk → son   Kalıp                          ┃ Kayıt      3
▌      2  CRITICAL   17:06:45  ········●·  Redis bağlantısı kurulamadı: C…┃ Seviye     ERROR (gruptaki en
▌      6  ERROR      16:16:02  ·······●··  cURL error <SAYI>: Operation t…┃            yüksek)
▌      4  ERROR      16:58:12  ······●━●·  Undefined array key "kargo_ucr…┃ İstisna    Illuminate\Database\
▌ >    3  ERROR      17:55:03  ●━━━━━━━●·  SQLSTATE[<SAYI>]: Integrity co…►            UniqueConstraintViolati
▌      1  ERROR      09:47:12  ·●········  Attempt to read property "ad" …┃            onException
▌      1  ERROR      11:30:44  ··●·······  App\Jobs\FaturaGonder has been…┃ Dosya      app/Http/Controllers/
▌      1  ERROR      13:18:20  ····●·····  Attempt to read property "ad" …┃            KayitController.php:38
▌      3  WARNING    16:12:41  ·······●··  Ödeme sağlayıcısı yanıt vermed…┃ Fonksiyon  App\Http\Controllers\
▌      1  WARNING    09:33:05  ·●········  Yavaş sorgu (<SAYI> ms): selec…┃            KayitController->store
▌      1  WARNING    10:58:51  ··●·······  Yavaş sorgu (<SAYI> ms): selec…┃ İlk        2026-10-24 09:14:20
▌      1  WARNING    14:12:55  ·····●····  Yavaş sorgu (<SAYI> ms): selec…┃ Son        2026-10-24 17:55:03
▌      1  NOTICE     10:12:40  ·●········  Şüpheli giriş denemesi         ┃ Kalıp      SQLSTATE[<SAYI>]:       ↓
────────────────────────────────────────────────────────────────────────────────────────────────────────────────
 ↑↓ Kaydır  o Örneği göster  Tab Liste  Esc Geri  ? Yardım  q Çık
```

### HTML

| Genişlik | Düzen |
|---|---|
| en az 1360 px | üç sütun (216 px, kalan, 360 px): üstte toplamlar ve karşılaştırma, çizelge, ilk gruplar; altta filtreler, liste, seçili grubun paneli. Filtreler, arama, sıralama düğmeleri ve panel ekranda sabittir |
| 1200–1359 px | toplamlar ve filtreler tam genişlikte birer satır; ilk gruplar çizelgenin solunda; liste ve yanında panel |
| 960–1199 px | panel yok, ayrıntı satırın içinde açılır. Arama ve sıralama düğmeleri yukarıda kalır (600 pikselden alçak ekranda yalnızca sıralama) |
| 721–959 px | ilk gruplar çizelgenin üstünde; karşılaştırma tabloları kendi kutusunda yana kayar |
| 720 px ve altı | çizelgede seviye adları şeritlerin üstünde; her grup küçük bir sayfadır: seviye, mesaj, zaman. Yana kaydırma yoktur |
| baskı | seçili grup paneli ve denetimler yok; okuyanın seçtiği grup satırında açık basılır |

Seçili grup panelinin durumları:

| Durum | Panel |
|---|---|
| Rapor açıldı | listenin ilk grubu |
| Bir kalıba basıldı (`Enter` ya da `Boşluk` da olur) | o grup; odak kalıpta kalır |
| Sıra değişti | aynı grup; 500 satırın dışında kalırsa ilk görünen grup |
| Arama ya da bir filtre grubu gizledi | ilk eşleşen grup |
| İlk karttaki bir gruba ya da çizelgede bir sayıya basıldı | o grup; gizliyse arama ve filtreler sıfırlanır, odak kalıba geçer |
| Panelde `↑` ya da `↓` düğmesine basıldı | listede görünen önceki ya da sonraki grup |
| Eşleşen yok | "Seçili grup yok" |
| Pencere daraldı | okuyanın seçtiği grup satırında açılır |
| JavaScript kapalı | panel yok; bütün gruplar `details` ile okunur |

Raporun öteki bölümleri (karşılaştırma, ani artışlar, düzenler, hafıza) ve kayıtlar seçili grup için birden çok şey
söylüyorsa bunlar ayrıntının sonunda, `Ne biliniyor` başlığının altındadır; sırası hep aynıdır, önem sırası değildir.

Panel seçili satırın metinlerini alır, HTML metni kurmaz ve dosyada olmayan hiçbir bilgiyi
göstermez. Grupların tamamı yalnızca listede yazar; çizelgede bir sayının üstünde durunca
kalıbı görünür.

### Araçlar (HTML)

| Araç | Ne yapar |
|---|---|
| Seviye düğmeleri | yalnızca seçilen seviyelerin grupları; birkaçı birlikte açılabilir |
| `Yeni`, `Artan`, `Azalan`, `Kaybolan` | karşılaştırmanın bulduğu gruplar; seviyeyle birlikte ikisine de uyanlar |
| İki tutamak | seçilen zamana değen gruplar; dışarısı çizelgede kararır |
| `Kopyala` | seçili grup düz metin olarak panoya; düğme `Kopyalandı` yazar. Dar ekranda açılan satırdadır |
| `Sıfırla` | arama, filtreler, zaman ve sıra; değişen bir şey yoksa kapalıdır |

Açık filtrenin çerçevesi, zemini ve `✓` işareti vardır; düğmedeki sayı dosyadaki grupların sayısıdır. Filtrenin dışında kalan gruplar çizelgede
solar, silinmez: neyin dışarıda kaldığı görünür.

## Klavye

| Tuş | Terminal | HTML |
|---|---|---|
| `Tab` | liste ile ayrıntı arasında geçer (ikisi de görünüyorsa) | sonraki denetim ya da kalıp |
| `Enter` | ayrıntıya geçer | kalıbın ayrıntısını gösterir; başlıkta sıralar |
| `Esc` | listeye döner, aramayı temizler | arama kutusunu boşaltır |
| `↑` `↓`, `k` `j` | satır seçer, ayrıntıda kaydırır | listede `↑` `↓` öteki gruba geçer; tutamakta zamanı değiştirir |
| `/` | arar | `Ctrl K` |
| `s` | sırayı değiştirir | — (başlık düğmeleri) |
| `o` | maskelenmemiş örneği gösterir, gizler | — (örnek dosyada yoktur) |
| `Boşluk` | `--izle` ile duraklatır | `Enter` gibi |
| `?`, `q` | yardım, çıkış | — |

Terminalde `Tab` ile listeye dönünce ayrıntının okunduğu yer korunur, açık örnek gizlenir.

## Değiştirirken

- `style.css` ya da `report.js` değişince içerik güvenlik politikasındaki özetler de değişir;
  `cargo test --test html` yenilerini yazar.
- `report.js` listelenmeyen satırları belgeden çıkarır. 20.000 grupta sıralama böylece yaklaşık
  0,4 saniyeden 0,01 saniyeye iner; bütün satırları belgede gezen yeni kod yazmayın, `rows` kullanın.
- `report.js` içindeki `PAGE` ile `style.css` içindeki `n + 501` birbirine uymalıdır.
- `node scripts/html-report/browser_test.mjs <veylog> <klasör>` karşıtlığı, paneli, küçük ekranları
  ve baskıyı gerçek Chrome'da (ya da `CHROME` ile verilen Edge'de) denetler. Çizelgenin JSON'daki
  sayılarla uyumunu `tests/html.rs` denetler. Terminalin ekran testleri `src/tui/tests.rs` içindedir.
