#!/usr/bin/env bash
# Installs the Boots server with Docker and looks after it later.
#
#   curl -fsSL https://github.com/Klema4/boots/releases/latest/download/install.sh | bash
#
# It keeps a copy of itself in the folder of the server, so afterwards:
#
#   ~/boots/boots update      get the newest version
#   ~/boots/boots help        everything else
#
# To install without questions, set BOOTS_MODE to home, domain or proxy. Mode domain also
# needs BOOTS_DOMAIN and mode proxy BOOTS_PUBLIC_URL. OPENROUTER_API_KEY, BOOTS_DIR,
# BOOTS_PORT and BOOTS_VERSION are optional.
set -euo pipefail

REPO="https://github.com/Klema4/boots"

bold() { printf '\033[1m%s\033[0m\n' "$*"; }
say() { printf '  %s\n' "$*"; }
fail() {
  printf '\n\033[31m  %s\033[0m\n\n' "$*" >&2
  exit 1
}

# Questions go to the terminal, because with "curl | bash" the input is this script.
interactive() { [[ -z "${BOOTS_MODE:-}" ]] && { : </dev/tty; } 2>/dev/null; }
ask() { # ask QUESTION DEFAULT
  local answer
  printf '  %s' "$1" >/dev/tty
  read -r answer </dev/tty || true
  printf '%s' "${answer:-$2}"
}
ask_secret() {
  local answer
  printf '  %s' "$1" >/dev/tty
  read -rs answer </dev/tty || true
  printf '\n' >/dev/tty
  printf '%s' "$answer"
}
root() { if [[ "$(id -u)" == 0 ]]; then "$@"; else sudo "$@"; fi; }

setting() { sed -n "s/^$1=//p" .env | tail -n 1; }

download() { # download FILE TO
  local version from
  version="$(setting BOOTS_VERSION)"
  case "${version:-latest}" in
    latest) from="$REPO/releases/latest/download" ;;
    *) from="$REPO/releases/download/v$version" ;;
  esac
  from="${BOOTS_SOURCE:-$from}"
  curl -fsSL --retry 3 "$from/$1" -o "$2.new" || fail "Cannot download $from/$1"
  mv "$2.new" "$2"
}

# ---- Requirements ----------------------------------------------------------------------------

check_machine() {
  case "$(uname -m)" in
    x86_64 | amd64 | aarch64 | arm64) ;;
    *) fail "Boots needs a 64-bit system, this one is $(uname -m). On a Raspberry Pi 3 or newer, install the 64-bit Raspberry Pi OS." ;;
  esac
  # Raspberry Pi OS can run a 64-bit kernel with 32-bit programs, and Docker is then 32-bit too.
  if [[ "$(getconf LONG_BIT 2>/dev/null || echo 64)" != 64 ]]; then
    fail "This is a 32-bit system on a 64-bit processor. Install the 64-bit Raspberry Pi OS."
  fi
}

DOCKER=(docker)
find_docker() {
  command -v docker >/dev/null 2>&1 || return 1
  if ! docker info >/dev/null 2>&1; then
    # Right after installing Docker the user is not in its group yet.
    if [[ "$(id -u)" != 0 ]] && command -v sudo >/dev/null 2>&1 && sudo docker info >/dev/null 2>&1; then
      DOCKER=(sudo docker)
    else
      fail "Docker is installed but does not run. Start it and try again."
    fi
  fi
  "${DOCKER[@]}" compose version >/dev/null 2>&1 ||
    fail "Docker Compose is missing. Install the docker-compose-plugin package and try again."
}

install_docker() {
  [[ "$(uname -s)" == Linux ]] || fail "Install Docker Desktop from https://docker.com and try again."
  say "Boots runs in Docker, which is not installed here."
  if interactive; then
    [[ "$(ask 'Install it now with the official script from get.docker.com? [Y/n] ' y)" == [Yy]* ]] ||
      fail "Install Docker (https://docs.docker.com/engine/install/) and run this again."
  fi
  local script
  script="$(mktemp)"
  curl -fsSL https://get.docker.com -o "$script"
  root sh "$script" || fail "Docker could not be installed. See https://docs.docker.com/engine/install/"
  rm -f "$script"
  find_docker || fail "Docker did not start. Restart this machine and try again."
}

# ---- Settings --------------------------------------------------------------------------------

local_address() {
  local address=""
  if command -v ip >/dev/null 2>&1; then
    address="$(ip -4 route get 1.1.1.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p' | head -n 1)"
  elif command -v ipconfig >/dev/null 2>&1; then
    address="$(ipconfig getifaddr en0 2>/dev/null || ipconfig getifaddr en1 2>/dev/null || true)"
  fi
  printf '%s' "${address:-localhost}"
}

# Check local listeners without connecting to any of them. Docker still makes
# the final bind decision, including on machines without ss or lsof.
port_busy() {
  local port="$1" protocol="${2:-tcp}"
  if command -v ss >/dev/null 2>&1; then
    [[ -n "$(ss -H -ln"${protocol:0:1}" "sport = :$port" 2>/dev/null)" ]]
  elif command -v lsof >/dev/null 2>&1; then
    if [[ "$protocol" == tcp ]]; then
      lsof -nP -iTCP:"$port" -sTCP:LISTEN >/dev/null 2>&1
    else
      lsof -nP -iUDP:"$port" -Fn 2>/dev/null | grep -Eq "^n.*:${port}$"
    fi
  else
    return 1
  fi
}

server_port() {
  local current="" port="${BOOTS_PORT:-8080}"
  [[ "$port" =~ ^[1-9][0-9]{0,4}$ && "$port" -le 65535 ]] ||
    fail "BOOTS_PORT must be a number from 1 to 65535."
  # A previous attempt can leave Boots running if Caddy failed to start.
  if [[ -f docker-compose.yml ]]; then
    current="$(compose port boots-server 8080 2>/dev/null || true)"
  fi
  if [[ "$current" == *":$port" ]] || ! port_busy "$port"; then
    echo "$port"
    return
  fi
  [[ -z "${BOOTS_PORT:-}" ]] || fail "Port $port is in use. Choose a different BOOTS_PORT."
  for port in {18080..18089}; do
    if [[ "$current" == *":$port" ]] || ! port_busy "$port"; then
      say "Port 8080 is in use. Boots will use port $port." >&2
      echo "$port"
      return
    fi
  done
  fail "Ports 8080 and 18080–18089 are in use. Set BOOTS_PORT to a free port."
}

configure() {
  local mode="${BOOTS_MODE:-}" domain="${BOOTS_DOMAIN:-}" key="${OPENROUTER_API_KEY:-}"
  local version="${BOOTS_VERSION:-latest}" url="${BOOTS_PUBLIC_URL:-}" bind=127.0.0.1 profiles="" address port
  local busy="" default=1
  port="$(server_port)"
  address="$(local_address)"

  if [[ -z "$mode" || "$mode" == domain ]]; then
    if [[ "$port" == 80 ]] || port_busy 80; then busy="TCP 80"
    elif [[ "$port" == 443 ]] || port_busy 443; then busy="TCP 443"
    elif port_busy 443 udp; then busy="UDP 443"
    fi
  fi

  if [[ -z "$mode" ]]; then
    interactive || fail "There is no terminal to ask in. Set BOOTS_MODE to home, domain or proxy."
    {
      echo
      bold "  How will your phone and computer reach this server?"
      echo
      say "1) Home network      Unencrypted HTTP on all interfaces. Only for a trusted LAN."
      say "                     http://$address:$port"
      if [[ -n "$busy" ]]; then
        say "2) My own domain     Caddy cannot start because $busy is in use."
        default=3
      else
        say "2) My own domain     A VPS with a domain. HTTPS is set up for you."
      fi
      say "3) My own proxy      Apache, nginx, Cloudflare Tunnel or another proxy."
      echo
    } >/dev/tty
    case "$(ask "Choose 1, 2 or 3 [$default]: " "$default")" in
      1) mode=home ;;
      2) mode=domain ;;
      3) mode=proxy ;;
      *) fail "Choose 1, 2 or 3." ;;
    esac
  fi

  if [[ "$mode" == domain && -n "$busy" ]]; then
    if interactive && [[ "$(ask "$busy is in use. Use your own proxy instead? [Y/n] " y)" == [Yy]* ]]; then
      mode=proxy
    else
      fail "Caddy needs $busy. For an existing web server, use BOOTS_MODE=proxy and BOOTS_PUBLIC_URL=https://your-domain."
    fi
  fi

  case "$mode" in
    home)
      url="http://$address:$port"
      bind=0.0.0.0
      ;;
    domain)
      if [[ -z "$domain" ]] && interactive; then
        domain="$(ask 'Domain, for example boots.example.com: ' '')"
      fi
      domain="${domain#http*://}"
      domain="${domain%%/*}"
      [[ "$domain" =~ ^[A-Za-z0-9.-]+\.[A-Za-z0-9-]+$ ]] || fail "BOOTS_DOMAIN must be a domain like boots.example.com, not \"$domain\"."
      url="https://$domain"
      profiles=https
      ;;
    proxy)
      say "Point your proxy at http://127.0.0.1:$port and enable WebSockets."
      if [[ -z "$url" ]] && interactive; then
        url="$(ask 'Public address, for example https://boots.example.com: ' '')"
      fi
      url="${url%/}"
      [[ "$url" =~ ^https?://[A-Za-z0-9.:_-]+$ ]] || fail "BOOTS_PUBLIC_URL must look like https://boots.example.com."
      ;;
    *) fail "BOOTS_MODE must be home, domain or proxy." ;;
  esac

  if [[ -z "$key" ]] && interactive; then
    {
      echo
      bold "  Which model should answer?"
      echo
      say "The server uses OpenRouter. Create a key at https://openrouter.ai/keys"
      say "Without a key it only sends test replies. You can add one later."
      echo
    } >/dev/tty
    key="$(ask_secret 'OpenRouter API key (hidden, Enter to skip): ')"
  fi
  [[ "$key" =~ ^[A-Za-z0-9_-]*$ ]] || fail "The API key contains characters that do not belong there."

  (
    umask 077
    cat >.env <<EOF
# Settings of Boots. After a change run: ./boots restart
BOOTS_PUBLIC_URL=$url
BOOTS_DOMAIN=$domain
COMPOSE_PROFILES=$profiles
# 0.0.0.0 opens the port to the network, 127.0.0.1 only to this machine.
BOOTS_BIND=$bind
BOOTS_PORT=$port
OPENROUTER_API_KEY=$key
# latest, or a version to stay on
BOOTS_VERSION=${version#v}
EOF
    if [[ -n "${BOOTS_IMAGE:-}" ]]; then echo "BOOTS_IMAGE=$BOOTS_IMAGE" >>.env; fi
  )
}

# ---- Running ---------------------------------------------------------------------------------

compose() {
  # The shell must not override what .env says.
  env -u BOOTS_PUBLIC_URL -u BOOTS_DOMAIN -u BOOTS_PORT -u BOOTS_BIND -u BOOTS_VERSION -u BOOTS_IMAGE \
    -u OPENROUTER_API_KEY "${DOCKER[@]}" compose --project-directory "$PWD" -f docker-compose.yml "$@"
}

local_url() {
  local port
  port="$(setting BOOTS_PORT)"
  echo "http://127.0.0.1:${port:-8080}"
}

wait_until_ready() {
  local target
  target="$(local_url)"
  for _ in $(seq 60); do
    [[ "$(curl -qfsS -m 2 "$target/health" 2>/dev/null)" == ok ]] && return
    sleep 1
  done
  compose logs --tail 30 boots-server >&2 || true
  fail "The server did not start. Its last messages are above."
}

# A default web site can return HTTP 200 on /health. Check the public Boots
# endpoint before showing a pairing code. Never send credentials in this probe.
probe() {
  local result status body
  result="$(curl -qgs --proto '=http,https' -m 4 --max-filesize 16384 -w '\n%{http_code}' "$1/v1/info")" || {
    echo "Could not reach $1/v1/info. Check DNS, connectivity and the certificate."
    return 1
  }
  status="${result##*$'\n'}"
  body="${result%$'\n'*}"
  if [[ "$status" != 200 ]]; then
    echo "$1/v1/info returned HTTP $status."
    return 1
  fi
  if ! grep -Eq '^[[:space:]]*\{.*"name"[[:space:]]*:[[:space:]]*"boots-server"' <<<"$body"; then
    echo "$1/v1/info responded, but it did not identify itself as Boots."
    return 1
  fi
}

check_address() {
  local url target caddy error deadline=0
  url="$(setting BOOTS_PUBLIC_URL)"
  target="$(local_url)"
  caddy="$(setting COMPOSE_PROFILES)"
  if [[ "${1:-}" == wait && "$caddy" == https ]]; then
    say "Waiting for HTTPS at $url…"
    deadline=$((SECONDS + 90))
  fi
  until error="$(probe "$url")"; do
    if (( SECONDS >= deadline )); then
      say "$error"
      if [[ "$caddy" == https ]]; then
        say "Check DNS and ports 80 and 443. See $PWD/boots logs caddy."
      elif [[ "$(setting BOOTS_BIND)" == 0.0.0.0 ]]; then
        say "Check your network address and firewall."
      else
        say "Forward $url to $target, including /v1/ and WebSockets."
        say "Proxy setup: $REPO/blob/main/docs/server.md#your-own-proxy"
      fi
      return 1
    fi
    sleep 2
  done
  say "Boots responds at $url."
}

check() {
  local target
  target="$(local_url)"
  probe "$target" || fail "Check the local server with $PWD/boots logs."
  say "Local server OK at $target."
  check_address
}

start() {
  compose pull --quiet || fail "Cannot download the server. Check the internet connection."
  compose up -d --remove-orphans
  wait_until_ready
}

# With curl | bash, stdout can be a terminal while stdin is a pipe.
pair() { compose exec -T -u boots boots-server boots-server pair; }

# Commands run in the folder of the server, but files are named from where the user is.
CALLER="$PWD"
from_caller() { case "$1" in /*) printf '%s' "$1" ;; *) printf '%s' "$CALLER/$1" ;; esac; }

backup() {
  local file
  file="$(from_caller "${1:-boots-$(date +%Y-%m-%d-%H%M%S).tar.gz}")"
  # Stopped for a moment, so the database in the backup is complete.
  compose stop boots-server
  if ! (umask 077 && compose run --rm -T --no-deps --entrypoint tar boots-server -C / -czf - etc/boots var/lib/boots >"$file"); then
    rm -f "$file"
    compose start boots-server
    fail "The backup failed. The server runs again."
  fi
  compose start boots-server
  wait_until_ready
  say "Saved to $file. It holds your chats and keys, so keep it private."
}

restore() {
  [[ -n "${1:-}" ]] || fail "Usage: ./boots restore FILE"
  local file
  file="$(from_caller "$1")"
  tar -tzf "$file" etc/boots/secrets.env >/dev/null 2>&1 || fail "$file is not a backup of Boots."
  if [[ -t 0 ]]; then
    [[ "$(ask 'This replaces all chats and settings on this server. Continue? [y/N] ' n)" == [Yy]* ]] || exit 1
  fi
  compose stop boots-server
  compose run --rm -T --no-deps --entrypoint sh boots-server \
    -c 'find /etc/boots /var/lib/boots -mindepth 1 -delete && tar -C / -xzf -' <"$file" ||
    fail "The restore failed. Fix the problem and run it again before you start the server."
  compose start boots-server
  wait_until_ready
  say "Restored."
}

usage() {
  cat <<EOF
Usage: ./boots COMMAND

  pair            show a code and a QR code that connect a phone or a computer
  check           test the local server and the address your devices use
  update          get the newest version
  status          show what runs
  logs            follow the messages of the server
  restart         apply changes in .env
  stop            stop the server, start it again with restart
  backup [FILE]   save chats and settings to a file
  restore FILE    replace chats and settings with a backup
  uninstall       remove the server, chats stay unless you agree to delete them

Settings: $PWD/.env
EOF
}

uninstall() {
  [[ -t 0 ]] || fail "Run this in a terminal."
  [[ "$(ask 'Remove the Boots server from this machine? [y/N] ' n)" == [Yy]* ]] || exit 1
  if [[ "$(ask 'Also delete all chats and settings? This cannot be undone. Type DELETE: ' '')" == DELETE ]]; then
    COMPOSE_PROFILES=https compose down --volumes
    rm -f .env docker-compose.yml boots
    say "Removed, including all data."
  else
    COMPOSE_PROFILES=https compose down
    say "Removed. Chats stay in Docker and settings in $PWD, ./boots restart brings them back."
  fi
}

install() {
  echo
  bold "  Boots server"
  echo
  check_machine
  command -v curl >/dev/null 2>&1 || fail "Install curl and run this again."
  find_docker || install_docker

  local dir="${BOOTS_DIR:-}"
  if [[ -z "$dir" ]]; then
    if [[ "$(id -u)" == 0 ]]; then dir=/opt/boots; else dir="$HOME/boots"; fi
  fi
  mkdir -p "$dir"
  cd "$dir"

  if [[ -f .env ]]; then
    say "Boots is already in $dir. Updating it and keeping the settings."
    update
    return
  fi

  configure
  # Without these two files an interrupted installation starts from the beginning.
  trap 'rm -f .env' EXIT
  download docker-compose.yml docker-compose.yml
  download install.sh boots
  chmod +x boots
  echo
  say "Downloading and starting the server…"
  start
  trap - EXIT

  echo
  if ! check_address wait; then
    bold "  Boots is running locally. Finish connecting the address before pairing."
    say "Check again: $dir/boots check"
    say "When the address works, run $dir/boots pair for a new code."
    return 0
  fi
  echo
  say "1. Get the app: $REPO/releases/latest"
  say "2. Connect it with this code:"
  pair
  say "New code: $dir/boots pair      Update: $dir/boots update"
  echo
}

update() {
  download docker-compose.yml docker-compose.yml
  download install.sh boots
  chmod +x boots
  start
  say "Boots is up to date."
}

main() {
  # The copy in the folder of the server takes commands, the downloaded script installs.
  if [[ $# == 0 && "$(basename "${0:-}")" != boots ]]; then
    install
    return
  fi
  if [[ "$(basename "${0:-}")" == boots ]]; then
    cd "$(dirname "$0")"
  else
    cd "${BOOTS_DIR:-$HOME/boots}"
  fi
  [[ -f .env ]] || fail "No Boots server in $PWD."
  local command="${1:-help}"
  shift || true
  case "$command" in
    help | -h | --help) usage; return ;;
  esac
  find_docker || fail "Docker is missing."
  case "$command" in
    pair) pair ;;
    check) check ;;
    update) update ;;
    status) compose ps ;;
    logs) compose logs -f --tail 100 "${@:-boots-server}" ;;
    restart) compose up -d --force-recreate && wait_until_ready && say "Boots runs at $(setting BOOTS_PUBLIC_URL)" ;;
    stop) compose stop ;;
    backup) backup "$@" ;;
    restore) restore "$@" ;;
    uninstall) uninstall ;;
    *) usage; exit 1 ;;
  esac
}

# Last line, so an interrupted download runs nothing.
main "$@"
