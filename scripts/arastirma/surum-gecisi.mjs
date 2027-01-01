// `--karsilastir surum` (src/surum.rs, src/karsilastirma.rs): logun sürüm değişirken nereden bölüneceği. Yapay
// loglarda dağıtımın gerçek anı bilinir; program her log için dört kez çalıştırılır ve gerçekten değişen kalıpların
// kaçını bulduğu, değişmeyenlerin kaçına "değişti" dediği sayılır. Programın parçası değildir.
//
//   node scripts/arastirma/surum-gecisi.mjs <veylog> [log] [ayar|son] [ilk-son]
//
// Yollar:
//   dağıtım anı  kullanıcı anı biliyor: --karsilastir <an> (ulaşılabilecek en iyi sonuç)
//   ilk yeni     yeni sürümün ilk yığın izinde böl (T)
//   son eski     eski sürümün son yığın izinden sonra böl (X)
//   surum        X'e kadar ve T'den sonra; aradakiler sayılmaz
//
// log: her durumdan kaç log üretileceği. X, T ve aradaki kayıtlar burada ayrıca hesaplanır; programın bulduklarıyla
// aynı değilse betik hata verir. ilk-son: durumların bir bölümü ("0-2"); birkaç süreç yan yana çalışabilir.
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const SAAT = 3600, GUN = 86_400;
const BAS = Date.UTC(2026, 9, 19) / 1000;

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

/** izli: yığın izi yazan hata kalıplarının payı; yogunluk: hata kalıplarının sıklığı; sonra: dağıtımdan sonrası;
    isci: kuyruk işçisi dağıtımdan bu kadar saat sonra yeniden başlıyor; kume: hatalar kümelerle de geliyor */
const DURUMLAR = {
  "hataların yarısında iz": { izli: 0.5 },
  "onda birinde iz": { izli: 0.1 },
  "onda birinde iz, az hata": { izli: 0.1, yogunluk: 0.3 },
  "onda birinde iz, son iki saat": { izli: 0.1, sonra: 2 * SAAT },
  "yarısında iz, kümeli": { izli: 0.5, kume: true },
  "onda birinde iz, kümeli": { izli: 0.1, kume: true },
  "yarısında iz, işçi 2 saat eski": { izli: 0.5, isci: 2 },
};
const DEGISIM = { yeni: [0, 1], kaybolan: [1, 0], artan: [1, 4], azalan: [1, 0.25] };
const HECE = ["ka", "lo", "mi", "ru", "te", "vo", "zu", "ni", "sa", "po"];
const ad = (i) => [7, 11, 13].map((k) => [...String((i + 1) * k * 37 + 1000)].map((x) => HECE[x]).join("")).join(" ");

/** { an, kayitlar: [{ t, no, surum|null }] sıralı, kaliplar: [{ ad, gercek, izli }] } */
function uret(r, { izli, yogunluk = 1, sonra = 10 * SAAT, isci = 0, kume = false }) {
  const sure = GUN, an = sure - sonra, kaliplar = [], kayitlar = [];
  for (let i = 0; i < 190; i++) {
    const info = i < 40, degisen = i >= 40 && i < 120;
    const gercek = degisen ? Object.keys(DEGISIM)[i % 4] : "";
    const sikliklar = DEGISIM[gercek] ?? [1, 1], enSik = Math.max(...sikliklar);
    const gunluk = info ? Math.min(4000, lognormal(r, 100, 1.2)) : Math.min(2000, lognormal(r, 6, 1.5)) * yogunluk;
    const kalip = { ad: ad(i), info, gercek, izli: !info && r() < izli, kuyruk: !info && r() < 0.1 };
    kaliplar.push(kalip);
    for (let n = poisson(r, gunluk * (degisen ? 2 * enSik : 1)); n > 0; n--) {
      const x = r() * sure;
      if (r() >= sikliklar[x < an ? 0 : 1] / enSik) continue;
      const olay = kume && i % 3 === 0 && !info ? 1 + Math.floor(ustel(r, 5)) : 1, uzun = lognormal(r, 60, 1.5);
      for (let k = 0; k < olay; k++) {
        const t = Math.floor(k ? x + r() * uzun : x);
        // Eski koddaki bir hata dağıtımdan sonra yazılmaz, yenisindeki önce yazılamaz
        if (t >= sure || (x < an && t >= an && gercek === "kaybolan")) continue;
        const eskide = t < an || (kalip.kuyruk && t < an + isci * SAAT);
        kayitlar.push({ t, no: i, surum: kalip.izli ? (eskide ? 41 : 42) : null });
      }
    }
  }
  kayitlar.sort((a, b) => a.t - b.t);
  return { an, kayitlar, kaliplar };
}

const zaman = (t) => new Date((BAS + t) * 1000).toISOString().slice(0, 19).replace("T", " ");
function satirlar({ kayitlar, kaliplar }) {
  return kayitlar.map(({ t, no, surum }) => {
    const { ad, info } = kaliplar[no], bas = `[${zaman(t)}] production.${info ? "INFO" : "ERROR"}: ${ad}`;
    if (!surum) return `${bas}\n`;
    const kok = `/srv/magaza/releases/${surum}`;
    return `${bas} {"exception":"[object] (RuntimeException(code: 0): ${ad} at ${kok}/app/Servisler/Servis${no}.php:12)\n[stacktrace]\n#0 ${kok}/app/Http/Controllers/Denetleyici${no}.php(30): App\\\\Servisler\\\\Servis${no}->calistir()\n#1 {main}\n"}\n`;
  }).join("");
}

const [veylog, adet = "20", tohumlar = "ayar", dilim] = process.argv.slice(2);
if (!veylog || !["ayar", "son"].includes(tohumlar)) {
  console.error("kullanım: node scripts/arastirma/surum-gecisi.mjs <veylog> [log] [ayar|son] [ilk-son]");
  process.exit(2);
}
const [ilk, son] = (dilim ?? `0-${Object.keys(DURUMLAR).length - 1}`).split("-").map(Number);
const klasor = mkdtempSync(join(tmpdir(), "veylog-gecis-"));
const LISTELER = { new: "yeni", gone: "kaybolan", increased: "artan", decreased: "azalan" };
try {
  for (const [no, [durum, d]] of Object.entries(DURUMLAR).entries()) {
    if (no < ilk || no > son) continue;
    const sonuc = {}, aralik = [];
    let bolunemeyen = 0;
    for (let i = 0; i < Number(adet); i++) {
      const log = uret(rastgele((tohumlar === "son" ? 9_000_000 : 1_000_000) + no * 10_000 + i), d);
      const izliler = log.kayitlar.filter((k) => k.surum), yeniler = izliler.filter((k) => k.surum === 42);
      const T = yeniler[0]?.t, X = izliler.findLast((k) => k.surum === 41 && k.t < T)?.t;
      if (T === undefined || X === undefined) {
        bolunemeyen++;
        continue;
      }
      aralik.push((T - X) / 60);
      const dosya = join(klasor, "log.log");
      writeFileSync(dosya, satirlar(log));
      const calistir = (nokta) => JSON.parse(execFileSync(veylog, ["--format", "json", "--all", "--compare", nokta, dosya], { maxBuffer: 1 << 28 })).comparison;
      const yollar = { "dağıtım anı": zaman(log.an), "ilk yeni": zaman(T), "son eski": zaman(X + 1), surum: "release" };
      for (const [yol, nokta] of Object.entries(yollar)) {
        const c = calistir(nokta);
        if (yol === "surum") {
          const arada = log.kayitlar.filter((k) => k.t > X && k.t < T).length;
          const beklenen = [zaman(T), zaman(X), "41", "42", arada], bulunan = [c.point, c.before.end, c.release.from, c.release.to, c.release.uncounted];
          if (String(beklenen) !== String(bulunan)) throw Error(`${durum} ${i}: ${bulunan} (beklenen ${beklenen})`);
        }
        const s = (sonuc[yol] ??= { bulunan: {}, guclu: {}, var: {}, karisan: {}, yanlis: {} });
        const arti = (o, k) => (o[k] = (o[k] ?? 0) + 1);
        // Bulunabilecekler: yeni ve kaybolanlar en az bir kez, artan ve azalanlar sık yarıda en az on kez yazılmış
        const aranan = new Set();
        log.kaliplar.forEach((k, sira) => {
          if (!k.gercek) return;
          const t = log.kayitlar.filter((x) => x.no === sira), sonra = t.filter((x) => x.t >= log.an).length;
          const n = k.gercek === "yeni" || k.gercek === "artan" ? sonra : t.length - sonra;
          if (n >= (k.gercek === "yeni" || k.gercek === "kaybolan" ? 1 : 10)) arti(s.var, k.gercek), aranan.add(k.ad);
        });
        const gercek = new Map(log.kaliplar.map((k) => [k.ad, k.gercek]));
        for (const [liste, tur] of Object.entries(LISTELER)) {
          for (const satir of c[liste].rows) {
            const g = gercek.get(satir.pattern);
            if (g === undefined) throw Error(`tanınmayan kalıp: ${satir.pattern}`);
            const guclu = satir.confidence === "strong";
            if (g === tur && aranan.has(satir.pattern)) arti(s.bulunan, tur), guclu && arti(s.guclu, tur);
            // Yeni bir kalıp "artan", kaybolan bir kalıp "azalan" listesinde: yarılardan biri ötekinin kayıtlarını da almış
            if ((g === "yeni" && tur === "artan") || (g === "kaybolan" && tur === "azalan")) arti(s.karisan, g);
            if (!g && guclu) arti(s.yanlis, tur);
          }
        }
      }
    }
    aralik.sort((a, b) => a - b);
    const orta = (p) => (aralik[Math.floor(p * (aralik.length - 1))] ?? NaN).toFixed(0);
    console.log(`\n${durum}: ${aralik.length} log${bolunemeyen ? ` (${bolunemeyen} logda iki sürüm yok)` : ""}; X ile T arası ortanca ${orta(0.5)} dk, %90'ı ${orta(0.9)} dk`);
    console.log("| yol | yeni | güçlü | kaybolan | güçlü | artan | güçlü | azalan | güçlü | yeniye \"artan\" / kaybolana \"azalan\" | değişmeyene güçlü: yeni / kaybolan / artan / azalan |");
    console.log("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (const [yol, s] of Object.entries(sonuc)) {
      const pay = (o, k) => `%${((100 * (o[k] ?? 0)) / (s.var[k] || 1)).toFixed(1)}`, n = (o, ...k) => k.map((x) => o[x] ?? 0).join(" / ");
      const turler = ["yeni", "kaybolan", "artan", "azalan"].map((k) => `${pay(s.bulunan, k)} | ${pay(s.guclu, k)}`);
      console.log(`| ${yol} | ${turler.join(" | ")} | ${n(s.karisan, "yeni", "kaybolan")} | ${n(s.yanlis, "yeni", "kaybolan", "artan", "azalan")} |`);
    }
  }
} finally {
  rmSync(klasor, { recursive: true, force: true });
}
