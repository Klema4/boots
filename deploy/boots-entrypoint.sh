#!/usr/bin/env bash
# Prepares the first start, then runs boots-server without root rights.
set -euo pipefail

if [[ "$(id -u)" == 0 ]]; then
  # Volumes made by an older image belong to root.
  chown -R boots:boots "$(dirname "$BOOTS_ENV_FILE")" "$BOOTS_DATA_DIR"
  exec setpriv --reuid boots --regid boots --init-groups --no-new-privs "$0" "$@"
fi

if [[ "${1:-}" == serve ]] && ! grep -qs 'BOOTS_SETUP_COMPLETE=1' "$BOOTS_ENV_FILE"; then
  boots-server setup --non-interactive --public-url "${BOOTS_PUBLIC_URL:-http://localhost:8080}"
fi

exec boots-server "$@"
