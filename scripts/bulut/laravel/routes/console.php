<?php

use App\Jobs\StokDus;
use App\Services\TedarikServisi;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Facades\Schedule;
use Illuminate\Support\Facades\Storage;

Artisan::command('stok:esitle', function () {
    // SQLite tırnaklı bilinmeyen bir sütunu metin sayar; sorgu bu yüzden elle yazıldı
    DB::update('update urunler set stok = 0 where depo_kodu = ?', ['D1']);
});

Artisan::command('rapor:buyuk', function () {
    ini_set('memory_limit', '96M');
    $satirlar = [];
    while (true) {
        $satirlar[] = str_repeat('x', (int) env('LAB_BOY', 1_000_000));
    }
});

Artisan::command('rapor:uzun', function () {
    set_time_limit(1);
    while (true) {
        hash('sha256', 'rapor');
    }
});

Artisan::command('sepet:temizle', function () {
    DB::delete('delete from eski_sepetler where gun < ?', [30]);
});

// Zamanlanmış işler: stok eşitleme, gece raporu, yoklama, sepet temizliği, tedarikçi aktarımı
$rapor = fn () => Schedule::call(function () {
    Storage::disk('arsiv')->writeStream('gunluk/'.now()->toDateString().'.csv', fopen('php://temp', 'r'));
})->name('gunluk-rapor');
$nabiz = fn () => Schedule::call(function () {
    Http::get('http://127.0.0.1:6393/nabiz')->throw();
})->name('nabiz');
if (env('LAB_SET') === 'ayar') {
    Schedule::command('stok:esitle')->hourlyAt(7);
}
if (env('LAB_SET') === 'son') {
    $rapor()->dailyAt('03:02');
    $nabiz()->everyFiveMinutes();
}
if (env('LAB_SET') === 'kapali') {
    Schedule::command('sepet:temizle')->everySixHours(20);
}
if (env('LAB_SET') === 'duzen') {
    // Hiçbir dakikada iki iş birden çalışmaz: her çalışma yalnızca kendi hatasını yazar
    Schedule::command('stok:esitle')->hourlyAt(17);
    $nabiz()->cron('5-59/15 * * * *');
    Schedule::command('sepet:temizle')->cron('40 */4 * * *');
    $rapor()->dailyAt('04:32');
    Schedule::call(function () {
        app(TedarikServisi::class)->aktar(config('magaza.tedarik'));
    })->name('tedarik')->dailyAt('02:11');
}
