<?php

namespace App\Http\Controllers;

use App\Contracts\RaporYazici;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Vite;

final class RaporController
{
    public function aylik(string $ay): mixed
    {
        return DB::select(<<<'SQL'
            select m.ad, sum(s.tutar) as toplam
            from siparisler s
            join musteriler m on m.id = s.musteri_id
            where s.kapanis_ayi = ?
            group by m.ad
            order by toplam desc
            SQL, [$ay]);
    }

    public function arsiv(string $ay): mixed
    {
        return DB::connection('rapor')->table('aylik_ozet')->where('ay', $ay)->first();
    }

    public function teslim(string $ay): mixed
    {
        return ['yazan' => app(RaporYazici::class)->yaz($ay), 'betik' => Vite::asset('resources/js/rapor.js')];
    }
}
