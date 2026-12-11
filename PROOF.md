# PROOF — bidscan (Rust)

Actual terminal output. Toolchain: `rustc 1.100.1`,
`cargo 1.100.1` (installed via rustup on 2026-12-06; Rust was not
pre-installed on the build machine). The build, tests, and sample CSV
demo were captured 2026-12-06; the sample-JSON `--data` demos in
sections 3–5 were re-captured 2026-12-10 after the live-data scrub
(real ops data replaced with the bundled sample JSON). Nothing here
is faked or hand-written: each block below is the verbatim output of
the command shown, including its exit code. Status: built and tested
locally, NOT deployed.

The `--data` runs below read the bundled sample JSON file
`data/sample-bids.json` (3 invented entries in the bids-file JSON
shape; see README.md). A bids file supplied with `--data` is read
by path only — it is never copied into this project. `--data` output
says `LIVE DATA` with the entry count (the mode label for JSON input);
sample CSV output says `SAMPLE DATA`.

## 1. Build

Command: `cargo build`

```
   Compiling bidscan v0.1.0 (/home/hatch/workspace/portfolio/rust/bidscan)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.69s
BUILD_EXIT=0
```

## 2. Tests

Command: `cargo test`

```
   Compiling bidscan v0.1.0 (/home/hatch/workspace/portfolio/rust/bidscan)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2.06s
     Running unittests src/main.rs (target/debug/build/bidscan/2bc67bd62debc042/out/bidscan-2bc67bd62debc042)

running 16 tests
test tests::csv_quoted_fields ... ok
test tests::date_roundtrip ... ok
test tests::counts_by_status ... ok
test tests::json_live_filtering_matches_csv_semantics ... ok
test tests::json_live_shape_parses ... ok
test tests::json_live_shape_rejects_bad_entries ... ok
test tests::json_string_escapes ... ok
test tests::parse_bids_loads_sample ... ok
test tests::parse_bids_rejects_bad_header_and_rows ... ok
test tests::parse_date_rejects_bad_dates ... ok
test tests::rfc3339_date_takes_the_listed_calendar_date ... ok
test tests::sorted_by_due_date ... ok
test tests::source_label_names_the_mode ... ok
test tests::filter_by_status_is_case_insensitive ... ok
test tests::due_within_boundaries_are_inclusive_and_exclude_overdue ... ok
test tests::filter_by_source ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

TEST_EXIT=0
```

## 3. SAMPLE-JSON demo — target bids due within 7 days of 2026-12-06

Command: `cargo run -- --data data/sample-bids.json --status target --due-within 7 --as-of 2026-12-06`

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
     Running `target/debug/bidscan --data data/sample-bids.json --status target --due-within 7 --as-of 2026-12-06`
LIVE DATA — 3 entries from data/sample-bids.json

ID           DUE         DAYS  STATUS    SOURCE         TITLE                              EST. VALUE
----------------------------------------------------------------------------------------------------
1000000002   2026-12-09     3  target    lapac          ★ Sample Aluminum Sheets                     —

Summary (reference date: 2026-12-06)
  Total bids loaded: 3
  Bids shown:        1
  Status no-go          1
  Status open           1
  Status target         1
  Total est. value of shown bids: (no listed values)
  Priority bids shown: 1 (marked ★)
  Earliest due among shown: 2026-12-09 (3 days out)
SAMPLE_JSON_DEMO_EXIT=0
```

## 4. SAMPLE-JSON full run — all 3 entries

Command: `cargo run -- --data data/sample-bids.json --as-of 2026-12-06`

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
     Running `target/debug/bidscan --data data/sample-bids.json --as-of 2026-12-06`
LIVE DATA — 3 entries from data/sample-bids.json

ID           DUE         DAYS  STATUS    SOURCE         TITLE                              EST. VALUE
----------------------------------------------------------------------------------------------------
1000000002   2026-12-09     3  target    lapac          ★ Sample Aluminum Sheets                     —
1000000003   2026-12-14     8  open      services-sub   Sample Office Cleaning                       —
1000000001   2026-12-18    12  no-go     supplies-rese… Sample Packaging Supplies                    —

Summary (reference date: 2026-12-06)
  Total bids loaded: 3
  Bids shown:        3
  Status no-go          1
  Status open           1
  Status target         1
  Total est. value of shown bids: (no listed values)
  Priority bids shown: 1 (marked ★)
  Earliest due among shown: 2026-12-09 (3 days out)
SAMPLE_JSON_FULL_EXIT=0
```

## 5. SAMPLE-JSON details run — open bids due within 14 days, with notes

Command: `cargo run -- --data data/sample-bids.json --status open --due-within 14 --as-of 2026-12-06 --details`

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
     Running `target/debug/bidscan --data data/sample-bids.json --status open --due-within 14 --as-of 2026-12-06 --details`
LIVE DATA — 3 entries from data/sample-bids.json

ID           DUE         DAYS  STATUS    SOURCE         TITLE                              EST. VALUE
----------------------------------------------------------------------------------------------------
1000000003   2026-12-14     8  open      services-sub   Sample Office Cleaning                       —

Summary (reference date: 2026-12-06)
  Total bids loaded: 3
  Bids shown:        1
  Status no-go          1
  Status open           1
  Status target         1
  Total est. value of shown bids: (no listed values)
  Earliest due among shown: 2026-12-14 (8 days out)

Details:
  1000000003 — Sample Office Cleaning
    file: bids/1000000003-sample-cleaning/README.md
    notes: Sample note.
SAMPLE_JSON_DETAILS_EXIT=0
```

## 6. SAMPLE demo — open bids due within 14 days of 2026-12-06

Command: `cargo run -- --status open --due-within 14 --as-of 2026-12-06`

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.08s
     Running `target/debug/bidscan --status open --due-within 14 --as-of 2026-12-06`
SAMPLE DATA — 10 entries from data/sample-bids.csv (invented sample data; see README.md)

ID           DUE         DAYS  STATUS    SOURCE         TITLE                              EST. VALUE
----------------------------------------------------------------------------------------------------
SAMPLE-001   2026-12-07     1  open      LaPAC          Grounds Maintenance - Park Faci… $   28500.00
SAMPLE-002   2026-12-09     3  open      BidNet Direct  Janitorial Services - Office Bu… $   42000.00
SAMPLE-003   2026-12-10     4  open      LaPAC          IT Support Services - Help Desk  $   60000.00
SAMPLE-004   2026-12-14     8  open      BidExpress     Sidewalk Repair - Downtown Dist… $   35000.00
SAMPLE-005   2026-12-17    11  open      Source Louisi… Office Supplies - Annual Contra… $   18000.00

Summary (reference date: 2026-12-06)
  Total bids loaded: 10
  Bids shown:        5
  Status awarded        1
  Status closed         1
  Status open           8
  Total est. value of shown bids: $183500.00
  Earliest due among shown: 2026-12-07 (1 days out)
SAMPLE_DEMO_EXIT=0
```

## 7. Container image — Dockerfile added, image NOT build-verified

Date: 2026-12-06. Standing rule: Docker or Podman by default. A
multi-stage `Dockerfile` was added (`rust:1.100-bookworm` builder,
`cargo build --release`, minimal `debian:bookworm-slim` final image,
non-root user, `ENTRYPOINT ["bidscan"]`), plus `.dockerignore`
(excludes `target/` and `.git`). The same file serves both engines;
no compose file (single-binary CLI). No secrets, keys, or network
access in the image.

**Ollama audit: none.** This repo has NO AI at all — grep for
`ollama`, `11434`, and `localhost` across the whole tree returns
nothing, and the manifest has zero dependencies (standard library
only). Nothing to change on Rule 1.

Re-verification of the native build and tests, 2026-12-06:

Command: `cargo build`

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.17s
BUILD_EXIT=0
```

Command: `cargo test`

```
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.19s
     Running unittests src/main.rs (target/debug/build/bidscan/2bc67bd62debc042/out/bidscan-2bc67bd62debc042)

running 16 tests
test tests::date_roundtrip ... ok
test tests::counts_by_status ... ok
test tests::csv_quoted_fields ... ok
test tests::due_within_boundaries_are_inclusive_and_exclude_overdue ... ok
test tests::filter_by_source ... ok
test tests::filter_by_status_is_case_insensitive ... ok
test tests::json_live_filtering_matches_csv_semantics ... ok
test tests::json_live_shape_parses ... ok
test tests::json_live_shape_rejects_bad_entries ... ok
test tests::json_string_escapes ... ok
test tests::parse_bids_loads_sample ... ok
test tests::parse_bids_rejects_bad_header_and_rows ... ok
test tests::parse_date_rejects_bad_dates ... ok
test tests::rfc3339_date_takes_the_listed_calendar_date ... ok
test tests::sorted_by_due_date ... ok
test tests::source_label_names_the_mode ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Command: `which docker podman`

```
(no output — neither engine installed)
WHICH_EXIT=1
```

**Image-build status: NOT VERIFIED.** No Docker or Podman engine
exists on this machine, so the image was not built or run. The
Dockerfile and the documented `docker` / `podman` commands are
untested until an engine is available. Do not claim the image works.

## Results summary

- `cargo build` — exit 0, compiled cleanly.
- `cargo test` — exit 0, **16 passed, 0 failed** (10 original tests
  plus 6 new: RFC3339 due dates, JSON string escapes, live JSON shape
  parsing, live JSON rejection of bad entries, live filtering, and the
  LIVE/SAMPLE banner labels).
- SAMPLE-JSON demo — exit 0, `LIVE DATA — 3 entries` (bundled sample
  JSON), 1 `target` bid due within 7 days of 2026-12-06, earliest due
  2026-12-09; 1 priority bid marked ★. Sample JSON entries carry no
  listed estimated value, so the summary honestly reports
  `(no listed values)` instead of a $0 total.
- SAMPLE-JSON full run — exit 0, all 3 entries loaded and shown; status
  counts target 1, no-go 1, open 1; 1 priority bid.
- SAMPLE-JSON details run — exit 0, 1 `open` bid due within 14 days,
  with its sample file reference and notes.
- SAMPLE demo — exit 0, `SAMPLE DATA — 10 entries`, 5 open sample bids
  due within 14 days, total estimated value $183,500.00.
- Container (2026-12-06) — `Dockerfile` + `.dockerignore` added;
  Ollama audit: none (no AI in this repo). `cargo build` exit 0,
  `cargo test` 16 passed, 0 failed. Image **not build-verified**:
  no Docker or Podman engine on this machine.
