# Log kalitesi: rapor neyi gösteremiyor, loga ne yazmalı?

Bir rapor yalnızca loga yazılanı gösterebilir. İstisnası yazılmamış bir hatanın yeri, kullanıcısı yazılmamış bir
hatanın kaç kişinin başına geldiği sonradan bulunamaz. `--kalite` üç soruyu cevaplar: Logda ne eksik? Rapor bu yüzden
neyi gösteremiyor? Bu logun henüz göstermediği daha kaç hata var?

```text
$ veylog --kalite ornekler/laravel.log
...
Log kalitesi: 4 eksik bilgi
  İstisnasında uygulama kodundan satır olmayan hata: 1 / 18 (%5)
      Uygulamanın neresinden geldikleri bilinmez.
  Kullanıcısı yazılmamış hata: 6 / 18 (%33)
      Satırların kullanıcı sayılarında yoklar.
  Hiçbir kayda ait olmayan satır: 3
      Raporda yoklar.
  WARNING'in altındaki kayıt: 35
      Trafiği ölçmeye yetmez: --karsilastir ile bulunan artışlar yalnızca trafiğin artışı olabilir.
  Kapsam: 5 / 7 hata türü yalnızca tek seferde görüldü
      Koşullar değişmezse sonraki 9 sa 31 dk içinde bu raporda olmayan hatalardan yaklaşık 5 olay beklenir (büyük olasılıkla en çok 14).
```

Bölüm metin, Markdown ve HTML raporun sonundadır; JSON'da [`quality`](cikti-bicimleri.md#log-kalitesi) nesnesidir. Tabloyu
değiştirmez; seçenek verilmezse hiçbir şey hesaplanmaz.

"Kalite: 72/100" gibi tek bir not bilerek yoktur. Eksiklerin ağırlığı uygulamaya bağlıdır: ziyaretçilerinin çoğu oturum
açmayan bir sitede kullanıcısı yazılmamış hatalar olağandır, bir kusur değildir.

## Eksik bilgiler

Sayılar tahmin değildir, kayıtlar ve satırlar tek tek sayılır. Sıfır olan satır yazılmaz. *Hata*, ERROR ve üstündeki bir
kayıttır.

| Satır | Ne zaman yazılır | Ne yapmalı |
|---|---|---|
| İstisnası yazılmamış hata | Kayıtta bir istisna yok. Erişim loglarında sunucunun 5xx yanıtları da böyledir | [İstisnayı yazın](#istisnayı-yazın) |
| İstisnasında uygulama kodundan satır olmayan hata | İstisna `vendor` içinde fırlatılmış, yığın izinde de uygulamanın bir dosyası yok | [Yığın izini de yazın](#yığın-izini-de-yazın) |
| Kullanıcısı yazılmamış hata | Logda kullanıcısı yazan kayıtlar var, bu hatalarda yok | [Kullanıcıyı yazın](#kullanıcıyı-yazın) |
| Saat dilimi yazılmamış kayıt | Logdaki öteki kayıtlarda saat dilimi var, bunlarda yok | [Saat dilimini yazın](#saat-dilimini-yazın) |
| Seviyesi tanınmayan kayıt (`--desen` ile: satır) | Seviye yerinde PSR-3'te ve öteki bilinen adlarda olmayan bir kelime var. Kayıt INFO sayılır, `--desen` ile hiç okunmaz | Bilinen bir seviye adı yazdırın |
| Başka bir programın kaydına benzeyen satır | Laravel logunda nginx, PHP gibi başka bir programın satırları var | Her programa ayrı dosya verin; veylog ikisini [birlikte okur](../README.tr.md#kullanım) |
| Hiçbir kayda ait olmayan satır | Dosya bir kaydın ortasından başlıyor ya da başında başka bir metin var | Logu kaydın ortasından bölmeyen bir döndürme kullanın (Laravel'in `daily` kanalı gibi) |
| WARNING'in altındaki kayıt | 60'tan az: `--karsilastir` [trafiği ölçemez](karsilastirma-ve-ani-artis.md#trafik-de-artmış-olabilir) | [Trafiği de yazın](#trafiği-de-yazın) |

`--guvenli` rapor kullanıcı saymaz, kullanıcı satırı da yoktur. `--seviye` ile WARNING'in altı ayrılmışsa son satır yazılmaz:
kayıtlar logda vardır, rapora girmemiştir. Bellek sınırından sonra gelen ve istisnası saklanamayan hatalara "istisnası yok"
denmez.

## Laravel'de nasıl yazılır?

Buradaki ayarlar Laravel 13.49 ve Monolog 3.14 ile denendi: her birinden önce ve sonra yazılan loglar `--kalite` ile
karşılaştırıldı, ilgili satır sonra yazılan logda kayboldu.

### İstisnayı yazın

```php
// İstisnanın sınıfı, yeri ve yığın izi kaybolur
Log::error('Fatura kesilemedi: '.$e->getMessage());

// Üçü de yazılır; yeri farklı hatalar ayrı satırlarda görünür
Log::error('Fatura kesilemedi', ['siparis' => $siparis->id, 'exception' => $e]);

// Ya da mesajı istisnanınkine bırakın
report($e);
```

### Yığın izini de yazın

Laravel'in kendi satır biçimi yığın izini yazar. Monolog'un `JsonFormatter`'ı ise istenmedikçe yazmaz; o zaman
framework'ün içinde fırlatılan bir istisnanın uygulamanın neresinden geldiği bilinmez:

```php
// config/logging.php, kanalın içinde
'formatter' => Monolog\Formatter\JsonFormatter::class,
'formatter_with' => ['includeStacktraces' => true],
```

Yine de yeri olmayan hatalar kalabilir: kuyruğun ya da framework'ün kendi istisnalarında uygulamanın bir satırı hiç
yoktur.

### Kullanıcıyı yazın

Laravel, oturumu açık kullanıcının numarasını yalnızca yakalanmamış ve `report()` ile bildirilen istisnalara yazar
(`userId`). `Log::error` kayıtlarında yoktur. Bir middleware isteğin bütün kayıtlarına ekler, istekten kuyruğa
gönderilen işlerinkine de:

```php
public function handle(Request $request, Closure $next): Response
{
    if ($kullanici = $request->user()) {
        Context::add('user_id', $kullanici->getAuthIdentifier());
    }

    return $next($request);
}
```

`Context` Laravel 11'den beri vardır; öncesinde `Log::withContext(['user_id' => …])` aynı işi görür. Middleware, oturumu
açan middleware'den sonra çalışmalıdır. Numara yeter, ad ya da e-posta yazmayın: veylog yalnızca farklı numaraları sayar,
hiçbirini rapora yazmaz.

### Saat dilimini yazın

Laravel'in varsayılan biçiminde saat dilimi yoktur. Bütün kayıtlar aynı dilimdeyse bu bir eksik değildir ve satır yazılmaz.
Farklı dilimlerdeki sunucuların ya da JSON ve metin yazan iki kanalın kayıtları birleşiyorsa dilimsiz olanlar kayar:

```php
// config/logging.php, kanalın içinde
'formatter' => Monolog\Formatter\LineFormatter::class,
'formatter_with' => [
    'dateFormat' => 'Y-m-d H:i:sP', // 2026-10-24 14:03:11+03:00
    'allowInlineLineBreaks' => true,
    'ignoreEmptyContextAndExtra' => true,
    'includeStacktraces' => true,
],
```

Son üçü Laravel'in kendi ayarlarıdır; biçimlendirici elle verilince onlar da yazılmalıdır.

### Trafiği de yazın

`LOG_LEVEL=error` ile yazılan bir logda sessiz bir gece ile hatasız bir gündüz aynı görünür. Hataların trafikle mi yoksa
bir dağıtımla mı arttığı da ayırt edilemez. `LOG_LEVEL=info` ve istek ya da iş başına tek bir INFO satırı yeter.

## Kapsam: daha görülmemiş kaç hata var?

Bir günlük logda 40 hata türü görüldü. Uygulamanın bütün hataları bunlar mı? Logda olmayan bir hata hakkında log bir şey
söyler: **tek seferde görülen türlerin sayısı, aynı uzunlukta bir sonraki logda gelecek, bu logda hiç görülmemiş
hataların olay sayısını kestirir** (Good–Turing). Hepsi defalarca görüldüyse yenisi pek beklenmez; yarısı bir kez görüldüyse
sırada bekleyen daha çok hata vardır.

- *Hata türü* ERROR ve üstünde kaydı olan bir tablo satırıdır. Birbirinden farklı hataları toplayan karışık satırlar
  (`<DIGER>`) ve bellek sınırından sonraki kayıtlar tür sayılmaz; sayıları ayrıca yazılır.
- *Tek seferde*: türün bütün kayıtları, logun sekizde birinden kısa bir sürededir. Bir kesinti aynı hatayı dakikalarca
  yazdırabilir; kayıtların sayısına bakılsaydı bir kez görülmüş bir hata "40 kez görüldü" sayılırdı.
- *Olay* kayıt değildir: bir olay bir kayıt da yazabilir, yüz kayıt da.
- *Logun uzunluğu* ölçülürken en eski ve en yeni kayıtların iki yüzde biri sayılmaz; geçen yıldan kalmış üç kayıt bir
  günlük logu bir yıllık yapmaz. Bir saatten kısa logda kapsam hesaplanmaz.

**Koşullar değişmezse** önemli bir şarttır. Yalnızca mesai saatlerini gösteren bir log geceyi, dağıtımdan önceki bir log
dağıtımdan sonrasını bilmez.

Kestirimin ispatı ve üst sınırın hesabı [matematik raporundadır](ALGORITMA-MATEMATIK-RAPORU.md#log-kalitesi-ve-kapsam-kaliters).

### Nasıl sınandı?

[Betik](../scripts/arastirma/kapsam.mjs) 17 ayrı uygulama kurar ve her birinden art arda iki log üretir: ilkinden kestirir,
ikincisinde gerçekten kaç yeni olay geldiğini sayar. Kural bir tohum kümesiyle seçildi, aşağıdaki tablo başka tohumlarla
**bir kez** ölçüldü. Durum başına 200 log çifti, log başına ortalama:

| Uygulama | Gelen yeni olay | Tek kayıtlı türler | Hepsi 10 dakika içinde | `--kalite` | Üst sınır | Üst sınırın aşılmadığı loglar |
|---|---:|---:|---:|---:|---:|---:|
| 40 tür, çok yinelenir | 1,0 | 0,8 | 0,8 | **1,2** | 6,5 | %98 |
| 8 tür | 1,2 | 1,3 | 1,3 | **1,6** | 7,4 | %99 |
| 60 tür, günde 1–5 kez | 12,6 | 0,6 | 12,1 | **15,1** | 30,6 | %98,5 |
| 120 tür | 23,0 | 0,4 | 23,9 | **27,4** | 48,2 | %99,5 |
| 600 tür, olay başına tek kayıt | 107,5 | 107,0 | 107,6 | **119,1** | 162,4 | %100 |
| 600 tür, olay başına 12 kayıt | 108,3 | 0,0 | 107,7 | **119,0** | 162,3 | %99 |
| 5.000 tür, kuvvet yasası | 9,8 | 0,2 | 10,2 | **10,6** | 23,5 | %97,5 |
| Gündüz gecenin 10 katı | 107,4 | 0,0 | 108,7 | **125,4** | 169,8 | %100 |
| Olaylar 30 dakika sürüyor | 107,5 | 0,3 | 1,0 | **117,3** | 160,3 | %99,5 |
| Olayların ortancası 1 saat, çok değişken | 106,7 | 0,7 | 6,7 | **104,1** | 144,5 | %98,5 |
| Yarısı 1–3 saat sonra yineleniyor | 107,6 | 0,0 | 57,8 | **112,7** | 154,8 | %100 |
| 1 saatlik log | 107,9 | 0,3 | 120,8 | **116,3** | 159,1 | %100 |
| 7 günlük log, olaylar 30 dakika | 107,1 | 0,0 | 0,2 | **118,9** | 162,1 | %100 |
| Bir yıl önceden kalmış 3 kayıt | 106,2 | 1,8 | 109,8 | **121,3** | 165,0 | %99,5 |
| Kesinti 10 türü birden yazdırıyor | 105,0 | 0,0 | 103,6 | **112,3** | 154,3 | %99 |
| Kesinti 40 türü birden yazdırıyor | 129,7 | 0,0 | 130,6 | **141,3** | 188,3 | %85,5 |
| Sonraki logda sıklıklar 2 kat değişiyor | 139,7 | 0,0 | 107,6 | **119,4** | 162,8 | %86 |

Denenen öteki iki kural neden seçilmedi: *tek kayıtlı türler* (Good–Turing'in kitaplardaki hâli) olay başına birden çok
kayıt yazan uygulamalarda sıfıra düşer ve "hepsi görüldü" der. *10 dakika* kuralı kısa olaylarda en doğrusudur, ama yarım
saat süren olaylarda 107 yerine 1 der. Logun sekizde biri, biraz fazla tahmin etme pahasına ikisinde de tutar.

Sınırın tutmadığı iki durum tablonun sonundadır: türler birbirinden bağımsız gelmiyorsa ya da sonraki log bu loga
benzemiyorsa. Sayının yanındaki "büyük olasılıkla en çok" bu yüzden bir güvence değildir.

## Söylemedikleri

- Hiçbir iz bırakmayan hatalar: boş bir `catch` bloğunda yutulan istisna logda yoktur, sayılamaz da.
- Logun içindeki sessizlikler: bir saat boyunca hiç kayıt olmaması bir kesinti de olabilir, boş bir gece de. Aranmaz.
- Yazılanların doğruluğu: yanlış kullanıcı numarası ya da yanlış seviye ayırt edilemez.

Öteki sınırlar [sınırlamalar](sinirlamalar.md#log-kalitesi) belgesindedir.
