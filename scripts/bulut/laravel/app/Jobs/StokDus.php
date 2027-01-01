<?php

namespace App\Jobs;

use Illuminate\Contracts\Queue\ShouldQueue;
use Illuminate\Foundation\Queue\Queueable;
use Illuminate\Support\Facades\DB;

final class StokDus implements ShouldQueue
{
    use Queueable;

    public int $tries = 1;

    public function __construct(public int $urun, public int $adet) {}

    public function handle(): void
    {
        DB::table('urunler')->where('id', $this->urun)->decrement('stok', $this->adet);
    }
}
