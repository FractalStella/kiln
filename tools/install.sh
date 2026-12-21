#!/usr/bin/env bash
# Builds Kiln and installs it for the current user as `kiln-native`: one program, one window, every module inside it.
#   tools/install.sh          Kiln Studio, the all-in-one program: every creative module plus the game engine (default, 43 MB)
#   tools/install.sh --kiln   Kiln: every creative module, no game engine (smaller)
#   tools/install.sh --accessible  the all-in-one program with screen reader support (adds about 3.5 MB; names every control, see src/ui/a11y.rs)
#   KILN_VERIFY_LINT=1 tools/install.sh   also checks the installed engine against Godot's own GDScript tests (needs a Godot source checkout, KILN_GODOT_SRC)
set -eo pipefail
SRC="$(cd "$(dirname "$0")/.." && pwd)"
# Builds run at the lowest priority and on half the cores, so a game running at the same time does not lag
JOBS="${KILN_BUILD_JOBS:-$(( ($(nproc) + 1) / 2 ))}"
LOW="nice -n 19 ionice -c3"
source "$HOME/.cargo/env" 2>/dev/null || true
SHARE="$HOME/.local/share/kiln-native"
# Kiln keeps prefs.json, recent files and crash-recovery autosaves in this folder too: only program files are replaced
mkdir -p "$SHARE" "$HOME/.local/bin" "$HOME/.local/share/applications"
mkdir -p "$SHARE/blender"; cp "$SRC"/tools/blender/* "$SHARE/blender/"
if [ "$1" = "--kiln" ]; then
  # Kiln edition: every creative module, no game engine (Engine tab shows "not built")
  (cd "$SRC" && $LOW cargo build -j $JOBS --release --no-default-features --features kiln 2>&1 | grep -E "^(error|warning)|Finished" | tail -3)
  install -m755 "$SRC/target/release/kiln-rs" "$SHARE/kiln"
  rm -rf "$SHARE/engine"; SKIP_ENGINE=1
else
  FEAT=""; [ "$1" = "--accessible" ] && FEAT="--features accesskit" # --studio is the same as the default
  (cd "$SRC" && $LOW cargo build -j $JOBS --release $FEAT 2>&1 | grep -E "^(error|warning)|Finished" | tail -3)
  install -m755 "$SRC/target/release/kiln-rs" "$SHARE/kiln"
fi
# left over from the retired split build
rm -rf "$SHARE"/libkiln_rs.so "$SHARE"/libstd-*.so "$SHARE"/plugins/libkiln_*.so
GODOT_BIN="${KILN_GODOT_BUILD:-}"
if [ -z "$GODOT_BIN" ]; then
  for d in "$SRC/../godot-src" "$SRC/../kiln-godot-linux-src"; do
    [ -f "$d/bin/godot.linuxbsd.editor.x86_64" ] && { GODOT_BIN="$d/bin/godot.linuxbsd.editor.x86_64"; break; }
  done
fi
if [ -z "$SKIP_ENGINE" ] && [ -n "$GODOT_BIN" ] && [ -f "$GODOT_BIN" ]; then
  GSRC0="$(dirname "$(dirname "$GODOT_BIN")")"
  if [ -d "$GSRC0/platform/linuxbsd/kiln" ] && ! diff -rq "$SRC/godot/patches/kiln" "$GSRC0/platform/linuxbsd/kiln" >/dev/null 2>&1; then
    echo "WARNING: $GSRC0/platform/linuxbsd/kiln differs from godot/patches/kiln, so the engine binary may be stale (the game view stays empty)."
    echo "         Fix: cp godot/patches/kiln/* $GSRC0/platform/linuxbsd/kiln/ and rebuild with scons, then run tools/install.sh again."
  fi
  mkdir -p "$SHARE/engine"; install -m755 "$GODOT_BIN" "$SHARE/engine/kiln-godot"
  # Kiln refuses an engine without the patches id it was built from (platform::engine).
  if [ -f "$(dirname "$GODOT_BIN")/kiln-patches.txt" ]; then
    install -m644 "$(dirname "$GODOT_BIN")/kiln-patches.txt" "$SHARE/engine/kiln-patches.txt"
  else
    echo "WARNING: no kiln-patches.txt next to $GODOT_BIN: Kiln will refuse this engine. Build it with tools/build_engine.sh."
  fi
  GSRC="$(dirname "$(dirname "$GODOT_BIN")")"
  for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do [ -f "$GSRC/$f" ] && install -m644 "$GSRC/$f" "$SHARE/engine/godot-$f"; done
  if [ -d "$SRC/dist/templates" ]; then rm -rf "$SHARE/engine/templates"; mkdir -p "$SHARE/engine/templates"; cp -r "$SRC/dist/templates/." "$SHARE/engine/templates/"; fi
fi
mkdir -p "$HOME/.local/share/icons/hicolor/scalable/apps"; cp "$SRC/assets/icons/kiln.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/kiln.svg"
cat > "$HOME/.local/bin/kiln-native" <<LAUNCH
#!/usr/bin/env bash
exec "$SHARE/kiln" "\$@"
LAUNCH
chmod +x "$HOME/.local/bin/kiln-native"
cat > "$HOME/.local/share/applications/kiln-native.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=KILN
Comment=Game asset workshop
Exec=$HOME/.local/bin/kiln-native %f
Icon=kiln
Terminal=false
Categories=Graphics;
DESK
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
if [ -n "$KILN_VERIFY_LINT" ] && [ -f "$SHARE/engine/kiln-godot" ]; then
  GODOT_SOURCE="${KILN_GODOT_SRC:?KILN_VERIFY_LINT needs KILN_GODOT_SRC set to a Godot checkout of the version in godot/patches/VERSION}"
  if [ -d "$GODOT_SOURCE/modules/gdscript/tests/scripts" ]; then
    echo "Checking the installed engine against Godot's own GDScript tests..."
    SUMMARY="$(KILN_GODOT="$SHARE/engine/kiln-godot" KILN_GODOT_SRC="$GODOT_SOURCE" python3 -I "$SRC/tools/engine_lint_conformance.py" "${TMPDIR:-/tmp}/kiln-lint-check" | tail -1)"
    echo "$SUMMARY"
    case "$SUMMARY" in *"differing: 0"*) ;; *) echo "WARNING: the engine's script checking differs from Godot's expected output."; exit 1 ;; esac
  else
    echo "Skipped the script check: no Godot source at $GODOT_SOURCE (set KILN_GODOT_SRC)."
  fi
fi
echo "Installed. Run: kiln-native"
