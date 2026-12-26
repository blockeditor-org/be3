# View state is sent once it is still

An editor writes where it stands (its scroll, its caret, its open folders) on every change. The
framework keeps each write at once and sends all of them in one edit once none was written for a
second, or some waited five, or sooner as the editor hides or closes or the app goes to the
background or stops in order. It is one rule for all view state, in `EditorCore::set_view_state`.

## Why

- An edit is sealed, written to the device, sent, answered and drawn. Sent on every frame of a scroll,
  they took four fifths of the scroll's CPU time, and a caret took as much of typing as the words.
- Nobody but the viewer's next opening reads it, so nobody waits for it. What an app that is killed
  loses is where it stood in the last five seconds, never content, which is sent as it is made.

## Rejected

- Sending the first change at once: a dock that is being built writes its layout over several frames,
  and an app killed after the first came back with half of it.
- Sending each write, or only as the editor hides: the first costs too much, and the second loses
  where a person was for hours when the app is killed.
- Each editor debouncing its own: each would do it another way, and most would not.
- Telling what moves (a scroll) from what is done once (a tab closed) by the frames it is written in,
  or by kind: more rules for no gain a person sees.
