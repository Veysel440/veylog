# Sınırlamalar

veylog'un bilinen sınırları. Her biri bir tasarım kararının bedelidir ya da henüz yapılmamış
bir iştir.

## Kalıplar

- Drain sözdizimine bakar, anlama bakmaz: `Kullanıcı <SAYI> giriş yaptı` ile
  `Kullanıcı <SAYI> çıkış yaptı` aynı yapıda olduğu için `Kullanıcı <SAYI> <*> yaptı`
  kalıbında birleşir. Raporun `değerler` satırı birleşenleri gösterir (`giriş ×8, çıkış ×1`).
  Bunları ayıracak iki kural denendi; yararları zararlarını ya da karmaşıklığını karşılamadı
  ([ölçümler](arastirma-farkli-olaylar.md)).
- Kısa mesajlarda sıradan bir kelime olan değişkenler (kuyruk adı `emails`, durum kelimesi
  `pending`, alt çizgisiz büyük harfli `FAILED`) aynı konumda 100'den fazla farklı değer
  görülene kadar her değer için ayrı kalıp oluşturur (`Kuyruk durdu: emails` ile
  `Kuyruk durdu: default`). Bu sınırı aşan konumlar
  [değişken](nasil-calisir.md#değişken-konumlar) sayılır. Koddan geldiği biçiminden belli olan
  değerler (sınıf adları, sabitler, olay adları, tırnaklı anahtarlar) bu sınırı beklemez
  ([kategorik konumlar](nasil-calisir.md#kategorik-konumlar)).
- 100'den fazla farklı değer görülen konum, yalnızca o kalıp için değil, aynı uzunlukta ve aynı
  kelimeyle başlayan bütün mesajlar için değişken sayılır. `Job started <ad>` 101 farklı adla
  görülürse `Job queue stopped` ile `Job queue paused` da `Job queue <*>` olarak birleşir.
- Mesajın ilk kelimesi değişkense ve sıradan bir kelimeyse (`ayşe giriş yaptı`) ilk 99 farklı
  kelimenin her biri ayrı kalıp olur. Mesajlar ilk kelimelerine göre ayrıldıktan sonra
  birbirleriyle karşılaştırılmaz; daha çok değer görülmesi bu ayrımı kaldırmaz. Değişen bir adla
  başlayan `Çelik Termos stoğu azaldı: 3 adet kaldı` da her ürün için ayrı satırdır. Sonu aynı olan
  mesajları birleştirmek denendi ve alınmadı: etiketli loglarda doğru birleştirdiğinden çok yanlış
  birleştirdi (`User created successfully` ile `Order created successfully` iki olaydır). Çözümü adı
  bir kuralla söylemektir: `--maskele 'URUN=^(.+) stoğu azaldı'`; ya da adı mesaja değil bağlama
  yazmak.
- Kalıplar kayıtların sırasına bağlıdır. İki farklı mesaja eşit derecede benzeyen bir mesajda
  hangisi önce geldiyse o belirleyicidir: `S3 upload failed for file <yol>` kayıtları loga göre
  olaya (`completed`, `failed`) ya da dosyaya göre gruplanabilir. Aynı log her zaman aynı raporu
  verir.
- Aynı kodsal biçimdeki iki değer başka bir fark olsa da birleştirebilir: `syntax error,
  unexpected identifier "x", expecting "function"` ile `syntax error, unexpected token "}",
  expecting ";"` iki tırnaklı değerde ayrıldığı için eşik gevşer ve `identifier` ile `token`
  farkına rağmen `syntax error, unexpected <*> "<*>", expecting "<*>"` olur. Kayıtlar bir istisnadan
  geliyorsa parmak izi onları yine ayırır.
- SQL'in ters tırnaklı adları (`` `urunler` ``) kodsal sayılmaz; `'...'` ile tırnaklı değerler
  sayılır. Bir mesajda tırnak içinde yazılan sabit bir kelime (`durum 'hazır' oldu`) başka bir
  tırnaklı kelimeyle birleşebilir.
- Tek kelimelik mesajlarda değişken konum aranmaz: rakamsız olanlar yalnızca birebir aynıysa
  birleşir. Tek başına loglanan binlerce farklı kullanıcı adı (`Log::info($ad)`) binlerce
  satır olur.
- Boşluk içeren bir değer (ör. `Ali Veli`) belirteç sayısını değiştirdiği için aynı kalıptan
  gelen mesajlar farklı kümelere düşebilir. Parmak izi kalıpları birleştirmediği için bu
  kayıtlar aynı yerden gelseler de ayrı satırlarda kalır. `0 bayt gönderildi` ile
  `13155 bayt (12,8 KB) gönderildi` de bu yüzden iki kalıptır.
- Linux ve macOS'ta `/` ile başlayan bir yol ancak bir dosya uzantısıyla bitiyorsa maskelenir;
  `/var/www/magaza/storage` gibi uzantısız yollar maskelenmez. View hatalarının ekindeki yol
  dışında, boşluk içeren bir yolun (`C:\Program Files\...`) yalnızca ilk parçası maskelenir.
- PHP'nin `::` işaretiyle karışmasın diye, içinde hiç rakam olmayan bir IPv6 adresi
  (`dead::beef`) maskelenmez. Tersine, adres biçiminde yazılmış başka bir değer de `<IP>` olur:
  sekiz ikili onaltılık grup (`00:11:22:33:44:55:66:77`) ya da adı yalnızca a–f harfleri ve
  rakamlardan oluşan, parantezsiz yazılmış bir sınıf üyesi (`A1::b2`).
- ANSI renk kodları (`␛[31m`) rakam içerdiği için Drain onları değişken sayar; renk kodlu
  kısa mesajlar aynı uzunluktaki başka renk kodlu mesajlarla birleşebilir.
- Kelime sınırları ASCII'dir: ASCII olmayan bir harfe yapışık rakam (`Sipariş5`, `4üncü`)
  maskelenir, ASCII bir harfe yapışık olan (`oauth2`) maskelenmez. Alt çizgiden sonraki numara
  en az altı rakamsa maskelenir (`is_1537864556`), kısaysa kalır (`siparis_42`).
- Bir listedeki IP adresleri tek bir `<IP>` olur; kalıptan kaç adres olduğu görülmez, örnek
  mesajda görülür. Bir sorgunun `in (...)` listesi de böyledir. Değerleri metin olan ve sorguya
  yazılmış liste (`in ('RAF-A', 'RAF-B')`, `in (RAF-17, RAF-4)`) kısalmaz: her uzunluğu ayrı kalıptır.
- Mesajın kendisi ` {"` ile başlayan ve ardından kelime gelmeyen bir JSON içeriyorsa
  (`Yanıt: {"durum":"ok"}`) o JSON bağlam sayılır ve kalıba girmez.
- Liste biçimindeki bağlam (`Log::info('Giriş', ['ali'])`) yalnızca ardından bir ek
  yazılmışsa tanınır ([kural](nasil-calisir.md#kayıtlara-ayırma)): `Giriş ["ali"] []`.
  Laravel'in varsayılan biçimlendiricisi boş eki yazmaz; `Giriş ["ali"]` mesajın kendisi de
  olabileceği için liste mesajda kalır ve içindeki değerler kalıba girebilir. Bağlama liste
  yerine anahtarlı bir dizi vermek (`['ad' => 'ali']`) bunu önler. Listedeki bir istisnanın
  satır sonunda yarım kalan metni de mesajda kalır. Tersine, eki yazılmayan bir biçimde
  `values ["a"] []` gibi bir mesajın listesi bağlam sayılır.
- Bir Drain yaprağında 1 000 küme olunca ([değişken konumlar](nasil-calisir.md#değişken-konumlar))
  hiçbir kümeye benzemeyen yeni mesajlar bir taşma kümesinde toplanır; kalıbı çoğu konumda `<*>`
  olur. Her seviyenin ayrı bir payı ve taşma kümesi vardır, bu yüzden bir INFO seli nadir bir
  CRITICAL hatayı yutmaz. Aynı seviyedeki bir selin içinde kalan ya da bir yaprakta seviyesinin
  payını (ERROR için 500, CRITICAL ve üstü için 1 000 küme) aşan nadir hatalar taşma kümesine düşer.
  Okuma bitince oradan [ayrılırlar](nasil-calisir.md#selden-ayırma): rapor başına birden çok kez görülen
  50 000, bir kez görülen 10 000 mesaja kadar; yüzlerce kelimelik mesajlarda daha az. Daha çoğundan bir bölümü
  ayrılır, sınırın iki katında hiçbiri. Her satırı başka olan büyük bir selin içinde bir kez görülmüş ve
  selin kelimeleriyle yazılmış bir hata ise sayılır, kendi satırı olmaz. Tersine, selin bazı mesajları da
  gereksiz yere kendi satırını alabilir. Rapor kalan satırları
  [karışık](nasil-calisir.md#karışık-satırlar) diye işaretler.
- [Kendi satırı olmayan hataların](nasil-calisir.md#kendi-satırı-olmayan-hatalar) uyarısı yalnızca karışık ve
  `<DIGER>` satırlarındaki ERROR ve üstü kayıtları sayar. Şunları söylemez:
  - Selin kendisi de ERROR ise uyarı selin kayıtlarını da sayar; kaçının nadir bir hata olduğu bilinmez. Seviye
    filtresi onları ayırmaz, rapor da bunu yazar. Zaman aralığını daraltmak ayırabilir, ama hangi aralığın
    yeteceği söylenmez.
  - Gevşek bir kalıpta (`Islem <*> <*>`) toplanan farklı hatalar. Bu satır karışık sayılmaz. `--guvenli` raporda
    bilinmeyen kelimeler `<*>` olduğu için birleşen hatalar da böyledir.
  - WARNING ve altındaki kayıtlar.
- [`--ayri-yaz`](nasil-calisir.md#ayrı-liste) yalnızca uyarının saydığı kayıtları yazar; yukarıda sayılmayanlar listede de
  yoktur. Ayrıca:
  - Maskeli mesajı yazar. İstisnanın sınıfı, yeri, önceki istisnaları, kullanıcısı ve bağlamı yoktur; aynı mesajlı farklı istisnalar tek
    satırdır.
  - Maskelenmeyen bir ad ya da kelime raporda nasıl görünüyorsa listede de öyle görünür, üstelik hepsi bir aradadır.
    Paylaşılacak bir liste için `--guvenli` verilmelidir.
  - Listenin hangi satırının nadir bir hata, hangisinin selin parçası olduğunu söylemez.
  - Bellek sınırından sonra listeye geçen bir kaydı ikinci kümeleme turu karışık sayılmayan bir satıra koyabilir. Liste
    o zaman fazla içerir, kaç tane olduğunu söyler. O satırın kalıbı `<*> <*> <*>` kadar belirsiz olabilir; uyarı onu
    saymaz, mesajları listededir.
  - Tersine, mesajı saklanmayan bir kayıt ikinci turda karışık bir satıra düşerse kendi mesajı bilinmez; satırında ona
    benzeyen bir mesaj `≈` işaretiyle yazar. Denenen loglarda hiç görülmedi.
  - 1 GB'ta durur. `--izle` ve `--arayuz` ile çalışmaz.
- Uyarıdaki komut sh ve PowerShell için yazılır. Windows'un eski komut satırında (cmd) bir dosya adında ya da
  desende `$`, `!` ya da ters tırnak varsa komut çalışmaz; `%PATH%` gibi bir değişken adı da değişir. Log bu
  arada uzadıysa ya da döndürüldüyse komut yeni halini okur.

## Parmak izi

- HTTP durumu yalnızca istisnanın kodundan okunur. İstisnası olmayan bir mesajdaki durum (`HTTP 404 for order 5`)
  maskelenir: 404 ile 500 tek satırda toplanır. PHP'nin istisna metninde (`Log::error($e)`) kod yazmaz, orada
  da böyledir. 400–599 arasındaki bir kodu başka bir anlamda kullanan uygulamanın hataları koda göre ayrılır.
- `--guvenli` raporda HTTP durumu, kuyruk işinin sınıfı ve veritabanının söylediği ad gizlidir; yalnızca onlarla ayrılan hatalar orada tek
  satırdadır.
- Zamanlayıcının tam yoluyla çalıştırdığı betikler (`Schedule::exec('/home/forge/yedekle.sh')`) tek satırdadır: yol
  maskelenir (`Scheduled command [<PATH>] failed …`). Artisan komutları ve yolsuz yazılan programlar adlarıyla ayrılır.
  Komutların tek satırda olduğu eski bir sürümün `--hafiza` dosyası o satırı `<*>` ile tutar: yeni bozulan bir komut, dosya
  yeniden başlatılana kadar ilk kez görülmüş sayılmaz.
- `--hafiza` HTTP durumunu ve konuyu hatırlamaz: 404'ü bilinen bir hatanın 500'ü ilk kez görülmüş sayılmaz.
  `--biliniyor` ve `--duzeltildi` de yalnızca bunlarla ayrılan satırların hepsini birden işaretler.
- Geri gelen hata zamanla anlaşılır, uygulamanın sürümüyle değil: düzeltildi
  denen hatayı hâlâ eski kodu çalıştıran bir sunucu yazarsa hata geri gelmiş sayılır.
- Konum, satırın içinde bulunduğu fonksiyondur
  ([satır değil fonksiyon](nasil-calisir.md#satır-değil-fonksiyon)): aynı fonksiyonda aynı
  istisna sınıfı ve aynı kalıpla oluşan iki hata tek satırda birleşir; gösterilen satır en yeni
  kaydınkidir. Satırları ayırmak için `--konum satir`.
- PHP 8.4'ten önce closure'ın tanımlandığı fonksiyon yığın izinden tahmin edilir: closure'dan
  dışa doğru aynı dosyadaki ilk satırın fonksiyonu. Closure bir değişkende saklanıp aynı
  dosyanın başka bir fonksiyonundan çağrıldıysa tahmin yanlış olabilir. Tanımlandığı satır
  yığın izinde hiç yoksa (ör. bir service provider'ın `boot()`'unda kaydedilip sonra çağrılan
  bir dinleyici) sahibi bilinmez. PHP 8.4 sahibi closure'ın adına yazdığı için bu ikisinde
  sürüm yükseltilince sahip değişir; hata bir kez yeni bir hata gibi görünür.
- Sahibi bilinmeyen closure'lar ve rota dosyalarındaki closure'lar
  (`Route::get('/x', function () {...})`) sınıf ve dosya başına tek bir `{closure}` sayılır:
  aynı istisna sınıfı ve aynı kalıpla oluşan hataları birleşir.
- Bir dosyanın en üst düzeyindeki kod (rota dosyası yüklenirken, çalıştırılan bir betikte)
  bir fonksiyonun içinde değildir; konumu satırla belirlenir ve dağıtımda satırı kayarsa
  başka bir hata gibi görünür.
- İstisna üç yazılışla tanınır: bağlamda (yakalanmayan istisnalar, `report($e)`,
  `Log::error('...', ['exception' => $e])`), JSON satırlarında bağlamın `exception` alanında
  ve PHP'nin istisna metninde (`Log::error($e)`;
  [ayrıntılar](nasil-calisir.md#php-istisna-metni)). Başka yazılışlar
  (`Log::error($e->getMessage() . "\n" . $e->getTraceAsString())`) tanınmaz.
- İstisna metni kaydın ilk satırında başlamalıdır: `Log::error("Hata:\n" . $e)` tanınmaz.
- İstisna metninde sınıf, ad alanı içeren ya da `Exception` veya `Error` ile biten addır. Ad
  alanı olmayan ve böyle bitmeyen bir sınıf (PHP'nin `SoapFault`'u) tanınmaz. Açıklamalı
  metinde açıklamanın kendisi böyle bir adla başlıyorsa (`Log::error('Error: ' . $e)`,
  `Log::error(static::class . ': ' . $e)`) sınıf o sayılır, asıl sınıf mesaja kalır.
- Bağlamdaki istisnanın [kendi metninin](nasil-calisir.md#istisnanın-metni) yalnızca ilk satırı ve en çok 300
  karakteri gösterilir. Bir mesajın bir istisnasıyla ilk 32 farklı metin saklanır; sonrakilerin kayıtları sayılır,
  metinleri görünmez. Nedeni farklı ama sınıfı, yeri ve mesajı aynı olan hatalar tek satırda kalır.
- Blade hatalarında şablondaki satır bilinmez: hata derlenmiş şablonda oluşur ve onun satırı
  Blade dosyasındaki satıra karşılık gelmez. Konum yalnızca şablon dosyasıdır.
- Derlenmiş şablonlar Laravel'in varsayılan klasöründe (`storage/framework/views`) aranır;
  `VIEW_COMPILED_PATH` başka bir klasörü gösteriyorsa o klasördeki dosyalar uygulama kodu
  sayılabilir.
- JSON satırlarının yığın izinde çağrılar yazılmaz: middleware'in `$next($request)` satırı
  ayırt edilemez ve konum olarak seçilebilir. Satırın fonksiyonu da ancak logun başka bir
  kaydının yığın izinde geçiyorsa bilinir; geçmiyorsa konum satırla belirlenir. Bir
  dağıtımda kayan satırlar ancak sürüm yolda yazıyorsa (`releases/42/`) ve sırası kuşku
  bırakmıyorsa [eşlenir](nasil-calisir.md#satır-değil-fonksiyon); yoksa hata başka bir hata gibi görünür.
  `--hafiza` hatanın ilk görülen satırını saklar: yalnızca yeni sürümün kayıtlarını içeren bir sonraki
  logda hata bir kez yeni sayılır.
- Kayan satırlar sıraya göre eşlenir. Bir sürümde bir hata düzeltilip aynı dosyada aynı sınıf ve kalıptan
  başka bir hata çıktıysa ve dosyanın öteki hataları bunu ele vermiyorsa ikisi tek satır olur.
- Yeri bilinmeyen veritabanı hataları kolon, tablo ya da kısıt adıyla ayrılır. Adı kullanıcıdan gelen
  bir hata (adresteki `?sirala=...`) 100 farklı ada kadar her ad için ayrı satır olur.
- Filtre verildiyse (`--seviye`, `--son`...) proje kökleri ve satırların fonksiyonları
  yalnızca filtreye uyan kayıtlardan öğrenilir: filtrenin dışında kalan bir metin kaydı,
  filtreye uyan bir JSON kaydının fonksiyonunu bildiremez.
- `JsonFormatter` yığın izini varsayılan olarak yazmaz. O zaman vendor'da fırlatılan
  istisnaların konumu bulunamaz. Uygulamada fırlatılanların kökü de ancak logun başka bir
  kaydında vendor yolu ya da yolunda bir dağıtım klasörü (`releases/41/`) geçiyorsa bulunur; geçmiyorsa yol tam yazılır
  (`C:/Users/.../app/Models/Urun.php:12`) ve aynı hatanın metin biçimindeki kayıtlarıyla
  birleşmez. `formatter_with` ile `includeStacktraces` açılmalıdır.
- Süre ya da bellek sınırında kesilen bir istek (`Maximum execution time of 30 seconds exceeded`) yığın izi yazmaz:
  yeri, sınırın dolduğu satırdır. Aynı döngü başka başka satırlarda kesilirse her satır ayrı bir hata gibi görünür.
- `vendor` klasörü projenin dışındaysa projenin dosyaları kökün altında sayılmaz ve hatanın yeri bulunamaz.
- JSON satırlarında bağlamın yalnızca `exception` alanına bakılır. Uygulamanın kendi yazdığı
  istisna bilgisi (ör. bağlamdaki `class`, `file`, `line`) parmak izine katılmaz. Mesajı bir
  olay adı olan kayıtlar (`odeme.basarisiz`) olay adına göre gruplanır; ayrıntı bağlamdadır
  ve gösterilmez.

## Zaman ve okuma

- Saat dilimi yazılmamış kayıtlar (Laravel'in varsayılan biçimi) raporun diliminde yazılmış
  sayılır ([saat dilimleri](nasil-calisir.md#saat-dilimleri)). Saat dilimi yazılı ve yazılmamış
  kayıtlar aynı logda karışıyorsa ve uygulamanın dilimi ilk yazılı dilimden farklıysa
  dilimsizlerin zamanı kayar; rapor kaç kaydın dilimsiz olduğunu söyler. `--saat-dilimi`
  dilimsiz bir logdaki zamanları değiştiremez.
- Saat dilimi adla (`Europe/Istanbul`) verilemez, farkla verilir (`+03:00`); yaz saati
  değişikliğini kayıtlardaki farklar zaten taşır.
- Laravel'in yazmadığı bir metin logu ancak satırlarında zaman ve seviye yazıyorsa kendiliğinden tanınır
  ([ayrıntılar](nasil-calisir.md#laravelin-yazmadığı-loglar)). Zamanı hiç yazmayan loglar (`ERROR:root:...`)
  okunamaz: raporun her satırında zaman vardır. .NET'in terminal günlüğü de zamanı ancak `TimestampFormat`
  verilirse yazar. Seviyesi yazmayan bir kayıt sayılmaz, bir öncekinin devamı
  olur.
- İleri tarihli bir kayıt (saati bozuk bir sunucu) `--son` penceresini belirlemez, ama rapora girer: zaman aralığı
  onunla biter. `--karsilastir` da son günü ondan alır: böyle bir logda tarihi de yazın
  (`--karsilastir "2026-10-24 15:00"`).
- Yalnızca saat yazan bir logda günler dosyanın tarihinden geriye sayılır. İki kaydın arası 23 saati aşıyorsa
  öncekiler gerçek günlerinden sonra görünür. Tarihi korunmadan kopyalanmış eski bir dosyada bütün günler
  kayar, kayıtların arası doğru kalır.
- Java ve .NET'te hatanın yeri, kütüphaneleri paket adından tanıyan bir listeye dayanır: listede olmayan bir
  kütüphanenin içindeki hatalar uygulamanınki gibi görünür.
- Go hatanın türünü yazmaz: sınıfı `panic` ya da `error` görünür. Ruby'de yalnızca `backtrace` yazılmışsa (sınıfın
  adı hiçbir satırda yoksa) iz okunmaz, kayıt mesajına göre gruplanır. Rails, paketlerin çerçevelerini zaten
  loglamaz; hatanın uygulamadaki yeri oradan bilinir. Node'da derlenmiş (`dist/`, `webpack`) dosyaların
  kaynaktaki yeri bulunmaz: `--enable-source-maps` ile yazdırın.
- Go'nun `log` paketi seviye yazmaz: panikler dışında her kaydı, bir hata bile olsa INFO sayılır.
- PHP'nin hata logunda saat dilimi `UTC` değilse adı (`Europe/Istanbul`) farka çevrilmez.
- syslog'un geleneksel biçiminde yıl yazmaz, dosyanın tarihinden bulunur. Bir yıldan eski kayıtlar sonraki
  yıla kayar. Tarihi korunmadan kopyalanmış eski bir dosyada bütün yıllar yanlış olabilir; ay, gün, saat
  ve kayıtların arası doğrudur (yılbaşını aşan log dışında). Zamanı UTC mi yerel mi, satırda yazmaz.
  Aynısı klog ve `logcat` için de geçerlidir.
- syslog'da seviye çoğu zaman yazmaz: metninde de yazmıyorsa (`sshd: Failed password`) kayıt, bir hata bile olsa INFO
  sayılır. systemd'nin günlüğünde seviye vardır ama yalnızca `journalctl -o json` yazar; çekirdeğin uyarıları ve
  hataları ancak orada görünür.
- Bir servisin syslog'daki ya da systemd'nin günlüğündeki kaydı tek satırdan okunur. Java'nın ve Python'un yığın
  izleri ayrı INFO kayıtları olur: kaydın seviyesi ve mesajı bulunur, istisnanın sınıfı ve yeri bulunmaz. Kaydını iki
  satıra yazan .NET'in terminal günlüğünde seviye, modülün adını yazan satırındır (`fail: Magaza.Odeme[0]`); hatanın
  metni ayrı bir INFO kaydı olur. PostgreSQL'in, syslog'a değil ekrana yazdığı `DETAIL` ve `STATEMENT` satırları da
  INFO'dur.
- `journalctl -o json`da Laravel'in JSON yazan kayıtlarının (`JsonFormatter`) seviyesi ve mesajı okunur, istisnası
  okunmaz.
- Laravel'in syslog'a yazdığı çok satırlı bir mesajı PHP satır satır gönderir: ilk satırından sonrası ayrı INFO
  kayıtları olur (yığın izinin satırları olmaz). İstisnanın mesajı ikiden çok satırlıysa hatanın yeri bulunmaz,
  sınıfı bulunur. İki sürecin satırları iç içeyse yalnızca sonuncusunun yığın izi okunur. rsyslog'un tek satıra
  `#012` ile yazdığı kayıtlarda bunların hiçbiri olmaz. Yığın izlerinin arasındaki boş satır da ayrı bir syslog
  satırı olarak geldiyse programın adıyla bir INFO kaydı olur ve ardındaki önceki istisnalar okunmaz.
- [Önceki istisnalar](nasil-calisir.md#önceki-istisnalar) yalnızca PHP'de okunur: Java'nın `Caused by:`ı, Python'ın ve
  .NET'in iç içe istisnaları gösterilmez. Monolog'un 1. sürümü (Laravel 5) hepsini aynı başlığın
  içine yazar (`[object] (A(code: 0): ... at /a.php:3, B(code: 0): ... at /b.php:9)`), o da okunmaz. Yalnızca
  hatanın okunduğu istisnanınkiler gösterilir; bağlamdaki başka bir anahtarda duran bir istisnanınkiler gösterilmez.
  Dokuzdan derin bir zincirin kalanını Monolog yazmaz.
- Redis'in en ağır seviyesi `#` (uyarı) WARNING'dir: Redis hataları ayrı bir seviyeyle yazmaz. SQL Server hatanın
  numarasını ve metnini ayrı kayıtlara yazar: ERROR ya da CRITICAL olan ilkidir, metni INFO görünür.
- PostgreSQL'in `log_line_prefix`inde kullanıcı ya da veritabanı adı varsa süreç numarası (`[%p]`) da olmalıdır:
  yoksa hatalar kayıt değil, önceki kaydın devamı sayılır. CSV logu kendiliğinden okunmaz, `--desen` ister.
- Oracle'ın `alert` logu (zaman ayrı bir satırdadır) okunmaz.
- Satırlara yayılmış bir JSON nesnesi 1 MB'ı geçerse okunmaz, satırları yetim ya da devam sayılır. Bir
  nesnenin kapandığı satırda başlayan sonraki nesne (`}, {`) okunur; önünde önceki nesnenin alanları da
  varsa (`"a": 1}, {`) okunmaz.
- Başka bir erişim logu biçimi (`log_format` ile değiştirilmiş) ancak `combined` gibi başlıyorsa ya da
  nginx'in kendi alan adlarıyla JSON yazıyorsa okunur; sonuna eklenen alanlar (süre gibi) okunmaz.
- Erişim logunda yolun içindeki adlar (`/urunler/kirmizi-ayakkabi`) maskelenmez. Aynı yerde en çok yüz farklı ad varsa
  her ürün ayrı bir satırdır; daha çoksa `GET /urunler/<*>` satırında toplanırlar ([istek
  adresleri](nasil-calisir.md#istek-adresleri)), ama çok istenen bir ürün yine kendi satırında kalır. Ürünler ve sayfalar
  aynı yerdeyse (`/kirmizi-ayakkabi` ile `/hakkimizda`), az istenen bir sayfa ürünlerin satırına karışır.
- Bellek sınırına takılan bir logda adresi saklanamayan istekler `GET <*>` satırında kalır.
- Başka kütüphanelerin JSON kayıtlarında yığın izi yalnızca bilinen alanlardan okunur
  ([liste](nasil-calisir.md#laravelin-yazmadığı-loglar)); yoksa kayıtlar mesajlarına göre gruplanır. Zamanın ve
  mesajın alan adları tanınanlardan başkaysa satır kayıt sayılmaz; `--desen` yalnızca metin
  satırları içindir. Yarım kalmış bir satır bir önceki kaydın devamı sayılır.
- Laravel'in kaydıyla başlayan bir dosyada sonradan gelen başka türden satırlar o kayıtların devam
  satırı sayılır (`cat laravel.log access.log | veylog -`): dosyaları ayrı ayrı verin. Sıra tersse
  (`cat access.log laravel.log access.log`) Laravel'den önceki kayıtlar okunur, sonrakiler devam sayılır ve
  sayıları bir uyarıyla bildirilir.
- Laravel'in yazmadığı bir logda bir kaydın altına yazılmış, zamanı ve mesajı olan bir JSON nesnesi (`Yanıt:`
  satırının altındaki gövde) ayrı bir kayıt sayılır: aynı dosyaya JSON yazan ikinci bir programın kaydından ayırt
  edilemez, onu atlamak gerçek bir hatayı gizleyebilirdi.
- Yarım yazılmış bir JSON satırının mesajı satırın kendisidir (en fazla 1 KB); bağlamının
  okunabilen kısmı da kalıpta ve raporda görünür, HTML raporda da. Zamanı satırın sonunda olduğu
  için önceki kaydınki yazılır. Seviyesi kesilen yerden sonraysa, bağlamında bir istisna
  başlıyorsa ERROR, yoksa WARNING sayılır.
- Yarım bir JSON satırı yalnızca bir JSON kaydından sonra tanınır: ilk kayıttan önce gelirse
  yetim satır, bir metin kaydından sonra gelirse onun devam satırı sayılır (Laravel, HTTP
  hatalarına yanıtın gövdesini kısaltarak böyle ekler). Başı eksik bir satır (`tail -c`)
  kayıt sayılmaz; başka bir metnin ardındaki yarım JSON (`Response: {"message":"The gi`) da o
  metnindir.
- Aynı satıra yapışan tam kayıtlar bulunur. Bir JSON logunda başka bir metnin ardındaki tam
  kayıt da (`dump: {"message":...}`) sayılır: metin onu alıntılıyor olabilir ama araya giren bir
  metne yapışmış gerçek bir kayıttan ayırt edilemez. Zamanı en yeniyse `--last` penceresi de ona
  göre belirlenir. İlk kayıttan önce ve bir metin kaydının devamında
  ise ancak satır, yarım da olsa, `{"message"` ile başlıyorsa aranırlar: `Payload: {"message":...}` kaydın
  metnidir. Metin kaydının devamında, bir değerin beklendiği yerde kesilen satıra
  (`"context":`) yapışan kayıt da onun metni sayılır. `[zaman]` ile başlayan her satır metin
  biçimindedir; bir JSON logunda ardından gelen yarım satırlar bir sonraki tam kayda kadar
  tanınmaz.
- Tam bir değerin beklendiği yerde (`"context":`) kesilen bir satıra yapışan ikinci yarım satır
  ondan ayırt edilemez, ikisi tek kayıt olur.
- Canlı izlemede ortasından bölünen bir JSON satırı 10 aralık bekletilir; devamı gelmezse
  yarım kayıt olarak rapora girer. Böyle bir satır bir metin kaydının ardından geliyorsa kaydın
  kendisi de o sürece bekler.
- Bir logda tek bir metin biçimi okunur: `--desen` verilince Laravel'in biçimindeki satırlar
  kayıt başlatmaz. JSON satırları her biçimde okunur.
- Biçimi bilinmeyen bir log için [önerilen seçenekler](nasil-calisir.md#biçimi-bilinmeyen-loglar) dosyanın yalnızca başında
  ve sonunda denenir; ortasında başka bir biçim varsa görülmez. Günle ay satırlardan ayrılamıyorsa iki yazım da söylenir,
  doğrusunu siz seçersiniz. Yılı ya da günü yazmayan, ay adı İngilizce olmayan, tarihle saati ayrı sütunlarda olan ya da
  Unix milisaniyesi olan zamanlara öneri yapılmaz. Borudan gelen logda ve `--izle`'de de yapılmaz. Her satırında zaman ve
  sözcük olan bir veri dosyası log sanılabilir.
- `--zaman-bicimi` yalnızca metin satırlarına uygulanır; JSON satırlarının zamanı ISO 8601
  olmalıdır (Laravel'in yazmadığı loglarda Unix zamanı da olur). Saat dilimi kısaltmaları (`CET`, `EST`) ve adları (`Europe/Istanbul`) farka
  çevrilmez; o kayıtlar dilimi yazılmamış sayılır.
- Bir desenle okumak daha yavaştır: her satır düzenli ifadeyle sınanır. 500 MB'lık bir log 3,8
  yerine 6,4 saniyede okundu (0.3.0 ile ölçüldü).
- Bellek dosyanın boyuyla değil, farklı mesajların sayısı ve uzunluğuyla büyür
  ([akışlı okuma](nasil-calisir.md#akışlı-okuma-ve-bellek)). En kötü durum, maskelemenin hiçbir
  şeyini değiştiremediği, her mesajı başka olan bir logdur: her mesaj bir kez saklanır. Her
  satırında başka bir kullanıcı adı olan 40 bin satırlık bir log 23 MB tutar; her biri başka
  bir toplu SQL sorgusu taşıyan 1 500 istisnalık 34 MB'lık bir log 208 MB.
- On milyonlarca kayıttan sonra kayıtlar teker teker değil, alt grup alt grup özetlenerek saklanır
  ([özetlenen kayıtlar](nasil-calisir.md#akışlı-okuma-ve-bellek)). Sayılar, zamanlar, karşılaştırma ve
  ani artışlar tam kalır. Kayıtlar ikinci kez kümelenirse (değişken bir konum bulunduysa) ve o kısımda
  kalıplar hâlâ değişiyorsa, sınırdaki bir mesaj başka bir satırda sayılabilir;
  böyle bir logda `--ani-artis` ya da `--karsilastir` eklemek de satırların sayılarını biraz değiştirebilir (özetler
  o dilimlere göre kurulur), toplam değişmez. Canlı izleme bu özetlemeyi
  yapmaz: belleği kayıt başına 1–3 bayt büyür. `--ani-artis` ile bellek dolu dakika sayısıyla da büyür.
- 262 144'ten fazla farklı ham mesaj varsa "farklı mesaj" sayısı tahmindir (±%0,4); önünde
  `≈` yazar. Öteki bütün sayılar tamdır.
- `--ani-artis` ile borudan gelen standart girdi (`ssh ... | veylog -`) okunurken geçici bir
  dosyaya kopyalanır: girdi kadar disk yeri gerekir. Dosya oluşturulur oluşturulmaz silinir;
  diskte kalmaz. Dosyaya yönlendirilmiş standart girdi (`veylog - < laravel.log`) kopyalanmaz.
- Bir satırın 256 MB'tan uzun kısmı okunmaz; bir başlık satırının ve bir JSON kaydının
  mesajının ilk 1 MB'ı, bir mesajın ilk 64 KB'ı kullanılır; bir kaydın devam satırlarının
  256 MB'tan ve bir milyon satırdan sonrası saklanmaz
  ([akışlı okuma](nasil-calisir.md#akışlı-okuma-ve-bellek)). İlk 64 KB'ı aynı olan iki dev
  mesaj aynı mesaj sayılır. Gerçek loglarda satırlar bunun çok altındadır.
- Birden çok dosyada (`veylog "laravel-*.log"`) desen yalnızca dosya adında olabilir, klasör adında
  olamaz. Dosyalar bütün olarak sıralanır: iki sunucunun aynı saatlerdeki logları kayıt kayıt iç içe
  geçirilmez.
- 7z ve rar dosyaları açılmaz (`7z x -so ... | veylog -`). Parolalı bir zip, LZMA ya da Deflate64 ile yapılmış
  bir zip, bir arşivin içindeki arşiv, delikli dosyası (`tar --sparse`) olan bir tar, sözlükle sıkıştırılmış bir
  `.zst` ya da `.lz4`, lz4'ün eski biçimi (`lz4 -l`) ve süzgeç kullanan bir `.xz` okunmaz. Sıkıştırılmış bir
  dosya canlı izlenemez, zip borudan okunamaz. Borudan gelen bir tar'ın içinde sıkıştırılmış dosya olamaz.
- `docker compose logs` birkaç servisi aynı anda yazdıysa satırları iç içedir: bir servisin yığın izinin arasına
  ötekinin satırı girebilir. Servisleri ayrı verin (`docker compose logs app`). Kapsayıcının zamanı yalnızca
  seviyesi yazan satırlara eklenir; seviyesi de zamanı da olmayan bir satır kayıt sayılmaz.
- `docker logs -t` 16 KB'tan uzun bir satırın ortasına zamanı yeniden yazar; mesajda kalır. Docker'ın kendi
  dosyasında (`*-json.log`) bu yoktur.
- `docker logs -t` çıktısındaki zamanların kesri sonradan kısaltılmışsa (`...01.123Z`) ve ilk satırın ardında
  ikinci bir zaman ya da JSON yoksa zarf tanınmaz.
- Docker 16 KB'tan uzun bir satırı bayt sayarak böler. Sınıra denk gelen Türkçe bir harf Docker'ın dosyasına
  bozuk (`\ufffd`) yazılır; satır birleştirilse de o harf geri gelmez. Podman'ın dosyasında bu yoktur.
- Loglar UTF-8 ya da UTF-16 olarak okunur. Windows'un eski kodlamalarıyla (`windows-1254`) yazılmış bir logda Türkçe harfler
  `�` görünür, rapor bunu bir uyarıyla söyler; kayıtlar ve sayılar doğrudur.
- Renk kodları yalnızca logun ilk 8 KB'ında başlıyorsa atılır. Laravel'in logunda atılmaz: oradaki renk kodu mesajındır.
- Sıkıştırılmış bir tar'da loglar kayıtlarının sırasının tersine duruyorsa arşiv her log için baştan açılır.
  30 log ve 150 MB metinle rapor 3,2 saniye yerine 6 saniye sürdü; süre log sayısıyla daha da uzar. Çok
  sayıda log varsa arşivi önce çıkarın.
- Gizli veriler biçimlerinden ya da önlerindeki addan tanınır
  ([kurallar](nasil-calisir.md#gizli-veriler)); sıradan bir kelimeye benzeyen bir parola kalır.
  Adı ve bilinen bir öneki olmayan rastgele bir anahtarı da harfle rakamın sık yer değiştirmesi ele verir:
  32–40 karakterlik anahtarların %1–4'ü, 24 karakterliklerin %13'ü tanınmaz (200.000 rastgele metinle hesaplandı).
  Tersine, `session_id = 4056` ya da derleyicinin `pass=dead-code-elimination` satırı gibi zararsız bir
  değer de `<GIZLI>` olur. Şunlar açık kalır: `--password kiraz` satırın sonundaysa (cümle de olabilir),
  virgülden sonrası `ad=değer`e benzeyen bir parola (`password=ab,cd=ef`), rakamsız ya da 16 karakterden kısa bir
  `code=`, durum bildiren bir kelimeyle aynı olan bir jeton ya da `pass=` değeri (`pass=valid`) ve iki kez
  kodlanmış bir URL (`password%253D`).
- Logun bir yerde adıyla yazdığı bir gizli değer adsız geçtiği yerlerde de gizlenir, ama sıradan bir kelime
  olabilecek değer öğrenilmez: yalnızca harflerden oluşan (`kirazbahcesi`), bilinen kelimelerle bir sayıdan oluşan
  (`admin-2024`) ya da boşluklu bir parola adsız geçtiği yerde kalır. Adı yalnızca devam satırlarında ya da başka bir
  logda geçen bir değer de bilinmez; en çok 300 parola ve 300 anahtar hatırlanır
  ([kurallar ve kapsamadıkları](nasil-calisir.md#aynı-logdan-öğrenilen-değerler)).
- `--gizli-dosya` yalnızca dosyadan aldığı değerleri, yalnızca bütün olarak bulur. Başka bir programın kestiği,
  satırlara böldüğü ya da base64'e çevirdiği bir değer kalır; 8 karakterden kısa ve sıradan değerler de. Değer
  rakamlardan oluşuyorsa onu içeren her sayı gizlenir
  ([kurallar ve kapsamadıkları](nasil-calisir.md#env-dosyasındaki-değerler)).
- `--guvenli` okunabilirlikten verir: listede olmayan her kelime `<*>` olduğu için yalnızca
  uygulamaya özgü kelimelerle ayrılan iki hata tek satırda birleşebilir. Fonksiyon ve satır da
  yazılmaz.
- Hafıza dosyası bir `--maskele` kuralının desenini değil 64 bitlik özetini taşır. Özet deseni
  göstermez, ama tahmin edilen bir desenin o olup olmadığı denenebilir.
- Farklı mesajlar için ayrılan bellek 512 MB'la sınırlıdır (ayrıntı:
  [bellek sınırı](nasil-calisir.md#bellek-sınırı)). Olağan bir log buna yaklaşmaz; sınır yüz
  binlerce birbirinden farklı mesajda aşılır. O zaman rapor bunu söyler: kayıt, seviye ve zaman
  sayıları tam kalır, ama sonra gelen mesajların değerleri listelenmez ve hiçbir yere sığmayan
  kayıtlar tek bir `<DIGER>` satırında toplanır. O satırda birbirinden farklı hatalar vardır; altında
  en çok beş türü yazar. Hepsi bu kadar değildir: logun her yerine dağılmış birkaç kayıtlık bir hata
  orada görünmeyebilir.
- Sınıra ulaşan bir logda güvenli raporun `<DIGER>` sayısı, raporda gizlenen durum kodlarına, sınıf ve yol
  adlarının uzunluğuna göre biraz değişebilir: bunlar yazılmaz ama okurken bellek harcar.
- Kullanıcının maskeleri (`--maskele`) mesajlara uygulanır; bir yer tutucunun içine uygulanmaz.
  Çok geniş bir desen farklı hataları tek kalıpta birleştirir.
- `--son` ve yalnızca saat verilmiş filtre sınırları için log iki kez okunur: önce en yeni
  kaydı bulmak için taranır. Borudan gelen standart girdi bu yüzden geçici bir dosyaya
  kopyalanır; girdi kadar disk yeri gerekir, yer yoksa rapor çıkmaz. `--karsilastir surum` için de böyledir; orada log
  bir ya da iki kez fazladan okunur.
- Filtreler yalnızca seviyeye ve zamana göredir; mesaja, kanala ya da bağlama göre süzmek için
  JSON çıktısı `jq` ile süzülebilir.

## Canlı izleme

- `--izle` yalnızca metin biçiminde çalışır; `--karsilastir` ile kullanılamaz (izlenen logun
  "sonra" yarısı hiç bitmez).
- Okunan son kayıt, ondan sonra bir kayıt başlığı gelene ya da girdi bir aralık boyunca sessiz
  kalana kadar depoya alınmaz: raporda en geç bir aralık (`--aralik`, varsayılan 2 sn) sonra
  görünür. Yazan süreç bir kaydın ya da satırın ortasında bir aralıktan uzun duraklarsa
  kalanı ayrı satırlar olur; devam satırları yetim sayılır.
- Drain'in değişken konumları izlemede parça parça öğrenilir; her çizimde gerekiyorsa bir
  kümeleme turu daha yapılır. Log bir kerede okunurken en fazla iki tur olduğu için, değişken
  konumu çok olan bir logda izlemenin kalıpları bir kerede okumadakilerden nadiren farklı
  olabilir.
- `copytruncate` ile döndürülen bir dosyaya, kesildikten sonra bir aralıkta eski boyundan
  fazlası yazılırsa döndürme fark edilmez ve okumaya eski konumdan devam edilir (`tail -f`'in
  de sınırı). Dosyayı yeniden adlandıran döndürmede (logrotate'in varsayılanı) bu olmaz.
- `copytruncate`'te son okumayla kesme arasında yazılan kayıtlar okunmaz: kopyalanan dosyaya
  giderler, izlenen dosyadan silinirler.
- Dosyayı yeniden adlandıran döndürmede eski dosya, döndürme fark edilince bırakılır. Dosyayı
  açık tutan süreçler (`queue:work` gibi uzun yaşayan işçiler) yeniden başlayana kadar eski
  dosyaya yazar; bırakıldıktan sonra yazdıkları okunmaz. PHP-FPM her istekte dosyayı yeniden
  açtığı için onun kayıtları yeni dosyaya gider.
- Ağ üzerindeki bir dosya sisteminde (NFS, SMB) dosyanın boyu gecikmeyle güncellenebilir;
  okunandan kısa görünürse dosya kesilmiş sayılır ve baştan okunur, kayıtlar iki kez sayılır.
- Zaman filtreleri izlemede her çizimde yeniden uygulanır (kayan pencere); kalıplar, farklı
  mesaj sayısı ve saat dilimi sayıları ise o ana kadar okunan bütün kayıtlar içindir, yalnızca
  penceredekiler için değil. Pencere ve ani artışlar her çizimde kayıt sütunlarını dolaşır:
  milyonlarca kayıtlık bir izlemede bir çizim onlarca milisaniye sürer.
- Windows'ta döndürme dosya numarasıyla anlaşılır. Dosya numarası vermeyen bir dosya
  sisteminde (bazı ağ sürücüleri) oluşturulma zamanına ve boya bakılır: orada yeniden
  adlandırılan dosyanın yerine açılan yeni dosya eskisinin oluşturulma zamanını alabilir ve
  eskisinden kısa değilse fark edilmez. Unix'te düğüm numarasıyla kesin anlaşılır.
- Döndürmeden sonra eski dosyanın kayıtları raporda kalır ama örnekleri yeniden okunamaz;
  ikinci turda bölünen bir alt grubun ya da bir ani artışın örneği eski dosyadaysa, aynı
  kalıpta aynı seviyedeki ilk kaydın mesajı yazılır.
- Standart girdide (`tail -f ... | veylog --izle -`) `--ani-artis` örnekleri için girdi geçici
  bir dosyaya kopyalanır. Kopya oluşturulamazsa, yazılamazsa ya da 256 MB'ı aşarsa bırakılır;
  ondan sonraki örnekler depodakilerden seçilir. `/tmp` birçok dağıtımda bellekte olduğu
  için kopya o kadar bellek de tutabilir.
- Terminalde ekran ANSI kodlarıyla temizlenir. Windows'un eski konsolunda bu kodlar program
  tarafından açılır; açılamazsa çizimler art arda akar.
- Rapor ekrandan uzunsa başı yukarı kayar; durum satırı ve uyarılar en alttadır. Tablo
  `--ilk` ile kısaltılabilir.

## Karşılaştırma ve ani artışlar

- Karşılaştırma trafiği WARNING'in altındaki kalıplardan ölçer. Yalnızca hata yazan bir logda ya da birkaç INFO kalıbı
  olan küçük bir logda ölçemez: her şey iki kat ya da daha çok arttıysa hepsi "artan" görünür ve rapor nedeninin
  bilinmediğini söyler.
- Trafik, kalıpların çoğunun birlikte artmasıdır. INFO kayıtlarının çoğunu da artıran bir hata (sürekli yeniden deneme)
  trafik sayılır; o hatanın kendisi trafiğin iki katından az arttıysa listelenmez.
- Karşılaştırmadaki "artanların" ortalama en çok %5'i tesadüftür, sıfır değil. Yöntem kaçırır da: kayıtları kümelerle
  gelen az kayıtlı bir kalıbın gerçek artışı tesadüften ayırt edilemez
  ([ölçümler](karsilastirma-ve-ani-artis.md#nasıl-sınandı)).
- "Yeni çıkanlar" ve "kaybolanlar" elenmez: az görülen bir kalıp tesadüfen de yalnızca bir yarıda olabilir. Çoğunun
  kanıtına bu yüzden ["zayıf"](karsilastirma-ve-ani-artis.md#güçlü-ve-zayıf-kanıt) denir. Zayıf kanıt "değişmedi" demek
  değildir: iki üç kez görülen gerçekten yeni bir hata da zayıftır, bir saatlik bir logda ise her yeni hata.
- "Güçlü" kanıt da yanılabilir. Bir zaman diliminden (15 dakika – 1 saat, uzun loglarda daha fazla) uzun süren tek bir
  olay birkaç dilimi doldurur. Yalnızca mesai saatlerinde görülen bir hata akşam gerçekten "kaybolur" ya da "azalır".
  Karşılaştırma bir şeyin değiştiğini gösterir, nedeninin dağıtım olduğunu değil: aynı anda başlayan bir dış kesinti
  aynı görünür.
- Artanlar bulunurken kayıtların kümelerle gelip gelmediği önce yarısından ölçülür; yalnızca sonra kümelenmeye başlayan
  bir kalıp da listelenir, kanıtı zayıftır. Yaklaşık 45 dakikadan kısa bir yarıda kümeler ölçülemez.
- [`--karsilastir surum`](karsilastirma-ve-ani-artis.md#sürüm-değişikliğinden-bölmek) sürümü yalnızca yığın izindeki
  `releases/<rakamlar>/` klasöründen tanır. Adı rakam olmayan klasörler, klasörsüz dağıtımlar (kapsayıcılar, `git pull`) ve yığın izi
  yazmayan loglar için dağıtımın saati elle verilmelidir.
  - Yeni sürüm ilk yığın izini yazana kadar görünmez. O zamana kadarki kayıtlar sayılmaz; hiç yazmadıysa bir önceki dağıtım bulunur.
  - Sunucular sırayla güncelleniyorsa sürümün değiştiği tek bir an yoktur: yarılara öteki sürümün kayıtları da karışır. Rapor eski
    sürümün yeniden sonra da yazdığını söyler ama onun kayıtlarını ayıramaz.
  - Yeni sürüm geri alındıysa yine yeniye geçiş bulunur; log geri alınan sürümle başlıyorsa hiçbir geçiş bulunmaz.
- Ani artışlar kayıtları sayar. Trafik iki katına çıkarsa her kalıp iki kat sık görünür.
- Log tek bir noktada ikiye bölünür; iki keyfi aralık karşılaştırılamaz. Ayrı günlerin logları
  birlikte okunup aralarından bölünebilir; önceki çalıştırmalarla fark için `--hafiza` vardır.
- Hafıza yalnızca "görüldü mü" sorusuna cevap verir; sayı tutmaz, artışı ölçmez. Eşik, konum ya da
  maskeler değişirse kalıplar da değişebilir ve bilinen bir hata ilk kez görülmüş sayılabilir;
  veylog bunu uyarıyla söyler. En fazla 50 000 grup saklanır, aşılırsa en uzun süredir
  görülmeyenler atılır.
- Hafızayla karşılaştırmanın işi sınırlıdır (100 milyon belirteç). Satırlarının çoğu hafızadaki
  grupların çoğuna benzeyen, bunun için yazılmış bir log sınıra ulaşabilir; o zaman sınıra takılan
  satırların yalnızca birebir aynı kalıbı aranır. Bilinen bir hata ilk kez görülmüş sayılabilir,
  yeni bir hata bu yüzden bilinen sayılmaz.
- Hafıza bir hatayı gizlemektense iki kez bildirir. Kelimelerinin çoğu değişken olan bir kalıp
  (`Aktarım <*> <*> <*>`) yalnızca kendisini tanır: böyle bir hata selinin ertesi gün birkaç kez
  görülen mesajları yeniden ilk kez görülmüş sayılabilir. İki kelimesi değişen bir kalıp da
  (`<*> dosyası <*> için silinemedi`), bir gün yalnızca biri, ertesi gün yalnızca öteki değişirse, bir kez daha bildirilir.
  INFO bilinen bir kalıbın WARNING olması ise
  bildirilmez; yalnızca ERROR'a ve CRITICAL'a yükselmesi bildirilir.
- Logun bir gün adıyla yazdığı için `<SECRET>` olarak hatırlanan bir parola, adı geçmediği gün de tanınır
  ([nasıl](nasil-calisir.md#aynı-logdan-öğrenilen-değerler)). Bir hatanın adına ya da koduna benzeyen parola tanınmaz,
  hata bir kez daha ilk kez görülmüş sayılabilir: rakamsız `kirazBahcesi`, işaretsiz `root-20245`. Mesajı yalnızca o
  değerden oluşan ve istisnası olmayan bir kayıt da. Tersine, aynı cümlede parolanın yerine yazılmış
  `siparis-4821` gibi bir numara yeni bir hata sayılmaz.
- Mesajda yazılı bir `<EMAIL>` ile maskelenmiş bir adres ayırt edilmez. İkisi de yalnızca aynı yer
  tutucuyla eşleşir; yazılı bir `<EMAIL>`, oraya bir adres yazmaktan fazlasını yapmaz.
- Hafızayı aynı anda iki çalıştırma güncellerse son yazan kalır; ötekinin ekledikleri kaybolur.
- Düzeltildi denen bir hatanın [güçlü kanıtı](karsilastirma-ve-ani-artis.md#düzelmiş-mi-yalnızca-susmuş-mu) ispat değildir, düzeltmenin
  işe yaradığını da söylemez: hata, yazan işlev artık çağrılmadığı için de susar. Günlerce sürüp günlerce kesilen bir hata
  yanıltabilir (ölçülen en kötü durumda %1,8). Seyrek hataların kanıtı haftalarca, kısa loglarda hafta sonu boyunca zayıf kalır.
- Ani artışlarda bir dilimin karşılaştırıldığı olağan seviye bütün log için tektir; günlük döngü hesaba
  katılmaz. Gündüz sıklaşan bir kalıbın yoğun saatleri, özellikle uzun dilimlerde, artış gibi görünebilir.
  Bu yüzden yalnızca WARNING ve üstündeki kayıtlara bakılır; INFO ve DEBUG'daki artışlar aranmaz.
- [Süren artışlar](karsilastirma-ve-ani-artis.md#süren-artışlar) kalıcı bir seviye değişimini de bulur (bir
  dağıtımdan sonra sürekli görülmeye başlayan bir hata), ama:
  - İki saatte 10 kaydı bile olmayan bir hata aranmaz. Bunun için `--karsilastir` daha uygundur.
  - Logda INFO ve DEBUG yoksa trafik bilinmez ve yalnızca en çok 32 dakikalık yükselişlere bakılır; 8 dakikadan uzun
    dilimlerde hiç aranmaz. Benzetimde böyle olayların 1 ve 5 dakikalık dilimlerde %71–76'sı, 10 dakikalıkta %26'sı
    bulundu.
  - INFO yazmayan, hataları mesaiyle birlikte başlayan bir uygulamanın sabahı bir günlük bir logda olay gibi görünür:
    benzetimde günlerin %68–73'ünde güçlü bir artış yazıldı (süren artışlar eklenmeden önce de %33–73'ünde). Bir
    haftalık loglarda her gün yinelendiği görüldü ve hiç yazılmadı.
  - Kayıtları kümeler hâlinde gelen kalıplarda güçlü denenlerin dörtte biri (10 dakikalık dilimlerde %30'u) gerçek bir
    olay değildi; gerçek olayların da yarısına yakını bulunmadı.
  - Aynı gün birbirine yakın birkaç uzun olay birbirinin "olağan"ı olabilir: 100 dakikalık üç olaydan 1 ve 5 dakikalık
    dilimlerde %99 ve %92'si, 10 dakikalıkta yalnızca %2'si bulundu.
- Kayıtlarını toplu yazan kalıplar her seferinde artış sayılabilir: her çalıştığında 6–8
  uyarı yazan saatlik bir iş, dakikalık dilimlerde günde 24 artış verir. Medyan ve MAD
  düzenli tekrarı tanımaz; [`--duzenli`](#düzenli-tekrarlayan-hatalar) tanır.
- Artışların [güçlü ve zayıf](karsilastirma-ve-ani-artis.md#güçlü-ve-zayıf-artışlar) etiketi bir tahmindir,
  yapay loglarla ayarlandı. Kayıtları zaten kümeler hâlinde gelen bir kalıpta, o kümelerin yüksekliğindeki
  gerçek bir olay zayıf yazılır (benzetimde üçte biri, sert dalgalarda yarıdan çoğu); seyrek olarak olağan bir
  sıçrama da güçlü yazılabilir. Birkaç günde bir yinelenen bir iş kısa bir logda alışkanlık olarak tanınmaz.
  Uzun süren bir olayın kesilip yeniden başlayan sonraki parçaları, olayın kendi düzeyine alışıldığı için zayıf
  yazılır; başı güçlüdür, olayın bütünü ayrıca süren bir artış olarak yazılabilir. Etiket kayıtların tamamına
  bakılarak verilir: canlı izlemede log büyüdükçe değişebilir.
- Normalde görülmeyen bir hata, bir dilimde en az 6 kaydı olunca artış sayılır; daha küçük
  patlamalar kaçabilir.
- Sayılar tam sayı olduğu için MAD da kaba adımlarla değişir ve dakikada birkaç kayıt yazan
  kalıplarda gerçek dalgalanmayı küçük gösterebilir. Benzetimde, dakikada ortalama 3–5 kayıt
  yazan düzenli bir kalıp 1 dakikalık dilimlerle günde 5–8 tesadüfi artış verdi; dakikada 1
  kayda kadar olan kalıplarda bu sayı 0,1 civarında kaldı.
- Dilimler saate göre hizalandığı için logun ilk ve son dilimi kısmi olabilir: log 16:07'de
  başlıyorsa 16:00–16:10 dilimi yalnızca 3 dakikayı kapsar ve oradaki bir artış daha az
  kayıtla görünür.
- Arka arkaya iki olay, aradaki dilimlerde sayı olağana inmezse tek bir artış olarak
  görünür.

## Düzenli tekrarlayan hatalar

- `--duzenli` en az üç tur ister: her gece çalışan bir iş için üç günlük, haftada bir çalışan için üç haftalık log. Aylık
  işler aranmaz.
- Bir satırın çalışmalarının yarısından azı düzenliyse düzen yazılmaz: çoğu gelişigüzel gelen bir hatanın içindeki iş
  görünmez. Günde iki ayrı saatte çalışan bir işin yalnızca bir saati yazılır (`kayıtlardaki payı %50`), daha çok ayrı
  saatte çalışan bir iş bulunmayabilir. Saati eşit bölmeyen aralıklar (`*/7`) sabit aralık olarak görünür: `yaklaşık 7 dk
  arayla`.
- Her çalışmasında uzun süre (dönemin onda birinden, her gece çalışan bir işte 2,4 saatten çok) ve sık yazan bir iş
  bulunmaz: kayıtları, o saatte açılan bir sitedeki sık bir hatanınkine benzer. Yapay loglarda her gece 2.000 kaydı 5–10
  saniyede bir yazan iş hiç bulunmadı ([ölçümler](karsilastirma-ve-ani-artis.md#yöntem-nasıl-sınandı)).
- Tersine, yalnızca belli saatlerde gelen her hata düzenli görünebilir: her öğlen aynı kişinin elle yaptığı bir aktarım da
  bir düzendir. Rapor saati söyler; o saatte neyin çalıştığını log göstermez.
- Saatler logdakilerdir. Log UTC, iş yerel saatle kuruluysa yaz saati değişince iş bir saat kayar; değişimi içeren bir
  logda düzenin yalnızca bir yanı görünebilir: `4 turda 4 kez; kayıtlardaki payı %57`.
- `turda` ve `kez` sayıları bir eksik olabilir: gelişigüzel bir kayıt ilk ya da son çalışmadan hemen önce geldiyse o tur
  sayılmaz. `kayıtlardaki payı`, işin çalışmaları sürerken gelen gelişigüzel kayıtları da içerir.
- Kayıt sütunları 64 MB'ı geçen loglarda (on milyonlarca kayıt) sonraki kayıtlar dakika dakika özetlenir. Orada dakikada bir
  ya da daha sık gelen bir düzen kaçabilir.

## Log kalitesi

- `--kalite` yalnızca logda iz bırakan eksikleri sayar. Boş bir `catch` bloğunda yutulan istisna ya da hiç yazılmamış bir
  kayıt görünmez; logun içindeki sessiz saatler aranmaz.
- Eksik bilgi her zaman bir kusur değildir: oturum açmamış bir ziyaretçinin hatasında kullanıcı, framework'ün kendi
  istisnasında uygulama kodu olmaz.
- Kapsam, sonraki logun bu loga benzediğini varsayar. Yeni bir sürüm, başka saatler ya da iki katına çıkan trafik için
  geçerli değildir: benzetimde, sonraki logda sıklıklar iki kat değişince üst sınır logların %14'ünde aşıldı.
- Hata türlerinin birbirinden bağımsız geldiği de varsayılır. Veritabanı durunca 40 ayrı hata yazan bir uygulamada üst sınır
  logların %14,5'inde aşıldı.
- Logun sekizde birinden uzun süren bir olay (bir günlük logda 3 saatten uzun) yinelenmiş sayılır; öyle olaylar çoksa
  kestirim eksik kalır. Birbirine yakın iki ayrı olay ise tek olay sayılır; kestirim biraz fazla çıkar.
- Türler tablonun satırlarıdır: aynı satırda birleşmiş iki farklı hata tek tür, iki satıra bölünmüş bir hata iki tür sayılır.
- `--seviye` ile süzülen raporda logun uzunluğu ölçülürken uçlardaki aykırı kayıtlar ayrılamaz; aylar öncesinden kalmış tek
  bir kayıt süreyi uzatır ve hataların çoğu "tek seferde" görünür.

## Arayüz dili

- Logun içeriği çevrilmez: Türkçe bir logun mesajları İngilizce raporda da Türkçedir.
- JSON'un alan adları ve yer tutucuları her dilde İngilizcedir (`patterns`, `<NUM>`); bilerek:
  JSON'u okuyan betikler dile bağlı olmasın.
- Yalnızca İngilizce ve Türkçe vardır; dil ortamın yerel ayarından (`LANG`) seçilmez, Türkçe
  ayarlı bir sistemde de varsayılan İngilizcedir. `VEYLOG_LANG=tr` (ya da `VEYLOG_DIL=tr`)
  kalıcı bir seçimdir.

## Terminal

- Etkileşimli arayüz (`--arayuz`) karşılaştırma, ani artış, tam yığın izi ve grafik göstermez.
  Standart girdiden okuyamaz, klavye oradadır; `--izle` ile yalnızca normal bir dosyayı izler.
- Canlı arayüzde seçili satır kalıbı ve parmak iziyle tanınır. Yeni kayıtlar kalıbı
  genelleştirirse (`Kullanıcı Ayşe` → `Kullanıcı <*>`) bu başka bir satır sayılır: seçim yerine
  gelen satıra geçer, açık ayrıntı kapanır.
- Arayüz açıkken program dışarıdan öldürülürse (`kill`) terminal ham kipte kalabilir; `reset`
  düzeltir. Pencere kapanınca program da biter; `SIGHUP` yok sayılıyorsa (`nohup`) bitmeyip
  işlemciyi meşgul eder (Crossterm 0.29'un okuma döngüsü). Ctrl+C, hata ve panikte terminal
  kendiliğinden eski haline döner.
- Yazı yönünü değiştiren ve görünmeyen Unicode karakterleri (ör. U+202E, "Trojan Source")
  bütün biçimlerde kaçılır ([hangileri](nasil-calisir.md#terminal-güvenliği)). ZWJ ve ZWNJ
  (U+200D, U+200C) olduğu gibi kalır: emojilerde ve Farsça gibi yazılarda gereklidirler.
  Görünmedikleri için yalnızca bunlarla ayrılan iki mesaj raporda aynı görünebilir. Bir
  emojinin ardındaki U+FE0F de olduğu gibi kalır.
- Kaçılan karakterlerden bazılarının dürüst metinde de işi vardır; orada da `\u{…}` diye
  yazılırlar: isteğe bağlı kısa çizgi (U+00AD), Moğolca ve Japonca biçim seçiciler, İngiltere,
  İskoçya ve Galler bayraklarının etiket karakterleri, Arapça sayı ve ayet işaretleri
  (U+0600–U+0605, U+06DD; bunlar görünür, ama Unicode'da öteki biçim karakterleriyle aynı
  kategoridedir). Boşluk gibi görünen karakterler (U+00A0, U+2800) kaçılmaz.
