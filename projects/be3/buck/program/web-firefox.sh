#!/bin/sh
# Runs web-firefox-test.mjs with what lies beside this (firefox_program in drive.bzl), on a
# display of its own; arguments are passed on (--out=DIR). Xvfb, Mesa and the libraries Firefox
# loads are the machine's, as GitHub's Ubuntu runners have them.
here="$(cd "$(dirname "$0")" && pwd)"
if ! command -v xvfb-run > /dev/null; then
    echo 'Missing xvfb-run: apt-get install xvfb libgtk-3-0t64 libasound2t64' >&2
    exit 1
fi
NODE_PATH="$here/node_modules" exec xvfb-run -a -s '-screen 0 1280x800x24' \
    "$here/node/bin/node" "$here/scripts/web-firefox-test.mjs" --bundle="$here/web" --firefox="$here/firefox/firefox" "$@"
