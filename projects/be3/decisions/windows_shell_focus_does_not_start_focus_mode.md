# On Windows the shell's `focus` window action only gives the window's layer the keyboard focus, never focus mode

On the Windows host, the shell's `focus` window action (a press on a panel's title bar, the
picker, a tab given the keyboard) does nothing but give the window's layer the root's keyboard
focus, which `deliver` hears and starts nothing with. Focus mode, which foregrounds the real window
and clips the cursor to it, starts only from a click on an entry's content
(`win32_content::Content`).

## Why

- The shell refocuses its panel whenever be-host comes back to the foreground, so focus mode
  started from the shell's focus trapped the person again each time they returned to be-host.
- It broke dragging panels by their title bars.

## Rejected

- Starting focus mode from the shell's `focus` action: the two problems above.
