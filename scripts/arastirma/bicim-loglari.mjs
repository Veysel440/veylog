// Biçim önerisinin (src/bicim_onerisi.rs) denendiği yapay loglar: veylog'un tanımadığı 122 satır biçimi ve log olmayan
// 24 dosya türü. Aynı tohum her makinede aynı logu verir. Biçimlerin çoğu bilinen bir yazılımınkine benzetilmiştir; yalnızca
// satırın düzeni alınmıştır, mesajlar burada uydurulur. Çalıştıran betik: bicim-onerisi.mjs

// ---------------------------------------------------------------------------------------------
// Rastgelelik
// ---------------------------------------------------------------------------------------------

export function rastgele(tohum) {
  let a = tohum >>> 0;
  const r = () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  return {
    r,
    tam: (az, cok) => az + Math.floor(r() * (cok - az + 1)),
    sec: (dizi) => dizi[Math.floor(r() * dizi.length)],
    olasi: (p) => r() < p,
  };
}

/** Bir metinden tohum: biçimin adı değişmedikçe logu da değişmez. */
export function tohumla(metin, sayi) {
  let h = 2166136261 ^ sayi;
  for (const harf of metin) h = Math.imul(h ^ harf.codePointAt(0), 16777619);
  return h >>> 0;
}

// ---------------------------------------------------------------------------------------------
// Zamanlar: duvar saati, UTC gibi tutulan milisaniye
// ---------------------------------------------------------------------------------------------

const AY = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const GUN = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const iki = (n) => String(n).padStart(2, '0');
const uc = (n) => String(n).padStart(3, '0');

function parcala(t) {
  const d = new Date(t);
  const H = d.getUTCHours();
  return {
    Y: String(d.getUTCFullYear()), y: iki(d.getUTCFullYear() % 100),
    m: iki(d.getUTCMonth() + 1), n: String(d.getUTCMonth() + 1), M: AY[d.getUTCMonth()],
    d: iki(d.getUTCDate()), j: String(d.getUTCDate()), D: GUN[d.getUTCDay()],
    H: iki(H), G: String(H), h: iki(H % 12 || 12), g: String(H % 12 || 12), A: H < 12 ? 'AM' : 'PM',
    i: iki(d.getUTCMinutes()), s: iki(d.getUTCSeconds()), v: uc(d.getUTCMilliseconds()),
  };
}

/** `27.10.2026 14:03:11` gibi: süslü parantez içindeki harfler alan, ötekiler yazı. */
const zy = (t, kalip) => {
  const p = parcala(t);
  return kalip.replace(/\{([A-Za-z]+)\}/g, (_, harfler) => [...harfler].map((h) => p[h]).join(''));
};
const icZaman = (t) => zy(t, '{Y}-{m}-{d} {H}:{i}:{s}');

/** asctime: tek basamaklı gün boşlukla doldurulur. */
const ctime = (t) => `${zy(t, '{D} {M} ')}${zy(t, '{j}').padStart(2)} ${zy(t, '{H}:{i}:{s} {Y}')}`;
const saniye = (t) => Math.floor(t / 1000);
const rakam = (z, n) => Array.from({ length: n }, () => z.tam(0, 9)).join('');

const AY_TR = ['Ocak', 'Şubat', 'Mart', 'Nisan', 'Mayıs', 'Haziran', 'Temmuz', 'Ağustos', 'Eylül', 'Ekim', 'Kasım', 'Aralık'];
const GUN_TR = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];

// ---------------------------------------------------------------------------------------------
// Kayıtlar: seviye, modül, mesaj, devam satırları
// ---------------------------------------------------------------------------------------------

const MODUL = ['shop.order', 'com.acme.billing.InvoiceService', 'db', 'http', 'shop.cart.CartController',
  'queue', 'o.a.c.core.StandardService', 'auth', 'mailer', 'SparkContext', 'worker'];
const DOSYA = ['server.c', 'pbx.c', 'StorageService.java', 'taskinstance.py', 'gpu_init.cc', 'main.go'];

const MESAJ = {
  DEBUG: [
    (z) => `query took ${z.tam(1, 900)} ms`,
    (z) => `cache miss for key user:${z.tam(1, 99999)}`,
    (z) => `info block ${z.tam(1, 40)} loaded`,
    () => 'entering checkout',
  ],
  INFO: [
    (z) => `Order ${z.tam(1000, 99999)} created for customer ${z.tam(1, 9999)}`,
    (z) => `User ${z.tam(1, 9999)} logged in from 10.0.${z.tam(0, 255)}.${z.tam(1, 254)}`,
    (z) => `GET /api/orders/${z.tam(1, 9999)} 200 ${z.tam(1, 900)}ms`,
    (z) => `Cache warmed: ${z.tam(10, 9000)} keys in ${z.tam(1, 900)} ms`,
    (z) => `Sipariş ${z.tam(1000, 99999)} kaydedildi`,
    (z) => `Connection from 192.168.1.${z.tam(1, 254)}:${z.tam(1025, 65000)} accepted`,
    (z) => `next run at 2026-${iki(z.tam(1, 12))}-${iki(z.tam(1, 28))} 00:00:00`,
    () => 'error count reset to 0',
    () => 'started',
    (z) => `Job SendInvoice:${z.tam(1, 9999)} done`,
  ],
  NOTICE: [(z) => `configuration reloaded by user ${z.tam(1, 99)}`, () => 'shutting down old worker'],
  WARNING: [
    (z) => `slow query: ${z.tam(1000, 9000)} ms`,
    (z) => `retry ${z.tam(1, 5)} of 5 for host api-${z.tam(1, 9)}`,
    (z) => `disk usage at ${z.tam(80, 99)}%`,
    (z) => `Bellek sınırına yaklaşıldı: %${z.tam(80, 99)}`,
  ],
  ERROR: [
    (z) => `Connection refused: 10.0.0.${z.tam(1, 254)}:${z.tam(1025, 9999)}`,
    (z) => `Payment ${z.tam(1, 99999)} failed: card declined`,
    () => 'SQLSTATE[HY000] [2002] No such file or directory',
    () => "Cannot read properties of undefined (reading 'id')",
    (z) => `Dosya açılamadı: /var/data/${z.tam(1, 99)}.csv`,
  ],
  CRITICAL: [
    (z) => `out of memory (allocated ${z.tam(1000000, 99999999)} bytes)`,
    () => 'Database is down',
    () => 'No space left on device',
  ],
};

const DEVAM = {
  java: (z) => ['java.lang.IllegalStateException: bad state',
    ...Array.from({ length: z.tam(3, 20) }, () => `\tat com.acme.shop.${z.sec(['Cart', 'Order', 'Pay'])}.run(${z.sec(['Cart', 'Order', 'Pay'])}.java:${z.tam(10, 900)})`),
    ...(z.olasi(0.4) ? ['Caused by: java.io.IOException: broken pipe', `\t... ${z.tam(3, 40)} more`] : [])],
  php: (z) => ['Stack trace:',
    ...Array.from({ length: z.tam(3, 14) }, (_, i) => `#${i} /var/www/app/Http/${z.sec(['Kernel', 'Order', 'Pay'])}.php(${z.tam(10, 900)}): handle(Object(Request))`),
    '#99 {main}'],
  python: (z) => ['Traceback (most recent call last):',
    ...Array.from({ length: z.tam(1, 6) }, () => [`  File "/srv/app/${z.sec(['views', 'models', 'jobs'])}.py", line ${z.tam(10, 900)}, in run`, '    return self.handle(order)']).flat(),
    'ValueError: invalid literal for int()'],
  sql: (z) => ['SELECT o.id, o.total', '  FROM orders o', ` WHERE o.customer_id = ${z.tam(1, 9999)}`, '   AND o.deleted_at IS NULL'],
  json: (z) => ['{', `  "id": ${z.tam(1, 9999)},`, `  "at": "2026-0${z.tam(1, 9)}-1${z.tam(0, 9)}T0${z.tam(0, 9)}:15:00Z",`, '  "status": "error"', '}'],
  liste: (z) => Array.from({ length: z.tam(2, 6) }, (_, i) => `  - step ${i + 1}: ${z.sec(['ok', 'failed', 'skipped'])}`),
};

const AGIRLIK = { DEBUG: 12, INFO: 58, NOTICE: 3, WARNING: 14, ERROR: 11, CRITICAL: 2 };

function seviyeSec(z, sozcuk) {
  const olanlar = Object.keys(AGIRLIK).filter((s) => sozcuk[s] !== undefined);
  let kalan = z.r() * olanlar.reduce((t, s) => t + AGIRLIK[s], 0);
  for (const s of olanlar) {
    kalan -= AGIRLIK[s];
    if (kalan < 0) return s;
  }
  return olanlar[0];
}

const DAKIKA = 60e3, SAAT = 3600e3, GUNLUK = 86400e3;

/**
 * Bir logun kayıtları ve dosyanın değişme zamanı (okuyanın duvar saatiyle).
 * kosul: { sayi: kayıt sayısı, agirIz: başlıklar seyrek, isciler: birkaç işçinin sırası karışıyor,
 *          zamanlar: başka bir programın kayıtlarının zamanları }
 */
function kayitlar(z, sozcuk, kosul = {}) {
  const sayi = kosul.sayi ?? (z.olasi(0.7) ? z.tam(60, 420) : z.tam(800, 2500));
  const sure = z.sec([15 * DAKIKA, 3 * SAAT, GUNLUK, 4 * GUNLUK, 25 * GUNLUK, 90 * GUNLUK]);
  let t = Date.UTC(2025, 0, 1) + Math.floor(z.r() * 700) * GUNLUK + Math.floor(z.r() * GUNLUK);
  const cokSatirli = kosul.agirIz ? 0.95 : 0.05 + 0.3 * z.r();
  const tur = z.sec(['java', 'php', 'python']);
  const liste = [];
  for (let i = 0; i < sayi; i++) {
    t = kosul.zamanlar ? kosul.zamanlar[i] : t + Math.floor((-Math.log(1 - z.r()) * sure) / sayi);
    const sev = seviyeSec(z, sozcuk);
    const agir = sev === 'ERROR' || sev === 'CRITICAL';
    let devam = z.olasi(agir ? Math.min(0.9, cokSatirli * 2.5) : cokSatirli * 0.5)
      ? DEVAM[agir ? tur : z.sec(['sql', 'json', 'liste'])](z) : [];
    if (kosul.agirIz) devam = [...DEVAM[tur](z), ...DEVAM[tur](z), ...DEVAM[tur](z)];
    liste.push({ t, sev, modul: z.sec(MODUL), dosya: z.sec(DOSYA), no: z.tam(10, 2000), pid: z.tam(100, 32000), mesaj: z.sec(MESAJ[sev])(z), devam });
  }
  // Birkaç işçi aynı dosyaya yazıyor: satırlar yazıldıkları ana göre dizilir, zamanları 20 saniyeye
  // kadar eskidir
  if (kosul.isciler) {
    const yazilis = new Map(liste.map((k) => [k, k.t + z.tam(0, 20000)]));
    liste.sort((a, b) => yazilis.get(a) - yazilis.get(b));
  }
  // Dosya ya yazıldığı yerde okunuyor ya da sonradan kopyalanmış; saat UTC yazılmış olabilir
  const gecikme = z.olasi(0.7) ? z.tam(0, 120) * 1000 : z.tam(1, 200) * GUNLUK;
  const degisme = Math.max(...liste.slice(-50).map((k) => k.t)) + gecikme + (z.olasi(0.4) ? 3 * SAAT : 0);
  return { liste, degisme };
}

// ---------------------------------------------------------------------------------------------
// Satır biçimleri
//
// bas(k, z, s)  satırın mesajdan önceki kısmı; kapat: mesajdan sonraki yazı; mesajAltta: mesaj sonraki satırda, önüne
//               bu konur; ara: arada kalan satırlar
// sozcuk        seviyelerin yazılışı; okunan: programın o adı okuduğu seviye, kaydın kendi seviyesi değilse
// beklenen      'tam': --desen zamanı ve seviyeyi okuyabilir; 'zaman': yalnızca zamanı (seviye yok ya da adı
//               tanınmıyor); 'yok': --desen ile anlatılamaz (yıl ya da gün yok, ay adı Türkçe)
// ters          yeniler üstte; dakika: saniye yazmaz; tekSatir: devam satırı yok
// ---------------------------------------------------------------------------------------------

const BUYUK = { DEBUG: 'DEBUG', INFO: 'INFO', WARNING: 'WARN', ERROR: 'ERROR', CRITICAL: 'FATAL' };
const PYTHON = { DEBUG: 'DEBUG', INFO: 'INFO', WARNING: 'WARNING', ERROR: 'ERROR', CRITICAL: 'CRITICAL' };
const HARF = { DEBUG: 'D', INFO: 'I', WARNING: 'W', ERROR: 'E', CRITICAL: 'F' };
const TURKCE = { DEBUG: 'AYIKLAMA', INFO: 'BİLGİ', WARNING: 'UYARI', ERROR: 'HATA', CRITICAL: 'KRİTİK' };
const YOK = { INFO: '', WARNING: '', ERROR: '' };
const hex = (z, n) => Array.from({ length: n }, () => z.sec([...'0123456789abcdef'])).join('');

/** Kurallar yazılırken kullanılanlar. */
export const ILK = [
  { ad: 'Spark', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{y}/{m}/{d} {H}:{i}:{s}')} ${s} ${k.modul}: ` },
  { ad: 'HDFS', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{ymd} {His}')} ${k.pid} ${s} dfs.${k.modul}: ` },
  { ad: 'HealthApp', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `${zy(k.t, '{Ymd}-{G}:{i}:{s}:{v}')}|Step_LSC|${k.pid}|` },
  { ad: 'log4j DATE', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{d} {M} {Y} {H}:{i}:{s},{v}')} [${z.sec(['main', 'pool-1-thread-3', 'http-nio-8080-exec-7'])}] ${s.padEnd(5)} ${k.modul} - ` },
  { ad: 'splunkd', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{m}-{d}-{Y} {H}:{i}:{s}.{v}')} +0300 ${s.padEnd(5)} ${k.modul} - ` },
  { ad: 'WebSphere', beklenen: 'zaman', sozcuk: { INFO: 'I', WARNING: 'W', ERROR: 'E', CRITICAL: 'F', NOTICE: 'O' },
    bas: (k, z, s) => `[${zy(k.t, '{n}/{j}/{y} {G}:{i}:{s}:{v}')} EET] ${hex(z, 8)} ${k.modul.slice(-13).padEnd(13)} ${s} ` },
  { ad: 'WebLogic', beklenen: 'tam', sozcuk: { DEBUG: 'Debug', INFO: 'Info', NOTICE: 'Notice', WARNING: 'Warning', ERROR: 'Error', CRITICAL: 'Critical' },
    bas: (k, z, s) => `<${zy(k.t, '{M} {j}, {Y} {g}:{i}:{s},{v} {A}')} EET> <${s}> <${z.sec(['Security', 'Deployer', 'JDBC'])}> <BEA-${z.tam(100000, 200000)}> <`, kapat: '> ' },
  { ad: 'Zabbix', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `${String(k.pid).padStart(6)}:${zy(k.t, '{Ymd}:{His}.{v}')} ` },
  { ad: 'MongoDB 4.2', beklenen: 'zaman', sozcuk: HARF,
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}.{v}')}+0300 ${s}  ${z.sec(['NETWORK ', 'STORAGE ', 'COMMAND ', '-       '])} [conn${z.tam(1, 99)}] ` },
  { ad: 'Windows CBS', beklenen: 'tam', sozcuk: { INFO: 'Info', WARNING: 'Warning', ERROR: 'Error' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')}, ${s.padEnd(21)} ${z.sec(['CBS   ', 'CSI   '])} ` },
  { ad: 'Icinga 2', beklenen: 'tam', sozcuk: { DEBUG: 'debug', INFO: 'information', NOTICE: 'notice', WARNING: 'warning', CRITICAL: 'critical' },
    bas: (k, z, s) => `[${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')} +0300] ${s}/${z.sec(['cli', 'ApiListener', 'IdoMysqlConnection'])}: ` },
  { ad: 'Unreal', beklenen: 'tam', sozcuk: { INFO: '', NOTICE: 'Display', WARNING: 'Warning', ERROR: 'Error' }, okunan: { NOTICE: 'INFO' },
    bas: (k, z, s) => `[${zy(k.t, '{Y}.{m}.{d}-{H}.{i}.{s}:{v}')}][${String(z.tam(0, 999)).padStart(3)}]${z.sec(['LogTemp', 'LogNet', 'LogInit'])}: ${s ? s + ': ' : ''}` },
  { ad: 'MySQL 5.5', beklenen: 'tam', sozcuk: { INFO: 'Note', WARNING: 'Warning', ERROR: 'ERROR' },
    bas: (k, z, s) => `${zy(k.t, '{ymd} {G}').replace(/ (\d)$/, '  $1')}:${zy(k.t, '{i}:{s}')} [${s}] ` },
  { ad: 'Nokta tarihli', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{d}.{m}.{Y} {H}:{i}:{s}')} ${s} ` },
  { ad: '.NET en-US', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{n}/{j}/{Y} {g}:{i}:{s} {A}')} [${s}] ` },
  { ad: 'Cassandra', beklenen: 'tam', sozcuk: { DEBUG: 'DEBUG', INFO: 'INFO', WARNING: 'WARN', ERROR: 'ERROR' },
    bas: (k, z, s) => `${s.padEnd(5)} [${z.sec(['main', 'ReadStage-2', 'GossipStage:1', 'CompactionExecutor:12'])}] ${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s},{v}')} ${k.dosya}:${k.no} - ` },
  { ad: 'Airflow', beklenen: 'tam', sozcuk: PYTHON,
    bas: (k, z, s) => `[${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}.{v}')}+0000] {${k.dosya}:${k.no}} ${s} - ` },
  { ad: 'Türkçe seviyeli', beklenen: 'zaman', sozcuk: TURKCE,
    bas: (k, z, s) => `${zy(k.t, '{d}.{m}.{Y} {H}:{i}:{s}')} [${s}] ` },
  { ad: 'CSV tırnaklı', beklenen: 'tam', sozcuk: BUYUK, kapat: '"',
    bas: (k, z, s) => `"${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')}","${s}","${k.modul}","` },
  { ad: 'Unix saniyesi', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${Math.floor(k.t / 1000)}.${zy(k.t, '{v}')} ${s} ` },
  { ad: 'PostgreSQL (Debian)', beklenen: 'tam', sozcuk: { INFO: 'LOG', WARNING: 'WARNING', ERROR: 'ERROR', CRITICAL: 'FATAL', NOTICE: 'STATEMENT' }, okunan: { NOTICE: 'INFO' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')} +03 [${k.pid}] ${k.pid % 5 ? 'app@shop ' : ''}${s}:  ` },
  { ad: 'Ad önde (Python)', beklenen: 'tam', sozcuk: PYTHON,
    bas: (k, z, s) => `${k.modul} ${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s},{v}')} ${s} ` },
  { ad: 'Dik çizgili, zaman üçüncü', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${s} | ${k.modul} | ${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')} | ` },
  { ad: 'Proxifier', beklenen: 'yok', sozcuk: YOK,
    bas: (k, z) => `[${zy(k.t, '{m}.{d} {H}:{i}:{s}')}] ${z.sec(['chrome.exe', 'git.exe', 'QQ.exe'])} - ` },
  { ad: 'Minecraft', beklenen: 'yok', sozcuk: BUYUK,
    bas: (k, z, s) => `[${zy(k.t, '{H}:{i}:{s}')}] [${z.sec(['Server thread', 'Worker-Main-3', 'main'])}/${s}]: ` },
  { ad: 'Zamansız', beklenen: 'yok', sozcuk: BUYUK,
    bas: (k, z, s) => `${s}: ${k.modul}: ` },
  { ad: 'Samba', beklenen: 'zaman', sozcuk: YOK, mesajAltta: '  ',
    bas: (k, z) => `[${zy(k.t, '{Y}/{m}/{d} {H}:{i}:{s}.{v}')}456, ${String(z.tam(0, 3)).padStart(2)}] ../source3/smbd/${k.dosya}:${k.no}(${z.sec(['main', 'open_socket', 'reply_negprot'])})` },
  { ad: 'Asterisk', beklenen: 'tam', sozcuk: { DEBUG: 'DEBUG', NOTICE: 'NOTICE', INFO: 'VERBOSE', WARNING: 'WARNING', ERROR: 'ERROR' }, okunan: { INFO: 'DEBUG' },
    bas: (k, z, s) => `[${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')}] ${s}[${k.pid}]${z.olasi(0.4) ? `[C-${hex(z, 8)}]` : ''} ${k.dosya}: ` },
  { ad: 'Yalnız zaman', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `[${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')}] ` },
  { ad: 'Exim', beklenen: 'zaman', sozcuk: YOK,
    bas: (k, z) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')} 1${hex(z, 5)}-00${hex(z, 4)}-${hex(z, 2)} ${z.sec(['<=', '=>', '**', '=='])} ` },
  { ad: 'Noktalı virgüllü', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')};${s};${k.modul};` },
  { ad: 'Anahtar sözcüklü', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `Time: ${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')} Level: ${s} Message: ` },
  { ad: 'Reporting Services', beklenen: 'tam', sozcuk: { DEBUG: 'v VERBOSE', INFO: 'i INFO', WARNING: 'w WARN', ERROR: 'e ERROR' },
    bas: (k, z, s) => `${z.sec(['library', 'webserver', 'ui'])}!ReportServer_0-1!${hex(z, 3)}!${zy(k.t, '{m}/{d}/{Y}-{H}:{i}:{s}')}:: ${s}: ` },
  { ad: 'PrestaShop', beklenen: 'tam', sozcuk: { DEBUG: 'DEBUG', INFO: 'INFO', WARNING: 'WARNING', ERROR: 'ERROR' },
    bas: (k, z, s) => `*${s}* \t${zy(k.t, '{Y}/{m}/{d} - {H}:{i}:{s}')}: ` },
];

/** Kurallardan sonra denenenler. Bunlarda görülen iki hata düzeltildi; o yüzden artık bağımsız bir sınama değildir. */
export const IKINCI = [
  { ad: 'Tornado', beklenen: 'zaman', sozcuk: { ...HARF, CRITICAL: 'C' },
    bas: (k, z, s) => `[${s} ${zy(k.t, '{ymd} {H}:{i}:{s}')} ${z.sec(['web', 'ioloop', 'httputil'])}:${k.no}] ` },
  { ad: 'vsftpd (ctime)', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `${zy(k.t, '{D} {M} ')}${zy(k.t, '{j}').padStart(2)} ${zy(k.t, '{H}:{i}:{s} {Y}')} [pid ${k.pid}] ` },
  { ad: 'ClamAV', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `${zy(k.t, '{D} {M} ')}${zy(k.t, '{j}').padStart(2)} ${zy(k.t, '{H}:{i}:{s} {Y}')} -> ` },
  { ad: 'db2diag', beklenen: 'tam', sozcuk: { INFO: 'Info', WARNING: 'Warning', ERROR: 'Error', CRITICAL: 'Severe' }, okunan: { CRITICAL: 'ERROR' }, mesajAltta: 'MESSAGE : ',
    ara: (k) => [`PID     : ${k.pid}                 TID : ${k.no}`, 'INSTANCE: db2inst1             NODE : 000'],
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d}-{H}.{i}.{s}.{v}')}456+180 I${z.tam(1000, 99999)}E${z.tam(100, 999)}            LEVEL: ${s}` },
  { ad: 'RabbitMQ eski', beklenen: 'tam', sozcuk: { INFO: 'INFO', WARNING: 'WARNING', ERROR: 'ERROR' }, mesajAltta: '',
    bas: (k, z, s) => `=${s} REPORT==== ${zy(k.t, '{j}-{M}-{Y}::{H}:{i}:{s}')} ===` },
  { ad: 'Nagios', beklenen: 'zaman', sozcuk: YOK,
    bas: (k, z) => `[${Math.floor(k.t / 1000)}] ${z.sec(['SERVICE ALERT: ', 'EXTERNAL COMMAND: ', ''])}` },
  { ad: 'Unix milisaniyesi', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${Math.floor(k.t)} [${s}] ` },
  { ad: 'Puppet', beklenen: 'tam', sozcuk: { DEBUG: 'debug', INFO: 'info', NOTICE: 'notice', WARNING: 'warning', ERROR: 'err', CRITICAL: 'crit' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')} +0300 ${z.sec(['Puppet', '/Stage[main]/Ntp/Service[ntpd]/ensure'])} (${s}): ` },
  { ad: 'macOS birleşik günlük', beklenen: 'tam', sozcuk: { DEBUG: 'Debug', INFO: 'Info', NOTICE: 'Default', ERROR: 'Error' }, okunan: { NOTICE: 'INFO' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')}456+0300 0x${hex(z, 6).padEnd(8)} ${s.padEnd(11)} 0x0                  ${String(k.pid).padEnd(6)} 0    ${z.sec(['kernel', 'myapp', 'mDNSResponder'])}: ` },
  { ad: 'Ansible', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s},{v}')} p=${k.pid} u=deploy n=ansible | ` },
  { ad: 'uWSGI', beklenen: 'zaman', sozcuk: YOK,
    bas: (k, z) => `[pid: ${k.pid}|app: 0|req: ${z.tam(1, 99)}/${z.tam(1, 999)}] 10.0.0.${z.tam(1, 254)} () {${z.tam(20, 50)} vars in ${z.tam(300, 900)} bytes} [${zy(k.t, '{D} {M} ')}${zy(k.t, '{j}').padStart(2)} ${zy(k.t, '{H}:{i}:{s} {Y}')}] ` },
  { ad: 'Twisted', beklenen: 'zaman', sozcuk: YOK,
    bas: (k, z) => `${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}')}+0300 [${z.sec(['-', 'HTTPChannel,0,10.0.0.1', 'twisted.web.server.Site'])}] ` },
  { ad: 'Drupal syslog satırı', beklenen: 'zaman', sozcuk: YOK,
    bas: (k, z) => `https://example.test|${Math.floor(k.t / 1000)}|${z.sec(['php', 'cron', 'user'])}|127.0.0.1|https://example.test/node/${z.tam(1, 99)}||${z.tam(0, 40)}||` },
  { ad: 'Windows olay CSV (yeniden eskiye)', beklenen: 'tam', ters: true, sozcuk: { INFO: 'Information', WARNING: 'Warning', ERROR: 'Error', CRITICAL: 'Critical' },
    bas: (k, z, s) => `${s},${zy(k.t, '{n}/{j}/{Y} {g}:{i}:{s} {A}')},${z.sec(['Service Control Manager', 'Application Error', 'Disk'])},${z.tam(1, 7040)},${z.sec(['None', '(100)'])},` },
  { ad: 'glog (yıllı)', beklenen: 'zaman', sozcuk: { INFO: 'I', WARNING: 'W', ERROR: 'E', CRITICAL: 'F' },
    bas: (k, z, s) => `${s}${zy(k.t, '{Ymd} {H}:{i}:{s}.{v}')}456 ${String(k.pid).padStart(5)} ${k.dosya}:${k.no}] ` },
  { ad: 'Bitişik ISO', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{Ymd}T{His}.{v}')}Z ${s} ` },
  { ad: 'Dakikaya kadar', beklenen: 'tam', dakika: true, sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}')} ${s} ` },
  { ad: 'NATS', beklenen: 'tam', sozcuk: { DEBUG: 'DBG', INFO: 'INF', WARNING: 'WRN', ERROR: 'ERR', CRITICAL: 'FTL' },
    bas: (k, z, s) => `[${k.pid}] ${zy(k.t, '{Y}/{m}/{d} {H}:{i}:{s}.{v}')}456 [${s}] ` },
  { ad: 'OpenStack (dosya adlı)', beklenen: 'tam', sozcuk: PYTHON,
    bas: (k, z, s) => `nova-${z.sec(['api', 'compute'])}.log.1.2025-01-0${k.pid % 2 ? 1 : 2}_13:53:08 ${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')} ${k.pid} ${s} nova.osapi_compute.wsgi.server [req-${hex(z, 8)}-${hex(z, 4)}] ` },
  { ad: 'BGL', beklenen: 'tam', sozcuk: { INFO: 'INFO', WARNING: 'WARNING', ERROR: 'ERROR', CRITICAL: 'FATAL' },
    bas: (k, z, s) => { const y = `R${iki(z.tam(0, 63))}-M${z.tam(0, 1)}-N${z.tam(0, 9)}-C:J12-U11`; return `${z.sec(['-', '-', '-', 'KERNDTLB'])} ${Math.floor(k.t / 1000)} ${zy(k.t, '{Y}.{m}.{d}')} ${y} ${zy(k.t, '{Y}-{m}-{d}-{H}.{i}.{s}.{v}')}456 ${y} RAS ${z.sec(['KERNEL', 'APP'])} ${s} `; } },
  { ad: 'Chromium', beklenen: 'yok', sozcuk: { INFO: 'INFO', WARNING: 'WARNING', ERROR: 'ERROR', CRITICAL: 'FATAL' },
    bas: (k, z, s) => `[${k.pid}:${k.pid + 7}:${zy(k.t, '{m}{d}/{His}.{v}')}456:${s}:${k.dosya}(${k.no})] ` },
  { ad: 'CUPS', beklenen: 'zaman', sozcuk: { ...HARF, CRITICAL: 'X' },
    bas: (k, z, s) => `${s} [${zy(k.t, '{d}/{M}/{Y}:{H}:{i}:{s}')} +0300] ` },
  { ad: 'Betik, Türkçe, dakikalı', beklenen: 'zaman', dakika: true, sozcuk: TURKCE,
    bas: (k, z, s) => `[${zy(k.t, '{d}/{m}/{Y} {H}:{i}')}] ${s} - ` },
  { ad: 'Tireli gün-ay, 12 saat', beklenen: 'tam', sozcuk: PYTHON,
    bas: (k, z, s) => `${zy(k.t, '{d}-{m}-{Y} {h}:{i}:{s} {A}')} | ${s} | ${k.modul} | ` },
  { ad: 'NestJS', beklenen: 'tam', sozcuk: { DEBUG: 'DEBUG', INFO: 'LOG', WARNING: 'WARN', ERROR: 'ERROR' },
    bas: (k, z, s) => `[Nest] ${k.pid}  - ${zy(k.t, '{m}/{d}/{Y}, {g}:{i}:{s} {A}')} ${s.padStart(7)} [${z.sec(['InstanceLoader', 'RoutesResolver', 'OrdersService'])}] ` },
  { ad: 'Phalcon', beklenen: 'tam', sozcuk: PYTHON,
    bas: (k, z, s) => `[${zy(k.t, '{D}, {d} {M} {y} {H}:{i}:{s}')} +0300][${s}] ` },
  { ad: 'TYPO3', beklenen: 'tam', sozcuk: PYTHON,
    bas: (k, z, s) => `${zy(k.t, '{D}, {d} {M} {Y} {H}:{i}:{s}')} +0300 [${s}] request="${hex(z, 13)}" component="TYPO3.CMS.Core.${z.sec(['Error', 'Cache', 'Mail'])}": ` },
  { ad: 'IBM MQ', beklenen: 'zaman', sozcuk: YOK, mesajAltta: 'AMQ5051I: ',
    bas: (k, z) => `${zy(k.t, '{m}/{d}/{Y} {h}:{i}:{s} {A}')} - Process(${k.pid}.1) User(mqm) Program(${z.sec(['amqzmuc0', 'amqzxma0', 'runmqlsr'])})` },
  { ad: 'HTCondor', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `${zy(k.t, '{m}/{d}/{y} {H}:{i}:{s}')} (pid:${k.pid}) ` },
  { ad: 'Suricata fast', beklenen: 'zaman', sozcuk: YOK,
    bas: (k, z) => `${zy(k.t, '{m}/{d}/{Y}-{H}:{i}:{s}.{v}')}456  [**] [1:${z.tam(2000000, 2030000)}:${z.tam(1, 9)}] ` },
  { ad: 'SLURM', beklenen: 'tam', sozcuk: { DEBUG: 'debug', INFO: '', ERROR: 'error', CRITICAL: 'fatal' },
    bas: (k, z, s) => `[${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}.{v}')}] ${s ? s + ': ' : ''}` },
  { ad: 'Tarantool', beklenen: 'zaman', sozcuk: { ...HARF, CRITICAL: 'C' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')} [${k.pid}] ${z.sec(['main/101/interactive', 'iproto', 'main/105/console/unix/:'])} ${s}> ` },
  { ad: 'SharePoint ULS', beklenen: 'zaman', sozcuk: { DEBUG: 'Verbose', INFO: 'Medium', WARNING: 'High', ERROR: 'Unexpected', CRITICAL: 'Critical' },
    bas: (k, z, s) => `${zy(k.t, '{m}/{d}/{Y} {H}:{i}:{s}')}.${iki(z.tam(0, 99))} \tw3wp.exe (0x${hex(z, 4)})  \t0x${hex(z, 4)}\tSharePoint Foundation  \t${z.sec(['Monitoring', 'General', 'Database'])}  \t${hex(z, 4)}\t${s}  \t` },
  { ad: 'Windows DHCP', beklenen: 'zaman', sozcuk: YOK,
    bas: (k, z) => `${z.sec([10, 11, 12, 30, 31])},${zy(k.t, '{m}/{d}/{y},{H}:{i}:{s}')},${z.sec(['Assign', 'Renew', 'Release'])},10.0.0.${z.tam(1, 254)},` },
  { ad: 'JSON, bilinmeyen adlar', beklenen: 'tam', sozcuk: BUYUK, tekSatir: true, kapat: '"}',
    bas: (k, z, s) => `{"zaman":"${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')}","seviye":"${s}","mesaj":"` },
  { ad: 'PostgreSQL csvlog', beklenen: 'tam', sozcuk: { INFO: 'LOG', WARNING: 'WARNING', ERROR: 'ERROR', CRITICAL: 'FATAL' }, kapat: '",,,,,,,,,"psql"',
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')} +03,"app","shop",${k.pid},"10.0.0.5:${z.tam(1025, 65000)}",${hex(z, 8)}.${hex(z, 3)},${z.tam(1, 99)},"${z.sec(['SELECT', 'INSERT', 'idle'])}",${zy(k.t - 60000, '{Y}-{m}-{d} {H}:{i}:{s}')} +03,${z.tam(1, 9)}/${z.tam(1, 999)},0,${s},${z.sec(['42P01', '00000', '23505'])},"` },
  { ad: 'Sybase', beklenen: 'zaman', sozcuk: YOK,
    bas: (k, z) => `00:000${z.tam(0, 9)}:00000:000${iki(z.tam(0, 99))}:${zy(k.t, '{Y}/{m}/{d} {H}:{i}:{s}')}.${iki(z.tam(0, 99))} ${z.sec(['server ', 'kernel '])} ` },
  { ad: 'Mailman', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `${zy(k.t, '{M} {d} {H}:{i}:{s} {Y}')} (${k.pid}) ` },
  { ad: 'Windows Installer', beklenen: 'yok', sozcuk: YOK,
    bas: (k, z) => `MSI (${z.sec(['s', 'c'])}) (${hex(z, 2).toUpperCase()}:${hex(z, 2).toUpperCase()}) [${zy(k.t, '{H}:{i}:{s}:{v}')}]: ` },
  { ad: 'dmesg (açılıştan beri)', beklenen: 'yok', sozcuk: YOK,
    bas: (k) => `[${String(Math.floor((k.t / 1000) % 1000000)).padStart(5)}.${zy(k.t, '{v}')}901] ` },
  { ad: 'logcat -v time', beklenen: 'yok', sozcuk: HARF,
    bas: (k, z, s) => `${zy(k.t, '{m}-{d} {H}:{i}:{s}.{v}')} ${s}/${z.sec(['ActivityManager', 'AndroidRuntime', 'Shop'])}(${String(k.pid).padStart(5)}): ` },
  { ad: 'SCCM', beklenen: 'yok', sozcuk: YOK, tekSatir: true, kapat: (k) => `]LOG]!><time="${zy(k.t, '{H}:{i}:{s}.{v}')}+180" date="${zy(k.t, '{m}-{d}-{Y}')}" component="UpdatesAgent" context="" type="1" thread="${k.no}" file="updates.cpp:12">`,
    bas: () => '<![LOG[' },
  { ad: 'Alt çizgili tarih', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{Y}_{m}_{d} {H}-{i}-{s}')} [order-service] <${s}> ` },
  { ad: 'Saat önce, tarih sonra', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `(${zy(k.t, '{H}:{i}:{s} {d}.{m}.{y}')}) ${s}: ` },
  { ad: 'Bitişik 14 rakam', beklenen: 'tam', sozcuk: { DEBUG: 'DBG', INFO: 'INF', WARNING: 'WRN', ERROR: 'ERR' },
    bas: (k, z, s) => `${s}|${zy(k.t, '{YmdHis}')}|${k.modul}|` },
  { ad: 'FortiGate', beklenen: 'tam', sozcuk: { INFO: 'information', NOTICE: 'notice', WARNING: 'warning', ERROR: 'error', CRITICAL: 'critical' }, tekSatir: true, kapat: '"',
    bas: (k, z, s) => `date=${zy(k.t, '{Y}-{m}-{d} time={H}:{i}:{s}')} devname="FG100" logid="0100032001" type="event" level="${s}" vd="root" msg="` },
  { ad: 'VMware', beklenen: 'zaman', sozcuk: { INFO: 'I125', WARNING: 'W115', ERROR: 'E105' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}.{v}')}Z| ${z.sec(['vmx', 'vcpu-0', 'mks'])}| ${s}: ` },
  { ad: 'Firebird', beklenen: 'zaman', sozcuk: YOK, mesajAltta: '\t',
    bas: (k) => `DBHOST\t${zy(k.t, '{D} {M} ')}${zy(k.t, '{j}').padStart(2)} ${zy(k.t, '{H}:{i}:{s} {Y}')}` },
];

/** Kurallar bittikten sonra ayrıca hazırlanan ve bir kez çalıştırılanlar. */
export const SON = [
  // kaynak: https://bind9.readthedocs.io/en/latest/reference.html
  { ad: 'BIND', beklenen: 'tam', sozcuk: { INFO: 'info', NOTICE: 'notice', WARNING: 'warning', ERROR: 'error', CRITICAL: 'critical' },
    bas: (k, z, s) => `${zy(k.t, '{d}-{M}-{Y} {H}:{i}:{s}.{v}')} ${z.sec(['general', 'lame-servers', 'xfer-in', 'security', 'resolver', 'zoneload'])}: ${s}: ` },
  // kaynak: https://raw.githubusercontent.com/fail2ban/fail2ban/master/fail2ban/helpers.py
  { ad: 'fail2ban', beklenen: 'tam', sozcuk: { ...PYTHON, NOTICE: 'NOTICE' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s},{v}')} ${z.sec(['fail2ban.actions', 'fail2ban.filter', 'fail2ban.jail', 'fail2ban.server']).padEnd(24)}[${1000 + (k.pid % 7)}]: ${s.padEnd(7)} ` },
  // kaynak: https://documentation.suse.com/sles/12-SP5/html/SLES-all/cha-audit-comp.html
  { ad: 'auditd', beklenen: 'zaman', sozcuk: YOK, tekSatir: true,
    bas: (k, z) => `type=${z.sec(['SYSCALL', 'CWD', 'PATH', 'USER_AUTH', 'USER_ACCT', 'CRED_ACQ', 'LOGIN', 'USER_START'])} msg=audit(${saniye(k.t)}.${zy(k.t, '{v}')}:${z.tam(100, 99999)}): ` },
  // kaynak: https://raw.githubusercontent.com/hmailserver/hmailserver/master/hmailserver/source/Server/Common/Application/Logger.cpp
  { ad: 'hMailServer', beklenen: 'zaman', sozcuk: { DEBUG: 'DEBUG', INFO: 'SMTPD', NOTICE: 'APPLICATION', WARNING: 'TCPIP', ERROR: 'ERROR' }, tekSatir: true, kapat: '"',
    bas: (k, z, s) => `"${s}"\t${k.pid}\t${k.sev === 'INFO' ? `${z.tam(1, 99999)}\t` : ''}"${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')}"\t${k.sev === 'INFO' ? `"10.0.0.${z.tam(1, 254)}"\t` : ''}"` },
  // kaynak: https://raw.githubusercontent.com/certbot/certbot/main/certbot/src/certbot/_internal/log.py
  { ad: 'certbot', beklenen: 'tam', sozcuk: PYTHON,
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s},{v}')}:${s}:${z.sec(['certbot._internal.main', 'acme.client', 'certbot._internal.plugins.selection', 'urllib3.connectionpool'])}:` },
  // kaynak: https://raw.githubusercontent.com/kubernetes/design-proposals-archive/main/node/kubelet-cri-logging.md
  { ad: 'Kubernetes CRI', beklenen: 'zaman', sozcuk: YOK, tekSatir: true,
    bas: (k, z) => `${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}.{v}')}${rakam(z, 6)}Z ${z.sec(['stdout', 'stdout', 'stderr'])} F ` },
  // kaynak: https://docs.influxdata.com/telegraf/v1/administer/troubleshoot/
  { ad: 'Telegraf', beklenen: 'zaman', sozcuk: { DEBUG: 'D!', INFO: 'I!', WARNING: 'W!', ERROR: 'E!' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}')}Z ${s} ${z.sec(['', '[agent] ', '[inputs.cpu] ', '[outputs.influxdb] '])}` },
  // kaynak: https://mosquitto.org/man/mosquitto-conf-5.html, https://eclipse.org/lists/paho-dev/msg03990.html
  { ad: 'Mosquitto', beklenen: 'zaman', sozcuk: YOK, tekSatir: true,
    bas: (k) => `${saniye(k.t)}: ` },
  // kaynak: https://raw.githubusercontent.com/qbittorrent/qBittorrent/master/src/app/filelogger.cpp
  { ad: 'qBittorrent', beklenen: 'zaman', sozcuk: { INFO: 'N', NOTICE: 'I', WARNING: 'W', CRITICAL: 'C' },
    bas: (k, z, s) => `(${s}) ${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}')} - ` },
  // kaynak: https://raw.githubusercontent.com/winscp/winscp/master/source/core/SessionInfo.cpp, https://winscp.net/forum/viewtopic.php?p=86320
  { ad: 'WinSCP', beklenen: 'zaman', sozcuk: { INFO: '.', NOTICE: '>', WARNING: '<', ERROR: '!', CRITICAL: '*' },
    bas: (k, z, s) => `${s} ${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')} ` },
  // kaynak: https://raw.githubusercontent.com/eclipse-equinox/equinox/master/bundles/org.eclipse.osgi/container/src/org/eclipse/osgi/internal/log/EquinoxLogWriter.java
  { ad: 'Eclipse çalışma alanı', beklenen: 'zaman', sozcuk: { INFO: '1', WARNING: '2', ERROR: '4' }, mesajAltta: '!MESSAGE ',
    bas: (k, z, s) => `!ENTRY org.eclipse.${z.sec(['core.resources', 'ui', 'jdt.core', 'equinox.p2.core'])} ${s} ${z.sec([0, 1, 4, 566, 10001])} ${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')}` },
  // kaynak: https://gist.github.com/troyswanson/551de90ee17e9b5935d4
  { ad: 'Source oyun sunucusu', beklenen: 'zaman', sozcuk: YOK, tekSatir: true,
    bas: (k) => `L ${zy(k.t, '{m}/{d}/{Y} - {H}:{i}:{s}')}: ` },
  // kaynak: https://raw.githubusercontent.com/FreeRADIUS/freeradius-server/v3.2.x/src/main/log.c, https://docs.nxlog.com/integrate/freeradius.html
  { ad: 'FreeRADIUS', beklenen: 'zaman', sozcuk: { INFO: 'Auth', NOTICE: 'Info', WARNING: 'Warning', ERROR: 'Error' },
    bas: (k, z, s) => `${ctime(k.t)} : ${s}: ` },
  // kaynak: https://forums.plex.tv/t/plex-media-server-log-format/165405, https://forums.plex.tv/t/plex-logging-question/576323
  { ad: 'Plex', beklenen: 'tam', sozcuk: { DEBUG: 'DEBUG', INFO: 'INFO', WARNING: 'WARN', ERROR: 'ERROR' },
    bas: (k, z, s) => `${zy(k.t, '{M} {d}, {Y} {H}:{i}:{s}.{v}')} [0x7f${hex(z, 10)}] ${s} - ` },
  // kaynak: https://raw.githubusercontent.com/xbmc/xbmc/master/xbmc/utils/log.cpp
  { ad: 'Kodi', beklenen: 'tam', sozcuk: { DEBUG: 'debug', INFO: 'info', WARNING: 'warning', ERROR: 'error', CRITICAL: 'critical' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')} T:${String(k.pid).padEnd(5)} ${s.padStart(7)} <${z.sec(['general', 'CAddonMgr', 'CVideoPlayer'])}>: ` },
  // kaynak: https://forums.veeam.com/viewtopic.php?p=506017
  { ad: 'Veeam', beklenen: 'tam', sozcuk: { INFO: 'Info', WARNING: 'Warning', ERROR: 'Error' },
    bas: (k, z, s) => `[${zy(k.t, '{d}.{m}.{Y} {H}:{i}:{s}.{v}')}] <${iki(z.tam(1, 40))}> ${s.padEnd(13)}` },
  // kaynak: https://forum.duplicati.com/t/release-2-2-0-107-canary-2026-03-20/22100
  { ad: 'Duplicati', beklenen: 'tam', sozcuk: { INFO: 'Information', WARNING: 'Warning', ERROR: 'Error' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')} +03 - [${s}-Duplicati.Library.Main.${z.sec(['Controller-StartingOperation', 'BackendManager-RetryPut', 'Operation.FilelistProcessor-KeepIncompleteFile'])}]: ` },
  // kaynak: https://guides.adobe.com/coldfusion/en/docs/cfml-reference/cflog.html
  { ad: 'ColdFusion', beklenen: 'tam', sozcuk: { INFO: 'Information', WARNING: 'Warning', ERROR: 'Error', CRITICAL: 'Fatal' }, kapat: '"',
    bas: (k, z, s) => `"${s}","ajp-nio-8018-exec-${z.tam(1, 25)}","${zy(k.t, '{m}/{d}/{y}","{H}:{i}:{s}')}",${z.sec(['', '"shop"'])},"` },
  // kaynak: https://manual.mikrotik.com/docs/diagnostics-monitoring-and-troubleshooting/log/
  { ad: 'MikroTik', beklenen: 'tam', sozcuk: { DEBUG: 'debug', INFO: 'info', WARNING: 'warning', ERROR: 'error' }, tekSatir: true,
    bas: (k, z, s) => { const konu = z.sec(['system', 'dhcp', 'interface', 'wireless', 'firewall', 'script']); return `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')} ${konu},${s}${konu === 'system' && k.sev === 'INFO' ? ',account' : ''} `; } },
  // kaynak: https://www.zigbee2mqtt.io/guide/installation/01_linux.html
  { ad: 'Zigbee2MQTT', beklenen: 'tam', sozcuk: { DEBUG: 'debug', INFO: 'info', WARNING: 'warn', ERROR: 'error' },
    bas: (k, z, s) => `Zigbee2MQTT:${s.padEnd(5)} ${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}')}: ` },
  // kaynak: https://raw.githubusercontent.com/sidekiq/sidekiq/v6.5.12/lib/sidekiq/logger.rb
  { ad: 'Sidekiq 6', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}.{v}')}Z pid=${1000 + (k.pid % 3)} tid=${hex(z, 3)}${z.olasi(0.7) ? ` class=${z.sec(['InvoiceJob', 'MailJob', 'SyncJob'])} jid=${hex(z, 24)}${z.olasi(0.5) ? ` elapsed=0.${z.tam(100, 999)}` : ''}` : ''} ${s}: ` },
  // kaynak: https://raw.githubusercontent.com/libvirt/libvirt/master/src/util/virlog.c
  { ad: 'libvirt', beklenen: 'tam', sozcuk: { DEBUG: 'debug', INFO: 'info', WARNING: 'warning', ERROR: 'error' },
    bas: (k, z, s) => `${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')}+0000: ${k.pid}: ${s} : ${z.sec(['virNetSocketReadWire', 'qemuMonitorIO', 'virFileReadAll', 'qemuProcessReportLogError'])}:${k.no} : ` },
  // kaynak: https://javaee.github.io/glassfish/wiki-archive/GlassFishV3LoggingMessageFormat.html
  { ad: 'GlassFish (ULF)', beklenen: 'tam', sozcuk: { DEBUG: 'FINE', INFO: 'INFO', WARNING: 'WARNING', ERROR: 'SEVERE' }, kapat: '|#]',
    bas: (k, z, s) => `[#|${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}.{v}')}+0300|${s}|glassfish|javax.enterprise.system.${z.sec(['core.security', 'container.web', 'tools.admin'])}|_ThreadID=${z.tam(10, 99)};_ThreadName=Thread-${z.tam(1, 9)};|` },
  // kaynak: https://raw.githubusercontent.com/ros2/rcutils/rolling/src/logging.c, https://raw.githubusercontent.com/ros2/rcutils/rolling/src/time.c
  { ad: 'ROS 2', beklenen: 'tam', sozcuk: BUYUK,
    bas: (k, z, s) => `[${s}] [${saniye(k.t)}.${zy(k.t, '{v}')}${rakam(z, 6)}] [${z.sec(['talker', 'listener', 'nav2_controller', 'robot_state_publisher'])}]: ` },
  // kaynak: https://www.iblue.team/incident-response-1/anydesk-remote-access
  { ad: 'AnyDesk', beklenen: 'tam', sozcuk: { INFO: 'info', WARNING: 'warning', ERROR: 'error' },
    bas: (k, z, s) => `${s.padStart(7)} ${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')} ${z.sec(['front', 'back', 'gsvc', 'lctrl', 'lsvc']).padStart(10)} ${String(k.pid).padStart(6)} ${String(k.no).padStart(6)} ${z.sec(['main', 'app.readdir', 'app.backend_session', 'anynet.relay_conn', 'fiber.scheduler']).padStart(37)} - ` },
  // kaynak: https://discuss.elastic.co/t/logstash-core-plugin-firewall-patterns-are-outdated/91326
  { ad: 'Cisco ASA', beklenen: 'zaman', sozcuk: { DEBUG: '7', INFO: '6', NOTICE: '5', WARNING: '4', ERROR: '3', CRITICAL: '2' }, tekSatir: true,
    bas: (k, z, s) => `${zy(k.t, '{M} {d} {Y} {H}:{i}:{s}')}: %ASA-${s}-${z.sec([302013, 302014, 106023, 111008, 113019, 733100])}: ` },
  // kaynak: https://docs.oracle.com/en/database/oracle/oracle-database/19/netag/troubleshooting-oracle-net-services.html
  { ad: 'Oracle dinleyicisi', beklenen: 'zaman', sozcuk: YOK, tekSatir: true,
    bas: (k, z) => `${zy(k.t, '{d}-{M}-{Y} {H}:{i}:{s}').toUpperCase()} * ${z.olasi(0.7) ? `(CONNECT_DATA=(SERVICE_NAME=orcl)(CID=(PROGRAM=JDBC Thin Client)(HOST=app1)(USER=shop))) * (ADDRESS=(PROTOCOL=tcp)(HOST=10.0.0.${z.tam(1, 254)})(PORT=${z.tam(1025, 65000)})) * establish * orcl * 0 ` : 'service_update * orcl * 0 '}` },
  // kaynak: https://www.databasejournal.com/features/oracle/oracle-12cr2-upgrade-and-the-alert-log.html
  { ad: 'Oracle uyarı günlüğü', beklenen: 'zaman', sozcuk: YOK, mesajAltta: '',
    bas: (k, z) => `${zy(k.t, '{Y}-{m}-{d}T{H}:{i}:{s}.{v}')}${rakam(z, 3)}+03:00` },
  // kaynak: https://raw.githubusercontent.com/mtrojnar/stunnel/master/src/log.c
  { ad: 'stunnel', beklenen: 'zaman', sozcuk: { DEBUG: 'LOG7', INFO: 'LOG6', NOTICE: 'LOG5', WARNING: 'LOG4', ERROR: 'LOG3', CRITICAL: 'LOG2' }, tekSatir: true,
    bas: (k, z, s) => `${zy(k.t, '{Y}.{m}.{d} {H}:{i}:{s}')} ${s}[${z.sec(['main', 'ui', String(z.tam(0, 900)), String(z.tam(0, 900))])}]: ` },
  // kaynak: https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/standard-logs-reference.html
  { ad: 'CloudFront', beklenen: 'zaman', sozcuk: YOK, tekSatir: true,
    bas: (k, z) => `${zy(k.t, '{Y}-{m}-{d}\t{H}:{i}:{s}')}\t${z.sec(['IST50-C1', 'FRA56-P4', 'LAX1'])}\t${z.tam(300, 90000)}\t192.0.2.${z.tam(1, 254)}\tGET\td111111abcdef8.cloudfront.net\t/assets/${hex(z, 8)}.js\t${z.sec([200, 200, 304, 404, 502])}\t-\tMozilla/5.0\t` },
  // kaynak: https://learn.microsoft.com/exchange/troubleshoot/setup/error-occurred-while-configuring-search-foundation
  { ad: 'Exchange kurulumu', beklenen: 'zaman', sozcuk: { INFO: '', WARNING: 'WARNING', ERROR: 'ERROR' },
    bas: (k, z, s) => `[${zy(k.t, '{m}/{d}/{Y} {H}:{i}:{s}.0{v}')}] [${z.sec([0, 1, 2, 2])}] ${s ? `[${s}] ` : ''}` },
  // kaynak: https://guides.rubyonrails.org/debugging_rails_applications.html
  { ad: 'Rails development.log', beklenen: 'zaman', sozcuk: YOK, mesajAltta: '',
    ara: (k) => [`Processing by OrdersController#${['show', 'index', 'update'][k.no % 3]} as HTML`, `  Parameters: {"id"=>"${k.no}"}`],
    bas: (k, z) => `Started ${z.sec(['GET', 'GET', 'POST', 'PATCH'])} "/orders/${k.no}" for 127.0.0.1 at ${zy(k.t, '{Y}-{m}-{d} {H}:{i}:{s}')} +0300` },
  // kaynak: https://raw.githubusercontent.com/obsproject/obs-studio/master/frontend/obs-main.cpp
  { ad: 'OBS Studio', beklenen: 'yok', sozcuk: YOK,
    bas: (k) => `${zy(k.t, '{H}:{i}:{s}.{v}')}: ` },
  // kaynak: https://sourceforge.net/p/bacula/mailman/message/59165056/
  { ad: 'Bacula', beklenen: 'yok', dakika: true, sozcuk: YOK,
    bas: (k, z) => `${zy(k.t, '{d}-{M} {H}:{i}')} ${z.sec(['bacula-dir', 'bacula-sd', 'web1-fd'])} JobId ${900 + (k.no % 20)}: ` },
  // kaynak: https://raw.githubusercontent.com/node-red/node-red/master/packages/node_modules/%40node-red/util/lib/log.js, https://nodered.org/docs/getting-started/local
  { ad: 'Node-RED', beklenen: 'yok', sozcuk: { DEBUG: 'debug', INFO: 'info', WARNING: 'warn', ERROR: 'error' },
    bas: (k, z, s) => `${zy(k.t, '{j} {M} {H}:{i}:{s}')} - [${s}] ${z.sec(['', '[mqtt-broker:Ev] ', '[function:hesapla] '])}` },
  // kaynak: https://learn.microsoft.com/en-us/dotnet/core/extensions/logging
  { ad: '.NET konsolu', beklenen: 'yok', sozcuk: { DEBUG: 'dbug', INFO: 'info', WARNING: 'warn', ERROR: 'fail', CRITICAL: 'crit' }, mesajAltta: '      ',
    bas: (k, z, s) => `${s}: ${z.sec(['Microsoft.Hosting.Lifetime', 'Microsoft.EntityFrameworkCore.Database.Command', 'Shop.Services.OrderService'])}[${z.sec([0, 14, 20101])}]` },
  // kaynak: https://docs.oracle.com/en/java/javase/11/gctuning/garbage-collector-implementation.html
  { ad: 'Java GC (açılıştan beri)', beklenen: 'yok', sozcuk: { DEBUG: 'debug', INFO: 'info', WARNING: 'warning', ERROR: 'error' },
    bas: (k, z, s) => `[${((k.t / 1000) % 10000000).toFixed(3)}s][${s.padEnd(5)}][${z.sec(['gc', 'gc,heap', 'gc,start', 'safepoint'])}] ` },
  { ad: 'Türkçe ay adlı', beklenen: 'yok', sozcuk: { INFO: 'BİLGİ', WARNING: 'UYARI', ERROR: 'HATA' },
    bas: (k, z, s) => `${zy(k.t, '{d}')} ${AY_TR[new Date(k.t).getUTCMonth()]} ${zy(k.t, '{Y} {H}:{i}:{s}')} ${s} ` },
  { ad: 'Betik, date çıktısı', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `${ctime(k.t).replace(/ (\d{4})$/, ' +03 $1')}: ` },
  { ad: 'Toplu iş dosyası (Türkçe Windows)', beklenen: 'zaman', sozcuk: YOK,
    bas: (k) => `${GUN_TR[new Date(k.t).getUTCDay()]} ${zy(k.t, '{d}.{m}.{Y}')} ${zy(k.t, '{G}').padStart(2)}:${zy(k.t, '{i}:{s}')},${zy(k.t, '{v}').slice(0, 2)} ` },
];

// ---------------------------------------------------------------------------------------------
// Bir biçimle yazılmış log
// ---------------------------------------------------------------------------------------------

const BANNER = ['==================================', 'Log opened', 'Build 4.2.1 (x64)', 'host: web-1'];
const YABANCI = ['Killed', 'Segmentation fault (core dumped)', 'Warning: mysqli_connect(): (HY000/2002)', 'nohup: ignoring input'];

/**
 * Logun satırları; gercek[i]: i. satır bir kaydı başlatıyorsa { t: 'YYYY-MM-DD HH:MM:SS', sev }, yoksa null.
 */
export function yapayLog(bicim, tohum, kosul = {}) {
  const z = rastgele(tohum);
  const { liste, degisme } = kayitlar(z, bicim.sozcuk, kosul);
  if (bicim.ters) liste.reverse();
  const satirlar = [], gercek = [];
  const ekle = (satir, dogru) => { satirlar.push(satir); gercek.push(dogru); };
  if (z.olasi(0.3)) for (let i = z.tam(1, 3); i > 0; i--) ekle(z.sec(BANNER), null);
  else if (z.olasi(0.4)) for (const s of DEVAM.php(z).slice(-z.tam(1, 4))) ekle(s, null); // döndürme bir kaydı ortadan kesmiş
  for (const k of liste) {
    const bas = bicim.bas(k, z, bicim.sozcuk[k.sev]);
    let t = icZaman(k.t);
    if (bicim.dakika) t = t.slice(0, 17) + '00';
    const okunan = bicim.beklenen === 'tam' ? (bicim.okunan?.[k.sev] ?? k.sev) : 'INFO';
    const kapat = typeof bicim.kapat === 'function' ? bicim.kapat(k) : bicim.kapat ?? '';
    const mesaj = kapat.startsWith('"') ? k.mesaj.replaceAll('"', "'") : k.mesaj;
    let govde = bicim.tekSatir ? [mesaj] : [mesaj, ...k.devam];
    govde[govde.length - 1] += kapat;
    if (bicim.mesajAltta !== undefined) {
      ekle(bas, { t, sev: okunan });
      for (const a of bicim.ara?.(k) ?? []) ekle(a, null);
      govde = govde.map((g, i) => (i === 0 ? bicim.mesajAltta + g : g));
    } else {
      ekle(bas + govde[0], { t, sev: okunan });
      govde = govde.slice(1);
    }
    for (const g of govde) ekle(g, null);
    if (z.olasi(0.02)) ekle('', null);
    if (z.olasi(0.01)) ekle(z.sec(YABANCI), null);
  }
  return { satirlar, gercek, degisme, zamanlar: liste.map((k) => k.t) };
}

/** Bir logun bölümleri: her biri bir başlık ve onun devam satırları. */
function bolumler(g) {
  const bolum = [];
  g.satirlar.forEach((satir, i) => {
    if (g.gercek[i] || bolum.length === 0) bolum.push([]);
    bolum[bolum.length - 1].push([satir, g.gercek[i]]);
  });
  return bolum;
}
const ikinci = (d) => d && { ...d, ikinci: true };

/** İki program tek dosyaya yazıyor: ikincisinin kayıtları (oran kadar) araya girer. */
export function karisik(bir, iki, tohum, oran = 0.25) {
  const z = rastgele(tohum ^ 0x5bd1);
  const a = yapayLog(bir, tohum);
  const zamanlar = a.zamanlar.filter(() => z.olasi(oran / (1 - oran)));
  if (zamanlar.length < 3) return a;
  const b = yapayLog(iki, tohum ^ 0x1b87, { sayi: zamanlar.length, zamanlar });
  const A = bolumler(a), B = bolumler(b);
  const parcalar = [];
  const ta = a.zamanlar, basA = A.length - ta.length, basB = B.length - zamanlar.length;
  A.forEach((x, i) => parcalar.push({ t: ta[i - basA] ?? -1, n: 0, x }));
  B.forEach((x, i) => parcalar.push({ t: zamanlar[i - basB] ?? 0, n: 1, x: x.map(([satir, d]) => [satir, ikinci(d)]) }));
  if (bir.ters) parcalar.sort((p, q) => q.t - p.t || p.n - q.n); else parcalar.sort((p, q) => p.t - q.t || p.n - q.n);
  const hepsi = parcalar.flatMap((p) => p.x);
  return { satirlar: hepsi.map(([satir]) => satir), gercek: hepsi.map(([, d]) => d), degisme: a.degisme };
}

/** Biçim dosyanın ortasında değişiyor (sürüm yükseltmesi): ikinci yarı ikinci biçimde. */
export function degisen(bir, iki, tohum) {
  const a = yapayLog(bir, tohum);
  const son = a.zamanlar[a.zamanlar.length - 1];
  const b = yapayLog(iki, tohum ^ 0x1b87, { sayi: a.zamanlar.length, zamanlar: a.zamanlar.map((t) => t - a.zamanlar[0] + son) });
  return { satirlar: [...a.satirlar, ...b.satirlar], gercek: [...a.gercek, ...b.gercek.map(ikinci)], degisme: b.degisme };
}

// ---------------------------------------------------------------------------------------------
// Log olmayan dosyalar
// ---------------------------------------------------------------------------------------------

const cumleler = (sozler) => (z, az = 5, cok = 14) => Array.from({ length: z.tam(az, cok) }, () => z.sec(sozler)).join(' ');
const ilerle = (z, n, adim, saat = 0) => { let t = Date.UTC(2025, z.tam(0, 11), z.tam(1, 28), saat); return Array.from({ length: n }, () => (t += Math.floor(z.r() * adim))); };
const ilerle2 = (z, n, adim) => ilerle(z, n, adim, 8);
const SOZ = 'sistem veri kayıt sipariş müşteri ürün depo rapor the of order when system table value user every report daha sonra gelen giden karar toplantı sunucu'.split(' ');
const SOZ2 = 'bahçe kitap proje sınıf bütçe anahtar pencere kahve yolculuk the garden of window between small market letter river okul taşıma masa renk sabah akşam harita ekip öneri plan'.split(' ');
const cumle = cumleler(SOZ), cumle2 = cumleler(SOZ2);
const SEHIR = ['Ankara', 'İzmir', 'Bursa', 'Adana', 'London', 'Berlin'];
const SEHIR2 = ['Ankara', 'İzmir', 'Bursa', 'London', 'Berlin'];
const KISI = ['Ali Kaya', 'Ayşe Demir', 'John Smith', 'Elif Çelik', 'Maria Rossi'];

export const LOG_OLMAYAN = {
  ilk: {
    'düz yazı': (z) => Array.from({ length: 200 }, () => (z.olasi(0.2) ? '' : cumle(z) + (z.olasi(0.05) ? ` ${zy(ilerle(z, 1, GUNLUK)[0], '{d}.{m}.{Y}')}` : '') + '.')),
    'SQL dökümü': (z) => ilerle(z, 300, 3 * SAAT).map((t, i) => (i % 40 === 0 ? 'INSERT INTO `orders` VALUES' : `(${i},${z.tam(1, 999)},'${zy(t, '{Y}-{m}-{d} {H}:{i}:{s}')}',NULL,${z.tam(1, 900)}.00),`)),
    'satış CSV': (z) => ['no;tarih;şehir;tutar', ...ilerle(z, 300, GUNLUK).map((t, i) => `${1000 + i};${zy(t, '{d}.{m}.{Y}')};${z.sec(SEHIR)};${z.tam(10, 900)},00`)],
    'değişiklik günlüğü': (z) => ilerle(z, 40, 20 * GUNLUK).reverse().flatMap((t, i) => [`## [1.${40 - i}.0] - ${zy(t, '{Y}-{m}-{d}')}`, '', ...Array.from({ length: z.tam(2, 6) }, () => '- ' + cumle(z)), '']),
    'kaynak kod': (z) => Array.from({ length: 60 }, (_, i) => [`function f${i}(a, b) {`, `  const x = a * ${z.tam(1, 99)}; // ${cumle(z, 2, 5)}`, `  if (x > ${z.tam(1, 999)}) throw new Error('failed: ' + x);`, '  return x + b;', '}', '']).flat(),
    'ölçüm tablosu': (z) => ['time;temp;hum', ...ilerle(z, 400, 10 * DAKIKA).map((t) => `${zy(t, '{Y}-{m}-{d} {H}:{i}:{s}')};${z.tam(15, 30)}.${z.tam(0, 9)};${z.tam(20, 80)}`)],
  },
  ikinci: {
    'git günlüğü': (z) => ilerle(z, 80, GUNLUK).reverse().flatMap((t) => [`commit ${hex(z, 40)}`, 'Author: A B <a@example.test>', `Date:   ${zy(t, '{D} {M} {j} {H}:{i}:{s} {Y}')} +0300`, '', '    ' + cumle(z, 3, 8), '']),
    'takvim (ICS)': (z) => ilerle(z, 80, 3 * GUNLUK).flatMap((t) => ['BEGIN:VEVENT', `DTSTART:${zy(t, '{Ymd}T{His}')}Z`, `DTEND:${zy(t + SAAT, '{Ymd}T{His}')}Z`, 'SUMMARY:' + cumle(z, 2, 5), 'END:VEVENT']),
    'altyazı (SRT)': (z) => { let t = 0; return Array.from({ length: 200 }, (_, i) => { const a = (t += z.tam(500, 4000)), b = (t += z.tam(1000, 4000)); return [String(i + 1), `${zy(a, '{H}:{i}:{s},{v}')} --> ${zy(b, '{H}:{i}:{s},{v}')}`, cumle(z, 3, 9), '']; }).flat(); },
    'girintili JSON': (z) => ['[', ...ilerle(z, 80, 5 * SAAT).flatMap((t, i) => ['  {', `    "id": ${i},`, `    "name": "${cumle(z, 2, 3)}",`, `    "created_at": "${zy(t, '{Y}-{m}-{d}T{H}:{i}:{s}')}Z",`, `    "city": "${z.sec(SEHIR)}"`, '  },']), ']'],
    'ayar dosyası': (z) => Array.from({ length: 200 }, (_, i) => (i % 12 === 0 ? `[bolum${i}]` : z.olasi(0.2) ? '; ' + cumle(z, 3, 7) : `anahtar${i} = ${z.tam(1, 9999)}`)),
    'HTML': (z) => Array.from({ length: 120 }, () => `<p class="m-${z.tam(1, 5)}">${cumle(z)}</p>`),
    'e-posta kutusu': (z) => ilerle(z, 60, GUNLUK).flatMap((t) => [`From a@example.test ${zy(t, '{D} {M} {d} {H}:{i}:{s} {Y}')}`, 'To: b@example.test', `Date: ${zy(t, '{D}, {d} {M} {Y} {H}:{i}:{s}')} +0300`, 'Subject: ' + cumle(z, 2, 6), '', cumle(z), cumle(z), '']),
    'zamanlı CSV (sözcüklü)': (z) => ['id,created_at,name,city', ...ilerle(z, 300, 2 * SAAT).map((t, i) => `${i},${zy(t, '{Y}-{m}-{d} {H}:{i}:{s}')},${z.sec(['Ali Kaya', 'Ayşe Demir', 'John Smith'])},${z.sec(SEHIR)}`)],
    'yama (diff)': (z) => ilerle(z, 40, SAAT).flatMap((t, i) => [`--- a/src/x${i}.c\t${zy(t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')}000000 +0300`, `+++ b/src/x${i}.c\t${zy(t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')}000000 +0300`, '@@ -1,3 +1,4 @@', ' ' + cumle(z, 3, 6), '-' + cumle(z, 3, 6), '+' + cumle(z, 3, 6)]),
    'cron tablosu': (z) => Array.from({ length: 80 }, () => (z.olasi(0.3) ? '# ' + cumle(z, 3, 8) : `${z.tam(0, 59)} ${z.tam(0, 23)} * * ${z.tam(0, 6)} /usr/bin/${z.sec(['backup', 'sync', 'clean'])}`)),
  },
  son: {
    'dizin listesi (ls -l)': (z) => ['total 48216', ...Array.from({ length: 250 }, (_, i) => `${z.sec(['-rw-r--r--', '-rw-r--r--', '-rwxr-xr-x'])} ${z.tam(1, 4)} root root ${String(z.tam(1, 9999999)).padStart(8)} ${zy(Date.UTC(2025, 0, 1) + Math.floor(z.r() * 600 * GUNLUK), '{Y}-{m}-{d} {H}:{i}:{s}.{v}')}${rakam(z, 6)} +0300 ${String(i).padStart(3, '0')}-${z.sec(SOZ2)}.${z.sec(['txt', 'pdf', 'jpg', 'tar.gz'])}`)],
    'RSS beslemesi': (z) => ['<?xml version="1.0" encoding="UTF-8"?>', '<rss version="2.0">', '<channel>', `<title>${cumle2(z, 2, 4)}</title>`,
      ...ilerle2(z, 60, GUNLUK).reverse().flatMap((t, i) => ['<item>', `  <title>${cumle2(z, 3, 7)}</title>`, `  <link>https://example.test/haber/${1000 - i}</link>`, `  <pubDate>${zy(t, '{D}, {d} {M} {Y} {H}:{i}:{s}')} +0300</pubDate>`, `  <description>${cumle2(z)}</description>`, '</item>']), '</channel>', '</rss>'],
    'GPX izi': (z) => { let en = 39.9, boy = 32.8; return ['<?xml version="1.0" encoding="UTF-8"?>', '<gpx version="1.1" creator="saat">', `<trk><name>${cumle2(z, 2, 3)}</name><trkseg>`,
      ...ilerle2(z, 400, 20e3).map((t) => `<trkpt lat="${(en += (z.r() - 0.4) / 5000).toFixed(6)}" lon="${(boy += (z.r() - 0.4) / 5000).toFixed(6)}"><ele>${z.tam(840, 910)}.${z.tam(0, 9)}</ele><time>${zy(t, '{Y}-{m}-{d}T{H}:{i}:{s}')}Z</time></trkpt>`), '</trkseg></trk>', '</gpx>']; },
    'LDIF dökümü': (z) => ilerle2(z, 60, 3 * GUNLUK).flatMap((t, i) => [`dn: uid=u${100 + i},ou=people,dc=example,dc=test`, 'objectClass: inetOrgPerson', `uid: u${100 + i}`, `cn: ${z.sec(KISI)}`, `l: ${z.sec(SEHIR2)}`, `createTimestamp: ${zy(t, '{YmdHis}')}Z`, `modifyTimestamp: ${zy(t + z.tam(1, 90) * GUNLUK, '{YmdHis}')}Z`, '']),
    'toplantı notları (Markdown)': (z) => ['# Toplantı notları', '', ...ilerle2(z, 25, 14 * GUNLUK).flatMap((t) => [`## ${zy(t, '{d}.{m}.{Y}')}, saat ${zy(t, '{H}:{i}')}`, '', `Katılanlar: ${z.sec(KISI)}, ${z.sec(KISI)}`, '',
      ...Array.from({ length: z.tam(3, 9) }, (_, i) => (z.olasi(0.3) ? `- [${z.sec([' ', 'x'])}] ${cumle2(z, 3, 8)} (son gün: ${zy(t + z.tam(2, 20) * GUNLUK, '{d}.{m}.{Y}')})` : z.olasi(0.3) ? `- ${zy(t + (i + 1) * 7 * DAKIKA, '{H}:{i}')} ${cumle2(z, 4, 10)}` : `- ${cumle2(z)}`)), ''])],
    'hesap defteri (ledger)': (z) => ilerle2(z, 100, 4 * GUNLUK).flatMap((t) => [`${zy(t, '{Y}/{m}/{d}')} ${z.sec(['*', '*', '!'])} (${z.tam(1000, 9999)}) ${cumle2(z, 1, 4)}`, `    ${z.sec(['Gider:Kira', 'Gider:Market', 'Gider:Ulaşım']).padEnd(28)}${String(z.tam(10, 9000)).padStart(8)}.${iki(z.tam(0, 99))} TRY`, `    ${z.sec(['Varlık:Banka', 'Varlık:Nakit', 'Borç:Kart'])}`, '']),
    'şarkı sözü (LRC)': (z) => { let t = 0; return [`[ti:${cumle2(z, 2, 3)}]`, `[ar:${z.sec(KISI)}]`, '[length:04:12]', ...Array.from({ length: 90 }, () => { t += z.tam(1500, 5000); return `[${zy(t, '{i}:{s}')}.${zy(t, '{v}').slice(0, 2)}]${cumle2(z, 3, 8)}`; })]; },
    'psql sorgu çıktısı': (z) => { const satir = ilerle2(z, 300, 2 * SAAT).map((t, i) => ` ${String(1000 + i).padStart(5)} | ${zy(t, '{Y}-{m}-{d} {H}:{i}:{s}.{v}')}${rakam(z, 3)} | ${z.sec(SEHIR2).padEnd(8)} | ${String(z.tam(10, 9000)).padStart(8)}.${iki(z.tam(0, 99))}`); return ['  id   |         created_at         |   city   |    total', '-------+----------------------------+----------+-------------', ...satir, `(${satir.length} rows)`, '']; },
  },
};
