<?php

// PHP kaynak kodundaki hata ve log mesajlarını çıkarır. Dosyalar çalıştırılmaz, yalnızca okunur
// (PhpToken). Her mesajın geldiği satır bellidir, yani hangi iki kaydın aynı olay olduğu baştan bilinir.
//
//     php php-mesajlari.php <vendor klasörü> <paket,paket> > sablonlar.json
//
// Çıktı: [{"yer": "dosya:satır", "tur": "istisna" ya da "log", "seviye": "ERROR",
//          "parcalar": ["metin", {"ad": "driver", "tur": "%s"}, ...]}]

declare(strict_types=1);

// Log yöntemleri, Laravel'in konsol çıktısının yöntemleri ve Composer'ın etiketleri (<warning>…</warning>)
const SEVIYELER = ['emergency' => 'EMERGENCY', 'alert' => 'ALERT', 'critical' => 'CRITICAL', 'error' => 'ERROR', 'warning' => 'WARNING',
    'warn' => 'WARNING', 'notice' => 'NOTICE', 'info' => 'INFO', 'success' => 'INFO', 'comment' => 'INFO', 'debug' => 'DEBUG'];

[, $vendor, $paketler] = $argv;
$sonuc = [];
foreach (explode(',', $paketler) as $paket) {
    $kok = "$vendor/$paket";
    $gez = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($kok, FilesystemIterator::SKIP_DOTS));
    $dosyalar = [];
    foreach ($gez as $dosya) {
        $yol = str_replace('\\', '/', $dosya->getPathname());
        if (str_ends_with($yol, '.php') && !preg_match('#/(tests?|Tests?|Testing|stubs|Resources|polyfill[^/]*|lang)/#', substr($yol, strlen($vendor)))) {
            $dosyalar[] = $yol;
        }
    }
    sort($dosyalar);
    foreach ($dosyalar as $yol) {
        foreach (mesajlar(file_get_contents($yol)) as [$satir, $seviye, $parcalar]) {
            $sonuc[] = ['yer' => substr($yol, strlen($vendor) + 1).':'.$satir, 'tur' => $seviye === null ? 'istisna' : 'log',
                'seviye' => $seviye ?? 'ERROR', 'parcalar' => $parcalar];
        }
    }
}
echo json_encode($sonuc, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";

/**
 * Satır, seviye (istisnada null) ve parçalar.
 *
 * @return iterable<array{int, ?string, array}>
 */
function mesajlar(string $kod): iterable
{
    $t = array_values(array_filter(
        PhpToken::tokenize($kod),
        fn (PhpToken $x) => !$x->is([T_WHITESPACE, T_COMMENT, T_DOC_COMMENT]),
    ));
    $istisnaSinifi = (bool) preg_match('/\bclass\s+\w*(Exception|Error|UnableTo\w+|Unreadable\w+)\b/', $kod);
    for ($i = 0; $i < count($t) - 3; $i++) {
        $tur = $seviye = null;
        if ($t[$i]->is(T_NEW)) {
            $ad = $t[$i + 1]->text;
            if (preg_match('/(Exception|Error)$/', $ad) || ($istisnaSinifi && in_array($ad, ['self', 'static'], true)) || preg_match('/(^|\\\\)UnableTo\w+$/', $ad)) {
                $tur = 'istisna';
                $ac = $i + 2;
            }
        } elseif ($t[$i]->is([T_OBJECT_OPERATOR, T_NULLSAFE_OBJECT_OPERATOR, T_DOUBLE_COLON])
            && $i > 0 && preg_match('/^\$?(log|logger|components|output|io|this)$/i', $t[$i - 1]->text)
            && (isset(SEVIYELER[$t[$i + 1]->text]) || in_array($t[$i + 1]->text, ['write', 'writeError'], true))) {
            $tur = 'log';
            $seviye = SEVIYELER[$t[$i + 1]->text] ?? null;
            $ac = $i + 2;
        }
        if ($tur === null || $t[$ac]->text !== '(') {
            continue;
        }
        // Mesaj genellikle birinci, bazen ikinci bağımsız değişkendir (HttpException(404, '...'))
        foreach (array_slice(bagimsizlar($t, $ac), 0, 2) as $ifade) {
            $parcalar = sablon($ifade);
            if ($tur === 'log' && $parcalar !== null) {
                // writeError('<warning>...</warning>')
                if (is_string($parcalar[0] ?? null) && preg_match('/^\s*<(\w+)>/', $parcalar[0], $m)) {
                    $seviye ??= SEVIYELER[$m[1]] ?? null;
                }
                $parcalar = birlestir(array_map(fn ($p) => is_string($p) ? preg_replace('#</?[a-z;=,-]*>#', '', $p) : $p, $parcalar));
            }
            if ($parcalar !== null && yeterli($parcalar) && ($tur === 'istisna' || $seviye !== null)) {
                yield [$t[$i]->line, $seviye, $parcalar];
                break;
            }
        }
    }
}

/** Parantezin içindeki bağımsız değişkenler, her biri token dizisi. */
function bagimsizlar(array $t, int $ac): array
{
    $derinlik = 0;
    $hepsi = [];
    $simdiki = [];
    for ($i = $ac; $i < count($t); $i++) {
        $x = $t[$i]->text;
        $acan = in_array($x, ['(', '[', '{', '${'], true) || $t[$i]->is([T_CURLY_OPEN, T_ATTRIBUTE]);
        if ($acan && ++$derinlik === 1) {
            continue;
        }
        if (in_array($x, [')', ']', '}'], true) && --$derinlik === 0) {
            break;
        }
        if ($x === ',' && $derinlik === 1) {
            $hepsi[] = $simdiki;
            $simdiki = [];
            continue;
        }
        $simdiki[] = $t[$i];
    }
    if ($simdiki) {
        $hepsi[] = $simdiki;
    }

    return $hepsi;
}

/** İfadenin sabit ve değişken parçaları; koşullu ya da okunamayan bir ifadede null. */
function sablon(array $t): ?array
{
    // message: '...'
    if (count($t) > 2 && $t[0]->is(T_STRING) && $t[1]->text === ':') {
        $t = array_slice($t, 2);
    }
    $parcalar = [];
    foreach (bol($t, '.') as $bolum) {
        if (!$bolum || kosullu($bolum)) {
            return null;
        }
        $ilk = $bolum[0];
        if (count($bolum) === 1 && $ilk->is(T_CONSTANT_ENCAPSED_STRING)) {
            $parcalar[] = metin($ilk->text);
        } elseif ($ilk->text === '"') {
            array_push($parcalar, ...araliMetin(array_slice($bolum, 1, -1)));
        } elseif (preg_match('/^\\\\?sprintf$/', $ilk->text) && ($bolum[1]->text ?? '') === '(') {
            $icerik = bagimsizlar($bolum, 1);
            $bicim = sablon($icerik[0] ?? []);
            if ($bicim === null || array_filter($bicim, is_array(...))) {
                return null;
            }
            array_push($parcalar, ...bicimlendir(implode('', $bicim), array_slice($icerik, 1)));
        } elseif ($ilk->is([T_START_HEREDOC, T_FN, T_FUNCTION, T_MATCH])) {
            return null;
        } else {
            $parcalar[] = ['ad' => ad($bolum), 'tur' => '%s'];
        }
    }

    return birlestir($parcalar);
}

function bol(array $t, string $ayrac): array
{
    $derinlik = 0;
    $hepsi = [[]];
    $tirnakta = false;
    foreach ($t as $x) {
        if ($x->text === '"') {
            $tirnakta = !$tirnakta;
        }
        if (in_array($x->text, ['(', '[', '{', '${'], true) || $x->is(T_CURLY_OPEN)) {
            $derinlik++;
        } elseif (in_array($x->text, [')', ']', '}'], true)) {
            $derinlik--;
        }
        if ($x->text === $ayrac && $derinlik === 0 && !$tirnakta) {
            $hepsi[] = [];
        } else {
            $hepsi[count($hepsi) - 1][] = $x;
        }
    }

    return $hepsi;
}

function kosullu(array $t): bool
{
    $derinlik = 0;
    $tirnakta = false;
    foreach ($t as $x) {
        $tirnakta = $x->text === '"' ? !$tirnakta : $tirnakta;
        if (in_array($x->text, ['(', '[', '{', '${'], true) || $x->is(T_CURLY_OPEN)) {
            $derinlik++;
        } elseif (in_array($x->text, [')', ']', '}'], true)) {
            $derinlik--;
        } elseif (!$tirnakta && $derinlik === 0 && ($x->text === '?' || $x->is([T_COALESCE, T_LOGICAL_OR]))) {
            return true;
        }
    }
    // (kosul ? 'a' : 'b')
    return $t[0]->text === '(';
}

function metin(string $kaynak): string
{
    $ic = substr($kaynak, 1, -1);

    return $kaynak[0] === "'" ? strtr($ic, ["\\'" => "'", '\\\\' => '\\']) : kacis($ic);
}

function kacis(string $ic): string
{
    return strtr($ic, ['\\\\' => '\\', '\\"' => '"', '\\n' => "\n", '\\t' => "\t", '\\r' => "\r", '\\$' => '$']);
}

function araliMetin(array $t): array
{
    $parcalar = [];
    for ($i = 0; $i < count($t); $i++) {
        if ($t[$i]->is(T_ENCAPSED_AND_WHITESPACE)) {
            $parcalar[] = kacis($t[$i]->text);
            continue;
        }
        $ifade = [];
        if ($t[$i]->is(T_CURLY_OPEN) || $t[$i]->text === '${') {
            $derinlik = 1;
            while (++$i < count($t) && $derinlik > 0) {
                $derinlik += $t[$i]->text === '{' ? 1 : ($t[$i]->text === '}' ? -1 : 0);
                if ($derinlik > 0) {
                    $ifade[] = $t[$i];
                }
            }
            $i--;
        } else {
            // $ad, $ad[anahtar], $ad->ozellik
            $ifade[] = $t[$i];
            if (($t[$i + 1]->text ?? '') === '[' && !$t[$i + 1]->is(T_ENCAPSED_AND_WHITESPACE)) {
                while (isset($t[$i + 1]) && $t[$i]->text !== ']') {
                    $ifade[] = $t[++$i];
                }
            } elseif (isset($t[$i + 2]) && $t[$i + 1]->is(T_OBJECT_OPERATOR)) {
                array_push($ifade, $t[$i + 1], $t[$i + 2]);
                $i += 2;
            }
        }
        $parcalar[] = ['ad' => ad($ifade), 'tur' => '%s'];
    }

    return $parcalar;
}

function bicimlendir(string $bicim, array $bagimsizlar): array
{
    $parcalar = [];
    $sira = 0;
    foreach (preg_split('/(%(?:\d+\$)?[-+0 ]*\d*(?:\.\d+)?[a-zA-Z%])/', $bicim, -1, PREG_SPLIT_DELIM_CAPTURE) as $no => $parca) {
        if ($no % 2 === 0) {
            $parcalar[] = $parca;
        } elseif (str_ends_with($parca, '%')) {
            $parcalar[] = '%';
        } else {
            $yer = preg_match('/^%(\d+)\$/', $parca, $m) ? (int) $m[1] - 1 : $sira++;
            $parcalar[] = ['ad' => isset($bagimsizlar[$yer]) ? ad($bagimsizlar[$yer]) : '', 'tur' => '%'.substr($parca, -1)];
        }
    }

    return $parcalar;
}

/** Bir ifadenin adı: değerinin ne tür bir şey olduğunu tahmin etmeye yarar. */
function ad(array $t): string
{
    $metin = implode('', array_map(fn ($x) => $x->text, $t));
    foreach (['getMessage' => 'message', '::class' => 'class', 'get_debug_type' => 'type', 'gettype' => 'type', 'get_class' => 'class',
        'getClass' => 'class', 'implode' => 'list', 'join(' => 'list', 'count(' => 'count', 'strlen(' => 'count', 'json_encode' => 'json',
        '__CLASS__' => 'class', '__METHOD__' => 'class_method', '__FUNCTION__' => 'method', 'PHP_VERSION' => 'version'] as $aranan => $ad) {
        if (str_contains($metin, $aranan)) {
            return $ad;
        }
    }
    $son = '';
    foreach ($t as $x) {
        if ($x->is([T_VARIABLE, T_STRING]) || $x->is(T_CONSTANT_ENCAPSED_STRING)) {
            $son = trim($x->text, "\$'\"");
        }
    }

    return $son;
}

function birlestir(array $parcalar): array
{
    $sonuc = [];
    foreach ($parcalar as $p) {
        if ($p === '') {
            continue;
        }
        if (is_string($p) && $sonuc && is_string(end($sonuc))) {
            $sonuc[count($sonuc) - 1] .= $p;
        } else {
            $sonuc[] = $p;
        }
    }

    return $sonuc;
}

/** En az iki kelimelik sabit metni olan, tek satırlık mesajlar. */
function yeterli(array $parcalar): bool
{
    $sabit = implode(' ', array_filter($parcalar, is_string(...)));

    return preg_match_all('/[A-Za-z]{2,}/', $sabit) >= 2 && !str_contains($sabit, "\n");
}
