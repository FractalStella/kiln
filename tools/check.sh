#!/bin/sh
cd "$(dirname "$0")/.." || exit 1
out=$(nice -n 19 cargo check --profile quick -j 12 --tests --message-format=short 2>&1); code=$?
printf '%s\n' "$out" | grep -E ': error|^error' | sort -u | cut -c1-240 | head -${1:-25}
[ $code -eq 0 ] && echo "compiles"
exit $code
