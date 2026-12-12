#!/usr/bin/env bash
# Puts a built test build on kiln.genofrac.com/downloads/preview: used by tools/release_preview.sh (Bliss) and the beta
# workflow (.github/workflows/beta.yml). rsync only, so it also works with a CI key that the server limits to rrsync.
#   tools/preview_deploy.sh VERSION FOLDER NEW_JSON PRUNE_LIST
#   FOLDER      the built files and their SHA256SUMS.txt
#   NEW_JSON    the channels.json to publish (tools/preview_manifest.py add)
#   PRUNE_LIST  older versions to remove, one per line (printed by the same command)
# Order: upload the folder, download every file back from the site and check its SHA256, and only then replace
# channels.json (rsync renames it into place), so nobody is offered a build that is missing or damaged.
# Where it goes:
#   KILN_PREVIEW_DEST=/some/folder   a local folder instead of the server (a dry run)
#   KILN_SITE_SSH        user@host (default fractal@ the site's server)
#   KILN_SITE_KEY        ssh key (default ~/.ssh/duster)
#   KILN_SITE_KNOWN_HOSTS  known_hosts file to trust only (CI); default: the user's own
#   KILN_SITE_DIR        the preview folder on the server (default /data/www/sites/kiln/downloads/preview; a key limited
#                        by rrsync to the site folder uses downloads/preview)
#   KILN_PREVIEW_URL     where the files are downloaded back from (default https://kiln.genofrac.com/downloads/preview)
set -euo pipefail
version="${1:?usage: tools/preview_deploy.sh VERSION FOLDER NEW_JSON PRUNE_LIST}"
folder="${2:?}"; new_json="${3:?}"; prune="${4:?}"
SITE="${KILN_PREVIEW_URL:-https://kiln.genofrac.com/downloads/preview}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+-(alpha|beta)\.[0-9]+$ ]] || { echo "Not a test build version: $version"; exit 2; }
[ -s "$folder/SHA256SUMS.txt" ] || { echo "No SHA256SUMS.txt in $folder"; exit 1; }

if [ -n "${KILN_PREVIEW_DEST:-}" ]; then
    target="$KILN_PREVIEW_DEST"
    mkdir -p "$target"
    rsh=()
else
    target="${KILN_SITE_SSH:-fractal@163.172.53.10}:${KILN_SITE_DIR:-/data/www/sites/kiln/downloads/preview}"
    ssh_cmd="ssh -i ${KILN_SITE_KEY:-$HOME/.ssh/duster} -o IdentitiesOnly=yes -o BatchMode=yes"
    [ -n "${KILN_SITE_KNOWN_HOSTS:-}" ] && ssh_cmd+=" -o UserKnownHostsFile=$KILN_SITE_KNOWN_HOSTS -o StrictHostKeyChecking=yes"
    rsh=(-e "$ssh_cmd")
fi

echo "== Upload $version"
rsync -r --times --partial "${rsh[@]}" "$folder/" "$target/$version/"

echo "== Check every file as it is served"
check=$(mktemp -d); trap 'rm -rf "$check"' EXIT
while read -r sum name; do
    name="${name#\*}"
    if [ -n "${KILN_PREVIEW_DEST:-}" ]; then
        got=$(sha256sum "$KILN_PREVIEW_DEST/$version/$name" | cut -d' ' -f1)
    else
        curl -fsSL --retry 3 -o "$check/file" "$SITE/$version/$name" || { echo "Cannot download $name back from the site."; exit 1; }
        got=$(sha256sum "$check/file" | cut -d' ' -f1)
    fi
    [ "$got" = "$sum" ] || { echo "Upload damaged: $name. channels.json was not changed, so nobody is offered it."; exit 1; }
    echo "ok $name"
done < "$folder/SHA256SUMS.txt"

echo "== channels.json"
cp "$new_json" "$check/channels.json"
rsync --times "${rsh[@]}" "$check/channels.json" "$target/channels.json"

# Removing a folder with rsync alone: sync an empty folder over the preview folder with --delete, limited by the filter
# to that one version, so nothing else is touched.
mkdir "$check/empty"
while read -r old; do
    [[ "$old" =~ ^[0-9]+\.[0-9]+\.[0-9]+-(alpha|beta)\.[0-9]+$ ]] || continue
    [ "$old" = "$version" ] && continue
    echo "== Remove $old"
    # The build is live by now: a failed clean-up only leaves an old folder behind.
    rsync -r --delete --include="/$old/***" --exclude='*' "${rsh[@]}" "$check/empty/" "$target/" \
        || echo "::warning::Could not remove $old; remove that folder by hand."
done < "$prune"
echo "Live: ${KILN_PREVIEW_DEST:-$SITE}/$version"
