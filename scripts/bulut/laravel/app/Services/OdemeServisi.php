<?php

namespace App\Services;

use Illuminate\Support\Facades\Http;

final class OdemeServisi
{
    /** @return array<string, mixed> */
    public function al(int $siparis, string $tutar, string $yol): array
    {
        $yanit = Http::baseUrl(config('services.odeme.adres'))
            ->withToken(config('services.odeme.jeton'))
            ->post("/odeme/{$yol}", ['siparis' => $siparis, 'tutar' => $tutar])
            ->throw();

        return json_decode($yanit->body(), true, 16, JSON_THROW_ON_ERROR);
    }
}
