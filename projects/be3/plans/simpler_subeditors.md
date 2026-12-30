# Simpler subeditors

Depends on: none at the plan level; see each step.

## Goal

- An embedded editor is a plain rectangle, neither turned nor scaled, with a frame of its own. Everywhere
  else an embedded block is a preview that takes no input and opens on a double-click or by an Open button.
- The camera of a view that pans and zooms belongs to beui's `PanZoom`, in the app. The host, the root and
  the app protocol know nothing of pan, zoom or a camera for apps.

Why: a live editor inside a panning canvas needs a takeover of the frame, a replay of presses, cameras that
match across apps and compositing of its own, over several layers of code. Standalone beui programs get the
same camera this way, and nothing about it is BE3's. The accepted cost: a game, a checklist or a drawing is
no longer live within a canvas or a text.

What stays: rectangle subeditors for slides, workspace tabs, database row pages, pickers and dialogs, with
their focus, menus, docks and the hole cut in the parent. `ChildLayer::Above` and opacity stay until popovers
and other translucent children are shown not to need them.

## Steps

### 1. Previews everywhere, and sharp

- A preview shows under a root on the web as it does natively. projects/be3/guides/apps/children.md both
  describes how a picture travels there and says that the web offers none: find out which holds.
- A preview is drawn again at the size it is shown at once a zoom of its placer rests, up to the cap on a
  preview's size; until then its last picture is stretched. Many previews on one canvas stay cheap: only
  those near the view have one, and one that did not change is not drawn again for a pan.
- A preview follows its block's edits, also those of others, and shows a picture for each kind of block, or
  its label where the editor draws none.

### 2. Embeds are previews

Depends on: step 1.

In the canvas and in a text (`be-app-text/src/root/large_embed.rs`) a block is always `ChildMode::Preview`.
A double-click, Enter while it is selected, or its Open button opens it where a followed link opens. On a phone a tap
selects it and its Open button shows. On a canvas it stays a thing like any other: selected,
moved, resized, turned and faded as a picture is. What an embed no longer does goes with its tests: tools of a card in the canvas's bars, entering and
leaving a card, and an embed's own keyboard focus.

### 3. The camera is beui's `PanZoom`

`beui::canvas::PanZoom` takes over from the root's camera: fitting and staying fitted, in the room that
floating bars leave clear; the wheel, a pinch, a middle- or space-drag and the one-finger pan; the held zoom
of two fingers; glided zoom commands; two fingers that tap undo and three that redo; a finger that does
nothing where touch does not draw; and revealing a rectangle. projects/be3/guides/pan_and_zoom.md says how
each behaves, and none changes. It takes a starting camera and reports where it rests, which an app saves for
the block as view state, so a block opens where it was left, also after a restart, or fitted if it was never moved.

There is one `PanZoom`, with no way to run it under a host's camera. An app moves over in one commit of its
own: the pan-zoom example first, then the image, the PDF, the map, the card games and the canvas. The zoom
commands and `ZoomBar` go on working for each, from the palette too. While apps move one by one the host's
camera serves the rest.

### 4. What nothing uses goes

Depends on: steps 2 and 3.

First look at each `Live` child placed without `own_frame`, such as the schema pane, since those can take the
frame too: each gets a frame of its own, or what it needs said here.

Then these go, with their tests, their protocol and what only they use:

- `ChildMode::Passive`, `Active` and `InPlace`, the takeover of a frame and its giving back, `Entered`, the
  replay of a press (`be-sdk-root/src/handoff.rs`), `FrameChrome::Held` and `DockChrome::Held`;
- `be-sdk-root/src/camera.rs`, the capabilities `pan_and_zoom` and `pan`, `change-view`, `view-frame`,
  `laid-view`, `pan-drag`, `drawing` and what else of the protocol speaks of a view;
- turned and scaled children, `follows_view`, `on-canvas` and `PlacedHole`;
- a child's bars spliced into its parent's;
- the values of a manifest's `interaction` that nothing reads, and the field if none is read.

Report the lines this removes, without tests.

### 5. The guides and decisions

With the step each belongs to, not at the end. One decision, that the camera belongs to beui's `PanZoom`,
replaces `pan_and_zoom_camera_belongs_to_the_host.md` and
`a_roots_camera_is_the_host_camera_for_its_editors.md`; another records that embeds are previews, and what
that costs. children.md, pan_and_zoom.md, canvas.md and `a_child_lies_under_its_placer…` follow. The entries
of other plans and of the backlog about entering a card, takeover or the host's camera go.

## Done when

- Nothing in the host, the root or the app protocol speaks of pan, zoom or a camera for apps.
- Previews work natively and on the web.
- Each visual change has a painting.
