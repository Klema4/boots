#!/usr/bin/env bash
set -euo pipefail

SECRETS="${BOOTS_ENV_FILE:-/etc/boots/secrets.env}"
DATA_DIR="${BOOTS_DATA_DIR:-/var/lib/boots}"
mkdir -p "$(dirname "$SECRETS")" "$DATA_DIR"

setup_needed() {
  [[ ! -f "$SECRETS" ]] || ! grep -q 'BOOTS_SETUP_COMPLETE=1' "$SECRETS" 2>/dev/null
}

if setup_needed; then
  echo "Boots: no config found — running first-time setup."
  ARGS=(setup --env-file "$SECRETS" --data-dir "$DATA_DIR")
  if [[ -n "${BOOTS_PUBLIC_URL:-}" ]]; then
    ARGS+=(--non-interactive --public-url "$BOOTS_PUBLIC_URL")
    [[ -n "${OPENROUTER_API_KEY:-}" ]] && ARGS+=(--openrouter-key "$OPENROUTER_API_KEY")
    boots-server "${ARGS[@]}"
  else
    echo "Tip: set BOOTS_PUBLIC_URL (and optionally OPENROUTER_API_KEY) for non-interactive Docker setup."
    boots-server setup --env-file "$SECRETS" --data-dir "$DATA_DIR" || true
  fi
fi

exec boots-server serve