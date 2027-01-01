// Karşılaştırmada (`--karsilastir`, src/karsilastirma.rs) yalnızca bir yarıda görülen kalıpların kanıtı: yöntemin
// bağımsız ikinci yazımı. Yapay loglarda, hiçbir şey değişmeden kaç kalıba "güçlü" dediğini ve gerçekten
// değişenlerin kaçını bulduğunu ölçer; iki başka yöntemle ve programın kendisiyle karşılaştırır. Programın parçası
// değildir.
//
//   node scripts/arastirma/kanit.mjs ayni [log] [ayar|son] [ilk-son]               hiçbir şey değişmedi: yanlış "güçlü"
//   node scripts/arastirma/kanit.mjs degisen [log] [ayar|son] [ilk-son]            80 kalıp değişti: bulunan ve yanlış
//   node scripts/arastirma/kanit.mjs program <veylog> [log] [ayar|son] [ilk-son]   program aynı loglarda aynısını mı
//                                                                                  buluyor; artan ve azalanları ne kadar doğru
//
// log: her durumdan kaç log üretileceği. Kural `ayar` loglarıyla seçildi; `son` logları ve yalnızca onlarda olan
// durumlar kural değişmeyecek olunca bir kez çalıştırıldı. ilk-son: durumların bir bölümü ("0-5"); birkaç süreç yan
// yana çalışabilir.
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const DK = 60, SAAT = 3600, GUN = 86_400;
const PAZARTESI = Date.UTC(2026, 9, 19) / 1000;

function rastgele(t) {
  return () => {
    t = (t + 0x6d2b79f5) | 0;
    let x = Math.imul(t ^ (t >>> 15), 1 | t);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}
const normal = (r) => Math.sqrt(-2 * Math.log(1 - r())) * Math.cos(2 * Math.PI * r());
const lognormal = (r, ortanca, s) => ortanca * Math.exp(s * normal(r));
const ustel = (r, ort) => -ort * Math.log(1 - r());
function poisson(r, l) {
  if (l > 50) return Math.max(0, Math.round(l + Math.sqrt(l) * normal(r)));
  let n = 0;
  for (let t = ustel(r, 1); t < l; t += ustel(r, 1)) n++;
  return n;
}

// ---------------------------------------------------------------- yapay loglar (zaman: pazartesi 00:00'dan beri saniye)
const duz = () => 1;
const gunduz = (t) => {
  const s = (t / SAAT) % 24;
  return s > 7 && s < 23 ? 1 + 9 * Math.sin((Math.PI * (s - 7)) / 16) : 1;
};
const mesai = (t) => ((t / SAAT) % 24 >= 9 && (t / SAAT) % 24 < 18 ? 1 : 0);
const haftaSonuSessiz = (t) => gunduz(t) * (Math.floor(t / GUN) % 7 < 5 ? 1 : 0.25);

/** [olay başına ortalama kayıt, olayın süresinin ortancası (sn), sapması] */
const TEK = [1, 0, 0], KISA = [6, 60, 1.5], UZUN = [25, 1800, 1], COK_UZUN = [40, 3600, 0.7];
const KARMA = [TEK, TEK, TEK, TEK, TEK, KISA, KISA, KISA, UZUN, UZUN];

/** sure: log; sonra: karşılaştırma noktasından sonrası; f: trafiğin günü; olay: kalıpların olayları */
const DURUMLAR = {
  "tek kayıtlar, ortadan": { sure: GUN, sonra: 12 * SAAT, olay: [TEK] },
  "kısa olaylar, ortadan": { sure: GUN, sonra: 12 * SAAT, olay: [KISA] },
  "yarım saatlik olaylar, ortadan": { sure: GUN, sonra: 12 * SAAT, olay: [UZUN] },
  "karışık, ortadan": { sure: GUN, sonra: 12 * SAAT },
  "gündüz yoğun, ortadan": { sure: GUN, sonra: 12 * SAAT, f: gunduz },
  "gündüz yoğun, 20:00": { sure: GUN, sonra: 4 * SAAT, f: gunduz },
  "gündüz yoğun, son bir saat": { sure: GUN, sonra: SAAT, f: gunduz },
  "karışık, son bir saat": { sure: GUN, sonra: SAAT },
  "karışık, son on dakika": { sure: GUN, sonra: 10 * DK },
  "gündüz yoğun, 03:00": { sure: GUN, sonra: 21 * SAAT, f: gunduz },
  "7 gün, son gün": { sure: 7 * GUN, sonra: GUN, f: gunduz },
  "7 gün, ortadan": { sure: 7 * GUN, sonra: 3.5 * GUN, f: gunduz },
  "bir saatlik log, ortadan": { sure: SAAT, sonra: 30 * DK, yogunluk: 12 },
  "INFO kaydı yok, ortadan": { sure: GUN, sonra: 12 * SAAT, f: gunduz, bilgi: 0 },
  "30 kalıp yalnız mesaide, 18:00": { sure: GUN, sonra: 6 * SAAT, f: gunduz, mesaide: 30 },
  "50 kalıp gece gündüz aynı, ortadan": { sure: GUN, sonra: 12 * SAAT, f: gunduz, duzgun: 50 },
  "sonrada 20 kalıplık bir kesinti": { sure: GUN, sonra: 12 * SAAT, f: gunduz, kesinti: 20 },
  // Kural seçilirken hiç kullanılmayan durumlar
  "3 gün, son 6 saat": { son: true, sure: 3 * GUN, sonra: 6 * SAAT, f: gunduz },
  "36 saat, son 3 saat": { son: true, sure: 36 * SAAT, sonra: 3 * SAAT, f: gunduz },
  "12 saatlik log, ortadan": { son: true, sure: 12 * SAAT, sonra: 6 * SAAT },
  "14 gün, son 2 gün": { son: true, sure: 14 * GUN, sonra: 2 * GUN, f: gunduz },
  "400 hata kalıbı, ortadan": { son: true, sure: GUN, sonra: 12 * SAAT, f: gunduz, hata: 400 },
  "40 hata kalıbı, 15 INFO, ortadan": { son: true, sure: GUN, sonra: 12 * SAAT, f: gunduz, hata: 40, bilgi: 15 },
  "bir saatlik olaylar, ortadan": { son: true, sure: GUN, sonra: 12 * SAAT, f: gunduz, olay: [TEK, TEK, KISA, COK_UZUN] },
  "sessiz hafta sonu, cuma 18:00": { son: true, sure: 7 * GUN, sonra: 54 * SAAT, f: haftaSonuSessiz },
  "INFO kaydı yok, 3 gün, son 6 saat": { son: true, sure: 3 * GUN, sonra: 6 * SAAT, f: gunduz, bilgi: 0 },
};

/** Yoğunluğu f olan rastgele anlar */
function ornekleyici(f, sure) {
  const n = Math.ceil(sure / 15), c = new Float64Array(n + 1);
  for (let i = 0; i < n; i++) c[i + 1] = c[i] + f((i + 0.5) * 15);
  return (r) => {
    const x = r() * c[n];
    let a = 0, b = n;
    while (b - a > 1) {
      const m = (a + b) >> 1;
      if (c[m] <= x) a = m;
      else b = m;
    }
    return (a + (x - c[a]) / (c[b] - c[a] || 1)) * 15;
  };
}
function olay(r, t, [ortalama, sure, sapma], son) {
  const n = ortalama > 1 ? 1 + Math.floor(ustel(r, ortalama - 1)) : 1, d = sure ? lognormal(r, sure, sapma) : 0;
  return [t, ...Array.from({ length: n - 1 }, () => t + r() * d)].filter((x) => x < son);
}

/** Değişen kalıpların önceki ve sonraki sıklığı */
const DEGISIM = { yeni: [0, 1], kaybolan: [1, 0], artan: [1, 4], azalan: [1, 0.25] };
const HECE = ["ka", "lo", "mi", "ru", "te", "vo", "zu", "ni", "sa", "po"];
const ad = (i) => [7, 11, 13].map((k) => [...String((i + 1) * k * 37 + 1000)].map((x) => HECE[x]).join("")).join(" ");

/** Kalıplar: { ad, info, gercek, t: sıralı saniyeler } ve karşılaştırma noktası */
function uret(r, d, degisen) {
  const { sure, sonra, f = duz, olay: olaylar = KARMA, yogunluk = 1, bilgi = 40, hata = 150 } = d;
  const nokta = sure - sonra, gun = sure / GUN, kaliplar = [];
  const [trafik, mesaide, duzgun] = [f, mesai, duz].map((g) => ornekleyici(g, sure));
  for (let i = 0; i < bilgi; i++) {
    const n = poisson(r, Math.min(4000, lognormal(r, 100, 1.2)) * gun * yogunluk);
    kaliplar.push({ info: true, gercek: "", t: Array.from({ length: n }, () => trafik(r)) });
  }
  for (let i = 0; i < hata; i++) {
    const tur = olaylar[i % olaylar.length], kat = Math.min(2000, lognormal(r, 6, 1.5)) * yogunluk * gun;
    // Değişen 80 kalıp: her türden yirmişer
    const gercek = degisen && i < 80 ? Object.keys(DEGISIM)[Math.floor(i / 10) % 4] : "";
    const sikliklar = DEGISIM[gercek] ?? [1, 1], enSik = Math.max(...sikliklar);
    const an = i >= hata - (d.mesaide ?? 0) ? mesaide : i >= hata - (d.duzgun ?? 0) ? duzgun : trafik;
    let t = [];
    for (let n = poisson(r, kat * (gercek ? 2 * enSik : 1)); n > 0; n--) {
      const x = an(r);
      if (r() < sikliklar[x < nokta ? 0 : 1] / enSik) t.push(...olay(r, x, tur, sure));
    }
    const kesinti = i < (d.kesinti ?? 0);
    if (kesinti) t = olay(r, nokta + r() * sonra * 0.6, [60, 7200, 0.5], sure);
    kaliplar.push({ info: false, gercek: kesinti ? "kesinti" : gercek, t });
  }
  kaliplar.forEach((k, i) => ((k.ad = ad(i)), (k.t = k.t.map(Math.floor).sort((a, b) => a - b))));
  return { nokta, kaliplar: kaliplar.filter((k) => k.t.length) };
}

// ---------------------------------------------------------------- yöntem
const DILIM = 12, EN_AZ_DOLU = 2, ALFA = 0.01, YANLIS_PAYI = 0.05;
const GENEL_YANILGISI = 0.025, OBEK = 5, TEK_YARIDA = 0.05;

const C = (n, k) => {
  let x = 1;
  for (let i = 1; i <= k; i++) x = (x * (n - k + i)) / i;
  return x;
};
/** P(Bin(n, q) ≥ m) */
const kuyruk = (n, m, q) => {
  let t = 0;
  for (let i = m; i <= n; i++) t += C(n, i) * q ** i * (1 - q) ** (n - i);
  return t;
};
/**
 * p[m]: görülen bir kalıbın öteki yarıda hiç, bu yarının n diliminin en az m'sinde görülme ihtimali; olayların
 * sıklığı ne olursa olsun en çok bu. pay: bu yarının süredeki payı. u: dilim başına ortalama olay.
 */
function pDegerleri(n, pay) {
  const oteki = (n * (1 - pay)) / pay, p = [1, pay];
  for (let m = 2; m <= n; m++) {
    const g = (lnu) => {
      const u = Math.exp(lnu);
      return (Math.exp(-u * oteki) * kuyruk(n, m, -Math.expm1(-u))) / -Math.expm1(-u * (oteki + n));
    };
    let [en, yer, adim] = [0, 0, 0.08];
    for (let x = -16; x < 7; x += adim) if (g(x) > en) (en = g(x)), (yer = x);
    for (let tur = 0; tur < 3; tur++) {
      const orta = yer;
      adim /= 10;
      for (let j = -10; j <= 10; j++) if (g(orta + j * adim) > en) (en = g(orta + j * adim)), (yer = orta + j * adim);
    }
    p.push(Math.min(1, en));
  }
  return p;
}

/** Ortancanın alt sınırı (işaret testi); değer azsa null */
function ortancaAlti(degerler, risk) {
  const s = [...degerler].sort((a, b) => a - b), n = s.length;
  let j = 0;
  for (let p = 0.5 ** n; p <= risk && j < n; j++) p += C(n, j + 1) * 0.5 ** n;
  return j ? s[j - 1] : null;
}
/** Kayıtların sonradaki payının alt ve üst sınırı: önce INFO kalıplarından, onlar azsa hepsinden */
function trafikPayi(kaliplar) {
  const sirali = [...kaliplar].sort((a, b) => b.t.length - a.t.length || (a.ad < b.ad ? -1 : 1));
  for (const yalnizInfo of [true, false]) {
    const paylar = (ortanca) => {
      const p = [];
      let [o, s] = [0, 0];
      for (const k of sirali) {
        if (yalnizInfo && !k.info) continue;
        const tesaduf = ortanca === null ? 1 : k.once === 0 ? ortanca ** k.sonra : k.sonra === 0 ? (1 - ortanca) ** k.once : 1;
        if (tesaduf < TEK_YARIDA) continue;
        (o += k.once), (s += k.sonra);
        if (Math.min(o, s) >= OBEK) p.push(s / (o + s)), ([o, s] = [0, 0]);
      }
      return p;
    };
    const sinirlar = (p) => {
      const alt = ortancaAlti(p, GENEL_YANILGISI);
      return alt === null ? null : [alt, 1 - ortancaAlti(p.map((x) => 1 - x), GENEL_YANILGISI)];
    };
    const hepsi = paylar(null), ilk = sinirlar(hepsi);
    if (ilk) return sinirlar(paylar([...hepsi].sort((a, b) => a - b)[hepsi.length >> 1])) ?? ilk;
  }
  return null;
}
/** Benjamini–Hochberg: `sinanan` kalıptan bulunanların en büyük p değeri */
function tesadufSiniri(p, sinanan) {
  return [...p].sort((a, b) => a - b).reduce((e, x, i) => (x <= (YANLIS_PAYI * (i + 1)) / sinanan ? x : e), 0);
}
/** src/columns.rs, burst_slice */
function enKisaDilim(sure) {
  let u = 900;
  while (Math.floor(sure / u) > 96) u *= 2;
  return u;
}

/** Programın yöntemi: { yeni, kaybolan }, her biri { dilim, dilimSaniye, satirlar: [{ kalip, dolu, p, guclu }] } */
function kanitlar({ nokta, kaliplar }, { dilim = DILIM, cift = false } = {}) {
  let [ilk, son] = [kaliplar[0], kaliplar[0]];
  const sonu = (k) => k.t[k.t.length - 1];
  for (const k of kaliplar) {
    if (k.t[0] < ilk.t[0]) ilk = k;
    if (sonu(k) >= sonu(son)) son = k;
    k.once = k.t.filter((t) => t < nokta).length;
    k.sonra = k.t.length - k.once;
  }
  const once = nokta - ilk.t[0], sonra = sonu(son) - nokta + 1, sureP = sonra / (once + sonra);
  const [alt, ust] = trafikPayi(kaliplar) ?? [sureP, sureP], enKisa = enKisaDilim(sonu(son) - ilk.t[0]);
  const yari = (sure, pay, sinir, uzaklik, buYaridaMi) => {
    const dilimSaniye = Math.max(Math.ceil(sure / dilim), enKisa), n = Math.ceil(sure / dilimSaniye);
    const p = pDegerleri(n, pay);
    const satirlar = kaliplar.filter(buYaridaMi).map((kalip) => {
      const dolular = [...new Set(kalip.t.map((t) => Math.floor(uzaklik(t) / dilimSaniye)))].sort((a, b) => a - b);
      let dolu = dolular.length;
      // Denenip bırakılan kural: yan yana iki dolu dilim tek bir olaydır
      if (cift) for (let i = (dolu = 0); i < dolular.length; i++, dolu++) if (dolular[i + 1] === dolular[i] + 1) i++;
      return { kalip, dolu, rastgele: dolu - (kalip === sinir), p: p[dolu - (kalip === sinir)] };
    });
    // Zaten güçlü sayılmayacaklar sınırı yükseltmesin
    const adaylar = satirlar.filter((s) => s.rastgele >= EN_AZ_DOLU && s.p < ALFA);
    const e = tesadufSiniri(adaylar.map((s) => s.p), kaliplar.length);
    for (const s of satirlar) s.guclu = s.rastgele >= EN_AZ_DOLU && s.p <= e;
    return { dilim: n, dilimSaniye, satirlar };
  };
  return {
    yeni: yari(sonra, Math.max(ust, sureP), son, (t) => t - nokta, (k) => !k.once),
    kaybolan: yari(once, Math.max(1 - alt, 1 - sureP), ilk, (t) => nokta - t - 1, (k) => !k.sonra),
  };
}

// ---------------------------------------------------------------- karşılaştırılan yöntemler
/** Her kayıt ayrı bir olay sayılır: b kaydın hepsinin bu yarıya düşme ihtimali, payᵇ (bu programın önceki p değeri) */
function kayitSayisi(log) {
  const { nokta, kaliplar } = log, son = Math.max(...kaliplar.map((k) => k.t[k.t.length - 1])), ilk = Math.min(...kaliplar.map((k) => k.t[0]));
  const sureP = (son - nokta + 1) / (son - ilk + 1), [alt, ust] = trafikPayi(kaliplar) ?? [sureP, sureP];
  return etiketle(log, (k) => Math.max(ust, sureP) ** k.sonra, (k) => Math.max(1 - alt, 1 - sureP) ** k.once);
}
/** INFO trafiğinin eşit böldüğü 24 kutu; dolu kutuların hepsinin bu yarıda olma ihtimali (hipergeometrik) */
function yirmiDortKutu(log) {
  const { nokta, kaliplar } = log, H = 480, B = 24;
  const son = Math.max(...kaliplar.map((k) => k.t[k.t.length - 1])) + 1;
  const kaynak = [(k) => k.info && k.t.length >= 20, (k) => k.t.length >= 20, () => true].map((f) => kaliplar.filter(f).slice(0, 100)).find((l) => l.length >= 6) ?? kaliplar;
  const birikim = kaynak.map((k) => {
    const c = new Float64Array(H + 1);
    for (const t of k.t) c[Math.min(H, 1 + Math.floor((t * H) / son))] += 1 / k.t.length;
    for (let i = 1; i <= H; i++) c[i] += c[i - 1];
    return c;
  });
  const orta = Array.from({ length: H + 1 }, (_, i) => birikim.map((c) => c[i]).sort((a, b) => a - b)[birikim.length >> 1]);
  orta[0] = 0;
  const saat = (t) => {
    const x = Math.min(H, (t * H) / son), i = Math.min(H - 1, Math.floor(x));
    return (orta[i] + (x - i) * (orta[i + 1] - orta[i])) / orta[H];
  };
  const u = saat(nokta), sonda = Math.min(B - 1, Math.max(1, Math.round(B * (1 - u)))), basta = B - sonda;
  const ihtimal = (dolu, bos) => {
    let p = 1;
    for (let i = 0; i < dolu; i++) p *= Math.max(0, B - bos - i) / (B - i);
    return p;
  };
  const dolu = (k, kutu) => new Set(k.t.map(kutu)).size;
  return etiketle(
    log,
    (k) => ihtimal(dolu(k, (t) => Math.min(sonda - 1, Math.floor(((saat(t) - u) / (1 - u)) * sonda))), basta),
    (k) => ihtimal(dolu(k, (t) => Math.min(basta - 1, Math.floor((saat(t) / u) * basta))), sonda),
  );
}
function etiketle({ kaliplar }, yeniP, kaybolanP) {
  const liste = (buYaridaMi, pDegeri) => {
    const satirlar = kaliplar.filter(buYaridaMi).map((kalip) => ({ kalip, p: pDegeri(kalip) }));
    const e = Math.min(ALFA, tesadufSiniri(satirlar.map((s) => s.p), kaliplar.length));
    for (const s of satirlar) s.guclu = s.p <= e;
    return { satirlar };
  };
  return { yeni: liste((k) => !k.once, yeniP), kaybolan: liste((k) => !k.sonra, kaybolanP) };
}
const YONTEMLER = {
  "program": (log) => kanitlar(log),
  "kayıt sayısı": kayitSayisi,
  "24 kutu": yirmiDortKutu,
  "10 dilim": (log) => kanitlar(log, { dilim: 10 }),
  "16 dilim": (log) => kanitlar(log, { dilim: 16 }),
  "yan yana tek": (log) => kanitlar(log, { cift: true }),
};

// ---------------------------------------------------------------- ölçüm
const [kip, ...secenekler] = process.argv.slice(2), program = kip === "program" ? secenekler.shift() : null;
const [adet = "60", kume = "ayar", bolum = "0-99"] = secenekler, N = Number(adet), [ilkDurum, sonDurum] = bolum.split("-").map(Number);
const TOHUM = { ayar: 11, son: 700_000_001 }[kume];
const say = (x, hane = 2) => x.toFixed(hane).replace(".", ","), yuzde = (a, b) => (b ? String(Math.round((100 * a) / b)) : "–");
const durumlar = Object.entries(DURUMLAR).map(([ad, d], no) => ({ ad, d, no })).filter(({ d }) => kume === "son" || !d.son).slice(ilkDurum, sonDurum + 1);
const logu = (no, d, degisen, i) => uret(rastgele(TOHUM + (2 * no + degisen) * 1_000_003 + i * 7_919), d, degisen);
/** Listedeki bir kalıp: 1 doğru, 0 yanlış, null: değişti ama bu listenin aradığı değişim değil */
const DOGRUSU = {
  yeni: (g) => (g === "yeni" ? 1 : g === "artan" || g === "kesinti" ? null : 0),
  kaybolan: (g) => (g === "kaybolan" ? 1 : g === "azalan" ? null : 0),
  // Noktadan önce başlayıp sonra da süren bir olay, yeni çıkan ya da kaybolan bir kalıbı iki yarıda da gösterir
  artan: (g) => (["artan", "yeni", "kesinti"].includes(g) ? 1 : 0),
  azalan: (g) => (["azalan", "kaybolan"].includes(g) ? 1 : 0),
};

if (!TOHUM || !(N > 0) || !["ayni", "degisen", "program"].includes(kip)) {
  console.error("kullanım: node scripts/arastirma/kanit.mjs ayni|degisen [log] [ayar|son] [ilk-son]\n          node scripts/arastirma/kanit.mjs program <veylog> [log] [ayar|son] [ilk-son]");
  process.exitCode = 2;
} else if (kip !== "program") {
  const degisen = kip === "degisen", adlar = Object.keys(YONTEMLER);
  console.log(degisen
    ? `${N} log, ${kume}; yeni çıkan ve kaybolan 40 kalıptan "güçlü" denenler, yüzde / log başına yanlış "güçlü"`
    : `${N} log, ${kume}; hiçbir şey değişmedi: log başına yanlış "güçlü"`);
  console.log("".padEnd(36), "tesadüfen listelenen", ...adlar.map((a) => a.padStart(13)));
  for (const { ad, d, no } of durumlar) {
    const sonuc = adlar.map(() => [0, 0]);
    let [tesaduf, gercek] = [0, 0];
    for (let i = 0; i < N; i++) {
      const log = logu(no, d, degisen, i);
      adlar.forEach((yontem, y) => {
        const bulunan = YONTEMLER[yontem](log);
        for (const liste of ["yeni", "kaybolan"]) {
          for (const { kalip, guclu } of bulunan[liste].satirlar) {
            const dogru = DOGRUSU[liste](kalip.gercek);
            if (y === 0) (tesaduf += dogru === 0), (gercek += dogru === 1);
            if (guclu && dogru !== null) sonuc[y][dogru]++;
          }
        }
      });
    }
    const hucreler = sonuc.map(([yanlis, dogru]) => (degisen ? `${yuzde(dogru, gercek)} / ${say(yanlis / N)}` : say(yanlis / N)).padStart(13));
    console.log(ad.padEnd(36), say(tesaduf / N, 1).padStart(20), ...hucreler);
  }
} else {
  const klasor = mkdtempSync(join(tmpdir(), "veylog-kanit-")), farklar = [];
  const zaman = (t) => new Date((PAZARTESI + t) * 1000).toISOString().slice(0, 19).replace("T", " ");
  let karsilastirilan = 0;
  const basliklar = ["artan", "güçlüsü", "azalan", "güçlüsü"];
  console.log(`${N} log, ${kume}; artan ve azalanların hepsi ve kanıtı güçlü olanları: bulunan yüzde / log başına yanlış`);
  console.log("".padEnd(36), ...basliklar.map((b) => b.padStart(8)), " | değişen:", ...basliklar.map((b) => b.padStart(12)));
  for (const { ad: adi, d, no } of durumlar) {
    const hucreler = [];
    for (const degisen of [false, true]) {
      // [yanlış, doğru], [yanlış, doğru] güçlü olanlar, iki yarıda da görülen gerçek değişimler
      const sayi = { artan: [[0, 0], [0, 0], 0], azalan: [[0, 0], [0, 0], 0] };
      for (let i = 0; i < N; i++) {
        const log = logu(no, d, degisen, i), beklenen = kanitlar(log), dosya = join(klasor, "log.log");
        const kayitlar = log.kaliplar.flatMap((k, s) => k.t.map((t) => [t, s, `[${zaman(t)}] local.${k.info ? "INFO" : "ERROR"}: ${k.ad}\n`]));
        writeFileSync(dosya, kayitlar.sort((a, b) => a[0] - b[0] || a[1] - b[1]).map((k) => k[2]).join(""));
        const cikti = execFileSync(program, ["--karsilastir", zaman(log.nokta), "--bicim", "json", "--hepsi", dosya], { maxBuffer: 1 << 28 });
        const rapor = JSON.parse(cikti).comparison, kalipla = new Map(log.kaliplar.map((k) => [k.ad, k]));
        for (const [liste, alan] of [["yeni", "new"], ["kaybolan", "gone"]]) {
          const b = beklenen[liste], g = rapor[alan], satirlar = new Map(g.rows.map((s) => [s.pattern, s]));
          const fark = (ne) => farklar.push(`${adi}, ${degisen ? "değişen" : "aynı"}, log ${i}, ${liste}: ${ne}`);
          if (b.satirlar.length && (b.dilim !== g.slices || b.dilimSaniye !== g.slice_seconds)) fark(`dilimler ${b.dilim} × ${b.dilimSaniye}, programda ${g.slices} × ${g.slice_seconds}`);
          if (b.satirlar.length !== g.count) fark(`${b.satirlar.length} satır, programda ${g.count}`);
          for (const { kalip, dolu, p, guclu } of b.satirlar) {
            const s = satirlar.get(kalip.ad);
            karsilastirilan++;
            if (s?.slices_seen !== dolu || s.confidence !== (guclu ? "strong" : "weak") || Math.abs(s.p_value / p - 1) > 1e-4) {
              fark(`${kalip.ad}: ${dolu} dilim, p ${p}, ${guclu ? "güçlü" : "zayıf"}; programda ${s?.slices_seen}, ${s?.p_value}, ${s?.confidence}`);
            }
          }
        }
        for (const [liste, alan] of [["artan", "increased"], ["azalan", "decreased"]]) {
          for (const s of rapor[alan].rows) {
            const dogru = DOGRUSU[liste](kalipla.get(s.pattern)?.gercek);
            sayi[liste][0][dogru]++;
            if (s.confidence === "strong") sayi[liste][1][dogru]++;
          }
          for (const k of log.kaliplar) if (k.once && k.sonra && DOGRUSU[liste](k.gercek)) sayi[liste][2]++;
        }
      }
      for (const liste of ["artan", "azalan"]) {
        const [listelenen, guclu, hepsi] = sayi[liste];
        for (const [yanlis, dogru] of [listelenen, guclu]) {
          hucreler.push(degisen ? `${yuzde(dogru, hepsi)} / ${say(yanlis / N)}`.padStart(12) : say(yanlis / N).padStart(8));
        }
      }
    }
    console.log(adi.padEnd(36), ...hucreler.slice(0, 4), " |         ", ...hucreler.slice(4));
  }
  rmSync(klasor, { recursive: true });
  console.log(`${karsilastirilan} yeni çıkan ve kaybolan kalıp programla karşılaştırıldı; farklı: ${farklar.length}`);
  if (farklar.length) console.log(farklar.slice(0, 20).join("\n"));
  process.exitCode = farklar.length ? 1 : 0;
}
