#!/usr/bin/env bash
# Builds Kiln and installs it for the current user as `kiln-native`: one program, one window, every module inside it.
#   ./install.sh          Kiln Studio, the all-in-one program: every creative module plus the game engine (default, 43 MB)
#   ./install.sh --kiln   Kiln: every creative module, no game engine (smaller)
#   ./install.sh --split  engine + separately downloaded module files (Linux; see the comment below)
#   ./install.sh --accessible  the all-in-one program with screen reader support (adds about 3.5 MB; names every control, see src/ui/a11y.rs)
#   KILN_VERIFY_LINT=1 ./install.sh   also checks the installed engine against Godot's own GDScript tests (needs a Godot source checkout, KILN_GODOT_SRC)
set -eo pipefail
SRC="$(cd "$(dirname "$0")" && pwd)"
# Builds run at the lowest priority and on half the cores, so a game running at the same time does not lag
JOBS="${KILN_BUILD_JOBS:-$(( ($(nproc) + 1) / 2 ))}"
LOW="nice -n 19 ionice -c3"
source "$HOME/.cargo/env" 2>/dev/null || true
SHARE="$HOME/.local/share/kiln-native"
# Kiln keeps prefs.json, recent files, module files and crash-recovery autosaves in this folder too: only program files are replaced
mkdir -p "$SHARE" "$HOME/.local/bin" "$HOME/.local/share/applications"
mkdir -p "$SHARE/blender"; cp "$SRC"/tools/blender/*.py "$SHARE/blender/"
if [ "$1" = "--split" ]; then
  # The split build: the engine as a shared library, and Fonts, Scribe, Present, Database, Board, Notes, Mind, Pixel and Cut as
  # module files loaded into the window. Only the modules on your wall are installed; the others download when you add them.
  # About 80 MB before any module, against 43 MB for the all-in-one program, because a shared engine keeps all of its code.
  (cd "$SRC" && RUSTFLAGS="-C prefer-dynamic -C link-args=-Wl,-rpath,\$ORIGIN" $LOW cargo build -j $JOBS --profile dyn --workspace --target-dir target/dyn 2>&1 | grep -E "^(error|warning)|Finished" | tail -3)
  D="$SRC/target/dyn/dyn"
  install -m755 "$D/kiln-rs" "$SHARE/kiln"; install -m644 "$D/libkiln_rs.so" "$SHARE/"
  install -m644 "$(find "$(rustc --print sysroot)" -name 'libstd-*.so' | head -1)" "$SHARE/"
  mkdir -p "$SHARE/plugins"; rm -f "$SHARE"/plugins/libkiln_*.so
  WALL=$(python3 -c "import json,sys; print(' '.join(json.load(open(sys.argv[1])).get('wall', [])))" "$SHARE/prefs.json" 2>/dev/null || true)
  for m in $WALL; do [ -f "$D/libkiln_$m.so" ] && install -m644 "$D/libkiln_$m.so" "$SHARE/plugins/"; done
elif [ "$1" = "--kiln" ]; then
  # Kiln edition: every creative module, no game engine (Engine tab shows "not built")
  (cd "$SRC" && $LOW cargo build -j $JOBS --release --no-default-features --features kiln 2>&1 | grep -E "^(error|warning)|Finished" | tail -3)
  install -m755 "$SRC/target/release/kiln-rs" "$SHARE/kiln"
  rm -f "$SHARE"/libkiln_rs.so "$SHARE"/libstd-*.so
  rm -rf "$SHARE/engine"; SKIP_ENGINE=1
else
  FEAT=""; [ "$1" = "--accessible" ] && FEAT="--features accesskit" # --studio is the same as the default
  (cd "$SRC" && $LOW cargo build -j $JOBS --release $FEAT 2>&1 | grep -E "^(error|warning)|Finished" | tail -3)
  install -m755 "$SRC/target/release/kiln-rs" "$SHARE/kiln"
  rm -f "$SHARE"/libkiln_rs.so "$SHARE"/libstd-*.so
fi
GODOT_BIN="${KILN_GODOT_BUILD:-$HOME/Projects/base/godot-src/bin/godot.linuxbsd.editor.x86_64}"
if [ -z "$SKIP_ENGINE" ] && [ -f "$GODOT_BIN" ]; then
  GSRC0="$(dirname "$(dirname "$GODOT_BIN")")"
  if [ -d "$GSRC0/platform/linuxbsd/kiln" ] && ! diff -rq "$SRC/engine-patch/kiln" "$GSRC0/platform/linuxbsd/kiln" >/dev/null 2>&1; then
    echo "WARNING: $GSRC0/platform/linuxbsd/kiln differs from engine-patch/kiln, so the engine binary may be stale (the game view stays empty)."
    echo "         Fix: cp engine-patch/kiln/* $GSRC0/platform/linuxbsd/kiln/ and rebuild with scons, then run ./install.sh again."
  fi
  mkdir -p "$SHARE/engine"; install -m755 "$GODOT_BIN" "$SHARE/engine/kiln-godot"
  GSRC="$(dirname "$(dirname "$GODOT_BIN")")"
  for f in LICENSE.txt COPYRIGHT.txt AUTHORS.md DONORS.md; do [ -f "$GSRC/$f" ] && install -m644 "$GSRC/$f" "$SHARE/engine/godot-$f"; done
fi
mkdir -p "$HOME/.local/share/icons/hicolor/scalable/apps"; cp "$SRC/assets/kiln.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/kiln.svg"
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
  GODOT_SOURCE="${KILN_GODOT_SRC:-$HOME/Projects/kiln-godot-src}"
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
