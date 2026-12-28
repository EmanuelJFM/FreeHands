#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
app=target/package/FreeHands.AppDir
deb=target/package/deb
mkdir -p "$app" "$deb"/{DEBIAN,usr/bin,usr/share/applications,usr/share/icons/hicolor/scalable/apps} dist
install -m755 target/release/freehands "$app/AppRun"
install -m755 target/release/freehands "$deb/usr/bin/freehands"
cat > "$app/freehands.desktop" <<'DESKTOP'
[Desktop Entry]
Name=FreeHands
Exec=freehands
Icon=freehands
Type=Application
Terminal=true
Categories=Utility;
DESKTOP
cat > "$app/freehands.svg" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">
<rect width="256" height="256" fill="#c5f773" rx="62"/>
<path stroke="#096653" stroke-width="22" stroke-linecap="round" d="M128 46V210M46 128H210M70 70L186 186M186 70L70 186"/>
</svg>
SVG
cp "$app/freehands.desktop" "$deb/usr/share/applications/"
cp "$app/freehands.svg" "$deb/usr/share/icons/hicolor/scalable/apps/"
cat > "$deb/DEBIAN/control" <<'DEB'
Package: freehands
Version: 0.2.0~alpha1
Architecture: amd64
Maintainer: FreeHands contributors <freehands@users.noreply.github.com>
Depends: libc6 (>= 2.39), xdg-utils, systemd
Recommends: playerctl, pulseaudio-utils | wireplumber
Description: FreeHands local assistant for a paired phone
 Controls audio and opens approved folders in a local graphical session.
DEB
dpkg-deb --root-owner-group --build "$deb" dist/FreeHands-linux-x64.deb
if [[ -n "${APPIMAGETOOL:-}" ]]; then
 if command -v rsvg-convert >/dev/null; then
   rsvg-convert "$app/freehands.svg" -o "$app/freehands.png"
 elif command -v cairosvg >/dev/null; then
   cairosvg "$app/freehands.svg" -o "$app/freehands.png"
 fi
 ARCH=x86_64 "$APPIMAGETOOL" --runtime-file "${APPIMAGE_RUNTIME:?Define APPIMAGE_RUNTIME}" "$app" dist/FreeHands-linux-x64.AppImage
fi
