# Kani ile sınırlı doğrulama

Bir test, seçilen birkaç girdiyi dener. [Kani](https://github.com/model-checking/kani) ise bir fonksiyonu,
verilen sınırlar içindeki **bütün** girdiler için denetler: programı bir mantık formülüne çevirir ve kuralı
bozan bir girdi arar. Taşma, sınır dışı erişim ve `panic` da aranır.

**Bu, programın tam ispatı değildir.** Yalnızca aşağıdaki fonksiyonları, yalnızca yazılan sınırlar içinde
kapsar; Kani'nin ve çözücüsünün doğru çalıştığını varsayar. Sınırların dışını testler dener.

## Neler doğrulandı?

19 kanıt, Kani 0.69.0. Hiçbiri programda bir hata bulmadı.

| Kural | Sınır |
|---|---|
| **`src/columns.rs`** | |
| `Summary::merge` değişmeli ve birleşmeli, kayıt sayısını korur | Aynı alt grubun her özeti; her sayı `usize::MAX / 3`e kadar (toplam taşmasın) |
| `add_later`, tek kayıtlık özetle `merge`in aynısıdır | Yeni kaydın numarası öncekilerden büyük, en erken zaman en geçten büyük değil: program da böyle çağırır |
| Zigzag gidiş dönüşü, iki yönde | Yok: bütün 64 bitlik sayılar |
| LEB128 gidiş dönüşü; bayt sayısı gerekenin en azı (1–10) | Yok: bütün 64 bitlik sayılar |
| Bir kaydın yazılıp okunması; en çok 15 bayt | Her iki zaman (aynı saniye de), ama yalnızca 3 ve `u32::MAX` numaralı alt gruplar: en kısa ve en uzun yazılış |
| `burst_slice`, logu en çok 96 tam dilime bölen en kısa 900 · 2ᵏ | ± 10.000 yıl |
| `Borders::of` iki zamanda ancak bütün parçalar eşitse eşit | Zamanlar 1970'in başından 1,5 gün öncesiyle sonrası arasında. Dilimler sabit: ani artış 5 ve 7 dakika, karşılaştırma 15 dakika. Karşılaştırma noktası: günün her saati, tek bir an ya da yarım saatlik bir sürüm geçişi |
| **`src/butce.rs`** | |
| `sigar` denen pay harcanınca sınır + yedek aşılmaz, yedeğin daha önemli seviyelere ayrılan kısmına dokunulmaz | Her harcama; sınır `usize::MAX / 2`ye kadar |
| Bütçe aşılmışsa hiçbir pay sığmaz | Aynı |
| Bir seviyeye sığan pay daha önemlisine de sığar | Yok |
| `ayrilan_payi` = 800 + 4 · boy + 10 · kelime | 1.024 bayta kadar mesaj |
| **`src/depo.rs`** | |
| `Grup::istek` bir mesajla en çok bir değişir; sınıra kadar hepsi, iki katında hiçbiri | 150.000 mesaja, kullanılan en büyük sınıra (50.000) kadar |
| `karsilastirilabilen` tam en büyük değerdir | `acik` 255'e, `cift` 65.535'e kadar |

Bütçe kanıtı tek adımlıktır ama herhangi bir harcamadan başlar: önce kaç kayıt geldiği önemli değildir. Kural
`sigar` denen paydan fazlası harcanmadıkça geçerlidir. `Depo` istisna köklerinde birkaç yerde sorduğundan çok
harcar; o zaman sınırı yalnızca o tek harcama kadar aşabilir (`src/butce.rs`'nin başında yazılıdır).

## Neler doğrulanamadı?

- **`Borders::of`, uzak zamanlar.** 1901–2038 arası denendi, çözücü beş dakikada bitiremedi: 64 bitlik bölme
  ona ağır gelir. Öteki zamanları `the_sum_changes_at_every_border` testi rastgele dener.
- **Bir kaydın yazılıp okunması, her alt grup numarasıyla.** Üç denemenin ikisinde Kani hiçbir kuralı bozuk
  bulmadan ama sonuç da vermeden durdu (nedeni günlükte yazmıyor; bellek sınırı olabilir), biri dört dakikada
  bitmedi. Numaranın yazıldığı LEB128'in kendisi bütün sayılar için doğrulandı; `records_read_back_as_added`
  testi binlerce başka numarayı dener.
- **`karsilastirilabilen`, gerçek boylar** (`cift` 40 milyara kadar). Karekök ve çarpma yüzünden denenmedi: küçük
  sınırla bile iki dakika sürüyor. Testi 40 milyarı da dener.
- **Bütün sütunlar ve `yer_dagit`.** Uzunluğu değişen listeler ve sıralama Kani için ağırdır; bunları
  özellik testleri dener.
- **Kayan noktalı hesaplar** (`src/guven.rs`, `src/ani_artis.rs`) kapsam dışıdır.

## Nasıl çalıştırılır?

Kani Windows'ta çalışmaz; kanıtlar GitHub Actions'ta, `.github/workflows/kani.yml` ile koşar. CI'ın parçası
değildir. Dosya ana dala girdikten sonra elle başlatılır:

```
gh workflow run kani.yml --ref <dal>
```

`kani/` ile başlayan bir dala gönderilen kod değişikliği de başlatır. Linux'ta ve macOS'ta:

```
cargo install --locked kani-verifier --version 0.69.0
cargo kani setup
cargo kani
```

Kanıtlar, denetledikleri dosyanın sonundaki `#[cfg(kani)]` modülündedir; programa ve testlere girmez, yeni bir
bağımlılık getirmez.
