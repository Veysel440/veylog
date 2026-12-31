<?php

namespace App\Http\Controllers;

use App\Mail\Hosgeldin;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Mail;
use Illuminate\Support\Facades\Redis;

final class MusteriController
{
    public function kaydet(Request $istek): mixed
    {
        DB::table('musteriler')->insert([
            'ad' => $istek->input('ad'),
            'eposta' => $istek->input('eposta'),
            'parola' => $istek->input('parola'),
            'telefon' => $istek->input('telefon'),
        ]);
        Mail::to($istek->input('eposta'))->send(new Hosgeldin($istek->input('ad')));

        return ['tamam' => true];
    }

    public function telefon(Request $istek, int $no): mixed
    {
        return DB::table('musteriler')->where('id', $no)->update(['telefon' => $istek->input('telefon')]);
    }

    public function oturum(int $no, string $anahtar): mixed
    {
        return Redis::connection()->get("oturum:{$no}:{$anahtar}");
    }
}
