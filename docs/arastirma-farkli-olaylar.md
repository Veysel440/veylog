# Araştırma: bir kelimeyle ayrılan olaylar

1 Ocak 2027. `Payment approved for order 1042` ile `Payment declined for order 1044` raporda tek satırdır. Bunu düzeltecek iki kural
yazıldı ve ölçüldü; **ikisi de programa alınmadı**. Bu belge nedenini anlatır. Programda hiçbir şey değişmedi.

**İçindekiler:** [Karar](#karar) · [Sorun](#sorun) · [Nasıl ölçüldü](#nasıl-ölçüldü) · [1. Kelimeye bakmak](#1-kelimeye-bakmak) ·
[2. Seviyeye bakmak](#2-seviyeye-bakmak) · [Bugünkü doğruluk](#bugünkü-doğruluk) · [Yinelemek için](#yinelemek-için) ·
[Kaynaklar](#kaynaklar)

## Karar

| Kural | Karar | Neden |
|---|---|---|
| 1. `approved` ve `declined` gibi sıradan kelimeler satırı böler | **Alınmadı** | Hiç görmediği mesajlarda birleşen olay 364 → 258, ama bölünen olay 456 → 567. Doğru satırdaki kayıtların payı 6 kümenin 4'ünde düştü |
| 2. Kelimelerin biri hep INFO, öteki hep ERROR yazılmışsa satır bölünür | **Alınmadı** | Zararı yok, ama yararı da çok az: gerçek koddaki seviyelerle birleşen olay 774 → 750 (−%3) |

Bugünkü davranış sürüyor: satır bölünmez, birleşen kelimeler sayılarıyla `değerler` satırında yazar.

## Sorun

```text
[2026-10-24 10:00:00] production.INFO: Payment approved for order 1042
[2026-10-24 10:01:00] production.INFO: Payment approved for order 1043
[2026-10-24 10:02:00] production.ERROR: Payment declined for order 1044
[2026-10-24 10:03:00] production.INFO: Payment approved for order 1045
```

Drain, kelimelerinin yaklaşık %70'i ortak olan mesajları birleştirir. Burada beş kelimenin dördü ortaktır:

```text
     4  ERROR      10:00:00  10:03:00  Payment <*> for order <SAYI>
                                       örnek: Payment approved for order 1042
                                       değerler: approved ×3, declined ×1
```

Satır "4 kayıt, ERROR" der; hata bir tanedir. Okuma sırasında yapılabilecek bir şey yoktur: bir yerde ad mı yoksa ne olduğunu
söyleyen kelime mi durduğu, ancak oradaki bütün kelimeler görülünce anlaşılabilir. İki kural da bu yüzden rapor hazırlanırken,
yalnızca `<*>` bulunan satırlara bakar.

**[İspat] Metne bakarak her zaman doğru karar verilemez.** İki program düşünün. Biri `"Order " + durum + " saved"` satırıyla iki
değer yazar; öteki iki ayrı satırla `Order paid saved` ve `Order new saved` yazar. Logları harfi harfine aynı olabilir, ama ilkinde bir,
ikincisinde iki olay vardır. Yalnızca loga bakan her yöntem ikisine aynı yanıtı verir, yani birinde yanılır. ∎

Etiketler [matematik raporundakilerle](ALGORITMA-MATEMATIK-RAPORU.md#kanıt-türleri) aynıdır.

## Nasıl ölçüldü

Gerçek bir logda hangi iki kaydın aynı olay olduğu yazmaz. Açık kaynak kodunda ise bellidir: iki kaydı aynı mesaj yazdıysa aynı
olaydır. Mesajlar kaynak kodundan çıkarıldı, boşluklarına uydurma değerler kondu, sırası karıştırıldı. Gerçek log kullanılmadı.

| Kaynak | İstisna mesajı | Seviyesi kodda yazan satır |
|---|---:|---:|
| npm 11.21.3 | 1.039 | 252 |
| Composer 2.11.4 | 573 | 303 |
| Laravel 13.49 ve log yazan 8 paket | 1.694 | 210 |
| 152 Rust paketi | — | 717 |

- **GA:** kaydı, satırı tam olarak bir olaya karşılık gelenlerin payı. **FGA:** aynısı satır ve olay sayısıyla (F1).
- **Birleşen:** başka bir olayla aynı satırda kalan olay. **Bölünen:** birden çok satıra dağılan olay.
- Kurallar **ayar** kümelerinde seçildi, sonra dondurulup hiç bakılmamış kümelerde **bir kez** ölçüldü. Kabul ölçütleri sonuç görülmeden
  yazıldı.

## 1. Kelimeye bakmak

**Kural.** `<*>` yerindeki kelimelerin hepsi sıradan kelimeyse (2.767 kelimelik kapalı liste), en çok üç farklı kelimeyse, çevresi orada bir
değer olduğunu söylemiyorsa (`Queue: default`, `cancelled by support`, tırnak, ayraç) ve kelimeler yineleniyorsa satır bölünür. Yinelenme
[Good'un](#kaynaklar) kestirimiyle sınanır: yalnızca bir kez görülmüş kelimelerin payı, yeni bir kelimenin gelme olasılığıdır.

**[Ölçüm]** Ayarda iyiydi: beş kümede birleşen olay 553 → 202, bölünen 210 → 264. Hiç görmediği mesajlarda değildi:

| Küme | GA: bugün → kural | FGA | Birleşen | Bölünen |
|---|---|---|---|---|
| Composer, 6 log × 200 olay | 0,847 → 0,839 | 0,833 → 0,823 | 87 → 53 | 72 → 92 |
| Composer, 30 × 60 | 0,897 → 0,884 | 0,847 → 0,833 | 50 → 28 | 100 → 129 |
| Composer, 20 × 100, tırnaksız değerler | 0,884 → 0,869 | 0,810 → 0,791 | 73 → 55 | 147 → 179 |
| npm, 6 × 200 | 0,899 → 0,907 | 0,888 → 0,886 | 63 → 52 | 33 → 39 |
| npm, 30 × 60 | 0,942 → 0,945 | 0,933 → 0,933 | 29 → 18 | 38 → 43 |
| npm, 20 × 100, tırnaksız değerler | 0,932 → 0,920 | 0,887 → 0,875 | 62 → 52 | 66 → 85 |

**Neden?** Değerler de sıradan kelimedir: tablo adı `orders`, kuyruk adı `default`, disk adı `public`. Bir logda böyle iki üç ad geçerse her
biri ayrı satır olur. Liste ayar mesajlarına bakılarak genişletilmişti; ayar sonucu bu yüzden iyimserdi. Listesiz biçimi (yazılışı kelimeye
benzeyen her şey) daha çok böldü: birleşen 197, bölünen 611.

## 2. Seviyeye bakmak

Bir log satırının seviyesi kaynak kodunda yazar. `approved` hep INFO, `declined` hep ERROR görüldüyse ikisini ayrı satırlar yazmıştır. Bu
kural kelime listesi istemez; kanıtı logun kendisidir.

**Kural.** Bir küme, `<*>` yerlerinden birinde şunlar doğruysa seviyelerine bölünür: her kelime tek bir seviyede görülmüştür, seviyeler en az
ikidir, en çok 8 farklı kelime vardır ve yalnızca bir seviyenin birden çok kelimesi vardır.

**[İspat]** Bütün kayıtları aynı seviyede olan bir olay hiç bölünmez: kaydın satırı, kümesi ile seviyesinden belirlenir. ∎
**[İspat]** Bir kümenin satırlarının kalıpları ayrıdır: o yerde en çok bir satırda `<*>` kalır, ötekilerde tek bir kelime yazar ve her
kelimenin tek bir seviyesi vardır. ∎
**[İspat]** Kümeler verilince sonuç kayıtların sırasına bağlı değildir: yalnızca hangi kelimenin hangi seviyelerde görüldüğüne bakılır. ∎

Birden çok seviyede yazılan bir olay yanlış bölünebilir. Kayıtların seviyeleri birbirinden bağımsız ve payları *q₁*, *q₂*, … ise, *n₁*, *n₂*, …
kayıtlı değerlerinin her birinin tek seviyede görülmesi ama hepsinin aynı seviyede olmaması gerekir: **[İstatistik]** olasılık
∏ₖ Σₛ *q*ₛ^*nₖ* − Σₛ *q*ₛ^(Σₖ *nₖ*). Seviyeler 2/3 ve 1/3 ise birer kayıtlı iki değerde %44, beşer kayıtlı iki değerde %0,1.

### Rastgele seviyelerle

**[Ölçüm]** İlk denemede olaylara seviyeleri rastgele verildi (INFO %40, ERROR %35, WARNING %20, CRITICAL %5). Yeni tohumlarla üretilen, kuralın
hiç görmediği altı kümede:

| Küme | GA: bugün → kural | FGA | Birleşen | Bölünen |
|---|---|---|---|---|
| Composer, 6 log × 200 olay | 0,854 → 0,911 | 0,841 → 0,878 | 80 → 16 | 57 → 57 |
| Composer, 30 × 60 | 0,906 → 0,927 | 0,894 → 0,908 | 47 → 8 | 74 → 74 |
| Composer, 20 × 100, tırnaksız değerler | 0,915 → 0,928 | 0,874 → 0,888 | 48 → 10 | 100 → 100 |
| npm, 6 × 200 | 0,926 → 0,944 | 0,891 → 0,912 | 61 → 26 | 36 → 36 |
| npm, 30 × 60 | 0,938 → 0,954 | 0,923 → 0,933 | 42 → 18 | 47 → 47 |
| npm, 20 × 100, tırnaksız değerler | 0,926 → 0,949 | 0,880 → 0,894 | 67 → 23 | 67 → 67 |

Olayların onda biri iki seviyede yazıldığında da altı kümenin altısında iyiydi: birleşen 126, bölünen 402 (bugün 345 ve 381). Elle etiketli
sette GA 0,478 → 0,709 oldu.

### Gerçek seviyelerle

Bu sonuç bir varsayıma dayanıyordu. Seviyeler rastgele verilince birleşen iki olayın seviyesi %67,5 olasılıkla farklıdır. Gerçek kodda da öyle
mi? Bunu sınamak için seviye kaynak kodundan alındı: istisna ERROR, log satırı kendi seviyesinde. Ölçüt, npm dışındaki sonuçlar görülmeden
yazıldı: kural, birleşen olayları toplamda en az onda bir azaltmalı.

**[Ölçüm]** Kaynak başına üç ya da dört küme, toplam 15.000 olay:

| Kaynak | Birleşen: bugün → kural | Bölünen | FGA'daki değişim |
|---|---|---|---|
| npm | 155 → 155 | 202 → 202 | 0 |
| Composer | 106 → 102 | 243 → 243 | −0,0015 ile 0 arası |
| Laravel | 195 → 175 | 127 → 127 | 0 ile +0,012 arası |
| Rust | 318 → 318 | 369 → 369 | 0 |
| **Toplam** | **774 → 750 (−%3)** | 941 → 941 | |

Birbirine benzeyen mesajlar kodda da çoğunlukla aynı seviyede yazılıyor: `Queue pausing is currently disabled` ile `Queue restarting is
currently disabled` ikisi de ERROR, `Failed to enter maintenance mode` ile `Failed to disable maintenance mode` da. Seviyeleri ayrı olan
çiftler var (başarı ve hata mesajları), ama azlar.

Kural zararsızdı; yine de alınmadı. %3 için rapora yeni bir davranış eklenirdi: aynı olayın satırı bir gün bölünür, ertesi gün
(kelimelerden biri başka bir seviyede görülünce) yeniden birleşirdi.

**Ders.** İlk ölçümün yüksek kazancı kuraldan değil, rastgele seviye varsayımından geliyordu. Kural o ölçümle eklenseydi belge yanlış bir
başarıyı anlatırdı.

## Bugünkü doğruluk

**[Ölçüm]** Aynı kümeler programın bugünkü doğruluğunu da gösterir. Mesajların yazarları veylog'u bilmiyor; bu yüzden elle hazırlanmış setlerden
daha zordurlar.

| Küme | GA | FGA | Aynı satırdakiler aynı olay | Aynı olay aynı satırda |
|---|---:|---:|---:|---:|
| npm, istisna ve log, 6 log × 200 olay | 0,937 | 0,925 | 0,986 | 0,989 |
| Laravel, istisna ve log, 5 × 200 | 0,905 | 0,869 | 0,992 | 0,957 |
| Composer, istisna ve log, 5 × 200 | 0,860 | 0,847 | 0,985 | 0,938 |
| npm, yalnızca log, 30 × 60 | 0,917 | 0,874 | 0,980 | 0,971 |
| Laravel, yalnızca log, 20 × 60 | 0,889 | 0,866 | 0,984 | 0,953 |
| Composer, yalnızca log, 20 × 60 | 0,823 | 0,768 | 0,996 | 0,888 |
| Rust, yalnızca log, 20 × 60 | 0,779 | 0,602 | 0,989 | 0,866 |

Son iki sütun kayıt çiftleriyledir (kesinlik ve duyarlılık). On beş bin olayın 941'i bölünmüş, 774'ü başka bir olayla birleşmiştir.
Uydurulan değerler gerçeğine benzemeyebilir; bu sayılar gerçek bir uygulamanın logunda çıkacak oran değildir.

**Bölünmenin iki nedeni var.** Rust dışındaki on kümede nedeni sayılan 566 bölünmenin:

- 291'inde değerin kelime sayısı değişiyor: `… from remote: Broken pipe` ve `… from remote: The server returned an empty response`;
- 212'sinde mesajın ilk kelimesi bir değer: `price not found in path` ve `timeout not found in path`;
- 63'ünde ikisi de değil.

Drain mesajları önce uzunluklarına ve ilk kelimelerine göre ayırır, bu iki durumda hiç karşılaştırmaz. Hepsi yanlış da sayılmaz: farklı bir
neden (`Broken pipe`) yazan kaydın ayrı satırda durması işe yarayabilir. Birleşmeyi azaltmaktan önce buna bakmak daha çok kazandırabilir;
denenmedi.

## Yinelemek için

Araçlar [scripts/arastirma/farkli-olaylar](../scripts/arastirma/farkli-olaylar) klasöründedir; kaynak dosyalarını yalnızca okurlar. Mesaj
listeleri başka projelerin metinleri olduğu için depoda yoktur.

```sh
php scripts/arastirma/farkli-olaylar/php-mesajlari.php vendor laravel/framework,symfony/mailer > laravel.json
node scripts/arastirma/farkli-olaylar/js-mesajlari.mjs /yol/node_modules/npm > npm.json
node scripts/arastirma/farkli-olaylar/rust-mesajlari.mjs ~/.cargo/registry/src > rust.json
node scripts/arastirma/farkli-olaylar/log-uret.mjs npm.json kumeler/npm-log-60 30 60 20270142 --seviye=kaynak --tur=log
VEYLOG_OLAY_DIR=kumeler cargo test --release --bin veylog kaynaktan -- --ignored --nocapture
```

Son komut bugünkü programı ölçer; denenen iki kuralın kodu depoda yoktur. Tohumlar: 1. tablo 20270101–03 (Composer) ve 20270111–13 (npm),
2. tablo 20270121–23 ve 20270131–33 (seviyeler `seviye-ver.mjs`, tohum 2), gerçek seviyeler 20270141–44 (npm) ve 20270151–59. İlk iki tabloda
npm'in `log.silly` satırları yoktu, Composer'dan yalnızca istisnalar vardı.

## Kaynaklar

- Kelimelerine göre yineleyerek bölme: [IPLoM, KDD 2009](https://web.cs.dal.ca/~zincir/bildiri/kdd09-ane.pdf)
- Kelimenin türüne bakmak: [PosParser, IEEE Transactions on Big Data 2024](https://doi.org/10.1109/tbdata.2024.3453756)
- Anlamı ters kelimeler: [LogAnomaly, IJCAI 2019](https://www.ijcai.org/Proceedings/2019/658)
- Kaynak kodundan log kalıbı çıkarmak: Xu ve ark., *Detecting Large-Scale System Problems by Mining Console Logs*, SOSP 2009
- Ölçüler: [Khan ve ark., ICSE 2022](https://orbilu.uni.lu/bitstream/10993/50072/1/icse2022.pdf),
  [Loghub-2.0](https://arxiv.org/pdf/2308.10828)
- Görülmemiş kelimenin olasılığı: [Good, 1953](https://gwern.net/doc/statistics/order/capture/1953-good.pdf)

İki kural da bilinen fikirlerin veylog'a uyarlanmasıdır. Seviyeyi kanıt olarak kullanan yayımlanmış bir yöntem aranmadı.
