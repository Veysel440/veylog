<?php

$smtp = fn (int $kapi) => [
    'transport' => 'smtp', 'scheme' => 'smtp', 'host' => '127.0.0.1', 'port' => $kapi,
    'username' => null, 'password' => null, 'timeout' => 3, 'local_domain' => 'magaza.test',
];

return [
    'default' => 'smtp',
    'mailers' => [
        // Kimse dinlemiyor
        'smtp' => $smtp(2599),
        // Laboratuvarın sahte sunucusu: her alıcıyı reddeder
        'reddeden' => $smtp((int) env('LAB_SMTP', 2525)),
    ],
    'from' => ['address' => 'magaza@example.test', 'name' => 'Mağaza'],
];
