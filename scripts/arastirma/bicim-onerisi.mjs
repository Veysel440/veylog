// Biçim önerisi (src/bicim_onerisi.rs): tanınmayan bir logda uyarının verdiği seçenekler o logu doğru okuyor mu? Yapay
// loglarda (bicim-loglari.mjs) her kaydın zamanı ve seviyesi bilinir. Program önce seçeneksiz çalıştırılır ve önerisi
// uyarıdan okunur; sonra o seçeneklerle çalıştırılır ve saydıkları gerçekle karşılaştırılır. Programın parçası değildir.
//
//   node scripts/arastirma/bicim-onerisi.mjs <veylog> [küme] [tohum sayısı] [ilk tohum]
//
// Kümeler:
//   ilk      34 biçim; kurallar bunlara bakılarak yazıldı
//   ikinci   48 biçim; burada görülen iki hata düzeltildi
//   son      40 biçim; kurallar bittikten sonra ayrıca hazırlandı ve bir kez çalıştırıldı (5 tohum, 201'den)
//   karisik  iki program aynı dosyaya yazıyor
//   degisen  biçim dosyanın ortasında değişiyor
//   isciler  kayıtların sırası karışık
//   izli     uzun yığın izleri (bu dördü ilk kümenin biçimleriyle)
//   ilk-degil, ikinci-degil, son-degil  log olmayan dosyalar; doğrusu susmaktır
//
// Sonuçlar:
//   doğru    kayıt sayısı, ilk ve son zaman, seviyeler tutuyor (kayıtların %2'si eksik olabilir)
//   yarım    zamanlar doğru, seviyeler değil
//   yanlış   ötekiler
//   sustu    öneri yok
//   tanındı  veylog dosyanın bir bölümünü seçeneksiz de okuyor; öneri gerekmez
import { execFile } from "node:child_process";
import { mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ILK, IKINCI, LOG_OLMAYAN, SON, degisen, karisik, rastgele, tohumla, yapayLog } from "./bicim-loglari.mjs";

const AYNI_ANDA = 2; // çalışan program
const [veylog, kume = "ilk", tohumSayisi = "3", ilkTohum = "1"] = process.argv.slice(2);
const KUMELER = { ilk: ILK, ikinci: IKINCI, son: SON };
const KOSULLAR = {
  karisik: (bir, iki, tohum) => karisik(bir, iki, tohum),
  degisen: (bir, iki, tohum) => degisen(bir, iki, tohum),
  isciler: (bir, _, tohum) => yapayLog(bir, tohum, { isciler: true }),
  izli: (bir, _, tohum) => yapayLog(bir, tohum, { agirIz: true }),
};
const tohumlar = Array.from({ length: Number(tohumSayisi) }, (_, i) => Number(ilkTohum) + i);

/** [{ ad, beklenen, tohum, uret }]; uret() -> { satirlar, gercek, degisme } */
function denemeler() {
  if (KUMELER[kume]) {
    return KUMELER[kume].flatMap((b) => tohumlar.map((t) => ({ ad: b.ad, beklenen: b.beklenen, tohum: t, uret: () => yapayLog(b, tohumla(b.ad, t)) })));
  }
  if (KOSULLAR[kume]) {
    const uygun = ILK.filter((b) => b.beklenen !== "yok" && !b.ters);
    const ad = kume === "izli" ? "agir" : kume; // tohum bu addan
    return uygun.flatMap((b, i) => tohumlar.map((t) => ({ ad: b.ad, beklenen: kume, tohum: t, uret: () => KOSULLAR[kume](b, uygun[(i + 7) % uygun.length], tohumla(b.ad + ad, t)) })));
  }
  const turler = LOG_OLMAYAN[kume.replace(/-degil$/, "")];
  if (!veylog || !turler) {
    console.error("kullanım: node scripts/arastirma/bicim-onerisi.mjs <veylog> [küme] [tohum sayısı] [ilk tohum]");
    process.exit(2);
  }
  return Object.entries(turler).flatMap(([ad, f]) => tohumlar.map((t) => ({ ad, beklenen: "log değil", tohum: t, uret: () => ({ satirlar: f(rastgele(tohumla(ad, t))), gercek: [], degisme: Date.UTC(2026, 11, 31) }) })));
}

const isler = denemeler(), sonuclar = new Array(isler.length);
const klasor = mkdtempSync(join(tmpdir(), "veylog-bicim-"));
const calistir = (...secenekler) => new Promise((tamam, olmadi) => {
  execFile(veylog, secenekler, { maxBuffer: 1 << 28, env: { ...process.env, VEYLOG_LANG: "en" } }, (hata, cikti, uyari) => (hata ? olmadi(hata) : tamam([cikti, uyari])));
});

function oneriOku(uyari) {
  const oneri = /^ {2}--pattern "(.*?)"(?: --time-format "(.*?)")?\r?$/m.exec(uyari);
  if (!oneri) return null;
  // Logdan öneriye yalnızca noktalama işaretleri geçebilir
  if (/[\p{L}\p{N}]/u.test(oneri[1].replace(/%(datetime|level_name|extra|message)%/g, ""))) throw Error(`öneride logdan metin var: ${oneri[1]}`);
  return ["--pattern", oneri[1], ...(oneri[2] ? ["--time-format", oneri[2]] : [])];
}

async function oku(oneri, satirlar, dosya) {
  writeFileSync(dosya, satirlar.join("\n") + "\n");
  return JSON.parse((await calistir("--format", "json", ...oneri, dosya))[0]);
}

/** Programın saydıkları logun gerçeğine uyuyor mu? */
function puanla(rapor, gercek) {
  const zamanlar = gercek.map((k) => k.t).sort(), seviyeler = {};
  for (const { sev } of gercek) seviyeler[sev] = (seviyeler[sev] ?? 0) + 1;
  const pay = Math.max(1, 0.02 * gercek.length);
  const fark = Object.keys({ ...seviyeler, ...rapor.levels }).reduce((t, ad) => t + Math.abs((seviyeler[ad] ?? 0) - (rapor.levels[ad] ?? 0)), 0);
  const zaman = rapor.time_range?.oldest === zamanlar[0] && rapor.time_range?.newest === zamanlar.at(-1);
  if (!zaman || Math.abs(rapor.records - gercek.length) > pay) return "yanlış";
  return fark <= 2 * pay ? "doğru" : "yarım";
}

/** İkinci programın kayıtları hiç ya da eksik okunabilir; okunanlar onun zamanları arasında olmalı. */
function ikincisiTemiz(rapor, gercek) {
  const zamanlar = gercek.map((k) => k.t).sort();
  return !rapor.records || (rapor.records <= gercek.length + 1 && rapor.time_range.oldest >= zamanlar[0] && rapor.time_range.newest <= zamanlar.at(-1));
}

async function dene({ uret }, no) {
  const { satirlar, gercek, degisme } = uret(), dosya = join(klasor, `${no}.log`);
  writeFileSync(dosya, satirlar.join("\n") + "\n");
  utimesSync(dosya, degisme / 1000, degisme / 1000); // gün ile ay belirsizse öneri dosyanın zamanına da bakar
  const bas = performance.now(), [, uyari] = await calistir(dosya), sure = performance.now() - bas;
  const oneri = oneriOku(uyari);
  if (!oneri) return { sonuc: uyari.includes("no records in a known format") ? "sustu" : "tanındı", sure };
  // Her programın satırları ayrı okunur; bir kaydın devamı kaydın programınındır
  const programlar = [{ satirlar: [], kayitlar: [] }, { satirlar: [], kayitlar: [] }];
  let program = programlar[0];
  satirlar.forEach((satir, i) => {
    if (gercek[i]) program = programlar[gercek[i].ikinci ? 1 : 0], program.kayitlar.push(gercek[i]);
    program.satirlar.push(satir);
  });
  const [bir, iki] = programlar;
  let sonuc = bir.kayitlar.length ? puanla(await oku(oneri, bir.satirlar, dosya), bir.kayitlar) : "öneri";
  if (iki.kayitlar.length && !ikincisiTemiz(await oku(oneri, iki.satirlar, dosya), iki.kayitlar)) sonuc = "yanlış";
  return { sonuc, sure, oneri, oteki: uyari.includes("If the dates turn out wrong") };
}

try {
  let sira = 0;
  await Promise.all(Array.from({ length: AYNI_ANDA }, async () => {
    for (let no = sira++; no < isler.length; no = sira++) sonuclar[no] = { ...isler[no], ...(await dene(isler[no], no)) };
  }));
} finally {
  rmSync(klasor, { recursive: true, force: true });
}

const say = (liste) => {
  const sayilar = new Map();
  for (const { sonuc } of liste) sayilar.set(sonuc, (sayilar.get(sonuc) ?? 0) + 1);
  return [...sayilar].sort((a, b) => b[1] - a[1]).map(([ad, n]) => `${ad} ${n}`).join(", ");
};
for (const [ad, liste] of Map.groupBy(sonuclar, (s) => s.ad)) {
  const ornek = liste.find((s) => s.oneri && s.sonuc !== "doğru") ?? liste.find((s) => s.oneri);
  console.log(`${ad} [${liste[0].beklenen}]: ${say(liste)}${ornek ? `\n    tohum ${ornek.tohum}, ${ornek.sonuc}: ${ornek.oneri.map((x) => (x.startsWith("--") ? x : `"${x}"`)).join(" ")}` : ""}`);
}
console.log();
for (const [beklenen, liste] of Map.groupBy(sonuclar, (s) => s.beklenen)) console.log(`${beklenen}: ${liste.length} dosya; ${say(liste)}`);
const sureler = sonuclar.map((s) => s.sure).sort((a, b) => a - b), onerilen = sonuclar.filter((s) => s.oneri);
console.log(`gün ve ay için öteki yazımı da söyleyen öneri: ${onerilen.filter((s) => s.oteki).length} / ${onerilen.length}; süre ortanca ${sureler[sureler.length >> 1].toFixed(0)} ms, en uzun ${sureler.at(-1).toFixed(0)} ms`);
