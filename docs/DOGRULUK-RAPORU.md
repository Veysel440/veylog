# Doğruluk raporu

28 Aralık 2026. "Önce" her yerde 28 Aralık sabahındaki `main` (`28a3807`), "sonra" aynı günkü değişikliklerin
birleşmiş hâlidir (`a548d33`). Bütün loglar yapaydır; gerçek Laravel logunda ölçüm yapılmadı.

## Özet

| Soru | Önce | Sonra | Hedef | Nerede |
|---|---|---|---|---|
| Seldeki 10.000 nadir hatanın kaçı kendi satırında? | çoğu senaryoda ~1.000 | çoğu senaryoda ≥ 9.997 | %99 | PR 30 |
| INFO selindeki tek CRITICAL görünür mü? | 0 / 2 | 2 / 2 | hepsi | PR 32 |
| Farklı Laravel hataları ayrı satırda mı? (kesinlik) | 0,928 | 0,992 | — | PR 33 |
| "Güçlü" denen ani artışların yanlışı | %40–51 | %2,3–2,9 | < %5: ulaşıldı, yapay loglarda | PR 31, 48 |

## 1. Nadir hatalar

Bulut, `dogruluk-202612281739-1d913c`, `46537fc` (PR 29–33 birlikte, inceleme düzeltmeleriyle). 200.000 kayıtlık sel; hata kendi satırında ve
doğru sayıyla duruyorsa "korunan" sayılır. 61 senaryonun hiçbirinde gerileme yok. Dar ve geniş, üretecin iki
sel biçimidir. 200 ve 1.000 hatada sonuçların hepsi en az %99,5'tir; tablo zor olanı, 10.000 hatayı gösterir.

| Sel → nadir hata | Dar: önce | sonra | Geniş: önce | sonra |
|---|---:|---:|---:|---:|
| INFO → CRITICAL | 1.003 | **9.998** | 10.000 | 10.000 |
| INFO → ERROR | 504 | **9.999** | 9.912 | 10.000 |
| ERROR → ERROR | 1.052 | **10.000** | 10.000 | 10.000 |
| ERROR → CRITICAL | 1.003 | **9.998** | 10.000 | 10.000 |
| CRITICAL → CRITICAL | 1.052 | **10.000** | 10.000 | 10.000 |
| Sürekli değişen kalıplar | 745 | **10.000** | 2.553 | **9.997** |
| Çok sayıda tekil hata | 1.099 | **10.000** | 10.000 | 10.000 |
| Bozuk satırlar | 1.004 | **9.999** | 10.000 | 10.000 |
| Çok satırlı yığın izleri | 1.003 | **1.003** | 10.000 | 10.000 |
| Bellek sınırı dolu | 1.098 | **2.203** | — | — |

Son iki satırda hedefe ulaşılmadı: mesajlara bellek bütçesinde yer kalmıyor. Kayıtlar kaybolmaz, ortak bir
satırda sayılır.

Bedeli: bu sellerde tepe bellek 2–22 MB (%0,3–9,9) artıyor, süre −0,03 ile +0,11 sn arasında değişiyor (tek koşu). Aynı koşuda 888 birim testi,
210 laboratuvar testi ve tam doğruluk profili geçti.

## 2. Tek kritik hata

| Durum | Önce | Sonra |
|---|---|---|
| Kısa, hep değişen INFO selinde iki CRITICAL | 0 / 2 | 2 / 2 |
| Aynısı ERROR selinde | 0 / 2 | 1 / 2 |
| Uzun bir mesajın tek kelimesi farklı olan önemli hali | ayrılmaz | ayrılmaz |
| Benzersiz ERROR selinde bir kez görülen ERROR | ayrılmaz | ayrılmaz |

Bu yüzden "hiçbir kritik hata kaybolmaz" denemez.

## 3. Laravel hata aileleri

23 aile, 85 etiketli hata, 10 tohum, set başına ~11.500 kayıt. Kurallar değerlendirme setine bakılarak seçilmedi.

| Set | Biçim | Kesinlik: önce | sonra | Duyarlılık |
|---|---|---:|---:|---:|
| Geliştirme | satır | 0,9961 | 0,9981 | 1,0 |
| Geliştirme | JSON | 0,9856 | 0,9981 | 1,0 |
| Değerlendirme | satır | 0,9281 | 0,9915 | 1,0 |
| Değerlendirme | JSON | 0,9296 | 0,9917 | 1,0 |

Hâlâ birleşen: istisnası olmayan mesajlardaki durum kodları (`HTTP 404 for order 5` ile `HTTP 500 for order 5`). Bunu
ayıran deneysel ayar (`semantic_codes`) işlemci süresini %14 artırdı (yerel, 250 MB) ve değerlendirme setinde
yeni bir hatayı ayırmadı; bu yüzden kapalı kaldı.

## 4. Ani artışlar

Günlük yapay loglar, her dilim uzunluğu için 2.280 log.

| Dilim | Güçlü denenlerin yanlışı: ilk | PR 31 | PR 48 | Bulunan olay: ilk | PR 31 | PR 48 |
|---|---:|---:|---:|---:|---:|---:|
| 1 dk | %40 | %8–10 | **%2,6** | %78 | %75–76 | %75 |
| 5 dk | %51 | %12–13 | **%2,9** | %91 | %90–91 | %88 |
| 10 dk | %44 | %9–10 | **%2,3** | %89 | %87–88 | %84 |

PR 31 sütunundaki aralık iki ayrı ölçümdür; ikincisi PR 48 ile aynı loglardadır. PR 48, kendi başına dalgalanan bir
kalıpta artışı kalıbın kendi tepeleriyle [karşılaştırır](karsilastirma-ve-ani-artis.md#güçlü-ve-zayıf-artışlar). Bedeli:
böyle bir kalıptaki gerçek olayların güçlü denenleri %95'ten %68'e indi (5 dakikalık dilim). Bilerek zor seçilmiş
dört dalga türünde yanlış %58–65'ten %15–20'ye, bulunan olay %66–87'den %49–54'e indi.

Zayıf yanlar: çok dalgalanan kalıplardaki olaylar, saatlerce süren olay (yaklaşık %30 bulunur), iki saatte yavaşça
yükselen olay (%4). Zayıf denen artışlar listede kalır.

## 5. Kök neden

Programda yok. [Araştırma](https://github.com/Veysel440/veylog/pull/34): zaman yakınlığından kurulan bağların
yalnızca %19–21'i doğruydu, bu yüzden neden olarak gösterilmeyecek.
