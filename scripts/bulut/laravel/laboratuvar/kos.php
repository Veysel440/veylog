<?php

// php laboratuvar/kos.php <set> <once|sonra>: takvimin yayından önceki ya da sonraki yarısını üretir.
// Çıktılar LAB_CIKTI klasörüne yazılır; hangi sürücüyle çalışılacağını LAB_VT söyler.

use Carbon\Carbon;
use Illuminate\Contracts\Console\Kernel;
use Illuminate\Support\Facades\DB;
use Laboratuvar\Durum;
use Laboratuvar\Senaryolar;
use Laboratuvar\Takvim;

require __DIR__.'/../vendor/autoload.php';

[, $set, $yari] = $argv;
$yalniz = getenv('LAB_YALNIZ') ?: null;
putenv("LAB_SET={$set}");
$_ENV['LAB_SET'] = $_SERVER['LAB_SET'] = $set;
$app = require __DIR__.'/../bootstrap/app.php';
$app->make(Kernel::class)->bootstrap();
$senaryolar = new Senaryolar($app);
if ($yari === 'once') {
    $senaryolar->hazirla();
}
$tablo = Takvim::tablo(__DIR__.'/../senaryolar.txt', $set);
$tetikler = $senaryolar->tetikler();
$beklenen = array_column($tablo, 'kayit', 'grup');
$olaylar = Takvim::olaylar($tablo);
$olay_sayisi = array_count_values(array_column($olaylar, 1));
$bozuk = [];
foreach ($olaylar as [$an, $grup, $sira]) {
    if (($an < Takvim::YAYIN) !== ($yari === 'once') || ($yalniz && ! preg_match("/{$yalniz}/", $grup))) {
        continue;
    }
    mt_srand(crc32("{$set}|{$grup}|{$sira}"));
    Carbon::setTestNow(Carbon::createFromTimestamp($an, 'UTC'));
    Durum::basla($grup, $an);
    $tetikler[$grup]();
    // Bir olay hep aynı sayıda kayıt bırakır; başka bir sayı laboratuvarın kendi hatasıdır
    $olay_basina = intdiv($beklenen[$grup], $olay_sayisi[$grup]);
    if (Durum::$yazilan !== $olay_basina) {
        $bozuk[$grup] = Durum::$yazilan." kayıt, {$olay_basina} bekleniyordu";
    }
}
DB::disconnect();
foreach ($bozuk as $grup => $neden) {
    fwrite(STDERR, "{$grup}: {$neden}\n");
}
exit($bozuk ? 1 : 0);
