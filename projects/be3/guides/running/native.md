# Running be-host natively

To see a change working, run be-host headless and drive it: projects/be3/guides/running/drive.md. This
guide is for what that does not cover.

## be-host's flags

An argument be-host does not know goes to its root unread (`host.arguments`): `--dev-workspace` is
be-root's (projects/be3/crates/be-root/src/lib.rs, `dev_workspace_server`), and one be-root does not know either
ends be-host with an error, unless a be-host already runs on its data directory: that one only
raises its window, and reads no argument of the second's.

- `--dev-workspace`: sign in to the first local account, making one named Dev if there is none
  (a local account has no server: projects/be3/guides/hosting.md, Local accounts and the default server),
  and open its organization on its My files workspace. `:dev` passes it.
- `--dev-workspace=URL`: the same on the server at URL: the first account saved for it, or else
  a sign-in with the token in `BE_ROOT_SECRET`, or through the browser without one. A device whose
  account already has a phrase waits on the unlock screen. Signed in with the token, it saves the
  first device's recovery phrase without asking, on a real server too; through the browser, it
  shows the phrase to write down, as any sign-in does. be-host takes the
  secret out of the environment and hands it to the root (`host.secret`), so the programs be-host starts do not inherit it. projects/be3/crates/be-host-tests'
  devices start this way (projects/be3/guides/testing_a_gui.md, 6).
- `--desktop` (every native platform): the desktop shell in a window; with `BEUI_PLATFORM=drm`
  (Linux), a login session on the displays themselves (projects/be3/guides/desktop/linux.md). `BEUI_PLATFORM=drm`
  without `--desktop` runs the workspace shell on the displays instead.
  `./scripts/buck run //projects/be3/crates/be-host:dev -- --desktop` drives the desktop shell headless.
- `--install-login-session [PREFIX]` and `--uninstall-login-session [PREFIX]` (Linux): install
  be-host as a login session, or remove it again (projects/be3/guides/desktop/login_session.md, Installing it).

## Data directories

The bundle's `build-info.json` selects be-host's identity: local builds, release ones included,
use `be-host-dev` (`~/.local/share/be-host-dev` on Linux), and deploy uses `be-host`. They keep separate
accounts, workspaces and caches.

One be-host runs on a data directory at a time: it holds an advisory lock on `instance.lock` there
(`src/instance.rs`), which the OS drops when it exits or crashes, and listens on localhost for a
second be-host, whose port and token it writes to `instance`. A second be-host on the same data
hands over to it (the running one raises its window, beui's `Windows::raise`) and exits; a second
`--desktop` or login session refuses with an error instead. To run two, give each its own
`XDG_DATA_HOME`, as `drive` and the host tests do.

## In a window

A change to the platform layer - beui-platform-winit's translation of keys, the pointer and
the clipboard, the native file dialog, the window's surface, IME, key repeat, a crash only a
real window shows - needs be-host in a real window, which in a container means a virtual X
display driven with xdotool. `./scripts/buck run //projects/be3/crates/be-host:native` runs it in a window,
with every app beside it. Install the tools first (`sudo apt-get install xvfb xdotool imagemagick`):

    Xvfb :99 -screen 0 1280x800x24 -nolisten tcp &
    export DISPLAY=:99
    BEUI_LAYERS=drive BEUI_DRIVE_SOCKET=/tmp/be-host.sock XDG_DATA_HOME=/tmp/be-host-data \
        ./scripts/buck run //projects/be3/crates/be-host:native -- --dev-workspace > /tmp/be-host.log 2>&1 &
    WINDOW=$(xdotool search --sync --onlyvisible --name '^be-host$' | head -n 1)
    xdotool windowfocus --sync $WINDOW

There is no window manager, so nothing else gives the window focus; if keys stop arriving,
`xdotool windowfocus --sync $WINDOW` gives it back. Then input goes through X and winit:

    xdotool mousemove --window $WINDOW 455 220 click 1
    xdotool type --window $WINDOW 'hello'
    xdotool key --window $WINDOW ctrl+z
    import -window $WINDOW shot.png

Without `--window $WINDOW`, keys go to whichever window has focus. `click 3` is the
right button and `click 4`/`click 5` scroll; `mousedown 1`, `mousemove` and `mouseup 1` drag.
xdotool's coordinates are the window's pixels, the same as the tree's, and with
the drive layer stacked `drive --socket=/tmp/be-host.sock tree` reads the tree and
`drive --socket=/tmp/be-host.sock settle` waits for the host to settle in between. xdotool
returns before the host has drawn, so settle before reading anything.

A window also shows how apps' frames arrive relative to each other, which the headless
platform hides: dragging workspace-ui's splitter between Files and an editor, say. Drag in
small steps (`mousedown 1`, then `mousemove` one step at a time) and run `import -window root`
after each step to see every frame. `WINIT_X11_SCALE_FACTOR=1.5` gives the window a fractional
scale.

To skip building every app, run the be-host that `:dev` unpacked
(`target/apps/dev-app-*/be-host`) in place of `:native`, with the variables above and the
`LD_LIBRARY_PATH` and `XDG_DATA_HOME` that `:dev` gives it (read them from `/proc/PID/environ`
of the headless copy, then stop that copy).

## Profiling

Profile a release build: `./scripts/buck run //projects/be3/crates/beui-demo:dev -m release` (or be-host's
`:dev`) runs it headless with debug info, ready for `drive`. The inspector's Perf tab
(projects/be3/guides/beui/programs.md, The inspector and the simulation tools) times each frame: `drive key ctrl+shift+i`,
`drive click '"Perf"'`, act, then read the Peak column from `drive tree`. Interaction covers
whatever the input ran, so a component built in response to a click counts there, not in
Layout. Take the median of several runs: the headless renderer draws on the CPU and competes
for the same cores. For perf, see projects/be3/guides/performance.md, Profiling.
