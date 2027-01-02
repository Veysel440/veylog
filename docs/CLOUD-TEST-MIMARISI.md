# Bulut test mimarisi

Ağır testler yerel bilgisayarda değil, uzak bir Linux makinesinde çalışır. Yerel Claude oturumu testi
başlatır, sonucu bekler, doğrular ve değerlendirir. Bu düzen yalnızca Veylog deposu içindir: betikler
deponun adresini denetler, başka bir depoda hiçbir şey yapmaz.

Ölçüm sonuçları [BENCHMARK-RAPORU.md](BENCHMARK-RAPORU.md) belgesindedir.

## Akış

```
yerel: bulut.mjs yeni ──► bulut-test/<RUN_ID> dalı ──► uzak makine: kos.py
                                                            │  iki sürümü derler, ölçer
yerel: bulut.mjs izle ◄── bulut-sonuclari dalı ◄────────────┘  yalnızca ölçümleri gönderir
   │  (bitince ana sohbeti uyandırır)
   └─► bulut.mjs degerlendir: doğrular, iki sürümü karşılaştırır, bir kez işler
```

| Dosya | Görevi |
|---|---|
| `scripts/bulut/bulut.mjs` | Yerel uç: görev kaydı, takip, doğrulama, karşılaştırma |
| `scripts/bulut/kos.py` | Uzak uç: derleme, ölçüm, sonuçları yayınlama. Linux dışında çalışmaz |
| `scripts/bulut/uretec.rs` | Sentetik log üreteci. Aynı tohum aynı baytları verir |
| `scripts/bulut/profiller.json` | Hangi profil neyi, hangi boyutta, kaç kez ölçer |
| `scripts/bulut/bulut.test.mjs` | Doğrulamanın testleri: `node --test scripts/bulut/bulut.test.mjs` |
| `.github/workflows/bulut-testi.yml` | Uzak makineyi `bulut-test/**` dalıyla başlatır |

## Nerede ne çalışır

| Yerel | Uzak |
|---|---|
| Geliştirme, inceleme, git | 1 GB ve üzeri veri |
| Birim, doğruluk ve CLI testleri | 10 GB ve 100 GB ölçümleri |
| Clippy, biçim, kısa derlemeler | Uzun stres ve bellek testleri |
| Bulut görevini başlatma, takip, değerlendirme | Laboratuvarın uzun `full` profili |

Uzak makineye erişilemezse ağır test yerelde çalıştırılmaz; test yapılamadı diye raporlanır.

## Kullanım

```
node scripts/bulut/bulut.mjs yeni <profil> <test-ref> <taban-ref>
node scripts/bulut/bulut.mjs izle <RUN_ID> --dakika 110
node scripts/bulut/bulut.mjs degerlendir <RUN_ID>
node scripts/bulut/bulut.mjs durum
```

Ölçülecek commit'ler önce GitHub'a gönderilmiş olmalıdır. `izle` arka plan komutu olarak başlatılır;
bitince Claude sohbeti kendiliğinden devam eder. Aynı anda en çok iki görev çalıştırılır, her görev ayrı
bir makinededir.

## Görev durumları

| Durum | Anlamı |
|---|---|
| `QUEUED` | Gönderildi, uzak makine henüz başlamadı |
| `RUNNING` | Uzak makine çalışıyor |
| `COMPLETED` | Ölçümler tamam. Kabul edilmesi için ayrıca doğrulanır |
| `FAILED` | Uzak iş hatayla ya da sonuç vermeden bitti |
| `CANCELLED` | İptal edildi |
| `TIMED_OUT` | Profilin süre sınırı doldu |
| `INCONCLUSIVE` | Sonuç gelmedi ya da doğrulanamadı: ne başarı ne başarısızlık |

Görev kaydı ana çalışma dizininin `.claude/bulut/gorevler.json` dosyasındadır ve repoya girmez.

## Sonuç nasıl alınır

`bulut-sonuclari` dalında her görevin kendi klasörü vardır: `results.json`, `environment.json`,
`summary.md` ve en son yazılan `status.json`. Son dosya ötekilerin SHA-256 özetlerini taşır; o yoksa ya da
`COMPLETED` demiyorsa sonuç yoktur. Ham log, log satırı ya da kalıp metni gönderilmez.

`izle` dalın ucunu 2,5 dakikada bir sorar (`git ls-remote`); uç değişmediyse hiçbir şey indirmez ve yapay
zekâ çağrısı yapmaz. Ağ hatasında aralığı en çok 15 dakikaya kadar büyütür, altı hatadan sonra durur. İş
sonuç yazmadan bittiyse bunu GitHub'ın iş kaydından anlar. Süresi dolunca kendiliğinden kapanır.

Yerel dal ve çalışma dizini değişmez: sonuçlar `git fetch` ve `git show` ile okunur, hiçbir şey
birleştirilmez.

## Bir sonuç ne zaman kabul edilir

Sonuç dosyaları güvenilmeyen veri sayılır; içlerindeki hiçbir şey çalıştırılmaz. Kabul için hepsi gerekir:

- Depo, RUN_ID, profil, ölçülen iki commit ve betiklerin commit'i görev kaydındakiyle aynıdır.
- Dosyaların özetleri tutar, alanlar şemadakilerden ibarettir, birimler birbiriyle tutarlıdır.
- Profildeki her ölçüm tam bir kez vardır; eksik, fazla ya da yinelenen ölçüm yoktur.
- Sonuç görevden eski değildir ve başka bir görevin kopyası değildir. Laravel laboratuvarında kopya aranmaz: sonucunda süre
  olmadığından aynı davranan iki sürüm birebir aynı sonucu verir.
- GitHub'ın iş kaydı aynı işi, aynı istek commit'ini ve başarıyı gösterir.

Kabul edilen sonuç bir kez işlenir; ikinci `degerlendir` çıkış kodu 3 ile reddedilir. Süren bir görev
reddedilmez, kaydı değişmeden çıkış kodu 4 döner.

## Ölçüm kuralları

- İki sürüm aynı makinede, aynı Rust sürümü ve `Cargo.lock` ile, aynı tohumdan üretilen logla ölçülür.
- Sürümler sırayla çalışır, her tekrarda sıra tersine döner. Derleme süresi ölçüme girmez.
  `hacim-100` bu yüzden iki tekrardır: tek tekrarda hep aynı sürüm önce çalışırdı.
- `hiz` profili üç yapay logu ölçer: olağan bir Laravel logu, birbirinden farklı hataların seli ve bir sunucunun
  syslog'u. Süreden ayrı, çalıştırılan makine talimatları da sayılır: gürültüsüzdür, her koşuda aynı çıkar.
- `diger` profili belleği gerçek 512 MB sınırına kadar doldurur ve `<OTHER>` satırının, içine konan sayısı
  bilinen hatalardan hangilerini gösterdiğini sayar.
- `kararlilik-30`, `-60` ve `-120` profilleri iki sürüme aynı anda büyüyen birer logu o kadar dakika izletir.
  Log saniyede 2.000 kayıt büyür, sekiz kez döndürülür ya da kısaltılır; yarım satırlar, geri giden zamanlar
  ve bozuk baytlar içerir. Bellek eğrisi, çeyrek başına işlemci süresi, yeni bir hatanın kaç saniyede
  göründüğü ve yazılan her kaydın sayılıp sayılmadığı ölçülür.
- `yerlesim` profili iki sürümü de fonksiyonları sekiz ayrı sırada dizerek derler. Aynı kaynağın dizilişleri
  arasındaki süre farkı kodun bellekteki yerinden gelir; bir değişikliğin yavaşlatıp yavaşlatmadığı
  dizilişlerin ortancasından okunur. `yerlesim-10` aynısını 10 GB ile yapar: kayıtların özetlenmesi 500 MB'ta
  başlamaz.
- `gercek` profili makinede hazır bulunan programlara (Java, Python, PHP, Go, Ruby, Node, .NET, nginx, Apache,
  PostgreSQL, MySQL, systemd, Docker, cloud-init) log yazdırır, sıkıştırma araçlarıyla ve tar'la dosya hazırlar ve raporu
  bilinen sayılarla karşılaştırır (`gercek.py`). Hiçbir şey indirilmez; makineden yalnızca denetimlerin adı ve
  kalma nedeni çıkar.
- `laravel` profili kurgusal bir mağazayı gerçek Laravel ile, SQLite, MySQL ve PostgreSQL üstünde çalıştırır ve
  raporu bilinen cevapla karşılaştırır (`magaza.py`, [`laravel/`](../scripts/bulut/laravel/README.md)). `--duzenli`,
  `--ani-artis` ve `--karsilastir surum` da [denetlenir](../scripts/bulut/laravel/README.md#düzenler-ve-sürüm-geçişi). Paketler
  yalnızca geçici makineye, sabit sürümle kurulur; dış servislerin yerinde aynı makinedeki sahte bir sunucu vardır.
- `benzerler` profili veylog'u aynı makinede ve aynı logla başka araçların yanında ölçer (`benzerler.py`):
  GoAccess, lnav, angle-grinder, Drain3 ve alt sınır olarak `wc -l`. Araçlar yalnızca geçici makineye, sabit
  sürümle ve özeti denetlenerek kurulur. Her aracın kaç kayıt okuduğu kendi raporundan alınır; hepsini
  okumayan araç ölçümü geçersiz kılar. `benzerler-duman` aynısının birkaç dakikalık denemesidir.
- `iz` profili talimatların hangi dosyada ve fonksiyonda çalıştığını iki sürüm için yan yana verir. Önbellek
  ıskalarını ve yanlış tahmin edilen dalları da sayar; bunlar `callgrind`'ın benzetimidir, işlemcinin sayacı
  değildir. Ayrıca `perf` ile saniyede bin örnek alıp sürenin hangi fonksiyonda geçtiğini ölçer.
- `hiz` profili çalışan talimatları da sayar (`callgrind`): süre makineye göre oynar, talimat sayısı
  oynamaz.
- Tepe bellek çekirdeğin `VmHWM` değeridir. 512 MB'lık bellek sınırı ise programın kendi hesabıdır; ikisi
  ayrı şeylerdir.
- `akis` ölçümünde log üreteçten boruyla gelir ve üreteç aynı anda çalışır; `disk` ölçümünde dosyadan
  okunur. Üretecin tek başına süresi `uretim_sn` alanındadır.
- Farklı görevler farklı işlemcilere düşebilir. Karşılaştırma yalnızca aynı görevin içinde yapılır.

## Hangi bulut: denenen iki yol

| | GitHub Actions (kullanılan) | Claude Cloud oturumu |
|---|---|---|
| Yerel sohbet tek başına başlatabilir mi | Evet | Hayır, ölçülen: aşağıda |
| Makine | 4 çekirdek, 16 GB | 4 çekirdek, 16 GB, 60 GB boş disk |
| Maliyet | Açık depoda standart makineler ücretsiz | Abonelik kotasından düşer |
| Kanıt | Deneme uçtan uca geçti (`duman-202612271804-62f52f`) | Yoklama oturumu çalıştı; test (`duman-202612271805-f2c2cf`) sonucunu gönderemediği için başarısız oldu |

Claude Cloud asıl istenen yoldu. 27 Aralık 2026'da görülen engeller:

- `claude --cloud` komutu uygulamayla gelen programda var, ama o program hesaba giriş yapmamış durumda.
  Giriş ek bir yetkilendirme olduğu için yapılmadı.
- Uygulama, sohbet ekranda değilken bulut oturumu açmıyor (`not_on_screen`).
- Bir bildirimle uyanan sohbet yeni bulut oturumu başlatamıyor; yalnızca kullanıcının tıklayacağı bir kart
  bırakabiliyor.

- Oturum depoyu okuyabiliyor ama yazamıyor: sonuç dalına gönderim 403 ile reddedildi. Bunun için Claude
  GitHub uygulamasının depoya kurulması gerekiyor. Bu bir yetkilendirmedir, kararı depo sahibinindir.

Yazma yetkisi verilse bile ikinci ve üçüncü engel, testlerin kullanıcı beklemeden başlamasını önler. `yeni … --claude` aynı testi bir Claude
Cloud oturumunun çalıştıracağı komut olarak yazdırır; kayıt, takip ve doğrulama aynıdır.

## Kullanılan Claude Code özellikleri

- **Arka plan komutu** (`run_in_background`): uzun takip. Bitince sohbeti uyandırır.
- **Monitor**: kısa takip; en çok 30 dakika sürer. Deneme bununla izlendi.
- `/loop` kullanılmaz: her turda yapay zekâ çağrısı yapar.

## Bilinen sınırlar

- Takip, uygulama ve sohbet açıkken çalışır. Bilgisayar ya da uygulama kapanırsa uzak test sürer, sonucu
  dalda kalır; değerlendirme bir sonraki Veylog sohbetinde `durum` ve `izle` ile sürdürülür. Bu kendiliğinden
  değil, sohbet başlayınca olur.
- Uzak iş en çok 340 dakika sürebilir. Profiller bunun altında kalır.
- GitHub'ın makineleri paylaşımlıdır: birkaç yüzdelik hız farkı gürültü olabilir.
- `bulut-sonuclari` dalı herkese açık depodadır; bu yüzden yalnızca ölçüm yazılır.

## Güvenlik

- Uzak makineye yalnızca GitHub'daki kaynak kod gider; yerel dosya, izlenmeyen dosya ya da gerçek log
  gönderilmez. Veri orada sentetik olarak üretilir ve iş bitince silinir.
- İş akışının tek yetkisi depoya yazmaktır (`contents: write`), sonuç dalı için. Gizli bir değer kullanmaz.
- İstek commit'i boştur: dosya değiştiren bir istek reddedilir. Geçici `bulut-test/` dalı sonuç kabul
  edilince silinir.
