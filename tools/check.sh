#!/bin/sh
cd "$(dirname "$0")/.." || exit 1
code=0
warn=0
# One compile job per ~2 GB of free memory (at most 12): more jobs than memory gets the compiler killed.
# KILN_JOBS overrides it.
free_gb=$(awk '/MemAvailable/ {print int($2 / 1048576)}' /proc/meminfo 2>/dev/null)
jobs=${KILN_JOBS:-$(( ${free_gb:-24} / 2 ))}
[ "$jobs" -lt 1 ] && jobs=1
[ "$jobs" -gt 12 ] && jobs=12
for edition in "" "--no-default-features --features kiln"; do
  out=$(nice -n 19 cargo check --profile quick -j $jobs --tests --message-format=short $edition 2>&1) || code=1
  printf '%s\n' "$out" | grep -E ': error|^error' | sort -u | cut -c1-240 | head -${1:-25}
  printf '%s\n' "$out" | grep -qE 'signal: 9|SIGKILL' && echo "the compiler was killed (out of memory): run again, or set KILN_JOBS lower (was $jobs)"
  # Only the count, to keep the output short; run cargo check yourself to read them.
  warn=$((warn + $(printf '%s\n' "$out" | grep -E ': warning' | sort -u | wc -l)))
done
[ $warn -gt 0 ] && echo "$warn warnings (must be 0: CI refuses them)"
[ $code -eq 0 ] && echo "compiles (Kiln Studio and Kiln)"
exit $code
