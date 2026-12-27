#!/usr/bin/env bash
# Makes the key that signs the Android app and gives it to GitHub Actions. Run it once.
# Android only updates an app that is signed with the same key, so keep the backup.
set -euo pipefail
cd "$(dirname "$0")/.."

folder="${1:-$HOME/boots-android-key}"
[[ ! -e "$folder" ]] || { echo "$folder already exists. The app needs to keep its first key." >&2; exit 1; }
for tool in keytool gh openssl; do
  command -v "$tool" >/dev/null || { echo "Install $tool first." >&2; exit 1; }
done
if gh secret list | grep -q '^ANDROID_KEYSTORE_BASE64'; then
  echo "This repository already has a key. A new one would stop updates of the installed app." >&2
  exit 1
fi

umask 077
mkdir -p "$folder"
openssl rand -hex 24 >"$folder/password.txt"
keytool -genkeypair -keystore "$folder/boots.keystore" -storetype PKCS12 -alias boots \
  -keyalg RSA -keysize 4096 -validity 20000 -dname "CN=Boots" -storepass:file "$folder/password.txt"

base64 <"$folder/boots.keystore" | gh secret set ANDROID_KEYSTORE_BASE64
tr -d '\n' <"$folder/password.txt" | gh secret set ANDROID_KEYSTORE_PASSWORD

echo
echo "Done. Back up $folder somewhere safe, for example in a password manager."
echo "Without it you cannot release updates of the Android app."
