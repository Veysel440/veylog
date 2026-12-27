# Accuracy Lab

A deterministic, test-only harness that measures how well veylog's masking and Drain clustering
group log messages. It runs the real `mask::mask` and `drain::Clusterer` with the default
settings and the store's pass rules, on versioned, labeled, fully synthetic datasets, in several
input orders, and writes a versioned JSON and Markdown report. Nothing of it is part of the
binary; the CLI, the JSON output contract and the production algorithm are unchanged.

The historical accuracy test (`tests/accuracy.rs`, `tests/data/accuracy.txt`) is kept as it is;
the lab reproduces its numbers exactly (`legacy_profile_matches_the_historical_test`).

The lab is not a security audit and not a guarantee of accuracy on real logs: the data is
synthetic, and its labels are `REVIEW_PENDING` until a person reviews them.

## Running

```sh
cargo test --test accuracy_lab                     # unit tests, legacy and smoke profiles
cargo test --test accuracy_lab smoke_profile -- --nocapture
cargo test --test accuracy_lab full_profile -- --ignored --exact --nocapture
cargo test --test accuracy_lab baseline_candidate -- --ignored --exact --nocapture
cargo test --release --test accuracy_lab stress_profile -- --ignored --exact --nocapture
cargo test --test accuracy_lab stress_1m -- --ignored --nocapture
cargo test --bin veylog accuracy_parity            # adapter vs. the real store and report
cargo test --bin veylog accuracy_source_formats    # real reading path on raw Laravel/Monolog logs
cargo test --test accuracy_lab second_pass_experiments -- --nocapture
cargo test --test accuracy_lab second_pass_full_profile -- --ignored --exact --nocapture
cargo test --test accuracy_lab second_pass_baseline_candidate -- --ignored --exact --nocapture
cargo test --test accuracy_lab gate_scenarios      # the gate against broken baselines
VEYLOG_LOGHUB_DIR=/path/to/loghub cargo test --release --test accuracy_lab loghub_scores -- --ignored --exact --nocapture
```

The smoke profile runs with every `cargo test` (and so in CI on every platform and on the
MSRV); the full, baseline and stress profiles are `#[ignore]`d and run by hand. No network and
no service is used.

Reports are written to `<target>/tmp/accuracy-lab/<profile>/accuracy-report.{json,md}`
(`CARGO_TARGET_TMPDIR`), never into the source tree. Each profile has its own directory.

| Profile | Orders | Where |
|---|---|---|
| `legacy` | file order of `tests/data/accuracy.txt` | every `cargo test` |
| `smoke` | v1 development and evaluation, `canonical` and `shuffle-42` | every `cargo test` |
| `full` | `canonical`, `reverse`, `interleave`, `shuffle-{42,1337,2026,314159,8675309}` | manual |
| `stress` | the scorer alone on 10k, 100k and 1M synthetic assignments | manual |
| `second-pass-smoke` / `second-pass-full` | second-pass set, smoke and full orders, its own baseline | every `cargo test` / manual |
| `second-pass` (experiments) | second-pass set, all orders, per family first and final pass | every `cargo test` |
| source formats | `source-formats-v1` raw logs through `depo::metinden` | every `cargo test` |

## Layout

```text
tests/accuracy_lab.rs                  entry point and profiles
tests/support/accuracy_lab/
  dataset.rs     loading and fail-closed validation of the datasets
  metrics.rs     the scorer (pure computation)
  ordering.rs    experiment orders
  adapter.rs     runs mask + Drain as the store does
  runner.rs      one experiment: order, engine, strict join, scores, diagnostics
  report.rs      versioned JSON and Markdown
  comparison.rs  comparison with the reviewed baseline
  gate.rs        the quality gate: payload and baseline validation, statuses (Faz 01.1)
  provenance.rs  what every baseline records: commit, tree, digest, review
  json_keys.rs   std-only JSON scanner that rejects a key written twice (Faz 01.1)
  sha256.rs      SHA-256 (no new dependency)
  loghub.rs      GA, FGA, PA and FTA on the Loghub data, which is not in the repository
src/accuracy_parity.rs                 #[cfg(test)]: adapter vs. the real store and report
src/accuracy_source_formats.rs         #[cfg(test)]: parser and clustering on raw log formats
tests/data/accuracy_lab/v1/            the dataset (see its README for the labeling policy)
tests/data/accuracy_lab/second-pass-v1/  second-pass and order experiments, own baseline
tests/data/accuracy_lab/source-formats-v1/  raw logs per source format, own baseline
scripts/accuracy-lab/generate_dataset_v1.py   provenance of the dataset
scripts/accuracy-lab/generate_second_pass_v1.py, generate_source_formats_v1.py
scripts/accuracy-lab/render_review_docs.py    review worksheets in docs/review/
```

## Data flow

```text
manifest + labeled records -> validate (fail-closed)
  -> order (a permutation; labels are used only to build the interleave order)
  -> messages only -> mask + Drain (default settings, first pass, second pass if needed)
  -> final cluster per occurrence + final patterns
  -> strict join by record ID -> metrics + diagnostics -> JSON + Markdown -> comparison
```

## Dataset contract

`manifest.json` names the splits (`development`, `evaluation`) and the cases file, with record
and group counts and the SHA-256 of every file. A record is a JSON object with exactly the keys
`record_id`, `group_id`, `message`, `expected_template`, `family`, `tags`. The validator rejects,
and reports every problem at once: a missing, extra or empty field, invalid JSON, a duplicate
record ID, a group in two splits, a group with two expected templates, a message that does not
fit its group's template (checked with a matcher that knows only the template contract, not the
engine), a group with two families, a message with surrounding white space, a control character
or more than 64 KiB, a size tag (`singleton`, `rare`) that does not match the group size, a
length tag (`short`: 1–3 template tokens, `long`: at least 40) that does not match the template,
a CR or a BOM, a hash or count that does not match the manifest, an unknown split name or review
status, and a case with missing or extra fields, a non-string record or tag, or records that are
unknown, in another split, or contradict its kind. A key written twice in one JSON object (also
when the two spellings differ only in escapes, such as `fam\u0069ly` and `family`) is an error
in the manifest, every record line, the cases file and a baseline file: `json_keys.rs` checks the
text before serde_json parses it, because serde_json would silently keep the last value.

## Metrics

All metrics count record occurrences: identical messages are separate records.

Pairwise counts come from the contingency table of (gold group, predicted cluster)
intersections, in O(N) time, with `u128` checked arithmetic:

```text
choose2(n) = n (n - 1) / 2
TP = Σ choose2(n_gc)    PRED_POS = Σ choose2(n_c)    GOLD_POS = Σ choose2(n_g)
FP = PRED_POS - TP      FN = GOLD_POS - TP
precision = TP / PRED_POS    recall = TP / GOLD_POS    F1 = 2TP / (2TP + FP + FN)
```

A ratio with a zero denominator is undefined: `null` in JSON and `N/A` in Markdown, never 0.
An O(N²) oracle (test-only) checks TP/FP/FN on 200 random partitions; the specification's
example (gold `[A,A,B,B]`, predicted `[X,X,X,Y]`: TP 1, FP 2, FN 1, F1 0.4) is a fixed test.

| Metric | Definition |
|---|---|
| false merges | predicted clusters holding records of more than one gold group |
| false splits | gold groups spread over more than one cluster |
| exact groups | gold groups whose records are exactly one cluster's records / all groups |
| record grouping | records in exact groups / all records |
| legacy template | the final pattern of the cluster holding most of the group (ties: smallest cluster index) equals the expected template |
| strict template | the group is exact **and** its final pattern equals the expected template |
| must-link, cannot-link | critical cases that hold / cases of that kind, reported separately |
| rare groups, singletons | exact group accuracy of groups of 2–3 records, and of 1 record |

Templates are compared byte for byte, with the final patterns (after the last pass). B-cubed
metrics are not computed.

## Diagnostics

Each false merge, false split and strict template miss gets a category only when the evidence
supports it, otherwise `unknown`:

- `mask_collision`: records of different groups have the same masked text (masking made them
  identical before Drain); for a template miss, masking replaced a literal of the label;
- `semantic_merge`: the labels differ only in literal words, and the final pattern has `<*>`
  exactly there;
- `variable_under_generalization`: the pattern keeps a literal where the label has `<*>`;
- `order_sensitive`: the same masked text ended in different clusters in one run, or a finding
  appears in some orders only (listed in the summary).

`parser_mismatch` is not assigned: the lab works on messages, and parser differences are covered
by the parity tests instead.

## Orders and determinism

`canonical` is the file order, `reverse` its reverse, `interleave` a round-robin over the gold
groups by ascending group ID. `shuffle-<seed>` is Fisher–Yates driven by splitmix64 with
Lemire's unbiased bounded integers; integer-only, so it is the same on every platform, and a
test vector computed by an independent Python implementation pins it. Every order is checked to
be a permutation, and its SHA-256 (record IDs, one per line) is in the report.

The report's `payload` holds only measured values and is byte-identical between two runs (the
smoke and full profiles check this on every run). The environment (commit, dirty flag, rustc,
OS, architecture) is kept outside the payload.

## Production parity

The adapter follows `src/depo.rs`: the same masked text gets the same message ID in order of
first appearance; every occurrence is added in order; if a leaf position became variable, every
occurrence is added again in the same order by `Clusterer::second_pass`. `src/accuracy_parity.rs`
compiles the same adapter file inside the binary and checks on 14 controlled logs, a
mixed-level log, the legacy messages, and Laravel text logs with context JSON, multiline records
and exceptions as well as a Monolog JSON log, that the real parser and store give the same final
cluster per record, the same final patterns and the same masked-message numbering, and that the
report rows equal the clusters when there is one level and no exception. Two of the scenarios
regroup records in the second pass. Report rows are not Drain clusters in general: levels and
exception fingerprints split a cluster into several rows (checked too).

The lab clusters a dataset message as it is written. In a Laravel text log, a trailing ` {...}`
is context and only the text before it is the message; 48 v1 messages end like that, so for
them the lab measures what a Monolog JSON log would give, not a text log.

## Baseline and comparison

`tests/data/accuracy_lab/v1/baseline.json` holds the full-profile payload reduced to what the
comparison reads (`comparison::view`: identity, and per run the order digest, counts, metrics as
exact integer ratios, merged groups, split groups, case outcomes and template misses), one run
per line, with its SHA-256, the environment it was measured in, and `review: REVIEW_PENDING`
until a person accepts it. Tests never write it: `baseline_candidate` writes
`<target>/tmp/accuracy-lab/baseline/baseline-candidate.json`, and a person copies it after
review. Two payloads are comparable only with the same report schema, protocol (metric,
ordering and adapter versions, template rule), engine settings and dataset manifest digest, and
with every required metric present on both sides; otherwise the result is `INCOMPARABLE`. Runs
are matched by split and order ID and must have the same order digest; a run that appears twice
or has no key on either side makes the comparison `INCOMPARABLE` (before Faz 01.1 one copy was
silently dropped).

A regression is a critical case that passed and now fails, a newly merged pair of gold groups,
or a newly split gold group; it fails the gated profiles. Metric changes are reported
separately; a higher F1 does not excuse a regression. Runs present on one side only are listed
(`not_in_baseline`, `missing_in_current`) and checked by the gate. Numeric tolerances are left to
a later phase.

## Quality gate (Faz 01.1)

The smoke and full profiles do not trust the baseline or the current payload: `gate.rs`
validates both, fail-closed, before and around the comparison.

- **The baseline file**: missing → `MISSING_BASELINE`; unreadable, not JSON or a key written
  twice → `INVALID_BASELINE`. A document needs exactly the keys `environment`, `note`,
  `payload`, `payload_sha256`, `review` (plus `review_record` when reviewed), a known review
  value, a digest that matches the payload, and a payload that holds **the full matrix**: every
  split of the dataset × every full-profile order, once each, nothing else.
- **A payload** (baseline or current): schema and protocol keys, settings, known split and order
  IDs, the seed that belongs to the order, record and group counts equal to the dataset's,
  cluster counts in range, every required metric present with numerator ≤ denominator and, where
  present, a `value` that matches it (the baseline keeps exact ratios only), every ratio computed
  again: precision, recall and F1 from the pair counts; strict template from the template misses;
  exact groups, record grouping, rare groups and singletons from the merge and split lists and the
  dataset's group sizes; legacy template from the misses and the expected templates; must-link and
  cannot-link from the case lists. The gold pairs must be the dataset's. Every run is `COMPLETED`,
  merge and split lists match their counts, name only known groups and agree with the template
  misses, every critical case of the split is there exactly once and not both passed and failed,
  and the manifest digest is the dataset's.
- **The profile matrix**: the current payload must hold exactly the profile's runs (smoke: 2
  splits × `canonical`, `shuffle-42`; full: 2 × 8). The baseline's other runs are allowed to be
  missing from the current payload only in the smoke profile, and only those.

Before Faz 01.1 a baseline truncated to one run passed both gated profiles, and a duplicated
run was accepted with one copy silently dropped (both reproduced on the old code). These and the
other broken inputs above (a missing metric, case or run, an unknown split or order, a wrong
ratio or digest, an extra key) now fail, each pinned by a test in `gate_scenarios`
(tests/accuracy_lab.rs).

### Statuses

The report (`accuracy-report.json`, key `gate`, and a "Statuses" section in the Markdown) keeps
five statuses apart:

| Status | Values |
|---|---|
| `execution_status` | `COMPLETED`, `FAILED` (invalid current payload, wrong matrix), `NOT_RUN` |
| `dataset_review_status` | from the manifest: `REVIEW_PENDING`, `REVIEWED`, … |
| `baseline_review_status` | from the baseline document's `review` |
| `comparison_status` | `IDENTICAL`, `CHANGED`, `REGRESSION`, `INCOMPARABLE`, `INVALID_BASELINE`, `MISSING_BASELINE`, `NOT_RUN` |
| `overall_status` | `PASS`, `REVIEW_PENDING`, `FAIL`, `INCOMPARABLE`, `NOT_RUN` |

`overall_status`: execution not run → `NOT_RUN`; execution failed, a regression, an invalid or a
missing baseline → `FAIL`; incomparable → `INCOMPARABLE`; identical with **both** the dataset and
the baseline reviewed → `PASS`; changed with both reviewed → `FAIL` (an accepted baseline must
be replaced by a reviewed new one); otherwise (identical or changed while a review is pending)
`REVIEW_PENDING`. While the review is pending, a change that is not a regression (for example a
lower F1 with no new merge, split or failing case) passes the gate and is reported, not
stopped: that is the price of not having accepted numbers yet. A payload without a run list is
`FAILED`, not `NOT_RUN`. Any remaining validation error turns `PASS`/`REVIEW_PENDING` into `FAIL`.
The gated profiles pass only on `PASS` or `REVIEW_PENDING` without errors; `INCOMPARABLE` fails
them. The payload's `status` field is the overall status; `REPORT_SCHEMA_VERSION` stays 1 on
purpose, so that the tracked v1 baseline stays comparable (the comparison does not read
`status`). The v1 state today: execution `COMPLETED`, dataset and baseline `REVIEW_PENDING`,
comparison `IDENTICAL`, overall **`REVIEW_PENDING`**.

## Baseline transition protocol (Faz 01.1, H03)

Four references exist and are never mixed:

| Reference | Where | Changes |
|---|---|---|
| Historical v0.3.0 | `tests/accuracy.rs`, `tests/data/accuracy.txt` (182 messages, 65 groups; P 0.8994, R 0.8429, F1 0.8703) | never; its assertions are not loosened |
| Lab v1 reference | `tests/data/accuracy_lab/v1/baseline.json` as measured in Faz 01 (commit `971cae0`, dirty tree, `REVIEW_PENDING`) | kept as evidence |
| Current accepted baseline | the tracked `baseline.json` once `REVIEWED` | only by the protocol below |
| Candidate | `<target>/tmp/accuracy-lab/.../baseline-candidate.json` | written by `*_baseline_candidate`, never tracked automatically |

Changing the tracked baseline:

1. Commit the change (engine, dataset or protocol) first; a candidate measured on a dirty tree
   can never become `REVIEWED`.
2. Run the candidate test of the set on that clean commit. It reports the gate against the
   tracked baseline and checks that the candidate itself is a valid, complete baseline.
3. Compare the candidate with the tracked baseline (the report lists every merged or split pair
   and case change). Every regression is explained in the decision record; an improvement in F1
   does not excuse a regression.
4. A person reviews it and copies it into the dataset directory in its own commit. Keep
   `review: REVIEW_PENDING` unless the review is complete; then set `REVIEWED` and add
   `review_record` (below).
5. Never edit a baseline by hand to make a test pass, and never let a test write it.
6. Merge the pull request with a merge commit. Squashing or rebasing replaces the commit that
   the baseline names, and its history no longer leads to it.

## Baseline provenance (Faz 01.1, H09)

A baseline records, and the gate checks:

| Field | Where |
|---|---|
| full commit hash, tree state (`dirty`) | `environment.commit`, `environment.dirty` |
| toolchain, architecture, OS, build profile | `environment.rustc`, `arch`, `os`, `debug_assertions` |
| dataset SHA-256s and manifest SHA-256 | `payload.dataset` |
| protocol version, engine settings | `payload.protocol`, `payload.engine` |
| experiment matrix | `payload.runs` (split × order, with order digests); must be complete |
| review record | `review` and, when `REVIEWED`, `review_record` |

A `REVIEWED` baseline is valid only with a 40-hex commit, `dirty: false`, and a `review_record`
with non-empty `reviewed_by`, `reviewed_on` and `decision_record` (the file where the decision
is written, normally `docs/review/accuracy-policy-decisions.md`). A `review_record` on a pending
baseline is an error. The tracked v1 baseline was measured on a dirty tree, so it can stay only
as pending evidence; it must be regenerated on a clean commit before it can be accepted.

**The manifest digest covers the manifest itself.** Changing `review_status` in
`manifest.json` from `REVIEW_PENDING` to `REVIEWED` changes the manifest SHA-256, so every
baseline of that dataset becomes `INCOMPARABLE` (the reason then says that only the manifest
changed and the split files are identical). This is intended: accepting the labels and
accepting the baseline are two reviewed steps, and the baseline is regenerated after the
manifest change, never patched.

## Second-pass experiments (Faz 01.1, H05)

On v1 no leaf position takes more than `max_children` (100) values, so Drain's second pass never
runs there. `tests/data/accuracy_lab/second-pass-v1` (see its README) puts each family in its own
leaf with 99, 100, 101, 105, 110 and 150 values, plus repeated values in a mixed order, Turkish
tokens, and frequent, rare and singleton messages. It has its own baseline and gated profiles.
`second_pass_experiments` reports per split, order and family the clusters after the first and
after the final pass and the records whose cluster changed, and asserts that the second pass runs
in all 16 runs and moves records. Measured (REVIEW_PENDING labels): families with 101 or more
values end in one cluster; families with 100 or fewer stay one cluster per value; no order
changed any family's final partition.

## Source formats (Faz 01.1, H04)

`tests/data/accuracy_lab/source-formats-v1` holds raw Laravel and Monolog logs (trailing,
nested and embedded JSON, multiline records, escaped quotes, a broken JSON line, whitespace
variants) and the messages a person reads in them. `src/accuracy_source_formats.rs` reads them
with the real reading path and reports parser metrics (records and messages) apart from
clustering metrics, compared exactly with the fixture's baseline. That baseline has the same
document and the same provenance rules as the datasets' (`provenance.rs`, used by both); its
payload names the fixture by the SHA-256 of `expected.json`, which holds the logs' digests. See
the fixture's README for what is measured and the known limit (messages are compared after
masking).

## Semantic codes experiment (Faz 02A)

`drain::Settings::semantic_codes` (off by default, not reachable from the command line) keeps
HTTP statuses, SQLSTATEs, database driver codes, cURL errors and SMTP replies out of number
masking (`mask::mask_with`, `src/semantic.rs`) and lets a message join only a cluster with the
same codes (the semantic guard in `src/drain`). The adapter masks with the settings it is given,
and `semantic_codes` is written into the payload's engine settings only when it is on, so the
default payload and the accepted baseline do not change.

`semantic_codes_experiment` (ignored; `cargo test --test accuracy_lab semantic_codes_experiment
-- --ignored --exact --nocapture`) runs v1 in all eight orders with the setting on and compares
every run with the accepted baseline run by run. The engine settings differ, so it does not use
the gate; it writes `<target>/tmp/accuracy-lab/semantic-02a/` (the candidate report and
`semantic-02a-diff.json`: metrics before and after, cases fixed, broken and still failing, and
the legacy set with both engines) and fails if a case that passes in the baseline fails, or if a
run has more false splits. The tracked baseline is never touched: switching the default engine
and its baseline needs an explicit acceptance (see the baseline transition protocol).

## Structured context experiment (Faz 02B)

`drain::Settings::structured_context` (off by default, not reachable from the command line,
independent of `semantic_codes`) keeps the status of an access log line and the event fields of
a JSON written with spaces (`event`, `action`, `rule`, `type`, `status`, `error_code`) out of
masking and under the same guard (`mask::mask_semantic`, `semantic::find_with`), and counts a
JSON object written without spaces as one variable token (`Shape::JsonObject` in
`src/drain/shape.rs`). It is written into the payload's engine settings only when it is on.

`structured_context_experiment` (the setting alone) and `semantic_and_context_experiment` (with
`semantic_codes`) work like `semantic_codes_experiment` (all share `settings_experiment`) and
write `<target>/tmp/accuracy-lab/context-02b/` and `semantic-context-02ab/`.

`raw_parsed_messages` (a unit test in `src/accuracy_source_formats.rs`) checks the source-format
fixture's messages as the parser gives them, before masking, next to the masked check of the
source-format profile; its totals are asserted in the test, apart from the tracked baseline.

## Loghub: the measures of other log parsers

`loghub_scores` scores veylog with the four measures log parsers are compared by
([Loghub-2.0](https://github.com/logpai/loghub-2.0)): grouping accuracy by record (GA) and by
template (FGA), and the accuracy of the template text by record (PA) and by template (FTA). It
prints a table and is not a gate.

The data is not in this repository and no test downloads it: its licence allows research and
academic use and asks for its notice in every copy. Download it yourself and point
`VEYLOG_LOGHUB_DIR` at it; every `*.log_structured_corrected.csv` below that directory is read, or
`*.log_structured.csv` where there is no corrected one.

Before the texts are compared, veylog's named placeholders (`<NUM>`, `<IP>`) become `<*>`, the only
name the labels know, and both sides go through the correction rules of the benchmark. This
affects PA and FTA. The scores say how veylog does on those logs, mostly of servers and
distributed systems, not of Laravel applications.

Measured on 2026-12-27 with the default settings, the same for every set, on the 14 sets of
`2k_dataset` (corrected templates, 2,000 records each). The template compared is the one the report
shows (`Cluster::shown`):

| Data set | Records | Labeled | Found | GA | FGA | PA | FTA |
|---|---:|---:|---:|---:|---:|---:|---:|
| Apache_2k | 2000 | 6 | 6 | 1.000 | 1.000 | 0.984 | 0.833 |
| BGL_2k | 2000 | 120 | 112 | 0.983 | 0.914 | 0.973 | 0.819 |
| HDFS_2k | 2000 | 14 | 16 | 0.998 | 0.867 | 0.941 | 0.867 |
| HPC_2k | 2000 | 46 | 45 | 0.903 | 0.791 | 0.902 | 0.703 |
| Hadoop_2k | 2000 | 114 | 108 | 0.976 | 0.874 | 0.465 | 0.586 |
| HealthApp_2k | 2000 | 75 | 70 | 0.890 | 0.897 | 0.763 | 0.800 |
| Linux_2k | 2000 | 118 | 112 | 0.692 | 0.930 | 0.403 | 0.757 |
| Mac_2k | 2000 | 341 | 303 | 0.838 | 0.832 | 0.553 | 0.590 |
| OpenSSH_2k | 2000 | 26 | 24 | 0.926 | 0.880 | 0.924 | 0.720 |
| OpenStack_2k | 2000 | 43 | 37 | 0.881 | 0.825 | 0.335 | 0.575 |
| Proxifier_2k | 2000 | 8 | 17 | 0.040 | 0.400 | 0.000 | 0.000 |
| Spark_2k | 2000 | 36 | 29 | 0.920 | 0.769 | 0.881 | 0.615 |
| Thunderbird_2k | 2000 | 149 | 163 | 0.960 | 0.859 | 0.917 | 0.660 |
| Zookeeper_2k | 2000 | 50 | 47 | 0.985 | 0.784 | 0.984 | 0.742 |
| **Average** | | | | 0.857 | 0.830 | 0.716 | 0.662 |

### What the first measurement changed

The first measurement, earlier the same day, gave 0.796, 0.789, 0.583 and 0.582. What went wrong was
looked at pattern by pattern, and each change was measured alone and left out of the whole. A change
stayed only if it helped here and made no new mistake on the Laravel labels (v1, second pass,
`tests/data/accuracy.txt`), in any of the eight orders:

| Change | Average when left out (GA / FGA / PA / FTA) |
|---|---|
| all of the first five | 0.857 / 0.829 / 0.619 / 0.609 |
| a merge needs a common word, not only a masked value | 0.848 / 0.828 / 0.610 / 0.608 |
| different HTTP methods never merge | 0.821 / 0.825 / 0.619 / 0.610 |
| a first token with a masked value in it does not choose the branch | 0.855 / 0.808 / 0.619 / 0.610 |
| the sign is part of a number | 0.843 / 0.816 / 0.592 / 0.583 |
| a list of addresses is one `<IP>` | 0.824 / 0.827 / 0.619 / 0.609 |

Then, one after the other: the key and the punctuation around a `<*>` stay in the pattern (PA 0.619 →
0.711, FTA 0.609 → 0.632), hexadecimal numbers are masked (0.716, 0.653), and so is the long number at
the end of an identifier (FTA 0.662). Two sets lost a little GA on the way: Hadoop 0.982 → 0.976 and Mac 0.840 →
0.838.

On the Laravel labels only v1's evaluation split changed: `GET` and `POST` requests of an access log are
no longer one pattern (precision 0.536 → 0.570, F1 0.695 → 0.723, 15 → 12 merged pairs of groups).

The ideas are from the papers, the rules are not copied. Grafana Loki's
[Drain](https://github.com/grafana/loki/tree/main/pkg/pattern/drain) splits tokens at `=` and
punctuation and has tokens that must match exactly; here the tokens stay whole and only the
text shown keeps the key, so the threshold means what it did. The
[extended Drain](https://arxiv.org/abs/1806.04356) chooses the branch by another token when the first
one looks like a variable.

Tried and not taken:

- **Similarity over constant tokens only** (extended Drain): masked values would not count as equal.
  It merges less but splits events that are one: GA 0.857 → 0.741; in v1, evaluation improves (F1
  0.723 → 0.799), development gets worse (0.832 → 0.791) and split groups go from 1 to 10.
- **A key ending in `:`** (`rates:<*>`): FTA +0.001. `Scheduled task started: <*>` reads better than
  a pattern that changes with the first few values.
- **A rule for dates such as `Fri Jun 17 07:07:00 2005`**: no change in any score.
- **Merging patterns of different lengths** (the extended Drain, and
  [PIPLUP](https://arxiv.org/abs/2508.09366) with safeguards): it would help one set of the 14, Proxifier, and
  a wrong merge hides an error, which costs a reader more than a second row.

These scores are measured on the data that showed the mistakes, so they say less about other
logs than the first ones did. The rules are general and there are no settings per set, but a
number for unseen logs needs unseen logs (the full Loghub-2.0 sets, for example).

### Logs the rules had not seen

Eight more sets were scored before any rule was touched again, with the program before the rules
above (commit `6cb61a8`) and after them (`4fcec32`). Nobody looked at their lines, only at these
numbers, and no rule was changed because of them. The two of 2,000 records are Android and Windows
(`2k_dataset`); the six large ones are from Loghub-2.0, 642,873 records together, and are other
records of systems whose small sets had been seen.

| Data | GA | FGA | PA | FTA |
|---|---:|---:|---:|---:|
| Android, Windows: before | 0.653 | 0.783 | 0.257 | 0.480 |
| Android, Windows: after | 0.685 | 0.827 | 0.611 | 0.636 |
| Six large sets: before | 0.914 | 0.863 | 0.498 | 0.559 |
| Six large sets: after | 0.944 | 0.883 | 0.642 | 0.588 |

So the rules help on logs they were not made for, but less than on the 14 sets: GA of 0.685 instead of 0.857.
The first number is the one to expect from an unknown system. Three values fell a little: Linux FTA
0.472 → 0.465, Mac FGA 0.846 → 0.845, Zookeeper PA 0.537 → 0.515.

| Data set | Records | Labeled | Found | GA | FGA | PA | FTA |
|---|---:|---:|---:|---:|---:|---:|---:|
| Android_2k | 2000 | 158 | 156 | 0.680 | 0.803 | 0.545 | 0.580 |
| Windows_2k | 2000 | 50 | 51 | 0.690 | 0.851 | 0.676 | 0.693 |
| Apache | 51978 | 29 | 30 | 0.997 | 0.949 | 0.863 | 0.678 |
| Hadoop | 179993 | 236 | 243 | 0.954 | 0.944 | 0.819 | 0.672 |
| HealthApp | 212394 | 156 | 152 | 0.974 | 0.864 | 0.493 | 0.675 |
| Linux | 23921 | 338 | 406 | 0.841 | 0.828 | 0.551 | 0.465 |
| Mac | 100314 | 626 | 623 | 0.905 | 0.845 | 0.609 | 0.447 |
| Zookeeper | 74273 | 89 | 77 | 0.994 | 0.867 | 0.515 | 0.590 |

Masking secrets and the bounds against slow logs, added afterwards, changed none of the averages.

### What is still different

- **Proxifier, 8 events in 17 patterns.** `13155 bytes (12.8 KB) sent` has more tokens than
  `0 bytes sent`, and Drain never joins messages of different lengths; messages that have the same
  length by chance merge instead, as `<*> <*>`.
- **OpenStack, PA 0.34.** The labels leave `HTTP/1.1` out of the request.
- **Linux, GA 0.69.** The labels keep a failed login of `user=guest` and of `user=test` as events of
  their own; veylog has one pattern for all users. One such merge costs the whole group of 351
  records in GA.
- **PA below GA.** The groups are right but the text is not the label's: a host name that never
  changes stays as it is (Hadoop), and a date is several `<*>` (Linux).

For orientation, the
[results in the benchmark's repository](https://github.com/logpai/loghub-2.0/blob/main/RQs_experiments/RQ2/effectiveness_results.csv)
give Drain an average of 0.85 GA, 0.74 FGA, 0.32 PA and 0.28 FTA on its 2k sets. This is not a race
run here: those numbers were not reproduced, the file does not say which version of the labels
they are for, and the settings differ. The sets are small and old; no number (threshold, depth,
limits) was tuned on them and none should be.

The data: J. Zhu et al., "Loghub: A Large Collection of System Log Datasets for AI-driven Log
Analytics", ISSRE 2023; Z. Jiang et al., "A Large-Scale Evaluation for Log Parsing Techniques: How
Far Are We?", ISSTA 2024.

## Changing the dataset

Edit `scripts/accuracy-lab/generate_dataset_v1.py`, run it (`python
scripts/accuracy-lab/generate_dataset_v1.py`; two runs are byte-identical), review the
difference, then write a new baseline candidate. A label must follow the policy in the dataset
README, never veylog's output.
