# Parity Matrix

This project targets Omnigent-compatible behavior with a high-performance Rust
runtime. It should not claim complete 1:1 parity until the implementation and
QA matrix prove it.

## Implemented

| Upstream Surface | Rust Status |
| --- | --- |
| `omnigent` CLI name | Implemented |
| `omni` CLI alias | Implemented |
| local server | Implemented |
| browser UI | Implemented as Rust-rendered HTML |
| session create/list/get/update/delete | Implemented |
| comments and send-to-agent route | Implemented |
| session event storage | Implemented |
| SSE stream | Implemented as snapshot stream |
| agent YAML parsing | Implemented |
| sub-agent discovery | Implemented |
| harness alias normalization | Implemented |
| policy CRUD/evaluation | Implemented |
| built-in blast-radius policy | Implemented |
| host registry | Implemented |
| runner records | Implemented |
| workspace filesystem routes | Implemented |
| shell route | Implemented |
| terminal records | Implemented |
| file upload records | Implemented |
| session fork route | Implemented |
| local setup/config commands | Implemented |
| Docker run path | Implemented |
| CI | Implemented |

## Partially Implemented

| Upstream Surface | Rust Status |
| --- | --- |
| Claude/Codex/Pi native harnesses | Wrapper/detection exists; full protocol parity depends on installed CLIs |
| MCP proxy | Route exists; full protocol bridge is not complete |
| permission hooks | Policy decision path exists; upstream-specific hook semantics are partial |
| elicitations | Basic route shape exists; full lifecycle is partial |
| managed hosts | Host records exist; full remote host daemon behavior is partial |
| web UI | Usable local UI; not full React app parity |

## Not Yet Implemented

| Upstream Surface | Status |
| --- | --- |
| desktop app packaging | Not implemented |
| managed Modal/Daytona/E2B/CoreWeave sandboxes | Not implemented |
| Databricks deployment integration | Not implemented |
| full account/auth/OIDC flows | Not implemented |
| multi-user collaboration permissions | Not implemented beyond local placeholders |
| SDK packages | Not implemented |
| database migrations | Not needed for current store; no SQL backend |
| full upstream React feature set | Not implemented |

## Rule For Public Claims

Use this wording until the matrix is green:

> Omnigent-compatible Rust rewrite focused on local performance and core
> orchestration APIs.

Do not call it complete 1:1 parity until every row above is implemented and
covered by tests.

