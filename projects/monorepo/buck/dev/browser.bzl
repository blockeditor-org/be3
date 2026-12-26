# What a browser test needs on a worker, where it runs: Node, Playwright and the headless Chromium it installs, all
# pinned downloads (projects/monorepo/buck/tools), and the libraries Chromium and Node load (third-party/sysroot:amd64-browser). Chromium runs as root, so a
# test's own script starts it with no sandbox.
BROWSER_ENV = {
    "BE3_CHROME": "$(location //projects/monorepo/buck/tools:chrome-headless-shell)/chrome-headless-shell",
    "LD_LIBRARY_PATH": "$(location //third-party/sysroot:amd64-browser)/usr/lib/x86_64-linux-gnu",
    "NODE_PATH": "$(location //projects/monorepo/buck/tools:playwright-modules)",
}
