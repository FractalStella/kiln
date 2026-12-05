#!/usr/bin/env bash
# Makes a downloadable Linux archive: the program, the engine (Full edition), licences, a desktop file and an installer script.
#   tools/package.sh          Kiln Studio (with the engine; needs the engine build; KILN_GODOT_BUILD=path to override)
#   tools/package.sh kiln     Kiln (modules only, no engine)
set -euo pipefail
cd "$(dirname "$0")/.."
ED="${1:-full}"; VER=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2); NAME="kiln-$VER-$ED-linux-x86_64"; OUT="dist/$NAME"
rm -rf "$OUT"; mkdir -p "$OUT/engine"
if [ "$ED" = kiln ]; then nice -n 19 cargo build --profile dist --no-default-features --features kiln; else nice -n 19 cargo build --profile dist; fi
install -m755 target/dist/kiln-rs "$OUT/kiln"
if [ "$ED" != kiln ]; then
  GODOT="${KILN_GODOT_BUILD:-$HOME/Projects/base/godot-src/bin/godot.linuxbsd.editor.x86_64}"; [ -f "$GODOT" ] || { echo "engine build not found: $GODOT"; exit 1; }
  install -m755 "$GODOT" "$OUT/engine/kiln-godot"; G="$(dirname "$(dirname "$GODOT")")"
  for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do [ -f "$G/$f" ] && install -m644 "$G/$f" "$OUT/engine/godot-$f"; done
  [ -d dist/templates ] && { mkdir -p "$OUT/engine/templates"; cp -r dist/templates/. "$OUT/engine/templates/"; }
else rmdir "$OUT/engine"; fi
mkdir -p "$OUT/blender"; cp tools/blender/* "$OUT/blender/"
install -m644 EULA.md "$OUT/EULA.md"; install -m644 assets/icons/kiln.svg "$OUT/kiln.svg"
cat > "$OUT/install.sh" <<'INST'
#!/usr/bin/env bash
set -e
D="$(cd "$(dirname "$0")" && pwd)"; S="$HOME/.local/share/kiln-native"
mkdir -p "$S" "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/scalable/apps"
install -m755 "$D/kiln" "$S/kiln"; mkdir -p "$S/blender"; cp "$D"/blender/* "$S/blender/"; [ -d "$D/engine" ] && { mkdir -p "$S/engine"; cp -r "$D/engine/." "$S/engine/"; }
cp "$D/kiln.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/kiln.svg"; cp "$D/EULA.md" "$S/"
printf '#!/usr/bin/env bash\nexec "%s/kiln" "$@"\n' "$S" > "$HOME/.local/bin/kiln-native"; chmod +x "$HOME/.local/bin/kiln-native"
printf '[Desktop Entry]\nType=Application\nName=KILN\nComment=Game engine and asset workshop\nExec=%s/.local/bin/kiln-native %%f\nIcon=kiln\nCategories=Graphics;Development;\n' "$HOME" > "$HOME/.local/share/applications/kiln-native.desktop"
echo "Installed. Run: kiln-native"
INST
chmod +x "$OUT/install.sh"; (cd dist && tar czf "$NAME.tar.gz" "$NAME"); ls -la "dist/$NAME.tar.gz"
