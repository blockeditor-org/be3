use be_lib_motion::{SpringMotion, Velocity};
use std::cell::{Cell, RefCell};
use std::time::Duration;

use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{AboveEmbeds, BackEdge, BackGesture};
use beui_view::types::{PointerId, PointerInput, PointerStage, Vec2, pos2, vec2};

use crate::settle::{Settle, use_settle};

pub const BACK_DRAG_SHARE: f32 = 0.3;
const ENTER_SHARE: f32 = 0.25;
const BEHIND_SHARE: f32 = 0.25;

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

struct Slide {
    settle: Settle,
    state: RefCell<State>,
    animation: Cell<Option<Animation>>,
    shift: Signal<Vec2>,
    behind_shift: Signal<Vec2>,
    viewport: Memo<Vec2>,
    cover: Signal<f32>,
    revealing: Signal<bool>,
    /// Whether back may still be called off.
    undecided: Signal<bool>,
    /// The pointers that press the page behind.
    pressing: Signal<Vec<PointerId>>,
    behind: bool,
    on_back: Callback<()>,
    on_hold: Callback<bool>,
    on_slide: Callback<Option<f32>>,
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

    /// Goes back, as the system's back with no gesture does.
    pub fn go_back(&self) {
        untrack(|| {
            let slide = self.0.value();
            let taken = !slide.enabled.get() || slide.gesture(BackGesture::Invoked);
            // It ended the slide of the page before, so it is for the page that one led to.
            if !taken && slide.enabled.get() {
                slide.gesture(BackGesture::Invoked);
            }
        });
    }
}

impl Slide {
    fn width(&self) -> f32 {
        self.viewport.get_untracked().x.max(1.0)
    }

    fn place(&self, position: f32) {
        let direction = {
            let mut state = self.state.borrow_mut();
            state.position = position;
            state.direction
        };
        let width = self.viewport.get_untracked().x;
        self.shift.set(vec2(direction * position * width, 0.0));
        let behind = -direction * BEHIND_SHARE * (1.0 - position.clamp(0.0, 1.0)) * width;
        self.behind_shift.set(vec2(behind, 0.0));
        self.cover.set(1.0 - position.clamp(0.0, 1.0));
        self.tell();
    }

    fn tell(&self) {
        let moves = self.state.borrow().phase != Phase::Still;
        self.on_slide
            .call(moves.then(|| self.cover.get_untracked()));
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
        self.revealing.set(
            self.behind && matches!(phase, Phase::Dragging | Phase::Returning | Phase::Leaving),
        );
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
        }
        self.pressing.set(Vec::new());
        self.place(1.0);
        self.start(Phase::Returning, 0.0);
    }

    fn reset(&self) {
        self.state.borrow_mut().tracked = None;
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
        let thrown = {
            let mut state = self.state.borrow_mut();
            // What `on_back` changes may turn back off, which is not to go back again.
            state.phase = Phase::Still;
            state.thrown
        };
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
    /// Hears how much of the page `behind` the moving one covers (1 to 0) as they move, and `None`
    /// once they are at rest: for what stays still over both and changes with them.
    #[prop(default = Callback::default())]
    on_slide: Callback<Option<f32>>,
    behind: Option<RenderFn<ReadSignal<f32>, NodeId>>,
    children: Child,
) -> NodeId {
    let shift = create_signal(Vec2::ZERO);
    let behind_shift = create_signal(Vec2::ZERO);
    let cover = create_signal(1.0_f32);
    let revealing = create_signal(false);
    let undecided = create_signal(true);
    let pressing = create_signal(Vec::new());
    let enabled = create_memo(move || enabled.get());
    let slide = store(Slide {
        settle: use_settle(),
        state: RefCell::new(State {
            phase: Phase::Still,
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
        on_back,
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
                let phase = slide.state.borrow().phase;
                match phase {
                    Phase::Leaving => slide.gone(),
                    Phase::Dragging | Phase::Returning => slide.reset(),
                    Phase::Still | Phase::Entering => {}
                }
            });
        }
    });
    let page = view! {
        <Frame translate={shift}>{children}</Frame>
    };
    crate::layer_stack::goes_back(enabled.into_prop_value(), move |gesture| {
        slide.value().gesture(gesture)
    });
    let Some(behind) = behind else {
        return page;
    };
    view! {
        <Layers>
            <Show value={revealing}>||
                <Frame translate={behind_shift}>
                    <Layers>
                        <Frame inert={undecided}>
                            <Interactive
                                on_pointer={move |input: PointerInput| {
                                    slide.value().press_behind(input);
                                    false
                                }}
                            >
                                {behind.call(cover.read_only())}
                            </Interactive>
                        </Frame>
                        <Show value={undecided}>
                            <Unpressable />
                        </Show>
                    </Layers>
                </Frame>
            </Show>
            {page}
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
