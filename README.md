# bidscan — Rust

Bid deadline tracker for **Copper Consulting Agency** (Baton Rouge, LA).

A standard-library-only Rust CLI (no external crates, no crates.io
dependency, no network access). It reads bid listings, filters them by
status, source, and due-within-N-days, and prints a table plus summary
counts — sorted by due date, so the most urgent deadline is always on
top. This is a business tool, built to be used day-to-day against the
real bidding workflow, with sample data only as an offline fallback.

Why this exists: Copper Consulting Agency operates as a
prime-and-subcontractor middleman chasing small public purchases at
zero entry capital. Finding contracts and bids — and never missing a
chaseable deadline — is the objective this tool serves.

**Status: built and tested locally. NOT deployed.** There are no clients,
no past-performance claims, no testimonials, and no deployed links
associated with this tool. See `PROOF.md` for the actual terminal output
of the build, tests, and sample demo runs.

**Live repo:** `github.com/CopperConsulting/bidscan` — the Rust
component of the agency's bid-tool suite, under the Copper Consulting
organization. The hub that indexes the whole suite as one system is
`github.com/CopperConsulting/portfolio`. No personal account is used.

## What it does

- **Live mode (`--data PATH`)** — reads a bids file in the ops JSON
  shape: a JSON array of objects with `agency`, `due` (RFC3339),
  `file`, `id`, `kind`, `notes`, `status`, `title`, and optional
  `priority` (boolean). Parsed with a small hand-rolled
  standard-library-only JSON reader for this flat schema — no crates.
  Output is labelled `LIVE DATA` with the entry count. The due date
  used is the calendar date in the `due` timestamp as listed.
- **CSV mode (`--file PATH`)** — reads bid listings from CSV:
  `id,source,title,agency,status,due_date,estimated_value,category`
- **Sample mode (default)** — the bundled `data/sample-bids.csv`.
  Output is labelled `SAMPLE DATA`.
- `--status` — filter by status (case-insensitive). Sample data uses
  `open` / `closed` / `awarded`; live ops data uses `target` /
  `no-go` / `open` / `sub-only` / `closed-unknown`.
- `--source` — filter by source (CSV: `source` column; live JSON:
  `kind`, e.g. `lapac`, `services-sub`, `equipment-resell`).
- `--due-within N` — only bids due today through N days out (overdue bids excluded)
- `--as-of YYYY-MM-DD` — reference date for the due-window math (default: today, UTC)
- `--details` — also print each shown bid's file reference and notes
  (live mode), for bid-prep work
- Prints a table (ID, due date, days out, status, source, title, est. value)
  and a summary: total loaded, shown, counts by status, total estimated
  value of shown bids (live entries carry no listed value, shown as `—`),
  priority count (live entries flagged `priority` are marked `★`), and
  earliest due date among shown
- CSV parsing handles quoted fields containing commas and escaped quotes
- Dates are validated (including leap years) and converted with a
  dependency-free civil-date algorithm; `--due-within` boundaries are
  inclusive and covered by unit tests

## Live data vs. sample data

- **Live mode is the real mode.** `--data` points at a bids file in
  the ops JSON shape (e.g. the bundled `data/sample-bids.json`) and
  bidscan filters and tracks deadlines against those listings.
  The file is read by path only — it is **never copied** into this
  project. See `PROOF.md` for sample runs.
- **Sample data is only an offline fallback / demo mode.** The bundled
  `data/sample-bids.csv` is used when no `--data` or `--file` is given.
  Every row in it is invented sample data (IDs `SAMPLE-001` …
  `SAMPLE-010`); it contains no real bid numbers, no real clients, and
  no real awards.
- bidscan **never logs in to any portal, never fetches listings itself,
  and never submits a bid**. Submission always waits for the owner's
  explicit approval for that specific bid.

## Portal coverage (honest)

| Portal | How bidscan gets its bids |
| --- | --- |
| LaPAC (public, no login) | Live-capable via a `--data` bids file in the ops JSON shape |
| BidNet Direct (login required) | Only via an imported bids file in the ops JSON shape (`--data`); bidscan does not log in or fetch from BidNet Direct |
| BidExpress (login required) | Only via an imported bids file in the ops JSON shape (`--data`); bidscan does not log in or fetch from BidExpress |
| Source Louisiana / SupplierOne (login required) | Only via an imported bids file in the ops JSON shape (`--data`); bidscan does not log in or fetch from Source Louisiana |

In short: bidscan reads bid data you already have (a bids file
or a CSV export). It does not scrape, log in to, or submit to any
procurement portal.

## Run with Docker or Podman (recommended)

The same `Dockerfile` serves both engines — no compose file
(single-binary CLI), no secrets or keys in the image. Build once, run
anywhere:

```sh
# Docker
docker build -t bidscan .
docker run --rm bidscan --status open --due-within 7

# Podman
podman build -t bidscan .
podman run --rm bidscan --status open --due-within 7
```

`--status open --due-within 7` is the basic command: open bids due
within 7 days, against the bundled sample data (the container ships
`data/sample-bids.csv`).

Live mode: mount your bids file read-only and point `--data` at it
inside the container:

```sh
# Docker
docker run --rm -v $(pwd)/data/sample-bids.json:/data/bids.json:ro bidscan --data /data/bids.json --status target --due-within 7 --as-of 2026-12-06

# Podman
podman run --rm -v $(pwd)/data/sample-bids.json:/data/bids.json:ro bidscan --data /data/bids.json --status target --due-within 7 --as-of 2026-12-06
```

Image-build status: **not build-verified** — no Docker or Podman
engine is installed on the build machine (`which docker podman` finds
neither), so the image has not been built or run. See `PROOF.md`.

## Native install (alternative)

### Install Rust

Rust was not pre-installed on the build machine; it was installed with
rustup on 2026-12-06:

```sh
curl https://sh.rustup.rs -sSf | sh -s -- -y
source "$HOME/.cargo/env"
```

Verified toolchain: `rustc 1.100.1`, `cargo 1.100.1`.

## Build (native)

```sh
cd bidscan
cargo build
```

## Run (native)

```sh
# LIVE mode: target bids due within 7 days of 2026-12-06 (the sample-JSON demo in PROOF.md)
cargo run -- --data data/sample-bids.json --status target --due-within 7 --as-of 2026-12-06

# LIVE mode: open bids due within 14 days, with file references and notes
cargo run -- --data data/sample-bids.json --status open --due-within 14 --as-of 2026-12-06 --details

# LIVE mode: everything in the sample JSON file
cargo run -- --data data/sample-bids.json

# Sample mode (bundled invented data, all 10 rows)
cargo run --

# Sample mode: open bids due within 14 days of 2026-12-06
cargo run -- --status open --due-within 14 --as-of 2026-12-06

# CSV mode: a real bid export in the CSV format
cargo run -- --file live-bids.csv --status open --due-within 7

# Only LaPAC-kind listings (live) / LaPAC source (sample)
cargo run -- --data data/sample-bids.json --source lapac --status target

# Help
cargo run -- --help
```

Run from this directory: the default sample file is resolved as
`data/sample-bids.csv` relative to the working directory (with a
fallback relative to the executable). `--data` and `--file` cannot be
combined.

## Test (native)

```sh
cargo test
```

16 unit tests, covering date conversion/validation (including leap
years), RFC3339 due-date extraction, the hand-rolled JSON reader
(strings/escapes, bad entries, the full live ops shape), live-mode
filtering, the LIVE/SAMPLE banner labels, quoted CSV fields, bad
headers/rows, status/source filtering (case-insensitive), due-within
boundary inclusivity (0 and N in, N+1 and overdue out), status counts,
and due-date sorting.

## Files

| File | What it is |
| --- | --- |
| `Dockerfile` | Multi-stage container build (Rust build, minimal final image); serves Docker and Podman |
| `.dockerignore` | Keeps `target/` and `.git` out of the build context |
| `Cargo.toml` | Package manifest — no dependencies |
| `src/main.rs` | The whole program + unit tests (~1000 lines) |
| `data/sample-bids.csv` | Bundled invented sample data (demo/offline fallback only) |
| `data/sample-bids.json` | Bundled invented sample data in the bids-file JSON shape (for `--data` demos) |
| `PROOF.md` | Actual terminal output of `cargo build`, `cargo test`, sample-JSON `--data` runs, and sample CSV runs |
| `Cargo.lock` | Generated lockfile (no dependencies to lock) |

## License

Proprietary — Copyright (c) 2026 Copper Consulting Agency, all rights
reserved. See `LICENSE`. No use, copy, modification, or distribution
without prior written permission.
