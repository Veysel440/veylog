<?php

$kok = env('LAB_CIKTI').'/depo';

return [
    'default' => 'makbuz',
    'disks' => [
        'makbuz' => ['driver' => 'local', 'root' => $kok.'/makbuz', 'throw' => true],
        // Kökü bir dosyadır: içine hiçbir şey yazılamaz
        'arsiv' => ['driver' => 'local', 'root' => $kok.'/arsiv-dosyasi', 'throw' => true],
    ],
];
