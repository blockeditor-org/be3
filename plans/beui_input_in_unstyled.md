# beui: gesture recognition in unstyled, one finger claim in the core

Depends on: none. It puts `Interactive` behind the `Backend` trait with its props struct
(plans/beui_core_contract.md, step 1).

Implements decisions/beui_behaviour_lives_in_unstyled_components.md and
decisions/beui_touch_claims_are_core_arbitration.md for input. Today `Interactive` has 58 props
mixing four concerns, and gesture recognition is written twice: native
`beui-core/src/interact/pointer.rs` (drag threshold and axis settling, long press, secondary and
middle presses, finger arbitration, wheel latching; `LONG_PRESS_DELAY` and flings in `input.rs`)
and HTML `beui-core-html/src/interactive.rs` (thresholds, drag repeat, long press through the
browser's `contextmenu`, click counting). Only the constants are shared
(`beui-types/src/input.rs`). The keyboard carry of a drag is about 600 lines in
`beui-view/src/components/interactive.rs`.

## Done means

- `Interactive` takes raw input and mechanisms only: pointer (with capture), wheel, keys, text,
  the input method, focus and tab stops, hit areas (decisions/beui_hit_areas_are_declared.md),
  one finger claim, `takes: FingerClaim` (done, step 1), and modifier `claims` and
  `touch_target`, which the decision keeps apart from it. It delivers "this pointer is yours on this axis" and a
  cancel. Around 25 props.
- `click`, `click_at`, `press`, `secondary`,
  `middle`, `long_press_drag`, `drag`, `repeat_drag`, `hover`/`pointed`/`active` recognition
  and the `lifts_*` props leave `Interactive`.
- Unstyled has the recognisers, written once on the frame clock: `Press` (named apart from styled `Pressable`, the ghost-button face
  around a crate's own content, which is built on it; tap, click count,
  repeat, secondary and middle, long press as a timer over an `AfterHold` claim, hover and
  pressed state), a drag recogniser (starts on touch when the core grants the axis, with a mouse
  at its own threshold), flings, wheel latching, and the keyboard carry, which joins the board
  (plans/declarative_dragging.md) as an unstyled `DragSource`. `unstyled::Button` is built on
  `Press`, so there is one way to press.
- The rule that settles a finger's axis and picks the innermost claimant is one pure function in
  `beui-types`, which native `pointer.rs` and the HTML core both call, so two beui contenders on
  HTML (a swipe row inside a scroll that owns its fingers) settle as they do natively.
- The HTML core maps `takes` to `touch-action`, blocks panning with a non-passive `touchmove`
  after a hold for `AfterHold`, and suppresses the browser's long-press callout and menu where a
  claim asks. It no longer turns `contextmenu` into a long press.
- Activation on HTML stays a real `<button>`, link or `<form>` where it already is: that switch
  is in `unstyled::Button` (`CORE`), not in the core.
- Shared scripts in beui-tests cover on both cores: a tap, a double click, a long press by touch,
  a horizontal swipe row inside a vertical scroll (each direction goes to its owner, the loser
  hears a cancel), and a reorder handle that takes the finger only after a hold.
- Rough size: native `pointer.rs` loses about 800 lines, HTML `interactive.rs` about 500,
  beui-view about 600; unstyled gains about 900.

## Steps

1. Done: `takes: FingerClaim` and `settle_finger` in `beui-types/src/finger.rs`, the HTML mapping
   to `touch-action` with an `AfterHold` timer; `claims_touch` is `touch_target`.
2. Done: `Interactive`'s `presses: Prop<Presses>` and `unstyled::Press`, which every click,
   press, secondary and middle press is built on; `on_click`, `on_click_at`, `on_press`,
   `on_secondary_press` and `on_middle_click` are gone from `Interactive` and both cores
   (decisions/beui_presses_are_declared_and_press_recognises_them.md). Left for step 3, with the
   drags they belong to: the hold timer in both cores (natively it cancels a held press and
   routes it as a secondary press; the HTML core times a hold for a node that takes secondary
   presses instead of taking the browser's `contextmenu`), `on_long_press_drag`, `repeat_drag`,
   and hover and active recognition.
3. Drags: the drag recogniser and flings in unstyled; `Interactive`'s `drag` and the carry move
   to unstyled's `DragSource` on the board, `on_long_press_drag` and `repeat_drag` with them;
   long press becomes `Press`'s frame-clock timer over an `AfterHold` claim on both cores, and
   hover and pressed state move into `Press`.
4. Wheel latching to unstyled `Scroll`.
5. Rewrite `guides/beui_keyboard.md`'s touch section and `guides/beui/components.md`'s input
   sections; update `plans/deferred/html_core.md`'s list of ignored props.
