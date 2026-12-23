//! A drag source: a node whose drag lifts a carry onto the drag board
//! (projects/be3/decisions/beui_drags_are_reachable_places.md), by the pointer or the keyboard
//! (projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md).

use std::cell::RefCell;
use std::rc::Rc;

use beui_view::reactive::*;
use beui_view::types::{
    FingerClaim, InertBelow, KeyPress, PointerButton, PointerInput, PointerPress, PointerStage,
    Pos2, Presses, Vec2,
};

use crate::Drag;

type Preview = Rc<dyn Fn() -> NodeId>;

/// A focused source's own key handling, given the keys the node itself hears.
type Keys = Rc<dyn Fn(KeyPress, Callback<KeyPress, bool>) -> bool>;

/// A node whose drag lifts a carry: what `drag` answers for a press, asked at its first drag
/// (past the threshold), at the press itself with `lifts_on_press` (a mouse's or pen's: a thumb,
/// a splitter), at a finger's hold with `lifts_on_long_press`, or by the keyboard (Space,
/// Ctrl+Shift and an arrow, Move in the palette). A press `drag` declines is the node's own
/// `Drag`'s. Built once, in the component, into a `Carried` whose parts go on the node's
/// `Interactive`:
///
/// ```ignore
/// let source = DragSource::new(drag).focusable(true).build();
/// view! {
///     <Interactive
///         @node_ref={source.node()}
///         focusable=true
///         presses={source.presses()}
///         takes={source.takes(FingerClaim::none())}
///         every_sample={source.every_sample()}
///         on_pointer={source.on_pointer()}
///         on_key={source.on_key(on_key)}
///     >
///         {source.face(children)}
///     </Interactive>
/// }
/// ```
pub struct DragSource {
    node: NodeRef,
    drag: Func<PointerPress, Option<beui_view::drag::Carry>>,
    gesture: Drag,
    focusable: bool,
    activates: bool,
    lifts_on_press: bool,
    lifts_on_long_press: bool,
    lifts_on_space: bool,
    lifts_by_keys: bool,
    can_lift: Prop<bool>,
}

impl DragSource {
    pub fn new<M>(
        drag: impl IntoPropValue<Func<PointerPress, Option<beui_view::drag::Carry>>, M>,
    ) -> Self {
        Self {
            node: NodeRef::new(),
            drag: drag.into_prop_value(),
            gesture: Drag::new(),
            focusable: false,
            activates: false,
            lifts_on_press: false,
            lifts_on_long_press: false,
            lifts_on_space: true,
            lifts_by_keys: true,
            can_lift: Prop::Static(true),
        }
    }

    /// The node's own `NodeRef`, where its component already keeps one.
    pub fn node(self, node: NodeRef) -> Self {
        Self { node, ..self }
    }

    /// What the node does with the presses and drags `drag` declines (a canvas's own pan or
    /// marquee), and its presses.
    pub fn drag(self, gesture: Drag) -> Self {
        Self { gesture, ..self }
    }

    /// Whether the node's `Interactive` is focusable: its own keys lift the carry then.
    pub fn focusable(self, focusable: bool) -> Self {
        Self { focusable, ..self }
    }

    /// Whether the node also activates (`on_activate`), when Space and Enter stay its own
    /// (projects/be3/decisions/beui_activating_drag_sources_keep_their_keys.md).
    pub fn activates(self, activates: bool) -> Self {
        Self { activates, ..self }
    }

    /// Whether a mouse's or pen's press lifts the carry at once, rather than past the drag
    /// threshold: a control's thumb or a splitter, which follows the pointer from its first
    /// point. A finger still lifts it past the threshold, which tells its drag from a scroll
    /// (or with `lifts_on_long_press`). A press that lifts and never moves still clicks.
    pub fn lifts_on_press(self, lifts_on_press: bool) -> Self {
        Self {
            lifts_on_press,
            ..self
        }
    }

    /// Whether a finger held still lifts the carry: the node's claim then holds (`takes`).
    /// Off by default: a held finger is a secondary press, the platform's way to a menu, and a
    /// finger lifts the carry by dragging along what the node takes. On for a source with no
    /// menu that a finger moves by holding it first (a card on a board, a row in a list that
    /// scrolls the other way).
    pub fn lifts_on_long_press(self, lifts_on_long_press: bool) -> Self {
        Self {
            lifts_on_long_press,
            ..self
        }
    }

    /// Whether Space lifts the carry from the keyboard, on a source that does not activate,
    /// and Enter too where the source's own keys turn it down. Off for a surface whose Space is
    /// another's: a canvas, where a held Space pans (projects/be3/guides/pan_and_zoom.md). Ctrl+Shift and an
    /// arrow, and Move in the palette, still move it.
    pub fn lifts_on_space(self, lifts_on_space: bool) -> Self {
        Self {
            lifts_on_space,
            ..self
        }
    }

    /// Whether the keyboard lifts the carry at all (Space, Ctrl+Shift and an arrow, Move in the
    /// palette), and a live region says what the carry does. Off for a control whose own keys
    /// move what it carries and whose value says where it is: a slider's thumb, a scrollbar's.
    /// Such a source is not measured, so its carry is drawn by its site or a preview, never as
    /// the source's own face.
    pub fn lifts_by_keys(self, lifts_by_keys: bool) -> Self {
        Self {
            lifts_by_keys,
            ..self
        }
    }

    /// Whether the keyboard can lift the carry now: the palette lists Move for the source only
    /// while it can, so one whose carry is none for now (a canvas with nothing selected) offers
    /// none.
    pub fn can_lift<M>(self, can_lift: impl IntoPropValue<Prop<bool>, M>) -> Self {
        Self {
            can_lift: can_lift.into_prop_value(),
            ..self
        }
    }

    /// Makes the source's carrying, in the component that builds its node.
    pub fn build(self) -> Carried {
        let source = self.node;
        let keeps_space = self.activates || !self.lifts_on_space;
        let carry = carrying(
            self.drag,
            (self.focusable, keeps_space, source),
            self.gesture.on_drag,
            self.gesture.on_held,
            (
                self.lifts_on_long_press,
                self.lifts_on_press,
                self.lifts_by_keys,
            ),
            self.can_lift,
        );
        let gesture = Drag {
            on_drag: carry.dragged,
            on_held: carry.long_pressed,
            ..self.gesture
        };
        let inner = gesture.on_pointer();
        let (begun, pressed) = (carry.begun, carry.pressed);
        let on_pointer = Callback::new(move |input: PointerInput| {
            let down =
                input.stage == PointerStage::Down && input.button == Some(PointerButton::Primary);
            let Some(press) = input.press.filter(|_| down) else {
                return inner.call(input);
            };
            begun.call(press);
            let heard = inner.call(input);
            pressed.call(press);
            heard
        });
        Carried(store(CarriedState {
            source,
            presses: gesture.presses(),
            every_sample: gesture.samples_every_move(),
            lifts_on_long_press: self.lifts_on_long_press,
            on_pointer,
            face: carry.face,
            finish: carry.finish,
            keys: Rc::default(),
        }))
    }
}

/// A drag source's carrying, built: the parts of its node's `Interactive`, held in the
/// component's scope.
#[derive(Clone, Copy)]
pub struct Carried(Stored<CarriedState>);

struct CarriedState {
    source: NodeRef,
    presses: Presses,
    every_sample: Prop<bool>,
    lifts_on_long_press: bool,
    on_pointer: Callback<PointerInput, bool>,
    face: Face,
    /// What the node's face, each time it is built, measures and hears keys by.
    finish: Rc<dyn Fn(NodeId) -> Option<Keys>>,
    keys: Rc<RefCell<Option<Keys>>>,
}

impl Carried {
    /// The node, for the `Interactive`'s `@node_ref`.
    pub fn node(&self) -> NodeRef {
        self.0.with(|state| state.source)
    }

    /// The presses the node takes.
    pub fn presses(&self) -> Presses {
        self.0.with(|state| state.presses)
    }

    /// The node's `every_sample`.
    pub fn every_sample(&self) -> Prop<bool> {
        self.0.with(|state| state.every_sample)
    }

    /// The node's finger claim, `claim` holding a finger held still when the source lifts on a
    /// long press.
    pub fn takes<M>(&self, claim: impl IntoPropValue<Prop<FingerClaim>, M>) -> Prop<FingerClaim> {
        let claim = claim.into_prop_value();
        match self.0.with(|state| state.lifts_on_long_press) {
            true => claim.map(FingerClaim::held),
            false => claim,
        }
    }

    /// The node's finger claim when it takes no movement of its own: one that holds a finger
    /// held still when the source lifts on a long press.
    pub fn takes_none(&self) -> Prop<FingerClaim> {
        self.takes(FingerClaim::none())
    }

    /// The `on_key` of a focusable node that hears no keys of its own: the carry's.
    pub fn keys(&self) -> Callback<KeyPress, bool> {
        self.on_key(Callback::<KeyPress, bool>::empty())
    }

    /// The node's `on_pointer`.
    pub fn on_pointer(&self) -> Callback<PointerInput, bool> {
        self.0.with(|state| state.on_pointer)
    }

    /// The node's children, wrapped in what draws the carry of them: a live region saying what
    /// it does, and, while it is carried, their face where the board puts it. Built where the
    /// node is, each time it is: the carry is put down when it goes.
    pub fn face(&self, children: impl Into<Option<Child>>) -> NodeId {
        let children = children.into();
        let Face {
            said,
            anchor,
            open,
            floats,
            preview,
            replicated,
            size,
        } = self.0.with(|state| state.face.clone());
        let face = view! {
            <CarriedFace said anchor open floats preview replicated size children />
        };
        let finish = self.0.with(|state| Rc::clone(&state.finish));
        let keys = finish(face);
        self.0.with(|state| *state.keys.borrow_mut() = keys);
        face
    }

    /// The node's `on_key`: the carry's keys around `on_key`, the node's own.
    pub fn on_key<M>(
        &self,
        on_key: impl IntoPropValue<Callback<KeyPress, bool>, M>,
    ) -> Callback<KeyPress, bool> {
        let on_key = on_key.into_prop_value();
        let keys = self.0.with(|state| Rc::clone(&state.keys));
        Callback::new(move |press: KeyPress| {
            let carried = keys.borrow().clone();
            match carried {
                Some(carried) => carried(press, on_key),
                None => on_key.call(press),
            }
        })
    }
}

/// The children of a drag source's node, as `Carried::face` wraps them.
#[component]
pub fn CarryFace(carried: Carried, children: Option<Child>) -> NodeId {
    carried.face(children)
}

/// What `CarriedFace` draws from.
#[derive(Clone)]
struct Face {
    said: Option<Memo<Option<String>>>,
    anchor: Memo<OverlayAnchor>,
    open: Memo<bool>,
    floats: ReadSignal<bool>,
    preview: Rc<RefCell<Option<Preview>>>,
    /// Whether the source's own face is carried, drawn by a `Replica` in a top layer.
    replicated: Memo<bool>,
    /// The size the source is laid out at, which its carried face takes.
    size: Memo<Vec2>,
}

/// A source's carrying, before its face is built: the press callbacks, what the face draws
/// from, and, once the face is built, what measures and lifts it and the keys of a focused
/// source.
struct Carrying {
    begun: Callback<PointerPress>,
    pressed: Callback<PointerPress>,
    dragged: Callback<PointerPress>,
    long_pressed: Callback<PointerPress>,
    face: Face,
    finish: Rc<dyn Fn(NodeId) -> Option<Keys>>,
}

/// Wraps a press's drags so the first drag of each press (past the threshold) asks `drag` for a
/// carry and lifts it onto the tree's drag driver; once lifted, the driver follows the pointer
/// and the press hears no more drags. While the carry is held, the children's own face is drawn
/// where its frame puts the item, in a top layer of its own (a `Replica`, so no scroll around
/// them clips it), pinned by its top left corner and in this node's window, and they draw
/// nothing where they are laid out, keeping their place. A `face` that is a `preview` floats in
/// the same way instead while the carry floats (a carry crossing windows waits for the frame to
/// name one), or `Site` (`Carry::drawn_by_site`), when nothing is
/// drawn here for it. The source hears the carry keys while the focus is on it or within it
/// (`carry_keys`, `step_keys`, `held_keys`). If this node goes while its carry is held, the
/// carry is put down, dropping nothing.
fn carrying(
    drag: Func<PointerPress, Option<beui_view::drag::Carry>>,
    (focusable, activates, source): (bool, bool, beui_view::reactive::NodeRef),
    on_drag: Callback<PointerPress>,
    on_long_press_drag: Callback<PointerPress>,
    (lifts_on_long_press, lifts_on_press, lifts_by_keys): (bool, bool, bool),
    can_lift: Prop<bool>,
) -> Carrying {
    use beui_view::reactive::{Get, Set, create_memo, create_signal, on_cleanup};
    use beui_view::types::Rect;
    use std::cell::Cell;
    use std::cell::RefCell;
    use std::rc::Rc;

    // Whether this press has dragged (or lifted at its press) and asked `drag` for a carry.
    let asked = Rc::new(Cell::new(false));
    // Whether this press lifted a carry: the board follows its drags from then on, so they
    // are not this node's to hear.
    let lifted = Rc::new(Cell::new(false));
    let origin = Rc::new(Cell::new(None::<PointerPress>));
    let mine = create_signal(None::<beui_view::drag::CarryId>);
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
        Rc::new(move |face: beui_view::drag::CarryFace| {
            use beui_view::drag::CarryFace;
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
    let held_here = move |driver: &std::rc::Rc<dyn beui_view::drag::Driver>| {
        beui_view::reactive::untrack(|| {
            mine.is_alive() && mine.get_untracked().is_some_and(|id| driver.holds(id))
        })
    };
    // Asks `drag` for a carry at `press`, while its pointer carries nothing and this node's
    // carry is not held.
    let ask = move |press: PointerPress| {
        beui_view::drag::driver()
            .filter(|driver| driver.lifts(press.pointer) && !held_here(driver))
            .and_then(|_| drag.call(press))
    };
    // Where the children are laid out, measured once the wrapper below is built.
    let measured = create_signal(
        None::<beui_view::reactive::ReadSignal<Option<beui_view::measure::Measured>>>,
    );
    // Lifts `carry` at `press`.
    let lift = {
        let (origin, show_face, lifted) = (
            Rc::clone(&origin),
            Rc::clone(&show_face),
            Rc::clone(&lifted),
        );
        Rc::new(
            move |mut carry: beui_view::drag::Carry, press: PointerPress| {
                let Some(driver) = beui_view::drag::driver()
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
                    lifts_by_keys || !matches!(face, beui_view::drag::CarryFace::Source),
                    "a source that lifts by no keys is not measured: its site or a preview draws it"
                );
                if let Some(id) = driver.lift(carry, beui_view::drag::DragPoint::of(press)) {
                    lifted.set(true);
                    show_face(face);
                    by_keys.set(false);
                    mine.set(Some(id));
                }
            },
        )
    };
    // A press the source owns begins afresh as it goes down; with `lifts_on_press`, a mouse's
    // or pen's lifts the carry at once, after the source hears the press.
    let begun = {
        let (asked, lifted, origin) = (Rc::clone(&asked), Rc::clone(&lifted), Rc::clone(&origin));
        Callback::new(move |press: PointerPress| {
            asked.set(false);
            lifted.set(false);
            origin.set(Some(press));
        })
    };
    let pressed = {
        let (asked, lift) = (Rc::clone(&asked), Rc::clone(&lift));
        Callback::new(move |press: PointerPress| {
            if lifts_on_press && !press.touch {
                asked.set(true);
                if let Some(carry) = ask(press) {
                    lift(carry, press);
                }
            }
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
    // The frame this node's carry shows, while it holds one.
    let frame = create_memo(move || {
        let id = mine.get()?;
        beui_view::drag::driver()?.frame(id)
    });
    let drawn = create_memo(move || frame.get().filter(|frame| !frame.drawn_elsewhere));
    let floating = create_memo(move || drawn.get().is_some_and(|frame| frame.floating));
    // The source's own face is drawn where the frame says while it is carried, floating under
    // the pointer or on the place chosen (where a site that shows it there, a list in its new
    // order, lays it out), in a top layer where nothing clips it.
    let replicated = create_memo(move || drawn.get().is_some() && !previewed.get());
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
        beui_view::reactive::create_effect_on_change(
            move || replicated.get().then(|| size.get()),
            move |now, before| {
                if let (Some(now), Some(before)) = (now, before)
                    && now != before
                    && let Some(driver) = beui_view::drag::driver()
                {
                    driver.retrack();
                }
            },
        );
    }
    let anchor = create_memo(move || {
        beui_view::reactive::OverlayAnchor::Point(
            frame.get().map_or(Pos2::ZERO, |frame| frame.item.min),
        )
    });
    let open = create_memo(move || floating.get() && floats_here.get());
    // What this node's carry last said, for a screen reader.
    let said = lifts_by_keys.then(|| {
        create_memo(move || {
            let id = mine.get()?;
            let (said_by, said) = beui_view::drag::driver()?.said()?;
            (said_by == id).then_some(said)
        })
    });
    let keyboard_lift = {
        let show_face = Rc::clone(&show_face);
        Rc::new(
            move |id: beui_view::drag::CarryId, face: beui_view::drag::CarryFace| {
                show_face(face);
                by_keys.set(true);
                mine.set(Some(id));
            },
        ) as Rc<dyn Fn(beui_view::drag::CarryId, beui_view::drag::CarryFace)>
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
    let finish = Rc::new(move |wrapped: NodeId| -> Option<Keys> {
        use beui_view::reactive::{KeyAt, KeyReveal};
        use beui_view::types::KeyPhase;
        // If the node goes while its carry is held, the carry is put down, dropping nothing.
        on_cleanup(move || {
            let id = mine.is_alive().then(|| mine.get_untracked()).flatten();
            if let (Some(id), Some(driver)) = (id, beui_view::drag::driver()) {
                driver.put_down(id);
            }
        });
        if !lifts_by_keys {
            return None;
        }
        let keyboard_lift = Rc::clone(&keyboard_lift);
        let laid_out = beui_view::measure::measure(wrapped);
        measured.set(Some(laid_out));
        let at = (wrapped, laid_out);
        // The source hears the carry keys while it or a node within it has the focus (a tab
        // bar's row, whose tab is the focusable button inside it), and offers "Move" in the
        // palette then, while it can lift, in an action scope of its own: registered afresh each
        // time it comes to, and let go with the run that registered it.
        {
            let lift = Rc::clone(&keyboard_lift);
            beui_view::reactive::create_effect(move || {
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
        beui_view::reactive::on_key(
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
            true => Some(
                Rc::new(move |press: KeyPress, on_key: Callback<KeyPress, bool>| {
                    carry_keys(press, activates, drag, at, &keyboard_lift)
                        || on_key.call(press)
                        || enter_lifts(press, activates, drag, at, &keyboard_lift)
                }) as Keys,
            ),
            // Focused within, it moves one place with Ctrl+Shift and an arrow once the
            // focused node has turned the key down. With nothing focused every listener hears a
            // key, and none of them is the one to move.
            false => {
                beui_view::reactive::on_key(
                    KeyAt::Node(source),
                    KeyPhase::Bubble,
                    KeyReveal::Focus,
                    move |event| {
                        event
                            .press()
                            .filter(|_| event.target.node.is_some())
                            .is_some_and(|press| step_keys(press, drag, at, &keyboard_lift))
                    },
                );
                None
            }
        }
    });
    Carrying {
        begun,
        pressed,
        dragged,
        long_pressed,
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
    drag: Func<PointerPress, Option<beui_view::drag::Carry>>,
    at: (
        NodeId,
        beui_view::reactive::ReadSignal<Option<beui_view::measure::Measured>>,
    ),
    lifted: &std::rc::Rc<dyn Fn(beui_view::drag::CarryId, beui_view::drag::CarryFace)>,
) -> bool {
    use beui_view::types::Key;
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
    drag: Func<PointerPress, Option<beui_view::drag::Carry>>,
    at: (
        NodeId,
        beui_view::reactive::ReadSignal<Option<beui_view::measure::Measured>>,
    ),
    lifted: &std::rc::Rc<dyn Fn(beui_view::drag::CarryId, beui_view::drag::CarryFace)>,
) -> bool {
    press.pressed
        && press.key == beui_view::types::Key::Enter
        && press.modifiers == beui_view::types::Modifiers::NONE
        && !keeps_space
        && lift_by_keys(drag, at, lifted)
}

/// How many steps an arrow takes a held carry over a free place: ten with Shift, as a
/// canvas nudges. (Ctrl+Shift and an arrow, a step of a carry not held, takes one.)
fn shift_steps(modifiers: beui_view::types::Modifiers) -> f32 {
    match modifiers.shift {
        true => 10.0,
        false => 1.0,
    }
}

fn arrow(key: beui_view::types::Key) -> Option<Vec2> {
    use beui_view::types::Key;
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
    drag: Func<PointerPress, Option<beui_view::drag::Carry>>,
    at: (
        NodeId,
        beui_view::reactive::ReadSignal<Option<beui_view::measure::Measured>>,
    ),
    lifted: &std::rc::Rc<dyn Fn(beui_view::drag::CarryId, beui_view::drag::CarryFace)>,
) -> bool {
    use beui_view::types::{WindowId, input::PointerId};
    let modifiers = press.modifiers;
    if !press.pressed || !modifiers.ctrl || !modifiers.shift || modifiers.alt || modifiers.logo {
        return false;
    }
    let Some(toward) = arrow(press.key) else {
        return false;
    };
    let Some(driver) = beui_view::drag::driver() else {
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
fn held_keys(
    press: KeyPress,
    mine: beui_view::reactive::Signal<Option<beui_view::drag::CarryId>>,
) -> bool {
    use beui_view::reactive::Get;
    use beui_view::types::{Key, WindowId, input::PointerId};
    let modifiers = press.modifiers;
    if !press.pressed || modifiers.alt || modifiers.logo || modifiers.ctrl {
        return false;
    }
    let Some(driver) = beui_view::drag::driver() else {
        return false;
    };
    let held = mine.is_alive()
        && mine
            .get_untracked()
            .is_some_and(|id| beui_view::reactive::untrack(|| driver.holds(id)));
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
    drag: Func<PointerPress, Option<beui_view::drag::Carry>>,
    (node, laid_out): (
        NodeId,
        beui_view::reactive::ReadSignal<Option<beui_view::measure::Measured>>,
    ),
    lifted: &std::rc::Rc<dyn Fn(beui_view::drag::CarryId, beui_view::drag::CarryFace)>,
) -> bool {
    use beui_view::reactive::Get;
    use beui_view::types::{Rect, input::PointerId};
    let Some(driver) = beui_view::drag::driver().filter(|driver| driver.lifts(PointerId::Keyboard))
    else {
        return false;
    };
    let Some(rect) = laid_out.get_untracked().map(|measured| measured.rect) else {
        return false;
    };
    let at = PointerPress {
        window: beui_view::reactive::window_of(node),
        pos: rect.center(),
        local: Pos2::ZERO + rect.size() / 2.0,
        size: rect.size(),
        fraction: Vec2::new(0.5, 0.5),
        clicks: 0,
        modifiers: beui_view::types::Modifiers::NONE,
        touch: false,
        pen: None,
        predicted: None,
        time: beui_view::reactive::now(),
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
    match driver.lift(carry, beui_view::drag::DragPoint::of(at)) {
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
    said: Option<beui_view::reactive::Memo<Option<String>>>,
    anchor: beui_view::reactive::Memo<beui_view::reactive::OverlayAnchor>,
    open: beui_view::reactive::Memo<bool>,
    floats: beui_view::reactive::ReadSignal<bool>,
    preview: std::rc::Rc<std::cell::RefCell<Option<Preview>>>,
    replicated: beui_view::reactive::Memo<bool>,
    size: beui_view::reactive::Memo<Vec2>,
    children: Option<Child>,
) -> NodeId {
    use beui_view::components::overlay::Overlay;
    use beui_view::primitives::{Frame, Layers, Replica};
    use beui_view::types::{LayerLevel, Placement};
    // Stacked over one box, the face lays its child out as a plain `Interactive` does: a
    // child that fills what it is given (a canvas) fills it here too. The status and the
    // overlay's anchor take no room and catch no pointer.
    use beui_view::reactive::Show;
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
        use beui_view::reactive::Get;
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
                    width={move || beui_view::types::Extent::px(size.get().x)}
                    height={move || beui_view::types::Extent::px(size.get().y)}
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
fn CarryStatus(said: beui_view::reactive::Memo<Option<String>>) -> NodeId {
    use beui_view::reactive::Get;
    beui_view::reactive::component_accessibility(beui_view::reactive::create_memo(move || {
        let mut node = accesskit::Node::new(accesskit::Role::Status);
        node.set_live(accesskit::Live::Polite);
        if let Some(said) = said.get() {
            node.set_label(said);
        }
        node
    }));
    use beui_view::primitives::Frame;
    view! {
        <Frame />
    }
}
