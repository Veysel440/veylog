// Hata yaşam döngüsü prototipi: bir hata durdu mu, yeni mi, büyüyor mu, sönüyor mu? Programın parçası değildir.
//
//   node scripts/arastirma/yasam.mjs [log sayısı] [son|ayar] [bölüm]
//
// Bölümler: sinir, durdu, secenek, saat, sayi, kaybolan, egilim, aralikli, etiket, gunler; verilmezse hepsi.
// Loglar tohumlu ve yapaydır, her satırın gerçek durumu bilinir. Bir logda 120 hata satırı (adedin ortancası 12) ve
// 40 INFO satırı (ortancası günde 100) vardır. Sabitler yalnızca "ayar" tohumlarıyla seçildi, belgedeki sayılar "son"
// tohumlarındandır. Bugünkü programın yaptığı yaklaşık olarak taklit edilir (bkz. bol), birebir değil.

const N = Number(process.argv[2] ?? 100), KUME = process.argv[3] ?? "son", BOLUM = process.argv[4];
if (!(N > 0) || !["ayar", "son"].includes(KUME)) throw new Error("kullanım: yasam.mjs [log sayısı] [son|ayar] [bölüm]");
/** Ayar ve son sınama tohumları ayrıktır */
const tohum = (senaryo, i) => (KUME === "ayar" ? 1 : 500_000_001) + senaryo * 1_000_003 + i * 101;

const KUTU = 24; //      ayar verisinde seçildi (bkz. secenek)
const P_SINIR = 0.01; // bu ikisi ve KAT, programdaki --karsilastir'dan
const PAY = 0.05;
const KAT = 2;
const SAAT = 60, GUN = 1440; // zaman birimi dakikadır

// ---------------------------------------------------------------- rastgelelik ve dağılımlar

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
const ustel = (r, ortalama) => -ortalama * Math.log(1 - r());
function poisson(r, l) {
  if (!(l > 0)) return 0;
  if (l > 50) return Math.max(0, Math.round(l + Math.sqrt(l) * normal(r)));
  let n = 0;
  for (let p = r(), sinir = Math.exp(-l); p > sinir; p *= r()) n++;
  return n;
}
const LF = [0];
const lnFak = (n) => {
  for (let i = LF.length; i <= n; i++) LF.push(LF[i - 1] + Math.log(i));
  return LF[n];
};
/** P(X ≥ k), X ~ Binom(n, p) */
function binomUst(n, k, p) {
  if (k <= 0) return 1;
  if (k > n || p <= 0) return 0;
  if (p >= 1) return 1;
  const terim = (i) => Math.exp(lnFak(n) - lnFak(i) - lnFak(n - i) + i * Math.log(p) + (n - i) * Math.log1p(-p));
  let ust = 0, alt = 0;
  if (k > n * p) for (let i = k; i <= n; i++) ust += terim(i);
  else for (let i = 0; i < k; i++) alt += terim(i);
  return Math.min(1, k > n * p ? ust : 1 - alt);
}
/** P(Z ≥ z), standart normal; erfc için Chebyshev açılımı, bağıl hata 1,2e-7'den az */
function normalUst(z) {
  const x = Math.abs(z) / Math.SQRT2, t = 1 / (1 + 0.5 * x);
  const c = [
    -1.26551223, 1.00002368, 0.37409196, 0.09678418, -0.18628806, 0.27886807, -1.13520398, 1.48851587, -0.82215223, 0.17087277,
  ];
  const y = (t * Math.exp(-x * x + c.reduceRight((s, a) => s * t + a, 0))) / 2;
  return z >= 0 ? y : 1 - y;
}
/** Benjamini–Hochberg: seçilen p değerlerinin en büyüğü; hiçbiri seçilmezse −1 */
function bhEsigi(ps, oran = PAY) {
  const s = [...ps].sort((a, b) => a - b);
  let esik = -1;
  s.forEach((p, i) => p <= (oran * (i + 1)) / s.length && (esik = p));
  return esik;
}
const ortanca = (d) => {
  const s = [...d].sort((a, b) => a - b), n = s.length;
  return n ? (s[(n - 1) >> 1] + s[n >> 1]) / 2 : NaN;
};
const sonAn = (t) => t[t.length - 1];

// ---------------------------------------------------------------- yöntem

/** N eşit şanstan n'si dolu. Son k şansın hepsinin boş kalma ihtimali: C(N−k, n) / C(N, n) */
function sonBos(N, n, k) {
  if (k <= 0 || n <= 0) return 1;
  if (N - k < n) return 0;
  let ln = 0;
  for (let i = 0; i < n; i++) ln += Math.log((N - k - i) / (N - i));
  return Math.exp(ln);
}

/** Satırın trafik saatindeki anları (0..1) → sondaki ve baştaki sessizlik şansla açıklanır mı? */
function sessizlik(us, B = KUTU, bastan = false) {
  const dolu = new Uint8Array(B);
  for (const u of us) dolu[Math.min(B - 1, Math.floor(u * B))] = 1;
  const ilk = dolu.indexOf(1), son = dolu.lastIndexOf(1);
  let n = 0;
  for (const d of dolu) n += d;
  return {
    // Şanslar, ilk dolu kutudan sonraki kutulardır; bastan: logun bütün kutuları
    durdu: bastan ? sonBos(B, n, B - 1 - son) : sonBos(B - 1 - ilk, n - 1, B - 1 - son),
    basladi: sonBos(son, n - 1, ilk), // ayna görüntüsü: son dolu kutudan önceki kutular
  };
}

/** Görülmeler arasındaki en uzun boşluk: m iç dolu kutu, m + 1 aralık, P ≤ (m + 1)·C(N−g, m) / C(N, m) */
function icBosluk(us, B = KUTU) {
  const yer = [...new Set(us.map((u) => Math.min(B - 1, Math.floor(u * B))))], m = yer.length - 2;
  if (m < 0) return 1;
  let g = 0;
  for (let i = 1; i < yer.length; i++) g = Math.max(g, yer[i] - yer[i - 1] - 1);
  return Math.min(1, (m + 1) * sonBos(yer[m + 1] - yer[0] - 1, m, g));
}

/** c: hücre başına ağırlık → 0'dan 1'e giden, hücre içinde doğrusal saat */
function saat(ilk, son, c) {
  const D = c.length - 1, en = (son - ilk) / D;
  const u = (t) => {
    const x = Math.min(D, Math.max(0, (t - ilk) / en)), i = Math.min(D - 1, Math.floor(x));
    return (c[i] + (x - i) * (c[i + 1] - c[i])) / c[D];
  };
  return { ilk, son, u };
}
const HUCRE = 480;
/** Satırın kayıtlarının birikimli payı, HUCRE + 1 noktada */
function birikim(t, ilk, son) {
  const c = new Float64Array(HUCRE + 1), en = (son - ilk) / HUCRE;
  for (const x of t) c[Math.min(HUCRE, 1 + Math.floor((x - ilk) / en))] += 1 / t.length;
  for (let i = 1; i <= HUCRE; i++) c[i] += c[i - 1];
  return c;
}
const uclar = (log) => [Math.min(...log.map((s) => s.t[0])), Math.max(...log.map((s) => sonAn(s.t)))];

/** Yalnızca karşılaştırma için: satırların toplamı, satır başına en çok 100 kayıt ağırlığında */
function toplamSaat(log, kaynak = log.filter((s) => s.info)) {
  const [ilk, son] = uclar(log), c = new Float64Array(HUCRE + 1);
  if (kaynak.reduce((a, s) => a + Math.min(100, s.t.length), 0) < 200) kaynak = log;
  for (const s of kaynak) birikim(s.t, ilk, son).forEach((x, i) => (c[i] += Math.min(100, s.t.length) * x));
  return saat(ilk, son, c);
}

/**
 * Trafik saati: INFO satırlarının birikimli paylarının ortancası; en az 20 kayıtlı, en çok 100 satır. Böyle 6 INFO satırı
 * yoksa hataların kendisi de katılır, o da yoksa toplam kullanılır. Ortanca olduğu için, INFO satırlarının yarısından azı
 * kendi düzenine göre yazıyorsa (gece işi, yeni sürümün yeni satırları) saat bozulmaz.
 */
function trafikSaati(log) {
  const [ilk, son] = uclar(log), cok = log.filter((s) => s.t.length >= 20).sort((a, b) => b.t.length - a.t.length);
  let kaynak = cok.filter((s) => s.info);
  if (kaynak.length < 6) kaynak = cok;
  if (kaynak.length < 6) return toplamSaat(log);
  const F = kaynak.slice(0, 100).map((s) => birikim(s.t, ilk, son));
  return saat(ilk, son, Float64Array.from({ length: HUCRE + 1 }, (_, i) => (i ? ortanca(F.map((c) => c[i])) : 0)));
}

const kutula = (us, B = KUTU) => {
  const x = new Float64Array(B);
  for (const u of us) x[Math.min(B - 1, Math.floor(u * B))]++;
  return x;
};
/** Kutulu Laplace: kutunun sırası ile sayısının bağıntısı. Varyans, kutuların kendi aralarında yer değiştirmesinden. */
function egilim(us, B = KUTU) {
  const x = kutula(us, B), ort = us.length / B;
  let sc = 0, cc = 0, ss = 0;
  for (let j = 0; j < B; j++) {
    const c = j - (B - 1) / 2;
    sc += c * x[j];
    cc += c * c;
    ss += (x[j] - ort) ** 2;
  }
  let bas = 0.5, son = 0.5; // ilk ve son üçte birdeki kayıtlar
  for (const u of us) {
    if (u < 1 / 3) bas++;
    if (u >= 2 / 3) son++;
  }
  return { z: ss ? sc / Math.sqrt((cc * ss) / (B - 1)) : 0, kat: son / bas };
}

// ---------------------------------------------------------------- sentetik log

const duz = () => 1;
const saati = (t) => (t / SAAT) % 24;
const gunduz = (t) => (saati(t) > 7 && saati(t) < 23 ? 1 + 9 * Math.sin((Math.PI * (saati(t) - 7)) / 16) : 1); // 15:00'te 10
const kapali = (t) => (saati(t) < 7 ? 0 : 1);
const mesai = (t) => (saati(t) >= 9 && saati(t) < 18 ? 1 : 0);

/** g biçimli yoğunluktan an seçer: dakikalık birikimli toplam ters çevrilir */
function ornekleyici(g, bas, son) {
  const n = Math.round(son - bas), c = new Float64Array(n + 1);
  for (let i = 0; i < n; i++) c[i + 1] = c[i] + g(bas + i + 0.5);
  return {
    toplam: c[n],
    pay: (t) => c[Math.max(0, Math.min(n, Math.round(t - bas)))] / c[n],
    al(r) {
      const x = r() * c[n];
      let a = 0, b = n;
      while (b - a > 1) {
        const m = (a + b) >> 1;
        if (c[m] <= x) a = m;
        else b = m;
      }
      return bas + a + (x - c[a]) / (c[b] - c[a] || 1);
    },
  };
}

/**
 * Bir satırın kayıt anları. bagimsiz: Poisson. obek: 5–20 kayıtlık kümeler, içinde ortalama 0,3 dakika ara. dalga: ln hızın
 * bağlantı süresi 2 saat, sapması 1 (Ornstein–Uhlenbeck). aralikli: ortalama 1 saat var, 4 saat yok.
 */
function anlar(r, bicim, beklenen, g, bas, son, hazir) {
  const o = hazir ?? ornekleyici(g, bas, son), T = son - bas;
  if (!o.toplam) return [];
  if (bicim === "bagimsiz") return Array.from({ length: poisson(r, beklenen) }, () => o.al(r));
  if (bicim === "obek") {
    const t = [];
    for (let m = poisson(r, beklenen / 12.5); m > 0; m--) {
      for (let x = o.al(r), j = 5 + Math.floor(16 * r()); j > 0 && x < son; j--, x += ustel(r, 0.3)) t.push(x);
    }
    return t;
  }
  let kendi;
  if (bicim === "dalga") {
    const adim = 10, a = Math.exp(-adim / 120), w = [normal(r)];
    for (let j = 1; j * adim < T; j++) w.push(a * w[j - 1] + Math.sqrt(1 - a * a) * normal(r));
    kendi = (x) => g(x) * Math.exp(w[Math.min(w.length - 1, Math.floor((x - bas) / adim))]);
  } else {
    const acik = [];
    for (let x = bas - 300 * r(), a = r() < 0.2; x < son; a = !a) {
      const y = x + ustel(r, a ? 60 : 240);
      if (a) acik.push([x, y]);
      x = y;
    }
    kendi = (x) => (acik.some(([a, b]) => x >= a && x < b) ? g(x) : 0);
  }
  return anlar(r, "bagimsiz", beklenen, kendi, bas, son);
}

/**
 * Bir log: önce INFO satırları, sonra hatalar; durumu değişen hatalar baştadır. Süresi `gun` gün, son günün `biter` saatinde
 * biter. an: durma anı (logun payı). Uzun loglarda adet, günün kareköküyle artar; hizSabit ile gün sayısıyla.
 */
function uret(r, s) {
  const { gun = 1, biter = 0, g = duz, bicim = "bagimsiz", an = 0.8, hata = 120 } = s;
  const { durdu = 0, yeni = 0, buyuyor = 0, sonuyor = 0, aralikli = 0 } = s;
  const T = gun * GUN, son = 10 * GUN + T + biter * SAAT, bas = son - T;
  const ana = ornekleyici(g, bas, son), hep = ornekleyici(duz, bas, son), log = [];
  if (!s.infoYok) {
    const gec = s.infoYeni && ornekleyici((x) => (x < bas + T / 2 ? 0 : g(x)), bas, son); // yeni sürümün yeni satırları
    for (let i = 0; i < 40 + (s.infoYeni ?? 0); i++) {
      const n = poisson(r, Math.min(3000, lognormal(r, s.infoAz ? 5 : 100, 1.2) * gun));
      const o = i >= 40 ? gec : s.infoDuz || (s.geceIsi && i < 4) ? hep : ana;
      log.push({ info: true, t: Array.from({ length: n }, () => (i < s.toplu ? son - 15 + 10 * r() : o.al(r))) });
    }
  }
  for (let i = 0; i < hata; i++) {
    const beklenen = s.nadir ? 2 + 3 * r() : Math.min(3000, lognormal(r, 12, 1.5) * (s.hizSabit ? gun : Math.sqrt(gun)));
    const kes = bas + (an === "rastgele" ? 0.5 + 0.45 * r() : an) * T;
    const b = i < aralikli ? "aralikli" : bicim === "karma" ? ["bagimsiz", "bagimsiz", "obek", "dalga"][i % 4] : bicim;
    let gercek = "suruyor", gi = g, t;
    if (i < aralikli) gercek = "aralikli";
    else if (i < durdu) {
      gercek = "durdu";
      gi = (x) => (x < kes && (!s.gecGelen || x >= bas + 0.5 * T) ? g(x) : 0);
    } else if (i < durdu + yeni) {
      gercek = "yeni";
      gi = (x) => (x >= bas + 0.5 * T ? g(x) : 0);
    } else if (i < durdu + yeni + buyuyor) {
      gercek = "buyuyor";
      gi = (x) => g(x) * 4 ** ((x - bas) / T);
    } else if (i < durdu + yeni + buyuyor + sonuyor) {
      gercek = "sonuyor";
      gi = (x) => g(x) * 4 ** ((bas - x) / T);
    } else if (s.kendiSaati && i >= hata - 30) gi = mesai;
    if (s.isler && i >= hata - 20) {
      // Zamanlanmış işler: yarısı her gece 03:00'te 1–3 kayıt, yarısı saatte bir
      t = [];
      if (i % 2) {
        for (let d = Math.ceil((bas - 180) / GUN) * GUN + 180; d < son; d += GUN) {
          for (let j = Math.floor(3 * r()); j >= 0; j--) t.push(Math.min(son, d + 5 * r()));
        }
      } else for (let h = bas + 60 * r(); h < son; h += 60) t.push(h);
    } else t = anlar(r, b, beklenen, gi, bas, son, gi === g ? ana : undefined);
    log.push({ gercek, t, kesPayi: gercek === "durdu" ? ana.pay(kes) : 1 });
  }
  for (const x of log) x.t.sort((a, b) => a - b);
  return log.filter((x) => x.t.length);
}

/** Bütün kurallar aynı bilgiyi görür: logun uçları, trafik saati, hata satırları ve onların trafik saatindeki anları */
function hazirla(log, saatKur = trafikSaati) {
  const k = saatKur(log), h = log.filter((s) => !s.info);
  return { ...k, h, us: h.map((s) => s.t.map(k.u)) };
}

// ---------------------------------------------------------------- kurallar

/** p değerlerinden sözü edilecek satırlar: p ≤ 0,01 ve BH; tek kayıtlı satır sınanamaz */
const secim = (L, p) => {
  const esik = Math.min(P_SINIR, bhEsigi(p.filter((_, j) => L.h[j].t.length > 1)));
  return p.map((x, j) => L.h[j].t.length > 1 && x <= esik);
};
const solow = (t, ilk, son) => (t.length < 2 ? 1 : ((sonAn(t) - ilk) / (son - ilk)) ** (t.length - 1));
/** Kayıtlar arasında 10 dakikadan kısa aralar tek öbek sayılır */
const obekler = (t) => t.filter((x, i) => !i || x - t[i - 1] >= 10);
/** Solow'un Bayes çarpanı B = (n−1) / ((1/u)^(n−1) − 1). Durmanın önsel olasılığı %10, sonseli en az %95 */
function bayes(us) {
  const n = us.length - 1, u = (sonAn(us) - us[0]) / (1 - us[0]);
  return n > 1 && u > 0 && (9 * (n - 1)) / (u ** (1 - n) - 1) <= 0.05 / 0.95;
}

const ONERI = `${KUTU} kutu, trafik`;
/** "Durdu" diyen kurallar: log → her hata satırı için evet ya da hayır */
const DURDU = {
  "1 saattir yok": (L) => L.h.map((s) => L.son - sonAn(s.t) > 60),
  "son %10'da yok": (L) => L.h.map((s) => L.son - sonAn(s.t) > 0.1 * (L.son - L.ilk)),
  "bugünkü kaybolan, ortadan": (L) => L.h.map((s) => sonAn(s.t) < (L.ilk + L.son) / 2),
  "bugünkü kaybolan, %80'den": (L) => L.h.map((s) => sonAn(s.t) < L.ilk + 0.8 * (L.son - L.ilk)),
  "Solow, saat": (L) => secim(L, L.h.map((s) => solow(s.t, s.t[0], L.son))),
  "Solow, trafik": (L) => secim(L, L.us.map((u) => solow(u, u[0], 1))),
  [ONERI]: (L) => secim(L, L.us.map((u) => sessizlik(u).durdu)),
};
const SECENEK = {
  "Solow, Bayes": (L) => L.us.map(bayes),
  "Solow, 10 dk'lık öbekler": (L) => secim(L, L.h.map((s) => solow(obekler(s.t).map(L.u), L.u(s.t[0]), 1))),
  "24 kutu, logun başından": (L) => secim(L, L.us.map((u) => sessizlik(u, KUTU, true).durdu)),
  ...Object.fromEntries([12, 24, 48, 96].map((B) => [`${B} kutu`, (L) => secim(L, L.us.map((u) => sessizlik(u, B).durdu))])),
};

/**
 * Bugünkü --karsilastir'ın yaklaşığı: log verilen anda bölünür, trafiğin payı ölçülür, sayılar satırın dalgasına (φ)
 * bölünür, koşullu binom sınanır, eşik BH iledir. φ önceki yarının 24 kutusundan; 20'den az kayıtta ötekilerin ortancası.
 */
function bol(L, pay = 0.5) {
  const an = L.ilk + pay * (L.son - L.ilk), uo = L.u(an), oran = (1 - uo) / uo, p0 = oran / (1 + oran);
  const onceki = L.h.map((s) => s.t.filter((x) => x < an).length);
  const fi = L.us.map((u, j) => {
    if (onceki[j] < 20) return NaN;
    const ort = onceki[j] / KUTU, x = kutula(u.slice(0, onceki[j]).map((x) => x / uo));
    return Math.max(1, x.reduce((q, y) => q + (y - ort) ** 2 / ort, 0) / (KUTU - 1));
  });
  const genel = ortanca(fi.filter((x) => x === x)) || 1;
  const satir = L.h.map((s, j) => {
    const once = onceki[j], sonra = s.t.length - once, f = fi[j] || genel, a = Math.round(once / f), b = Math.round(sonra / f);
    return { once, sonra, kat: sonra / once / oran, artis: binomUst(a + b, b, p0), azalis: binomUst(a + b, a, 1 - p0) };
  });
  const aday = satir.filter((x) => x.once && x.sonra);
  const [eA, eZ] = ["artis", "azalis"].map((k) => Math.min(P_SINIR, bhEsigi(aday.map((x) => x[k]))));
  return satir.map((x) => ({
    ...x,
    artan: x.once > 0 && x.sonra >= 2 && x.kat >= KAT && x.artis <= eA,
    azalan: x.sonra > 0 && x.once >= 2 && x.kat <= 1 / KAT && x.azalis <= eZ, // bugün yok; aynı sınamanın öbür ucu
  }));
}

/** Mann–Kendall, kutuların sayıları üstünde; eşitlik düzeltmeli */
function mannKendall(us) {
  const x = kutula(us), B = x.length, esit = new Map();
  let S = 0, v = B * (B - 1) * (2 * B + 5);
  for (let i = 0; i < B; i++) {
    esit.set(x[i], (esit.get(x[i]) ?? 0) + 1);
    for (let j = i + 1; j < B; j++) S += Math.sign(x[j] - x[i]);
  }
  for (const t of esit.values()) v -= t * (t - 1) * (2 * t + 5);
  return v > 0 ? (S - Math.sign(S)) / Math.sqrt(v / 18) : 0;
}
const yarilar = (L, t) => {
  const orta = (L.ilk + L.son) / 2, a = t.filter((x) => x < orta).length;
  return [a, t.length - a];
};
/** z değerinden söz: BH'den geçen ve son üçte biri ilk üçte birin en az 2 katı (ya da yarısı) olan satırlar */
const egilimSozu = (L, z) => {
  const e = L.us.map((u) => ({ z: z(u), kat: egilim(u).kat }));
  const art = secim(L, e.map((x) => normalUst(x.z))), az = secim(L, e.map((x) => normalUst(-x.z)));
  return e.map((x, j) => (art[j] && x.kat >= KAT ? 1 : az[j] && x.kat <= 1 / KAT ? -1 : 0));
};
/** Eğilim söyleyen kurallar: +1 büyüyor, −1 sönüyor, 0 söz yok */
const EGILIM = {
  "yarılar 2 kat": (L) => L.h.map(({ t }) => {
    const [a, b] = yarilar(L, t);
    return t.length < 2 ? 0 : b >= KAT * a ? 1 : a >= KAT * b ? -1 : 0;
  }),
  "Laplace, saat, p < 0,01": (L) => L.h.map(({ t }) => {
    const z = Math.sqrt(12 / t.length) * t.reduce((a, x) => a + (x - L.ilk) / (L.son - L.ilk) - 0.5, 0);
    return t.length < 2 ? 0 : z >= 2.326 ? 1 : z <= -2.326 ? -1 : 0;
  }),
  "bugünkü artan + azalan, ortadan": (L) => bol(L).map((x) => (x.artan ? 1 : x.azalan ? -1 : 0)),
  "Mann–Kendall, 24 kutu, trafik": (L) => egilimSozu(L, mannKendall),
  "kutulu Laplace, trafik": (L) => egilimSozu(L, (u) => egilim(u).z),
};

/** Her satıra tek ad veren kurallar; null: söz yok */
const ETIKET = {
  "ilk akla gelen kural": (L) => L.h.map(({ t }) => {
    const [a, b] = yarilar(L, t);
    if (L.son - sonAn(t) > 60) return "durdu";
    if (t[0] - L.ilk > 60) return "yeni";
    return b >= KAT * a ? "buyuyor" : a >= KAT * b ? "sonuyor" : "suruyor";
  }),
  "bugünkü karşılaştırma, ortadan": (L) => bol(L).map((x) => (!x.sonra ? "durdu" : !x.once ? "yeni" : x.artan ? "buyuyor" : null)),
  "sınanmış etiket": (L) => {
    const s = L.us.map((u) => sessizlik(u)), durdu = secim(L, s.map((x) => x.durdu)), yeni = secim(L, s.map((x) => x.basladi));
    const e = EGILIM["kutulu Laplace, trafik"](L);
    return L.us.map((u, j) => {
      if (durdu[j]) return "durdu";
      if (yeni[j]) return "yeni";
      return e[j] ? (e[j] > 0 ? "buyuyor" : "sonuyor") : sonAn(u) > 0.95 ? "suruyor" : null;
    });
  },
};

// ---------------------------------------------------------------- tablolar

const sayi = (x, hane = 2) => x.toFixed(hane).replace(".", ",");
const yuzde = (a, b, hane = 0) => (b ? `%${sayi((100 * a) / b, hane)}` : "—");
function tablo(baslik, basliklar, satirlar) {
  console.log(`\n### ${baslik}\n\n| ${basliklar.join(" | ")} |\n|---|${"---:|".repeat(basliklar.length - 1)}`);
  for (const s of satirlar) console.log(`| ${s.join(" | ")} |`);
}
function* loglar(no, s, n = N, saatKur) {
  for (let i = 0; i < n; i++) yield hazirla(uret(rastgele(tohum(no, i)), s), saatKur);
}
/** Kuralların senaryolardaki başarısı: gerçek durumu `ad` olanlardan bulunan / log başına yanlış söz */
const basari = (senaryolar, kurallar, no, ad = "durdu") => Object.entries(senaryolar).map(([sad, s], i) => {
  const adlar = Object.keys(kurallar), dogru = adlar.map(() => 0), yanlis = adlar.map(() => 0);
  let gercek = 0;
  for (const L of loglar(no + i, s)) {
    gercek += L.h.filter((x) => x.gercek === ad).length;
    adlar.forEach((k, j) => kurallar[k](L).forEach((e, q) => e && (L.h[q].gercek === ad ? dogru : yanlis)[j]++));
  }
  return [sad, ...adlar.map((_, j) => `${gercek ? yuzde(dogru[j], gercek) : "—"} / ${sayi(yanlis[j] / N, 1)}`)];
});

const KARMA = { g: gunduz, biter: 18, bicim: "karma" }, KARMA7 = { ...KARMA, gun: 7 };
const MESAI = { g: gunduz, biter: 23, kendiSaati: true }, GECE = { g: kapali, biter: 6.92, geceIsi: true };
const DEGISMEYEN = {
  "düz trafik": {},
  "gündüz 10 kat, 06:00'da biter": { g: gunduz, biter: 6 },
  "INFO yok, gündüz 10 kat, 06:00'da biter": { g: gunduz, biter: 6, infoYok: true },
  "nadir hatalar (ortalama 2–5 kayıt)": { nadir: true },
  "öbekler (5–20 kayıt)": { bicim: "obek" },
  "satırın kendi dalgası (2 sa)": { bicim: "dalga" },
  "karma, 18:00'de biter": KARMA,
  "karma, 7 gün": KARMA7,
  "zamanlanmış işler, 7 gün": { gun: 7, g: gunduz, biter: 20, isler: true },
  "gece kapalı, 1 gün, 06:55'te biter": GECE,
  "gece kapalı, 3 gün, 06:55'te biter": { ...GECE, gun: 3 },
  "30 satır yalnız mesaide, 3 gün, 23:00'te biter": { ...MESAI, gun: 3 },
  "aralıklı (1 sa var, 4 sa yok)": { bicim: "aralikli" },
  "30 satır yalnız mesaide, 1 gün, 23:00'te biter": MESAI,
  "INFO düz, hatalar gündüz, 1 gün, 06:00'da biter": { g: gunduz, biter: 6, infoDuz: true },
};

const BOLUMLER = {
  /** Rastgelelik yok: formülün kendisi */
  sinir() {
    const paylar = [0.5, 0.75, 0.8, 0.9, 0.95], ns = [2, 3, 5, 10, 20, 50, 100];
    const gerek = (alfa) => paylar.map((u) => Math.ceil(Math.log(alfa) / Math.log(u) - 1e-9));
    tablo("Sınır 1: sessizlik logun şu payıysa en az kaç bağımsız kayıt gerekir", ["hata sınırı", ...paylar.map((u) => `%${Math.round(100 - 100 * u)}`)], [
      ["tek satır, p ≤ 0,01", ...gerek(0.01)],
      ["120 satır, p ≤ 0,05/120", ...gerek(0.05 / 120)],
    ]);
    tablo("Sınır 2: p ≤ 0,01 için ne kadar beklenmeli", ["önceki kayıt sayısı n", ...ns], [
      ["aynı sıklıkta sürseydi beklenecek kayıt, n(100^(1/n) − 1)", ...ns.map((n) => sayi(n * (100 ** (1 / n) - 1), 1))],
      ["sessizlik / önceki süre, 100^(1/n) − 1", ...ns.map((n) => sayi(100 ** (1 / n) - 1))],
    ]);
    tablo("Sınır 3: %80'de duran hatayı bulma olasılığı, yanlış payı %1 olan her yöntem için en çok", ["n", ...ns], [
      ["0,01 · 0,8^(−n)", ...ns.map((n) => yuzde(Math.min(1, 0.01 * 0.8 ** -n), 1, 1))],
    ]);
    let enCok = 0, sinanan = 0; // C(N−k, n) / C(N, n), bütün alt kümeler tek tek sayılarak
    for (let M = 1; M <= 12; M++) for (let n = 1; n <= M; n++) for (let k = 0; k <= M; k++) {
      let hepsi = 0, bos = 0;
      for (let b = 0; b < 1 << M; b++) {
        if (b.toString(2).replaceAll("0", "").length !== n) continue;
        hepsi++;
        bos += b < 1 << (M - k);
      }
      sinanan++;
      enCok = Math.max(enCok, Math.abs(bos / hepsi - sonBos(M, n, k)));
    }
    console.log(`\nFormül sayımla karşılaştırıldı: N ≤ 12, ${sinanan} durum, en büyük fark ${enCok.toExponential(1)}`);
  },

  durdu() {
    const adlar = Object.keys(DURDU), kucuk = [];
    const satirlar = Object.entries(DEGISMEYEN).map(([ad, s], no) => {
      const y = adlar.map(() => 0);
      let test = 0, az = 0, logda = 0;
      for (const L of loglar(no, s)) {
        adlar.forEach((a, j) => {
          const n = DURDU[a](L).filter(Boolean).length;
          y[j] += n;
          if (a === ONERI) logda += n > 0;
        });
        for (const u of L.us) if (u.length > 1) {
          test++;
          az += sessizlik(u).durdu <= P_SINIR;
        }
      }
      kucuk.push([ad, yuzde(az, test, 2), yuzde(logda, N)]);
      return [ad, ...y.map((x) => sayi(x / N))];
    });
    tablo(`Hiçbir hata durmadı: log başına yanlış "durdu" (${N} log, 120 hata satırı)`, ["senaryo", ...adlar], satirlar);
    tablo(`${ONERI}: sınama doğru çalışıyor mu?`, ["senaryo", "p ≤ 0,01 çıkan satır (varsayım tutarsa en çok %1)", "en az bir yanlış söz söylenen log"], kucuk);
    const duran = { durdu: 10 };
    tablo(`120 hatanın 10'u durdu: bulunan / log başına yanlış (${N} log)`, ["senaryo", ...adlar], basari({
      "düz trafik, %80'de durma": duran,
      "gündüz 10 kat, 18:00'de biter": { ...duran, g: gunduz, biter: 18 },
      "öbekler": { ...duran, bicim: "obek" },
      "karma": { ...duran, ...KARMA },
      "karma, 7 gün": { ...duran, ...KARMA7 },
      "karma, 7 gün, durma anı %50–95": { ...duran, ...KARMA7, an: "rastgele" },
      "karma, 7 gün, %50'de gelip %80'de duran": { ...duran, ...KARMA7, gecGelen: true },
    }, DURDU, 20));
  },

  /** Sınanan öteki sessizlik kuralları ve kutu sayısının seçimi */
  secenek() {
    const duran = { durdu: 10 };
    tablo(`Öteki kurallar, 120 hatanın 10'u %80'de durdu: bulunan / log başına yanlış (${N} log)`, ["senaryo", ...Object.keys(SECENEK)], basari({
      "öbekler": { ...duran, bicim: "obek" },
      "satırın kendi dalgası": { ...duran, bicim: "dalga" },
      "aralıklı (duran yok)": { bicim: "aralikli" },
      "karma": { ...duran, ...KARMA },
      "karma, %90'da durma": { ...duran, ...KARMA, an: 0.9 },
      "karma, 7 gün": { ...duran, ...KARMA7 },
      "karma, 7 gün, %50'de gelip %80'de duran": { ...duran, ...KARMA7, gecGelen: true },
    }, SECENEK, 140));
  },

  /** Trafik saati nasıl kurulmalı, log kaç günü kapsamalı? Hiçbir hata durmadı. */
  saat() {
    const yanlis = (no, s, saatKur) => {
      let y = 0;
      for (const L of loglar(no, s, N, saatKur)) y += DURDU[ONERI](L).filter(Boolean).length;
      return sayi(y / N);
    };
    const duzSaat = (log) => {
      const [ilk, son] = uclar(log);
      return saat(ilk, son, [0, 1]);
    };
    const S = {
      "gündüz 10 kat, 06:00'da biter": { g: gunduz, biter: 6 },
      "INFO logda yalnız 400 kadar": { infoAz: true, g: gunduz, biter: 6 },
      "yarıda yeni sürüm: INFO satırları iki katına çıktı": { infoYeni: 40 },
      "40 INFO satırının 5'i logun sonunda toplu yazdı": { toplu: 5 },
      "40 INFO satırının 15'i logun sonunda toplu yazdı": { toplu: 15 },
      "40 INFO satırının 25'i logun sonunda toplu yazdı": { toplu: 25 },
    };
    tablo(`Trafik saati, hiçbir hata durmadı: log başına yanlış "durdu", ${KUTU} kutu (${N} log)`, ["senaryo", "düz saat", "INFO toplamı", "INFO satırlarının ortancası (seçilen)"],
      Object.entries(S).map(([ad, s], i) => [ad, ...[duzSaat, toplamSaat, trafikSaati].map((f) => yanlis(150 + i, s, f))]));
    const gunler = [1, 2, 3, 7];
    const U = { "30 satır yalnız mesaide, 23:00'te biter": MESAI, "INFO düz, hatalar gündüz, 06:00'da biter": { g: gunduz, biter: 6, infoDuz: true }, "gece kapalı, 06:55'te biter": GECE };
    tablo(`Logun uzunluğu, hiçbir hata durmadı: log başına yanlış "durdu", ${ONERI} (${N} log)`, ["satırın düzeni trafiğe uymuyor", ...gunler.map((g) => `${g} gün`)],
      Object.entries(U).map(([ad, s], i) => [ad, ...gunler.map((gun, j) => yanlis(160 + 5 * i + j, { ...s, gun }))]));
  },

  /** Aynı duran hatalar, kayıt sayısına göre; yanında hiçbir yöntemin geçemeyeceği tavan */
  sayi() {
    const sinif = [[1, 1], [2, 5], [6, 20], [21, 100], [101, Infinity]], ad = ["1", "2–5", "6–20", "21–100", "> 100"];
    const t = sinif.map(() => ({ n: 0, tek: 0, bh: 0, tavan: 0, canli: 0, yanlis: 0 }));
    for (const L of loglar(40, { durdu: 60 }, 2 * N)) {
      const bh = DURDU[ONERI](L), birSaat = DURDU["1 saattir yok"](L);
      L.h.forEach((s, j) => {
        const n = s.t.length, x = t[sinif.findIndex(([a, b]) => n >= a && n <= b)];
        if (s.gercek !== "durdu") {
          x.canli++;
          x.yanlis += birSaat[j];
          return;
        }
        x.n++;
        x.bh += bh[j];
        x.tek += n > 1 && sessizlik(L.us[j]).durdu <= P_SINIR;
        x.tavan += Math.min(1, P_SINIR * s.kesPayi ** -n);
      });
    }
    tablo(`Kayıt sayısına göre: düz trafik, 120 hatanın 60'ı %80'de durdu (${2 * N} log)`,
      ["kayıt sayısı", "duran satır", "24 kutu, p ≤ 0,01", "24 kutu, BH ile", "her yöntemin tavanı (p ≤ 0,01)", "1 saat kuralı süren hataya da \"durdu\" der"],
      t.map((x, i) => [ad[i], x.n, yuzde(x.tek, x.n), yuzde(x.bh, x.n), yuzde(x.tavan, x.n), yuzde(x.yanlis, x.canli)]));
  },

  /**
   * --karsilastir'ın "kaybolanlar" listesi, bölme anı logun %80'i. "Kanıt güçlü" etiketi neye göre konmalı: bugünkü JSON'daki
   * p_value'ya mı (sürenin payı; trafik ve öbek düzeltmesi yok), "artanlar"ın düzeltmelerine mi, kutulara mı? Eşik hep BH.
   */
  kaybolan() {
    const S = {
      "düz trafik": {},
      "gündüz 10 kat, 06:00'da biter": { g: gunduz, biter: 6 },
      "nadir hatalar (ortalama 2–5 kayıt)": { nadir: true },
      "öbekler": { bicim: "obek" },
      "karma, 18:00'de biter": KARMA,
      "karma, 7 gün": KARMA7,
    };
    const P = {
      "bugünkü p_value": (L, j, x) => 0.8 ** x.once,
      "trafik ve φ düzeltmeli p": (L, j, x) => x.azalis,
      "24 kutu": (L, j) => sessizlik(L.us[j]).durdu,
    };
    const adlar = Object.keys(P), satirlar = Object.entries(S).map(([ad, s], no) => {
      const sakin = adlar.map(() => 0), bulunan = adlar.map(() => 0), yanlis = adlar.map(() => 0);
      let liste = 0, gercek = 0;
      for (const durdu of [0, 10]) for (const L of loglar(200 + 2 * no + (durdu ? 1 : 0), { ...s, durdu })) {
        const x = bol(L, 0.8);
        if (!durdu) liste += x.filter((q) => !q.sonra).length;
        gercek += L.h.filter((q) => q.gercek === "durdu").length;
        adlar.forEach((k, i) => secim(L, x.map((q, j) => (q.sonra ? 1 : P[k](L, j, q)))).forEach((guclu, j) => {
          if (guclu) (!durdu ? sakin : L.h[j].gercek === "durdu" ? bulunan : yanlis)[i]++;
        }));
      }
      return [ad, sayi(liste / N, 1), ...sakin.map((q) => sayi(q / N, 1)), ...bulunan.map((q, i) => `${yuzde(q, gercek)} / ${sayi(yanlis[i] / N, 1)}`)];
    });
    tablo(`"Kaybolanlar"a "kanıt güçlü" etiketi. Solda hiçbir hata durmadı: log başına yanlış. Sağda 10'u durdu: bulunan / yanlış (${N} log)`,
      ["senaryo", "listelenen (bugün)", ...adlar, ...adlar.map((k) => `10 duran: ${k}`)], satirlar);
  },

  egilim() {
    const adlar = Object.keys(EGILIM);
    const sakin = Object.entries(DEGISMEYEN).filter(([a]) => !/nadir|kapalı|işler|INFO|3 gün/.test(a));
    tablo(`Hiçbir hatanın hızı değişmedi: log başına yanlış "büyüyor" ya da "sönüyor" (${N} log)`, ["senaryo", ...adlar], sakin.map(([ad, s], no) => {
      const y = adlar.map(() => 0);
      for (const L of loglar(60 + no, s)) adlar.forEach((a, j) => (y[j] += EGILIM[a](L).filter(Boolean).length));
      return [ad, ...y.map((x) => sayi(x / N))];
    }));
    const q = { buyuyor: 10, sonuyor: 10 }, S = { "düz trafik": q, "gündüz 10 kat, 18:00'de biter": { ...q, g: gunduz, biter: 18 }, "karma": { ...q, ...KARMA }, "karma, 7 gün": { ...q, ...KARMA7 } };
    tablo(`10 hata log boyunca yavaşça 4 katına çıktı, 10'u dörtte birine indi: bulunan büyüyen, sönen / yanlış (${N} log)`, ["senaryo", ...adlar], Object.entries(S).map(([ad, s], no) => {
      const y = adlar.map(() => [0, 0, 0]), yon = { buyuyor: 1, sonuyor: -1 }, gercek = { buyuyor: 0, sonuyor: 0, suruyor: 0 };
      for (const L of loglar(80 + no, s)) {
        for (const x of L.h) gercek[x.gercek]++;
        adlar.forEach((a, j) => EGILIM[a](L).forEach((e, i) => e && y[j][yon[L.h[i].gercek] === e ? (e > 0 ? 0 : 1) : 2]++));
      }
      return [ad, ...y.map(([a, b, c]) => `${yuzde(a, gercek.buyuyor)}, ${yuzde(b, gercek.sonuyor)} / ${sayi(c / N, 1)}`)];
    }));
    const sinif = [[2, 20], [21, 100], [101, 300], [301, Infinity]], n = sinif.map(() => 0), bulunan = sinif.map(() => adlar.map(() => 0));
    for (const L of loglar(90, { buyuyor: 60 }, 2 * N)) {
      const c = L.h.map((x) => (x.gercek === "buyuyor" ? sinif.findIndex(([a, b]) => x.t.length >= a && x.t.length <= b) : -1));
      for (const x of c) if (x >= 0) n[x]++;
      adlar.forEach((a, j) => EGILIM[a](L).forEach((e, i) => e > 0 && c[i] >= 0 && bulunan[c[i]][j]++));
    }
    tablo(`Yavaşça 4 katına çıkan hatanın bulunması, kayıt sayısına göre (düz trafik, ${2 * N} log)`, ["kayıt sayısı", "satır", ...adlar],
      ["2–20", "21–100", "101–300", "> 300"].map((ad, i) => [ad, n[i], ...bulunan[i].map((x) => yuzde(x, n[i]))]));
  },

  /** Aralıklı hata: bir susup bir geliyor. 120 hatanın 30'u ortalama 1 saat var, 4 saat yok */
  aralikli() {
    const K = {
      "arada 1 saatten uzun boşluk": (L) => L.h.map(({ t }) => t.some((x, i) => i && x - t[i - 1] > 60)),
      "en uzun boşluk sınaması, 24 kutu": (L) => secim(L, L.us.map((u) => icBosluk(u))),
    };
    const q = { aralikli: 30 };
    tablo(`Aralıklı hatalar: bulunan / log başına yanlış (${N} log)`, ["senaryo", ...Object.keys(K)],
      basari({ "düz trafik": q, "karma": { ...KARMA, ...q }, "karma, 7 gün": { ...KARMA7, ...q } }, K, 180, "aralikli"));
  },

  /** Her satıra bir durum adı: 120 hatanın 40'ı değişti (10 durdu, 10 yarıda başladı, 10 yavaşça büyüdü, 10 söndü) */
  etiket() {
    const d = { durdu: 10, yeni: 10, buyuyor: 10, sonuyor: 10 }, yon = { yeni: 1, buyuyor: 1, durdu: -1, sonuyor: -1, suruyor: 0 };
    const satirlar = [];
    Object.entries({ "düz trafik": d, "karma": { ...d, ...KARMA }, "karma, 7 gün": { ...d, ...KARMA7 } }).forEach(([sad, s], no) => {
      const t = Object.keys(ETIKET).map(() => ({ ad: 0, yon: 0, yanlis: 0, sakin: 0, yok: 0, n: 0 }));
      let degisen = 0;
      for (const L of loglar(100 + no, s)) {
        degisen += L.h.filter((x) => x.gercek !== "suruyor").length;
        Object.values(ETIKET).forEach((f, j) => f(L).forEach((e, i) => {
          const g = L.h[i].gercek, x = t[j];
          x.n++;
          if (e === null) x.yok++;
          else if (e === "suruyor") x.sakin += g !== "suruyor";
          else if (yon[e] === yon[g]) {
            x.yon++;
            x.ad += e === g;
          } else x.yanlis++;
        }));
      }
      Object.keys(ETIKET).forEach((a, j) => {
        const x = t[j];
        satirlar.push([`${sad}: ${a}`, yuzde(x.ad, degisen), yuzde(x.yon, degisen), sayi(x.yanlis / N, 1), sayi(x.sakin / N, 1), yuzde(x.yok, x.n)]);
      });
    });
    tablo(`Her satıra bir durum adı, 120 hatanın 40'ı değişti (${N} log)`,
      ["log: kural", "değişenlerden adı doğru", "yönü doğru", "yanlış söz / log", "değişene \"sürüyor\" / log", "söz söylenmeyen satır"], satirlar);
  },

  /**
   * Hafızada gün biti: 60 gün, 200 grup, günde bir çalıştırma. 40 grup bir gün düzelir, 12'si 3–20 gün sonra geri gelir. Son gün
   * sorulur: hangi gruplar artık görülmüyor? Ayrıca 20. günden sonra her gün: hangi hata beklenmedik biçimde geri döndü?
   */
  gunler() {
    const D = 60, G = 200, n = 5 * N, satirlar = [], donus = [];
    const S = {
      "her gün okunur": {},
      "günlerin %60'ı okunur": { okuma: 0.6 },
      "bugünden önceki 10 gün okunmadı": { ara: 10 },
      "20 grup 3 gün var, 10 gün yok": { nobetli: 20 },
      "son 5 gün bayram, trafik %10": { bayram: 5 },
    };
    /** gunler: sayılan günler. Grubun ilk görüldüğü günden sonraki günler şanstır; son k'si boş mu? */
    const durum = (gunler, gor) => {
      const ilk = gunler.findIndex((d) => gor[d]), son = gunler.findLastIndex((d) => gor[d]), k = gunler.length - 1 - son;
      if (ilk < 0) return null;
      const m = gunler.reduce((a, d) => a + gor[d], 0);
      return { m, p: sonBos(gunler.length - 1 - ilk, m - 1, k), yok: k, ara: D - 1 - gunler[son] };
    };
    const gecmis = (r, { okuma = 1, ara = 0, bayram = 0, nobetli = 0 }) => {
      const okundu = Array.from({ length: D }, (_, d) => d === D - 1 || (r() < okuma && d < D - 1 - ara));
      const trafik = Array.from({ length: D }, (_, d) => (d % 7 >= 5 ? 0.3 : 1) * (d >= D - bayram ? 0.1 : 1)); // hafta sonu %30
      const gruplar = Array.from({ length: G }, (_, k) => {
        const hiz = lognormal(r, 0.7, 1.6), bas = r() < 0.7 ? 0 : Math.floor(55 * r()); // günde kayıt; ilk günü
        const haftalik = k < 6 ? Math.floor(5 * r()) : -1, faz = k >= 46 && k < 46 + nobetli ? Math.floor(13 * r()) : -1;
        const duz = k >= 6 && k < 46 ? 15 + Math.floor(45 * r()) : Infinity, don = k >= 6 && k < 18 ? duz + 3 + Math.floor(18 * r()) : Infinity;
        const canli = (d) => d >= bas && (d < duz || d >= don);
        const gorulur = (d) => {
          if (haftalik >= 0) return d % 7 === haftalik && r() < 0.98;
          return (faz < 0 || (d + faz) % 13 < 3) && r() < 1 - Math.exp(-hiz * trafik[d] * lognormal(r, 0.78, 0.7));
        };
        return { duz, don, canli: canli(D - 1), gor: okundu.map((o, d) => o && canli(d) && gorulur(d)) };
      });
      return { okunan: [...okundu.keys()].filter((d) => okundu[d]), gruplar };
    };
    Object.entries(S).forEach(([ad, s], no) => {
      const t = {}, dt = { "7 gün aradan sonra": [0, 0], "14 gün aradan sonra": [0, 0], "gün biti": [0, 0] };
      const ekle = (kural, canli) => (t[kural] ??= [0, 0])[canli ? 1 : 0]++;
      let duran = 0, donen = 0, calisma = 0;
      for (let i = 0; i < n; i++) {
        const { okunan, gruplar } = gecmis(rastgele(tohum(120 + no, i)), s);
        // Tam gün: o gün görülen grup sayısı, okunan günlerin ortancasının en az yarısı. Yarım okunan ve sakin gün sayılmaz.
        const gorulen = new Map(okunan.map((d) => [d, gruplar.reduce((q, g) => q + g.gor[d], 0)])), orta = ortanca(gorulen.values());
        const tam = (g) => (d) => gorulen.get(d) >= orta / 2 || g.gor[d];
        const sayilan = {
          "gün biti, bütün takvim günleri": () => Array.from({ length: D }, (_, d) => d),
          "gün biti, okunan günler": () => okunan,
          "gün biti, okunan tam günler": (g) => okunan.filter(tam(g)),
        };
        for (const g of gruplar) {
          const x = durum(okunan, g.gor);
          if (!x) continue;
          duran += !g.canli;
          if (x.yok) ekle("son çalıştırmada yok (bugünkü sayı)", g.canli);
          for (const q of [7, 14, 30]) if (x.ara >= q) ekle(`${q} gündür yok`, g.canli);
        }
        for (const [kural, f] of Object.entries(sayilan)) {
          const x = gruplar.map((g) => durum(f(g), g.gor)), esik = Math.min(P_SINIR, bhEsigi(x.filter((q) => q?.m > 1).map((q) => q.p)));
          x.forEach((q, j) => q?.m > 1 && q.p <= esik && ekle(kural, gruplar[j].canli));
        }
        for (let j = 20; j < okunan.length; j++) {
          const d = okunan[j], once = okunan.slice(0, j), aday = []; // bugün görülen, bir önceki okunan günde olmayan gruplar
          for (const g of gruplar) {
            const son = once.findLast((x) => g.gor[x]);
            if (!g.gor[d] || son === undefined || son === okunan[j - 1]) continue;
            aday.push({ gercek: d >= g.don && son < g.duz, ara: d - son, p: durum(once.filter(tam(g)), g.gor).p });
          }
          const esik = Math.min(P_SINIR, bhEsigi(aday.map((x) => x.p)));
          for (const x of aday) {
            donen += x.gercek;
            [x.ara >= 7, x.ara >= 14, x.p <= esik].forEach((evet, q) => evet && Object.values(dt)[q][x.gercek ? 0 : 1]++);
          }
          calisma++;
        }
      }
      for (const [kural, [d, y]] of Object.entries(t)) satirlar.push([`${ad}: ${kural}`, yuzde(d, duran), sayi(y / n)]);
      donus.push([ad, sayi(donen / calisma), ...Object.values(dt).map(([d, y]) => `${yuzde(d, donen)} / ${sayi(y / calisma)}`)]);
    });
    tablo(`Hafıza: hangi gruplar durdu? 200 grup, 60 gün (${n} geçmiş)`, ["okuma düzeni: kural", "duranlardan bulunan", "yanlış söz / çalıştırma"], satirlar);
    tablo("Hafıza: düzelip geri gelen hata, işaret konmadan: bulunan / çalıştırma başına yanlış",
      ["okuma düzeni", "gerçek dönüş / çalıştırma", "7 gün aradan sonra", "14 gün aradan sonra", "gün biti"], donus);
  },
};

if (BOLUM && !BOLUMLER[BOLUM]) throw new Error(`bölümler: ${Object.keys(BOLUMLER).join(", ")}`);
const basladi = process.hrtime.bigint();
for (const b of BOLUM ? [BOLUM] : Object.keys(BOLUMLER)) BOLUMLER[b]();
const gecen = Number(process.hrtime.bigint() - basladi) / 1e9;
console.error(`\n${KUME}, ${N} log, ${sayi(gecen, 1)} sn, en çok ${Math.round(process.resourceUsage().maxRSS / 1024)} MB`);
