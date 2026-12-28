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
use beui_view::types::LayerLevel;
use beui_view::types::Placement;

use crate::floating::Edge;
use crate::gestures;
use beui_view::types::vec2;
use beui_view::types::{Direction, DragGesture, PointerPress};

pub const TOAST_DURATION: Duration = Duration::from_secs(8);
pub const TOAST_LIMIT: usize = 3;
/// A toast let go farther than this share of its width from where it rests goes.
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
/// hidden toast's timer, on the frame clock, starts once it shows. A toast that
/// is `sticky` or `danger` stays until dismissed.
///
/// A toast comes in from the side of the stack's `edge` (the right but for a
/// `*Start` edge) and goes back out that way as `provide_settle` says, and a drag across it
/// carries it: let go past `TOAST_SWIPE_SHARE` of its width or faster than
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
    let side = create_memo(move || match edge.get() {
        Edge::TopStart | Edge::BottomStart => -1.0,
        Edge::Top | Edge::TopEnd | Edge::Bottom | Edge::BottomEnd => 1.0,
    });
    provide_context(ToastsRoot {
        toasts,
        shown,
        off,
        leaving,
        swipe: Swipe {
            settle: use_settle(),
            side,
        },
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

#[derive(Clone, Copy)]
struct Swipe {
    settle: Settle,
    /// The side a toast comes in from and is sent off to: 1 the right, -1 the left.
    side: Memo<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Heading {
    Rest,
    /// Off its stack, to the side the sign says.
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
    /// Its laid out width, how far it moves to be off its stack: 0 until it is laid out.
    width: Signal<f32>,
    held: RefCell<Held>,
    animation: Cell<Option<Animation>>,
    gone: Signal<bool>,
    on_leaving: Callback<bool>,
    on_off: Callback<()>,
}

impl Motion {
    /// Hears its laid out width: the first puts it off its stack, to come in from there.
    fn laid_out(&self, width: f32) {
        let was = self.width.get_untracked();
        if width <= 0.0 || width == was {
            return;
        }
        self.width.set(width);
        if was == 0.0 {
            self.offset.set(self.swipe.side.get_untracked() * width);
            if let Some(animation) = self.animation.get() {
                animation.start();
            }
        }
    }

    fn target(&self, heading: Heading) -> f32 {
        match heading {
            Heading::Rest => 0.0,
            Heading::Off(side) => side * self.width.get_untracked(),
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
            let side = self.swipe.side.get_untracked();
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
        self.offset.update(|offset| *offset += delta);
    }

    /// Let go at `velocity`: off the way it was going if it went far or fast
    /// enough, back to rest otherwise, on the spring from that speed.
    /// One dismissed while held goes whatever way it is let go.
    fn release(&self, velocity: f32) {
        let offset = self.offset.get_untracked();
        let width = self.width.get_untracked();
        let away = match offset == 0.0 {
            true => velocity.signum(),
            false => offset.signum(),
        };
        let thrown = velocity * away > TOAST_SWIPE_SPEED;
        let far = offset.abs() > TOAST_SWIPE_SHARE * width;
        let dismissed = self.held.borrow().dismissed;
        let heading = match (
            (far || thrown) && velocity * away > -TOAST_SWIPE_SPEED,
            dismissed,
        ) {
            (true, _) => {
                self.held.borrow_mut().expired = false;
                Heading::Off(away)
            }
            (false, true) => Heading::Off(match (velocity == 0.0, offset == 0.0) {
                (false, _) => velocity.signum(),
                (true, false) => away,
                (true, true) => self.swipe.side.get_untracked(),
            }),
            (false, false) => Heading::Rest,
        };
        self.head(heading, velocity);
    }

    fn press(&self, press: PointerPress) {
        if press.touch {
            return;
        }
        self.grab();
        let offset = self.offset.get_untracked();
        self.held.borrow_mut().mouse = Some(Grip {
            from: press.pos.x,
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
            grip.start + press.pos.x - grip.from
        };
        self.offset.set(offset);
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
            (false, false, true) => self.release(grip.velocity.at(input_time()).x),
        }
    }

    fn finger(&self, gesture: DragGesture) {
        if gesture.started {
            self.held.borrow_mut().finger = true;
            self.grab();
        }
        self.carry(gesture.delta.x);
        if gesture.ended || gesture.cancelled {
            self.held.borrow_mut().finger = false;
            if self.held.borrow().mouse.is_some() {
                return;
            }
            match gesture.cancelled {
                true => self.head(Heading::Rest, 0.0),
                false => self.release(gesture.velocity.x),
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
            Heading::Off(side) => offset * side >= self.width.get_untracked(),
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
    });
    let offset = create_signal(0.0_f32);
    let width = create_signal(0.0_f32);
    let gone = create_signal(false);
    let motion = store(Motion {
        swipe,
        offset,
        width,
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
    create_effect_on(
        move || toast.with(Toast::expires),
        move |&expires, was| {
            match expires {
                true => expiry.restart(TOAST_DURATION),
                false => expiry.stop(),
            }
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
    let translate = create_memo(move || vec2(offset.get(), 0.0));
    let opacity = create_memo(move || {
        let width = width.get();
        match width > 0.0 {
            true => 1.0 - (offset.get().abs() / width).clamp(0.0, 1.0),
            false => 0.0,
        }
    });
    let gesture = match dismissable {
        true => swipes(motion),
        false => crate::Drag::new(),
    };
    let item = view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            touch_target=false
            press_focus=false
            children={Some(view! {
                <Frame translate={translate} opacity={opacity}>{face.call(handle)}</Frame>
            })}
        />
    };
    let measured = measure(item);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            untrack(|| motion.value().laid_out(measured.width()));
        }
    });
    let leaves = create_memo(move || leaving.with(|leaving| leaving.contains(&id)));
    view! {
        <Frame collapsed={gone} inert={leaves}>{item}</Frame>
    }
}

/// A drag across a toast carries it.
fn swipes(motion: Stored<Motion>) -> crate::Drag {
    let press = crate::Press::new()
        .on_press(move |press: PointerPress| motion.value().press(press))
        .listening(gestures::scroll_drag(
            Some(Direction::Horizontal),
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
