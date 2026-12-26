# The Linux login session

`BEUI_PLATFORM=drm be-host --desktop` runs be-host on the displays and input devices themselves
(projects/be3/guides/desktop/linux.md). This guide is what only that mode does. Most of it lives in be-host's
`src/login_session/` and in `projects/be3/crates/beui-platform-drm`.

Ways out: Quick settings' Log out; Ctrl+Alt+Backspace quits at once, as does holding four fingers
on a touchscreen for three seconds; Ctrl+Alt+F<n> switches terminals.

## Installing it

    ./scripts/buck run //projects/be3/crates/be-host:install-login-session [-- PREFIX]

installs be-host with its apps in `PREFIX/lib/be-host` (`/usr/local` by default), links
`PREFIX/bin/be-host`, and writes `/usr/share/wayland-sessions/be-host.desktop` (from
`src/login_session/be-host.desktop`) whatever the prefix, since LightDM's slick-greeter never reads
`/usr/local/share`. It also adds the entry to a LightDM `sessions-directory` that leaves that one
out, a line to `/etc/greetd/environments` when that file exists, `/etc/pam.d/be-host` unless
one is there, and the screenshot portal's `be-host.portal` and `be-host-portals.conf` under
`/usr/share/xdg-desktop-portal` (projects/be3/guides/desktop/linux_services.md, Screenshots). `PREFIX/bin/be-host --uninstall-login-session [PREFIX]` removes exactly what
`PREFIX/lib/be-host/installed.json` records, leaving anything someone changed since.

- It installs exactly the files the program's stage (projects/monorepo/crates/be-tool-buck) listed in `program-files.txt`, and refuses
  a directory without that list, its root (`be_root.wasm`) or an app in
  `apps.json` whose module is there.
- `src/login_session/install.rs` plans every change and `install/changes.rs` checks each
  destination can be written before anything is. Without root it reruns under sudo; with a prefix
  of one's own (`~/.local`) only the files outside it go through sudo
  (`--apply-login-session-changes`, reading them on stdin). Nothing in `$HOME` is written as root.
  A failed install leaves nothing behind; a repeat install swaps a staged `lib/be-host.new` in.

## The log and problems

In a login session stdout and stderr (every `eprintln!`, panic backtrace and the output of programs
be-host starts) go to `$XDG_STATE_HOME/be-host/login-session.log` (the directory is the app id in
lower case; `be-host-dev` without bundle metadata). `login_session/log.rs` (`Cap`) keeps it under
4 MiB while keeping the session's start and latest output in it, and keeps the previous session's
log as `login-session.previous.log`. Memory statistics go beside it in `memory.tsv`
(projects/be3/guides/performance.md, Memory). The error that ends a session is also written to the original
stderr, for the journal under systemd or greetd.

Problems a person should see show as error toasts the host draws itself, top right, before and over
any shell: `beui_platform_drm::Problems` (displays, input), `Compositor::on_failure` (a program
that could not run), all through `notices::report`; `notices::report_with` adds a Copy report.

## Panics

be-host-base's `panic_guard` sorts panics by where they happen. Inside `be_wasm_panic::contain`
a panic stops only that app or guest, the shell included (projects/be3/guides/desktop.md, A shell that
stops), while the compositor and its clients keep running; a D-Bus task ends alone with a
toast; a password check that panics fails. Any other panic is be-host's own: in a window it shows its error screen, and in a
login session it ends the session through `Session::end`, so the console and display manager come
back instead of a frozen screen.

## Screens turning off

After the display settings' "Turn off screens after", for which the root waits (`host.idle`), it
has the host turn the displays off (`host.displays-off`), which turns the CRTCs off
(`DisplayControl::set_blanked`) until somebody uses the session. be-host tells the
compositor of each frame that carries input (`Compositor::used`), which hands over the frame
clock's time of the last (`idle_since`), so the root counts to the exact time however far apart
frames are, from the last use however late it asked (a time changed meanwhile, a root started
again), and a frame carrying input never locks; it is moved on while a
shown window's `zwp_idle_inhibitor_v1`, and answers `ext_idle_notifier_v1` the same way. Switching
back from another terminal counts as a use too, and turns the screens on (`DisplayControl::take_woken`).

The input that wakes the screens reaches nothing: the platform's `WakeGate` (`wake.rs`) drops it,
everything for `GRACE_USEC` after, and the releases of what it dropped, while releases of presses
delivered before still arrive so no key sticks. The platform reports the wake through
`DisplayControl::take_woken` and be-host passes it to `Compositor::used`.

## Switching terminals

Whatever runs on the other terminal reprograms CRTCs, connectors and planes, so nothing the
platform cached survives. `runner/recovery.rs` drops every output while the device is paused, resets the
device to everything off on return, and builds outputs again for what is connected, so the first
frame is a full modeset. A frame that cannot be shown rebuilds its output once; a second failure
stops that output and is reported once through `Problems`. Keys held when the session left are
released on return, since their releases went to the other terminal, except the key that
switched, whose press the session kept; a new keymap likewise takes over the keys held under the
old one. A key goes into the session only on its first press and last release across the seat
(libinput's `seat_key_count`), so with two keyboards holding it, letting go on one keeps it held.

## Power and logging out

The power row sends `power::request(PowerAction)`; `src/login_session/power.rs` (`Power`, kept on
Linux whether or not in a login session) decides, and `logind.rs` talks to `org.freedesktop.login1`.

Log out, restart, power off, and closing be-host's window while programs are open (which in a login
session is logging out) start an *ending*: `PowerAvailability::ending` is published first, and only
then are programs asked to close, so the shell keeps a placeholder for each (projects/be3/guides/desktop.md,
Program windows). There is no time limit. The desktop app's ending toast answers with
`power::answer_ending`: `Cancel` leaves the remaining programs open, `EndNow` ends with them open.
Once they have gone (or at `EndNow`) the window closes as it does when asked from outside: with
something unsaved the root asks first (`host.close-asked`), and staying open
(`host-command.stay-open`) cancels the ending. Only then is logind asked to restart or power off,
from when on the ending cannot be cancelled; a refusal ends it as Cancel does. `Session::end` then drops be-host, the outputs, input, the DRM device (restoring
the console) and the seat, in that order.

A shutdown be-host did not ask for (`systemctl poweroff`, another session's) comes as SIGTERM: it
closes as the system stopping it does (projects/be3/guides/apps/runtime.md, `stopping`), with no
question. The programs may be stopped with it, so it publishes an ending that is too late to cancel
(`Power::stop`), and the shell keeps their places.

## The lock screen

Under `--desktop` the screen locks on Super+L, the power row's Lock, once the session was idle
for the display settings' "Lock the screen after" (the root's `host.lock-session`), and in a login session on logind's `Lock` and before every suspend:
`LoginSession` holds a logind `delay` inhibitor and releases it once the lock has been drawn twice
(`src/login_session/sleep.rs`). `lock.rs` is the state machine and `ScreenLock` runs it.
The root draws the lock screen and asks the host through `be3:root`'s lock calls
(`src/root/platform.rs`): be-root locks on Super+L and the palette's Lock with `host.lock-session`. A
frame that drew the lock screen in every window it has open, each at its display's size, says so (`frame-done.locked`): while the session is locked the host
shows only such frames, so after a lock request or a resume the window shows nothing new until one
comes, and the login session counts them as the lock drawn. Input waits for the first of them too
(`Shown::holds_input`), as the root routes it over the layers it drew last.
With no display plugged in, the screens off, or another terminal on them, the platform runs the
program once a second without presenting it (`Session::unseen`), so the session still locks, up to
three seconds late as it takes a frame to ask for the lock and one to draw it, and draws what it
last ran before a display shows it again.
logind's `Unlock` is not obeyed; only a password unlocks.

- **The password** is checked by PAM (`pam.rs`, libpam `dlopen`ed on a thread) with the service
  `be-host` when `/etc/pam.d/be-host` exists, else `login`. Only `Verdict::Accepted` for the attempt
  in flight unlocks; every error leaves it locked. Attempts after the third wait, doubling up to a
  minute. Under `:dev` the VM's user needs a password (`passwd`) to try it.
- **Input** behind the lock: the lock overlay holds the focus and pointer, so no window or app is
  forwarded anything, and host and window key listeners hear only media keys. `Compositor::set_locked`
  lets go of every held button, finger, pen and gesture, and of popups. Idle inhibitors are ignored while locked.
  `ScreenLockedWatch` hides notification toasts. `ext-session-lock-v1` is not implemented.

## Rotation and pointing devices

A screen's rotation (`DisplaySettings::screen_rotations`, be-lib-ui-types' `DisplaySetup::rotation`) turns its picture
clockwise on the panel. The platform's `Screen` lays out and draws upright at the turned size
(`Rotation::turned`), so beui and Wayland clients only see an upright screen with
`Transform::Normal`, and turns it onto the scanout buffer on the GPU (`gpu.rs`, `rotation.rs`). It
never asks the plane to rotate, which most display devices, the PineNote's included, cannot do. A
rotation applies live and is never asked to be kept. `be_sdk_beui::RotationPicker` is the picker
for both the Display page and the Status bar's rotate button; both write through
`LayeredSettings::this_device`.

Absolute input (touchscreens, tablets) arrives in the panel's orientation and is turned back
(`layout::absolute`) onto the display its device belongs to. `pointing.rs` picks that display:
Settings > Input's choice (`InputSettings::displays`), else udev's `WL_OUTPUT`, else the only
display, else the one whose physical size matches the device's, else the built-in panel for a
touchscreen; a tablet with no screen spans every display. The host reports its own pick as
be-lib-ui-types' `PointerDevice::pointing` (shown as Automatic).

## Input remaps

In a login session keys, mouse buttons and wheel notches can be remapped before anything sees them,
by a *remapper*: a WebAssembly module an app ships as data, given a config the app's editor writes.

- **Settings.** A remapper is a block of the `InputRemapper` type (`be_block_input::InputRemapper`),
  whose content is an envelope the host reads without the app: app id, module path in the app's
  data, and opaque config bytes. The input settings' `remapper` (`RemapperChoice`) picks one, shared
  or per profile. Any app can offer a remapper by declaring an editor for that type.
- **The shipped one** is the settings app's Input Remaps editor (`be-app-settings`, `input_remaps`):
  TOML config stored exactly as written, edited in place through `be_lib_remap::edit`
  (`toml_edit`). Its editor shows rules as key caps and never needs a key name typed: keys come
  from a picker (Press it, through `InputCaptureWatch`; Mouse; All keys, listed from
  `be_lib_remap::names`), with a typed name or code, read as the TOML reads it, as the fallback.
  A program group is picked from `OpenProgramsWatch` and `ProgramsWatch`; the TOML itself is
  behind an "Edit as TOML" switch. The picker is a card pointing at the control that opened it. A
  new rule is `{ on = "", send = "" }`, nothing to nothing: a rule with nothing pressed reads and
  does nothing until a key is picked, and `send = ""` (or `tap = ""`) sends nothing, which disables
  what is pressed (`Action::NOTHING`). Its module is `projects/be3/crates/be-lib-remap-module` (staged as `remapper.wasm`), which
  runs `be-lib-remap`'s engine and text reader (`be_lib_remap::text`, key names in
  `be_lib_remap::names`). Rules can be scoped to a window by executable, program id or title.
- **The protocol.** A module is a pure guest (projects/be3/guides/app_libraries.md, Pure guests): each frame it
  is sent is a `be_lib_remap::protocol` request in be-wasm-schema's format, answered with one frame.
  `be-host-remap-host` runs it in the sandbox (`be_wasm_host::sandbox`), on a thread and isolate
  of its own with a memory cap. It sends `Start` when the remaps should run and never waits for
  its answer: input passes through as it is until it comes (`Remapper::poll`, which the instance's
  wake reaches through the host's frame). Should the keys held or the window have changed by then,
  it starts them again with what is true now, as a call, so keys pressed meanwhile reach them; a
  failed start leaves those keys to be let go as they are. Input waits only for a call's answer,
  up to `Limits::call` (100 ms). A start must be answered within `Limits::start` (5 s) on the input
  clock, which the session's input timer comes for (`Remapper::deadline`). An answer not given in
  time is a failure, and dropping the instance terminates it; a module that hangs in `Start` so
  spins for up to three times 5 s before it stops.
- **Failing open.** On any failure the host releases everything the module held, passes the input
  through, toasts, and starts the module again with the next frame or input; after three failures in a minute, or
  an unreadable config, it stays off until the remapper changes. Ctrl+Alt+Backspace, Ctrl+Alt+F<n>,
  Super+L and Super+Escape never reach the module, and nothing does while the screen is locked, so a
  module can neither trap the session nor read the password. Those keys go out with the modifiers
  physically held, and a modifier so pressed is released with its own release, whatever the rules
  make of it. The release of a key the remapper never saw go down (it was installed, or the session
  came back to its terminal, while the key was held) passes through as it is.
- **Which runs.** The stack's instance reads the remapper block the input settings it holds
  name (be-host-core's `remap::Remap`, which takes a module only from an app with an
  `InputRemapper` editor) and answers what it runs, app, module and config, in the
  input configuration (be-lib-ui-types' `InputConfig::remap`), which the root hands the host
  (projects/be3/guides/blocks/workspaces.md, "Settings for the device itself"). Until the instance
  has read the settings and the block they name, it answers no input configuration and the host
  keeps running what it ran.
- **In the host.** be-host-desktop's `remap/linux.rs` fetches the module, compiles it off the session's thread and installs it in the frame the
  compile wakes (the loader keeps it on its way until then, so a config or module change meanwhile
  waits for it or drops it), reconfigures it when only the config changes (the next input runs
  the new rules), fetches it again with the next change if it could not be fetched or loaded, and the input
  configuration the host keeps names the last module and config, so remapping works from the first input. The DRM platform passes input
  through the `InputFilter` on `InputControl` after the `WakeGate`, delivers its output as if
  libinput had sent it, and `InputControl::inject` carries changes made outside input (releases on
  focus or lock). `Compositor::keyboard_window` names the focused window; its executable is the last
  part of its process's first argument (a Windows path for a Proton game). `RemapsWatch` reports the
  state to Settings, and is answered only where the filter runs.
- **Catching a chord.** A remap editor learns which key, button or wheel turn to remap by opening
  an `InputCaptureWatch` (with `Editor::watch_while`): the session catches input ahead of the
  remapper, by Linux input code, until the first chord, and keeps it from programs. The rules are
  `be_host_remap_host::capture`'s, and in be-sdk-api's doc comments; `remap/linux.rs` starts a capture at
  each opening (`watches::openings`) and stops it once no watch is open. A new watch is never told
  the chord an earlier one caught (`be_sdk_api::starts_anew`). But `watch_while`'s signal keeps the last chord after the
  watch closes, so an editor acts only on a chord caught while it listens, and listens on past a
  chord it cannot use by closing the watch for a frame and opening a new one (the picker does this
  for a wheel turn as a key to send).
