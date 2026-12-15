# AGENTS.md — bidscan

Instructions for any agent, model, or person working in this repository.
Contact / owner of record: **Copper Consulting Agency** (Baton Rouge, LA).
Refer to the owner only as "Copper Consulting Agency" or "the owner" —
never put the owner's personal name (first or last) in any file, commit
message, issue, or pull request.

## Purpose

`bidscan` exists to help Copper Consulting Agency find and stay on top of
contracts and bids: it filters bid listings by status, source, and
due-within-N-days and prints them sorted by due date, so the most urgent
deadline is always on top. The agency operates as a prime-and-subcontractor
middleman — it wins small public purchases and subcontracts delivery — at
zero entry capital (no bid bonds, deposits, or paid registrations to
qualify). This tool supports that objective by making sure no chaseable
deadline is missed. It reads a bids file you already have; it never logs
in to a portal, fetches listings itself, or submits a bid.

## Build / run / test

Container (default):

```sh
docker build -t bidscan .
docker run --rm bidscan --status open --due-within 7
# Podman: same commands with `podman` in place of `docker`
```

Native (alternative, Rust via rustup):

```sh
cargo build
cargo run -- --data data/sample-bids.json --status target --due-within 7 --as-of 2026-12-06
cargo run --            # bundled synthetic sample data
cargo test
```

## Standing rules

- **Container-first.** Docker or Podman is the default way to build and
  run; the same `Dockerfile` serves both engines where one exists. Native
  toolchain commands are the alternative, not the default.
- **Live data first.** Live data is the real mode. Bundled sample /
  fixture data is synthetic only — an offline fallback and demo mode,
  clearly labeled. Never commit real bid data, real client data, secrets,
  keys, or credentials.
- **Rules-only AI by default.** Nothing defaults to a local model.
  Ollama is opt-in only — heavy warning: local models are very heavy and
  most computers cannot run them. Any AI output is a labeled draft for
  human review, never auto-submitted or auto-sent. No API key, signup, or
  spend is required to build, run, or test this repo.
- **Never act externally without owner approval.** This tool and its
  contributors must NEVER submit a bid, send an email, spend money, sign
  up for a paid service, deploy a contract, or execute a trade without
  the owner's explicit approval for that specific action.
- **No invented claims.** No invented past performance, clients, awards,
  deployments, insurance, registrations, certifications, test counts, or
  profit figures. State only what is verified, and label status honestly
  (for example "built and tested locally, not deployed") when that is
  the truth.
- **Scrub before pushing.** Grep the tree and the diff for the owner's
  personal name and for local filesystem paths; both must be zero.
  CopperConsulting organization only — never a personal account.

## Collaboration

- The private ops repository is the shared source of truth for the
  business; its `agents/README.md` is the collaboration protocol. Read
  it before starting shared work if you have access.
- Self-register there before working, keep to your own section, claim
  shared files before editing them, and log hand-offs so the next agent,
  model, or person can pick up cold.
- Keep changes scoped, commit with a clear message, and verify the
  pushed head and CI status before claiming work is done.

## License

Proprietary — Copyright (c) 2026 Copper Consulting Agency, all rights
reserved. See `LICENSE`. No use, copy, modification, or distribution
without prior written permission.
