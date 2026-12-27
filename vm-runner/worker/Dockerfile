FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    chromium python3 python3-websocket fonts-liberation jq file zip \
    && rm -rf /var/lib/apt/lists/*
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    xvfb x11-xserver-utils dbus-x11 python3-xlib python3-pil fonts-dejavu-core \
    xfce4-session xfce4-panel xfce4-settings xfdesktop4 xfwm4 xfce4-terminal \
    thunar mousepad fonts-jetbrains-mono elementary-xfce-icon-theme librsvg2-common adwaita-icon-theme greybird-gtk-theme \
    && rm -rf /var/lib/apt/lists/* \
    && echo 'boots:x:10001:10001:Boots:/tmp:/bin/sh' >> /etc/passwd \
    && echo 'boots:x:10001:' >> /etc/group
COPY --chmod=0444 InstrumentSans.ttf /usr/local/share/fonts/InstrumentSans.ttf
COPY --chmod=0444 OFL.txt /usr/local/share/doc/instrument-sans/OFL.txt
RUN fc-cache -f
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && printf '%s\n' 'if [ -e /tmp/.boots-web ]; then' \
       '  CHROMIUM_FLAGS="$CHROMIUM_FLAGS --proxy-server=http://127.0.0.1:18080 --proxy-bypass-list=<-loopback> --disable-quic --disable-background-networking --disable-sync --no-first-run --disable-gpu --disable-dev-shm-usage"' \
       'fi' > /etc/chromium.d/boots
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends python3-gi gir1.2-gtk-3.0 gir1.2-wnck-3.0 nautilus \
    && rm -rf /var/lib/apt/lists/*
LABEL boots.desktop="10"
RUN sed -i 's|^Exec=xfce4-settings-manager$|Exec=python3 -I /opt/desktop.py settings|' /usr/share/applications/xfce-settings-manager.desktop
COPY --chmod=0444 appearance.py /opt/appearance.py
RUN python3 -I /opt/appearance.py
COPY --chmod=0444 boots.svg /opt/boots.svg
COPY --chmod=0444 desktop.py /opt/desktop.py
COPY --chmod=0444 guest.py /opt/guest.py
COPY --chmod=0444 bench.py /opt/bench.py
RUN apt-get update && apt-get install -y --no-install-recommends python3-psycopg2 \
    && rm -rf /var/lib/apt/lists/* \
    && echo 'boots-vault:x:10002:10002:Vault:/nonexistent:/usr/sbin/nologin' >> /etc/passwd \
    && echo 'boots-vault:x:10002:' >> /etc/group
COPY --chmod=0555 vault.py /usr/local/bin/boots-vault
ENV HOME=/tmp LANG=C.UTF-8

WORKDIR /work
USER 10001:10001
CMD ["sleep", "infinity"]
