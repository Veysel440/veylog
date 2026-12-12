# Accuracy Lab v1 — etiket inceleme çalışma kağıdı

> Bu dosya `scripts/accuracy-lab/render_review_docs.py` ile veri setinden üretilir; elle düzenlemeyin, kararları doldurun ve kopyasını saklayın.

- Veri seti: `v1`, etiketleme politikası `1`, durum **REVIEW_PENDING**.
- Kapsam: **583 kayıt, 149 grup** (development 313 kayıt / 78 grup, evaluation 270 kayıt / 71 grup), 93 kritik vaka (ayrıntı: `accuracy-critical-cases.md`).
- Bu belge bir **insan incelemesi için çalışma kağıdıdır**. Yapay zeka ile hazırlanmıştır; hiçbir grup incelenmiş sayılmaz. Bütün gruplar onaylanıp karar kaydı (`accuracy-policy-decisions.md`) doldurulmadan manifest `REVIEWED` yapılmaz.

## Nasıl incelenir

Her grup için:

1. Kayıtların hepsi **aynı olayı** mı anlatıyor? (Farklı olay → grup bölünmeli.)
2. Beklenen şablon politika v1'e uyuyor mu (`tests/data/accuracy_lab/v1/README.md`)? Maskelenen değerler, anlamsal kodlar, `<*>` kararları.
3. Başka bir grupla **aynı olay** olabilir mi? (Aynı olay → gruplar birleşmeli.)
4. Kararı işaretleyin. Değişiklik gerekiyorsa v1 değiştirilmez: öneri `accuracy-policy-decisions.md`'ye v2 adayı olarak yazılır.

"Motor gözlemi" satırı yalnızca incelemeye öncelik vermek içindir: izlenen baseline'ın 16 koşusunda grubun başka gruplarla birleştiği veya şablonunun tutmadığı yerler. **Etiket motorun çıktısına göre değiştirilmez**; politika neyi gerektiriyorsa o.

## Aile özeti

| Split | Aile | Grup | Kayıt |
|---|---|---|---|
| development | api | 2 | 13 |
| development | auth | 5 | 25 |
| development | cache | 7 | 34 |
| development | curl | 4 | 17 |
| development | database | 11 | 40 |
| development | http | 6 | 25 |
| development | ids | 4 | 19 |
| development | json | 4 | 16 |
| development | literal | 4 | 12 |
| development | long | 2 | 8 |
| development | mail | 3 | 8 |
| development | payment | 3 | 14 |
| development | queue | 5 | 22 |
| development | short | 5 | 11 |
| development | sql | 3 | 17 |
| development | storage | 4 | 7 |
| development | unicode | 6 | 25 |
| evaluation | api | 2 | 13 |
| evaluation | auth | 7 | 33 |
| evaluation | cache | 6 | 21 |
| evaluation | curl | 5 | 16 |
| evaluation | database | 11 | 35 |
| evaluation | http | 8 | 40 |
| evaluation | ids | 3 | 15 |
| evaluation | json | 3 | 15 |
| evaluation | literal | 3 | 9 |
| evaluation | long | 2 | 8 |
| evaluation | measurement | 2 | 5 |
| evaluation | queue | 5 | 20 |
| evaluation | short | 5 | 8 |
| evaluation | sql | 3 | 11 |
| evaluation | unicode | 6 | 21 |

## development (313 kayıt, 78 grup)

### D001 · `dev.http.request-status-404`

- Aile: `http` · kayıt: 10 · etiketler: `frequent`, `http`, `near-miss`, `semantic-code`, `url`
- Beklenen şablon: `HTTP request to <URL> returned status 404`
- Kritik vakalar: `cl-001`, `cl-003`, `ml-001`
- Motor gözlemi: mask_collision ile birleşiyor: `dev.http.request-status-500`, `dev.http.request-status-503`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-http-001` | `HTTP request to https://api.catalog.test/v1/products/15 returned status 404` |
| `dev-http-002` | `HTTP request to https://api.catalog.test/v1/products/99 returned status 404` |
| `dev-http-003` | `HTTP request to https://api.catalog.test/v1/categories/7 returned status 404` |
| `dev-http-004` | `HTTP request to https://cdn.example.test/img/1042.jpg returned status 404` |
| `dev-http-005` | `HTTP request to https://api.shipping.test/v2/labels/381 returned status 404` |
| `dev-http-006` | `HTTP request to https://hooks.example.test/orders/15/status returned status 404` |
| `dev-http-007` | `HTTP request to https://api.catalog.test/v1/products/1024?lang=tr returned status 404` |
| `dev-http-008` | `HTTP request to https://api.loyalty.test/members/8812 returned status 404` |
| `dev-http-009` | `HTTP request to https://api.shipping.test/v2/labels/77 returned status 404` |
| `dev-http-010` | `HTTP request to https://api.catalog.test/v1/brands/3 returned status 404` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D002 · `dev.http.request-status-500`

- Aile: `http` · kayıt: 5 · etiketler: `http`, `medium`, `near-miss`, `semantic-code`, `url`
- Beklenen şablon: `HTTP request to <URL> returned status 500`
- Kritik vakalar: `cl-001`, `cl-002`
- Motor gözlemi: mask_collision ile birleşiyor: `dev.http.request-status-404`, `dev.http.request-status-503`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-http-011` | `HTTP request to https://api.payments.test/v1/charges returned status 500` |
| `dev-http-012` | `HTTP request to https://api.payments.test/v1/refunds/551 returned status 500` |
| `dev-http-013` | `HTTP request to https://api.shipping.test/v2/labels returned status 500` |
| `dev-http-014` | `HTTP request to https://erp.example.test/api/orders/15 returned status 500` |
| `dev-http-015` | `HTTP request to https://api.loyalty.test/members/8812/points returned status 500` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D003 · `dev.http.request-status-503`

- Aile: `http` · kayıt: 3 · etiketler: `http`, `near-miss`, `rare`, `semantic-code`, `url`
- Beklenen şablon: `HTTP request to <URL> returned status 503`
- Kritik vakalar: `cl-002`, `cl-003`
- Motor gözlemi: mask_collision ile birleşiyor: `dev.http.request-status-404`, `dev.http.request-status-500`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-http-016` | `HTTP request to https://api.payments.test/v1/charges returned status 503` |
| `dev-http-017` | `HTTP request to https://search.example.test/products?q=lamba returned status 503` |
| `dev-http-018` | `HTTP request to https://api.shipping.test/v2/rates returned status 503` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D004 · `dev.http.route-not-found`

- Aile: `http` · kayıt: 5 · etiketler: `http`, `medium`
- Beklenen şablon: `NotFoundHttpException: The route <*> could not be found.`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-http-019` | `NotFoundHttpException: The route api/v2/orders/15 could not be found.` |
| `dev-http-020` | `NotFoundHttpException: The route api/v2/invoices/7 could not be found.` |
| `dev-http-021` | `NotFoundHttpException: The route admin/reports/export could not be found.` |
| `dev-http-022` | `NotFoundHttpException: The route wp-login.php could not be found.` |
| `dev-http-023` | `NotFoundHttpException: The route api/v2/orders/15/items could not be found.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D005 · `dev.http.method-get-not-allowed`

- Aile: `http` · kayıt: 1 · etiketler: `http`, `near-miss`, `same-prefix`, `singleton`
- Beklenen şablon: `MethodNotAllowedHttpException: The GET method is not supported for route <*> Supported methods: POST.`
- Kritik vakalar: `cl-004`
- Motor gözlemi: şablon tutmuyor (variable_under_generalization, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-http-024` | `MethodNotAllowedHttpException: The GET method is not supported for route api/checkout. Supported methods: POST.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D006 · `dev.http.method-delete-not-allowed`

- Aile: `http` · kayıt: 1 · etiketler: `http`, `near-miss`, `same-prefix`, `singleton`
- Beklenen şablon: `MethodNotAllowedHttpException: The DELETE method is not supported for route <*> Supported methods: GET, HEAD.`
- Kritik vakalar: `cl-004`
- Motor gözlemi: şablon tutmuyor (variable_under_generalization, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-http-025` | `MethodNotAllowedHttpException: The DELETE method is not supported for route api/cart/15. Supported methods: GET, HEAD.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D007 · `dev.db.sqlstate-23000-1062-order-reference`

- Aile: `database` · kayıt: 8 · etiketler: `driver-code`, `frequent`, `near-miss`, `same-prefix`, `semantic-code`, `sqlstate`
- Beklenen şablon: `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-<NUM>-<NUM>' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-<NUM>-<NUM>, <NUM>)) ``
- Kritik vakalar: `cl-005`, `cl-006`, `ml-002`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-001` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-0001' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-0001, 381)) `` |
| `dev-database-002` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-0002' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-0002, 1024)) `` |
| `dev-database-003` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-0417' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-0417, 7)) `` |
| `dev-database-004` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2025-9981' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2025-9981, 99812)) `` |
| `dev-database-005` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-1200' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-1200, 15)) `` |
| `dev-database-006` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-0042' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-0042, 381)) `` |
| `dev-database-007` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-0815' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-0815, 2048)) `` |
| `dev-database-008` | `` SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-2026-3003' for key 'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) values (ORD-2026-3003, 64)) `` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D008 · `dev.db.sqlstate-23000-1452-order-items`

- Aile: `database` · kayıt: 4 · etiketler: `driver-code`, `medium`, `near-miss`, `same-prefix`, `semantic-code`, `sqlstate`
- Beklenen şablon: `` SQLSTATE[23000]: Integrity constraint violation: 1452 Cannot add or update a child row: a foreign key constraint fails (`shop`.`order_items`, CONSTRAINT `order_items_order_id_foreign` FOREIGN KEY (`order_id`) REFERENCES `orders` (`id`)) (Connection: mysql, SQL: insert into `order_items` (`order_id`, `product_id`) values (<NUM>, <NUM>)) ``
- Kritik vakalar: `cl-005`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-009` | `` SQLSTATE[23000]: Integrity constraint violation: 1452 Cannot add or update a child row: a foreign key constraint fails (`shop`.`order_items`, CONSTRAINT `order_items_order_id_foreign` FOREIGN KEY (`order_id`) REFERENCES `orders` (`id`)) (Connection: mysql, SQL: insert into `order_items` (`order_id`, `product_id`) values (99001, 7)) `` |
| `dev-database-010` | `` SQLSTATE[23000]: Integrity constraint violation: 1452 Cannot add or update a child row: a foreign key constraint fails (`shop`.`order_items`, CONSTRAINT `order_items_order_id_foreign` FOREIGN KEY (`order_id`) REFERENCES `orders` (`id`)) (Connection: mysql, SQL: insert into `order_items` (`order_id`, `product_id`) values (99002, 15)) `` |
| `dev-database-011` | `` SQLSTATE[23000]: Integrity constraint violation: 1452 Cannot add or update a child row: a foreign key constraint fails (`shop`.`order_items`, CONSTRAINT `order_items_order_id_foreign` FOREIGN KEY (`order_id`) REFERENCES `orders` (`id`)) (Connection: mysql, SQL: insert into `order_items` (`order_id`, `product_id`) values (120034, 3)) `` |
| `dev-database-012` | `` SQLSTATE[23000]: Integrity constraint violation: 1452 Cannot add or update a child row: a foreign key constraint fails (`shop`.`order_items`, CONSTRAINT `order_items_order_id_foreign` FOREIGN KEY (`order_id`) REFERENCES `orders` (`id`)) (Connection: mysql, SQL: insert into `order_items` (`order_id`, `product_id`) values (99001, 42)) `` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D009 · `dev.db.sqlstate-23000-1048-not-null`

- Aile: `database` · kayıt: 3 · etiketler: `driver-code`, `near-miss`, `rare`, `same-prefix`, `semantic-code`, `sqlstate`
- Beklenen şablon: `SQLSTATE[23000]: Integrity constraint violation: 1048 Column <*> cannot be null`
- Kritik vakalar: `cl-006`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-013` | `SQLSTATE[23000]: Integrity constraint violation: 1048 Column 'customer_id' cannot be null` |
| `dev-database-014` | `SQLSTATE[23000]: Integrity constraint violation: 1048 Column 'city' cannot be null` |
| `dev-database-015` | `SQLSTATE[23000]: Integrity constraint violation: 1048 Column 'postal_code' cannot be null` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D010 · `dev.db.sqlstate-40001-1213-wallets`

- Aile: `database` · kayıt: 5 · etiketler: `driver-code`, `medium`, `near-miss`, `semantic-code`, `sql`, `sqlstate`
- Beklenen şablon: `` SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = <NUM> where `id` = <NUM>) ``
- Kritik vakalar: `cl-007`, `ml-004`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-016` | `` SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 120.5 where `id` = 15) `` |
| `dev-database-017` | `` SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 80 where `id` = 16) `` |
| `dev-database-018` | `` SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 0 where `id` = 381) `` |
| `dev-database-019` | `` SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 1999.99 where `id` = 7) `` |
| `dev-database-020` | `` SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 45.25 where `id` = 1024) `` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D011 · `dev.db.sqlstate-hy000-1205-wallets`

- Aile: `database` · kayıt: 2 · etiketler: `driver-code`, `near-miss`, `rare`, `semantic-code`, `sql`, `sqlstate`, `timeout`
- Beklenen şablon: `` SQLSTATE[HY000]: General error: 1205 Lock wait timeout exceeded; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = <NUM> where `id` = <NUM>) ``
- Kritik vakalar: `cl-007`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-021` | `` SQLSTATE[HY000]: General error: 1205 Lock wait timeout exceeded; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 310 where `id` = 15) `` |
| `dev-database-022` | `` SQLSTATE[HY000]: General error: 1205 Lock wait timeout exceeded; try restarting transaction (Connection: mysql, SQL: update `wallets` set `balance` = 12.75 where `id` = 2048) `` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D012 · `dev.db.sqlstate-hy000-2002-socket`

- Aile: `database` · kayıt: 4 · etiketler: `driver-code`, `medium`, `near-miss`, `same-prefix`, `semantic-code`, `sqlstate`
- Beklenen şablon: `` SQLSTATE[HY000] [2002] No such file or directory (Connection: mysql, SQL: select * from `sessions` where `id` = <*> limit <NUM>) ``
- Kritik vakalar: `cl-008`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-023` | `` SQLSTATE[HY000] [2002] No such file or directory (Connection: mysql, SQL: select * from `sessions` where `id` = Xk9pQ2rT7vW1yZ3a limit 1) `` |
| `dev-database-024` | `` SQLSTATE[HY000] [2002] No such file or directory (Connection: mysql, SQL: select * from `sessions` where `id` = b4N8mC2xL6qP0sR5 limit 1) `` |
| `dev-database-025` | `` SQLSTATE[HY000] [2002] No such file or directory (Connection: mysql, SQL: select * from `sessions` where `id` = 7hJ3kD9fG1aS5wE2 limit 1) `` |
| `dev-database-026` | `` SQLSTATE[HY000] [2002] No such file or directory (Connection: mysql, SQL: select * from `sessions` where `id` = Tt2Yy8Uu4Ii6Oo0P limit 1) `` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D013 · `dev.db.sqlstate-hy000-2002-refused`

- Aile: `database` · kayıt: 3 · etiketler: `driver-code`, `near-miss`, `rare`, `same-prefix`, `semantic-code`, `sqlstate`
- Beklenen şablon: `` SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `sessions` where `id` = <*> limit <NUM>) ``
- Kritik vakalar: `cl-008`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-027` | `` SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `sessions` where `id` = Qw3Er5Ty7Ui9Op1A limit 1) `` |
| `dev-database-028` | `` SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `sessions` where `id` = zX8cV6bN4mL2kJ0H limit 1) `` |
| `dev-database-029` | `` SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `sessions` where `id` = Pp9Oo7Ii5Uu3Yy1T limit 1) `` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D014 · `dev.db.sqlstate-hy000-1045-access-denied`

- Aile: `database` · kayıt: 2 · etiketler: `auth`, `driver-code`, `ip`, `rare`, `semantic-code`, `sqlstate`
- Beklenen şablon: `SQLSTATE[HY000] [1045] Access denied for user 'forge'@'<IP>' (using password: YES)`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-030` | `SQLSTATE[HY000] [1045] Access denied for user 'forge'@'10.0.2.15' (using password: YES)` |
| `dev-database-031` | `SQLSTATE[HY000] [1045] Access denied for user 'forge'@'10.0.2.16' (using password: YES)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D015 · `dev.db.sqlstate-08006-pgsql-refused`

- Aile: `database` · kayıt: 1 · etiketler: `driver-code`, `ip`, `semantic-code`, `singleton`, `sqlstate`
- Beklenen şablon: `SQLSTATE[08006] [7] could not connect to server: Connection refused Is the server running on host "<IP>" and accepting TCP/IP connections on port <NUM>?`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-032` | `SQLSTATE[08006] [7] could not connect to server: Connection refused Is the server running on host "10.0.4.20" and accepting TCP/IP connections on port 5432?` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D016 · `dev.db.sqlstate-23505-pgsql-unique`

- Aile: `database` · kayıt: 6 · etiketler: `driver-code`, `email`, `medium`, `semantic-code`, `sqlstate`
- Beklenen şablon: `SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "customers_email_unique" DETAIL: Key (email)=(<EMAIL>) already exists.`
- Kritik vakalar: `ml-003`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-033` | `SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "customers_email_unique" DETAIL: Key (email)=(ayse@example.test) already exists.` |
| `dev-database-034` | `SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "customers_email_unique" DETAIL: Key (email)=(mehmet.kaya@example.test) already exists.` |
| `dev-database-035` | `SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "customers_email_unique" DETAIL: Key (email)=(elif+shop@example.test) already exists.` |
| `dev-database-036` | `SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "customers_email_unique" DETAIL: Key (email)=(john.doe@mail.example.test) already exists.` |
| `dev-database-037` | `SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "customers_email_unique" DETAIL: Key (email)=(zeynep@example.test) already exists.` |
| `dev-database-038` | `SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "customers_email_unique" DETAIL: Key (email)=(can.demir@example.test) already exists.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D017 · `dev.db.sqlstate-42p01-pgsql-undefined-table`

- Aile: `database` · kayıt: 2 · etiketler: `driver-code`, `literal-wildcard`, `rare`, `semantic-code`, `sql`, `sqlstate`
- Beklenen şablon: `SQLSTATE[42P01]: Undefined table: 7 ERROR: relation <*> does not exist LINE <NUM>: select * from <*> where "tenant_id" = $<NUM>`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-database-039` | `SQLSTATE[42P01]: Undefined table: 7 ERROR: relation "audit_logs" does not exist LINE 1: select * from "audit_logs" where "tenant_id" = $1` |
| `dev-database-040` | `SQLSTATE[42P01]: Undefined table: 7 ERROR: relation "report_snapshots" does not exist LINE 1: select * from "report_snapshots" where "tenant_id" = $1` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D018 · `dev.sql.select-invoices`

- Aile: `sql` · kayıt: 9 · etiketler: `frequent`, `literal-wildcard`, `measurement`, `near-miss`, `sql`
- Beklenen şablon: `` [query] <*> select * from `invoices` where `customer_id` = <NUM> and `status` = 'open' ``
- Kritik vakalar: `cl-009`, `ml-005`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-sql-001` | `` [query] 245.31ms select * from `invoices` where `customer_id` = 381 and `status` = 'open' `` |
| `dev-sql-002` | `` [query] 12.5ms select * from `invoices` where `customer_id` = 15 and `status` = 'open' `` |
| `dev-sql-003` | `` [query] 980.02ms select * from `invoices` where `customer_id` = 1024 and `status` = 'open' `` |
| `dev-sql-004` | `` [query] 33ms select * from `invoices` where `customer_id` = 7 and `status` = 'open' `` |
| `dev-sql-005` | `` [query] 7.81ms select * from `invoices` where `customer_id` = 99812 and `status` = 'open' `` |
| `dev-sql-006` | `` [query] 1500.4ms select * from `invoices` where `customer_id` = 64 and `status` = 'open' `` |
| `dev-sql-007` | `` [query] 64.2ms select * from `invoices` where `customer_id` = 2048 and `status` = 'open' `` |
| `dev-sql-008` | `` [query] 410ms select * from `invoices` where `customer_id` = 381 and `status` = 'open' `` |
| `dev-sql-009` | `` [query] 2.07ms select * from `invoices` where `customer_id` = 15 and `status` = 'open' `` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D019 · `dev.sql.update-invoices`

- Aile: `sql` · kayıt: 5 · etiketler: `measurement`, `medium`, `near-miss`, `sql`, `time`
- Beklenen şablon: `` [query] <*> update `invoices` set `status` = 'paid', `paid_at` = '<TIME>' where `id` = <NUM> ``
- Kritik vakalar: `cl-009`, `cl-010`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-sql-010` | `` [query] 88.1ms update `invoices` set `status` = 'paid', `paid_at` = '2026-11-03T10:15:00' where `id` = 501 `` |
| `dev-sql-011` | `` [query] 14.02ms update `invoices` set `status` = 'paid', `paid_at` = '2026-11-03T10:16:42' where `id` = 502 `` |
| `dev-sql-012` | `` [query] 230ms update `invoices` set `status` = 'paid', `paid_at` = '2026-11-04T08:00:09' where `id` = 777 `` |
| `dev-sql-013` | `` [query] 9.9ms update `invoices` set `status` = 'paid', `paid_at` = '2026-11-05T23:59:59' where `id` = 1201 `` |
| `dev-sql-014` | `` [query] 41.37ms update `invoices` set `status` = 'paid', `paid_at` = '2026-11-06T12:30:00' where `id` = 1388 `` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D020 · `dev.sql.delete-invoices`

- Aile: `sql` · kayıt: 3 · etiketler: `measurement`, `near-miss`, `rare`, `sql`
- Beklenen şablon: `` [query] <*> delete from `invoices` where `id` = <NUM> ``
- Kritik vakalar: `cl-010`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-sql-015` | `` [query] 12.04ms delete from `invoices` where `id` = 503 `` |
| `dev-sql-016` | `` [query] 3.3ms delete from `invoices` where `id` = 9001 `` |
| `dev-sql-017` | `` [query] 118ms delete from `invoices` where `id` = 77 `` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D021 · `dev.curl.28-connection-timeout`

- Aile: `curl` · kayıt: 8 · etiketler: `curl`, `frequent`, `near-miss`, `semantic-code`, `timeout`, `url`
- Beklenen şablon: `cURL error 28: Connection timed out after <NUM> milliseconds (see <URL>) for <URL>`
- Kritik vakalar: `cl-011`, `ml-006`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-curl-001` | `cURL error 28: Connection timed out after 5001 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://api.shipping.test/v1/rates` |
| `dev-curl-002` | `cURL error 28: Connection timed out after 5002 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://api.shipping.test/v1/rates?zip=35000` |
| `dev-curl-003` | `cURL error 28: Connection timed out after 10001 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://api.payments.test/v1/charges` |
| `dev-curl-004` | `cURL error 28: Connection timed out after 5000 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://erp.example.test/api/stock/15` |
| `dev-curl-005` | `cURL error 28: Connection timed out after 3001 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://hooks.example.test/orders/1042` |
| `dev-curl-006` | `cURL error 28: Connection timed out after 5003 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://api.loyalty.test/members/8812` |
| `dev-curl-007` | `cURL error 28: Connection timed out after 10002 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://api.payments.test/v1/refunds` |
| `dev-curl-008` | `cURL error 28: Connection timed out after 5004 milliseconds (see https://curl.example.test/libcurl-errors.html) for https://erp.example.test/api/stock/99` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D022 · `dev.curl.7-connect-refused`

- Aile: `curl` · kayıt: 5 · etiketler: `curl`, `ip`, `medium`, `near-miss`, `semantic-code`, `url`
- Beklenen şablon: `cURL error 7: Failed to connect to <IP> port <NUM> after <NUM> ms: Connection refused (see <URL>) for <URL>`
- Kritik vakalar: `cl-011`, `cl-012`, `ml-007`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-curl-009` | `cURL error 7: Failed to connect to 10.0.5.31 port 8443 after 3 ms: Connection refused (see https://curl.example.test/libcurl-errors.html) for https://inventory.example.test/api/stock` |
| `dev-curl-010` | `cURL error 7: Failed to connect to 10.0.5.32 port 8443 after 1 ms: Connection refused (see https://curl.example.test/libcurl-errors.html) for https://inventory.example.test/api/stock/15` |
| `dev-curl-011` | `cURL error 7: Failed to connect to 192.0.2.45 port 443 after 12 ms: Connection refused (see https://curl.example.test/libcurl-errors.html) for https://api.shipping.test/v1/rates` |
| `dev-curl-012` | `cURL error 7: Failed to connect to 10.0.5.31 port 9000 after 0 ms: Connection refused (see https://curl.example.test/libcurl-errors.html) for https://inventory.example.test/health` |
| `dev-curl-013` | `cURL error 7: Failed to connect to 198.51.100.142 port 443 after 27 ms: Connection refused (see https://curl.example.test/libcurl-errors.html) for https://api.payments.test/v1/charges` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D023 · `dev.curl.6-resolve-host`

- Aile: `curl` · kayıt: 3 · etiketler: `curl`, `near-miss`, `rare`, `semantic-code`, `url`
- Beklenen şablon: `cURL error 6: Could not resolve host: <*> (see <URL>) for <URL>`
- Kritik vakalar: `cl-012`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-curl-014` | `cURL error 6: Could not resolve host: payments.example.test (see https://curl.example.test/libcurl-errors.html) for https://payments.example.test/v1/charges` |
| `dev-curl-015` | `cURL error 6: Could not resolve host: inventory.example.test (see https://curl.example.test/libcurl-errors.html) for https://inventory.example.test/api/stock` |
| `dev-curl-016` | `cURL error 6: Could not resolve host: api.shipping.test (see https://curl.example.test/libcurl-errors.html) for https://api.shipping.test/v1/rates` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D024 · `dev.curl.35-ssl-connect`

- Aile: `curl` · kayıt: 1 · etiketler: `curl`, `semantic-code`, `singleton`, `url`
- Beklenen şablon: `cURL error 35: OpenSSL SSL_connect: SSL_ERROR_SYSCALL in connection to <*> (see <URL>) for <URL>`
- Motor gözlemi: şablon tutmuyor (unknown, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-curl-017` | `cURL error 35: OpenSSL SSL_connect: SSL_ERROR_SYSCALL in connection to sso.example.test:443 (see https://curl.example.test/libcurl-errors.html) for https://sso.example.test/oauth/token` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D025 · `dev.auth.login-succeeded`

- Aile: `auth` · kayıt: 10 · etiketler: `auth`, `frequent`, `ip`, `login-logout`, `near-miss`, `success-failure`
- Beklenen şablon: `Login succeeded for user_id=<NUM> ip=<IP>`
- Kritik vakalar: `cl-013`, `cl-014`, `ml-008`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.auth.login-failed`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-auth-001` | `Login succeeded for user_id=381 ip=203.0.113.24` |
| `dev-auth-002` | `Login succeeded for user_id=1024 ip=198.51.100.7` |
| `dev-auth-003` | `Login succeeded for user_id=7 ip=10.0.3.12` |
| `dev-auth-004` | `Login succeeded for user_id=99812 ip=192.0.2.45` |
| `dev-auth-005` | `Login succeeded for user_id=15 ip=203.0.113.88` |
| `dev-auth-006` | `Login succeeded for user_id=2048 ip=198.51.100.142` |
| `dev-auth-007` | `Login succeeded for user_id=64 ip=10.20.1.5` |
| `dev-auth-008` | `Login succeeded for user_id=381 ip=192.0.2.201` |
| `dev-auth-009` | `Login succeeded for user_id=5120 ip=203.0.113.5` |
| `dev-auth-010` | `Login succeeded for user_id=42 ip=127.0.0.1` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D026 · `dev.auth.login-failed`

- Aile: `auth` · kayıt: 6 · etiketler: `auth`, `ip`, `medium`, `near-miss`, `success-failure`
- Beklenen şablon: `Login failed for user_id=<NUM> ip=<IP>`
- Kritik vakalar: `cl-013`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.auth.login-succeeded`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-auth-011` | `Login failed for user_id=381 ip=203.0.113.99` |
| `dev-auth-012` | `Login failed for user_id=77 ip=198.51.100.63` |
| `dev-auth-013` | `Login failed for user_id=77 ip=198.51.100.64` |
| `dev-auth-014` | `Login failed for user_id=1024 ip=10.0.8.77` |
| `dev-auth-015` | `Login failed for user_id=9 ip=192.0.2.9` |
| `dev-auth-016` | `Login failed for user_id=31337 ip=203.0.113.200` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D027 · `dev.auth.logout-succeeded`

- Aile: `auth` · kayıt: 3 · etiketler: `auth`, `ip`, `login-logout`, `near-miss`, `rare`
- Beklenen şablon: `Logout succeeded for user_id=<NUM> ip=<IP>`
- Kritik vakalar: `cl-014`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-auth-017` | `Logout succeeded for user_id=381 ip=203.0.113.24` |
| `dev-auth-018` | `Logout succeeded for user_id=1024 ip=198.51.100.7` |
| `dev-auth-019` | `Logout succeeded for user_id=64 ip=10.20.1.5` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D028 · `dev.auth.password-reset-sent`

- Aile: `auth` · kayıt: 4 · etiketler: `auth`, `email`, `medium`
- Beklenen şablon: `Password reset link sent to <EMAIL>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-auth-020` | `Password reset link sent to deniz@shop.example.test` |
| `dev-auth-021` | `Password reset link sent to ece.yildiz@example.test` |
| `dev-auth-022` | `Password reset link sent to burak@example.test` |
| `dev-auth-023` | `Password reset link sent to selin@example.test` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D029 · `dev.auth.lockout`

- Aile: `auth` · kayıt: 2 · etiketler: `auth`, `email`, `rare`
- Beklenen şablon: `Too many login attempts for <EMAIL>. Please try again in <NUM> seconds.`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-auth-024` | `Too many login attempts for ali.veli@example.test. Please try again in 57 seconds.` |
| `dev-auth-025` | `Too many login attempts for merve@mail.example.test. Please try again in 12 seconds.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D030 · `dev.queue.max-attempts`

- Aile: `queue` · kayıt: 8 · etiketler: `frequent`, `job-class`, `queue`, `timeout`
- Beklenen şablon: `<*> has been attempted too many times or run too long. The job may have previously timed out.`
- Kritik vakalar: `ml-009`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-queue-001` | `App\Jobs\GenerateInvoicePdf has been attempted too many times or run too long. The job may have previously timed out.` |
| `dev-queue-002` | `App\Jobs\SyncStockLevels has been attempted too many times or run too long. The job may have previously timed out.` |
| `dev-queue-003` | `App\Jobs\SendOrderConfirmation has been attempted too many times or run too long. The job may have previously timed out.` |
| `dev-queue-004` | `App\Jobs\ImportSupplierFeed has been attempted too many times or run too long. The job may have previously timed out.` |
| `dev-queue-005` | `App\Jobs\RecalculateLoyaltyPoints has been attempted too many times or run too long. The job may have previously timed out.` |
| `dev-queue-006` | `App\Jobs\PushOrderToErp has been attempted too many times or run too long. The job may have previously timed out.` |
| `dev-queue-007` | `App\Jobs\ResizeProductImages has been attempted too many times or run too long. The job may have previously timed out.` |
| `dev-queue-008` | `App\Jobs\PruneExpiredCarts has been attempted too many times or run too long. The job may have previously timed out.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D031 · `dev.queue.dispatched-emails`

- Aile: `queue` · kayıt: 6 · etiketler: `job-class`, `medium`, `near-miss`, `queue`, `uuid`
- Beklenen şablon: `Job dispatched: id=<UUID> <*> queue=emails`
- Kritik vakalar: `cl-015`, `ml-010`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-queue-009` | `Job dispatched: id=61837f05-81eb-43c3-823d-e774478833de class=App\Jobs\SendOrderConfirmation queue=emails` |
| `dev-queue-010` | `Job dispatched: id=7cd508bf-8386-46d5-a7c3-658c7b7cfe9d class=App\Jobs\SendInvoiceMail queue=emails` |
| `dev-queue-011` | `Job dispatched: id=bf1fd5c9-36d8-4729-b605-bc2ad3170f15 class=App\Jobs\SendOrderConfirmation queue=emails` |
| `dev-queue-012` | `Job dispatched: id=4d75024f-678b-41ca-ada4-4c05b82d99af class=App\Jobs\SendPasswordReset queue=emails` |
| `dev-queue-013` | `Job dispatched: id=451fe653-fa7e-4850-b88e-c4c40c874314 class=App\Jobs\SendNewsletter queue=emails` |
| `dev-queue-014` | `Job dispatched: id=a8fa2fa1-91bb-457e-92ca-38318334a12c class=App\Jobs\SendInvoiceMail queue=emails` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D032 · `dev.queue.dispatched-default`

- Aile: `queue` · kayıt: 3 · etiketler: `job-class`, `near-miss`, `queue`, `rare`, `uuid`
- Beklenen şablon: `Job dispatched: id=<UUID> <*> queue=default`
- Kritik vakalar: `cl-015`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-queue-015` | `Job dispatched: id=231db869-413c-4ee0-bf03-a79bd0b5039d class=App\Jobs\SyncStockLevels queue=default` |
| `dev-queue-016` | `Job dispatched: id=76be2d30-9078-4ce8-a2ae-b267298b6c63 class=App\Jobs\PushOrderToErp queue=default` |
| `dev-queue-017` | `Job dispatched: id=940a741b-8ae0-4135-a19c-793c2626184c class=App\Jobs\SendOrderConfirmation queue=default` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D033 · `dev.queue.failed-emails-connection-exception`

- Aile: `queue` · kayıt: 4 · etiketler: `job-class`, `medium`, `near-miss`, `queue`, `uuid`
- Beklenen şablon: `Job failed: id=<UUID> <*> queue=emails exception=Illuminate\Http\Client\ConnectionException`
- Kritik vakalar: `cl-016`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-queue-018` | `Job failed: id=ba4ee519-bb90-4e5e-b58f-dd4d69f1a50a class=App\Jobs\SendInvoiceMail queue=emails exception=Illuminate\Http\Client\ConnectionException` |
| `dev-queue-019` | `Job failed: id=76ba6b2c-bc93-4a01-be75-b94330c7575f class=App\Jobs\SendNewsletter queue=emails exception=Illuminate\Http\Client\ConnectionException` |
| `dev-queue-020` | `Job failed: id=0664b40d-4086-4f81-a958-95e424a23262 class=App\Jobs\SendInvoiceMail queue=emails exception=Illuminate\Http\Client\ConnectionException` |
| `dev-queue-021` | `Job failed: id=e6ef9ef6-6e2d-47fd-a6d7-5bfe73ba058a class=App\Jobs\SendPasswordReset queue=emails exception=Illuminate\Http\Client\ConnectionException` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D034 · `dev.queue.failed-emails-model-not-found`

- Aile: `queue` · kayıt: 1 · etiketler: `job-class`, `near-miss`, `queue`, `singleton`, `uuid`
- Beklenen şablon: `Job failed: id=<UUID> <*> queue=emails exception=Illuminate\Database\Eloquent\ModelNotFoundException`
- Kritik vakalar: `cl-016`
- Motor gözlemi: şablon tutmuyor (variable_under_generalization, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-queue-022` | `Job failed: id=be290d1e-75fc-41bf-a650-665f016692ff class=App\Jobs\SendOrderConfirmation queue=emails exception=Illuminate\Database\Eloquent\ModelNotFoundException` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D035 · `dev.cache.redis-refused`

- Aile: `cache` · kayıt: 9 · etiketler: `cache`, `frequent`, `ip`, `near-miss`, `same-prefix`
- Beklenen şablon: `Cache store [redis] unavailable: Connection refused (<IP>:<NUM>)`
- Kritik vakalar: `cl-017`, `ml-011`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-cache-001` | `Cache store [redis] unavailable: Connection refused (10.0.3.21:6379)` |
| `dev-cache-002` | `Cache store [redis] unavailable: Connection refused (10.0.3.22:6379)` |
| `dev-cache-003` | `Cache store [redis] unavailable: Connection refused (10.0.3.21:6380)` |
| `dev-cache-004` | `Cache store [redis] unavailable: Connection refused (10.0.3.23:6379)` |
| `dev-cache-005` | `Cache store [redis] unavailable: Connection refused (192.0.2.61:6379)` |
| `dev-cache-006` | `Cache store [redis] unavailable: Connection refused (10.0.3.22:6380)` |
| `dev-cache-007` | `Cache store [redis] unavailable: Connection refused (10.0.3.24:6379)` |
| `dev-cache-008` | `Cache store [redis] unavailable: Connection refused (198.51.100.30:6379)` |
| `dev-cache-009` | `Cache store [redis] unavailable: Connection refused (10.0.3.25:6379)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D036 · `dev.cache.redis-timeout`

- Aile: `cache` · kayıt: 5 · etiketler: `cache`, `ip`, `medium`, `near-miss`, `same-prefix`, `timeout`
- Beklenen şablon: `Cache store [redis] unavailable: Connection timed out (<IP>:<NUM>)`
- Kritik vakalar: `cl-017`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-cache-010` | `Cache store [redis] unavailable: Connection timed out (10.0.3.21:6379)` |
| `dev-cache-011` | `Cache store [redis] unavailable: Connection timed out (10.0.3.22:6379)` |
| `dev-cache-012` | `Cache store [redis] unavailable: Connection timed out (10.0.3.21:6380)` |
| `dev-cache-013` | `Cache store [redis] unavailable: Connection timed out (10.0.3.23:6379)` |
| `dev-cache-014` | `Cache store [redis] unavailable: Connection timed out (192.0.2.61:6379)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D037 · `dev.cache.redis-noauth`

- Aile: `cache` · kayıt: 2 · etiketler: `auth`, `cache`, `ip`, `near-miss`, `rare`, `same-prefix`
- Beklenen şablon: `Cache store [redis] unavailable: NOAUTH Authentication required. (<IP>:<NUM>)`
- Kritik vakalar: `cl-018`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-cache-015` | `Cache store [redis] unavailable: NOAUTH Authentication required. (10.0.3.24:6379)` |
| `dev-cache-016` | `Cache store [redis] unavailable: NOAUTH Authentication required. (198.51.100.30:6379)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D038 · `dev.cache.redis-wrongpass`

- Aile: `cache` · kayıt: 1 · etiketler: `auth`, `cache`, `ip`, `near-miss`, `same-prefix`, `singleton`
- Beklenen şablon: `Cache store [redis] unavailable: WRONGPASS invalid username-password pair or user is disabled. (<IP>:<NUM>)`
- Kritik vakalar: `cl-018`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-cache-017` | `Cache store [redis] unavailable: WRONGPASS invalid username-password pair or user is disabled. (10.0.3.24:6379)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D039 · `dev.cache.redis-read-error`

- Aile: `cache` · kayıt: 6 · etiketler: `cache`, `ip`, `medium`
- Beklenen şablon: `RedisException: read error on connection to <IP>:<NUM>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-cache-018` | `RedisException: read error on connection to 10.0.3.22:6379` |
| `dev-cache-019` | `RedisException: read error on connection to 10.0.3.21:6380` |
| `dev-cache-020` | `RedisException: read error on connection to 10.0.3.23:6379` |
| `dev-cache-021` | `RedisException: read error on connection to 192.0.2.61:6379` |
| `dev-cache-022` | `RedisException: read error on connection to 10.0.3.22:6380` |
| `dev-cache-023` | `RedisException: read error on connection to 10.0.3.24:6379` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D040 · `dev.cache.hit`

- Aile: `cache` · kayıt: 7 · etiketler: `cache`, `medium`, `near-miss`, `short`
- Beklenen şablon: `Cache hit: product:<NUM>:price`
- Kritik vakalar: `cl-019`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-cache-024` | `Cache hit: product:15:price` |
| `dev-cache-025` | `Cache hit: product:16:price` |
| `dev-cache-026` | `Cache hit: product:99:price` |
| `dev-cache-027` | `Cache hit: product:1024:price` |
| `dev-cache-028` | `Cache hit: product:7:price` |
| `dev-cache-029` | `Cache hit: product:381:price` |
| `dev-cache-030` | `Cache hit: product:2048:price` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D041 · `dev.cache.miss`

- Aile: `cache` · kayıt: 4 · etiketler: `cache`, `medium`, `near-miss`, `short`
- Beklenen şablon: `Cache miss: product:<NUM>:price`
- Kritik vakalar: `cl-019`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-cache-031` | `Cache miss: product:17:price` |
| `dev-cache-032` | `Cache miss: product:99812:price` |
| `dev-cache-033` | `Cache miss: product:64:price` |
| `dev-cache-034` | `Cache miss: product:15:price` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D042 · `dev.api.inventory-latency`

- Aile: `api` · kayıt: 9 · etiketler: `frequent`, `measurement`, `near-miss`
- Beklenen şablon: `Upstream inventory-service responded in <*>`
- Kritik vakalar: `cl-020`, `ml-012`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-api-001` | `Upstream inventory-service responded in 20ms` |
| `dev-api-002` | `Upstream inventory-service responded in 200ms` |
| `dev-api-003` | `Upstream inventory-service responded in 95ms` |
| `dev-api-004` | `Upstream inventory-service responded in 1840ms` |
| `dev-api-005` | `Upstream inventory-service responded in 7ms` |
| `dev-api-006` | `Upstream inventory-service responded in 310ms` |
| `dev-api-007` | `Upstream inventory-service responded in 48ms` |
| `dev-api-008` | `Upstream inventory-service responded in 1205ms` |
| `dev-api-009` | `Upstream inventory-service responded in 64ms` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D043 · `dev.api.inventory-timeout`

- Aile: `api` · kayıt: 4 · etiketler: `measurement`, `medium`, `near-miss`, `timeout`
- Beklenen şablon: `Upstream inventory-service timed out after <*>`
- Kritik vakalar: `cl-020`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-api-010` | `Upstream inventory-service timed out after 5000ms` |
| `dev-api-011` | `Upstream inventory-service timed out after 5001ms` |
| `dev-api-012` | `Upstream inventory-service timed out after 10000ms` |
| `dev-api-013` | `Upstream inventory-service timed out after 3000ms` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D044 · `dev.json.webhook-payload`

- Aile: `json` · kayıt: 6 · etiketler: `json`, `medium`
- Beklenen şablon: `Webhook payload received <*>`
- Kritik vakalar: `ml-013`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-json-001` | `Webhook payload received {"event":"order.paid","order_id":15,"amount":120.5}` |
| `dev-json-002` | `Webhook payload received {"event":"order.paid","order_id":16,"amount":80}` |
| `dev-json-003` | `Webhook payload received {"event":"order.refunded","order_id":15,"amount":120.5}` |
| `dev-json-004` | `Webhook payload received {"event":"order.paid","order_id":1042,"amount":1999.99}` |
| `dev-json-005` | `Webhook payload received {"event":"shipment.created","order_id":99,"tracking":"TR123456789"}` |
| `dev-json-006` | `Webhook payload received {"event":"order.cancelled","order_id":381}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D045 · `dev.json.validation-required`

- Aile: `json` · kayıt: 5 · etiketler: `json`, `medium`, `near-miss`
- Beklenen şablon: `Validation failed: {"field": <*> "rule": "required"}`
- Kritik vakalar: `cl-021`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.json.validation-unique`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-json-007` | `Validation failed: {"field": "email", "rule": "required"}` |
| `dev-json-008` | `Validation failed: {"field": "phone", "rule": "required"}` |
| `dev-json-009` | `Validation failed: {"field": "tax_number", "rule": "required"}` |
| `dev-json-010` | `Validation failed: {"field": "city", "rule": "required"}` |
| `dev-json-011` | `Validation failed: {"field": "postal_code", "rule": "required"}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D046 · `dev.json.validation-unique`

- Aile: `json` · kayıt: 2 · etiketler: `json`, `near-miss`, `rare`
- Beklenen şablon: `Validation failed: {"field": <*> "rule": "unique"}`
- Kritik vakalar: `cl-021`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.json.validation-required`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-json-012` | `Validation failed: {"field": "email", "rule": "unique"}` |
| `dev-json-013` | `Validation failed: {"field": "username", "rule": "unique"}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D047 · `dev.json.order-snapshot`

- Aile: `json` · kayıt: 3 · etiketler: `json`, `rare`
- Beklenen şablon: `Order snapshot: {"order_id": <NUM>, "total": <NUM>, "currency": "TRY"}`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-json-014` | `Order snapshot: {"order_id": 15, "total": 120.5, "currency": "TRY"}` |
| `dev-json-015` | `Order snapshot: {"order_id": 1042, "total": 1999.99, "currency": "TRY"}` |
| `dev-json-016` | `Order snapshot: {"order_id": 7, "total": 0, "currency": "TRY"}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D048 · `dev.unicode.oturum-acildi`

- Aile: `unicode` · kayıt: 8 · etiketler: `auth`, `frequent`, `ip`, `login-logout`, `near-miss`, `turkish`, `unicode`
- Beklenen şablon: `Oturum açıldı: kullanıcı=<NUM>, IP=<IP>`
- Kritik vakalar: `cl-022`, `ml-014`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.unicode.oturum-kapatildi`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-unicode-001` | `Oturum açıldı: kullanıcı=381, IP=203.0.113.24` |
| `dev-unicode-002` | `Oturum açıldı: kullanıcı=1024, IP=198.51.100.7` |
| `dev-unicode-003` | `Oturum açıldı: kullanıcı=7, IP=10.0.3.12` |
| `dev-unicode-004` | `Oturum açıldı: kullanıcı=15, IP=192.0.2.45` |
| `dev-unicode-005` | `Oturum açıldı: kullanıcı=2048, IP=203.0.113.88` |
| `dev-unicode-006` | `Oturum açıldı: kullanıcı=64, IP=10.20.1.5` |
| `dev-unicode-007` | `Oturum açıldı: kullanıcı=99812, IP=198.51.100.142` |
| `dev-unicode-008` | `Oturum açıldı: kullanıcı=381, IP=192.0.2.201` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D049 · `dev.unicode.oturum-kapatildi`

- Aile: `unicode` · kayıt: 4 · etiketler: `auth`, `ip`, `login-logout`, `medium`, `near-miss`, `turkish`, `unicode`
- Beklenen şablon: `Oturum kapatıldı: kullanıcı=<NUM>, IP=<IP>`
- Kritik vakalar: `cl-022`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.unicode.oturum-acildi`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-unicode-009` | `Oturum kapatıldı: kullanıcı=381, IP=203.0.113.24` |
| `dev-unicode-010` | `Oturum kapatıldı: kullanıcı=7, IP=10.0.3.12` |
| `dev-unicode-011` | `Oturum kapatıldı: kullanıcı=2048, IP=203.0.113.88` |
| `dev-unicode-012` | `Oturum kapatıldı: kullanıcı=5120, IP=192.0.2.9` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D050 · `dev.unicode.siparis-odeme-alindi`

- Aile: `unicode` · kayıt: 5 · etiketler: `medium`, `near-miss`, `success-failure`, `turkish`, `unicode`
- Beklenen şablon: `Sipariş #<NUM> için ödeme alındı`
- Kritik vakalar: `cl-023`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.unicode.siparis-odeme-reddedildi`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-unicode-013` | `Sipariş #1042 için ödeme alındı` |
| `dev-unicode-014` | `Sipariş #1043 için ödeme alındı` |
| `dev-unicode-015` | `Sipariş #1050 için ödeme alındı` |
| `dev-unicode-016` | `Sipariş #2001 için ödeme alındı` |
| `dev-unicode-017` | `Sipariş #87 için ödeme alındı` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D051 · `dev.unicode.siparis-odeme-reddedildi`

- Aile: `unicode` · kayıt: 2 · etiketler: `near-miss`, `rare`, `success-failure`, `turkish`, `unicode`
- Beklenen şablon: `Sipariş #<NUM> için ödeme reddedildi`
- Kritik vakalar: `cl-023`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.unicode.siparis-odeme-alindi`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-unicode-018` | `Sipariş #1044 için ödeme reddedildi` |
| `dev-unicode-019` | `Sipariş #2002 için ödeme reddedildi` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D052 · `dev.unicode.iade-talebi`

- Aile: `unicode` · kayıt: 4 · etiketler: `medium`, `turkish`, `unicode`
- Beklenen şablon: `İade talebi oluşturuldu: müşteri <*> <*> tutar <NUM> TL`
- Kritik vakalar: `ml-015`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-unicode-020` | `İade talebi oluşturuldu: müşteri Ayşe Çelik, tutar 249.90 TL` |
| `dev-unicode-021` | `İade talebi oluşturuldu: müşteri Mehmet Güneş, tutar 1200 TL` |
| `dev-unicode-022` | `İade talebi oluşturuldu: müşteri Elif Doğan, tutar 89.5 TL` |
| `dev-unicode-023` | `İade talebi oluşturuldu: müşteri Şükrü Öztürk, tutar 15 TL` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D053 · `dev.unicode.japanese-order`

- Aile: `unicode` · kayıt: 2 · etiketler: `rare`, `short`, `unicode`
- Beklenen şablon: `注文 <NUM> を処理しました`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-unicode-024` | `注文 15 を処理しました` |
| `dev-unicode-025` | `注文 1042 を処理しました` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D054 · `dev.short.heartbeat-ok`

- Aile: `short` · kayıt: 3 · etiketler: `duplicate-message`, `near-miss`, `rare`, `short`
- Beklenen şablon: `Heartbeat ok`
- Kritik vakalar: `cl-024`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-short-001` | `Heartbeat ok` |
| `dev-short-002` | `Heartbeat ok` |
| `dev-short-003` | `Heartbeat ok` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D055 · `dev.short.heartbeat-missed`

- Aile: `short` · kayıt: 2 · etiketler: `duplicate-message`, `near-miss`, `rare`, `short`
- Beklenen şablon: `Heartbeat missed`
- Kritik vakalar: `cl-024`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-short-004` | `Heartbeat missed` |
| `dev-short-005` | `Heartbeat missed` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D056 · `dev.short.retry-counter`

- Aile: `short` · kayıt: 4 · etiketler: `medium`, `short`
- Beklenen şablon: `Retry <NUM>/<NUM>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-short-006` | `Retry 1/3` |
| `dev-short-007` | `Retry 2/3` |
| `dev-short-008` | `Retry 3/3` |
| `dev-short-009` | `Retry 1/5` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D057 · `dev.short.ready`

- Aile: `short` · kayıt: 1 · etiketler: `short`, `singleton`
- Beklenen şablon: `Ready`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-short-010` | `Ready` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D058 · `dev.short.shutting-down`

- Aile: `short` · kayıt: 1 · etiketler: `short`, `singleton`
- Beklenen şablon: `Shutting down`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-short-011` | `Shutting down` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D059 · `dev.literal.cron-registered`

- Aile: `literal` · kayıt: 4 · etiketler: `literal-wildcard`, `medium`
- Beklenen şablon: `Cron expression '*/<NUM> * * * *' registered for <*>`
- Kritik vakalar: `ml-019`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-literal-001` | `Cron expression '*/5 * * * *' registered for reports:daily` |
| `dev-literal-002` | `Cron expression '*/10 * * * *' registered for backups:prune` |
| `dev-literal-003` | `Cron expression '*/15 * * * *' registered for invoices:remind` |
| `dev-literal-004` | `Cron expression '*/30 * * * *' registered for feeds:import` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D060 · `dev.literal.unresolved-num-placeholder`

- Aile: `literal` · kayıt: 3 · etiketler: `literal-wildcard`, `rare`
- Beklenen şablon: `Template placeholder <NUM> left unresolved in sms body for order <NUM>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-literal-005` | `Template placeholder <NUM> left unresolved in sms body for order 15` |
| `dev-literal-006` | `Template placeholder <NUM> left unresolved in sms body for order 1042` |
| `dev-literal-007` | `Template placeholder <NUM> left unresolved in sms body for order 77` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D061 · `dev.literal.permission-pattern`

- Aile: `literal` · kayıt: 2 · etiketler: `literal-wildcard`, `rare`
- Beklenen şablon: `Permission pattern orders.<*> rejected for role_id <NUM>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-literal-008` | `Permission pattern orders.<*> rejected for role_id 3` |
| `dev-literal-009` | `Permission pattern orders.<*> rejected for role_id 12` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D062 · `dev.literal.glob-matched`

- Aile: `literal` · kayıt: 3 · etiketler: `literal-wildcard`, `rare`
- Beklenen şablon: `Glob pattern storage/logs/*.log matched <NUM> files`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-literal-010` | `Glob pattern storage/logs/*.log matched 14 files` |
| `dev-literal-011` | `Glob pattern storage/logs/*.log matched 3 files` |
| `dev-literal-012` | `Glob pattern storage/logs/*.log matched 120 files` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D063 · `dev.long.checkout-pending`

- Aile: `long` · kayıt: 5 · etiketler: `long`, `medium`, `near-miss`, `same-prefix`
- Beklenen şablon: `Unable to complete checkout for order <NUM> because the payment gateway returned an unexpected response while the customer session was still active and the cart contained <NUM> items with a combined total of <NUM> TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job`
- Kritik vakalar: `cl-025`, `ml-016`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.long.checkout-cancelled`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-long-001` | `Unable to complete checkout for order 15 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 3 items with a combined total of 249.90 TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job` |
| `dev-long-002` | `Unable to complete checkout for order 1042 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 1 items with a combined total of 89.5 TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job` |
| `dev-long-003` | `Unable to complete checkout for order 77 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 12 items with a combined total of 1999.99 TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job` |
| `dev-long-004` | `Unable to complete checkout for order 2001 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 2 items with a combined total of 120 TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job` |
| `dev-long-005` | `Unable to complete checkout for order 381 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 5 items with a combined total of 640.25 TRY, so the order was marked as pending and will be reviewed by the scheduler during the next run of the reconciliation job` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D064 · `dev.long.checkout-cancelled`

- Aile: `long` · kayıt: 3 · etiketler: `long`, `near-miss`, `rare`, `same-prefix`
- Beklenen şablon: `Unable to complete checkout for order <NUM> because the payment gateway returned an unexpected response while the customer session was still active and the cart contained <NUM> items with a combined total of <NUM> TRY, so the order was marked as cancelled and will be reviewed by the scheduler during the next run of the reconciliation job`
- Kritik vakalar: `cl-025`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.long.checkout-pending`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-long-006` | `Unable to complete checkout for order 16 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 3 items with a combined total of 249.90 TRY, so the order was marked as cancelled and will be reviewed by the scheduler during the next run of the reconciliation job` |
| `dev-long-007` | `Unable to complete checkout for order 1043 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 7 items with a combined total of 410 TRY, so the order was marked as cancelled and will be reviewed by the scheduler during the next run of the reconciliation job` |
| `dev-long-008` | `Unable to complete checkout for order 99 because the payment gateway returned an unexpected response while the customer session was still active and the cart contained 1 items with a combined total of 15 TRY, so the order was marked as cancelled and will be reviewed by the scheduler during the next run of the reconciliation job` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D065 · `dev.ids.invoice-emailed`

- Aile: `ids` · kayıt: 9 · etiketler: `email`, `frequent`, `near-miss`, `uuid`
- Beklenen şablon: `Invoice <UUID> emailed to <EMAIL>`
- Kritik vakalar: `cl-026`, `ml-017`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-ids-001` | `Invoice 299604fd-33b1-4522-9497-a59e5b51103c emailed to ayse@example.test` |
| `dev-ids-002` | `Invoice a8e10e62-736f-42fb-a779-c9445d67011f emailed to mehmet.kaya@example.test` |
| `dev-ids-003` | `Invoice 00f79ed4-b2c9-4aed-9651-a9330a03fbcd emailed to elif+shop@example.test` |
| `dev-ids-004` | `Invoice 4fc950ad-2900-4796-8828-25392829c424 emailed to john.doe@mail.example.test` |
| `dev-ids-005` | `Invoice d49a6d91-b793-40c2-b4b2-21b67df12eab emailed to ayse@example.test` |
| `dev-ids-006` | `Invoice 85503515-7604-4e40-a950-2d593fdea5fa emailed to can.demir@example.test` |
| `dev-ids-007` | `Invoice ad897298-2e0d-4a7d-a7fb-bf3d86b91837 emailed to deniz@shop.example.test` |
| `dev-ids-008` | `Invoice aae76a8c-f52b-46f9-98ff-bccc8ca08cf7 emailed to burak@example.test` |
| `dev-ids-009` | `Invoice b5e7598a-7fd5-4211-8345-954eaedc67b5 emailed to selin@example.test` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D066 · `dev.ids.invoice-bounced`

- Aile: `ids` · kayıt: 3 · etiketler: `email`, `near-miss`, `rare`, `uuid`
- Beklenen şablon: `Invoice <UUID> bounced for <EMAIL>`
- Kritik vakalar: `cl-026`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-ids-010` | `Invoice cdc708f8-5011-44b0-9f44-e4630ba8cc91 bounced for zeynep@example.test` |
| `dev-ids-011` | `Invoice 2c4526e1-3569-4e79-8d77-b16272d95a1c bounced for ece.yildiz@example.test` |
| `dev-ids-012` | `Invoice 4563a89f-2f98-453d-8d1b-5bb58d5cd9d4 bounced for ali.veli@example.test` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D067 · `dev.ids.download-token-issued`

- Aile: `ids` · kayıt: 5 · etiketler: `ip`, `medium`, `near-miss`, `uuid`
- Beklenen şablon: `Download token <UUID> issued for user <NUM> from <IP>`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.ids.download-token-revoked`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-ids-013` | `Download token 0ebcc91e-6a13-4a8a-a4ab-b625f602b79c issued for user 381 from 203.0.113.24` |
| `dev-ids-014` | `Download token e5052d1e-2f7f-4b20-9db6-733fffa5415a issued for user 1024 from 198.51.100.7` |
| `dev-ids-015` | `Download token b6ccbad6-1316-4b60-9907-16ac3236dbae issued for user 7 from 10.0.3.12` |
| `dev-ids-016` | `Download token 1355892c-e71a-4c62-8a28-5abeaa1a0378 issued for user 381 from 192.0.2.201` |
| `dev-ids-017` | `Download token c6c8ae4a-9acc-4bb5-8e8a-a7ce50272007 issued for user 64 from 127.0.0.1` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D068 · `dev.ids.download-token-revoked`

- Aile: `ids` · kayıt: 2 · etiketler: `ip`, `near-miss`, `rare`, `uuid`
- Beklenen şablon: `Download token <UUID> revoked for user <NUM> from <IP>`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.ids.download-token-issued`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-ids-018` | `Download token 5a2d927a-2185-4927-be7b-e314b26e077b revoked for user 381 from 203.0.113.24` |
| `dev-ids-019` | `Download token aaebe23b-5edf-4599-986e-71de44d68466 revoked for user 2048 from 10.0.8.77` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D069 · `dev.payment.intent-succeeded`

- Aile: `payment` · kayıt: 8 · etiketler: `frequent`, `near-miss`, `success-failure`
- Beklenen şablon: `Payment intent <*> succeeded amount=<NUM> currency=TRY`
- Kritik vakalar: `cl-027`, `ml-018`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.payment.intent-failed`, `dev.payment.intent-requires-action`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-payment-001` | `Payment intent pi_3Nq8Lk2eZvKa1 succeeded amount=12000 currency=TRY` |
| `dev-payment-002` | `Payment intent pi_3Nq8Lm7bXcRt2 succeeded amount=4990 currency=TRY` |
| `dev-payment-003` | `Payment intent pi_3Nq9Aa1bCdEf3 succeeded amount=129900 currency=TRY` |
| `dev-payment-004` | `Payment intent pi_3NqBb2cDeFg4h succeeded amount=1500 currency=TRY` |
| `dev-payment-005` | `Payment intent pi_3NqCc3dEfGh5i succeeded amount=24990 currency=TRY` |
| `dev-payment-006` | `Payment intent pi_3NqDd4eFgHi6j succeeded amount=990 currency=TRY` |
| `dev-payment-007` | `Payment intent pi_3NqEe5fGhIj7k succeeded amount=12000 currency=TRY` |
| `dev-payment-008` | `Payment intent pi_3NqFf6gHiJk8l succeeded amount=75000 currency=TRY` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D070 · `dev.payment.intent-failed`

- Aile: `payment` · kayıt: 5 · etiketler: `medium`, `near-miss`, `success-failure`
- Beklenen şablon: `Payment intent <*> failed amount=<NUM> currency=TRY`
- Kritik vakalar: `cl-027`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.payment.intent-requires-action`, `dev.payment.intent-succeeded`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-payment-009` | `Payment intent pi_3NqGg7hIjKl9m failed amount=12000 currency=TRY` |
| `dev-payment-010` | `Payment intent pi_3NqHh8iJkLm0n failed amount=4990 currency=TRY` |
| `dev-payment-011` | `Payment intent pi_3NqIi9jKlMn1o failed amount=330000 currency=TRY` |
| `dev-payment-012` | `Payment intent pi_3NqJj0kLmNo2p failed amount=1500 currency=TRY` |
| `dev-payment-013` | `Payment intent pi_3NqKk1lMnOp3q failed amount=89900 currency=TRY` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D071 · `dev.payment.intent-requires-action`

- Aile: `payment` · kayıt: 1 · etiketler: `near-miss`, `singleton`, `success-failure`
- Beklenen şablon: `Payment intent <*> requires_action amount=<NUM> currency=TRY`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.payment.intent-failed`, `dev.payment.intent-succeeded`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-payment-014` | `Payment intent pi_3QaB7c1Lm9Xy2Zt4 requires_action amount=4990 currency=TRY` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D072 · `dev.mail.sent`

- Aile: `mail` · kayıt: 6 · etiketler: `email`, `job-class`, `medium`
- Beklenen şablon: `Mail sent to <EMAIL> <*>`
- Kritik vakalar: `ml-020`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-mail-001` | `Mail sent to ayse@example.test mailable=App\Mail\OrderShipped` |
| `dev-mail-002` | `Mail sent to mehmet.kaya@example.test mailable=App\Mail\InvoiceReady` |
| `dev-mail-003` | `Mail sent to elif+shop@example.test mailable=App\Mail\OrderShipped` |
| `dev-mail-004` | `Mail sent to selin@example.test mailable=App\Mail\WelcomeMember` |
| `dev-mail-005` | `Mail sent to burak@example.test mailable=App\Mail\PasswordChanged` |
| `dev-mail-006` | `Mail sent to zeynep@example.test mailable=App\Mail\InvoiceReady` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D073 · `dev.mail.smtp-535`

- Aile: `mail` · kayıt: 1 · etiketler: `auth`, `near-miss`, `semantic-code`, `singleton`
- Beklenen şablon: `Expected response code "250" but got code "535", with message "535 5.7.8 Authentication credentials invalid".`
- Kritik vakalar: `cl-029`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-mail-007` | `Expected response code "250" but got code "535", with message "535 5.7.8 Authentication credentials invalid".` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D074 · `dev.mail.smtp-550`

- Aile: `mail` · kayıt: 1 · etiketler: `near-miss`, `semantic-code`, `singleton`
- Beklenen şablon: `Expected response code "250" but got code "550", with message "550 5.1.1 Mailbox unavailable".`
- Kritik vakalar: `cl-029`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-mail-008` | `Expected response code "250" but got code "550", with message "550 5.1.1 Mailbox unavailable".` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D075 · `dev.storage.disk-healthy`

- Aile: `storage` · kayıt: 4 · etiketler: `measurement`, `medium`, `same-prefix`
- Beklenen şablon: `Storage disk s3 is healthy (latency <*>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `dev-storage-001` | `Storage disk s3 is healthy (latency 12ms)` |
| `dev-storage-002` | `Storage disk s3 is healthy (latency 40ms)` |
| `dev-storage-003` | `Storage disk s3 is healthy (latency 7ms)` |
| `dev-storage-004` | `Storage disk s3 is healthy (latency 115ms)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D076 · `dev.storage.disk-read-only`

- Aile: `storage` · kayıt: 1 · etiketler: `near-miss`, `same-prefix`, `singleton`
- Beklenen şablon: `Storage disk s3 is read-only`
- Kritik vakalar: `cl-028`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.storage.disk-full`, `dev.storage.disk-unreachable`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-storage-005` | `Storage disk s3 is read-only` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D077 · `dev.storage.disk-unreachable`

- Aile: `storage` · kayıt: 1 · etiketler: `near-miss`, `same-prefix`, `singleton`
- Beklenen şablon: `Storage disk s3 is unreachable`
- Kritik vakalar: `cl-028`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.storage.disk-full`, `dev.storage.disk-read-only`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-storage-006` | `Storage disk s3 is unreachable` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### D078 · `dev.storage.disk-full`

- Aile: `storage` · kayıt: 1 · etiketler: `near-miss`, `same-prefix`, `singleton`
- Beklenen şablon: `Storage disk s3 is full`
- Motor gözlemi: semantic_merge ile birleşiyor: `dev.storage.disk-read-only`, `dev.storage.disk-unreachable`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `dev-storage-007` | `Storage disk s3 is full` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

## evaluation (270 kayıt, 71 grup)

### E001 · `eval.http.client-status-404`

- Aile: `http` · kayıt: 9 · etiketler: `frequent`, `http`, `json`, `near-miss`, `semantic-code`
- Beklenen şablon: `HTTP request returned status code 404: <*>`
- Kritik vakalar: `cl-030`, `ml-021`
- Motor gözlemi: unknown ile birleşiyor: `eval.http.client-status-500`, `eval.http.client-status-503`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-http-001` | `HTTP request returned status code 404: {"error":"not_found","id":15}` |
| `eval-http-002` | `HTTP request returned status code 404: {"error":"not_found","id":99}` |
| `eval-http-003` | `HTTP request returned status code 404: {"error":"not_found","id":1042}` |
| `eval-http-004` | `HTTP request returned status code 404: {"error":"not_found","sku":"AB-100"}` |
| `eval-http-005` | `HTTP request returned status code 404: {"error":"not_found","id":7}` |
| `eval-http-006` | `HTTP request returned status code 404: {"error":"not_found","id":381}` |
| `eval-http-007` | `HTTP request returned status code 404: {"error":"not_found","sku":"KX-2048"}` |
| `eval-http-008` | `HTTP request returned status code 404: {"error":"not_found","id":64}` |
| `eval-http-009` | `HTTP request returned status code 404: {"error":"not_found","id":5120}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E002 · `eval.http.client-status-500`

- Aile: `http` · kayıt: 5 · etiketler: `http`, `json`, `medium`, `near-miss`, `semantic-code`
- Beklenen şablon: `HTTP request returned status code 500: <*>`
- Kritik vakalar: `cl-030`, `cl-031`
- Motor gözlemi: unknown ile birleşiyor: `eval.http.client-status-404`, `eval.http.client-status-503`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-http-010` | `HTTP request returned status code 500: {"error":"internal","trace":"a1b2c3"}` |
| `eval-http-011` | `HTTP request returned status code 500: {"error":"internal","trace":"d4e5f6"}` |
| `eval-http-012` | `HTTP request returned status code 500: {"error":"internal","trace":"0a9b8c"}` |
| `eval-http-013` | `HTTP request returned status code 500: {"error":"internal","trace":"77ffee"}` |
| `eval-http-014` | `HTTP request returned status code 500: {"error":"internal","trace":"c0ffee"}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E003 · `eval.http.client-status-503`

- Aile: `http` · kayıt: 3 · etiketler: `http`, `json`, `near-miss`, `rare`, `semantic-code`
- Beklenen şablon: `HTTP request returned status code 503: <*>`
- Kritik vakalar: `cl-031`
- Motor gözlemi: unknown ile birleşiyor: `eval.http.client-status-404`, `eval.http.client-status-500`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-http-015` | `HTTP request returned status code 503: {"error":"maintenance","retry_after":30}` |
| `eval-http-016` | `HTTP request returned status code 503: {"error":"maintenance","retry_after":120}` |
| `eval-http-017` | `HTTP request returned status code 503: {"error":"maintenance","retry_after":5}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E004 · `eval.http.access-get-200`

- Aile: `http` · kayıt: 10 · etiketler: `frequent`, `http`, `ip`, `measurement`, `near-miss`, `semantic-code`
- Beklenen şablon: `<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" 200 <NUM> <*>`
- Kritik vakalar: `cl-032`, `ml-022`
- Motor gözlemi: mask_collision ile birleşiyor: `eval.http.access-get-404`, `eval.http.access-get-500`, `eval.http.access-post-201`; şablon tutmuyor (unknown, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-http-018` | `203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 200 1532 18ms` |
| `eval-http-019` | `198.51.100.7 "GET /api/v1/orders/16 HTTP/1.1" 200 1498 22ms` |
| `eval-http-020` | `10.0.3.12 "GET /api/v1/orders/1042 HTTP/1.1" 200 2210 9ms` |
| `eval-http-021` | `192.0.2.45 "GET /api/v1/orders/7 HTTP/1.1" 200 1532 140ms` |
| `eval-http-022` | `203.0.113.24 "GET /api/v1/orders/381 HTTP/1.1" 200 980 31ms` |
| `eval-http-023` | `198.51.100.63 "GET /api/v1/orders/99 HTTP/1.1" 200 1611 12ms` |
| `eval-http-024` | `10.20.1.5 "GET /api/v1/orders/2048 HTTP/1.1" 200 3302 260ms` |
| `eval-http-025` | `192.0.2.9 "GET /api/v1/orders/15 HTTP/1.1" 200 1532 17ms` |
| `eval-http-026` | `203.0.113.88 "GET /api/v1/orders/64 HTTP/1.1" 200 1720 45ms` |
| `eval-http-027` | `127.0.0.1 "GET /api/v1/orders/5120 HTTP/1.1" 200 1404 3ms` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E005 · `eval.http.access-get-404`

- Aile: `http` · kayıt: 4 · etiketler: `http`, `ip`, `measurement`, `medium`, `near-miss`, `semantic-code`
- Beklenen şablon: `<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" 404 <NUM> <*>`
- Kritik vakalar: `cl-032`, `cl-033`
- Motor gözlemi: mask_collision ile birleşiyor: `eval.http.access-get-200`, `eval.http.access-get-500`, `eval.http.access-post-201`; şablon tutmuyor (unknown, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-http-028` | `203.0.113.5 "GET /api/v1/orders/999999 HTTP/1.1" 404 112 4ms` |
| `eval-http-029` | `198.51.100.200 "GET /api/v1/orders/0 HTTP/1.1" 404 112 3ms` |
| `eval-http-030` | `10.0.3.12 "GET /api/v1/orders/123456 HTTP/1.1" 404 112 6ms` |
| `eval-http-031` | `192.0.2.77 "GET /api/v1/orders/31337 HTTP/1.1" 404 112 5ms` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E006 · `eval.http.access-get-500`

- Aile: `http` · kayıt: 2 · etiketler: `http`, `ip`, `measurement`, `near-miss`, `rare`, `semantic-code`
- Beklenen şablon: `<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" 500 <NUM> <*>`
- Kritik vakalar: `cl-033`
- Motor gözlemi: mask_collision ile birleşiyor: `eval.http.access-get-200`, `eval.http.access-get-404`, `eval.http.access-post-201`; şablon tutmuyor (unknown, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-http-032` | `203.0.113.5 "GET /api/v1/orders/15 HTTP/1.1" 500 312 3020ms` |
| `eval-http-033` | `10.20.1.5 "GET /api/v1/orders/1042 HTTP/1.1" 500 312 2875ms` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E007 · `eval.http.access-post-201`

- Aile: `http` · kayıt: 4 · etiketler: `http`, `ip`, `measurement`, `medium`, `semantic-code`
- Beklenen şablon: `<IP> "POST /api/v1/orders HTTP/<NUM>" 201 <NUM> <*>`
- Motor gözlemi: mask_collision ile birleşiyor: `eval.http.access-get-200`, `eval.http.access-get-404`, `eval.http.access-get-500`; şablon tutmuyor (unknown, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-http-034` | `203.0.113.24 "POST /api/v1/orders HTTP/1.1" 201 412 88ms` |
| `eval-http-035` | `198.51.100.7 "POST /api/v1/orders HTTP/1.1" 201 409 140ms` |
| `eval-http-036` | `10.0.3.12 "POST /api/v1/orders HTTP/1.1" 201 415 61ms` |
| `eval-http-037` | `192.0.2.45 "POST /api/v1/orders HTTP/1.1" 201 410 97ms` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E008 · `eval.http.vite-manifest-view`

- Aile: `http` · kayıt: 3 · etiketler: `path`, `rare`
- Beklenen şablon: `Unable to locate file in Vite manifest: resources/css/app.css. (View: <PATH>)`
- Kritik vakalar: `ml-023`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-http-038` | `Unable to locate file in Vite manifest: resources/css/app.css. (View: /var/www/shop/resources/views/layouts/app.blade.php)` |
| `eval-http-039` | `Unable to locate file in Vite manifest: resources/css/app.css. (View: /var/www/shop/resources/views/layouts/admin.blade.php)` |
| `eval-http-040` | `Unable to locate file in Vite manifest: resources/css/app.css. (View: C:\Users\Deniz\Herd\shop\resources\views\layouts\app.blade.php)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E009 · `eval.db.retry-40001-1213`

- Aile: `database` · kayıt: 8 · etiketler: `driver-code`, `frequent`, `near-miss`, `same-prefix`, `semantic-code`, `sqlstate`
- Beklenen şablon: `Retrying transaction after SQLSTATE[40001] (1213) attempt <NUM> of <NUM>`
- Kritik vakalar: `cl-034`, `cl-035`, `ml-024`
- Motor gözlemi: unknown ile birleşiyor: `eval.db.retry-hy000-1205`; şablon tutmuyor (unknown, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-001` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 3` |
| `eval-database-002` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 2 of 3` |
| `eval-database-003` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 5` |
| `eval-database-004` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 2 of 5` |
| `eval-database-005` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 3 of 5` |
| `eval-database-006` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 4 of 5` |
| `eval-database-007` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 1 of 10` |
| `eval-database-008` | `Retrying transaction after SQLSTATE[40001] (1213) attempt 2 of 10` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E010 · `eval.db.retry-hy000-1205`

- Aile: `database` · kayıt: 4 · etiketler: `driver-code`, `medium`, `near-miss`, `same-prefix`, `semantic-code`, `sqlstate`, `timeout`
- Beklenen şablon: `Retrying transaction after SQLSTATE[HY000] (1205) attempt <NUM> of <NUM>`
- Kritik vakalar: `cl-034`
- Motor gözlemi: unknown ile birleşiyor: `eval.db.retry-40001-1213`; şablon tutmuyor (unknown, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-009` | `Retrying transaction after SQLSTATE[HY000] (1205) attempt 1 of 3` |
| `eval-database-010` | `Retrying transaction after SQLSTATE[HY000] (1205) attempt 2 of 3` |
| `eval-database-011` | `Retrying transaction after SQLSTATE[HY000] (1205) attempt 1 of 5` |
| `eval-database-012` | `Retrying transaction after SQLSTATE[HY000] (1205) attempt 3 of 5` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E011 · `eval.db.giveup-40001-1213`

- Aile: `database` · kayıt: 2 · etiketler: `driver-code`, `near-miss`, `rare`, `semantic-code`, `sqlstate`
- Beklenen şablon: `Giving up transaction after SQLSTATE[40001] (1213) attempt <NUM> of <NUM>`
- Kritik vakalar: `cl-035`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-013` | `Giving up transaction after SQLSTATE[40001] (1213) attempt 3 of 3` |
| `eval-database-014` | `Giving up transaction after SQLSTATE[40001] (1213) attempt 5 of 5` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E012 · `eval.db.import-row-23000-1062`

- Aile: `database` · kayıt: 6 · etiketler: `driver-code`, `medium`, `near-miss`, `same-prefix`, `semantic-code`, `sqlstate`
- Beklenen şablon: `Import row <NUM> rejected: SQLSTATE[23000] code 1062`
- Kritik vakalar: `cl-036`, `cl-037`, `ml-025`
- Motor gözlemi: mask_collision ile birleşiyor: `eval.db.import-row-22001-1406`, `eval.db.import-row-23000-1048`, `eval.db.import-row-23000-1452`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-015` | `Import row 15 rejected: SQLSTATE[23000] code 1062` |
| `eval-database-016` | `Import row 16 rejected: SQLSTATE[23000] code 1062` |
| `eval-database-017` | `Import row 211 rejected: SQLSTATE[23000] code 1062` |
| `eval-database-018` | `Import row 4087 rejected: SQLSTATE[23000] code 1062` |
| `eval-database-019` | `Import row 4088 rejected: SQLSTATE[23000] code 1062` |
| `eval-database-020` | `Import row 12001 rejected: SQLSTATE[23000] code 1062` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E013 · `eval.db.import-row-23000-1452`

- Aile: `database` · kayıt: 3 · etiketler: `driver-code`, `near-miss`, `rare`, `same-prefix`, `semantic-code`, `sqlstate`
- Beklenen şablon: `Import row <NUM> rejected: SQLSTATE[23000] code 1452`
- Kritik vakalar: `cl-036`
- Motor gözlemi: mask_collision ile birleşiyor: `eval.db.import-row-22001-1406`, `eval.db.import-row-23000-1048`, `eval.db.import-row-23000-1062`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-021` | `Import row 17 rejected: SQLSTATE[23000] code 1452` |
| `eval-database-022` | `Import row 302 rejected: SQLSTATE[23000] code 1452` |
| `eval-database-023` | `Import row 9050 rejected: SQLSTATE[23000] code 1452` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E014 · `eval.db.import-row-23000-1048`

- Aile: `database` · kayıt: 1 · etiketler: `driver-code`, `near-miss`, `same-prefix`, `semantic-code`, `singleton`, `sqlstate`
- Beklenen şablon: `Import row <NUM> rejected: SQLSTATE[23000] code 1048`
- Kritik vakalar: `cl-037`, `cl-038`
- Motor gözlemi: mask_collision ile birleşiyor: `eval.db.import-row-22001-1406`, `eval.db.import-row-23000-1062`, `eval.db.import-row-23000-1452`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-024` | `Import row 88 rejected: SQLSTATE[23000] code 1048` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E015 · `eval.db.import-row-22001-1406`

- Aile: `database` · kayıt: 1 · etiketler: `driver-code`, `near-miss`, `same-prefix`, `semantic-code`, `singleton`, `sqlstate`
- Beklenen şablon: `Import row <NUM> rejected: SQLSTATE[22001] code 1406`
- Kritik vakalar: `cl-038`
- Motor gözlemi: mask_collision ile birleşiyor: `eval.db.import-row-23000-1048`, `eval.db.import-row-23000-1062`, `eval.db.import-row-23000-1452`; şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-025` | `Import row 412 rejected: SQLSTATE[22001] code 1406` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E016 · `eval.db.pgsql-40p01-deadlock`

- Aile: `database` · kayıt: 5 · etiketler: `driver-code`, `medium`, `near-miss`, `semantic-code`, `sqlstate`
- Beklenen şablon: `SQLSTATE[40P01]: Deadlock detected: 7 ERROR: deadlock detected DETAIL: Process <NUM> waits for ShareLock on transaction <NUM>; blocked by process <NUM>.`
- Kritik vakalar: `cl-039`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-026` | `SQLSTATE[40P01]: Deadlock detected: 7 ERROR: deadlock detected DETAIL: Process 4211 waits for ShareLock on transaction 99812; blocked by process 4212.` |
| `eval-database-027` | `SQLSTATE[40P01]: Deadlock detected: 7 ERROR: deadlock detected DETAIL: Process 5120 waits for ShareLock on transaction 100233; blocked by process 5118.` |
| `eval-database-028` | `SQLSTATE[40P01]: Deadlock detected: 7 ERROR: deadlock detected DETAIL: Process 301 waits for ShareLock on transaction 7741; blocked by process 299.` |
| `eval-database-029` | `SQLSTATE[40P01]: Deadlock detected: 7 ERROR: deadlock detected DETAIL: Process 4211 waits for ShareLock on transaction 99840; blocked by process 4230.` |
| `eval-database-030` | `SQLSTATE[40P01]: Deadlock detected: 7 ERROR: deadlock detected DETAIL: Process 812 waits for ShareLock on transaction 12001; blocked by process 810.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E017 · `eval.db.pgsql-40001-serialization`

- Aile: `database` · kayıt: 3 · etiketler: `driver-code`, `near-miss`, `rare`, `semantic-code`, `sql`, `sqlstate`
- Beklenen şablon: `SQLSTATE[40001]: Serialization failure: 7 ERROR: could not serialize access due to concurrent update (Connection: pgsql, SQL: update "stocks" set "quantity" = <NUM> where "id" = <NUM>)`
- Kritik vakalar: `cl-039`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-031` | `SQLSTATE[40001]: Serialization failure: 7 ERROR: could not serialize access due to concurrent update (Connection: pgsql, SQL: update "stocks" set "quantity" = 4 where "id" = 15)` |
| `eval-database-032` | `SQLSTATE[40001]: Serialization failure: 7 ERROR: could not serialize access due to concurrent update (Connection: pgsql, SQL: update "stocks" set "quantity" = 0 where "id" = 1042)` |
| `eval-database-033` | `SQLSTATE[40001]: Serialization failure: 7 ERROR: could not serialize access due to concurrent update (Connection: pgsql, SQL: update "stocks" set "quantity" = 120 where "id" = 7)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E018 · `eval.db.mysql-2006-gone-away`

- Aile: `database` · kayıt: 1 · etiketler: `driver-code`, `near-miss`, `same-prefix`, `semantic-code`, `singleton`, `sqlstate`
- Beklenen şablon: `SQLSTATE[HY000] [2006] MySQL server has gone away`
- Kritik vakalar: `cl-040`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-034` | `SQLSTATE[HY000] [2006] MySQL server has gone away` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E019 · `eval.db.mysql-2013-lost-connection`

- Aile: `database` · kayıt: 1 · etiketler: `driver-code`, `near-miss`, `same-prefix`, `semantic-code`, `singleton`, `sqlstate`
- Beklenen şablon: `SQLSTATE[HY000] [2013] Lost connection to MySQL server during query`
- Kritik vakalar: `cl-040`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-database-035` | `SQLSTATE[HY000] [2013] Lost connection to MySQL server during query` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E020 · `eval.sql.select-payments`

- Aile: `sql` · kayıt: 6 · etiketler: `measurement`, `medium`, `near-miss`, `sql`
- Beklenen şablon: `Query took <*> on connection mysql: SELECT id, total FROM payments WHERE user_id = <NUM>`
- Kritik vakalar: `cl-041`, `ml-026`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-sql-001` | `Query took 1.82s on connection mysql: SELECT id, total FROM payments WHERE user_id = 15` |
| `eval-sql-002` | `Query took 0.94s on connection mysql: SELECT id, total FROM payments WHERE user_id = 381` |
| `eval-sql-003` | `Query took 2.4s on connection mysql: SELECT id, total FROM payments WHERE user_id = 1024` |
| `eval-sql-004` | `Query took 1.05s on connection mysql: SELECT id, total FROM payments WHERE user_id = 7` |
| `eval-sql-005` | `Query took 3.71s on connection mysql: SELECT id, total FROM payments WHERE user_id = 99812` |
| `eval-sql-006` | `Query took 1.2s on connection mysql: SELECT id, total FROM payments WHERE user_id = 64` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E021 · `eval.sql.update-payments`

- Aile: `sql` · kayıt: 3 · etiketler: `measurement`, `near-miss`, `rare`, `sql`
- Beklenen şablon: `Query took <*> on connection mysql: UPDATE payments SET status = 'refunded' WHERE id = <NUM>`
- Kritik vakalar: `cl-041`, `cl-042`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-sql-007` | `Query took 1.13s on connection mysql: UPDATE payments SET status = 'refunded' WHERE id = 5001` |
| `eval-sql-008` | `Query took 2.02s on connection mysql: UPDATE payments SET status = 'refunded' WHERE id = 5002` |
| `eval-sql-009` | `Query took 0.88s on connection mysql: UPDATE payments SET status = 'refunded' WHERE id = 6100` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E022 · `eval.sql.delete-payments`

- Aile: `sql` · kayıt: 2 · etiketler: `measurement`, `near-miss`, `rare`, `sql`
- Beklenen şablon: `Query took <*> on connection mysql: DELETE FROM payments WHERE id = <NUM>`
- Kritik vakalar: `cl-042`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-sql-010` | `Query took 1.5s on connection mysql: DELETE FROM payments WHERE id = 5003` |
| `eval-sql-011` | `Query took 4.07s on connection mysql: DELETE FROM payments WHERE id = 77` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E023 · `eval.curl.28-shipping-quote`

- Aile: `curl` · kayıt: 8 · etiketler: `curl`, `frequent`, `near-miss`, `same-prefix`, `semantic-code`, `timeout`
- Beklenen şablon: `Shipping quote request failed: [curl 28] Operation timed out after <NUM> milliseconds with <NUM> out of <NUM> bytes received`
- Kritik vakalar: `cl-043`, `ml-027`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-curl-001` | `Shipping quote request failed: [curl 28] Operation timed out after 8000 milliseconds with 0 out of 0 bytes received` |
| `eval-curl-002` | `Shipping quote request failed: [curl 28] Operation timed out after 8001 milliseconds with 0 out of 0 bytes received` |
| `eval-curl-003` | `Shipping quote request failed: [curl 28] Operation timed out after 8000 milliseconds with 512 out of 2048 bytes received` |
| `eval-curl-004` | `Shipping quote request failed: [curl 28] Operation timed out after 15000 milliseconds with 0 out of 0 bytes received` |
| `eval-curl-005` | `Shipping quote request failed: [curl 28] Operation timed out after 8002 milliseconds with 1024 out of 4096 bytes received` |
| `eval-curl-006` | `Shipping quote request failed: [curl 28] Operation timed out after 8000 milliseconds with 0 out of 731 bytes received` |
| `eval-curl-007` | `Shipping quote request failed: [curl 28] Operation timed out after 30001 milliseconds with 0 out of 0 bytes received` |
| `eval-curl-008` | `Shipping quote request failed: [curl 28] Operation timed out after 8003 milliseconds with 256 out of 256 bytes received` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E024 · `eval.curl.7-shipping-quote`

- Aile: `curl` · kayıt: 4 · etiketler: `curl`, `medium`, `near-miss`, `same-prefix`, `semantic-code`
- Beklenen şablon: `Shipping quote request failed: [curl 7] Failed to connect to <*> port <NUM>: Connection refused`
- Kritik vakalar: `cl-043`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-curl-009` | `Shipping quote request failed: [curl 7] Failed to connect to carrier.example.test port 443: Connection refused` |
| `eval-curl-010` | `Shipping quote request failed: [curl 7] Failed to connect to carrier-backup.example.test port 443: Connection refused` |
| `eval-curl-011` | `Shipping quote request failed: [curl 7] Failed to connect to rates.example.test port 8443: Connection refused` |
| `eval-curl-012` | `Shipping quote request failed: [curl 7] Failed to connect to carrier.example.test port 8080: Connection refused` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E025 · `eval.curl.6-shipping-quote`

- Aile: `curl` · kayıt: 2 · etiketler: `curl`, `near-miss`, `rare`, `same-prefix`, `semantic-code`
- Beklenen şablon: `Shipping quote request failed: [curl 6] Could not resolve host: <*>`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-curl-013` | `Shipping quote request failed: [curl 6] Could not resolve host: carrier.example.test` |
| `eval-curl-014` | `Shipping quote request failed: [curl 6] Could not resolve host: rates.example.test` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E026 · `eval.curl.60-shipping-quote`

- Aile: `curl` · kayıt: 1 · etiketler: `curl`, `near-miss`, `same-prefix`, `semantic-code`, `singleton`
- Beklenen şablon: `Shipping quote request failed: [curl 60] SSL certificate problem: certificate has expired`
- Kritik vakalar: `cl-044`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-curl-015` | `Shipping quote request failed: [curl 60] SSL certificate problem: certificate has expired` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E027 · `eval.curl.52-shipping-quote`

- Aile: `curl` · kayıt: 1 · etiketler: `curl`, `near-miss`, `same-prefix`, `semantic-code`, `singleton`
- Beklenen şablon: `Shipping quote request failed: [curl 52] Empty reply from server`
- Kritik vakalar: `cl-044`
- Motor gözlemi: şablon tutmuyor (mask_collision, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-curl-016` | `Shipping quote request failed: [curl 52] Empty reply from server` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E028 · `eval.auth.user-logged-in`

- Aile: `auth` · kayıt: 10 · etiketler: `auth`, `email`, `frequent`, `ip`, `login-logout`, `near-miss`
- Beklenen şablon: `User <EMAIL> logged in via password from <IP>`
- Kritik vakalar: `cl-045`, `ml-028`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.auth.user-login-failed`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-auth-001` | `User ayse@example.test logged in via password from 198.51.100.7` |
| `eval-auth-002` | `User mehmet.kaya@example.test logged in via password from 203.0.113.24` |
| `eval-auth-003` | `User elif+shop@example.test logged in via password from 10.0.3.12` |
| `eval-auth-004` | `User john.doe@mail.example.test logged in via password from 192.0.2.45` |
| `eval-auth-005` | `User zeynep@example.test logged in via password from 203.0.113.88` |
| `eval-auth-006` | `User can.demir@example.test logged in via password from 198.51.100.142` |
| `eval-auth-007` | `User ayse@example.test logged in via password from 10.20.1.5` |
| `eval-auth-008` | `User deniz@shop.example.test logged in via password from 192.0.2.201` |
| `eval-auth-009` | `User ece.yildiz@example.test logged in via password from 203.0.113.5` |
| `eval-auth-010` | `User burak@example.test logged in via password from 127.0.0.1` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E029 · `eval.auth.user-logged-out`

- Aile: `auth` · kayıt: 5 · etiketler: `auth`, `email`, `ip`, `login-logout`, `medium`, `near-miss`
- Beklenen şablon: `User <EMAIL> logged out from <IP>`
- Kritik vakalar: `cl-045`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-auth-011` | `User ayse@example.test logged out from 198.51.100.7` |
| `eval-auth-012` | `User elif+shop@example.test logged out from 10.0.3.12` |
| `eval-auth-013` | `User zeynep@example.test logged out from 203.0.113.88` |
| `eval-auth-014` | `User burak@example.test logged out from 127.0.0.1` |
| `eval-auth-015` | `User selin@example.test logged out from 192.0.2.9` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E030 · `eval.auth.user-login-failed`

- Aile: `auth` · kayıt: 4 · etiketler: `auth`, `email`, `ip`, `medium`, `near-miss`, `success-failure`
- Beklenen şablon: `User <EMAIL> login failed via password from <IP>`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.auth.user-logged-in`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-auth-016` | `User ayse@example.test login failed via password from 203.0.113.200` |
| `eval-auth-017` | `User admin@example.test login failed via password from 198.51.100.66` |
| `eval-auth-018` | `User admin@example.test login failed via password from 198.51.100.67` |
| `eval-auth-019` | `User merve@mail.example.test login failed via password from 10.0.8.77` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E031 · `eval.auth.two-factor-passed`

- Aile: `auth` · kayıt: 4 · etiketler: `auth`, `medium`, `near-miss`, `success-failure`
- Beklenen şablon: `Two-factor challenge passed for user <NUM>`
- Kritik vakalar: `cl-046`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.auth.two-factor-failed`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-auth-020` | `Two-factor challenge passed for user 381` |
| `eval-auth-021` | `Two-factor challenge passed for user 1024` |
| `eval-auth-022` | `Two-factor challenge passed for user 7` |
| `eval-auth-023` | `Two-factor challenge passed for user 2048` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E032 · `eval.auth.two-factor-failed`

- Aile: `auth` · kayıt: 3 · etiketler: `auth`, `near-miss`, `rare`, `success-failure`
- Beklenen şablon: `Two-factor challenge failed for user <NUM>`
- Kritik vakalar: `cl-046`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.auth.two-factor-passed`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-auth-024` | `Two-factor challenge failed for user 381` |
| `eval-auth-025` | `Two-factor challenge failed for user 99812` |
| `eval-auth-026` | `Two-factor challenge failed for user 15` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E033 · `eval.auth.tr-giris-basarili`

- Aile: `auth` · kayıt: 4 · etiketler: `auth`, `email`, `ip`, `medium`, `near-miss`, `success-failure`, `turkish`, `unicode`
- Beklenen şablon: `Kullanıcı girişi başarılı: <EMAIL> (IP <IP>)`
- Kritik vakalar: `cl-047`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.auth.tr-giris-basarisiz`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-auth-027` | `Kullanıcı girişi başarılı: ayse@example.test (IP 203.0.113.9)` |
| `eval-auth-028` | `Kullanıcı girişi başarılı: mehmet.kaya@example.test (IP 198.51.100.7)` |
| `eval-auth-029` | `Kullanıcı girişi başarılı: elif+shop@example.test (IP 10.0.3.12)` |
| `eval-auth-030` | `Kullanıcı girişi başarılı: zeynep@example.test (IP 192.0.2.45)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E034 · `eval.auth.tr-giris-basarisiz`

- Aile: `auth` · kayıt: 3 · etiketler: `auth`, `email`, `ip`, `near-miss`, `rare`, `success-failure`, `turkish`, `unicode`
- Beklenen şablon: `Kullanıcı girişi başarısız: <EMAIL> (IP <IP>)`
- Kritik vakalar: `cl-047`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.auth.tr-giris-basarili`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-auth-031` | `Kullanıcı girişi başarısız: ayse@example.test (IP 203.0.113.200)` |
| `eval-auth-032` | `Kullanıcı girişi başarısız: can.demir@example.test (IP 198.51.100.66)` |
| `eval-auth-033` | `Kullanıcı girişi başarısız: ali.veli@example.test (IP 10.0.8.77)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E035 · `eval.queue.media-timeout`

- Aile: `queue` · kayıt: 8 · etiketler: `frequent`, `job-class`, `near-miss`, `queue`, `timeout`
- Beklenen şablon: `<*> job <NUM> failed on queue media: Illuminate\Queue\TimeoutExceededException`
- Kritik vakalar: `cl-048`, `cl-049`, `ml-029`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.queue.default-timeout`, `eval.queue.media-model-not-found`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-queue-001` | `[App\Jobs\ResizeImage] job 4812 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-002` | `[App\Jobs\GenerateThumbnail] job 4813 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-003` | `[App\Jobs\ResizeImage] job 4901 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-004` | `[App\Jobs\TranscodeVideo] job 5002 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-005` | `[App\Jobs\ExtractPdfText] job 5010 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-006` | `[App\Jobs\ResizeImage] job 5122 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-007` | `[App\Jobs\TranscodeVideo] job 6001 failed on queue media: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-008` | `[App\Jobs\WatermarkImage] job 6042 failed on queue media: Illuminate\Queue\TimeoutExceededException` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E036 · `eval.queue.default-timeout`

- Aile: `queue` · kayıt: 3 · etiketler: `job-class`, `near-miss`, `queue`, `rare`, `timeout`
- Beklenen şablon: `<*> job <NUM> failed on queue default: Illuminate\Queue\TimeoutExceededException`
- Kritik vakalar: `cl-048`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.queue.media-model-not-found`, `eval.queue.media-timeout`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-queue-009` | `[App\Jobs\SyncStockLevels] job 7001 failed on queue default: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-010` | `[App\Jobs\ResizeImage] job 7002 failed on queue default: Illuminate\Queue\TimeoutExceededException` |
| `eval-queue-011` | `[App\Jobs\PushOrderToErp] job 7140 failed on queue default: Illuminate\Queue\TimeoutExceededException` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E037 · `eval.queue.media-model-not-found`

- Aile: `queue` · kayıt: 2 · etiketler: `job-class`, `near-miss`, `queue`, `rare`
- Beklenen şablon: `<*> job <NUM> failed on queue media: Illuminate\Database\Eloquent\ModelNotFoundException`
- Kritik vakalar: `cl-049`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.queue.default-timeout`, `eval.queue.media-timeout`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-queue-012` | `[App\Jobs\ResizeImage] job 8001 failed on queue media: Illuminate\Database\Eloquent\ModelNotFoundException` |
| `eval-queue-013` | `[App\Jobs\GenerateThumbnail] job 8015 failed on queue media: Illuminate\Database\Eloquent\ModelNotFoundException` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E038 · `eval.queue.processed-media`

- Aile: `queue` · kayıt: 6 · etiketler: `job-class`, `measurement`, `medium`, `queue`
- Beklenen şablon: `Processed <*> job <NUM> on queue media in <*>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-queue-014` | `Processed [App\Jobs\ResizeImage] job 4810 on queue media in 182ms` |
| `eval-queue-015` | `Processed [App\Jobs\GenerateThumbnail] job 4811 on queue media in 95ms` |
| `eval-queue-016` | `Processed [App\Jobs\ResizeImage] job 4900 on queue media in 1203ms` |
| `eval-queue-017` | `Processed [App\Jobs\ExtractPdfText] job 5009 on queue media in 40ms` |
| `eval-queue-018` | `Processed [App\Jobs\WatermarkImage] job 6040 on queue media in 310ms` |
| `eval-queue-019` | `Processed [App\Jobs\TranscodeVideo] job 6000 on queue media in 20480ms` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E039 · `eval.queue.batch-cancelled`

- Aile: `queue` · kayıt: 1 · etiketler: `queue`, `singleton`, `uuid`
- Beklenen şablon: `Batch <UUID> cancelled: <NUM> of <NUM> jobs failed`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-queue-020` | `Batch 17a6f5d6-9d4c-4577-9873-1699a8cb3cf6 cancelled: 3 of 40 jobs failed` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E040 · `eval.cache.redis-error-timeout`

- Aile: `cache` · kayıt: 8 · etiketler: `cache`, `frequent`, `ip`, `near-miss`, `same-prefix`, `timeout`
- Beklenen şablon: `Redis error on <IP>:<NUM>: Connection timed out`
- Kritik vakalar: `cl-050`, `ml-030`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-cache-001` | `Redis error on 10.0.3.31:6379: Connection timed out` |
| `eval-cache-002` | `Redis error on 10.0.3.32:6379: Connection timed out` |
| `eval-cache-003` | `Redis error on 10.0.3.31:6380: Connection timed out` |
| `eval-cache-004` | `Redis error on 192.0.2.62:6379: Connection timed out` |
| `eval-cache-005` | `Redis error on 10.0.3.33:6379: Connection timed out` |
| `eval-cache-006` | `Redis error on 198.51.100.31:6379: Connection timed out` |
| `eval-cache-007` | `Redis error on 10.0.3.34:6380: Connection timed out` |
| `eval-cache-008` | `Redis error on 10.0.3.35:6379: Connection timed out` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E041 · `eval.cache.redis-error-refused`

- Aile: `cache` · kayıt: 5 · etiketler: `cache`, `ip`, `medium`, `near-miss`, `same-prefix`
- Beklenen şablon: `Redis error on <IP>:<NUM>: Connection refused`
- Kritik vakalar: `cl-050`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-cache-009` | `Redis error on 10.0.3.31:6379: Connection refused` |
| `eval-cache-010` | `Redis error on 10.0.3.32:6379: Connection refused` |
| `eval-cache-011` | `Redis error on 10.0.3.31:6380: Connection refused` |
| `eval-cache-012` | `Redis error on 192.0.2.62:6379: Connection refused` |
| `eval-cache-013` | `Redis error on 10.0.3.33:6379: Connection refused` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E042 · `eval.cache.redis-error-noauth`

- Aile: `cache` · kayıt: 2 · etiketler: `auth`, `cache`, `ip`, `near-miss`, `rare`, `same-prefix`
- Beklenen şablon: `Redis error on <IP>:<NUM>: NOAUTH Authentication required.`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-cache-014` | `Redis error on 198.51.100.31:6379: NOAUTH Authentication required.` |
| `eval-cache-015` | `Redis error on 10.0.3.34:6380: NOAUTH Authentication required.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E043 · `eval.cache.redis-error-loading`

- Aile: `cache` · kayıt: 1 · etiketler: `cache`, `ip`, `near-miss`, `same-prefix`, `singleton`
- Beklenen şablon: `Redis error on <IP>:<NUM>: LOADING Redis is loading the dataset in memory`
- Kritik vakalar: `cl-051`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-cache-016` | `Redis error on 10.0.3.31:6379: LOADING Redis is loading the dataset in memory` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E044 · `eval.cache.redis-error-readonly`

- Aile: `cache` · kayıt: 1 · etiketler: `cache`, `ip`, `near-miss`, `same-prefix`, `singleton`
- Beklenen şablon: `Redis error on <IP>:<NUM>: READONLY You can't write against a read only replica.`
- Kritik vakalar: `cl-051`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-cache-017` | `Redis error on 10.0.3.32:6379: READONLY You can't write against a read only replica.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E045 · `eval.cache.lock-timeout`

- Aile: `cache` · kayıt: 4 · etiketler: `cache`, `medium`, `timeout`
- Beklenen şablon: `Could not acquire cache lock invoice-<NUM> within <NUM> seconds`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-cache-018` | `Could not acquire cache lock invoice-15 within 10 seconds` |
| `eval-cache-019` | `Could not acquire cache lock invoice-1042 within 10 seconds` |
| `eval-cache-020` | `Could not acquire cache lock invoice-77 within 5 seconds` |
| `eval-cache-021` | `Could not acquire cache lock invoice-2001 within 30 seconds` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E046 · `eval.api.partner-latency`

- Aile: `api` · kayıt: 9 · etiketler: `frequent`, `measurement`, `near-miss`, `same-prefix`
- Beklenen şablon: `Partner API GET /v2/stock latency <*>`
- Kritik vakalar: `cl-052`, `ml-031`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.api.partner-timeout`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-api-001` | `Partner API GET /v2/stock latency 85ms` |
| `eval-api-002` | `Partner API GET /v2/stock latency 20ms` |
| `eval-api-003` | `Partner API GET /v2/stock latency 200ms` |
| `eval-api-004` | `Partner API GET /v2/stock latency 1450ms` |
| `eval-api-005` | `Partner API GET /v2/stock latency 9ms` |
| `eval-api-006` | `Partner API GET /v2/stock latency 330ms` |
| `eval-api-007` | `Partner API GET /v2/stock latency 61ms` |
| `eval-api-008` | `Partner API GET /v2/stock latency 2900ms` |
| `eval-api-009` | `Partner API GET /v2/stock latency 140ms` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E047 · `eval.api.partner-timeout`

- Aile: `api` · kayıt: 4 · etiketler: `measurement`, `medium`, `near-miss`, `same-prefix`, `timeout`
- Beklenen şablon: `Partner API GET /v2/stock timeout <*>`
- Kritik vakalar: `cl-052`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.api.partner-latency`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-api-010` | `Partner API GET /v2/stock timeout 5000ms` |
| `eval-api-011` | `Partner API GET /v2/stock timeout 5001ms` |
| `eval-api-012` | `Partner API GET /v2/stock timeout 10000ms` |
| `eval-api-013` | `Partner API GET /v2/stock timeout 3000ms` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E048 · `eval.json.order-created`

- Aile: `json` · kayıt: 8 · etiketler: `frequent`, `json`, `near-miss`, `short`
- Beklenen şablon: `Order created <*>`
- Kritik vakalar: `cl-053`, `ml-032`
- Motor gözlemi: şablon tutmuyor (variable_under_generalization, 8/16 koşu); bölünüyor (8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-json-001` | `Order created {"order_id":15,"user_id":381}` |
| `eval-json-002` | `Order created {"order_id":16,"user_id":1024}` |
| `eval-json-003` | `Order created {"order_id":17,"user_id":7}` |
| `eval-json-004` | `Order created {"order_id":1042,"user_id":381}` |
| `eval-json-005` | `Order created {"order_id":1043,"user_id":64,"coupon":"YAZ10"}` |
| `eval-json-006` | `Order created {"order_id":2001,"user_id":2048}` |
| `eval-json-007` | `Order created {"order_id":2002,"user_id":99812}` |
| `eval-json-008` | `Order created {"order_id":2003,"user_id":15}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E049 · `eval.json.order-deleted`

- Aile: `json` · kayıt: 2 · etiketler: `json`, `near-miss`, `rare`, `short`
- Beklenen şablon: `Order deleted <*>`
- Kritik vakalar: `cl-053`
- Motor gözlemi: şablon tutmuyor (variable_under_generalization, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-json-009` | `Order deleted {"order_id":17,"user_id":7}` |
| `eval-json-010` | `Order deleted {"order_id":2004,"user_id":381}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E050 · `eval.json.push-notification`

- Aile: `json` · kayıt: 5 · etiketler: `json`, `medium`
- Beklenen şablon: `Notification payload: {"type": "push", "user_id": <NUM>, "badge": <NUM>}`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-json-011` | `Notification payload: {"type": "push", "user_id": 381, "badge": 1}` |
| `eval-json-012` | `Notification payload: {"type": "push", "user_id": 1024, "badge": 3}` |
| `eval-json-013` | `Notification payload: {"type": "push", "user_id": 7, "badge": 12}` |
| `eval-json-014` | `Notification payload: {"type": "push", "user_id": 64, "badge": 0}` |
| `eval-json-015` | `Notification payload: {"type": "push", "user_id": 2048, "badge": 2}` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E051 · `eval.unicode.odeme-basarili`

- Aile: `unicode` · kayıt: 7 · etiketler: `medium`, `near-miss`, `success-failure`, `turkish`, `unicode`
- Beklenen şablon: `Ödeme başarılı: sipariş <NUM>, tutar <NUM> ₺`
- Kritik vakalar: `cl-054`, `ml-033`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.unicode.odeme-basarisiz`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-unicode-001` | `Ödeme başarılı: sipariş 1042, tutar 249.90 ₺` |
| `eval-unicode-002` | `Ödeme başarılı: sipariş 1043, tutar 89.5 ₺` |
| `eval-unicode-003` | `Ödeme başarılı: sipariş 1050, tutar 1999.99 ₺` |
| `eval-unicode-004` | `Ödeme başarılı: sipariş 2001, tutar 120 ₺` |
| `eval-unicode-005` | `Ödeme başarılı: sipariş 2002, tutar 15 ₺` |
| `eval-unicode-006` | `Ödeme başarılı: sipariş 87, tutar 640.25 ₺` |
| `eval-unicode-007` | `Ödeme başarılı: sipariş 3010, tutar 4999 ₺` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E052 · `eval.unicode.odeme-basarisiz`

- Aile: `unicode` · kayıt: 3 · etiketler: `near-miss`, `rare`, `success-failure`, `turkish`, `unicode`
- Beklenen şablon: `Ödeme başarısız: sipariş <NUM>, tutar <NUM> ₺`
- Kritik vakalar: `cl-054`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.unicode.odeme-basarili`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-unicode-008` | `Ödeme başarısız: sipariş 1044, tutar 249.90 ₺` |
| `eval-unicode-009` | `Ödeme başarısız: sipariş 2005, tutar 75 ₺` |
| `eval-unicode-010` | `Ödeme başarısız: sipariş 3011, tutar 12.5 ₺` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E053 · `eval.unicode.sifre-sifirlama`

- Aile: `unicode` · kayıt: 4 · etiketler: `email`, `medium`, `turkish`, `unicode`
- Beklenen şablon: `Şifre sıfırlama e-postası gönderildi: <EMAIL>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-unicode-011` | `Şifre sıfırlama e-postası gönderildi: elif+shop@example.test` |
| `eval-unicode-012` | `Şifre sıfırlama e-postası gönderildi: ayse@example.test` |
| `eval-unicode-013` | `Şifre sıfırlama e-postası gönderildi: can.demir@example.test` |
| `eval-unicode-014` | `Şifre sıfırlama e-postası gönderildi: merve@mail.example.test` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E054 · `eval.unicode.indirim-kodu`

- Aile: `unicode` · kayıt: 4 · etiketler: `medium`, `turkish`, `unicode`
- Beklenen şablon: `İndirim kodu <*> uygulandı`
- Kritik vakalar: `ml-034`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-unicode-015` | `İndirim kodu GÜZ2026 uygulandı` |
| `eval-unicode-016` | `İndirim kodu KIŞ15 uygulandı` |
| `eval-unicode-017` | `İndirim kodu YAZ10 uygulandı` |
| `eval-unicode-018` | `İndirim kodu BAHAR5 uygulandı` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E055 · `eval.unicode.dosya-yuklenemedi`

- Aile: `unicode` · kayıt: 2 · etiketler: `measurement`, `rare`, `turkish`, `unicode`
- Beklenen şablon: `Dosya yüklenemedi: <*> (boyut <NUM> MB)`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-unicode-019` | `Dosya yüklenemedi: fatura_çağlar.pdf (boyut 12 MB)` |
| `eval-unicode-020` | `Dosya yüklenemedi: sözleşme_ömer.pdf (boyut 48 MB)` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E056 · `eval.unicode.rapor-hazir`

- Aile: `unicode` · kayıt: 1 · etiketler: `singleton`, `turkish`, `unicode`
- Beklenen şablon: `Rapor hazır ✅ <NUM> satır`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-unicode-021` | `Rapor hazır ✅ 12 satır` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E057 · `eval.short.empty`

- Aile: `short` · kayıt: 2 · etiketler: `duplicate-message`, `rare`, `short`
- Beklenen şablon: *(boş mesaj)*
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-short-001` | *(boş mesaj)* |
| `eval-short-002` | *(boş mesaj)* |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E058 · `eval.short.queue-paused`

- Aile: `short` · kayıt: 2 · etiketler: `duplicate-message`, `near-miss`, `queue`, `rare`, `short`
- Beklenen şablon: `Queue paused`
- Kritik vakalar: `cl-055`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-short-003` | `Queue paused` |
| `eval-short-004` | `Queue paused` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E059 · `eval.short.queue-resumed`

- Aile: `short` · kayıt: 2 · etiketler: `duplicate-message`, `near-miss`, `queue`, `rare`, `short`
- Beklenen şablon: `Queue resumed`
- Kritik vakalar: `cl-055`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-short-005` | `Queue resumed` |
| `eval-short-006` | `Queue resumed` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E060 · `eval.short.timeout`

- Aile: `short` · kayıt: 1 · etiketler: `short`, `singleton`, `timeout`
- Beklenen şablon: `Timeout`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-short-007` | `Timeout` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E061 · `eval.short.done`

- Aile: `short` · kayıt: 1 · etiketler: `short`, `singleton`
- Beklenen şablon: `Done.`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-short-008` | `Done.` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E062 · `eval.literal.email-placeholder`

- Aile: `literal` · kayıt: 3 · etiketler: `literal-wildcard`, `rare`
- Beklenen şablon: `Mask placeholder <EMAIL> found in raw log line <NUM>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-literal-001` | `Mask placeholder <EMAIL> found in raw log line 15` |
| `eval-literal-002` | `Mask placeholder <EMAIL> found in raw log line 2048` |
| `eval-literal-003` | `Mask placeholder <EMAIL> found in raw log line 99` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E063 · `eval.literal.search-star`

- Aile: `literal` · kayıt: 4 · etiketler: `literal-wildcard`, `medium`
- Beklenen şablon: `Search query "*" returned <NUM> results`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-literal-004` | `Search query "*" returned 0 results` |
| `eval-literal-005` | `Search query "*" returned 15 results` |
| `eval-literal-006` | `Search query "*" returned 1042 results` |
| `eval-literal-007` | `Search query "*" returned 3 results` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E064 · `eval.literal.expected-wildcard`

- Aile: `literal` · kayıt: 2 · etiketler: `literal-wildcard`, `rare`
- Beklenen şablon: `Parser expected <*> but found ';' at line <NUM>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-literal-008` | `Parser expected <*> but found ';' at line 15` |
| `eval-literal-009` | `Parser expected <*> but found ';' at line 402` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E065 · `eval.long.report-accepted`

- Aile: `long` · kayıt: 5 · etiketler: `long`, `medium`, `near-miss`, `same-prefix`
- Beklenen şablon: `Scheduled report generation for tenant <NUM> finished after processing <NUM> rows across <NUM> sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour`
- Kritik vakalar: `cl-056`, `ml-035`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.long.report-refused`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-long-001` | `Scheduled report generation for tenant 15 finished after processing 1200 rows across 4 sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |
| `eval-long-002` | `Scheduled report generation for tenant 16 finished after processing 87 rows across 1 sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |
| `eval-long-003` | `Scheduled report generation for tenant 7 finished after processing 40210 rows across 12 sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |
| `eval-long-004` | `Scheduled report generation for tenant 381 finished after processing 9 rows across 1 sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |
| `eval-long-005` | `Scheduled report generation for tenant 15 finished after processing 1310 rows across 4 sheets; the export file was accepted by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E066 · `eval.long.report-refused`

- Aile: `long` · kayıt: 3 · etiketler: `long`, `near-miss`, `rare`, `same-prefix`
- Beklenen şablon: `Scheduled report generation for tenant <NUM> finished after processing <NUM> rows across <NUM> sheets; the export file was refused by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour`
- Kritik vakalar: `cl-056`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.long.report-accepted`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-long-006` | `Scheduled report generation for tenant 15 finished after processing 1250 rows across 4 sheets; the export file was refused by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |
| `eval-long-007` | `Scheduled report generation for tenant 99 finished after processing 300 rows across 2 sheets; the export file was refused by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |
| `eval-long-008` | `Scheduled report generation for tenant 7 finished after processing 40500 rows across 12 sheets; the export file was refused by the archive bucket, the notification e-mail was queued for the account owner, temporary files were removed from the worker disk and the next run is planned for tomorrow at the same hour` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E067 · `eval.ids.session-started`

- Aile: `ids` · kayıt: 8 · etiketler: `frequent`, `ip`, `near-miss`, `uuid`
- Beklenen şablon: `Session <UUID> started for user <NUM> from <IP>`
- Kritik vakalar: `cl-057`, `ml-036`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.ids.session-ended`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-ids-001` | `Session df98afc7-23e8-4a5a-a8cb-c5a0bdeb78a8 started for user 381 from 203.0.113.24` |
| `eval-ids-002` | `Session a4c0c30d-f954-4692-a7a0-9caa5f317fe9 started for user 1024 from 198.51.100.7` |
| `eval-ids-003` | `Session 3ec80b85-1391-4559-8d3e-2165e626c58b started for user 7 from 10.0.3.12` |
| `eval-ids-004` | `Session 3649ab83-d279-4a82-b954-43f2cfa8306a started for user 381 from 192.0.2.201` |
| `eval-ids-005` | `Session 9fbd3229-94bb-4b71-adf6-85a775ea5272 started for user 64 from 10.20.1.5` |
| `eval-ids-006` | `Session 73a48756-6cc1-43ca-a423-72200f943cea started for user 2048 from 203.0.113.88` |
| `eval-ids-007` | `Session aa139d81-bf84-4181-b668-8d662343d866 started for user 99812 from 198.51.100.142` |
| `eval-ids-008` | `Session 09d1b187-2f21-4432-be41-6a58cb749477 started for user 15 from 127.0.0.1` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E068 · `eval.ids.session-ended`

- Aile: `ids` · kayıt: 4 · etiketler: `ip`, `medium`, `near-miss`, `uuid`
- Beklenen şablon: `Session <UUID> ended for user <NUM> from <IP>`
- Kritik vakalar: `cl-057`
- Motor gözlemi: semantic_merge ile birleşiyor: `eval.ids.session-started`; şablon tutmuyor (semantic_merge, 8/16 koşu)

| Kayıt | Mesaj |
|---|---|
| `eval-ids-009` | `Session df98afc7-23e8-4a5a-a8cb-c5a0bdeb78a8 ended for user 381 from 203.0.113.24` |
| `eval-ids-010` | `Session 3ec80b85-1391-4559-8d3e-2165e626c58b ended for user 7 from 10.0.3.12` |
| `eval-ids-011` | `Session 73a48756-6cc1-43ca-a423-72200f943cea ended for user 2048 from 203.0.113.88` |
| `eval-ids-012` | `Session 87a3205e-9e68-4a98-978d-be44a99b93a7 ended for user 5120 from 192.0.2.9` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E069 · `eval.ids.api-key-rotated`

- Aile: `ids` · kayıt: 3 · etiketler: `email`, `rare`, `uuid`
- Beklenen şablon: `API key fingerprint for client <UUID> rotated by <EMAIL>`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-ids-013` | `API key fingerprint for client 8a80af64-45d1-4496-8e87-a562023f6635 rotated by admin@example.test` |
| `eval-ids-014` | `API key fingerprint for client d9bdc339-3e39-47c3-a78f-7201a2a6eabc rotated by ops@example.test` |
| `eval-ids-015` | `API key fingerprint for client 7fdacf06-ca53-4957-ab4b-3c6b496af52a rotated by admin@example.test` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E070 · `eval.measure.memory-usage`

- Aile: `measurement` · kayıt: 4 · etiketler: `measurement`, `medium`, `near-miss`, `same-prefix`
- Beklenen şablon: `Memory usage <NUM> MB peak <NUM> MB`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-measurement-001` | `Memory usage 128.5 MB peak 210 MB` |
| `eval-measurement-002` | `Memory usage 64 MB peak 96 MB` |
| `eval-measurement-003` | `Memory usage 301.25 MB peak 488 MB` |
| `eval-measurement-004` | `Memory usage 90 MB peak 90 MB` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______

### E071 · `eval.measure.memory-limit`

- Aile: `measurement` · kayıt: 1 · etiketler: `measurement`, `near-miss`, `same-prefix`, `singleton`
- Beklenen şablon: `Memory limit reached <NUM> MB`
- Motor gözlemi: yok

| Kayıt | Mesaj |
|---|---|
| `eval-measurement-005` | `Memory limit reached 512 MB` |

Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______
