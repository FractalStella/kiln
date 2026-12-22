#!/bin/sh
# Pictures of every module, menu, window and right-click menu at 1600x900 and 1024x700, before and after your branch.
#   tools/shots.sh              GitHub builds and shoots this branch and the release it started from; the pictures land
#                               in target/shots/before and target/shots/after. Push your commits first.
#   tools/shots.sh here <dir>   shoot this checkout on this machine into <dir> (what GitHub runs).
# KILN_SHOT_TABS=paint,board (or home, pieces) limits the run. Forge with a game open needs KILN_GODOT.
cd "$(dirname "$0")/.." || exit 1

if [ "$1" = here ]; then
  [ -n "$2" ] || { echo "usage: tools/shots.sh here <dir>" >&2; exit 2; }
  mkdir -p "$2" || exit 1
  # Every ignored test whose name holds "shot": the sweep, the modules' own windows and Forge's review screens.
  KILN_SHOTS="$(cd "$2" && pwd)" KILN_AUDIO=off exec env -u WAYLAND_DISPLAY -u DISPLAY \
    cargo test --profile quick --lib shot -- --ignored --test-threads=1
fi

branch=$(git rev-parse --abbrev-ref HEAD)
repo=$(git remote get-url origin | sed 's/\.git$//' | awk -F'[/:]' '{print $(NF-1) "/" $NF}')
sha=$(git rev-parse HEAD)
[ "$(git ls-remote origin "refs/heads/$branch" | cut -f1)" = "$sha" ] || { echo "push $branch first: GitHub shoots what is pushed" >&2; exit 1; }
runs="repos/$repo/actions/workflows/tests.yml/runs?event=workflow_dispatch&head_sha=$sha"
newest() { gh api "$runs" --jq '.workflow_runs[0].id // 0'; }
old=$(newest)
gh api -X POST "repos/$repo/actions/workflows/tests.yml/dispatches" -f ref="$branch" -f "inputs[shots]=true" \
  -f "inputs[tabs]=${KILN_SHOT_TABS:-}" || exit 1
echo "started on GitHub, waiting (about half an hour)…"
while id=$(newest) && [ "$id" = "$old" ]; do sleep 10; done
while [ "$(gh api "repos/$repo/actions/runs/$id" --jq .status)" != completed ]; do sleep 60; done
result=$(gh api "repos/$repo/actions/runs/$id" --jq .conclusion)
# GitHub deletes the upload after 3 days. Artifacts come from *.blob.core.windows.net: a cloud session must allow it.
id_of="repos/$repo/actions/runs/$id/artifacts?name=shots"
artifact=$(gh api "$id_of" --jq '.artifacts[0].id // empty')
[ -n "$artifact" ] || { echo "no pictures: run $id ended '$result'" >&2; exit 1; }
rm -rf target/shots && mkdir -p target/shots || exit 1
zip=$(mktemp) && gh api "repos/$repo/actions/artifacts/$artifact/zip" >"$zip" && unzip -q "$zip" -d target/shots && rm -f "$zip" \
  || { echo "could not download the pictures of run $id" >&2; exit 1; }
echo "pictures in target/shots (run $id: $result)"
[ "$result" = success ]
