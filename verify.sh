#!/usr/bin/env bash
# Build and exercise the store at whatever step is currently checked out.
#
#   git checkout kv-step-07 && ./verify.sh
#
# This is the same script the course runs before recording, so it cannot drift from the video.
# Steps 6-8 print a session and exit. Steps 9-10 are servers: it starts one, talks to it, and
# stops it again.
set -uo pipefail
cd "$(dirname "$0")"
ED="--edition 2024"
BIN=$(mktemp -d)/store
trap 'rm -rf "$(dirname "$BIN")"' EXIT

echo "step: $(git describe --tags --exact-match 2>/dev/null || git rev-parse --short HEAD)"
rustc $ED -O main.rs -o "$BIN" || { echo "FAILED to compile"; exit 1; }

if grep -q "TcpListener" main.rs; then
  PORT=7$((RANDOM % 900 + 100))
  "$BIN" "127.0.0.1:$PORT" map & SRV=$!
  sleep 0.6
  printf 'SET user:42 rajesh\nGET user:42\nGET nope\nQUIT\n' \
    | timeout 5 nc 127.0.0.1 "$PORT" || echo "(install nc, or talk to 127.0.0.1:$PORT yourself)"
  kill $SRV 2>/dev/null; wait $SRV 2>/dev/null
else
  "$BIN"
fi
