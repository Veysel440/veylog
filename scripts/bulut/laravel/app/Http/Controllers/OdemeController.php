<?php

namespace App\Http\Controllers;

use App\Services\KurServisi;
use App\Services\OdemeServisi;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Storage;

final class OdemeController
{
    public function __construct(private OdemeServisi $odeme, private KurServisi $kurlar) {}

    public function al(Request $istek, int $no): mixed
    {
        return $this->odeme->al($no, $istek->input('tutar', '0'), $istek->input('yol', 'kart'));
    }

    public function makbuz(int $no): mixed
    {
        return Storage::disk('makbuz')->get("makbuzlar/{$no}.pdf");
    }

    public function kur(string $birim): mixed
    {
        return ['kur' => $this->kurlar->getir($birim)];
    }
}
