# Several activities on Android

Depends on: none at the plan level; see each step.

## Goal

A program of beui's can have several windows on Android, each an activity and a task of its own: a card in the
system's Recents with its own title and icon, which can stand beside another in split screen. be3 uses it for the
dock's outermost tabs: each, with the documents grouped in it, is an activity.

beui's Android platform provides it. be3 writes no Java for it, and nothing in the dock or the apps asks whether it
runs on Android: only whether the platform opens windows of its own.

## The shape

- **The contract has it already**: a `WindowId` on every event, `WindowRequest::Open` with its role, a report for each
  window, and `App::windows`, which a platform gives a surface and a size each. What is new is a platform that says
  it opens top-level windows on request. Several OS windows on the desktop
  (projects/be3/plans/deferred/desktop_multiple_windows.md) will be the same answer from winit: nothing in it may be
  Android's alone.
- **One process, one runner, one GPU device.** An activity is a view, a surface, its insets, its keyboard, its back
  gesture and its accessibility tree, for one `WindowId`. What is now kept once for the program in `BeuiActivity`,
  `BeuiView` and `beui-platform-android` is kept for each; file pickers, permissions and shares answer to the
  activity that asked.
- **Only what is seen draws.** A stopped activity has no surface and costs nothing; two in split screen both draw.
  A surface that comes or goes must not disturb another that is drawing.
- **Opening one** starts the activity as a document of its own (`FLAG_ACTIVITY_NEW_DOCUMENT`) whose intent names the
  window, so that the system brings the same one back instead of making another. Its task's name and icon follow the
  window's title and icon.
- **Going away** has three meanings, which the contract keeps apart: covered or stopped (the window stays, unseen);
  ended by the system to save memory (the window stays and has a new activity once it is shown again); and closed by
  the person, by swiping its card away or by Back at its beginning (the window is closed).
- **After the process ended**, a card pressed in Recents starts the program with the window's name, and the program
  shows that one: what it was opened with, projects/be3/plans/beui_platform_services.md, step 2.

## Steps

1. **beui opens windows as activities.** All of The shape but the last point, with a page of the demo that opens, names
   and closes windows. The dummy platform does the same, so that the runner's side and everything above it is tested on
   Linux; CI's emulator opens two and looks at both.
2. **The dock's outermost tabs as windows.** Depends on: step 1. Where the platform opens top-level windows and the
   dock is stacked (a phone), each outermost tab is one. Its bar, its back and its own documents stay as they
   are. The switcher goes on listing every tab, and picking one goes to its activity; a new tab opens one; a tab
   closed in the app closes its card, and a card swiped away closes its tab, which Recent then lists. A dock
   wide enough to show its tabs side by side keeps them in one window, and a tab can be moved out into a window of its own and back.
   Saved sessions don't change: which tabs there are is the dock's, which of them have an activity is not saved.
3. **Opened again after the process ended.** Depends on: step 2 and projects/be3/plans/beui_platform_services.md
   step 2. A card in Recents shows its own tab, and a link or a pressed notification goes to the tab that has the
   block, or opens one.

Android's code is compile-checked, reviewed, and started on CI's emulator.
