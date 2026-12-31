<?php

namespace App\Http\Controllers;

use App\Services\KampanyaMotoru;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

final class KampanyaController
{
    public function goster(string $kod): mixed
    {
        return DB::table('kampanyalar')->where('kod', $kod)->first();
    }

    public function urunler(Request $istek, string $kod): mixed
    {
        $urunler = array_map('intval', $istek->input('urunler', []));

        return DB::table('kampanya_urunleri')->whereIn('urun_id', $urunler)->where('acik', true)->get();
    }

    public function motor(string $kod): mixed
    {
        return (new KampanyaMotoru($kod))->sonuc();
    }
}
