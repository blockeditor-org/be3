#!/bin/sh
#
# Serves a web bundle with Caddy (bundle.Caddyfile) on DEFAULT, a loopback
# HOST:PORT, or on the address given with --addr after `--`: what
# `./scripts/buck run` of a web_program with serve (projects/be3/buck/wasm/defs.bzl) runs.
# Caddy listens only on HOST; `--addr 0.0.0.0:PORT` is how to reach it from
# another machine (projects/be3/guides/hosting.md, "Listening").
#
#   serve-bundle.sh CADDY CADDYFILE DEFAULT BUNDLE [--addr HOST:PORT]
set -eu
caddy="$1" caddyfile="$2" address="$3" bundle="$4"
shift 4
case "$*" in
    "") ;;
    "--addr "*) [ $# -eq 2 ] && address="$2" || { echo "Expected --addr HOST:PORT." >&2; exit 1; } ;;
    *) echo "Unknown arguments $*; expected --addr HOST:PORT." >&2; exit 1 ;;
esac
case "$address" in
    *:*) ;;
    *) echo "--addr takes HOST:PORT, such as 127.0.0.1:8080, not $address." >&2; exit 1 ;;
esac
# The site Caddy answers on: any Host when the address is a wildcard, else
# only the names it is served as, so a page that rebinds its own name to
# loopback is not answered (projects/be3/guides/hosting.md, "Listening").
port="${address##*:}"
case "${address%:*}" in
    0.0.0.0 | "[::]") site="http://:$port" ;;  # verify: allow wildcard bind
    127.0.0.1 | localhost) site="http://127.0.0.1:$port, http://localhost:$port" ;;
    *) site="http://$address" ;;
esac
[ -x "$caddy/caddy" ] && caddy="$caddy/caddy" || caddy="$caddy/caddy.exe"
echo "Serving http://$address"
BUNDLE_BIND="${address%:*}" BUNDLE_SITE="$site" BUNDLE_ROOT="$(cd "$bundle" && pwd)" \
    "$caddy" run --adapter caddyfile --config "$caddyfile"
