<?php

namespace Laboratuvar;

use RuntimeException;

/** `senaryolar.txt`: hangi hata, kaç kez, ne zaman. Aynı tohum aynı takvimi verir. */
final class Takvim
{
    /** 19 Ekim 2026 Pazartesi 00:00 UTC; log yedi gün sürer. */
    public const BASLANGIC = 1_792_368_000;

    public const SURE = 7 * 86_400;

    /** Yeni sürümün yayına alındığı an: 23 Ekim 14:00. */
    public const YAYIN = self::BASLANGIC + 4 * 86_400 + 14 * 3_600;

    /** @return list<object{grup: string, kayit: int, zaman: string}> */
    public static function tablo(string $dosya, string $set): array
    {
        $satirlar = [];
        foreach (file($dosya, FILE_IGNORE_NEW_LINES) as $satir) {
            $alanlar = explode(' | ', $satir);
            if ($alanlar[0] === $set) {
                [, , $grup, , , $kayit, $zaman] = $alanlar;
                $satirlar[] = (object) ['grup' => $grup, 'kayit' => (int) $kayit, 'zaman' => $zaman];
            }
        }

        return $satirlar ?: throw new RuntimeException("{$set}: böyle bir set yok");
    }

    /** @return list<array{int, string, int}> (zaman, grup, sıra), zamana göre */
    public static function olaylar(array $tablo): array
    {
        $olaylar = [];
        foreach ($tablo as $satir) {
            if (str_starts_with($satir->zaman, 'ile ')) {
                continue;
            }
            mt_srand(crc32($satir->grup));
            $sira = 0;
            foreach (explode(', ', $satir->zaman) as $parca) {
                foreach (self::anlar(explode(' ', $parca), $satir->kayit) as $an) {
                    $olaylar[] = [$an, $satir->grup, $sira++];
                }
            }
        }
        sort($olaylar);

        return $olaylar;
    }

    /** @return list<int> */
    private static function anlar(array $parca, int $kayit): array
    {
        $rastgele = fn (int $adet, int $bas, int $son) => array_map(fn () => mt_rand($bas, $son - 1), range(1, $adet));
        $bitis = self::BASLANGIC + self::SURE;
        switch ($parca[0]) {
            case 'dagilmis':
                return $rastgele((int) $parca[1], self::BASLANGIC, $bitis);
            case 'once':
                return $rastgele((int) $parca[1], self::BASLANGIC, self::YAYIN);
            case 'sonra':
                return $rastgele((int) $parca[1], self::YAYIN + 90, $bitis);
            case 'artis':
                $bas = self::an($parca[2]);

                return $rastgele((int) $parca[1], $bas, $bas + 60 * (int) $parca[3]);
            case 'mesai':
                // Hafta içi 09:00-18:00; log pazartesi başlar
                return array_map(
                    fn (int $an) => $an + 86_400 * mt_rand(0, 4),
                    $rastgele((int) $parca[1], self::BASLANGIC + 9 * 3_600, self::BASLANGIC + 18 * 3_600),
                );
            case 'arayla':
                // Bitince bekleyip yeniden çalışan bir döngü: saate bağlı değildir, her turda biraz kayar
                $an = self::BASLANGIC + mt_rand(0, 3_599);
                $anlar = [];
                while (count($anlar) < (int) $parca[1]) {
                    $anlar[] = $an;
                    $an += 60 * (int) $parca[2] + mt_rand(0, (int) $parca[3]);
                }

                return $anlar;
            case 'her':
                $aralik = 60 * (int) $parca[1];
                $bas = isset($parca[3]) ? self::an($parca[3]) : self::BASLANGIC;
                $son = isset($parca[4]) ? self::an($parca[4]) : $bitis;
                $anlar = range($bas + 60 * (int) $parca[2], $son - 1, $aralik);
                // Kimi çalışma başarılıdır; hangileri tohumdan
                shuffle($anlar);

                return array_map(fn (int $an) => $an + mt_rand(0, 3), array_slice($anlar, 0, $kayit));
        }
        throw new RuntimeException("zaman anlaşılmadı: {$parca[0]}");
    }

    /** `2g11:20`: ikinci günün (ilk gün 0) 11:20'si. */
    private static function an(string $metin): int
    {
        sscanf($metin, '%dg%d:%d', $gun, $saat, $dakika);

        return self::BASLANGIC + $gun * 86_400 + $saat * 3_600 + $dakika * 60;
    }
}
