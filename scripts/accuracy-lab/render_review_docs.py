#!/usr/bin/env python3
"""Writes the human-review worksheets of the Accuracy Lab v1 dataset (Faz 01.1, H08).

    python3 scripts/accuracy-lab/render_review_docs.py

Reads tests/data/accuracy_lab/v1 (records, cases, manifest) and its baseline, and writes:

- docs/review/accuracy-label-review.md: every record of every group, grouped, with a decision
  field per group;
- docs/review/accuracy-critical-cases.md: every critical case with its records and the outcome
  measured in the tracked baseline.

Deterministic: same inputs, same bytes. It never changes the dataset or marks anything
reviewed; a person fills in the decision fields. Re-running it overwrites the files, so record
decisions in docs/review/accuracy-policy-decisions.md or copy the worksheet before regenerating.
"""

import collections
import json
from pathlib import Path

V1 = Path("tests/data/accuracy_lab/v1")
OUT = Path("docs/review")
SPLITS = ["development", "evaluation"]


def load():
    manifest = json.loads((V1 / "manifest.json").read_text(encoding="utf-8"))
    records = {}
    for split in SPLITS:
        lines = (V1 / f"{split}.jsonl").read_text(encoding="utf-8").splitlines()
        records[split] = [json.loads(line) for line in lines if line]
    cases = json.loads((V1 / "cases.json").read_text(encoding="utf-8"))["cases"]
    baseline = json.loads((V1 / "baseline.json").read_text(encoding="utf-8"))
    return manifest, records, cases, baseline


def code(text):
    """A Markdown code span that survives pipes and backticks inside the text."""
    if text == "":
        return "*(boş mesaj)*"
    text = text.replace("|", "\\|")
    fence = "``" if "`" in text else "`"
    pad = " " if fence == "``" or text.startswith(" ") or text.endswith(" ") else ""
    return f"{fence}{pad}{text}{pad}{fence}"


def outcomes(baseline):
    """Per group: merge categories and partner groups, template-miss categories, over all runs;
    per case: how many runs it failed in."""
    runs = baseline["payload"]["runs"]
    merged = collections.defaultdict(lambda: collections.defaultdict(set))
    misses = collections.defaultdict(collections.Counter)
    split_groups = collections.Counter()
    case_failed = collections.Counter()
    case_runs = collections.Counter()
    for run in runs:
        for merge in run["false_merges"]:
            ids = [g["group_id"] for g in merge["groups"]]
            for gid in ids:
                for other in ids:
                    if other != gid:
                        merged[gid][merge["category"]].add(other)
        for split in run["false_splits"]:
            split_groups[split["group_id"]] += 1
        for miss in run["template_misses"]:
            misses[miss["group_id"]][miss["category"]] += 1
        for case_id in run["cases"]["failed"]:
            case_failed[case_id] += 1
            case_runs[case_id] += 1
        for case_id in run["cases"]["passed"]:
            case_runs[case_id] += 1
    return merged, misses, split_groups, case_failed, case_runs, len(runs)


def label_review(manifest, records, cases, baseline):
    merged, misses, split_groups, _, _, runs = outcomes(baseline)
    cases_by_record = collections.defaultdict(list)
    for case in cases:
        for rid in case["records"]:
            cases_by_record[rid].append(case["case_id"])
    total_records = sum(len(v) for v in records.values())
    total_groups = sum(len({r["group_id"] for r in v}) for v in records.values())
    out = []
    w = out.append
    w("# Accuracy Lab v1 — etiket inceleme çalışma kağıdı\n")
    w("> Bu dosya `scripts/accuracy-lab/render_review_docs.py` ile veri setinden üretilir; elle "
      "düzenlemeyin, kararları doldurun ve kopyasını saklayın.\n")
    w(f"- Veri seti: `{manifest['dataset_version']}`, etiketleme politikası "
      f"`{manifest['labeling_policy_version']}`, durum **{manifest['review_status']}**.")
    w(f"- Kapsam: **{total_records} kayıt, {total_groups} grup** "
      f"({', '.join(f'{s} {len(records[s])} kayıt / {len({r['group_id'] for r in records[s]})} grup' for s in SPLITS)}), "
      f"{len(cases)} kritik vaka (ayrıntı: `accuracy-critical-cases.md`).")
    w("- Bu belge bir **insan incelemesi için çalışma kağıdıdır**. Yapay zeka ile hazırlanmıştır; "
      "hiçbir grup incelenmiş sayılmaz. Bütün gruplar onaylanıp karar kaydı "
      "(`accuracy-policy-decisions.md`) doldurulmadan manifest `REVIEWED` yapılmaz.\n")
    w("## Nasıl incelenir\n")
    w("Her grup için:\n")
    w("1. Kayıtların hepsi **aynı olayı** mı anlatıyor? (Farklı olay → grup bölünmeli.)")
    w("2. Beklenen şablon politika v1'e uyuyor mu (`tests/data/accuracy_lab/v1/README.md`)? "
      "Maskelenen değerler, anlamsal kodlar, `<*>` kararları.")
    w("3. Başka bir grupla **aynı olay** olabilir mi? (Aynı olay → gruplar birleşmeli.)")
    w("4. Kararı işaretleyin. Değişiklik gerekiyorsa v1 değiştirilmez: öneri "
      "`accuracy-policy-decisions.md`'ye v2 adayı olarak yazılır.\n")
    w("\"Motor gözlemi\" satırı yalnızca incelemeye öncelik vermek içindir: izlenen baseline'ın "
      f"{runs} koşusunda grubun başka gruplarla birleştiği veya şablonunun tutmadığı yerler. "
      "**Etiket motorun çıktısına göre değiştirilmez**; politika neyi gerektiriyorsa o.\n")

    w("## Aile özeti\n")
    w("| Split | Aile | Grup | Kayıt |")
    w("|---|---|---|---|")
    for split in SPLITS:
        fam = collections.defaultdict(lambda: [set(), 0])
        for r in records[split]:
            fam[r["family"]][0].add(r["group_id"])
            fam[r["family"]][1] += 1
        for name in sorted(fam):
            w(f"| {split} | {name} | {len(fam[name][0])} | {fam[name][1]} |")
    w("")

    for split in SPLITS:
        groups = collections.OrderedDict()
        for r in records[split]:
            groups.setdefault(r["group_id"], []).append(r)
        w(f"## {split} ({len(records[split])} kayıt, {len(groups)} grup)\n")
        for number, (gid, members) in enumerate(groups.items(), 1):
            first = members[0]
            tags = sorted({t for m in members for t in m["tags"]})
            w(f"### {split[0].upper()}{number:03d} · `{gid}`\n")
            w(f"- Aile: `{first['family']}` · kayıt: {len(members)} · etiketler: "
              f"{', '.join(f'`{t}`' for t in tags) or '—'}")
            w(f"- Beklenen şablon: {code(first['expected_template'])}")
            linked = sorted({c for m in members for c in cases_by_record[m['record_id']]})
            if linked:
                w(f"- Kritik vakalar: {', '.join(f'`{c}`' for c in linked)}")
            notes = []
            for category, others in sorted(merged[gid].items()):
                notes.append(f"{category} ile birleşiyor: " + ", ".join(f"`{o}`" for o in sorted(others)))
            for category, n in sorted(misses[gid].items()):
                notes.append(f"şablon tutmuyor ({category}, {n}/{runs} koşu)")
            if split_groups[gid]:
                notes.append(f"bölünüyor ({split_groups[gid]}/{runs} koşu)")
            w(f"- Motor gözlemi: {'; '.join(notes) if notes else 'yok'}")
            w("")
            w("| Kayıt | Mesaj |")
            w("|---|---|")
            for m in members:
                w(f"| `{m['record_id']}` | {code(m['message'])} |")
            w("")
            w("Karar: ☐ Onay · ☐ Grup bölünmeli · ☐ Başka grupla birleşmeli · ☐ Şablon düzeltilmeli · "
              "☐ Politika sorusu — İnceleyen: ______ · Tarih: ______ · Not: ______\n")
    return "\n".join(out).rstrip() + "\n", total_records, total_groups


def critical_cases(manifest, records, cases, baseline):
    _, _, _, case_failed, case_runs, runs = outcomes(baseline)
    by_id = {r["record_id"]: r for s in SPLITS for r in records[s]}
    out = []
    w = out.append
    kinds = collections.Counter(c["kind"] for c in cases)
    failing = [c for c in cases if case_failed[c["case_id"]]]
    w("# Accuracy Lab v1 — kritik vakalar\n")
    w("> `scripts/accuracy-lab/render_review_docs.py` ile üretilir; elle düzenlemeyin.\n")
    w(f"- {len(cases)} kritik vaka: {kinds['must_link']} must-link (iki kayıt aynı kümede olmalı), "
      f"{kinds['cannot_link']} cannot-link (iki kayıt ayrı kümelerde olmalı).")
    w(f"- Sonuç sütunu, izlenen baseline'daki {runs} koşudan (2 split × 8 sıra) kaçında vakanın "
      "başarısız olduğunu gösterir. Baseline **REVIEW_PENDING**; sonuçlar ölçümdür, onay değildir.")
    w(f"- Şu an başarısız olan vaka sayısı: **{len(failing)}** (hepsi her sırada aynı; v1'de sıra "
      "etkisi görülmedi).")
    w("- Durum: veri seti ve vakalar **REVIEW_PENDING**. Her vaka için gerekçenin politika v1'e uyduğunu "
      "bir insan onaylamalıdır.\n")
    w("## Başarısız vakalar\n")
    w("| Vaka | Tür | Kayıt A | Kayıt B | Gerekçe | Başarısız |")
    w("|---|---|---|---|---|---|")
    for c in failing:
        a, b = (by_id[r] for r in c["records"][:2])
        w(f"| `{c['case_id']}` | {c['kind']} | {code(a['message'])} | {code(b['message'])} | "
          f"{c['reason']} | {case_failed[c['case_id']]}/{case_runs[c['case_id']]} |")
    w("")
    w("## Bütün vakalar\n")
    for c in cases:
        w(f"### `{c['case_id']}` · {c['kind']} · {c['split']}\n")
        w(f"- Gerekçe: {c['reason']}")
        w(f"- Etiketler: {', '.join(f'`{t}`' for t in c['tags']) or '—'}")
        w(f"- Ölçülen: {case_failed[c['case_id']]}/{case_runs[c['case_id']]} koşuda başarısız")
        w("")
        w("| Kayıt | Grup | Mesaj |")
        w("|---|---|---|")
        for rid in c["records"]:
            r = by_id[rid]
            w(f"| `{rid}` | `{r['group_id']}` | {code(r['message'])} |")
        w("")
        w("Karar: ☐ Vaka doğru · ☐ Vaka yanlış / kaldırılmalı · ☐ Politika sorusu — İnceleyen: ______ · Tarih: ______\n")
    return "\n".join(out).rstrip() + "\n"


def main():
    manifest, records, cases, baseline = load()
    OUT.mkdir(parents=True, exist_ok=True)
    review, n_records, n_groups = label_review(manifest, records, cases, baseline)
    assert (n_records, n_groups, len(cases)) == (583, 149, 93), (n_records, n_groups, len(cases))
    (OUT / "accuracy-label-review.md").write_text(review, encoding="utf-8", newline="\n")
    (OUT / "accuracy-critical-cases.md").write_text(
        critical_cases(manifest, records, cases, baseline), encoding="utf-8", newline="\n"
    )
    print(f"{n_records} records, {n_groups} groups, {len(cases)} cases")


if __name__ == "__main__":
    main()
