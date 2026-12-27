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

configure() {
  local mode="${BOOTS_MODE:-}" domain="${BOOTS_DOMAIN:-}" key="${OPENROUTER_API_KEY:-}"
  local version="${BOOTS_VERSION:-latest}" port="${BOOTS_PORT:-8080}" url="${BOOTS_PUBLIC_URL:-}" bind=127.0.0.1 profiles="" address
  address="$(local_address)"

  if [[ -z "$mode" ]]; then
    interactive || fail "There is no terminal to ask in. Set BOOTS_MODE to home, domain or proxy."
    {
      echo
      bold "  How will your phone and computer reach this server?"
      echo
      say "1) Home network      Raspberry Pi or a computer at home. Not encrypted,"
      say "                     works only in your network: http://$address:$port"
      say "2) My own domain     A VPS with a domain. HTTPS is set up for you."
      say "3) My own proxy      nginx, Cloudflare Tunnel and similar already run here."
      echo
    } >/dev/tty
    case "$(ask 'Choose 1, 2 or 3 [1]: ' 1)" in
      1) mode=home ;;
      2) mode=domain ;;
      3) mode=proxy ;;
      *) fail "Choose 1, 2 or 3." ;;
    esac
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
      if [[ -z "$url" ]] && interactive; then
        url="$(ask 'Address that the proxy serves, for example https://boots.example.com: ' '')"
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

wait_until_ready() {
  local port
  port="$(setting BOOTS_PORT)"
  for _ in $(seq 60); do
    curl -fsS -m 2 "http://127.0.0.1:${port:-8080}/health" >/dev/null 2>&1 && return
    sleep 1
  done
  compose logs --tail 30 boots-server >&2 || true
  fail "The server did not start. Its last messages are above."
}

check_https() {
  local domain
  domain="$(setting BOOTS_DOMAIN)"
  [[ "$(setting COMPOSE_PROFILES)" == https ]] || return 0
  say "Waiting for the HTTPS certificate of $domain…"
  for _ in $(seq 45); do
    curl -fsS -m 3 "https://$domain/health" >/dev/null 2>&1 && return
    sleep 2
  done
  echo
  bold "  https://$domain does not answer yet."
  say "Check that the DNS record of $domain points to this server and that"
  say "ports 80 and 443 are open. Then it starts working by itself."
  say "Details: ./boots logs caddy"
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
  check_https

  echo
  bold "  Boots runs at $(setting BOOTS_PUBLIC_URL)"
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
