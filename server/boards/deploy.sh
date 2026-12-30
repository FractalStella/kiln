#!/usr/bin/env bash
# Puts the boards server on a machine with Docker and (re)starts it. The boards and settings there stay.
#   ./deploy.sh user@host [folder there] [ssh key]
set -euo pipefail
HOST="${1:?say where: ./deploy.sh user@host [folder there] [ssh key]}"
DEST="${2:-/data/services/kiln-boards}"
SSH="ssh"
[ -n "${3:-}" ] && SSH="ssh -i $3"
cd "$(dirname "$0")"
$SSH "$HOST" "mkdir -p '$DEST/data'"
rsync -az --delete --exclude .env --exclude data/ --exclude __pycache__ -e "$SSH" ./ "$HOST:$DEST/"
$SSH "$HOST" "cd '$DEST' && docker compose up -d --build && docker compose ps"
