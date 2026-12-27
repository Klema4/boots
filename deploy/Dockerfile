# Builds for amd64 and arm64 on either of them, without emulating the compiler.
FROM --platform=$BUILDPLATFORM rust:1-bookworm AS builder
ARG TARGETARCH
ARG BOOTS_VERSION
WORKDIR /app
# Picks the toolchain, which the target below has to be added to.
COPY rust-toolchain.toml .
RUN case "$TARGETARCH" in \
      amd64) echo x86_64-unknown-linux-gnu gcc-x86-64-linux-gnu libc6-dev-amd64-cross ;; \
      arm64) echo aarch64-unknown-linux-gnu gcc-aarch64-linux-gnu libc6-dev-arm64-cross ;; \
      *) echo "Boots runs on 64-bit amd64 and arm64, not on $TARGETARCH." >&2; exit 1 ;; \
    esac > /target \
    && read -r triple packages < /target \
    && if [ "$TARGETARCH" != "$(dpkg --print-architecture)" ]; then \
         apt-get update && apt-get install -y --no-install-recommends $packages; \
       fi \
    && rustup target add "$triple"
COPY . .
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
RUN read -r triple packages < /target \
    && if [ -z "$BOOTS_VERSION" ]; then unset BOOTS_VERSION; fi \
    && cargo build --locked --release --target "$triple" -p boots-server \
    && mv "target/$triple/release/boots-server" /boots-server

# Only the program, for a server without Docker: docker build --target binary --output .
FROM scratch AS binary
COPY --from=builder /boots-server /boots-server

FROM debian:bookworm-slim
LABEL org.opencontainers.image.source=https://github.com/Klema4/boots
LABEL org.opencontainers.image.description="Self-hosted server for Boots, your own AI bots"
LABEL org.opencontainers.image.licenses=Apache-2.0
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /var/lib/boots boots
COPY --from=builder /boots-server /usr/local/bin/boots-server
COPY config/models.toml /config/models.toml
COPY --chmod=755 deploy/boots-entrypoint.sh /usr/local/bin/boots-entrypoint.sh
ENV BOOTS_ENV_FILE=/etc/boots/secrets.env \
    BOOTS_DATA_DIR=/var/lib/boots \
    BOOTS_LISTEN=0.0.0.0:8080
VOLUME ["/etc/boots", "/var/lib/boots"]
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/boots-entrypoint.sh"]
CMD ["serve"]
