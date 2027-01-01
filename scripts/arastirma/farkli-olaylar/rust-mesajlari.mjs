// Rust kaynak kodundaki log satırlarını çıkarır (error!("…", …)); çıktısı php-mesajlari.php'ninki gibidir. Dosyalar
// çalıştırılmaz, yalnızca okunur.
//
//     node rust-mesajlari.mjs <kök klasör> > sablonlar.json
import { readdirSync, readFileSync, writeSync } from 'node:fs';
import { join, relative } from 'node:path';

const kok = process.argv[2];
const SEVIYELER = { error: 'ERROR', warn: 'WARNING', info: 'INFO', debug: 'DEBUG', trace: 'DEBUG' };
const dosyalar = [];
(function gez(d) {
  for (const g of readdirSync(d, { withFileTypes: true })) {
    if (g.isDirectory()) {
      if (!/^(tests?|benches|examples?)$/i.test(g.name)) gez(join(d, g.name));
    } else if (g.name.endsWith('.rs')) dosyalar.push(join(d, g.name));
  }
})(kok);
dosyalar.sort();

const sonuc = [];
for (const yol of dosyalar) {
  const s = readFileSync(yol, 'utf8');
  for (const m of s.matchAll(/\b(trace|debug|info|warn|error)!\s*\(\s*(?:target:\s*[^,]+,\s*)?"((?:[^"\\]|\\[\s\S])*)"/g)) {
    const metin = m[2].replace(/\\\n\s*/g, '').replace(/\\n/g, ' ').replace(/\\(.)/g, '$1');
    const parcalar = [];
    for (const [no, p] of metin.replaceAll('{{', '\u0001').replaceAll('}}', '\u0002').split(/\{([^{}]*)\}/).entries()) {
      if (no % 2) parcalar.push({ ad: p.split(':')[0], tur: '%s' });
      else if (p) parcalar.push(p.replaceAll('\u0001', '{').replaceAll('\u0002', '}'));
    }
    const sabit = parcalar.map((p) => (typeof p === 'string' ? p : ' ')).join('');
    if ((sabit.match(/\p{L}{2,}/gu) ?? []).length >= 3) {
      sonuc.push({ yer: `${relative(kok, yol).replaceAll('\\', '/')}:${s.slice(0, m.index).split('\n').length}`, tur: 'log', seviye: SEVIYELER[m[1]], parcalar });
    }
  }
}
writeSync(1, JSON.stringify(sonuc) + '\n');
