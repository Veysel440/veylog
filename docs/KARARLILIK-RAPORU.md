# Kararlılık raporu

Soru: `--watch` saatlerce açık kalınca yavaşlar mı, bellek sızdırır mı, yeni bir hatayı kaçırır mı?

Kısa yanıt, 120 dakikalık koşudan: 14,4 milyon kaydın hepsi sayıldı, 120 yeni hatanın hepsi en geç 2 saniyede göründü. Bellek
yalnızca kayıt sayısıyla orantılı büyüdü. İşlemci süresi iki saatte %12 arttı, ama toplamı bir çekirdeğin %0,3'ünün altında.
Önceki sürüm (`28a3807`) ile yenisi arasında fark yok. Tablolarda ve metinde `main` önceki sürümdür; yenisi sonradan
`main`'e birleşti (`a548d33`).

## Nasıl ölçüldü

`scripts/bulut/kararlilik.py`, GitHub Actions'ta ([nasıl](CLOUD-TEST-MIMARISI.md)). `main` ve yeni sürüm aynı kayıtları aynı
anda, her biri kendi dosyasından izler (`--watch --interval 1s --all`). Loglar yapaydır.

- Saniyede 2.000 kayıt. Sekiz kez dosya döndürülür ya da kısaltılır; her birinde yazma kısa süre durur.
- Yirmi saniyede bir satırın yarısı yazılır, gerisi sonra gelir. Arada geç kalmış zamanlar ve bozuk UTF-8 vardır.
- Dakikada bir, daha önce görülmemiş bir CRITICAL yazılır.

## 120 dakika

`kararlilik-120-202612281728-715d5b`, EPYC 7763, tek koşu; yeni sürüm `46537fc` (PR 29–33 birlikte), taban `28a3807`.

| | main | Yeni sürüm |
|---|---:|---:|
| Yazılan ve sayılan kayıt | 14.400.120 | 14.400.120 |
| Görülen yeni hata | 120 / 120 | 120 / 120 |
| Yeni hatanın görünmesi, ortanca / en geç | 1,5 / 2,0 sn | 1,5 / 2,0 sn |
| İşlemci, 30 dakikalık dilimler | 4,1 / 4,2 / 4,4 / 4,6 sn | 4,1 / 4,3 / 4,4 / 4,6 sn |
| Bellek, baş → son | 4,8 → 23,3 MB | 4,6 → 23,5 MB |
| Belleğin büyümesi | 8,9 MB/saat (1,24 bayt/kayıt) | 9,0 MB/saat (1,24 bayt/kayıt) |

- **Sızıntı belirtisi yok.** Büyüme düz bir çizgidir ve saklanan kayıt zamanlarının boyuna uyar.
- **İşlemci süresi yavaşça artıyor**, `main`'de de: son yarım saat ilkinden %12 pahalı. Nedeni ölçülmedi; eldeki kayıtların
  her çizimde yeniden okunması olabilir. Bu yükte önemsizdir, günlerce açık kalan yoğun bir izlemede ölçülmedi.

## 30 dakika

`kararlilik-30-202612281654-ddf226`, Xeon 6973P-C, tek koşu; yeni sürüm `1377b3f`, taban `28a3807`.

| | main | Yeni sürüm |
|---|---:|---:|
| Yazılan kayıt | 3.600.030 | 3.600.030 |
| Sayılan kayıt | 3.600.030 | 3.600.030 |
| Görülen yeni hata | 30 / 30 | 30 / 30 |
| Yeni hatanın görünmesi, ortanca / en geç | 1,50 / 1,99 sn | 1,51 / 1,94 sn |
| İşlemci, ilk → son çeyrek | 0,72 → 0,67 sn | 0,73 → 0,69 sn |
| Bellek, sonda | 10,0 MB | 10,0 MB |
| Belleğin büyümesi | 8,5 MB/saat | 8,6 MB/saat |

Bellek düz bir çizgide büyür: saatte 7,2 milyon kayıtta 8,6 MB, kayıt başına yaklaşık 1,2 bayt. Bu, canlı izlemenin her kaydın
zamanını saklamasıdır ve [belgelenmiştir](sinirlamalar.md). Kayıt sayısından beklenenin üstünde bir büyüme görülmedi.
Saniyede 10 kayıt yazan bir uygulamada aynı oran günde yaklaşık 1 MB eder (hesap, ölçüm değil).

## Yapılmayanlar

- İki saatten uzun koşu ve başka bir kayıt hızı denenmedi. Her süre tek koşudur.
