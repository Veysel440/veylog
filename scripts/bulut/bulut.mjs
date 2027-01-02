#!/usr/bin/env node
// Bulut testlerinin yerel ucu: görev kaydı, takip, sonuç doğrulama (docs/CLOUD-TEST-MIMARISI.md).
//
//   node scripts/bulut/bulut.mjs yeni <profil> <test-ref> <taban-ref> [--claude]
//   node scripts/bulut/bulut.mjs baglan <RUN_ID> <oturum-kimliği> [adres]
//   node scripts/bulut/bulut.mjs izle <RUN_ID>... [--dakika N]
//   node scripts/bulut/bulut.mjs degerlendir <RUN_ID>
//   node scripts/bulut/bulut.mjs durum | iptal <RUN_ID>
//
// Yalnızca Veylog deposunda çalışır. Çalışma dalına ve çalışma dizinine dokunmaz: sonuçlar
// `git fetch` ve `git show` ile okunur. Sonuç dosyaları güvenilmeyen veridir.
import { execFileSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const DEPO = "Veysel440/veylog";
const DAL = "bulut-sonuclari";
const BURASI = dirname(fileURLToPath(import.meta.url));
const SONLU = ["COMPLETED", "FAILED", "CANCELLED", "TIMED_OUT", "INCONCLUSIVE"];
const EN_COK_BAYT = 4_000_000;

const calistir = (program, args) =>
  execFileSync(program, args, { cwd: BURASI, encoding: "utf8", maxBuffer: EN_COK_BAYT * 2, stdio: ["ignore", "pipe", "pipe"] });

const git = (...args) => calistir("git", args);

const bekle = (ms) => new Promise((tamam) => setTimeout(tamam, ms));
const profiller = (sha) => JSON.parse(git("show", `${sha}:scripts/bulut/profiller.json`));

class Ret extends Error {}
const iste = (kosul, mesaj) => { if (!kosul) throw new Ret(mesaj); };

// --- Görev kaydı: ana çalışma dizininin .claude/bulut/ klasöründe; repoya girmez ---

function kayitYolu() {
  const kok = dirname(resolve(BURASI, git("rev-parse", "--git-common-dir").trim()));
  return join(kok, ".claude", "bulut", "gorevler.json");
}
const oku = (yol) => (existsSync(yol) ? JSON.parse(readFileSync(yol, "utf8")) : {});
function yaz(yol, gorevler) {
  mkdirSync(dirname(yol), { recursive: true });
  writeFileSync(`${yol}.yeni`, JSON.stringify(gorevler, null, 1));
  renameSync(`${yol}.yeni`, yol);
}
function guncelle(yol, id, alanlar) {
  const gorevler = oku(yol);
  iste(gorevler[id], `kayıtlı görev yok: ${id}`);
  gorevler[id] = { ...gorevler[id], ...alanlar };
  yaz(yol, gorevler);
  return gorevler[id];
}

// --- Doğrulama ---

const HACIM = { surum: "s", tur: "s", mb: "n", kaynak: "s", tekrar: "n", uretim_sn: "n", sure_sn: "n", cpu_sn: "n", tepe_rss_mb: "n", bellek_egrisi: "e", bayt: "n", kayit: "n", mb_sn: "n", kayit_sn: "n", satir: "n", drain_kalibi: "n", joker_satiri: "n", joker_kaydi: "n", sinira_ulasti: "b", diger_kaydi: "n", degersiz_kayit: "n" };
const DOGRULUK = { surum: "s", senaryo: "s", sel_kaydi: "n", kayit: "n", bozuk_satir: "n", nadir: "n", bicim: "s", korunan: "n", kaybolan: "n", precision: "n?", recall: "n", f1: "n", yanlis_pozitif_orani: "n", yanlis_negatif_orani: "n", sure_sn: "n", cpu_sn: "n", tepe_rss_mb: "n", satir: "n", drain_kalibi: "n", joker_satiri: "n", joker_kaydi: "n", sinira_ulasti: "b", diger_kaydi: "n", degersiz_kayit: "n" };
const DIGER = { surum: "s", sel: "n", tekrar: "n", kayit: "n", tur_sayisi: "n", gercek: "c", gorunen: "c", hatali_sayi: "n", disarida: "n", sure_sn: "n", cpu_sn: "n", tepe_rss_mb: "n", satir: "n", drain_kalibi: "n", joker_satiri: "n", joker_kaydi: "n", sinira_ulasti: "b", diger_kaydi: "n", degersiz_kayit: "n" };
const KARARLILIK = { surum: "s", dakika: "n", hiz: "n", yazilan: "n", sayilan: "n", cizim: "n", olay: "n", yeni_hata: "n", gorulen_hata: "n", gecikme_ortanca_sn: "n", gecikme_en_cok_sn: "n", cpu_ceyrek: "c", tepe_rss_mb: "n", son_rss_mb: "n", artis_mb_saat: "n", bellek_egrisi: "e" };
const YERLESIM = { surum: "s", tur: "s", mb: "n", dizilis: "n", tekrar: "n", sure_sn: "n", cpu_sn: "n" };
const BENZER = { arac: "s", tur: "s", mb: "n", tekrar: "n", bayt: "n", kayit: "n", sure_sn: "n", cpu_sn: "n", tepe_rss_mb: "n" };
const LARAVEL = { ad: "s", bicim: "s", olculer: "c" };
const TALIMAT = { surum: "s", tur: "s", mb: "n", sayi: "n" };
const TEST = { ad: "s", gecti: "b", gecen: "n", kalan: "n", sure_sn: "n", kalan_adlar: "l" };
const ORNEKLEME = { surum: "s", tur: "s", mb: "n", tekrar: "n", ornek: "n", islevler: "c" };
const IZ = { surum: "s", tur: "s", mb: "n", olaylar: "c", satirlar: "c", dosyalar: "c", islevler: "c", onbellek: "c", dallar: "c" };
const ORTAM = { sema: "n", run_id: "s", yer: "s", sistem: "s", dagitim: "s", islemci: "s", cekirdek: "n", ram_mb: "n", rustc: "s", derleme_sn: "d", tohum: "n", mantiksal_butce_mb: "n" };

const sayi = (x) => typeof x === "number" && Number.isFinite(x) && x >= 0 && x < 1e15;
const metin = (x) => typeof x === "string" && x.length <= 200 && !/[\u0000-\u001f]/.test(x);
const TURLER = {
  n: sayi, "n?": (x) => x === null || sayi(x), s: metin, b: (x) => typeof x === "boolean",
  e: (x) => Array.isArray(x) && x.length <= 100 && x.every((p) => Array.isArray(p) && p.length === 2 && p.every(sayi)),
  c: (x) => Array.isArray(x) && x.length > 0 && x.length <= 90 && x.every((p) => Array.isArray(p) && p.length === 2 && metin(p[0]) && sayi(p[1])),
  l: (x) => Array.isArray(x) && x.length <= 20 && x.every(metin),
  d: (x) => x && typeof x === "object" && Object.keys(x).length <= 2 && Object.values(x).every(sayi),
};
function sema(nesne, alanlar, yer) {
  iste(nesne && typeof nesne === "object" && !Array.isArray(nesne), `${yer}: nesne değil`);
  const fazla = Object.keys(nesne).filter((ad) => !(ad in alanlar));
  iste(!fazla.length, `${yer}: beklenmeyen alan (${fazla.length})`);
  for (const [ad, tur] of Object.entries(alanlar)) iste(TURLER[tur](nesne[ad]), `${yer}: ${ad} eksik ya da geçersiz`);
}
const yakin = (a, b, pay) => Math.abs(a - b) <= pay * Math.max(Math.abs(a), Math.abs(b), 1e-9);

/** Bir görevin sonucu kabul edilir mi? Kabul edilmezse `Ret` atar. `dosyalar`: ham metinler. */
export function dogrula(gorev, dosyalar, plan, gorevler = {}) {
  const ayristir = (ad) => {
    iste(typeof dosyalar[ad] === "string", `${ad} yok`);
    iste(Buffer.byteLength(dosyalar[ad]) <= EN_COK_BAYT, `${ad} çok büyük`);
    try { return JSON.parse(dosyalar[ad]); } catch { throw new Ret(`${ad} geçerli JSON değil`); }
  };
  const durum = ayristir("status.json");
  iste(durum.sema === 1, "bilinmeyen şema");
  for (const ad of ["run_id", "depo", "profil", "test_sha", "taban_sha", "betik_sha"])
    iste(durum[ad] === gorev[ad], `${ad} beklenen değil`);
  iste(durum.durum === "COMPLETED", `tamamlanmadı: ${SONLU.includes(durum.durum) ? durum.durum : "bitmemiş"}`);
  const [bas, son] = [Date.parse(durum.basladi), Date.parse(durum.bitti)];
  iste(son >= bas && bas >= Date.parse(gorev.kayit_zamani) - 600_000, "zamanlar tutarsız ya da sonuç eski");
  for (const ad of ["results.json", "environment.json", "summary.md"]) {
    iste(typeof dosyalar[ad] === "string", `${ad} yok`);
    iste(createHash("sha256").update(dosyalar[ad]).digest("hex") === durum.dosyalar?.[ad], `${ad} özeti tutmuyor`);
  }
  const sonuc = ayristir("results.json"), ortam = ayristir("environment.json");
  sema(ortam, ORTAM, "environment.json");
  iste(sonuc.run_id === gorev.run_id && ortam.run_id === gorev.run_id, "dosyaların run_id'si farklı");
  iste(ortam.yer === gorev.yer, "beklenen uzak makinede çalışmadı");
  iste(ortam.sistem === "Linux x86_64" && ortam.cekirdek >= 2 && ortam.ram_mb >= 4000, "ortam uygun değil");
  sonuc.talimat ??= []; // sayımdan önceki betiklerin sonuçlarında yoktur
  sonuc.iz ??= [];
  sonuc.diger ??= [];
  sonuc.kararlilik ??= [];
  sonuc.yerlesim ??= [];
  sonuc.ornekleme ??= [];
  sonuc.benzer ??= [];
  sonuc.laravel ??= [];
  for (const ad of ["hacim", "talimat", "iz", "dogruluk", "diger", "kararlilik", "yerlesim", "ornekleme", "benzer", "laravel", "testler"]) iste(Array.isArray(sonuc[ad]), `${ad} listesi yok`);

  // Beklenen ölçümlerin hepsi, birer kez
  const beklenen = new Set();
  for (const surum of ["taban", "test"]) {
    for (const h of plan.hacim) for (const k of h.kaynak) for (let t = 1; t <= h.tekrar; t++) beklenen.add(["h", surum, h.tur, h.mb, k, t].join("|"));
    for (const t of plan.talimat ?? []) beklenen.add(["i", surum, t.tur, t.mb].join("|"));
    for (const z of plan.iz ?? []) beklenen.add(["z", surum, z.tur, z.mb].join("|"));
    for (const o of plan.ornekleme ?? []) beklenen.add(["p", surum, o.tur, o.mb, o.tekrar].join("|"));
    for (const o of plan.diger ?? []) for (let t = 1; t <= o.tekrar; t++) beklenen.add(["o", surum, o.sel, t].join("|"));
    for (const k of plan.kararlilik ?? []) beklenen.add(["k", surum, k.dakika, k.hiz].join("|"));
    for (const y of plan.yerlesim ?? []) for (let i = 1; i <= y.dizilis; i++) for (let t = 1; t <= y.tekrar; t++) beklenen.add(["y", surum, y.tur, y.mb, i, t].join("|"));
    for (const d of plan.dogruluk) for (const s of d.senaryo) for (const n of d.nadir) for (const b of d.bicim) beklenen.add(["d", surum, s, n, b].join("|"));
  }
  for (const b of plan.benzer ?? []) for (const a of b.araclar) for (let t = 1; t <= b.tekrar; t++) beklenen.add(["b", a, b.tur, b.mb, t].join("|"));
  for (const v of plan.laravel ?? []) for (const s of plan.laravel_setleri ?? ["ayar", "son"]) for (const b of ["satir", "json"]) beklenen.add(["l", `${s}-${v}`, b].join("|"));
  for (const t of plan.testler) beklenen.add(`t|${t}`);
  const gelen = [
    ...sonuc.hacim.map((h) => ["h", h?.surum, h?.tur, h?.mb, h?.kaynak, h?.tekrar].join("|")),
    ...sonuc.talimat.map((t) => ["i", t?.surum, t?.tur, t?.mb].join("|")),
    ...sonuc.iz.map((z) => ["z", z?.surum, z?.tur, z?.mb].join("|")),
    ...sonuc.ornekleme.map((o) => ["p", o?.surum, o?.tur, o?.mb, o?.tekrar].join("|")),
    ...sonuc.dogruluk.map((d) => ["d", d?.surum, d?.senaryo, d?.nadir, d?.bicim].join("|")),
    ...sonuc.diger.map((o) => ["o", o?.surum, o?.sel, o?.tekrar].join("|")),
    ...sonuc.kararlilik.map((k) => ["k", k?.surum, k?.dakika, k?.hiz].join("|")),
    ...sonuc.yerlesim.map((y) => ["y", y?.surum, y?.tur, y?.mb, y?.dizilis, y?.tekrar].join("|")),
    ...sonuc.benzer.map((b) => ["b", b?.arac, b?.tur, b?.mb, b?.tekrar].join("|")),
    ...sonuc.laravel.map((l) => ["l", l?.ad, l?.bicim].join("|")),
    ...sonuc.testler.map((t) => `t|${t?.ad}`),
  ];
  iste(new Set(gelen).size === gelen.length, "aynı ölçüm iki kez var");
  iste(gelen.length === beklenen.size && gelen.every((g) => beklenen.has(g)), `ölçümler eksik ya da fazla: ${gelen.length} / ${beklenen.size}`);

  for (const h of sonuc.hacim) {
    sema(h, HACIM, "hacim");
    iste(h.bayt >= h.mb * 1e6 && h.bayt < h.mb * 1e6 + 1e5, "hacim: bayt sayısı profile uymuyor");
    iste(h.sure_sn > 0 && yakin(h.mb_sn, h.bayt / 1e6 / h.sure_sn, 0.02) && yakin(h.kayit_sn, h.kayit / h.sure_sn, 0.02), "hacim: hız, süre ve boyutla tutmuyor");
    iste(h.tepe_rss_mb > 1 && h.tepe_rss_mb < ortam.ram_mb, "hacim: bellek birimi yanlış olabilir");
  }
  for (const d of sonuc.dogruluk) {
    sema(d, DOGRULUK, "dogruluk");
    iste(d.korunan + d.kaybolan === d.nadir && yakin(d.recall, d.korunan / d.nadir, 0.001), "dogruluk: sayılar tutmuyor");
    iste(d.kayit === d.sel_kaydi + 2 * d.nadir, "dogruluk: kayıt sayısı tutmuyor");
  }
  for (const o of sonuc.diger) {
    sema(o, DIGER, "diger");
    iste(o.kayit === o.sel + o.gercek.reduce((t, [, n]) => t + n, 0), "diger: kayıt sayısı tutmuyor");
    iste(o.gercek.length === o.gorunen.length && o.gercek.every(([ad], i) => o.gorunen[i][0] === ad), "diger: türler tutmuyor");
    iste(o.tepe_rss_mb > 1 && o.tepe_rss_mb < ortam.ram_mb, "diger: bellek birimi yanlış olabilir");
  }
  for (const y of sonuc.yerlesim) sema(y, YERLESIM, "yerlesim");
  for (const b of sonuc.benzer) {
    sema(b, BENZER, "benzer");
    iste(b.bayt >= b.mb * 1e6 && b.sure_sn > 0 && b.tepe_rss_mb < ortam.ram_mb, "benzer: ölçüm tutarsız");
  }
  for (const k of sonuc.kararlilik) {
    sema(k, KARARLILIK, "kararlilik");
    iste(k.yazilan === k.dakika * 60 * k.hiz + k.yeni_hata && k.yeni_hata === k.dakika, "kararlilik: yazılan kayıt profile uymuyor");
    iste(k.tepe_rss_mb > 1 && k.tepe_rss_mb < ortam.ram_mb && k.cpu_ceyrek.length === 4, "kararlilik: ölçümler tutarsız");
  }
  for (const t of sonuc.talimat) {
    sema(t, TALIMAT, "talimat");
    iste(t.sayi > t.mb * 1e6, "talimat: sayı, veriden az");
  }
  for (const z of sonuc.iz) sema(z, IZ, "iz");
  for (const o of sonuc.ornekleme) {
    sema(o, ORNEKLEME, "ornekleme");
    iste(o.ornek > 0 && o.islevler.reduce((t, [, n]) => t + n, 0) <= o.ornek, "ornekleme: örnek sayısı tutarsız");
  }
  for (const l of sonuc.laravel) {
    sema(l, LARAVEL, "laravel");
    const o = Object.fromEntries(l.olculer);
    iste(o.kayit > 0 && ["ga", "fga", "pa", "fta", "kesinlik", "duyarlilik", "f1", "seviyesi_dogru"].every((ad) => o[ad] <= 1), "laravel: ölçü 0 ile 1 arasında değil");
    iste(o.nadir_korunan <= o.nadir && o.sizan <= o.gizli, "laravel: sayılar tutmuyor");
    for (const s of ["duzenli", "artis", "surum"]) iste(o[`${s}_hata`] === undefined || o[`${s}_bulunan`] <= o[`${s}_hata`], `laravel: ${s} sayıları tutmuyor`);
    iste(!l.ad.startsWith("duzen-") || o.duzenli_hata > 0, "laravel: düzenli hatalar denetlenmemiş");
    iste(!l.ad.startsWith("surum-") || (o.surum_hata > 0 && o.gecis_dogru <= 1), "laravel: sürüm geçişi denetlenmemiş");
  }
  for (const t of sonuc.testler) sema(t, TEST, "testler");

  const ozet = createHash("sha256").update(dosyalar["results.json"].replaceAll(gorev.run_id, "")).digest("hex");
  // Laboratuvarın sonucunda süre yoktur: aynı davranan iki sürüm birebir aynı sonucu verir
  for (const [id, eski] of Object.entries(gorev.profil === "laravel" ? {} : gorevler))
    iste(id === gorev.run_id || eski.sonuc_ozeti !== ozet, "başka bir görevin sonucunun kopyası");
  return { durum, sonuc, ortam, ozet };
}

const medyan = (a) => { const s = [...a].sort((x, y) => x - y), o = s.length >> 1; return s.length % 2 ? s[o] : (s[o - 1] + s[o]) / 2; };
const yuzde = (eski, yeni) => `${yeni >= eski ? "+" : ""}${(((yeni - eski) / eski) * 100).toFixed(1)}%`;

/** Taban ile test sürümünün karşılaştırması, yazdırılacak satırlar halinde. */
export function karsilastir({ sonuc, ortam }) {
  const satirlar = [`Ortam: ${ortam.islemci}, ${ortam.cekirdek} çekirdek, ${ortam.ram_mb} MB RAM, ${ortam.rustc}`];
  const anahtarlar = new Set(sonuc.hacim.map((h) => [h.tur, h.mb, h.kaynak].join(" ")));
  for (const a of anahtarlar) {
    const grup = (surum) => sonuc.hacim.filter((h) => h.surum === surum && [h.tur, h.mb, h.kaynak].join(" ") === a);
    const [t, y] = [grup("taban"), grup("test")];
    const yaz = (alan, birim) => {
      const [x, z] = [t, y].map((g) => g.map((h) => h[alan]));
      const biri = (d) => `${medyan(d).toFixed(2)} [${Math.min(...d).toFixed(2)}–${Math.max(...d).toFixed(2)}]`;
      return `${biri(x)} → ${biri(z)} ${birim} (${yuzde(medyan(x), medyan(z))})`;
    };
    satirlar.push(`${a} MB, ${t.length} tekrar: süre ${yaz("sure_sn", "sn")}; CPU ${yaz("cpu_sn", "sn")}; tepe RSS ${yaz("tepe_rss_mb", "MB")}`);
  }
  for (const y of sonuc.talimat.filter((t) => t.surum === "test")) {
    const t = sonuc.talimat.find((d) => d.surum === "taban" && d.tur === y.tur && d.mb === y.mb);
    satirlar.push(`${y.tur} ${y.mb} MB: talimat ${t.sayi} → ${y.sayi} (${yuzde(t.sayi, y.sayi)})`);
  }
  for (const y of sonuc.iz.filter((z) => z.surum === "test")) {
    const t = sonuc.iz.find((z) => z.surum === "taban" && z.tur === y.tur && z.mb === y.mb);
    for (const alan of ["olaylar", "dosyalar", "islevler", "onbellek", "dallar"]) {
      const birim = { olaylar: "milyon", onbellek: "milyon L1 ıskası", dallar: "milyon yanlış dal" }[alan] ?? "milyon talimat";
      const [eski, yeni] = [t, y].map((z) => new Map(z[alan]));
      const fark = [...new Set([...eski.keys(), ...yeni.keys()])].map((ad) => [ad, eski.get(ad) ?? 0, yeni.get(ad) ?? 0]);
      fark.sort((a, b) => Math.abs(b[2] - b[1]) - Math.abs(a[2] - a[1]));
      for (const [ad, e, n] of fark.slice(0, 15)) satirlar.push(`${y.tur} ${y.mb} MB, ${alan}: ${ad}: ${(e / 1e6).toFixed(alan === "islevler" || alan === "dosyalar" ? 1 : 2)} → ${(n / 1e6).toFixed(alan === "islevler" || alan === "dosyalar" ? 1 : 2)} ${birim}`);
    }
  }
  for (const y of sonuc.ornekleme.filter((o) => o.surum === "test")) {
    const t = sonuc.ornekleme.find((o) => o.surum === "taban" && o.tur === y.tur && o.mb === y.mb);
    // Saniyede bin örnek alınır: örnek sayısı milisaniyedir
    const [eski, yeni] = [t, y].map((o) => new Map(o.islevler.map(([ad, n]) => [ad, n / o.tekrar])));
    satirlar.push(`${y.tur} ${y.mb} MB, örnekleme: ${(t.ornek / t.tekrar).toFixed(0)} → ${(y.ornek / y.tekrar).toFixed(0)} ms (${yuzde(t.ornek, y.ornek)})`);
    const fark = [...new Set([...eski.keys(), ...yeni.keys()])].map((ad) => [ad, eski.get(ad) ?? 0, yeni.get(ad) ?? 0]);
    fark.sort((a, b) => Math.abs(b[2] - b[1]) - Math.abs(a[2] - a[1]));
    for (const [ad, e, n] of fark.slice(0, 30)) satirlar.push(`${y.tur} ${y.mb} MB, örnekleme: ${ad}: ${e.toFixed(0)} → ${n.toFixed(0)} ms`);
  }
  for (const y of sonuc.dogruluk.filter((d) => d.surum === "test")) {
    const t = sonuc.dogruluk.find((d) => d.surum === "taban" && d.senaryo === y.senaryo && d.nadir === y.nadir && d.bicim === y.bicim);
    satirlar.push(`${y.korunan < t.korunan ? "GERİLEME " : ""}${y.senaryo} ${y.bicim} ${y.nadir} nadir: korunan ${t.korunan} → ${y.korunan}; F1 ${t.f1.toFixed(3)} → ${y.f1.toFixed(3)}; DIGER ${t.diger_kaydi} → ${y.diger_kaydi}; joker ${t.joker_kaydi} → ${y.joker_kaydi}; süre ${t.sure_sn.toFixed(2)} → ${y.sure_sn.toFixed(2)} sn; RSS ${t.tepe_rss_mb.toFixed(0)} → ${y.tepe_rss_mb.toFixed(0)} MB`);
  }
  for (const sel of new Set(sonuc.diger.map((o) => o.sel))) {
    const [t, y] = ["taban", "test"].map((surum) => sonuc.diger.filter((o) => o.surum === surum && o.sel === sel));
    for (const [i, [ad, n]] of y[0].gercek.entries()) {
      const gorunen = (g) => g.filter((o) => o.gorunen[i][1] > 0);
      const sayilar = gorunen(y).map((o) => o.gorunen[i][1]);
      satirlar.push(`DIGER, ${sel} kayıtlık sel: ${ad} (${n} kayıt) ${gorunen(t).length}/${t.length} → ${sayilar.length}/${y.length} koşuda göründü${sayilar.length ? `; sayısı ${Math.min(...sayilar)}–${Math.max(...sayilar)}` : ""}`);
    }
    const toplam = (g, alan) => g.reduce((s, o) => s + o[alan], 0);
    satirlar.push(`DIGER, ${sel} kayıtlık sel: sınıra ulaşan koşu ${y.filter((o) => o.sinira_ulasti).length}/${y.length}; satırdaki kayıt ${medyan(y.map((o) => o.diger_kaydi))}; yanlış sayı ${toplam(y, "hatali_sayi")}; satırın dışında kalan ${toplam(y, "disarida")}`);
    const yaz = (alan) => { const [e, n] = [t, y].map((g) => medyan(g.map((o) => o[alan]))); return `${e.toFixed(2)} → ${n.toFixed(2)} (${yuzde(e, n)})`; };
    satirlar.push(`DIGER, ${sel} kayıtlık sel: süre ${yaz("sure_sn")} sn; CPU ${yaz("cpu_sn")} sn; tepe RSS ${yaz("tepe_rss_mb")} MB`);
  }
  for (const a of new Set(sonuc.yerlesim.map((y) => [y.tur, y.mb].join(" ")))) {
    // Her dizilişin ortancası; aynı kaynağın dizilişleri arasındaki açıklık yerleşimin payıdır
    const [t, y] = ["taban", "test"].map((surum) => {
      const grup = sonuc.yerlesim.filter((o) => o.surum === surum && [o.tur, o.mb].join(" ") === a);
      return [...new Set(grup.map((o) => o.dizilis))].map((i) => medyan(grup.filter((o) => o.dizilis === i).map((o) => o.cpu_sn))).sort((p, q) => p - q);
    });
    const yaz = (d) => `${medyan(d).toFixed(3)} [${d[0].toFixed(3)}–${d.at(-1).toFixed(3)}, açıklık %${((d.at(-1) / d[0] - 1) * 100).toFixed(1)}]`;
    satirlar.push(`yerleşim, ${a} MB, ${t.length} diziliş: CPU ${yaz(t)} → ${yaz(y)} sn (${yuzde(medyan(t), medyan(y))})`);
  }
  for (const a of new Set(sonuc.benzer.map((b) => [b.tur, b.mb, b.arac].join(" ")))) {
    const grup = sonuc.benzer.filter((b) => [b.tur, b.mb, b.arac].join(" ") === a);
    const orta = (alan) => medyan(grup.map((b) => b[alan]));
    const sureler = grup.map((b) => b.sure_sn);
    satirlar.push(`benzer, ${a}: ${orta("sure_sn").toFixed(2)} [${Math.min(...sureler).toFixed(2)}–${Math.max(...sureler).toFixed(2)}] sn, ${(grup[0].bayt / 1e6 / orta("sure_sn")).toFixed(0)} MB/sn, ${(grup[0].kayit / 1e3 / orta("sure_sn")).toFixed(0)} bin kayıt/sn; CPU ${orta("cpu_sn").toFixed(2)} sn; tepe RSS ${orta("tepe_rss_mb").toFixed(0)} MB`);
  }
  for (const k of sonuc.kararlilik) {
    const eksik = k.yazilan - k.sayilan;
    satirlar.push(`${eksik || k.gorulen_hata < k.yeni_hata ? "KUSUR " : ""}kararlılık ${k.dakika} dk, ${k.surum}: ${k.yazilan} kayıttan ${k.sayilan} sayıldı (fark ${eksik}); ${k.olay} döndürme ve kısaltma; yeni hata ${k.gorulen_hata}/${k.yeni_hata}, gecikme ${k.gecikme_ortanca_sn} sn (en çok ${k.gecikme_en_cok_sn}); tepe RSS ${k.tepe_rss_mb.toFixed(1)}, son ${k.son_rss_mb.toFixed(1)} MB, artış ${k.artis_mb_saat.toFixed(1)} MB/saat (${((k.artis_mb_saat * 1e6) / (3600 * k.hiz)).toFixed(2)} bayt/kayıt); CPU çeyrekler ${k.cpu_ceyrek.map(([, n]) => n.toFixed(1)).join(" / ")} sn`);
  }
  // 13049 is version 13.49
  const surum = (n) => `${Math.floor(n / 1000)}.${n % 1000}`;
  for (const l of sonuc.laravel) {
    const o = Object.fromEntries(l.olculer);
    const yanlis = (s) => o[`${s}_bulunan`] < o[`${s}_hata`] || o[`${s}_yanlis`] > 0;
    const denetim = [
      o.duzenli_hata === undefined ? "" : `; düzenli ${o.duzenli_bulunan}/${o.duzenli_hata}, yanlış düzenli ${o.duzenli_yanlis}`,
      o.artis_hata === undefined ? "" : `; ani artış ${o.artis_bulunan}/${o.artis_hata}, yanlış artış ${o.artis_yanlis}`,
      o.surum_hata === undefined ? "" : `; sürüm geçişi ${o.gecis_dogru ? "doğru" : "yanlış"} (arası ${o.gecis_araligi_sn} sn), değişen ${o.surum_bulunan}/${o.surum_hata}, yanlış değişen ${o.surum_yanlis}`,
    ].join("");
    satirlar.push(`${o.yanlis_birlesme || o.sizan || o.okunamayan_satir || o.nadir_korunan < o.nadir || yanlis("duzenli") || yanlis("artis") || yanlis("surum") || o.gecis_dogru === 0 ? "KUSUR " : ""}Laravel ${surum(o.framework)} (PHP ${surum(o.php)}), ${l.ad} ${l.bicim}: ${o.kayit} kayıt, ${o.hata} hata, ${o.satir} satır; GA ${o.ga.toFixed(4)}, FGA ${o.fga.toFixed(4)}, PA ${o.pa.toFixed(4)}, FTA ${o.fta.toFixed(4)}; kesinlik ${o.kesinlik.toFixed(5)}, duyarlılık ${o.duyarlilik.toFixed(5)}, F1 ${o.f1.toFixed(5)}; yanlış birleşme ${o.yanlis_birlesme}, yanlış ayrılma ${o.yanlis_ayrilma}; nadir ${o.nadir_korunan}/${o.nadir}; okunamayan satır ${o.okunamayan_satir}; sızan ${o.sizan}/${o.gizli}${denetim}`);
  }
  for (const t of sonuc.testler) satirlar.push(`${t.gecti ? "" : "KALDI "}${t.ad}: ${t.gecen} geçti, ${t.kalan} kaldı (${t.sure_sn} sn)${t.kalan_adlar.map((ad) => `\n  ${ad}`).join("")}`);
  return satirlar;
}

// --- Komutlar ---

const uzakDal = () => git("ls-remote", "origin", `refs/heads/${DAL}`).split(/\s/)[0];
const getir = () => git("fetch", "-q", "origin", `+refs/heads/${DAL}:refs/remotes/origin/${DAL}`);
function dosya(id, ad) {
  try { return git("show", `refs/remotes/origin/${DAL}:${id}/${ad}`); } catch { return undefined; }
}
/** GitHub'ın kendi kaydı: bu görevin işi. Sonuç dalından bağımsızdır. */
function actionsKosusu(id) {
  const { workflow_runs } = JSON.parse(calistir("gh", ["api", `repos/${DEPO}/actions/runs?branch=bulut-test/${id}&event=push&per_page=5`]));
  const kosu = workflow_runs.find((k) => k.path.startsWith(".github/workflows/bulut-testi.yml") && k.head_branch === `bulut-test/${id}`);
  return kosu && { no: String(kosu.id), sha: kosu.head_sha, bitti: kosu.status === "completed", sonuc: kosu.conclusion, adres: kosu.html_url };
}
function uzakDurum(id) {
  try {
    const { run_id, durum } = JSON.parse(dosya(id, "status.json"));
    return run_id === id && ["RUNNING", ...SONLU].includes(durum) ? durum : "BOZUK";
  } catch { return undefined; }
}

// Dal adı GitHub'daki dala çözülür: yerel `main` haftalarca eski kalabilir ve o zaman yanlış sürüm
// ölçülürdü. Gönderilmemiş commit'i olan yerel bir dal reddedilir.
export function surumBul(ref, g = git) {
  const coz = (ad) => { try { return g("rev-parse", "--verify", "-q", `${ad}^{commit}`).trim(); } catch { return null; } };
  // `HEAD` bu dizinin commit'idir; `origin/HEAD` ise GitHub'ın varsayılan dalı
  const [uzak, yerel] = ref === "HEAD" ? [] : [coz(`refs/remotes/origin/${ref}`), coz(`refs/heads/${ref}`)];
  if (uzak && yerel)
    iste(g("rev-list", "--count", `${uzak}..${yerel}`).trim() === "0", `${ref}: gönderilmemiş commit var, önce gönder`);
  const sha = uzak ?? coz(ref);
  iste(sha, `bilinmeyen sürüm: ${ref}`);
  return sha;
}

const komutlar = {
  yeni(yol, [profil, testRef, tabanRef, secenek]) {
    const uzakta = (s) => iste(git("branch", "-r", "--contains", s).trim(), `${s.slice(0, 8)} GitHub'da yok: önce gönder`);
    git("fetch", "-q", "origin");
    const [test_sha, taban_sha, betik_sha] = [surumBul(testRef), surumBul(tabanRef), surumBul("HEAD")];
    [test_sha, taban_sha, betik_sha].forEach(uzakta);
    iste(!git("status", "--porcelain", "--", ".").trim(), "scripts/bulut içinde commit edilmemiş değişiklik var");
    iste(profiller(betik_sha)[profil], `bilinmeyen profil: ${profil}`);
    const zaman = new Date();
    const run_id = `${profil}-${zaman.toISOString().slice(0, 16).replace(/[-:T]/g, "")}-${randomBytes(3).toString("hex")}`;
    const gorevler = oku(yol);
    gorevler[run_id] = { run_id, depo: DEPO, profil, test_sha, taban_sha, betik_sha, kayit_zamani: zaman.toISOString(), yer: secenek === "--claude" ? "claude-cloud" : "github-actions", durum: "QUEUED", oturum: null, adres: null, sonuc_yeri: `${DAL}:${run_id}/`, hata: null, deneme: 0, degerlendirildi: null, sonuc_ozeti: null };
    yaz(yol, gorevler);
    console.log(`RUN_ID ${run_id}`);
    for (const [ad, s] of [["test", test_sha], ["taban", taban_sha]]) console.log(`${ad}: ${git("log", "-1", "--format=%h %cs %s", s).trim()}`);
    if (secenek !== "--claude") {
      // Boş bir istek commit'i, geçici bir dala: çalışma dalı ve dizini değişmez
      const istek = git("commit-tree", `${betik_sha}^{tree}`, "-p", betik_sha, "-m", `Request ${run_id}`, "-m", `${run_id} ${profil} ${test_sha} ${taban_sha}`).trim();
      git("push", "-q", "origin", `${istek}:refs/heads/bulut-test/${run_id}`);
      guncelle(yol, run_id, { istek_sha: istek, deneme: 1 });
      return;
    }
    console.log(`git fetch -q origin ${betik_sha} && git checkout -q --detach ${betik_sha} && python3 scripts/bulut/kos.py ${run_id} ${profil} ${test_sha} ${taban_sha}`);
  },
  baglan(yol, [id, oturum, adres]) {
    const { deneme } = guncelle(yol, id, {});
    guncelle(yol, id, { oturum, adres: adres ?? null, deneme: deneme + 1 });
  },
  iptal(yol, [id]) { guncelle(yol, id, { durum: "CANCELLED" }); },
  durum(yol) {
    const gorevler = Object.values(oku(yol));
    if (!gorevler.length) console.log("Kayıtlı bulut görevi yok.");
    for (const g of gorevler)
      console.log(`${g.run_id}  ${g.durum}  ${g.degerlendirildi ? "değerlendirildi" : SONLU.includes(g.durum) && g.durum !== "COMPLETED" ? "kapandı" : "DEĞERLENDİRİLMEDİ"}  oturum ${g.oturum ?? "-"}  ${g.hata ?? ""}`);
  },
  async izle(yol, args) {
    const yer = args.indexOf("--dakika");
    const dakika = yer < 0 ? 180 : Number(args[yer + 1]);
    const kalan = new Set(yer < 0 ? args : args.slice(0, yer));
    const aralik = Number(process.env.VEYLOG_BULUT_ARALIK_SN ?? 150) * 1000;
    iste(kalan.size && dakika > 0 && dakika <= 360, "kullanım: izle <RUN_ID>... [--dakika 1-360]");
    const gorevler = oku(yol);
    for (const id of kalan) iste(gorevler[id], `kayıtlı görev yok: ${id}`);
    const son = Date.now() + dakika * 60_000;
    // İşi bitmiş ama durum dosyası gelmemiş bir görev: bir tur daha beklenir, sonra hatadır
    const bitmis = new Set();
    let gorulen = "", hata = 0;
    while (kalan.size && Date.now() < son) {
      try {
        // Dal değişmediyse hiçbir şey indirilmez
        const uc = uzakDal();
        if (uc && uc !== gorulen) {
          getir();
          gorulen = uc;
          for (const id of [...kalan]) {
            const durum = uzakDurum(id);
            if (!durum || durum === oku(yol)[id].durum) continue;
            if (durum === "BOZUK") { guncelle(yol, id, { durum: "INCONCLUSIVE", hata: "status.json bozuk" }); }
            else guncelle(yol, id, { durum });
            console.log(`${id} ${durum}`);
            if (durum !== "RUNNING") kalan.delete(id);
          }
        }
        for (const id of [...kalan]) {
          if (oku(yol)[id].yer !== "github-actions") continue;
          const kosu = actionsKosusu(id);
          if (!kosu) continue;
          if (oku(yol)[id].oturum !== kosu.no) guncelle(yol, id, { oturum: kosu.no, adres: kosu.adres });
          if (!kosu.bitti) continue;
          if (!bitmis.has(id)) { bitmis.add(id); continue; }
          guncelle(yol, id, { durum: kosu.sonuc === "cancelled" ? "CANCELLED" : "FAILED", hata: `iş bitti (${kosu.sonuc}), sonuç yok` });
          console.log(`${id} ${oku(yol)[id].durum} iş bitti (${kosu.sonuc}), sonuç yok`);
          kalan.delete(id);
        }
        hata = 0;
      } catch (e) {
        if (e instanceof Ret) throw e;
        if (++hata >= 6) { console.log(`AĞ HATASI: ${hata} denemede sonuç dalı okunamadı; durum bilinmiyor`); process.exit(2); }
      }
      if (kalan.size) await bekle(Math.min(aralik * 2 ** hata, 900_000, Math.max(0, son - Date.now())));
    }
    for (const id of kalan) {
      guncelle(yol, id, { durum: "INCONCLUSIVE", hata: `${dakika} dakikada sonuç gelmedi` });
      console.log(`${id} INCONCLUSIVE ${dakika} dakikada sonuç gelmedi`);
    }
    console.log("TAKİP BİTTİ");
  },
  degerlendir(yol, [id]) {
    const gorevler = oku(yol), gorev = gorevler[id];
    iste(gorev, `kayıtlı görev yok: ${id}`);
    if (gorev.degerlendirildi) { console.log(`${id} zaten değerlendirildi (${gorev.degerlendirildi}); yeniden işlenmedi`); process.exit(3); }
    getir();
    // Süren bir görev reddedilmez: sonucu gelince değerlendirilir
    if (["QUEUED", "RUNNING"].includes(gorev.durum) && [undefined, "RUNNING"].includes(uzakDurum(id))) {
      console.log(`${id} henüz bitmedi; kaydı değişmedi`);
      process.exit(4);
    }
    let kosu;
    if (gorev.yer === "github-actions") kosu = actionsKosusu(id);
    const adlar = ["status.json", "results.json", "environment.json", "summary.md"];
    try {
      const kabul = dogrula(gorev, Object.fromEntries(adlar.map((ad) => [ad, dosya(id, ad)])), profiller(gorev.betik_sha)[gorev.profil], gorevler);
      if (gorev.yer === "github-actions")
        iste(kosu && kosu.no === kabul.durum.kosu && kosu.sha === gorev.istek_sha && (!kosu.bitti || kosu.sonuc === "success"), "GitHub'ın iş kaydı sonucu doğrulamıyor");
      guncelle(yol, id, { durum: "COMPLETED", hata: null, basladi: kabul.durum.basladi, bitti: kabul.durum.bitti, degerlendirildi: new Date().toISOString(), sonuc_ozeti: kabul.ozet });
      if (kosu) try { git("push", "-q", "origin", `:refs/heads/bulut-test/${id}`); } catch { /* dal zaten silinmiş */ }
      console.log(`${id} KABUL EDİLDİ`);
      for (const satir of karsilastir(kabul)) console.log(satir);
    } catch (e) {
      if (!(e instanceof Ret)) throw e;
      const durum = ["FAILED", "TIMED_OUT", "CANCELLED"].includes(gorev.durum) ? gorev.durum : "INCONCLUSIVE";
      guncelle(yol, id, { durum, hata: e.message });
      console.log(`${id} REDDEDİLDİ: ${e.message}`);
      process.exit(1);
    }
  },
};

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  try {
    iste(new RegExp(`[/:]${DEPO}(\\.git)?/?$`, "i").test(git("remote", "get-url", "origin").trim()), "Bu depo Veylog değil; hiçbir şey yapılmadı.");
    const [komut, ...args] = process.argv.slice(2);
    iste(Object.hasOwn(komutlar, komut ?? ""), `komutlar: ${Object.keys(komutlar).join(", ")}`);
    await komutlar[komut](process.env.VEYLOG_BULUT_KAYIT ?? kayitYolu(), args);
  } catch (e) {
    if (!(e instanceof Ret)) throw e;
    console.error(e.message);
    process.exit(1);
  }
}
