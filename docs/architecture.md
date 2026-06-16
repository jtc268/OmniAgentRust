# Architecture

Omnigent RS is split into small Rust modules:

```text
CLI -> Store -> Server routes -> Policy / Harness / Filesystem
                 |
                 +-> built-in HTML UI
```

## Modules

- `src/cli.rs`: Clap command tree and local/remote session operations
- `src/server.rs`: Axum router and HTTP handlers
- `src/store.rs`: in-memory state plus partitioned persistence
- `src/models.rs`: shared API/domain types
- `src/agent.rs`: YAML agent config parsing and harness aliasing
- `src/policy.rs`: allow/ask/deny policy evaluation
- `src/fs_api.rs`: workspace path-safe file operations
- `src/harness.rs`: async shell execution and native CLI detection
- `src/web.rs`: no-build HTML UI

## Runtime State

Default state lives under:

```text
~/.omnigent-rs/
  config.yaml
  daemon.json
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

The server keeps state in memory while running. Session-level metadata writes
are atomic JSON replacements; comments and events use append-only JSONL on the
hot path.

## Compatibility

The public HTTP shape follows the upstream Omnigent route families where this
rewrite has implemented behavior. Unsupported systems are kept visible in
`docs/parity.md` instead of being hidden behind vague claims.
