// Olay zinciri prototipi: "bu hatadan önce hangi hata vardı" sorusunu yapay loglarda dener.
// Programın parçası değildir.
//
//   node scripts/arastirma/zincir.mjs [log sayısı] [son|ayar|kanit]
//
//   ayar   sabitlerin seçildiği loglar ve denenen değerler
//   son    belgenin tabloları; bu loglarla hiçbir sabit seçilmedi
//   kanit  ispatların ve sınamaların sayısal denetimi (log sayısını kullanmaz)
//
// Her log bir gündür: istekler, sayfalar, 60 olağan satır ve 6 zincir. Hangi satırın hangisine yol
// açtığı üretilirken bilinir. "Satır" raporun bir satırı, yani bir hata kümesidir.
const [LOG = "40", KUME = "son"] = process.argv.slice(2);
if (!["ayar", "son", "kanit"].includes(KUME)) throw new Error("küme: ayar, son ya da kanit");
const N_LOG = Number(LOG), GUN = 86_400, SAYFA = 20, CALISAN = 40;
// Ayar ve son logları ayrıktır: aynı tohum iki kümede de kullanılamaz
const tohum = (senaryo, i) => (KUME === "ayar" ? 1 : 500_000_001) + senaryo * 1_000_003 + i * 101;

// --- Yardımcılar ------------------------------------------------------------------------------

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
const sinirla = (x, az, cok) => Math.min(cok, Math.max(az, x));
const tam = (r, n) => Math.floor(r() * n);
const LF = [0];
const lnFak = (n) => {
  for (let i = LF.length; i <= n; i++) LF.push(LF[i - 1] + Math.log(i));
  return LF[n];
};
const lnSec = (n, k) => lnFak(n) - lnFak(k) - lnFak(n - k);

/** P(X ≥ k), X ~ Binom(n, p); k ortalamanın üstünde çağrılır */
function binomUst(n, k, p) {
  if (k <= 0 || p >= 1) return 1;
  if (k > n || p <= 0) return 0;
  let s = 0;
  for (let i = k; i <= n; i++) {
    const t = Math.exp(lnSec(n, i) + i * Math.log(p) + (n - i) * Math.log1p(-p));
    s += t;
    if (t < s * 1e-13) break;
  }
  return Math.min(1, s);
}
/**
 * Bağımsız ama olasılıkları farklı `m` denemenin toplamı için üst kuyruğun sınırı (Hoeffding 1956):
 * k ≥ μ + 1 iken P(X ≥ k) ≤ P(Binom(m, μ/m) ≥ k). Daha küçük k için bir şey söylemez.
 */
const kuyruk = (m, k, mu) => (k >= mu + 1 ? binomUst(m, k, mu / m) : 1);

/** Benjamini–Hochberg: `toplam` sınamadan p'si verilenler; verilmeyenlerin p'si 1 sayılır. */
function bhEsigi(ps, toplam, oran = 0.05) {
  let esik = -1;
  [...ps].sort((a, b) => a - b).forEach((p, i) => p <= (oran * (i + 1)) / toplam && (esik = p));
  return esik;
}
const topla = (d) => d.reduce((a, b) => a + b, 0);
const arti = (m, ad, n = 1) => m.set(ad, (m.get(ad) ?? 0) + n);
const sayi = (x, hane = 1) => x.toFixed(hane).replace(".", ",");
/** Tam sayıya yuvarlanır; 100'e yuvarlanan ama 100 olmayan bir pay %100 diye yazılmaz */
const yuzde = (a, b) => (!b ? "—" : a < b && a / b >= 0.995 ? `%${sayi(Math.floor((1000 * a) / b) / 10)}` : `%${Math.round((100 * a) / b)}`);
function tablo(baslik, basliklar, satirlar) {
  console.log(`\n### ${baslik}\n\n| ${basliklar.join(" | ")} |\n|---|${"---:|".repeat(basliklar.length - 1)}`);
  for (const s of satirlar) console.log(`| ${s.join(" | ")} |`);
}

// --- Yapay log --------------------------------------------------------------------------------

const SENARYO = {
  "temel": {},
  "yoğun site (5 kat istek, 3 kat kayıt)": { yogun: [5, 3] },
  "çok hatalı gün (5 kat istek, 15 kat kayıt)": { yogun: [5, 15] },
  "zincirler 2–4 istekte": { az: true },
  "kimlik yok": { kimlikIstek: 0 },
  "kimlik isteklerin %30'unda": { kimlikIstek: 0.3 },
  "kimlik kayıtların %30'unda": { kimlikKayit: 0.3 },
  "ilk hatanın kaydında kimlik yok": { kokKimliksiz: true },
  "kimlik aslında oturum numarası": { oturum: true },
  "sıra saniye içinde karışık (iki dosya)": { ikiDosya: true },
  "ortak kesinti, ayrı istekler": { kesinti: true },
  "kısa kısa kesintiler, ayrı istekler": { kisa: true },
  "peş peşe çalışan zamanlanmış işler": { isler: true },
  "sayfa açılışında üç istek birden": { paralel: true },
  "çok sık ilgisiz satır (%60)": { sik: true },
  "sayfada hep yazılan uyarı": { hep: true },
  "aynı sayfada bağımsız iki hata": { sayfaIkili: true },
  "gizli ortak neden, aynı istekte": { gizli: true },
  "ilk hata çoğu kez sonuçsuz kalır": { sonucsuz: true },
  "asıl neden belirtiden sonra yazılır": { gec: true },
  "asıl neden hiç yazılmaz": { koksuz: true },
  "asıl neden başka bir istekte": { baska: true },
  "zincir yok": { zincirsiz: true },
};

/** Ortak bir nedeni olan ama birbirine yol açmayan satırlar, hep ayrı isteklerde: [an, kaçıncı satır]. */
function ortakAnlar(r, s, an) {
  const anlar = [], ekle = (t, j) => anlar.push([sinirla(t, 0, GUN - 1), j]);
  if (s.kesinti) { // 10–20 dakikalık kesinti: her satır yüzlerce kez, saniyede birkaç hataya kadar
    const t0 = 7200 + r() * (GUN - 14_400), sure = 600 + r() * 600;
    for (let j = 0; j < 5; j++) for (let i = sinirla(lognormal(r, 300, 0.8), 30, 3000); i > 0; i--) ekle(t0 + r() * sure, j);
  }
  if (s.kisa) for (let i = 0; i < 25; i++) { // 25 kez, üçer saniye
    const t = an();
    for (let j = 0; j < 5; j++) for (let x = 1 + tam(r, 2); x > 0; x--) ekle(t + 3 * r(), j);
  }
  if (s.isler) for (let t = 0; t < GUN; t += 300) for (let j = 0; j < 5; j++) ekle(t + 0.4 * j + 0.3 * r(), j);
  if (s.paralel) for (let i = 0; i < 1000; i++) {
    const t = an();
    for (let j = 0; j < 3; j++) ekle(t + 0.5 * r(), j);
  }
  return anlar;
}

/**
 * Bir günün logu. Kayıt: { k: satır, q: istek, t: gerçek an, z: yazılan saniye, id, w: çalışan, d: dosya }.
 * Bir satırın istek içindeki yeri (`evre`) hep aynıdır: kod aynı sırayla çalışır. Bu yüzden ilgisiz iki
 * satır da aynı istekte hep aynı sırada görünür.
 */
function gunlukLog(r, s) {
  const an = () => {
    let t;
    do t = r() * GUN;
    while (r() > 0.55 - 0.45 * Math.cos((2 * Math.PI * (t - 10_800)) / GUN)); // gece az, öğleden sonra çok
    return t;
  };
  const ortak = ortakAnlar(r, s, an), [istekKati, kat] = s.yogun ?? [1, 1], m = istekKati * 20_000 + ortak.length;
  const bas = Float64Array.from({ length: m }, (_, i) => (i < ortak.length ? ortak[i][0] : an())).sort();
  const agirlik = Array.from({ length: SAYFA }, (_, i) => 1 / (i + 1)), hepsi = topla(agirlik);
  const sayfa = new Uint8Array(m), sure = new Float32Array(m), calisan = new Uint8Array(m), kimlik = new Int32Array(m);
  const sayfadaki = agirlik.map(() => []), bosalma = new Float64Array(CALISAN);
  for (let q = 0; q < m; q++) {
    let u = r() * hepsi, p = 0;
    while (p < SAYFA - 1 && (u -= agirlik[p]) > 0) p++;
    sayfa[q] = p;
    sayfadaki[p].push(q);
    sure[q] = sinirla(lognormal(r, 0.3, 1), 0.01, 30);
    let w = tam(r, CALISAN);
    for (let i = 0; i < CALISAN && bosalma[w] > bas[q]; i++) w = (w + 1) % CALISAN;
    bosalma[w] = bas[q] + sure[q];
    calisan[q] = w;
    kimlik[q] = r() < (s.kimlikIstek ?? 1) ? q + 1 : 0;
  }
  const ilkQ = new Map(); // oturum numarası → oturumun ilk isteği
  if (s.oturum) { // 20 dakikada ortalama 15 istek yapan kullanıcılar
    const dolu = new Int32Array(Math.ceil(GUN / 1200));
    for (const t of bas) dolu[Math.floor(t / 1200)]++;
    for (let q = 0; q < m; q++) {
      const d = Math.floor(bas[q] / 1200);
      kimlik[q] = 1 + d * 100_000 + tam(r, Math.ceil(dolu[d] / 15));
      if (!ilkQ.has(kimlik[q])) ilkQ.set(kimlik[q], q);
    }
  }

  const kayitlar = [], satirlar = []; // satır: { seviye, evre, sayfa: bağlı olduğu sayfa ya da −1, tur, d: dosyası }
  const satir = (evre, sf = -1, tur = "olağan") => satirlar.push({ seviye: tam(r, 4), evre, sayfa: sf, tur, d: s.ikiDosya ? tam(r, 2) : 0 }) - 1;
  const yaz = (k, q) => {
    const st = satirlar[k], t = bas[q] + sure[q] * sinirla(st.evre + 0.02 * (r() - 0.5), 0, 1);
    const kimliksiz = (st.tur === "kök" && s.kokKimliksiz) || r() >= (s.kimlikKayit ?? 1);
    kayitlar.push({ k, q, t, z: Math.floor(t), id: kimliksiz ? 0 : kimlik[q], w: calisan[q], d: st.d });
  };
  const birIstek = (sf) => (sf < 0 ? tam(r, m) : sayfadaki[sf][tam(r, sayfadaki[sf].length)]);
  /** `t` anında ya da sonra başlayan ilk istek */
  const ilkIstek = (t) => {
    let a = 0, b = m;
    while (a < b) {
      const o = (a + b) >> 1;
      if (bas[o] < t) a = o + 1;
      else b = o;
    }
    return a;
  };
  const aralikta = (t0, t1) => {
    const a = ilkIstek(t0);
    return Math.min(m - 1, a + tam(r, Math.max(1, ilkIstek(t1) - a)));
  };

  for (let i = 0; i < 60; i++) { // olağan satırlar: yarısı tek sayfada, geri kalanı her yerde
    const sf = r() < 0.5 ? tam(r, SAYFA) : -1, k = satir(r(), sf);
    for (let j = Math.ceil(kat * sinirla(lognormal(r, 25, 1.4), 2, 1500)); j > 0; j--) yaz(k, birIstek(sf));
  }

  const dogru = new Map(), kokler = new Map(); // a·1000+b → birlikte yazıldıkları istekler; belirti → kökü
  if (s.baska) for (let c = 0; c < 6; c++) { // bir isteğin yol açtığı, sonraki dakikada başka istekleri bozar
    const a = satir(r(), -1, "kök"), b = satir(r(), -1, "belirti"), olaylar = new Set();
    for (let j = 5 + tam(r, 15); j > 0; j--) {
      const q = birIstek(-1);
      yaz(a, q);
      olaylar.add(q);
      for (let i = 2 + tam(r, 8); i > 0; i--) yaz(b, aralikta(bas[q] + 1, bas[q] + 60));
    }
    dogru.set(a * 1000 + b, olaylar);
    kokler.set(b, a);
  }
  if (!s.zincirsiz && !s.baska) for (let c = 0; c < 6; c++) {
    const uz = 2 + tam(r, 3), sf = r() < 0.5 ? tam(r, SAYFA) : -1;
    // Neden her zaman belirtisinden önce yazılır; `gec` senaryosunda isteğin en sonunda
    const evreler = Array.from({ length: uz }, r).sort((a, b) => a - b).map((e, i) => 0.85 * e + 0.04 * i);
    if (s.gec) evreler[0] = 1;
    const zincir = evreler.map((e, i) => satir(e, sf, i ? "belirti" : "kök")), surme = zincir.map(() => 0.6 + 0.4 * r());
    const n = s.az ? 2 + tam(r, 3) : Math.ceil(kat * sinirla(lognormal(r, 25, 0.8), 5, 300));
    const yigin = r() < 0.5, t0 = 7200 + r() * (GUN - 14_400), t1 = t0 + 600 + r() * 600; // yarısı 10–20 dakikada
    for (let j = 0; j < n; j++) {
      let q = yigin ? aralikta(t0, t1) : birIstek(sf);
      if (yigin && sf >= 0) for (let d = 0; d < 200 && sayfa[q] !== sf; d++) q = aralikta(t0, t1);
      const yazilan = [];
      for (let i = 0; i < uz && (i === 0 || r() < surme[i]); i++) {
        if (!i && s.koksuz) continue;
        yaz(zincir[i], q);
        for (const a of yazilan) {
          const ad = a * 1000 + zincir[i];
          dogru.set(ad, (dogru.get(ad) ?? new Set()).add(q));
        }
        yazilan.push(zincir[i]);
      }
    }
    // Zincirin satırları tek başına da yazılır: başka bir nedenle ya da sonuçsuz
    zincir.forEach((k, i) => {
      const kez = s.sonucsuz && !i ? 10 + 20 * r() : 0.5 * r();
      if (i || !s.koksuz) for (let j = Math.floor(kez * n); j > 0; j--) yaz(k, birIstek(sf));
      if (i) kokler.set(k, s.koksuz ? -1 : zincir[0]);
    });
  }

  // Yanıltanlar: hiçbiri ötekinin nedeni değildir
  if (ortak.length) {
    const uye = Array.from({ length: s.paralel ? 3 : 5 }, () => satir(r(), -1, "ortak neden"));
    const olasilik = uye.map(() => (s.isler || s.paralel ? 0.3 + 0.7 * r() : 1));
    for (const [t, j] of ortak) if (r() < olasilik[j]) yaz(uye[j], ilkIstek(t));
  }
  if (s.gizli) for (let g = 0; g < 3; g++) { // bozuk servise dokunan istekte iki ayrı yer şikâyet eder
    const [x, y] = [r(), r()].sort((a, b) => a - b).map((e) => satir(e, -1, "ortak neden")), t0 = 7200 + r() * (GUN - 14_400);
    for (let j = 20 + tam(r, 60); j > 0; j--) {
      const q = aralikta(t0, t0 + 1200);
      if (r() < 0.9) yaz(x, q);
      if (r() < 0.9) yaz(y, q);
    }
  }
  if (s.sik) {
    const k = satir(0.02, -1, "sık");
    for (let q = 0; q < m; q++) if (r() < 0.6) yaz(k, q);
  }
  if (s.hep || s.sayfaIkili) for (const sf of [2, 5, 9]) {
    const k = satir(0.05, sf, s.hep ? "sayfada hep" : "olağan"), h = satir(0.8, sf);
    for (const q of sayfadaki[sf]) if (r() < (s.hep ? 1 : 0.6)) yaz(k, q);
    if (s.hep) for (let j = 40; j > 0; j--) yaz(h, birIstek(sf));
    else for (const q of sayfadaki[sf]) if (r() < 0.4) yaz(h, q);
  }

  // Okuma sırası: saniyeye göre; aynı saniyede önce birinci dosya. Tek dosyada yazılma sırasıdır
  kayitlar.sort((a, b) => a.z - b.z || a.d - b.d || a.t - b.t);
  return { kayitlar, satirlar, K: satirlar.length, dogru, kokler, m, bas, sayfa, kimlik, basi: (id) => ilkQ.get(id) ?? id - 1 };
}

// --- Kimliksiz yöntemler: { a, b, pay }, "a, b'den önce" ------------------------------------------

/** Taban: her satırın hemen önündeki kayıt (en çok 5 saniye önce) çoğunlukla hangi satırdan? */
function hemenOnceki({ kayitlar, K }) {
  const n = new Int32Array(K), once = new Map();
  kayitlar.forEach(({ k, z }, i) => {
    n[k]++;
    const o = kayitlar[i - 1];
    if (o && o.k !== k && z - o.z <= 5) arti(once, o.k * K + k);
  });
  return [...once].filter(([ad, c]) => c >= 3 && c >= 0.5 * n[ad % K]).map(([ad, c]) => ({ a: Math.floor(ad / K), b: ad % K, pay: c / n[ad % K] }));
}

/** Önceki araştırmanın yöntemi, değiştirilmeden: artan satırlar arasında 30 saniyelik yakınlık. */
function otuzSaniye({ kayitlar, satirlar }) {
  const zamanlar = satirlar.map(() => []), dakika = new Float64Array(1600);
  for (const { k, z } of kayitlar) zamanlar[k].push(z);
  zamanlar.forEach((zs, k) => satirlar[k].seviye >= 2 && zs.forEach((z) => dakika[Math.floor(z / 60)]++));
  let en = -1, basla = 0;
  for (let i = 0; i < 1440; i++) {
    let t = 0;
    for (let j = 0; j < 10; j++) t += dakika[i + j];
    if (t > en) [en, basla] = [t, i];
  }
  const w0 = basla * 60 - 120, w1 = w0 + 720, artan = [];
  zamanlar.forEach((zs, k) => {
    const icte = zs.filter((z) => z >= w0 && z < w1).length, beklenen = ((zs.length - icte) * 720) / GUN;
    if (icte >= 3 && icte > beklenen + 4 * Math.sqrt(beklenen + 1)) artan.push(k);
  });
  const ardinda = (a, b) => {
    let n = 0, j = 0;
    for (const z of a) {
      while (j < b.length && b[j] <= z) j++;
      if (j < b.length && b[j] - z <= 30) n++;
    }
    return n / a.length;
  };
  const baglar = [];
  for (const a of artan) for (const b of artan) {
    if (a === b) continue;
    const ab = ardinda(zamanlar[a], zamanlar[b]), beklenen = 1 - Math.exp((-zamanlar[b].length * 30) / GUN);
    if (ab > 0.5 && ab > 3 * beklenen && ab > ardinda(zamanlar[b], zamanlar[a])) baglar.push({ a, b, pay: ab });
  }
  return baglar;
}

/**
 * Titretme sınaması (Amarasingham ve ark. 2012'den uyarlandı): B sabit tutulur, A'nın her kaydının
 * `pencere` saniyelik diliminin içinde herhangi bir saniyede olabileceği varsayılır. A'nın kaydını en geç
 * `yakin` saniye sonra bir B'nin izlemesi olasılığı, o dilimde B'nin örttüğü saniyelerin payıdır.
 */
function titretmeP(zs, yakin, pencere) {
  const ortu = new Uint8Array(GUN + 200), dolu = new Int32Array(Math.ceil((GUN + 200) / pencere) + 1), ps = [];
  zs.forEach((zb, b) => {
    if (zb.length < 3) return;
    const isaretli = [];
    for (const z of zb) for (let j = Math.max(0, z - yakin); j <= z; j++) if (!ortu[j]) {
      ortu[j] = 1;
      dolu[Math.floor(j / pencere)]++;
      isaretli.push(j);
    }
    zs.forEach((za, a) => {
      if (a === b || za.length < 3) return;
      let x = 0, mu = 0;
      for (const z of za) {
        x += ortu[z];
        mu += dolu[Math.floor(z / pencere)] / pencere;
      }
      ps.push({ a, b, p: x < 3 ? 1 : kuyruk(za.length, x, mu) });
    });
    for (const j of isaretli) ortu[j] = dolu[Math.floor(j / pencere)] = 0;
  });
  return ps;
}
/** Sınamadan geçen çiftlerden, payı en az yarı ve rastgele payın en az `oran` katı olanlar. Yön dosya sırasından. */
function titretme({ kayitlar, K }, { yakin, pencere, oran }) {
  const zs = Array.from({ length: K }, () => []), is = Array.from({ length: K }, () => []);
  kayitlar.forEach(({ k, z }, i) => (zs[k].push(z), is[k].push(i)));
  const once = (a, b) => { // B kayıtlarının ne kadarının önünde, en çok `yakin` saniye içinde A var
    let n = 0, j = -1;
    is[b].forEach((i, y) => {
      while (j + 1 < is[a].length && is[a][j + 1] < i) j++;
      n += j >= 0 && zs[a][j] >= zs[b][y] - yakin;
    });
    return n / zs[b].length;
  };
  const rastgelePay = (a, b) => { // aynı pay, A dilimlerin içinde rastgele olsaydı
    const dilimde = new Map();
    for (const z of zs[a]) arti(dilimde, Math.floor(z / pencere));
    return topla(zs[b].map((z) => 1 - (1 - Math.min(1, (yakin + 1) / pencere)) ** (dilimde.get(Math.floor(z / pencere)) ?? 0))) / zs[b].length;
  };
  const ps = titretmeP(zs, yakin, pencere), esik = bhEsigi(ps.filter((x) => x.p < 0.05).map((x) => x.p), ps.length);
  return ps.filter((x) => x.p <= esik).map(({ a, b }) => ({ a, b, pay: once(a, b) }))
    .filter(({ a, b, pay }) => pay >= 0.5 && pay > once(b, a) && pay >= oran * rastgelePay(a, b));
}

// --- Kimlikli yöntemler -----------------------------------------------------------------------

/** Kimlik yokken istek yerine: aynı çalışanın (süreç, iş parçacığı) en çok `ara` saniye arayla yazdıkları. */
function calisanla({ kayitlar }, ara) {
  const son = new Map();
  let no = 0;
  return kayitlar.map(({ w, z }) => {
    const o = son.get(w), n = o && z - o.z <= ara ? o.n : ++no;
    son.set(w, { z, n });
    return n;
  });
}

/**
 * Sayım: her istekte her satırın ilk kaydı; çiftlerin kaç istekte birlikte ve hangi sırada görüldüğü.
 * Sıra ayrı dosyalarda ve aynı saniyedeyse belirsizdir.
 *   ara      kimlik yerine çalışan ve kısa ara
 *   hepsi    loga hata yazmamış istekler de sayılır (her isteğin kimlikli bir INFO kaydı vardır)
 *   dilim    sınamanın katmanı: kaç saniye; `sayfali` ise ayrıca sayfa
 *   ornek    kimliğe göre seçilen isteklerin oranı: bir isteğin kayıtları ya hep alınır ya hiç alınmaz
 */
function say(log, { ara, dilim = GUN, sayfali = false, hepsi = false, ornek = 1 } = {}) {
  const { K, bas, sayfa, kayitlar } = log, istek = new Map(), idler = ara === undefined ? kayitlar.map((x) => x.id) : calisanla(log, ara);
  const alinir = (id) => id && (ornek === 1 || (Math.imul(id, 0x9e3779b1) >>> 0) / 4294967296 < ornek);
  const katmani = (z, q) => Math.floor(z / dilim) * SAYFA + (sayfali ? sayfa[q] : 0);
  kayitlar.forEach((x, i) => {
    const id = idler[i];
    if (!alinir(id)) return;
    let g = istek.get(id);
    if (!g) istek.set(id, (g = { kt: hepsi ? katmani(bas[log.basi(id)], log.basi(id)) : katmani(x.z, x.q), ilk: [] }));
    if (!g.ilk.some((y) => y.k === x.k)) g.ilk.push(x);
  });
  const n = new Int32Array(K), katman = Array.from({ length: K }, () => new Map()), Ns = new Map();
  const cift = new Map(), ilkSatir = new Map(); // istekteki ilk satır → sonraki satır
  for (const { kt, ilk } of istek.values()) {
    if (!hepsi) arti(Ns, kt);
    for (const x of ilk) {
      n[x.k]++;
      arti(katman[x.k], kt);
    }
    for (let i = 0; i < ilk.length; i++) for (let j = i + 1; j < ilk.length; j++) { // `ilk` okuma sırasındadır
      const x = ilk[i], y = ilk[j], ileri = x.k < y.k, [a, b] = ileri ? [x.k, y.k] : [y.k, x.k];
      let c = cift.get(a * K + b);
      if (!c) cift.set(a * K + b, (c = { a, b, birlikte: 0, once: 0, sonra: 0, okuOnce: 0, okuSonra: 0 }));
      c.birlikte++;
      c[ileri ? "okuOnce" : "okuSonra"]++;
      if (x.d === y.d || x.z !== y.z) c[ileri ? "once" : "sonra"]++;
      if (i === 0) arti(ilkSatir, x.k * K + y.k);
    }
  }
  if (hepsi) for (let q = 0; q < log.m; q++) {
    const id = log.kimlik[q];
    if (alinir(id) && log.basi(id) === q) arti(Ns, katmani(bas[q], q));
  }
  return { K, n, katman, Ns, N: topla([...Ns.values()]), cift: [...cift.values()], ilkSatir };
}

/** Birlikte görülme sayısı, katmanların içinde bağımsız olsalardı beklenene göre: p'nin üst sınırı. */
function birlikteP({ katman, Ns }, a, b, x) {
  const [az, cok] = katman[a].size < katman[b].size ? [katman[a], katman[b]] : [katman[b], katman[a]];
  let mu = 0, m = 0;
  for (const [kt, c] of az) {
    const d = cok.get(kt) ?? 0;
    mu += (c * d) / Ns.get(kt);
    m += Math.min(c, d);
  }
  return kuyruk(m, x, mu);
}

/** Yalın taban: her satır için, bulunduğu isteklerin en az yarısında ilk yazılan satır. */
const istektekiIlk = (s) => [...s.ilkSatir].filter(([ad, c]) => c >= 3 && c >= 0.5 * s.n[ad % s.K])
  .map(([ad, c]) => ({ a: Math.floor(ad / s.K), b: ad % s.K, pay: c / s.n[ad % s.K] }));

const ikiYon = (c) => [c, { a: c.b, b: c.a, birlikte: c.birlikte, once: c.sonra, sonra: c.once, okuOnce: c.okuSonra, okuSonra: c.okuOnce }];
/** Önceki araştırmanın istek kuralı: en az 3 istek, tersinin beş katından çok. */
const eskiIstek = (s) => s.cift.flatMap(ikiYon).filter((c) => c.okuOnce >= 3 && c.okuOnce > 5 * c.okuSonra)
  .map(({ a, b, okuOnce }) => ({ a, b, pay: okuOnce / s.n[b] }));

/**
 * A → B: B'nin görüldüğü isteklerin en az `pay` kadarında A daha önce; sırası bilinen isteklerin en az
 * `sira` kadarında A önde. İsteğe bağlı süzgeçler: `ters` (A'nın görüldüğü isteklerin ne kadarında B de
 * var), `oran` (pay, B'siz isteklerdeki A payının kaç katı), `bh` (birlikte görülme sınaması).
 */
function istekle(s, { enAz = 3, pay = 0.5, sira = 0.9, ters = 0, oran = 0, bh = 0 }) {
  const cikan = s.cift.flatMap(ikiYon).map((c) => ({
    ...c,
    // Sırası belirsiz istekler atılmaz: bilinenlerin yönü bütününe uygulanır
    pay: (c.birlikte * c.once) / Math.max(1, c.once + c.sonra) / s.n[c.b],
    ters: c.birlikte / s.n[c.a],
    olagan: (s.n[c.a] - c.birlikte) / Math.max(1, s.N - s.n[c.b]),
  })).filter((c) => c.once >= enAz && c.once >= sira * (c.once + c.sonra) && c.pay >= pay && c.ters >= ters && c.pay >= oran * c.olagan);
  if (!bh) return cikan;
  // Sınanan çift sayısı yalnızca satırların istek sayısına bağlıdır, birlikte görülmelerine değil
  const u = s.n.filter((n) => n >= enAz).length, ad = ({ a, b }) => Math.min(a, b) * s.K + Math.max(a, b);
  const p = new Map(s.cift.filter((c) => Math.min(s.n[c.a], s.n[c.b]) >= enAz).map((c) => [ad(c), birlikteP(s, c.a, c.b, c.birlikte)]));
  const esik = bhEsigi([...p.values()], (u * (u - 1)) / 2, bh);
  return cikan.filter((c) => p.get(ad(c)) <= esik);
}

// --- Değerlendirme ----------------------------------------------------------------------------

const NEDENLER = ["ters yön", "ortak neden", "çok sık satır", "sayfada hep yazılan", "aynı sayfa", "öteki"];
function yanlisNedeni({ satirlar, dogru }, a, b) {
  const [x, y] = [satirlar[a], satirlar[b]], tur = (t) => x.tur === t || y.tur === t;
  if (dogru.has(b * 1000 + a)) return 0;
  if (x.tur === "ortak neden" && y.tur === "ortak neden") return 1;
  if (tur("sık")) return 2;
  if (tur("sayfada hep")) return 3;
  return x.sayfa >= 0 && x.sayfa === y.sayfa ? 4 : 5;
}

const bosSonuc = () => ({ bag: 0, dogru: 0, aranan: 0, bulunan: 0, neden: NEDENLER.map(() => 0), kokIddia: 0, kokDogru: 0, log: 0, kare: [] });
function degerlendir(sonuc, log, baglar) {
  const { dogru, kokler } = log, bulunan = new Set();
  let iyi = 0;
  for (const { a, b } of baglar) {
    if (dogru.has(a * 1000 + b)) {
      iyi++;
      bulunan.add(a * 1000 + b);
    } else sonuc.neden[yanlisNedeni(log, a, b)]++;
  }
  sonuc.bag += baglar.length;
  sonuc.dogru += iyi;
  sonuc.kare.push([iyi, baglar.length]);
  // Aranan: en az 3 istekte gerçekten zincirleme yazılmış çiftler; kimliğin olup olmadığına bakılmaz
  for (const [ad, q] of dogru) if (q.size >= 3) {
    sonuc.aranan++;
    sonuc.bulunan += bulunan.has(ad);
  }
  // Kök iddiası: önünde bağ olan her satır için, payı en yüksek ve kendisinin önünde bağ olmayan satır
  const gelen = new Map();
  for (const x of baglar) gelen.set(x.b, [...(gelen.get(x.b) ?? []), x]);
  for (const [b, liste] of gelen) {
    const kaynak = liste.filter((x) => !gelen.has(x.a)).sort((x, y) => y.pay - x.pay)[0];
    if (!kaynak) continue;
    sonuc.kokIddia++;
    sonuc.kokDogru += kokler.get(b) === kaynak.a;
  }
  sonuc.log++;
}
/** Doğru bağ payının standart hatası (yüzde puanı); loglar bağımsızdır, bir logun bağları değil. */
const hata = ({ kare, bag, dogru }) => (bag ? (100 * Math.sqrt(topla(kare.map(([d, n]) => (d - (dogru / bag) * n) ** 2)))) / bag : NaN);

/** Verilen yöntemler verilen senaryolarda: { yöntem: { senaryo: sonuç } } */
function dene(yontemler, senaryolar = Object.keys(SENARYO)) {
  const sonuc = Object.fromEntries(Object.keys(yontemler).map((y) => [y, Object.fromEntries(senaryolar.map((s) => [s, bosSonuc()]))]));
  for (const ad of senaryolar) for (let i = 0; i < N_LOG; i++) {
    const log = gunlukLog(rastgele(tohum(Object.keys(SENARYO).indexOf(ad), i)), SENARYO[ad]), sayimlar = new Map();
    const sayim = (ozellik = {}) => {
      const isim = JSON.stringify(ozellik);
      if (!sayimlar.has(isim)) sayimlar.set(isim, say(log, ozellik));
      return sayimlar.get(isim);
    };
    for (const [y, f] of Object.entries(yontemler)) degerlendir(sonuc[y][ad], log, f(log, sayim));
  }
  return sonuc;
}

// --- Ayar: sabitler yalnızca burada seçildi ------------------------------------------------------

const TITRETME = { yakin: 0, pencere: 60, oran: 5 }, ARA = 1, ORAN = 5, ONERILEN = { ters: 0.2 };

function ayar() {
  // Puan: log başına bulunan bağ − 3 × yanlış bağ, senaryoların ortalaması. Yanlış bağ, eksik bağdan pahalıdır
  const ozet = (baslik, yontemler) => {
    const s = dene(yontemler);
    tablo(baslik, ["Değer", "puan", "doğru bağ / log", "yanlış bağ / log", "bulunan pay"], Object.entries(s).map(([ad, x]) => {
      const t = (f) => topla(Object.values(x).map(f)), log = t((y) => y.log), iyi = t((y) => y.bulunan), kotu = t((y) => y.bag - y.dogru);
      return [ad, sayi((iyi - 3 * kotu) / log, 2), sayi(iyi / log), sayi(kotu / log, 2), yuzde(iyi, t((y) => y.aranan))];
    }));
  };
  const izgara = (a, b, f) => Object.fromEntries(a.flatMap((x) => b.map((y) => f(x, y))));
  console.log(`Ayar logları: her senaryo ${N_LOG} log.`);
  for (const oran of [3, 5, 10]) {
    ozet(`Titretme: yakınlık ve pencere (rastgele payın ${oran} katı)`, izgara([0, 1, 2], [10, 20, 60], (yakin, pencere) => [`${yakin} sn, ${pencere} sn`, (log) => titretme(log, { yakin, pencere, oran })]));
  }
  ozet("Çalışan ve kısa ara", Object.fromEntries([0, 1, 2, 5, 10].map((ara) => [`${ara} sn`, (log, sayim) => istekle(sayim({ ara }), ONERILEN)])));
  ozet("İstek: pay ve ters pay", izgara([0.3, 0.5, 0.7, 0.9], [0, 0.1, 0.2, 0.3, 0.5], (pay, ters) => [`pay ${pay}, ters ${ters}`, (log, sayim) => istekle(sayim(), { pay, ters })]));
  ozet("İstek: en az istek ve sıra", izgara([2, 3, 5], [0.7, 0.9, 1], (enAz, sira) => [`en az ${enAz}, sıra ${sira}`, (log, sayim) => istekle(sayim(), { ...ONERILEN, enAz, sira })]));
  ozet("İstek: sayfa katmanlı sınamanın dilimi", Object.fromEntries([600, 3600, GUN].map((dilim) => [`${dilim / 60} dakika`, (log, sayim) => istekle(sayim({ hepsi: true, sayfali: true, dilim }), { bh: 0.05 })])));
  ozet("İstek: olağan payın katı, ters pay yerine (bütün istekler görünür)", Object.fromEntries([3, 5, 10, 20, 50].map((oran) => [`${oran} kat`, (log, sayim) => istekle(sayim({ hepsi: true }), { oran })])));
}

// --- Son: raporun tabloları -------------------------------------------------------------------

function son() {
  const adlar = Object.keys(SENARYO), hucre = (x) => `${yuzde(x.dogru, x.bag)} / ${yuzde(x.bulunan, x.aranan)}`;
  const yanlis = (x) => sayi((x.bag - x.dogru) / x.log);
  const karsilastirma = {
    "hemen önceki kayıt": hemenOnceki,
    "30 sn yakınlık (eski)": otuzSaniye,
    "titretme sınaması": (log) => titretme(log, TITRETME),
    "çalışan + kısa ara": (log, sayim) => istekle(sayim({ ara: ARA }), ONERILEN),
    "eski istek kuralı": (log, sayim) => eskiIstek(sayim()),
    "istek: pay + ters pay": (log, sayim) => istekle(sayim(), ONERILEN),
  };
  const asama = {
    "istekteki ilk satır": (log, sayim) => istektekiIlk(sayim()),
    "pay + sıra": (log, sayim) => istekle(sayim(), {}),
    "+ olağan pay": (log, sayim) => istekle(sayim({ hepsi: true, dilim: 600 }), { oran: ORAN }),
    "+ olağan pay + sınama": (log, sayim) => istekle(sayim({ hepsi: true, dilim: 600 }), { oran: ORAN, bh: 0.05 }),
    "+ ters pay": karsilastirma["istek: pay + ters pay"],
    "+ ters pay + sınama": (log, sayim) => istekle(sayim({ hepsi: true, dilim: 600 }), { ...ONERILEN, bh: 0.05 }),
    "sayfa katmanlı sınama": (log, sayim) => istekle(sayim({ hepsi: true, sayfali: true }), { bh: 0.05 }),
  };
  const s = dene({ ...karsilastirma, ...asama });
  console.log(`Son loglar: her senaryo ${N_LOG} log. Hücre: kurulan bağların doğru payı / aranan bağların bulunan payı.`);
  const cizelge = (baslik, yontemler, f) => tablo(baslik, ["Senaryo", ...yontemler], adlar.map((ad) => [ad, ...yontemler.map((y) => f(s[y][ad]))]));
  cizelge("Yöntemler", Object.keys(karsilastirma), hucre);
  cizelge("Yöntemler: yanlış bağ / log", Object.keys(karsilastirma), yanlis);
  cizelge("İstek kimliğiyle, adım adım", Object.keys(asama), hucre);
  cizelge("İstek kimliğiyle, adım adım: yanlış bağ / log", Object.keys(asama), yanlis);
  cizelge("Kök iddiası: doğru payı (log başına iddia)", Object.keys(karsilastirma), (x) => (x.kokIddia ? `${yuzde(x.kokDogru, x.kokIddia)} (${sayi(x.kokIddia / x.log)})` : "—"));
  tablo("Önerilen kuralın yanlış bağları, log başına", ["Senaryo", ...NEDENLER], adlar.map((ad) => [ad, ...s["+ ters pay"][ad].neden.map((n) => (n ? sayi(n / N_LOG, 2) : "·"))]));
  cizelge("Doğru payının standart hatası (yüzde puanı)", Object.keys(karsilastirma), (x) => (x.bag ? sayi(hata(x)) : "—"));
  const bolumler = Object.fromEntries([1, 2, 4, 8, 16].map((x) => [x === 1 ? "bütün istekler" : `1/${x}`, (log, sayim) => istekle(sayim({ ornek: 1 / x }), ONERILEN)]));
  const kisa = adlar.slice(0, 4), b = dene(bolumler, kisa);
  tablo("Önerilen kural, isteklerin bir bölümüyle", ["Senaryo", ...Object.keys(bolumler)], kisa.map((ad) => [ad, ...Object.keys(bolumler).map((y) => hucre(b[y][ad]))]));
}

// --- Kanıt: ispatların sayısal denetimi ----------------------------------------------------------

/** Hipergeometrik dağılım: N istekten a'sında A, b'sinde B varken birlikte oldukları istek sayısı */
function hiper(N, a, b) {
  const d = new Float64Array(Math.min(a, b) + 1);
  for (let x = Math.max(0, a + b - N); x < d.length; x++) d[x] = Math.exp(lnSec(a, x) + lnSec(N - a, b - x) - lnSec(N, b));
  return d;
}
function katla(p, q) {
  const d = new Float64Array(p.length + q.length - 1);
  p.forEach((x, i) => q.forEach((y, j) => (d[i + j] += x * y)));
  return d;
}

function kanit() {
  const r = rastgele(500_000_001), kuyrugu = (d, k) => topla([...d.slice(k)]);

  // 0. Elle kurulmuş dört istek: A önce iki kez, B önce bir kez, biri iki ayrı dosyada aynı saniyede
  const kucukLog = [[0, 1], [0, 1], [1, 0], [0, 1]].flatMap(([x, y], i) => [{ k: x, id: i + 1, z: i, q: i, d: 0 }, { k: y, id: i + 1, z: i, q: i, d: +(i === 3) }]);
  const sayilan = say({ kayitlar: kucukLog, K: 2 }), c = sayilan.cift[0];
  if ([sayilan.n[0], sayilan.n[1], c.birlikte, c.once, c.sonra, c.okuOnce].join() !== "4,4,4,2,1,3") throw new Error("sayım yanlış: " + JSON.stringify(sayilan));

  // 1. Katmanlı sayının gerçek kuyruğu, binom sınırının altında kalıyor mu?
  const oranlar = [];
  let bakilan = 0, asan = 0;
  for (let i = 0; i < 400; i++) {
    let d = Float64Array.of(1), mu = 0, m = 0;
    for (let j = 1 + tam(r, 12); j > 0; j--) {
      const N = 5 + tam(r, 200), a = 1 + tam(r, Math.min(N, 25)), b = 1 + tam(r, Math.min(N, 25));
      d = katla(d, hiper(N, a, b));
      mu += (a * b) / N;
      m += Math.min(a, b);
    }
    for (let k = Math.ceil(mu + 1); k <= m; k++) {
      const gercek = kuyrugu(d, k), sinir = kuyruk(m, k, mu);
      if (gercek < 1e-12) break;
      bakilan++;
      asan += gercek > sinir * (1 + 1e-9);
      if (gercek < 0.05 && gercek > 0.001) oranlar.push(sinir / gercek);
    }
  }
  oranlar.sort((a, b) => a - b);
  console.log(`1. Kuyruk sınırı: ${bakilan} durumun ${asan} tanesinde gerçek kuyruk sınırı aştı.`);
  console.log(`   Gerçek kuyruk 0,001–0,05 iken sınırın gerçeğe oranı: ortanca ${sayi(oranlar[oranlar.length >> 1])}, en çok ${sayi(oranlar.at(-1))}.`);

  // 2. Loga hiç yazmamış istekler görünmeyince p küçülüyor mu?
  let kuculen = 0;
  for (let i = 0; i < 20_000; i++) {
    const a = 1 + tam(r, 40), b = 1 + tam(r, 40), x = tam(r, Math.min(a, b) + 1), gorunen = a + b - x + tam(r, 300), N = gorunen + tam(r, 2000);
    kuculen += kuyrugu(hiper(gorunen, a, b), x) < kuyrugu(hiper(N, a, b), x) * (1 - 1e-9);
  }
  console.log(`2. Görünmeyen istekler: 20000 denemenin ${kuculen} tanesinde görünen isteklerle hesaplanan p, bütün isteklerle hesaplanandan küçük.`);

  // 3. İlgisiz iki satırda istek sınamasının yanlış uyarısı
  const istekDeneme = (dilim, kesinti) => {
    const adet = 2000;
    let kucuk = 0;
    for (let i = 0; i < adet; i++) {
      const s = { katman: [new Map(), new Map()], Ns: new Map() }, saatlik = Array.from({ length: 24 }, () => 0.002 + 0.05 * r()), bas = tam(r, 1380);
      let x = 0;
      for (let dk = 0; dk < 1440; dk++) for (let j = 0; j < 4; j++) { // dakikada 4 istek
        const kt = Math.floor(dk / dilim), p = dk >= bas && dk < bas + kesinti ? 0.6 : saatlik[Math.floor(dk / 60)], A = r() < p, B = r() < p;
        arti(s.Ns, kt);
        if (A) arti(s.katman[0], kt);
        if (B) arti(s.katman[1], kt);
        x += A && B;
      }
      kucuk += birlikteP(s, 0, 1, x) < 0.01;
    }
    return `%${sayi((100 * kucuk) / adet)}`;
  };
  tablo("3. İstek sınaması: ilgisiz iki satırda p < 0,01 olma sıklığı (en çok %1 olmalı)", ["Dilim", "saatten saate değişen hız", "+ 3 dakikalık kesinti", "+ 20 dakikalık kesinti"],
    [[1440, "bütün gün"], [60, "1 saat"], [10, "10 dakika"], [1, "1 dakika"]].map(([d, ad]) => [ad, istekDeneme(d, 0), istekDeneme(d, 3), istekDeneme(d, 20)]));

  // 4. İlgisiz iki satırda titretme sınamasının yanlış uyarısı
  const titretmeDeneme = (olay, saniye, adetOlay) => {
    const adet = 2000;
    let kucuk = 0, bag = 0;
    for (let i = 0; i < adet; i++) {
      const kayitlar = [];
      for (const k of [0, 1]) for (let j = 0; j < 30; j++) kayitlar.push({ k, z: tam(r, GUN) });
      for (let o = 0; o < olay; o++) { // ikisi de aynı kısa olayda, ayrı isteklerde
        const t = tam(r, GUN - 2000);
        for (const k of [0, 1]) for (let j = 0; j < adetOlay; j++) kayitlar.push({ k, z: t + tam(r, saniye) });
      }
      kayitlar.sort((a, b) => a.z - b.z);
      const zs = [0, 1].map((k) => kayitlar.filter((x) => x.k === k).map((x) => x.z));
      kucuk += topla(titretmeP(zs, TITRETME.yakin, TITRETME.pencere).map((x) => x.p < 0.01));
      bag += titretme({ kayitlar, K: 2 }, TITRETME).length > 0;
    }
    return [`%${sayi((50 * kucuk) / adet)}`, `%${sayi((100 * bag) / adet)}`];
  };
  tablo("4. Titretme sınaması: ilgisiz iki satır (p < 0,01 en çok %1 olmalı)", ["Durum", "p < 0,01", "bağ kuruldu"], [
    ["ortak olay yok", ...titretmeDeneme(0, 1, 0)],
    ["5 ortak olay, 20'şer dakika, 100'er kayıt", ...titretmeDeneme(5, 1200, 100)],
    ["60 ortak olay, 10'ar saniye, 2'şer kayıt", ...titretmeDeneme(60, 10, 2)],
    ["60 ortak olay, 3'er saniye, 2'şer kayıt", ...titretmeDeneme(60, 3, 2)],
    ["60 ortak olay, 1'er saniye, 2'şer kayıt", ...titretmeDeneme(60, 1, 2)],
  ]);

  // 5. İlgisiz iki satırın yalnız rastlantıyla kurala uyma olasılığı, ispattaki sınırın altında mı?
  let deneme = 0, ustunde = 0;
  while (deneme < 20_000) {
    const N = 200 + tam(r, 20_000), a = 3 + tam(r, Math.min(N, 600)), b = 3 + tam(r, Math.min(N, 300)), k = Math.max(3, Math.ceil(b / 2), Math.ceil(a / 5));
    if (k > Math.min(a, b)) continue;
    deneme++;
    ustunde += kuyrugu(hiper(N, a, b), k) > ((10 * Math.E * k) / N) ** k * (1 + 1e-9);
  }
  console.log(`\n5. Rastlantı sınırı: ${deneme} denemenin ${ustunde} tanesinde gerçek olasılık (27,2·k/N)^k sınırını aştı.`);
  tablo("Rastlantı sınırı, k = 3", ["Günde istek", "bir çift", "70 satırlık raporun bütün çiftleri"], [300, 1000, 5000, 20_000, 100_000].map((N) => {
    const p = Math.min(1, ((30 * Math.E) / N) ** 3);
    return [String(N), p.toExponential(1).replace(".", ","), sayi(p * 70 * 69, 4)];
  }));

  // 6. İsteklerin bir bölümüyle bulunan pay yansız mı?
  let toplam = 0, kez = 0;
  for (let i = 0; i < 5000; i++) {
    const secilen = Array.from({ length: 200 }, (_, j) => (r() < 1 / 8 ? +(j < 140) : -1)).filter((x) => x >= 0);
    if (secilen.length) toplam += topla(secilen) / secilen.length, kez++;
  }
  console.log(`\n6. Örnekleme: gerçek pay %70; isteklerin sekizde biriyle bulunan payların ortalaması %${sayi((100 * toplam) / kez)}.`);
}

({ ayar, son, kanit })[KUME]();
