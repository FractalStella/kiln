#!/usr/bin/env bash
# For GitHub Actions (engine_tests.yml): finds a finished build saved as the artifact NAME, so it is not built again.
# Artifacts, not caches: a run reads only its own branch's and the default branch's (master) caches, but any artifact.
# Writes name=NAME and run=<id of the run that holds it, empty when none does> to GITHUB_OUTPUT. Needs GH_TOKEN.
# release and main ship what they take, so they accept only what release or main built.
set -euo pipefail
name=$1
ours='(.workflow_run.head_branch == "release" or .workflow_run.head_branch == "main")'
accept=true
case "$GITHUB_REF" in refs/heads/release | refs/heads/main) accept=$ours ;; esac
run=$(gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?name=$name&per_page=100" --jq \
  "[.artifacts[] | select((.expired | not) and .workflow_run.head_repository_id == .workflow_run.repository_id and $accept)]
   | (map(select($ours)) + .)[0].workflow_run.id // empty")
printf 'name=%s\nrun=%s\n' "$name" "$run" >> "$GITHUB_OUTPUT"
if [ -n "$run" ]; then echo "$name: saved by run $run"; else echo "$name: not saved yet, building it"; fi
