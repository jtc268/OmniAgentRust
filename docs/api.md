# API Guide

The server listens on `http://127.0.0.1:6767` by default.

## Health

```bash
curl -sS http://127.0.0.1:6767/health
```

## Create A Session

```bash
curl -sS -X POST http://127.0.0.1:6767/v1/sessions \
  -H 'content-type: application/json' \
  -d '{
    "title": "demo",
    "agent_id": "local",
    "agent_name": "local",
    "harness": "local",
    "prompt": "hello"
  }'
```

## Send A Message

```bash
curl -sS -X POST http://127.0.0.1:6767/v1/sessions/<session_id>/comments/send \
  -H 'content-type: application/json' \
  -d '{"message":"second message"}'
```

## Stream A Session

```bash
curl -sS http://127.0.0.1:6767/v1/sessions/<session_id>/stream
```

The stream emits a snapshot of comments and events using server-sent events.

## Run A Shell Command

```bash
curl -sS -X POST \
  http://127.0.0.1:6767/v1/sessions/<session_id>/resources/environments/workspace/shell \
  -H 'content-type: application/json' \
  -d '{"command":"pwd"}'
```

Destructive commands matching the built-in blast-radius policy are denied.

## Filesystem

```bash
curl -sS \
  http://127.0.0.1:6767/v1/sessions/<session_id>/resources/environments/workspace/filesystem
```

Write a file:

```bash
curl -sS -X PUT \
  http://127.0.0.1:6767/v1/sessions/<session_id>/resources/environments/workspace/filesystem/tmp/demo.txt \
  -H 'content-type: application/json' \
  -d '{"content":"hello"}'
```

