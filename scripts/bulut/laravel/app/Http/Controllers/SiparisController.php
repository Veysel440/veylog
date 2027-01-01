<?php

namespace App\Http\Controllers;

use App\Enums\SiparisDurumu;
use App\Services\KargoServisi;
use App\Services\SepetServisi;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Log;

final class SiparisController
{
    public function __construct(private SepetServisi $sepet, private KargoServisi $kargocu) {}

    public function ekle(Request $istek): mixed
    {
        $no = DB::table('siparisler')->insertGetId([
            'musteri_id' => $istek->integer('musteri'),
            'tutar' => $istek->input('tutar'),
        ]);
        Log::info("Sipariş {$no} kaydedildi", ['musteri' => $istek->integer('musteri')]);

        return ['no' => $no];
    }

    public function goster(int $no): mixed
    {
        return DB::table('siparisler')->find($no);
    }

    public function tutar(int $no, mixed $adet): mixed
    {
        return $this->sepet->tutar($no, $adet);
    }

    public function fatura(int $no): mixed
    {
        $fatura = DB::table('faturalar')->where('siparis_id', $no)->first();

        return $this->sepet->faturaNo($fatura);
    }

    public function yonlendir(int $no): mixed
    {
        return redirect()->route('siparis.goster', ['siparis' => $no]);
    }

    public function indirim(Request $istek, int $no): mixed
    {
        return $this->sepet->indirim($istek->input('sepet', []));
    }

    public function taksit(int $no, int $taksit): mixed
    {
        return $this->sepet->taksit(125_000, $taksit);
    }

    public function durum(int $no, string $durum): mixed
    {
        return SiparisDurumu::from($durum)->etiket();
    }

    public function ozet(int $no): mixed
    {
        return view('siparis.ozet', ['no' => $no]);
    }

    public function kargo(Request $istek, int $no): mixed
    {
        return $this->kargocu->kaydet($no, $istek->input('adres', ''));
    }

    public function kargoFirmasi(int $no): mixed
    {
        // SQLite tırnaklı bilinmeyen bir sütunu metin sayar; sorgu bu yüzden elle yazıldı
        return DB::selectOne('select kargo_firmasi from siparisler where id = ?', [$no]);
    }
}
