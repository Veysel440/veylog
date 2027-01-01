// Sürüm farkı prototipi: yeni sürüm hangi hataları getirdi, hangilerini götürdü? Programın parçası değildir.
//
//   node scripts/arastirma/surum-farki.mjs [log sayısı] [son|ayar]
//
// Bir gün, 10 dakikalık 144 dilim, 220 kalıp (60'ı INFO). Hataların bir bölümünde sürüm yazar (yığın izindeki
// releases/<ad>). Doğru cevap bilinir: 8 kalıp yeni, 8'i kaybolan, 10'u 4 kat artan, 10'u 4 kat azalandır.
import { rastgele, lognormal, poisson, binom, binomUst, binomAlt, bhEsigi, ortanca, topla, yuzde, sayi, tablo, tohumlar } from "./ortak.mjs";

const N = Number(process.argv[2] ?? 60), KUME = process.argv[3] ?? "son";
const T = 144, K = 220, INFO = 60, BAS = 60; // yeni sürüm 10:00'da başlar
const KAT = 2, PAY = 0.05;

const birden = () => 1;
const yayilma = (dilim) => (t) => Math.min(1, (t - BAS + 1) / dilim);
const kanarya = (pay, dilim) => (t) => (t < BAS + dilim ? pay : 1);
const SENARYOLAR = {
  "bir anda geçiş": { pay: birden },
  "2 saatte yayılma": { pay: yayilma(12) },
  "kanarya: 6 saat %10": { pay: kanarya(0.1, 36) },
  "6 saat yarı yarıya": { pay: kanarya(0.5, 36) },
  "yarı yarıya, gündüz trafiği": { pay: kanarya(0.5, 36), gunduz: true },
  "yarı yarıya, aynı anda dış kesinti": { pay: kanarya(0.5, 36), kesinti: true },
  "bir anda geçiş, aynı anda dış kesinti": { pay: birden, kesinti: true },
  "yarı yarıya, beşerli kümeler": { pay: kanarya(0.5, 36), kume: 5 },
  "yarı yarıya, sürüm kayıtların %10'unda": { pay: kanarya(0.5, 36), etiket: 0.1 },
  "yarı yarıya, hiçbir şey değişmedi": { pay: kanarya(0.5, 36), bos: true },
  "yarı yarıya, yeni sürüm hataların hepsini 4 kat artırır": { pay: kanarya(0.5, 36), hepsi: true },
  "aynısı, sürüm INFO'da da yazar": { pay: kanarya(0.5, 36), hepsi: true, infoda: true },
  "13 saatte yayılma, sonunda 4 saatlik kesinti": { pay: yayilma(78), gecKesinti: true },
};

function uret(r, { pay, gunduz, kesinti, kume = 1, etiket = 0.5, bos, hepsi, infoda, gecKesinti }) {
  const etki = new Array(K).fill(0); // 1: yeni ya da artan, −1: kaybolan ya da azalan
  const say = [], isaretli = [];
  for (let k = 0; k < K; k++) {
    const j = k - INFO, degisen = j >= 0 && j < 36 && !bos && !hepsi;
    const gunluk = degisen ? 30 + 600 * r() ** 3 : Math.min(2000, lognormal(r, k < INFO ? 100 : 12, 1.5));
    let v1 = 1, v2 = 1;
    if (degisen) [v1, v2, etki[k]] = j < 8 ? [0, 1, 1] : j < 16 ? [1, 0, -1] : j < 26 ? [1, 4, 1] : [1, 0.25, -1];
    if (hepsi && j >= 0) [v2, etki[k]] = [4, 1];
    const etkilenen = j >= 36 && j < 66;
    const s = [new Uint16Array(T), new Uint16Array(T)], e = [new Uint16Array(T), new Uint16Array(T)];
    for (let t = 0; t < T; t++) {
      const w = t < BAS ? 0 : pay(t);
      const disKesinti = etkilenen && ((kesinti && t >= BAS) || (gecKesinti && t >= 112 && t < 136));
      const l = (gunluk / T) * (gunduz ? 1 + 0.9 * Math.sin((2 * Math.PI * (t - 50)) / T) : 1) * (disKesinti ? 6 : 1);
      [l * (1 - w) * v1, l * w * v2].forEach((o, v) => {
        for (let i = poisson(r, o / kume); i > 0; i--) {
          s[v][t] += kume;
          // Bir kümenin kayıtlarının sürümü birlikte yazılır ya da yazılmaz
          if ((j >= 0 || infoda) && r() < etiket) e[v][t] += kume;
        }
      });
    }
    say.push(s);
    isaretli.push(e);
  }
  return { say, isaretli, etki };
}

const ara = (d, a, b) => {
  let s = 0;
  for (let t = a; t < b; t++) s += d[t];
  return s;
};

/** Program sürümü yalnızca etiketlerden görür: ilk yeni ve son eski etiketin dilimi. */
function gecis({ isaretli }) {
  let ilk2 = T, son1 = -1;
  for (const [a, b] of isaretli) for (let t = 0; t < T; t++) {
    if (b[t] && t < ilk2) ilk2 = t;
    if (a[t] && t > son1) son1 = t;
  }
  return { ilk2, son1: Math.max(son1, ilk2 - 1) };
}

/** Kalıbın dalgası: kayıtları dilimlere, öteki kalıpların dağılımına göre ne kadar düzensiz düşüyor? */
function dalgalar(toplam, bitis) {
  const kutu = Math.max(1, Math.floor(bitis / 24)), m = Math.floor(bitis / kutu), sekil = new Float64Array(m);
  const satir = toplam.map((d) => Array.from({ length: m }, (_, i) => ara(d, i * kutu, (i + 1) * kutu)));
  for (const s of satir) s.forEach((x, i) => (sekil[i] += x));
  const hepsi = topla([...sekil]), n = satir.map(topla);
  const fi = satir.map((s, k) => {
    if (n[k] < 20 || m < 3) return NaN;
    let x2 = 0;
    s.forEach((x, i) => {
      const b = (n[k] * sekil[i]) / hepsi;
      if (b > 0) x2 += (x - b) ** 2 / b;
    });
    return Math.max(1, x2 / (m - 1));
  });
  const genel = ortanca(fi.filter((x) => x === x)) || 1;
  return fi.map((x) => (x === x ? x : genel));
}

/** Önce ile sonra: bugünkü --karsilastir'ın yaptığı (trafik INFO'dan, dalgaya bölme, koşullu binom). */
function onceSonra(log, a1, b0) {
  const toplam = log.say.map(([x, y]) => x.map((n, t) => n + y[t]));
  const fi = dalgalar(toplam, a1);
  const once = toplam.map((d) => ara(d, 0, a1)), sonra = toplam.map((d) => ara(d, b0, T));
  const oran = (T - b0) / a1;
  const trafikler = once.map((a, k) => (k < INFO && a >= 5 && sonra[k] >= 5 ? sonra[k] / a / oran : NaN)).filter((x) => x === x);
  const g = trafikler.length >= 6 ? ortanca(trafikler) : 1;
  const p0 = (oran * g) / (1 + oran * g);
  const p = once.map((a, k) => {
    const A = Math.round(a / fi[k]), B = Math.round(sonra[k] / fi[k]);
    return { art: binomUst(A + B, B, p0), az: binomAlt(A + B, B, p0) };
  });
  return { once, sonra, fi, p, kat: once.map((a, k) => sonra[k] / oran / g / a) };
}

const kalipNo = Array.from({ length: K - INFO }, (_, i) => i + INFO);
const sonuc = () => new Map();

/** En basit yöntem: önce/sonra küme farkı ve 2 kat kuralı; sınama yok. */
function kumeFarki(log) {
  const { ilk2 } = gecis(log), { once, sonra } = onceSonra(log, ilk2, ilk2), s = sonuc();
  const oran = (T - ilk2) / ilk2;
  for (const k of kalipNo) {
    if (sonra[k] >= Math.max(1, KAT * oran * once[k])) s.set(k, 1);
    else if (once[k] && sonra[k] * KAT <= oran * once[k]) s.set(k, -1);
  }
  return s;
}

/** Bugünkü --karsilastir: yeni ve kaybolan sınanmaz, artan sınanır, azalan listesi yoktur. */
function bugunku(log) {
  const { ilk2 } = gecis(log), { once, sonra, p, kat } = onceSonra(log, ilk2, ilk2), s = sonuc();
  const aday = kalipNo.filter((k) => once[k] && sonra[k]), esik = Math.min(0.01, bhEsigi(aday.map((k) => p[k].art), PAY));
  for (const k of kalipNo) {
    if (!once[k] && sonra[k]) s.set(k, 1);
    else if (once[k] && !sonra[k]) s.set(k, -1);
    else if (once[k] && kat[k] >= KAT && sonra[k] >= 2 && p[k].art <= esik) s.set(k, 1);
  }
  return s;
}

const infoYazar = (log) => log.isaretli.slice(0, INFO).some(([a, b]) => topla(a) + topla(b) > 0);

/** Payları p_i olan n denemede en az k: ortalama paydan güvenli p değeri. k = 1'de Hoeffding'in koşulu tutmaz,
 *  birleşim sınırı n·p kullanılır. */
const payliUst = (n, k, p) => (k === 1 ? Math.min(1, n * p) : binomUst(n, k, p));
const payliAlt = (n, k, p) => payliUst(n, n - k, 1 - p);

/**
 * Aynı anda çalışan iki sürüm. Dilim t'de kalıbın etiketli m_t kaydından her biri, sürüm fark etmiyorsa yeni
 * sürüme p_t payıyla düşer; p_t, o dilimde sürümü yazan INFO kayıtlarının, yoksa öteki hataların payıdır. Toplamın kuyruğu, ortalama p ile alınan
 * binomunkini geçmez (Hoeffding, 1956). `tabakali: false` payı bütün pencereden alır (karşılaştırma için).
 */
function ayniAnda(log, { ilk2, son1 }, fi, haric, tabakali = true) {
  const pay = [new Float64Array(T), new Float64Array(T)];
  const infodan = infoYazar(log);
  const kaynak = infodan ? Array.from({ length: INFO }, (_, k) => k) : kalipNo.filter((k) => !haric.has(k));
  for (const k of kaynak) for (let v = 0; v < 2; v++) {
    for (let t = ilk2; t <= son1; t++) pay[v][t] += log.isaretli[k][v][t];
  }
  const butun = pay.map((d) => ara(d, ilk2, son1 + 1));
  return log.isaretli.map(([a, b], k) => {
    let n = 0, x = 0, np = 0, npIki = 0;
    for (let t = ilk2; t <= son1; t++) {
      const m = a[t] + b[t];
      if (!m) continue;
      const kendi = infodan || haric.has(k) ? 0 : 1;
      let [e1, e2] = tabakali ? [pay[0][t] - kendi * a[t], pay[1][t] - kendi * b[t]] : butun;
      e1 += 0.5;
      e2 += 0.5;
      const p = e2 / (e1 + e2);
      n += m;
      x += b[t];
      np += m * p;
      npIki += (m * KAT * p) / (KAT * p + 1 - p);
    }
    if (!n) return { art: 1, az: 1, ikiKattanAz: 1, yaridanCok: 1, kat: 1 };
    // n ve x dalgaya bölünür: beş kayıtlık bir küme bir olaydır
    const f = fi[k], M = Math.round(n / f), X = Math.min(M, Math.round(x / f)), p = np / n;
    const yarimP = p / (p + KAT * (1 - p));
    return {
      art: X > M * p ? payliUst(M, X, p) : 1,
      az: X < M * p ? payliAlt(M, X, p) : 1,
      ikiKattanAz: payliAlt(M, X, npIki / n),
      yaridanCok: payliUst(M, X, yarimP),
      kat: ((x + 0.5) * (1 - p)) / ((n - x + 0.5) * p),
    };
  });
}

function surumlu(log, tabakali = true) {
  const g = gecis(log), zaman = onceSonra(log, g.ilk2, Math.min(T - 1, g.son1 + 1)), haric = new Set();
  // Payı hatalar gösteriyorsa ve hataların geneli değiştiyse pay ölçülemez: örtüşme kullanılmaz
  const genel = ortanca(kalipNo.filter((k) => zaman.once[k] >= 5 && zaman.sonra[k] >= 5).map((k) => zaman.kat[k]));
  const olculur = infoYazar(log) || !(genel > 1.5 || genel < 1 / 1.5);
  const ortusme = g.son1 >= g.ilk2 && olculur;
  let es = null;
  const secEs = (yon) => {
    const aday = kalipNo.filter((k) => es[k].art < 1 || es[k].az < 1), esik = bhEsigi(aday.map((k) => es[k][yon]), PAY / 2);
    return new Set(aday.filter((k) => es[k][yon] <= esik && (yon === "art" ? es[k].kat >= KAT : es[k].kat <= 1 / KAT)));
  };
  if (ortusme) {
    es = ayniAnda(log, g, zaman.fi, haric, tabakali);
    for (const yon of ["art", "az"]) for (const k of secEs(yon)) haric.add(k); // değişenler payı bozmasın
    if (haric.size < kalipNo.length / 2) es = ayniAnda(log, g, zaman.fi, haric, tabakali);
  }
  const surumden = sonuc(), belirsiz = sonuc(), zayif = sonuc();
  let elenen = 0;
  for (const [yon, isaret] of [["art", 1], ["az", -1]]) {
    const esitlik = ortusme ? secEs(yon) : new Set();
    const aday = kalipNo.filter((k) => zaman.once[k] + zaman.sonra[k]);
    const esik = bhEsigi(aday.map((k) => zaman.p[k][yon]), PAY / 2);
    for (const k of aday) {
      const katTamam = isaret > 0 ? zaman.kat[k] >= KAT : zaman.kat[k] <= 1 / KAT;
      const zamanda = zaman.p[k][yon] <= esik && katTamam;
      // Örtüşmede iki kattan az fark kanıtlandıysa değişim iki sürümde birliktedir
      const birlikte = ortusme && es[k][isaret > 0 ? "ikiKattanAz" : "yaridanCok"] < 0.05;
      if (esitlik.has(k)) surumden.set(k, isaret);
      else if (zamanda && birlikte) elenen++;
      else if (zamanda) belirsiz.set(k, isaret);
      else if (isaret > 0 ? !zaman.once[k] : !zaman.sonra[k]) zayif.set(k, isaret);
    }
  }
  return { surumden, belirsiz, zayif, elenen };
}

const YONTEMLER = {
  "küme farkı, 2 kat": kumeFarki,
  "bugünkü karşılaştırma": bugunku,
  "örtüşme, dilimsiz": (log) => surumlu(log, false).surumden,
  "önerilen: sürüme bağlı": (log) => surumlu(log).surumden,
  "önerilen: sürüme bağlı + belirsiz": (log) => {
    const { surumden, belirsiz } = surumlu(log);
    return new Map([...belirsiz, ...surumden]);
  },
};

/** Hoeffding sınırı: rastgele p_t'lerle kesin Poisson-binom kuyruğu, ortalama p'li binomunkiyle. */
function sinirDenetimi(r, deneme) {
  let bozulan = 0, bakilan = 0;
  for (let d = 0; d < deneme; d++) {
    const n = 1 + Math.floor(r() * 60), olcek = r() ** 3; // küçük ortalamalar da denenir
    const ps = Array.from({ length: n }, () => olcek * (r() < 0.3 ? r() ** 4 : r())), ort = topla(ps) / n;
    let dag = [1];
    for (const p of ps) dag = Array.from({ length: dag.length + 1 }, (_, i) => (dag[i] ?? 0) * (1 - p) + (dag[i - 1] ?? 0) * p);
    for (let k = 1; k <= n; k++) {
      const p = payliUst(n, k, ort);
      if (p >= 0.25) continue; // zaten seçilmez
      bakilan++;
      if (topla(dag.slice(k)) > p * (1 + 1e-9) + 1e-14) bozulan++;
    }
  }
  return `${bakilan} kuyrukta ${bozulan} aşım`;
}

/** Sürüm fark etmiyor, sıklık gelişigüzel oynuyor, paylar biliniyor: p < 0,01 en çok %1 olmalı. */
function gecerlilik(r, deneme) {
  let tabakali = 0, dilimsiz = 0;
  for (let d = 0; d < deneme; d++) {
    let n = 0, x = 0, np = 0;
    const ps = Array.from({ length: 36 }, (_, t) => (t + 1) / 37);
    for (const p of ps) {
      const m = poisson(r, 3 * Math.exp(4 * (r() - 0.5)) * (p < 0.4 ? 3 : 1)); // hata, eski sürüm çoğunluktayken sık
      n += m;
      np += m * p;
      x += binom(r, m, p);
    }
    tabakali += n - x > n - np && payliAlt(n, x, np / n) < 0.01;
    dilimsiz += x < n / 2 && binomAlt(n, x, topla(ps) / 36) < 0.01;
  }
  return `dilim dilim ${yuzde(tabakali, deneme, 2)}, dilimsiz ${yuzde(dilimsiz, deneme, 1)}`;
}

const tohum = tohumlar(KUME), basladi = performance.now();
console.log(`Küme: ${KUME}, senaryo başına ${N} log\n`);
console.log(`Hoeffding sınırı: ${sinirDenetimi(rastgele(tohum(90, 0)), 2000)}`);
console.log(`Sürüm fark etmezken p < 0,01 çıkan: ${gecerlilik(rastgele(tohum(91, 0)), 20_000)}\n`);
const satirlar = [], ayrinti = [];
Object.entries(SENARYOLAR).forEach(([ad, ayar], sira) => {
  const top = Object.fromEntries(Object.keys(YONTEMLER).map((y) => [y, [0, 0]]));
  let gercek = 0;
  const kat = { surumden: [0, 0], belirsiz: [0, 0], zayif: [0, 0] };
  let elenen = 0;
  for (let i = 0; i < N; i++) {
    const log = uret(rastgele(tohum(sira, i)), ayar);
    gercek += log.etki.filter(Boolean).length;
    for (const [y, f] of Object.entries(YONTEMLER)) for (const [k, yon] of f(log)) {
      top[y][log.etki[k] === yon ? 0 : 1]++;
    }
    const s = surumlu(log);
    elenen += s.elenen;
    for (const [ad2, t] of Object.entries(kat)) for (const [k, yon] of s[ad2]) t[log.etki[k] === yon ? 0 : 1]++;
  }
  satirlar.push([ad, ...Object.values(top).map(([d, y]) => `${yuzde(d, gercek)} / ${sayi(y / N)}`)]);
  ayrinti.push([ad, ...Object.values(kat).map(([d, y]) => `${sayi(d / N)} / ${sayi(y / N)}`), sayi(elenen / N)]);
});
console.log("Bulunan gerçek değişim / log başına yanlış satır:\n");
tablo(["Senaryo", ...Object.keys(YONTEMLER)], satirlar);
console.log("\nÖnerilenin bölümleri, log başına doğru / yanlış satır:\n");
tablo(["Senaryo", "sürüme bağlı", "değişti, nedeni belirsiz", "bir yarıda yok, kanıt zayıf", "iki sürümde birlikte (elenen)"], ayrinti);
console.error(`${sayi((performance.now() - basladi) / 1000)} sn`);
