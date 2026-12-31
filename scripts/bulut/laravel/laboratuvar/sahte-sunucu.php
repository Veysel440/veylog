<?php

// Dış hizmetlerin yerine geçen sunucu: kargo, ödeme, kur, Redis ve SMTP. Hepsi yalnızca 127.0.0.1'i
// dinler ve hep aynı hatayı verir. Sahte olan yalnızca karşı taraftır; hatayı yazan istemci gerçektir.

$redis = fn (string $hata) => function (string $gelen) use ($hata): string {
    // Bağlantı kurulurken gönderilen komutlar başarılıdır
    $kurulum = preg_match('/\r\n(AUTH|SELECT|CLIENT|HELLO|PING|CONFIG|INFO)\r\n/i', $gelen);

    return $kurulum ? "+OK\r\n" : "-{$hata}\r\n";
};
$http = fn (int $kod, string $tur, string $govde) => "HTTP/1.1 {$kod} Durum\r\nContent-Type: {$tur}\r\n"
    .'Content-Length: '.strlen($govde)."\r\nConnection: close\r\n\r\n{$govde}";
$kapilar = [
    6398 => $redis("OOM command not allowed when used memory > 'maxmemory'."),
    6397 => $redis("READONLY You can't write against a read only replica."),
    6390 => function (string $gelen) use ($http): string {
        $no = preg_match('/"siparis":(\d+)/', $gelen, $es) ? $es[1] : '0';

        return $http(500, 'application/json', "{\"hata\":\"Adres çözülemedi\",\"siparis\":{$no}}");
    },
    6391 => function (string $gelen) use ($http): string {
        return match (true) {
            str_contains($gelen, '/odeme/kart') => $http(401, 'application/json', '{"message":"Invalid API key"}'),
            str_contains($gelen, '/odeme/havale') => $http(502, 'text/html',
                "<html>\r\n<head><title>502 Bad Gateway</title></head>\r\n<body>\r\n<center><h1>502 Bad Gateway</h1>"
                ."</center>\r\n<hr><center>nginx</center>\r\n</body>\r\n</html>\r\n"),
            default => $http(200, 'application/json', '{"durum":"onay'),
        };
    },
    // Hiç cevap vermez
    6392 => fn () => '',
    2525 => function (string $gelen): string {
        return match (strtoupper(substr($gelen, 0, 4))) {
            'EHLO', 'HELO' => "250 magaza.test\r\n",
            'MAIL', 'RSET' => "250 2.1.0 Ok\r\n",
            'RCPT' => preg_match('/<([^>]+)>/', $gelen, $es)
                ? "550 5.1.1 <{$es[1]}>: Recipient address rejected: User unknown\r\n" : "501 Syntax\r\n",
            'QUIT' => "221 2.0.0 Bye\r\n",
            default => "502 5.5.2 Error\r\n",
        };
    },
];

$sunucular = [];
foreach (array_keys($kapilar) as $kapi) {
    $sunucular[$kapi] = stream_socket_server("tcp://127.0.0.1:{$kapi}", $no, $hata) ?: exit("{$kapi}: {$hata}\n");
}
echo "hazır\n";
$baglantilar = [];
while (true) {
    $okunan = [...$sunucular, ...array_column($baglantilar, 0)];
    $yok = null;
    if (! stream_select($okunan, $yok, $yok, null)) {
        continue;
    }
    foreach ($okunan as $akis) {
        $kapi = array_search($akis, $sunucular, true);
        if ($kapi !== false) {
            $yeni = stream_socket_accept($akis);
            $baglantilar[(int) $yeni] = [$yeni, $kapi];
            if ($kapi === 2525) {
                fwrite($yeni, "220 magaza.test ESMTP\r\n");
            }

            continue;
        }
        $gelen = fread($akis, 65536);
        [, $kapi] = $baglantilar[(int) $akis];
        if ($gelen === '' || $gelen === false) {
            unset($baglantilar[(int) $akis]);
            fclose($akis);

            continue;
        }
        $cevap = $kapilar[$kapi]($gelen);
        if ($cevap !== '') {
            @fwrite($akis, $cevap);
        }
        if (str_starts_with($cevap, 'HTTP/')) {
            unset($baglantilar[(int) $akis]);
            fclose($akis);
        }
    }
}
