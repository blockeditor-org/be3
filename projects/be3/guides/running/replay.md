# Replaying a report

A development be-host with recording on (Performance panel) keeps what each guest was given
(projects/be3/guides/apps/runtime.md, Recording a guest and Reports). The person saves their reports as one
`reports.zip`; projects/be3/crates/be-tool-replay plays any guest of it again on this machine, alone, as
often as you like:

    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip
    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2
    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2 3 --to 41.5
    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2 window --to 41.5
    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2 3 --test target/replays

The first lists the reports with what the person wrote or what stopped, the second the guests of
report 2, the third each step of its guest 3 up to 41.5 seconds after that guest began: when, how
long it took on the person's device, the frames in and out by method and size, and the calls of its
host. Start with the report's `picture.png`, `text.txt` and `performance.txt` in the zip.

Run it from the commit the report is of (the second command names its tree; `git log --all
--format='%H %T' | grep TREE` finds the commit once its branch is fetched): how a guest and its host
talk changes from build to build, and with it what a recording means. The tool says so where a replay
fails and the two differ.

`window` in a guest's place plays the root and every app it showed to one time, that long after the
root began, and writes what the window showed to `target/replays/REPORT-window.png`, `.paint` and
`.tree`, which is what `drive tree` prints of the root: search it for a test id or a label and where
it is. An app that could not be replayed is an empty box, and the tool says which and why. Pictures
the host kept for the root (its thumbnails) are in no recording, so they are missing.

At the end of the recording, or at `--to`, the tool asks the guest what it paints and writes each screen to
`target/replays/REPORT-GUEST-SCREEN.png` and `.paint` (`rasterize` and the paint tools read it). There
is no going back: run it again with an earlier `--to`. The root's are the surfaces it draws itself,
without the apps between them. A guest that failed or hangs at the end paints nothing (stop before
that step), and neither does the root of a recording made while `drive` held the clock stopped.

- **The modules** are found by the SHA-256 the recording names: `--build APK|FOLDER`
  (as many as you like), one found before (`target/replays/modules`), a published native build's file,
  then the APK published for the commit whose tree the report names. A build of your own is the folder
  it was built into.
- **An APK of a pull request** is an artifact of its CI run for 7 days, named by the pull request and
  the first ten digits of the commit. For the commit 89c276806b of pull request 1033:

      id=$(gh api "repos/blockeditor-org/be3/actions/artifacts?name=be-host-1033-89c276806b.apk" -q '.artifacts[0].id')
      gh api "repos/blockeditor-org/be3/actions/artifacts/$id/zip" > target/replays/be-host.apk
      ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2 3 --build target/replays/be-host.apk

  What it answers is the APK itself, in no zip. Once the modules a guest needs are found they are
  kept, so `--build` is needed once.
- **Changed code**: `--module FILE` plays the recording to another module in place of the guest's
  own, whose libraries are looked for by `--build`. It holds for as long as the module calls its host
  as the recorded one did, and stops at the first step that differs, saying how. Logging changes
  nothing recorded (a guest's `eprintln!` shows as the tool runs), so build the app at the report's
  commit with the lines you need and read what it says. `./scripts/buck build -m release
  --show-output //projects/be3/crates/be-app-text:module` builds the text app and prints where its
  `.wasm` is.
- **A long run** is there from a copy of the guest's memory on, up to minutes before the mark rather
  than from the guest's start. Only the recorded module can go on from one, so `--module` refuses
  such a recording.
- **A hang**: the step the recording ends within is run for two seconds, and the tool says that it
  hangs if it does; the painting is that of the step before.
- **A recording that is missing** says why: the guest held a secret, is granted files or the network
  and never recorded, or the file grew too large (`without-recordings.txt`).

A replay holds no fault of the host, the renderer, the platform, the block stack or the server: of
those a report has the picture and the performance report.

## As a test

`--test DIR` writes what an app was given, to `--to` or the end, as `DIR/REPORT-GUEST.json`:
be-sim-host's `fixture::Fixture`, a step at a time the frames, what its clocks said and the random
bytes it drew. Each frame says in words what it is. A test gives them to any build of the app:

    let fixture = Fixture::parse(&std::fs::read_to_string(path)?)?;
    let mut ran = fixture.run(|host| host.load_from(entry, be_host_shipped::open))?;
    assert_eq!(ran.failure, None);

`Ran::ask` asks it for what one of its own methods answers then (its paintings). Where a replay stops
at the first step that differs, a fixture goes on: an answer goes to the call it was the answer to, by
its method and how many of that came before, so a fix that calls its host in another order still
hears its own, and `Ran::unasked` counts those whose calls were not made. A build that asks what the
recorded one did not is left waiting. The root is no fixture, nor is a recording that begins with a
copy of its guest's memory.

Use it to see a fault fail and its fix pass, and to find the steps that matter. Then write the test
by hand (projects/be3/guides/testing_a_gui.md) and throw the fixture away: never check one in, as it
holds what a person typed and goes stale with the protocols.
