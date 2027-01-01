// `--duzeltildi` işaretinin kanıtı (src/susma.rs): bir hatanın düzeltildiği söylenen andan beri görülmemesi şansla
// açıklanabilir mi? Yapay loglarda hangi hatanın gerçekten düzeltildiği bilinir. Program önce işaretin anına kadarki
// logda bütün hataları düzeltildi diye işaretler, sonra log uzadıkça yeniden çalıştırılır. Programın parçası değildir.
//
//   node scripts/arastirma/duzeltildi-kaniti.mjs <veylog> [log] [ayar|son] [ilk-son]
//
// Sayılanlar, işaretten sonra geçen her süre için:
//   susan    sürdüğü halde o sürede hiç görülmeyen hataların payı: "görülmedi" demek bunlarda yanıltır
//   yanlış   sürdüğü halde kanıtı güçlü denenlerin payı
//   bulunan  gerçekten düzeltilenlerden kanıtı güçlü denenlerin payı
//
// log: her durum ve uzunluktan kaç log üretileceği. ilk-son: durumların bir bölümü ("0-2"); birkaç süreç yan yana
// çalışabilir. Programın "düzeltildi" dedikleri, işaretten sonra kaydı olmayanlar değilse betik hata verir.
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const SAAT = 3600, GUN = 24 * SAAT, ADIM = 600;
const ONCE = [3 * GUN, 7 * GUN, 14 * GUN, 30 * GUN];
const SONRA = [1, 6, 24, 48, 96].map((saat) => saat * SAAT);

function rastgele(t) {
  return () => {
    t = (t + 0x6d2b79f5) | 0;
    let x = Math.imul(t ^ (t >>> 15), 1 | t);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}
const normal = (r) => Math.sqrt(-2 * Math.log(1 - r())) * Math.cos(2 * Math.PI * r());
const ustel = (r, ort) => -ort * Math.log(1 - r());

const saat = (t) => (t / SAAT) % 24, haftaIci = (t) => (Math.floor(t / GUN) + 3) % 7 < 5; // 1 Ocak 1970 perşembe
const gunduz = (t) => (saat(t) > 7 && saat(t) < 23 ? 1 + 9 * Math.sin((Math.PI * (saat(t) - 7)) / 16) : 1); // 15.00'te 10 kat
const mesai = (t) => (saat(t) >= 9 && saat(t) < 18 ? 1 : 0);
/** Ortalama `acik` süre görülen, `kapali` süre hiç görülmeyen hata */
const aralikli = (acik, kapali) => (r, bas, son) => {
  const donemler = [];
  for (let t = bas - (acik + kapali) * r(), var_ = r() < acik / (acik + kapali); t < son; var_ = !var_) {
    const bitis = t + ustel(r, var_ ? acik : kapali);
    if (var_) donemler.push([t, bitis]);
    t = bitis;
  }
  return (t) => (donemler.some(([a, b]) => t >= a && t < b) ? 1 : 0);
};
/** Sıklığının logaritması bir Ornstein–Uhlenbeck süreci: `sure` boyunca hatırlar, sapması 1 */
const dalga = (sure) => (r) => {
  const a = Math.exp(-ADIM / sure), b = Math.sqrt(1 - a * a);
  let w = normal(r);
  return () => Math.exp((w = a * w + b * normal(r)));
};

/** hiz: hataların zamana göre sıklığı; trafik: INFO satırlarınınki; obek: hatalar 5–20 kayıtlık kümelerle gelir */
const DURUMLAR = {
  "düz": { hiz: () => () => 1 },
  "gündüz on kat": { hiz: () => gunduz },
  "kümeler": { hiz: () => gunduz, obek: true },
  "iki saatlik dalga": { hiz: dalga(2 * SAAT) },
  "bir günlük dalga": { hiz: dalga(GUN) },
  "1 saat var, 4 saat yok": { hiz: aralikli(SAAT, 4 * SAAT) },
  "1 gün var, 4 gün yok": { hiz: aralikli(GUN, 4 * GUN) },
  "nadir (3–6 kayıt)": { hiz: () => () => 1, nadir: true },
  "her gün mesaide": { hiz: () => mesai },
  "hafta içi mesaide": { hiz: () => (t) => (haftaIci(t) ? mesai(t) : 0) },
  "hafta sonu onda bir": { hiz: () => (t) => gunduz(t) * (haftaIci(t) ? 1 : 0.1), trafik: (t) => gunduz(t) * (haftaIci(t) ? 1 : 0.1) },
  "zamanlanmış işler": { isler: true },
  "yalnızca hatalar yazılıyor": { hiz: () => gunduz, infoYok: true },
};
const HATA = 40, DUZELEN = 20, INFO = 12;
const HECE = ["ka", "lo", "mi", "ru", "te", "vo", "zu", "ni", "sa", "po"];
const ad = (i) => [7, 11, 13].map((k) => [...String((i + 1) * k * 37 + 1000)].map((x) => HECE[x]).join("")).join(" ");

/** Günde ortalama `gunluk` kayıt yazan bir satırın [bas, son) içindeki anları */
function anlar(r, hiz, gunluk, obek, bas, son) {
  const t = [], hizlar = [];
  let toplam = 0;
  for (let x = bas; x < son; x += ADIM) toplam += hizlar[hizlar.push(hiz(x + ADIM / 2)) - 1];
  const olay = ((gunluk * (son - bas)) / GUN) * (obek ? 1 / 12.5 : 1);
  let hedef = ustel(r, 1), gecen = 0;
  hizlar.forEach((h, i) => {
    const pay = (h / toplam) * olay;
    for (; pay > 0 && gecen + pay >= hedef; hedef += ustel(r, 1)) {
      let an = bas + ADIM * (i + (hedef - gecen) / pay);
      for (let kalan = obek ? 5 + Math.floor(16 * r()) : 1; kalan > 0; kalan--, an += ustel(r, 20)) t.push(an);
    }
    gecen += pay;
  });
  return t;
}

/** Her gece 03.00'te 1–3 kayıt ya da saatte bir kayıt */
function isler(r, bas, son) {
  const t = [];
  if (r() < 0.5) for (let x = bas + SAAT * r(); x < son; x += SAAT) t.push(x);
  else for (let x = Math.ceil((bas - 3 * SAAT) / GUN) * GUN + 3 * SAAT; x < son; x += GUN) for (let n = 1 + Math.floor(3 * r()); n > 0; n--) t.push(x + 300 * r());
  return t;
}

/** { isaret, kayitlar: [[an, satır no]] sıralı }; önce INFO satırları, sonra süren, sonra düzelen hatalar */
function uret(r, d, once) {
  const isaret = Math.floor(Date.UTC(2026, 9, 5) / 1000 + 7 * GUN * r()), bas = isaret - once, son = isaret + SONRA.at(-1);
  const kayitlar = [];
  for (let no = 0; no < INFO + HATA + DUZELEN; no++) {
    const info = no < INFO, gunluk = info ? 20 + 130 * r() : d.nadir ? ((3 + 3 * r()) * GUN) / once : Math.min(600, 8 * Math.exp(1.6 * normal(r)));
    if (info && d.infoYok) continue;
    const t = !info && d.isler ? isler(r, bas, son) : anlar(r, info ? (d.trafik ?? gunduz) : d.hiz(r, bas, son), gunluk, !info && d.obek, bas, son);
    for (const an of t) if (an < son && (no < INFO + HATA || an < isaret)) kayitlar.push([Math.floor(an), no]);
  }
  return { isaret, kayitlar: kayitlar.sort((a, b) => a[0] - b[0]) };
}

const zaman = (t) => new Date(t * 1000).toISOString().slice(0, 19).replace("T", " ");
const satir = ([t, no]) => `[${zaman(t)}] production.${no < INFO ? "INFO" : "ERROR"}: ${ad(no)}\n`;
const yuzde = (a, b) => (b ? `%${((100 * a) / b).toFixed(1).replace(".", ",")}` : "—");

const [veylog, adet = "10", tohumlar = "ayar", dilim] = process.argv.slice(2);
if (!veylog || !["ayar", "son"].includes(tohumlar)) {
  console.error("kullanım: node scripts/arastirma/duzeltildi-kaniti.mjs <veylog> [log] [ayar|son] [ilk-son]");
  process.exit(2);
}
const [ilk, son] = (dilim ?? `0-${Object.keys(DURUMLAR).length - 1}`).split("-").map(Number);
const klasor = mkdtempSync(join(tmpdir(), "veylog-duzeltildi-"));
const [dosya, hafiza] = [join(klasor, "log.log"), join(klasor, "hafiza.json")];
const calistir = (kayitlar, secenekler) => {
  writeFileSync(dosya, kayitlar.map(satir).join(""));
  return JSON.parse(execFileSync(veylog, ["--format", "json", "--all", "--memory", hafiza, ...secenekler, dosya], { maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "ignore"] }));
};
console.log(`| hatalar | işaretten önce | ${SONRA.map((s) => `${s / SAAT} sa: susan, yanlış, bulunan`).join(" | ")} |\n|---|---|${SONRA.map(() => "---:|").join("")}`);
try {
  for (const [no, [durum, d]] of Object.entries(DURUMLAR).entries()) {
    if (no < ilk || no > son) continue;
    for (const [uzunluk, once] of ONCE.entries()) {
      const say = SONRA.map(() => ({ suren: 0, susan: 0, yanlis: 0, duzelen: 0, bulunan: 0 }));
      for (let i = 0; i < Number(adet); i++) {
        const { isaret, kayitlar } = uret(rastgele((tohumlar === "son" ? 80_000_000 : 20_000_000) + no * 100_000 + uzunluk * 10_000 + i), d, once);
        const onceki = kayitlar.filter(([t]) => t <= isaret), gorulen = [...new Set(onceki.map(([, x]) => x))].filter((x) => x >= INFO);
        rmSync(hafiza, { force: true });
        calistir(onceki, gorulen.flatMap((x) => ["--fixed", ad(x)]));
        // İşaretin anı, o logun son kaydıdır
        const an = onceki.at(-1)[0];
        SONRA.forEach((sonra, j) => {
          const log = kayitlar.filter(([t]) => t <= isaret + sonra), sonrakiler = new Set(log.filter(([t]) => t > an).map(([, x]) => x));
          const isaretler = new Map(calistir(log, ["--memory-read-only"]).patterns.rows.map((x) => [x.pattern, x.mark]));
          for (const x of gorulen) {
            const { state, confidence } = isaretler.get(ad(x)), sustu = !sonrakiler.has(x), guclu = confidence === "strong";
            if ((state === "fixed") !== sustu) throw Error(`${durum} ${i}: ${ad(x)} ${state}`);
            const s = say[j];
            if (x >= INFO + HATA) s.duzelen++, (s.bulunan += guclu);
            else s.suren++, (s.susan += sustu), (s.yanlis += guclu);
          }
        });
      }
      console.log(`| ${durum} | ${once / GUN} gün | ${say.map((s) => `${yuzde(s.susan, s.suren)}, ${yuzde(s.yanlis, s.suren)}, ${yuzde(s.bulunan, s.duzelen)}`).join(" | ")} |`);
    }
  }
} finally {
  rmSync(klasor, { recursive: true, force: true });
}
