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

            return $kayit->with(datetime: $an->setTimestamp(Durum::$zaman)->setMicrosecond(random_int(0, 999_999)));
        });
    }
}
