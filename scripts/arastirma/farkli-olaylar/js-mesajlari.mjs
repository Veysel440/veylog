// JavaScript kaynak kodundaki hata ve log mesajlarını çıkarır; çıktısı php-mesajlari.php'ninki gibidir. Dosyalar
// çalıştırılmaz, yalnızca okunur.
//
//     node js-mesajlari.mjs <kök klasör> > sablonlar.json
import { readdirSync, readFileSync, writeSync } from 'node:fs';
import { join, relative } from 'node:path';

const kok = process.argv[2];
const dosyalar = [];
(function gez(d) {
  for (const g of readdirSync(d, { withFileTypes: true })) {
    if (g.isDirectory()) {
      if (!/^(tests?|__tests__|docs?|examples?|fixtures|man|bench(mark)?)$/i.test(g.name)) gez(join(d, g.name));
    } else if (/\.(c|m)?js$/.test(g.name) && !/\.min\./.test(g.name)) dosyalar.push(join(d, g.name));
  }
})(kok);
dosyalar.sort();

// s[i] bir tırnak: metnin parçaları ve sonrasındaki yer
function dizgi(s, i) {
  const q = s[i];
  const parcalar = [];
  let metin = '';
  for (i++; i < s.length && s[i] !== q; i++) {
    if (s[i] === '\\') {
      i++;
      metin += { n: '\n', t: '\t', r: '\r' }[s[i]] ?? s[i];
    } else if (q === '`' && s[i] === '$' && s[i + 1] === '{') {
      const son = kapanis(s, i + 1);
      if (son < 0) return null;
      parcalar.push(metin, { ad: ad(s.slice(i + 2, son)), tur: '%s' });
      metin = '';
      i = son;
    } else if (q !== '`' && s[i] === '\n') return null;
    else metin += s[i];
  }
  parcalar.push(metin);
  return [parcalar, i + 1];
}
// s[i] bir açan ayraç: kapananının yeri
function kapanis(s, i) {
  let derinlik = 0;
  for (; i < s.length; i++) {
    if ('"\'`'.includes(s[i])) {
      const d = dizgi(s, i);
      if (!d) return -1;
      i = d[1] - 1;
    } else if ('([{'.includes(s[i])) derinlik++;
    else if (')]}'.includes(s[i]) && --derinlik === 0) return i;
  }
  return -1;
}
function ad(ifade) {
  if (/\.join\(/.test(ifade)) return 'list';
  if (/\.message\b/.test(ifade)) return 'message';
  if (/\.length\b/.test(ifade)) return 'count';
  if (/^typeof\b/.test(ifade.trim())) return 'type';
  return (ifade.match(/[A-Za-z_$][\w$]*/g) ?? []).at(-1) ?? '';
}
/** `'a' + x + \`b ${y}\`` ifadesinin parçaları; koşullu ya da okunamayansa null. */
function sablon(ifade) {
  const parcalar = [];
  let i = 0, kod = '';
  const kodu = () => {
    const k = kod.trim().replace(/^\+|\+$/g, '').trim();
    kod = '';
    if (!k) return true;
    if (/[?]|\|\||&&|=>/.test(k)) return false;
    for (const p of k.split('+')) parcalar.push({ ad: ad(p), tur: '%s' });
    return true;
  };
  while (i < ifade.length) {
    if ('"\'`'.includes(ifade[i]) && !/[([{]/.test(kod)) {
      if (!kodu()) return null;
      const d = dizgi(ifade, i);
      if (!d) return null;
      parcalar.push(...d[0]);
      i = d[1];
    } else kod += ifade[i++];
  }
  return kodu() ? birlestir(parcalar) : null;
}
function birlestir(P) {
  const s = [];
  for (const p of P) {
    if (typeof p === 'string') {
      if (!p) continue;
      if (typeof s.at(-1) === 'string') { s[s.length - 1] += p; continue; }
    }
    s.push(p);
  }
  return s;
}
// En az üç kelimelik, tek satırlık mesajlar
const yeterli = (P) => {
  const t = P.map((p) => (typeof p === 'string' ? p : ' ')).join('');
  return !/[\n\r]/.test(t.trim()) && (t.match(/\p{L}{2,}/gu) ?? []).length >= 3;
};

// Yakalanmayan bir istisna ERROR olarak yazılır, log satırının seviyesi yönteminin adıdır
const SEVIYELER = { error: 'ERROR', warn: 'WARNING', notice: 'NOTICE', info: 'INFO', http: 'DEBUG', verbose: 'DEBUG', silly: 'DEBUG' };

const sonuc = [];
for (const yol of dosyalar) {
  const s = readFileSync(yol, 'utf8');
  for (const m of s.matchAll(/(?:\bnew\s+(\w*Error)|\blog\.(warn|error|info|notice|verbose|http|silly))\s*\(/g)) {
    const ac = m.index + m[0].length - 1;
    const son = kapanis(s, ac);
    if (son < 0) continue;
    // Bağımsız değişkenler
    const hepsi = [];
    let simdiki = '';
    for (let i = ac + 1; i < son; i++) {
      if ('"\'`([{'.includes(s[i])) {
        const bit = '([{'.includes(s[i]) ? kapanis(s, i) + 1 : dizgi(s, i)[1];
        simdiki += s.slice(i, bit);
        i = bit - 1;
      } else if (s[i] === ',') { hepsi.push(simdiki); simdiki = ''; } else simdiki += s[i];
    }
    hepsi.push(simdiki);
    for (const ifade of hepsi.slice(0, 2)) {
      const P = /["'`]/.test(ifade) ? sablon(ifade) : null;
      if (P && yeterli(P)) {
        sonuc.push({ yer: `${relative(kok, yol).replaceAll('\\', '/')}:${s.slice(0, m.index).split('\n').length}`, tur: m[1] ? 'istisna' : 'log', seviye: SEVIYELER[m[2]] ?? 'ERROR', parcalar: P });
        break;
      }
    }
  }
}
writeSync(1, JSON.stringify(sonuc) + '\n');
