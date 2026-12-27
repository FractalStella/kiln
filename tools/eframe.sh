#!/bin/sh
# Kiln's eframe = the crates.io release + vendor/eframe.patch (see docs/dependencies.md, "Patched eframe").
#   tools/eframe.sh update 0.38.1   fresh crate from crates.io, re-apply the patch, bump the egui family in Cargo.toml
#   tools/eframe.sh save            after editing vendor/eframe by hand: rewrite vendor/eframe.patch from it
#   tools/eframe.sh diff            show what vendor/eframe changes against the crate it claims to be
cd "$(dirname "$0")/.." || exit 1
dir=vendor/eframe
patchfile=vendor/eframe.patch

current() { sed -n '/^\[package\]/,/^\[/s/^version = "\(.*\)"/\1/p' $dir/Cargo.toml | head -1; }

# Downloads eframe VERSION into $tmp/a (Cargo.lock dropped: the crate is built inside Kiln's workspace).
fetch() {
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  curl -sSfL -o "$tmp/e.crate" "https://crates.io/api/v1/crates/eframe/$1/download" || { echo "no eframe $1 on crates.io"; exit 1; }
  tar xzf "$tmp/e.crate" -C "$tmp" && mv "$tmp/eframe-$1" "$tmp/a" && rm -f "$tmp/a/Cargo.lock" || { echo "could not unpack eframe $1"; exit 1; }
}

# Unified diff from $tmp/a to $tmp/b, without timestamps so the patch file only changes when the code does.
make_patch() {
  (cd "$tmp" && diff -ruN a b) | sed -E 's/^(---|\+\+\+) ([^\t]*)\t.*/\1 \2/'
}

case "$1" in
  save|diff)
    fetch "$(current)"
    cp -r $dir "$tmp/b"
    find "$tmp/b" \( -name '*.orig' -o -name '*.rej' \) ! -name Cargo.toml.orig -delete
    if [ "$1" = diff ]; then make_patch; exit 0; fi
    make_patch > $patchfile
    echo "$patchfile: $(grep -c '^+++ ' $patchfile) files patched against eframe $(current)"
    ;;
  update)
    [ -n "$2" ] || { echo "usage: tools/eframe.sh update VERSION"; exit 1; }
    old=$(current)
    fetch "$2"
    rm -rf $dir && cp -r "$tmp/a" $dir
    if (cd $dir && patch -p1 --no-backup-if-mismatch -s < "../eframe.patch"); then
      ok=1
    else
      ok=0
    fi
    # The egui family moves together: one version for eframe, egui, egui-wgpu, egui_kittest and egui_system_font_provider.
    sed -i -E "/^(eframe|egui|egui-wgpu|egui_kittest|egui_system_font_provider) = /s/\"$old\"/\"$2\"/" Cargo.toml
    cargo update -q -p eframe -p egui -p egui-wgpu -p egui_kittest -p egui_system_font_provider 2>&1 | tail -5
    if [ $ok = 1 ]; then
      echo "eframe $old -> $2 with the Kiln patch. Next: tools/check.sh; drop the patch if upstream now has it."
    else
      echo "eframe $old -> $2, but the patch did not apply cleanly. Fix the spots listed above in $dir"
      echo "(each .rej file holds a hunk to redo by hand), delete the .rej files, then run tools/eframe.sh save."
      exit 1
    fi
    ;;
  *)
    sed -n '2,5p' "$0" | cut -c3-
    exit 1
    ;;
esac
