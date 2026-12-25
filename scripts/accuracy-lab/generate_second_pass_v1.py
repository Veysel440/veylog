#!/usr/bin/env python3
"""Generates the Accuracy Lab second-pass experiment set (Faz 01.1, H05).

    python3 scripts/accuracy-lab/generate_second_pass_v1.py [output-dir]

Default output: tests/data/accuracy_lab/second-pass-v1. Deterministic: no randomness, no clock;
two runs write the same bytes. Labels follow labeling policy v1 (tests/data/accuracy_lab/v1/
README.md): the values that change between occurrences of one event (user, tenant, coupon and
voucher names) are variables, so each family is one gold group with a `<*>` at that position.
They were written from the policy, not from veylog's output.

Why this set exists: on v1 no leaf position takes more than `max_children` (100) different
values, so Drain's second pass never runs, and the eight orders of the lab give the same result.
Here each family has its own first token, so it sits in its own leaf, and the number of different
values at its variable position is chosen around the limit: 99, 100, 101 and 150 (development), and
mixed families with repeated, Unicode, rare and frequent messages (evaluation).
"""

import hashlib
import json
import sys
from pathlib import Path

OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("tests/data/accuracy_lab/second-pass-v1")

ASCII_CONSONANTS = "bdfgklmnprstvz"
ASCII_VOWELS = "aeiou"
TR_CONSONANTS = "bcçdgğklmnprsştyz"
TR_VOWELS = "aeıioöuü"


def names(consonants, vowels, count, offset=0):
    """`count` different letter-only words of two syllables, in a fixed order."""
    syllables = [c + v for c in consonants for v in vowels]
    words = [a + b for a in syllables for b in syllables if a != b]
    assert offset + count <= len(words)
    chosen = words[offset : offset + count]
    assert len(set(chosen)) == count and all(w.isalpha() for w in chosen)
    return chosen


def record(split_prefix, group, n, message, template, family, tags):
    return {
        "record_id": f"{split_prefix}-{group.split('.', 1)[1]}-{n:03d}",
        "group_id": group,
        "message": message,
        "expected_template": template,
        "family": family,
        "tags": tags,
    }


def family(split_prefix, group, head, values, family_name, extra_tags):
    """One gold group: `<head> <value>` for each value, in the given order."""
    template = f"{head} <*>"
    size_tag = {1: ["singleton"], 2: ["rare"], 3: ["rare"]}.get(len(values), [])
    tags = sorted(set(["second-pass", "short"] + extra_tags + size_tag))
    return [
        record(split_prefix, group, i + 1, f"{head} {value}", template, family_name, tags)
        for i, value in enumerate(values)
    ]


def constant(split_prefix, group, message, count, family_name, extra_tags):
    """One gold group of `count` identical messages (no variable)."""
    tokens = message.split(" ")
    size_tag = {1: ["singleton"], 2: ["rare"], 3: ["rare"]}.get(count, [])
    tags = sorted(
        set(["second-pass"] + (["short"] if len(tokens) <= 3 else []) + extra_tags + size_tag)
    )
    return [
        record(split_prefix, group, i + 1, message, message, family_name, tags)
        for i in range(count)
    ]


def development():
    """Boundary experiments, one leaf each."""
    ascii_words = names(ASCII_CONSONANTS, ASCII_VOWELS, 450)
    out = []
    # Above the limit: 101 different values → the position becomes variable
    out += family("spd", "spd.unknown-user-101", "Unknown user:", ascii_words[0:101], "identity", ["above-limit", "boundary"])
    # Exactly at the limit: 100 different values → not more than max_children
    out += family("spd", "spd.missing-tenant-100", "Missing tenant:", ascii_words[101:201], "tenancy", ["at-limit", "boundary"])
    # Below the limit: 99 different values
    out += family("spd", "spd.rejected-coupon-99", "Rejected coupon:", ascii_words[201:300], "billing", ["below-limit", "boundary"])
    # Well above: 150 different values
    out += family("spd", "spd.expired-voucher-150", "Expired voucher:", ascii_words[300:450], "billing", ["above-limit", "boundary"])
    return out


def evaluation():
    """Mixed experiments: repeated values in a mixed order, Unicode tokens, several template
    families, rare and frequent events side by side."""
    ascii_words = names(ASCII_CONSONANTS, ASCII_VOWELS, 200, offset=1000)
    turkish_words = names(TR_CONSONANTS, TR_VOWELS, 105, offset=500)
    out = []
    # 110 different users; every tenth one also appears twice more, spread through the file
    users = list(ascii_words[0:110])
    repeated = [users[i] for i in range(0, 110, 10)]
    mixed = []
    for i, user in enumerate(users):
        mixed.append(user)
        if i % 37 == 36:
            mixed.extend(repeated)
    mixed.extend(repeated)
    out += family("spe", "spe.unknown-user-mixed", "Unknown user:", mixed, "identity", ["above-limit", "repeated"])
    # Turkish tokens above the limit
    out += family("spe", "spe.bilinmeyen-kullanici", "Bilinmeyen kullanıcı:", turkish_words, "identity", ["above-limit", "unicode", "turkish"])
    # A family below the limit next to them: stays as it is in both passes
    out += family("spe", "spe.skipped-job-40", "Skipped job:", ascii_words[110:150], "queue", ["below-limit"])
    # Frequent identical messages, rare ones and singletons
    out += constant("spe", "spe.queue-worker-started", "Queue worker started", 30, "queue", ["frequent"])
    out += constant("spe", "spe.cache-store-unreachable", "Cache store unreachable", 2, "cache", [])
    out += constant("spe", "spe.mailer-transport-closed", "Mailer transport closed", 1, "mail", [])
    out += constant("spe", "spe.session-store-flushed", "Session store flushed", 1, "session", [])
    return out


def cases():
    def case(case_id, kind, split, a, b, reason, tags):
        return {"case_id": case_id, "kind": kind, "split": split, "records": [a, b], "reason": reason, "tags": tags}

    return [
        case("sp-ml-001", "must_link", "development", "spd-unknown-user-101-001", "spd-unknown-user-101-101",
             "same event, different user names; 101 values pass the limit", ["above-limit", "second-pass"]),
        case("sp-ml-002", "must_link", "development", "spd-missing-tenant-100-001", "spd-missing-tenant-100-100",
             "same event, different tenant names; 100 values do not pass the limit", ["at-limit", "second-pass"]),
        case("sp-ml-003", "must_link", "development", "spd-rejected-coupon-99-001", "spd-rejected-coupon-99-099",
             "same event, different coupon names; below the limit", ["below-limit", "second-pass"]),
        case("sp-ml-004", "must_link", "development", "spd-expired-voucher-150-001", "spd-expired-voucher-150-150",
             "same event, different voucher names; well above the limit", ["above-limit", "second-pass"]),
        case("sp-cl-001", "cannot_link", "development", "spd-unknown-user-101-001", "spd-missing-tenant-100-001",
             "different events", ["second-pass"]),
        case("sp-ml-005", "must_link", "evaluation", "spe-unknown-user-mixed-001", "spe-unknown-user-mixed-120",
             "same event; repeated users in a mixed order", ["repeated", "second-pass"]),
        case("sp-ml-006", "must_link", "evaluation", "spe-bilinmeyen-kullanici-001", "spe-bilinmeyen-kullanici-105",
             "same event with Turkish tokens", ["unicode", "second-pass"]),
        case("sp-ml-007", "must_link", "evaluation", "spe-skipped-job-40-001", "spe-skipped-job-40-040",
             "same event; below the limit", ["below-limit", "second-pass"]),
        case("sp-cl-002", "cannot_link", "evaluation", "spe-unknown-user-mixed-001", "spe-bilinmeyen-kullanici-001",
             "different events in two languages", ["unicode", "second-pass"]),
        case("sp-cl-003", "cannot_link", "evaluation", "spe-queue-worker-started-001", "spe-cache-store-unreachable-001",
             "a frequent and a rare event", ["frequent", "second-pass"]),
    ]


def jsonl(records):
    return "".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n" for r in records)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    splits = {"development": development(), "evaluation": evaluation()}
    files = {}
    for name, records in splits.items():
        ids = [r["record_id"] for r in records]
        assert len(ids) == len(set(ids)), name
        files[f"{name}.jsonl"] = jsonl(records)
    case_list = cases()
    files["cases.json"] = json.dumps({"schema_version": 1, "cases": case_list}, ensure_ascii=False, indent=2) + "\n"
    for name, text in files.items():
        (OUT / name).write_text(text, encoding="utf-8", newline="\n")
    sha = lambda text: hashlib.sha256(text.encode("utf-8")).hexdigest()
    manifest = {
        "schema_version": 1,
        "dataset_version": "second-pass-v1",
        "labeling_policy_version": "1",
        "created": "2026-12-12",
        "review_status": "REVIEW_PENDING",
        "provenance": "Fully synthetic records and labels authored with an AI assistant from labeling policy v1 (tests/data/accuracy_lab/v1/README.md), declared in scripts/accuracy-lab/generate_second_pass_v1.py. The labels follow the policy, not veylog's output. Not yet reviewed by a human.",
        "license": "MIT, same as the project; all records are synthetic and fictional",
        "generator": {"script": "scripts/accuracy-lab/generate_second_pass_v1.py", "seed": None},
        "splits": [
            {
                "name": name,
                "file": f"{name}.jsonl",
                "records": len(records),
                "groups": len({r["group_id"] for r in records}),
                "sha256": sha(files[f"{name}.jsonl"]),
            }
            for name, records in splits.items()
        ],
        "cases": {"file": "cases.json", "count": len(case_list), "sha256": sha(files["cases.json"])},
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
