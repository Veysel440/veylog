# Accuracy Lab v1 — kritik vakalar

> `scripts/accuracy-lab/render_review_docs.py` ile üretilir; elle düzenlemeyin.

- 93 kritik vaka: 36 must-link (iki kayıt aynı kümede olmalı), 57 cannot-link (iki kayıt ayrı kümelerde olmalı).
- Sonuç sütunu, izlenen baseline'daki 16 koşudan (2 split × 8 sıra) kaçında vakanın başarısız olduğunu gösterir. Baseline **REVIEW_PENDING**; sonuçlar ölçümdür, onay değildir.
- Şu an başarısız olan vaka sayısı: **27** (hepsi her sırada aynı; v1'de sıra etkisi görülmedi).
- Durum: veri seti ve vakalar **REVIEW_PENDING**. Her vaka için gerekçenin politika v1'e uyduğunu bir insan onaylamalıdır.

## Başarısız vakalar

| Vaka | Tür | Kayıt A | Kayıt B | Gerekçe | Başarısız |
|---|---|---|---|---|---|
| `ml-032` | must_link | `Order created {"order_id":15,"user_id":381}` | `Order created {"order_id":1043,"user_id":64,"coupon":"YAZ10"}` | same event, JSON payload with an extra key | 8/8 |
| `cl-001` | cannot_link | `HTTP request to https://api.catalog.test/v1/products/15 returned status 404` | `HTTP request to https://api.payments.test/v1/charges returned status 500` | 404 vs 500 | 8/8 |
| `cl-002` | cannot_link | `HTTP request to https://api.payments.test/v1/charges returned status 500` | `HTTP request to https://api.payments.test/v1/charges returned status 503` | 500 vs 503 for the same URL | 8/8 |
| `cl-003` | cannot_link | `HTTP request to https://api.catalog.test/v1/products/99 returned status 404` | `HTTP request to https://api.shipping.test/v2/rates returned status 503` | 404 vs 503 | 8/8 |
| `cl-013` | cannot_link | `Login succeeded for user_id=381 ip=203.0.113.24` | `Login failed for user_id=381 ip=203.0.113.99` | login succeeded vs failed | 8/8 |
| `cl-021` | cannot_link | `Validation failed: {"field": "email", "rule": "required"}` | `Validation failed: {"field": "email", "rule": "unique"}` | same field, rule required vs unique | 8/8 |
| `cl-022` | cannot_link | `Oturum açıldı: kullanıcı=381, IP=203.0.113.24` | `Oturum kapatıldı: kullanıcı=381, IP=203.0.113.24` | açıldı vs kapatıldı (login vs logout) | 8/8 |
| `cl-023` | cannot_link | `Sipariş #1042 için ödeme alındı` | `Sipariş #1044 için ödeme reddedildi` | payment received vs rejected (Turkish) | 8/8 |
| `cl-025` | cannot_link | `Unable to complete checkout for order 15 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 3 items with a combined total of 249.90 TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job` | `Unable to complete checkout for order 16 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 3 items with a combined total of 249.90 TRY, so the order was marked as cancelled and will be reviewed by the scheduler during the next run of the reconciliation job` | one critical word inside a long shared text | 8/8 |
| `cl-027` | cannot_link | `Payment intent pi_3Nq8Lk2eZvKa1 succeeded amount=12000 currency=TRY` | `Payment intent pi_3NqGg7hIjKl9m failed amount=12000 currency=TRY` | succeeded vs failed | 8/8 |
| `cl-028` | cannot_link | `Storage disk s3 is read-only` | `Storage disk s3 is unreachable` | similar singletons | 8/8 |
| `cl-030` | cannot_link | `HTTP request returned status code 404: {"error":"not_found","id":15}` | `HTTP request returned status code 500: {"error":"internal","trace":"a1b2c3"}` | 404 vs 500 | 8/8 |
| `cl-031` | cannot_link | `HTTP request returned status code 500: {"error":"internal","trace":"a1b2c3"}` | `HTTP request returned status code 503: {"error":"maintenance","retry_after":30}` | 500 vs 503 | 8/8 |
| `cl-032` | cannot_link | `203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 200 1532 18ms` | `203.0.113.5 "GET /api/v1/orders/999999 HTTP/1.1" 404 112 4ms` | access log 200 vs 404, same client | 8/8 |
| `cl-033` | cannot_link | `203.0.113.5 "GET /api/v1/orders/999999 HTTP/1.1" 404 112 4ms` | `203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 500 312 3020ms` | access log 404 vs 500 | 8/8 |
| `cl-034` | cannot_link | `Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3` | `Retrying transaction after SQLSTATE[HY000] (1205) attempt 1 of 3` | same retry text, deadlock vs lock wait timeout | 8/8 |
| `cl-036` | cannot_link | `Import row 15 rejected: SQLSTATE[23000] code 1062` | `Import row 17 rejected: SQLSTATE[23000] code 1452` | same SQLSTATE, code 1062 vs 1452 | 8/8 |
| `cl-037` | cannot_link | `Import row 211 rejected: SQLSTATE[23000] code 1062` | `Import row 88 rejected: SQLSTATE[23000] code 1048` | same SQLSTATE, code 1062 vs 1048 | 8/8 |
| `cl-038` | cannot_link | `Import row 88 rejected: SQLSTATE[23000] code 1048` | `Import row 412 rejected: SQLSTATE[22001] code 1406` | similar singletons, different SQLSTATE and code | 8/8 |
| `cl-046` | cannot_link | `Two-factor challenge passed for user 381` | `Two-factor challenge failed for user 381` | passed vs failed, same user | 8/8 |
| `cl-047` | cannot_link | `Kullanıcı girişi başarılı: ayse@example.test (IP 203.0.113.9)` | `Kullanıcı girişi başarısız: ayse@example.test (IP 203.0.113.200)` | başarılı vs başarısız | 8/8 |
| `cl-048` | cannot_link | `[App\Jobs\ResizeImage] job 4812 failed on queue media: Illuminate\Queue\TimeoutExceededException` | `[App\Jobs\ResizeImage] job 7002 failed on queue default: Illuminate\Queue\TimeoutExceededException` | queue names are identity: media vs default | 8/8 |
| `cl-049` | cannot_link | `[App\Jobs\ResizeImage] job 4812 failed on queue media: Illuminate\Queue\TimeoutExceededException` | `[App\Jobs\ResizeImage] job 8001 failed on queue media: Illuminate\Database\Eloquent\ModelNotFoundException` | same queue, different exception class | 8/8 |
| `cl-052` | cannot_link | `Partner API GET /v2/stock latency 85ms` | `Partner API GET /v2/stock timeout 5000ms` | latency vs timeout | 8/8 |
| `cl-054` | cannot_link | `Ödeme başarılı: sipariş 1042, tutar 249.90 ₺` | `Ödeme başarısız: sipariş 1044, tutar 249.90 ₺` | başarılı vs başarısız | 8/8 |
| `cl-056` | cannot_link | `Scheduled report generation for tenant 15 finished after processing 1200 rows across 4 sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` | `Scheduled report generation for tenant 15 finished after processing 1250 rows across 4 sheets; the export file was refused by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` | one critical word inside a long shared text | 8/8 |
| `cl-057` | cannot_link | `Session df98afc7-23e8-4a5a-a8cb-c5a0bdeb78a8 started for user 381 from 203.0.113.24` | `Session df98afc7-23e8-4a5a-a8cb-c5a0bdeb78a8 ended for user 381 from 203.0.113.24` | started vs ended, same session UUID | 8/8 |

## Bütün vakalar

### `ml-001` · must_link · development

- Gerekçe: same 404 event for a different host and path
- Etiketler: `http`, `url`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-http-001` | `dev.http.request-status-404` | `HTTP request to https://api.catalog.test/v1/products/15 returned status 404` |
| `dev-http-004` | `dev.http.request-status-404` | `HTTP request to https://cdn.example.test/img/1042.jpg returned status 404` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-002` · must_link · development

- Gerekçe: same duplicate-key error for another order reference and user
- Etiketler: `sqlstate`, `driver-code`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-database-001` | `dev.db.sqlstate-23000-1062-order-reference` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-0001' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-0001, 381)) `` |
| `dev-database-005` | `dev.db.sqlstate-23000-1062-order-reference` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-1200' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-1200, 15)) `` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-003` · must_link · development

- Gerekçe: same PostgreSQL unique violation for another e-mail address
- Etiketler: `sqlstate`, `email`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-database-033` | `dev.db.sqlstate-23505-pgsql-unique` | `SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "customers_email_unique" DETAIL: Key (email)=(ayse@example.test) already exists.` |
| `dev-database-038` | `dev.db.sqlstate-23505-pgsql-unique` | `SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "customers_email_unique" DETAIL: Key (email)=(can.demir@example.test) already exists.` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-004` · must_link · development

- Gerekçe: same deadlock with different balance and id
- Etiketler: `sqlstate`, `sql`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-database-016` | `dev.db.sqlstate-40001-1213-wallets` | `` SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 120.5 where `id` = 15) `` |
| `dev-database-019` | `dev.db.sqlstate-40001-1213-wallets` | `` SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 1999.99 where `id` = 7) `` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-005` · must_link · development

- Gerekçe: same SELECT with a different duration and customer id
- Etiketler: `sql`, `measurement`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-sql-001` | `dev.sql.select-invoices` | `` [query] 245.31ms select * from `invoices` where `customer_id` = 381 and `status` = 'open' `` |
| `dev-sql-004` | `dev.sql.select-invoices` | `` [query] 33ms select * from `invoices` where `customer_id` = 7 and `status` = 'open' `` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-006` · must_link · development

- Gerekçe: same cURL 28 timeout against a different host
- Etiketler: `curl`, `timeout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-curl-001` | `dev.curl.28-connection-timeout` | `cURL error 28: Connection timed out after 5001 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://api.shipping.test/v1/rates` |
| `dev-curl-003` | `dev.curl.28-connection-timeout` | `cURL error 28: Connection timed out after 10001 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://api.payments.test/v1/charges` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-007` · must_link · development

- Gerekçe: same cURL 7 refusal from another IP and port
- Etiketler: `curl`, `ip`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-curl-009` | `dev.curl.7-connect-refused` | `cURL error 7: Failed to connect to 10.0.5.31 port 8443 after 3 ms: Connection refused (see https://curl.example.test/libcurl-errors.html) for https://inventory.example.test/api/stock` |
| `dev-curl-013` | `dev.curl.7-connect-refused` | `cURL error 7: Failed to connect to 198.51.100.142 port 443 after 27 ms: Connection refused (see https://curl.example.test/libcurl-errors.html) for https://api.payments.test/v1/charges` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-008` · must_link · development

- Gerekçe: same successful login for another user id and IP
- Etiketler: `auth`, `ip`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-auth-001` | `dev.auth.login-succeeded` | `Login succeeded for user_id=381 ip=203.0.113.24` |
| `dev-auth-010` | `dev.auth.login-succeeded` | `Login succeeded for user_id=42 ip=127.0.0.1` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-009` · must_link · development

- Gerekçe: job class names are variables in this family
- Etiketler: `queue`, `job-class`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-queue-001` | `dev.queue.max-attempts` | `App\Jobs\GenerateInvoicePdf has been attempted too many times or run too long. The job may have previously timed out.` |
| `dev-queue-002` | `dev.queue.max-attempts` | `App\Jobs\SyncStockLevels has been attempted too many times or run too long. The job may have previously timed out.` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-010` · must_link · development

- Gerekçe: same dispatch on the emails queue with a different UUID and job class
- Etiketler: `queue`, `uuid`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-queue-009` | `dev.queue.dispatched-emails` | `Job dispatched: id=61837f05-81eb-43c3-823d-e774478833de class=App\Jobs\SendOrderConfirmation queue=emails` |
| `dev-queue-013` | `dev.queue.dispatched-emails` | `Job dispatched: id=451fe653-fa7e-4850-b88e-c4c40c874314 class=App\Jobs\SendNewsletter queue=emails` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-011` · must_link · development

- Gerekçe: same Redis refusal on another node
- Etiketler: `cache`, `ip`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-cache-001` | `dev.cache.redis-refused` | `Cache store [redis] unavailable: Connection refused (10.0.3.21:6379)` |
| `dev-cache-009` | `dev.cache.redis-refused` | `Cache store [redis] unavailable: Connection refused (10.0.3.25:6379)` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-012` · must_link · development

- Gerekçe: 20ms and 200ms are the same latency event
- Etiketler: `measurement`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-api-001` | `dev.api.inventory-latency` | `Upstream inventory-service responded in 20ms` |
| `dev-api-002` | `dev.api.inventory-latency` | `Upstream inventory-service responded in 200ms` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-013` · must_link · development

- Gerekçe: same webhook log line with a different JSON payload
- Etiketler: `json`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-json-001` | `dev.json.webhook-payload` | `Webhook payload received {"event":"order.paid","order_id":15,"amount":120.5}` |
| `dev-json-004` | `dev.json.webhook-payload` | `Webhook payload received {"event":"order.paid","order_id":1042,"amount":1999.99}` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-014` · must_link · development

- Gerekçe: same Turkish login message for another user and IP
- Etiketler: `unicode`, `turkish`, `ip`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-unicode-001` | `dev.unicode.oturum-acildi` | `Oturum açıldı: kullanıcı=381, IP=203.0.113.24` |
| `dev-unicode-008` | `dev.unicode.oturum-acildi` | `Oturum açıldı: kullanıcı=381, IP=192.0.2.201` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-015` · must_link · development

- Gerekçe: same refund message with different customer names (Turkish letters)
- Etiketler: `unicode`, `turkish`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-unicode-020` | `dev.unicode.iade-talebi` | `İade talebi oluşturuldu: müşteri Ayşe Çelik, tutar 249.90 TL` |
| `dev-unicode-023` | `dev.unicode.iade-talebi` | `İade talebi oluşturuldu: müşteri Şükrü Öztürk, tutar 15 TL` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-016` · must_link · development

- Gerekçe: same long message with different order, item count and total
- Etiketler: `long`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-long-001` | `dev.long.checkout-pending` | `Unable to complete checkout for order 15 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 3 items with a combined total of 249.90 TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job` |
| `dev-long-005` | `dev.long.checkout-pending` | `Unable to complete checkout for order 381 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 5 items with a combined total of 640.25 TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-017` · must_link · development

- Gerekçe: same event with a different UUID and e-mail address
- Etiketler: `uuid`, `email`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-ids-001` | `dev.ids.invoice-emailed` | `Invoice 299604fd-33b1-4522-9497-a59e5b51103c emailed to ayse@example.test` |
| `dev-ids-009` | `dev.ids.invoice-emailed` | `Invoice b5e7598a-7fd5-4211-8345-954eaedc67b5 emailed to selin@example.test` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-018` · must_link · development

- Gerekçe: same success with a different intent id and amount
- Etiketler: `success-failure`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-payment-001` | `dev.payment.intent-succeeded` | `Payment intent pi_3Nq8Lk2eZvKa1 succeeded amount=12000 currency=TRY` |
| `dev-payment-006` | `dev.payment.intent-succeeded` | `Payment intent pi_3NqDd4eFgHi6j succeeded amount=990 currency=TRY` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-019` · must_link · development

- Gerekçe: literal '*' tokens shared, interval and command differ
- Etiketler: `literal-wildcard`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-literal-001` | `dev.literal.cron-registered` | `Cron expression '*/5 * * * *' registered for reports:daily` |
| `dev-literal-003` | `dev.literal.cron-registered` | `Cron expression '*/15 * * * *' registered for invoices:remind` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-020` · must_link · development

- Gerekçe: mailable class names are variables
- Etiketler: `email`, `job-class`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-mail-001` | `dev.mail.sent` | `Mail sent to ayse@example.test mailable=App\Mail\OrderShipped` |
| `dev-mail-006` | `dev.mail.sent` | `Mail sent to zeynep@example.test mailable=App\Mail\InvoiceReady` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-021` · must_link · evaluation

- Gerekçe: same 404 with a different JSON body
- Etiketler: `http`, `json`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-http-001` | `eval.http.client-status-404` | `HTTP request returned status code 404: {"error":"not_found","id":15}` |
| `eval-http-007` | `eval.http.client-status-404` | `HTTP request returned status code 404: {"error":"not_found","sku":"KX-2048"}` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-022` · must_link · evaluation

- Gerekçe: same access-log row for another client, order and duration
- Etiketler: `http`, `ip`, `measurement`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-http-018` | `eval.http.access-get-200` | `203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 200 1532 18ms` |
| `eval-http-027` | `eval.http.access-get-200` | `127.0.0.1 "GET /api/v1/orders/5120 HTTP/1.1" 200 1404 3ms` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-023` · must_link · evaluation

- Gerekçe: same view error on a Unix and a Windows machine
- Etiketler: `path`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-http-038` | `eval.http.vite-manifest-view` | `Unable to locate file in Vite manifest: resources/css/app.css. (View: /var/www/shop/resources/views/layouts/app.blade.php)` |
| `eval-http-040` | `eval.http.vite-manifest-view` | `Unable to locate file in Vite manifest: resources/css/app.css. (View: C:\Users\Deniz\Herd\shop\resources\views\layouts\app.blade.php)` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-024` · must_link · evaluation

- Gerekçe: same retry with different attempt counters
- Etiketler: `sqlstate`, `driver-code`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-database-001` | `eval.db.retry-40001-1213` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3` |
| `eval-database-008` | `eval.db.retry-40001-1213` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 2 of 10` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-025` · must_link · evaluation

- Gerekçe: same rejected import with a different row number
- Etiketler: `sqlstate`, `driver-code`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-database-015` | `eval.db.import-row-23000-1062` | `Import row 15 rejected: SQLSTATE[23000] code 1062` |
| `eval-database-020` | `eval.db.import-row-23000-1062` | `Import row 12001 rejected: SQLSTATE[23000] code 1062` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-026` · must_link · evaluation

- Gerekçe: same SELECT with a different duration and user id
- Etiketler: `sql`, `measurement`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-sql-001` | `eval.sql.select-payments` | `Query took 1.82s on connection mysql: SELECT id, total FROM payments WHERE user_id = 15` |
| `eval-sql-005` | `eval.sql.select-payments` | `Query took 3.71s on connection mysql: SELECT id, total FROM payments WHERE user_id = 99812` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-027` · must_link · evaluation

- Gerekçe: same cURL 28 timeout with different counters
- Etiketler: `curl`, `timeout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-curl-001` | `eval.curl.28-shipping-quote` | `Shipping quote request failed: [curl 28] Operation timed out after 8000 milliseconds with 0 out of 0 bytes received` |
| `eval-curl-007` | `eval.curl.28-shipping-quote` | `Shipping quote request failed: [curl 28] Operation timed out after 30001 milliseconds with 0 out of 0 bytes received` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-028` · must_link · evaluation

- Gerekçe: same login for another e-mail and IP
- Etiketler: `auth`, `email`, `ip`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-auth-001` | `eval.auth.user-logged-in` | `User ayse@example.test logged in via password from 198.51.100.7` |
| `eval-auth-010` | `eval.auth.user-logged-in` | `User burak@example.test logged in via password from 127.0.0.1` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-029` · must_link · evaluation

- Gerekçe: same timeout on queue media for a different job class
- Etiketler: `queue`, `job-class`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-queue-001` | `eval.queue.media-timeout` | `[App\Jobs\ResizeImage] job 4812 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-004` | `eval.queue.media-timeout` | `[App\Jobs\TranscodeVideo] job 5002 failed on queue media: Illuminate\Queue\TimeoutExceededException` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-030` · must_link · evaluation

- Gerekçe: same Redis timeout on another node
- Etiketler: `cache`, `timeout`, `ip`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-cache-001` | `eval.cache.redis-error-timeout` | `Redis error on 10.0.3.31:6379: Connection timed out` |
| `eval-cache-008` | `eval.cache.redis-error-timeout` | `Redis error on 10.0.3.35:6379: Connection timed out` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-031` · must_link · evaluation

- Gerekçe: 20ms and 200ms are the same latency event
- Etiketler: `measurement`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-api-002` | `eval.api.partner-latency` | `Partner API GET /v2/stock latency 20ms` |
| `eval-api-003` | `eval.api.partner-latency` | `Partner API GET /v2/stock latency 200ms` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-032` · must_link · evaluation

- Gerekçe: same event, JSON payload with an extra key
- Etiketler: `json`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-json-001` | `eval.json.order-created` | `Order created {"order_id":15,"user_id":381}` |
| `eval-json-005` | `eval.json.order-created` | `Order created {"order_id":1043,"user_id":64,"coupon":"YAZ10"}` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-033` · must_link · evaluation

- Gerekçe: same Turkish payment message with other order and amount
- Etiketler: `unicode`, `turkish`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-unicode-001` | `eval.unicode.odeme-basarili` | `Ödeme başarılı: sipariş 1042, tutar 249.90 ₺` |
| `eval-unicode-007` | `eval.unicode.odeme-basarili` | `Ödeme başarılı: sipariş 3010, tutar 4999 ₺` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-034` · must_link · evaluation

- Gerekçe: discount codes (with Turkish letters) are variables
- Etiketler: `unicode`, `turkish`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-unicode-015` | `eval.unicode.indirim-kodu` | `İndirim kodu GÜZ2026 uygulandı` |
| `eval-unicode-016` | `eval.unicode.indirim-kodu` | `İndirim kodu KIŞ15 uygulandı` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-035` · must_link · evaluation

- Gerekçe: same long message with different tenant and counters
- Etiketler: `long`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-long-001` | `eval.long.report-accepted` | `Scheduled report generation for tenant 15 finished after processing 1200 rows across 4 sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |
| `eval-long-003` | `eval.long.report-accepted` | `Scheduled report generation for tenant 7 finished after processing 40210 rows across 12 sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `ml-036` · must_link · evaluation

- Gerekçe: same session start with a different UUID, user and IP
- Etiketler: `uuid`, `ip`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-ids-001` | `eval.ids.session-started` | `Session df98afc7-23e8-4a5a-a8cb-c5a0bdeb78a8 started for user 381 from 203.0.113.24` |
| `eval-ids-008` | `eval.ids.session-started` | `Session 09d1b187-2f21-4432-be41-6a58cb749477 started for user 15 from 127.0.0.1` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-001` · cannot_link · development

- Gerekçe: 404 vs 500
- Etiketler: `http`, `semantic-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-http-001` | `dev.http.request-status-404` | `HTTP request to https://api.catalog.test/v1/products/15 returned status 404` |
| `dev-http-011` | `dev.http.request-status-500` | `HTTP request to https://api.payments.test/v1/charges returned status 500` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-002` · cannot_link · development

- Gerekçe: 500 vs 503 for the same URL
- Etiketler: `http`, `semantic-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-http-011` | `dev.http.request-status-500` | `HTTP request to https://api.payments.test/v1/charges returned status 500` |
| `dev-http-016` | `dev.http.request-status-503` | `HTTP request to https://api.payments.test/v1/charges returned status 503` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-003` · cannot_link · development

- Gerekçe: 404 vs 503
- Etiketler: `http`, `semantic-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-http-002` | `dev.http.request-status-404` | `HTTP request to https://api.catalog.test/v1/products/99 returned status 404` |
| `dev-http-018` | `dev.http.request-status-503` | `HTTP request to https://api.shipping.test/v2/rates returned status 503` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-004` · cannot_link · development

- Gerekçe: GET vs DELETE method not allowed
- Etiketler: `http`, `same-prefix`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-http-024` | `dev.http.method-get-not-allowed` | `MethodNotAllowedHttpException: The GET method is not supported for route api/checkout. Supported methods: POST.` |
| `dev-http-025` | `dev.http.method-delete-not-allowed` | `MethodNotAllowedHttpException: The DELETE method is not supported for route api/cart/15. Supported methods: GET, HEAD.` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-005` · cannot_link · development

- Gerekçe: same SQLSTATE 23000, driver code 1062 vs 1452
- Etiketler: `sqlstate`, `driver-code`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-database-001` | `dev.db.sqlstate-23000-1062-order-reference` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-0001' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-0001, 381)) `` |
| `dev-database-009` | `dev.db.sqlstate-23000-1452-order-items` | `` SQLSTATE[23000]: Integrity constraint violation: 1452 Cannot add or update a child row: a foreign key constraint fails (`shop`.`order_items`, CONSTRAINT `order_items_order_id_foreign` FOREIGN KEY (`order_id`) REFERENCES `orders` (`id`)) (Connection: mysql, SQL: insert into `order_items` (`order_id`, `product_id`) values (99001, 7)) `` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-006` · cannot_link · development

- Gerekçe: same SQLSTATE 23000, driver code 1062 vs 1048
- Etiketler: `sqlstate`, `driver-code`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-database-002` | `dev.db.sqlstate-23000-1062-order-reference` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-0002' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-0002, 1024)) `` |
| `dev-database-013` | `dev.db.sqlstate-23000-1048-not-null` | `SQLSTATE[23000]: Integrity constraint violation: 1048 Column 'customer_id' cannot be null` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-007` · cannot_link · development

- Gerekçe: deadlock 40001/1213 vs lock wait timeout HY000/1205 on the same query
- Etiketler: `sqlstate`, `driver-code`, `timeout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-database-016` | `dev.db.sqlstate-40001-1213-wallets` | `` SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 120.5 where `id` = 15) `` |
| `dev-database-021` | `dev.db.sqlstate-hy000-1205-wallets` | `` SQLSTATE[HY000]: General error: 1205 Lock wait timeout exceeded; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 310 where `id` = 15) `` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-008` · cannot_link · development

- Gerekçe: same code 2002, missing socket vs connection refused
- Etiketler: `driver-code`, `same-prefix`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-database-023` | `dev.db.sqlstate-hy000-2002-socket` | `` SQLSTATE[HY000] [2002] No such file or directory (Connection: mysql, SQL: select * from `sessions` where `id` = Xk9pQ2rT7vW1yZ3a limit 1) `` |
| `dev-database-027` | `dev.db.sqlstate-hy000-2002-refused` | `` SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `sessions` where `id` = Qw3Er5Ty7Ui9Op1A limit 1) `` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-009` · cannot_link · development

- Gerekçe: SELECT vs UPDATE on the same table
- Etiketler: `sql`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-sql-001` | `dev.sql.select-invoices` | `` [query] 245.31ms select * from `invoices` where `customer_id` = 381 and `status` = 'open' `` |
| `dev-sql-010` | `dev.sql.update-invoices` | `` [query] 88.1ms update `invoices` set `status` = 'paid', `paid_at` = '2026-11-03T10:15:00' where `id` = 501 `` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-010` · cannot_link · development

- Gerekçe: UPDATE vs DELETE on the same table
- Etiketler: `sql`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-sql-011` | `dev.sql.update-invoices` | `` [query] 14.02ms update `invoices` set `status` = 'paid', `paid_at` = '2026-11-03T10:16:42' where `id` = 502 `` |
| `dev-sql-015` | `dev.sql.delete-invoices` | `` [query] 12.04ms delete from `invoices` where `id` = 503 `` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-011` · cannot_link · development

- Gerekçe: cURL 28 vs 7 for the same endpoint
- Etiketler: `curl`, `timeout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-curl-001` | `dev.curl.28-connection-timeout` | `cURL error 28: Connection timed out after 5001 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://api.shipping.test/v1/rates` |
| `dev-curl-011` | `dev.curl.7-connect-refused` | `cURL error 7: Failed to connect to 192.0.2.45 port 443 after 12 ms: Connection refused (see https://curl.example.test/libcurl-errors.html) for https://api.shipping.test/v1/rates` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-012` · cannot_link · development

- Gerekçe: cURL 7 vs 6
- Etiketler: `curl`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-curl-009` | `dev.curl.7-connect-refused` | `cURL error 7: Failed to connect to 10.0.5.31 port 8443 after 3 ms: Connection refused (see https://curl.example.test/libcurl-errors.html) for https://inventory.example.test/api/stock` |
| `dev-curl-015` | `dev.curl.6-resolve-host` | `cURL error 6: Could not resolve host: inventory.example.test (see https://curl.example.test/libcurl-errors.html) for https://inventory.example.test/api/stock` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-013` · cannot_link · development

- Gerekçe: login succeeded vs failed
- Etiketler: `auth`, `success-failure`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-auth-001` | `dev.auth.login-succeeded` | `Login succeeded for user_id=381 ip=203.0.113.24` |
| `dev-auth-011` | `dev.auth.login-failed` | `Login failed for user_id=381 ip=203.0.113.99` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-014` · cannot_link · development

- Gerekçe: login vs logout for the same user and IP
- Etiketler: `auth`, `login-logout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-auth-001` | `dev.auth.login-succeeded` | `Login succeeded for user_id=381 ip=203.0.113.24` |
| `dev-auth-017` | `dev.auth.logout-succeeded` | `Logout succeeded for user_id=381 ip=203.0.113.24` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-015` · cannot_link · development

- Gerekçe: queue names are identity: emails vs default
- Etiketler: `queue`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-queue-011` | `dev.queue.dispatched-emails` | `Job dispatched: id=bf1fd5c9-36d8-4729-b605-bc2ad3170f15 class=App\Jobs\SendOrderConfirmation queue=emails` |
| `dev-queue-017` | `dev.queue.dispatched-default` | `Job dispatched: id=940a741b-8ae0-4135-a19c-793c2626184c class=App\Jobs\SendOrderConfirmation queue=default` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-016` · cannot_link · development

- Gerekçe: different exception class
- Etiketler: `queue`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-queue-018` | `dev.queue.failed-emails-connection-exception` | `Job failed: id=ba4ee519-bb90-4e5e-b58f-dd4d69f1a50a class=App\Jobs\SendInvoiceMail queue=emails exception=Illuminate\Http\Client\ConnectionException` |
| `dev-queue-022` | `dev.queue.failed-emails-model-not-found` | `Job failed: id=be290d1e-75fc-41bf-a650-665f016692ff class=App\Jobs\SendOrderConfirmation queue=emails exception=Illuminate\Database\Eloquent\ModelNotFoundException` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-017` · cannot_link · development

- Gerekçe: refused vs timed out on the same node
- Etiketler: `cache`, `timeout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-cache-001` | `dev.cache.redis-refused` | `Cache store [redis] unavailable: Connection refused (10.0.3.21:6379)` |
| `dev-cache-010` | `dev.cache.redis-timeout` | `Cache store [redis] unavailable: Connection timed out (10.0.3.21:6379)` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-018` · cannot_link · development

- Gerekçe: NOAUTH vs WRONGPASS on the same node
- Etiketler: `cache`, `auth`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-cache-015` | `dev.cache.redis-noauth` | `Cache store [redis] unavailable: NOAUTH Authentication required. (10.0.3.24:6379)` |
| `dev-cache-017` | `dev.cache.redis-wrongpass` | `Cache store [redis] unavailable: WRONGPASS invalid username-password pair or user is disabled. (10.0.3.24:6379)` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-019` · cannot_link · development

- Gerekçe: cache hit vs miss for the same key
- Etiketler: `cache`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-cache-024` | `dev.cache.hit` | `Cache hit: product:15:price` |
| `dev-cache-034` | `dev.cache.miss` | `Cache miss: product:15:price` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-020` · cannot_link · development

- Gerekçe: latency vs timeout
- Etiketler: `measurement`, `timeout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-api-001` | `dev.api.inventory-latency` | `Upstream inventory-service responded in 20ms` |
| `dev-api-010` | `dev.api.inventory-timeout` | `Upstream inventory-service timed out after 5000ms` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-021` · cannot_link · development

- Gerekçe: same field, rule required vs unique
- Etiketler: `json`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-json-007` | `dev.json.validation-required` | `Validation failed: {"field": "email", "rule": "required"}` |
| `dev-json-012` | `dev.json.validation-unique` | `Validation failed: {"field": "email", "rule": "unique"}` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-022` · cannot_link · development

- Gerekçe: açıldı vs kapatıldı (login vs logout)
- Etiketler: `turkish`, `login-logout`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-unicode-001` | `dev.unicode.oturum-acildi` | `Oturum açıldı: kullanıcı=381, IP=203.0.113.24` |
| `dev-unicode-009` | `dev.unicode.oturum-kapatildi` | `Oturum kapatıldı: kullanıcı=381, IP=203.0.113.24` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-023` · cannot_link · development

- Gerekçe: payment received vs rejected (Turkish)
- Etiketler: `turkish`, `success-failure`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-unicode-013` | `dev.unicode.siparis-odeme-alindi` | `Sipariş #1042 için ödeme alındı` |
| `dev-unicode-018` | `dev.unicode.siparis-odeme-reddedildi` | `Sipariş #1044 için ödeme reddedildi` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-024` · cannot_link · development

- Gerekçe: short messages differing in one word
- Etiketler: `short`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-short-001` | `dev.short.heartbeat-ok` | `Heartbeat ok` |
| `dev-short-004` | `dev.short.heartbeat-missed` | `Heartbeat missed` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-025` · cannot_link · development

- Gerekçe: one critical word inside a long shared text
- Etiketler: `long`, `same-prefix`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-long-001` | `dev.long.checkout-pending` | `Unable to complete checkout for order 15 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 3 items with a combined total of 249.90 TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job` |
| `dev-long-006` | `dev.long.checkout-cancelled` | `Unable to complete checkout for order 16 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 3 items with a combined total of 249.90 TRY, so the order was marked as cancelled and will be reviewed by the scheduler during the next run of the reconciliation job` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-026` · cannot_link · development

- Gerekçe: emailed vs bounced
- Etiketler: `uuid`, `email`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-ids-001` | `dev.ids.invoice-emailed` | `Invoice 299604fd-33b1-4522-9497-a59e5b51103c emailed to ayse@example.test` |
| `dev-ids-010` | `dev.ids.invoice-bounced` | `Invoice cdc708f8-5011-44b0-9f44-e4630ba8cc91 bounced for zeynep@example.test` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-027` · cannot_link · development

- Gerekçe: succeeded vs failed
- Etiketler: `success-failure`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-payment-001` | `dev.payment.intent-succeeded` | `Payment intent pi_3Nq8Lk2eZvKa1 succeeded amount=12000 currency=TRY` |
| `dev-payment-009` | `dev.payment.intent-failed` | `Payment intent pi_3NqGg7hIjKl9m failed amount=12000 currency=TRY` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-028` · cannot_link · development

- Gerekçe: similar singletons
- Etiketler: `same-prefix`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-storage-005` | `dev.storage.disk-read-only` | `Storage disk s3 is read-only` |
| `dev-storage-006` | `dev.storage.disk-unreachable` | `Storage disk s3 is unreachable` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-029` · cannot_link · development

- Gerekçe: SMTP 535 vs 550
- Etiketler: `semantic-code`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `dev-mail-007` | `dev.mail.smtp-535` | `Expected response code "250" but got code "535", with message "535 5.7.8 Authentication credentials invalid".` |
| `dev-mail-008` | `dev.mail.smtp-550` | `Expected response code "250" but got code "550", with message "550 5.1.1 Mailbox unavailable".` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-030` · cannot_link · evaluation

- Gerekçe: 404 vs 500
- Etiketler: `http`, `semantic-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-http-001` | `eval.http.client-status-404` | `HTTP request returned status code 404: {"error":"not_found","id":15}` |
| `eval-http-010` | `eval.http.client-status-500` | `HTTP request returned status code 500: {"error":"internal","trace":"a1b2c3"}` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-031` · cannot_link · evaluation

- Gerekçe: 500 vs 503
- Etiketler: `http`, `semantic-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-http-010` | `eval.http.client-status-500` | `HTTP request returned status code 500: {"error":"internal","trace":"a1b2c3"}` |
| `eval-http-015` | `eval.http.client-status-503` | `HTTP request returned status code 503: {"error":"maintenance","retry_after":30}` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-032` · cannot_link · evaluation

- Gerekçe: access log 200 vs 404, same client
- Etiketler: `http`, `semantic-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-http-018` | `eval.http.access-get-200` | `203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 200 1532 18ms` |
| `eval-http-028` | `eval.http.access-get-404` | `203.0.113.5 "GET /api/v1/orders/999999 HTTP/1.1" 404 112 4ms` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-033` · cannot_link · evaluation

- Gerekçe: access log 404 vs 500
- Etiketler: `http`, `semantic-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-http-028` | `eval.http.access-get-404` | `203.0.113.5 "GET /api/v1/orders/999999 HTTP/1.1" 404 112 4ms` |
| `eval-http-032` | `eval.http.access-get-500` | `203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 500 312 3020ms` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-034` · cannot_link · evaluation

- Gerekçe: same retry text, deadlock vs lock wait timeout
- Etiketler: `sqlstate`, `driver-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-database-001` | `eval.db.retry-40001-1213` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3` |
| `eval-database-009` | `eval.db.retry-hy000-1205` | `Retrying transaction after SQLSTATE[HY000] (1205) attempt 1 of 3` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-035` · cannot_link · evaluation

- Gerekçe: retrying vs giving up
- Etiketler: `sqlstate`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-database-002` | `eval.db.retry-40001-1213` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 2 of 3` |
| `eval-database-013` | `eval.db.giveup-40001-1213` | `Giving up transaction after SQLSTATE[40001] (1213) attempt 3 of 3` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-036` · cannot_link · evaluation

- Gerekçe: same SQLSTATE, code 1062 vs 1452
- Etiketler: `sqlstate`, `driver-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-database-015` | `eval.db.import-row-23000-1062` | `Import row 15 rejected: SQLSTATE[23000] code 1062` |
| `eval-database-021` | `eval.db.import-row-23000-1452` | `Import row 17 rejected: SQLSTATE[23000] code 1452` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-037` · cannot_link · evaluation

- Gerekçe: same SQLSTATE, code 1062 vs 1048
- Etiketler: `sqlstate`, `driver-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-database-017` | `eval.db.import-row-23000-1062` | `Import row 211 rejected: SQLSTATE[23000] code 1062` |
| `eval-database-024` | `eval.db.import-row-23000-1048` | `Import row 88 rejected: SQLSTATE[23000] code 1048` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-038` · cannot_link · evaluation

- Gerekçe: similar singletons, different SQLSTATE and code
- Etiketler: `sqlstate`, `driver-code`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-database-024` | `eval.db.import-row-23000-1048` | `Import row 88 rejected: SQLSTATE[23000] code 1048` |
| `eval-database-025` | `eval.db.import-row-22001-1406` | `Import row 412 rejected: SQLSTATE[22001] code 1406` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-039` · cannot_link · evaluation

- Gerekçe: PostgreSQL 40P01 vs 40001
- Etiketler: `sqlstate`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-database-026` | `eval.db.pgsql-40p01-deadlock` | `SQLSTATE[40P01]: Deadlock detected: 7 ERROR: deadlock detected DETAIL: Process 4211 waits for ShareLock on transaction 99812; blocked by process 4212.` |
| `eval-database-031` | `eval.db.pgsql-40001-serialization` | `SQLSTATE[40001]: Serialization failure: 7 ERROR: could not serialize access due to concurrent update (Connection: pgsql, SQL: update "stocks" set "quantity" = 4 where "id" = 15)` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-040` · cannot_link · evaluation

- Gerekçe: driver code 2006 vs 2013
- Etiketler: `driver-code`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-database-034` | `eval.db.mysql-2006-gone-away` | `SQLSTATE[HY000] [2006] MySQL server has gone away` |
| `eval-database-035` | `eval.db.mysql-2013-lost-connection` | `SQLSTATE[HY000] [2013] Lost connection to MySQL server during query` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-041` · cannot_link · evaluation

- Gerekçe: SELECT vs UPDATE on the same table
- Etiketler: `sql`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-sql-001` | `eval.sql.select-payments` | `Query took 1.82s on connection mysql: SELECT id, total FROM payments WHERE user_id = 15` |
| `eval-sql-007` | `eval.sql.update-payments` | `Query took 1.13s on connection mysql: UPDATE payments SET status = 'refunded' WHERE id = 5001` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-042` · cannot_link · evaluation

- Gerekçe: UPDATE vs DELETE on the same table
- Etiketler: `sql`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-sql-007` | `eval.sql.update-payments` | `Query took 1.13s on connection mysql: UPDATE payments SET status = 'refunded' WHERE id = 5001` |
| `eval-sql-010` | `eval.sql.delete-payments` | `Query took 1.5s on connection mysql: DELETE FROM payments WHERE id = 5003` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-043` · cannot_link · evaluation

- Gerekçe: cURL 28 vs 7
- Etiketler: `curl`, `timeout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-curl-001` | `eval.curl.28-shipping-quote` | `Shipping quote request failed: [curl 28] Operation timed out after 8000 milliseconds with 0 out of 0 bytes received` |
| `eval-curl-009` | `eval.curl.7-shipping-quote` | `Shipping quote request failed: [curl 7] Failed to connect to carrier.example.test port 443: Connection refused` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-044` · cannot_link · evaluation

- Gerekçe: cURL 60 vs 52
- Etiketler: `curl`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-curl-015` | `eval.curl.60-shipping-quote` | `Shipping quote request failed: [curl 60] SSL certificate problem: certificate has expired` |
| `eval-curl-016` | `eval.curl.52-shipping-quote` | `Shipping quote request failed: [curl 52] Empty reply from server` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-045` · cannot_link · evaluation

- Gerekçe: logged in vs logged out, same user and IP
- Etiketler: `auth`, `login-logout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-auth-001` | `eval.auth.user-logged-in` | `User ayse@example.test logged in via password from 198.51.100.7` |
| `eval-auth-011` | `eval.auth.user-logged-out` | `User ayse@example.test logged out from 198.51.100.7` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-046` · cannot_link · evaluation

- Gerekçe: passed vs failed, same user
- Etiketler: `auth`, `success-failure`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-auth-020` | `eval.auth.two-factor-passed` | `Two-factor challenge passed for user 381` |
| `eval-auth-024` | `eval.auth.two-factor-failed` | `Two-factor challenge failed for user 381` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-047` · cannot_link · evaluation

- Gerekçe: başarılı vs başarısız
- Etiketler: `turkish`, `success-failure`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-auth-027` | `eval.auth.tr-giris-basarili` | `Kullanıcı girişi başarılı: ayse@example.test (IP 203.0.113.9)` |
| `eval-auth-031` | `eval.auth.tr-giris-basarisiz` | `Kullanıcı girişi başarısız: ayse@example.test (IP 203.0.113.200)` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-048` · cannot_link · evaluation

- Gerekçe: queue names are identity: media vs default
- Etiketler: `queue`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-queue-001` | `eval.queue.media-timeout` | `[App\Jobs\ResizeImage] job 4812 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-010` | `eval.queue.default-timeout` | `[App\Jobs\ResizeImage] job 7002 failed on queue default: Illuminate\Queue\TimeoutExceededException` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-049` · cannot_link · evaluation

- Gerekçe: same queue, different exception class
- Etiketler: `queue`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-queue-001` | `eval.queue.media-timeout` | `[App\Jobs\ResizeImage] job 4812 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-012` | `eval.queue.media-model-not-found` | `[App\Jobs\ResizeImage] job 8001 failed on queue media: Illuminate\Database\Eloquent\ModelNotFoundException` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-050` · cannot_link · evaluation

- Gerekçe: timed out vs refused on the same node
- Etiketler: `cache`, `timeout`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-cache-001` | `eval.cache.redis-error-timeout` | `Redis error on 10.0.3.31:6379: Connection timed out` |
| `eval-cache-009` | `eval.cache.redis-error-refused` | `Redis error on 10.0.3.31:6379: Connection refused` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-051` · cannot_link · evaluation

- Gerekçe: Redis LOADING vs READONLY
- Etiketler: `cache`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-cache-016` | `eval.cache.redis-error-loading` | `Redis error on 10.0.3.31:6379: LOADING Redis is loading the dataset in memory` |
| `eval-cache-017` | `eval.cache.redis-error-readonly` | `Redis error on 10.0.3.32:6379: READONLY You can't write against a read only replica.` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-052` · cannot_link · evaluation

- Gerekçe: latency vs timeout
- Etiketler: `measurement`, `timeout`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-api-001` | `eval.api.partner-latency` | `Partner API GET /v2/stock latency 85ms` |
| `eval-api-010` | `eval.api.partner-timeout` | `Partner API GET /v2/stock timeout 5000ms` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-053` · cannot_link · evaluation

- Gerekçe: created vs deleted with the same payload
- Etiketler: `json`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-json-003` | `eval.json.order-created` | `Order created {"order_id":17,"user_id":7}` |
| `eval-json-009` | `eval.json.order-deleted` | `Order deleted {"order_id":17,"user_id":7}` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-054` · cannot_link · evaluation

- Gerekçe: başarılı vs başarısız
- Etiketler: `turkish`, `success-failure`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-unicode-001` | `eval.unicode.odeme-basarili` | `Ödeme başarılı: sipariş 1042, tutar 249.90 ₺` |
| `eval-unicode-008` | `eval.unicode.odeme-basarisiz` | `Ödeme başarısız: sipariş 1044, tutar 249.90 ₺` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-055` · cannot_link · evaluation

- Gerekçe: paused vs resumed
- Etiketler: `short`
- Ölçülen: 0/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-short-003` | `eval.short.queue-paused` | `Queue paused` |
| `eval-short-005` | `eval.short.queue-resumed` | `Queue resumed` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-056` · cannot_link · evaluation

- Gerekçe: one critical word inside a long shared text
- Etiketler: `long`, `same-prefix`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-long-001` | `eval.long.report-accepted` | `Scheduled report generation for tenant 15 finished after processing 1200 rows across 4 sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |
| `eval-long-006` | `eval.long.report-refused` | `Scheduled report generation for tenant 15 finished after processing 1250 rows across 4 sheets; the export file was refused by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______

### `cl-057` · cannot_link · evaluation

- Gerekçe: started vs ended, same session UUID
- Etiketler: `uuid`
- Ölçülen: 8/8 koşuda başarısız

| Kayıt | Grup | Mesaj |
|---|---|---|
| `eval-ids-001` | `eval.ids.session-started` | `Session df98afc7-23e8-4a5a-a8cb-c5a0bdeb78a8 started for user 381 from 203.0.113.24` |
| `eval-ids-009` | `eval.ids.session-ended` | `Session df98afc7-23e8-4a5a-a8cb-c5a0bdeb78a8 ended for user 381 from 203.0.113.24` |

Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______
