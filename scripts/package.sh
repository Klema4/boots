#!/usr/bin/env bash
# Builds the desktop app and packs it into dist/. macOS makes a disk image, Linux a .deb and a .tar.gz.
# BOOTS_VERSION sets the version. On macOS, BOOTS_TARGETS picks the processors.
set -euo pipefail
cd "$(dirname "$0")/.."

version="${BOOTS_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}"
icon=mobile/assets/icon.png
target="${CARGO_TARGET_DIR:-target}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p dist

macos() {
  export MACOSX_DEPLOYMENT_TARGET=12.0
  local triple app="$work/Boots.app" binaries=()
  for triple in ${BOOTS_TARGETS:-aarch64-apple-darwin x86_64-apple-darwin}; do
    cargo build --locked --release -p boots-gpui --target "$triple"
    binaries+=("$target/$triple/release/boots-companion")
  done
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$work/Boots.iconset"
  lipo -create "${binaries[@]}" -output "$app/Contents/MacOS/Boots"

  # TablerAssetSource reads SVGs at runtime. Its fallback path only exists on the build machine.
  local manifest assets tabler_version icons="$app/Contents/Resources/assets/tabler-icons" name
  manifest="$(cargo metadata --locked --format-version 1 --filter-platform "$triple" |
    jq -er '.packages[] | select(.name == "tabler-gpui") | .manifest_path')"
  assets="${manifest%/*}/assets"
  tabler_version="$(<"$assets/tabler-icons.version")"
  mkdir -p "$icons"
  tar -xzf "$assets/tabler-icons-$tabler_version.tar.gz" -C "$icons"
  cp "$assets/TABLER_ICONS_LICENSE" "$icons/"
  for name in settings plus refresh logout message-plus copy archive trash chevron-right; do
    if [[ ! -s "$icons/$name.svg" ]]; then
      echo "Missing Tabler icon in Boots.app: $name.svg" >&2
      exit 1
    fi
  done

  local size
  for size in 16 32 128 256 512; do
    sips -z $size $size "$icon" --out "$work/Boots.iconset/icon_${size}x$size.png" >/dev/null
    sips -z $((size * 2)) $((size * 2)) "$icon" --out "$work/Boots.iconset/icon_${size}x$size@2x.png" >/dev/null
  done
  iconutil -c icns "$work/Boots.iconset" -o "$app/Contents/Resources/Boots.icns"

  cat >"$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Boots</string>
  <key>CFBundleIdentifier</key><string>app.boots.desktop</string>
  <key>CFBundleExecutable</key><string>Boots</string>
  <key>CFBundleIconFile</key><string>Boots</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>${version%%-*}</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSLocalNetworkUsageDescription</key><string>Boots connects to your server on the local network.</string>
</dict>
</plist>
EOF
  # Without an Apple certificate. Apple silicon refuses to run a program with no signature at all.
  codesign --force --sign - "$app"
  # Write Finder's window layout without opening Finder on the release runner.
  sips -s format icns mobile/assets/splash-icon.png --out "$work/Volume.icns" >/dev/null
  python3 -m venv "$work/dmg-tools"
  "$work/dmg-tools/bin/python" -m pip install --disable-pip-version-check -q 'dmgbuild==1.6.5'
  "$work/dmg-tools/bin/python" scripts/macos/dmg.py "$app" "$work/Volume.icns" "$work/Boots-macOS.dmg"
  mv "$work/Boots-macOS.dmg" dist/
}

linux() {
  cargo build --locked --release -p boots-gpui
  local arch root="$work/deb"
  arch="$(dpkg --print-architecture)"
  install -Dm755 "$target/release/boots-companion" "$root/usr/bin/boots-companion"
  install -Dm644 "$icon" "$root/usr/share/icons/hicolor/1024x1024/apps/boots.png"
  mkdir -p "$root/usr/share/applications" "$root/DEBIAN"
  cat >"$root/usr/share/applications/boots.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Boots
Comment=Chat with your own AI bots
Exec=boots-companion
Icon=boots
Categories=Network;Chat;
EOF
  cat >"$root/DEBIAN/control" <<EOF
Package: boots
Version: ${version/-/\~}
Architecture: $arch
Maintainer: Boots contributors <noreply@github.com>
Depends: libc6 (>= $(ldd --version | sed -n '1s/.* //p')), libgcc-s1, libfontconfig1, libfreetype6, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libx11-xcb1, libwayland-client0, libvulkan1
Recommends: mesa-vulkan-drivers, xdg-utils
Homepage: https://github.com/Klema4/boots
Description: Chat with your own AI bots
 The desktop app of Boots. It connects to a Boots server that you run.
EOF
  dpkg-deb --root-owner-group --build "$root" "dist/Boots-Linux-$arch.deb"
  # For other distributions: unpack it anywhere, or over /.
  tar -C "$root" --owner=0 --group=0 -czf "dist/Boots-Linux-$arch.tar.gz" usr
}

case "$(uname -s)" in
  Darwin) macos ;;
  Linux) linux ;;
  *) echo "Run this on macOS or Linux." >&2; exit 1 ;;
esac
ls -lh dist
