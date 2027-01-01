<?php

namespace App\Http\Controllers;

use App\Services\DepoServisi;
use App\Services\UyelikServisi;
use Illuminate\Http\Request;

final class DepoController
{
    public function __construct(private DepoServisi $depo, private UyelikServisi $uyelik) {}

    public function depo(Request $istek, string $is): mixed
    {
        return ['sonuc' => $this->depo->{$is}(...$istek->input('girdi'))];
    }

    public function uyelik(Request $istek, string $is): mixed
    {
        return ['sonuc' => $this->uyelik->{$is}(...$istek->input('girdi'))];
    }
}
