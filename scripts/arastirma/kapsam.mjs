// Kapsam (`--kalite`): bir logda görülmemiş hatalardan, aynı uzunlukta bir sonraki logda kaç olay gelir?
// Yapay loglarla ölçer; doğru cevabı üretilen ikinci log verir. Programın parçası değildir.
//
//   node scripts/arastirma/kapsam.mjs [log sayısı] [son|ayar]
//
// Kestirim F1'dir: bütün kayıtları logun 1/PAY'ından kısa bir sürede olan hata türlerinin sayısı. Kural `ayar`
// loglarıyla seçildi, `son` loglarıyla bir kez ölçüldü.

const [N = 200, KUME = "son"] = [process.argv[2] && Number(process.argv[2]), process.argv[3]].map((x) => x || undefined);
if (!["ayar", "son"].includes(KUME)) throw new Error("küme: ayar ya da son");
const TABAN = KUME === "ayar" ? 1_000_000 : 700_000_000;
const DAKIKA = 60, SAAT = 3600, GUN = 24 * SAAT;
const PAY = 8;

// tur: uygulamanın hata türleri. Bir türün günlük olay sayısı log-normaldir (ortanca, yayilim); `kuvvet`te kuvvet
// yasasıdır. kume: olay başına ortalama kayıt. surer: bir olayın kayıtlarının yayıldığı süre ve o sürenin σ'sı.
const KUYRUK = { tur: 600, ortanca: 0.4, yayilim: 1.8, kume: 12 };
const LOGLAR = {
  "40 tür, çok yinelenir": { tur: 40, ortanca: 15, yayilim: 1 },
  "8 tür": { tur: 8, ortanca: 3, yayilim: 1.2 },
  "60 tür, günde 1–5 kez": { tur: 60, ortanca: 2.5, yayilim: 0.6, kume: 4 },
  "120 tür": { tur: 120, ortanca: 1.5, yayilim: 1.5, kume: 5 },
  "uzun kuyruk, olay başına tek kayıt": { ...KUYRUK, kume: 1 },
  "uzun kuyruk": KUYRUK,
  "kuvvet yasası": { tur: 5000, kuvvet: 0.6, kume: 5 },
  "gündüz gecenin 10 katı": { ...KUYRUK, gunduz: 0.82 },
  "olaylar 30 dakika sürüyor": { ...KUYRUK, surer: [30 * DAKIKA, 0] },
  "olaylar 1 saat, çok değişken": { ...KUYRUK, surer: [SAAT, 1] },
  "yarısı 1–3 saat sonra yineleniyor": { ...KUYRUK, yine: 0.5 },
  "1 saatlik log": { ...KUYRUK, sure: SAAT },
  "7 günlük log, olaylar 30 dakika": { ...KUYRUK, sure: 7 * GUN, surer: [30 * DAKIKA, 0] },
  "bir yıl önceden kalmış 3 kayıt": { ...KUYRUK, eski: 3 },
  "kesinti 10 türü birden yazdırıyor": { ...KUYRUK, ortanca: 0.2, kesinti: [2, 10] },
  "kesinti 40 türü birden yazdırıyor": { ...KUYRUK, ortanca: 0.2, kesinti: [2, 40] },
  "sonraki logda sıklıklar 2 kat değişiyor": { ...KUYRUK, kayma: 0.7 },
};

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
function poisson(r, l) {
  if (l > 50) return Math.max(0, Math.round(l + Math.sqrt(l) * normal(r)));
  let n = 0;
  for (let p = r(), sinir = Math.exp(-l); p > sinir; p *= r()) n++;
  return n;
}

/** Bir log: her türün kayıtlarının zamanları ve olaylarının sayısı. */
function logUret(r, siklik, { sure = GUN, kume = 1, surer: [surer, sapma] = [2 * DAKIKA, 0], yine = 0, gunduz = 0, kesinti = [0, 0] }, kayma) {
  const an = () => {
    for (;;) {
      const t = r() * sure;
      if (r() < (1 + gunduz * Math.sin(((t / SAAT - 8) * Math.PI) / 12)) / (1 + gunduz)) return t;
    }
  };
  const olaylar = siklik.map((s) => Array.from({ length: poisson(r, s * (kayma ? lognormal(r, 1, kayma) : 1)) }, an));
  for (let i = poisson(r, kesinti[0]); i > 0; i--) {
    const t = an();
    for (let j = 0; j < kesinti[1]; j++) olaylar[Math.floor(r() * siklik.length)].push(t);
  }
  return olaylar.map((baslar) => {
    const z = [];
    for (const t of baslar) {
      const boy = sapma ? lognormal(r, surer, sapma) : surer;
      for (const bas of r() < yine ? [t, t + SAAT + r() * 2 * SAAT] : [t])
        for (let j = poisson(r, kume - 1); j >= 0; j--) z.push(bas + (j ? r() * boy : 0));
    }
    const icinde = z.filter((t) => t < sure);
    return { z: icinde, olay: icinde.length ? baslar.length : 0 };
  });
}
const boyu = (z) => Math.max(...z) - Math.min(...z);
/** Kayıtların ortadaki %99'unun süresi: çok eski birkaç kayıt logu uzatmaz. */
function uzunluk(turler) {
  const z = turler.flatMap((t) => t.z).sort((a, b) => a - b), kenar = Math.floor(z.length / 200);
  return z[z.length - 1 - kenar] - z[kenar];
}

const KURALLAR = {
  "tek kaydı olan": (z) => z.length === 1,
  "10 dakikadan kısa": (z) => boyu(z) <= 10 * DAKIKA,
  [`logun 1/${PAY}'inden kısa`]: (z, T) => boyu(z) * PAY <= T,
};
const enCok = (f1) => f1 + Math.floor(4 * Math.sqrt(f1 + 1));
const sayi = (x) => x.toFixed(1).replace(".", ","), yuzde = (x) => `%${sayi((100 * x) / N)}`;
const adlar = Object.keys(KURALLAR);
console.log(`Küme: ${KUME}, durum başına ${N} log çifti. Hücreler günlük ortalamadır.\n`);
console.log(`| Log | gelen yeni olay | gelen yeni tür | ${adlar.join(" | ")} | üst sınır | gelen ≤ üst sınır |\n|---|${"---:|".repeat(adlar.length + 4)}`);
Object.entries(LOGLAR).forEach(([ad, ayar], s) => {
  let gelen = 0, tur = 0, ust = 0, icinde = 0;
  const f = adlar.map(() => 0);
  for (let i = 0; i < N; i++) {
    const r = rastgele(TABAN + s * 1_000_003 + i * 101);
    const siklik = Array.from({ length: ayar.tur }, (_, k) => (ayar.kuvvet ? 30 * (k + 1) ** (-1 / ayar.kuvvet) * (0.5 + r()) : lognormal(r, ayar.ortanca, ayar.yayilim)));
    const a = logUret(r, siklik, ayar, 0), b = logUret(r, siklik, ayar, ayar.kayma);
    for (let j = ayar.eski ?? 0; j > 0; j--) a[Math.floor(r() * a.length)].z.push(-365 * GUN + r() * SAAT);
    const gorulen = a.filter((t) => t.z.length), T = gorulen.length ? uzunluk(gorulen) : 0;
    const bulunan = Object.values(KURALLAR).map((kural) => gorulen.filter((t) => kural(t.z, T)).length);
    const yeni = b.filter((t, k) => t.olay && !a[k].z.length), olay = yeni.reduce((n, t) => n + t.olay, 0);
    bulunan.forEach((x, k) => (f[k] += x));
    gelen += olay;
    tur += yeni.length;
    ust += enCok(bulunan.at(-1));
    icinde += olay <= enCok(bulunan.at(-1));
  }
  console.log(`| ${ad} | ${[gelen, tur, ...f, ust].map((x) => sayi(x / N)).join(" | ")} | ${yuzde(icinde)} |`);
});
