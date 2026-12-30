# Server

The [quick start](../README.md#1-start-the-server) is enough for most people. This page has the details.

- [What you need](#what-you-need)
- [Your own domain](#your-own-domain)
- [Your own proxy](#your-own-proxy)
- [Raspberry Pi and home servers](#raspberry-pi-and-home-servers)
- [Reach a server at home from outside](#reach-a-server-at-home-from-outside)
- [Settings](#settings)
- [Updates](#updates)
- [Backups](#backups)
- [Docker Compose by hand](#docker-compose-by-hand)
- [Without Docker](#without-docker)
- [Problems](#problems)

## What you need

- 64-bit Linux on an Intel, AMD or ARM processor. The 32-bit Raspberry Pi OS does not work. macOS works too, with Docker Desktop.
- About 200 MB of disk space for the server. It takes about 10 MB of memory, Docker itself takes more.
- Models run elsewhere, so the machine needs no graphics card.

## Your own domain

1. Create a DNS record of type A for a name like `boots.example.com` with the public IPv4 address of the server. Add AAAA only if IPv6 works there.
2. Open ports 80 and 443 in the firewall. Many VPS providers have one in their web console too.
3. Run the installer, choose **My own domain** and enter the name.

[Caddy](https://caddyserver.com/docs/automatic-https) gets the certificate and renews it. If the name does not work yet when the installer ends, fix the DNS record or the firewall. Nothing has to be installed again.

## Your own proxy

If Apache, nginx or another proxy already serves sites on this machine, choose **My own proxy**. Enter the address your devices will use, such as `https://boots.example.com`. Boots listens on the loopback address and leaves the existing web server in place.

Forward the whole site to the address printed by the installer. Both `/v1/live` and `/v1/sessions/…/desktop` need WebSockets and the `Authorization` header. Let chat replies stream through without buffering.

For [Apache 2.4.47 or newer](https://httpd.apache.org/docs/2.4/mod/mod_proxy.html#upgrading), enable `proxy`, `proxy_http` and `headers`. Put these directives in the HTTPS virtual host for the Boots subdomain. Replace `18080` with the port the installer printed.

```apache
ProxyRequests Off
ProxyPreserveHost On
RequestHeader set X-Forwarded-Proto "https"
ProxyPass / http://127.0.0.1:18080/ upgrade=websocket timeout=600
ProxyPassReverse / http://127.0.0.1:18080/
```

On Debian or Ubuntu, run `sudo apache2ctl configtest && sudo systemctl reload apache2`. For [Cloudflare Tunnel](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/), use the same local address as the tunnel's HTTP service.

Run `~/boots/boots check` to test the local server and the address your devices use. If the local check passes but the public address returns 404 or a different website, check the domain and the proxy destination. Visit `https://boots.example.com/v1/info` on your phone using your own domain. Once it shows `boots-server`, run `~/boots/boots pair` for a fresh code.

## Raspberry Pi and home servers

Install the 64-bit Raspberry Pi OS (Lite is enough), connect over SSH and run the installer with **Home network**.

The address contains the IP of the machine. Reserve it in your router, usually under DHCP, so it does not change. If it did change, put the new one in `~/boots/.env`, run `~/boots/boots restart` and connect your devices again.

Traffic in this mode is not encrypted. Use it only in a network you trust and never forward its port from the internet.

## Reach a server at home from outside

The simplest way is [Tailscale](https://tailscale.com), a private network between your devices:

1. Install Tailscale on the server and on your phone or computer.
2. On the server, run `tailscale ip -4`.
3. In `~/boots/.env`, set `BOOTS_PUBLIC_URL=http://` followed by that address and `:8080`. Run `~/boots/boots restart` and `~/boots/boots pair`.

Tailscale encrypts the connection, so this is safe without HTTPS.

With a domain, you can also [use your own proxy or a tunnel](#your-own-proxy).

## Settings

They are in `.env` in the folder of the server. After a change, run `./boots restart`.

| Setting | Meaning |
| --- | --- |
| `BOOTS_PUBLIC_URL` | The address your devices use. Pairing codes contain it |
| `OPENROUTER_API_KEY` | Pays for the answers. Empty means test replies |
| `BOOTS_BIND` | `127.0.0.1` for this machine only, `0.0.0.0` for the whole network |
| `BOOTS_PORT` | Defaults to `8080`. On first install, if that port is in use, Boots tries `18080` through `18089`. An explicit port stays fixed |
| `COMPOSE_PROFILES` | `https` runs Caddy for the domain in `BOOTS_DOMAIN` |
| `BOOTS_VERSION` | `latest`, or a version such as `1.2.0` to stay on |
| `BOOTS_ALLOW_REGISTRATION` | Initial value of **Public registration**. Defaults to `false`. Once an admin changes the [switch in Server access](people.md#let-someone-in), the saved choice takes precedence across restarts |
| `BOOTS_JOIN_PASSWORD` | Optional password of at least 16 bytes for public registration. Without it, anyone who can reach the server can register while the switch is on. Invitations work in either mode |

Models are chosen in the desktop app, **Settings → Models**. The defaults are in [`config/models.toml`](../config/models.toml).

### Install without questions

```bash
curl -fsSL https://github.com/Klema4/boots/releases/latest/download/install.sh |
  BOOTS_MODE=domain BOOTS_DOMAIN=boots.example.com OPENROUTER_API_KEY=… bash
```

`BOOTS_MODE` is `home`, `domain` or `proxy` (which needs `BOOTS_PUBLIC_URL`). `BOOTS_DIR` changes the folder.

## Updates

Starting with 0.2.6, the server checks GitHub Releases at startup and every six hours. A newer stable version appears in the server log and in Boots Desktop for administrators. The check never installs software or restarts the server.

For the standard installation, run the command below on the server. Use `/opt/boots/boots update` if you installed as root. If you pinned `BOOTS_VERSION` in the installation's `.env`, change it to the desired version first. For a standalone binary, see [Without Docker](#without-docker).

```bash
~/boots/boots update
```

The database is updated by itself when the new version starts. An older version may not understand it afterwards, so make a backup first if you might want to go back.

To update every night, run `crontab -e` and add:

```
0 4 * * * $HOME/boots/boots update
```

If your account needs `sudo` for Docker, use `sudo crontab -e` and write the whole path.

## Backups

```bash
~/boots/boots backup                    # boots-2026-01-31-120000.tar.gz
~/boots/boots restore boots-….tar.gz    # replaces everything on this server
```

The server stops for a few seconds, so the copy is complete. The file contains chats, connector tokens, your device signing key and the [Vault](vault.md) private key. Encrypt it before storing it. Back up a custom `BOOTS_VAULT_KEY_FILE` outside the Docker volumes separately.

To move to another machine, install Boots there, then restore the backup. Devices keep working if the address stays the same.

## Docker Compose by hand

```bash
mkdir boots && cd boots
curl -fsSLO https://github.com/Klema4/boots/releases/latest/download/docker-compose.yml
cat > .env <<'EOF'
BOOTS_PUBLIC_URL=https://boots.example.com
BOOTS_DOMAIN=boots.example.com
COMPOSE_PROFILES=https
OPENROUTER_API_KEY=
EOF
docker compose up -d
docker compose exec -u boots boots-server boots-server pair
```

Images are at `ghcr.io/klema4/boots-server`, for `amd64` and `arm64`. Tags are versions such as `1.2.0`, and `latest`.

## Without Docker

For Debian 12, Ubuntu 24.04 and newer, on `amd64` or `arm64`:

```bash
arch=$(dpkg --print-architecture)
curl -fsSL "https://github.com/Klema4/boots/releases/latest/download/boots-server-linux-$arch.tar.gz" | tar xz
cd "boots-server-$arch"

sudo useradd --system --home-dir /var/lib/boots boots
sudo install -m 755 boots-server /usr/local/bin/
sudo install -d -o boots -g boots -m 700 /etc/boots /var/lib/boots
sudo -u boots boots-server setup --env-file /etc/boots/secrets.env --data-dir /var/lib/boots

sudo cp boots-server.service.example /etc/systemd/system/boots-server.service
sudo systemctl enable --now boots-server
sudo -u boots boots-server pair
```

It listens on `127.0.0.1:8080`, so put a proxy with HTTPS in front of it, or set `BOOTS_LISTEN=0.0.0.0:8080` in `/etc/boots/secrets.env` for a home network. To update, replace `/usr/local/bin/boots-server` and restart the service.

## Problems

**No pairing code appeared.** The installer waits to show a code until the configured address responds as Boots. Run `~/boots/boots check` to see which address needs attention. If your server cannot reach its own domain, check `/v1/info` from your device instead.

**The code does not work.** It works once and for 15 minutes. Get a new one with `~/boots/boots pair`. Never run the setup again on a server with data.

**The phone cannot connect at home.** The phone must be on the same network, not on mobile data or a guest Wi‑Fi. Open the address of the server with `/health` at the end in the browser of the phone. It should say `ok`. If not, a firewall on the server blocks port 8080.

**HTTPS does not work.** Run `~/boots/boots logs caddy`. Usually the DNS record points elsewhere or ports 80 and 443 are closed or used by another program.

**Bots repeat what I write or send test replies.** The key is missing. Set `OPENROUTER_API_KEY` in `~/boots/.env` and run `~/boots/boots restart`.

**Another account needs a code and nobody is signed in.** On the server:

```bash
cd ~/boots
docker compose exec -u boots boots-server boots-server accounts
docker compose exec -u boots boots-server boots-server accounts --device-code ACCOUNT_ID
```

**Something else.** `~/boots/boots logs` shows the messages of the server. Remove anything private before you put them in an [issue](https://github.com/Klema4/boots/issues).
