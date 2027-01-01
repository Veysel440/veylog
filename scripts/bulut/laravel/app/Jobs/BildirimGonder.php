<?php

namespace App\Jobs;

use App\Mail\Hosgeldin;
use Illuminate\Contracts\Queue\ShouldQueue;
use Illuminate\Foundation\Queue\Queueable;
use Illuminate\Support\Facades\Mail;

final class BildirimGonder implements ShouldQueue
{
    use Queueable;

    public int $tries = 1;

    public function __construct(public string $alici, public string $ad, public string $postaci = 'smtp') {}

    public function handle(): void
    {
        Mail::mailer($this->postaci)->to($this->alici)->send(new Hosgeldin($this->ad));
    }
}
