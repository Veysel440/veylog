<?php

namespace App\Services;

final class SepetServisi
{
    public function tutar(int $siparis, int $adet): int
    {
        return $adet * 1250;
    }

    public function faturaNo(?object $fatura): string
    {
        return $fatura->kayit->numara();
    }

    /** @param array<string, mixed> $sepet */
    public function indirim(array $sepet): float
    {
        return $sepet['tutar'] * $sepet['indirim'] / 100;
    }

    public function taksit(int $tutar, int $taksit): int
    {
        return intdiv($tutar, $taksit);
    }
}
