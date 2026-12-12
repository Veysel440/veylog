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
  sha256.rs      SHA-256 (no new dependency)
src/accuracy_parity.rs                 #[cfg(test)]: adapter vs. the real store and report
tests/data/accuracy_lab/v1/            the dataset (see its README for the labeling policy)
scripts/accuracy-lab/generate_dataset_v1.py   provenance of the dataset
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
unknown, in another split, or contradict its kind. Duplicate keys inside one JSON object are not
detected (serde_json keeps the last one).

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
per line, with its SHA-256 and `review: REVIEW_PENDING` until a person accepts it. A payload
that does not match its digest is an error, and so is a missing or unreadable baseline
for the smoke and full profiles: the gate cannot be turned off by deleting the file. Only
`baseline_candidate` runs without one, so that a first baseline can be made. Tests never write it: `baseline_candidate` writes
`<target>/tmp/accuracy-lab/baseline/baseline-candidate.json`, and a person copies it after
review. Two payloads are comparable only with the same report schema, protocol (metric,
ordering and adapter versions, template rule), engine settings and dataset manifest digest;
otherwise the result is `INCOMPARABLE`. Runs are matched by split and order ID and must have the
same order digest.

The smoke and full profiles fail on a regression against the baseline: a critical case that
passed and now fails, a newly merged pair of gold groups, or a newly split gold group. Metric
changes are reported separately; a higher F1 does not excuse a regression. A regression also
sets the report's status to `FAIL`; otherwise the status is `REVIEW_PENDING` while the labels
are unreviewed. Runs present on one side only are listed (`not_in_baseline`,
`missing_in_current`). Numeric tolerances are left to a later phase.

## Changing the dataset

Edit `scripts/accuracy-lab/generate_dataset_v1.py`, run it (`python
scripts/accuracy-lab/generate_dataset_v1.py`; two runs are byte-identical), review the
difference, then write a new baseline candidate. A label must follow the policy in the dataset
README, never veylog's output.
