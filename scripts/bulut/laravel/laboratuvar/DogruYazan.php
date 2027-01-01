<?php

namespace Laboratuvar;

use Monolog\Handler\AbstractProcessingHandler;
use Monolog\LogRecord;

/** Her log kaydı için bir satır: doğru grubu, seviyesi ve doğru kalıbı. */
final class DogruYazan extends AbstractProcessingHandler
{
    protected function write(LogRecord $kayit): void
    {
        Durum::$yazilan++;
        // `Log::error($istisna)`: mesaj istisnanın metnidir; sınıf, dosya ve yığın izi ona ait değildir
        $nesne = '/^[\w\\\\]+: (.*) in \S+:\d+\nStack trace:\n#0 /s';
        $mesaj = preg_match($nesne, $kayit->message, $es) ? $es[1] : $kayit->message;
        $satir = json_encode([
            'grup' => Durum::$grup,
            'seviye' => $kayit->level->getName(),
            'sablon' => Durum::sablon($mesaj),
            'zaman' => Durum::$zaman,
            // Sürümün klasörü yalnızca istisnası olan kayıtlarda yazar
            'surum' => isset($kayit->context['exception']) ? basename(base_path()) : null,
        ], JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
        file_put_contents(getenv('LAB_CIKTI').'/dogru.jsonl', $satir."\n", FILE_APPEND | LOCK_EX);
    }
}
