#!/usr/bin/env python3
"""Generator of the veylog accuracy-lab dataset, version 1 (labeling policy v1).

This script is the provenance of tests/data/accuracy_lab/v1/. Every gold group below was
declared by hand: group id, family, tags, the expected template (a hand-written string, written
from the labeling policy in tests/data/accuracy_lab/v1/README.md, never from veylog's output)
and its messages, either written out or filled from explicit, hand-picked value lists. Nothing
is random: the only derived values are UUIDs, computed from a fixed label with SHA-256, so the
generator has no seed (manifest "seed": null) and two runs produce byte-identical files.

The generated JSONL files (and cases.json) are the source of truth for tests; this script only
documents how they were produced. Regenerate with:

    python scripts/accuracy-lab/generate_dataset_v1.py

Output: development.jsonl, evaluation.jsonl, cases.json, manifest.json and README.md in
tests/data/accuracy_lab/v1/, UTF-8 without BOM, LF line endings.
"""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "tests" / "data" / "accuracy_lab" / "v1"
CREATED = "2026-12-12"
SEED = None

SIZE_TAGS = ("frequent", "medium", "rare", "singleton")
CATEGORY_TAGS = (
    "http", "sqlstate", "driver-code", "curl", "auth", "queue", "cache", "timeout", "uuid", "ip",
    "email", "sql", "unicode", "turkish", "json", "long", "short", "duplicate-message",
    "literal-wildcard", "measurement", "same-prefix", "semantic-code", "near-miss",
    "url", "path", "time", "job-class", "login-logout", "success-failure",
)
TAG_VOCABULARY = CATEGORY_TAGS + SIZE_TAGS


def uuid_for(label):
    """A fixed, fictional version-4 style UUID derived from a label (no randomness)."""
    h = hashlib.sha256(f"veylog-accuracy-lab-v1:{label}".encode("utf-8")).hexdigest()
    return f"{h[0:8]}-{h[8:12]}-4{h[13:16]}-{'89ab'[int(h[16], 16) % 4]}{h[17:20]}-{h[20:32]}"


def fill(pattern, rows):
    """Replace «1», «2», ... in pattern with the values of each row (hand-picked lists)."""
    out = []
    for row in rows:
        if not isinstance(row, tuple):
            row = (row,)
        message = pattern
        for i, value in enumerate(row, 1):
            message = message.replace(f"«{i}»", str(value))
        assert "«" not in message, (pattern, row)
        out.append(message)
    return out


DEV = []
EVAL = []


def group(split, gid, family, tags, template, messages):
    tags = list(tags)
    # `short` is defined by the template: 1-3 tokens, or the empty message
    if len(template.split(" ")) <= 3 and "short" not in tags:
        tags.append("short")
    split.append({"group_id": gid, "family": family, "tags": tags,
                  "expected_template": template, "messages": list(messages)})


CURL_SEE = "(see https://curl.example.test/libcurl-errors.html)"

# =====================================================================================
# DEVELOPMENT SPLIT
# =====================================================================================

# --- http: status codes are semantic, routes and HTTP methods ------------------------
D = DEV
group(D, "dev.http.request-status-404", "http", ["http", "semantic-code", "near-miss", "url"],
      "HTTP request to <URL> returned status 404",
      fill("HTTP request to «1» returned status 404", [
          "https://api.catalog.test/v1/products/15",
          "https://api.catalog.test/v1/products/99",
          "https://api.catalog.test/v1/categories/7",
          "https://cdn.example.test/img/1042.jpg",
          "https://api.shipping.test/v2/labels/381",
          "https://hooks.example.test/orders/15/status",
          "https://api.catalog.test/v1/products/1024?lang=tr",
          "https://api.loyalty.test/members/8812",
          "https://api.shipping.test/v2/labels/77",
          "https://api.catalog.test/v1/brands/3",
      ]))
group(D, "dev.http.request-status-500", "http", ["http", "semantic-code", "near-miss", "url"],
      "HTTP request to <URL> returned status 500",
      fill("HTTP request to «1» returned status 500", [
          "https://api.payments.test/v1/charges",
          "https://api.payments.test/v1/refunds/551",
          "https://api.shipping.test/v2/labels",
          "https://erp.example.test/api/orders/15",
          "https://api.loyalty.test/members/8812/points",
      ]))
group(D, "dev.http.request-status-503", "http", ["http", "semantic-code", "near-miss", "url"],
      "HTTP request to <URL> returned status 503",
      fill("HTTP request to «1» returned status 503", [
          "https://api.payments.test/v1/charges",
          "https://search.example.test/products?q=lamba",
          "https://api.shipping.test/v2/rates",
      ]))
group(D, "dev.http.route-not-found", "http", ["http"],
      "NotFoundHttpException: The route <*> could not be found.",
      fill("NotFoundHttpException: The route «1» could not be found.", [
          "api/v2/orders/15",
          "api/v2/invoices/7",
          "admin/reports/export",
          "wp-login.php",
          "api/v2/orders/15/items",
      ]))
group(D, "dev.http.method-get-not-allowed", "http", ["http", "same-prefix", "near-miss"],
      "MethodNotAllowedHttpException: The GET method is not supported for route <*> Supported methods: POST.",
      ["MethodNotAllowedHttpException: The GET method is not supported for route api/checkout. Supported methods: POST."])
group(D, "dev.http.method-delete-not-allowed", "http", ["http", "same-prefix", "near-miss"],
      "MethodNotAllowedHttpException: The DELETE method is not supported for route <*> Supported methods: GET, HEAD.",
      ["MethodNotAllowedHttpException: The DELETE method is not supported for route api/cart/15. Supported methods: GET, HEAD."])

# --- database: SQLSTATE codes and driver error codes ---------------------------------
group(D, "dev.db.sqlstate-23000-1062-order-reference", "database",
      ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-<NUM>-<NUM>' for key "
      "'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) "
      "values (ORD-<NUM>-<NUM>, <NUM>))",
      fill("SQLSTATE[23000]: Integrity constraint violation: 1062 Duplicate entry 'ORD-«1»-«2»' for key "
           "'orders.orders_reference_unique' (Connection: mysql, SQL: insert into `orders` (`reference`, `user_id`) "
           "values (ORD-«1»-«2», «3»))", [
               ("2026", "0001", 381), ("2026", "0002", 1024), ("2026", "0417", 7), ("2025", "9981", 99812),
               ("2026", "1200", 15), ("2026", "0042", 381), ("2026", "0815", 2048), ("2026", "3003", 64),
           ]))
group(D, "dev.db.sqlstate-23000-1452-order-items", "database",
      ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "SQLSTATE[23000]: Integrity constraint violation: 1452 Cannot add or update a child row: a foreign key "
      "constraint fails (`shop`.`order_items`, CONSTRAINT `order_items_order_id_foreign` FOREIGN KEY (`order_id`) "
      "REFERENCES `orders` (`id`)) (Connection: mysql, SQL: insert into `order_items` (`order_id`, `product_id`) "
      "values (<NUM>, <NUM>))",
      fill("SQLSTATE[23000]: Integrity constraint violation: 1452 Cannot add or update a child row: a foreign key "
           "constraint fails (`shop`.`order_items`, CONSTRAINT `order_items_order_id_foreign` FOREIGN KEY (`order_id`) "
           "REFERENCES `orders` (`id`)) (Connection: mysql, SQL: insert into `order_items` (`order_id`, `product_id`) "
           "values («1», «2»))", [(99001, 7), (99002, 15), (120034, 3), (99001, 42)]))
group(D, "dev.db.sqlstate-23000-1048-not-null", "database",
      ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "SQLSTATE[23000]: Integrity constraint violation: 1048 Column <*> cannot be null",
      fill("SQLSTATE[23000]: Integrity constraint violation: 1048 Column '«1»' cannot be null",
           ["customer_id", "city", "postal_code"]))
group(D, "dev.db.sqlstate-40001-1213-wallets", "database",
      ["sqlstate", "driver-code", "semantic-code", "sql", "near-miss"],
      "SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting "
      "transaction (Connection: mysql, SQL: update `wallets` set `balance` = <NUM> where `id` = <NUM>)",
      fill("SQLSTATE[40001]: Serialization failure: 1213 Deadlock found when trying to get lock; try restarting "
           "transaction (Connection: mysql, SQL: update `wallets` set `balance` = «1» where `id` = «2»)", [
               ("120.5", 15), ("80", 16), ("0", 381), ("1999.99", 7), ("45.25", 1024),
           ]))
group(D, "dev.db.sqlstate-hy000-1205-wallets", "database",
      ["sqlstate", "driver-code", "semantic-code", "sql", "timeout", "near-miss"],
      "SQLSTATE[HY000]: General error: 1205 Lock wait timeout exceeded; try restarting transaction "
      "(Connection: mysql, SQL: update `wallets` set `balance` = <NUM> where `id` = <NUM>)",
      fill("SQLSTATE[HY000]: General error: 1205 Lock wait timeout exceeded; try restarting transaction "
           "(Connection: mysql, SQL: update `wallets` set `balance` = «1» where `id` = «2»)", [
               ("310", 15), ("12.75", 2048),
           ]))
group(D, "dev.db.sqlstate-hy000-2002-socket", "database",
      ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "SQLSTATE[HY000] [2002] No such file or directory (Connection: mysql, SQL: select * from `sessions` "
      "where `id` = <*> limit <NUM>)",
      fill("SQLSTATE[HY000] [2002] No such file or directory (Connection: mysql, SQL: select * from `sessions` "
           "where `id` = «1» limit 1)", [
               "Xk9pQ2rT7vW1yZ3a", "b4N8mC2xL6qP0sR5", "7hJ3kD9fG1aS5wE2", "Tt2Yy8Uu4Ii6Oo0P",
           ]))
group(D, "dev.db.sqlstate-hy000-2002-refused", "database",
      ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `sessions` "
      "where `id` = <*> limit <NUM>)",
      fill("SQLSTATE[HY000] [2002] Connection refused (Connection: mysql, SQL: select * from `sessions` "
           "where `id` = «1» limit 1)", [
               "Qw3Er5Ty7Ui9Op1A", "zX8cV6bN4mL2kJ0H", "Pp9Oo7Ii5Uu3Yy1T",
           ]))
group(D, "dev.db.sqlstate-hy000-1045-access-denied", "database",
      ["sqlstate", "driver-code", "semantic-code", "ip", "auth"],
      "SQLSTATE[HY000] [1045] Access denied for user 'forge'@'<IP>' (using password: YES)",
      fill("SQLSTATE[HY000] [1045] Access denied for user 'forge'@'«1»' (using password: YES)",
           ["10.0.2.15", "10.0.2.16"]))
group(D, "dev.db.sqlstate-08006-pgsql-refused", "database",
      ["sqlstate", "driver-code", "semantic-code", "ip"],
      "SQLSTATE[08006] [7] could not connect to server: Connection refused Is the server running on host "
      "\"<IP>\" and accepting TCP/IP connections on port <NUM>?",
      ["SQLSTATE[08006] [7] could not connect to server: Connection refused Is the server running on host "
       "\"10.0.4.20\" and accepting TCP/IP connections on port 5432?"])
group(D, "dev.db.sqlstate-23505-pgsql-unique", "database",
      ["sqlstate", "driver-code", "semantic-code", "email"],
      "SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "
      "\"customers_email_unique\" DETAIL: Key (email)=(<EMAIL>) already exists.",
      fill("SQLSTATE[23505]: Unique violation: 7 ERROR: duplicate key value violates unique constraint "
           "\"customers_email_unique\" DETAIL: Key (email)=(«1») already exists.", [
               "ayse@example.test", "mehmet.kaya@example.test", "elif+shop@example.test",
               "john.doe@mail.example.test", "zeynep@example.test", "can.demir@example.test",
           ]))
group(D, "dev.db.sqlstate-42p01-pgsql-undefined-table", "database",
      ["sqlstate", "driver-code", "semantic-code", "sql", "literal-wildcard"],
      "SQLSTATE[42P01]: Undefined table: 7 ERROR: relation <*> does not exist LINE <NUM>: select * from <*> "
      "where \"tenant_id\" = $<NUM>",
      fill("SQLSTATE[42P01]: Undefined table: 7 ERROR: relation \"«1»\" does not exist LINE 1: select * from \"«1»\" "
           "where \"tenant_id\" = $1", ["audit_logs", "report_snapshots"]))

# --- sql: same table, different statement --------------------------------------------
group(D, "dev.sql.select-invoices", "sql", ["sql", "measurement", "literal-wildcard", "near-miss"],
      "[query] <*> select * from `invoices` where `customer_id` = <NUM> and `status` = 'open'",
      fill("[query] «1»ms select * from `invoices` where `customer_id` = «2» and `status` = 'open'", [
          ("245.31", 381), ("12.5", 15), ("980.02", 1024), ("33", 7), ("7.81", 99812),
          ("1500.4", 64), ("64.2", 2048), ("410", 381), ("2.07", 15),
      ]))
group(D, "dev.sql.update-invoices", "sql", ["sql", "measurement", "time", "near-miss"],
      "[query] <*> update `invoices` set `status` = 'paid', `paid_at` = '<TIME>' where `id` = <NUM>",
      fill("[query] «1»ms update `invoices` set `status` = 'paid', `paid_at` = '«2»' where `id` = «3»", [
          ("88.1", "2026-11-03T10:15:00", 501), ("14.02", "2026-11-03T10:16:42", 502),
          ("230", "2026-11-04T08:00:09", 777), ("9.9", "2026-11-05T23:59:59", 1201),
          ("41.37", "2026-11-06T12:30:00", 1388),
      ]))
group(D, "dev.sql.delete-invoices", "sql", ["sql", "measurement", "near-miss"],
      "[query] <*> delete from `invoices` where `id` = <NUM>",
      fill("[query] «1»ms delete from `invoices` where `id` = «2»", [("12.04", 503), ("3.3", 9001), ("118", 77)]))

# --- curl: error numbers are semantic -------------------------------------------------
group(D, "dev.curl.28-connection-timeout", "curl",
      ["curl", "semantic-code", "timeout", "url", "near-miss"],
      f"cURL error 28: Connection timed out after <NUM> milliseconds (see <URL>) for <URL>",
      fill(f"cURL error 28: Connection timed out after «1» milliseconds {CURL_SEE} for «2»", [
          (5001, "https://api.shipping.test/v1/rates"),
          (5002, "https://api.shipping.test/v1/rates?zip=35000"),
          (10001, "https://api.payments.test/v1/charges"),
          (5000, "https://erp.example.test/api/stock/15"),
          (3001, "https://hooks.example.test/orders/1042"),
          (5003, "https://api.loyalty.test/members/8812"),
          (10002, "https://api.payments.test/v1/refunds"),
          (5004, "https://erp.example.test/api/stock/99"),
      ]))
group(D, "dev.curl.7-connect-refused", "curl",
      ["curl", "semantic-code", "ip", "url", "near-miss"],
      f"cURL error 7: Failed to connect to <IP> port <NUM> after <NUM> ms: Connection refused (see <URL>) for <URL>",
      fill(f"cURL error 7: Failed to connect to «1» port «2» after «3» ms: Connection refused {CURL_SEE} for «4»", [
          ("10.0.5.31", 8443, 3, "https://inventory.example.test/api/stock"),
          ("10.0.5.32", 8443, 1, "https://inventory.example.test/api/stock/15"),
          ("192.0.2.45", 443, 12, "https://api.shipping.test/v1/rates"),
          ("10.0.5.31", 9000, 0, "https://inventory.example.test/health"),
          ("198.51.100.142", 443, 27, "https://api.payments.test/v1/charges"),
      ]))
group(D, "dev.curl.6-resolve-host", "curl", ["curl", "semantic-code", "url", "near-miss"],
      f"cURL error 6: Could not resolve host: <*> (see <URL>) for <URL>",
      fill(f"cURL error 6: Could not resolve host: «1» {CURL_SEE} for https://«1»/«2»", [
          ("payments.example.test", "v1/charges"),
          ("inventory.example.test", "api/stock"),
          ("api.shipping.test", "v1/rates"),
      ]))
group(D, "dev.curl.35-ssl-connect", "curl", ["curl", "semantic-code", "url"],
      f"cURL error 35: OpenSSL SSL_connect: SSL_ERROR_SYSCALL in connection to <*> (see <URL>) for <URL>",
      [f"cURL error 35: OpenSSL SSL_connect: SSL_ERROR_SYSCALL in connection to sso.example.test:443 {CURL_SEE} "
       f"for https://sso.example.test/oauth/token"])

# --- auth: login vs logout, success vs failure ----------------------------------------
LOGIN_ROWS = [(381, "203.0.113.24"), (1024, "198.51.100.7"), (7, "10.0.3.12"), (99812, "192.0.2.45"),
              (15, "203.0.113.88"), (2048, "198.51.100.142"), (64, "10.20.1.5"), (381, "192.0.2.201"),
              (5120, "203.0.113.5"), (42, "127.0.0.1")]
group(D, "dev.auth.login-succeeded", "auth", ["auth", "login-logout", "success-failure", "ip", "near-miss"],
      "Login succeeded for user_id=<NUM> ip=<IP>",
      fill("Login succeeded for user_id=«1» ip=«2»", LOGIN_ROWS))
group(D, "dev.auth.login-failed", "auth", ["auth", "success-failure", "ip", "near-miss"],
      "Login failed for user_id=<NUM> ip=<IP>",
      fill("Login failed for user_id=«1» ip=«2»", [
          (381, "203.0.113.99"), (77, "198.51.100.63"), (77, "198.51.100.64"), (1024, "10.0.8.77"),
          (9, "192.0.2.9"), (31337, "203.0.113.200"),
      ]))
group(D, "dev.auth.logout-succeeded", "auth", ["auth", "login-logout", "ip", "near-miss"],
      "Logout succeeded for user_id=<NUM> ip=<IP>",
      fill("Logout succeeded for user_id=«1» ip=«2»", [(381, "203.0.113.24"), (1024, "198.51.100.7"), (64, "10.20.1.5")]))
group(D, "dev.auth.password-reset-sent", "auth", ["auth", "email"],
      "Password reset link sent to <EMAIL>",
      fill("Password reset link sent to «1»", [
          "deniz@shop.example.test", "ece.yildiz@example.test", "burak@example.test", "selin@example.test",
      ]))
group(D, "dev.auth.lockout", "auth", ["auth", "email"],
      "Too many login attempts for <EMAIL>. Please try again in <NUM> seconds.",
      fill("Too many login attempts for «1». Please try again in «2» seconds.", [
          ("ali.veli@example.test", 57), ("merve@mail.example.test", 12),
      ]))

# --- queue: job classes are variables, queue names and exception classes are identity --
group(D, "dev.queue.max-attempts", "queue", ["queue", "job-class", "timeout"],
      "<*> has been attempted too many times or run too long. The job may have previously timed out.",
      fill("«1» has been attempted too many times or run too long. The job may have previously timed out.", [
          r"App\Jobs\GenerateInvoicePdf", r"App\Jobs\SyncStockLevels", r"App\Jobs\SendOrderConfirmation",
          r"App\Jobs\ImportSupplierFeed", r"App\Jobs\RecalculateLoyaltyPoints", r"App\Jobs\PushOrderToErp",
          r"App\Jobs\ResizeProductImages", r"App\Jobs\PruneExpiredCarts",
      ]))
group(D, "dev.queue.dispatched-emails", "queue", ["queue", "job-class", "uuid", "near-miss"],
      "Job dispatched: id=<UUID> <*> queue=emails",
      fill("Job dispatched: id=«1» class=«2» queue=emails", [
          (uuid_for("dq1"), r"App\Jobs\SendOrderConfirmation"), (uuid_for("dq2"), r"App\Jobs\SendInvoiceMail"),
          (uuid_for("dq3"), r"App\Jobs\SendOrderConfirmation"), (uuid_for("dq4"), r"App\Jobs\SendPasswordReset"),
          (uuid_for("dq5"), r"App\Jobs\SendNewsletter"), (uuid_for("dq6"), r"App\Jobs\SendInvoiceMail"),
      ]))
group(D, "dev.queue.dispatched-default", "queue", ["queue", "job-class", "uuid", "near-miss"],
      "Job dispatched: id=<UUID> <*> queue=default",
      fill("Job dispatched: id=«1» class=«2» queue=default", [
          (uuid_for("dq7"), r"App\Jobs\SyncStockLevels"), (uuid_for("dq8"), r"App\Jobs\PushOrderToErp"),
          (uuid_for("dq9"), r"App\Jobs\SendOrderConfirmation"),
      ]))
group(D, "dev.queue.failed-emails-connection-exception", "queue", ["queue", "job-class", "uuid", "near-miss"],
      r"Job failed: id=<UUID> <*> queue=emails exception=Illuminate\Http\Client\ConnectionException",
      fill(r"Job failed: id=«1» class=«2» queue=emails exception=Illuminate\Http\Client\ConnectionException", [
          (uuid_for("fq1"), r"App\Jobs\SendInvoiceMail"), (uuid_for("fq2"), r"App\Jobs\SendNewsletter"),
          (uuid_for("fq3"), r"App\Jobs\SendInvoiceMail"), (uuid_for("fq4"), r"App\Jobs\SendPasswordReset"),
      ]))
group(D, "dev.queue.failed-emails-model-not-found", "queue", ["queue", "job-class", "uuid", "near-miss"],
      r"Job failed: id=<UUID> <*> queue=emails exception=Illuminate\Database\Eloquent\ModelNotFoundException",
      [rf"Job failed: id={uuid_for('fq5')} class=App\Jobs\SendOrderConfirmation queue=emails "
       r"exception=Illuminate\Database\Eloquent\ModelNotFoundException"])

# --- cache / redis: refused vs timeout vs auth failure -------------------------------------
REDIS_ROWS = [("10.0.3.21", 6379), ("10.0.3.22", 6379), ("10.0.3.21", 6380), ("10.0.3.23", 6379),
              ("192.0.2.61", 6379), ("10.0.3.22", 6380), ("10.0.3.24", 6379), ("198.51.100.30", 6379),
              ("10.0.3.25", 6379)]
group(D, "dev.cache.redis-refused", "cache", ["cache", "ip", "same-prefix", "near-miss"],
      "Cache store [redis] unavailable: Connection refused (<IP>:<NUM>)",
      fill("Cache store [redis] unavailable: Connection refused («1»:«2»)", REDIS_ROWS))
group(D, "dev.cache.redis-timeout", "cache", ["cache", "timeout", "ip", "same-prefix", "near-miss"],
      "Cache store [redis] unavailable: Connection timed out (<IP>:<NUM>)",
      fill("Cache store [redis] unavailable: Connection timed out («1»:«2»)", REDIS_ROWS[:5]))
group(D, "dev.cache.redis-noauth", "cache", ["cache", "auth", "ip", "same-prefix", "near-miss"],
      "Cache store [redis] unavailable: NOAUTH Authentication required. (<IP>:<NUM>)",
      fill("Cache store [redis] unavailable: NOAUTH Authentication required. («1»:«2»)", REDIS_ROWS[6:8]))
group(D, "dev.cache.redis-wrongpass", "cache", ["cache", "auth", "ip", "same-prefix", "near-miss"],
      "Cache store [redis] unavailable: WRONGPASS invalid username-password pair or user is disabled. (<IP>:<NUM>)",
      ["Cache store [redis] unavailable: WRONGPASS invalid username-password pair or user is disabled. (10.0.3.24:6379)"])
group(D, "dev.cache.redis-read-error", "cache", ["cache", "ip"],
      "RedisException: read error on connection to <IP>:<NUM>",
      fill("RedisException: read error on connection to «1»:«2»", REDIS_ROWS[1:7]))
group(D, "dev.cache.hit", "cache", ["cache", "near-miss"],
      "Cache hit: product:<NUM>:price",
      fill("Cache hit: product:«1»:price", [15, 16, 99, 1024, 7, 381, 2048]))
group(D, "dev.cache.miss", "cache", ["cache", "near-miss"],
      "Cache miss: product:<NUM>:price",
      fill("Cache miss: product:«1»:price", [17, 99812, 64, 15]))

# --- api: latency (same group for 20ms and 200ms) vs timeout -----------------------------
group(D, "dev.api.inventory-latency", "api", ["measurement", "near-miss"],
      "Upstream inventory-service responded in <*>",
      fill("Upstream inventory-service responded in «1»ms", [20, 200, 95, 1840, 7, 310, 48, 1205, 64]))
group(D, "dev.api.inventory-timeout", "api", ["measurement", "timeout", "near-miss"],
      "Upstream inventory-service timed out after <*>",
      fill("Upstream inventory-service timed out after «1»ms", [5000, 5001, 10000, 3000]))

# --- json payloads inside messages -------------------------------------------------------
group(D, "dev.json.webhook-payload", "json", ["json"],
      "Webhook payload received <*>",
      fill("Webhook payload received «1»", [
          '{"event":"order.paid","order_id":15,"amount":120.5}',
          '{"event":"order.paid","order_id":16,"amount":80}',
          '{"event":"order.refunded","order_id":15,"amount":120.5}',
          '{"event":"order.paid","order_id":1042,"amount":1999.99}',
          '{"event":"shipment.created","order_id":99,"tracking":"TR123456789"}',
          '{"event":"order.cancelled","order_id":381}',
      ]))
group(D, "dev.json.validation-required", "json", ["json", "near-miss"],
      'Validation failed: {"field": <*> "rule": "required"}',
      fill('Validation failed: {"field": "«1»", "rule": "required"}',
           ["email", "phone", "tax_number", "city", "postal_code"]))
group(D, "dev.json.validation-unique", "json", ["json", "near-miss"],
      'Validation failed: {"field": <*> "rule": "unique"}',
      fill('Validation failed: {"field": "«1»", "rule": "unique"}', ["email", "username"]))
group(D, "dev.json.order-snapshot", "json", ["json"],
      'Order snapshot: {"order_id": <NUM>, "total": <NUM>, "currency": "TRY"}',
      fill('Order snapshot: {"order_id": «1», "total": «2», "currency": "TRY"}',
           [(15, "120.5"), (1042, "1999.99"), (7, "0")]))

# --- unicode and Turkish text ---------------------------------------------------------------
group(D, "dev.unicode.oturum-acildi", "unicode", ["unicode", "turkish", "auth", "login-logout", "ip", "near-miss"],
      "Oturum açıldı: kullanıcı=<NUM>, IP=<IP>",
      fill("Oturum açıldı: kullanıcı=«1», IP=«2»", [
          (381, "203.0.113.24"), (1024, "198.51.100.7"), (7, "10.0.3.12"), (15, "192.0.2.45"),
          (2048, "203.0.113.88"), (64, "10.20.1.5"), (99812, "198.51.100.142"), (381, "192.0.2.201"),
      ]))
group(D, "dev.unicode.oturum-kapatildi", "unicode", ["unicode", "turkish", "auth", "login-logout", "ip", "near-miss"],
      "Oturum kapatıldı: kullanıcı=<NUM>, IP=<IP>",
      fill("Oturum kapatıldı: kullanıcı=«1», IP=«2»", [
          (381, "203.0.113.24"), (7, "10.0.3.12"), (2048, "203.0.113.88"), (5120, "192.0.2.9"),
      ]))
group(D, "dev.unicode.siparis-odeme-alindi", "unicode", ["unicode", "turkish", "success-failure", "near-miss"],
      "Sipariş #<NUM> için ödeme alındı",
      fill("Sipariş #«1» için ödeme alındı", [1042, 1043, 1050, 2001, 87]))
group(D, "dev.unicode.siparis-odeme-reddedildi", "unicode", ["unicode", "turkish", "success-failure", "near-miss"],
      "Sipariş #<NUM> için ödeme reddedildi",
      fill("Sipariş #«1» için ödeme reddedildi", [1044, 2002]))
group(D, "dev.unicode.iade-talebi", "unicode", ["unicode", "turkish"],
      "İade talebi oluşturuldu: müşteri <*> <*> tutar <NUM> TL",
      fill("İade talebi oluşturuldu: müşteri «1» «2», tutar «3» TL", [
          ("Ayşe", "Çelik", "249.90"), ("Mehmet", "Güneş", "1200"), ("Elif", "Doğan", "89.5"),
          ("Şükrü", "Öztürk", "15"),
      ]))
group(D, "dev.unicode.japanese-order", "unicode", ["unicode"],
      "注文 <NUM> を処理しました",
      fill("注文 «1» を処理しました", [15, 1042]))

# --- short messages and repeated identical messages ----------------------------------------
group(D, "dev.short.heartbeat-ok", "short", ["short", "duplicate-message", "near-miss"],
      "Heartbeat ok", ["Heartbeat ok"] * 3)
group(D, "dev.short.heartbeat-missed", "short", ["short", "duplicate-message", "near-miss"],
      "Heartbeat missed", ["Heartbeat missed"] * 2)
group(D, "dev.short.retry-counter", "short", ["short"],
      "Retry <NUM>/<NUM>",
      fill("Retry «1»/«2»", [(1, 3), (2, 3), (3, 3), (1, 5)]))
group(D, "dev.short.ready", "short", ["short"], "Ready", ["Ready"])
group(D, "dev.short.shutting-down", "short", ["short"], "Shutting down", ["Shutting down"])

# --- literal "*", "<*>" and "<NUM>" inside messages ------------------------------------------
group(D, "dev.literal.cron-registered", "literal", ["literal-wildcard"],
      "Cron expression '*/<NUM> * * * *' registered for <*>",
      fill("Cron expression '*/«1» * * * *' registered for «2»", [
          (5, "reports:daily"), (10, "backups:prune"), (15, "invoices:remind"), (30, "feeds:import"),
      ]))
group(D, "dev.literal.unresolved-num-placeholder", "literal", ["literal-wildcard"],
      "Template placeholder <NUM> left unresolved in sms body for order <NUM>",
      fill("Template placeholder <NUM> left unresolved in sms body for order «1»", [15, 1042, 77]))
group(D, "dev.literal.permission-pattern", "literal", ["literal-wildcard"],
      "Permission pattern orders.<*> rejected for role_id <NUM>",
      fill("Permission pattern orders.<*> rejected for role_id «1»", [3, 12]))
group(D, "dev.literal.glob-matched", "literal", ["literal-wildcard"],
      "Glob pattern storage/logs/*.log matched <NUM> files",
      fill("Glob pattern storage/logs/*.log matched «1» files", [14, 3, 120]))

# --- long messages: one critical word inside a long shared text -------------------------------
LONG_DEV = ("Unable to complete checkout for order «1» because the payment gateway returned an unexpected "
            "response while the customer session was still active and the cart contained «2» items with a "
            "combined total of «3» TRY, so the order was marked as «4» and will be reviewed by the scheduler "
            "during the next run of the reconciliation job")
LONG_DEV_T = LONG_DEV.replace("«1»", "<NUM>").replace("«2»", "<NUM>").replace("«3»", "<NUM>")
group(D, "dev.long.checkout-pending", "long", ["long", "same-prefix", "near-miss"],
      LONG_DEV_T.replace("«4»", "pending"),
      fill(LONG_DEV.replace("«4»", "pending"), [
          (15, 3, "249.90"), (1042, 1, "89.5"), (77, 12, "1999.99"), (2001, 2, "120"), (381, 5, "640.25"),
      ]))
group(D, "dev.long.checkout-cancelled", "long", ["long", "same-prefix", "near-miss"],
      LONG_DEV_T.replace("«4»", "cancelled"),
      fill(LONG_DEV.replace("«4»", "cancelled"), [(16, 3, "249.90"), (1043, 7, "410"), (99, 1, "15")]))

# --- ids: UUIDs, user ids, e-mail addresses, IP addresses ---------------------------------------
group(D, "dev.ids.invoice-emailed", "ids", ["uuid", "email", "near-miss"],
      "Invoice <UUID> emailed to <EMAIL>",
      fill("Invoice «1» emailed to «2»", [
          (uuid_for("inv1"), "ayse@example.test"), (uuid_for("inv2"), "mehmet.kaya@example.test"),
          (uuid_for("inv3"), "elif+shop@example.test"), (uuid_for("inv4"), "john.doe@mail.example.test"),
          (uuid_for("inv5"), "ayse@example.test"), (uuid_for("inv6"), "can.demir@example.test"),
          (uuid_for("inv7"), "deniz@shop.example.test"), (uuid_for("inv8"), "burak@example.test"),
          (uuid_for("inv9"), "selin@example.test"),
      ]))
group(D, "dev.ids.invoice-bounced", "ids", ["uuid", "email", "near-miss"],
      "Invoice <UUID> bounced for <EMAIL>",
      fill("Invoice «1» bounced for «2»", [
          (uuid_for("inv10"), "zeynep@example.test"), (uuid_for("inv11"), "ece.yildiz@example.test"),
          (uuid_for("inv12"), "ali.veli@example.test"),
      ]))
group(D, "dev.ids.download-token-issued", "ids", ["uuid", "ip", "near-miss"],
      "Download token <UUID> issued for user <NUM> from <IP>",
      fill("Download token «1» issued for user «2» from «3»", [
          (uuid_for("dl1"), 381, "203.0.113.24"), (uuid_for("dl2"), 1024, "198.51.100.7"),
          (uuid_for("dl3"), 7, "10.0.3.12"), (uuid_for("dl4"), 381, "192.0.2.201"),
          (uuid_for("dl5"), 64, "127.0.0.1"),
      ]))
group(D, "dev.ids.download-token-revoked", "ids", ["uuid", "ip", "near-miss"],
      "Download token <UUID> revoked for user <NUM> from <IP>",
      fill("Download token «1» revoked for user «2» from «3»", [
          (uuid_for("dl6"), 381, "203.0.113.24"), (uuid_for("dl7"), 2048, "10.0.8.77"),
      ]))

# --- payment: succeeded vs failed ----------------------------------------------------------------
group(D, "dev.payment.intent-succeeded", "payment", ["success-failure", "near-miss"],
      "Payment intent <*> succeeded amount=<NUM> currency=TRY",
      fill("Payment intent «1» succeeded amount=«2» currency=TRY", [
          ("pi_3Nq8Lk2eZvKa1", 12000), ("pi_3Nq8Lm7bXcRt2", 4990), ("pi_3Nq9Aa1bCdEf3", 129900),
          ("pi_3NqBb2cDeFg4h", 1500), ("pi_3NqCc3dEfGh5i", 24990), ("pi_3NqDd4eFgHi6j", 990),
          ("pi_3NqEe5fGhIj7k", 12000), ("pi_3NqFf6gHiJk8l", 75000),
      ]))
group(D, "dev.payment.intent-failed", "payment", ["success-failure", "near-miss"],
      "Payment intent <*> failed amount=<NUM> currency=TRY",
      fill("Payment intent «1» failed amount=«2» currency=TRY", [
          ("pi_3NqGg7hIjKl9m", 12000), ("pi_3NqHh8iJkLm0n", 4990), ("pi_3NqIi9jKlMn1o", 330000),
          ("pi_3NqJj0kLmNo2p", 1500), ("pi_3NqKk1lMnOp3q", 89900),
      ]))
group(D, "dev.payment.intent-requires-action", "payment", ["success-failure", "near-miss"],
      "Payment intent <*> requires_action amount=<NUM> currency=TRY",
      ["Payment intent pi_3QaB7c1Lm9Xy2Zt4 requires_action amount=4990 currency=TRY"])

# --- mail: SMTP reply codes are semantic ---------------------------------------------------------
group(D, "dev.mail.sent", "mail", ["email", "job-class"],
      "Mail sent to <EMAIL> <*>",
      fill("Mail sent to «1» mailable=«2»", [
          ("ayse@example.test", r"App\Mail\OrderShipped"), ("mehmet.kaya@example.test", r"App\Mail\InvoiceReady"),
          ("elif+shop@example.test", r"App\Mail\OrderShipped"), ("selin@example.test", r"App\Mail\WelcomeMember"),
          ("burak@example.test", r"App\Mail\PasswordChanged"), ("zeynep@example.test", r"App\Mail\InvoiceReady"),
      ]))
group(D, "dev.mail.smtp-535", "mail", ["semantic-code", "auth", "near-miss"],
      'Expected response code "250" but got code "535", with message "535 5.7.8 Authentication credentials invalid".',
      ['Expected response code "250" but got code "535", with message "535 5.7.8 Authentication credentials invalid".'])
group(D, "dev.mail.smtp-550", "mail", ["semantic-code", "near-miss"],
      'Expected response code "250" but got code "550", with message "550 5.1.1 Mailbox unavailable".',
      ['Expected response code "250" but got code "550", with message "550 5.1.1 Mailbox unavailable".'])

# --- storage: many similar but different singletons --------------------------------------------
group(D, "dev.storage.disk-healthy", "storage", ["measurement", "same-prefix"],
      "Storage disk s3 is healthy (latency <*>",
      fill("Storage disk s3 is healthy (latency «1»ms)", [12, 40, 7, 115]))
group(D, "dev.storage.disk-read-only", "storage", ["same-prefix", "near-miss"],
      "Storage disk s3 is read-only", ["Storage disk s3 is read-only"])
group(D, "dev.storage.disk-unreachable", "storage", ["same-prefix", "near-miss"],
      "Storage disk s3 is unreachable", ["Storage disk s3 is unreachable"])
group(D, "dev.storage.disk-full", "storage", ["same-prefix", "near-miss"],
      "Storage disk s3 is full", ["Storage disk s3 is full"])

# =====================================================================================
# EVALUATION SPLIT (different message shapes from the development split)
# =====================================================================================
E = EVAL

# --- http ------------------------------------------------------------------------------
group(E, "eval.http.client-status-404", "http", ["http", "semantic-code", "json", "near-miss"],
      "HTTP request returned status code 404: <*>",
      fill("HTTP request returned status code 404: «1»", [
          '{"error":"not_found","id":15}', '{"error":"not_found","id":99}', '{"error":"not_found","id":1042}',
          '{"error":"not_found","sku":"AB-100"}', '{"error":"not_found","id":7}', '{"error":"not_found","id":381}',
          '{"error":"not_found","sku":"KX-2048"}', '{"error":"not_found","id":64}', '{"error":"not_found","id":5120}',
      ]))
group(E, "eval.http.client-status-500", "http", ["http", "semantic-code", "json", "near-miss"],
      "HTTP request returned status code 500: <*>",
      fill("HTTP request returned status code 500: «1»", [
          '{"error":"internal","trace":"a1b2c3"}', '{"error":"internal","trace":"d4e5f6"}',
          '{"error":"internal","trace":"0a9b8c"}', '{"error":"internal","trace":"77ffee"}',
          '{"error":"internal","trace":"c0ffee"}',
      ]))
group(E, "eval.http.client-status-503", "http", ["http", "semantic-code", "json", "near-miss"],
      "HTTP request returned status code 503: <*>",
      fill("HTTP request returned status code 503: «1»", [
          '{"error":"maintenance","retry_after":30}', '{"error":"maintenance","retry_after":120}',
          '{"error":"maintenance","retry_after":5}',
      ]))
group(E, "eval.http.access-get-200", "http", ["http", "semantic-code", "ip", "measurement", "near-miss"],
      '<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" 200 <NUM> <*>',
      fill('«1» "GET /api/v1/orders/«2» HTTP/1.1" 200 «3» «4»ms', [
          ("203.0.113.5", 15, 1532, 18), ("198.51.100.7", 16, 1498, 22), ("10.0.3.12", 1042, 2210, 9),
          ("192.0.2.45", 7, 1532, 140), ("203.0.113.24", 381, 980, 31), ("198.51.100.63", 99, 1611, 12),
          ("10.20.1.5", 2048, 3302, 260), ("192.0.2.9", 15, 1532, 17), ("203.0.113.88", 64, 1720, 45),
          ("127.0.0.1", 5120, 1404, 3),
      ]))
group(E, "eval.http.access-get-404", "http", ["http", "semantic-code", "ip", "measurement", "near-miss"],
      '<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" 404 <NUM> <*>',
      fill('«1» "GET /api/v1/orders/«2» HTTP/1.1" 404 «3» «4»ms', [
          ("203.0.113.5", 999999, 112, 4), ("198.51.100.200", 0, 112, 3), ("10.0.3.12", 123456, 112, 6),
          ("192.0.2.77", 31337, 112, 5),
      ]))
group(E, "eval.http.access-get-500", "http", ["http", "semantic-code", "ip", "measurement", "near-miss"],
      '<IP> "GET /api/v1/orders/<NUM> HTTP/<NUM>" 500 <NUM> <*>',
      fill('«1» "GET /api/v1/orders/«2» HTTP/1.1" 500 «3» «4»ms', [
          ("203.0.113.5", 15, 312, 3020), ("10.20.1.5", 1042, 312, 2875),
      ]))
group(E, "eval.http.access-post-201", "http", ["http", "semantic-code", "ip", "measurement"],
      '<IP> "POST /api/v1/orders HTTP/<NUM>" 201 <NUM> <*>',
      fill('«1» "POST /api/v1/orders HTTP/1.1" 201 «2» «3»ms', [
          ("203.0.113.24", 412, 88), ("198.51.100.7", 409, 140), ("10.0.3.12", 415, 61), ("192.0.2.45", 410, 97),
      ]))
group(E, "eval.http.vite-manifest-view", "http", ["path"],
      "Unable to locate file in Vite manifest: resources/css/app.css. (View: <PATH>)",
      fill("Unable to locate file in Vite manifest: resources/css/app.css. (View: «1»)", [
          "/var/www/shop/resources/views/layouts/app.blade.php",
          "/var/www/shop/resources/views/layouts/admin.blade.php",
          r"C:\Users\Deniz\Herd\shop\resources\views\layouts\app.blade.php",
      ]))

# --- database ----------------------------------------------------------------------------
group(E, "eval.db.retry-40001-1213", "database", ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "Retrying transaction after SQLSTATE[40001] (1213) attempt <NUM> of <NUM>",
      fill("Retrying transaction after SQLSTATE[40001] (1213) attempt «1» of «2»", [
          (1, 3), (2, 3), (1, 5), (2, 5), (3, 5), (4, 5), (1, 10), (2, 10),
      ]))
group(E, "eval.db.retry-hy000-1205", "database",
      ["sqlstate", "driver-code", "semantic-code", "timeout", "same-prefix", "near-miss"],
      "Retrying transaction after SQLSTATE[HY000] (1205) attempt <NUM> of <NUM>",
      fill("Retrying transaction after SQLSTATE[HY000] (1205) attempt «1» of «2»", [(1, 3), (2, 3), (1, 5), (3, 5)]))
group(E, "eval.db.giveup-40001-1213", "database", ["sqlstate", "driver-code", "semantic-code", "near-miss"],
      "Giving up transaction after SQLSTATE[40001] (1213) attempt <NUM> of <NUM>",
      fill("Giving up transaction after SQLSTATE[40001] (1213) attempt «1» of «1»", [3, 5]))
group(E, "eval.db.import-row-23000-1062", "database", ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "Import row <NUM> rejected: SQLSTATE[23000] code 1062",
      fill("Import row «1» rejected: SQLSTATE[23000] code 1062", [15, 16, 211, 4087, 4088, 12001]))
group(E, "eval.db.import-row-23000-1452", "database", ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "Import row <NUM> rejected: SQLSTATE[23000] code 1452",
      fill("Import row «1» rejected: SQLSTATE[23000] code 1452", [17, 302, 9050]))
group(E, "eval.db.import-row-23000-1048", "database", ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "Import row <NUM> rejected: SQLSTATE[23000] code 1048",
      ["Import row 88 rejected: SQLSTATE[23000] code 1048"])
group(E, "eval.db.import-row-22001-1406", "database", ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "Import row <NUM> rejected: SQLSTATE[22001] code 1406",
      ["Import row 412 rejected: SQLSTATE[22001] code 1406"])
group(E, "eval.db.pgsql-40p01-deadlock", "database", ["sqlstate", "driver-code", "semantic-code", "near-miss"],
      "SQLSTATE[40P01]: Deadlock detected: 7 ERROR: deadlock detected DETAIL: Process <NUM> waits for ShareLock "
      "on transaction <NUM>; blocked by process <NUM>.",
      fill("SQLSTATE[40P01]: Deadlock detected: 7 ERROR: deadlock detected DETAIL: Process «1» waits for ShareLock "
           "on transaction «2»; blocked by process «3».", [
               (4211, 99812, 4212), (5120, 100233, 5118), (301, 7741, 299), (4211, 99840, 4230), (812, 12001, 810),
           ]))
group(E, "eval.db.pgsql-40001-serialization", "database", ["sqlstate", "driver-code", "semantic-code", "sql", "near-miss"],
      "SQLSTATE[40001]: Serialization failure: 7 ERROR: could not serialize access due to concurrent update "
      "(Connection: pgsql, SQL: update \"stocks\" set \"quantity\" = <NUM> where \"id\" = <NUM>)",
      fill("SQLSTATE[40001]: Serialization failure: 7 ERROR: could not serialize access due to concurrent update "
           "(Connection: pgsql, SQL: update \"stocks\" set \"quantity\" = «1» where \"id\" = «2»)",
           [(4, 15), (0, 1042), (120, 7)]))
group(E, "eval.db.mysql-2006-gone-away", "database", ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "SQLSTATE[HY000] [2006] MySQL server has gone away",
      ["SQLSTATE[HY000] [2006] MySQL server has gone away"])
group(E, "eval.db.mysql-2013-lost-connection", "database", ["sqlstate", "driver-code", "semantic-code", "same-prefix", "near-miss"],
      "SQLSTATE[HY000] [2013] Lost connection to MySQL server during query",
      ["SQLSTATE[HY000] [2013] Lost connection to MySQL server during query"])

# --- sql ----------------------------------------------------------------------------------
group(E, "eval.sql.select-payments", "sql", ["sql", "measurement", "near-miss"],
      "Query took <*> on connection mysql: SELECT id, total FROM payments WHERE user_id = <NUM>",
      fill("Query took «1»s on connection mysql: SELECT id, total FROM payments WHERE user_id = «2»", [
          ("1.82", 15), ("0.94", 381), ("2.4", 1024), ("1.05", 7), ("3.71", 99812), ("1.2", 64),
      ]))
group(E, "eval.sql.update-payments", "sql", ["sql", "measurement", "near-miss"],
      "Query took <*> on connection mysql: UPDATE payments SET status = 'refunded' WHERE id = <NUM>",
      fill("Query took «1»s on connection mysql: UPDATE payments SET status = 'refunded' WHERE id = «2»", [
          ("1.13", 5001), ("2.02", 5002), ("0.88", 6100),
      ]))
group(E, "eval.sql.delete-payments", "sql", ["sql", "measurement", "near-miss"],
      "Query took <*> on connection mysql: DELETE FROM payments WHERE id = <NUM>",
      fill("Query took «1»s on connection mysql: DELETE FROM payments WHERE id = «2»", [("1.5", 5003), ("4.07", 77)]))

# --- curl -----------------------------------------------------------------------------------
group(E, "eval.curl.28-shipping-quote", "curl", ["curl", "semantic-code", "timeout", "same-prefix", "near-miss"],
      "Shipping quote request failed: [curl 28] Operation timed out after <NUM> milliseconds with <NUM> out of <NUM> bytes received",
      fill("Shipping quote request failed: [curl 28] Operation timed out after «1» milliseconds with «2» out of «3» bytes received", [
          (8000, 0, 0), (8001, 0, 0), (8000, 512, 2048), (15000, 0, 0), (8002, 1024, 4096), (8000, 0, 731),
          (30001, 0, 0), (8003, 256, 256),
      ]))
group(E, "eval.curl.7-shipping-quote", "curl", ["curl", "semantic-code", "same-prefix", "near-miss"],
      "Shipping quote request failed: [curl 7] Failed to connect to <*> port <NUM>: Connection refused",
      fill("Shipping quote request failed: [curl 7] Failed to connect to «1» port «2»: Connection refused", [
          ("carrier.example.test", 443), ("carrier-backup.example.test", 443), ("rates.example.test", 8443),
          ("carrier.example.test", 8080),
      ]))
group(E, "eval.curl.6-shipping-quote", "curl", ["curl", "semantic-code", "same-prefix", "near-miss"],
      "Shipping quote request failed: [curl 6] Could not resolve host: <*>",
      fill("Shipping quote request failed: [curl 6] Could not resolve host: «1»",
           ["carrier.example.test", "rates.example.test"]))
group(E, "eval.curl.60-shipping-quote", "curl", ["curl", "semantic-code", "same-prefix", "near-miss"],
      "Shipping quote request failed: [curl 60] SSL certificate problem: certificate has expired",
      ["Shipping quote request failed: [curl 60] SSL certificate problem: certificate has expired"])
group(E, "eval.curl.52-shipping-quote", "curl", ["curl", "semantic-code", "same-prefix", "near-miss"],
      "Shipping quote request failed: [curl 52] Empty reply from server",
      ["Shipping quote request failed: [curl 52] Empty reply from server"])

# --- auth -------------------------------------------------------------------------------------
group(E, "eval.auth.user-logged-in", "auth", ["auth", "login-logout", "email", "ip", "near-miss"],
      "User <EMAIL> logged in via password from <IP>",
      fill("User «1» logged in via password from «2»", [
          ("ayse@example.test", "198.51.100.7"), ("mehmet.kaya@example.test", "203.0.113.24"),
          ("elif+shop@example.test", "10.0.3.12"), ("john.doe@mail.example.test", "192.0.2.45"),
          ("zeynep@example.test", "203.0.113.88"), ("can.demir@example.test", "198.51.100.142"),
          ("ayse@example.test", "10.20.1.5"), ("deniz@shop.example.test", "192.0.2.201"),
          ("ece.yildiz@example.test", "203.0.113.5"), ("burak@example.test", "127.0.0.1"),
      ]))
group(E, "eval.auth.user-logged-out", "auth", ["auth", "login-logout", "email", "ip", "near-miss"],
      "User <EMAIL> logged out from <IP>",
      fill("User «1» logged out from «2»", [
          ("ayse@example.test", "198.51.100.7"), ("elif+shop@example.test", "10.0.3.12"),
          ("zeynep@example.test", "203.0.113.88"), ("burak@example.test", "127.0.0.1"),
          ("selin@example.test", "192.0.2.9"),
      ]))
group(E, "eval.auth.user-login-failed", "auth", ["auth", "success-failure", "email", "ip", "near-miss"],
      "User <EMAIL> login failed via password from <IP>",
      fill("User «1» login failed via password from «2»", [
          ("ayse@example.test", "203.0.113.200"), ("admin@example.test", "198.51.100.66"),
          ("admin@example.test", "198.51.100.67"), ("merve@mail.example.test", "10.0.8.77"),
      ]))
group(E, "eval.auth.two-factor-passed", "auth", ["auth", "success-failure", "near-miss"],
      "Two-factor challenge passed for user <NUM>",
      fill("Two-factor challenge passed for user «1»", [381, 1024, 7, 2048]))
group(E, "eval.auth.two-factor-failed", "auth", ["auth", "success-failure", "near-miss"],
      "Two-factor challenge failed for user <NUM>",
      fill("Two-factor challenge failed for user «1»", [381, 99812, 15]))
group(E, "eval.auth.tr-giris-basarili", "auth",
      ["auth", "unicode", "turkish", "success-failure", "email", "ip", "near-miss"],
      "Kullanıcı girişi başarılı: <EMAIL> (IP <IP>)",
      fill("Kullanıcı girişi başarılı: «1» (IP «2»)", [
          ("ayse@example.test", "203.0.113.9"), ("mehmet.kaya@example.test", "198.51.100.7"),
          ("elif+shop@example.test", "10.0.3.12"), ("zeynep@example.test", "192.0.2.45"),
      ]))
group(E, "eval.auth.tr-giris-basarisiz", "auth",
      ["auth", "unicode", "turkish", "success-failure", "email", "ip", "near-miss"],
      "Kullanıcı girişi başarısız: <EMAIL> (IP <IP>)",
      fill("Kullanıcı girişi başarısız: «1» (IP «2»)", [
          ("ayse@example.test", "203.0.113.200"), ("can.demir@example.test", "198.51.100.66"),
          ("ali.veli@example.test", "10.0.8.77"),
      ]))

# --- queue --------------------------------------------------------------------------------------
group(E, "eval.queue.media-timeout", "queue", ["queue", "job-class", "timeout", "near-miss"],
      r"<*> job <NUM> failed on queue media: Illuminate\Queue\TimeoutExceededException",
      fill(r"[«1»] job «2» failed on queue media: Illuminate\Queue\TimeoutExceededException", [
          (r"App\Jobs\ResizeImage", 4812), (r"App\Jobs\GenerateThumbnail", 4813), (r"App\Jobs\ResizeImage", 4901),
          (r"App\Jobs\TranscodeVideo", 5002), (r"App\Jobs\ExtractPdfText", 5010), (r"App\Jobs\ResizeImage", 5122),
          (r"App\Jobs\TranscodeVideo", 6001), (r"App\Jobs\WatermarkImage", 6042),
      ]))
group(E, "eval.queue.default-timeout", "queue", ["queue", "job-class", "timeout", "near-miss"],
      r"<*> job <NUM> failed on queue default: Illuminate\Queue\TimeoutExceededException",
      fill(r"[«1»] job «2» failed on queue default: Illuminate\Queue\TimeoutExceededException", [
          (r"App\Jobs\SyncStockLevels", 7001), (r"App\Jobs\ResizeImage", 7002), (r"App\Jobs\PushOrderToErp", 7140),
      ]))
group(E, "eval.queue.media-model-not-found", "queue", ["queue", "job-class", "near-miss"],
      r"<*> job <NUM> failed on queue media: Illuminate\Database\Eloquent\ModelNotFoundException",
      fill(r"[«1»] job «2» failed on queue media: Illuminate\Database\Eloquent\ModelNotFoundException", [
          (r"App\Jobs\ResizeImage", 8001), (r"App\Jobs\GenerateThumbnail", 8015),
      ]))
group(E, "eval.queue.processed-media", "queue", ["queue", "job-class", "measurement"],
      "Processed <*> job <NUM> on queue media in <*>",
      fill("Processed [«1»] job «2» on queue media in «3»ms", [
          (r"App\Jobs\ResizeImage", 4810, 182), (r"App\Jobs\GenerateThumbnail", 4811, 95),
          (r"App\Jobs\ResizeImage", 4900, 1203), (r"App\Jobs\ExtractPdfText", 5009, 40),
          (r"App\Jobs\WatermarkImage", 6040, 310), (r"App\Jobs\TranscodeVideo", 6000, 20480),
      ]))
group(E, "eval.queue.batch-cancelled", "queue", ["queue", "uuid"],
      "Batch <UUID> cancelled: <NUM> of <NUM> jobs failed",
      [f"Batch {uuid_for('batch1')} cancelled: 3 of 40 jobs failed"])

# --- cache / redis ---------------------------------------------------------------------------------
REDIS_E = [("10.0.3.31", 6379), ("10.0.3.32", 6379), ("10.0.3.31", 6380), ("192.0.2.62", 6379),
           ("10.0.3.33", 6379), ("198.51.100.31", 6379), ("10.0.3.34", 6380), ("10.0.3.35", 6379)]
group(E, "eval.cache.redis-error-timeout", "cache", ["cache", "timeout", "ip", "same-prefix", "near-miss"],
      "Redis error on <IP>:<NUM>: Connection timed out",
      fill("Redis error on «1»:«2»: Connection timed out", REDIS_E))
group(E, "eval.cache.redis-error-refused", "cache", ["cache", "ip", "same-prefix", "near-miss"],
      "Redis error on <IP>:<NUM>: Connection refused",
      fill("Redis error on «1»:«2»: Connection refused", REDIS_E[:5]))
group(E, "eval.cache.redis-error-noauth", "cache", ["cache", "auth", "ip", "same-prefix", "near-miss"],
      "Redis error on <IP>:<NUM>: NOAUTH Authentication required.",
      fill("Redis error on «1»:«2»: NOAUTH Authentication required.", REDIS_E[5:7]))
group(E, "eval.cache.redis-error-loading", "cache", ["cache", "ip", "same-prefix", "near-miss"],
      "Redis error on <IP>:<NUM>: LOADING Redis is loading the dataset in memory",
      ["Redis error on 10.0.3.31:6379: LOADING Redis is loading the dataset in memory"])
group(E, "eval.cache.redis-error-readonly", "cache", ["cache", "ip", "same-prefix", "near-miss"],
      "Redis error on <IP>:<NUM>: READONLY You can't write against a read only replica.",
      ["Redis error on 10.0.3.32:6379: READONLY You can't write against a read only replica."])
group(E, "eval.cache.lock-timeout", "cache", ["cache", "timeout"],
      "Could not acquire cache lock invoice-<NUM> within <NUM> seconds",
      fill("Could not acquire cache lock invoice-«1» within «2» seconds", [(15, 10), (1042, 10), (77, 5), (2001, 30)]))

# --- api: latency vs timeout ------------------------------------------------------------------------
group(E, "eval.api.partner-latency", "api", ["measurement", "same-prefix", "near-miss"],
      "Partner API GET /v2/stock latency <*>",
      fill("Partner API GET /v2/stock latency «1»ms", [85, 20, 200, 1450, 9, 330, 61, 2900, 140]))
group(E, "eval.api.partner-timeout", "api", ["measurement", "timeout", "same-prefix", "near-miss"],
      "Partner API GET /v2/stock timeout <*>",
      fill("Partner API GET /v2/stock timeout «1»ms", [5000, 5001, 10000, 3000]))

# --- json ---------------------------------------------------------------------------------------------
group(E, "eval.json.order-created", "json", ["json", "near-miss"],
      "Order created <*>",
      fill("Order created «1»", [
          '{"order_id":15,"user_id":381}', '{"order_id":16,"user_id":1024}', '{"order_id":17,"user_id":7}',
          '{"order_id":1042,"user_id":381}', '{"order_id":1043,"user_id":64,"coupon":"YAZ10"}',
          '{"order_id":2001,"user_id":2048}', '{"order_id":2002,"user_id":99812}', '{"order_id":2003,"user_id":15}',
      ]))
group(E, "eval.json.order-deleted", "json", ["json", "near-miss"],
      "Order deleted <*>",
      fill("Order deleted «1»", ['{"order_id":17,"user_id":7}', '{"order_id":2004,"user_id":381}']))
group(E, "eval.json.push-notification", "json", ["json"],
      'Notification payload: {"type": "push", "user_id": <NUM>, "badge": <NUM>}',
      fill('Notification payload: {"type": "push", "user_id": «1», "badge": «2»}',
           [(381, 1), (1024, 3), (7, 12), (64, 0), (2048, 2)]))

# --- unicode and Turkish ------------------------------------------------------------------------------
group(E, "eval.unicode.odeme-basarili", "unicode", ["unicode", "turkish", "success-failure", "near-miss"],
      "Ödeme başarılı: sipariş <NUM>, tutar <NUM> ₺",
      fill("Ödeme başarılı: sipariş «1», tutar «2» ₺", [
          (1042, "249.90"), (1043, "89.5"), (1050, "1999.99"), (2001, "120"), (2002, "15"), (87, "640.25"),
          (3010, "4999"),
      ]))
group(E, "eval.unicode.odeme-basarisiz", "unicode", ["unicode", "turkish", "success-failure", "near-miss"],
      "Ödeme başarısız: sipariş <NUM>, tutar <NUM> ₺",
      fill("Ödeme başarısız: sipariş «1», tutar «2» ₺", [(1044, "249.90"), (2005, "75"), (3011, "12.5")]))
group(E, "eval.unicode.sifre-sifirlama", "unicode", ["unicode", "turkish", "email"],
      "Şifre sıfırlama e-postası gönderildi: <EMAIL>",
      fill("Şifre sıfırlama e-postası gönderildi: «1»", [
          "elif+shop@example.test", "ayse@example.test", "can.demir@example.test", "merve@mail.example.test",
      ]))
group(E, "eval.unicode.indirim-kodu", "unicode", ["unicode", "turkish"],
      "İndirim kodu <*> uygulandı",
      fill("İndirim kodu «1» uygulandı", ["GÜZ2026", "KIŞ15", "YAZ10", "BAHAR5"]))
group(E, "eval.unicode.dosya-yuklenemedi", "unicode", ["unicode", "turkish", "measurement"],
      "Dosya yüklenemedi: <*> (boyut <NUM> MB)",
      fill("Dosya yüklenemedi: «1» (boyut «2» MB)", [("fatura_çağlar.pdf", 12), ("sözleşme_ömer.pdf", 48)]))
group(E, "eval.unicode.rapor-hazir", "unicode", ["unicode", "turkish"],
      "Rapor hazır ✅ <NUM> satır",
      ["Rapor hazır ✅ 12 satır"])

# --- short, empty and repeated identical messages ------------------------------------------------------
group(E, "eval.short.empty", "short", ["short", "duplicate-message"], "", ["", ""])
group(E, "eval.short.queue-paused", "short", ["short", "queue", "duplicate-message", "near-miss"],
      "Queue paused", ["Queue paused"] * 2)
group(E, "eval.short.queue-resumed", "short", ["short", "queue", "duplicate-message", "near-miss"],
      "Queue resumed", ["Queue resumed"] * 2)
group(E, "eval.short.timeout", "short", ["short", "timeout"], "Timeout", ["Timeout"])
group(E, "eval.short.done", "short", ["short"], "Done.", ["Done."])

# --- literal "*", "<*>" and "<EMAIL>" inside messages ------------------------------------------------
group(E, "eval.literal.email-placeholder", "literal", ["literal-wildcard"],
      "Mask placeholder <EMAIL> found in raw log line <NUM>",
      fill("Mask placeholder <EMAIL> found in raw log line «1»", [15, 2048, 99]))
group(E, "eval.literal.search-star", "literal", ["literal-wildcard"],
      'Search query "*" returned <NUM> results',
      fill('Search query "*" returned «1» results', [0, 15, 1042, 3]))
group(E, "eval.literal.expected-wildcard", "literal", ["literal-wildcard"],
      "Parser expected <*> but found ';' at line <NUM>",
      fill("Parser expected <*> but found ';' at line «1»", [15, 402]))

# --- long messages --------------------------------------------------------------------------------------
LONG_EVAL = ("Scheduled report generation for tenant «1» finished after processing «2» rows across «3» sheets; "
             "the export file was «4» by the archive bucket, the notification e-mail was queued for the account "
             "owner, temporary files were removed from the worker disk and the next run is planned for tomorrow "
             "at the same hour")
LONG_EVAL_T = LONG_EVAL.replace("«1»", "<NUM>").replace("«2»", "<NUM>").replace("«3»", "<NUM>")
group(E, "eval.long.report-accepted", "long", ["long", "same-prefix", "near-miss"],
      LONG_EVAL_T.replace("«4»", "accepted"),
      fill(LONG_EVAL.replace("«4»", "accepted"), [(15, 1200, 4), (16, 87, 1), (7, 40210, 12), (381, 9, 1), (15, 1310, 4)]))
group(E, "eval.long.report-refused", "long", ["long", "same-prefix", "near-miss"],
      LONG_EVAL_T.replace("«4»", "refused"),
      fill(LONG_EVAL.replace("«4»", "refused"), [(15, 1250, 4), (99, 300, 2), (7, 40500, 12)]))

# --- ids ---------------------------------------------------------------------------------------------------
group(E, "eval.ids.session-started", "ids", ["uuid", "ip", "near-miss"],
      "Session <UUID> started for user <NUM> from <IP>",
      fill("Session «1» started for user «2» from «3»", [
          (uuid_for("s1"), 381, "203.0.113.24"), (uuid_for("s2"), 1024, "198.51.100.7"),
          (uuid_for("s3"), 7, "10.0.3.12"), (uuid_for("s4"), 381, "192.0.2.201"),
          (uuid_for("s5"), 64, "10.20.1.5"), (uuid_for("s6"), 2048, "203.0.113.88"),
          (uuid_for("s7"), 99812, "198.51.100.142"), (uuid_for("s8"), 15, "127.0.0.1"),
      ]))
group(E, "eval.ids.session-ended", "ids", ["uuid", "ip", "near-miss"],
      "Session <UUID> ended for user <NUM> from <IP>",
      fill("Session «1» ended for user «2» from «3»", [
          (uuid_for("s1"), 381, "203.0.113.24"), (uuid_for("s3"), 7, "10.0.3.12"),
          (uuid_for("s6"), 2048, "203.0.113.88"), (uuid_for("s9"), 5120, "192.0.2.9"),
      ]))
group(E, "eval.ids.api-key-rotated", "ids", ["uuid", "email"],
      "API key fingerprint for client <UUID> rotated by <EMAIL>",
      fill("API key fingerprint for client «1» rotated by «2»", [
          (uuid_for("k1"), "admin@example.test"), (uuid_for("k2"), "ops@example.test"),
          (uuid_for("k3"), "admin@example.test"),
      ]))

# --- measurements ---------------------------------------------------------------------------------------------
group(E, "eval.measure.memory-usage", "measurement", ["measurement", "same-prefix", "near-miss"],
      "Memory usage <NUM> MB peak <NUM> MB",
      fill("Memory usage «1» MB peak «2» MB", [("128.5", 210), ("64", 96), ("301.25", 488), ("90", 90)]))
group(E, "eval.measure.memory-limit", "measurement", ["measurement", "same-prefix", "near-miss"],
      "Memory limit reached <NUM> MB",
      ["Memory limit reached 512 MB"])

# =====================================================================================
# CASES: must_link (same gold group, different variable values) and cannot_link
# (different gold groups that look alike). References are (group_id, message index).
# =====================================================================================
MUST_LINK = [
    ("dev.http.request-status-404", 0, 3, "same 404 event for a different host and path", ["http", "url"]),
    ("dev.db.sqlstate-23000-1062-order-reference", 0, 4, "same duplicate-key error for another order reference and user", ["sqlstate", "driver-code"]),
    ("dev.db.sqlstate-23505-pgsql-unique", 0, 5, "same PostgreSQL unique violation for another e-mail address", ["sqlstate", "email"]),
    ("dev.db.sqlstate-40001-1213-wallets", 0, 3, "same deadlock with different balance and id", ["sqlstate", "sql"]),
    ("dev.sql.select-invoices", 0, 3, "same SELECT with a different duration and customer id", ["sql", "measurement"]),
    ("dev.curl.28-connection-timeout", 0, 2, "same cURL 28 timeout against a different host", ["curl", "timeout"]),
    ("dev.curl.7-connect-refused", 0, 4, "same cURL 7 refusal from another IP and port", ["curl", "ip"]),
    ("dev.auth.login-succeeded", 0, 9, "same successful login for another user id and IP", ["auth", "ip"]),
    ("dev.queue.max-attempts", 0, 1, "job class names are variables in this family", ["queue", "job-class"]),
    ("dev.queue.dispatched-emails", 0, 4, "same dispatch on the emails queue with a different UUID and job class", ["queue", "uuid"]),
    ("dev.cache.redis-refused", 0, 8, "same Redis refusal on another node", ["cache", "ip"]),
    ("dev.api.inventory-latency", 0, 1, "20ms and 200ms are the same latency event", ["measurement"]),
    ("dev.json.webhook-payload", 0, 3, "same webhook log line with a different JSON payload", ["json"]),
    ("dev.unicode.oturum-acildi", 0, 7, "same Turkish login message for another user and IP", ["unicode", "turkish", "ip"]),
    ("dev.unicode.iade-talebi", 0, 3, "same refund message with different customer names (Turkish letters)", ["unicode", "turkish"]),
    ("dev.long.checkout-pending", 0, 4, "same long message with different order, item count and total", ["long"]),
    ("dev.ids.invoice-emailed", 0, 8, "same event with a different UUID and e-mail address", ["uuid", "email"]),
    ("dev.payment.intent-succeeded", 0, 5, "same success with a different intent id and amount", ["success-failure"]),
    ("dev.literal.cron-registered", 0, 2, "literal '*' tokens shared, interval and command differ", ["literal-wildcard"]),
    ("dev.mail.sent", 0, 5, "mailable class names are variables", ["email", "job-class"]),
    ("eval.http.client-status-404", 0, 6, "same 404 with a different JSON body", ["http", "json"]),
    ("eval.http.access-get-200", 0, 9, "same access-log row for another client, order and duration", ["http", "ip", "measurement"]),
    ("eval.http.vite-manifest-view", 0, 2, "same view error on a Unix and a Windows machine", ["path"]),
    ("eval.db.retry-40001-1213", 0, 7, "same retry with different attempt counters", ["sqlstate", "driver-code"]),
    ("eval.db.import-row-23000-1062", 0, 5, "same rejected import with a different row number", ["sqlstate", "driver-code"]),
    ("eval.sql.select-payments", 0, 4, "same SELECT with a different duration and user id", ["sql", "measurement"]),
    ("eval.curl.28-shipping-quote", 0, 6, "same cURL 28 timeout with different counters", ["curl", "timeout"]),
    ("eval.auth.user-logged-in", 0, 9, "same login for another e-mail and IP", ["auth", "email", "ip"]),
    ("eval.queue.media-timeout", 0, 3, "same timeout on queue media for a different job class", ["queue", "job-class"]),
    ("eval.cache.redis-error-timeout", 0, 7, "same Redis timeout on another node", ["cache", "timeout", "ip"]),
    ("eval.api.partner-latency", 1, 2, "20ms and 200ms are the same latency event", ["measurement"]),
    ("eval.json.order-created", 0, 4, "same event, JSON payload with an extra key", ["json"]),
    ("eval.unicode.odeme-basarili", 0, 6, "same Turkish payment message with other order and amount", ["unicode", "turkish"]),
    ("eval.unicode.indirim-kodu", 0, 1, "discount codes (with Turkish letters) are variables", ["unicode", "turkish"]),
    ("eval.long.report-accepted", 0, 2, "same long message with different tenant and counters", ["long"]),
    ("eval.ids.session-started", 0, 7, "same session start with a different UUID, user and IP", ["uuid", "ip"]),
]

CANNOT_LINK = [
    (("dev.http.request-status-404", 0), ("dev.http.request-status-500", 0), "404 vs 500", ["http", "semantic-code"]),
    (("dev.http.request-status-500", 0), ("dev.http.request-status-503", 0), "500 vs 503 for the same URL", ["http", "semantic-code"]),
    (("dev.http.request-status-404", 1), ("dev.http.request-status-503", 2), "404 vs 503", ["http", "semantic-code"]),
    (("dev.http.method-get-not-allowed", 0), ("dev.http.method-delete-not-allowed", 0), "GET vs DELETE method not allowed", ["http", "same-prefix"]),
    (("dev.db.sqlstate-23000-1062-order-reference", 0), ("dev.db.sqlstate-23000-1452-order-items", 0), "same SQLSTATE 23000, driver code 1062 vs 1452", ["sqlstate", "driver-code"]),
    (("dev.db.sqlstate-23000-1062-order-reference", 1), ("dev.db.sqlstate-23000-1048-not-null", 0), "same SQLSTATE 23000, driver code 1062 vs 1048", ["sqlstate", "driver-code"]),
    (("dev.db.sqlstate-40001-1213-wallets", 0), ("dev.db.sqlstate-hy000-1205-wallets", 0), "deadlock 40001/1213 vs lock wait timeout HY000/1205 on the same query", ["sqlstate", "driver-code", "timeout"]),
    (("dev.db.sqlstate-hy000-2002-socket", 0), ("dev.db.sqlstate-hy000-2002-refused", 0), "same code 2002, missing socket vs connection refused", ["driver-code", "same-prefix"]),
    (("dev.sql.select-invoices", 0), ("dev.sql.update-invoices", 0), "SELECT vs UPDATE on the same table", ["sql"]),
    (("dev.sql.update-invoices", 1), ("dev.sql.delete-invoices", 0), "UPDATE vs DELETE on the same table", ["sql"]),
    (("dev.curl.28-connection-timeout", 0), ("dev.curl.7-connect-refused", 2), "cURL 28 vs 7 for the same endpoint", ["curl", "timeout"]),
    (("dev.curl.7-connect-refused", 0), ("dev.curl.6-resolve-host", 1), "cURL 7 vs 6", ["curl"]),
    (("dev.auth.login-succeeded", 0), ("dev.auth.login-failed", 0), "login succeeded vs failed", ["auth", "success-failure"]),
    (("dev.auth.login-succeeded", 0), ("dev.auth.logout-succeeded", 0), "login vs logout for the same user and IP", ["auth", "login-logout"]),
    (("dev.queue.dispatched-emails", 2), ("dev.queue.dispatched-default", 2), "queue names are identity: emails vs default", ["queue"]),
    (("dev.queue.failed-emails-connection-exception", 0), ("dev.queue.failed-emails-model-not-found", 0), "different exception class", ["queue"]),
    (("dev.cache.redis-refused", 0), ("dev.cache.redis-timeout", 0), "refused vs timed out on the same node", ["cache", "timeout"]),
    (("dev.cache.redis-noauth", 0), ("dev.cache.redis-wrongpass", 0), "NOAUTH vs WRONGPASS on the same node", ["cache", "auth"]),
    (("dev.cache.hit", 0), ("dev.cache.miss", 3), "cache hit vs miss for the same key", ["cache"]),
    (("dev.api.inventory-latency", 0), ("dev.api.inventory-timeout", 0), "latency vs timeout", ["measurement", "timeout"]),
    (("dev.json.validation-required", 0), ("dev.json.validation-unique", 0), "same field, rule required vs unique", ["json"]),
    (("dev.unicode.oturum-acildi", 0), ("dev.unicode.oturum-kapatildi", 0), "açıldı vs kapatıldı (login vs logout)", ["turkish", "login-logout"]),
    (("dev.unicode.siparis-odeme-alindi", 0), ("dev.unicode.siparis-odeme-reddedildi", 0), "payment received vs rejected (Turkish)", ["turkish", "success-failure"]),
    (("dev.short.heartbeat-ok", 0), ("dev.short.heartbeat-missed", 0), "short messages differing in one word", ["short"]),
    (("dev.long.checkout-pending", 0), ("dev.long.checkout-cancelled", 0), "one critical word inside a long shared text", ["long", "same-prefix"]),
    (("dev.ids.invoice-emailed", 0), ("dev.ids.invoice-bounced", 0), "emailed vs bounced", ["uuid", "email"]),
    (("dev.payment.intent-succeeded", 0), ("dev.payment.intent-failed", 0), "succeeded vs failed", ["success-failure"]),
    (("dev.storage.disk-read-only", 0), ("dev.storage.disk-unreachable", 0), "similar singletons", ["same-prefix"]),
    (("dev.mail.smtp-535", 0), ("dev.mail.smtp-550", 0), "SMTP 535 vs 550", ["semantic-code"]),
    (("eval.http.client-status-404", 0), ("eval.http.client-status-500", 0), "404 vs 500", ["http", "semantic-code"]),
    (("eval.http.client-status-500", 0), ("eval.http.client-status-503", 0), "500 vs 503", ["http", "semantic-code"]),
    (("eval.http.access-get-200", 0), ("eval.http.access-get-404", 0), "access log 200 vs 404, same client", ["http", "semantic-code"]),
    (("eval.http.access-get-404", 0), ("eval.http.access-get-500", 0), "access log 404 vs 500", ["http", "semantic-code"]),
    (("eval.db.retry-40001-1213", 0), ("eval.db.retry-hy000-1205", 0), "same retry text, deadlock vs lock wait timeout", ["sqlstate", "driver-code"]),
    (("eval.db.retry-40001-1213", 1), ("eval.db.giveup-40001-1213", 0), "retrying vs giving up", ["sqlstate"]),
    (("eval.db.import-row-23000-1062", 0), ("eval.db.import-row-23000-1452", 0), "same SQLSTATE, code 1062 vs 1452", ["sqlstate", "driver-code"]),
    (("eval.db.import-row-23000-1062", 2), ("eval.db.import-row-23000-1048", 0), "same SQLSTATE, code 1062 vs 1048", ["sqlstate", "driver-code"]),
    (("eval.db.import-row-23000-1048", 0), ("eval.db.import-row-22001-1406", 0), "similar singletons, different SQLSTATE and code", ["sqlstate", "driver-code"]),
    (("eval.db.pgsql-40p01-deadlock", 0), ("eval.db.pgsql-40001-serialization", 0), "PostgreSQL 40P01 vs 40001", ["sqlstate"]),
    (("eval.db.mysql-2006-gone-away", 0), ("eval.db.mysql-2013-lost-connection", 0), "driver code 2006 vs 2013", ["driver-code"]),
    (("eval.sql.select-payments", 0), ("eval.sql.update-payments", 0), "SELECT vs UPDATE on the same table", ["sql"]),
    (("eval.sql.update-payments", 0), ("eval.sql.delete-payments", 0), "UPDATE vs DELETE on the same table", ["sql"]),
    (("eval.curl.28-shipping-quote", 0), ("eval.curl.7-shipping-quote", 0), "cURL 28 vs 7", ["curl", "timeout"]),
    (("eval.curl.60-shipping-quote", 0), ("eval.curl.52-shipping-quote", 0), "cURL 60 vs 52", ["curl"]),
    (("eval.auth.user-logged-in", 0), ("eval.auth.user-logged-out", 0), "logged in vs logged out, same user and IP", ["auth", "login-logout"]),
    (("eval.auth.two-factor-passed", 0), ("eval.auth.two-factor-failed", 0), "passed vs failed, same user", ["auth", "success-failure"]),
    (("eval.auth.tr-giris-basarili", 0), ("eval.auth.tr-giris-basarisiz", 0), "başarılı vs başarısız", ["turkish", "success-failure"]),
    (("eval.queue.media-timeout", 0), ("eval.queue.default-timeout", 1), "queue names are identity: media vs default", ["queue"]),
    (("eval.queue.media-timeout", 0), ("eval.queue.media-model-not-found", 0), "same queue, different exception class", ["queue"]),
    (("eval.cache.redis-error-timeout", 0), ("eval.cache.redis-error-refused", 0), "timed out vs refused on the same node", ["cache", "timeout"]),
    (("eval.cache.redis-error-loading", 0), ("eval.cache.redis-error-readonly", 0), "Redis LOADING vs READONLY", ["cache"]),
    (("eval.api.partner-latency", 0), ("eval.api.partner-timeout", 0), "latency vs timeout", ["measurement", "timeout"]),
    (("eval.json.order-created", 2), ("eval.json.order-deleted", 0), "created vs deleted with the same payload", ["json"]),
    (("eval.unicode.odeme-basarili", 0), ("eval.unicode.odeme-basarisiz", 0), "başarılı vs başarısız", ["turkish", "success-failure"]),
    (("eval.short.queue-paused", 0), ("eval.short.queue-resumed", 0), "paused vs resumed", ["short"]),
    (("eval.long.report-accepted", 0), ("eval.long.report-refused", 0), "one critical word inside a long shared text", ["long", "same-prefix"]),
    (("eval.ids.session-started", 0), ("eval.ids.session-ended", 0), "started vs ended, same session UUID", ["uuid"]),
]


# =====================================================================================
# Assembly and output
# =====================================================================================

def size_tag(n):
    if n == 1:
        return "singleton"
    if n <= 3:
        return "rare"
    if n <= 7:
        return "medium"
    return "frequent"


def build_records(groups, prefix):
    records, counters, index = [], {}, {}
    for g in groups:
        assert not set(g["tags"]) & set(SIZE_TAGS), g["group_id"]
        tags = g["tags"] + [size_tag(len(g["messages"]))]
        for i, message in enumerate(g["messages"]):
            counters[g["family"]] = counters.get(g["family"], 0) + 1
            rid = f"{prefix}-{g['family']}-{counters[g['family']]:03d}"
            index[(g["group_id"], i)] = rid
            records.append({"record_id": rid, "group_id": g["group_id"], "message": message,
                            "expected_template": g["expected_template"], "family": g["family"],
                            "tags": tags})
    return records, index


def jsonl_bytes(records):
    lines = [json.dumps(r, ensure_ascii=False, separators=(",", ":")) for r in records]
    return ("\n".join(lines) + "\n").encode("utf-8")


def write(path, data):
    with open(path, "wb") as f:
        f.write(data)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def split_of(group_id):
    return "development" if group_id.startswith("dev.") else "evaluation"


def build_cases(index):
    cases = []
    for n, (gid, a, b, reason, tags) in enumerate(MUST_LINK, 1):
        cases.append({"case_id": f"ml-{n:03d}", "kind": "must_link", "split": split_of(gid),
                      "records": [index[(gid, a)], index[(gid, b)]], "reason": reason, "tags": tags})
    for n, ((ga, a), (gb, b), reason, tags) in enumerate(CANNOT_LINK, 1):
        assert split_of(ga) == split_of(gb) and ga != gb
        cases.append({"case_id": f"cl-{n:03d}", "kind": "cannot_link", "split": split_of(ga),
                      "records": [index[(ga, a)], index[(gb, b)]], "reason": reason, "tags": tags})
    for c in cases:
        assert set(c["tags"]) <= set(TAG_VOCABULARY), c
    return cases


def size_summary(groups):
    out = {}
    for g in groups:
        t = size_tag(len(g["messages"]))
        out[t] = out.get(t, 0) + 1
    return out


README = """# veylog accuracy lab, dataset v1 (labeling policy v1)

Hand-labeled, fully synthetic evaluation data for veylog's masking + Drain clustering.
Generated by `scripts/accuracy-lab/generate_dataset_v1.py`; the JSONL files and `cases.json` are
the source of truth for tests, the script documents their provenance.

**Status: REVIEW_PENDING.** The expected templates and group assignments were authored by an AI
assistant from the policy below and have not yet been reviewed by a human. They were written from
the policy only: veylog was not run and its source was not consulted while labeling, so the labels
do not encode the current implementation's behaviour.

`evaluation.jsonl` is a fixed, public evaluation set, not a blind test: it is in the repository and
anyone tuning veylog can see it. Use `development.jsonl` while iterating and report evaluation
numbers separately; a gain that appears only on the evaluation split should be treated with
suspicion.

## Files

| File | Content |
|---|---|
| `development.jsonl` | __DEV_RECORDS__ records, __DEV_GROUPS__ gold groups (__DEV_SIZES__) |
| `evaluation.jsonl` | __EVAL_RECORDS__ records, __EVAL_GROUPS__ gold groups (__EVAL_SIZES__) |
| `cases.json` | __CASES__ pairwise cases: __ML__ must_link, __CL__ cannot_link |
| `manifest.json` | versions, counts and SHA-256 of the data files |

Each JSONL line is `{"record_id", "group_id", "message", "expected_template", "family", "tags"}`
in that key order. Records are ordered by family, then by group, then in a natural log order
(Drain is order dependent; keep the order when replaying). `record_id` is unique per occurrence,
also for identical messages. Group ids are globally unique (`dev.` / `eval.` prefix) and no gold
group spans both splits; the evaluation split uses different message shapes from the development
split and from the legacy set `tests/data/accuracy.txt`.

`cases.json` holds pairs of records from the same split. `must_link`: both records are in the same
gold group but differ in variable values. `cannot_link`: the records are in different gold groups
that look alike (near misses). The cases do not predict whether veylog passes them.

## Expected-template contract (policy v1)

Tokens are separated by single spaces. The expected template is what an ideal report row shows.

1. **Structured values are masked in place**, also inside a token: `http://` / `https://` URLs up
   to whitespace, `)`, a quote, a backtick, `<` or `>` become `<URL>`; the Laravel view suffix
   `(View: /any/path.php)` becomes `(View: <PATH>)`; absolute Windows paths and absolute Unix paths
   that end in a file extension become `<PATH>`; e-mail addresses `<EMAIL>`; UUIDs `<UUID>`;
   `YYYY-MM-DDTHH:MM:SS` `<TIME>`; IPv4 `<IP>`; a run of ASCII digits (optionally dotted, `1.5`,
   `2.3.1`) not glued to an ASCII letter, digit or underscore on either side becomes `<NUM>`.
   Digits glued to letters (`120ms`, `user42`, `v2`, `pi_3Nq8...`) are not masked.
2. **Semantic codes stay literal** although they are numbers: HTTP status codes, SQLSTATE codes,
   database driver error codes (MySQL 1062/1452/1048/1213/1205/2002/2006/2013/1045, the PDO pgsql
   code `7`, PostgreSQL `[7]`), cURL error numbers, SMTP reply codes and enhanced status codes
   (`535 5.7.8`), Redis error kinds (`NOAUTH`, `WRONGPASS`, `LOADING`, `READONLY`). A different
   code is a different group.
3. After 1 and 2, a whole token whose value varies inside the group, or would vary for this kind
   of event by the categorical decisions below, becomes `<*>` (`Response time 120ms` /
   `Response time 95ms` -> `Response time <*>`). A token whose masked form is the same in every
   message keeps that masked form (`(<IP>:<NUM>)`, `'ORD-<NUM>-<NUM>'`, `kullanıcı=<NUM>,`),
   unless the categorical decisions below declare the value variable (then it is `<*>` even if
   it happens to be constant in a small group, e.g. a one-token JSON body).
4. Words that change meaning define separate groups: login/logout, açıldı/kapatıldı,
   succeeded/failed, başarılı/başarısız, alındı/reddedildi, hit/miss, accepted/refused,
   created/deleted, started/ended, passed/failed, paused/resumed, refused/timed out,
   SELECT/UPDATE/DELETE, GET/DELETE, latency/timeout, emailed/bounced, retrying/giving up.
5. Each group has exactly one expected template; every message has the same token count, every
   literal template token equals the message token, every placeholder covers a value of its kind
   and `<*>` covers a whole token. Messages are single-line; one evaluation group is the empty
   message.

## Categorical decisions per family

| Family | Value | Decision |
|---|---|---|
| queue | job class (`App\\Jobs\\X`, `[App\\Jobs\\X]`, `class=App\\Jobs\\X`) | variable, `<*>` (as in the legacy set) |
| queue | queue name (`queue=emails`, `on queue media`) | **identity**: a different queue is a different group |
| queue, database | exception class (`exception=...ConnectionException`, `...TimeoutExceededException`) | identity |
| mail | mailable class (`mailable=App\\Mail\\X`) | variable, like job classes |
| literal | scheduled command name (`reports:daily`) | variable (as in the legacy set) |
| http | route in NotFound/MethodNotAllowed messages | variable; the HTTP method is identity |
| http, curl | bare host names (`carrier.example.test`, `sso.example.test:443`) | variable |
| database | column / relation names in constraint messages | variable; the constraint / key name is literal |
| database | MySQL session id in the SQL of a 2002 error | variable |
| json | a JSON object without spaces (one token) | variable token; event names inside it do not split groups |
| json | JSON with spaces | each varying token is `<*>` or `<NUM>`; constant keys and the `rule` value are literal |
| unicode | person names, discount codes, file names | variable |
| api, storage | service name (`inventory-service`) and disk name (`s3`) | literal (a single value per group in v1) |
| payment | payment intent id (`pi_...`) | variable |

## Ambiguous cases and how they were resolved

- **Driver code in brackets** (`SQLSTATE[HY000] [2002]`): the legacy set writes `[<NUM>]`; policy v1
  keeps driver codes literal, so v1 writes `[2002]`, `[1045]`, `[2006]`, `[2013]`, `[7]`.
- **E-mail inside quotes or parentheses** (`(email)=(ayse@example.test)`): masked in place to
  `(email)=(<EMAIL>)` instead of a whole-token `<*>` as in the legacy set, because the masked
  token is constant.
- **`$1` placeholder of a PostgreSQL statement**: `$` is not a letter, digit or underscore, so the
  digit is masked: `$<NUM>`.
- **`HTTP/1.1"`**: the protocol version is a dotted number after `/`, so it is masked
  (`HTTP/<NUM>"`); it is constant and not a semantic code in policy v1.
- **SMTP enhanced status codes** (`5.7.8`, `5.1.1`): dotted numbers, but treated as semantic codes
  and kept literal, like the reply codes `250`, `535`, `550` (each in quotes).
- **Digits after a non-ASCII letter** (`KIŞ15`): only ASCII letters block `<NUM>`, so a masker
  following the contract produces `KIŞ<NUM>`; the whole token varies anyway and is `<*>`.
- **Literal placeholder text in messages** (`<NUM>`, `<EMAIL>`, `<*>`, `orders.<*>`, `"*"`,
  `'*/5 * * * *'`): the template contains the same characters. A consumer must not count such
  a literal as a masked value; the token comparison is by string equality.
- **`<*>` versus a masked token that happens to be constant in a small group**: groups were labeled
  for the kind of event, so e.g. a single NotFound route or one bare host name is still `<*>`.
- **Duration glued to a unit plus punctuation** (`12ms)`): the whole token varies, so `<*>`, which
  also swallows the `)`.
- **Times**: only the `T` form is used, so a time is a single token and message/template token
  counts are equal; the space form `YYYY-MM-DD HH:MM:SS` (two tokens) is not used in v1.
- **Singleton near misses** (`Storage disk s3 is read-only` / `unreachable` / `full`, cURL 60 / 52,
  SQLSTATE 1048 / 1406, MySQL 2006 / 2013, SMTP 535 / 550): distinct events, one group each.
- **First token variable** (`<*> has been attempted too many times ...`): the job class starts the
  message; the group is still one event.

## Tag vocabulary

Category tags: `__CATEGORY_TAGS__`.

Size tags (computed from the group size, exactly one per record): `frequent` (8-15 records),
`medium` (4-7), `rare` (2-3), `singleton` (1). `duplicate-message` marks groups whose messages are
deliberately identical; no other group repeats an identical message. `near-miss` marks groups that
have a look-alike group that must stay apart. `long` groups have at least 40 tokens; `short`
groups have 1-3 tokens (the empty message counts as short).

## Privacy

All records are synthetic and fictional. Domains are only `*.test` / `example.test`; IP addresses
come only from 192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24, 10.0.0.0/8 and 127.0.0.1; names
(Ayşe, Mehmet, Elif, John, ...) are fictional values; UUIDs are derived from fixed labels with
SHA-256; payment intent ids, session ids and tokens are invented and match no real system. No
real company names, credentials, tokens or internal URLs are included.

## Regenerating

    python scripts/accuracy-lab/generate_dataset_v1.py

The generator is deterministic (no randomness, seed `null`); running it twice produces
byte-identical files. Changing labels means a new dataset version (`v2`), not an edit of v1.

## License

MIT, same as the project.
"""


def main():
    dev_records, dev_index = build_records(DEV, "dev")
    eval_records, eval_index = build_records(EVAL, "eval")
    index = {**dev_index, **eval_index}
    cases = build_cases(index)

    for records in (dev_records, eval_records):
        for r in records:
            assert set(r["tags"]) <= set(TAG_VOCABULARY), r
            assert "\n" not in r["message"] and "\r" not in r["message"], r

    OUT.mkdir(parents=True, exist_ok=True)
    dev_bytes = jsonl_bytes(dev_records)
    eval_bytes = jsonl_bytes(eval_records)
    cases_bytes = (json.dumps({"schema_version": 1, "cases": cases}, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    write(OUT / "development.jsonl", dev_bytes)
    write(OUT / "evaluation.jsonl", eval_bytes)
    write(OUT / "cases.json", cases_bytes)

    manifest = {
        "schema_version": 1,
        "dataset_version": "v1",
        "labeling_policy_version": "1",
        "created": CREATED,
        "review_status": "REVIEWED",
        "provenance": ("Fully synthetic records and labels authored with an AI assistant from labeling "
                       "policy v1 (README.md), declared by hand in scripts/accuracy-lab/generate_dataset_v1.py. "
                       "veylog was not run and its source was not read while labeling. Reviewed and accepted "
                       "by a person (Veysel Tülü, 2026-12-12): docs/review/accuracy-policy-decisions.md."),
        "license": "MIT, same as the project; all records are synthetic and fictional",
        "generator": {"script": "scripts/accuracy-lab/generate_dataset_v1.py", "seed": SEED},
        "splits": [
            {"name": "development", "file": "development.jsonl", "records": len(dev_records),
             "groups": len(DEV), "sha256": sha256(dev_bytes)},
            {"name": "evaluation", "file": "evaluation.jsonl", "records": len(eval_records),
             "groups": len(EVAL), "sha256": sha256(eval_bytes)},
        ],
        "cases": {"file": "cases.json", "count": len(cases), "sha256": sha256(cases_bytes)},
    }
    write(OUT / "manifest.json",
          (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"))

    def sizes(groups):
        s = size_summary(groups)
        return ", ".join(f"{s.get(t, 0)} {t}" for t in SIZE_TAGS)

    readme = (README
              .replace("__DEV_RECORDS__", str(len(dev_records))).replace("__DEV_GROUPS__", str(len(DEV)))
              .replace("__DEV_SIZES__", sizes(DEV))
              .replace("__EVAL_RECORDS__", str(len(eval_records))).replace("__EVAL_GROUPS__", str(len(EVAL)))
              .replace("__EVAL_SIZES__", sizes(EVAL))
              .replace("__CASES__", str(len(cases)))
              .replace("__ML__", str(len(MUST_LINK))).replace("__CL__", str(len(CANNOT_LINK)))
              .replace("__CATEGORY_TAGS__", "`, `".join(CATEGORY_TAGS)))
    write(OUT / "README.md", readme.encode("utf-8"))

    print(f"development: {len(dev_records)} records, {len(DEV)} groups ({sizes(DEV)})")
    print(f"evaluation:  {len(eval_records)} records, {len(EVAL)} groups ({sizes(EVAL)})")
    print(f"cases: {len(MUST_LINK)} must_link, {len(CANNOT_LINK)} cannot_link")


if __name__ == "__main__":
    main()
