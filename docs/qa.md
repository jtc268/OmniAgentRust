# QA Checklist

Run everything:

```bash
make qa
```

That expands to:

```bash
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
./scripts/smoke.sh
```

## Smoke Test Coverage

`scripts/smoke.sh` verifies:

- server starts on an isolated `OMNIGENT_HOME`
- `GET /health`
- `GET /api/version`
- session creation
- message send
- SSE stream
- browser UI renders
- destructive shell policy denies `git reset --hard origin/main`

## Manual UI Check

```bash
make run
```

Open `http://127.0.0.1:6767`, create a session, send a message, and confirm
the session page updates.

## Performance Probe

```bash
make bench
```

The current probe writes 1,000 comments through the partitioned store hot path.
On the local QA run after the JSONL append-log upgrade, that completed in
461ms. Treat this as a quick regression signal, not a formal cross-machine
benchmark.
