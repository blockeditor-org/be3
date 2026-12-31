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

### 2. Embeds are previews in a text too

As on a canvas (projects/be3/decisions/an_embedded_block_is_a_preview.md), a block in a text
(`be-app-text/src/root/large_embed.rs`) is always `ChildMode::Preview`: a double-click, Enter while it is
selected, or its Open button opens it where a followed link opens, and on a phone a tap selects it and its
Open button shows. What an embed no longer does goes with its tests: entering and leaving it, and its own
keyboard focus.

An image block embedded by an image line (`![Blue.png](…)`) shows as the picture alone, as wide as it is up to
the text's width, keeping its shape, rounded by a token, with no frame, title bar, name or button. Its source
line is hidden and appears while the caret is in it: the arrow keys still get in and out, and a selection across
it, copy and delete work. A click selects it. Its height is known before its picture (its size from the block,
kept), so the text does not jump; one that is missing says so in a line. Other embedded blocks keep their card, in
the preview form. Pictures at https addresses are not loaded, which would tell the site who reads: they stay links.

### 3. The canvas has a camera of its own

Depends on: step 2, as a canvas on a canvas takes its frame through the host's camera.

Every app has its own camera but the infinite canvas, which moves over in one commit: its edge scroll, its
fit of all it holds, going to a person, and what a preview of it shows. The zoom commands and `ZoomBar` go on
working, from the palette too.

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
`a_roots_camera_is_the_host_camera_for_its_editors.md`. children.md, pan_and_zoom.md, canvas.md and `a_child_lies_under_its_placer…` follow. The entries
of other plans and of the backlog about entering a card, takeover or the host's camera go.

## Done when

- Nothing in the host, the root or the app protocol speaks of pan, zoom or a camera for apps.
- Previews work natively and on the web.
- Each visual change has a painting.
