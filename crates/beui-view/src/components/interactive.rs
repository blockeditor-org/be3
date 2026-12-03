use crate::reactive::Callback;
use crate::reactive::Child;
use crate::reactive::ImeCursor;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::types::CursorIcon;
use crate::types::CursorImage;
use crate::types::ImeEvent;
use crate::types::ImeText;
use crate::types::KeyPress;

use crate::reactive::component;
use crate::types::PointerPress;
use crate::types::Pos2;
use crate::types::SoftKeyboard;
use crate::types::Vec2;
use crate::types::forward::ForwardedInput;
use crate::types::input::PointerInput;
use crate::types::input::WheelInput;
use crate::types::region::{Area, Claim};
use crate::types::{FingerClaim, Presses};

#[component]
pub fn Interactive(
    #[prop(default = false)] focusable: bool,
    #[prop(default = true)] tab_stop: Prop<bool>,
    #[prop(default = false)] yields_tab_stop: bool,
    #[prop(default = true)] press_focus: Prop<bool>,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = false)] ime: Prop<bool>,
    #[prop(default = SoftKeyboard::OnFocus)] keyboard: Prop<SoftKeyboard>,
    #[prop(default = None)] ime_cursor: Prop<Option<ImeCursor>>,
    #[prop(default = None)] ime_text: Prop<Option<ImeText>>,
    on_focus_change: Callback<bool>,
    on_activate_change: Callback<bool>,
    on_activate: Callback<()>,
    on_step: Callback<f32>,
    on_text: Callback<String>,
    on_ime: Callback<ImeEvent>,
    on_key: Callback<KeyPress, bool>,
    on_motion: Callback<Vec2>,
    #[prop(default = None)] cursor: Prop<Option<CursorIcon>>,
    #[prop(default = None)] cursor_image: Prop<Option<CursorImage>>,
    #[prop(default = false)] pointer_locked: Prop<bool>,
    #[prop(default = Area::Nowhere)] capture_presses: Prop<Area>,
    /// Which presses it takes: the core makes it a touch target for primary and secondary
    /// ones, hands it the primary presses it owns through `on_pointer` (with `press` set),
    /// routes secondary presses to it and keeps middle ones from what is around it. Set by
    /// `unstyled::Press` (decisions/beui_presses_are_declared_and_press_recognises_them.md).
    #[prop(default = Presses::NONE)]
    presses: Prop<Presses>,
    /// Which finger movement it takes, and where: none (a button), along an axis (a swipe row),
    /// all (a canvas, with `pinching`), after a hold (a reorder handle), or a drawing surface's.
    /// The core gives a finger to the innermost claim of the axis it settles on and cancels the
    /// rest (decisions/beui_touch_claims_are_core_arbitration.md).
    #[prop(default = FingerClaim::none())]
    takes: Prop<FingerClaim>,
    /// Whether a finger landing on it hits it directly, rather than the touch reach picking the
    /// nearest control: off for a catcher that only watches a region.
    #[prop(default = true)]
    touch_target: Prop<bool>,
    /// Hears every pointer sample, uncoalesced, so a short pen stroke keeps every point
    /// (`unstyled::Drag::every_sample` drags from the first).
    #[prop(default = false)]
    every_sample: Prop<bool>,
    #[prop(default = false)] grabs_pointer: Prop<bool>,
    /// Whether it is offered every wheel over it before anything inside it: `unstyled::Scroll`
    /// sets it while a wheel gesture is latched to it
    /// (decisions/beui_wheel_latch_is_unstyled_scrolls.md).
    #[prop(default = false)]
    takes_wheel: Prop<bool>,
    on_hover_change: Callback<bool>,
    on_hover_move: Callback<PointerPress>,
    on_pointed_change: Callback<bool>,
    on_pointer: Callback<PointerInput, bool>,
    on_wheel: Callback<WheelInput, bool>,
    #[prop(default = Area::Whole)] hit_area: Prop<Area>,
    on_forward: Callback<ForwardedInput>,
    #[prop(default = false)] inhibits_shortcuts: Prop<bool>,
    #[prop(default = false)] clipboard_keys: Prop<bool>,
    #[prop(default = true)] forwards_wheel: Prop<bool>,
    #[prop(default = Vec::new())] claims: Prop<Vec<Claim>>,
    on_press_outside: Callback<Pos2>,
    children: Option<Child>,
) -> NodeId {
    // Taking presses hands them to `on_pointer`, so a node that takes some hears them there.
    let presses = presses.map(move |presses| {
        debug_assert!(
            presses.is_none() || !on_pointer.is_empty(),
            "an Interactive that takes presses hears them through on_pointer: build both from \
             unstyled::Press"
        );
        presses
    });
    crate::core::interactive(
        focusable,
        tab_stop,
        yields_tab_stop,
        press_focus,
        focused,
        ime,
        keyboard,
        ime_cursor,
        ime_text,
        on_focus_change,
        on_activate_change,
        on_activate,
        on_step,
        on_text,
        on_ime,
        on_key,
        on_motion,
        cursor,
        cursor_image,
        pointer_locked,
        capture_presses,
        presses,
        takes,
        touch_target,
        every_sample,
        grabs_pointer,
        takes_wheel,
        on_hover_change,
        on_hover_move,
        on_pointed_change,
        on_pointer,
        on_wheel,
        hit_area,
        on_forward,
        inhibits_shortcuts,
        clipboard_keys,
        forwards_wheel,
        claims,
        on_press_outside,
        children,
    )
}
