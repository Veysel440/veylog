# Laravel laboratuvarı

`src/laravel_lab.rs` bu tablolardan yapay Laravel logları üretir ve okumadan rapora kadar bütün zinciri ölçer.
Gerçek kullanıcı verisi yoktur; adlar, adresler ve numaralar üretilir.

- `gelistirme.txt`: kurallar buna bakılarak değiştirilebilir.
- `degerlendirme.txt`: yalnızca sonucu ölçmek içindir. Bir kural ona bakılarak seçilmez.

Her satır bir hatadır, alanlar ` | ` ile ayrılır:

    aile | grup | seviye | sınıf(kod) | mesaj | uygulamadaki yeri | fırlatıldığı yer | önceki istisna

Aynı `grup` adını taşıyan kayıtlar aynı hatadır: aynı istisna, aynı mesaj kalıbı, uygulamada aynı yer. İstisnası
olmayan bir kayıtta (`-`) yalnızca mesaja bakılır. `{n}` gibi yer tutucular her kayıtta yeniden doldurulur; `\n`
mesajın içindeki satır sonudur.

Mesajlar kaynaklarından doğrulandı (28 Aralık 2026): Laravel 13.x
([QueryException](https://github.com/laravel/framework/blob/13.x/src/Illuminate/Database/QueryException.php),
[RequestException](https://github.com/laravel/framework/blob/13.x/src/Illuminate/Http/Client/RequestException.php),
[rotalar](https://github.com/laravel/framework/blob/13.x/src/Illuminate/Routing/AbstractRouteCollection.php),
[kuyruk](https://github.com/laravel/framework/tree/13.x/src/Illuminate/Queue)), Symfony Mailer, Flysystem 3 ve Monolog'un
[satır biçimi](https://github.com/Seldaek/monolog/blob/main/src/Monolog/Formatter/LineFormatter.php). PHP'nin, MySQL'in ve
Redis'in kendi mesajları bilinen biçimleriyle yazıldı, kaynaktan tek tek denetlenmedi.

## Bugünkü sonuç

10 tohum, set başına ~11 500 kayıt. Çift başına ölçülür: aynı satırdaki iki kayıt gerçekten aynı hata mı
(kesinlik), aynı hatanın iki kaydı aynı satırda mı (duyarlılık).

| Set | Biçim | Kesinlik | Duyarlılık | F1 |
|---|---|---:|---:|---:|
| geliştirme | satır | 0,9961 | 1,0000 | 0,9981 |
| geliştirme | JSON | 0,9856 | 1,0000 | 0,9927 |
| değerlendirme | satır | 0,9281 | 1,0000 | 0,9627 |
| değerlendirme | JSON | 0,9296 | 1,0000 | 0,9635 |

Hiçbir hata satırlara bölünmüyor. Aynı satırda toplanan farklı hatalar: HTTP durum kodları (404 ile 500), farklı
kuyruk işlerinin `MaxAttemptsExceededException`'ı, yığın izi olmayan JSON'da farklı modellerin
`ModelNotFoundException`'ı. Liste testte yazılıdır; düzelen ya da bozulan her şey testi düşürür.

    cargo test --bin veylog laravel_lab -- --nocapture
