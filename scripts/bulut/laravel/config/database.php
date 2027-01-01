<?php

// Bağlanılamayan bir rapor veritabanı ile, istenen türde asıl veritabanı
return [
    'default' => env('LAB_VT', 'sqlite'),
    'connections' => [
        'sqlite' => [
            'driver' => 'sqlite',
            'database' => env('LAB_CIKTI').'/magaza.sqlite',
            'prefix' => '',
            'foreign_key_constraints' => true,
            'busy_timeout' => 1,
        ],
        'mysql' => [
            'driver' => 'mysql',
            'host' => '127.0.0.1',
            'port' => '3306',
            'database' => env('LAB_VT_AD', 'magaza'),
            'username' => 'root',
            'password' => env('LAB_VT_PAROLA', 'root'),
            'charset' => 'utf8mb4',
            'collation' => 'utf8mb4_unicode_ci',
            'prefix' => '',
            'strict' => true,
        ],
        'pgsql' => [
            'driver' => 'pgsql',
            'host' => '127.0.0.1',
            'port' => '5432',
            'database' => env('LAB_VT_AD', 'magaza'),
            'username' => 'postgres',
            'password' => env('LAB_VT_PAROLA', 'postgres'),
            'charset' => 'utf8',
            'prefix' => '',
            'search_path' => 'public',
            'sslmode' => 'prefer',
        ],
        'rapor' => [
            'driver' => 'mysql',
            'host' => '127.0.0.1',
            'port' => '3399',
            'database' => 'rapor',
            'username' => 'rapor',
            'password' => '',
            'charset' => 'utf8mb4',
            'prefix' => '',
        ],
    ],
    'migrations' => ['table' => 'migrations', 'update_date_on_publish' => true],
    'redis' => [
        'client' => 'phpredis',
        'options' => ['prefix' => 'magaza:'],
        'default' => ['host' => '127.0.0.1', 'port' => '6399', 'database' => 0, 'max_retries' => 0],
        'cache' => ['host' => '127.0.0.1', 'port' => '6399', 'database' => 1, 'max_retries' => 0],
        // Laboratuvarın sahte sunucusu: her komuta aynı Redis hatasıyla cevap verir
        'dolu' => ['host' => '127.0.0.1', 'port' => env('LAB_REDIS_DOLU', '6398'), 'database' => 0, 'max_retries' => 0],
        'kopya' => ['host' => '127.0.0.1', 'port' => env('LAB_REDIS_KOPYA', '6397'), 'database' => 0, 'max_retries' => 0],
    ],
];
