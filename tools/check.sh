#!/bin/sh
cd "$(dirname "$0")/.." || exit 1
code=0
warn=0
for edition in "" "--no-default-features --features kiln"; do
  out=$(nice -n 19 cargo check --profile quick -j 12 --tests --message-format=short $edition 2>&1) || code=1
  printf '%s\n' "$out" | grep -E ': error|^error' | sort -u | cut -c1-240 | head -${1:-25}
  # Only the count, to keep the output short; run cargo check yourself to read them.
  warn=$((warn + $(printf '%s\n' "$out" | grep -E ': warning' | sort -u | wc -l)))
done
[ $warn -gt 0 ] && echo "$warn warnings (must be 0: CI refuses them)"
[ $code -eq 0 ] && echo "compiles (Kiln Studio and Kiln)"
exit $code
