# Replaying a report

A development be-host with recording on (Performance panel) keeps what each guest was given
(projects/be3/guides/apps/runtime.md, Recording a guest and Reports). The person saves their reports as one
`reports.zip`; projects/be3/crates/be-tool-replay plays any guest of it again on this machine, alone, as
often as you like:

    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip
    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2
    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2 3 --to 41.5
    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2 window --to 41.5
    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2 window --places
    ./scripts/buck run //projects/be3/crates/be-tool-replay:bin -- reports.zip 2 window --frames 40..41.5

The first lists the reports with what the person wrote or what stopped, the second the guests of
report 2, the third each step of its guest 3 up to 41.5 seconds after that guest began: when, how
long it took on the person's device, the frames in and out by method and size, and the calls of its
host. Start with the report's `picture.png`, `text.txt` and `performance.txt` in the zip.
Under each `be3:root/input#deliver` it says what the person did: every touch, move and press with its
finger, phase, place in points and time on the frame clock, but of keys, typed text and pastes no more
than that they came and how long they were. Under each item of an app's `input` it says the
same of what the root handed the app: the screen it is for, and the one it is over instead, if any,
with where in it.

Run it from the commit the report is of (the second command names its tree; `git log --all
--format='%H %T' | grep TREE` finds the commit once its branch is fetched): how a guest and its host
talk changes from build to build, and with it what a recording means. The tool says so where a replay
fails and the two differ.

A recording from before a change of the wire format, or of how a report is packed, cannot be read by a
tool or a guest from after it: its frames show as ones that cannot be read. To play newer
code against such a recording, check out the report's commit, put only the commits in question on it,
and build the tool and the `--module` there.

`window` in a guest's place plays the root and every app it showed to one time, that long after the
root began, and writes what the window showed to `target/replays/REPORT-window.png`, `.paint` and
`.tree`, which is what `drive tree` prints of the root: search it for a test id or a label and where
it is. An app that could not be replayed is an empty box, and the tool says which and why. Pictures
the host kept for the root (its thumbnails) are in no recording, so they are missing.

At the end of the recording, or at `--to`, the tool asks the guest what it paints and writes each screen to
`target/replays/REPORT-GUEST-SCREEN.png` and `.paint` (`rasterize` and the paint tools read it). There
is no going back: run it again with an earlier `--to`. The root's are the surfaces it draws itself,
without the apps between them. A guest that failed or hangs at the end paints nothing (stop before
that step).

- **The modules** are found by the SHA-256 the recording names: `--build APK|FOLDER`
  (as many as you like), one found before (`target/replays/modules`),
  then the APK the build helper published for the commit whose tree the report names, which it keeps
  only for the builds last asked for (projects/be3/guides/build_helper.md). A build of your own is the folder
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
  than from the guest's start; the tool says so of a `--to` before that. Only the recorded module can
  go on from one, so `--module` refuses such a recording, and so does `--check-drawing`, as what the
  guest had on its gpu by then is not in the copy.
- **A hang**: the step the recording ends within is run for two seconds, and the tool says that it
  hangs if it does; the painting is that of the step before.
- **A recording that is missing** says why: the guest held a secret, is the stack,
  which is never recorded, or the file grew too large (`without-recordings.txt`).

## What was on the screen

`window --to` puts together what all of them had done by then. That need not be what the window
showed: an app's picture comes late, the root holds on to an older one, or the host puts one where it
no longer goes. For something that flickers, jumps or tears for a moment, look at the frames:

- `window --places` lists every frame of every window since the root's recording begins: when it was
  made, due and shown (the last only from a display be-host drives itself), when its window closed,
  and where each of its layers was, bottom first, in the window's points, with which of its app's
  presents it showed and whether anything of it was `held`: an older picture, or the place one was
  drawn for. A frame that showed just what the one before did is not listed. Look first at the
  layers marked `<-`, repeated at the end: one that jumps, goes or comes and is back as it was
  within three frames and a quarter of a second, and one that moved though the root took no step
  since the frame before and its app presented nothing.
- `window --frames FROM..TO` writes each of those frames shown between two times as
  `target/replays/REPORT-window-NUMBER.png` and `.paint`, by the number `--places` lists it with (one
  of a window the root opened also `-of-WINDOW`), with each app as it painted the very present that
  frame showed. Each guest is played once, so a range is not much slower than one frame.

They don't show what went wrong past the frame be-host handed on: in the gpu, or in what the
platform put together with it (a phone's compositor, its keyboard, its bars). What is glass is drawn
as its plain panes, without what it bends and blurs. An app whose recording begins after a frame is
shown as it was when it begins. In space the root's windows are pictures in another root's, of which
there are no frames.

## Whether it drew right

`--check-drawing` after the guest plays it twice on this machine's gpu (`VK_ICD_FILENAMES` picks
one), up to `--to`: once as it draws, each frame onto what its canvases hold, and once with every
frame drawn whole. It says each frame whose pixels differ, or that changed more than it said, with
where, and keeps pictures of the first four beside the paintings (`-drawn`, `-whole`, `-differs`).
None means that what is wrong lies past the app's drawing: in how the host shows it, in the order
the two reached the gpu, or in the person's gpu. The pictures of the apps' textures (below) tell which
of these. A thousand frames of a phone's screen take some
minutes.

A replay without it holds no fault of the renderer, and none holds one of the host, the platform,
the block stack or the server: of those a report has the pictures and the performance report.

## Whether the app's texture or the window is wrong

A report has, beside `picture.png`, a picture of the texture of each app's surface in it, as the
person's gpu held it at the mark: `app-GUEST-INSTANCE-SURFACE.png`. It holds all that was painted on
the texture, also what the window covered or cut off. As `picture.png` they are of be-host's own main
window alone, not of others the root opened. `apps` in `report.json` lists them: the `guest` and the
`path` its recording has too, the `surface`, the `file`, and the `places` the window showed it in,
each a `matrix` (CSS's `xx xy yx yy x y`) from the texture's pixels to those of `picture.png`, and the
`clip` of the texture shown there (left, top, right, bottom). With a
`matrix` of `1 0 0 1 x y`, the texture's pixel (a, b) is that of `picture.png` at (a + x, b + y).
Compare the two there:

- **They are the same, and wrong**: the texture was wrong before the window was drawn from it. Replay
  the app to the mark (its painting is right unless the app drew that) and with `--check-drawing`.
- **They differ, and the texture is right**: the window was drawn wrong from it, by the host or the
  person's gpu.

They also differ where another layer lies over the app (the root's, a popup, the strip), where the app
is seen through, as its colours are multiplied by its alpha, and where the layer has round corners. An
app is not among them if it is not recorded, and none is while one that runs may hold a secret, when
there is no `picture.png` either, nor in a report whose picture had to be the small one
(`small-pictures.txt`).
