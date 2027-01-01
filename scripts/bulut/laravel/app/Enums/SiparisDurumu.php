<?php

namespace App\Enums;

enum SiparisDurumu: string
{
    case Yeni = 'yeni';
    case Kargoda = 'kargoda';
    case Teslim = 'teslim';

    public function etiket(): string
    {
        return ucfirst($this->value);
    }
}
