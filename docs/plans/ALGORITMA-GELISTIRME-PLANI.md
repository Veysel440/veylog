# Algoritma geliştirme planı

28 Aralık 2026'da başladı. Bu dosya programın durumunu tutar; yeni bir oturum buradan sürer. 1 Ocak 2027'de PR 94'e
kadar hepsi `main`'dedir; açık olanlar [aşağıda](#gerçekçi-loglarla-doğruluk-ve-yeni-algoritmalar) yazar.

## Değişmeyen kurallar

- main'de geliştirme yok, force push yok. Birleştirme, etiket ve sürüm yalnızca kullanıcının onayıyla.
- 1 GB ve üstü veri, 5 dakikadan uzun test yalnızca GitHub Actions'ta
  ([nasıl](../CLOUD-TEST-MIMARISI.md)); aynı anda en çok iki koşu, sorun başına en çok iki düzeltme.
- Yeni çalışma zamanı bağımlılığı, dış servis ve gerçek log yok.
- Olağan logda %2'den fazla yavaşlama incelenir, %5'ten fazlası açıkça bildirilir.
- Kanıt olmadan deneysel özellik varsayılan yapılmaz.

## Durum

| Aşama | Konu | PR | Sonuç |
|---|---|---|---|
| 0 | Durum denetimi | — | Bitti |
| 1 | Kayıt sayısından bağımsız bellek | 29 | Bitti; 100 GB'ta 1.372 → 80 MB: [bellek analizi](../BELLEK-ANALIZI.md) |
| 2 | Nadir hataları saklamak | 30 | Bitti; INFO selinde 10.000 kritik hatanın 1.003'ü yerine 9.998'i: [karşılaştırma](../ALGORITMA-KARSILASTIRMA.md) |
| 3 | Tek bir kritik hata | 32 | Bitti; kalan durumlar [aşağıda](#çözülmeyen-durumlar) |
| 4 | Hız | 24, 35 | 17 Aralık'tan kalan +%5,2'nin en büyük kalemi gizli veri taraması. Denenen hızlandırma ~%0,7, eklenmedi: [neden](../BENCHMARK-RAPORU.md#kalan-yavaşlamanın-nedeni) |
| 5 | Ani artış | 31, 48 | Bitti; güçlü etiketin yanlışı %40–51'den önce %9–13'e, sonra %2,3–2,9'a indi (yapay loglar; hedef %5). Çok dalgalı kalıplarda gerçek olayların bir kısmı zayıf denir |
| 6 | Kök neden | 34 | Araştırma bitti, programda yok: [araştırma](KOK-NEDEN-ARASTIRMASI.md) |
| 7 | Anlamsal kodlar | 33 | İstisnanın HTTP durumu ayrılıyor. Mesajdaki kodlar kapalı: işlemci süresi +%14 (250 MB, yerel), kazancı kanıtlanmadı |
| 8 | Laravel doğruluk laboratuvarı | 33 | Bitti: 23 aile, 85 hata, ayar ve değerlendirme seti ayrı: [doğruluk](../DOGRULUK-RAPORU.md) |
| 9 | Ölçüm matrisi, 100 MB – 100 GB | 28, 35 | Bitti; [100 GB'ta süre](#100-gbta-süre) düzeltildi |
| 10 | Kararlılık | 35 | Bitti; 30 ve 120 dakika temiz: [kararlılık](../KARARLILIK-RAPORU.md) |
| 11 | Birden çok çekirdek | 49 | 4 çekirdekte süre %45–62 kısalır, 100 GB 390 sn; raporlar aynı: [ölçümler](../BENCHMARK-RAPORU.md#birden-çok-çekirdek) |
| 12 | Algoritmaların matematiği | 50–60 | İspatlar, sınırlar ve ölçümler: [rapor](../ALGORITMA-MATEMATIK-RAPORU.md) |
| 13 | Daha çok log türü | 66–68, 71, 75–80 | Bitti: syslog, systemd'nin günlüğü, Heroku, AWS, Docker Swarm, nginx, PHP-FPM, `queue:work`, `schedule:run` |
| 14 | Gizli veri, hafıza ve sayılar | 62, 69, 70, 72–74 | Bitti |
| 15 | Hatanın metni, dosyası ve kullanıcıları; bilinen hatalar | 64, 81–83 | Bitti |
| 16 | Gerçekçi loglarla doğruluk ve yeni algoritmalar | 84– | [Aşağıda](#gerçekçi-loglarla-doğruluk-ve-yeni-algoritmalar) |

Aşama 12'nin parçaları:

| PR | Konu | Sonuç |
|---|---|---|
| 50 | Selden nadir hata seçimi | %5 uçurumu kalktı; seçimin bulduğu nadir hata %18–24'ten %67–70'e |
| 51, 52 | Gizli veri taraması, güvenli rapor | Karesel süre ve bir çökme düzeltildi |
| 53 | `--hafiza` | Ekilen 84 yeni hatadan bulunan 56 → 82 |
| 54 | Kalıp birleştirme | Doğrusal zaman; uzun mesajlarda 14 kata kadar |
| 55 | Satırların paylaşılması | Yeri aşan 52.000 hatanın 499'u yerine 49.003'ü |
| 56 | `--karsilastir` | Trafik ve küme etkisi ayrılıyor; değişmeyen logda yanlış satır 0 |
| 57 | [Kani](../KANI-DOGRULAMA.md) | 18 sınırlı kanıt |
| 58 | Süren artışlar | Saatlerce süren olayların %21–41'i yerine %81–89'u |
| 60 | Bellek sınırı | Bilinen mesajlar da sınıra uyuyor |
| 61 | İç içe zamanlarda kayıt sütunları | 6,4 milyon kayıtlık denemede 6.400.000 yerine 43.281 öğe |

Birleştirmeden önce iki bağımsız kod incelemesi altı hata buldu (uzun mesajlarda süre, artış etiketi, sayının bir
eksilmesi, ayrılan mesajların belleği, sınırdan sonra yanlış satır, hafıza başlığının sayısı). Her biri önce düşen
bir testle düzeltildi.

## Gerçekçi loglarla doğruluk ve yeni algoritmalar

31 Aralık'ta başladı: gerçek Laravel'in yazdığı kurgusal loglar, sekiz algoritma adayı ve bulut testleri. Sayılar yapay
loglardandır.

| Konu | PR | Sonuç |
|---|---|---|
| Ham log kaynakları | — | Altı kaynağın dosyaları, boyutları, lisansları ve sağlama değerleri denetlendi. Hiçbiri indirilmedi: kullanıcının onayını bekliyor |
| Gerçek Laravel laboratuvarı | 84, 97, 99 | Bilinen cevaplı setler SQLite, MySQL ve PostgreSQL üstünde: [sonuçlar](../../scripts/bulut/laravel/README.md). 97 (düzenli hatalar ve sürüm geçişi) ve 99 (ani artışlar) açık |
| Laboratuvarın bulduğu gruplama kusurları | 86 | Dört kusurdan üçü düzeldi; değişen bir adla başlayan mesajlar ad başına bir satırda kaldı |
| Belli saatlerde tekrarlayan hatalar | 87 | `--duzenli`: 22 tür düzenli işin ortalama %95'i bulundu, 6.800 düzensiz satırın birine düzenli dendi |
| Bir kelimeyle ayrılan olaylar | 88 | İki kural denendi, ikisi de alınmadı: [araştırma](../arastirma-farkli-olaylar.md) |
| Dağıtım ve sürüm farkı | 85, 90, 91 | Her değişikliğin kanıtı güçlü ya da zayıf; `--karsilastir surum` geçişi logdan bulur |
| Önem puanı | 85 | Yapılmadı: "önemli"nin yedi tanımında kazanan yöntem değişiyor: [araştırma](../arastirma-surum-onem-kalite.md) |
| Olay zinciri ve kök neden | 94 | Yapılmadı: neden logdan çıkarılamaz, zaman yakınlığından kurulan bağların beşte biri yanlış: [araştırma](../arastirma-zincir-yasam.md) |
| Log kalitesi ve kapsam | 85, 89 | `--kalite`: logda neyin yazmadığı ve daha kaç hatanın görülmediği |
| Hatanın yaşam döngüsü | 92, 94 | "Düzeltildi" denen hatanın susması ne kadar şey söylüyor; her satıra bir durum adı yapılmadı |
| Tanınmayan log biçimi | 93 | Denenmiş bir `--desen` önerilir; kurallar bittikten sonra hazırlanan, desenle anlatılabilen 170 logun 126'sında doğru |
| Hatası kaybolan loglar | 95, 100, 98 | Açık: PostgreSQL ve MariaDB; syslog içindeki servisler; Windows'ta yeni Monolog |

PR 84–94'ün hızı, öncesine göre, bulutta: 500 MB'ta sekiz dizilişin ortancası işlemci −%1,2, talimat +%0,1
(`yerlesim-202701011906-ea4a92`); 100 GB iki tekrarda 429 → 433 sn, tepe bellek 110 MB (`hacim-100-202701011820-831664`).
PR 84–91'in deneme birleşiminde, üçer tekrar: 1 GB diskten 3,41 → 3,56 sn (`hacim-kucuk-202701011227-30abc4`), 10 GB akıştan
38,8 → 39,1 sn (`hacim-10-202701011239-053de0`).

Açık PR'ların (95, 97–100) deneme birleşimi `main`'e göre, 500 MB: Laravel logu −%0,8, aynı hatanın seli −%0,2, syslog +%1,2
(`hiz-202701020850-ddc3ac`). Gerçek MariaDB, PostgreSQL, Redis, nginx ve Docker ile 24 denetimin 24'ü geçti (`gercek-202701012104-69be9f`).

Sıradaki işler, kullanıcının 1 Ocak'ta onayladığı sırayla; her biri ayrı PR olacak: `.env` dosyasındaki değerleri gizlemek ve
güvenli raporu hatırlatmak; kendi satırı olmayan kritik hataları söylemek; önceki istisna (K1) ve "Ne biliniyor" bölümü; o hataların
tam listesi; gizli değerleri logdan öğrenmek.

## 100 GB'ta süre

PR 29'dan sonraki sürüm 100 GB'ta üç koşuda da daha yavaş çıktı: +%1,9 (yalnız PR 29), +%4,1 ve +%9,7 (hepsi birlikte). 10 GB'ta
sekiz dizilişin ortancası +%0,7, 500 MB'ta +%0,5.

- Tek tekrarlı koşularda önceki sürüm hep önce çalıştı. Sırası ters koşuda da yeni sürüm yavaştı: süre +%2,5, işlemci
  +%3,5 (`hacim-100-202612282004-8dfe39`). Yavaşlama ölçümden değil, programdandı.
- Kayıt sütunları tek başına, yerelde, 300 milyon kayıtla ölçüldü: özetleme yazarken kayıt başına ~11 ns pahalı,
  sonda okurken ~11 ns ucuz. 100 GB'ta en çok ~10 sn eder; görülen fark 19–61 sn.
- Düzeltme: kayıtlar önce yazılıp dolan parça sonra özetlenmek yerine, geldikleri anda özete eklenir. Rapor değişmez
  (196 çıktının 196'sı aynı). İki tekrarda, iki sırada da ölçüldü: süre −%0,8, işlemci −%0,3, bellek 1.372 → 80 MB
  (`hacim-100-202612290738-b3588d`).
- Nedenin ne kadarının bu olduğu ayrıca ölçülmedi; bilinen, düzeltmeden sonra farkın kalmadığıdır.

## Çözülmeyen durumlar

| Durum | Neden |
|---|---|
| Bir kelimeyle ayrılan olaylar (`approved` / `declined`) tek satırda | Kelimeye bakan kural değerleri de böldü, seviyeye bakan kural gerçek kodda yalnızca %3 azalttı: [araştırma](../arastirma-farkli-olaylar.md) |
| On kelimenin yalnızca sonuncusu farklı (`… zamanında yanıtlanmadı` / `reddedildi`) | Benzerlik eşiği (0,7) aşılır; eşiği yükseltmek olağan logları böler |
| Benzersiz kelimeli büyük bir ERROR selinde bir kez görülen ERROR | Metinde ayıran bilgi yok |
| Çok satırlı yığın izleri ve bellek sınırı dolmuş selde 10.000 nadir hata | Mesajlara bütçede yer kalmıyor (1.003 ve 2.203'ü korunuyor) |
| `--safe` raporda gizlenen durum kodları okurken bellek harcar | Yalnızca sınıra ulaşan logda `<OTHER>` sayısını etkileyebilir |

30 Aralık'taki kod incelemesinin doğrulanan dört bulgusu ve onları düzelten PR'lar (hepsi `main`'de):

| Bulgu | Örnek | Düzelten |
|---|---|---|
| Seviyesiz tek bir `[zaman] metin` satırı dosyayı Laravel logu yapıyordu | Bir Java logunun ortasındaysa ondan sonraki kayıtlar sayılmıyor, uyarı da çıkmıyordu. Başındaysa hiçbir kayıt okunmuyordu; başlangıç metniyle başlayan `docker logs -t` çıktısı da böyleydi | [PR 63](https://github.com/Veysel440/veylog/pull/63) |
| Olağan raporda gizlenmeyen gizli veri biçimleri | `pass=`, `DB_PASS=`, `PHPSESSID=`, `_csrf=`, `password[]=`, `--password X`, `password%3D`, `Authorization: Token`, OAuth `code=`. `--guvenli` rapor hepsini zaten gizliyordu; [hâlâ açık kalanlar](../sinirlamalar.md) | [PR 62](https://github.com/Veysel440/veylog/pull/62) |
| Zamanları iç içe geçen bir logda kayıt sütunları büyüyordu | `--karsilastir` ya da `--ani-artis` ile, iki sunucu aynı dosyaya farklı saatlerle yazıyorsa: [ayrıntı](../ALGORITMA-MATEMATIK-RAPORU.md#bulunan-kusurlar) | [PR 61](https://github.com/Veysel440/veylog/pull/61) |
| Bağlamda verilen istisnanın kendi metni raporda yazmıyordu | `Log::error('Sipariş tamamlanamadı', ['exception' => $e])`: "Kart limiti yetersiz" hiçbir çıktı biçiminde görünmüyordu | [PR 64](https://github.com/Veysel440/veylog/pull/64) |

## Bekleyen kararlar

| Karar | Öneri |
|---|---|
| 0.4.0 sürümü | Aşağıda |
| Gerçek ham logların indirilmesi | Altı dosya, 34,5 MB: bir e-ticaret sitesinin anonim erişim logu (Zenodo 18895701) ile Loghub'ın Apache, Linux, ZooKeeper, Mac ve Hadoop logları (Zenodo 8196385). Yalnızca yerelde ölçülür, sonra silinir |
| İki ayrı zamanlanmış komutun hatası tek satırda | `Scheduled command ['…' 'artisan' stok:esitle] failed …` ile `… sepet:temizle …` birleşiyor, `--duzenli` ikincisinin düzenini göremiyor |

## Sürüme hazırlık

| Koşul | Durum |
|---|---|
| Testler | 1.547 test geçti; Clippy ve biçim temiz (1 Ocak) |
| CI | Linux, macOS, Windows, biçim ve en düşük Rust sürümü `main`'de geçti (1 Ocak) |
| Doğruluk | 61 senaryoda gerileme yok |
| Bellek ve kararlılık | 100 GB'ta 107–110 MB (tek çekirdekte 80); iki saatlik izleme temiz |
| Hız | 4 çekirdekte 10 ve 100 GB yarı sürede: [ölçümler](../ALGORITMA-MATEMATIK-RAPORU.md#1-10-ve-100-gb) |
| Belgeler | README, kullanım belgeleri ve raporlar güncel |
| Sürüm numarası | `Cargo.toml` 0.4.0; yayımlanan son sürüm 0.3.0 |

Sürüm çıkarılırsa önce CHANGELOG'daki `[Unreleased]` ile hiç yayımlanmamış `[0.4.0]` tek başlıkta birleştirilmelidir.
Etiket ve yayın kullanıcının kararıdır.
