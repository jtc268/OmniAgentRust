#!/usr/bin/env sh
set -eu

PORT="${PORT:-6877}"
HOST="${HOST:-127.0.0.1}"
BASE_URL="http://$HOST:$PORT"
TMP_HOME="$(mktemp -d)"
LOG_FILE="$TMP_HOME/server.log"

cleanup() {
  if [ -n "${SERVER_PID:-}" ] && kill -0 "$SERVER_PID" 2>/dev/null; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -rf "$TMP_HOME"
}
trap cleanup EXIT INT TERM

echo "Building omnigent..."
cargo build --bin omnigent

echo "Starting server on $BASE_URL ..."
OMNIGENT_HOME="$TMP_HOME" cargo run --quiet --bin omnigent -- \
  server start --foreground --host "$HOST" --port "$PORT" >"$LOG_FILE" 2>&1 &
SERVER_PID="$!"

for _ in 1 2 3 4 5 6 7 8 9 10; do
  if curl -fsS "$BASE_URL/health" >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

curl -fsS "$BASE_URL/health" | grep -q '"ok"'
curl -fsS "$BASE_URL/api/version" | grep -q '"rust"'

SESSION_JSON="$(curl -fsS -X POST "$BASE_URL/v1/sessions" \
  -H 'content-type: application/json' \
  -d '{"title":"smoke","agent_id":"local","agent_name":"local","harness":"local","prompt":"hello"}')"
SESSION_ID="$(printf '%s' "$SESSION_JSON" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')"

if [ -z "$SESSION_ID" ]; then
  echo "Could not parse session id from: $SESSION_JSON" >&2
  exit 1
fi

curl -fsS -X POST "$BASE_URL/v1/sessions/$SESSION_ID/comments/send" \
  -H 'content-type: application/json' \
  -d '{"message":"second message"}' | grep -q '"assistant"'

curl -fsS "$BASE_URL/v1/sessions/$SESSION_ID/stream" | grep -q 'event: ready'
curl -fsS "$BASE_URL/" | grep -q 'Omnigent RS'

DENIED="$(curl -fsS -X POST "$BASE_URL/v1/sessions/$SESSION_ID/resources/environments/workspace/shell" \
  -H 'content-type: application/json' \
  -d '{"command":"git reset --hard origin/main"}')"
printf '%s' "$DENIED" | grep -q '"allowed":false'

echo "Smoke test passed for $BASE_URL"

