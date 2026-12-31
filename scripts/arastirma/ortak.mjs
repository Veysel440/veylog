// Araştırma prototiplerinin ortak işlevleri: tohumlu rastgelelik, dağılımların kuyrukları, tablo.

export function rastgele(t) {
  return () => {
    t = (t + 0x6d2b79f5) | 0;
    let x = Math.imul(t ^ (t >>> 15), 1 | t);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

const normal = (r) => Math.sqrt(-2 * Math.log(1 - r())) * Math.cos(2 * Math.PI * r());
export const lognormal = (r, ortanca, s) => ortanca * Math.exp(s * normal(r));

/** Poisson sayısı; 50'nin üstünde normal yaklaşımla. */
export function poisson(r, l) {
  if (!(l > 0)) return 0;
  if (l > 50) return Math.max(0, Math.round(l + Math.sqrt(l) * normal(r)));
  let n = 0;
  for (let p = r(), sinir = Math.exp(-l); p > sinir; p *= r()) n++;
  return n;
}

export function binom(r, n, p) {
  if (n > 200) return Math.min(n, Math.max(0, Math.round(n * p + Math.sqrt(n * p * (1 - p)) * normal(r))));
  let k = 0;
  for (let i = 0; i < n; i++) k += r() < p;
  return k;
}

const LF = [0];
const lnFak = (n) => {
  for (let i = LF.length; i <= n; i++) LF.push(LF[i - 1] + Math.log(i));
  return LF[n];
};

/** P(X ≥ k), X ~ Binom(n, p) */
export function binomUst(n, k, p) {
  if (k <= 0) return 1;
  if (k > n || p <= 0) return 0;
  if (p >= 1) return 1;
  const terim = (i) => Math.exp(lnFak(n) - lnFak(i) - lnFak(n - i) + i * Math.log(p) + (n - i) * Math.log1p(-p));
  let s = 0;
  if (k > n * p) for (let i = k; i <= n; i++) {
    const t = terim(i);
    s += t;
    if (t < s * 1e-13) break;
  }
  else {
    for (let i = k - 1; i >= 0; i--) {
      const t = terim(i);
      s += t;
      if (t < s * 1e-13) break;
    }
    s = 1 - s;
  }
  return Math.min(1, Math.max(0, s));
}
export const binomAlt = (n, k, p) => binomUst(n, n - k, 1 - p);

/** Benjamini–Hochberg: seçilen p değerlerinin en büyüğü; hiçbiri seçilmezse −1. */
export function bhEsigi(ps, oran) {
  const s = [...ps].sort((a, b) => a - b);
  let esik = -1;
  s.forEach((p, i) => p <= (oran * (i + 1)) / s.length && (esik = p));
  return esik;
}

export function ortanca(d) {
  const s = [...d].sort((a, b) => a - b), n = s.length;
  return n ? (s[(n - 1) >> 1] + s[n >> 1]) / 2 : NaN;
}
export const topla = (d) => d.reduce((a, b) => a + b, 0);
export const yuzde = (a, b, hane = 0) => (b ? `%${((100 * a) / b).toFixed(hane).replace(".", ",")}` : "—");
export const sayi = (x, hane = 1) => x.toFixed(hane).replace(".", ",");
export function tablo(basliklar, satirlar) {
  console.log(`| ${basliklar.join(" | ")} |\n|---|${"---:|".repeat(basliklar.length - 1)}`);
  for (const s of satirlar) console.log(`| ${s.join(" | ")} |`);
}

/** Ayar ve son sınama verileri ayrıktır: aynı tohum iki kümede de kullanılamaz. */
export function tohumlar(kume) {
  if (!["ayar", "son"].includes(kume)) throw new Error("küme: ayar ya da son");
  const taban = kume === "ayar" ? 1 : 500_000_001;
  return (senaryo, i) => taban + senaryo * 1_000_003 + i * 101;
}
