# Tasarım kataloğu: dokuma

Terminal arayüzü (`--arayuz`) ile HTML raporun (`--bicim html`) ortak görünüm kuralları. Kaynak:
[src/tui/ui.rs](../src/tui/ui.rs), [src/html/weave.rs](../src/html/weave.rs),
[src/html/style.css](../src/html/style.css), [src/html/report.js](../src/html/report.js). Görünüm
değişirse bu belge de değişir.

## Fikir

veylog dağınık kayıtları kalıplarda toplar; kilim de iplikleri motiflerde toplar. Ekran bu yüzden bir
kilimdir ve her parçası raporun bir sayısından dokunur:

| Parça | Neyi anlatır | Terminal | HTML |
|---|---|---|---|
| Kenar (bordür) | kayıtların seviyelere dağılımı | solda iki sütun | solda 48 px; dar ekranda üstte |
| Motif | seviye | blok karakterler | 8×8 ilmeklik SVG desen |
| İplik | grubun ilk kaydından son kaydına kadar geçen süre | `İlk → son` sütunu | `Zaman` sütunu |
| Düğüm | tek bir an ya da çok kısa süre | `◆` | kare |
| Kesen çizgi | `--karsilastir` anı | — | ipliklerin üstünden geçen dik çizgi |
| Kumaş | seçili grup: satırı ayrıntısına bağlıdır | ters renkli satır, `►` | satır ile sol alan aynı kırmızı |

## İlkeler

1. Süs yoktur: dokunan her şey bir sayıdır ve o sayı yanında yazıyla da durur. Veri yoksa dokuma da
   yoktur; boş raporda yalnızca çözgü görünür.
2. İplik yalnızca ilk ve son anı bilir. Aradaki dağılımı göstermez, sayfa bunu açıkça yazar.
3. Renk ve motif metnin söylediğini yineler. Seviye her zaman sözcüktür; seçim ve odak renksiz de
   ayırt edilir.
4. Yer önce hata mesajına ve dosya yoluna aittir. Dar terminalde önce iplik, sonra kenar, sonra zaman
   düşer.
5. Satır seçimi ile klavye odağı ayrı iki durumdur ve ayrı gösterilir.
6. Terminalin arka planı ve paleti kullanıcınındır; değiştirilmez.
7. Kart, gölge, yuvarlak köşe, geçiş rengi ve animasyon yoktur.

## Dokumanın kuralları

- **Kenar.** Kaydı olan her seviye, en önemlisi başta. HTML'de her seviye yüzde 1 alır, kalanı
  kayıt oranıyla bölüşülür; terminalde her seviye bir satır alır, kalan satırlar oranla bölüşülür.
  Böylece milyonda bir kayıt da görünür. Terminalde satır sayısı seviye sayısından azsa kenar çizilmez.
- **İplik.** Eksen raporun zaman aralığıdır ve bütün satırlarda aynıdır. Kalınlık (HTML, 10–20 px)
  kayıt sayısının logaritmasıyla artar ve yalnızca dosyadaki satırlara göre ölçülür.
- **Sayılar.** HTML'de toplamlar 5×7 ilmekle çizilir; aynı sayı arama ve ekran okuyucu için metin
  olarak da vardır.

| Seviye | HTML motifi | Terminal kenarı | Terminal ipliği | HTML işareti |
|---|---|---|---|---|
| CRITICAL, ALERT, EMERGENCY | göz | `▛▜` `▙▟` | `████` | dolu etiket |
| ERROR | zikzak | `▚▞` `▞▚` | `▚▞▚▞` | eşkenar dörtgen |
| WARNING | dağ | `▟▙` `▀▀` | `▄▀▄▀` | üçgen |
| NOTICE | artı | `╋╋` | `╋━╋━` | artı |
| INFO | tohum | `▘▗` `▗▘` | `━━━━` | küçük kare |
| DEBUG | çizgi | `━━` | `╍╍╍╍` | kısa çizgi |

## Durumlar

| Anlam | Terminal | HTML |
|---|---|---|
| Seçili satır | `>`, ters renk, kalın, `►` | kırmızı zemin, kalın kalıp, `‹`, `aria-current` |
| Klavyenin bulunduğu yer | `━[Kalıplar]━` ters renkli ad ve kalın çizgi | 3 px odak halkası |
| Odakta olmayan panel | `─ Ayrıntı ─` ince çizgi | — |
| Raporun durumu | `SABİT`, `CANLI 2 sn`, `DURAKLATILDI +12` | `Sabit rapor` notu |

## Renkler (HTML)

Oranlar WCAG karşıtlığıdır. Metin için en az 4,5, denetim kenarı, odak ve iplik için en az 3
istenir; tarayıcı testi bunları ölçer.

| Rol | Değişken | Açık | Koyu | Nerede | Zemin | Açıkta | Koyuda |
|---|---|---|---|---|---|---|---|
| Sayfa | `--page` | `#efeef1` | `#1a1216` | yün zemin: listenin arkası | — | — | — |
| Ana metin | `--ink` | `#20161c` | `#f5eae6` | kalıp, sayı, başlık; karşılaştırma çizgisi | `--page` | 15,2 | 15,6 |
| İkincil metin | `--soft` | `#5c4f58` | `#c0aeb3` | etiket, açıklama, konum | `--page` | 6,7 | 8,7 |
| Denetim kenarı | `--edge` | `#7d6f79` | `#97838c` | kutuların alt çizgisi | `--page` | 4,1 | 5,2 |
| Dikiş | `--line` | `#c3bac2` | `#4a3841` | satır arası, boş çözgü; bilgi taşımaz | — | — | — |
| Vurgu ve odak | `--accent` | `#8a1529` | `#f7b733` | odak halkası, `+`, üzerine gelinen | `--page` | 8,2 | 10,3 |
| Kök boya kırmızısı | `--field` | `#8a1529` | `#741326` | sol alan ve seçili satır | — | — | — |
| Alanda metin | `--wool` | `#fff4ee` | `#fff4ee` | başlık, seçili satır | `--field` | 8,8 | 10,4 |
| Alanda ikincil metin | `--pale` | `#f6cdc6` | `#f6cdc6` | etiketler | `--field` | 6,5 | 7,8 |
| Safran | `--saffron` | `#f7b733` | `#f7b733` | ad, bağlantı, odak, `‹`, seçili iplik | `--field` | 5,3 | 6,3 |
| CRITICAL ve üstü | `--crit` | `#241019` | `#f7b733` | göz motifi, dolu etiket | `--page` | 15,6 | 10,3 |
| CRITICAL yazısı | `--on-crit` | `#f7b733` | `#241019` | dolu etiketin üstünde | `--crit` | 10,1 | 10,1 |
| ERROR | `--err` | `#c4223b` | `#ee5a6c` | koçboynuzu zikzağı | `--page` | 5,0 | 5,5 |
| WARNING zemini | `--warn` | `#e79c0c` | `#c98a1a` | dağ motifi; oran motifle zemin arasında | `--on-warn` | 7,9 | 6,1 |
| WARNING düğümü | `--mustard` | `#b87400` | `#c98a1a` | düğüm ve üçgen | `--page` | 3,3 | 6,2 |
| NOTICE | `--note` | `#0e6f68` | `#3fa99c` | artı motifi | `--page` | 5,2 | 6,5 |
| INFO | `--info` | `#27386f` | `#6d86d8` | tohum motifi | `--page` | 9,7 | 5,3 |
| DEBUG | `--debug` | `#8b8089` | `#8d7f87` | çizgi | `--page` | 3,3 | 4,8 |

Tema `Sistem`, `Açık`, `Koyu` olabilir; seçim hiçbir yere yazılmaz. Baskı her zaman açık temadır ve
kırmızı alanı boyamaz.

Terminal yalnızca kırmızı, sarı, camgöbeği, mavi, kalın, ters renk ve soluk kullanır. Soluk yalnızca
çizgiler ve ipliğin boş yeri içindir. Seçili satırda renk kalkar, çünkü ters zeminde zor okunur.

## Yazı ve ölçü (HTML)

| Öğe | Yazı |
|---|---|
| Toplamlar, program adı | 5×7 ilmek, 28 px yüksek |
| Dosya adı (h1) | 24 px, kalın, sabit genişlikli |
| Liste başlığı (h2) / alt bölüm (h3) | 20 px / 16 px; alanda 14 px |
| Adet | 18 px, kalın, sabit genişlikli |
| Kalıp | 15 px, en çok iki satır; açılınca tamamı |
| Seçili kalıp | 17 px, kalın |
| Etiket, açıklama, konum | 13 px |

Yazı tipleri sistemindir, hiçbiri indirilmez. Köşeler diktir, denetimlerin yalnızca alt çizgisi vardır.

## Düzenler

### Terminal

| Ekran | Düzen |
|---|---|
| en az 110 sütun | liste solda (üçte iki), ayrıntı sağda |
| en az 60×20 | liste üstte, ayrıntı altta 9 satır; maskelenmemiş örnek açıkken ayrıntı büyür, kenar kalkar |
| daha küçük | yalnızca liste, kenarsız; `Enter` ayrıntıyı tam ekran açar |
| iplik ve kalıba 42 sütundan az kalırsa | iplik yok |
| 12 satırdan kısa | çizgiler ve kenar kalkar; uyarı, sayaç satırının yerine geçer |
| 6 ve 5 satırdan kısa | önce sayaçlar, sonra başlık kalkar |

Canlı izlemede önce sıralama düşer, `CANLI` ya da `DURAKLATILDI` kalır. Sayaç satırında en son
`Görünen` kalır.

```text
 VEYLOG  ornekler/laravel.log                                                             SABİT  Sıralama: önem
 Dosya: 59 kayıt  Görünen: 24 / 24 grup  Zaman aralığı: 2026-10-24 08:59:58 – 18:31:07
─ Kalıplar ───────────────────────────────────────────────────────────────┳━[Ayrıntı]━━━━━━━━━━━━━━━━━━━━━━━━━━━
▛▜   Adet  Seviye     Son       İlk → son   Kalıp                         ┃ Kayıt      3
▚▞      2  CRITICAL   17:06:45  ········◆·  Redis bağlantısı kurulamadı: …┃ Seviye     ERROR (gruptaki en
▞▚      6  ERROR      16:16:02  ·······◆··  cURL error <SAYI>: Operation …┃            yüksek)
▚▞      4  ERROR      16:58:12  ······▚▞▚·  Undefined array key "kargo_uc…┃ İstisna    Illuminate\Database\
▟▙ >    3  ERROR      17:55:03  ▚▞▚▞▚▞▚▞▚·  SQLSTATE[<SAYI>]: Integrity c…►            UniqueConstraintViolati
╋╋      1  ERROR      09:47:12  ·◆········  Attempt to read property "ad"…┃            onException
▘▗      1  ERROR      11:30:44  ··◆·······  App\Jobs\FaturaGonder has bee…┃ Dosya      app/Http/Controllers/
▗▘      1  ERROR      13:18:20  ····◆·····  Attempt to read property "ad"…┃            KayitController.php:38
▘▗      3  WARNING    16:12:41  ·······◆··  Ödeme sağlayıcısı yanıt verme…┃ Fonksiyon  App\Http\Controllers\
▗▘      1  WARNING    09:33:05  ·◆········  Yavaş sorgu (<SAYI> ms): sele…┃            KayitController->store
▘▗      1  WARNING    10:58:51  ··◆·······  Yavaş sorgu (<SAYI> ms): sele…┃ İlk        2026-10-24 09:14:20
━━      1  WARNING    14:12:55  ·····◆····  Yavaş sorgu (<SAYI> ms): sele…┃ Son        2026-10-24 17:55:03
        1  NOTICE     10:12:40  ·◆········  Şüpheli giriş denemesi        ┃ Kalıp      SQLSTATE[<SAYI>]:       ↓
────────────────────────────────────────────────────────────────────────────────────────────────────────────────
 ↑↓ Kaydır  o Örneği göster  Tab Liste  Esc Geri  ? Yardım  q Çık
```

### HTML

| Genişlik | Düzen |
|---|---|
| en az 1200 px | solda dokuma kenar ve kırmızı alan (dosya, toplamlar, seçili grup), sağda liste; alan ekranda sabittir, sığmazsa kendi içinde kayar |
| 960–1199 px | kenar ve alan üstte; ayrıntı satırın içinde açılır, tablo başlığı yukarıda kalır |
| 641–959 px | ayrıntı satırın içinde; tablo kendi kutusunda yana kayar |
| 640 px ve altı | kalıp ilk ekrana sığar, seviye işaretleri kalkar; ilk ve son ayrıntıda da yazar |
| baskı | seçili grup paneli ve denetimler yok; okuyanın seçtiği grup satırında açık basılır |

Seçili grup panelinin durumları:

| Durum | Panel |
|---|---|
| Rapor açıldı | listenin ilk grubu |
| Bir kalıba basıldı (`Enter` ya da `Boşluk` da olur) | o grup; odak kalıpta kalır |
| Sıra değişti | aynı grup; 500 satırın dışında kalırsa ilk görünen grup |
| Arama ya da seviye grubu gizledi | ilk eşleşen grup |
| Eşleşen yok | "Seçili grup yok" |
| Pencere daraldı | okuyanın seçtiği grup satırında açılır |
| JavaScript kapalı | panel yok; bütün gruplar `details` ile okunur |

Panel seçili satırın metinlerini `textContent` ile alır. Grupların ikinci bir kopyası yoktur ve
panel, dosyada olmayan hiçbir bilgiyi göstermez.

## Klavye

| Tuş | Terminal | HTML |
|---|---|---|
| `Tab` | liste ile ayrıntı arasında geçer (ikisi de görünüyorsa) | sonraki denetim ya da kalıp |
| `Enter` | ayrıntıya geçer | kalıbın ayrıntısını gösterir; başlıkta sıralar |
| `Esc` | listeye döner, aramayı temizler | arama kutusunu boşaltır (tarayıcının davranışı) |
| `↑` `↓`, `k` `j` | satır seçer, ayrıntıda kaydırır | sayfayı kaydırır |
| `/` | arar | — |
| `s` | sırayı değiştirir | — (başlık düğmeleri) |
| `o` | maskelenmemiş örneği gösterir, gizler | — (örnek dosyada yoktur) |
| `Boşluk` | `--izle` ile duraklatır | `Enter` gibi |
| `?`, `q` | yardım, çıkış | — |

Terminalde `Tab` ile listeye dönünce ayrıntının okunduğu yer korunur, açık örnek gizlenir.

## Değiştirirken

- `style.css` ya da `report.js` değişince içerik güvenlik politikasındaki özetler de değişir;
  `cargo test --test html` yenilerini yazar.
- `report.js` içindeki `PAGE` ile `style.css` içindeki `n + 501` birbirine uymalıdır.
- `node scripts/html-report/browser_test.mjs <veylog> <klasör>` karşıtlığı, paneli, küçük ekranları
  ve baskıyı gerçek Chrome'da denetler. Dokumanın JSON'daki sayılarla uyumunu
  `tests/html.rs` denetler. Terminalin ekran testleri `src/tui/tests.rs` içindedir.
