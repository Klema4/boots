FROM rust:1-bookworm AS builder
WORKDIR /app
RUN apt-get update && apt-get install -y clang llvm-dev libclang-dev pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY . .
RUN cargo build --release -p boots-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/boots-server /usr/local/bin/boots-server
COPY config/models.toml /config/models.toml
COPY deploy/boots-entrypoint.sh /usr/local/bin/boots-entrypoint.sh
RUN chmod +x /usr/local/bin/boots-entrypoint.sh
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/boots-entrypoint.sh"]