.PHONY: build run demo qa fmt check clippy test smoke bench install clean-state docker

PORT ?= 6767
HOST ?= 127.0.0.1

build:
	cargo build

run:
	cargo run --bin omnigent -- server start --foreground --host $(HOST) --port $(PORT)

demo:
	cargo run --bin omnigent -- run examples/debby -p "Compare two launch plans" --json

fmt:
	cargo fmt --check

check:
	cargo check

clippy:
	cargo clippy --all-targets -- -D warnings

test:
	cargo test

smoke:
	./scripts/smoke.sh

bench:
	./scripts/bench-store.sh

qa: fmt check clippy test smoke

install:
	./scripts/install.sh

clean-state:
	rm -rf "$${OMNIGENT_HOME:-$$HOME/.omnigent-rs}"

docker:
	docker compose up --build
