# The HTML core: larger directions

Depends on: none.

Set aside until the user picks them up.

- Browser-native text editing for `TextArea` and the `TextInput`s that are
  not plain (EditContext or `contenteditable`), a switch in unstyled.
- Porting be-host itself to the HTML core; it runs the native core with wgpu
  on the web.
- Web apps as iframes, which could run the HTML core.
- The rest of the props the HTML core ignores: `Interactive`'s
  `touch_target`, `cursor_image` and most of the forwarding group
  (`inhibits_shortcuts`, `clipboard_keys`, `forwards_wheel`; `on_forward` hears
  only the pointer, no keys, focus or hover); `Overlay`'s `window`, `shown_in`,
  `bounds` and `scrim_radius`; `Root`'s
  `system_bars`; `Canvas`'s `scrolls_across`; `VirtualList`'s `text`;
  `Selectable`'s colours, handles and toolbar; and `use_keyboard()`, always
  true.
- `Break`'s copy test across Firefox and WebKit
  (projects/be3/decisions/beui_break_copies_without_a_newline.md): the shared scripts run
  only in Chromium, and only Chromium is installed.
- **Prose layout through `measure_text`.** `TextAreaState::lay_out_prose` and
  the `TextArea` rows still lay prose out through `Piece` and `RichOptions` from
  `beui_view::types`, and the infinite canvas's export calls it too. Deferred:
  the canvas export lays out mixed runs (bold, links, inline rects)
  offscreen, which `lay_out_text` (one string, one font) cannot, so moving it
  needs a decision on one canonical rich-layout API; and `Piece` and
  `RichOptions` live in beui-types and are used through `beui::text` by host
  tests, the HTML core and be-host-runtime. `RichLayout` is now its own crate,
  `beui-text-layout`, which knows nothing of `Document`, so one answer is
  cheap: both cores lay prose out with it, each shaping through its own
  `rich::Shaper` (the HTML core's through the canvas `measureText`). Choosing
  that is still this deferred decision.
