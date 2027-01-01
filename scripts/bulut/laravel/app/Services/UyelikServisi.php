<?php

namespace App\Services;

use Illuminate\Support\Facades\DB;

final class UyelikServisi
{
    public function kupon(string $kod): mixed
    {
        return DB::table('kuponlar')->where('kod', $kod)->first();
    }

    public function puan(string $kod): mixed
    {
        return DB::table('puanlar')->where('kod', $kod)->first();
    }

    // SQLite tırnaklı bilinmeyen bir sütunu metin sayar; bu iki sorgu bu yüzden elle yazıldı
    public function dogumGunu(int $no): mixed
    {
        return DB::selectOne('select dogum_gunu from musteriler where id = ?', [$no]);
    }

    public function dilTercihi(int $no): mixed
    {
        return DB::selectOne('select dil_tercihi from musteriler where id = ?', [$no]);
    }

    public function seviye(int $harcama): string
    {
        return $this->ad($harcama > 0 ? null : 'yeni');
    }

    private function ad(string $ad): string
    {
        return ucfirst($ad);
    }
}
