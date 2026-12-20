#!/usr/bin/env bash
# Boots VPS installer — interactive hand-holding (English)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo ""
echo "  Boots installer"
echo "  ==============="
echo ""

use_docker=""
if command -v docker >/dev/null 2>&1 && docker compose version >/dev/null 2>&1; then
  read -r -p "Use Docker Compose for deployment? [Y/n] " use_docker
  use_docker="${use_docker:-Y}"
else
  echo "Docker Compose not found — will use native Rust + systemd instructions."
  use_docker="n"
fi

read -r -p "Public URL (https://your.domain): " PUBLIC_URL
PUBLIC_URL="${PUBLIC_URL:-https://localhost}"

read -r -s -p "OpenRouter API key (optional, Enter to skip): " OR_KEY
echo ""

read -r -p "Admin email (optional): " ADMIN_EMAIL

DATA_DIR="${BOOTS_DATA_DIR:-$ROOT/data}"
SECRETS_FILE="${BOOTS_ENV_FILE:-$DATA_DIR/secrets.env}"
mkdir -p "$DATA_DIR"

if [[ "${use_docker,,}" != "n" ]]; then
  export BOOTS_PUBLIC_URL="$PUBLIC_URL"
  export BOOTS_DATA_DIR="$DATA_DIR"
  export BOOTS_ENV_FILE="$SECRETS_FILE"
  [[ -n "$OR_KEY" ]] && export OPENROUTER_API_KEY="$OR_KEY"
  [[ -n "$ADMIN_EMAIL" ]] && export BOOTS_ADMIN_EMAIL="$ADMIN_EMAIL"

  echo ""
  echo "Building and starting containers (setup runs automatically if config is missing)..."
  docker compose -f deploy/docker-compose.yml build
  docker compose -f deploy/docker-compose.yml up -d
  echo ""
  echo "Health: curl -fsS http://127.0.0.1:8080/health"
  echo "Edit deploy/Caddyfile for your domain, then: docker compose -f deploy/docker-compose.yml restart caddy"
else
  if ! command -v cargo >/dev/null 2>&1; then
    echo "Install Rust (https://rustup.rs) then re-run this script."
    exit 1
  fi
  SETUP_ARGS=(--env-file "$SECRETS_FILE" --data-dir "$DATA_DIR" --public-url "$PUBLIC_URL")
  [[ -n "$OR_KEY" ]] && SETUP_ARGS+=(--openrouter-key "$OR_KEY")
  [[ -n "$ADMIN_EMAIL" ]] && SETUP_ARGS+=(--admin-email "$ADMIN_EMAIL")
  cargo build --release -p boots-server
  ./target/release/boots-server setup "${SETUP_ARGS[@]}" || ./target/release/boots-server setup --env-file "$SECRETS_FILE" --data-dir "$DATA_DIR"
  echo ""
  echo "Run server: BOOTS_ENV_FILE=$SECRETS_FILE ./target/release/boots-server"
  echo "See deploy/systemd/boots-server.service.example for production."
fi

echo ""
echo "Done. Pair desktop app with the URL and code printed during setup."
echo ""