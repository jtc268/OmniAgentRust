FROM rust:1-slim AS build

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY examples ./examples
RUN cargo build --release --bin omnigent --bin omni

FROM debian:stable-slim

RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates curl \
  && rm -rf /var/lib/apt/lists/*

COPY --from=build /app/target/release/omnigent /usr/local/bin/omnigent
COPY --from=build /app/target/release/omni /usr/local/bin/omni
COPY examples /app/examples

ENV OMNIGENT_HOME=/data
WORKDIR /app
EXPOSE 6767

CMD ["omnigent", "server", "start", "--foreground", "--host", "0.0.0.0", "--port", "6767"]

