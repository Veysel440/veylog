<?php

use App\Jobs\StokDus;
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

// Zamanlanmış işler: saatlik komut, gece raporu, beş dakikalık yoklama, sepet temizliği
if (env('LAB_SET') === 'ayar') {
    Schedule::command('stok:esitle')->hourlyAt(7);
}
if (env('LAB_SET') === 'son') {
    Schedule::call(function () {
        Storage::disk('arsiv')->writeStream('gunluk/'.now()->toDateString().'.csv', fopen('php://temp', 'r'));
    })->name('gunluk-rapor')->dailyAt('03:02');
    Schedule::call(function () {
        Http::get('http://127.0.0.1:6393/nabiz')->throw();
    })->name('nabiz')->everyFiveMinutes();
}
if (env('LAB_SET') === 'kapali') {
    Schedule::command('sepet:temizle')->everySixHours(20);
}
