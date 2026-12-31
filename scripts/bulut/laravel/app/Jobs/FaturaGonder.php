<?php

namespace App\Jobs;

use Illuminate\Contracts\Queue\ShouldQueue;
use Illuminate\Foundation\Queue\Queueable;
use RuntimeException;

final class FaturaGonder implements ShouldQueue
{
    use Queueable;

    public int $tries = 3;

    public function __construct(public int $fatura) {}

    public function handle(): void
    {
        throw new RuntimeException("Fatura {$this->fatura} için vergi numarası eksik");
    }
}
