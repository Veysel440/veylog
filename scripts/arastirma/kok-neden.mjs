// Kök neden prototipi: yapay olaylarda dört kanıt türü karşılaştırılır. Programın parçası değildir.
//
//   node scripts/arastirma/kok-neden.mjs [olay sayısı] [tohum]
//
// Her olayda 60 olağan kalıp, bir kök ve onun belirtileri vardır. Doğru cevap bilinir. Kökün hiç
// yazılmadığı ya da olayın olmadığı günlerde doğru cevap "bir şey deme"dir.
const [N = 400, TOHUM = 1] = process.argv.slice(2).map(Number);
const GUN = 86_400;

function rastgele(t) {
  return () => {
    t = (t + 0x6d2b79f5) | 0;
    let x = Math.imul(t ^ (t >>> 15), 1 | t);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

const DURUMLAR = {
  "kök önce yazılır": {},
  "kök belirtilerden sonra yazılır": { gec: true },
  "ilgisiz patlama daha önce başlar": { ilgisiz: true },
  "saatlik iş olayla çakışır": { saatlik: true },
  "kök hiç yazılmaz": { koksuz: true },
  "olay yok": { olaysiz: true },
};

/** Kayıt: { z: saniye, k: kalıp, id: istek kimliği ya da 0, onceki: önceki istisnanın kalıbı ya da -1 } */
function gun(r, durum, { kimlik, zincir }) {
  const kayitlar = [], seviye = [];
  let sonId = 0;
  const yeniId = () => (r() < kimlik ? ++sonId : 0);
  const kalip = (sv) => seviye.push(sv) - 1;
  const yaz = (k, z, id, onceki = -1) => kayitlar.push({ k, z, id, onceki });
  for (let i = 0; i < 60; i++) {
    const k = kalip(Math.floor(r() * 4)), n = Math.ceil(2 + 3000 * r() ** 8);
    for (let j = 0; j < n; j++) yaz(k, r() * GUN, yeniId());
  }
  const t0 = 7200 + r() * (GUN - 14_400);
  if (durum.saatlik) {
    const k = kalip(2), kayma = (t0 - r() * 120) % 3600;
    for (let s = 0; s < 24; s++) for (let j = 0; j < 20; j++) yaz(k, kayma + s * 3600 + r() * 60, yeniId());
  }
  if (durum.ilgisiz) {
    const k = kalip(2), b = t0 - 10 - r() * 290;
    for (let j = 0; j < 40; j++) yaz(k, b + r() * 300, yeniId());
  }
  if (durum.olaysiz) return { kayitlar, seviye, kok: -1, belirtiler: new Set() };
  const kok = durum.koksuz ? -1 : kalip(1 + Math.floor(r() * 3));
  const belirtiler = new Set(), m = 3 + Math.floor(r() * 6);
  const gecikme = durum.gec ? 5 + r() * 55 : 0;
  if (kok >= 0) for (let j = 2 + Math.floor(r() * 30); j > 0; j--) yaz(kok, t0 + gecikme + r() * 400, yeniId());
  for (let i = 0; i < m; i++) {
    const k = kalip(2 + Math.floor(r() * 2)), g = r() * 60;
    belirtiler.add(k);
    for (let j = r() < 0.5 ? Math.floor(r() * 20) : 0; j > 0; j--) yaz(k, r() * GUN, yeniId());
    for (let j = 10 + Math.floor(r() * 200); j > 0; j--) {
      const z = t0 + g + r() * 400, id = yeniId();
      const zincirli = kok >= 0 && r() < zincir;
      // Belirtilerin onda birinde kök aynı istekte, belirtiden önce yazılmıştır
      if (kok >= 0 && id && r() < 0.1) yaz(kok, z - r() * 2 + (durum.gec ? gecikme : 0), id);
      yaz(k, z, id, zincirli ? kok : -1);
    }
  }
  return { kayitlar, seviye, kok, belirtiler };
}

// --- Yöntemler: her biri kalıpları olasıdan az olasıya sıralar; boş liste "bir şey deme"dir. ---

/** Dakikalık sayıları olağanın çok üstüne çıkan kalıplar ve artışın ilk kaydı. */
function artanlar({ kayitlar, seviye }) {
  const zamanlar = seviye.map(() => []);
  for (const { k, z } of kayitlar) zamanlar[k].push(z);
  // Olay penceresi: ERROR ve üstünün en yoğun 10 dakikası, iki dakika öncesinden
  const dakika = new Float64Array(1600);
  zamanlar.forEach((zs, k) => seviye[k] >= 2 && zs.forEach((z) => z >= 0 && dakika[Math.floor(z / 60)]++));
  let en = -1, bas = 0;
  for (let i = 0; i < 1440; i++) {
    let s = 0;
    for (let j = 0; j < 10; j++) s += dakika[i + j];
    if (s > en) [en, bas] = [s, i];
  }
  const w0 = bas * 60 - 120, w1 = w0 + 720, sonuc = [];
  zamanlar.forEach((zs, k) => {
    const icte = zs.filter((z) => z >= w0 && z < w1), beklenen = ((zs.length - icte.length) * 720) / GUN;
    if (icte.length >= 3 && icte.length > beklenen + 4 * Math.sqrt(beklenen + 1)) {
      sonuc.push({ k, ilk: Math.min(...icte), adet: icte.length });
    }
  });
  return sonuc;
}

const onemli = (olay) => {
  const adet = olay.seviye.map(() => 0);
  for (const { k } of olay.kayitlar) adet[k]++;
  return adet.map((n, k) => k).sort((a, b) => olay.seviye[b] - olay.seviye[a] || adet[b] - adet[a]);
};

const ilkBaslayan = (olay) => artanlar(olay).sort((a, b) => a.ilk - b.ilk).map((a) => a.k);

/** Zaman yakınlığından bağ: A'nın ardından 30 sn içinde B, beklenenin çok üstünde. */
function zamanBaglari(olay) {
  const artan = artanlar(olay), zs = new Map(artan.map((a) => [a.k, []]));
  for (const { k, z } of olay.kayitlar) zs.get(k)?.push(z);
  for (const z of zs.values()) z.sort((a, b) => a - b);
  const ardinda = (a, b) => {
    let n = 0, j = 0;
    for (const z of a) {
      while (j < b.length && b[j] <= z) j++;
      if (j < b.length && b[j] - z <= 30) n++;
    }
    return n / a.length;
  };
  const baglar = [];
  for (const [a, za] of zs) for (const [b, zb] of zs) {
    if (a === b) continue;
    const ab = ardinda(za, zb), beklenen = 1 - Math.exp((-zb.length * 30) / GUN);
    if (ab > 0.5 && ab > 3 * beklenen && ab > ardinda(zb, za)) baglar.push([a, b]);
  }
  return baglar;
}

/** Aynı istekte birlikte yazılanlar: önce yazılan → sonra yazılan, en az 3 ayrı istekte ve hep aynı yönde. */
function istekBaglari({ kayitlar }) {
  const istekler = new Map();
  for (const kayit of kayitlar) if (kayit.id) istekler.set(kayit.id, [...(istekler.get(kayit.id) ?? []), kayit]);
  const sayi = new Map();
  for (const grup of istekler.values()) {
    if (grup.length < 2) continue;
    grup.sort((a, b) => a.z - b.z);
    for (let i = 0; i < grup.length; i++) for (let j = i + 1; j < grup.length; j++) {
      if (grup[i].k !== grup[j].k) {
        const ad = `${grup[i].k} ${grup[j].k}`;
        sayi.set(ad, (sayi.get(ad) ?? 0) + 1);
      }
    }
  }
  return [...sayi].filter(([ad, n]) => n >= 3 && n > 5 * (sayi.get(ad.split(" ").reverse().join(" ")) ?? 0))
    .map(([ad]) => ad.split(" ").map(Number));
}

/** Logun kendisinin yazdığı bağ: "[previous exception]". */
function zincirBaglari({ kayitlar }) {
  const sayi = new Map();
  for (const { k, onceki } of kayitlar) if (onceki >= 0) sayi.set(`${onceki} ${k}`, 1);
  return [...sayi.keys()].map((ad) => ad.split(" ").map(Number));
}

/** Bağların kaynağı: en çok kalıba giden ve kendisine gelen olmayan. */
function kaynaklar(baglar) {
  const giden = new Map(), gelen = new Set();
  for (const [a, b] of baglar) {
    giden.set(a, (giden.get(a) ?? 0) + 1);
    gelen.add(b);
  }
  return [...giden].filter(([a]) => !gelen.has(a)).sort((a, b) => b[1] - a[1]).map(([a]) => a);
}

const BAGLAR = { "zaman yakınlığı": zamanBaglari, "aynı istek": istekBaglari, "önceki istisna": zincirBaglari };
const YONTEMLER = {
  "önem, adet (bugünkü tablo)": onemli,
  "en erken başlayan": ilkBaslayan,
  ...Object.fromEntries(Object.entries(BAGLAR).map(([ad, f]) => [ad, (olay) => kaynaklar(f(olay))])),
};

const yuzde = (a, b) => (b ? `%${Math.round((100 * a) / b)}` : "—");
for (const [baslik, oran] of [
  ["Kimlik yok, zincir yok", { kimlik: 0, zincir: 0 }],
  ["Kayıtların %30'unda istek kimliği, belirtilerin %5'inde zincir", { kimlik: 0.3, zincir: 0.05 }],
]) {
  console.log(`\n## ${baslik}\n`);
  console.log(`| Durum | ${Object.keys(YONTEMLER).join(" | ")} |\n|---|${"---|".repeat(5)}`);
  const bag = Object.fromEntries(Object.keys(BAGLAR).map((ad) => [ad, [0, 0]]));
  Object.entries(DURUMLAR).forEach(([ad, durum], sira) => {
    const sonuc = Object.fromEntries(Object.keys(YONTEMLER).map((y) => [y, [0, 0, 0]]));
    for (let i = 0; i < N; i++) {
      const olay = gun(rastgele(TOHUM * 1_000_003 + sira * 100_003 + i * 13), durum, oran);
      for (const [y, f] of Object.entries(YONTEMLER)) {
        const sirali = f(olay), s = sonuc[y];
        s[0] += olay.kok >= 0 && sirali[0] === olay.kok;
        s[1] += olay.kok >= 0 && sirali.slice(0, 3).includes(olay.kok);
        s[2] += sirali.length > 0;
      }
      for (const [y, f] of Object.entries(BAGLAR)) for (const [a, b] of f(olay)) {
        bag[y][0]++;
        bag[y][1] += a === olay.kok && olay.belirtiler.has(b);
      }
    }
    const koklu = !durum.koksuz && !durum.olaysiz;
    const hucre = ([bir, uc, dedi]) => (koklu ? `${yuzde(bir, N)} / ${yuzde(uc, N)}` : `yanlış iddia ${yuzde(dedi, N)}`);
    console.log(`| ${ad} | ${Object.values(sonuc).map(hucre).join(" | ")} |`);
  });
  console.log("\nKurulan bağların doğru olanı (kök → belirtisi):");
  for (const [ad, [n, d]] of Object.entries(bag)) console.log(`- ${ad}: ${yuzde(d, n)} (${n} bağ)`);
}
