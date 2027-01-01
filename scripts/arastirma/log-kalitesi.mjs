// Log kalitesi prototipi: bu rapora ne kadar güvenilir? Programın parçası değildir.
//
//   node scripts/arastirma/log-kalitesi.mjs [log sayısı] [son|ayar]
//
// 1. Kesinti: logun bir bölümü silinir; hangi sessizlik olağan değildir?
// 2. Kapsam: loga hiç girmemiş hata türleri ne kadar yer tutar? Aynı uzunlukta ikinci bir log doğru cevabı verir.
import { rastgele, lognormal, poisson, topla, yuzde, sayi, tablo, tohumlar } from "./ortak.mjs";

const N = Number(process.argv[2] ?? 200), KUME = process.argv[3] ?? "son", tohum = tohumlar(KUME);
const GUN = 86_400, GUNLER = 3, SON = GUN * GUNLER, basladi = performance.now();

// --- 1. Kesintiler ---
const LOGLAR = {
  "düz trafik": { gunluk: 5000 },
  "gündüz trafiği gecenin 10 katı": { gunluk: 5000, gunduz: 0.82 },
  "az kayıt (günde 200)": { gunluk: 200, gunduz: 0.5 },
  "5 saniyelik kümeler": { gunluk: 5000, gunduz: 0.5, kume: 8 },
  "2 dakikalık kümeler": { gunluk: 5000, gunduz: 0.5, kume: 8, kumeSuresi: 120 },
  "her gün 00–07 kapalı": { gunluk: 5000, kapali: 7 },
  "dakikada bir yazan iş": { duzenli: 60 },
};

function zamanlar(r, { gunluk, gunduz = 0, kume = 1, kapali = 0, duzenli, kumeSuresi = 5 }) {
  const z = [];
  if (duzenli) for (let t = 0; t < SON; t += duzenli) z.push(t + r() * 3);
  else {
    const n = poisson(r, ((gunluk * GUNLER) / kume) * (1 + gunduz));
    for (let i = 0; i < n; i++) {
      const t = r() * SON, saat = (t % GUN) / 3600;
      if (saat < kapali || r() > (1 + gunduz * Math.sin(((saat - 8) * Math.PI) / 12)) / (1 + gunduz)) continue;
      for (let j = kume === 1 ? 1 : 1 + poisson(r, kume - 1); j > 0; j--) z.push(t + r() * kumeSuresi * (kume > 1));
    }
  }
  return z.filter((t) => t < SON).sort((a, b) => a - b);
}

/** Logdan [bas, son) silinir. Silinende kayıt yoksa doğru cevap da yoktur. */
function sil(r, z, sure) {
  for (let deneme = 0; deneme < 50; deneme++) {
    const bas = 7200 + r() * (SON - sure - 14_400), kalan = z.filter((t) => t < bas || t >= bas + sure);
    if (z.length - kalan.length >= 1) return { z: kalan, bas, son: bas + sure, giden: z.length - kalan.length };
  }
  return null;
}

const araliklar = (z) => z.slice(1).map((t, i) => t - z[i]);
const sabit = (dakika) => (z) => araliklar(z).flatMap((g, i) => (g > dakika * 60 ? [i] : []));
const sapma = (z) => {
  const g = araliklar(z), o = topla(g) / g.length, s = Math.sqrt(topla(g.map((x) => (x - o) ** 2)) / g.length);
  return g.flatMap((x, i) => (x > o + 6 * s ? [i] : []));
};
const genelPoisson = (z) => {
  const g = araliklar(z), o = topla(g) / g.length;
  return g.flatMap((x, i) => (Math.exp(-x / o) < 0.01 / g.length ? [i] : []));
};

/**
 * Bir aralık, iki yanındaki m'şer aralıkla karşılaştırılır. Aralıklar bağımsız ve aynı üstel dağılımdansa
 * P(G ≥ x·S) = (1 + x)^−m, S m aralığın toplamı: sıklığı bilmek gerekmez. İki yan ayrı ayrı aşılmalıdır; geceye
 * geçiş bir yandan bakılınca kesintiye benzer.
 *
 * Bir isteğin kayıtları birkaç saniyeye düşer. 10 saniyeyi geçmeyen aralıklar bu yüzden sayılmaz; üstel dağılım
 * belleksiz olduğundan kalanlar 10 sn + üsteldir ve formül onlarda temkinlidir. Kalan dalga için m, değişim
 * katsayısının karesine bölünür (yaklaşıktır).
 */
const M = 30, KISA = 10;
function yerel(z, { dalga = true, gunluk = true } = {}) {
  const hepsi = araliklar(z), yer = hepsi.flatMap((x, i) => (!dalga || x > KISA ? [i] : []));
  const g = yer.map((i) => hepsi[i]), bulunan = [];
  const yan = (x, bas, son) => {
    const d = g.slice(Math.max(0, bas), Math.max(0, son)), m = d.length;
    if (m < 10) return 1;
    const o = topla(d) / m, cv2 = topla(d.map((y) => (y - o) ** 2)) / (m - 1) / o ** 2;
    return (1 + x / (o * m)) ** (-m / (dalga ? Math.max(1, cv2) : 1));
  };
  g.forEach((x, i) => {
    if (x < 60) return; // bir dakikadan kısa sessizlik kimseyi ilgilendirmez
    if (Math.max(yan(x, i - M, i), yan(x, i + 1, i + 1 + M)) < 0.01 / g.length) bulunan.push(yer[i]);
  });
  if (!gunluk) return bulunan;
  // Başka bir günün aynı saatinde yarısı kadar örtüşen bir sessizlik varsa bu, uygulamanın düzenidir
  return bulunan.filter((i) => ![...Array(2 * GUNLER - 1).keys()].some((k) => {
    const kay = (k - GUNLER + 1) * GUN, a = z[i] + kay, b = z[i + 1] + kay;
    return kay && bulunan.some((j) => j !== i && Math.min(b, z[j + 1]) - Math.max(a, z[j]) > (b - a) / 2);
  }));
}

const YONTEMLER = {
  "10 dakika": sabit(10),
  "60 dakika": sabit(60),
  "ortalama + 6σ": sapma,
  "genel sıklık, üstel": genelPoisson,
  "yerel, düzeltmesiz": (z) => yerel(z, { dalga: false, gunluk: false }),
  "önerilen": (z) => yerel(z),
};
const SURELER = [10, 30, 120];

console.log(`Küme: ${KUME}, durum başına ${N} log\n\n## Kesintiler\n`);
console.log("Bulunan kesinti (10 / 30 / 120 dakikalık) ve log başına yanlış kesinti:\n");
const kesinti = [];
Object.entries(LOGLAR).forEach(([ad, ayar], s) => {
  const t = Object.fromEntries(Object.keys(YONTEMLER).map((y) => [y, { bulunan: SURELER.map(() => 0), yanlis: 0 }]));
  const olan = SURELER.map(() => 0);
  for (let i = 0; i < N; i++) {
    const j = i % SURELER.length, r = rastgele(tohum(s, i)), log = sil(r, zamanlar(r, ayar), SURELER[j] * 60);
    if (!log) continue;
    olan[j]++;
    for (const [y, f] of Object.entries(YONTEMLER)) {
      let bulundu = false;
      for (const k of f(log.z)) {
        if (log.z[k] < log.son && log.z[k + 1] > log.bas) bulundu = true;
        else t[y].yanlis++;
      }
      t[y].bulunan[j] += bulundu;
    }
  }
  const toplam = topla(olan);
  kesinti.push([ad, ...Object.values(t).map((x) => `${x.bulunan.map((b, j) => yuzde(b, olan[j])).join(" ")} · ${sayi(x.yanlis / toplam, 2)}`)]);
});
tablo(["Log", ...Object.keys(YONTEMLER)], kesinti);

/** İddia: üstel ve bağımsız aralıklarda, sıklık ne olursa olsun, P(G ≥ x·S) = (1 + x)^−m */
const r0 = rastgele(tohum(80, 0)), ustel = () => -Math.log(1 - r0());
let asan = 0;
for (let i = 0; i < 100_000; i++) {
  const S = topla(Array.from({ length: M }, ustel));
  asan += (1 + ustel() / S) ** -M < 0.01;
}
console.log(`\nFormülün denetimi: p < 0,01 oranı ${yuzde(asan, 100_000, 2)} (100.000 deneme)`);

// --- 2. Kapsam ---
/** Her türün bir günlük olay sıklığı ve olay başına ortalama kaydı vardır; olaylar bağımsız gelir. */
const TURLER = {
  "az sayıda tür, çok yinelenir": { tur: 40, ortanca: 15, yayilim: 1 },
  "uzun kuyruk": { tur: 600, ortanca: 0.4, yayilim: 1.8 },
  "uzun kuyruk, kayıtlar kümelerle": { tur: 600, ortanca: 0.4, yayilim: 1.8, kume: 12 },
  "uzun kuyruk, sık türler daha kümeli": { tur: 600, ortanca: 0.4, yayilim: 1.8, kume: 12, bagli: true },
  "ikinci gün sıklıklar değişiyor": { tur: 600, ortanca: 0.4, yayilim: 1.8, kume: 12, kayma: 1 },
};

function gunUret(r, turler, kayma) {
  return turler.map(({ siklik, kume }) => {
    const z = [];
    for (let i = poisson(r, siklik * (kayma ? lognormal(r, 1, kayma) : 1)); i > 0; i--) {
      const t = r() * GUN;
      for (let j = 1 + poisson(r, kume - 1); j > 0; j--) z.push(t + r() * 120);
    }
    return z.sort((a, b) => a - b);
  });
}
/** Aynı türün, ilk kaydından sonraki 10 dakikaya düşen kayıtları tek olaydır. Süre ilk kayıttan sayılır: yoksa gün
 *  boyu sık yazan bir tür tek olay olurdu. */
const olaylar = (z) => {
  let n = 0, bas = -Infinity;
  for (const t of z) if (t - bas > 600) [n, bas] = [n + 1, t];
  return n;
};

const kapsam = [];
Object.entries(TURLER).forEach(([ad, { tur, ortanca, yayilim, kume = 1, bagli, kayma = 0 }], s) => {
  const hata = { yok: 0, kayit: 0, chao: 0, olay: 0 }, yan = { kayit: 0, olay: 0 };
  let gercekPay = 0, beklenen = 0, gelen = 0, turGelen = 0, icinde = 0, once = 0;
  for (let i = 0; i < N; i++) {
    const r = rastgele(tohum(40 + s, i));
    const turler = Array.from({ length: tur }, () => {
      const siklik = lognormal(r, ortanca, yayilim);
      return { siklik, kume: bagli ? 1 + kume * Math.min(3, siklik) / 3 : kume };
    });
    const a = gunUret(r, turler, 0), b = gunUret(r, turler, kayma);
    const n = topla(a.map((z) => z.length)), f1 = a.filter((z) => z.length === 1).length, f2 = a.filter((z) => z.length === 2).length;
    const tek = a.filter((z) => z.length && olaylar(z) === 1), R1 = topla(tek.map((z) => z.length));
    const yeni = b.filter((z, k) => z.length && !a[k].length);
    const pay = topla(yeni.map((z) => z.length)) / topla(b.map((z) => z.length));
    const chao = (f1 / n) * (((n - 1) * f1) / ((n - 1) * f1 + 2 * f2 || 1));
    gercekPay += pay;
    hata.yok += Math.abs(pay);
    hata.kayit += Math.abs(f1 / n - pay);
    hata.chao += Math.abs(chao - pay);
    hata.olay += Math.abs(R1 / n - pay);
    yan.kayit += f1 / n - pay;
    yan.olay += R1 / n - pay;
    const gelenOlay = topla(yeni.map(olaylar));
    beklenen += tek.length;
    once += f1;
    gelen += gelenOlay;
    turGelen += yeni.length;
    icinde += Math.abs(gelenOlay - tek.length) <= 2 * Math.sqrt(2 * tek.length + 1);
  }
  const p = (x) => yuzde(x, N, 1);
  kapsam.push([ad, p(gercekPay), p(hata.yok), p(hata.kayit), p(hata.chao), p(hata.olay), `${sayi(once / N)} / ${sayi(beklenen / N)}`, sayi(gelen / N), sayi(turGelen / N), yuzde(icinde, N)]);
});
console.log("\n## Kapsam\n\nErtesi günün kayıtlarında ilk gün hiç görülmemiş türlerin payı ve kestirimlerin ortalama mutlak hatası (puan):\n");
tablo(["Log", "gerçek pay", "hata: \"hepsi görüldü\"", "hata: Good–Turing, kayıtla", "hata: Chao", "hata: olayla (önerilen)", "beklenen yeni olay: kayıtla / olayla", "gelen yeni olay", "gelen yeni tür", "aralığın içinde"], kapsam);
console.error(`${sayi((performance.now() - basladi) / 1000)} sn`);
