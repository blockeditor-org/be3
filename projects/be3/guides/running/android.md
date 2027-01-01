# Running be-host on Android

The Android emulator needs KVM. Check before anything else:

    test -r /dev/kvm && test -w /dev/kvm && echo ok

Without KVM the emulator's system image never becomes usable, even booted without
acceleration, so if that does not print `ok`, don't install the SDK or work around it. Claude
Code's cloud containers have no KVM. GitHub's runners do: the `run-android` job of
`.github/workflows/ci.yml` starts the APK of each pull request but the factory's, and of main, in the emulator, fails if the app
stops, shows nothing or does not come back after Back, opens two windows of beui's demo (Two windows, below), and keeps `app.log`, `logcat.txt` and `screen.png` as the run's `android-emulator`
artifact. It is not part of the gate, so look at it after a change to what Android runs.

## APK identities

The package id in the APK manifest determines the installed app and its private
storage. These variants install side by side:

| Target | Package id | Launcher label |
| --- | --- | --- |
| `:android` (local) | `com.be3.host.dev` | be-host (Dev) |
| `:android-dist` (CI and the build helper) | `com.be3.host.ci` | be-host (CI) |
| `:android-release` (deploy) | `com.be3.host` | be-host |
| beui-demo's `:android` | `com.be3.demo` | beui demo |
| be-tool-launcher's `:android` (local) | `com.be3.launcher.dev` | be3 launcher (Dev) |
| be-tool-launcher's `:android-release` (deploy) | `com.be3.launcher` | be3 launcher |

Every APK has version code 1: Android installs one over an installed one of the same code and key,
and refuses only a lower code.

Deploy can override be-host's id and label with `-c be3.android_id=ID` and `-c be3.android_label=LABEL`.
The Java activity remains `com.be3.host.MainActivity` in all variants; it is
independent of the installed package id. The bundle's JSON `program_id` does not
select the Android package or storage directory.

## The launcher

projects/be3/crates/be-tool-launcher is the app that installs and updates be-host on a phone. It
reads `live/downloads.json` on the mirror, which `./scripts/deploy` writes, downloads the APK it
names, checks its hash and hands it to Android, which asks the person. It says so when another
build of the app, or of the launcher itself, is deployed. Which build is installed it tells by the
hash of the installed APK, which Android keeps byte for byte, so a deployment signs the launcher
without a `build-info.json`: a launcher that did not change is the same file.

It installs only an APK of the package it asked for that is signed with its own key, so a launcher
signed with another, as `:android` is here, cannot install the deployed app. Android answers in
`InstallerAnswer`, which is not exported, by installer session, and what an earlier session says changes
nothing. Android shows no question of an app that nobody sees, so the launcher
asks again when it is seen. Android may stop the launcher as the person allows it to install apps: the APK
stays under its hash until it is installed, so it is not downloaded twice.

It also installs the app of any commit on a branch of the repository, as `com.be3.host.ci`, from the
build helper (projects/be3/guides/build_helper.md), whose key it asks for the first time. Its search finds pull
requests and branches and takes a commit's hash; each opens to its commits. A build goes on when the
launcher is closed, which asks after it again when it is opened (`builds.rs`). All these builds are
one package, signed with CI's key (`CI_CERTIFICATE` in `apps.rs`), so another commit's
installs over it and keeps its data. What a build cannot read of that be-host says itself
(it was lost at an update, or a newer version made it). Such an app does not sync with
the deployed server, which speaks its own build's protocol.

It lists the repository's pull requests and shows each one's conversation, read from GitHub without an
account (60 requests an hour), so it asks once for the list, again when the person says so or
comes back after ten minutes, and for commits only when they are opened. The branches come from
git's own listing, which does not count. Anyone can comment there: pictures come only from GitHub's own hosts,
within the limits of `pictures.rs`, the others are links, and only https links open. `:native` and `:dev` run it on a desktop to look at it, where it
installs nothing. What it asks of the network and the phone goes through its `Http` and `Device`
traits, which its tests answer.

## What an APK weighs

Native libraries are compressed in the APK (projects/be3/crates/be-tool-package, `apk.rs`), and a release build
links without debug sections. The symbols stay: be-host's panic reports read them. Android unpacks
the libraries as it installs and keeps the APK beside them, so the phone holds a little more than
if they were stored as they are, for much less to download:

| Release APK | Download, was | Download | Phone holds, was | Phone holds |
| --- | --- | --- | --- | --- |
| be-host | 335 MB | 192 MB | 335 MB | 347 MB |
| launcher | 103 MB | 25 MB | 103 MB | 117 MB |

Only the release APKs are not debuggable, so `adb shell run-as` reads the files of the others.

## Starting it

    ./scripts/buck run //projects/be3/crates/be-host:android
    ./scripts/android-emulator

The first command builds the APK into `target/android/be-host.apk`. The second boots the
emulator if it is not running, installs the APK if it changed, launches be-host, waits until
its root shows what it opened (the log line `be-host: the root shows`) and prints its log. It exits non-zero if
be-host died, or showed nothing or only that it loads for two minutes: its last `be-host: waiting for ...` line then says
what the start hangs on. It also fails if the screen is one plain colour once the splash screen
is gone, if a call into Java failed (logged as such), or if Back
does not leave be-host and the launcher does not bring it back, drawn on the surface it then has
(`beui: window 0 shows on a new surface`, once for each), in the same process. It
writes `logcat.txt`, `app.log` and `screen.png` to
`/tmp/be3-android`. `--apk PATH` installs a different APK, which is how to compare a
branch against main. The runner defaults to the dev package; for a CI or
deployed APK also pass `--package com.be3.host.ci` or `--package com.be3.host`.
`./scripts/android-emulator stop` shuts the emulator down.

### Two windows

    ./scripts/buck run //projects/be3/crates/beui-demo:android
    ./scripts/android-emulator windows

runs beui's demo in place of be-host and opens a top-level window from its Windows page
(projects/be3/guides/beui/platforms.md, Android). It fails if the window is not a task of its own, if
either is one plain colour once the other was over it, if Show makes another instead of bringing it back, if
closing it leaves its card, or if the demo stops. Its pictures (`window.png`, `main.png`,
`side-by-side.png`, `recents.png`) are for looking at: whether the system put the two side by side it does not
check.

The APK only carries arm64 code, and the emulator is x86_64, so be-host runs under
Android's arm64 translation. A native crash's backtrace stops at the translation layer
and does not show be-host's frames. Its stdout and stderr, where Rust's panic
messages go, are in logcat under the tag `RustStdoutStderr`, and are the way to find out
why it aborted.

## Driving it

`adb` is `~/Android/Sdk/platform-tools/adb`. The screen is 1080x2400 physical pixels, and
every coordinate below is in them.

    adb exec-out screencap -p > screen.png
    adb shell input tap 540 1200
    adb shell input text 'hello'
    adb shell input keyevent 67        # backspace; 4 is back, 3 is home

`adb shell uiautomator dump /sdcard/ui.xml && adb shell cat /sdcard/ui.xml` is the
accessibility tree be-host gives Android, with each node's class, text and bounds on
screen, which is how to find what to tap.

Tap a text field before typing into it. The keyboard takes the bottom of the screen, and
be-host's area shrinks to what is left.

## A phone without a device

Without KVM, most phone behaviour still reproduces headless at phone size:
`./scripts/buck run //projects/be3/crates/be-host:dev -- --size=390x844@3`, driven with touch and swipes
(projects/be3/guides/running/drive.md).

- Lock and unlock: `drive blur` and `drive focus` stand in.
- The keyboard opening: `drive resize 390x480@3`. On API 30 and later the keyboard's inset
  shrinks the area be-host lays out in, and a page's scroll goes on under the keyboard
  (`BeuiView`'s window insets, projects/be3/crates/beui-platform-android).
- The back gesture: Android hands it to be-host only while the root said something goes back
  (`asked-of-window.handles-back`), and leaves the app otherwise, which `drive back` refuses
  likewise. `drive back` is a whole one; `drive back left` (or `right`) starts one and
  leaves it running, `drive back 0.5` moves it, and `drive back commit` or `back cancel` ends it.
- Offline: host tests have `HostTest::offline` (a drop the device notices at once) and
  `HostTest::unreachable` (connections stay open and carry nothing, noticed only once a ping
  goes unanswered, about 25 s). Under `:dev`, block the in-process server's listening port with
  iptables, both directions, `--reject-with tcp-reset`; the port changes on every launch, so
  find it in `/proc/net/tcp` as the local listener with an established connection from be-host.
  `drive offline` then waits until be-host sees it, and `drive network` after unblocking. To
  start with no connection, block SYNs to the ephemeral ports (`32768:60999`) on `lo`, after
  accepting the build daemon's and the build-server proxy's ports and starting the daemon, or
  `./scripts/buck` breaks.
- Smoothness: `drive frames` counts frames headless with no vsync, so a fling runs far more
  frames a second than a phone draws. Compare ratios between runs, not rates.

## TalkBack

    adb shell settings put secure enabled_accessibility_services com.google.android.marvin.talkback/com.google.android.marvin.talkback.TalkBackService
    adb shell settings put secure enabled_accessibility_services '""'    # off

The first time it is turned on, TalkBack opens its own tutorial and permission prompts
over be-host; relaunch it with `adb shell am start -n com.be3.host.dev/com.be3.host.MainActivity`.

`input tap` is injected past TalkBack's touch exploration, so under TalkBack it still
clicks. To touch the screen the way a finger does, write to the touchscreen's device with
`sendevent`. Its axes run from 0 to 32767, so scale x by 32767/1080 and y by 32767/2400:

    adb shell "sendevent /dev/input/event2 3 57 7; sendevent /dev/input/event2 3 53 $X; \
      sendevent /dev/input/event2 3 54 $Y; sendevent /dev/input/event2 3 58 50; \
      sendevent /dev/input/event2 0 0 0; sendevent /dev/input/event2 3 57 -1; \
      sendevent /dev/input/event2 0 0 0"

`adb shell getevent -pl` lists the devices; the touchscreen is `virtio_input_multi_touch_1`.
One touch moves TalkBack's focus to the node under it, and two in a row within one
`adb shell` are a double tap, which activates the focused node. The double tap's timing
through `adb` is not reliable, so run it a few times before concluding it is broken, and
compare against main with `--apk`.

## Push notifications

Through a UnifiedPush distributor the person installs (projects/be3/decisions/android_push_via_unifiedpush.md;
the Java is `projects/be3/crates/be-host/android/java/com/be3/host/`, the Rust `projects/be3/crates/be-host/src/android_push.rs`).

- *The switch.* The settings list's "Notifications" row (`be_host_base::push_device`, installed
  by `android_push::install`) reads `MainActivity.pushState`: unsupported with no distributor
  (one whose receiver takes `org.unifiedpush.android.distributor.REGISTER`, listed under
  `<queries>` in the manifest), denied once the person refused `POST_NOTIFICATIONS` (Android
  13+). Turning it on asks for that permission, then sends `REGISTER` with a token kept in the
  app's preferences and the server's VAPID key, to the distributor chosen before, or the only
  one installed; with several and none chosen it asks in a plain Android chooser and keeps the
  answer. Turning it off sends `UNREGISTER` and has the stack's instance forget the endpoint
  (`PushAskKind::Address(None)`), which the server forgets too. The VAPID key comes from the
  instance (`PushAskKind::Key`).
- *Asking the stack.* Each native entry asks the block stack's instance through the root
  (`android_push::ask`, `host.push-asks`): through the activity's root while there is an
  activity (`serve`, each frame), else through be-root run without a UI (`host.background`),
  which starts the instance on the app's files and stops once it answered. Only one root runs
  in the process (`root_turns`): the activity ends a push's before it starts its own. Whichever root
  answers posts the notification, however late (`Ask::heard`). The receiver only holds its
  broadcast for that: 7 seconds for the answer and 2 more for a push's root to end, as Android
  gives a foreground broadcast 10. A push's root runs for 30 seconds at most, as its stack may
  never start; what it left unanswered then is dropped. Neither that nor its end while the blocks
  still load counts toward the two runs in a row ended mid-work after which a start opens the account
  list (be-host-core's `StackState::open`): a run without a UI leaves their mark as it is.
- *Registering.* The distributor answers `NEW_ENDPOINT` to `PushReceiver`, which hands the
  endpoint to the instance (`PushAskKind::Address`): it keeps it in its own `accounts.sqlite3`
  beside this device's RFC 8291 keys (`push_receiver`, made once,
  `be_host_stack::device_push::keys`) and registers it as `PushService::WebPush`.
- *Showing.* `MESSAGE` carries the raw encrypted body. `PushReceiver` may run with no activity:
  it loads `libbe_host` itself, gives it the APK's assets, which hold be-root and the modules it
  runs, and, on a thread while the broadcast is held (`goAsync`), calls
  `nativeMessage`, which hands the instance the body (`ReceivedPush::Sealed`): it decrypts it
  (`device_push::unseal`), drops a push already shown (`shown_pushes`, by a hash of the sealed
  bytes, for `MAX_NOTIFICATION_AGE_MILLISECONDS`; one that does not decrypt is dropped too, as a
  browser drops it), then opens it through its stack, or where that does not run in the push's
  organization through a `Peer::cached` built from the refs database in its directory
  (`device_push::open_offline`) for each saved account that kept that organization, naming the
  sender from the contact names and the block from the summaries kept there. A push that
  decrypts but that nothing here can open or name shows "New message", opening its block. It shows on the "Messages" channel, tagged by block, and only then acknowledges the message
  (`MESSAGE_ACK`): the distributor may send one never acknowledged again. One the instance could
  not deal with (its state did not open, it stopped) is not acknowledged either.
- *Pressing* starts `MainActivity` (or brings it back, `onNewIntent`) through the activity-alias
  `com.be3.host.OpenNotification`, with what the notification opens (the root's
  `ShownNotification.opens`, in hex), which `nativePressed` hands the root
  (`PushAskKind::Pressed`), as on the web. The alias is not exported and `MainActivity` takes
  it only from an intent through the alias, since `MainActivity` itself is exported for the
  launcher and any app could send it extras.
- *Backups.* `allowBackup="false"`, and `res/xml/data_extraction_rules.xml` excludes every
  domain from cloud backup and device transfer (Android 12+, where `allowBackup` no longer
  covers transfers): `accounts.sqlite3` holds identity secrets and push keys, and the refs
  database every block's keys.
- *Signing out* the last saved account sends `UNREGISTER`; every sign-out names the endpoint to
  `logout`, so the server forgets it (`android_push::sign_out`).

Pushes with the app closed, starting and just opened ran on the emulator, with a stand-in for the
distributor and an account on the device; the rest has run on no device, and
projects/be3/plans/deferred/notifications_on_a_device.md lists what to check there.

## Signing the APK

Both APKs require Android 9 (API 28), matching the native toolchain, target SDK 35, and are
signed with APK Signature Scheme v2 alone (projects/be3/decisions/android_apks_signed_with_v2_only.md). Buck
builds only aligned, unsigned templates without build metadata; `buck build --out` gives one of
those, which cannot be installed. `buck run` adds `assets/build-info.json` and signs on this
machine with `be-tool-local apk-sign` (its doc comment has the key sources and flags), writing
`target/android/be-host.apk` or `target/android/be-tool-launcher.apk`. The build helper
(projects/be3/guides/build_helper.md) and `./scripts/deploy` sign through the same tool, so no key is ever an
action input.

Every pull request from this repository but the factory's batches, and every push to main, has its APK,
`be-host-<number>-<commit>.apk` or `be-host-main-<commit>.apk`, among the artifacts of its CI
run for 7 days. The `android` job builds it with the release profile, and
`sign-android` signs it with CI's key (the `ANDROID_CI_KEYSTORE_BASE64` secret), running nothing from
the pull request.

Android accepts an update only when it is signed with the same key as the installed app, so
losing a key means its installs can never be updated; replacing one means uninstalling first.
