use crate::reactive::Callback;
use crate::reactive::Child;
use crate::reactive::Func;
use crate::reactive::ImeCursor;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::types::CursorIcon;
use crate::types::CursorImage;
use crate::types::ImeEvent;
use crate::types::ImeText;
use crate::types::InertBelow;
use crate::types::KeyPress;

use crate::reactive::{component, view};
use crate::types::PointerPress;
use crate::types::Pos2;
use crate::types::SoftKeyboard;
use crate::types::Vec2;
use crate::types::forward::ForwardedInput;
use crate::types::input::PointerInput;
use crate::types::input::WheelInput;
use crate::types::region::{Area, Claim};
use crate::types::{FingerClaim, FingerMoves, Presses};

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
    #[prop(default = false)] key_active: Prop<bool>,
    #[prop(default = Area::Nowhere)] capture_presses: Prop<Area>,
    /// Which presses it takes: the core makes it a touch target for primary and secondary
    /// ones, hands it the primary presses it owns through `on_pointer` (with `press` set),
    /// routes secondary presses to it and keeps middle ones from what is around it. Set by
    /// `unstyled::Press` (decisions/beui_presses_are_declared_and_press_recognises_them.md).
    #[prop(default = Presses::NONE)]
    presses: Prop<Presses>,
    #[prop(default = false)] repeat_drag: Prop<bool>,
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
    /// Hears every pointer sample, uncoalesced, and drags from the first move without waiting
    /// for the drag threshold, so a short pen stroke keeps every point.
    #[prop(default = false)]
    every_sample: Prop<bool>,
    #[prop(default = false)] grabs_pointer: Prop<bool>,
    on_hover_change: Callback<bool>,
    on_hover_move: Callback<PointerPress>,
    on_pointed_change: Callback<bool>,
    /// `true` when a press arms it, before its owner hears the press go down on both cores;
    /// `false` as the press ends.
    on_active_change: Callback<bool>,
    on_cancel: Callback<()>,
    on_long_press_drag: Callback<PointerPress>,
    on_drag: Callback<PointerPress>,
    drag: Option<Func<PointerPress, Option<crate::drag::Carry>>>,
    /// Whether a finger's long press lifts `drag`'s carry. Off by default: a held finger is
    /// a secondary press, the platform's way to a menu, and a finger lifts the carry by
    /// dragging along what it `takes`. On for a source with no menu that a finger moves by
    /// holding it first (a card on a board, a row in a list that scrolls the other way).
    #[prop(default = false)]
    lifts_on_long_press: bool,
    /// Whether a mouse's or pen's press lifts `drag`'s carry at once, rather than past the
    /// drag threshold: a control's thumb or a splitter, which follows the pointer from its
    /// first point. A finger still lifts it past the threshold, which tells its drag from a
    /// scroll (or with `lifts_on_long_press`). A press that lifts and never moves still clicks.
    #[prop(default = false)]
    lifts_on_press: bool,
    /// Whether Space lifts `drag`'s carry from the keyboard, on a source that does not
    /// activate, and Enter too where the source's own `on_key` turns it down. Off for a surface whose Space is another's: a canvas, where a held Space pans
    /// (guides/pan_and_zoom.md). Ctrl+Shift and an arrow, and Move in the palette, still move
    /// it.
    #[prop(default = true)]
    lifts_on_space: bool,
    /// Whether the keyboard lifts `drag`'s carry at all (Space, Ctrl+Shift and an arrow, Move
    /// in the palette), and a live region says what the carry does. Off for a control whose
    /// own keys move what it carries and whose value says where it is: a slider's thumb, a
    /// scrollbar's. Such a source is not measured, so its carry is drawn by its site or a
    /// preview, never as the source's own face.
    #[prop(default = true)]
    lifts_by_keys: bool,
    /// Whether the keyboard can lift `drag`'s carry now: the palette lists Move for the source
    /// only while it can, so one whose carry is none for now (a canvas with nothing selected)
    /// offers none.
    #[prop(default = true)]
    can_lift: Prop<bool>,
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
    // A source that also activates keeps Space and Enter for that (decisions/
    // beui_activating_drag_sources_keep_their_keys.md).
    let activates = !on_activate.is_empty() || !on_activate_change.is_empty();
    // Whether Space stays the source's, or another's, rather than lifting.
    let keeps_space = activates || !lifts_on_space;
    let source = crate::reactive::NodeRef::new();
    // A source a finger lifts by holding it first takes the finger after a hold, unless its
    // own claim already takes more.
    let takes = match lifts_on_long_press {
        true => takes.map(|claim| match claim.moves {
            FingerMoves::None => FingerClaim {
                moves: FingerMoves::AfterHold,
                ..claim
            },
            _ => claim,
        }),
        false => takes,
    };
    // A source owns its presses: the carry hears each one go down.
    let presses = match drag {
        Some(_) => presses.map(|presses| presses.and(Presses::PRIMARY)),
        None => presses,
    };
    let (on_pointer, on_drag, on_long_press_drag, on_active_change, on_cancel, on_key, children) =
        match drag {
            Some(drag) => {
                let carry = carrying(
                    drag,
                    (focusable, keeps_space, source),
                    on_pointer,
                    on_drag,
                    on_long_press_drag,
                    (on_active_change, on_cancel),
                    (lifts_on_long_press, lifts_on_press, lifts_by_keys),
                    can_lift,
                );
                let Face {
                    said,
                    anchor,
                    open,
                    floats,
                    preview,
                    replicated,
                    size,
                } = carry.face.clone();
                let face = view! {
                    <CarriedFace said anchor open floats preview replicated size children />
                };
                let on_key = (carry.finish)(face, on_key);
                (
                    carry.pointer,
                    carry.dragged,
                    carry.long_pressed,
                    carry.active,
                    carry.cancelled,
                    on_key,
                    Some(face),
                )
            }
            None => (
                on_pointer,
                on_drag,
                on_long_press_drag,
                on_active_change,
                on_cancel,
                on_key,
                children,
            ),
        };
    // Taking presses hands them to `on_pointer`, so a node that takes some hears them there.
    let presses = presses.map(move |presses| {
        debug_assert!(
            presses.is_none() || !on_pointer.is_empty(),
            "an Interactive that takes presses hears them through on_pointer: build both from \
             unstyled::Press"
        );
        presses
    });
    let node = crate::core::interactive(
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
        key_active,
        capture_presses,
        presses,
        repeat_drag,
        takes,
        touch_target,
        every_sample,
        grabs_pointer,
        on_hover_change,
        on_hover_move,
        on_pointed_change,
        on_active_change,
        on_cancel,
        on_long_press_drag,
        on_drag,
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
    );
    source.fill(node);
    node
}

type Preview = std::rc::Rc<dyn Fn() -> NodeId>;

/// What `CarriedFace` draws from.
#[derive(Clone)]
struct Face {
    said: Option<crate::reactive::Memo<Option<String>>>,
    anchor: crate::reactive::Memo<crate::reactive::OverlayAnchor>,
    open: crate::reactive::Memo<bool>,
    floats: crate::reactive::ReadSignal<bool>,
    preview: std::rc::Rc<std::cell::RefCell<Option<Preview>>>,
    /// Whether the source's own face is carried, drawn by a `Replica` in a top layer.
    replicated: crate::reactive::Memo<bool>,
    /// The size the source is laid out at, which its carried face takes.
    size: crate::reactive::Memo<Vec2>,
}

/// A source's carrying, before its face is built: the press callbacks, what the face draws
/// from, and, once the face is built, the key callback (which measures and lifts the face).
struct Carrying {
    pointer: Callback<PointerInput, bool>,
    dragged: Callback<PointerPress>,
    long_pressed: Callback<PointerPress>,
    active: Callback<bool>,
    cancelled: Callback<()>,
    face: Face,
    // Wraps the key handler once the node exists, called once, hence a boxed `FnOnce`.
    #[allow(clippy::type_complexity)]
    finish: Box<dyn FnOnce(NodeId, Callback<KeyPress, bool>) -> Callback<KeyPress, bool>>,
}

/// Wraps a press's callbacks so the first drag of each press (past the core's threshold) asks `drag`
/// for a carry and lifts it onto the tree's drag driver; once lifted, the driver follows the pointer and the
/// press hears no more drags. While the carry is held, the children's own face is drawn where its
/// frame puts the item, in a top layer of its own (a `Replica`, so no scroll around them clips
/// it), pinned by its top left corner and in this node's window, and they draw nothing where
/// they are laid out, keeping their place. A `face` that is a `preview` floats in the same
/// way instead while the carry floats (a carry crossing windows waits for the frame to name
/// one, plans/declarative_dragging.md), or `Site` (`Carry::drawn_by_site`), when nothing is
/// drawn here for it. The source hears the carry keys while the focus is on it or within it
/// (`carry_keys`, `step_keys`, `held_keys`). If this node goes while its carry is held, the carry is put down,
/// dropping nothing.
fn carrying(
    drag: Func<PointerPress, Option<crate::drag::Carry>>,
    (focusable, activates, source): (bool, bool, crate::reactive::NodeRef),
    on_pointer: Callback<PointerInput, bool>,
    on_drag: Callback<PointerPress>,
    on_long_press_drag: Callback<PointerPress>,
    (on_active_change, on_cancel): (Callback<bool>, Callback<()>),
    (lifts_on_long_press, lifts_on_press, lifts_by_keys): (bool, bool, bool),
    can_lift: Prop<bool>,
) -> Carrying {
    use crate::reactive::{Get, Set, create_memo, create_signal, on_cleanup};
    use crate::types::Rect;
    use std::cell::Cell;
    use std::cell::RefCell;
    use std::rc::Rc;

    // Whether this press has dragged (or lifted at its press) and asked `drag` for a carry.
    let asked = Rc::new(Cell::new(false));
    // Whether this press lifted a carry: the board follows its drags from then on, so they
    // are not this node's to hear.
    let lifted = Rc::new(Cell::new(false));
    let origin = Rc::new(Cell::new(None::<PointerPress>));
    let mine = create_signal(None::<crate::drag::CarryId>);
    // Whether the keyboard lifted this node's carry: only then are its keys the carry's.
    let by_keys = create_signal(false);
    let preview = Rc::new(RefCell::new(None::<Preview>));
    // Whether the carry's face is not the source's: then the children are not replicated.
    let previewed = create_signal(false);
    // Whether this node floats the carry's own preview.
    let floats_here = create_signal(false);
    // Takes up what a lifted carry draws: its preview floats here, and the children are not
    // replicated unless the source is its face.
    let show_face = {
        let preview = Rc::clone(&preview);
        Rc::new(move |face: crate::drag::CarryFace| {
            use crate::drag::CarryFace;
            previewed.set(!matches!(face, CarryFace::Source));
            let floats = match face {
                CarryFace::Preview(preview) => Some(preview),
                CarryFace::Source | CarryFace::Site => None,
            };
            floats_here.set(floats.is_some());
            *preview.borrow_mut() = floats;
        })
    };
    // Whether this node's own carry is held: a source is carried once at a time.
    let held_here = move |driver: &std::rc::Rc<dyn crate::drag::Driver>| {
        crate::reactive::untrack(|| {
            mine.is_alive() && mine.get_untracked().is_some_and(|id| driver.holds(id))
        })
    };
    // Asks `drag` for a carry at `press`, while its pointer carries nothing and this node's
    // carry is not held.
    let ask = move |press: PointerPress| {
        crate::drag::driver()
            .filter(|driver| driver.lifts(press.pointer) && !held_here(driver))
            .and_then(|_| drag.call(press))
    };
    // Where the children are laid out, measured once the wrapper below is built.
    let measured =
        create_signal(None::<crate::reactive::ReadSignal<Option<crate::measure::Measured>>>);
    // Lifts `carry` at `press`.
    let lift = {
        let (origin, show_face, lifted) = (
            Rc::clone(&origin),
            Rc::clone(&show_face),
            Rc::clone(&lifted),
        );
        Rc::new(move |mut carry: crate::drag::Carry, press: PointerPress| {
            let Some(driver) = crate::drag::driver()
                .filter(|driver| driver.lifts(press.pointer) && !held_here(driver))
            else {
                return;
            };
            // Unless the carry says otherwise, the item is this node, held where it was
            // pressed, at the size it shows at (through a zoom around it, in window points).
            if carry.item.is_none() {
                let at = origin.get().unwrap_or(press);
                let size = measured
                    .get_untracked()
                    .and_then(|measured| measured.get_untracked())
                    .map_or(at.size, |measured| measured.rect.size());
                let item = Rect::from_min_size(
                    Pos2::ZERO - Vec2::new(at.fraction.x * size.x, at.fraction.y * size.y),
                    size,
                );
                carry = match source.try_get() {
                    Some(node) => carry.lifted_from(node, item),
                    None => carry.item(item),
                };
            }
            let face = carry.face().clone();
            debug_assert!(
                lifts_by_keys || !matches!(face, crate::drag::CarryFace::Source),
                "a source that lifts by no keys is not measured: its site or a preview draws it"
            );
            if let Some(id) = driver.lift(carry, crate::drag::DragPoint::of(press)) {
                lifted.set(true);
                show_face(face);
                by_keys.set(false);
                mine.set(Some(id));
            }
        })
    };
    // A press the source owns begins afresh as it goes down; with `lifts_on_press`, a mouse's
    // or pen's lifts the carry at once, after the source hears the press.
    let pointer = {
        let (asked, lifted, origin, lift) = (
            Rc::clone(&asked),
            Rc::clone(&lifted),
            Rc::clone(&origin),
            Rc::clone(&lift),
        );
        Callback::new(move |input: PointerInput| {
            let down = input.stage == crate::types::PointerStage::Down
                && input.button == Some(crate::types::PointerButton::Primary);
            let Some(press) = input.press.filter(|_| down) else {
                return on_pointer.call(input);
            };
            asked.set(false);
            lifted.set(false);
            origin.set(Some(press));
            let heard = on_pointer.call(input);
            if lifts_on_press && !press.touch {
                asked.set(true);
                if let Some(carry) = ask(press) {
                    lift(carry, press);
                }
            }
            heard
        })
    };
    // A press's first drag (the core drags a press once it has moved the drag threshold) asks
    // for a carry. A press `drag` declines is the source's own: it hears every move on,
    // however near its start the press comes back.
    let dragged = {
        let (asked, lifted, lift) = (Rc::clone(&asked), Rc::clone(&lifted), Rc::clone(&lift));
        Callback::new(move |press: PointerPress| {
            if lifted.get() {
                return;
            }
            if !asked.get() {
                asked.set(true);
                if let Some(carry) = ask(press) {
                    lift(carry, press);
                }
                if lifted.get() {
                    return;
                }
            }
            on_drag.call(press);
        })
    };
    // A finger's long press lifts too, as a drag does for the mouse; a long press `drag`
    // declines goes on as the source's own.
    let long_pressed = match lifts_on_long_press {
        true => {
            let (asked, lifted, lift) = (Rc::clone(&asked), Rc::clone(&lifted), Rc::clone(&lift));
            Callback::new(move |press: PointerPress| {
                if !asked.get()
                    && let Some(carry) = ask(press)
                {
                    asked.set(true);
                    lift(carry, press);
                }
                if !lifted.get() {
                    on_long_press_drag.call(press);
                }
            })
        }
        false => on_long_press_drag,
    };
    let active = on_active_change;
    let cancelled = on_cancel;
    on_cleanup(move || {
        let id = mine.is_alive().then(|| mine.get_untracked()).flatten();
        if let (Some(id), Some(driver)) = (id, crate::drag::driver()) {
            driver.put_down(id);
        }
    });
    // The frame this node's carry shows, while it holds one.
    let frame = create_memo(move || {
        let id = mine.get()?;
        crate::drag::driver()?.frame(id)
    });
    let floating = create_memo(move || frame.get().is_some_and(|frame| frame.floating));
    // The source's own face is drawn where the frame says while it is carried, floating under
    // the pointer or on the place chosen (where a site that shows it there, a list in its new
    // order, lays it out), in a top layer where nothing clips it.
    let replicated = create_memo(move || frame.get().is_some() && !previewed.get());
    let size = create_memo(move || {
        measured
            .get()
            .and_then(|measured| measured.get())
            .map_or(Vec2::ZERO, |measured| measured.rect.size())
    });
    // A source that is its carry's face and is laid out at another size while carried (a
    // canvas refitting under it at the lift) is placed again at once: the board measures it
    // at each point (`Carry::lifted_from`), and a keyboard carry has no next point (the core
    // sends a pressing pointer's each frame). Only a source that lifts by keys is measured.
    if lifts_by_keys {
        crate::reactive::create_effect_on_change(
            move || replicated.get().then(|| size.get()),
            move |now, before| {
                if let (Some(now), Some(before)) = (now, before)
                    && now != before
                    && let Some(driver) = crate::drag::driver()
                {
                    driver.retrack();
                }
            },
        );
    }
    let anchor = create_memo(move || {
        crate::reactive::OverlayAnchor::Point(
            frame.get().map_or(Pos2::ZERO, |frame| frame.item.min),
        )
    });
    let open = create_memo(move || floating.get() && floats_here.get());
    // What this node's carry last said, for a screen reader.
    let said = lifts_by_keys.then(|| {
        create_memo(move || {
            let id = mine.get()?;
            let (said_by, said) = crate::drag::driver()?.said()?;
            (said_by == id).then_some(said)
        })
    });
    let keyboard_lift = {
        let show_face = Rc::clone(&show_face);
        Rc::new(
            move |id: crate::drag::CarryId, face: crate::drag::CarryFace| {
                show_face(face);
                by_keys.set(true);
                mine.set(Some(id));
            },
        ) as Rc<dyn Fn(crate::drag::CarryId, crate::drag::CarryFace)>
    };
    let face = Face {
        said,
        anchor,
        open,
        floats: floats_here.read_only(),
        preview: Rc::clone(&preview),
        replicated,
        size,
    };
    let finish = Box::new(move |wrapped: NodeId, on_key: Callback<KeyPress, bool>| {
        use crate::reactive::{KeyAt, KeyReveal};
        use crate::types::KeyPhase;
        if !lifts_by_keys {
            return on_key;
        }
        let laid_out = crate::measure::measure(wrapped);
        measured.set(Some(laid_out));
        let at = (wrapped, laid_out);
        // The source hears the carry keys while it or a node within it has the focus (a tab
        // bar's row, whose tab is the focusable button inside it), and offers "Move" in the
        // palette then, while it can lift, in an action scope of its own: registered afresh each
        // time it comes to, and let go with the run that registered it.
        {
            let lift = Rc::clone(&keyboard_lift);
            crate::reactive::create_effect(move || {
                if !can_lift.get() {
                    return;
                }
                let lift = Rc::clone(&lift);
                crate::actions::action_scope(&source);
                crate::actions::Action::new("drag.move", "Move", move || {
                    lift_by_keys(drag, at, &lift);
                })
                .register();
            });
        }
        // While the keyboard holds this source's carry its keys come first, before the node
        // within it that has the focus (a tab's own arrows).
        crate::reactive::on_key(
            KeyAt::Node(source),
            KeyPhase::Capture,
            KeyReveal::Focus,
            move |event| {
                event
                    .press()
                    .is_some_and(|press| by_keys.get_untracked() && held_keys(press, mine))
            },
        );
        match focusable {
            true => Callback::new(move |press: KeyPress| {
                carry_keys(press, activates, drag, at, &keyboard_lift)
                    || on_key.call(press)
                    || enter_lifts(press, activates, drag, at, &keyboard_lift)
            }),
            // Focused within, it moves one place with Ctrl+Shift and an arrow once the
            // focused node has turned the key down.
            false => {
                crate::reactive::on_key(
                    KeyAt::Node(source),
                    KeyPhase::Bubble,
                    KeyReveal::Focus,
                    move |event| {
                        event
                            .press()
                            .is_some_and(|press| step_keys(press, drag, at, &keyboard_lift))
                    },
                );
                on_key
            }
        }
    });
    Carrying {
        pointer,
        dragged,
        long_pressed,
        active,
        cancelled,
        face,
        finish,
    }
}

/// Keys on a focusable source given `drag`, while it has the focus and the keyboard holds no
/// carry of it (`held_keys` takes those). Space lifts its carry with the keyboard (and Enter,
/// after the source's own keys: `enter_lifts`), unless the
/// source also activates, when Space and Enter stay its own, or it keeps Space for another
/// (`lifts_on_space`); Ctrl+Shift and an arrow move it one
/// place (`step_keys`). Whether the key was taken.
fn carry_keys(
    press: KeyPress,
    activates: bool,
    drag: Func<PointerPress, Option<crate::drag::Carry>>,
    at: (
        NodeId,
        crate::reactive::ReadSignal<Option<crate::measure::Measured>>,
    ),
    lifted: &std::rc::Rc<dyn Fn(crate::drag::CarryId, crate::drag::CarryFace)>,
) -> bool {
    use crate::types::Key;
    let modifiers = press.modifiers;
    if !press.pressed || modifiers.alt || modifiers.logo {
        return false;
    }
    if step_keys(press, drag, at, lifted) {
        return true;
    }
    if press.key != Key::Space || activates || modifiers.ctrl || modifiers.shift {
        return false;
    }
    lift_by_keys(drag, at, lifted)
}

/// Enter on a focused source that lifts on Space, once its own keys have turned Enter down:
/// it lifts the carry as Space does. Whether it lifted.
fn enter_lifts(
    press: KeyPress,
    keeps_space: bool,
    drag: Func<PointerPress, Option<crate::drag::Carry>>,
    at: (
        NodeId,
        crate::reactive::ReadSignal<Option<crate::measure::Measured>>,
    ),
    lifted: &std::rc::Rc<dyn Fn(crate::drag::CarryId, crate::drag::CarryFace)>,
) -> bool {
    press.pressed
        && press.key == crate::types::Key::Enter
        && press.modifiers == crate::types::Modifiers::NONE
        && !keeps_space
        && lift_by_keys(drag, at, lifted)
}

/// How many steps an arrow takes a held carry over a free place: ten with Shift, as a
/// canvas nudges. (Ctrl+Shift and an arrow, a step of a carry not held, takes one.)
fn shift_steps(modifiers: crate::types::Modifiers) -> f32 {
    match modifiers.shift {
        true => 10.0,
        false => 1.0,
    }
}

fn arrow(key: crate::types::Key) -> Option<Vec2> {
    use crate::types::Key;
    match key {
        Key::ArrowUp => Some(Vec2::new(0.0, -1.0)),
        Key::ArrowDown => Some(Vec2::new(0.0, 1.0)),
        Key::ArrowLeft => Some(Vec2::new(-1.0, 0.0)),
        Key::ArrowRight => Some(Vec2::new(1.0, 0.0)),
        _ => None,
    }
}

/// Ctrl+Shift and an arrow on a source: its carry lifted, stepped to the nearest place that
/// way and dropped at once; one with no place that way is put down, dropping nothing. Whether
/// the key was taken: a press that lifts nothing is the source's own.
fn step_keys(
    press: KeyPress,
    drag: Func<PointerPress, Option<crate::drag::Carry>>,
    at: (
        NodeId,
        crate::reactive::ReadSignal<Option<crate::measure::Measured>>,
    ),
    lifted: &std::rc::Rc<dyn Fn(crate::drag::CarryId, crate::drag::CarryFace)>,
) -> bool {
    use crate::types::{WindowId, input::PointerId};
    let modifiers = press.modifiers;
    if !press.pressed || !modifiers.ctrl || !modifiers.shift || modifiers.alt || modifiers.logo {
        return false;
    }
    let Some(toward) = arrow(press.key) else {
        return false;
    };
    let Some(driver) = crate::drag::driver() else {
        return false;
    };
    if !lift_by_keys(drag, at, lifted) {
        return false;
    }
    let flat = |_| (Vec::new(), WindowId::MAIN);
    let stepped = driver.step(toward);
    driver.release(PointerId::Keyboard, !stepped, &flat);
    true
}

/// Keys while the keyboard holds this source's carry (a pointer's carry leaves keys to the
/// focused node): the arrows step it between the places it
/// can land, Space or Enter drops it there, and Escape or Tab puts it down where it was (Tab
/// does not move focus away from a carry in hand). Whether the key was taken.
fn held_keys(press: KeyPress, mine: crate::reactive::Signal<Option<crate::drag::CarryId>>) -> bool {
    use crate::reactive::Get;
    use crate::types::{Key, WindowId, input::PointerId};
    let modifiers = press.modifiers;
    if !press.pressed || modifiers.alt || modifiers.logo || modifiers.ctrl {
        return false;
    }
    let Some(driver) = crate::drag::driver() else {
        return false;
    };
    let held = mine.is_alive()
        && mine
            .get_untracked()
            .is_some_and(|id| crate::reactive::untrack(|| driver.holds(id)));
    if !held {
        return false;
    }
    let flat = |_| (Vec::new(), WindowId::MAIN);
    if let Some(toward) = arrow(press.key) {
        driver.step(toward * shift_steps(modifiers));
        return true;
    }
    match press.key {
        Key::Space | Key::Enter => {
            driver.release(PointerId::Keyboard, false, &flat);
            true
        }
        Key::Escape | Key::Tab => {
            driver.release(PointerId::Keyboard, true, &flat);
            true
        }
        _ => false,
    }
}

/// Lifts this source's carry with the keyboard: pressed at its middle, the item its own
/// rect. Whether it lifted.
fn lift_by_keys(
    drag: Func<PointerPress, Option<crate::drag::Carry>>,
    (node, laid_out): (
        NodeId,
        crate::reactive::ReadSignal<Option<crate::measure::Measured>>,
    ),
    lifted: &std::rc::Rc<dyn Fn(crate::drag::CarryId, crate::drag::CarryFace)>,
) -> bool {
    use crate::reactive::Get;
    use crate::types::{Rect, input::PointerId};
    let Some(driver) = crate::drag::driver().filter(|driver| driver.lifts(PointerId::Keyboard))
    else {
        return false;
    };
    let Some(rect) = laid_out.get_untracked().map(|measured| measured.rect) else {
        return false;
    };
    let at = PointerPress {
        window: crate::reactive::window_of(node),
        pos: rect.center(),
        local: Pos2::ZERO + rect.size() / 2.0,
        size: rect.size(),
        fraction: Vec2::new(0.5, 0.5),
        clicks: 0,
        modifiers: crate::types::Modifiers::NONE,
        touch: false,
        pen: None,
        predicted: None,
        time: crate::reactive::now(),
        pointer: PointerId::Keyboard,
    };
    let Some(mut carry) = drag.call(at) else {
        return false;
    };
    if carry.item.is_none() {
        let item = Rect::from_min_size(Pos2::ZERO - rect.size() / 2.0, rect.size());
        carry = carry.lifted_from(node, item);
    }
    let face = carry.face().clone();
    match driver.lift(carry, crate::drag::DragPoint::of(at)) {
        Some(id) => {
            lifted(id, face);
            true
        }
        None => false,
    }
}

/// What an `Interactive` given `drag` wraps its children in: a live region saying what the
/// carry does (unless it says nothing: `lifts_by_keys` off), and, built only while a carry
/// shows here, the overlay it floats in: its `preview`, or, while `replicated`, a `Replica`
/// of the children at `size`.
#[component]
fn CarriedFace(
    said: Option<crate::reactive::Memo<Option<String>>>,
    anchor: crate::reactive::Memo<crate::reactive::OverlayAnchor>,
    open: crate::reactive::Memo<bool>,
    floats: crate::reactive::ReadSignal<bool>,
    preview: std::rc::Rc<std::cell::RefCell<Option<Preview>>>,
    replicated: crate::reactive::Memo<bool>,
    size: crate::reactive::Memo<Vec2>,
    children: Option<Child>,
) -> NodeId {
    use crate::components::overlay::Overlay;
    use crate::primitives::{Frame, Layers, Replica};
    use crate::types::{LayerLevel, Placement};
    // Stacked over one box, the face lays its child out as a plain `Interactive` does: a
    // child that fills what it is given (a canvas) fills it here too. The status and the
    // overlay's anchor take no room and catch no pointer.
    use crate::reactive::Show;
    let status = said.map(|said| {
        view! {
            <CarryStatus said={said} />
        }
    });
    // Built only while a carry floats a preview here: most sources never do.
    let overlay = move || {
        let preview = std::rc::Rc::clone(&preview);
        view! {
            <Overlay
                anchor={anchor}
                placement=Placement::At
                takes_input=false
                inert_below=InertBelow::Nothing
                level=LayerLevel::Top
                contains_focus=false
                open={open}
            >|| {
                let shown = preview.borrow().clone();
                match shown {
                    Some(preview) => preview(),
                    None => view! {
                        <Frame />
                    },
                }
            }</Overlay>
        }
    };
    let shown = view! {
        <Frame children={children} />
    };
    // Built only while the children's own face is carried.
    let replica = move || {
        use crate::reactive::Get;
        view! {
            <Overlay
                anchor={anchor}
                placement=Placement::At
                takes_input=false
                inert_below=InertBelow::Nothing
                level=LayerLevel::Top
                contains_focus=false
                open={replicated}
            >||
                <Frame
                    width={move || crate::types::Extent::px(size.get().x)}
                    height={move || crate::types::Extent::px(size.get().y)}
                >
                    <Replica of={Some(shown)} />
                </Frame>
            </Overlay>
        }
    };
    view! {
        <Layers>
            {status}
            <Show value={floats}>{overlay()}</Show>
            <Show value={replicated}>{replica()}</Show>
            {shown}
        </Layers>
    }
}

/// A live region saying what a carry does, for a screen reader.
#[component]
fn CarryStatus(said: crate::reactive::Memo<Option<String>>) -> NodeId {
    use crate::reactive::Get;
    crate::reactive::component_accessibility(crate::reactive::create_memo(move || {
        let mut node = accesskit::Node::new(accesskit::Role::Status);
        node.set_live(accesskit::Live::Polite);
        if let Some(said) = said.get() {
            node.set_label(said);
        }
        node
    }));
    use crate::primitives::Frame;
    view! {
        <Frame />
    }
}
