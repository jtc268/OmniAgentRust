# Omnigent RS

Omnigent RS is a Rust-first agent orchestration server and CLI inspired by
the public Omnigent project. It keeps the familiar `omnigent` and `omni`
command names, serves a local browser UI, stores sessions locally, loads
agent bundles from YAML, exposes Omnigent-style REST routes, and runs without
Python, Node, or a frontend build step.

The goal is simple: clone it, run one command, open the UI, and start testing
agent sessions.

## Fastest Start

```bash
git clone https://github.com/jtc268/OmniAgentRust.git
cd OmniAgentRust
make run
```

Open:

```text
http://127.0.0.1:6767
```

Create a session from another terminal:

```bash
make demo
```

Run the full local QA pass:

```bash
make qa
```

## Install Locally

```bash
./scripts/install.sh
```

By default this installs `omnigent` and `omni` into `~/.local/bin`.

Use a custom install directory:

```bash
PREFIX=/usr/local/bin ./scripts/install.sh
```

Then run:

```bash
omnigent server start --foreground
omni run examples/debby -p "Compare two launch plans"
```

## Run With Cargo

```bash
cargo run --bin omnigent -- server start --foreground
cargo run --bin omnigent -- run examples/debby -p "Compare two launch plans"
cargo run --bin omni -- server status
```

## Run With Docker

```bash
docker compose up --build
```

Open `http://127.0.0.1:6767`.

## What Is Implemented

| Area | Status |
| --- | --- |
| `omnigent` and `omni` binaries | Working |
| Local Axum server | Working |
| Browser UI served by Rust | Working |
| Partitioned JSON/JSONL session store | Working |
| Agent YAML bundle parsing | Working |
| Recursive sub-agent discovery | Working |
| Sessions, comments, events | Working |
| SSE session stream | Working |
| Policies and policy evaluation | Working |
| Built-in destructive-command deny rule | Working |
| Host and filesystem APIs | Working |
| Shell execution API | Working |
| File upload and terminal records | Working |
| Claude/Codex/Pi wrapper commands | Working when those CLIs are installed |
| Managed cloud sandboxes | Stubbed |
| Full upstream desktop app parity | Not implemented |

See [docs/parity.md](docs/parity.md) for the honest feature matrix.

## Common Commands

```bash
omnigent server start --foreground
omnigent server start
omnigent server status
omnigent server stop
omnigent run examples/debby -p "Think through pricing"
omnigent codex --no-session -- --version
omnigent config list
omnigent setup
```

Short alias:

```bash
omni run examples/polly -p "Plan the release checklist"
```

## Project Layout

```text
src/
  agent.rs      YAML agent bundle loading
  cli.rs        command-line interface
  server.rs     Axum HTTP routes
  store.rs      durable partitioned state
  policy.rs     policy evaluation
  fs_api.rs     workspace filesystem API
  harness.rs    local shell and native CLI wrappers
  web.rs        built-in HTML UI
examples/
  debby/        two-agent brainstorming example
  polly/        coding-orchestrator example
docs/           operator and developer docs
scripts/        install and smoke-test helpers
```

## Docs

- [Quickstart](docs/quickstart.md)
- [CLI Reference](docs/cli.md)
- [API Guide](docs/api.md)
- [Agent Bundles](docs/agents.md)
- [Architecture](docs/architecture.md)
- [Performance](docs/performance.md)
- [QA Checklist](docs/qa.md)
- [Parity Matrix](docs/parity.md)
- [Troubleshooting](docs/troubleshooting.md)

## API Example

```bash
curl -sS http://127.0.0.1:6767/health

curl -sS -X POST http://127.0.0.1:6767/v1/sessions \
  -H 'content-type: application/json' \
  -d '{"title":"demo","agent_id":"local","agent_name":"local","harness":"local","prompt":"hello"}'
```

## QA Status

The repository includes a local smoke script and a GitHub Actions workflow
template at `ci/github-actions.yml`.

```bash
make qa
./scripts/smoke.sh
make bench
```

The smoke test starts a temporary server, creates a session, sends a message,
checks SSE output, verifies the UI renders, and confirms the destructive shell
policy blocks `git reset --hard origin/main`.

## Performance Model

The default store uses partitioned persistence under `~/.omnigent-rs/state/`.
Hot writes update only the touched collection, for example:

- `sessions.json` for session metadata
- `comments/<session_id>.jsonl` for append-only chat comments
- `events/<session_id>.jsonl` for append-only event streams
- `policies.json`, `hosts.json`, `runners.json`, `terminals.json`, `files.json`

That avoids rewriting the entire application state on every comment or event.
See [docs/performance.md](docs/performance.md).

## Attribution

This project is a Rust rewrite inspired by
[`omnigent-ai/omnigent`](https://github.com/omnigent-ai/omnigent), which is
licensed under Apache License 2.0. See `NOTICE` and `LICENSE`.
