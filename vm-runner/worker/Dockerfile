FROM debian:bookworm-slim
LABEL org.opencontainers.image.source=https://github.com/Klema4/boots
LABEL org.opencontainers.image.description="Prebuilt sandbox computer worker image for Boots"
LABEL org.opencontainers.image.licenses=Apache-2.0
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates chromium python3 python3-websocket python3-psycopg2 fonts-liberation jq file zip \
    xvfb x11-xserver-utils dbus-x11 python3-xlib python3-pil fonts-dejavu-core \
    xfce4-session xfce4-panel xfce4-settings xfdesktop4 xfwm4 xfce4-terminal \
    thunar mousepad fonts-jetbrains-mono elementary-xfce-icon-theme librsvg2-common adwaita-icon-theme greybird-gtk-theme \
    python3-gi gir1.2-gtk-3.0 gir1.2-wnck-3.0 nautilus \
    && rm -rf /var/lib/apt/lists/* \
    && echo 'boots:x:10001:10001:Boots:/tmp:/bin/sh' >> /etc/passwd \
    && echo 'boots:x:10001:' >> /etc/group \
    && echo 'boots-vault:x:10002:10002:Vault:/nonexistent:/usr/sbin/nologin' >> /etc/passwd \
    && echo 'boots-vault:x:10002:' >> /etc/group \
    && printf '%s\n' 'if [ -e /tmp/.boots-web ]; then' \
       '  CHROMIUM_FLAGS="$CHROMIUM_FLAGS --proxy-server=http://127.0.0.1:18080 --proxy-bypass-list=<-loopback> --disable-quic --disable-background-networking --disable-sync --no-first-run --disable-gpu --disable-dev-shm-usage"' \
       'fi' > /etc/chromium.d/boots
COPY --chmod=0444 InstrumentSans.ttf /usr/local/share/fonts/InstrumentSans.ttf
COPY --chmod=0444 OFL.txt /usr/local/share/doc/instrument-sans/OFL.txt
RUN fc-cache -f
RUN sed -i 's|^Exec=xfce4-settings-manager$|Exec=python3 -I /opt/desktop.py settings|' /usr/share/applications/xfce4-settings-manager.desktop
COPY --chmod=0444 appearance.py /opt/appearance.py
RUN python3 -I /opt/appearance.py
COPY --chmod=0444 boots.svg /opt/boots.svg
COPY --chmod=0444 desktop.py /opt/desktop.py
COPY --chmod=0444 guest.py /opt/guest.py
COPY --chmod=0444 bench.py /opt/bench.py
COPY --chmod=0555 vault.py /usr/local/bin/boots-vault
ARG WORKER_SHA256=""
LABEL boots.desktop="10"
LABEL boots.worker.sha256="${WORKER_SHA256}"
ENV HOME=/tmp LANG=C.UTF-8

WORKDIR /work
USER 10001:10001
CMD ["sleep", "infinity"]
