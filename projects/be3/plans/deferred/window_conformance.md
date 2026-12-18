# More of the window contract's conformance

Depends on: none.

Set aside until the user picks it up.

The conformance suite (projects/be3/guides/beui/platforms.md, Conformance) holds winit under X11
and the web to a few cases: a key, a pointer move and click, a wheel notch, a resize and a close
from outside. What it does not do yet:

- **Wayland, in a nested compositor.** Weston's headless backend has no packaged way to put
  input in (its test plugin is not shipped), and be-host's own compositor is too heavy to start
  for this. It wants a small compositor that takes scripted input, run beside the X11 test.
- **X11 on the build server.** The workers have no Xvfb, so the X11 test skips there. A sysroot
  set of Xvfb was set aside: Xvfb runs `/usr/bin/xkbcomp` by a path compiled into it, which a
  sysroot cannot provide without rewriting the binary. Xvfb in the workers' image would do it.
- **More cases:** keys under other layouts and through the input method, touch and pens,
  touchpad gestures, wheels in pixels, scale changes, and clipboard round trips. Each needs its
  steps put in on every platform in the suite; the web's through page-test.mjs's `putInput`.
