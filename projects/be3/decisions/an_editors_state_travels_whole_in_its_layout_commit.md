# An editor's state travels whole, in its layout commit

What an editor says of itself is one `EditorState`, and of each of its views one `ViewState`. Each
goes whole in the app's next layout commit (`LayoutCommit::editors`, `views`), only when it differs
from what was last sent. A placer reads the same records in `ChildStatus` (`state`, `frame`), beside
what only the host knows. What the host says of an editor is one `EditorContext`, given at its
opening and watched as a whole. `ShellMessage` and `EditorEvent` hold only what happens once.

## Why

- Each value was a message that replaced the last of its kind, mirrored by a field of the child's
  status, so every new one was added in four places and could arrive apart from the frame it
  described.
- In the commit, a size, a menu or a drag's answer reaches the host with the layout it belongs to.
  An app with no screens says it in a commit of no screens.
- The records are small and change rarely. Typing changes neither, so a keystroke sends none.

## Rejected

- Sending only the fields that changed: a second shape of every record, and state on both sides to
  merge, to save bytes that are seldom sent.
- A field for each value in the frame report: a report is of a screen, and an editor given no
  screen (an artifact instance, a host component, a view behind another tab) still says these.
