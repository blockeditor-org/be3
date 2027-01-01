# Several activities on Android

Depends on: none at the plan level; see each step.

## Goal

A program of beui's can have several windows on Android, each an activity and a task of its own: a card in the
system's Recents with its own title and icon, which can stand beside another in split screen. be3 uses it for the
dock's outermost tabs: each, with the documents grouped in it, is an activity.

beui's Android platform provides it. be3 writes no Java for it, and nothing in the dock or the apps asks whether it
runs on Android: only whether the platform opens windows of its own.

## The shape

- beui opens a top-level window as an activity wherever a `Window` is placed at `top_level_placement()`
  (projects/be3/guides/beui/platforms.md, Top-level windows and Android). Several OS windows on the desktop
  (projects/be3/plans/deferred/desktop_multiple_windows.md) will be the same answer from winit: nothing above beui may
  be Android's alone.
- **After the process ended**, a card pressed in Recents starts the program with the window's name, and the program
  shows that one: what it was opened with, projects/be3/plans/beui_platform_services.md, step 2. Until then such a
  card starts the program and goes.

## Steps

1. **The dock's outermost tabs as windows.** Where the platform opens top-level windows and the
   dock is stacked (a phone), each outermost tab is one. Its bar, its back and its own documents stay as they
   are. The switcher goes on listing every tab, and picking one goes to its activity; a new tab opens one; a tab
   closed in the app closes its card, and a card swiped away closes its tab, which Recent then lists. A dock
   wide enough to show its tabs side by side keeps them in one window, and a tab can be moved out into a window of its own and back.
   Saved sessions don't change: which tabs there are is the dock's, which of them have an activity is not saved.
2. **Opened again after the process ended.** Depends on: step 1 and projects/be3/plans/beui_platform_services.md
   step 2. A card in Recents shows its own tab, and a link or a pressed notification goes to the tab that has the
   block, or opens one.

Android's code is compile-checked, reviewed, and started on CI's emulator.
