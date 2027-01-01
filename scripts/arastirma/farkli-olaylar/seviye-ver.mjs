// log-uret.mjs'in her kaydı ERROR olan kümelerine rastgele seviye verir; mesajlar aynı kalır.
//
//     node seviye-ver.mjs <kümelerin klasörü> <çıkış> <birden çok seviyeli olayların payı, %> <tohum>
//
// Olayın seviyesi adından ve tohumdan gelir: INFO %40, ERROR %35, WARNING %20, CRITICAL %5. Birden çok seviyeli
// olayın kayıtlarının yaklaşık üçte biri ikinci seviyesindedir.
import { createHash } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
const [, , kok, cikis, pay, tohum] = process.argv;
const sayi = (s) => createHash('sha256').update(`${tohum}|${s}`).digest().readUInt32LE(0) / 2 ** 32;
const seviye = (x) => (x < 0.4 ? 'INFO' : x < 0.75 ? 'ERROR' : x < 0.95 ? 'WARNING' : 'CRITICAL');
for (const ad of readdirSync(kok)) {
  mkdirSync(`${cikis}/${ad}`, { recursive: true });
  for (const d of readdirSync(`${kok}/${ad}`).filter((x) => x.endsWith('.log'))) {
    const log = readFileSync(`${kok}/${ad}/${d}`, 'utf8').split('\n').slice(0, -1);
    const metin = readFileSync(`${kok}/${ad}/${d.replace(/log$/, 'dogru')}`, 'utf8');
    const dogru = metin.split('\n');
    const yeni = log.map((s, i) => {
      const olay = dogru[i], ilk = seviye(sayi(`a|${olay}`));
      let iki = seviye(sayi(`b|${olay}`)); if (iki === ilk) iki = ilk === 'ERROR' ? 'WARNING' : 'ERROR';
      const cok = sayi(`c|${olay}`) * 100 < Number(pay);
      const buldu = s.replace(' production.ERROR: ', ` production.${cok && sayi(`d|${ad}|${d}|${i}`) < 0.33 ? iki : ilk}: `);
      if (!s.includes(' production.ERROR: ')) throw new Error(`${ad}/${d}:${i + 1}`);
      return buldu;
    });
    writeFileSync(`${cikis}/${ad}/${d}`, yeni.join('\n') + '\n');
    writeFileSync(`${cikis}/${ad}/${d.replace(/log$/, 'dogru')}`, metin);
  }
}
