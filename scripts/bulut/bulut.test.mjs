// node --test scripts/bulut/bulut.test.mjs
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { dogrula, karsilastir, surumBul } from "./bulut.mjs";

const plan = JSON.parse(readFileSync(new URL("./profiller.json", import.meta.url), "utf8")).duman;
const gorev = { run_id: "duman-202612271200-abcdef", depo: "Veysel440/veylog", profil: "duman", test_sha: "a".repeat(40), taban_sha: "b".repeat(40), betik_sha: "c".repeat(40), kayit_zamani: "2026-12-27T12:00:00Z", yer: "github-actions" };
const ortak = { cpu_sn: 0.1, tepe_rss_mb: 12, satir: 5, drain_kalibi: 5, joker_satiri: 0, joker_kaydi: 0, sinira_ulasti: false, diger_kaydi: 0, degersiz_kayit: 0 };

function gecerli() {
  const hacim = [], dogruluk = [];
  for (const surum of ["taban", "test"]) {
    for (const kaynak of ["akis", "disk"]) for (const tekrar of [1, 2])
      hacim.push({ surum, tur: "olagan", mb: 20, kaynak, tekrar, uretim_sn: 0.1, sure_sn: 0.2, bellek_egrisi: [[0.1, 12]], bayt: 20_000_050, kayit: 100_000, mb_sn: 100, kayit_sn: 500_000, ...ortak });
    dogruluk.push({ surum, senaryo: "info-seli", sel_kaydi: 20_000, kayit: 20_400, bozuk_satir: 0, nadir: 200, bicim: "dar", korunan: 100, kaybolan: 100, precision: 1, recall: 0.5, f1: 0.66667, yanlis_pozitif_orani: 0, yanlis_negatif_orani: 0.5, sure_sn: 0.2, ...ortak });
  }
  return {
    durum: { sema: 1, run_id: gorev.run_id, depo: gorev.depo, profil: "duman", test_sha: gorev.test_sha, taban_sha: gorev.taban_sha, betik_sha: gorev.betik_sha, basladi: "2026-12-27T12:05:00Z", bitti: "2026-12-27T12:10:00Z", durum: "COMPLETED", hata: null },
    sonuc: { sema: 1, run_id: gorev.run_id, hacim, dogruluk, testler: [] },
    ortam: { sema: 1, run_id: gorev.run_id, yer: "github-actions", sistem: "Linux x86_64", dagitim: "Ubuntu 24.04", islemci: "x", cekirdek: 4, ram_mb: 16000, rustc: "rustc 1.101.0", derleme_sn: { taban: 60, test: 60 }, tohum: 1, mantiksal_butce_mb: 536.87 },
  };
}
function dosyala({ durum, sonuc, ortam }) {
  const dosyalar = { "results.json": JSON.stringify(sonuc), "environment.json": JSON.stringify(ortam), "summary.md": "özet" };
  const ozet = Object.fromEntries(Object.entries(dosyalar).map(([ad, m]) => [ad, createHash("sha256").update(m).digest("hex")]));
  return { ...dosyalar, "status.json": JSON.stringify({ ...durum, dosyalar: ozet }) };
}
const ret = (boz, neden) => {
  const g = gecerli();
  boz(g);
  assert.throws(() => dogrula(gorev, dosyala(g), plan), neden);
};

test("eksiksiz sonuç kabul edilir ve karşılaştırılır", () => {
  const kabul = dogrula(gorev, dosyala(gecerli()), plan);
  assert.equal(karsilastir(kabul).length, 4);
});

test("başka görevin, sürümün, profilin ya da deponun sonucu reddedilir", () => {
  for (const ad of ["run_id", "depo", "profil", "test_sha", "taban_sha", "betik_sha"])
    ret((g) => { g.durum[ad] = "baska"; }, new RegExp(ad));
});

test("bitmemiş, başarısız ve eski sonuç reddedilir", () => {
  for (const durum of ["RUNNING", "FAILED", "TIMED_OUT"]) ret((g) => { g.durum.durum = durum; }, /tamamlanmadı/);
  ret((g) => { g.durum.basladi = "2026-12-20T12:00:00Z"; }, /eski/);
  ret((g) => { delete g.durum.bitti; }, /zamanlar/);
});

test("eksik, yinelenen ve fazla ölçüm reddedilir", () => {
  ret((g) => g.sonuc.hacim.pop(), /eksik ya da fazla/);
  ret((g) => { g.sonuc.hacim[1] = { ...g.sonuc.hacim[0] }; }, /iki kez/);
  ret((g) => { g.sonuc.dogruluk[0].senaryo = "baska"; }, /eksik ya da fazla/);
});

test("yanlış birim, tutmayan sayı ve beklenmeyen alan reddedilir", () => {
  ret((g) => { g.sonuc.hacim[0].tepe_rss_mb = 12_000_000; }, /birimi/);
  ret((g) => { g.sonuc.hacim[0].sure_sn = 200; }, /hız/);
  ret((g) => { g.sonuc.hacim[0].cpu_sn = "0.1"; }, /cpu_sn/);
  ret((g) => { g.sonuc.dogruluk[0].korunan = 200; }, /tutmuyor/);
  ret((g) => { g.sonuc.dogruluk[0].komut = "rm -rf /"; }, /beklenmeyen/);
  ret((g) => { g.ortam.cekirdek = 1; }, /ortam/);
  ret((g) => { g.ortam.yer = "bilinmiyor"; }, /uzak makinede/);
});

test("eksik, bozuk ya da sonradan değişmiş dosya reddedilir", () => {
  for (const ad of ["status.json", "results.json", "environment.json", "summary.md"]) {
    const dosyalar = dosyala(gecerli());
    delete dosyalar[ad];
    assert.throws(() => dogrula(gorev, dosyalar, plan), /yok/);
  }
  const dosyalar = dosyala(gecerli());
  dosyalar["results.json"] = dosyalar["results.json"].replace("0.66667", "0.99999");
  assert.throws(() => dogrula(gorev, dosyalar, plan), /özeti/);
  assert.throws(() => dogrula(gorev, { ...dosyalar, "status.json": "{" }, plan), /JSON/);
});

test("başka bir görevin kopyalanmış sonucu reddedilir", () => {
  const ilk = dogrula(gorev, dosyala(gecerli()), plan);
  assert.throws(() => dogrula(gorev, dosyala(gecerli()), plan, { eski: { sonuc_ozeti: ilk.ozet } }), /kopyası/);
});

test("talimat sayımı profilde varsa istenir ve denetlenir", () => {
  const sayimli = { ...plan, talimat: [{ tur: "olagan", mb: 20 }] };
  const dene = (talimat) => { const g = gecerli(); g.sonuc.talimat = talimat; return dogrula(gorev, dosyala(g), sayimli); };
  const [taban, test_] = [4e9, 4.1e9].map((sayi, i) => ({ surum: ["taban", "test"][i], tur: "olagan", mb: 20, sayi }));
  assert.ok(karsilastir(dene([taban, test_])).some((s) => s.includes("+2.5%")));
  assert.throws(() => dene([taban]), /eksik ya da fazla/);
  assert.throws(() => dene([taban, { ...test_, sayi: 5 }]), /talimat/);
});

test("talimatların yeri profilde varsa istenir ve karşılaştırılır", () => {
  const izli = { ...plan, iz: [{ tur: "olagan", mb: 20 }] };
  const dene = (iz) => { const g = gecerli(); g.sonuc.iz = iz; return dogrula(gorev, dosyala(g), izli); };
  const [taban, test_] = [2e6, 5e6].map((n, i) => ({ surum: ["taban", "test"][i], tur: "olagan", mb: 20, olaylar: [["Ir", n], ["D1mr", n / 100]], satirlar: [["src/a.rs:1", n]], dosyalar: [["src/a.rs", n]], islevler: [["a", n]], onbellek: [["a", n / 100]], dallar: [["a", n / 1000]] }));
  assert.ok(karsilastir(dene([taban, test_])).some((s) => s.includes("src/a.rs: 2.0 → 5.0 milyon")));
  assert.ok(karsilastir(dene([taban, test_])).some((s) => s.includes("a: 0.02 → 0.05 milyon L1 ıskası")));
  assert.throws(() => dene([taban]), /eksik ya da fazla/);
  assert.throws(() => dene([taban, { ...test_, satirlar: [["a\u001b", 1]] }]), /satirlar/);
});

test("örnekleme profilde varsa istenir ve milisaniye olarak karşılaştırılır", () => {
  const p = { ...plan, ornekleme: [{ tur: "olagan", mb: 500, tekrar: 2 }] };
  const olcum = (surum, n) => ({ surum, tur: "olagan", mb: 500, tekrar: 2, ornek: 2 * n, islevler: [["a", n]] });
  const g = gecerli();
  assert.throws(() => dogrula(gorev, dosyala(g), p), /eksik ya da fazla/);
  g.sonuc.ornekleme = [olcum("taban", 100), olcum("test", 150)];
  const satirlar = karsilastir(dogrula(gorev, dosyala(g), p));
  assert.ok(satirlar.some((s) => s.includes("100 → 150 ms")) && satirlar.some((s) => s.includes("a: 50 → 75 ms")), satirlar.join("\n"));
  g.sonuc.ornekleme[0].ornek = 10;
  assert.throws(() => dogrula(gorev, dosyala(g), p), /tutarsız/);
});

test("DIGER satırının türleri profilde varsa istenir ve denetlenir", () => {
  const digerli = { ...plan, diger: [{ sel: 1000, tekrar: 1 }] };
  const olcum = (surum, gorunen) => ({ surum, sel: 1000, tekrar: 1, kayit: 1103, tur_sayisi: 2, gercek: [["Kupon", 3], ["Kargo", 100]], gorunen: [["Kupon", gorunen], ["Kargo", 0]], hatali_sayi: 0, disarida: 0, sure_sn: 1, ...ortak });
  const g = gecerli();
  assert.throws(() => dogrula(gorev, dosyala(g), digerli), /eksik ya da fazla/);
  g.sonuc.diger = [olcum("taban", 0), olcum("test", 3)];
  const satirlar = karsilastir(dogrula(gorev, dosyala(g), digerli));
  assert.ok(satirlar.some((s) => s.includes("Kupon (3 kayıt) 0/1 → 1/1 koşuda göründü; sayısı 3–3")), satirlar.join("\n"));
  g.sonuc.diger[1].kayit = 1000;
  assert.throws(() => dogrula(gorev, dosyala(g), digerli), /kayıt sayısı tutmuyor/);
});

test("yerleşim ölçümünde dizilişlerin ortancaları karşılaştırılır", () => {
  const p = { ...plan, yerlesim: [{ tur: "olagan", mb: 500, dizilis: 2, tekrar: 1 }] };
  const olcum = (surum, dizilis, cpu_sn) => ({ surum, tur: "olagan", mb: 500, dizilis, tekrar: 1, sure_sn: cpu_sn, cpu_sn });
  const g = gecerli();
  g.sonuc.yerlesim = [olcum("taban", 1, 2), olcum("taban", 2, 2.2), olcum("test", 1, 2.1)];
  assert.throws(() => dogrula(gorev, dosyala(g), p), /eksik ya da fazla/);
  g.sonuc.yerlesim.push(olcum("test", 2, 2.1));
  const satir = karsilastir(dogrula(gorev, dosyala(g), p)).find((s) => s.startsWith("yerleşim"));
  assert.ok(satir.includes("açıklık %10.0") && satir.endsWith("(+0.0%)"), satir);
});

test("benzer araçların ölçümü istenir ve yazılır", () => {
  const p = { ...plan, benzer: [{ tur: "erisim", mb: 20, tekrar: 1, araclar: ["veylog-test", "wc"] }] };
  const olcum = (arac, sure_sn) => ({ arac, tur: "erisim", mb: 20, tekrar: 1, bayt: 20_000_050, kayit: 100_000, sure_sn, cpu_sn: 1, tepe_rss_mb: 9 });
  const g = gecerli();
  g.sonuc.benzer = [olcum("veylog-test", 0.1)];
  assert.throws(() => dogrula(gorev, dosyala(g), p), /eksik ya da fazla/);
  g.sonuc.benzer.push(olcum("wc", 0.05));
  const satirlar = karsilastir(dogrula(gorev, dosyala(g), p));
  assert.ok(satirlar.some((s) => s.startsWith("benzer, erisim 20 veylog-test: 0.10 [0.10–0.10] sn, 200 MB/sn, 1000 bin")), satirlar.join("\n"));
  g.sonuc.benzer[0].bayt = 1000;
  assert.throws(() => dogrula(gorev, dosyala(g), p), /tutarsız/);
});

test("Laravel ölçümü istenir ve yazılır; yanlış birleşme ve sızıntı kusurdur", () => {
  const olculer = (ek) => Object.entries({ kayit: 10, okunamayan_satir: 0, hata: 3, satir: 3, ga: 1, fga: 1, pa: 1, fta: 1, kesinlik: 1, duyarlilik: 1, f1: 1, yanlis_birlesme: 0, yanlis_ayrilma: 0, nadir: 1, nadir_korunan: 1, seviyesi_dogru: 1, gizli: 5, sizan: 0, framework: 13049, monolog: 3010, php: 8003, ...ek });
  const hepsi = (ek) => ["ayar", "son"].flatMap((s) => ["satir", "json"].map((bicim) => ({ ad: `${s}-mysql`, bicim, olculer: olculer(ek) })));
  const g = { ...gorev, profil: "laravel" }, p = { hacim: [], dogruluk: [], laravel: ["mysql"], testler: [] };
  const laravel = (l) => {
    const d = gecerli();
    d.durum.profil = "laravel";
    Object.assign(d.sonuc, { hacim: [], dogruluk: [], laravel: l });
    return dosyala(d);
  };
  const satirlar = karsilastir(dogrula(g, laravel(hepsi({})), p)).filter((s) => s.includes("Laravel 13.49 (PHP 8.3)"));
  assert.equal(satirlar.length, 4);
  assert.ok(satirlar.every((s) => !s.startsWith("KUSUR")));
  assert.ok(karsilastir(dogrula(g, laravel(hepsi({ sizan: 1 })), p)).some((s) => s.startsWith("KUSUR Laravel")));
  const ilk = dogrula(g, laravel(hepsi({})), p);
  assert.equal(dogrula(g, laravel(hepsi({})), p, { eski: { sonuc_ozeti: ilk.ozet } }).ozet, ilk.ozet);
  assert.throws(() => dogrula(g, laravel(hepsi({}).slice(1)), p), /eksik ya da fazla/);
  assert.throws(() => dogrula(g, laravel(hepsi({})), { ...p, laravel_setleri: ["ayar", "son", "kapali"] }), /eksik ya da fazla/);
  assert.throws(() => dogrula(g, laravel(hepsi({ ga: 1.2 })), p), /0 ile 1/);

  // Ani artışlar
  const a = { artis_hata: 3, artis_bulunan: 3, artis_yanlis: 0 };
  const kotu = (ek) => karsilastir(dogrula(g, laravel(hepsi({ ...a, ...ek })), p)).filter((x) => x.startsWith("KUSUR Laravel")).length;
  assert.deepEqual([kotu({}), kotu({ artis_bulunan: 2 }), kotu({ artis_yanlis: 1 })], [0, 4, 4]);
  assert.throws(() => kotu({ artis_bulunan: 4 }), /artis sayıları tutmuyor/);

  // Düzenler ve sürüm geçişi
  const yeni = { ...p, laravel_setleri: ["duzen", "surum"] };
  const d = { duzenli_hata: 8, duzenli_bulunan: 8, duzenli_yanlis: 0 };
  const s = { gecis_dogru: 1, gecis_araligi_sn: 90, surum_hata: 10, surum_bulunan: 10, surum_yanlis: 0 };
  const ikisi = (duzen, surum) => laravel(Object.entries({ duzen, surum }).flatMap(([set, ek]) =>
    ["satir", "json"].map((bicim) => ({ ad: `${set}-mysql`, bicim, olculer: olculer(ek) }))));
  const kusur = (duzen, surum) => karsilastir(dogrula(g, ikisi(duzen, surum), yeni)).filter((x) => x.startsWith("KUSUR Laravel")).length;
  assert.equal(kusur(d, s), 0);
  assert.equal(kusur({ ...d, duzenli_bulunan: 7 }, s), 2);
  assert.equal(kusur({ ...d, duzenli_yanlis: 1 }, s), 2);
  for (const ek of [{ gecis_dogru: 0 }, { surum_bulunan: 9 }, { surum_yanlis: 1 }]) assert.equal(kusur(d, { ...s, ...ek }), 2);
  assert.throws(() => dogrula(g, ikisi({}, s), yeni), /düzenli hatalar denetlenmemiş/);
  assert.throws(() => dogrula(g, ikisi(d, {}), yeni), /sürüm geçişi denetlenmemiş/);
  assert.throws(() => dogrula(g, ikisi({ ...d, duzenli_bulunan: 9 }, s), yeni), /duzenli sayıları tutmuyor/);
});

test("Laravel senaryolarının beklenenleri takvimle tutuyor", () => {
  const tablo = (ad) => readFileSync(new URL(`./laravel/${ad}`, import.meta.url), "utf8").split("\n").filter((s) => s && !s.startsWith("#")).map((s) => s.split(" | "));
  const senaryolar = new Map(tablo("senaryolar.txt").map(([set, , grup, seviye, , kayit, zaman]) => [`${set} ${grup}`, { seviye, kayit: Number(kayit), zaman }]));
  const beklenen = tablo("beklenen.txt");
  // "dagilmis 4, artis 60 2g11:20 5dk" → "60 kayıt 2g11:20 5dk"
  const artislari = (zaman) => zaman.split(", ").filter((z) => z.startsWith("artis ")).map((z) => z.replace(/^artis (\d+) /, "$1 kayıt ")).join(", ");
  for (const [set, secenek, grup, cevap] of beklenen) {
    if (secenek === "gecis") continue;
    let s = senaryolar.get(`${set} ${grup}`);
    assert.ok(s, `${set} ${grup} senaryolarda yok`);
    if (secenek === "artis") {
      assert.equal(cevap, artislari(s.zaman), `${set} ${grup}`);
      continue;
    }
    if (s.zaman.startsWith("ile ")) s = senaryolar.get(`${set} ${s.zaman.slice(4)}`);
    const her = s.zaman.match(/^her (\d+dk \d+dk)/), arayla = s.zaman.match(/^arayla (\d+) (\d+dk)/);
    if (secenek === "duzenli") {
      const bas = her ? `her ${her[1]}, ` : arayla ? `${arayla[2]} arayla, ${arayla[1]} kez` : "-";
      assert.ok(her ? cevap.startsWith(bas) : cevap === bas, `${set} ${grup}: ${cevap}`);
    } else {
      const [once, sonra] = ["once", "sonra"].map((y) => Number(s.zaman.match(new RegExp(`${y} (\\d+)`))?.[1] ?? 0));
      const kat = sonra / 58 / (once / 110); // yayından önce 110, sonra 58 saat
      const liste = !(once || sonra) ? "-" : !once ? "yeni" : !sonra ? "kaybolan" : kat > 2 ? "artan" : kat < 0.5 ? "azalan" : "-";
      assert.equal(cevap.split(" ")[0], liste, `${set} ${grup}`);
    }
  }
  // Yeni setlerin her hatası, öteki setlerin her artışı için bir cevap yazılıdır
  for (const [ad, { seviye, zaman }] of senaryolar) {
    const [set, grup] = ad.split(" "), secenek = { duzen: "duzenli", surum: "surum" }[set];
    if (secenek && !(set === "duzen" && seviye === "INFO")) assert.ok(beklenen.some(([s, o, g]) => s === set && o === secenek && g === grup), ad);
    if (!secenek && artislari(zaman)) assert.ok(beklenen.some(([s, o, g]) => s === set && o === "artis" && g === grup), ad);
  }
});

test("kararlılık ölçümü denetlenir, eksik sayılan kayıt kusurdur", () => {
  const uzun = { ...plan, kararlilik: [{ dakika: 2, hiz: 10 }] };
  const olcum = (surum, sayilan) => ({ surum, dakika: 2, hiz: 10, yazilan: 1202, sayilan, cizim: 100, olay: 8, yeni_hata: 2, gorulen_hata: 2, gecikme_ortanca_sn: 1, gecikme_en_cok_sn: 2, cpu_ceyrek: [["ceyrek1", 1], ["ceyrek2", 1], ["ceyrek3", 1], ["ceyrek4", 1]], tepe_rss_mb: 9, son_rss_mb: 9, artis_mb_saat: 0.1, bellek_egrisi: [[0, 8], [120, 9]] });
  const g = gecerli();
  assert.throws(() => dogrula(gorev, dosyala(g), uzun), /eksik ya da fazla/);
  g.sonuc.kararlilik = [olcum("taban", 1202), olcum("test", 1200)];
  const satirlar = karsilastir(dogrula(gorev, dosyala(g), uzun)).filter((s) => s.includes("kararlılık"));
  assert.ok(!satirlar[0].startsWith("KUSUR") && satirlar[1].startsWith("KUSUR") && satirlar[1].includes("fark 2"), satirlar.join("\n"));
  g.sonuc.kararlilik[0].yazilan = 1000;
  assert.throws(() => dogrula(gorev, dosyala(g), uzun), /profile uymuyor/);
});

test("dal adı GitHub'daki sürüme çözülür, eski yerel dal kullanılmaz", () => {
  const sahte = (refler, ileri = "0") => (komut, ...args) => {
    if (komut === "rev-list") return `${ileri}\n`;
    const sha = refler[args.at(-1).replace("^{commit}", "")];
    if (!sha) throw new Error("yok");
    return `${sha}\n`;
  };
  const main = { "refs/remotes/origin/main": "yeni", "refs/heads/main": "eski", main: "eski" };
  assert.equal(surumBul("main", sahte(main)), "yeni");
  assert.throws(() => surumBul("main", sahte(main, "2")), /gönderilmemiş/);
  assert.equal(surumBul("a1b2c3", sahte({ a1b2c3: "tam" })), "tam");
  assert.equal(surumBul("HEAD", sahte({ "refs/remotes/origin/HEAD": "main", HEAD: "dal" })), "dal");
  assert.throws(() => surumBul("yok", sahte({})), /bilinmeyen/);
});
