<?php

namespace Laboratuvar;

/** Şu an hangi hata, hangi kurgusal saatte üretiliyor ve mesajında neler değişken. */
final class Durum
{
    /** Yazılacak kayıtların doğru grubu. */
    public static string $grup = 'beklenmeyen';

    /** Kurgusal saat (UTC, saniye). */
    public static int $zaman = 0;

    /** Bu olayda yazılan kayıt sayısı. */
    public static int $yazilan = 0;

    /** @var array<string, true> mesajda geçebilecek değişken değerler */
    private static array $degiskenler = [];

    /** Alt süreçler (zamanlanmış komut, ölen süreç) durumu ortam değişkenlerinden alır. */
    public static function ortamdan(): void
    {
        self::$grup = getenv('LAB_GRUP') ?: self::$grup;
        self::$zaman = (int) getenv('LAB_ZAMAN') ?: Takvim::BASLANGIC;
        $degerler = array_filter(explode("\n", getenv('LAB_DEGERLER') ?: ''));
        self::$degiskenler = array_fill_keys($degerler, true);
    }

    public static function ortama(string $grup): void
    {
        $degerler = implode("\n", array_keys(self::$degiskenler));
        foreach (['LAB_GRUP' => $grup, 'LAB_ZAMAN' => self::$zaman, 'LAB_DEGERLER' => $degerler] as $ad => $deger) {
            putenv("{$ad}={$deger}");
            $_ENV[$ad] = $_SERVER[$ad] = (string) $deger;
        }
    }

    public static function basla(string $grup, int $zaman): void
    {
        [self::$grup, self::$zaman, self::$yazilan, self::$degiskenler] = [$grup, $zaman, 0, []];
    }

    /** Değeri değişken olarak kaydeder ve geri verir. */
    public static function degisken(string|int $deger): string
    {
        self::$degiskenler[(string) $deger] = true;

        return (string) $deger;
    }

    /**
     * Doğru kalıp: değişkenlerin yerine `<*>`. Geçen süreyi cURL, istenen belleği PHP, siparişin
     * numarasını veritabanı verir; onlar yerlerinden tanınır.
     */
    public static function sablon(string $mesaj): string
    {
        $degerler = array_map(strval(...), array_keys(self::$degiskenler));
        usort($degerler, fn ($a, $b) => strlen($b) <=> strlen($a));
        $secenekler = array_map(fn ($deger) => preg_quote($deger, '/'), $degerler);
        array_unshift($secenekler, '(?<=after )\d+(?= m)', '(?<=allocate )\d+(?= bytes)', '(?<=Sipariş )\d+(?= kaydedildi)');
        $kalip = '/(?<![\pL\pN])(?:'.implode('|', $secenekler).')(?![\pL\pN])/u';

        return preg_replace($kalip, '<*>', $mesaj) ?? $mesaj;
    }
}
