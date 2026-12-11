#!/usr/bin/env bash
# Kiln test builds (alpha and beta): runs the tests, builds, and uploads to kiln.genofrac.com/downloads/preview, where
# alpha and beta installs of Kiln look for updates (src/platform/update.rs). Stable releases stay on GitHub (tools/release.sh).
#
# Usage (from any branch, with everything committed; tools/release.sh hands X.Y.Z-alpha.N and X.Y.Z-beta.N here):
#   tools/release.sh 0.32.0-alpha.1 ["what changed"] [--linux-only]
#   Without notes, the notes are the commit subjects since the previous test build (its local tag).
#
# What it does:
#   1. Checks: the version is X.Y.Z-alpha.N or X.Y.Z-beta.N, no uncommitted changes, the tag is new, and the version is
#      newer than every build already on the site.
#   2. Runs tools/test.sh all (every test). Any failure stops it.
#   3. Builds with KILN_VERSION set, so Cargo.toml is not changed: Linux, Windows (not with --linux-only), Blender scripts.
#      Both engines too when godot/patches changed since the previous test build (or there is none; --engine forces it,
#      --no-engine skips it): a test build's Kiln takes its engine from the test builds first (update::own_preview_asset).
#      Export templates and the C# pack are not rebuilt: test builds use the ones of the latest stable release.
#   4. Lists the files and asks "Upload?". y: uploads them into downloads/preview/<version>/, checks every file's SHA256
#      on the server, then replaces channels.json (the list Kiln and the site read), removes test builds beyond the
#      newest 8, and tags vX.Y.Z-alpha.N locally (never pushed).
#
# Needs: ssh to the site as KILN_SITE_USER (default fractal) with the key ~/.ssh/duster, as ../kiln-site/deploy.sh;
# LLVM_MINGW for the Windows build.
# KILN_PREVIEW_DEST=/some/folder: write into that folder instead of the server (a dry run). Serve it and start Kiln with
# KILN_PREVIEW_URL=http://localhost:8000 to try the updater against it.
set -euo pipefail
cd "$(dirname "$0")/.."

SITE="${KILN_PREVIEW_URL:-https://kiln.genofrac.com/downloads/preview}"
HOST="${KILN_SITE_USER:-fractal}@163.172.53.10"
KEY="$HOME/.ssh/duster"
REMOTE=/data/www/sites/kiln/downloads/preview
KEEP=8
DEST="${KILN_PREVIEW_DEST:-}"

version="${1:-}"; shift || true
notes=""; linux_only=no; engine=auto
for a in "$@"; do
    case "$a" in
        --linux-only) linux_only=yes ;;
        --engine) engine=yes ;;
        --no-engine) engine=no ;;
        --*) echo "Unknown option: $a"; exit 2 ;;
        *) notes="$a" ;;
    esac
done
if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+-(alpha|beta)\.[0-9]+$ ]]; then
    echo 'usage: tools/release.sh X.Y.Z-alpha.N|X.Y.Z-beta.N ["what changed"] [--linux-only] [--engine|--no-engine]'
    exit 2
fi
channel="${BASH_REMATCH[1]}"
[ "$linux_only" = no ] && : "${LLVM_MINGW:?set LLVM_MINGW to the llvm-mingw folder (the Windows build needs it), or pass --linux-only}"
if [ -n "$(git status --porcelain)" ]; then echo "Commit your changes first."; exit 1; fi
if git rev-parse -q --verify "refs/tags/v$version" >/dev/null; then echo "The tag v$version already exists."; exit 1; fi

work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
if [ -n "$DEST" ]; then
    mkdir -p "$DEST"; [ -f "$DEST/channels.json" ] && cp "$DEST/channels.json" "$work/old.json"
else
    code=$(curl -s -o "$work/old.json" -w '%{http_code}' "$SITE/channels.json" || true)
    case "$code" in 200) ;; 404) rm -f "$work/old.json" ;; *) echo "Cannot read $SITE/channels.json (HTTP $code)."; exit 1 ;; esac
fi
[ -f "$work/old.json" ] || echo '{"builds": []}' > "$work/old.json"
python3 tools/preview_manifest.py check "$work/old.json" "$version"

if [ -z "$notes" ]; then
    previous=$(git tag -l 'v*-alpha.*' 'v*-beta.*' --sort=-creatordate | head -1)
    notes=$(git log --no-merges --format='- %s' ${previous:+"$previous..HEAD"} | head -40)
fi

echo "== Tests (tools/test.sh all)"
tools/test.sh all

out="dist/preview/$version"; rm -rf "$out"; mkdir -p "$out"
echo "== Linux"
KILN_VERSION="$version" nice -n 19 cargo build --profile dist
cp target/dist/kiln-rs "$out/kiln-linux-x86_64"
files=(kiln-linux-x86_64 kiln-blender-scripts.zip)
if [ "$linux_only" = no ]; then
    echo "== Windows and the Blender scripts"
    KILN_VERSION="$version" tools/build_windows.sh
    cp dist/kiln-windows-x86_64.exe dist/kiln-setup-windows-x86_64.exe dist/kiln-blender-scripts.zip "$out/"
    files+=(kiln-windows-x86_64.exe kiln-setup-windows-x86_64.exe)
else
    (cd tools && python3 -m zipfile -c "../$out/kiln-blender-scripts.zip" blender/)
fi
previous_build=$(git tag -l 'v*-alpha.*' 'v*-beta.*' --sort=-creatordate | head -1)
if [ "$engine" = auto ]; then
    if [ -z "$previous_build" ] || ! git diff --quiet "$previous_build" HEAD -- godot/patches; then engine=yes; else engine=no; fi
fi
if [ "$engine" = yes ]; then
    echo "== Engine, Linux"
    GODOT_SRC="${GODOT_SRC_LINUX:-$PWD/../godot-src}" tools/build_engine_linux.sh
    cp dist/kiln-engine-linux-x86_64.tar.gz "$out/"
    files+=(kiln-engine-linux-x86_64.tar.gz)
    if [ "$linux_only" = no ]; then
        echo "== Engine, Windows"
        PATH="$LLVM_MINGW/bin:$PATH" SCONS_ARGS="use_mingw=yes use_llvm=yes ${SCONS_ARGS:-}" tools/build_engine_windows.sh
        cp dist/kiln-engine-windows-x86_64.tar.gz "$out/"
        files+=(kiln-engine-windows-x86_64.tar.gz)
    fi
fi
for f in "${files[@]}"; do [ -s "$out/$f" ] || { echo "Missing or empty: $out/$f"; exit 1; }; done
(cd "$out" && sha256sum "${files[@]}" > SHA256SUMS.txt)

python3 tools/preview_manifest.py add "$work/old.json" "$work/channels.json" "$version" "$channel" "$notes" "$SITE" "$out" "$KEEP" "${files[@]}" > "$work/prune.txt"

echo
echo "Built Kiln $version ($channel):"
ls -la "$out"
echo "Notes:"; echo "$notes"
[ -s "$work/prune.txt" ] && echo "Removes older test builds: $(tr '\n' ' ' < "$work/prune.txt")"
read -r -p "Upload $channel $version to ${DEST:-kiln.genofrac.com}? [y/N] " answer || answer=""
[ "$answer" = y ] || { echo "Stopped; nothing was uploaded. The build stays in $out."; exit 1; }

if [ -n "$DEST" ]; then
    mkdir -p "$DEST/$version"; cp "$out"/* "$DEST/$version/"
    (cd "$DEST/$version" && sha256sum -c --quiet SHA256SUMS.txt)
    cp "$work/channels.json" "$DEST/channels.json.part" && mv "$DEST/channels.json.part" "$DEST/channels.json"
    while read -r old; do [ -n "$old" ] && rm -rf "${DEST:?}/$old"; done < "$work/prune.txt"
else
    SSH=(ssh -i "$KEY" "$HOST")
    "${SSH[@]}" "mkdir -p '$REMOTE/$version'"
    rsync -a --partial -e "ssh -i $KEY" "$out/" "$HOST:$REMOTE/$version/"
    "${SSH[@]}" "cd '$REMOTE/$version' && sha256sum -c --quiet SHA256SUMS.txt" || { echo "Upload damaged: channels.json was not changed, so nobody is offered it."; exit 1; }
    rsync -a -e "ssh -i $KEY" "$work/channels.json" "$HOST:$REMOTE/channels.json.part"
    "${SSH[@]}" "mv '$REMOTE/channels.json.part' '$REMOTE/channels.json'"
    while read -r old; do [ -n "$old" ] && "${SSH[@]}" "rm -rf '$REMOTE/$old'"; done < "$work/prune.txt"
fi

git tag -a "v$version" -m "$notes"
echo "Uploaded: ${DEST:-$SITE}/$version (tagged v$version locally; push the tag only if you want it on GitHub)"
