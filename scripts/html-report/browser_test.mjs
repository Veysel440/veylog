#!/usr/bin/env node
// Opens reports of `--format html` in a real, headless Chrome from file:// and uses them like a
// reader: search, filter, order, the panel beside the list, themes, small screens, print, no
// JavaScript.
//
// Usage: node scripts/html-report/browser_test.mjs <veylog> [directory for screenshots]
//
// Run it from the root of the repository. Needs Node 22 and Chrome or Chromium ($CHROME, by
// default google-chrome); no packages. It is not part of CI: `cargo test` checks the document,
// this checks the page.

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [veylog, shots] = process.argv.slice(2);
assert.ok(veylog, "usage: browser_test.mjs <veylog> [directory for screenshots]");
const directory = mkdtempSync(join(tmpdir(), "veylog-html-"));
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

// Chrome, over its debugging protocol

const chrome = spawn(
  process.env.CHROME ?? "google-chrome",
  [
    "--headless=new",
    "--no-sandbox",
    "--disable-gpu",
    "--no-first-run",
    "--remote-debugging-port=0",
    `--user-data-dir=${join(directory, "profile")}`,
    "about:blank",
  ],
  { stdio: ["ignore", "ignore", "pipe"] },
);
const address = await new Promise((done, failed) => {
  let text = "";
  chrome.on("error", failed);
  chrome.stderr.on("data", (data) => {
    text += data;
    const match = text.match(/ws:\S+/);
    if (match) done(match[0]);
  });
});
const socket = new WebSocket(address);
await new Promise((done) => (socket.onopen = done));
let lastId = 0;
let session;
let loaded = () => {};
const answers = new Map();
const problems = [];
const requests = [];
socket.onmessage = ({ data }) => {
  const message = JSON.parse(data);
  if (message.id) {
    const [done, failed] = answers.get(message.id);
    answers.delete(message.id);
    if (message.error) failed(new Error(message.error.message));
    else done(message.result);
  } else if (message.method === "Page.loadEventFired") loaded();
  else if (message.method === "Network.requestWillBeSent") requests.push(message.params.request.url);
  else if (["Runtime.exceptionThrown", "Runtime.consoleAPICalled", "Log.entryAdded"].includes(message.method))
    problems.push(JSON.stringify(message.params));
};
const send = (method, params = {}) =>
  new Promise((done, failed) => {
    lastId += 1;
    answers.set(lastId, [done, failed]);
    socket.send(JSON.stringify({ id: lastId, method, params, sessionId: session }));
  });
const { targetId } = await send("Target.createTarget", { url: "about:blank" });
({ sessionId: session } = await send("Target.attachToTarget", { targetId, flatten: true }));
for (const domain of ["Page", "Runtime", "Log", "Network"]) await send(`${domain}.enable`);

const size = (width, height) =>
  send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: width < 600 });
const system = (scheme, media = "") =>
  send("Emulation.setEmulatedMedia", { media, features: [{ name: "prefers-color-scheme", value: scheme }] });
const open = async (file) => {
  const done = new Promise((resolve) => (loaded = resolve));
  await send("Page.navigate", { url: pathToFileURL(file).href });
  await done;
};
// Runs a function in the page
const inPage = async (code, ...values) => {
  const expression = `(${code})(...${JSON.stringify(values)})`;
  const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, returnByValue: true });
  assert.ok(!exceptionDetails, `${code}\n${JSON.stringify(exceptionDetails)}`);
  return result.value;
};
const press = async (key, keyCode, text, modifiers = 0) => {
  const event = { key, code: key, windowsVirtualKeyCode: keyCode, modifiers };
  await send("Input.dispatchKeyEvent", { ...event, type: "keyDown", text });
  await send("Input.dispatchKeyEvent", { ...event, type: "keyUp" });
};
const enter = () => press("Enter", 13, "\r");
const tab = (shift = false) => press("Tab", 9, undefined, shift ? 8 : 0);
const click = async (selector) => {
  const [x, y] = await inPage((selector) => {
    const element = document.querySelector(selector);
    element.scrollIntoView({ block: "center" });
    const box = element.getBoundingClientRect();
    return [box.x + box.width / 2, box.y + box.height / 2];
  }, selector);
  for (const type of ["mousePressed", "mouseReleased"])
    await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
};
const shoot = async (name) => {
  if (!shots) return;
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(shots, `${name}.png`), Buffer.from(data, "base64"));
};

// What the reader sees

const report = (name, args, log) => {
  const file = join(directory, `${name}.html`);
  if (log !== undefined) {
    writeFileSync(join(directory, `${name}.log`), log);
    args = [...args, join(directory, `${name}.log`)];
  }
  writeFileSync(file, execFileSync(resolve(veylog), ["--format", "html", ...args], { maxBuffer: 1 << 30 }));
  return file;
};
const rows = () =>
  inPage(() =>
    [...document.querySelectorAll("#group-table tbody tr")]
      .filter((row) => row.checkVisibility())
      .map((row) => ({
        count: row.cells[0].textContent,
        level: row.cells[1].textContent,
        pattern: row.querySelector("code").textContent,
        first: row.querySelector("time").dateTime,
        last: row.querySelectorAll("time")[1].dateTime,
        place: row.querySelector(".place").textContent,
      })),
  );
const counts = async () => (await rows()).map((row) => row.count);
const shown = () => inPage(() => document.querySelector('[role="status"]').textContent);
const search = async (text) => {
  await inPage(() => document.getElementById("search").select());
  await click("#search");
  await inPage(() => document.getElementById("search").select());
  if (text) await send("Input.insertText", { text });
  else await press("Delete", 46);
  await sleep(250);
};
// Presses the buttons until only the ones with these names are on
const filters = (...names) =>
  inPage((names) => {
    for (const chip of document.querySelectorAll(".chips [aria-pressed]"))
      if ((chip.ariaPressed === "true") !== names.some((name) => chip.textContent.startsWith(name))) chip.click();
  }, names);
const setTime = (id, value) =>
  inPage((id, value) => {
    const end = document.getElementById(id);
    end.value = value;
    end.dispatchEvent(new Event("input"));
  }, id, value).then(() => sleep(120));
const order = (key) => click(`#group-table th[data-key="${key}"] button`);
const sorted = () =>
  inPage(() =>
    [...document.querySelectorAll("#group-table th[aria-sort]")].map(
      (header) => `${header.dataset.key} ${header.getAttribute("aria-sort")}`,
    ),
  );
const background = () => inPage(() => getComputedStyle(document.documentElement).backgroundColor);
const overflow = () => inPage(() => document.documentElement.scrollWidth - innerWidth);

// What the panel beside the list says, and which row is marked; null if there is no panel
const panel = () =>
  inPage(() => {
    const panel = document.getElementById("panel");
    if (!panel.checkVisibility()) return null;
    const marked = [...document.querySelectorAll("#group-table tr.selected")];
    const current = [...document.querySelectorAll("#group-table [aria-current]")];
    const facts = {};
    for (const name of panel.querySelectorAll("dt")) facts[name.textContent] = name.nextElementSibling.textContent;
    return {
      pattern: panel.querySelector("code")?.textContent ?? "",
      level: panel.querySelector("#panel-body > .level")?.textContent ?? "",
      empty: document.getElementById("panel-empty").checkVisibility(),
      facts,
      rows: marked.filter((row) => row.checkVisibility()).map((row) => row.querySelector("code").textContent),
      marked: marked.length,
      current: current.length === marked.length && current.every((one) => one.closest("tr").matches(".selected")),
      open: document.querySelectorAll("#group-table details[open]").length,
    };
  });
// The panel is about the marked row, which is in the list, and nothing is open twice
const panelOf = async (file) => {
  const now = await panel();
  assert.deepEqual(now.rows, [now.pattern]);
  assert.ok(now.marked === 1 && now.current && now.open === 0 && !now.empty, JSON.stringify(now));
  assert.ok((now.facts.Dosya ?? now.facts.File).endsWith(file), `${file}: ${JSON.stringify(now)}`);
  return now;
};
const choose = (text) =>
  inPage((text) => {
    const row = [...document.querySelectorAll("#group-table tbody tr")].find((row) => row.checkVisibility() && row.textContent.includes(text));
    row.querySelector("summary").click();
  }, text);
// Many groups with one text, told apart by their files
const manyGroups = (count) =>
  Array.from({ length: count }, (_, at) => {
    const two = (number) => String(number).padStart(2, "0");
    const time = `2026-10-24 ${two(10 + Math.floor(at / 3600))}:${two(Math.floor(at / 60) % 60)}:${two(at % 60)}`;
    const frame = `#0 /var/www/shop/vendor/laravel/a.php(1): App\\\\Service${at}->run()`;
    return `[${time}] local.ERROR: Failed {"exception":"[object] (RuntimeException(code: 0): Failed at /var/www/shop/app/Service${at}.php:7)\n[stacktrace]\n${frame}\n"}\n`;
  }).join("");

const LIGHT = "rgb(243, 244, 246)";
const DARK = "rgb(18, 21, 27)";
const SAMPLE = "ornekler/laravel.log";

const tests = {
  async "the story: what is new after the deploy, two errors with one text, newest first"() {
    await size(1440, 900);
    await system("light");
    await open(report("deploy", ["--lang", "tr", "--all", "--compare", "15:00", SAMPLE]));
    assert.equal(await shown(), "Görünen 24 / 24 grup");
    // Where to start, when it came and the first group of the list are on the first screen
    for (const seen of [".first li:nth-child(3)", ".map", "#group-table tbody tr"])
      assert.ok(await inPage((seen) => document.querySelector(seen).getBoundingClientRect().bottom < innerHeight, seen), seen);
    await shoot("deploy-light");
    const fixed = await inPage(() => document.querySelector("header").textContent);
    const added = await inPage(() => {
      const row = [...document.querySelectorAll("#comparison tr")].find((row) => row.textContent.includes("kargo_ucreti"));
      return row.textContent;
    });
    assert.match(added, /15:02:11/);
    assert.match(added, /app\/Services\/SepetHesaplayici\.php:88/);

    await search("null");
    const nulls = await rows();
    assert.equal(await shown(), "Görünen 2 / 24 grup");
    assert.deepEqual(nulls.map((row) => row.place.split("/").pop()), ["KategoriController.php:54", "UrunController.php:72"]);
    // One text, two places: the panel follows the row that is pressed
    const [category, product] = ["/KategoriController.php:54", "/UrunController.php:72"];
    await panelOf(category);
    await choose("UrunController");
    assert.match((await panelOf(product)).facts.Fonksiyon, /UrunController->/);
    await choose("KategoriController");
    assert.match((await panelOf(category)).facts.Fonksiyon, /KategoriController->/);
    await shoot("search");
    // The totals are of the report, not of the search
    assert.equal(await inPage(() => document.querySelector("header").textContent), fixed);

    await click("#reset");
    assert.equal(await shown(), "Görünen 24 / 24 grup");
    await order("last");
    const times = (await rows()).map((row) => row.last);
    assert.deepEqual(times, [...times].sort().reverse());
    // The selection moved with its row
    await panelOf(category);
  },

  async "search is plain text, in both languages, over every field"() {
    const log =
      ["SİPARİŞ İPTAL", "INVALID input", "ılık su", "a.b", "axb", "half% [x] \\d+"]
        .map((text, at) => `[2026-10-24 10:00:0${at}] local.ERROR: ${text}\n`)
        .join("") +
      '[2026-10-24 10:00:09] local.ERROR: Login refused {"exception":"[object] (App\\\\Exceptions\\\\NoAccess(code: 0): Login refused at /var/www/shop/app/Guard.php:12)\n[stacktrace]\n#0 /var/www/shop/vendor/laravel/a.php(1): App\\\\Guard->check()\n#1 /var/www/shop/app/Http/Kernel.php(3): App\\\\Guard->enter()\n"}\n';
    for (const language of ["tr", "en"]) {
      await open(report(`search-${language}`, ["--lang", language, "--all"], log));
      for (const [query, expected] of [
        ["sipariş iptal", "SİPARİŞ İPTAL"],
        ["SIPARIŞ", "SİPARİŞ İPTAL"],
        ["invalid", "INVALID input"],
        ["İNVALID", "INVALID input"],
        ["ILIK", "ılık su"],
        ["  a.b ", "a.b"],
        ["[x] \\d+", "half% [x] \\d+"],
        ["noaccess", "Login refused"],
        ["guard.php:12", "Login refused"],
        ["guard->check", "Login refused"],
      ]) {
        await search(query);
        assert.deepEqual((await rows()).map((row) => row.pattern), [expected], `${language}: ${query}`);
      }
      // Times, levels and labels are not searched; nothing found has its own text
      for (const query of ["10:00:09", "ERROR", ".*", language === "tr" ? "Dosya" : "File"]) {
        await search(query);
        assert.equal((await rows()).length, 0, query);
        assert.ok(await inPage(() => document.getElementById("no-match").checkVisibility()));
      }
      await search("");
      assert.equal((await rows()).length, 7);
      assert.ok(!(await inPage(() => document.getElementById("no-match").checkVisibility())));
    }
  },

  async "order and level: numbers, whole dates, equal rows keep their order"() {
    const record = (time, name, text) => `[${time}] local.${name}: ${text}\n`;
    const log =
      record("2026-10-24 23:00:00", "ERROR", "two").repeat(2) +
      record("2026-10-25 01:00:00", "WARNING", "ten").repeat(10) +
      record("2026-10-25 02:00:00", "CRITICAL", "hundred").repeat(100) +
      record("2026-10-26 00:30:00", "ERROR", "also two").repeat(2);
    await open(report("order", ["--lang", "en"], log));
    const names = async () => (await rows()).map((row) => row.pattern);
    const start = ["hundred", "two", "also two", "ten"];
    assert.deepEqual(await names(), start);
    assert.deepEqual(await sorted(), ["level descending"]);
    await order("count");
    assert.deepEqual(await counts(), ["100", "10", "2", "2"]);
    assert.deepEqual((await names()).slice(2), ["two", "also two"]);
    await order("count");
    assert.deepEqual(await names(), ["two", "also two", "ten", "hundred"]);
    assert.deepEqual(await sorted(), ["count ascending"]);
    await order("first");
    assert.deepEqual(await names(), ["also two", "hundred", "ten", "two"]);
    await order("last");
    await order("last");
    assert.deepEqual(await names(), ["two", "ten", "hundred", "also two"]);
    await order("level");
    assert.deepEqual(await names(), start);
    await order("level");
    assert.deepEqual(await names(), ["ten", "two", "also two", "hundred"]);

    // ERROR is only ERROR, not CRITICAL; together with the search
    await filters("ERROR");
    assert.deepEqual(await names(), ["two", "also two"]);
    await search("also");
    assert.equal(await shown(), "Showing 1 / 4 groups");
    await click("#reset");
    assert.deepEqual(await names(), start);
    assert.deepEqual(await sorted(), ["level descending"]);
    assert.equal(await inPage(() => document.getElementById("search").value + document.querySelectorAll(".chips [aria-pressed=true]").length), "0");
    const other = await open(report("count", ["--sort", "count"], log));
    assert.deepEqual(await sorted(), ["count descending"], other);
  },

  async "a long table is shown in parts, and searched and sorted whole"() {
    const file = report("parts", ["--lang", "en", "--all"], manyGroups(1200));
    await open(file);
    const rest = () => inPage(() => document.getElementById("more").checkVisibility() && document.getElementById("more").textContent);
    assert.equal((await rows()).length, 500);
    assert.equal(await shown(), "Showing 500 / 1200 groups");
    assert.equal(await rest(), "Matching groups not listed yet: 700 Show 500 more");
    await shoot("parts");
    await click("#more button");
    assert.equal((await rows()).length, 1000);
    // The focus goes to the first new row, the keyboard goes on from there
    assert.equal(await inPage(() => document.activeElement.closest("tr").sectionRowIndex), 500);
    await click("#more button");
    assert.equal((await rows()).length, 1200);
    assert.equal(await rest(), false);
    // A row of the last part is found and sorted to the top
    await order("first");
    assert.equal((await rows()).length, 500);
    assert.match((await rows())[0].place, /Service1199/);
    await search("service1001.php");
    assert.deepEqual((await rows()).map((row) => row.place), ["app/Service1001.php:7"]);
    assert.equal(await rest(), false);
    await click("#reset");
    assert.equal(await shown(), "Showing 500 / 1200 groups");
    // Without the script all of it is there
    await send("Emulation.setScriptExecutionDisabled", { value: true });
    await open(file);
    assert.equal((await rows()).length, 1200);
    await send("Emulation.setScriptExecutionDisabled", { value: false });
  },

  async "the panel: wide screens only, never about a group that is not in the list"() {
    await system("light");
    await size(1440, 900);
    const file = report("panel", ["--lang", "tr", "--all", "--compare", "15:00", SAMPLE]);
    await open(file);
    // The first group is there from the start, and pressing it does not take it away
    await panelOf("/HizSiniri.php:22");
    await choose("Redis");
    await panelOf("/HizSiniri.php:22");
    await choose("kargo_ucreti");
    let now = await panelOf("app/Services/SepetHesaplayici.php:88");
    assert.deepEqual(now.facts, {
      Adet: "4",
      İstisna: "ErrorException",
      Dosya: "app/Services/SepetHesaplayici.php:88",
      Fonksiyon: "App\\Services\\SepetHesaplayici->toplam",
      İlk: "2026-10-24 15:02:11",
      Son: "2026-10-24 16:58:12",
      Karşılaştırma:
        "Yeni: 2026-10-24 15:00:00 öncesi ve sonrası, önce 0, sonra 4 kayıt; kanıt: zayıf, tesadüf olabilir (12 zaman diliminin 3 tanesinde görüldü)",
      Kullanıcı: "4",
    });
    assert.equal(now.level, "ERROR");
    await shoot("panel");

    // Filtered out: the first group that is in the list takes its place, the focus stays
    await search("null");
    await panelOf("/KategoriController.php:54");
    assert.equal(await inPage(() => document.activeElement.id), "search");
    await search("no such group");
    now = await panel();
    assert.ok(now.empty && now.marked === 0 && now.pattern === "", JSON.stringify(now));
    assert.equal(await inPage(() => document.activeElement.id), "search");
    await filters("WARNING");
    await search("");
    assert.equal((await panel()).level, "WARNING");
    await click("#reset");

    // Narrower: the chosen group is open in its row; wider: back in the panel
    await choose("kargo_ucreti");
    for (const [width, height] of [[1199, 900], [1024, 768], [390, 844], [320, 700]]) {
      await size(width, height);
      await sleep(50);
      assert.equal(await panel(), null);
      const opened = await inPage(() => [...document.querySelectorAll("#group-table details[open]")].map((one) => one.textContent));
      assert.equal(opened.length, 1, `${width}`);
      assert.match(opened[0], /SepetHesaplayici\.php:88/);
      assert.equal(await inPage(() => document.querySelectorAll(".selected, [aria-current]").length), 0);
      assert.ok((await overflow()) <= 0, `${width}`);
      await size(1200, 900);
      await sleep(50);
      await panelOf("/SepetHesaplayici.php:88");
      assert.ok((await overflow()) <= 0);
      // The table itself has no second scroll area beside the panel
      assert.ok(await inPage(() => document.getElementById("group-table").offsetWidth <= document.getElementById("group-table").parentElement.clientWidth));
    }
    // What is opened on the small screen is what the panel shows later
    await size(390, 844);
    await sleep(50);
    await inPage(() => document.querySelector("#group-table details[open] summary").click());
    assert.equal(await inPage(() => document.querySelectorAll("#group-table details[open]").length), 0);
    await choose("cURL");
    await size(1440, 900);
    await sleep(50);
    await panelOf("/OdemeServisi.php:64");

    // A group nobody chose is not opened on paper or on a small screen; a chosen one is
    await open(file);
    await size(1024, 768);
    await sleep(50);
    assert.equal(await inPage(() => document.querySelectorAll("#group-table details[open]").length), 0);
    await size(1440, 900);
    await sleep(50);

    // It stays on the screen with the list, and beside the sections below it
    await inPage(() => document.querySelector("#group-table tbody tr:nth-child(18)").scrollIntoView({ block: "center" }));
    const seen = () =>
      inPage(() => {
        const box = document.querySelector("#panel code").getBoundingClientRect();
        return box.top >= 0 && box.bottom <= innerHeight && box.left >= document.querySelector("#group-table").getBoundingClientRect().right;
      });
    assert.ok(await seen());
    // The deck is at the top, the titles of the list right under it
    const edges = () =>
      inPage(() => [".deck", "#group-table thead th", "#comparison"].map((one) => document.querySelector(one).getBoundingClientRect()).flatMap(({ top, bottom }) => [top, bottom]));
    const [deck, under, titles] = await edges();
    assert.equal(deck, 0);
    assert.ok(Math.abs(titles - under) < 1, `${titles} ${under}`);
    // They belong to the list and leave with it
    await inPage(() => document.getElementById("comparison").scrollIntoView());
    const [, gone, , , comparison] = await edges();
    assert.ok(gone <= comparison, `${gone} ${comparison}`);
    // On a low screen the field scrolls by itself: the last detail can be reached
    await size(1280, 600);
    await inPage(() => document.querySelector("#panel dl div:last-child").scrollIntoView());
    assert.ok(await inPage(() => document.querySelector("#panel dl div:last-child").getBoundingClientRect().bottom <= innerHeight));
    await size(1440, 900);
  },

  async "a number of the chart and a group named at the top show it in the list, also when it is filtered out"() {
    await size(1440, 900);
    await system("light");
    await open(report("chart", ["--lang", "tr", "--all", "--compare", "15:00", SAMPLE]));
    // As the reader sees it: the number is where it can be pressed
    const pressed = (group) => click(`.chart a[href="#g${group}"] text`);
    await pressed(2);
    await panelOf("/SepetHesaplayici.php:88");
    assert.ok(await inPage(() => {
      const box = document.activeElement.getBoundingClientRect();
      return document.activeElement.matches(".selected summary") && box.top >= 0 && box.bottom <= innerHeight;
    }));
    // Filtered out: the filter gives way, or the number would do nothing
    await search("null");
    await pressed(0);
    await panelOf("/HizSiniri.php:22");
    assert.equal(await shown(), "Görünen 24 / 24 grup");
    await search("null");
    await click('.first a[href="#g1"]');
    await panelOf("/OdemeServisi.php:64");
    assert.equal(await shown(), "Görünen 24 / 24 grup");
    // On a small screen the row opens
    await size(390, 844);
    await sleep(50);
    await pressed(2);
    assert.match(await inPage(() => document.activeElement.parentElement.textContent), /SepetHesaplayici\.php:88/);
    assert.equal(await inPage(() => document.activeElement.parentElement.open), true);
    // The numbers do not touch each other there
    for (const width of [390, 360]) {
      await size(width, 844);
      const touching = await inPage(() => {
        const boxes = [...document.querySelectorAll(".water rect")].map((one) => one.getBoundingClientRect());
        return boxes.filter((a, at) => boxes.slice(at + 1).some((b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom)).length;
      });
      assert.equal(touching, 0, `${width}`);
    }
    await size(1440, 900);
  },

  async "500, 501 and 20000 groups: the panel and the numbers beyond the first part"() {
    await size(1440, 900);
    const more = () => inPage(() => document.getElementById("more").checkVisibility() && document.getElementById("rest").textContent);
    for (const [count, rest] of [[500, false], [501, "1"], [20000, "19500"]]) {
      await open(report(`many-${count}`, ["--lang", "en", "--all"], manyGroups(count)));
      assert.equal(await shown(), `Showing 500 / ${count} groups`);
      assert.equal(await more(), rest);
      const last = `Service${count - 1}.php:7`;
      await search(`service${count - 1}.php`);
      assert.equal(await shown(), `Showing 1 / ${count} groups`);
      await panelOf(last);
      await choose(last);
      // Found and chosen, then shown with the others: oldest first it is beyond the first part
      await search("");
      if (count > 500) {
        await panelOf("Service0.php:7");
        await order("first");
        assert.equal((await rows())[0].place, `app/${last}`);
        // Only the listed rows are in the document: that is what makes sorting fast
        assert.equal(await inPage(() => document.querySelectorAll("#group-table tbody tr").length), 500);
        await choose(last);
        await panelOf(last);
        await order("first");
        // It is the last of all now: no old details beside the first 500
        await panelOf("Service0.php:7");
      } else await panelOf(last);
      await search("service499.php");
      await choose("Service499.php");
      await size(390, 844);
      await sleep(100);
      assert.match(await inPage(() => document.querySelector("#group-table details[open]").textContent), /Service499\.php:7/);
      assert.equal(await shown(), `Showing 1 / ${count} groups`);
      await size(1440, 900);
      await sleep(100);
      await panelOf("Service499.php:7");
      await click("#reset");
      assert.equal(await shown(), `Showing 500 / ${count} groups`);
    }
  },

  async "the keyboard is enough and the focus is visible"() {
    await open(report("keys", ["--lang", "en", "--all", SAMPLE]));
    const focused = () =>
      inPage(() => {
        const element = document.activeElement;
        return `${element.tagName} ${element.id || element.textContent.slice(0, 5)}`;
      });
    const ring = () => inPage(() => getComputedStyle(document.activeElement).outlineStyle);
    const path = [];
    for (let at = 0; at < 18; at += 1) {
      await tab();
      path.push(await focused());
      assert.equal(await ring(), "solid", path.at(-1));
    }
    assert.deepEqual(path.slice(0, 17), [
      "SELECT theme",
      "A CRITI",
      "A ERROR",
      "A ERROR",
      "INPUT from",
      "INPUT to",
      "INPUT search",
      "BUTTON CRITI",
      "BUTTON ERROR",
      "BUTTON WARNI",
      "BUTTON NOTIC",
      "BUTTON INFO ",
      "BUTTON DEBUG",
      "BUTTON Count",
      "BUTTON Level",
      "BUTTON First",
      "BUTTON Last",
    ]);
    assert.match(path[17], /^SUMMARY Redis/);
    // Enter on a pattern fills the panel and the focus stays on the pattern
    await tab();
    await enter();
    await panelOf("app/Services/OdemeServisi.php:64");
    assert.match(await focused(), /^SUMMARY cURL/);
    // The titles that stay on the screen do not cover the row the keyboard goes to
    for (let at = 0; at < 16; at += 1) await tab();
    for (let at = 0; at < 16; at += 1) {
      await tab(true);
      assert.ok(
        await inPage(() => {
          const box = document.activeElement.getBoundingClientRect();
          return document.activeElement.contains(document.elementFromPoint(box.x + 30, box.y + 4));
        }),
        await focused(),
      );
    }
    await tab(true);
    // On a small screen the same key opens the row
    await size(1024, 768);
    await sleep(50);
    assert.match(await focused(), /^SUMMARY Redis/);
    await enter();
    assert.equal(await inPage(() => document.activeElement.parentElement.open), true);
    await size(1440, 900);
    await sleep(50);
    await panelOf("/HizSiniri.php:22");
    for (let at = 0; at < 4; at += 1) await tab(true);
    await enter();
    assert.deepEqual(await sorted(), ["count descending"]);
    assert.equal(await focused(), "BUTTON Count");
  },

  async "themes: the system's, then the reader's choice"() {
    await size(1440, 900);
    const file = report("theme", ["--lang", "en", "--compare", "15:00", SAMPLE]);
    const choose = (value) =>
      inPage((value) => {
        const select = document.getElementById("theme");
        select.value = value;
        select.dispatchEvent(new Event("change"));
      }, value);
    // Dark from the start, whatever the system has
    for (const [scheme, own] of [["light", LIGHT], ["dark", DARK]]) {
      await system(scheme);
      await open(file);
      assert.equal(await background(), DARK);
      await choose("auto");
      assert.equal(await background(), own);
      await choose("light");
      assert.equal(await background(), LIGHT);
    }
    for (const scheme of ["dark", "light"]) {
      await choose(scheme);
      // A filter that is on has colors of its own; the borders change slowly
      await filters("ERROR", "INFO", "New");
      await filters("ERROR", "CRITICAL");
      await sleep(250);
      await shoot(`theme-${scheme}`);
      // Every text against what is behind it: at least 4.5 to 1
      const weak = await inPage(() => {
        const rgb = (text) => text.match(/[\d.]+/g).map(Number);
        const light = (color) => {
          const [r, g, b] = color.map((part) => (part / 255 <= 0.03928 ? part / 3294.6 : ((part / 255 + 0.055) / 1.055) ** 2.4));
          return 0.2126 * r + 0.7152 * g + 0.0722 * b;
        };
        const behind = (element) => {
          const color = rgb(getComputedStyle(element).backgroundColor);
          return color.length === 4 && color[3] === 0 ? behind(element.parentElement) : color;
        };
        const weak = [];
        for (const element of document.body.querySelectorAll("*")) {
          const own = [...element.childNodes].some((node) => node.nodeType === 3 && node.data.trim());
          if (!own || !element.checkVisibility()) continue;
          const [a, b] = [light(rgb(getComputedStyle(element).color).slice(0, 3)), light(behind(element).slice(0, 3))];
          const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
          if (ratio < 4.5) weak.push(`${element.tagName} ${element.className} ${ratio.toFixed(2)}`);
        }
        // The borders of the controls, the frame of the selected row and the ring of the focus: 3 to 1
        const against = (name, color, element) => {
          const [a, b] = [light(rgb(color).slice(0, 3)), light(behind(element).slice(0, 3))];
          const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
          if (ratio < 3) weak.push(`${name} ${ratio.toFixed(2)}`);
        };
        for (const control of document.querySelectorAll("#search, select, .chips [aria-pressed=true]"))
          against(`border of ${control.id}`, getComputedStyle(control).borderBottomColor, control.parentElement);
        const marked = document.querySelector(".selected");
        against("mark of the selected row", getComputedStyle(marked).boxShadow, marked.closest("tbody"));
        // What is drawn: the numbers in their pills, the lines of the chart, which let a part of
        // the card through, and the tracks of the rows
        const card = behind(document.querySelector(".map"));
        for (const pill of document.querySelectorAll(".water rect")) {
          const [a, b] = [pill.nextElementSibling, pill].map((one) => light(rgb(getComputedStyle(one).fill)));
          const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
          if (ratio < 4.5) weak.push(`number ${getComputedStyle(pill).fill} ${ratio.toFixed(2)}`);
        }
        for (const line of document.querySelectorAll(".water .run")) {
          const { stroke, strokeOpacity } = getComputedStyle(line);
          const mixed = rgb(stroke).map((part, at) => part * strokeOpacity + card[at] * (1 - strokeOpacity));
          against("line", `rgb(${mixed.join(", ")})`, line.closest(".map"));
        }
        for (const track of document.querySelectorAll(".track .run")) {
          if (track.checkVisibility()) against("track", getComputedStyle(track).stroke, track.closest("td"));
        }
        for (const element of document.querySelectorAll("#search, .selected summary, #more button")) {
          if (!element.checkVisibility()) continue;
          element.focus({ focusVisible: true });
          against(`focus of ${element.tagName}`, getComputedStyle(element).outlineColor, element.parentElement);
        }
        return [...new Set(weak)];
      });
      assert.deepEqual(weak, [], scheme);
    }
    await system("light");
  },

  async "filters: levels together, what the comparison found, a part of the time"() {
    await size(1440, 900);
    await open(report("filters", ["--lang", "en", "--all", "--compare", "15:00", SAMPLE]));
    const reset = () => inPage(() => !document.getElementById("reset").disabled);
    const dimmed = () => inPage(() => document.querySelectorAll(".water .off").length);
    assert.deepEqual([await reset(), await dimmed()], [false, 0]);
    // The numbers on the buttons are those of the list
    const all = await rows();
    const named = await inPage(() => [...document.querySelectorAll(".chips [aria-pressed]")].map((chip) => chip.textContent));
    for (const name of ["CRITICAL", "ERROR", "WARNING", "NOTICE", "INFO", "DEBUG"])
      assert.ok(named.includes(`${name} ${all.filter((row) => row.level === name).length}`), named.join());
    assert.ok(named.includes("New 7") && named.includes("Gone 10"), named.join());
    await click('.chips [data-level="5"]');
    await click('.chips [data-level="4"]');
    assert.deepEqual([...new Set((await rows()).map((row) => row.level))], ["CRITICAL", "ERROR"]);
    assert.ok((await reset()) && (await dimmed()) > 0);
    await click('.chips [data-change="0"]');
    assert.equal(await shown(), "Showing 3 / 24 groups");
    await panelOf("/HizSiniri.php:22");
    await shoot("filters");
    await click("#reset");
    assert.equal(await shown(), "Showing 24 / 24 groups");
    assert.deepEqual([await reset(), await dimmed()], [false, 0]);
    assert.equal(await inPage(() => document.activeElement.id), "search");
    // The time: exactly the groups whose first and last record touch it
    await setTime("from", 100);
    await setTime("to", 150);
    const [from, to] = await inPage(() => document.querySelector("#chosen-time b").textContent.split(" – "));
    assert.ok(from > "13:40:00" && from < "13:50:00" && to > "16:00:00" && to < "16:15:00", `${from} ${to}`);
    const touching = all.filter((row) => row.first.slice(11) <= to && row.last.slice(11) >= from).length;
    assert.ok(touching > 0 && touching < 24);
    assert.equal((await rows()).length, touching);
    // The handles stand at the drawn times and cannot pass each other
    await setTime("from", 180);
    assert.equal(await inPage(() => document.getElementById("from").value), "150");
    await shoot("time");
    await click("#reset");
    assert.equal(await inPage(() => document.getElementById("chosen-time").checkVisibility()), false);
    // Without dragging: a press on the scale, and the keyboard
    const [x, y] = await inPage(() => {
      document.querySelector(".range").scrollIntoView({ block: "center" });
      const box = document.querySelector(".range").getBoundingClientRect();
      return [box.x + box.width * 0.25, box.y + box.height / 2];
    });
    for (const type of ["mousePressed", "mouseReleased"])
      await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
    assert.ok(Math.abs((await inPage(() => document.getElementById("from").value)) - 47) <= 1);
    await inPage(() => document.getElementById("to").focus());
    await press("ArrowLeft", 37);
    assert.equal(await inPage(() => document.getElementById("to").value), "199");
    assert.match(await inPage(() => document.getElementById("to").getAttribute("aria-valuetext")), /^18:2\d:\d\d$/);
    await click("#reset");
  },
  async "from group to group with the keyboard, and one group as text"() {
    await size(1440, 900);
    await open(report("copy", ["--lang", "en", "--all", SAMPLE]));
    await press("k", 75, undefined, 2);
    assert.equal(await inPage(() => document.activeElement.id), "search");
    await send("Input.insertText", { text: "null" });
    await sleep(250);
    await press("ArrowDown", 40);
    await panelOf("/KategoriController.php:54");
    await press("ArrowDown", 40);
    await panelOf("/UrunController.php:72");
    await press("ArrowDown", 40);
    await panelOf("/UrunController.php:72");
    await press("ArrowUp", 38);
    await panelOf("/KategoriController.php:54");
    await press("k", 75, undefined, 2);
    await press("Escape", 27);
    assert.equal(await shown(), "Showing 24 / 24 groups");
    await click("#next");
    await panelOf("not found in application code");
    await click("#previous");
    await panelOf("/KategoriController.php:54");
    await click("#previous");
    await click("#previous");
    const copied = async (selector) => {
      await inPage(() => {
        window.copied = null;
        navigator.clipboard.writeText = async (text) => void (window.copied = text);
      });
      await click(selector);
      await sleep(50);
      assert.equal(await inPage((selector) => document.querySelector(selector).innerText.trim(), selector), "Copied");
      return inPage(() => window.copied);
    };
    const expected = [
      '[ERROR] Undefined array key "kargo_ucreti"',
      "Count: 4",
      "Exception: ErrorException",
      "File: app/Services/SepetHesaplayici.php:88",
      "Function: App\\Services\\SepetHesaplayici->toplam",
      "First: 2026-10-24 15:02:11",
      "Last: 2026-10-24 16:58:12",
    ].join("\n");
    await choose("kargo_ucreti");
    assert.equal(await copied("#panel .copy"), expected);
    // On a small screen the button is in the opened row, ready also right after the other one was used
    await size(390, 844);
    await sleep(100);
    assert.equal(await inPage(() => document.querySelector("details[open] .copy").innerText.trim()), "Copy");
    assert.equal(await copied("details[open] .copy"), expected);
    await size(1440, 900);
  },
  async "what the parts of the report say about one group is together in its details"() {
    await size(1440, 900);
    await system("light");
    const options = ["--lang", "en", "--all", "--compare", "15:00", "--spikes", "10"];
    await open(report("known", [...options, SAMPLE]));
    await choose("cURL");
    await panelOf("/OdemeServisi.php:64");
    const known = await inPage(() => {
      const title = document.querySelector("#panel .known");
      return [title.textContent, ...[...title.nextElementSibling.querySelectorAll("dt")].map((name) => name.textContent)];
    });
    assert.deepEqual(known, ["What is known", "Previous exception", "Comparison", "Spike", "Users"]);
    const { facts } = await panel();
    assert.equal(facts["Previous exception"], "ConnectException (CurlFactory.php:275)");
    assert.equal(facts.Spike, "6 records in 16:10–16:20; strong");
    await inPage(() => document.querySelector("#panel .known").scrollIntoView());
    await shoot("known");
    // One finding is not a collection
    await choose("Redis");
    assert.equal(await inPage(() => document.querySelectorAll("#panel .known").length), 0);
    // In the row of a small screen it is the same
    await choose("cURL");
    await size(390, 844);
    await sleep(100);
    await inPage(() => document.querySelector("details[open] .known").scrollIntoView());
    await shoot("known-390");
    assert.match(await inPage(() => document.querySelector("#group-table details[open] .known + dl").textContent), /^Previous exception/);
    await size(1440, 900);
  },

  async "narrow and wide screens, long text, no location"() {
    const long = "select `a` from `" + "very_long_table_name_".repeat(30) + "` where x = 👩‍💻 " + "word ".repeat(80);
    const log =
      `[2026-10-24 10:00:00] local.ERROR: ${long}\n` +
      `[2026-10-25 10:00:01] local.ERROR: Deep {"exception":"[object] (RuntimeException(code: 0): Deep at /var/www/shop/app/${"Deep/".repeat(30)}File.php:1)\n[stacktrace]\n#0 /var/www/shop/vendor/laravel/a.php(1): x()\n"}\n`;
    const files = [
      report("long", ["--lang", "tr", "--spikes", "1", "--compare", "2026-10-25"], log),
      report("small", ["--lang", "tr", "--all", "--compare", "15:00", SAMPLE]),
      report("spike", ["--lang", "en", "--spikes", "10", SAMPLE]),
      report("empty", ["--lang", "tr"], ""),
      report("no-match", ["--lang", "en", "--level", "emergency", SAMPLE]),
    ];
    for (const [width, height] of [[1440, 900], [1024, 768], [720, 450], [390, 844], [320, 700]]) {
      await size(width, height);
      for (const file of files) {
        await open(file);
        assert.ok((await overflow()) <= 0, `${file} ${width}`);
        await inPage(() => document.querySelectorAll("details").forEach((details) => (details.open = true)));
        assert.ok((await overflow()) <= 0, `${file} ${width}, open`);
        await shoot(`${file.split(/[\\/]/).pop().replace(".html", "")}-${width}`);
      }
    }
    // On a phone the pattern is read without moving the table
    for (const width of [320, 390]) {
      await size(width, 844);
      await open(files[1]);
      const cut = await inPage(() => {
        const right = document.querySelector("#group-table").parentElement.getBoundingClientRect().right;
        document.querySelectorAll("#group-table details").forEach((details) => (details.open = true));
        return [...document.querySelectorAll("#group-table :is(code, dd)")].filter((one) => one.getBoundingClientRect().right > right).length;
      });
      assert.equal(cut, 0, `${width}`);
      await open(files[1]);
    }
    await inPage(() => document.getElementById("groups")?.scrollIntoView() ?? document.querySelector(".section").scrollIntoView());
    await shoot("phone-groups");
    await size(1440, 900);
  },

  async "log text does not become part of the page"() {
    const nasty = `</code></script><script>window.hit=true</script><img src=x onerror=window.hit=true><b>bold</b> "q" 'a' &lt;`;
    await open(report("nasty", ["--lang", "en", "--compare", "10:00:01"], `[2026-10-24 10:00:00] local.ERROR: ${nasty}\n[2026-10-24 10:00:01] local.INFO: x\n`));
    await sleep(100);
    assert.equal(await inPage(() => window.hit), undefined);
    assert.equal(await inPage(() => document.querySelectorAll("img, code b, script:not(:last-child)").length), 0);
    assert.equal((await rows())[0].pattern, nasty);
    assert.equal((await panel()).pattern, nasty);
    assert.equal(await inPage(() => document.querySelectorAll("#panel-body :not(p, span, code, i, dl, dt, dd, div, wbr)").length), 0);
    // Even markup that got in could not run: the policy allows one script
    await inPage(() => {
      const script = document.createElement("script");
      script.textContent = "window.hit = true";
      document.body.append(script);
    });
    assert.equal(await inPage(() => window.hit), undefined);
    assert.ok(problems.length > 0 && problems.every((problem) => problem.includes("Content Security Policy")), problems.join("\n"));
    problems.length = 0;
  },

  async "without JavaScript everything can be read and no dead control is shown"() {
    const file = report("plain", ["--lang", "en", "--all", "--compare", "15:00", SAMPLE]);
    await send("Emulation.setScriptExecutionDisabled", { value: true });
    await open(file);
    await shoot("no-javascript");
    // The protocol's own evaluation still works
    const visible = await inPage(() => [...document.querySelectorAll("input, select, button")].filter((control) => control.checkVisibility()).length);
    assert.equal(visible, 0);
    assert.equal(await panel(), null);
    assert.equal((await rows()).length, 24);
    await click("#comparison summary");
    assert.equal(await inPage(() => document.querySelector("#comparison details").open), true);
    await send("Emulation.setScriptExecutionDisabled", { value: false });
  },

  async "print: light, without controls, with the number of rows"() {
    await system("dark");
    await open(report("print", ["--lang", "en", "--all", SAMPLE]));
    await search("null");
    await choose("UrunController");
    await system("dark", "print");
    await sleep(50);
    // The details the reader chose are in their row again, the panel is not on the paper
    assert.equal(await panel(), null);
    assert.match(await inPage(() => document.querySelector("#group-table details[open]").textContent), /UrunController\.php:72/);
    assert.equal(await background(), "rgb(255, 255, 255)");
    const controls = await inPage(() => [...document.querySelectorAll("input, select, .rail")].filter((one) => one.checkVisibility()).length);
    assert.equal(controls, 0);
    assert.ok(await inPage(() => document.querySelector('[role="status"]').checkVisibility()));
    assert.equal(await shown(), "Showing 2 / 24 groups");
    if (shots) {
      const { data } = await send("Page.printToPDF", { printBackground: false });
      writeFileSync(join(shots, "print.pdf"), Buffer.from(data, "base64"));
    }
    await system("light");
  },

  async "nothing but the files was asked for and nothing went wrong"() {
    assert.deepEqual(requests.filter((url) => !/^(file:|about:blank)/.test(url)), []);
    assert.ok(requests.every((url) => url.startsWith("about:") || url.endsWith(".html")), requests.join("\n"));
    assert.deepEqual(problems, []);
  },
};

let failed = 0;
for (const [name, test] of Object.entries(tests)) {
  try {
    await test();
    console.log(`ok      ${name}`);
  } catch (error) {
    failed += 1;
    console.log(`FAILED  ${name}\n${error.stack}`);
  }
}
await send("Browser.close").catch(() => {});
chrome.kill();
await sleep(300);
rmSync(directory, { recursive: true, force: true, maxRetries: 5 });
console.log(failed === 0 ? `${Object.keys(tests).length} passed` : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
