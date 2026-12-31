<?php

use App\Http\Controllers\DepoController;
use App\Http\Controllers\KampanyaController;
use App\Http\Controllers\MusteriController;
use App\Http\Controllers\OdemeController;
use App\Http\Controllers\RaporController;
use App\Http\Controllers\SiparisController;
use Illuminate\Support\Facades\Route;

Route::get('/kampanya/{kod}', [KampanyaController::class, 'goster']);
Route::get('/kampanya/{kod}/urunler', [KampanyaController::class, 'urunler']);
Route::get('/kampanya/{kod}/motor', [KampanyaController::class, 'motor']);
Route::post('/uye', [MusteriController::class, 'kaydet']);
Route::patch('/musteri/{no}/telefon', [MusteriController::class, 'telefon']);
Route::get('/musteri/{no}/oturum/{anahtar}', [MusteriController::class, 'oturum']);
Route::post('/siparis', [SiparisController::class, 'ekle']);
Route::get('/siparis/{no}', [SiparisController::class, 'goster'])->name('siparis.goster');
Route::get('/siparis/{no}/tutar/{adet}', [SiparisController::class, 'tutar']);
Route::get('/siparis/{no}/fatura', [SiparisController::class, 'fatura']);
Route::get('/siparis/{no}/yonlendir', [SiparisController::class, 'yonlendir']);
Route::get('/siparis/{no}/indirim', [SiparisController::class, 'indirim']);
Route::get('/siparis/{no}/taksit/{taksit}', [SiparisController::class, 'taksit']);
Route::get('/siparis/{no}/durum/{durum}', [SiparisController::class, 'durum']);
Route::get('/siparis/{no}/ozet', [SiparisController::class, 'ozet']);
Route::post('/siparis/{no}/kargo', [SiparisController::class, 'kargo']);
Route::get('/siparis/{no}/kargo-firmasi', [SiparisController::class, 'kargoFirmasi']);
Route::post('/siparis/{no}/odeme', [OdemeController::class, 'al']);
Route::get('/odeme/{no}/makbuz', [OdemeController::class, 'makbuz']);
Route::get('/kur/{birim}', [OdemeController::class, 'kur']);
Route::get('/rapor/{ay}', [RaporController::class, 'aylik']);
Route::get('/rapor/{ay}/arsiv', [RaporController::class, 'arsiv']);
Route::get('/rapor/{ay}/teslim', [RaporController::class, 'teslim']);
Route::post('/depo/{is}', [DepoController::class, 'depo']);
Route::post('/uyelik/{is}', [DepoController::class, 'uyelik']);
