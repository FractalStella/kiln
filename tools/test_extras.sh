#!/usr/bin/env bash
# Puts in place what a few engine tests need beyond the engine, on a machine that has never run Kiln (CI):
#   csharp      the C# setup in target/csdata (tools/test.sh points KILN_CSHARP_DATA there): Kiln's C# pack from the newest
#               kiln-releases release that has one, plus the .NET SDK and the C# checker at the URLs and checksums Kiln
#               itself uses (read from src/services/csharp/install.rs, so they never drift).
#   templates   Godot 4.7-stable's own Linux export templates, linked into every test slot's home (tools/test.sh gives
#               each slot its own HOME), for the export tests. Stock templates: Kiln's own are not published yet.
#               KILN_TEMPLATES_CACHE (default ~/.cache/kiln-test-templates) keeps them, so the 1.3 GB archive is
#               downloaded once.
# Usage: tools/test_extras.sh [csharp] [templates]   (no argument: both). Linux only.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$(pwd)"
what=("$@"); [ ${#what[@]} -gt 0 ] || what=(csharp templates)
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT

# The Linux value of a constant in install.rs: the string literal after its "} else {".
linux_const() {
  awk -v name="const $1:" 'index($0, name) {f=1} f && /else/ {g=1; next} f && g && /"/ {sub(/^[^"]*"/, ""); sub(/".*$/, ""); print; exit}' \
    src/services/csharp/install.rs
}

csharp() {
  local data="$ROOT/target/csdata" pack url sum
  if [ -x "$data/dotnet/dotnet" ] && [ -d "$data/csharp/engine/GodotSharp" ] && [ -d "$data/csharp/roslyn" ]; then
    echo "C#: already in $data"; return
  fi
  pack=$(awk -F'"' '/const PACK_NAME/ {print $4}' src/services/csharp/install.rs)
  read -r url sum < <(curl -fsSL -H 'Accept: application/vnd.github+json' ${GH_TOKEN:+-H "Authorization: Bearer $GH_TOKEN"} \
    'https://api.github.com/repos/FractalStella/kiln-releases/releases?per_page=12' \
    | python3 -c 'import json,sys
name = sys.argv[1]
for r in json.load(sys.stdin):
    for a in r.get("assets", []):
        if a["name"] == name and not r.get("draft"):
            print(a["browser_download_url"], (a.get("digest") or "sha256:").split(":", 1)[1]); sys.exit()' "$pack")
  [ -n "${url:-}" ] || { echo "C#: no kiln-releases release has $pack" >&2; exit 1; }
  echo "C#: $url"
  curl -fsSL -o "$work/pack.tar.gz" "$url"
  [ -z "${sum:-}" ] || echo "$sum  $work/pack.tar.gz" | sha256sum -c --quiet -
  curl -fsSL -o "$work/sdk.tar.gz" "$(linux_const SDK_URL)"
  echo "$(linux_const SDK_SHA512)  $work/sdk.tar.gz" | sha512sum -c --quiet -
  curl -fsSL -o "$work/roslyn.nupkg" "$(linux_const ROSLYN_URL)"
  echo "$(linux_const ROSLYN_SHA256)  $work/roslyn.nupkg" | sha256sum -c --quiet -
  # The same layout as Kiln's own installer (src/services/csharp/install.rs run): csharp/{engine,nupkgs,templates,roslyn}, dotnet/.
  rm -rf "$data"; mkdir -p "$data/csharp/roslyn" "$data/dotnet"
  tar -xzf "$work/pack.tar.gz" -C "$data/csharp"
  tar -xzf "$work/sdk.tar.gz" -C "$data/dotnet"
  unzip -q "$work/roslyn.nupkg" -d "$data/csharp/roslyn"
  echo "C#: ready in $data"
}

templates() {
  local cache="${KILN_TEMPLATES_CACHE:-$HOME/.cache/kiln-test-templates}" version=4.7.stable
  local tpz=Godot_v4.7-stable_export_templates.tpz
  local sha512=1035dfde4edcc2472bb0c0b9610ce3ee9302642c2b9957e9066372f9f6bb759ab250c8887551a66f0bc5f51bbd9a58bb45e33a0f29844e97615a9b1138c1120e
  if [ ! -f "$cache/$version/linux_debug.x86_64" ]; then
    echo "Templates: downloading $tpz (1.3 GB)"
    curl -fsSL -o "$work/$tpz" "https://github.com/godotengine/godot/releases/download/4.7-stable/$tpz"
    echo "$sha512  $work/$tpz" | sha512sum -c --quiet -
    unzip -q -o "$work/$tpz" templates/version.txt templates/linux_debug.x86_64 templates/linux_release.x86_64 -d "$work"
    rm -rf "$cache/$version"; mkdir -p "$cache"
    mv "$work/templates" "$cache/$version"
    chmod +x "$cache/$version"/linux_*.x86_64
  fi
  # tools/test.sh numbers its slots from 0 (xargs --process-slot-var) and reruns failures in a slot named retry.
  for slot in 0 1 2 3 4 5 6 7 retry; do
    dir="$ROOT/target/testhome/slot$slot/.local/share/godot/export_templates"
    mkdir -p "$dir"
    [ -e "$dir/$version" ] || ln -sfn "$cache/$version" "$dir/$version"
  done
  echo "Templates: $version linked into every test slot"
}

for w in "${what[@]}"; do
  case "$w" in
    csharp) csharp ;;
    templates) templates ;;
    *) echo "unknown: $w (csharp, templates)" >&2; exit 1 ;;
  esac
done
