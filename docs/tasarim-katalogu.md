# Tasarım kataloğu

Terminal arayüzü (`--arayuz`) ile HTML raporun (`--bicim html`) ortak görünüm kuralları. Kaynak:
[src/tui/ui.rs](../src/tui/ui.rs), [src/html/style.css](../src/html/style.css),
[src/html/report.js](../src/html/report.js). Görünüm değişirse bu belge de değişir.

## İlkeler

1. Ekran şu sırayla okunur: hangi dosya ve zaman, kaç kayıt ve grup, hangi hata, nerede.
2. Yer hata mesajına ve dosya yoluna aittir. Süs grafiği, parıltı, animasyon ve tanıtım alanı yok.
3. Renk yalnızca metnin söylediğini yineler. Seviye her zaman sözcüktür; seçim ve odak renksiz de
   ayırt edilir.
4. Satır seçimi ile klavye odağı ayrı iki durumdur ve ayrı gösterilir.
5. Terminalin arka planı ve paleti kullanıcınındır; değiştirilmez.

## Ortak dil

| Anlam | Terminal | HTML |
|---|---|---|
| Seçili satır | `>`, ters renk, kalın | solda 4 px şerit, kalın kalıp, zemin rengi, `aria-current` |
| Klavyenin bulunduğu yer | `━[Kalıplar]━` ters renkli ad ve kalın çizgi | 3 px odak halkası |
| Odakta olmayan panel | `─ Ayrıntı ─` ince çizgi | — |
| CRITICAL, ALERT, EMERGENCY | kırmızı, kalın | dolu etiket |
| ERROR | kırmızı | daire |
| WARNING | sarı | kare |
| NOTICE, INFO, DEBUG | renksiz | gri daire |
| Raporun durumu | `SABİT`, `CANLI 2 sn`, `DURAKLATILDI +12` | `Sabit rapor` |
| Seçilenin ayrıntısı | sağda ya da altta sabit panel | sağda sabit panel ya da satırın içinde |

## Renkler (HTML)

Karşıtlık sütunları WCAG oranıdır: sayfa / panel / seçili satır zemininde. Metin için en az 4,5,
denetim kenarı ve odak için en az 3 istenir; tarayıcı testi ikisini de ölçer.

| Rol | Değişken | Açık | Koyu | Nerede | Açıkta oran | Koyuda oran |
|---|---|---|---|---|---|---|
| Sayfa | `--page` | `#f5f7f8` | `#0d1117` | arka plan | — | — |
| Panel | `--panel` | `#ffffff` | `#161b22` | tablo, ayrıntı, denetimler | — | — |
| Çizgi | `--line` | `#d5dce3` | `#2d3742` | süs ayırıcı; bilgi taşımaz | — | — |
| Seçili satır | `--selected` | `#ddf5f0` | `#123c3b` | satır ve panel başlığı | — | — |
| Ana metin | `--ink` | `#18232e` | `#e6edf3` | başlık, kalıp, sayı | 14,8 / 15,9 / 13,9 | 16,0 / 14,6 / 10,2 |
| İkincil metin | `--soft` | `#475569` | `#a9b7c6` | etiket, açıklama | 7,1 / 7,6 / 6,6 | 9,3 / 8,5 / 5,9 |
| Vurgu ve odak | `--accent` | `#006b61` | `#5eead4` | odak halkası, seçim şeridi, bağlantı | 6,0 / 6,4 / 5,6 | 12,8 / 11,7 / 8,2 |
| ERROR | `--severe` | `#b42318` | `#ff8e86` | nokta ve çubuk | 6,1 / 6,6 / 5,8 | 8,5 / 7,8 / 5,5 |
| CRITICAL ve üstü | `--crit` | `#a20d49` | `#ff83ae` | dolu etiket ve çubuk | 7,3 / 7,8 / 6,8 | 8,2 / 7,5 / 5,2 |
| CRITICAL yazısı | `--on-crit` | `#ffffff` | `#0d1117` | dolu etiketin üstünde | 7,8 | 8,2 |
| WARNING | `--warn` | `#854d0e` | `#facc72` | kare ve çubuk | 6,4 / 6,9 / 6,0 | 12,6 / 11,5 / 8,0 |
| Sakin, denetim kenarı | `--calm` | `#64748b` | `#8296aa` | NOTICE–DEBUG, kutu kenarları | 4,4 / 4,8 | 6,2 / 5,7 |

Tema `Sistem`, `Açık`, `Koyu` olabilir; seçim hiçbir yere yazılmaz. Baskı her zaman açık temadır.

Terminal yalnızca kırmızı, sarı, kalın, ters renk ve soluk kullanır. Soluk yalnızca çizgiler
içindir. Seçili satırda seviye rengi kalkar, çünkü ters zeminde kırmızı zor okunur.

## Yazı ve ölçü (HTML)

| Öğe | Yazı |
|---|---|
| Dosya adı (h1) | 20 px, yarı kalın, sabit genişlikli |
| Bölüm (h2) / alt bölüm (h3) | 17 px / 15 px |
| Toplamlar | 26 px, sabit genişlikli |
| Gövde, adet | 15 px, satır yüksekliği 1,5 |
| Kalıp, zaman, konum | 14 px, satır yüksekliği 1,6 |
| Etiket, açıklama, satır içi ayrıntı | 13 px |

Yazı tipleri sistemindir, hiçbiri indirilmez. Boşluklar 4, 8, 12, 16, 24 px; köşeler 6 px. Sayılar
sağa dayalı ve eşit genişliklidir.

## Düzenler

### Terminal

| Ekran | Düzen |
|---|---|
| en az 110 sütun | liste solda (%60), ayrıntı sağda (%40) |
| en az 60×20 | liste üstte, ayrıntı altta 9 satır; maskelenmemiş örnek açıkken ayrıntı büyür |
| daha küçük | yalnızca liste; `Enter` ayrıntıyı tam ekran açar |
| 12 satırdan kısa | çizgiler kalkar; uyarı, sayaç satırının yerine geçer |
| 6 ve 5 satırdan kısa | önce sayaçlar, sonra başlık kalkar |

Satıra sığmayan bilgiden önce önemsizi düşer. Canlı izlemede önce sıralama düşer, `CANLI` ya da
`DURAKLATILDI` kalır. Sayaç satırında en son `Görünen` kalır.

```text
 VEYLOG  laravel.log                                                     CANLI 2 sn  Sıralama: önem
 Dosya: 59 kayıt  Görünen: 24 / 24 grup  Zaman aralığı: 2026-10-24 08:59:58 – 18:31:07
─ Kalıplar ────────────────────────────────────────┳━[Ayrıntı]━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
  Adet  Seviye     Son       Kalıp                 ┃ Kayıt      2
>    2  CRITICAL   17:06:45  Redis bağlantısı ku…  ┃ Seviye     CRITICAL (gruptaki en yüksek)
     6  ERROR      16:16:02  cURL error <SAYI>: …  ┃ Dosya      app/Http/Middleware/
     4  ERROR      16:58:12  Undefined array key…  ┃            HizSiniri.php:22
────────────────────────────────────────────────────────────────────────────────────────────────────
 ↑↓ Kaydır  o Örneği göster  Tab Liste  Esc Geri  ? Yardım  q Çık
```

### HTML

| Genişlik | Düzen |
|---|---|
| en az 1200 px | tablo ve sağda 320–360 px sabit ayrıntı paneli; satırlar açılmaz |
| 960–1199 px | ayrıntı satırın içinde açılır; tablo başlığı yukarıda kalır |
| 641–959 px | ayrıntı satırın içinde; tablo kendi kutusunda yana kayar |
| 640 px ve altı | kalıp ilk ekrana sığar, seviye şekilleri kalkar; ilk, son ve konum ayrıntıda da yazar |
| baskı | panel ve denetimler yok; okuyanın seçtiği grup satırında açık basılır |

Panelin durumları:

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
  ve baskıyı gerçek Chrome'da denetler. Terminalin ekran testleri `src/tui/tests.rs` içindedir.
