# Agent Bundles

An agent bundle is a directory with a `config.yaml`.

```yaml
spec_version: 1
name: reviewer
description: Reviews a plan and returns concrete findings.
executor:
  type: omnigent
  config:
    harness: codex
prompt: |
  Review the task and return concise findings.
tools:
  agents: []
```

Run it:

```bash
omnigent run path/to/reviewer -p "Review this rollout plan"
```

## Sub-Agents

Sub-agents live under `agents/<name>/config.yaml`.

```text
my-agent/
  config.yaml
  agents/
    reviewer/
      config.yaml
    implementer/
      config.yaml
```

The loader recursively discovers these configs and stores the agent source path
in session metadata.

## Harness Names

Common aliases are normalized:

| Input | Canonical |
| --- | --- |
| `claude`, `claude-native`, `claude-code` | `claude-sdk` |
| `codex-native` | `codex` |
| `native-pi` | `pi` |
| `openai`, `openai-agents-sdk` | `openai-agents` |
| `shell`, `echo` | `local` |

