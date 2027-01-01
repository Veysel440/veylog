// Kaynak kodundan çıkarılan mesajlardan (php-mesajlari.php, js-mesajlari.mjs, rust-mesajlari.mjs), her kaydının
// hangi olay olduğu bilinen loglar üretir. Değerler uydurmadır.
//
//     node log-uret.mjs <sablonlar.json> <çıkış klasörü> <log sayısı> <logdaki olay sayısı> <tohum> [seçenekler]
//
//     --ciplak          değerler ayraçsız ve tırnaksız yazılır: "key [price]" yerine "key price"
//     --seviye=kaynak   kaydın seviyesi kaynak kodundakidir; yoksa her kayıt ERROR
//     --tur=log         yalnızca log satırları; --tur=istisna yalnızca istisnalar
//
// Her log için iki dosya: NN.log (Laravel'in satır biçimi, istisnasız) ve NN.dogru (kayıt başına bir satır: olay).
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';

const [, , kaynak, cikis, logSayisi, olaySayisi, tohum, ...secenekler] = process.argv;
const secenek = (ad) => secenekler.find((s) => s.startsWith(`--${ad}=`))?.split('=')[1];

// mulberry32
let durum = Number(tohum) >>> 0;
const rast = () => {
  durum = (durum + 0x6d2b79f5) >>> 0;
  let t = durum;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const tam = (n) => Math.floor(rast() * n);
const sec = (L) => L[tam(L.length)];
const karistir = (L) => {
  for (let i = L.length - 1; i > 0; i--) {
    const j = tam(i + 1);
    [L[i], L[j]] = [L[j], L[i]];
  }
  return L;
};

const SINIFLAR = ['App\\Models\\Order', 'App\\Models\\User', 'App\\Jobs\\SendInvoice', 'App\\Services\\CartService',
  'App\\Http\\Controllers\\OrderController', 'App\\Listeners\\NotifyWarehouse', 'App\\Mail\\OrderShipped',
  'App\\Policies\\OrderPolicy', 'App\\Repositories\\ProductRepository', 'App\\Events\\OrderPlaced',
  'App\\Console\\Commands\\ImportPrices', 'App\\Rules\\ValidCoupon', 'stdClass', 'Closure'];
const TURLER = ['string', 'int', 'array', 'null', 'bool', 'float', 'stdClass', 'Closure', 'App\\Models\\Order'];
const YOLLAR = ['/var/www/shop/storage/app/invoices/1042.pdf', '/var/www/shop/config/mail.php', '/tmp/php8ZpT2x',
  '/var/www/shop/resources/views/orders/show.blade.php', 'storage/framework/views', '/var/www/shop/.env',
  '/var/www/shop/public/build/manifest.json', 'images/logo.png', '/var/log/nginx/access.log', 'reports/2026/october.csv'];
const YONTEMLER = ['handle', 'store', 'update', 'destroy', 'index', 'show', 'calculateTotal', 'refund', 'sync', 'boot'];
const CUMLELER = ['Connection refused', 'No such file or directory', 'Permission denied', 'Operation timed out',
  'Malformed UTF-8 characters, possibly incorrectly encoded', 'Syntax error', 'Broken pipe', 'Invalid argument',
  'SSL certificate problem: certificate has expired', 'The server returned an empty response'];
const ADLAR = ['price', 'total', 'email', 'status', 'name', 'orders', 'users', 'invoice', 'customer', 'quantity',
  'discount', 'address', 'phone', 'country', 'currency', 'amount', 'title', 'slug', 'token', 'role', 'created_at',
  'user_id', 'order_items', 'mail.default', 'orders.show', 'lineItems', 'shippingAddress', 'app.timezone', 'coupon',
  'payment_method', 'warehouse', 'locale', 'timeout', 'verify', 'force', 'retries'];
const SURUCULER = ['redis', 'mysql', 'pgsql', 'sqs', 'file', 'database', 'array', 'smtp', 'local', 'public', 'web', 'api',
  'slack', 'single', 'daily', 's3', 'memcached', 'sync', 'reports', 'mailgun'];
const HOSTLAR = ['db.internal', 'api.partner.test', 'mail.example.test', '10.0.3.17', 'cache-2.internal', 'cdn.example.test'];
const sayi = () => String([tam(10), tam(100), tam(1000), tam(60000), tam(5e6)][tam(5)]);

/** Bir boşluğun değer üreticisi, adına göre. */
function uretici({ ad, tur }) {
  if (tur === '%d' || tur === '%u') return sayi;
  if (tur === '%f' || tur === '%F' || tur === '%g') return () => (rast() * 100).toFixed(2);
  if (tur === '%x' || tur === '%X' || tur === '%o') return () => tam(65536).toString(16);
  const uyar = (d) => d.test(ad);
  if (ad === 'list') return () => karistir([...ADLAR]).slice(0, 1 + tam(3)).join(', ');
  if (uyar(/message|reason|error|warning|output|msg|detail|exception$/i)) return () => sec(CUMLELER);
  if (ad === 'class_method') return () => `${sec(SINIFLAR.slice(0, 12))}::${sec(YONTEMLER)}`;
  if (uyar(/^(type|gettype|typeName|getType|expectedType|itemType)$/i)) return () => sec(TURLER);
  if (uyar(/class|abstract|concrete|interface|handler|listener|provider|factory|enum|controller|model|job|event/i)) return () => sec(SINIFLAR);
  if (uyar(/path|file|dir|location|sourceName|resource|manifest/i)) return () => sec(YOLLAR);
  if (uyar(/url|uri/i)) return () => `https://${sec(HOSTLAR)}/v1/${sec(ADLAR)}/${tam(5000)}`;
  if (uyar(/host|domain/i)) return () => sec(HOSTLAR);
  if (uyar(/^(id|count|line|code|status|size|length|limit|max|min|number|offset|position|port|index|seconds|level|microsecond|nth|expected|actual|version|exitCode|MAX_\w+|totalMilliseconds|minimumLength|base|requested|errorCode|pcreErrorCode|k)$/i)) return sayi;
  if (uyar(/date|time$/i)) return () => `2026-${10 + tam(3)}-${10 + tam(18)}`;
  if (uyar(/method|action|function|operator/i)) return () => sec(YONTEMLER);
  if (uyar(/driver|store|connection|disk|guard|channel|queue|transport|pipeline|scheme/i)) return () => sec(SURUCULER);
  if (uyar(/locale/i)) return () => sec(['en', 'tr', 'de', 'fr', 'en_US', 'pt_BR']);
  return () => sec(ADLAR);
}

/** Değerleri ayraçsız ve tırnaksız yazan bir uygulamanın mesajı. */
const ciplak = (m) => ({
  ...m,
  parcalar: m.parcalar.map((p, i) => (typeof p !== 'string' ? p : p
    .replace(/^[\]"'`]+/, (s) => (typeof m.parcalar[i - 1] === 'object' ? '' : s))
    .replace(/[["'`]+$/, (s) => (typeof m.parcalar[i + 1] === 'object' ? '' : s)))),
});
const metin = (m) => m.parcalar.map((p) => (typeof p === 'string' ? p : '<*>')).join('');
const mesajlar = JSON.parse(readFileSync(kaynak, 'utf8')).map((m) => (secenekler.includes('--ciplak') ? ciplak(m) : m));
const secilenler = mesajlar.filter((m) => !secenek('tur') || m.tur === secenek('tur'));
// Aynı metin kaynak kodunda birkaç yerde, başka seviyelerde de yazılabilir
const seviyeleri = new Map();
for (const m of secilenler) seviyeleri.set(metin(m).trim(), [...(seviyeleri.get(metin(m).trim()) ?? []), m.seviye]);
const olaylar = [...new Map(secilenler.map((m) => [metin(m).trim(), m])).entries()]
  .sort(([a], [b]) => (a < b ? -1 : 1));
mkdirSync(cikis, { recursive: true });
const iki = (n) => String(n).padStart(2, '0');
for (let no = 0; no < Number(logSayisi); no++) {
  const secilen = karistir([...olaylar]).slice(0, Number(olaySayisi));
  const kayitlar = [];
  for (const [ad, m] of secilen) {
    const adet = [1, 1, 2, 3, 5, 8, 20, 45, 110][tam(9)];
    // Bir boşluğun değeri kimi olayda hep aynıdır, kiminde iki üç değerden biri, kiminde her kayıtta yeni
    const bosluklar = m.parcalar.map((p) => {
      if (typeof p === 'string') return () => p;
      const uret = uretici(p);
      const kac = [1, 1, 2, 3, 0, 0][tam(6)];
      if (!kac) return uret;
      const degerler = Array.from({ length: kac }, uret);
      return () => sec(degerler);
    });
    for (let i = 0; i < adet; i++) kayitlar.push([ad, bosluklar.map((b) => b()).join('').replace(/\s+/g, ' ').trim()]);
  }
  karistir(kayitlar);
  let saniye = Date.UTC(2026, 9, 24) / 1000;
  const log = [];
  for (const [ad, mesaj] of kayitlar) {
    saniye += tam(60);
    const seviye = secenek('seviye') === 'kaynak' ? sec(seviyeleri.get(ad)) : 'ERROR';
    log.push(`[${new Date(saniye * 1000).toISOString().slice(0, 19).replace('T', ' ')}] production.${seviye}: ${mesaj}  `);
  }
  writeFileSync(`${cikis}/${iki(no)}.log`, log.join('\n') + '\n');
  writeFileSync(`${cikis}/${iki(no)}.dogru`, kayitlar.map(([ad]) => ad.replace(/\s+/g, ' ')).join('\n') + '\n');
}
