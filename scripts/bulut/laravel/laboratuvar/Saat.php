<?php

namespace Laboratuvar;

use DateTimeZone;
use Illuminate\Log\Logger;
use Monolog\JsonSerializableDateTimeImmutable;
use Monolog\LogRecord;

/** Kayıtların saatini kurgusal saate alır; kalan her şey Monolog'un yazdığı gibidir. */
final class Saat
{
    public function __invoke(Logger $gunluk): void
    {
        $gunluk->getLogger()->pushProcessor(function (LogRecord $kayit): LogRecord {
            $an = new JsonSerializableDateTimeImmutable(true, new DateTimeZone('UTC'));

            $an = $an->setTimestamp(Durum::$zaman)->modify('+'.random_int(0, 999_999).' microseconds');

            return $kayit->with(datetime: $an);
        });
    }
}
