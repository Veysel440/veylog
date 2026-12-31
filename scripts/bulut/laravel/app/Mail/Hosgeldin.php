<?php

namespace App\Mail;

use Illuminate\Mail\Mailable;

final class Hosgeldin extends Mailable
{
    public function __construct(public string $ad) {}

    public function build(): self
    {
        return $this->subject('Hoş geldin')->html('<p>Merhaba '.e($this->ad).'</p>');
    }
}
