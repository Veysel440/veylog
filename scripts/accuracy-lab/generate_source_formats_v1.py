#!/usr/bin/env python3
"""Generates the Accuracy Lab source-format fixture (Faz 01.1, H04).

    python3 scripts/accuracy-lab/generate_source_formats_v1.py [output-dir]

Default output: tests/data/accuracy_lab/source-formats-v1. Deterministic: no randomness, no clock.

Each scenario is a raw log (`<scenario>.log`) in a format veylog reads, and, in
`expected.json`, the records a person reads in it: for each record the message as the developer
wrote it (without the log header, the Laravel/Monolog context, `extra`, continuation lines or
the stack trace) and its gold group under labeling policy v1. The expected messages were written
from the formats, not from veylog's output; where the policy does not decide what the message
is, the scenario says so in `open_question` and the case is listed in
docs/review/accuracy-policy-decisions.md.

This fixture is separate from the v1 dataset: v1 holds bare messages and measures clustering;
this one measures how the reading path turns raw lines into messages (parser metrics) and what
that does to clustering, kept apart.
"""

import hashlib
import json
import sys
from pathlib import Path

OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("tests/data/accuracy_lab/source-formats-v1")


def laravel(i, level, text):
    return f"[2026-10-24 10:00:{i:02d}] production.{level}: {text}\n"


def monolog(i, message, context, level="INFO", extra="{}"):
    m = json.dumps(message, ensure_ascii=False)
    return (
        f'{{"message":{m},"context":{context},"level":200,"level_name":"{level}",'
        f'"channel":"production","datetime":"2026-10-24T10:00:{i:02d}.000000+00:00","extra":{extra}}}\n'
    )


def scenarios():
    out = []

    # 1. Laravel text with a trailing context object
    out.append({
        "name": "trailing-context",
        "format": "laravel",
        "what": "Laravel lines whose message is followed by a context JSON object",
        "log": "".join([
            laravel(0, "INFO", 'User 381 logged in {"ip":"203.0.113.24"}'),
            laravel(1, "INFO", 'User 7 logged in {"ip":"198.51.100.7","agent":"Mozilla/5.0"}'),
            laravel(2, "INFO", 'User 15 logged out {"ip":"203.0.113.24"}'),
            laravel(3, "INFO", 'User 22 logged out'),
        ]),
        "records": [
            ("User 381 logged in", "login"),
            ("User 7 logged in", "login"),
            ("User 15 logged out", "logout"),
            ("User 22 logged out", "logout"),
        ],
    })

    # 2. A JSON object inside the message text, with words after it
    out.append({
        "name": "embedded-json",
        "format": "laravel",
        "what": "Laravel lines whose message itself contains a JSON object followed by more words",
        "open_question": "Is JSON in the middle of a message part of the message? Policy v1 does not say; expected here: yes, it is what the developer wrote.",
        "log": "".join([
            laravel(0, "WARNING", 'Webhook payload {"id":5} rejected by gateway'),
            laravel(1, "WARNING", 'Webhook payload {"id":81} rejected by gateway'),
            laravel(2, "WARNING", 'Webhook payload {"id":9} accepted by gateway'),
        ]),
        "records": [
            ('Webhook payload {"id":5} rejected by gateway', "webhook-rejected"),
            ('Webhook payload {"id":81} rejected by gateway', "webhook-rejected"),
            ('Webhook payload {"id":9} accepted by gateway', "webhook-accepted"),
        ],
    })

    # 3. Monolog JSON lines: the message field
    out.append({
        "name": "monolog-message",
        "format": "monolog-json",
        "what": "Monolog JSON lines; the message is the \"message\" field",
        "log": "".join([
            monolog(0, "Kullanıcı 381 giriş yaptı", "{}"),
            monolog(1, "Kullanıcı 7 giriş yaptı", "{}"),
            monolog(2, "Queue default has 12 pending jobs", "{}", "WARNING"),
            monolog(3, "Queue mail has 3 pending jobs", "{}", "WARNING"),
        ]),
        "records": [
            ("Kullanıcı 381 giriş yaptı", "giris"),
            ("Kullanıcı 7 giriş yaptı", "giris"),
            ("Queue default has 12 pending jobs", "queue-pending"),
            ("Queue mail has 3 pending jobs", "queue-pending"),
        ],
    })

    # 4. Monolog JSON lines with a context object (not part of the message)
    out.append({
        "name": "monolog-context",
        "format": "monolog-json",
        "what": "Monolog JSON lines with context and extra objects",
        "log": "".join([
            monolog(0, "Order 1001 shipped", '{"order":1001,"carrier":"ups"}', extra='{"uid":"a1"}'),
            monolog(1, "Order 1002 shipped", '{"order":1002,"carrier":"dhl"}', extra='{"uid":"b2"}'),
            monolog(2, "Order 1003 cancelled", '{"order":1003,"reason":"customer"}'),
        ]),
        "records": [
            ("Order 1001 shipped", "order-shipped"),
            ("Order 1002 shipped", "order-shipped"),
            ("Order 1003 cancelled", "order-cancelled"),
        ],
    })

    # 5. Multiline records: continuation lines are not part of the message
    out.append({
        "name": "multiline",
        "format": "laravel",
        "what": "Laravel records followed by continuation lines (SQL, a stack trace)",
        "log": "".join([
            laravel(0, "WARNING", "Slow query took 120ms"),
            "select * from orders\n",
            "where id = 5\n",
            laravel(1, "WARNING", "Slow query took 340ms"),
            "select * from users\n",
            laravel(2, "ERROR", "Payment 7 failed"),
            "[stacktrace]\n",
            "#0 /var/www/app/Pay.php(12): charge()\n",
            "#1 {main}\n",
            laravel(3, "ERROR", "Payment 8 failed"),
        ]),
        "records": [
            ("Slow query took 120ms", "slow-query"),
            ("Slow query took 340ms", "slow-query"),
            ("Payment 7 failed", "payment-failed"),
            ("Payment 8 failed", "payment-failed"),
        ],
    })

    # 6. Escaped quotes inside a JSON message
    out.append({
        "name": "escaped-quotes",
        "format": "monolog-json",
        "what": "Monolog JSON messages containing escaped quotes and a backslash",
        "log": "".join([
            monolog(0, 'Template "invoice" rendered in 12ms', "{}"),
            monolog(1, 'Template "receipt" rendered in 8ms', "{}"),
            monolog(2, 'Path C:\\temp\\export.csv not writable', "{}", "ERROR"),
        ]),
        "records": [
            ('Template "invoice" rendered in 12ms', "template-rendered"),
            ('Template "receipt" rendered in 8ms', "template-rendered"),
            ('Path C:\\temp\\export.csv not writable', "path-not-writable"),
        ],
    })

    # 7. A broken JSON line between valid ones
    out.append({
        "name": "broken-json",
        "format": "monolog-json",
        "what": "Valid Monolog JSON lines and one truncated JSON line",
        "open_question": "What is the message of a truncated JSON line? Policy v1 does not say; expected here: the whole line, as one record of its own group.",
        "log": "".join([
            monolog(0, "Cache warmed in 40ms", "{}"),
            '{"message":"Cache warmed in 55ms","context":{},"level":200,"level_na\n',
            monolog(2, "Cache warmed in 61ms", "{}"),
        ]),
        "records": [
            ("Cache warmed in 40ms", "cache-warmed"),
            ('{"message":"Cache warmed in 55ms","context":{},"level":200,"level_na', "broken-line"),
            ("Cache warmed in 61ms", "cache-warmed"),
        ],
    })

    # 8. Nested JSON context after a Laravel message
    out.append({
        "name": "nested-context",
        "format": "laravel",
        "what": "Laravel lines with a nested context object (objects and arrays inside)",
        "log": "".join([
            laravel(0, "ERROR", 'Import 12 failed {"file":{"name":"a.csv","rows":[1,2]},"user":{"id":3}}'),
            laravel(1, "ERROR", 'Import 13 failed {"file":{"name":"b.csv","rows":[]},"user":{"id":4,"roles":["admin"]}}'),
            laravel(2, "INFO", 'Import 14 finished {"file":{"name":"c.csv"}}'),
        ]),
        "records": [
            ("Import 12 failed", "import-failed"),
            ("Import 13 failed", "import-failed"),
            ("Import 14 finished", "import-finished"),
        ],
    })

    # 9. Whitespace variants: double spaces, a tab, trailing spaces
    out.append({
        "name": "whitespace",
        "format": "laravel",
        "what": "Laravel messages with double spaces, a tab and trailing spaces",
        "open_question": "Are messages that differ only in inner whitespace the same message? Policy v1 does not say; expected here: the message as written, same event, one gold group.",
        "log": "".join([
            laravel(0, "INFO", "Backup 1 completed"),
            laravel(1, "INFO", "Backup 2  completed"),
            laravel(2, "INFO", "Backup 3\tcompleted"),
            laravel(3, "INFO", "Backup 4 completed   "),
        ]),
        "records": [
            ("Backup 1 completed", "backup-completed"),
            ("Backup 2  completed", "backup-completed"),
            ("Backup 3\tcompleted", "backup-completed"),
            ("Backup 4 completed", "backup-completed"),
        ],
    })
    return out


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    expected = {"schema_version": 1, "fixture_version": "source-formats-v1", "labeling_policy_version": "1",
                "review_status": "REVIEW_PENDING", "scenarios": []}
    for s in scenarios():
        log_name = f"{s['name']}.log"
        (OUT / log_name).write_text(s["log"], encoding="utf-8", newline="\n")
        entry = {
            "name": s["name"],
            "format": s["format"],
            "what": s["what"],
            "log": log_name,
            "log_sha256": hashlib.sha256(s["log"].encode("utf-8")).hexdigest(),
            "records": [{"message": m, "group": g} for m, g in s["records"]],
        }
        if "open_question" in s:
            entry["open_question"] = s["open_question"]
        expected["scenarios"].append(entry)
    (OUT / "expected.json").write_text(
        json.dumps(expected, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n"
    )


if __name__ == "__main__":
    main()
