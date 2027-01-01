<?php

namespace App\Services;

use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Http;
use RuntimeException;

final class DepoServisi
{
    public function rafaKoy(int $raf, int $urun): void
    {
        if ($raf > 0) {
            throw new RuntimeException("Raf {$raf} dolu, ürün {$urun} yerleştirilemedi");
        }
    }

    /** @param array<string, int> $koli */
    public function hacim(array $koli): int
    {
        return $koli['en'] * $koli['boy'] * $koli['yukseklik'];
    }

    /** İlk sürümde kullanılan hesap */
    public function koliAgirligi(int $agirlik, int $adet): int
    {
        return intdiv($agirlik, $adet);
    }

    public function teslimAlan(?object $kisi): string
    {
        return mb_strtoupper($kisi->ad);
    }

    public function sayimYapan(?object $kisi): string
    {
        return 'Sayan: '.$kisi->ad;
    }

    /** Yeni sürümde eklenen hesap */
    public function paletYuksekligi(int $yukseklik, int $kat): int
    {
        return 15 + intdiv($yukseklik, $kat);
    }

    /** @param list<int> $urunler */
    public function sayimda(array $urunler): mixed
    {
        return DB::table('sayim_kalemleri')->whereIn('urun_id', $urunler)->get();
    }

    /** @param list<string> $kodlar */
    public function koliKapat(array $kodlar): int
    {
        return DB::table('koliler')->whereIn('kod', $kodlar)->update(['acik' => 0]);
    }

    /** @param list<string> $etiketler */
    public function etiketler(array $etiketler): mixed
    {
        return DB::table('raf_etiketleri')->whereIn('etiket', $etiketler)->pluck('raf');
    }

    public function takip(int $gonderi): mixed
    {
        return Http::baseUrl(config('services.kargo.adres'))->get("/takip/{$gonderi}")->throw()->json();
    }
}
