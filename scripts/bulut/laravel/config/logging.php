<?php

use Laboratuvar\DogruYazan;
use Laboratuvar\Saat;
use Monolog\Formatter\JsonFormatter;
use Monolog\Handler\NullHandler;
use Monolog\Handler\StreamHandler;

// Aynı kayıtlar üç yere yazılır: Laravel'in satır biçimi, kapsayıcıların JSON biçimi ve doğru cevap
return [
    'default' => 'stack',
    'deprecations' => ['channel' => 'null', 'trace' => false],
    'channels' => [
        'stack' => [
            'driver' => 'stack',
            'channels' => ['satir', 'json', 'dogru'],
            'tap' => [Saat::class],
        ],
        'satir' => [
            'driver' => 'single',
            'path' => env('LAB_CIKTI').'/laravel.log',
            'replace_placeholders' => true,
        ],
        'json' => [
            'driver' => 'monolog',
            'handler' => StreamHandler::class,
            'handler_with' => ['stream' => env('LAB_CIKTI').'/laravel-json.log'],
            'formatter' => JsonFormatter::class,
        ],
        'dogru' => ['driver' => 'monolog', 'handler' => DogruYazan::class],
        'null' => ['driver' => 'monolog', 'handler' => NullHandler::class],
    ],
];
