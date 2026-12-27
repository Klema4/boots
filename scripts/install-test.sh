#!/usr/bin/env bash
# Installs a server image like a new user and checks what the installer promises.
# Usage: scripts/install-test.sh IMAGE
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
image="$1"
work="$(mktemp -d)"
port=18099
# The test removes its own volumes. Never share them with a local Boots install.
export COMPOSE_PROJECT_NAME="boots-install-test-$$"

# The installer pulls the image, so it comes from a registry on this machine.
docker run -d --name boots-test-registry -p 127.0.0.1:5055:5000 registry:2 >/dev/null
finish() {
  (cd "$work/boots" 2>/dev/null && docker compose down --volumes >/dev/null 2>&1) || true
  docker rm -f boots-test-registry >/dev/null
  rm -rf "$work"
}
trap finish EXIT
docker tag "$image" 127.0.0.1:5055/boots-server:latest
sleep 2
docker push -q 127.0.0.1:5055/boots-server:latest

mkdir "$work/release"
cp "$root/scripts/install.sh" "$root/deploy/docker-compose.yml" "$work/release/"
export BOOTS_SOURCE="file://$work/release" BOOTS_IMAGE=127.0.0.1:5055/boots-server
export BOOTS_DIR="$work/boots" BOOTS_PORT=$port BOOTS_MODE=proxy BOOTS_PUBLIC_URL=http://127.0.0.1:$port
boots="$work/boots/boots"

sign_in() { # read pairing output and print a device token
  local code
  code="$(sed -n 's/^ *Code  *\([0-9A-F]*\).*/\1/p')"
  [[ -n "$code" ]] || { echo "No pairing code was printed." >&2; return 1; }
  curl -fsS "http://127.0.0.1:$port/v1/pairing/complete" -H 'Content-Type: application/json' \
    -d "{\"code\":\"$code\"}" | sed -n 's/.*"device_token":"\([^"]*\)".*/\1/p'
}
bots() { curl -fsS "http://127.0.0.1:$port/v1/bots" -H "Authorization: Bearer $1"; }

echo "== detect port conflicts before starting Docker services"
# Simulate an existing web server without taking over ports on the test host.
mkdir "$work/bin"
cat >"$work/bin/ss" <<'EOF'
#!/usr/bin/env bash
case "$*" in
  *"sport = :80"|*"sport = :8080"|*"sport = :18080") echo LISTEN ;;
esac
EOF
chmod +x "$work/bin/ss"
(
  export PATH="$work/bin:$PATH"
  if BOOTS_PORT=8080 bash <"$work/release/install.sh" >"$work/port.log" 2>&1; then exit 1; fi
  grep -q 'Port 8080 is in use' "$work/port.log"
  if BOOTS_MODE=domain BOOTS_DOMAIN=boots.example.com bash <"$work/release/install.sh" >"$work/domain.log" 2>&1; then exit 1; fi
  grep -q 'BOOTS_MODE=proxy' "$work/domain.log"
  [[ ! -e "$BOOTS_DIR/.env" ]]

  echo "== a proxy pointing to another service must not produce a pairing code"
  unset BOOTS_MODE BOOTS_PORT BOOTS_PUBLIC_URL OPENROUTER_API_KEY
  # Choose domain, accept the switch to a proxy, point it at the registry (404).
  # shellcheck disable=SC2016
  printf '2\ny\nhttp://127.0.0.1:5055\n\n' | script -qec 'curl -fsSL "$BOOTS_SOURCE/install.sh" | bash' /dev/null >"$work/proxy.log"
  grep -q '^BOOTS_PORT=18081$' "$BOOTS_DIR/.env"
  grep -q '^COMPOSE_PROFILES=$' "$BOOTS_DIR/.env"
  grep -q 'http://127.0.0.1:18081' "$work/proxy.log"
  grep -q 'HTTP 404' "$work/proxy.log"
  if grep -q '^ *Code ' "$work/proxy.log"; then exit 1; fi
  if "$boots" check >"$work/check.log"; then exit 1; fi
  grep -q 'Local server OK' "$work/check.log"
  grep -q 'HTTP 404' "$work/check.log"
  (cd "$BOOTS_DIR" && docker compose down --volumes)
  rm "$BOOTS_DIR/.env"
)

echo "== install, piped like curl | bash"
# As in an SSH session, stdout is a terminal but stdin comes from curl.
# shellcheck disable=SC2016 # The shell started by script expands BOOTS_SOURCE.
script -qec 'curl -fsSL "$BOOTS_SOURCE/install.sh" | bash' /dev/null </dev/null >"$work/install.log" || {
  cat "$work/install.log" >&2
  exit 1
}
token="$(sign_in <"$work/install.log")"
"$boots" check
bots "$token" | grep -q '"name":"Boots"'
token="$("$boots" pair </dev/null | sign_in)"
bots "$token" | grep -q '"name":"Boots"'
[[ "$(stat -c %a "$work/boots/.env")" == 600 ]]
[[ "$(docker compose -f "$work/boots/docker-compose.yml" exec -T boots-server sh -c 'ps -o user= -p 1 2>/dev/null || stat -c %U /proc/1')" == boots* ]]

echo "== a backup brings back what changed after it"
curl -fsS "http://127.0.0.1:$port/v1/bots" -H "Authorization: Bearer $token" \
  -H 'Content-Type: application/json' -d '{"name":"Before"}' >/dev/null
"$boots" backup "$work/backup.tar.gz"
curl -fsS "http://127.0.0.1:$port/v1/bots" -H "Authorization: Bearer $token" \
  -H 'Content-Type: application/json' -d '{"name":"After"}' >/dev/null
"$boots" restore "$work/backup.tar.gz" </dev/null
bots "$token" | grep -q Before
if bots "$token" | grep -q After; then echo "The restore kept a newer bot." >&2; exit 1; fi

echo "== running the installer again updates and keeps accounts"
bash <"$work/release/install.sh"
bots "$token" | grep -q Before
"$boots" restart
"$boots" status | grep -q boots-server
echo "All good."
