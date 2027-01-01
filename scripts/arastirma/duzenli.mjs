// Düzenli tekrarlayan hatalar (`--duzenli`, src/duzenli.rs): yöntemin bağımsız ikinci yazımı. Yapay satırlarda
// kaç düzeni bulduğunu ve kaç düzensiz satıra düzenli dediğini ölçer; iki başka yöntemle ve programın
// kendisiyle karşılaştırır. Programın parçası değildir.
//
//   node scripts/arastirma/duzenli.mjs bul [satır] [tohum] [ilk-son]     düzenli satırların kaçı bulunuyor
//   node scripts/arastirma/duzenli.mjs alarm [satır] [tohum] [ilk-son]   düzensizlerin kaçına düzenli deniyor
//   node scripts/arastirma/duzenli.mjs program <veylog> [log] [tohum]    program aynı loglarda aynısını mı buluyor
//
// satır: her durumdan ve her trafikten kaç satır üretileceği. ilk-son: durumların bir bölümü ("0-7"); birkaç süreç
// yan yana çalışabilir.
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const DK = 60, SAAT = 3600, GUN = 86_400, HAFTA = 7 * GUN;
const PAZARTESI = Date.UTC(2026, 9, 19) / 1000;
/** Logun öteki kayıtları, haftada */
const TRAFIK = [0, 100, 3_000, 100_000];

function rastgele(t) {
  return () => {
    t = (t + 0x6d2b79f5) | 0;
    let x = Math.imul(t ^ (t >>> 15), 1 | t);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

// ---------------------------------------------------------------- yöntem
//
// z: bir satırın kayıtları, sıralı; log: { t0: ilk dakikanın başı, sure: oradan son kayda kaç saniye, F: F[i], i'inci
// dakikadan önceki öteki kayıtlar }. z de t0'dan bu yana saniyedir.

const DONEMLER = [1, 2, 3, 4, 5, 6, 10, 12, 15, 20, 30, 60, 120, 180, 240, 360, 480, 720, 1440, 10_080].map((d) => d * DK);
const GENISLIKLER = [3, 10, 30, 60, 120, 300, 900, 1800, 3600, 7200, 14_400];
const SINAMA = 2 * DONEMLER.reduce((n, P) => n + GENISLIKLER.filter((w) => w <= P / 4).length, 0) + 8;

/** Aralarında en çok `bosluk` saniye olan kayıtlar tek bir çalışmadır. */
function calismalar(z, bosluk) {
  const c = [];
  for (const t of z) {
    const son = c[c.length - 1];
    if (son && t - son.son <= bosluk) (son.son = t), son.adet++;
    else c.push({ ilk: t, son: t, adet: 1, evre: 0 });
  }
  return c;
}

/** ln P(Bin(n, p) ≥ k) için üst sınır (Chernoff): −n · KL(k/n ‖ p) */
function lnKuyruk(n, k, p) {
  const q = k / n;
  if (n === 0 || q <= p) return 0;
  return -n * (q * Math.log(q / p) + (q < 1 ? (1 - q) * Math.log((1 - q) / (1 - p)) : 0));
}

/** t anından önceki öteki kayıtlar; bir dakikanın içinde düzgün dağılmış sayılırlar */
function onceki(F, t) {
  const x = Math.min(F.length - 1, Math.max(0, t / DK)), i = Math.min(F.length - 2, Math.floor(x));
  return F[i] + (x - i) * (F[i + 1] - F[i]);
}
const arasi = (F, a, b) => onceki(F, b) - onceki(F, a);
/** Sıralı kayıtlardan t'den öncekilerin sayısı */
function sirasi(z, t) {
  let a = 0, b = z.length;
  while (a < b) z[(a + b) >> 1] < t ? (a = ((a + b) >> 1) + 1) : (b = (a + b) >> 1);
  return a;
}
const kendisi = (z, a, b) => sirasi(z, b) - sirasi(z, a);

/** Evreler pencerede düzgün dağılımdakinin en çok kaç katı sık olabilir: logun yoğun saatlerinden */
function yogunluk(P, w, e, log) {
  const enAz = P >= 6 * SAAT ? 3 : 1.5, saat = P / SAAT;
  if (saat < 2) return enAz;
  const { t0, F } = log, top = F[F.length - 1];
  let kat = (log.katlar ??= new Map()).get(saat);
  if (!kat) {
    log.katlar.set(saat, (kat = new Array(saat).fill(0)));
    for (let i = 0; i + 1 < F.length; i++) kat[Math.floor((t0 + i * DK) / SAAT) % saat] += F[i + 1] - F[i];
  }
  let D = enAz;
  if (top >= 10 * saat) for (let s = Math.floor(e / SAAT); s <= Math.floor((e + w - 1) / SAAT); s++) D = Math.max(D, 1.5 * Math.min(6, (kat[s % saat] * saat) / top));
  return D;
}

/** Site pencerenin başında açılsaydı satırın ilk kaydının pencereye düşme olasılığı */
function acilis(z, baslar, bosluk, w, F) {
  const top = (f) => baslar.reduce((n, a) => n + f(a), 0), yakin = Math.max(w, 300);
  const sonra = top((a) => arasi(F, a, a + bosluk)), basta = top((a) => arasi(F, a, a + yakin));
  const yigilma = yakin < bosluk && basta >= 10 ? Math.max(1, basta / yakin / (sonra / bosluk)) : 1;
  return -Math.expm1((-2 * top((a) => kendisi(z, a, a + bosluk)) * yigilma * w) / (bosluk * baslar.length));
}

function takvim(z, log, satir, alfa) {
  const esik = Math.log(alfa / (SINAMA * satir));
  let en = null;
  for (const P of DONEMLER) {
    if (log.sure < 3 * P) continue;
    const kayma = log.t0 % P;
    let donem = null; // dönemin tesadüfe en uzak penceresi
    for (const bosluk of [P / 20, P / 4]) {
      const hepsi = calismalar(z, bosluk), R = hepsi.length;
      if (R < 3 || R / 2 > log.sure / P + 2) continue;
      for (const c of hepsi) c.evre = (c.ilk + kayma) % P;
      hepsi.sort((a, b) => a.evre - b.evre || a.ilk - b.ilk);
      const uzak = (i, j) => hepsi[j < R ? j : j - R].evre + (j < R ? 0 : P) - hepsi[i].evre;
      for (const w of GENISLIKLER.filter((w) => w <= P / 4)) {
        let k = 0, yer = 0;
        for (let i = 0, j = 0; i < R; i++) {
          j = Math.max(i, j);
          while (j + 1 < i + R && uzak(i, j + 1) < w) j++;
          if (j - i + 1 > k) (k = j - i + 1), (yer = i);
        }
        if (k < 3) continue;
        const e = hepsi[yer].evre, basi = (tur) => tur * P + e - kayma, tur = (t) => Math.floor((t - e + kayma) / P);
        const icinde = Array.from({ length: k }, (_, i) => hepsi[(yer + i) % R]);
        const turlar = [...new Set(icinde.map((c) => tur(c.ilk)))].sort((a, b) => a - b);
        const n = turlar.length, turSayisi = turlar[n - 1] - turlar[0] + 1;
        if (n < 3 || n / R < 0.5 || n / turSayisi < 0.25) continue;
        let p = (yogunluk(P, w, e, log) * w) / P;
        // Kısa süren çalışmalar bir işindir; saatlerce süren, sitenin açılışıyla başlamış olabilir
        const kisa = icinde.filter((c) => c.son - c.ilk < P / 10).length >= 0.9 * k;
        if (P > SAAT && !kisa) p = Math.max(p, acilis(z, turlar.map(basi), bosluk, w, log.F));
        const ln = Math.log(R) + lnKuyruk(R - 1, n - 1, Math.min(1, p));
        if (ln > esik || (donem && ln >= donem.ln)) continue;
        const yayilma = uzak(yer, yer + k - 1);
        const pencerede = z.filter((t) => tur(t) >= turlar[0] && tur(t) <= turlar[n - 1] && t <= basi(tur(t)) + yayilma);
        donem = {
          tur: "takvim", P, evre: P === HAFTA ? (e + 3 * GUN) % HAFTA : e, yayilma,
          gorulen: Math.max(n, new Set(pencerede.map(tur)).size), turSayisi, uyan: icinde.reduce((a, c) => a + c.adet, 0),
          uyum: (n / R) * (n / turSayisi), ln,
        };
      }
    }
    if (donem && (!en || donem.uyum > en.uyum + 1e-9)) en = donem;
  }
  return en;
}

/** Sabit aralık: art arda başlayan çalışmaların arasının yarıdan çoğu [a, a(1+g)) içinde, en az 8'i üst üste */
function aralik(z, satir, alfa) {
  const esik = Math.log(alfa / (SINAMA * satir));
  let en = null;
  for (const bosluk of [2, 10, 60, 600]) {
    const bas = calismalar(z, bosluk).map((c) => c.ilk), d = bas.slice(1).map((t, i) => t - bas[i]);
    if (d.length < 8) continue;
    const sirali = d.filter((x) => x >= 4 * bosluk && x <= 3 * SAAT).sort((a, b) => a - b);
    for (const oynama of [0.02, 0.1]) {
      const son = (a) => a * (1 + oynama) + 1; // zamanlar saniyeye yuvarlanmıştır
      let k = 0, yer = 0;
      for (let i = 0, j = 0; i < sirali.length; i++) {
        while (j < sirali.length && sirali[j] <= son(sirali[i])) j++;
        if (j - i > k) (k = j - i), (yer = i);
      }
      if (2 * k <= d.length) continue;
      const a = sirali[yer], g = (son(a) + 1) / a - 1, p = Math.min(1, 2 * (1 + g) ** (-1 / g) * (g / (1 + g)));
      let sira = 0, enSira = 0;
      for (const x of d) enSira = Math.max(enSira, (sira = x >= a && x <= son(a) ? sira + 1 : 0));
      if (Math.log(d.length) + lnKuyruk(d.length - 1, k - 1, p) > esik || enSira < 8) continue;
      if (!en || k / d.length > en.pay + 1e-9) en = { tur: "aralık", P: sirali[yer + (k >> 1)], gorulen: k, turSayisi: d.length, uyan: z.length, pay: k / d.length };
    }
  }
  return en;
}

const duzen = (z, log, satir, alfa) => (z.length < 3 ? null : takvim(z, log, satir, alfa) ?? aralik(z, satir, alfa));

// ---------------------------------------------------------------- karşılaştırılanlar
/** Ma ve Hellerstein: ardışık kayıtların aralarına ki-kare sınaması; tolerans aralığın yüzde beşi */
function kiKare(z, esik = 3.84) {
  const d = z.slice(1).map((t, i) => t - z[i]).filter((x) => x > 0).sort((a, b) => a - b), N = d.length;
  if (N < 3) return null;
  const lam = N / (z[z.length - 1] - z[0]);
  let en = null;
  for (let i = 0, j = 0; i < N; i++) {
    const pay = Math.max(1, 0.05 * d[i]);
    while (j < N && d[j] <= d[i] + 2 * pay) j++;
    const C = j - i, p = Math.min(0.999, 2 * pay * lam * Math.exp(-lam * (d[i] + pay))), bek = N * p;
    if (C >= 3 && C > bek && (C - bek) ** 2 / (bek * (1 - p)) > esik && (!en || C > en.C)) en = { P: d[i + (C >> 1)], C };
  }
  return en;
}

/** Özilintinin en yüksek tepesi; eşiği dakikaların karıştırılmasıyla bulunur (20 kez) */
function ozilinti(z, r) {
  const n = Math.min(20_160, Math.floor((z[z.length - 1] - z[0]) / DK) + 1);
  const dolu = [...new Set(z.map((t) => Math.floor((t - z[0]) / DK)))].filter((i) => i < n);
  if (n < 10 || dolu.length < 3) return null;
  const tepe = (x) => {
    const c = new Float64Array(Math.floor(n / 2) + 1);
    for (let i = 0; i < x.length; i++) for (let j = i + 1; j < x.length && x[j] - x[i] < c.length; j++) c[x[j] - x[i]]++;
    const puan = c.map((v, g) => v / Math.max(1, dolu.length * (1 - g / n))), en = puan.subarray(1).reduce((a, b) => Math.max(a, b), 0);
    return [en, puan.findIndex((v, g) => g > 0 && v >= 0.8 * en)];
  };
  const [en, gecikme] = tepe(dolu);
  let esik = 0.3;
  for (let k = 0; k < 20; k++) {
    const s = new Set();
    while (s.size < dolu.length) s.add(Math.floor(r() * n));
    esik = Math.max(esik, tepe([...s].sort((a, b) => a - b))[0]);
  }
  return en > esik ? { P: gecikme * DK } : null;
}

// ---------------------------------------------------------------- yapay satırlar
//
// Her durum { sure, z: kayıtlar, P: doğru dönem, trafik: öteki kayıtların günün saatlerine dağılımı } döndürür. Sıfır,
// bir pazartesinin başıdır.
const tam = (r, a, b) => a + Math.floor(r() * (b - a + 1));
const saatte = (t) => (t % GUN) / SAAT;
const gunleri = (a, b) => (t) => (Math.floor(t / GUN) % 7 < 5 && saatte(t) >= a && saatte(t) < b ? 1 : 0);
const mesai = gunleri(9, 17), gecBaslayan = gunleri(9.0417, 17.3), hepsi = () => 1;
const mesaiAgirlikli = (t) => mesai(t) || 0.01;
const ogleArasi = (t) => (mesai(t) && !(saatte(t) >= 12 && saatte(t) < 13.25) ? 1 : 0);
const gunduz = (t) => 0.15 + 0.85 * Math.exp(-(((saatte(t) - 14) / 4) ** 2));
const acik = (t) => (saatte(t) >= 8 && saatte(t) < 22 ? 1 : 0);
const ogle = (t) => (saatte(t) >= 12 && saatte(t) < 13 ? 1 : 0.1);
const acilisDorugu = (t) => (gunleri(9, 18)(t) ? (saatte(t) < 10 ? 1 : 0.1) : 0);

/** Saniyede `oran` sıklığında gelişigüzel kayıtlar; `kabul` günün saatlerine göre 0..1 */
function gelisiguzel(r, sure, oran, kabul = hepsi) {
  const z = [];
  for (let t = 0; ; ) {
    t -= Math.log(1 - r()) / oran;
    if (t >= sure) return z;
    if (r() < kabul(t)) z.push(Math.floor(t));
  }
}
/** P saniyede bir çalışan iş: gecikme, hata verme olasılığı (dusme), çalışma başına kayıt ve yayıldığı süre (sac) */
function isler(r, sure, P, faz, { dusme = 1, gecikme = 3, kayit = () => 1, sac = 0, kosul = hepsi } = {}) {
  const z = [];
  for (let t = faz; t < sure; t += P) {
    if (!kosul(t) || r() >= dusme) continue;
    const b = t + r() * gecikme;
    for (let i = kayit() - 1; i >= 0; i--) z.push(Math.floor(b + r() * sac * (i > 0)));
  }
  return z;
}
/** Bitince bekleyip yeniden başlayan iş: her turda biraz kayar */
function dongu(r, bas, son, bekle, oyna, enCok = Infinity) {
  const z = [];
  for (let t = bas; t < son && z.length < enCok; t += bekle + r() * oyna) z.push(Math.floor(t));
  return z;
}

const DUZENLI = {
  "saatlik iş, her seferinde": (r) => ({ sure: 2 * GUN, P: SAAT, z: isler(r, 2 * GUN, SAAT, tam(r, 0, 59) * 60) }),
  "saatlik iş, üç seferde bir": (r) => ({ sure: HAFTA, P: SAAT, z: isler(r, HAFTA, SAAT, 0, { dusme: 0.33, gecikme: 20 }) }),
  "saatlik iş + neredeyse o kadar rastgele kayıt": (r) => ({ sure: HAFTA, P: SAAT, z: [...isler(r, HAFTA, SAAT, 420), ...gelisiguzel(r, HAFTA, 0.8 / SAAT)] }),
  "saatlik iş + iki katı rastgele kayıt": (r) => ({ sure: HAFTA, P: SAAT, z: [...isler(r, HAFTA, SAAT, 420), ...gelisiguzel(r, HAFTA, 2 / SAAT)] }),
  "saatlik iş, 20–200 kayıt, 5 dakikaya yayılı": (r) => ({ sure: 2 * GUN, P: SAAT, z: isler(r, 2 * GUN, SAAT, 600, { kayit: () => tam(r, 20, 200), sac: 300 }) }),
  "saatlik iş, saatin 20 dakikası içinde": (r) => ({ sure: HAFTA, P: SAAT, z: isler(r, HAFTA, SAAT, 300, { gecikme: 1200, dusme: 0.6 }) }),
  "5 dakikada bir, haftanın bir gününde": (r) => ({ sure: HAFTA, P: 300, z: isler(r, GUN, 300, 0, { dusme: 0.9 }).map((t) => t + 3 * GUN) }),
  "dakikada bir, iki saat": (r) => ({ sure: 2 * GUN, P: 60, z: isler(r, 2 * SAAT, 60, 0).map((t) => t + 10 * SAAT) }),
  "10 dakikada bir, bir dakika oynar": (r) => ({ sure: GUN, P: 600, z: isler(r, GUN, 600, 0, { gecikme: 60, dusme: 0.7 }) }),
  "her gece 03:00, 10 dakika oynar, 7 gün": (r) => ({ sure: HAFTA, P: GUN, z: isler(r, HAFTA, GUN, 3 * SAAT, { gecikme: 600 }) }),
  "her gece, 5 günün 4'ü": (r) => {
    const atlanan = tam(r, 1, 3);
    return { sure: 5 * GUN, P: GUN, z: isler(r, 5 * GUN, GUN, 7320, { gecikme: 30, kosul: (t) => Math.floor(t / GUN) !== atlanan }) };
  },
  "her gece, 3 gün": (r) => ({ sure: 3 * GUN, P: GUN, z: isler(r, 3 * GUN, GUN, 7320) }),
  "her gece 02:00–05:00 arasında, 30 gün": (r) => ({ sure: 30 * GUN, P: GUN, z: isler(r, 30 * GUN, GUN, 2 * SAAT, { gecikme: 3 * SAAT }) }),
  "her gece 2.000 kayıt, 5–10 saniyede bir": (r) => ({
    sure: HAFTA, P: GUN,
    z: Array.from({ length: 7 }, (_, g) => dongu(r, g * GUN + 3 * SAAT + r() * 20, Infinity, 5, 5, 2000)).flat(),
  }),
  "günde iki kez, 01:00 ve 13:00": (r) => ({ sure: HAFTA, P: 12 * SAAT, z: isler(r, HAFTA, 12 * SAAT, SAAT, { gecikme: 60 }) }),
  "hafta içi 09:00": (r) => ({ sure: 2 * HAFTA, P: GUN, z: isler(r, 2 * HAFTA, GUN, 9 * SAAT, { gecikme: 120, kosul: gunleri(0, 24) }) }),
  "gece susan sitede gece işi, INFO da yazar": (r) => ({
    sure: 10 * GUN, P: GUN, trafik: (t) => acik(t) + (saatte(t) >= 3 && saatte(t) < 3.2 ? 20 : 0),
    z: isler(r, 10 * GUN, GUN, 3 * SAAT, { gecikme: 40, kayit: () => tam(r, 1, 6), sac: 200 }),
  }),
  "gece işi, trafik gündüz yoğun": (r) => ({ sure: HAFTA, P: GUN, trafik: gunduz, z: isler(r, HAFTA, GUN, 2 * SAAT, { gecikme: 90, kayit: () => tam(r, 1, 50), sac: 1200 }) }),
  "haftada bir, 6 hafta": (r) => ({ sure: 6 * HAFTA, P: HAFTA, z: isler(r, 6 * HAFTA, HAFTA, 3 * GUN + 5 * SAAT, { gecikme: 60 }) }),
  "10 saniyede bir yoklama, 3 saat": (r) => ({ sure: GUN, P: 10, z: isler(r, 3 * SAAT, 10, 5, { gecikme: 1 }).map((t) => t + 9 * SAAT) }),
  "bitince 90 saniye bekler": (r) => ({ sure: GUN, P: 91.5, z: dongu(r, 5 * SAAT, 11 * SAAT, 90, 3) }),
  "bitince 45 dakika bekler": (r) => ({ sure: 4 * GUN, P: 2730, z: dongu(r, 500, 4 * GUN, 2700, 60) }),
};
const DUZENSIZ = {
  "sabit sıklık": (r) => ({ sure: HAFTA, z: gelisiguzel(r, HAFTA, (3 + 300 * r() ** 3) / HAFTA) }),
  "3–8 kayıt": (r) => ({ sure: HAFTA, z: Array.from({ length: tam(r, 3, 8) }, () => Math.floor(r() * HAFTA)) }),
  "giderek sıklaşan": (r) => ({ sure: HAFTA, z: gelisiguzel(r, HAFTA, (20 + 300 * r() ** 2) / HAFTA, (t) => t / HAFTA) }),
  "gündüz üç kat sık": (r) => ({ sure: HAFTA, trafik: gunduz, z: gelisiguzel(r, HAFTA, (10 + 400 * r() ** 3) / HAFTA, gunduz) }),
  "gündüz üç kat sık, seyrek": (r) => ({ sure: HAFTA, trafik: gunduz, z: gelisiguzel(r, HAFTA, (8 + 20 * r()) / HAFTA, gunduz) }),
  "öğle saati on kat sık": (r) => ({ sure: HAFTA, trafik: ogle, z: gelisiguzel(r, HAFTA, (20 + 200 * r() ** 2) / HAFTA, ogle) }),
  "%99'u mesaide, seyrek": (r) => ({ sure: 2 * HAFTA, trafik: mesaiAgirlikli, z: gelisiguzel(r, 2 * HAFTA, (20 + 300 * r() ** 2) / (2 * HAFTA), mesaiAgirlikli) }),
  "yalnız mesaide, günde 20–1.000": (r) => ({ sure: 2 * HAFTA, trafik: mesai, z: gelisiguzel(r, 2 * HAFTA, (20 + 980 * r() ** 2) / (8 * SAAT), mesai) }),
  "yalnız mesaide, 09:02:30'da başlar": (r) => ({ sure: 2 * HAFTA, trafik: gecBaslayan, z: gelisiguzel(r, 2 * HAFTA, (20 + 980 * r() ** 2) / (8 * SAAT), gecBaslayan) }),
  "yalnız mesaide, öğle arası boş": (r) => ({ sure: 2 * HAFTA, trafik: ogleArasi, z: gelisiguzel(r, 2 * HAFTA, (20 + 980 * r() ** 2) / (8 * SAAT), ogleArasi) }),
  "yalnız mesaide, ilk saat on kat sık": (r) => ({ sure: 2 * HAFTA, trafik: acilisDorugu, z: gelisiguzel(r, 2 * HAFTA, (20 + 980 * r() ** 2) / (2 * SAAT), acilisDorugu) }),
  "her gün 08:00–22:00 arasında": (r) => ({ sure: 10 * GUN, trafik: acik, z: gelisiguzel(r, 10 * GUN, (20 + 980 * r() ** 2) / (14 * SAAT), acik) }),
  "2–8 arıza, kümeler hâlinde": (r) => {
    const z = gelisiguzel(r, HAFTA, 5 / HAFTA);
    for (let i = tam(r, 2, 8); i > 0; i--) {
      const b = r() * HAFTA, s = 60 + 7200 * r() ** 2;
      for (let j = tam(r, 5, 200); j > 0; j--) z.push(Math.floor(Math.min(HAFTA - 1, b + r() * s)));
    }
    return { sure: HAFTA, z };
  },
  "tek arıza, 5–20 saniyede bir": (r) => {
    const b = r() * GUN;
    return { sure: 2 * GUN, z: dongu(r, b, b + 1800 + r() * 7200, 5, 15) };
  },
  "her gün bir küme, saati rastgele": (r) => ({
    sure: HAFTA,
    z: Array.from({ length: 7 }, (_, g) => [g * GUN + r() * 22 * SAAT, tam(r, 5, 100)]).flatMap(([b, n]) => Array.from({ length: n }, () => Math.floor(b + r() * SAAT))),
  }),
  "araları çok uzayabilen": (r) => {
    const z = [];
    for (let t = 0; z.length < 3000; ) {
      t += Math.exp(6 + 2.5 * Math.sqrt(-2 * Math.log(1 - r())) * Math.cos(2 * Math.PI * r()));
      if (t >= HAFTA) break;
      z.push(Math.floor(t));
    }
    return { sure: HAFTA, z };
  },
  "rastgele, birer dakika arayla yeniden deneme": (r) => ({
    sure: HAFTA, z: gelisiguzel(r, HAFTA, (5 + 60 * r() ** 2) / HAFTA).flatMap((t) => Array.from({ length: tam(r, 1, 4) }, (_, i) => t + 60 * i)),
  }),
};

function poisson(r, m) {
  if (m > 50) return Math.max(0, Math.round(m + Math.sqrt(m) * Math.sqrt(-2 * Math.log(1 - r())) * Math.cos(2 * Math.PI * r())));
  let n = 0;
  for (let t = -Math.log(1 - r()); t < m; t -= Math.log(1 - r())) n++;
  return n;
}
/** Her dakikadaki öteki kayıtlar; haftada ortalama `toplam` tane */
function trafikUret(r, f = hepsi, sure, toplam) {
  const agirlik = Array.from({ length: Math.ceil(sure / DK) }, (_, i) => f(i * DK + DK / 2)), top = agirlik.reduce((a, b) => a + b, 0) || 1;
  return agirlik.map((y) => (toplam ? poisson(r, (toplam * (sure / HAFTA) * y) / top) : 0));
}
const topla = (adetler) => adetler.reduce((F, n) => (F.push(F[F.length - 1] + n), F), [0]);
const say = (z, dakika) => z.reduce((c, t) => (c[Math.floor(t / DK)]++, c), new Array(dakika).fill(0));

// ---------------------------------------------------------------- ölçüm
const [kip, ...secenekler] = process.argv.slice(2);
const sirala = (z) => z.sort((a, b) => a - b);

if (kip === "bul" || kip === "alarm") {
  const [N = 100, tohum = 1] = secenekler.slice(0, 2).map(Number), [ilk, son] = (secenekler[2] ?? "0-99").split("-").map(Number);
  const [satir, alfa] = kip === "bul" ? [50, 0.01] : [1, 0.05];
  console.log(`${N} satır, tohum ${tohum}; ${satir} satırlık bir logda α = ${alfa}; değerler yüzde`);
  const K = Math.min(N, 100); // öteki yöntemlere bakılan satırlar: özilinti yavaştır
  console.log("öteki kayıtlar, haftada:".padEnd(48), ...TRAFIK.map((t) => String(t).padStart(7)), " | ki-kare", "özilinti");
  for (const [ad, uret] of Object.entries(kip === "bul" ? DUZENLI : DUZENSIZ).slice(ilk, son + 1)) {
    const adet = [...TRAFIK, 0, 0].fill(0);
    for (let i = 0; i < N; i++) {
      const r = rastgele(tohum * 1e6 + i * 7919 + ad.length * 101 + (kip === "bul" ? 0 : 5e5));
      const s = uret(r), z = sirala(s.z.filter((t) => t < s.sure));
      const sonuclar = TRAFIK.map((t) => duzen(z, { t0: PAZARTESI, sure: s.sure, F: topla(trafikUret(r, s.trafik, s.sure, t)) }, satir, alfa));
      if (i < K && z.length >= 3) sonuclar.push(kiKare(z), ozilinti(z, r));
      sonuclar.forEach((x, j) => (adet[j] += x && (kip === "alarm" || Math.abs(x.P / s.P - 1) < 0.06) ? 1 : 0));
    }
    const yuzde = adet.map((n, j) => ((100 * n) / (j < TRAFIK.length ? N : K)).toFixed(1).padStart(7));
    console.log(ad.padEnd(48), ...yuzde.slice(0, TRAFIK.length), " |", ...yuzde.slice(TRAFIK.length));
  }
} else if (kip === "program") {
  const [program, L = 100, tohum = 1] = [secenekler[0], ...secenekler.slice(1).map(Number)];
  const durumlar = Object.values({ ...DUZENLI, ...DUZENSIZ }), klasor = mkdtempSync(join(tmpdir(), "veylog-duzenli-"));
  const kelime = (i) => "BKLMNPRSTV"[i % 10] + "aeiou"[Math.floor(i / 10) % 5] + "klmnrst"[Math.floor(i / 50) % 7] + "aeiou"[i % 5] + "rma";
  // Programın bulduğu: düzenli üretilenlerin kaçı (doğru dönemle), düzensizlerin kaçına düzenli dendi
  const sayi = { satir: 0, duzenli: 0, uretilenDuzenli: 0, dogru: 0, uretilenDuzensiz: 0, yanlis: 0 }, farklar = [];
  for (let l = 0; l < L; l++) {
    const r = rastgele(tohum * 1e6 + l * 7919), kaydir = tam(r, 0, 10 * GUN);
    const kayitlar = [], uretilen = new Map();
    let sure = 0, f = [hepsi, gunduz, mesai, acik][l % 4];
    for (let i = tam(r, 1, 8); i > 0; i--) {
      const s = durumlar[Math.floor(r() * durumlar.length)](r);
      sure = Math.max(sure, s.sure);
      if (s.trafik && !uretilen.size) f = s.trafik; // logun öteki kayıtları ilk satırınki gibi dağılır
      const ad = [3 * i, 3 * i + 1, 3 * i + 2].map((x) => kelime(7 * x + l % 7)).join(" ");
      uretilen.set(ad, s);
      for (const t of s.z) if (t < s.sure) kayitlar.push([t, `ERROR: ${ad}`]);
    }
    const toplam = [0, 100, 3_000, 20_000][tam(r, 0, 3)];
    trafikUret(r, f, sure, toplam).forEach((n, i) => { for (; n > 0; n--) kayitlar.push([i * DK + tam(r, 0, 59), "INFO: Sayfa acildi"]); });
    if (!kayitlar.length) continue;
    // Üç logdan birinin kayıtları sırasızdır
    kayitlar.sort((a, b) => (l % 3 ? a[0] - b[0] : a[1].localeCompare(b[1])));
    const dosya = join(klasor, "log.log"), enEski = kayitlar.reduce((a, [t]) => Math.min(a, t), Infinity);
    writeFileSync(dosya, kayitlar.map(([t, m]) => `[${new Date((PAZARTESI + kaydir + t) * 1000).toISOString().slice(0, 19).replace("T", " ")}] local.${m}\n`).join(""));
    const rapor = JSON.parse(execFileSync(program, ["--duzenli", "--bicim", "json", "--hepsi", dosya], { maxBuffer: 1 << 28, env: { ...process.env, VEYLOG_LANG: "tr" } }));

    const t0 = Math.floor((PAZARTESI + kaydir + enEski) / DK) * DK, saniye = (t) => PAZARTESI + kaydir + t - t0;
    const grup = new Map();
    for (const [t, m] of kayitlar) (grup.get(m) ?? grup.set(m, []).get(m)).push(saniye(t));
    const sonAn = kayitlar.reduce((a, [t]) => Math.max(a, saniye(t)), 0), dakika = Math.floor(sonAn / DK) + 1;
    const butun = say(kayitlar.map(([t]) => saniye(t)), dakika);
    const hatalar = [...grup].filter(([m, z]) => m.startsWith("ERROR") && z.length >= 3);
    for (const [m, z] of hatalar) {
      sayi.satir++;
      const kendi = say(sirala(z), dakika), F = topla(butun.map((n, i) => n - kendi[i]));
      const b = duzen(z, { t0, sure: sonAn, F }, hatalar.length, 0.01);
      const beklenen = b && (b.tur === "takvim"
        ? { kind: "calendar", period_seconds: b.P, offset_seconds: b.evre, spread_seconds: b.yayilma, seen: b.gorulen, cycles: b.turSayisi, records: z.length, scheduled_records: b.uyan }
        : { kind: "interval", period_seconds: b.P, offset_seconds: null, spread_seconds: null, seen: b.gorulen, cycles: b.turSayisi, records: z.length, scheduled_records: b.uyan });
      const bulunan = rapor.periodic.rows.find((x) => x.pattern === m.slice(7))?.schedule ?? null;
      if (b) sayi.duzenli++;
      const s = uretilen.get(m.slice(7));
      if (s.P) sayi.uretilenDuzenli++, (sayi.dogru += Math.abs((bulunan?.period_seconds ?? 0) / s.P - 1) < 0.06);
      // Saatleri logunkine uymayan bir satırın düzensiz olduğu söylenemez
      else if (!s.trafik || s.trafik === f) sayi.uretilenDuzensiz++, (sayi.yanlis += bulunan !== null);
      if (JSON.stringify(beklenen) !== JSON.stringify(bulunan)) farklar.push(`log ${l}: beklenen ${JSON.stringify(beklenen)}\n   bulunan ${JSON.stringify(bulunan)}`);
    }
  }
  rmSync(klasor, { recursive: true });
  console.log(`${L} log, ${sayi.satir} satır, ${sayi.duzenli} düzenli; betikle farklı ${farklar.length}`);
  console.log(`düzenli üretilen ${sayi.uretilenDuzenli} satırın ${sayi.dogru} tanesi doğru dönemle bulundu; düzensiz ${sayi.uretilenDuzensiz} satırın ${sayi.yanlis} tanesine düzenli dendi`);
  if (farklar.length) console.log(farklar.slice(0, 20).join("\n"));
  process.exitCode = farklar.length ? 1 : 0;
} else {
  console.error("kullanım: node scripts/arastirma/duzenli.mjs bul|alarm [satır] [tohum] [ilk-son]\n          node scripts/arastirma/duzenli.mjs program <veylog> [log] [tohum]");
  process.exitCode = 2;
}
