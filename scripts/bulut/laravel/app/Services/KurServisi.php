<?php

namespace App\Services;

use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\Http;

final class KurServisi
{
    public function getir(string $birim): float
    {
        return Cache::store('redis')->remember("kur:{$birim}", 600, fn () => $this->sor($birim));
    }

    public function sor(string $birim): float
    {
        return (float) Http::timeout(0.2)
            ->get(config('services.kur.adres').'/kur', ['birim' => $birim])
            ->throw()
            ->json('kur');
    }
}
