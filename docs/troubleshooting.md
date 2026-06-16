# Troubleshooting

## Port Already In Use

Run on another port:

```bash
PORT=6777 make run
```

Or:

```bash
omnigent server start --foreground --port 6777
```

## Reset Local State

```bash
make clean-state
```

Default state lives under `~/.omnigent-rs`.

## Native Harness Not Found

Wrapper commands need the underlying CLI:

```bash
command -v claude
command -v codex
command -v pi
```

You can still use the local harness without those tools:

```bash
omnigent run examples/debby -p "hello"
```

## Smoke Test Fails

Check the temporary server log printed by the failing command, then run:

```bash
cargo run --bin omnigent -- server start --foreground --port 6877
```

In another terminal:

```bash
curl -sS http://127.0.0.1:6877/health
```
