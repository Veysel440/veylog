// Önem puanı prototipi: tabloda önce hangi hata durmalı? Programın parçası değildir.
//
//   node scripts/arastirma/onem-puani.mjs [log sayısı] [son|ayar]
//
// "Önemli" bir ölçüm değil, bir tercihtir. Bu yüzden tek bir doğru cevap yoktur: her logda hataların gizli
// özellikleri (kaç kişi, işi durduruyor mu, büyüyor mu) bilinir ve yedi ayrı tercih, doğru cevabı ayrı ayrı verir.
import { rastgele, lognormal, poisson, ortanca, topla, yuzde, tablo, tohumlar } from "./ortak.mjs";

const N = Number(process.argv[2] ?? 300), KUME = process.argv[3] ?? "son", ILK = 10;
// Seviye: 0 WARNING, 1 ERROR, 2 CRITICAL
const SENARYOLAR = {
  "olağan": {},
  "kullanıcı hiç yazmıyor": { kimliksiz: 1 },
  "hataların yarısında kullanıcı yok (kuyruk, cron)": { kimliksiz: 0.5 },
  "döngüye giren kullanıcılar çok": { dongu: 0.25 },
  "seviyeler özensiz": { yanlisSeviye: 0.6 },
  "seviyeler kusursuz": { kusursuz: true },
};

function uret(r, { kimliksiz = 0.15, dongu = 0.05, yanlisSeviye = 0.2, kusursuz }) {
  return Array.from({ length: 80 }, () => {
    const kisi = Math.max(1, Math.round(lognormal(r, 6, 1.6)));
    // Her kişinin kaydı en az bir; döngüdeki birkaç kişi binlerce kayıt yazdırır
    const dongude = r() < dongu, kullanan = dongude ? Math.min(kisi, 1 + Math.floor(r() * 3)) : kisi;
    const adet = kullanan + poisson(r, kullanan * (dongude ? lognormal(r, 800, 1) : lognormal(r, 0.7, 0.8)));
    const durdurur = r() < 0.35, buyume = lognormal(r, 1, 0.7), yeni = r() < 0.15;
    const dogruSeviye = kusursuz ? (durdurur ? 2 : r() < 0.6 ? 0 : 1) : durdurur ? (r() < 0.3 ? 2 : 1) : r() < 0.6 ? 0 : 1;
    const seviye = !kusursuz && r() < yanlisSeviye ? Math.floor(r() * 3) : dogruSeviye;
    return { gizli: { kisi: kullanan, durdurur, buyume, yeni, adet, dogruSeviye }, adet, seviye, yeni, kisi: r() < kimliksiz ? null : kullanan };
  });
}

// --- Tercihler: her biri bir hatanın gerçek zararını verir. İlk üçü ağırlıkların ayarında kullanılır, ötekiler kullanılmaz. ---
const TERCIHLER = {
  "etkilenen kişi": (g) => g.kisi * (g.durdurur ? 1 : 0.2),
  "başarısız işlem": (g) => g.adet * (g.durdurur ? 1 : 0.1),
  "önce yeni hatalar": (g) => g.kisi * (g.durdurur ? 1 : 0.2) * (g.yeni ? 5 : 1),
  "yarınki zarar": (g) => g.kisi * g.buyume * (g.durdurur ? 1 : 0.2),
  "yalnızca işi durduranlar": (g) => (g.durdurur ? Math.sqrt(g.kisi) : 0),
  "logun gürültüsü": (g) => g.adet,
  "her şeyden önce seviye": (g) => 100 ** g.dogruSeviye * Math.log1p(g.adet),
};
const AYARDAKI = 3;

// --- Yöntemler: her biri hatalara bir anahtar verir; büyük olan önce gelir. ---
const sirala = (d, ...anahtarlar) => d.map((_, i) => i).sort((a, b) => {
  for (const f of anahtarlar) if (f[a] !== f[b]) return f[b] - f[a];
  return a - b;
});
const al = (d, ad) => d.map((h) => h[ad]);

/** Kullanıcısı yazmayan hatanın kişi sayısı: yazanlarda kişi başına düşen kaydın ortancasıyla; hiç yoksa adet. */
function kisiler(d) {
  const oran = d.filter((h) => h.kisi !== null).map((h) => h.kisi / h.adet), o = oran.length >= 5 ? ortanca(oran) : 1;
  return d.map((h) => h.kisi ?? Math.max(1, h.adet * o));
}

/** Etkilenenlerin düzgünlüğü (Khomh ve ark., 2011): kayıtların kişilere dağılımının entropisi burada bilinmez, üst sınırı ln(kişi)'dir. */
const entropi = (d) => {
  const k = kisiler(d);
  return sirala(d, d.map((h, i) => Math.log1p(h.adet) * Math.log1p(k[i])));
};

const olcutler = (d) => {
  const k = kisiler(d);
  return d.map((h, i) => [h.seviye, Math.log(h.adet), Math.log(k[i]), +h.yeni]);
};
const agirlikli = (w) => (d) => sirala(d, olcutler(d).map((o) => topla(o.map((x, i) => x * w[i]))));

/** Karşılıklı sıra toplamı (Cormack ve ark., 2009), k = 60 */
function rrf(d) {
  const puan = d.map(() => 0);
  for (let j = 0; j < 4; j++) {
    const deger = olcutler(d).map((o) => o[j]);
    for (let i = 0; i < d.length; i++) puan[i] += 1 / (60 + 1 + deger.filter((x) => x > deger[i]).length);
  }
  return sirala(d, puan);
}

/** Pareto katmanları: her ölçütte en az onun kadar, birinde daha kötü bir hata yoksa ilk katmandadır (skyline). */
function katmanlar(d) {
  const o = olcutler(d), katman = d.map(() => 0);
  const ustun = (a, b) => a.every((x, i) => x >= b[i]) && a.some((x, i) => x > b[i]);
  let kalan = d.map((_, i) => i);
  for (let no = 1; kalan.length; no++) {
    const on = kalan.filter((i) => !kalan.some((j) => ustun(o[j], o[i])));
    for (const i of on) katman[i] = no;
    kalan = kalan.filter((i) => !on.includes(i));
  }
  return katman;
}
const pareto = (d) => sirala(d, katmanlar(d).map((x) => -x), al(d, "seviye"), kisiler(d));

/** Bir sıranın değeri: ilk 10 satırdaki zararın, olabilecek en çok ilk 10 zararına oranı. */
function deger(d, sira, tercih) {
  const z = d.map((h) => tercih(h.gizli)), enCok = topla([...z].sort((a, b) => b - a).slice(0, ILK));
  return enCok ? topla(sira.slice(0, ILK).map((i) => z[i])) / enCok : 1;
}

/** Ağırlıklar yalnızca ayar tohumlarında ve ilk üç tercihte seçilir. */
function ayarla() {
  const tohum = tohumlar("ayar"), senaryolar = Object.values(SENARYOLAR), loglar = [];
  for (let i = 0; i < 200; i++) loglar.push(uret(rastgele(tohum(i % senaryolar.length, i)), senaryolar[i % senaryolar.length]));
  let en = [-1];
  for (const s of [0, 0.5, 1, 2, 4]) for (const a of [0, 0.25, 0.5, 1]) for (const k of [0.25, 0.5, 1]) for (const y of [0, 0.5, 1, 2]) {
    const f = agirlikli([s, a, k, y]);
    let t = 0;
    for (const d of loglar) {
      const sira = f(d);
      for (const tercih of Object.values(TERCIHLER).slice(0, AYARDAKI)) t += deger(d, sira, tercih);
    }
    if (t > en[0] + 1e-9) en = [t, [s, a, k, y]];
  }
  return en[1];
}

const basladi = performance.now(), w = ayarla(), tohum = tohumlar(KUME);
const YONTEMLER = {
  "seviye, adet (bugünkü)": (d) => sirala(d, al(d, "seviye"), al(d, "adet")),
  "kişi, seviye (--siralama kullanici)": (d) => sirala(d, d.map((h) => h.kisi ?? 0), al(d, "seviye"), al(d, "adet")),
  "adet": (d) => sirala(d, al(d, "adet")),
  "seviye, kişi": (d) => sirala(d, al(d, "seviye"), kisiler(d)),
  "adet × entropi sınırı": entropi,
  "sıra toplamı (RRF)": rrf,
  "Pareto katmanı": pareto,
  "ağırlıklı puan (ayarlı)": agirlikli(w),
};
console.log(`Küme: ${KUME}, senaryo başına ${N} log`);
console.log(`Ayarlı ağırlıklar (seviye, ln adet, ln kişi, yeni): ${w.join(", ")}\n`);

const adlar = Object.keys(YONTEMLER), top = {}, senaryoda = {};
for (const y of adlar) [top[y], senaryoda[y]] = [Object.keys(TERCIHLER).map(() => 0), Object.keys(SENARYOLAR).map(() => 0)];
const enZararli = Object.fromEntries(adlar.map((y) => [y, Object.keys(TERCIHLER).map(() => 0)]));
let onKatman = 0, hataSayisi = 0, birinciDegisen = 0;
Object.values(SENARYOLAR).forEach((ayar, s) => {
  for (let i = 0; i < N; i++) {
    const d = uret(rastgele(tohum(s, i)), ayar);
    const on = katmanlar(d).filter((x) => x === 1).length;
    const birinciler = Object.values(TERCIHLER).map((t) => sirala(d, d.map((h) => t(h.gizli)))[0]);
    for (const y of adlar) {
      const sira = YONTEMLER[y](d);
      birinciler.forEach((b, j) => (enZararli[y][j] += sira.indexOf(b) < on));
      Object.values(TERCIHLER).forEach((t, j) => {
        const x = deger(d, sira, t);
        top[y][j] += x;
        senaryoda[y][s] += x / Object.keys(TERCIHLER).length;
      });
    }
    onKatman += on;
    hataSayisi += d.length;
    birinciDegisen += new Set(birinciler).size > 1;
  }
});
const n = N * Object.keys(SENARYOLAR).length;
console.log("İlk 10 satırın topladığı zarar (olabileceğin yüzdesi), tercihe göre:\n");
tablo(["Yöntem", ...Object.keys(TERCIHLER), "en kötüsü"], adlar.map((y) => [y, ...top[y].map((x) => yuzde(x, n)), yuzde(Math.min(...top[y]), n)]));
console.log("\nBütün tercihlerin ortalaması, senaryoya göre:\n");
tablo(["Yöntem", ...Object.keys(SENARYOLAR)], adlar.map((y) => [y, ...senaryoda[y].map((x) => yuzde(x, N))]));
console.log("\nEn zararlı hata, ilk Pareto katmanı kadar satırın içinde mi? (bütün yöntemlere aynı sayıda satır)\n");
tablo(["Yöntem", ...Object.keys(TERCIHLER)], adlar.map((y) => [y, ...enZararli[y].map((x) => yuzde(x, n))]));
console.log(`\nİlk Pareto katmanı: ortalama ${Math.round(onKatman / n)} hata (${yuzde(onKatman, hataSayisi)}).`);
console.log(`Yedi tercih ilk sıraya aynı hatayı koymuyor: logların ${yuzde(birinciDegisen, n)} kadarında.`);
console.error(`${((performance.now() - basladi) / 1000).toFixed(1)} sn`);
