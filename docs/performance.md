# Performance

The rewrite is designed around low-overhead local operation:

- one Rust process for CLI/server
- Axum and Tokio for async HTTP and shell execution
- no Python interpreter, Node runtime, or frontend build pipeline
- no database server required
- partitioned state persistence for hot writes

## Store Design

The first implementation wrote all state to one `state.json` file after every
mutation. That is simple but scales badly because a single new comment rewrites
sessions, comments, events, files, terminals, policies, runners, and hosts.

The current default store writes separate files:

```text
state/
  sessions.json
  comments/<session_id>.jsonl
  events/<session_id>.jsonl
  policies.json
  hosts.json
  runners.json
  terminals.json
  files.json
```

Hot-path examples:

- adding a comment updates `sessions.json` and appends one line each to
  `comments/<session_id>.jsonl` and `events/<session_id>.jsonl`
- adding an event updates `sessions.json` and appends one line to
  `events/<session_id>.jsonl`
- updating a policy writes only `policies.json`
- registering a host writes only `hosts.json`

Single-file `*.json` stores are still readable for compatibility and tests.
Legacy per-session array files are also readable, but the default CLI/server
path uses append-only JSONL for comments and events.

## Local Benchmark Probe

```bash
make bench
```

This runs the ignored Rust performance probe that writes 1,000 comments to one
session and prints elapsed time. It is not a formal benchmark suite, but it
exercises the hot path users will feel first.

The local QA run after the append-only JSONL change wrote 1,000 comments in
461ms on the development machine. Run `make bench` on your hardware for the
number that matters.

## Next Performance Targets

- append-only event/comment logs with periodic compaction
- streaming SSE tail mode instead of snapshot-only streams
- typed route-level pagination for large sessions
- optional embedded database backend for very large multi-user deployments
- criterion benchmarks for store and route latency
