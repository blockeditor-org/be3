# drive stays a layer in beui's runner

projects/be3/plans/beui_platforms_stand_alone.md moves what sits under beui's runner onto one window-system
contract (`be-lib-window-system`), and once meant drive to become an event source outside the runner
too. drive stays a runner layer (`beui-layer-drive`, `Layer`) instead.

Why: drive does more than hand a program input. It reads the program's accessibility tree, its
paint and the platform's shot, stops and steps the frame clock, holds frames back, and taps in at
several heights of the layer stack (above and below Space, to test what Space composes). All of
that is beui's own: no window contract carries a program's tree, its paint or its clock, and
carrying them would make the contract beui's again. The input drive gives goes through the same
intake as a platform's (`Incoming`), so it is normalized like a window's.

Rejected: drive as an event source over the `App` contract, which would need the contract to
grow a tree, paint and clock control for one tool; and drive as a virtual platform, which would
see only what a platform sees, not the program it tests.
