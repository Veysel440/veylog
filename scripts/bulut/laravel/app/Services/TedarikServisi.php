<?php

namespace App\Services;

use RuntimeException;

final class TedarikServisi
{
    /**
     * Okunamayan bir satır aktarımı durdurmaz; her biri ayrı yazılır.
     *
     * @param list<int> $satirlar
     */
    public function aktar(array $satirlar): void
    {
        foreach ($satirlar as $satir) {
            try {
                $this->oku($satir);
            } catch (RuntimeException $hata) {
                report($hata);
            }
        }
    }

    private function oku(int $satir): void
    {
        throw new RuntimeException("Tedarikçi satırı {$satir} okunamadı: fiyat boş");
    }
}
