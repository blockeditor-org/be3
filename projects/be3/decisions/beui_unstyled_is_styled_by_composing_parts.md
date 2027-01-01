# Unstyled components are styled by composing their parts

An unstyled component takes no appearance at all: no colours, paddings, sizes, radii, fonts,
easings, springs or look structs. A component with several pieces is a set of parts the caller
places, each a behaviour wrapper whose children are the face, the way headless UI libraries for
the web work (Headless UI, Radix). A face is styled by composing: the styled layer wraps a part's
children in `Frame` and `Text` with its tokens, and reads the part's state (active, open, checked,
disabled) from the handle the part gives its children.

```rust
<Menu items={view! { <MenuItem label="Open…" on_click={open} /> }}>
  <Button opens=Opens::Menu label="File">|button| <Frame fill={fill(button)} radius=Radius::Control><Text>"File"</Text></Frame></Button>
  <MenuPopup>|popup|
    <MenuContent>||
      <Frame fill=ColorRole::Surface radius=Radius::Panel padding=Space::Xs>
        <MenuItems>|row|
          <List>
            <Show value={row.separated}><Separator /></Show>
            <Frame fill={row_fill(row)}><Text>{row.label}</Text></Frame>
          </List>
        </MenuItems>
      </Frame>
    </MenuContent>
  </MenuPopup>
</Menu>
```

- Parts find their root through context; the root keeps the state and the parts register with it.
- What one component shows in several forms stays data: a menu's items are values, as the same menu
  opens as a dropdown, as a sheet's pages and as a toolbar, and a face draws a row from its handle
  (whether a separator goes before it included).
- What is not placed is not there: a `Scroll` without a `ScrollbarThumb` has no thumb. There is
  nothing to default.
- What the behaviour must place inside its own layout (a caret, a selection's rectangles, a text
  area's chips and widgets, a tree row's depth) is a part that hands over its geometry, or a value
  on the handle, and the caller draws it.
- Motion is split: where something should be is behaviour (unstyled exposes presence, a target,
  whether a finger holds it, whether it is settling); how it gets there is style (the face, or a
  transition component it wraps the part in, picks the curve or spring). What a gesture leaves
  past its end is handed over: the behaviour keeps the value while a finger holds it, then gives
  the face the speed it was let go at, and the face brings the value back and says where it is, so
  that a finger can catch it halfway. A scroll's overscroll is that (`ScrollOverscroll`): the
  offset never leaves its range, how far it was pulled past an end is the face's to draw, in paint
  alone, as a rubber band, a stretch, a glow or a fade, and thrown back in hard enough to pass the
  end the scroll flings on itself and hands nothing over.
- Two motions of a scroll stay out of a style's reach. Where the browser scrolls (a scroll without
  stops on the HTML core) the overscroll is the browser's own. And a scroll settles on a snap stop
  on a spring of its own, as that moves the offset itself, which layout, anchoring, keys and
  presses act on halfway. For a style to choose that one too, `Scroll` would take the settle as a
  function from the distance left, the speed and the time passed to the next two, called by its own
  animation, rather than hand the offset over.
- A composite (a `Select` with a search field, a scroll and a popup) composes other components'
  parts in the styled layer, so no component takes another's look.
- Behaviour defaults stay, because they are what someone uses unstyled for instead of writing
  their own: drag and row-drag thresholds, edge-scroll bands, durations, zoom limits, a slider's
  0..1 range, tooltip and toast delays, the dock's starting and minimum sizes. Proportions a
  behaviour lays out by (a text area's list and quote indents as fractions of its font size) are
  fields with documented values, not constants.

`projects/be3/plans/beui_unstyled_parts.md` carries this out.

## Why

An app that wants its own identity composes its own styled layer out of unstyled parts and gets
the fiddly behaviour for free without inheriting any style. Required appearance props did not get
there: a composite needed every look of everything inside it (`ScrollStyle` was required on 8
components, `MenuStyle` on 6, `TextInputStyle` on 5, `AnchoredStyle` on 5), a plain text field
needed a whole text area geometry, and the structure (a menu is rows in a panel) was fixed by the
component, so a brand could tune numbers but not arrange pieces.

## Rejected

- Required appearance props and look structs (`MenuStyle`, `TextInputStyle`, `ScrollStyle`,
  `TextAreaLook`, `SheetCurves`, `scrim: Color`): what this replaces. They kept unstyled free of
  our defaults, but it still drew, only with someone else's numbers.
- A context that provides all looks at once: it removes the prop drilling but keeps unstyled
  drawing from parameters.
- Named render slots at fixed places as the general form (`Dialog`'s `card`/`sheet`/`body`): the
  component still decides the structure. A slot stays where there is exactly one place for it.
- A separate layer of view-free state machines under every component (Zag style): in a run-once
  reactive tree a part with a handle already is one. Navigation models for menus, list boxes and
  trees are public where a face needs to lay items out its own way.
