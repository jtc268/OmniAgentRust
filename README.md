# Omnigent RS

Omnigent RS is a Rust-first rewrite of the public Omnigent agent orchestration
surface. It keeps the familiar `omnigent` and `omni` command names, a local
HTTP API, session state, agent YAML parsing, policy checks, host/filesystem
resources, terminal execution, and a small browser UI served directly from
Rust.

This repository does not vendor the original Python backend or React web app.
The implementation is Rust code plus data/docs examples.

## What Works

- `omnigent` and `omni` binaries
- `omnigent server start|serve|status|stop`
- `omnigent run [agent-or-path] -p "message"`
- native wrapper commands: `omnigent claude`, `omnigent codex`, `omnigent pi`
- local session store in `~/.omnigent-rs/state.json`
- YAML agent bundle loading with recursive `agents/*/config.yaml` discovery
- Axum server on `http://127.0.0.1:6767`
- REST routes for sessions, comments, events, policies, hosts, runners,
  filesystem resources, shell execution, files, terminals, forks, and streams
- policy evaluator with a built-in destructive-command deny rule
- no Node, Python, or frontend build step

## Quick Start

```bash
cargo build
cargo run --bin omnigent -- server start
cargo run --bin omnigent -- run examples/debby -p "Compare two launch plans"
```

Open the UI:

```text
http://127.0.0.1:6767
```

Run the server in the foreground:

```bash
cargo run --bin omnigent -- server start --foreground
```

Run a native harness command without creating a session:

```bash
cargo run --bin omnigent -- codex --no-session -- --version
```

## Agent Bundles

Agent bundles are directories with a `config.yaml`:

```yaml
spec_version: 1
name: reviewer
executor:
  type: omnigent
  config:
    harness: codex
prompt: |
  Review the task and return concrete findings.
tools:
  agents: []
```

Sub-agents live in `agents/<name>/config.yaml` and are discovered recursively.

## API

The Rust server exposes the main Omnigent-style route families:

- `GET /health`
- `GET /api/version`
- `GET /v1/agents`
- `GET /v1/hosts`
- `GET|POST /v1/sessions`
- `GET|POST /v1/sessions/{session_id}/comments`
- `POST /v1/sessions/{session_id}/comments/send`
- `GET /v1/sessions/{session_id}/stream`
- `GET|POST /v1/policies`
- `POST /v1/sessions/{session_id}/resources/environments/workspace/shell`
- `GET|PUT|PATCH|DELETE /v1/sessions/{session_id}/resources/environments/workspace/filesystem/{path}`

The implementation favors compatible JSON shapes and practical local behavior
over a line-for-line port of the original internals.

## Attribution

This project was created as a Rust rewrite inspired by
`omnigent-ai/omnigent`, which is licensed under Apache License 2.0. See
`NOTICE` and `LICENSE`.
