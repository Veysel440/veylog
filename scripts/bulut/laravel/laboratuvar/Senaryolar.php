<?php

namespace Laboratuvar;

use App\Jobs\BildirimGonder;
use App\Jobs\FaturaGonder;
use App\Jobs\StokDus;
use App\Services\KargoServisi;
use Closure;
use Illuminate\Auth\GenericUser;
use Illuminate\Contracts\Http\Kernel;
use Illuminate\Contracts\Queue\ShouldQueue;
use Illuminate\Foundation\Application;
use Illuminate\Http\Request;
use Illuminate\Queue\WorkerOptions;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Auth;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Log;
use Illuminate\Support\Facades\Queue;
use Illuminate\Support\Facades\Redis;
use Illuminate\Support\Facades\Schema;
use PDO;
use RuntimeException;
use Throwable;

/** Her hatanın nasıl doğduğu. Hatayı Laravel, PHP ya da sürücü yazar; burada yalnızca yolu açılır. */
final class Senaryolar
{
    private const ADLAR = ['ayse', 'mehmet', 'zeynep', 'emre', 'elif', 'burak', 'deniz', 'selin', 'kerem', 'irem'];

    private const URUNLER = ['Kırmızı Kazak', 'Deri Cüzdan', 'Çelik Termos', 'Ahşap Raf', 'Yün Çorap', 'Masa Lambası'];

    public function __construct(private Application $app) {}

    /** @return array<string, Closure(): mixed> */
    public function tetikler(): array
    {
        return [
            // Veritabanı
            'vt-tablo-yok' => fn () => $this->iste('GET', "/kampanya/{$this->kod()}"),
            'vt-eposta-tekil' => fn () => $this->iste('POST', '/uye', $this->uye('ayse.kayitli@example.test')),
            'vt-musteri-yok' => fn () => $this->iste('POST', '/siparis', ['musteri' => $this->no(), 'tutar' => $this->tutar()]),
            'vt-telefon-bos' => fn () => $this->iste('PATCH', '/musteri/1/telefon', ['telefon' => null]),
            'vt-kolon-yok' => fn () => $this->iste('GET', '/rapor/'.Durum::degisken('2026-'.mt_rand(10, 12))),
            'vt-sku-tekil' => fn () => $this->dene(fn () => $this->urunAktar()),
            'vt-kilitli' => fn () => $this->kilitliyken(fn () => $this->iste('PATCH', '/musteri/1/telefon', ['telefon' => $this->no()])),
            'vt-in-listesi' => fn () => $this->iste('GET', "/kampanya/{$this->kod()}/urunler", [
                'urunler' => array_map(fn () => $this->no(), range(1, mt_rand(2, 9))),
            ]),
            'vt-rapor-baglanti' => fn () => $this->iste('GET', '/rapor/'.Durum::degisken('2026-'.mt_rand(10, 12)).'/arsiv'),
            // Redis
            'redis-oturum' => fn () => $this->iste('GET', "/musteri/{$this->no()}/oturum/{$this->onalti(40)}"),
            'redis-dolu' => fn () => $this->dene(fn () => Redis::connection('dolu')->set("sepet:{$this->no()}", $this->no())),
            'redis-onbellek' => fn () => $this->iste('GET', '/kur/'.Durum::degisken(['USD', 'EUR', 'GBP'][mt_rand(0, 2)])),
            'redis-salt-okunur' => fn () => $this->dene(fn () => Redis::connection('kopya')->del("sepet:{$this->no()}")),
            // Kuyruk
            'kuyruk-fatura' => fn () => $this->kuyruk(new FaturaGonder((int) $this->no()), 3),
            'kuyruk-asildi' => fn () => $this->kuyruk(new StokDus((int) $this->no(), 1), 1, fn () => DB::table('jobs')->update(['attempts' => 1])),
            'kuyruk-adres' => fn () => $this->kuyruk(new BildirimGonder(Durum::degisken($this->ad().'@@'.mt_rand(100, 999)), 'x'), 1),
            'kuyruk-sinif-yok' => fn () => $this->kuyruk(new StokDus((int) $this->no(), (int) Durum::degisken(mt_rand(2, 9))), 1, $this->sinifiKaldir(...)),
            // HTTP
            'http-tip' => fn () => $this->iste('GET', "/siparis/{$this->no()}/tutar/".['iki', 'uc'][mt_rand(0, 1)]),
            'http-null' => fn () => $this->iste('GET', "/siparis/{$this->no()}/fatura"),
            'http-url' => fn () => $this->iste('GET', "/siparis/{$this->no()}/yonlendir"),
            // Dış API'ler
            'api-kargo-500' => fn () => $this->iste('POST', "/siparis/{$this->no()}/kargo", ['adres' => 'Kurgu Sokak '.mt_rand(1, 99)]),
            'api-kargo-baglanti' => function () {
                config(['services.kargo.adres' => 'http://127.0.0.1:6389']);
                $this->iste('POST', "/siparis/{$this->no()}/kargo");
                config(['services.kargo.adres' => 'http://127.0.0.1:6390']);
            },
            'api-odeme-401' => fn () => $this->iste('POST', "/siparis/{$this->no()}/odeme", ['yol' => 'kart']),
            'api-odeme-502' => fn () => $this->iste('POST', "/siparis/{$this->no()}/odeme", ['yol' => 'havale']),
            'api-json' => fn () => $this->iste('POST', "/siparis/{$this->no()}/odeme", ['yol' => 'cuzdan']),
            'api-kur-zaman' => fn () => $this->dene(fn () => app(\App\Services\KurServisi::class)->sor('USD')),
            // PHP
            'php-sifir' => fn () => $this->iste('GET', "/siparis/{$this->no()}/taksit/0"),
            'php-anahtar' => fn () => $this->iste('GET', "/siparis/{$this->no()}/indirim", ['sepet' => ['tutar' => mt_rand(10, 900)]]),
            'php-enum' => fn () => $this->iste('GET', "/siparis/{$this->no()}/durum/".Durum::degisken(['iade', 'iptal', 'bekliyor'][mt_rand(0, 2)])),
            'php-bellek' => fn () => $this->altSurec('rapor:buyuk', ['LAB_BOY' => (string) mt_rand(900_000, 1_400_000)]),
            'php-sure' => fn () => $this->altSurec('rapor:uzun'),
            // Mail
            'posta-baglanti' => fn () => $this->iste('POST', '/uye', $this->uye($this->eposta())),
            'posta-alici' => fn () => $this->kuyruk(new BildirimGonder($this->eposta(), 'x', 'reddeden'), 1),
            // Dosya sistemi
            'dosya-makbuz-yok' => fn () => $this->iste('GET', "/odeme/{$this->no()}/makbuz"),
            'dosya-gece-raporu' => fn () => $this->zamanlayici('dosya-gece-raporu'),
            // Zamanlayıcı
            'zaman-stok-sorgu' => fn () => $this->zamanlayici('zaman-stok-sorgu', 'zaman-stok-komut'),
            'zaman-nabiz' => fn () => $this->zamanlayici('zaman-nabiz'),
            'zaman-aktarim' => function () {
                config(['magaza.tedarik' => array_map(fn () => (int) $this->no(), range(1, 10))]);
                $this->zamanlayici('zaman-aktarim');
            },
            // Dağıtım
            'dagitim-sinif' => fn () => $this->iste('GET', "/kampanya/{$this->kod()}/motor"),
            'dagitim-kolon' => fn () => $this->iste('GET', "/siparis/{$this->no()}/kargo-firmasi"),
            'dagitim-gorunum' => fn () => $this->iste('GET', "/siparis/{$this->no()}/ozet"),
            'dagitim-baglama' => fn () => $this->iste('GET', '/rapor/2026-10/teslim'),
            // Uygulamanın kendi log çağrıları
            'log-odeme-ret' => fn () => Log::error('Ödeme reddedildi: kart limiti yetersiz', [
                'siparis' => (int) $this->no(), 'tutar' => $this->tutar(), 'kart' => $this->gizli('4111 1111 1111 '.mt_rand(1000, 9999)),
            ]),
            'log-istisna-metni' => fn () => $this->yakala(
                fn () => app(KargoServisi::class)->kaydet((int) $this->no(), ''),
                fn (Throwable $hata) => Log::error('Kargo kaydı açılamadı: '.$hata->getMessage()),
            ),
            'log-nesne' => fn () => $this->yakala(
                fn () => throw new RuntimeException("Stok kaydı {$this->no()} okunamadı"),
                fn (Throwable $hata) => Log::error($hata),
            ),
            'log-dizi' => fn () => Log::warning('Beklenmeyen sepet: '.print_r(['musteri' => (int) $this->no(), 'urunler' => ['A' => 1]], true)),
            'log-stok-az' => fn () => Log::warning(Durum::degisken($this->urun())." stoğu azaldı: {$this->kucuk()} adet kaldı", ['urun_id' => mt_rand(1, 400)]),
            'log-stok-eksi' => fn () => Log::critical("Stok eksiye düştü: ürün {$this->no()}"),
            'log-sablon' => fn () => Log::warning('{alici} adresine {deneme}. kez mail gönderilemedi', ['alici' => $this->eposta(), 'deneme' => $this->kucuk()]),
            'log-json' => fn () => Log::error('Ödeme yanıtı anlaşılamadı: '.json_encode(['no' => (int) $this->no(), 'jeton' => $this->gizli('tok_'.$this->onalti(24))])),
            'log-iz' => fn () => $this->yakala(
                fn () => throw new RuntimeException("Sepet {$this->no()} boş"),
                fn (Throwable $hata) => Log::error($hata->getMessage(), $hata->getTrace()),
            ),
            'log-acil' => fn () => Log::emergency('Ödeme altyapısı kapalı, satış durduruldu'),
            // Kapalı set: depo ve üyelik
            'kv-sayim' => fn () => $this->iste('POST', '/depo/sayimda', ['girdi' => [array_map(fn () => (int) $this->no(), range(1, mt_rand(2, 12)))]]),
            'kv-koli' => fn () => $this->iste('POST', '/depo/koliKapat', ['girdi' => [array_map(fn () => $this->uuid(), range(1, mt_rand(1, 6)))]]),
            'kv-etiket' => fn () => $this->iste('POST', '/depo/etiketler', ['girdi' => [array_map(fn () => Durum::degisken('RAF-'.mt_rand(100, 999)), range(1, mt_rand(2, 5)))]]),
            'kv-kupon' => fn () => $this->iste('POST', '/uyelik/kupon', ['girdi' => [$this->kod()]]),
            'kv-puan' => fn () => $this->iste('POST', '/uyelik/puan', ['girdi' => [$this->kod()]]),
            'kv-dogum-gunu' => fn () => $this->iste('POST', '/uyelik/dogumGunu', ['girdi' => [(int) $this->no()]]),
            'kv-dil' => fn () => $this->iste('POST', '/uyelik/dilTercihi', ['girdi' => [(int) $this->no()]]),
            'kd-raf' => fn () => $this->iste('POST', '/depo/rafaKoy', ['girdi' => [(int) $this->no(), (int) $this->no()]]),
            'kd-hacim' => fn () => $this->iste('POST', '/depo/hacim', ['girdi' => [['en' => 3, 'boy' => mt_rand(4, 90)]]]),
            'kd-teslim-alan' => fn () => $this->iste('POST', '/depo/teslimAlan', ['girdi' => [null]]),
            'kd-sayan' => fn () => $this->iste('POST', '/depo/sayimYapan', ['girdi' => [null]]),
            'kd-koli-sifir' => fn () => $this->iste('POST', '/depo/koliAgirligi', ['girdi' => [mt_rand(10, 900), 0]]),
            'kd-palet-sifir' => fn () => $this->iste('POST', '/depo/paletYuksekligi', ['girdi' => [mt_rand(10, 900), 0]]),
            'kd-seviye' => fn () => $this->iste('POST', '/uyelik/seviye', ['girdi' => [mt_rand(10, 900)]]),
            'ka-takip' => fn () => $this->iste('POST', '/depo/takip', ['girdi' => [(int) $this->no()]]),
            'kz-sepet' => fn () => $this->zamanlayici('kz-sepet-is', 'kz-sepet'),
            'kl-tukendi' => fn () => Log::warning(Durum::degisken($this->birinden(['Keten Gömlek', 'Bambu Havlu', 'Cam Sürahi', 'Bakır Cezve', 'Ceviz Sehpa', 'Pamuklu Uzun Kollu Tişört', 'Sabun'])).' tükendi, tedarikçiye haber verildi', ['urun_id' => mt_rand(1, 400)]),
            'kl-sehir' => fn () => Log::error(Durum::degisken($this->birinden(['İzmir', 'Ankara', 'Bursa', 'Adana', 'Konya', 'Samsun', 'Van', 'Trabzon']))." deposu {$this->kucuk()} dakikadır yanıt vermiyor"),
            'kl-iade' => fn () => Log::info("İade talebi onaylandı: sipariş {$this->no()}"),
            'kl-indirim' => fn () => Log::info("İndirim talebi onaylandı: sipariş {$this->no()}"),
            'kl-iptal' => fn () => Log::info("İptal talebi onaylandı: sipariş {$this->no()}"),
            'kl-kota' => fn () => Log::critical('SMS kotası bitti, doğrulama kodları gönderilemiyor'),
            'kl-bakiye' => fn () => Log::notice("Müşteri {$this->no()} için bakiye {$this->tutar()} TL olarak düzeltildi"),
            'kb-sepet' => fn () => Log::info("Sepet {$this->no()} güncellendi", ['adet' => mt_rand(1, 9)]),
            'kb-toplu-sorgu' => fn () => Log::debug('select * from "urunler" where "id" in ('.implode(', ', array_map(fn () => $this->no(), range(1, mt_rand(1, 15)))).')', ['sure_ms' => mt_rand(1, 90) / 10]),
            'kb-fatura' => fn () => Log::info("Fatura {$this->no()} kesildi, tutar {$this->tutar()} TL"),
            // Olağan akış
            'bilgi-giris' => fn () => Log::info("Kullanıcı {$this->no()} giriş yaptı", ['ip' => $this->ip()]),
            'bilgi-cikis' => fn () => Log::info("Kullanıcı {$this->no()} çıkış yaptı"),
            'bilgi-odeme' => fn () => Log::info("Ödeme alındı: sipariş {$this->no()}, tutar {$this->tutar()} TL"),
            'bilgi-siparis' => fn () => $this->iste('POST', '/siparis', ['musteri' => 1, 'tutar' => $this->tutar()]),
            'bilgi-kargo' => fn () => Log::info("{$this->onalti(12)} numaralı gönderi yola çıktı"),
            'bilgi-sorgu' => fn () => Log::debug("select * from \"siparisler\" where \"id\" = {$this->no()} limit 1", ['sure_ms' => mt_rand(1, 90) / 10]),
        ];
    }

    /** Veritabanını kurar; her sette aynıdır. */
    public function hazirla(): void
    {
        foreach (['jobs', 'siparisler', 'faturalar', 'urunler', 'musteriler'] as $tablo) {
            Schema::dropIfExists($tablo);
        }
        Schema::create('musteriler', function ($t) {
            $t->id();
            $t->string('ad');
            $t->string('eposta')->unique();
            $t->string('parola');
            $t->string('telefon');
        });
        Schema::create('urunler', function ($t) {
            $t->id();
            $t->string('sku')->unique();
            $t->integer('stok');
        });
        Schema::create('siparisler', function ($t) {
            $t->id();
            $t->foreignId('musteri_id')->constrained('musteriler');
            $t->decimal('tutar', 12, 2);
        });
        Schema::create('faturalar', function ($t) {
            $t->id();
            $t->foreignId('siparis_id');
        });
        Schema::create('jobs', function ($t) {
            $t->id();
            $t->string('queue')->index();
            $t->longText('payload');
            $t->unsignedTinyInteger('attempts');
            $t->unsignedInteger('reserved_at')->nullable();
            $t->unsignedInteger('available_at');
            $t->unsignedInteger('created_at');
        });
        DB::table('musteriler')->insert(['ad' => 'Ayşe', 'eposta' => 'ayse.kayitli@example.test', 'parola' => 'x', 'telefon' => '0']);
        DB::table('urunler')->insert(['sku' => 'KZK-100', 'stok' => 5]);
    }

    /** Gerçek HTTP çekirdeğinden geçen bir istek; oturum açmış kurgusal bir kullanıcıyla. */
    private function iste(string $yontem, string $yol, array $girdi = []): void
    {
        Auth::setUser(new GenericUser(['id' => mt_rand(1, 900)]));
        $cekirdek = $this->app->make(Kernel::class);
        $istek = Request::create($yol, $yontem, $girdi);
        $cekirdek->terminate($istek, $cekirdek->handle($istek));
    }

    /** Uygulamanın bir istek ya da iş dışında çalışan parçası: hata Laravel'in yakalayıcısına düşer. */
    private function dene(Closure $is): void
    {
        $this->yakala($is, report(...));
    }

    private function yakala(Closure $is, Closure $hatada): void
    {
        try {
            $is();
        } catch (Throwable $hata) {
            $hatada($hata);
        }
    }

    private function kuyruk(ShouldQueue $is, int $deneme, ?Closure $once = null): void
    {
        DB::table('jobs')->delete();
        Queue::connection('database')->push($is);
        $once && $once();
        $isci = $this->app->make('queue.worker');
        foreach (range(1, $deneme) as $_) {
            $isci->runNextJob('database', 'default', new WorkerOptions(sleep: 0));
        }
    }

    /** Yeni sürümde adı değişen bir iş sınıfı: kuyrukta eskisi bekliyordur. */
    private function sinifiKaldir(): void
    {
        $yuk = DB::table('jobs')->value('payload');
        DB::table('jobs')->update(['payload' => str_replace(
            ['O:16:\"App\\\\Jobs\\\\StokDus\"', 'App\\\\Jobs\\\\StokDus'],
            ['O:18:\"App\\\\Jobs\\\\EskiStoku\"', 'App\\\\Jobs\\\\EskiStoku'],
            $yuk,
        )]);
    }

    private function urunAktar(): void
    {
        DB::table('urunler')->insert(['sku' => 'KZK-100', 'stok' => (int) $this->no()]);
    }

    /** Başka bir bağlantı yazma kilidini tutarken çalıştırır. */
    private function kilitliyken(Closure $is): void
    {
        $vt = DB::connection();
        $ayar = $vt->getConfig();
        if ($vt->getDriverName() === 'sqlite') {
            $oteki = new PDO('sqlite:'.$ayar['database']);
            $oteki->exec('BEGIN EXCLUSIVE');
        } else {
            $tur = $vt->getDriverName();
            $oteki = new PDO("{$tur}:host={$ayar['host']};port={$ayar['port']};dbname={$ayar['database']}", $ayar['username'], $ayar['password']);
            $oteki->beginTransaction();
            $oteki->exec("update musteriler set ad = 'kilit' where id = 1");
            $vt->statement($tur === 'mysql' ? 'set innodb_lock_wait_timeout = 1' : "set lock_timeout = '200ms'");
        }
        try {
            $is();
        } finally {
            $oteki->exec('ROLLBACK');
        }
    }

    /** `schedule:run`: komutlar kendi süreçlerinde çalışır, onların kaydı `$grup`undur. */
    private function zamanlayici(string $grup, ?string $sonraki = null): void
    {
        Durum::ortama($grup);
        Durum::$grup = $sonraki ?? $grup;
        Artisan::call('schedule:run');
        Durum::$grup = $grup;
    }

    /** Ölen bir süreç: bellek ya da süre sınırı aşılınca yalnızca PHP'nin kapanışında kayıt yazılır. */
    private function altSurec(string $komut, array $ortam = []): void
    {
        Durum::ortama(Durum::$grup);
        $surec = new \Symfony\Component\Process\Process([PHP_BINARY, 'artisan', $komut], base_path(), $ortam);
        $surec->run();
        Durum::$yazilan++;
    }

    /** @return array<string, string> */
    private function uye(string $eposta): array
    {
        return [
            'ad' => Durum::degisken(ucfirst($this->ad())),
            'eposta' => $eposta,
            'parola' => $this->gizli('$2y$12$'.$this->onalti(53)),
            'telefon' => $this->gizli(Durum::degisken('0555'.mt_rand(1_000_000, 9_999_999))),
        ];
    }

    private function no(): string
    {
        return Durum::degisken(mt_rand(1_000, 899_999));
    }

    private function kucuk(): string
    {
        return Durum::degisken(mt_rand(2, 9));
    }

    private function tutar(): string
    {
        return Durum::degisken(sprintf('%d.%02d', mt_rand(10, 4_999), mt_rand(0, 99)));
    }

    private function kod(): string
    {
        return Durum::degisken('YAZ'.mt_rand(10, 99));
    }

    /** @param non-empty-list<string> $secenekler */
    private function birinden(array $secenekler): string
    {
        return $secenekler[mt_rand(0, count($secenekler) - 1)];
    }

    private function uuid(): string
    {
        return Durum::degisken(sprintf('%08x-%04x-4%03x-a%03x-%012x', mt_rand(), mt_rand(0, 65535), mt_rand(0, 4095), mt_rand(0, 4095), mt_rand()));
    }

    private function ad(): string
    {
        return self::ADLAR[mt_rand(0, count(self::ADLAR) - 1)];
    }

    private function urun(): string
    {
        return self::URUNLER[mt_rand(0, count(self::URUNLER) - 1)];
    }

    private function eposta(): string
    {
        return $this->gizli(Durum::degisken($this->ad().mt_rand(1, 9_999).'@example.test'));
    }

    private function ip(): string
    {
        return $this->gizli('203.0.113.'.mt_rand(1, 254));
    }

    private function onalti(int $boy): string
    {
        $metin = '';
        while (strlen($metin) < $boy) {
            $metin .= dechex(mt_rand(0, 15));
        }

        return Durum::degisken($metin);
    }

    /** Hiçbir paylaşılabilir raporda görünmemesi gereken değer. */
    private function gizli(string $deger): string
    {
        file_put_contents(getenv('LAB_CIKTI').'/gizli.txt', $deger."\n", FILE_APPEND);

        return $deger;
    }
}
