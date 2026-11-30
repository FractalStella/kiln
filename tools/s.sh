#!/bin/sh
[ -z "$1" ] && { echo "usage: tools/s.sh PATTERN [path] [max-lines]"; exit 2; }
cd "$(dirname "$0")/.." || exit 1
pattern=$1; where=${2:-src}; most=${3:-40}
found=$(grep -rnoIE -e ".{0,60}($pattern).{0,100}" "$where")
printf '%s\n' "$found" | head -n "$most"
total=$(printf '%s' "$found" | grep -c '')
[ "$total" -gt "$most" ] && echo "... $total hits, showing $most"
exit 0
