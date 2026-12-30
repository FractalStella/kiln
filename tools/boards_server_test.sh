#!/bin/sh
# Runs the boards server (server/boards) on this machine and tests it, alone and with Kiln.
cd "$(dirname "$0")/.." || exit 1
python3 tests/server/test_boards.py || exit 1
dir=$(mktemp -d)
port=18788
BOARDS_DB="$dir/boards.db" BOARDS_PORT=$port BOARDS_URL="http://127.0.0.1:$port" python3 server/boards/boards.py &
server=$!
trap 'kill $server; rm -rf "$dir"' EXIT
KILN_BOARDS_SERVER="http://127.0.0.1:$port" cargo test --profile quick --lib -- --ignored a_board_goes_to_a_real_server_and_away
