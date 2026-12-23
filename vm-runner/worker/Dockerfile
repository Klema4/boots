FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    chromium python3 python3-websocket fonts-liberation jq file zip \
    && rm -rf /var/lib/apt/lists/*
COPY --chmod=0444 guest.py /opt/guest.py
COPY --chmod=0444 bench.py /opt/bench.py
ENV HOME=/tmp LANG=C.UTF-8

WORKDIR /work
USER 10001:10001
CMD ["sleep", "infinity"]
