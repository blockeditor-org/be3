# be-host starts apps before its window and maps their compiled code

be-host warms the apps a restored workspace will need as soon as it knows it will open a
workspace, before its window and GPU are set up, and on desktop maps every `.cwasm` from its
file instead of reading it into memory (projects/be3/guides/performance.md, "Starting be-host").

## Why

Measured locally in October 2026:

- Starting workspace-ui and the file tree together, before the window, took the time to the
  Files pane from about 0.92 s to 0.76 s. Most of an app's start is linking its libraries,
  which can run on the app's own thread while the host sets up.
- Mapping the `.cwasm` files (about 400 MB for the host's apps, libraries and type modules)
  took about a third of a second off the time to the Files pane.

## Since

November 2026: every guest now runs on V8 and precompilation was removed (projects/be3/decisions/guests_run_on_v8.md),
so there are no `.cwasm` files to map: V8 compiles each module as it loads, and each library once
per process. Mapping compiled code is superseded; warming the apps before the window and GPU
still stands.

December 2026: the warming was be-host's own UI's (`HostCore::warm_apps`) and went with it;
projects/be3/plans/host_as_platform_adapter.md had the root, or the host for it, warm the apps in
use, and the host start the root before its window.

December 2026: the root warms the apps in use again: be-host hands it those it reported in use
last time (`host.warm-apps`), and it starts them once it reaches the block stack
(projects/be3/guides/performance.md, "Starting be-host"). be-host starts the root before its window too, so
the stack's instance and those apps load and link while the window and its device are set up.
