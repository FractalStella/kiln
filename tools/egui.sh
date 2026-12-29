#!/bin/sh
# vendor/egui is egui from crates.io with vendor/egui.patch (docs/dependencies.md, "egui with a repair").
#   tools/egui.sh update 0.38.1   puts that version there, with the repair
#   tools/egui.sh save            after changing vendor/egui by hand: writes vendor/egui.patch again
set -e
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Puts egui VERSION, as published, in $tmp/a.
fetch() {
  curl -sSfL -o "$tmp/egui.crate" "https://static.crates.io/crates/egui/egui-$1.crate"
  tar xzf "$tmp/egui.crate" -C "$tmp"
  mv "$tmp/egui-$1" "$tmp/a"
  rm -f "$tmp/a/Cargo.lock"
}

case "$1" in
  update)
    [ -n "$2" ] || { echo "usage: tools/egui.sh update VERSION"; exit 1; }
    fetch "$2"
    if ! (cd "$tmp/a" && patch -p1 --no-backup-if-mismatch) < vendor/egui.patch; then
      echo "The repair does not fit egui $2. vendor/egui is unchanged."
      exit 1
    fi
    rm -rf vendor/egui
    mv "$tmp/a" vendor/egui
    echo "vendor/egui is $2. Put it in the Cargo.toml files too, with its family, and run the tests."
    ;;
  save)
    fetch "$(sed -n '/^\[package\]/,/^$/s/^version = "\(.*\)"/\1/p' vendor/egui/Cargo.toml)"
    cp -r vendor/egui "$tmp/b"
    # Without the times of the files, so that the patch only changes when the code does.
    (cd "$tmp" && diff -ruN a b || true) | sed -E 's/^(---|\+\+\+) ([^\t]*)\t.*/\1 \2/' > vendor/egui.patch
    ;;
  *) sed -n '2,4p' "$0" | cut -c3-; exit 1 ;;
esac
