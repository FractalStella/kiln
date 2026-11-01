#!/usr/bin/env bash
# Builds and installs the native (Rust + wgpu) Kiln for the current user as `kiln-native`.
set -eo pipefail
SRC="$(cd "$(dirname "$0")" && pwd)"
source "$HOME/.cargo/env" 2>/dev/null || true
(cd "$SRC" && cargo build --release 2>&1 | tail -2)
SHARE="$HOME/.local/share/kiln-native"
rm -rf "$SHARE"; mkdir -p "$SHARE" "$HOME/.local/bin" "$HOME/.local/share/applications"
install -m755 "$SRC/target/release/kiln-rs" "$SHARE/kiln"
mkdir -p "$HOME/.local/share/icons/hicolor/scalable/apps"; cp "$SRC/assets/kiln.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/kiln.svg"
cat > "$HOME/.local/bin/kiln-native" <<LAUNCH
#!/usr/bin/env bash
exec "$SHARE/kiln" "\$@"
LAUNCH
chmod +x "$HOME/.local/bin/kiln-native"
cat > "$HOME/.local/share/applications/kiln-native.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=KILN (native)
Comment=GPU-native game asset workshop
Exec=$HOME/.local/bin/kiln-native %f
Icon=kiln
Terminal=false
Categories=Graphics;
MimeType=application/x-clip-studio;image/vnd.adobe.photoshop;
DESK
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
echo "Installed. Run: kiln-native   (or: kiln-native file.clip)"
