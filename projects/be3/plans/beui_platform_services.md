# What be-host's platform code does for any program

Depends on: none at the plan level; see each step.

## Goal

What differs by platform and what an ordinary beui program would want is beui's: in the contract
(`be-lib-window-system`, projects/be3/guides/beui/platforms.md) and its platforms, not in be-host's own code.
beui goes on knowing nothing of blocks, accounts or be3. Apps reach all of it through the host as today, so
their API does not change.

Each piece moves: be-host's copy goes, and the launcher's, and be-host uses the contract like any program.

## The shape

Nothing of this is a loose callback of be-host's:

- **A request** (open a link, show a notification) is a method of `PlatformHandle`, as `share` is, with a way to
  ask whether the platform can, where some can't.
- **A condition** (the time zone) is reported to the app when it changes, as what a window reports is.
- **Something inbound** (opened with, being stopped) is an event of the contract.
- The dummy platform does all of it too, settable and readable by a test, and the conformance suite asks every
  platform for it.

## Steps

1. **What beui visibly lacks.** Five small ones:
   - **Opening a link** (`be-host-base/src/platform/browser.rs`, and the launcher's own copy for Android), with
     the web's answer that a tab was blocked. A styled `Link` with an `href` then opens it natively too, where today
     only a screen reader is told of it.
   - **The local time zone** (`be-host-base/src/platform/utc_offset.rs`), and its changes, so that "now" and "today"
     are right in a standalone program. `be-root/src/guest/lock.rs` reads the offset once; it follows too.
   - **The system stopping the program** (`be-host/src/stopping.rs`: SIGTERM, SIGHUP, Ctrl+C, the end of a Windows
     session): one event that can't be refused and says how long is left, beside `close_requested`, which can.
   - **Reading a picked or dropped file by range** (`be-host/src/dropped.rs`): one reader for the four forms of a
     `FileSource`.
   - **The threads a frame waits on** (`be-host/src/frame_threads.rs`): the platform and the runner hold Android's
     performance hint session and the priorities; a program only names threads of its own.
2. **What the program was opened with.** Depends on: step 1. One event for a link, files and a pressed notification, at the start
   and while running, which says which window it came to, if any (projects/be3/plans/android_activities.md). It
   replaces `MainActivity.openPressed`, `web_links.rs` and what the desktop's second start hands over.
3. **One instance.** Depends on: step 2. A program that asks for it runs once: a second start hands what it was
   opened with to the first, which raises its window (`be-host/src/instance.rs`).
4. **Notifications of this device.** Depends on: step 2. Asking for the permission, showing one, taking it back, and hearing it
   pressed (step 2's event), for the web, Android and Linux, and for Windows and macOS. In be3 they come out of
   the push code (`Push.java`, the service worker). Taking other programs' notifications, as the desktop shell does, stays be3's.
5. **Receiving a push.** Depends on: step 4. UnifiedPush on Android and the service worker on the web: registering,
   the endpoint and its changes, and the bytes that arrive, also with no window open. What is registered with be3's
   server, decrypting, and what a press opens stay be-host's. It names no be3 in beui's Java or JavaScript.
6. **Sound and the data directory.** Sound output (`be-host-audio`) takes plain PCM already: it becomes a library
   beside beui that names no host and that a program without be-host can use. One helper finds a program's own
   directories, for `RunOptions`' configuration and be-host's `directories-next` alike; where be-host's data lies
   does not change.

Code for Windows, macOS and Android is compile-checked and reviewed; behaviour is tested on Linux, the dummy
platform, the web, and CI's Android emulator where its start reaches it.

## Not part of it

- Memory pressure, mains power, whether the person is away, and heat: not now.
- The desktop shell's services (tray, media, Wi-Fi, screenshots, the lock screen, login session, power, other programs'
  windows), display and input settings, wasm, the sandbox, GPU sharing, crash reports, networking, and the launcher's
  installing of APKs: be3's.
