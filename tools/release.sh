#!/usr/bin/env bash
# Kiln release: builds everything on this machine and publishes it to FractalStella/kiln-releases.
# Builds go to that repo's releases, where Kiln's updater looks.
#
# Alpha and beta versions (X.Y.Z-alpha.N, X.Y.Z-beta.N) go to the website instead: see tools/release_preview.sh. Betas are
# normally built by GitHub Actions (docs/releasing.md).
#
# Usage (from master, with everything committed):
#   tools/release.sh 0.32.0 "What changed, written for users"
#   tools/release.sh 0.32.0 "What changed" --engine      also rebuild both engines and the export templates
#   tools/release.sh 0.32.0 "What changed" --no-engine   never rebuild the engines and templates
#   Without a flag, the engines and templates are rebuilt only if godot/patches changed since the last tag; the web
#   and Android templates only if a change can reach those games (see "Which export templates" below).
#   The notes become the tag message and the text of the GitHub release.
#
# What it does:
#   1. Checks: version is X.Y.Z, no uncommitted changes, the tag is new, gh is signed in.
#   2. Writes the version into Cargo.toml and Cargo.lock.
#   3. Builds into dist/: kiln-linux-x86_64, kiln-windows-x86_64.exe, kiln-setup-windows-x86_64.exe,
#      kiln-blender-scripts.zip, the engine archives and the export templates when needed (kiln-templates-desktop.zip:
#      Linux, Windows and the slim 2D players; kiln-templates-web.zip; kiln-templates-android.zip), and SHA256SUMS.txt.
#   4. Lists the files and asks "Commit, tag, push and publish?".
#      y: commits "Version X.Y.Z", tags vX.Y.Z, pushes both, uploads to a draft release,
#         checks every upload against GitHub's checksum, then publishes it as latest.
#      n: stops; nothing is committed or published. Undo the version: git checkout -- Cargo.toml Cargo.lock
#
# Needs:
#   gh signed in (gh auth login) with write access to kiln-releases.
#   LLVM_MINGW set to the llvm-mingw folder, for the Windows builds.
#   For engine builds: scons and the Godot build libraries (see tools/build_engine_linux.sh); for the templates also
#   Java 17; Emscripten and the Android SDK are fetched into ../toolchains the first time (see tools/build_templates.sh);
#   for the C# pack the .NET SDK (see tools/build_csharp.sh).
#
# After it, by hand: the website (../kiln-site: VERSION and CHANGES in build.py, then ./deploy.sh fractal).
#
# Must keep: every release carries kiln-blender-scripts.zip under that exact name (the updater and the Windows setup
# download it by name). Kiln looks for the engine and the templates in the last 12 kiln-releases releases, so rebuild
# them (--engine) at least every 12 releases.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "${1:-}" =~ -(alpha|beta)\. ]]; then exec tools/release_preview.sh "$@"; fi
: "${LLVM_MINGW:?set LLVM_MINGW to the llvm-mingw folder (the Windows builds need it)}"

RELEASES_REPO=FractalStella/kiln-releases
version="${1:-}"
notes="${2:-}"
engine_flag="${3:-}"

if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || [ -z "$notes" ]; then
    echo 'usage: tools/release.sh X.Y.Z "what changed" [--engine|--no-engine]'
    exit 2
fi
if [ -n "$(git status --porcelain)" ]; then
    echo "Commit your changes first."
    exit 1
fi
if git rev-parse -q --verify "refs/tags/v$version" >/dev/null; then
    echo "The tag v$version already exists."
    exit 1
fi
if ! gh auth status >/dev/null 2>&1; then
    echo "Sign in first: gh auth login"
    exit 1
fi
if gh release view "v$version" --repo "$RELEASES_REPO" >/dev/null 2>&1; then
    echo "v$version already exists on $RELEASES_REPO."
    exit 1
fi

previous=$(git describe --tags --abbrev=0 2>/dev/null || true)
case "$engine_flag" in
    --engine) engine=yes ;;
    --no-engine) engine=no ;;
    "")
        if [ -z "$previous" ] || ! git diff --quiet "$previous" HEAD -- godot/patches; then engine=yes; else engine=no; fi ;;
    *) echo "Unknown option: $engine_flag"; exit 2 ;;
esac

# Which export templates to rebuild with the engine. Patches that only change Linux/Windows start-up or how Forge
# shows the engine in Kiln's window (desktop_only) never reach web or Android games, so those keep the packs of an
# earlier release. Anything else, --engine, a first release, or no web/Android pack among the releases Kiln looks
# through (the last 12, this one included) rebuilds every platform.
templates=all
desktop_only='^godot/patches/(linuxbsd\.patch|windows\.patch|kiln/)'
if [ "$engine" = yes ] && [ "$engine_flag" != --engine ] && [ -n "$previous" ] \
    && ! git diff --name-only "$previous" HEAD -- godot/patches | grep -qvE "$desktop_only"; then
    recent=$(gh api "repos/$RELEASES_REPO/releases?per_page=11" --jq '[.[] | select(.draft | not) | .assets[].name] | join(" ")')
    if [[ " $recent " == *" kiln-templates-web.zip "* && " $recent " == *" kiln-templates-android.zip "* ]]; then
        templates=desktop
    fi
fi

undo() {
    echo
    echo "Stopped before publishing. Cargo.toml and Cargo.lock now say $version."
    echo "To undo that: git checkout -- Cargo.toml Cargo.lock"
}
trap undo ERR

python3 - "$version" <<'EOF'
import re, sys
version = sys.argv[1]
toml = open("Cargo.toml").read()
toml = re.sub(r'(\[package\]\nname = "kiln-rs"\nversion = ")[^"]+(")', rf'\g<1>{version}\g<2>', toml, count=1)
open("Cargo.toml", "w").write(toml)
lock = open("Cargo.lock").read()
lock = re.sub(r'(name = "kiln-rs"\nversion = ")[^"]+(")', rf'\g<1>{version}\g<2>', lock, count=1)
open("Cargo.lock", "w").write(lock)
EOF
grep -q "^version = \"$version\"" Cargo.toml || { echo "Could not set the version in Cargo.toml."; false; }

mkdir -p dist
rm -f dist/kiln-linux-x86_64 dist/kiln-windows-x86_64.exe dist/kiln-setup-windows-x86_64.exe \
      dist/kiln-blender-scripts.zip dist/kiln-engine-linux-x86_64.tar.gz dist/kiln-engine-windows-x86_64.tar.gz \
      dist/kiln-templates-desktop.zip dist/kiln-templates-web.zip dist/kiln-templates-android.zip \
      dist/kiln-csharp-linux-x86_64.tar.gz dist/kiln-csharp-windows-x86_64.tar.gz dist/SHA256SUMS.txt

echo "== Linux"
nice -n 19 cargo build --profile dist
cp target/dist/kiln-rs dist/kiln-linux-x86_64

echo "== Windows and the Blender scripts"
tools/build_windows.sh

files=(dist/kiln-linux-x86_64 dist/kiln-windows-x86_64.exe dist/kiln-setup-windows-x86_64.exe dist/kiln-blender-scripts.zip)

if [ "$engine" = yes ]; then
    echo "== Engine, Linux"
    tools/build_engine_linux.sh
    echo "== Engine, Windows"
    TC="$LLVM_MINGW"
    PATH="$TC/bin:$PATH" SCONS_ARGS="use_mingw=yes use_llvm=yes ${SCONS_ARGS:-}" tools/build_engine_windows.sh
    files+=(dist/kiln-engine-linux-x86_64.tar.gz dist/kiln-engine-windows-x86_64.tar.gz dist/kiln-templates-desktop.zip)
    if [ "$templates" = all ]; then
        echo "== Export templates, every platform"
        platforms="linux windows web android"
        files+=(dist/kiln-templates-web.zip dist/kiln-templates-android.zip)
    else
        echo "== Export templates, Linux and Windows only: the engine changes since $previous are desktop-only, web and Android keep their packs"
        platforms="linux windows"
    fi
    PATH="$TC/bin:$PATH" KILN_WINDOWS_ARGS="use_llvm=yes" KILN_TEMPLATES_PLATFORMS="$platforms" tools/build_templates.sh
    # One download per platform group, so each game fetches only the players it exports to (Android is the biggest
    # and least used). Forge finds them by these names.
    (cd dist/templates && v=$(ls -d */ | grep -v '^slim/$' | tr -d /) && [ "$(echo "$v" | wc -l)" = 1 ] \
        && zip -q -r ../kiln-templates-desktop.zip "$v/version.txt" "$v"/linux_* "$v"/windows_* slim \
        && if [ "$templates" = all ]; then
            zip -q -r ../kiln-templates-web.zip "$v/version.txt" "$v"/web_* \
            && zip -q -r ../kiln-templates-android.zip "$v/version.txt" "$v"/android_*
        fi)
    echo "== C# pack, Linux and Windows"
    tools/build_csharp.sh
    files+=(dist/kiln-csharp-linux-x86_64.tar.gz dist/kiln-csharp-windows-x86_64.tar.gz)
fi

for f in "${files[@]}"; do [ -s "$f" ] || { echo "Missing or empty: $f"; false; }; done
(cd dist && sha256sum "${files[@]#dist/}" > SHA256SUMS.txt)
files+=(dist/SHA256SUMS.txt)

trap - ERR
echo
echo "Built Kiln $version (engines: $engine$([ "$engine" = yes ] && echo ", templates: $templates")):"
ls -la "${files[@]}"
echo "Notes: $notes"
read -r -p "Commit, tag, push and publish v$version now? [y/N] " answer || answer=""
if [ "$answer" != "y" ]; then
    undo
    exit 1
fi

# Cargo.toml on release already names the next stable version (docs/releasing.md), so there may be nothing to commit.
git diff --quiet Cargo.toml Cargo.lock || git commit -q -am "Version $version"
git tag -a "v$version" -m "$notes"
git push origin HEAD "v$version"

gh release create "v$version" --repo "$RELEASES_REPO" --draft --title "Kiln $version" --notes "$notes" "${files[@]}"
gh api "repos/$RELEASES_REPO/releases/tags/v$version" --jq '.assets[] | "\(.name) \(.digest)"' | while read -r name digest; do
    [ "$name" = SHA256SUMS.txt ] && continue
    [ "${digest#sha256:}" = "$(sha256sum "dist/$name" | cut -d' ' -f1)" ] || { echo "Upload damaged: $name. The release is still a draft."; exit 1; }
done
gh release edit "v$version" --repo "$RELEASES_REPO" --draft=false --latest

echo "Published: https://github.com/$RELEASES_REPO/releases/tag/v$version"
echo "Still by hand: the website (../kiln-site: VERSION and CHANGES in build.py, then ./deploy.sh fractal)."
