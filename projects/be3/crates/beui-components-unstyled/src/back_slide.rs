use be_lib_motion::rubber_band::rubber_band;
use be_lib_motion::{SpringMotion, Velocity};
use std::cell::{Cell, RefCell};
use std::time::Duration;

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{
    AboveEmbeds, BackEdge, BackGesture, DragGesture, Key, KeyAt, KeyPhase, KeyReveal,
};
use beui_view::types::{
    PointerId, PointerInput, PointerStage, TOUCH_DRAG_THRESHOLD, Vec2, pos2, vec2,
};

use crate::settle::{Settle, use_settle};

pub const BACK_DRAG_SHARE: f32 = 0.3;
const ENTER_SHARE: f32 = 0.25;
const BEHIND_SHARE: f32 = 0.25;
/// How far a finger swipes, however slowly, to go to the page beside, and how far it comes back to
/// call that off by a throw: a finger lifting may twitch back, but not so far. 30 points from where
/// it came down, of which a gesture leaves out what makes it one. No share of the width, so a tablet
/// needs no longer swipe.
const SWIPED: f32 = 30.0 - TOUCH_DRAG_THRESHOLD;
/// How fast a page that came back is let go to be thrown back, in points a second.
const THROWN_BACK: f32 = 300.0;

/// The side a page beside the one shown is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beside {
    Before,
    After,
}

impl Beside {
    fn sign(self) -> f32 {
        match self {
            Self::Before => -1.0,
            Self::After => 1.0,
        }
    }
}

/// Where a page's move goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MovesTo {
    /// To the page back leads to, or from it as one opened over it comes in.
    Back,
    Beside(Beside),
}

/// A move between the page shown and another: everything that moves or fades with it reads this.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PageMove {
    pub to: MovesTo,
    /// Which way the page shown goes as the other uncovers: 1 to the right, -1 to the left.
    pub direction: f32,
    /// How much of the other page the one shown still covers: from 1, at rest, to 0.
    pub cover: f32,
    /// Whether the page shown was let go to leave.
    pub leaving: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Still,
    Dragging,
    Returning,
    Leaving,
    Entering,
}

struct State {
    phase: Phase,
    /// The side the page is swiped to, or none as it goes back.
    beside: Option<Beside>,
    /// How many swipes went to a page beside the one before.
    went_beside: usize,
    /// How far a swipe has carried the page, in points: to the left for the page after it.
    swiped: f32,
    /// How far the finger that swipes went, to the right, in points.
    finger: f32,
    /// The furthest it went toward the page it uncovers.
    furthest: f32,
    position: f32,
    /// Where the page was as the gesture took it: at rest, or on its way there.
    taken: f32,
    direction: f32,
    /// The page's motion towards where it is going, its speed in points a second
    /// toward leaving: the gesture's as it is let go, then its spring's.
    motion: SpringMotion,
    /// The speed the gesture let a leaving page go at, which the page coming
    /// in starts at.
    thrown: f32,
    /// The gesture's progress, for the speed it is let go at.
    tracked: Option<Velocity>,
}

impl State {
    fn goes(&self) -> f32 {
        self.beside.map_or(self.direction, |beside| -beside.sign())
    }
}

struct Slide {
    settle: Settle,
    state: RefCell<State>,
    animation: Cell<Option<Animation>>,
    shift: Signal<Vec2>,
    behind_shift: Signal<Vec2>,
    viewport: Memo<Vec2>,
    cover: Signal<f32>,
    /// The page that shows behind, and after how many swipes: the next one's is another page, though
    /// it is on the same side.
    revealing: Signal<Option<(MovesTo, usize)>>,
    /// Whether back may still be called off.
    undecided: Signal<bool>,
    /// The pointers that press the page behind.
    pressing: Signal<Vec<PointerId>>,
    behind: bool,
    has_beside: Func<Beside, bool>,
    on_back: Callback<()>,
    on_beside: Callback<Beside>,
    on_past: Callback<Beside>,
    on_hold: Callback<bool>,
    on_slide: Callback<Option<PageMove>>,
    enabled: Memo<bool>,
}

/// Moves a `BackSlide`'s page as a gesture or the system's back would.
#[derive(Clone, Copy)]
pub struct BackSlideApi(Stored<Slide>);

impl BackSlideApi {
    /// Brings the page in over the one now `behind`, which back leads to from it, as going back takes
    /// it away. A gesture catches it on its way.
    pub fn arrive(&self) {
        untrack(|| self.0.value().arrive());
    }

    /// Goes back, as the system's back with no gesture does. Whether the page now leaves: one that
    /// did already is gone at once instead, and this back is for what it led to.
    pub fn go_back(&self) -> bool {
        untrack(|| {
            let slide = self.0.value();
            slide.enabled.get() && slide.gesture(BackGesture::Invoked)
        })
    }

    /// Calls off a going back that was let go already: the page comes back in from where it is.
    pub fn stay(&self) {
        untrack(|| self.0.value().stay());
    }

    /// Carries the page as a finger does that swipes it to the one beside it. A swipe that starts as
    /// the page still leaves ends that move at once and goes on from the next.
    pub fn swipe(&self, gesture: DragGesture) {
        untrack(|| self.0.value().swipe(gesture));
    }

    /// Ends a swipe where it began: the page it carries is no longer the one shown.
    pub fn stop_swipe(&self) {
        untrack(|| {
            let slide = self.0.value();
            let swiped = slide.state.borrow().beside.is_some();
            if swiped {
                slide.reset();
            }
        });
    }
}

impl Slide {
    fn width(&self) -> f32 {
        self.viewport.get_untracked().x.max(1.0)
    }

    fn place(&self, position: f32) {
        let (direction, behind) = {
            let mut state = self.state.borrow_mut();
            state.position = position;
            let behind = state.beside.map_or(BEHIND_SHARE, |_| 1.0);
            (state.goes(), behind)
        };
        let width = self.viewport.get_untracked().x;
        self.shift.set(vec2(direction * position * width, 0.0));
        let behind = -direction * behind * (1.0 - position.clamp(0.0, 1.0)) * width;
        self.behind_shift.set(vec2(behind, 0.0));
        self.cover.set(1.0 - position.clamp(0.0, 1.0));
        self.tell();
    }

    fn tell(&self) {
        let state = self.state.borrow();
        let moves = (state.phase != Phase::Still).then(|| PageMove {
            to: state.beside.map_or(MovesTo::Back, MovesTo::Beside),
            direction: state.goes(),
            cover: self.cover.get_untracked(),
            leaving: state.phase == Phase::Leaving,
        });
        drop(state);
        self.on_slide.call(moves);
    }

    fn swipe(&self, gesture: DragGesture) {
        let width = self.width();
        if gesture.started {
            let (phase, beside, position) = {
                let state = self.state.borrow();
                (state.phase, state.beside, state.position)
            };
            let caught = match (phase, beside) {
                // A back gesture holds the page.
                (Phase::Dragging, None) => return,
                (Phase::Returning, Some(beside)) => -beside.sign() * position * width,
                _ => 0.0,
            };
            match phase {
                Phase::Leaving => self.gone(),
                Phase::Returning if beside.is_some() => {}
                _ => self.reset(),
            }
            let mut state = self.state.borrow_mut();
            state.swiped = caught;
            state.finger = 0.0;
            state.furthest = 0.0;
            state.phase = Phase::Dragging;
            state.beside = Some(beside.unwrap_or(Beside::After));
        }
        let (beside, has, went, came_back) = {
            let mut state = self.state.borrow_mut();
            if state.phase != Phase::Dragging || state.beside.is_none() {
                return;
            }
            state.swiped += gesture.delta.x;
            let beside = match state.swiped > 0.0 {
                true => Beside::Before,
                false => Beside::After,
            };
            state.finger += gesture.delta.x;
            let went = -beside.sign() * state.finger;
            state.furthest = match state.beside == Some(beside) {
                true => state.furthest.max(went),
                false => went,
            };
            state.beside = Some(beside);
            let has = self.has_beside.call(beside);
            (beside, has, went, state.furthest - went)
        };
        let swiped = self.state.borrow().swiped.abs();
        let swiped = match has {
            true => swiped.min(width),
            false => rubber_band(swiped, width),
        };
        let position = swiped / width;
        let onward = -beside.sign() * gesture.velocity.x;
        let thrown_back = onward < -THROWN_BACK && came_back >= SWIPED;
        let goes = went >= SWIPED && !thrown_back;
        self.reveal(Phase::Dragging);
        self.place(position);
        match gesture.ended || gesture.cancelled {
            false => {}
            true if goes && has && !gesture.cancelled => {
                self.start(Phase::Leaving, onward.max(0.0))
            }
            true => {
                self.start(Phase::Returning, onward);
                if goes && !gesture.cancelled {
                    self.on_past.call(beside);
                }
            }
        }
    }

    /// Follows the gesture's progress, so a release knows how fast the page was moving.
    fn track(&self, position: f32) {
        let point = pos2(position * self.width(), 0.0);
        let at = input_time();
        let mut state = self.state.borrow_mut();
        match state.tracked.as_mut() {
            Some(tracked) => tracked.sample(at, point),
            None => state.tracked = Some(Velocity::new(at, point)),
        }
    }

    /// The speed the gesture was let go at, in points a second toward leaving;
    /// zero for a back with no gesture.
    fn released(&self) -> f32 {
        self.state
            .borrow_mut()
            .tracked
            .take()
            .map_or(0.0, |tracked| tracked.at(input_time()).x)
    }

    fn start(&self, phase: Phase, velocity: f32) {
        let animate = {
            let mut state = self.state.borrow_mut();
            state.phase = phase;
            state.motion.release(velocity);
            if phase == Phase::Leaving {
                state.thrown = velocity;
            }
            !matches!(phase, Phase::Still | Phase::Dragging)
        };
        self.reveal(phase);
        let Some(animation) = self.animation.get() else {
            return;
        };
        match animate {
            true => {
                animation.stop();
                animation.start();
            }
            false => animation.stop(),
        }
    }

    fn reveal(&self, phase: Phase) {
        let (to, went) = {
            let state = self.state.borrow();
            (state.beside, state.went_beside)
        };
        let to = to.map_or(MovesTo::Back, MovesTo::Beside);
        let shows = matches!(phase, Phase::Dragging | Phase::Returning | Phase::Leaving);
        let has = self.behind || to != MovesTo::Back;
        self.revealing.set((shows && has).then_some((to, went)));
        self.undecided.set(phase != Phase::Leaving);
        self.on_hold
            .call(matches!(phase, Phase::Dragging | Phase::Returning));
        self.tell();
    }

    /// Takes the gesture, unless the page is leaving: the next back is the next page's, so one
    /// ends this slide at once and is not taken.
    fn gesture(&self, gesture: BackGesture) -> bool {
        let phase = self.state.borrow().phase;
        if phase == Phase::Leaving {
            let next = matches!(gesture, BackGesture::Started { .. } | BackGesture::Invoked);
            if next {
                self.gone();
            }
            return !next;
        }
        let swiped = self.state.borrow().beside.is_some();
        if swiped && matches!(gesture, BackGesture::Started { .. } | BackGesture::Invoked) {
            self.reset();
        } else if swiped {
            return true;
        }
        let phase = self.state.borrow().phase;
        match gesture {
            BackGesture::Started { edge } => {
                let taken = {
                    let mut state = self.state.borrow_mut();
                    if phase != Phase::Returning {
                        state.position = 0.0;
                        state.direction = match edge {
                            BackEdge::Right => -1.0,
                            BackEdge::Left | BackEdge::None => 1.0,
                        };
                    }
                    state.taken = state.position;
                    state.tracked = None;
                    state.taken
                };
                self.start(Phase::Dragging, 0.0);
                self.place(taken);
                self.track(taken);
            }
            BackGesture::Progressed(progress) => {
                if phase == Phase::Dragging {
                    let taken = self.state.borrow().taken;
                    let position = taken + progress * BACK_DRAG_SHARE * (1.0 - taken);
                    self.place(position);
                    self.track(position);
                }
            }
            BackGesture::Cancelled => {
                if phase == Phase::Dragging {
                    let velocity = self.released();
                    self.start(Phase::Returning, velocity);
                }
            }
            BackGesture::Invoked => {
                let velocity = match phase {
                    Phase::Dragging => self.released(),
                    _ => 0.0,
                };
                if phase == Phase::Still {
                    self.state.borrow_mut().direction = 1.0;
                }
                self.start(Phase::Leaving, velocity);
            }
        }
        true
    }

    /// Brings the page in the way going back takes it away.
    fn arrive(&self) {
        // One opened from the page beneath as the page over that leaves.
        let leaving = self.state.borrow().phase == Phase::Leaving;
        if leaving {
            self.gone();
        }
        if !self.settle.moves() {
            return;
        }
        {
            let mut state = self.state.borrow_mut();
            state.direction = 1.0;
            state.tracked = None;
            state.beside = None;
        }
        self.pressing.set(Vec::new());
        self.place(1.0);
        self.start(Phase::Returning, 0.0);
    }

    fn stay(&self) {
        let speed = {
            let state = self.state.borrow();
            if state.phase != Phase::Leaving || state.beside.is_some() {
                return;
            }
            state.motion.velocity
        };
        // The press behind that asks for this ends unheard there: nothing there takes presses now.
        self.pressing.set(Vec::new());
        self.start(Phase::Returning, speed);
    }

    fn reset(&self) {
        {
            let mut state = self.state.borrow_mut();
            state.tracked = None;
            state.beside = None;
        }
        self.pressing.set(Vec::new());
        self.start(Phase::Still, 0.0);
        self.place(0.0);
    }

    /// The page has slid away. The one behind stays until no finger holds it, whose press would end
    /// with it.
    fn left(&self) {
        self.place(1.0);
        if self.pressing.with_untracked(Vec::is_empty) {
            self.gone();
        } else if let Some(animation) = self.animation.get() {
            animation.stop();
        }
    }

    /// Hears the presses on the page behind.
    fn press_behind(&self, input: PointerInput) {
        match input.stage {
            PointerStage::Down => self
                .pressing
                .update(|pressing| pressing.push(input.pointer)),
            PointerStage::Up | PointerStage::Cancel => self
                .pressing
                .update(|pressing| pressing.retain(|pointer| *pointer != input.pointer)),
            _ => {}
        }
    }

    fn gone(&self) {
        let (thrown, beside) = {
            let mut state = self.state.borrow_mut();
            // What `on_back` changes may turn back off, which is not to go back again.
            state.phase = Phase::Still;
            state.went_beside += usize::from(state.beside.is_some());
            (state.thrown, state.beside)
        };
        if let Some(beside) = beside {
            self.on_beside.call(beside);
            self.reset();
            return;
        }
        self.on_back.call(());
        match self.behind {
            false => {
                self.state.borrow_mut().direction *= -1.0;
                self.place(ENTER_SHARE);
                // The page coming in carries on the way the gesture threw the
                // one going: toward its rest, at the speed it was let go at.
                self.start(Phase::Entering, -thrown.max(0.0));
            }
            true => self.reset(),
        }
    }

    fn finish(&self) {
        let phase = self.state.borrow().phase;
        match phase {
            Phase::Leaving => self.left(),
            Phase::Returning | Phase::Entering => self.reset(),
            _ => {}
        }
    }

    fn step(&self, frame: AnimationFrame) -> Option<Duration> {
        let (phase, position, mut motion) = {
            let state = self.state.borrow();
            (state.phase, state.position, state.motion)
        };
        let width = self.width();
        let seconds = frame.delta.as_secs_f32();
        let target = match phase {
            Phase::Still | Phase::Dragging => return None,
            Phase::Leaving => 1.0,
            Phase::Returning | Phase::Entering => 0.0,
        };
        // It stops at its target (gone, or at rest without showing what is beside it) the
        // moment it reaches it, which the motion finds within the step however long it is.
        motion.displacement = (position - target) * width;
        let moving = self.settle.advance(&mut motion, seconds);
        let position = target + motion.displacement / width;
        match phase {
            Phase::Leaving if position >= 1.0 || !moving => {
                self.left();
                return match self.state.borrow().phase {
                    Phase::Leaving => None,
                    _ => self.running(),
                };
            }
            // A page coming to rest stops there rather than swinging past it
            // and showing what is beside it.
            Phase::Returning | Phase::Entering if position <= 0.0 => {
                self.reset();
                return None;
            }
            _ => {}
        }
        self.state.borrow_mut().motion = motion;
        self.place(position);
        self.running()
    }

    fn running(&self) -> Option<Duration> {
        match self.state.borrow().phase {
            Phase::Still | Phase::Dragging => None,
            _ => Some(Duration::ZERO),
        }
    }
}

/// The motion for [`on_back`](beui_view::reactive::on_back), which only routes.
///
/// Held, the page follows the finger; let go, it carries on off the edge at
/// the speed it was let go at, before `on_back` runs, and the next page comes in
/// at that speed; a cancelled gesture brings it back; a back with no gesture
/// carries it off from rest. Each moves as `provide_settle` says. Another back while the page
/// slides off ends that slide at once, and goes to whatever takes back then.
/// Turned off, it calls a gesture off, but one already let go to go back goes
/// back at once, a press held behind it or not: `on_back` runs for each.
/// `behind` builds the page back goes to under the moving one for the
/// gesture's length, handed how much of it that one still covers (1 to 0), so
/// `on_back` swaps in what was already showing: it takes no presses until the
/// gesture is let go to go back, and one held as the slide ends is waited for.
/// `beside` builds the page on a side of the one shown, where `has_beside` says there is one, for a
/// swipe (`BackSlideApi::swipe`): the two go together, the way the finger does, and `on_beside` runs
/// as the page has left. Where there is none the page gives a little and comes back, and
/// `on_past` runs as a swipe that would have gone there is let go.
/// A page let go to leave takes no more presses and is hidden from the keyboard and screen readers.
/// What has the focus in it keeps it, but hears no key: they were meant for the page beneath, or for
/// this one before it left. Escape goes on, to close what the pages are in.
/// Within a layer it goes a step back as `steps_back` does: Escape, a press outside and an ask to
/// close pass it by.
/// The moving page needs an opaque background, and a page that must keep its
/// state is built once and handed to a `Portal` in both places.
#[component]
pub fn BackSlide(
    #[prop(default = true)] enabled: Prop<bool>,
    #[prop(default = ComponentRef::new())] api: ComponentRef<BackSlideApi>,
    #[prop(default = Callback::default())] on_back: Callback<()>,
    /// Hears whether a gesture holds the page or one called off is still bringing it back: the next
    /// gesture is this slide's to catch, though what shows beneath may go back too.
    #[prop(default = Callback::default())]
    on_hold: Callback<bool>,
    /// Hears each step of a move, and `None` once the page is at rest: for what stays still over
    /// both pages and changes with them.
    #[prop(default = Callback::default())]
    on_slide: Callback<Option<PageMove>>,
    behind: Option<RenderFn<ReadSignal<f32>, NodeId>>,
    #[prop(default = Func::new(|_: Beside| false))] has_beside: Func<Beside, bool>,
    beside: Option<RenderFn<Beside, NodeId>>,
    #[prop(default = Callback::default())] on_beside: Callback<Beside>,
    #[prop(default = Callback::default())] on_past: Callback<Beside>,
    /// What lies over the moving page, to draw its edge on the side another shows beside, which it is
    /// handed.
    edge: Option<RenderFn<Beside, NodeId>>,
    children: Child,
) -> NodeId {
    let shift = create_signal(Vec2::ZERO);
    let behind_shift = create_signal(Vec2::ZERO);
    let cover = create_signal(1.0_f32);
    let revealing = create_signal(None::<(MovesTo, usize)>);
    let undecided = create_signal(true);
    let pressing = create_signal(Vec::new());
    let enabled = enabled.memo();
    let slide = store(Slide {
        settle: use_settle(),
        state: RefCell::new(State {
            phase: Phase::Still,
            beside: None,
            went_beside: 0,
            swiped: 0.0,
            finger: 0.0,
            furthest: 0.0,
            position: 0.0,
            taken: 0.0,
            direction: 1.0,
            motion: SpringMotion::default(),
            thrown: 0.0,
            tracked: None,
        }),
        animation: Cell::new(None),
        shift,
        behind_shift,
        viewport: use_viewport_size(),
        cover,
        revealing,
        undecided,
        pressing,
        behind: behind.is_some(),
        has_beside,
        on_back,
        on_beside,
        on_past,
        on_hold,
        on_slide,
        enabled,
    });
    api.fill(BackSlideApi(slide));
    let animation = create_animation(
        move |frame| slide.value().step(frame).is_some(),
        move || slide.value().finish(),
    );
    slide.with(|slide| slide.animation.set(Some(animation)));
    create_effect_on(
        move || pressing.with(Vec::is_empty),
        move |&let_go, _| {
            let slide = slide.value();
            let state = slide.state.borrow();
            let away = state.phase == Phase::Leaving && state.position >= 1.0;
            drop(state);
            if let_go && away {
                untrack(|| slide.gone());
            }
        },
    );
    create_effect(move || {
        if !enabled.get() {
            untrack(|| {
                let slide = slide.value();
                let (phase, swiped) = {
                    let state = slide.state.borrow();
                    (state.phase, state.beside.is_some())
                };
                match phase {
                    _ if swiped => {}
                    Phase::Leaving => slide.gone(),
                    Phase::Dragging | Phase::Returning => slide.reset(),
                    Phase::Still | Phase::Entering => {}
                }
            });
        }
    });
    let held = NodeRef::new();
    on_key(
        KeyAt::Node(held.clone()),
        KeyPhase::Capture,
        KeyReveal::Nothing,
        move |event| !undecided.get_untracked() && event.key() != Key::Escape,
    );
    let page = view! {
        <Frame translate={shift}>
            <Layers>
                <Frame @node_ref={&held} inert={move || !undecided.get()}>{children}</Frame>
                <Show value={move || !undecided.get()}>
                    <Unpressable />
                </Show>
                {edge.map(|edge| view! {
                    <PageEdge edge shift={shift.read_only()} />
                })}
            </Layers>
        </Frame>
    };
    crate::layer_stack::goes_back(enabled.into_prop_value(), move |gesture| {
        slide.value().gesture(gesture)
    });
    if behind.is_none() && beside.is_none() {
        return page;
    }
    let revealed = move |to: MovesTo| {
        let built = match to {
            MovesTo::Back => behind.map(|behind| behind.call(cover.read_only())),
            MovesTo::Beside(side) => beside.map(|beside| beside.call(side)),
        };
        built.unwrap_or_else(|| {
            view! {
                <Frame />
            }
        })
    };
    view! {
        <Layers>
            <Dynamic value={revealing} fallback=()>|(to, _): (MovesTo, usize)|
                <Frame translate={behind_shift}>
                    <Layers>
                        <Frame inert={undecided}>
                            <Interactive
                                on_pointer={move |input: PointerInput| {
                                    slide.value().press_behind(input);
                                    false
                                }}
                            >
                                {revealed(to)}
                            </Interactive>
                        </Frame>
                        <Show value={undecided}>
                            <Unpressable />
                        </Show>
                    </Layers>
                </Frame>
            </Dynamic>
            {page}
        </Layers>
    }
}

#[component]
fn PageEdge(edge: RenderFn<Beside, NodeId>, shift: ReadSignal<Vec2>) -> NodeId {
    let starts = create_memo(move || shift.get().x > 0.0);
    let ends = create_memo(move || shift.get().x < 0.0);
    view! {
        <Layers>
            <Show value={starts}>{edge.call(Beside::Before)}</Show>
            <Show value={ends}>{edge.call(Beside::After)}</Show>
        </Layers>
    }
}

/// Lies over a page not to be pressed yet (the one behind while back may still be called off, one
/// covered until it is whole), and takes its presses, those of what other apps place in it too, and
/// leaves the focus where it is: a finger that comes down there for the next gesture is not its.
#[component]
pub fn Unpressable() -> NodeId {
    let node = view! {
        <Interactive press_focus=false>
            <Frame />
        </Interactive>
    };
    above_embeds(node, Some(AboveEmbeds::Reaches));
    node
}
