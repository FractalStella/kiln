#!/bin/sh
# vendor/egui and vendor/eframe are those of crates.io with vendor/NAME.patch (docs/dependencies.md, "egui and eframe with a repair").
#   tools/vendor.sh update egui 0.38.1   puts that version there, with the repair
#   tools/vendor.sh save egui            after changing vendor/egui by hand: writes vendor/egui.patch again
set -e
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
name=$2
case "$name" in egui | eframe) ;; *) sed -n '2,4p' "$0" | cut -c3-; exit 1 ;; esac

# Puts version $1, as published, in $tmp/a.
fetch() {
  curl -sSfL -o "$tmp/$name.crate" "https://static.crates.io/crates/$name/$name-$1.crate"
  tar xzf "$tmp/$name.crate" -C "$tmp"
  mv "$tmp/$name-$1" "$tmp/a"
  rm -f "$tmp/a/Cargo.lock"
}

case "$1" in
  update)
    [ -n "$3" ] || { echo "usage: tools/vendor.sh update NAME VERSION"; exit 1; }
    fetch "$3"
    if ! (cd "$tmp/a" && patch -p1 --no-backup-if-mismatch) < "vendor/$name.patch"; then
      echo "The repair does not fit $name $3. vendor/$name is unchanged."
      exit 1
    fi
    rm -rf "vendor/$name"
    mv "$tmp/a" "vendor/$name"
    echo "vendor/$name is $3. Put it in the Cargo.toml files too, with its family, and run the tests."
    ;;
  save)
    fetch "$(sed -n '/^\[package\]/,/^$/s/^version = "\(.*\)"/\1/p' "vendor/$name/Cargo.toml")"
    cp -r "vendor/$name" "$tmp/b"
    # Without the times of the files, so that the patch only changes when the code does.
    (cd "$tmp" && diff -ruN a b || true) | sed -E 's/^(---|\+\+\+) ([^\t]*)\t.*/\1 \2/' > "vendor/$name.patch"
    ;;
  *) sed -n '2,4p' "$0" | cut -c3-; exit 1 ;;
esac
