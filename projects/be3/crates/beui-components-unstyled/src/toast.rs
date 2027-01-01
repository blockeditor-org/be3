use crate::layer_policy::LayerPolicy;
use be_lib_motion::{SpringMotion, Velocity};
use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::time::Duration;

use crate::layer_stack::Overlay;
use crate::settle::{Settle, use_settle};
use accesskit::{Live, Node, Role};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Image;
use beui_view::types::Placement;
use beui_view::types::{KeptClear, LayerLevel};

use crate::floating::Edge;
use crate::gestures;
use beui_view::types::{Direction, DragGesture, PointerPress, Pos2, Vec2};

pub const TOAST_DURATION: Duration = Duration::from_secs(8);
pub const TOAST_LIMIT: usize = 3;
/// A toast let go farther than this share of its size from where it rests goes.
pub const TOAST_SWIPE_SHARE: f32 = 0.4;
/// A toast let go faster than this, in points a second, away from where it rests goes.
pub const TOAST_SWIPE_SPEED: f32 = 500.0;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ToastAction {
    pub key: String,
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Toast {
    pub id: u64,
    pub source: String,
    pub title: String,
    pub message: String,
    pub danger: bool,
    pub image: Option<Image>,
    pub actions: Vec<ToastAction>,
    pub activates: bool,
    pub sticky: bool,
}

impl Toast {
    pub fn expires(&self) -> bool {
        !self.sticky && !self.danger
    }
}

impl Hash for Toast {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
        self.source.hash(state);
        self.title.hash(state);
        self.message.hash(state);
        self.danger.hash(state);
        self.image.as_ref().map(Image::id).hash(state);
        self.actions.hash(state);
        self.activates.hash(state);
        self.sticky.hash(state);
    }
}

/// What a [`Toasts`] stack tells its face, which lays out a [`ToastEntry`] for each toast shown
/// in a [`ToastLog`].
#[derive(Clone, Copy)]
pub struct ToastsHandle {
    pub shown: ReadSignal<Vec<Toast>>,
    /// How many older toasts do not show.
    pub hidden: Memo<usize>,
    /// Whether the newest lies at the bottom, by the edge, for a scroll to keep to its end.
    pub from_bottom: Memo<bool>,
}

/// What the parts of a stack share, found through context.
#[derive(Clone, Copy)]
struct ToastsRoot {
    toasts: Memo<Vec<Toast>>,
    shown: Signal<Vec<Toast>>,
    off: Stored<RefCell<Vec<u64>>>,
    /// Those on their way off, which take no presses.
    leaving: Signal<Vec<u64>>,
    swipe: Swipe,
    /// What each of them draws, by itself.
    pieces: Signal<Vec<NodeRef>>,
    /// The toast the pointer is on.
    pointed: Signal<Option<u64>>,
    /// Whether the time of those shown stands still: the pointer or the focus is in the stack.
    waits: Memo<bool>,
    label: Memo<String>,
    on_dismiss: Callback<u64>,
    on_action: Callback<(u64, String)>,
    on_activate: Callback<u64>,
}

impl ToastsRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in `Toasts`"))
    }
}

#[derive(Clone, Copy)]
pub struct ToastHandle {
    pub toast: ReadSignal<Toast>,
    /// Whether the person may put it away without answering it.
    pub dismissable: bool,
    pub dismiss: Callback<()>,
    pub activate: Callback<()>,
    pub act: Callback<String>,
}

/// The toast stack: a `Pass` overlay at `LayerLevel::Latest`, so a toast comes over
/// a dialog that is open and a dialog opened later covers it, with a live region (an error is an assertive
/// alert). One whose owner changes it under the same `id` changes in place, its
/// time beginning again.
///
/// Only the newest `limit` show, the rest counted in `ToastsHandle::hidden`; a
/// hidden toast's timer, on the frame clock, starts once it shows, and begins again once neither
/// the pointer nor the focus is in the stack any more. A toast that
/// is `sticky` or `danger` stays until dismissed. A press beside the toasts goes to what is
/// beneath ([`ToastPiece`]).
///
/// A toast comes in over the stack's `edge` (at a corner from its side) and goes back out that way
/// as `provide_settle` says, and a drag carries it that way, or at a corner either way along
/// it: let go past `TOAST_SWIPE_SHARE` of its size or faster than
/// `TOAST_SWIPE_SPEED` away from its rest, it flies off the way it was going at
/// the speed it was let go at, and `on_dismiss` hears it once it is off;
/// otherwise it springs back from that speed. A dismiss (its handle's or its
/// time running out) sends it off from rest, or, while it is held, once it is
/// let go, at the speed it is let go at. A toast taken out of `toasts` slides
/// off the same way before it goes; one dismissed and kept collapses, and one changed before it
/// is off comes back. Without `on_dismiss` the toasts ask something only their own actions
/// answer: none is swiped, and their face offers no other way out (`ToastHandle::dismissable`).
#[component]
pub fn Toasts(
    anchor: Prop<OverlayAnchor>,
    toasts: Prop<Vec<Toast>>,
    edge: Prop<Edge>,
    #[prop(default = String::from("Notifications"))] label: Prop<String>,
    #[prop(default = TOAST_LIMIT)] limit: Prop<usize>,
    on_dismiss: Callback<u64>,
    on_action: Callback<(u64, String)>,
    on_activate: Callback<u64>,
    #[prop(children)] face: RenderFn<ToastsHandle, NodeId>,
) -> NodeId {
    let all = toasts.memo();
    let hidden = create_memo(move || all.with(|toasts| toasts.len().saturating_sub(limit.get())));
    let toasts = create_memo(move || all.with(|toasts| toasts[hidden.get()..].to_vec()));
    let shown = create_signal(Vec::<Toast>::new());
    let off = store(RefCell::new(Vec::<u64>::new()));
    let layer = NodeRef::new();
    create_effect(move || {
        let wanted = toasts.get();
        let comes = shown.with_untracked(|shown| {
            let held = |toast: &Toast| shown.iter().any(|held| held.id == toast.id);
            !shown.is_empty() && !wanted.iter().all(held)
        });
        // The first opens the layer, which raises it; one that joins it comes over the rest too.
        if comes && let Some(layer) = layer.try_get() {
            layer.raise_overlay();
        }
        let next =
            off.with(|off| keep_leaving(&shown.get_untracked(), wanted, &mut off.borrow_mut()));
        shown.set(next);
    });
    let open = create_memo(move || shown.with(|shown| !shown.is_empty()));
    let leaving = create_signal(Vec::<u64>::new());
    let stays = create_memo(move || {
        shown.with(|shown| {
            leaving.with(|leaving| shown.iter().any(|toast| !leaving.contains(&toast.id)))
        })
    });
    let from_bottom = create_memo(move || {
        matches!(
            edge.get(),
            Edge::Bottom | Edge::BottomStart | Edge::BottomEnd
        )
    });
    let placement = edge.map(|edge| match edge {
        Edge::Top => Placement::InsideTop,
        Edge::TopStart => Placement::InsideTopStart,
        Edge::TopEnd => Placement::InsideTopEnd,
        Edge::Bottom => Placement::InsideBottom,
        Edge::BottomStart => Placement::InsideBottomStart,
        Edge::BottomEnd => Placement::InsideBottomEnd,
    });
    let label = label.memo();
    let way = create_memo(move || match edge.get() {
        Edge::TopStart | Edge::BottomStart => Way::new(Direction::Horizontal, -1.0),
        Edge::TopEnd | Edge::BottomEnd => Way::new(Direction::Horizontal, 1.0),
        Edge::Top => Way::new(Direction::Vertical, -1.0),
        Edge::Bottom => Way::new(Direction::Vertical, 1.0),
    });
    let pieces = create_signal(Vec::<NodeRef>::new());
    let pointed = create_signal(None::<u64>);
    let focused = beui_view::actions_host::watch_focused();
    let waits = create_memo(move || {
        focused.track();
        let layer = layer.try_get();
        pointed.get().is_some()
            || layer.is_some_and(|layer| untrack(|| focus_ancestry().contains(&layer)))
    });
    provide_context(ToastsRoot {
        toasts,
        shown,
        off,
        leaving,
        swipe: Swipe {
            settle: use_settle(),
            way,
        },
        pieces,
        pointed,
        waits,
        label,
        on_dismiss,
        on_action,
        on_activate,
    });
    view! {
        <Overlay
            anchor
            placement={placement}
            @node_ref=&layer
            policy={move || match stays.get() {
                true => LayerPolicy::Pass,
                false => LayerPolicy::Inert,
            }}
            pieces={move || Some(pieces.get())}
            level=LayerLevel::Latest
            contains_focus=false
            open={open}
        >|| {
            face.call(ToastsHandle {
                shown: shown.read_only(),
                hidden,
                from_bottom,
            })
        }</Overlay>
    }
}

/// What the stack draws: the owner's toasts, in their order, with each it took
/// away still in place until it has slid off. One already off (dismissed and
/// heard by `on_dismiss`) is dropped rather than kept.
fn keep_leaving(shown: &[Toast], wanted: Vec<Toast>, off: &mut Vec<u64>) -> Vec<Toast> {
    let mut next = wanted;
    for (index, toast) in shown.iter().enumerate() {
        if next.iter().any(|kept| kept.id == toast.id) {
            continue;
        }
        if let Some(at) = off.iter().position(|id| *id == toast.id) {
            off.remove(at);
            continue;
        }
        let at = shown[..index]
            .iter()
            .rev()
            .find_map(|before| next.iter().position(|kept| kept.id == before.id))
            .map_or(0, |at| at + 1);
        next.insert(at, toast.clone());
    }
    next
}

/// The live region a stack's toasts are read from as they come, around the list of them.
#[component]
pub fn ToastLog(children: Child) -> NodeId {
    let label = ToastsRoot::of("ToastLog").label;
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Log);
        node.set_label(label.get());
        node.set_live(Live::Polite);
        node
    }));
    view! {
        <Frame>{children}</Frame>
    }
}

/// One of the cards a stack is made of: a press beside them all goes to what is beneath. One not
/// `there` any more takes none and is not read out, though it is still seen on its way off.
#[component]
pub fn ToastPiece(#[prop(default = true)] there: Prop<bool>, children: Child) -> NodeId {
    let pieces = ToastsRoot::of("ToastPiece").pieces;
    let piece = NodeRef::new();
    let there = there.memo();
    let leave = move || {
        if pieces.is_alive() && pieces.with_untracked(|pieces| pieces.contains(&piece)) {
            pieces.update(|pieces| pieces.retain(|held| *held != piece));
        }
    };
    create_effect(move || match there.get() {
        true => pieces.update(|pieces| pieces.push(piece)),
        false => leave(),
    });
    on_cleanup(leave);
    let card = view! {
        <Frame @node_ref=&piece inert={move || !there.get()}>{children}</Frame>
    };
    // The root's own notices stand above those a page shows.
    keep_clear(card, KeptClear::Control);
    card
}

/// How a toast comes in and goes.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Way {
    axis: Direction,
    /// Which way along it: 1 right or down, -1 left or up.
    side: f32,
}

impl Way {
    const fn new(axis: Direction, side: f32) -> Self {
        Self { axis, side }
    }

    /// The offset of one carried to `offset`: one that goes over the edge in the middle isn't
    /// pulled away from it.
    fn carried(self, offset: f32) -> f32 {
        match self.axis {
            Direction::Horizontal => offset,
            Direction::Vertical => (offset * self.side).max(0.0) * self.side,
        }
    }
}

#[derive(Clone, Copy)]
struct Swipe {
    settle: Settle,
    way: Memo<Way>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Heading {
    Rest,
    /// Off its stack, the way the sign says.
    Off(f32),
}

struct Held {
    heading: Heading,
    /// Its motion towards where it is heading; its displacement follows the offset.
    motion: SpringMotion,
    /// The mouse holding it.
    mouse: Option<Grip>,
    /// A finger carrying it.
    finger: bool,
    /// Dismissed, or taken away by its owner: it goes once let go, whatever way.
    dismissed: bool,
    /// It goes because its time ran out, and nobody sent it off.
    expired: bool,
    gone: bool,
}

struct Grip {
    /// Where it was pressed, and the toast's offset then.
    from: f32,
    start: f32,
    velocity: Velocity,
    /// Whether it has dragged the toast: a press that has not (a click on the
    /// toast's buttons) leaves where it is going alone.
    moved: bool,
}

struct Motion {
    swipe: Swipe,
    offset: Signal<f32>,
    /// Its laid out size along its way, how far it moves to be off its stack: 0 until it is
    /// laid out.
    length: Signal<f32>,
    held: RefCell<Held>,
    animation: Cell<Option<Animation>>,
    gone: Signal<bool>,
    on_leaving: Callback<bool>,
    on_off: Callback<()>,
}

impl Motion {
    fn way(&self) -> Way {
        self.swipe.way.get_untracked()
    }

    /// Hears its laid out size: the first puts it off its stack, to come in from there.
    fn laid_out(&self, size: Vec2) {
        let was = self.length.get_untracked();
        let length = self.way().axis.main(size);
        if length <= 0.0 || length == was {
            return;
        }
        self.length.set(length);
        if was == 0.0 {
            self.offset.set(self.way().side * length);
            if let Some(animation) = self.animation.get() {
                animation.start();
            }
        }
    }

    fn target(&self, heading: Heading) -> f32 {
        match heading {
            Heading::Rest => 0.0,
            Heading::Off(side) => side * self.length.get_untracked(),
        }
    }

    /// Sends it toward `heading` from `velocity`; one held moves once let go.
    fn head(&self, heading: Heading, velocity: f32) {
        {
            let mut held = self.held.borrow_mut();
            if held.gone {
                return;
            }
            held.heading = heading;
            held.motion.release(velocity);
            if held.mouse.is_some() || held.finger {
                return;
            }
        }
        self.on_leaving.call(heading != Heading::Rest);
        if let Some(animation) = self.animation.get() {
            animation.stop();
            animation.start();
        }
    }

    fn dismiss(&self) {
        let heading = {
            let mut held = self.held.borrow_mut();
            held.dismissed = true;
            held.expired = false;
            held.heading
        };
        // One already on its way off keeps going.
        if heading == Heading::Rest {
            let side = self.way().side;
            self.head(Heading::Off(side), 0.0);
        }
    }

    /// Its time ran out.
    fn expire(&self) {
        let leaving = {
            let held = self.held.borrow();
            held.dismissed || held.heading != Heading::Rest
        };
        if !leaving {
            self.dismiss();
            self.held.borrow_mut().expired = true;
        }
    }

    /// Brings back one on its way off, unless its owner took it away.
    fn recall(&self) {
        let velocity = {
            let mut held = self.held.borrow_mut();
            if held.heading == Heading::Rest && !held.dismissed {
                return;
            }
            held.dismissed = false;
            held.expired = false;
            held.motion.velocity
        };
        self.head(Heading::Rest, velocity);
    }

    fn grab(&self) {
        if let Some(animation) = self.animation.get() {
            animation.stop();
        }
    }

    fn carry(&self, delta: f32) {
        let way = self.way();
        self.offset
            .update(|offset| *offset = way.carried(*offset + delta));
    }

    /// Let go at `velocity`: off the way it was going if it went far or fast
    /// enough, back to rest otherwise, on the spring from that speed.
    /// One dismissed while held goes whatever way it is let go.
    fn release(&self, velocity: f32) {
        let offset = self.offset.get_untracked();
        let length = self.length.get_untracked();
        let Way { axis, side } = self.way();
        let away = match (axis, offset == 0.0) {
            (Direction::Vertical, _) => side,
            (Direction::Horizontal, true) => velocity.signum(),
            (Direction::Horizontal, false) => offset.signum(),
        };
        let thrown = velocity * away > TOAST_SWIPE_SPEED;
        let far = offset.abs() > TOAST_SWIPE_SHARE * length;
        let dismissed = self.held.borrow().dismissed;
        let heading = match (
            (far || thrown) && velocity * away > -TOAST_SWIPE_SPEED,
            dismissed,
        ) {
            (true, _) => {
                self.held.borrow_mut().expired = false;
                Heading::Off(away)
            }
            (false, true) => Heading::Off(match (axis, velocity == 0.0, offset == 0.0) {
                (Direction::Horizontal, false, _) => velocity.signum(),
                (Direction::Horizontal, true, false) => away,
                _ => side,
            }),
            (false, false) => Heading::Rest,
        };
        self.head(heading, velocity);
    }

    fn along(&self, at: Pos2) -> f32 {
        self.way().axis.main(at.to_vec2())
    }

    fn press(&self, press: PointerPress) {
        if press.touch {
            return;
        }
        self.grab();
        let offset = self.offset.get_untracked();
        self.held.borrow_mut().mouse = Some(Grip {
            from: self.along(press.pos),
            start: offset,
            velocity: Velocity::new(press.time, press.pos),
            moved: false,
        });
    }

    fn drag(&self, press: PointerPress) {
        let offset = {
            let mut held = self.held.borrow_mut();
            let Some(grip) = held.mouse.as_mut() else {
                return;
            };
            grip.velocity.sample(press.time, press.pos);
            // The core drags a press only once it has moved the drag threshold: a click's
            // jitter is no drag.
            grip.moved = true;
            grip.start + self.along(press.pos) - grip.from
        };
        self.offset.set(self.way().carried(offset));
    }

    fn let_go(&self, cancelled: bool) {
        let Some(grip) = self.held.borrow_mut().mouse.take() else {
            return;
        };
        let (finger, heading) = {
            let held = self.held.borrow();
            (held.finger, held.heading)
        };
        match (finger, cancelled, grip.moved) {
            (true, _, _) => {}
            (false, _, false) => self.head(heading, 0.0),
            (false, true, true) => self.head(Heading::Rest, 0.0),
            (false, false, true) => {
                self.release(self.way().axis.main(grip.velocity.at(input_time())))
            }
        }
    }

    fn finger(&self, gesture: DragGesture) {
        if gesture.started {
            self.held.borrow_mut().finger = true;
            self.grab();
        }
        self.carry(self.way().axis.main(gesture.delta));
        if gesture.ended || gesture.cancelled {
            self.held.borrow_mut().finger = false;
            if self.held.borrow().mouse.is_some() {
                return;
            }
            match gesture.cancelled {
                true => self.head(Heading::Rest, 0.0),
                false => self.release(self.way().axis.main(gesture.velocity)),
            }
        }
    }

    fn step(&self, frame: AnimationFrame) -> bool {
        let (heading, mut motion) = {
            let held = self.held.borrow();
            (held.heading, held.motion)
        };
        let target = self.target(heading);
        motion.displacement = self.offset.get_untracked() - target;
        let moving = self
            .swipe
            .settle
            .advance(&mut motion, frame.delta.as_secs_f32());
        self.held.borrow_mut().motion = motion;
        let offset = target + motion.displacement;
        let off = match heading {
            Heading::Off(side) => offset * side >= self.length.get_untracked(),
            Heading::Rest => false,
        };
        if off || !moving {
            return false;
        }
        self.offset.set(offset);
        true
    }

    fn finish(&self) {
        let heading = self.held.borrow().heading;
        self.offset.set(self.target(heading));
        self.held.borrow_mut().motion = SpringMotion::default();
        if let Heading::Off(_) = heading {
            let gone = std::mem::replace(&mut self.held.borrow_mut().gone, true);
            if !gone {
                self.gone.set(true);
                self.on_off.call(());
            }
        }
    }
}

/// One toast of the stack: it slides in and off, is swiped, and goes when its time is up.
#[component]
pub fn ToastEntry(
    toast: ReadSignal<Toast>,
    #[prop(children)] face: Render<ToastHandle, NodeId>,
) -> NodeId {
    let ToastsRoot {
        toasts,
        shown,
        off,
        leaving,
        swipe,
        pointed,
        waits,
        on_dismiss,
        on_action,
        on_activate,
        ..
    } = ToastsRoot::of("ToastEntry");
    let id = toast.with_untracked(|toast| toast.id);
    // Whether its owner took it away, which sends it off.
    let taken =
        create_memo(move || toasts.with(|toasts| !toasts.iter().any(|toast| toast.id == id)));
    // Off: one its owner took away goes; one dismissed is told and kept collapsed until its
    // owner takes it away.
    let on_off = Callback::new(move |()| match taken.get_untracked() {
        true => shown.update(|shown| shown.retain(|toast| toast.id != id)),
        false => {
            off.with(|off| off.borrow_mut().push(id));
            on_dismiss.call(id);
        }
    });
    let leave = move |leaves: bool| {
        if leaving.with_untracked(|leaving| leaving.contains(&id)) != leaves {
            leaving.update(|leaving| match leaves {
                true => leaving.push(id),
                false => leaving.retain(|other| *other != id),
            });
        }
    };
    on_cleanup(move || {
        if leaving.is_alive() {
            leave(false);
        }
        if pointed.is_alive() && pointed.get_untracked() == Some(id) {
            pointed.set(None);
        }
    });
    let offset = create_signal(0.0_f32);
    let length = create_signal(0.0_f32);
    let gone = create_signal(false);
    let motion = store(Motion {
        swipe,
        offset,
        length,
        held: RefCell::new(Held {
            heading: Heading::Rest,
            motion: SpringMotion::default(),
            mouse: None,
            finger: false,
            dismissed: false,
            expired: false,
            gone: false,
        }),
        animation: Cell::new(None),
        gone,
        on_leaving: Callback::new(leave),
        on_off,
    });
    let animation = create_animation(
        move |frame| motion.value().step(frame),
        move || motion.value().finish(),
    );
    motion.with(|motion| motion.animation.set(Some(animation)));
    let expiry = create_timer(move || {
        motion.value().expire();
        None
    });
    create_effect(move || match toast.with(Toast::expires) && !waits.get() {
        true => expiry.restart(TOAST_DURATION),
        false => expiry.stop(),
    });
    create_effect_on(
        move || toast.track(),
        move |(), was| {
            // What it says now is new to a person who let its time run out, not to one who
            // sent it off.
            if was.is_some() && motion.value().held.borrow().expired {
                motion.value().recall();
            }
        },
    );
    create_effect_on(
        move || taken.get(),
        move |&taken, was| match (taken, was.copied().unwrap_or(false)) {
            (true, _) => motion.value().dismiss(),
            // Given back before it was off (folded away and shown again): it stays.
            (false, true) => motion.value().recall(),
            (false, false) => {}
        },
    );
    component_accessibility(create_memo(move || {
        toast.with(|toast| {
            let (role, live) = match toast.danger {
                true => (Role::Alert, Live::Assertive),
                false => (Role::Status, Live::Polite),
            };
            let mut node = Node::new(role);
            node.set_live(live);
            node.set_label(spoken(toast));
            node
        })
    }));
    let dismissable = !on_dismiss.is_empty();
    let handle = ToastHandle {
        toast,
        dismissable,
        dismiss: Callback::new(move |()| motion.value().dismiss()),
        activate: Callback::new(move |()| on_activate.call(id)),
        act: Callback::new(move |key: String| on_action.call((id, key))),
    };
    let way = swipe.way;
    let translate = create_memo(move || way.get().axis.axes(offset.get(), 0.0));
    let opacity = create_memo(move || {
        let length = length.get();
        match length > 0.0 {
            true => 1.0 - (offset.get().abs() / length).clamp(0.0, 1.0),
            false => 0.0,
        }
    });
    let gesture = match dismissable {
        true => swipes(motion, way),
        false => crate::Drag::new(),
    };
    let item = view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            touch_target=false
            press_focus=false
            on_hover_change={move |on: bool| match on {
                true => pointed.set(Some(id)),
                false => pointed.update(|pointed| {
                    pointed.take_if(|pointed| *pointed == id);
                }),
            }}
            children={Some(view! {
                <Frame translate={translate} opacity={opacity}>{face.call(handle)}</Frame>
            })}
        />
    };
    let measured = measure(item);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            untrack(|| motion.value().laid_out(measured.size()));
        }
    });
    let leaves = create_memo(move || leaving.with(|leaving| leaving.contains(&id)));
    view! {
        <ToastPiece there={move || !leaves.get()}>
            <Frame collapsed={gone}>{item}</Frame>
        </ToastPiece>
    }
}

/// A drag along a toast's way carries it.
fn swipes(motion: Stored<Motion>, way: Memo<Way>) -> crate::Drag {
    let press = crate::Press::new()
        .on_press(move |press: PointerPress| motion.value().press(press))
        .listening(gestures::scroll_drag(
            move || Some(way.get().axis),
            move |gesture: DragGesture| motion.value().finger(gesture),
        ))
        .on_pressed_change(move |active: bool| {
            if !active {
                motion.value().let_go(false);
            }
        })
        .on_cancel(move || motion.value().let_go(true));
    crate::Drag::new()
        .on_drag(move |press: PointerPress| motion.value().drag(press))
        .press(press)
}

fn spoken(toast: &Toast) -> String {
    match (toast.title.is_empty(), toast.message.is_empty()) {
        (false, false) => format!("{}: {}", toast.title, toast.message),
        (false, true) => toast.title.clone(),
        (true, _) => toast.message.clone(),
    }
}
