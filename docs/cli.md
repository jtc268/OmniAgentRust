# CLI Reference

Both binaries call the same Rust implementation:

```bash
omnigent --help
omni --help
```

## Server

```bash
omnigent server start --foreground
omnigent server start --host 127.0.0.1 --port 6767
omnigent server status
omnigent server stop
```

Foreground mode is best for development and logs. Background mode writes a
daemon record under `~/.omnigent-rs/daemon.json`.

## Sessions

```bash
omnigent run examples/debby -p "Compare two launch plans"
omnigent run examples/polly -p "Plan the release checklist"
omnigent resume
omnigent attach <session_id>
```

## Native Harness Wrappers

These commands create sessions by default. Use `--no-session` to call the
native CLI directly.

```bash
omnigent claude
omnigent codex
omnigent pi
omnigent codex --no-session -- --version
```

## Config

```bash
omnigent config list
omnigent config set default_server=http://127.0.0.1:6767
omnigent config unset default_server
omnigent setup
```

`setup` detects ambient provider environment variables and records references
without copying secret values into the repo.

