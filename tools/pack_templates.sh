#!/usr/bin/env bash
# Zips dist/templates (tools/build_templates.sh) into the downloads Forge finds by name: kiln-templates-desktop.zip,
# kiln-templates-web.zip and kiln-templates-android.zip, one per platform group, so a game fetches only the players it
# exports to. Each holds kiln-patches-<pack>.txt, the id of the engine patches it was built from: Kiln replaces a pack
# whose id is not its own.
#   tools/pack_templates.sh desktop [web] [android]
set -euo pipefail
cd "$(dirname "$0")/.."
ID="$(tools/patches_id.sh)"
cd dist/templates
v=$(ls -d */ | grep -v '^slim/$' | tr -d /)
[ "$(echo "$v" | wc -l)" = 1 ] || { echo "dist/templates holds more than one version."; exit 1; }
for pack in "$@"; do
    case "$pack" in
        desktop) files=("$v"/linux_release.x86_64 "$v"/linux_debug.x86_64 "$v"/windows_release_x86_64.exe "$v"/windows_debug_x86_64.exe
                        slim/linux_release_2d.x86_64 slim/windows_release_2d_x86_64.exe) ;;
        web) files=("$v"/web_release.zip "$v"/web_debug.zip "$v"/web_nothreads_release.zip "$v"/web_nothreads_debug.zip) ;;
        android) files=("$v"/android_release.apk "$v"/android_debug.apk "$v"/android_source.zip) ;;
        *) echo "usage: tools/pack_templates.sh desktop [web] [android]"; exit 2 ;;
    esac
    for f in "${files[@]}"; do [ -s "$f" ] || { echo "Missing template: $f"; exit 1; }; done
    echo "$ID" > "$v/kiln-patches-$pack.txt"
    rm -f "../kiln-templates-$pack.zip"
    zip -q -r "../kiln-templates-$pack.zip" "$v/version.txt" "$v/kiln-patches-$pack.txt" "${files[@]}"
    ls -la "../kiln-templates-$pack.zip"
done
