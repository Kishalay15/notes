#!/usr/bin/env bash
# Usage: package-deb.sh VERSION OUTPUT_DIR, from m0/ after a release build.
set -euo pipefail
version=$1 out=$2
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"
install -Dm755 target/release/notey-desktop "$root/usr/bin/notey"
install -Dm644 assets/logo.png "$root/usr/share/icons/hicolor/512x512/apps/notey.png"
install -Dm644 assets/fonts/*OFL* -t "$root/usr/share/doc/notey"
install -Dm644 /dev/stdin "$root/usr/share/applications/notey.desktop" <<D
[Desktop Entry]
Type=Application
Name=Notey
Comment=Offline notes and diary
Exec=notey
Icon=notey
Categories=Office;
D
# The window libraries are loaded while running, so no tool can list them for us.
install -Dm644 /dev/stdin "$root/DEBIAN/control" <<D
Package: notey
Version: ${version/-/\~}
Architecture: amd64
Maintainer: Kishalay15 <Kishalay15@users.noreply.github.com>
Section: editors
Depends: libc6 (>= 2.35), curl, pkexec | policykit-1, libgcc-s1, libfontconfig1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Homepage: https://github.com/Kishalay15/notes
Description: Offline notes app that also works as a diary
 Notes stay in Documents/Notey on this computer.
D
mkdir -p "$out"
dpkg-deb --root-owner-group --build "$root" "$out/Notey-$version-linux-x64.deb"
