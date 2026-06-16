# Quickstart

## Prerequisites

- Rust stable with edition 2024 support
- `curl` for the smoke test
- Optional: `claude`, `codex`, or `pi` CLIs if you want native harness wrappers

## Run From Source

```bash
git clone https://github.com/jtc268/OmniAgentRust.git
cd OmniAgentRust
make run
```

Open:

```text
http://127.0.0.1:6767
```

In another terminal:

```bash
make demo
```

## Install

```bash
./scripts/install.sh
```

Then:

```bash
omnigent server start --foreground
omni run examples/debby -p "Compare two launch plans"
```

## Docker

```bash
docker compose up --build
```

Open `http://127.0.0.1:6767`.

## Verify

```bash
make qa
```

For just the live server/API check:

```bash
./scripts/smoke.sh
```

