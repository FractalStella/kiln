#!/usr/bin/env bash
# Starts a release: sets the version, commits, tags and (after you confirm) pushes.
# The tag makes .github/workflows/release.yml test, build and publish to FractalStella/kiln-releases.
#   tools/release.sh 0.32.0 "What changed, written for users"
set -euo pipefail
cd "$(dirname "$0")/.."

version="${1:-}"
notes="${2:-}"

if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo 'usage: tools/release.sh X.Y.Z "what changed"'
    exit 2
fi
if [ -z "$notes" ]; then
    echo "Give the release notes as the second argument."
    exit 2
fi
if [ -n "$(git status --porcelain)" ]; then
    echo "Commit or stash your changes first."
    exit 1
fi
if git rev-parse -q --verify "refs/tags/v$version" >/dev/null; then
    echo "The tag v$version already exists."
    exit 1
fi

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

if ! grep -q "^version = \"$version\"" Cargo.toml; then
    echo "Could not set the version in Cargo.toml."
    exit 1
fi

git commit -q -am "Version $version"
git tag -a "v$version" -m "$notes"
echo "Committed and tagged v$version:"
echo "  $notes"
read -r -p "Push the commit and the tag now? [y/N] " answer || answer=""
if [ "$answer" = "y" ]; then
    git push origin HEAD "v$version"
    echo "Pushed. The release workflow is building it: see the Actions tab on GitHub."
else
    echo "Not pushed. Later: git push origin HEAD v$version"
    echo "To undo: git tag -d v$version && git reset --hard HEAD~1"
fi
