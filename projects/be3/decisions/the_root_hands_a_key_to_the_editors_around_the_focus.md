# The root hands a key to the editors around the focus

An editor names the chords it takes ahead of what it places
(`WindowRequests::intercepted_keys`), and the root hands such a chord straight to the
innermost editor around the focus that names it (be-sdk-root's `intercept.rs`). What
has the keyboard never hears it. A terminal and a program's window keep the chords
with Ctrl and Alt.

## Why

The workspace's Ctrl+K has to open the picker from a document in it, which another app
draws. The root already knows which editor placed which and routes every key, so it
decides at once, in order with the keys around it, with nothing asked of an app.

## Rejected

- Apps report whether they handled each key, and the root offers an unhandled one
  outward: every key costs a round trip through each app on the way, later keys wait for
  the answer or overtake it, and an app that is slow or stuck holds up the shortcuts
  around it.
- Taking the chords for the session's editor alone: on a desktop that is the desktop, and
  the workspace is a child of it.
- Taking every action of the editors around the focus: a document's own shortcut would
  lose to one around it. Only the few declared as intercepting do.
