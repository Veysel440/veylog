# Kararlılık raporu

Soru: `--watch` saatlerce açık kalınca yavaşlar mı, bellek sızdırır mı, yeni bir hatayı kaçırır mı?

## Nasıl ölçüldü

`scripts/bulut/kararlilik.py`, GitHub Actions'ta ([nasıl](CLOUD-TEST-MIMARISI.md)). `main` ve yeni sürüm aynı kayıtları aynı
anda, her biri kendi dosyasından izler (`--watch --interval 1s --all`). Loglar yapaydır.

- Saniyede 2.000 kayıt. Sekiz kez dosya döndürülür ya da kısaltılır; her birinde yazma kısa süre durur.
- Yirmi saniyede bir satırın yarısı yazılır, gerisi sonra gelir. Arada geç kalmış zamanlar ve bozuk UTF-8 vardır.
- Dakikada bir, daha önce görülmemiş bir CRITICAL yazılır.

## 30 dakika

`kararlilik-30-202612281654-ddf226`, Xeon 6973P-C, tek koşu; yeni sürüm `1377b3f`, taban `28a3807`.

| | main | Yeni sürüm |
|---|---:|---:|
| Yazılan kayıt | 3.600.030 | 3.600.030 |
| Sayılan kayıt | 3.600.030 | 3.600.030 |
| Görülen yeni hata | 30 / 30 | 30 / 30 |
| Yeni hatanın görünmesi, ortanca / en geç | 1,50 / 1,99 sn | 1,51 / 1,94 sn |
| İşlemci, ilk → son çeyrek | 0,72 → 0,67 | 0,73 → 0,69 |
| Bellek, sonda | 10,0 MB | 10,0 MB |
| Belleğin büyümesi | 8,5 MB/saat | 8,6 MB/saat |

İşlemci satırındaki sayılar betiğin çeyrek başına ölçüsüdür; önemli olan artmamasıdır.

Bellek düz bir çizgide büyür: saatte 7,2 milyon kayıtta 8,6 MB, kayıt başına yaklaşık 1,2 bayt. Bu, canlı izlemenin her kaydın
zamanını saklamasıdır ve [belgelenmiştir](sinirlamalar.md). Kayıt sayısından beklenenin üstünde bir büyüme görülmedi.
Saniyede 10 kayıt yazan bir uygulamada aynı oran günde yaklaşık 1 MB eder (hesap, ölçüm değil).
