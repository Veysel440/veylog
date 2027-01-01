<?php

namespace App\Services;

use Illuminate\Support\Facades\Http;

final class KargoServisi
{
    /** @return array<string, mixed> */
    public function kaydet(int $siparis, string $adres): array
    {
        $yanit = Http::baseUrl(config('services.kargo.adres'))
            ->timeout(5)
            ->post('/gonderi', ['siparis' => $siparis, 'adres' => $adres]);

        return $yanit->throw()->json();
    }
}
