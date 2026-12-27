#!/usr/bin/env bash
# Writes what a test job found as Markdown for the run page (.github/workflows/rework.yml): how many tests passed, and
# the name of each one that failed with the file it is in.
# Usage: test_summary.sh TITLE BUILD_LOG TEST_LOG (what cargo test printed; a missing log means that step did not run)
set -euo pipefail
title=$1 build=$2 tests=$3
echo "### $title"
if [ ! -f "$tests" ]; then
  echo "Did not build:"
  echo '```'
  { [ -f "$build" ] && grep -A6 -E '^error' "$build" | head -40; } || echo "no compiler error found, see the job's log"
  echo '```'
  exit 0
fi
awk '
  /^ +Running / { file = $0; sub(/^ +Running (unittests )?/, "", file); sub(/ \(.*/, "", file); gsub(/\\/, "/", file) }
  /^ +Doc-tests / { file = "examples in comments" }
  /^test .* \.\.\. / {
    name = $0; sub(/^test /, "", name); sub(/ \.\.\. .*/, "", name)
    if (/ \.\.\. ok$/) passed++
    else if (/ \.\.\. FAILED$/) { failed++; list = list "- `" file "`: `" name "`\n" }
  }
  # A crash ends a whole file, and cargo names only the program: any end but success or failed tests (101).
  /process didn.t exit successfully/ && !/\(exit (status|code): 101\)/ {
    program = $0; sub(/^[^`]*`/, "", program); sub(/`.*/, "", program); sub(/.*[\/\\]/, "", program); sub(/-[0-9a-f]+(\.exe)?( .*)?$/, "", program)
    crashed++; list = list "- `" program "` crashed: its last lines in the job log say where\n"
  }
  END {
    if (failed || crashed) printf "**%d failed**, %d passed\n\n%s", failed + crashed, passed, list
    else printf "%d passed\n", passed
  }
' "$tests"
