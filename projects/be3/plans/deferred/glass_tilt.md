# Glass that leans with the device

Goal: on a phone or tablet, tilting the device moves the eye that looks at the glass
(projects/be3/plans/glass.md), so bars, menus and sheets shift a few points against the page and show more of the
side they lean to. The user tried it in the "Glass phone mock-up" and wants it some time, not now.

What the mock-up settled:

- The eye leans at most 1.2 (`LEAN`) each way, for 22 degrees from how the device is held. That rest position
  follows the hand slowly, so any way of holding it soon counts as level. The eye eases towards where it should be.
- The page stays still and sharp; only the glass over it moves. Presses land where the bars are at rest.

## Steps

1. **The eye may be anywhere.** be-lib-glass lays and draws slabs for an eye that is not before the middle
   of the picture. Done when: lavapipe images of a bar and a menu from the middle and from both sides, and
   `changed_area` covers what a lean uncovers. Crates: be-lib-glass, be-host. Space needs the same
   (projects/be3/plans/glass.md, "Glass in Space"): whichever comes first does it.
2. **The device's lean.** beui's platforms report it as they report the window's insets, Android first, from
   the system's fused gravity sensor; a platform without one reports nothing. It is read only while glass is on screen,
   motion is not reduced and the window is seen. Done when: a headless driver can set it, a host test sees the glass drawn
   anew for it, and the Android build compiles. Crates: beui-core, the beui-platform crates, be-host.
3. **Nothing while it lies still.** A lean under a threshold asks for no frame, so a phone on a table draws
   nothing and one held still soon stops. A lean redraws the glass and what is under it only, and steps no app. Done when: a
   test holds the lean still, and one with a hand's tremble, and counts no frames; a frame of leaning is measured
   against one of scrolling. Depends on: steps 1 and 2. Crates: be-host.
